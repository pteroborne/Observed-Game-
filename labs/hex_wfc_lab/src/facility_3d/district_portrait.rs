//! One frame per district, from a standard pose, for comparing the facility
//! against the scenes the daydream lab built by hand.
//!
//! The tour answers "do these read as different places" while moving. This
//! answers a narrower and more awkward question: *how close did the tiles get
//! to the picture they were authored from?* That needs the two images taken
//! the same way, so this stands at eye height, level, and faces down the
//! longest straight run of the district it is standing in - which is the
//! nearest thing a hex facility has to the axial view every one of those
//! scenes was composed around.
//!
//! It will not flatter the tiles. A daydream scene is ninety metres of
//! colonnade with no seam, no hull budget and no contract; a district is
//! eight-metre cells that have to tessellate with everything else in the
//! building. The gap between the two images is the actual output here.

use std::collections::BTreeMap;

use bevy::app::AppExit;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use observed_content::ArchitectureRegister;
use observed_facility::hex_wfc::{HexWfcWorld, placement_tile_archetype};
use observed_hex::{HexCoord, hex_origin, travel_distance};
use observed_match::hex_wfc::{HexMatchConfig, HexWfcMatch};
use observed_traversal::ColliderShape;

use super::district_tour::{TOUR_SEED, medoid, tour_config};
use super::{CameraMode, FacilityCamera, FacilityState, FacilityStatus, LabViewMode};

/// Eye height, matching the tour's so the two instruments agree with each
/// other as well as with the lab.
const EYE: f32 = 2.1;
/// Frames to let streaming settle after a jump before the shutter opens. The
/// camera teleports between districts here rather than walking, so nothing
/// else is keeping the geometry around it resident.
const SETTLE: u32 = 24;
/// How far behind the medoid to stand, in metres.
///
/// Five metres frames a cell's floor and walls and cuts off everything above
/// about four metres, which is where this district does its work: the rib
/// tiles carry a lintel at 6.5-7.4 m, and at five paces it sat above the top
/// of the picture. Two tiles whose only difference was that lintel came back
/// byte-identical, and the first reading was that the tiles were inert.
const STAND_BACK: f32 = 12.0;
/// Centre-to-centre distance to a neighbouring cell, in metres.
const CELL_PITCH: f32 = 12.0;
/// Extra frames before the *first* shutter only. Every later stop is a jump
/// within a facility that is already resident; the first one is also waiting
/// for the building itself, and shot zero came back black every single run.
const WARMUP: u32 = 90;
/// Frames to keep running after the last shutter, so its file lands.
const DRAIN: u32 = 30;
/// Cells photographed per district.
///
/// One is a sample of one, and that cannot show a *distribution*. Weighted
/// selection is deterministic per cell, so raising a tile's share of its
/// district from a sixth to a half need not flip any particular cell - and
/// when it did not, a single-frame portrait reported no change at all while
/// the mix underneath it had moved by a factor of three.
const SAMPLES: usize = 4;

#[derive(Resource)]
pub(crate) struct DistrictPortraits {
    dir: String,
    stops: Vec<(ArchitectureRegister, HexCoord, f32, f32)>,
    at: usize,
    settle: u32,
    started: bool,
}

/// The best axis to photograph `cell` along: how far the district runs ahead
/// of the camera, how far it runs behind it, and the yaw to face.
///
/// Both halves matter. The camera has to stand *back* from the cell to get its
/// full height in frame, and stepping back into a sealed neighbour buries the
/// eye in a wall - two of every three review frames came back as a flat sheet
/// of wall texture that no pinned tile could change, because the subject was
/// behind the camera and the camera was inside the masonry.
fn axis_runs(
    world: &HexWfcWorld,
    cell: HexCoord,
    register: ArchitectureRegister,
) -> (usize, usize, f32) {
    /// Axial neighbour offsets, in the same order the forge names faces.
    const DELTA: [(i32, i32); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
    let step = |cell: HexCoord, (dq, dr): (i32, i32), n: i32| -> Option<HexCoord> {
        let q = i32::from(cell.q) + dq * n;
        let r = i32::from(cell.r) + dr * n;
        Some(HexCoord {
            q: u16::try_from(q).ok()?,
            r: u16::try_from(r).ok()?,
            level: cell.level,
        })
    };
    let run_along = |delta: (i32, i32)| {
        let mut run = 0usize;
        for n in 1..12 {
            let Some(probe) = step(cell, delta, n) else {
                break;
            };
            if world.architecture.get(&probe).copied() == Some(register) {
                run += 1;
            } else {
                break;
            }
        }
        run
    };
    let here = Vec3::from_array(hex_origin(cell));
    let mut best = (0usize, 0usize, 0.0f32);
    for delta in DELTA {
        let ahead = run_along(delta);
        let behind = run_along((-delta.0, -delta.1));
        // Rank by what a photograph can actually use: depth in front of the
        // subject, and somewhere legal to stand behind it.
        if (behind.min(1), ahead) <= (best.1.min(1), best.0) {
            continue;
        }
        let Some(next) = step(cell, delta, 1) else {
            continue;
        };
        let to = Vec3::from_array(hex_origin(next));
        let d = to - here;
        best = (ahead, behind, d.x.atan2(-d.z));
    }
    best
}

pub(crate) fn setup(mut commands: Commands, mut facility: ResMut<FacilityState>) {
    let Ok(dir) = std::env::var("OBSERVED2_HEX_DISTRICT_PORTRAIT") else {
        return;
    };
    let game = HexWfcMatch::new_with_content(
        TOUR_SEED,
        HexMatchConfig {
            guardian: false,
            teams: 1,
            members_per_team: 1,
            wfc: tour_config(),
        },
        std::sync::Arc::clone(&facility.content),
    )
    .expect("district portrait match must build");

    // Reviewing one tile means shooting one district; the other nine are a
    // couple of minutes of screenshots nobody is going to look at.
    let only = std::env::var("OBSERVED2_HEX_PORTRAIT_ONLY").ok();
    // Stand in the archetype the pin names. Without this the sampler spreads
    // across the district by distance alone and takes whatever it lands on:
    // reviewing four different `hall_straight` modules produced four identical
    // sheets because three of the four stops were in `expanse` cells and the
    // fourth was the frame that got dropped at exit. The pin is the single
    // source of the subject so the two cannot drift apart.
    let subject = std::env::var("OBSERVED2_HEX_PIN").ok().and_then(|spec| {
        let clause = spec.split(',').next()?;
        let (scope, _) = clause.trim().split_once('=')?;
        let (_, archetype) = scope.split_once(':')?;
        Some(archetype.to_string())
    });
    let mut stops: Vec<(ArchitectureRegister, HexCoord, f32, f32)> = Vec::new();
    let mut stop_cells: Vec<HexCoord> = Vec::new();
    for register in ArchitectureRegister::ALL {
        if only.as_deref().is_some_and(|slug| slug != register.slug()) {
            continue;
        }
        let Some(anchor) = medoid(&game.facility, register) else {
            continue;
        };
        // What the district is actually made of. Eleven hand-authored straight
        // tiles are worth very little if the solver only ever asks this
        // district for three straights, and nothing else in the pipeline says
        // so out loud.
        let mut census: BTreeMap<&str, usize> = BTreeMap::new();
        for (cell, _) in game
            .facility
            .architecture
            .iter()
            .filter(|(_, r)| **r == register)
        {
            let name = game
                .facility
                .placements
                .get(cell)
                .and_then(placement_tile_archetype)
                .unwrap_or("(no tile)");
            *census.entry(name).or_default() += 1;
        }
        let total: usize = census.values().sum();
        eprintln!("census {} ({total} cells):", register.slug());
        for (name, count) in &census {
            eprintln!("  {count:4} {name}");
        }
        // The medoid, then cells spread across the district by travel distance
        // from it, so a sheet shows what the district actually builds rather
        // than one lucky or unlucky cell.
        let mut cells: Vec<HexCoord> = game
            .facility
            .architecture
            .iter()
            .filter(|(_, r)| **r == register)
            .filter(|(cell, _)| {
                subject.as_deref().is_none_or(|wanted| {
                    game.facility
                        .placements
                        .get(cell)
                        .and_then(placement_tile_archetype)
                        == Some(wanted)
                })
            })
            .map(|(cell, _)| *cell)
            .collect();
        assert!(
            !cells.is_empty(),
            "no {register:?} cell of archetype {subject:?} to photograph",
        );
        cells.sort_by_key(|cell| travel_distance(anchor, *cell));
        let population = cells.len();

        // Only cells with somewhere to stand. Standing back far enough to see a
        // cell's full height needs open cells behind the camera; a cell with no
        // run puts the eye inside the next wall, and those frames came back
        // identical no matter which tile was pinned - the subject was never on
        // screen to differ.
        let runs: Vec<(HexCoord, (usize, usize, f32))> = cells
            .into_iter()
            .map(|cell| (cell, axis_runs(&game.facility, cell, register)))
            .filter(|(_, (ahead, behind, _))| *ahead >= 2 && *behind >= 1)
            .collect();
        assert!(
            !runs.is_empty(),
            "no {register:?} {subject:?} cell has a run long enough to photograph",
        );
        // Say how thin the sample is. One usable cell is a legitimate answer -
        // a district may simply not have many straights - but a sheet built
        // from it must not be read as a distribution.
        eprintln!(
            "portrait {}: {} cells of {:?}, {} photographable",
            register.slug(),
            population,
            subject.as_deref().unwrap_or("any"),
            runs.len(),
        );
        let take = SAMPLES.min(runs.len());
        for index in 0..take {
            // Spread over the district, but never photograph one cell twice:
            // two identical frames on a sheet read as a distribution rather
            // than as the same cell shot twice.
            let pick = index * runs.len() / take;
            let (cell, (run, behind, yaw)) = runs[pick];
            let subject_name = game
                .facility
                .placements
                .get(&cell)
                .map_or_else(|| "-".to_string(), |p| format!("{:?}", p.archetype));
            // Say what is being photographed. A portrait that does not name its
            // subject cannot be used to review one tile: four runs pinning four
            // different modules came back byte-identical, and the frames gave
            // no way to tell "the tile is not there" from "the tile changed
            // nothing".
            eprintln!(
                "portrait {}[{index}] cell ({},{},{}) archetype {subject_name} run {run}/{behind}",
                register.slug(),
                cell.q,
                cell.r,
                cell.level,
            );
            stop_cells.push(cell);
            // Never step back further than the open cells behind allow.
            #[allow(clippy::cast_precision_loss)]
            let back = STAND_BACK.min(behind as f32 * CELL_PITCH);
            stops.push((register, cell, yaw, back));
        }
    }

    facility.rebuild(&game.facility);
    // How much geometry each photographed cell actually received. A pin that
    // is winning selection changes this number; a pin that is being quietly
    // outvoted does not, and the picture alone cannot tell the two apart.
    for cell in stop_cells {
        let mut hulls = 0usize;
        let mut digest = 0u64;
        for piece in facility
            .snapshot
            .pieces
            .iter()
            .filter(|piece| piece.source_cell == cell)
        {
            hulls += 1;
            let mut eat = |value: f32| {
                digest ^= u64::from(value.to_bits());
                digest = digest.rotate_left(7).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            };
            for value in [piece.center.x, piece.center.y, piece.center.z] {
                eat(value);
            }
            // Shape as well as position. Hashing centres alone reported two
            // visibly different tiles as identical, which is the same class of
            // false negative this whole instrument exists to stop.
            match &piece.shape {
                ColliderShape::Cuboid { half } => {
                    for value in [half.x, half.y, half.z] {
                        eat(value);
                    }
                }
                ColliderShape::ConvexHull { points } => {
                    for point in points {
                        for value in [point.x, point.y, point.z] {
                            eat(value);
                        }
                    }
                }
            }
        }
        eprintln!(
            "  cell ({},{},{}) -> {hulls} hulls, geometry {digest:016x}",
            cell.q, cell.r, cell.level
        );
    }
    facility.camera_mode = CameraMode::FreeFly;
    facility.overlay = false;
    commands.insert_resource(DistrictPortraits {
        dir,
        stops,
        at: 0,
        settle: 0,
        started: false,
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    portraits: Option<ResMut<DistrictPortraits>>,
    mut facility: ResMut<FacilityState>,
    mut mode: ResMut<LabViewMode>,
    mut plan_cameras: Query<&mut Camera, (With<Camera2d>, Without<FacilityCamera>)>,
    mut facility_cameras: Query<&mut Camera, With<FacilityCamera>>,
    facility_camera_ids: Query<Entity, With<FacilityCamera>>,
    mut status: Query<&mut Visibility, With<FacilityStatus>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut portraits) = portraits else {
        return;
    };
    if !portraits.started {
        portraits.started = true;
        std::fs::create_dir_all(&portraits.dir).expect("portrait dir must be creatable");
        *mode = LabViewMode::Facility3d;
        for mut camera in &mut plan_cameras {
            camera.is_active = false;
        }
        for mut camera in &mut facility_cameras {
            camera.is_active = true;
        }
        for mut visibility in &mut status {
            *visibility = Visibility::Hidden;
        }
        return;
    }
    if portraits.at >= portraits.stops.len() {
        // Screenshots are written by an observer a frame or more after the
        // request, so quitting the moment the last one is *asked for* loses it
        // to a closed channel. The frame that went missing this way was the
        // only one of four standing in the archetype under review.
        if portraits.settle < DRAIN {
            portraits.settle += 1;
            return;
        }
        exit.write(AppExit::Success);
        return;
    }

    let (register, cell, yaw, back) = portraits.stops[portraits.at];
    // Stand back from the medoid rather than on it. The medoid is a district's
    // most central cell, which for a district made of screens or stubs is quite
    // often solid - and a camera inside geometry photographs the inside of a
    // brush, which is black and looks exactly like a district being too dark.
    let forward = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
    let back = std::env::var("OBSERVED2_HEX_PORTRAIT_BACK")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .unwrap_or(back);
    facility.fly_position = Vec3::from_array(hex_origin(cell)) + Vec3::Y * EYE - forward * back;
    facility.fly_yaw = yaw;
    // Level. Every daydream scene was composed from a standing eye looking at
    // the far end of the room, and a tilt would be the comparison's thumb on
    // the scale.
    facility.fly_pitch = 0.0;
    facility.stream_focus = cell;

    let palette = observed_style::architecture(register);
    commands.insert_resource(GlobalAmbientLight {
        color: palette.ambient_color,
        brightness: palette.ambient_brightness,
        ..default()
    });
    for camera in &facility_camera_ids {
        commands.entity(camera).insert(DistanceFog {
            color: palette.fog_color,
            falloff: FogFalloff::Linear {
                start: palette.fog_start,
                end: palette.fog_end,
            },
            ..default()
        });
    }

    let settle_for = if portraits.at == 0 { WARMUP } else { SETTLE };
    if portraits.settle < settle_for {
        portraits.settle += 1;
        return;
    }
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!(
            "{}/wfc_{}_{}.png",
            portraits.dir,
            register.slug(),
            portraits.at % SAMPLES
        )));
    portraits.settle = 0;
    portraits.at += 1;
}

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

use bevy::app::AppExit;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use observed_content::ArchitectureRegister;
use observed_facility::hex_wfc::HexWfcWorld;
use observed_hex::{HexCoord, hex_origin, travel_distance};
use observed_match::hex_wfc::{HexMatchConfig, HexWfcMatch};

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
const STAND_BACK: f32 = 5.0;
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
    stops: Vec<(ArchitectureRegister, HexCoord, f32)>,
    at: usize,
    settle: u32,
    started: bool,
}

/// The direction from `cell` with the most same-register cells in a straight
/// line, as a yaw. A district's longest run is the only axis it has.
fn longest_run(world: &HexWfcWorld, cell: HexCoord, register: ArchitectureRegister) -> f32 {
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
    let here = Vec3::from_array(hex_origin(cell));
    let mut best = (0usize, 0.0f32);
    for delta in DELTA {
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
        if run >= best.0
            && let Some(next) = step(cell, delta, 1)
        {
            let to = Vec3::from_array(hex_origin(next));
            let d = to - here;
            best = (run, d.x.atan2(-d.z));
        }
    }
    best.1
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

    let mut stops: Vec<(ArchitectureRegister, HexCoord, f32)> = Vec::new();
    for register in ArchitectureRegister::ALL {
        let Some(anchor) = medoid(&game.facility, register) else {
            continue;
        };
        // The medoid, then cells spread across the district by travel distance
        // from it, so a sheet shows what the district actually builds rather
        // than one lucky or unlucky cell.
        let mut cells: Vec<HexCoord> = game
            .facility
            .architecture
            .iter()
            .filter(|(_, r)| **r == register)
            .map(|(cell, _)| *cell)
            .collect();
        cells.sort_by_key(|cell| travel_distance(anchor, *cell));
        for index in 0..SAMPLES {
            let pick = index * cells.len() / SAMPLES;
            let Some(cell) = cells.get(pick).copied() else {
                continue;
            };
            stops.push((register, cell, longest_run(&game.facility, cell, register)));
        }
    }

    facility.rebuild(&game.facility);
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
        exit.write(AppExit::Success);
        return;
    }

    let (register, cell, yaw) = portraits.stops[portraits.at];
    // Stand back from the medoid rather than on it. The medoid is a district's
    // most central cell, which for a district made of screens or stubs is quite
    // often solid - and a camera inside geometry photographs the inside of a
    // brush, which is black and looks exactly like a district being too dark.
    let forward = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
    facility.fly_position =
        Vec3::from_array(hex_origin(cell)) + Vec3::Y * EYE - forward * STAND_BACK;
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

    if portraits.settle < SETTLE {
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

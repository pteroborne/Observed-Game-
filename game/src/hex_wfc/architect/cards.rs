//! The hand's art: each card is a miniature of the tile it will build.
//!
//! As `architect_lab` draws its hand: every card has its own camera, rendering into an
//! image the card shows, at the board's isometric pitch and under the board's key light.
//! A tile card shows the real authored tile - the same hulls, cut away the same way, that
//! the board's ghost and the built room will have - in its district's concrete, with its
//! doorways where the card puts them. The card picked up turns with the desk's rotation,
//! so the tile in hand is the tile that will be played. A door card shows a door frame.
//!
//! Each card's scene is built far from the facility and from the board, on a render
//! layer of its own, and rebuilt only when the card or its rotation changes.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use observed_hex::{HexFace, hex_origin};
use observed_match::ascent::sim::{Card, CardKind, District};
use observed_style::architect::{Role, color};

use super::ArchitectDesk;
use super::building;
use super::pick;
use super::weaves::Weaves;
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// Cards a hand can hold: five, and a sixth for a team that has claimed a station
/// (`observed_match::ascent::sim::wonders`).
pub(super) const HAND: usize = 6;
/// The render layer of the first card; the others follow it.
pub(super) const FIRST_CARD_LAYER: usize = 5;
/// The card image, in pixels: twice what it is shown at, for crisp edges.
const IMAGE: UVec2 = UVec2::new(260, 176);
/// Metres per image pixel for a tile, and for the smaller door frame.
const TILE_SCALE: f32 = 0.092;
const DOOR_SCALE: f32 = 0.04;
/// A stair stands two floors tall.
const STAIR_SCALE: f32 = 0.13;
/// A cistern spans three contiguous hexes.
const WONDER_SCALE: f32 = 0.14;

/// Every card layer, for the light that lights them.
pub(super) fn layers() -> impl Iterator<Item = usize> {
    FIRST_CARD_LAYER..FIRST_CARD_LAYER + HAND
}

/// Where card `slot`'s miniature is built.
fn origin(slot: usize) -> Vec3 {
    #[allow(clippy::cast_precision_loss)]
    Vec3::new(-20_000.0 - slot as f32 * 100.0, 0.0, 0.0)
}

#[derive(Component)]
pub(super) struct CardCamera(usize);

#[derive(Component)]
pub(super) struct CardModel(pub(super) usize);

/// The card images, what each last showed, and each card's spin into a new turn: when it
/// began, in app seconds, and by how many sixths.
#[derive(Resource)]
pub(super) struct CardArt {
    pub images: [Handle<Image>; HAND],
    pub(super) shown: [Option<(Card, u8, bool)>; HAND],
    pub(super) spins: [Option<(f32, i8)>; HAND],
    /// The floor in view when they were drawn: a card for any floor shows its tile as it
    /// would be built on the floor in view, in that floor's dress.
    pub(super) floor: Option<u8>,
}

pub(super) fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    art: Option<Res<CardArt>>,
) {
    if art.is_some() {
        return;
    }
    let images = std::array::from_fn(|slot| {
        let image = images.add(Image::new_target_texture(
            IMAGE.x,
            IMAGE.y,
            TextureFormat::Rgba8Unorm,
            Some(TextureFormat::Rgba8UnormSrgb),
        ));
        let rotation = pick::rotation();
        #[allow(clippy::cast_possible_wrap)]
        let order = -(slot as isize) - 10;
        commands.spawn((
            CardCamera(slot),
            DespawnOnExit(GameState::HexWfc),
            Camera3d::default(),
            Camera {
                order,
                // Clear, so the tile stands on the card itself, lifted or not.
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Projection::Orthographic(OrthographicProjection {
                scale: TILE_SCALE,
                ..OrthographicProjection::default_3d()
            }),
            AmbientLight {
                color: color(Role::Text),
                brightness: 360.0,
                ..default()
            },
            RenderLayers::layer(FIRST_CARD_LAYER + slot),
            Transform::from_translation(origin(slot) + Vec3::Y * 1.5 + rotation * Vec3::Z * 200.0)
                .with_rotation(rotation),
            Name::new(format!("Architect card {} camera", slot + 1)),
        ));
        image
    });
    commands.insert_resource(CardArt {
        images,
        shown: [None; HAND],
        spins: [None; HAND],
        floor: None,
    });
}

/// What the miniatures are built from.
type CardAssets<'w> = (
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
    ResMut<'w, Assets<Image>>,
    ResMut<'w, Weaves>,
);

/// Rebuild the miniature of every card that has changed, or turned.
pub(super) fn sync(
    mut commands: Commands,
    (time, desk): (Res<Time>, Res<ArchitectDesk>),
    runtime: Res<HexWfcRuntime>,
    mut art: ResMut<CardArt>,
    assets: CardAssets,
    mut cameras: Query<(&CardCamera, &mut Projection)>,
    models: Query<(Entity, &CardModel)>,
) {
    let (mut meshes, mut materials, mut images, mut weaves) = assets;
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    if art.floor != Some(desk.floor) {
        art.floor = Some(desk.floor);
        art.shown = [None; HAND];
    }
    let here = District::for_floor(desk.floor, ascent.rules().world.config.levels);
    for slot in 0..HAND {
        // A card in hand shows its tile as dealt; the one picked up, as it would be played.
        let lifted = desk.selected == Some(slot);
        let wanted = hand.deck.hand.get(slot).map(|&card| {
            let rotation = if lifted { desk.rotation } else { 0 };
            (card, rotation, lifted)
        });
        if art.shown[slot] == wanted {
            continue;
        }
        // The tile picked up, turned: its new model starts where the old one stood and
        // spins into the new turn (`spin`).
        art.spins[slot] = match (art.shown[slot], wanted) {
            (Some((was, from, true)), Some((card, to, true)))
                if was.id == card.id && matches!(card.kind, CardKind::Tile(_)) =>
            {
                let step = (i16::from(to) - i16::from(from)).rem_euclid(6);
                let sixths = if step > 3 { step - 6 } else { step };
                i8::try_from(sixths)
                    .ok()
                    .map(|sixths| (time.elapsed_secs(), sixths))
            }
            _ => None,
        };
        art.shown[slot] = wanted;
        for (entity, model) in &models {
            if model.0 == slot {
                commands.entity(entity).despawn();
            }
        }
        let Some((card, rotation, _)) = wanted else {
            continue;
        };
        for (camera, mut projection) in &mut cameras {
            if camera.0 == slot
                && let Projection::Orthographic(ortho) = &mut *projection
            {
                ortho.scale = match card.kind {
                    CardKind::Tile(_) => TILE_SCALE,
                    CardKind::Stair => STAIR_SCALE,
                    CardKind::Cistern
                    | CardKind::Chargeworks
                    | CardKind::ArchiveWell
                    | CardKind::LastPromenade
                    | CardKind::JadeNave
                    | CardKind::SwitchingConcourse
                    | CardKind::RainCourt => WONDER_SCALE,
                    CardKind::Door
                    | CardKind::Station
                    | CardKind::Directive
                    | CardKind::Sensor
                    | CardKind::Surge => DOOR_SCALE,
                };
            }
        }
        let layer = RenderLayers::layer(FIRST_CARD_LAYER + slot);
        let at = origin(slot);
        let mut spawn = |mesh: Mesh, material: Handle<StandardMaterial>, transform: Transform| {
            commands.spawn((
                CardModel(slot),
                super::card_spin::ModelBase {
                    rest: transform,
                    pivot: at,
                },
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                transform,
                layer.clone(),
            ));
        };
        match card.kind {
            CardKind::Tile(_)
            | CardKind::Stair
            | CardKind::Cistern
            | CardKind::Chargeworks
            | CardKind::ArchiveWell
            | CardKind::LastPromenade
            | CardKind::JadeNave
            | CardKind::SwitchingConcourse
            | CardKind::RainCourt => {
                let register = match card.kind {
                    CardKind::Tile(_) | CardKind::Stair => here,
                    _ => card.district.unwrap_or(here),
                }
                .register();
                let physical = &runtime.match_state;
                // The tile as the corpus builds it in this district: projected at a cell
                // of the district - with a floor above it, for a stair - and moved from
                // there to the card.
                let Some((cell, pieces)) =
                    building::preview_by(physical, card.kind, register, rotation)
                else {
                    continue;
                };
                // Centre the entire wonder on its thumbnail, including doorway bars.
                let center = if matches!(
                    card.kind,
                    CardKind::Cistern
                        | CardKind::Chargeworks
                        | CardKind::ArchiveWell
                        | CardKind::LastPromenade
                        | CardKind::JadeNave
                        | CardKind::SwitchingConcourse
                        | CardKind::RainCourt
                ) {
                    let cells: std::collections::BTreeSet<_> =
                        pieces.iter().map(|p| p.source_cell).collect();
                    cells
                        .iter()
                        .map(|&c| Vec3::from_array(hex_origin(c)))
                        .sum::<Vec3>()
                        / cells.len() as f32
                        - Vec3::from_array(hex_origin(cell))
                } else {
                    Vec3::ZERO
                };
                // A stair sits half a floor low, so both of its floors are on the card.
                let drop = if card.kind == CardKind::Stair {
                    Vec3::Y * observed_hex::TILE_LEVEL_HEIGHT * 0.5
                } else {
                    Vec3::ZERO
                };
                let moved = Transform::from_translation(
                    at - Vec3::from_array(hex_origin(cell)) - drop - center,
                );
                for floor in [true, false] {
                    if let Some(mesh) = building::cutaway_mesh(&pieces, floor, building::bearing())
                    {
                        let material = materials.add(building::tile_material(
                            register,
                            floor,
                            &mut weaves,
                            &mut images,
                        ));
                        spawn(mesh, material, moved);
                    }
                }
                // At this size the doorways read by their thresholds, not by gaps in cut
                // walls: a bar on each, amber on the card in hand. A stair's way in is at
                // its foot and its way out a floor above.
                let threshold = materials.add(StandardMaterial {
                    base_color: color(if lifted {
                        Role::Selected
                    } else {
                        Role::Observer
                    }),
                    unlit: true,
                    ..default()
                });
                let bars: Vec<(HexFace, Vec3)> = match card.kind {
                    CardKind::Tile(shape) => HexFace::LATERAL
                        .into_iter()
                        .filter(|face| shape.doors(rotation) & (1 << face.index()) != 0)
                        .map(|face| (face, Vec3::ZERO))
                        .collect(),
                    CardKind::Cistern
                    | CardKind::Chargeworks
                    | CardKind::ArchiveWell
                    | CardKind::LastPromenade
                    | CardKind::JadeNave
                    | CardKind::SwitchingConcourse
                    | CardKind::RainCourt => {
                        let mut bars = Vec::new();
                        if let Some(placements) = if card.kind == CardKind::Cistern {
                            observed_facility::hex_wfc::authored_cistern_room(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else if card.kind == CardKind::LastPromenade {
                            observed_facility::hex_wfc::authored_last_promenade(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else if card.kind == CardKind::JadeNave {
                            observed_facility::hex_wfc::authored_jade_nave(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else if card.kind == CardKind::SwitchingConcourse {
                            observed_facility::hex_wfc::authored_switching_concourse(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else if card.kind == CardKind::RainCourt {
                            observed_facility::hex_wfc::authored_rain_court(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else if card.kind == CardKind::ArchiveWell {
                            observed_facility::hex_wfc::authored_archive_well(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } else {
                            observed_facility::hex_wfc::authored_chargeworks(
                                physical.facility.config,
                                cell,
                                rotation,
                            )
                        } {
                            for p in placements {
                                let cell_offset = Vec3::from_array(hex_origin(p.coord))
                                    - Vec3::from_array(hex_origin(cell));
                                for face in HexFace::LATERAL {
                                    if p.ports().port(face) == observed_hex::PortClass::Door {
                                        bars.push((face, cell_offset));
                                    }
                                }
                            }
                        }
                        bars
                    }
                    _ => {
                        let (heading, turn, exit) =
                            observed_facility::hex_wfc::stair_shape(rotation);
                        let exit_face = exit.apply(turn.apply(heading));
                        let landing_offset = observed_facility::hex_wfc::authored_climb_shaped(
                            physical.facility.config,
                            cell,
                            heading,
                            turn,
                            exit,
                        )
                        .map(|placements| {
                            let landing = placements[3].coord;
                            Vec3::from_array(hex_origin(landing))
                                - Vec3::from_array(hex_origin(cell))
                        })
                        .unwrap_or(Vec3::Y * observed_hex::TILE_LEVEL_HEIGHT);
                        vec![
                            (heading.opposite(), Vec3::ZERO),
                            (exit_face, landing_offset),
                        ]
                    }
                };
                for (face, offset) in bars {
                    let mut bar = threshold_bar(face);
                    bar.translation += at - drop - center + offset;
                    spawn(Cuboid::new(1.0, 1.0, 1.0).into(), threshold.clone(), bar);
                }
            }
            // The Rogue's orders, in the Guardian's red: a pyramid over the ring it is sent
            // to, and the sensor's eye in its ring.
            CardKind::Directive | CardKind::Sensor | CardKind::Surge => {
                let material = materials.add(StandardMaterial {
                    base_color: color(Role::Guardian),
                    unlit: true,
                    ..default()
                });
                let ring = Transform::from_translation(at + Vec3::Y * 0.2)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 * 0.35));
                if card.kind == CardKind::Directive {
                    spawn(
                        Cone::new(1.1, 2.0).mesh().resolution(4).build(),
                        material.clone(),
                        Transform::from_translation(at + Vec3::Y * 1.9),
                    );
                    spawn(Torus::new(1.3, 1.5).into(), material, ring);
                } else if card.kind == CardKind::Sensor {
                    let eye = Transform::from_translation(at + Vec3::Y * 1.6);
                    spawn(
                        Sphere::new(0.8).mesh().ico(0).expect("an icosahedron"),
                        material.clone(),
                        eye,
                    );
                    spawn(
                        Torus::new(1.3, 1.45).into(),
                        material,
                        eye.with_rotation(Quat::from_rotation_x(0.4)),
                    );
                } else {
                    // Two crossed rings make the pressure wave distinct from the
                    // directive pyramid and the sensor eye in a five-card hand.
                    for turn in [0.0, std::f32::consts::FRAC_PI_2] {
                        spawn(
                            Torus::new(1.1, 1.4).into(),
                            material.clone(),
                            ring.with_rotation(Quat::from_rotation_y(turn) * ring.rotation),
                        );
                    }
                }
            }
            CardKind::Door => {
                let material = materials.add(StandardMaterial {
                    base_color: color(Role::Fixture),
                    unlit: true,
                    ..default()
                });
                for part in door_frame(HexFace::LATERAL[usize::from(rotation % 6)]) {
                    spawn(
                        Cuboid::new(1.0, 1.0, 1.0).into(),
                        material.clone(),
                        Transform {
                            translation: at + part.translation,
                            ..part
                        },
                    );
                }
            }
            CardKind::Station => {
                let hardware = materials.add(StandardMaterial {
                    base_color: color(Role::Fixture),
                    unlit: true,
                    ..default()
                });
                let charge = materials.add(StandardMaterial {
                    base_color: color(if lifted {
                        Role::Selected
                    } else {
                        Role::Observer
                    }),
                    unlit: true,
                    ..default()
                });
                spawn(
                    Cylinder::new(1.2, 0.35).into(),
                    hardware.clone(),
                    Transform::from_translation(at + Vec3::Y * 0.18),
                );
                spawn(
                    Cylinder::new(0.32, 1.25).into(),
                    charge.clone(),
                    Transform::from_translation(at + Vec3::Y * 0.8),
                );
                spawn(
                    Torus::new(0.65, 0.78).into(),
                    charge,
                    Transform::from_translation(at + Vec3::Y * 1.4),
                );
                for corner in 0..3u8 {
                    let angle = (f32::from(corner) * 120.0 + 30.0).to_radians();
                    spawn(
                        Cylinder::new(0.09, 1.15).into(),
                        hardware.clone(),
                        Transform::from_translation(
                            at + Vec3::new(0.8 * angle.cos(), 0.72, 0.8 * angle.sin()),
                        ),
                    );
                }
            }
        }
    }
}

/// A bar lying on the floor across the doorway on `face`, at the edge of the tile.
fn threshold_bar(face: HexFace) -> Transform {
    let angle = pick::face_angle(face);
    let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
    Transform::from_translation(outward * 6.4 + Vec3::Y * (pick::deck(0) + 0.1))
        .with_rotation(Quat::from_rotation_y(-angle))
        .with_scale(Vec3::new(1.2, 0.25, 4.2))
}

/// A door frame standing across the doorway on `face`: two posts and a lintel.
fn door_frame(face: HexFace) -> [Transform; 3] {
    let angle = pick::face_angle(face);
    let across = Quat::from_rotation_y(-angle);
    let side = across * Vec3::Z * 1.4;
    let post = |at: Vec3| {
        Transform::from_translation(at + Vec3::Y * 1.3)
            .with_rotation(across)
            .with_scale(Vec3::new(0.35, 2.6, 0.35))
    };
    [
        post(side),
        post(-side),
        Transform::from_translation(Vec3::Y * 2.75)
            .with_rotation(across)
            .with_scale(Vec3::new(0.35, 0.35, 3.15)),
    ]
}

#[cfg(test)]
mod tests {

    /// The desk holds every card a hand can: the dealt hand, and the card a claimed
    /// station adds to it. With five slots that sixth card was dealt and never shown.
    #[test]
    fn the_desk_holds_a_hand_grown_by_a_station() {
        assert_eq!(HAND, observed_match::ascent::sim::HAND_SIZE + 1);
    }

    use super::*;

    #[test]
    fn each_card_has_a_layer_of_its_own_clear_of_the_board_and_the_climb() {
        let layers: Vec<usize> = layers().collect();
        assert_eq!(layers.len(), HAND);
        assert!(!layers.contains(&super::super::board::BOARD_LAYER));
        assert!(!layers.contains(&super::super::stack::STACK_LAYER));
        // The world, the portal preview and the survivor map.
        assert!(layers.iter().all(|&layer| layer > 2));
    }

    #[test]
    fn the_door_frame_stands_across_its_doorway() {
        for face in HexFace::LATERAL {
            let [left, right, _] = door_frame(face);
            let angle = pick::face_angle(face);
            let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
            let span = left.translation - right.translation;
            assert!(span.dot(outward).abs() < 1e-4, "{face:?}");
            assert!(span.length() > 2.0, "{face:?}");
        }
    }
}

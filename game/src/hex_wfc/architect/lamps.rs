//! The lamps: every practical the floor's tiles were authored with, lit on the board.
//!
//! The 2026-10-15 playtest asked for tiles in more detail at a closer zoom. The light a
//! room was built with is its most telling detail, and it is in the geometry already
//! (`HexWfcGeometrySnapshot::lights`): each lamp is a bulb, held under the cut walls, and
//! a pool of its light on the floor below, in its district's colour. A floor that has lost
//! its power is dark: its bulbs grey, no pools. So the board shows power the way the
//! building does, by its lamps.

use std::hash::{Hash, Hasher};

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use super::ArchitectDesk;
use super::board::BOARD_LAYER;
use super::pick::{self, BOARD_ORIGIN};
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How high over its deck a bulb hangs at most: under the walls' cut (`cutaway`).
const BULB_CEILING: f32 = 2.3;
const BULB_RADIUS: f32 = 0.32;
/// A pool of light's radius on the floor, and how strong it is.
const POOL_RADIUS: f32 = 2.2;
const POOL_ALPHA: f32 = 0.16;

#[derive(Component)]
pub(super) struct Lamp;

/// What the lamps were last drawn for.
#[derive(Resource, Default)]
pub(super) struct Lamps {
    signature: u64,
    meshes: Option<(Handle<Mesh>, Handle<Mesh>)>,
}

/// Light the floor in view's lamps, when the floor, its geometry or its power changes.
pub(super) fn draw(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut lamps: ResMut<Lamps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lit: Query<Entity, With<Lamp>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let rules = ascent.rules();
    let Some(knowledge) = desk.knowledge(rules) else {
        return;
    };
    let physical = &runtime.match_state;
    let floor = desk.floor;
    let powered = rules.economy.is_powered(floor);
    let mut hasher = std::hash::DefaultHasher::new();
    (floor, physical.geometry.generation, powered).hash(&mut hasher);
    let signature = hasher.finish();
    if signature == lamps.signature {
        return;
    }
    lamps.signature = signature;
    for entity in &lit {
        commands.entity(entity).despawn();
    }
    let (bulb, pool) = lamps
        .meshes
        .get_or_insert_with(|| {
            (
                meshes.add(Sphere::new(BULB_RADIUS)),
                meshes.add(Cylinder::new(POOL_RADIUS, 0.02)),
            )
        })
        .clone();
    let layer = RenderLayers::layer(BOARD_LAYER);
    let deck = pick::deck(floor);
    let mut glass = std::collections::HashMap::new();
    for light in physical
        .geometry
        .lights
        .iter()
        .filter(|light| light.source_cell.level == floor)
        .filter(|light| knowledge.cells.contains_key(&light.source_cell))
    {
        let colour = physical
            .facility
            .architecture
            .get(&light.source_cell)
            .map_or(Color::srgb(1.0, 0.85, 0.6), |&register| {
                observed_style::district(observed_style::district_for_architecture(register))
                    .light_color
            });
        let key = format!("{colour:?}");
        let (bulb_glass, pool_glass) = glass
            .entry(key)
            .or_insert_with(|| {
                (
                    materials.add(StandardMaterial {
                        base_color: if powered {
                            colour
                        } else {
                            Color::srgb(0.25, 0.27, 0.3)
                        },
                        unlit: true,
                        ..default()
                    }),
                    materials.add(StandardMaterial {
                        base_color: colour.with_alpha(POOL_ALPHA),
                        alpha_mode: AlphaMode::Add,
                        unlit: true,
                        ..default()
                    }),
                )
            })
            .clone();
        let at = light.position;
        let hang =
            (at.y - f32::from(floor) * observed_hex::TILE_LEVEL_HEIGHT).clamp(0.6, BULB_CEILING);
        commands.spawn((
            Lamp,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(bulb.clone()),
            MeshMaterial3d(bulb_glass),
            Transform::from_translation(BOARD_ORIGIN + Vec3::new(at.x, deck + hang, at.z)),
            layer.clone(),
        ));
        if powered {
            commands.spawn((
                Lamp,
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(pool.clone()),
                MeshMaterial3d(pool_glass),
                Transform::from_translation(BOARD_ORIGIN + Vec3::new(at.x, deck + 0.08, at.z)),
                layer.clone(),
            ));
        }
    }
}

//! The board's paths: each tile's shape drawn on it as a road, the way a board game's
//! road tiles show theirs.
//!
//! The 2026-10-13 playtest found the board "a little too washed out" to tell what a tile
//! is: the real hulls, cut away and shaded, read as rooms, not as pieces. So every hall and
//! room on the floor in view carries a flat ribbon from its centre out through each doorway
//! the rules join it by,
//! the same shape its card shows, and a dark edge, so neighbours read as separate pieces
//! laid side by side. A route is then a road you can follow by eye, and where it stops.
//!
//! Coloured by who laid it: the desk's own team in its Observers' cyan, a rival amber, the
//! Rogue red, and what the building came with (the ring road, the hub) light grey. On a
//! plan nobody has walked, the building's own roads are the blueprint's ink, thin, so a
//! floor ahead reads as a drawing and not a mesh of roads.

use std::hash::{Hash, Hasher};

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_facility::hex_wfc::HexArchetype;
use observed_hex::{HexCoord, HexFace, hex_origin};
use observed_match::ascent::sim::{ArchitectLab, TeamId};
use observed_style::architect::{Role, plan};

use super::ArchitectDesk;
use super::board::{BOARD_LAYER, signal};
use super::pick::{self, BOARD_ORIGIN, CELL_RADIUS};
use crate::GameState;
use crate::hex_wfc::equipment::hex_ring;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How wide a road is, and how high over the deck it is laid: under the doorway's width,
/// above the floor's surface.
const WIDTH: f32 = 2.6;
const RISE: f32 = 0.2;
const THICKNESS: f32 = 0.12;
/// A blueprint's road, as a share of a walked one's width.
const INK: f32 = 0.35;

#[derive(Component)]
pub(super) struct PathMark;

/// What was last drawn, and the meshes it is drawn with.
#[derive(Resource, Default)]
pub(super) struct Paths {
    signature: u64,
    meshes: Option<(Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>,
}

/// Who laid a hall, as its road's colour on the desk of `team` (`None` at the Rogue
/// board).
#[must_use]
pub(super) fn laid_by(rules: &ArchitectLab, cell: HexCoord, team: Option<TeamId>) -> Role {
    if rules.rogue_tiles.contains(&cell) {
        return Role::Guardian;
    }
    match rules.built_at.get(&cell) {
        Some(&(owner, _)) if Some(owner) == team => Role::Observer,
        Some(_) => Role::Selected,
        None => Role::Muted,
    }
}

pub(super) fn draw(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut paths: ResMut<Paths>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    drawn: Query<Entity, With<PathMark>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let rules = ascent.rules();
    let Some(knowledge) = desk.knowledge(rules) else {
        return;
    };
    let floor = desk.floor;
    let team = (!desk.rogue).then_some(desk.team);
    let roads: Vec<(HexCoord, u8, Role, bool)> = knowledge
        .cells
        .iter()
        .filter(|(cell, _)| cell.level == floor)
        .filter_map(|(&cell, known)| {
            let placement = desk.believed(cell, Some(known))?;
            // Halls, and rooms too: a wonder's three cells joined inside it and out through
            // its doorways, so whether a route goes through one reads off the board (the
            // 2026-10-14 playtest could not tell). A stair is the flag's to mark.
            let drawn = !matches!(
                placement.archetype,
                HexArchetype::Void | HexArchetype::Climb { .. }
            );
            let role = laid_by(rules, cell, team);
            let inked = role == Role::Muted
                && !knowledge.visible_cells.contains(&cell)
                && !knowledge.discovered_cells.contains(&cell)
                && !desk.built.contains_key(&cell);
            (placement.space.built() && drawn && placement.doors != 0).then_some((
                cell,
                placement.doors,
                role,
                inked,
            ))
        })
        .collect();
    let mut hasher = std::hash::DefaultHasher::new();
    (floor, &roads).hash(&mut hasher);
    let signature = hasher.finish();
    if signature == paths.signature {
        return;
    }
    paths.signature = signature;
    for entity in &drawn {
        commands.entity(entity).despawn();
    }

    let (ribbon, knot, edge) = paths
        .meshes
        .get_or_insert_with(|| {
            (
                meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
                meshes.add(Cylinder::new(1.0, 1.0)),
                meshes.add(hex_ring(CELL_RADIUS - 0.05, CELL_RADIUS - 0.55, 0.0, 0.25)),
            )
        })
        .clone();
    let layer = RenderLayers::layer(BOARD_LAYER);
    let grid = rules.world.config.grid();
    let on_deck = |cell: HexCoord, rise: f32| {
        let at = hex_origin(cell);
        BOARD_ORIGIN + Vec3::new(at[0], pick::deck(cell.level) + rise, at[2])
    };
    let mut paint = std::collections::HashMap::new();
    let ink = materials.add(StandardMaterial {
        base_color: plan(false),
        unlit: true,
        ..default()
    });
    // `None` is the blueprint's ink.
    let mut spawn =
        |commands: &mut Commands, mesh: &Handle<Mesh>, role: Option<Role>, at: Transform| {
            let material = role.map_or_else(
                || ink.clone(),
                |role| {
                    paint
                        .entry(role)
                        .or_insert_with(|| materials.add(signal(role)))
                        .clone()
                },
            );
            commands.spawn((
                PathMark,
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                at,
                layer.clone(),
            ));
        };
    for &(cell, doors, role, inked) in &roads {
        let centre = on_deck(cell, RISE + THICKNESS / 2.0);
        let (role, width) = if inked {
            (None, WIDTH * INK)
        } else {
            spawn(
                &mut commands,
                &edge,
                Some(Role::Background),
                Transform::from_translation(on_deck(cell, 0.05)),
            );
            (Some(role), WIDTH)
        };
        spawn(
            &mut commands,
            &knot,
            role,
            Transform::from_translation(centre).with_scale(Vec3::new(
                width / 2.0,
                THICKNESS,
                width / 2.0,
            )),
        );
        for face in HexFace::LATERAL {
            if doors & (1 << face.index()) == 0 {
                continue;
            }
            let Some(next) = grid.neighbor(cell, face) else {
                continue;
            };
            let doorway = (centre + on_deck(next, RISE + THICKNESS / 2.0)) / 2.0;
            let out = doorway - centre;
            spawn(
                &mut commands,
                &ribbon,
                role,
                Transform::from_translation(centre + out / 2.0)
                    .with_rotation(Quat::from_rotation_arc(Vec3::X, out.normalize()))
                    .with_scale(Vec3::new(out.length(), THICKNESS, width)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observed_match::ascent::sim::ArchitectMode;

    /// A road's colour says who laid it, from the desk looking at it: ours, a rival's,
    /// the Rogue's (even over a cell a team built first), or the building's own.
    #[test]
    fn a_road_is_coloured_by_who_laid_it() {
        let mut rules = ArchitectLab::for_mode(ArchitectMode::QuickClimb).expect("a lab");
        let cell = |q| HexCoord { q, r: 0, level: 0 };
        rules.built_at.insert(cell(1), (TeamId(0), 0));
        rules.built_at.insert(cell(2), (TeamId(1), 0));
        rules.built_at.insert(cell(3), (TeamId(0), 0));
        rules.rogue_tiles.insert(cell(3));
        let ours = Some(TeamId(0));
        assert_eq!(laid_by(&rules, cell(1), ours), Role::Observer);
        assert_eq!(laid_by(&rules, cell(2), ours), Role::Selected);
        assert_eq!(laid_by(&rules, cell(3), ours), Role::Guardian);
        assert_eq!(laid_by(&rules, cell(4), ours), Role::Muted);
        // At the Rogue's board nobody's road is its own, but its tiles are still red.
        assert_eq!(laid_by(&rules, cell(1), None), Role::Selected);
        assert_eq!(laid_by(&rules, cell(3), None), Role::Guardian);
    }
}

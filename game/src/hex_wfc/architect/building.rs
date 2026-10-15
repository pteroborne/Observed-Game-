//! The building on the Architect's board: the real authored tiles, as the team remembers
//! them.
//!
//! Drawn the way `architect_lab` draws its board, which is what makes that board read as a
//! place rather than a diagram: the actual hulls of each tile, ceilings dropped, the walls
//! nearest the camera taken away and the rest capped low, so every room is open to a
//! camera looking down at the isometric pitch; shaded in the architect palette
//! (`observed_style::architect::surface`), with the cut tops of walls dark so the floors
//! read first.
//!
//! **Territory and plan.** The desk draws from the blueprints (2026-10-10): every placed
//! cell, as it stands. Like the revealed and unrevealed rooms of a dungeon board game,
//! what the team has walked is painted - the district's concrete, rooms lifted and warmed
//! out of the halls that join them, clear where the team is looking now - and the rest of
//! the building is drawn as its plan, in drafting-paper blue. At the Rogue's board, or
//! before the first blueprint, a cell that has changed since the team saw it is projected
//! from the placement it remembers (`project_hypothetical_cell`).
//!
//! The floor in view is drawn alone, on its board on the table (`table`): the two floors
//! once drawn hazed beneath it showed through the table, and the climb is the side panel's
//! to show (`stack`), after the 2026-10-15 playtest found the board cluttered.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use observed_content::ArchitectureRegister;
use observed_facility::hex_wfc::HexPlacement;
use observed_hex::{HexCoord, TILE_LEVEL_HEIGHT, hex_origin};
use observed_match::hex_wfc::{HexPiecePart, HexStructurePiece, project_hypothetical_cell};
use observed_style::architect::{CUT_SURFACE_MULTIPLIER, Role, hazed, plan, room_floor, surface};
use observed_style::iso::{HullRegion, detent_bearing, hull_region};
use observed_traversal::{ColliderShape, ConvexRenderMesh};

use super::ArchitectDesk;
use super::board::BOARD_LAYER;
use super::feedback;
use super::pick;
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How many floors below the one in view are drawn, as context: none, as the board lies
/// on its table.
const CONTEXT_FLOORS: u8 = 0;
/// Walls are capped this high above their floor, and the near ones lower still, so a
/// room is open to the camera and its doorways still read.
const WALL_CAP: f32 = 2.6;
const NEAR_WALL_CAP: f32 = 1.5;
/// A plan's walls, as a share of a painted tile's: drawn, so its rooms and halls keep their
/// shape, but low, so the plan stays quieter than the territory the team has walked.
const PLAN_WALLS: f32 = 0.3;

/// How a cell is drawn: clear where the team is looking, dimmed where it has walked, as a
/// plan where only the blueprints know it, and hazed a floor or two below the one in view.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
enum Tone {
    Seen,
    Remembered,
    Plan,
    Below(u8),
}

impl Tone {
    /// The material a tile's floors (`floor`) or walls take in this tone, as the lab
    /// shades them: lit concrete in view, a room's floor warmer than a hall's, the same
    /// concrete dimmed where only remembered (dimmed rather than hazed, so its district's
    /// hue survives), the plan's blue where never walked, and a flat unlit silhouette in
    /// the context colour a floor or two below.
    fn material(self, register: ArchitectureRegister, floor: bool, room: bool) -> StandardMaterial {
        let concrete = if floor && room {
            room_floor(register)
        } else {
            surface(register, floor)
        };
        let lit = |base: Color, gain: f32| StandardMaterial {
            base_color: Color::LinearRgba(base.to_linear() * gain),
            perceptual_roughness: 0.9,
            ..default()
        };
        match self {
            Self::Seen => lit(concrete, 1.0),
            Self::Remembered => lit(concrete, 0.62),
            Self::Plan => lit(plan(floor), if room && floor { 1.9 } else { 1.0 }),
            Self::Below(depth) => StandardMaterial {
                base_color: hazed(
                    Role::Context,
                    if depth > 1 { 0.55 } else { 0.3 } - if floor { 0.0 } else { 0.12 },
                ),
                unlit: true,
                ..default()
            },
        }
    }
}

#[derive(Component)]
pub(super) struct BuiltCell;

/// What is drawn, so a cell is rebuilt only when what it should show changes.
#[derive(Resource, Default)]
pub(super) struct Building {
    /// Each room drawn: its entity, what it was drawn from, and the placement it shows.
    drawn: BTreeMap<HexCoord, (Entity, u64, HexPlacement)>,
    /// The Architect's own builds that have built in, by cell and tick, so each does once.
    celebrated: BTreeSet<(HexCoord, u64)>,
    materials: HashMap<(ArchitectureRegister, bool, bool, Tone), Handle<StandardMaterial>>,
    /// The live geometry's pieces by the cell that owns them, for one generation.
    index: Option<(u32, HashMap<HexCoord, Vec<usize>>)>,
}

pub(super) fn draw(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut building: ResMut<Building>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let rules = ascent.rules();
    let Some(knowledge) = desk.knowledge(rules) else {
        return;
    };
    let physical = &runtime.match_state;
    let generation = physical.geometry.generation;
    if building
        .index
        .as_ref()
        .is_none_or(|(at, _)| *at != generation)
    {
        let mut index: HashMap<HexCoord, Vec<usize>> = HashMap::new();
        for (i, piece) in physical.geometry.pieces.iter().enumerate() {
            index.entry(piece.source_cell).or_default().push(i);
        }
        building.index = Some((generation, index));
    }

    // What should be drawn, and how.
    let lowest = desk.floor.saturating_sub(CONTEXT_FLOORS);
    let mut wanted: BTreeMap<HexCoord, (Tone, HexPlacement)> = BTreeMap::new();
    // What the team knows, and what this Architect built where it does not - a stair's
    // head, on a floor nobody has reached yet.
    let unseen_builds = desk
        .built
        .keys()
        .filter(|cell| !knowledge.cells.contains_key(cell))
        .map(|&cell| (cell, None));
    let known = knowledge
        .cells
        .iter()
        .map(|(&cell, known)| (cell, Some(known)));
    for (cell, known) in known.chain(unseen_builds) {
        let Some(placement) = desk.believed(cell, known) else {
            continue;
        };
        if cell.level > desk.floor || cell.level < lowest || !placement.space.built() {
            continue;
        }
        let tone = if cell.level < desk.floor {
            Tone::Below(desk.floor - cell.level)
        } else if knowledge.visible_cells.contains(&cell) {
            Tone::Seen
        } else if knowledge.discovered_cells.contains(&cell) || desk.built.contains_key(&cell) {
            Tone::Remembered
        } else {
            Tone::Plan
        };
        // A room is drawn whole from its anchor, which owns all its pieces.
        let owner = physical
            .facility
            .blueprints
            .iter()
            .find(|blueprint| blueprint.cells.contains(&cell))
            .map_or(cell, |blueprint| blueprint.anchor);
        let entry = wanted.entry(owner).or_insert((tone, placement));
        entry.0 = entry.0.min(tone);
    }

    // Retire what should no longer be there.
    let gone: Vec<HexCoord> = building
        .drawn
        .keys()
        .filter(|cell| !wanted.contains_key(cell))
        .copied()
        .collect();
    for cell in gone {
        if let Some((entity, ..)) = building.drawn.remove(&cell) {
            commands.entity(entity).despawn();
        }
    }

    let bearing = bearing();
    let layer = RenderLayers::layer(BOARD_LAYER);
    for (cell, (tone, remembered)) in wanted {
        let current = physical.facility.placements.get(&cell).copied();
        let as_it_is = current == Some(remembered);
        let signature = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::hash::DefaultHasher::new();
            (
                tone,
                as_it_is,
                remembered.doors,
                remembered.archetype,
                remembered.space,
            )
                .hash(&mut hasher);
            if as_it_is {
                generation.hash(&mut hasher);
            }
            hasher.finish()
        };
        if building
            .drawn
            .get(&cell)
            .is_some_and(|(_, drawn, _)| *drawn == signature)
        {
            continue;
        }
        let before = building.drawn.remove(&cell).map(|(entity, _, before)| {
            commands.entity(entity).despawn();
            before
        });
        // Whether it builds in: only when what stands there has changed.
        let own = desk.built.get(&cell).copied();
        let glow = feedback::build_glow(
            own.map(|(placement, _)| placement),
            own.is_some_and(|(_, at)| building.celebrated.contains(&(cell, at))),
            before,
            remembered,
        );
        if glow == Some(Role::Selected)
            && let Some((_, at)) = own
        {
            building.celebrated.insert((cell, at));
        }
        let pieces: Vec<HexStructurePiece> = if as_it_is {
            building
                .index
                .as_ref()
                .and_then(|(_, index)| index.get(&cell))
                .map(|found| {
                    found
                        .iter()
                        .map(|&i| physical.geometry.pieces[i].clone())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            // Changed since the team saw it: draw what it remembers.
            project_hypothetical_cell(
                &physical.facility,
                cell,
                remembered,
                physical.content().cells(),
            )
            .unwrap_or_default()
        };
        let register = physical
            .facility
            .architecture
            .get(&cell)
            .copied()
            .unwrap_or(ArchitectureRegister::ALL[0]);
        let room = remembered.space == observed_facility::hex_wfc::HexSpace::Room;
        let root = commands
            .spawn((
                BuiltCell,
                DespawnOnExit(GameState::HexWfc),
                if glow.is_some() {
                    feedback::start()
                } else {
                    Transform::from_translation(pick::BOARD_ORIGIN)
                },
                Visibility::default(),
                layer.clone(),
            ))
            .id();
        let glow = glow.map(|role| (role, materials.add(feedback::glow_material(role))));
        let mut glows = Vec::new();
        for floor in [true, false] {
            let height = if tone == Tone::Plan { PLAN_WALLS } else { 1.0 };
            let Some(mesh) = capped_mesh(&pieces, floor, bearing, height) else {
                continue;
            };
            let material = building
                .materials
                .entry((register, floor, room, tone))
                .or_insert_with(|| materials.add(tone.material(register, floor, room)))
                .clone();
            let mesh = meshes.add(mesh);
            let child = commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    layer.clone(),
                ))
                .id();
            commands.entity(root).add_child(child);
            if let Some((_, glow)) = &glow {
                // The same room again, a hair proud of it, in light.
                let lit = commands
                    .spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(glow.clone()),
                        Transform::from_xyz(0.0, 0.02, 0.0),
                        layer.clone(),
                    ))
                    .id();
                commands.entity(root).add_child(lit);
                glows.push(lit);
            }
        }
        if let Some((role, glow)) = glow {
            commands.entity(root).insert(feedback::BuildIn {
                age: 0.0,
                glow,
                glows,
                own: role == Role::Selected,
            });
        }
        building.drawn.insert(cell, (root, signature, remembered));
    }
}

/// What a card of `kind` would build at `cell`, turned by `rotation`, as the corpus builds
/// it: a tile's hall, or a stair's foot and head. `None` for a door, or where the corpus
/// has no such cell - the board's ghost and the hand's miniatures both ask this.
#[must_use]
pub(super) fn built_by(
    physical: &observed_match::hex_wfc::HexWfcMatch,
    kind: observed_match::ascent::sim::CardKind,
    cell: HexCoord,
    rotation: u8,
) -> Option<Vec<HexStructurePiece>> {
    use observed_match::ascent::sim::CardKind;
    let placements = match kind {
        CardKind::Tile(shape) => {
            vec![observed_facility::hex_wfc::authored_hall(
                cell,
                shape.doors(rotation),
            )?]
        }
        CardKind::Stair => {
            let (heading, turn, exit) = observed_facility::hex_wfc::stair_shape(rotation);
            observed_facility::hex_wfc::authored_climb_shaped(
                physical.facility.config,
                cell,
                heading,
                turn,
                exit,
            )?
            .to_vec()
        }
        CardKind::Cistern => observed_facility::hex_wfc::authored_cistern_room(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::LastPromenade => observed_facility::hex_wfc::authored_last_promenade(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::JadeNave => observed_facility::hex_wfc::authored_jade_nave(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::SwitchingConcourse => observed_facility::hex_wfc::authored_switching_concourse(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::RainCourt => observed_facility::hex_wfc::authored_rain_court(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::ArchiveWell => observed_facility::hex_wfc::authored_archive_well(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::Chargeworks => observed_facility::hex_wfc::authored_chargeworks(
            physical.facility.config,
            cell,
            rotation,
        )?
        .to_vec(),
        CardKind::Door
        | CardKind::Station
        | CardKind::Directive
        | CardKind::Sensor
        | CardKind::Surge => return None,
    };
    observed_match::hex_wfc::project_hypothetical_cells(
        &physical.facility,
        &placements,
        physical.content().cells(),
    )
    .ok()
}

/// Find a district-matching anchor whose complete composition fits the preview.
/// Boundary-facing wonders and stairs must not inherit the district's first edge cell.
pub(super) fn preview_by(
    physical: &observed_match::hex_wfc::HexWfcMatch,
    kind: observed_match::ascent::sim::CardKind,
    register: ArchitectureRegister,
    rotation: u8,
) -> Option<(HexCoord, Vec<HexStructurePiece>)> {
    use observed_match::ascent::sim::CardKind;
    let top = physical.facility.config.levels.saturating_sub(1);
    physical
        .facility
        .architecture
        .iter()
        .filter(|(cell, found)| {
            **found == register && (kind != CardKind::Stair || cell.level < top)
        })
        .find_map(|(&cell, _)| {
            built_by(physical, kind, cell, rotation).map(|pieces| (cell, pieces))
        })
}

/// A tile's floors (`floor`) or walls in `register`'s concrete, lit, as a room in view.
#[must_use]
pub(super) fn tile_material(register: ArchitectureRegister, floor: bool) -> StandardMaterial {
    Tone::Seen.material(register, floor, false)
}

/// The bearing the board is looked at from, which decides which walls are cut away.
#[must_use]
pub(super) fn bearing() -> Vec2 {
    detent_bearing(0)
}

/// Forget everything drawn: a new floor, or a new match.
pub(super) fn clear(
    mut commands: Commands,
    mut building: ResMut<Building>,
    desk: Res<ArchitectDesk>,
    mut floor: Local<Option<u8>>,
) {
    if *floor == Some(desk.floor) {
        return;
    }
    *floor = Some(desk.floor);
    for (_, (entity, ..)) in std::mem::take(&mut building.drawn) {
        commands.entity(entity).despawn();
    }
}

/// One mesh of the floor hulls (`floor`) or of everything standing on them, cut away for
/// a camera on `bearing`: ceilings dropped, near walls dropped, the rest capped low, the
/// cut tops of walls dark.
pub(super) fn cutaway_mesh(
    pieces: &[HexStructurePiece],
    floor: bool,
    bearing: Vec2,
) -> Option<Mesh> {
    capped_mesh(pieces, floor, bearing, 1.0)
}

/// [`cutaway_mesh`], its walls capped `height` (0 to 1) of the usual height: a plan's
/// walls are linework, low enough that its floors read as one quiet field.
fn capped_mesh(
    pieces: &[HexStructurePiece],
    floor: bool,
    bearing: Vec2,
    height: f32,
) -> Option<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for piece in pieces {
        if !piece.part.drawn() || matches!(piece.part, HexPiecePart::Glazing) {
            continue;
        }
        let world = world_points(piece);
        if world.is_empty() {
            continue;
        }
        let centroid = world.iter().copied().sum::<Vec3>() / world.len() as f32;
        let Some(cell) = pick::cell_at_level(centroid, piece.source_cell.level) else {
            continue;
        };
        let origin = Vec3::from_array(hex_origin(cell));
        let base = f32::from(cell.level) * TILE_LEVEL_HEIGHT;
        let min_y = world.iter().map(|p| p.y).fold(f32::INFINITY, f32::min) - base;
        let max_y = world.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max) - base;
        let local = centroid - origin;
        // Raised wonder slabs are walking routes. Keep their real elevations in
        // cards and ghosts while removing overhead roof and canopy masses.
        let jade_route = piece
            .tile
            .as_ref()
            .is_some_and(|key| key.archetype == "jade_nave")
            && max_y > 0.51
            && max_y <= 3.9;
        let promenade_route = piece
            .tile
            .as_ref()
            .is_some_and(|key| key.archetype == "last_promenade")
            && max_y > 0.51
            && max_y <= 2.51;
        let region = if jade_route || promenade_route {
            HullRegion::Interior
        } else {
            hull_region(min_y, max_y, local)
        };
        let is_floor = matches!(region, HullRegion::Floor);
        if is_floor != floor || matches!(region, HullRegion::Ceiling) {
            continue;
        }
        let near = Vec2::new(local.x, local.z).dot(bearing) > 0.0;
        if matches!(region, HullRegion::Perimeter) && near {
            continue;
        }
        let cap = base + height * if near { NEAR_WALL_CAP } else { WALL_CAP };
        let capped: Vec<Vec3> = world
            .iter()
            .map(|p| {
                if is_floor || jade_route || promenade_route {
                    *p
                } else {
                    Vec3::new(p.x, p.y.min(cap), p.z)
                }
            })
            .collect();
        let Some(render) = ConvexRenderMesh::from_convex_hull(&capped) else {
            continue;
        };
        let first = u32::try_from(positions.len()).unwrap_or(u32::MAX);
        for (position, normal) in render.positions.iter().zip(&render.normals) {
            positions.push(*position);
            normals.push(*normal);
            colors.push(if !is_floor && normal[1] > 0.5 {
                CUT_SURFACE_MULTIPLIER
            } else {
                [1.0; 4]
            });
        }
        indices.extend(render.indices.iter().map(|i| i + first));
    }
    if indices.is_empty() {
        return None;
    }
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// A piece's hull corners in world space.
fn world_points(piece: &HexStructurePiece) -> Vec<Vec3> {
    let rotation = Quat::from_array(piece.rotation);
    let local: Vec<Vec3> = match &piece.shape {
        ColliderShape::ConvexHull { points } => points.clone(),
        ColliderShape::Cuboid { half } => (0..8u8)
            .map(|i| {
                Vec3::new(
                    if i & 1 == 0 { -half.x } else { half.x },
                    if i & 2 == 0 { -half.y } else { half.y },
                    if i & 4 == 0 { -half.z } else { half.z },
                )
            })
            .collect(),
    };
    local
        .into_iter()
        .map(|p| piece.center + rotation * p)
        .collect()
}

#[cfg(test)]
mod tests;

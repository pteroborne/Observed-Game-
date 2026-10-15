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

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_content::ArchitectureRegister;
use observed_facility::hex_wfc::HexPlacement;
use observed_hex::HexCoord;
use observed_match::hex_wfc::{HexStructurePiece, project_hypothetical_cell};
use observed_style::architect::{Role, hazed, plan};
use observed_style::board_theme::board_theme;
use observed_style::iso::detent_bearing;

use super::ArchitectDesk;
use super::board::BOARD_LAYER;
use super::feedback;
use super::pick;
use super::weaves::{Face, Weaves};
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How many floors below the one in view are drawn, as context: none, as the board lies
/// on its table.
const CONTEXT_FLOORS: u8 = 0;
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
    /// The material a tile's floors (`floor`) or walls take in this tone, in its floor's
    /// dress (`observed_style::board_theme`): lit, a room's floor warmer than a hall's, the
    /// floor laid with its weave and the walls faced with theirs (`texture`); the same
    /// dimmed where only remembered (dimmed rather than hazed, so the place's hue
    /// survives); the plan's blue, on its blueprint grid, where never walked; and a flat
    /// unlit silhouette in the context colour a floor or two below.
    fn material(
        self,
        register: ArchitectureRegister,
        floor: bool,
        room: bool,
        texture: Option<Handle<Image>>,
    ) -> StandardMaterial {
        let theme = board_theme(register);
        let dressed = match (floor, room) {
            (true, true) => theme.room,
            (true, false) => theme.hall,
            (false, _) => theme.wall,
        };
        let lit = |base: Color, gain: f32| StandardMaterial {
            base_color: Color::LinearRgba(base.to_linear() * gain),
            base_color_texture: texture.clone(),
            perceptual_roughness: 0.9,
            ..default()
        };
        match self {
            Self::Seen => lit(dressed, 1.0),
            Self::Remembered => lit(dressed, 0.62),
            Self::Plan => StandardMaterial {
                emissive: plan(true).to_linear() * PLAN_GLOW,
                ..lit(plan(floor), if room && floor { 1.9 } else { 1.0 })
            },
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

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut building: ResMut<Building>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut weaves: ResMut<Weaves>,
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
                .or_insert_with(|| {
                    let texture = match tone {
                        Tone::Plan if floor => Some(weaves.plan(&mut images)),
                        Tone::Seen | Tone::Remembered => Some(weaves.get(
                            register,
                            if floor { Face::Floor } else { Face::Wall },
                            &mut images,
                        )),
                        Tone::Plan | Tone::Below(_) => None,
                    };
                    materials.add(tone.material(register, floor, room, texture))
                })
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

/// A tile's floors (`floor`) or walls in `register`'s dress, lit, as a room in view.
#[must_use]
pub(super) fn tile_material(
    register: ArchitectureRegister,
    floor: bool,
    weaves: &mut Weaves,
    images: &mut Assets<Image>,
) -> StandardMaterial {
    let face = if floor { Face::Floor } else { Face::Wall };
    Tone::Seen.material(
        register,
        floor,
        false,
        Some(weaves.get(register, face, images)),
    )
}

/// How brightly the plan glows at the top of its shimmer.
const PLAN_GLOW: f32 = 0.6;

/// The plan shimmers: what nobody has walked is not yet committed
/// (`docs/district_fiction.md`), so it breathes, slowly, where the walked floors hold still.
pub(super) fn shimmer(
    time: Res<Time>,
    building: Res<Building>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let breath = 0.5 + 0.5 * (time.elapsed_secs() * 1.3).sin();
    for (&(_, floor, _, tone), handle) in &building.materials {
        if tone != Tone::Plan || !floor {
            continue;
        }
        if let Some(mut material) = materials.get_mut(handle) {
            material.emissive = plan(true).to_linear() * (PLAN_GLOW * breath);
        }
    }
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

#[cfg(test)]
use super::cutaway::world_points;
pub(super) use super::cutaway::{capped_mesh, cutaway_mesh};

#[cfg(test)]
mod tests;

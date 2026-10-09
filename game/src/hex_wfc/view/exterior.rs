//! The facility seen from outside: a light skin of every built cell's exterior, and
//! the keel under every cell that hangs.
//!
//! Presentation streams detailed cells within a few tens of metres of the body, which
//! was plenty while every face onto the outside was a wall and the fog closed in at
//! thirty metres. Open edges changed that: look out of a loggia and the building
//! beyond the streaming radius has to exist. This skin is that building, drawn from
//! the solved facility alone - a storey-high face wherever a cell is walled against
//! the outside, the slab and ceiling bands and a lit lip where it opens, a roof over
//! whatever has sky above it - and a cell's skin is hidden while its detailed
//! geometry is resident, so the two never draw over each other.
//!
//! Keels are the exception: nothing detailed hangs under a cell, so a keel is drawn
//! whether or not the cell above it is resident. Proven first-person in
//! `labs/vista_lab`.
use std::collections::{BTreeMap, BTreeSet};
mod authored;
mod skin;
pub(super) use skin::cell_skin;

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use observed_content::ArchitectureRegister;
use observed_facility::hex_wfc::exposure::{Overhang, exposure};
use observed_facility::hex_wfc::{HexCoord, HexFace, HexWfcWorld};
use observed_hex::{CORNERS, FLOOR_SLAB_TOP};
use observed_match::hex_wfc::RAILED_BELOW_LEVEL;

use super::assets::{HexWfcVisualAssets, MeshGroupKey};
use crate::GameState;

/// How far the skin stands outside the hex edge, so a detailed neighbour's own wall
/// never shares its plane.
const OUTSET: f32 = 1.02;
/// The ceiling band left above an open edge: the underside of the loggia's roof.
const CEILING_BAND: f32 = 0.5;
/// The deepest keel, metres.
const MAX_KEEL: f32 = 22.0;

/// Triangles for one material, in world space.
#[derive(Default)]
pub(super) struct SkinData {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// The moon's light, baked into the skin: from where the moon hangs in the sky
/// (`open_air::toward_moon`), so faces rake into light and shadow rather than all
/// reading as one flat grey; baked because the facility carries no directional light.
fn moon_shade(normal: Vec3) -> f32 {
    let toward_moon = Vec3::from_array(observed_style::open_air::toward_moon());
    0.38 + 0.62 * normal.dot(toward_moon).max(0.0)
}

/// Metres per texture repeat, for any material that carries one.
const UV_METRES: f32 = 4.0;

impl SkinData {
    fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// A planar polygon, given in either winding: it is turned to face `outward`.
    fn polygon(&mut self, points: &[Vec3], outward: Vec3) {
        let n = points.len();
        if n < 3 {
            return;
        }
        let facing = (points[1] - points[0]).cross(points[2] - points[0]);
        let flip = facing.dot(outward) < 0.0;
        let base = u32::try_from(self.positions.len()).expect("skin fits u32 indices");
        let normal = outward.normalize_or_zero();
        // Planar world-space coordinates: across the face and up it for a wall, over
        // the ground plan for anything that faces up or down.
        let across = if normal.y.abs() > 0.7 {
            Vec3::X
        } else {
            Vec3::Y.cross(normal).normalize_or_zero()
        };
        let up = normal.cross(across);
        for point in points {
            self.positions.push(point.to_array());
            self.normals.push(normal.to_array());
            self.uvs
                .push([point.dot(across) / UV_METRES, point.dot(up) / UV_METRES]);
            let shade = moon_shade(normal);
            self.colors.push([shade, shade, shade, 1.0]);
        }
        for i in 1..n - 1 {
            #[allow(clippy::cast_possible_truncation)]
            let (b, c) = (base + i as u32, base + i as u32 + 1);
            if flip {
                self.indices.extend([base, c, b]);
            } else {
                self.indices.extend([base, b, c]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// One cell's skin, by material.
#[derive(Default)]
pub(super) struct CellSkin {
    pub(super) walls: SkinData,
    pub(super) windows: SkinData,
    pub(super) caps: SkinData,
    pub(super) lips: SkinData,
    pub(super) keel: SkinData,
    pub(super) flat_underside: bool,
}

fn corner(index: usize) -> Vec3 {
    let (x, z) = CORNERS[index % 6];
    #[allow(clippy::cast_precision_loss)]
    Vec3::new(x as f32, 0.0, z as f32)
}

fn unbuilt(world: &HexWfcWorld, at: HexCoord, face: HexFace) -> bool {
    world.config.grid().neighbor(at, face).is_none_or(|next| {
        world
            .placements
            .get(&next)
            .is_none_or(|p| p.space.unbuilt())
    })
}

/// Deterministic per-cell variation for keel depth. No random source.
fn keel_hash(at: HexCoord) -> u32 {
    let mut h = u32::from(at.q).wrapping_mul(0x9E37_79B1)
        ^ u32::from(at.r).wrapping_mul(0x85EB_CA77)
        ^ u32::from(at.level).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// The underside of a hanging cell, and under a cell hanging over true void the
/// stepped keel below it.
fn keel(skin: &mut SkinData, world: &HexWfcWorld, at: HexCoord, o: Vec3) -> bool {
    let ring = |y: f32, inset: f32| -> Vec<Vec3> {
        (0..6)
            .map(|i| o + corner(i) * inset + Vec3::Y * y)
            .collect()
    };
    // Only what hangs over true void grows a keel. Over lower structure a keel would
    // hang into the gap between two towers at the height people look through it, so a
    // cell with something below it shows a flat underside instead.
    let over_void = matches!(
        exposure(world, at, RAILED_BELOW_LEVEL).map(|e| e.overhang),
        Some(Overhang::Hanging { onto: None, .. })
    );
    #[allow(clippy::cast_precision_loss)]
    let depth = (8.0 + (keel_hash(at) % 12) as f32).min(MAX_KEEL);
    if !over_void {
        skin.polygon(&ring(0.0, OUTSET), Vec3::NEG_Y);
        return true;
    }
    let segments = 3;
    #[allow(clippy::cast_precision_loss)]
    let step = depth / segments as f32;
    let (mut inset, mut y) = (OUTSET, 0.0);
    for segment in 0..segments {
        let bottom = inset * 0.74;
        let (top_ring, bottom_ring) = (ring(y, inset), ring(y - step, bottom));
        for i in 0..6 {
            let j = (i + 1) % 6;
            let outward = (top_ring[i] + top_ring[j] - o * 2.0).with_y(0.0);
            skin.polygon(
                &[top_ring[i], top_ring[j], bottom_ring[j], bottom_ring[i]],
                outward,
            );
        }
        // The ledge each step leaves, and the point the last one ends at.
        let next = bottom * 0.84;
        let lower = if segment + 1 == segments {
            vec![o + Vec3::Y * (y - step)]
        } else {
            ring(y - step, next)
        };
        if lower.len() == 1 {
            skin.polygon(&bottom_ring, Vec3::NEG_Y);
        } else {
            for i in 0..6 {
                let j = (i + 1) % 6;
                skin.polygon(
                    &[bottom_ring[i], bottom_ring[j], lower[j], lower[i]],
                    Vec3::NEG_Y,
                );
            }
        }
        inset = next;
        y -= step;
    }
    false
}

/// A walkway seen from afar: a narrow deck and its two lit lips.
fn span_skin(skin: &mut CellSkin, o: Vec3, axis: HexFace) {
    skin.flat_underside = true;
    let (a, b) = (corner(axis.index()), corner(axis.index() + 1));
    let mid = (a + b) * 0.5;
    let along = mid.normalize();
    let across = Vec3::new(-along.z, 0.0, along.x);
    let (reach, w) = (mid.length(), 1.3);
    let top = Vec3::Y * FLOOR_SLAB_TOP;
    let deck = [
        o + top - along * reach - across * w,
        o + top + along * reach - across * w,
        o + top + along * reach + across * w,
        o + top - along * reach + across * w,
    ];
    skin.caps.polygon(&deck, Vec3::Y);
    skin.keel
        .polygon(&deck.map(|p| p - Vec3::Y * 0.35), Vec3::NEG_Y);
    for side in [-1.0, 1.0] {
        let edge = across * (w * side);
        skin.lips.polygon(
            &[
                o + top + edge - along * reach,
                o + top + edge + along * reach,
                o + top + edge + along * reach + Vec3::Y * 0.08,
                o + top + edge - along * reach + Vec3::Y * 0.08,
            ],
            across * side,
        );
    }
}

/// A cell's skin entities: the part hidden while the cell is resident, and its keel.
struct SkinEntities {
    shell: Option<Entity>,
    keel: Option<Entity>,
}

/// Where every cell's skin lives, so a relayout can replace exactly what changed.
#[derive(Resource, Default)]
pub(in crate::hex_wfc) struct ExteriorSkin {
    cells: BTreeMap<HexCoord, SkinEntities>,
    /// Cells whose skin a relayout has made stale, rebuilt a budget at a time.
    pending: BTreeSet<HexCoord>,
}

#[derive(Component)]
pub(in crate::hex_wfc) struct ExteriorShell(pub(in crate::hex_wfc) HexCoord);

/// The keel under a hanging cell, marked so the spectator overview can lift it.
#[derive(Component)]
pub(in crate::hex_wfc) struct ExteriorKeel {
    flat_cell: Option<HexCoord>,
}

fn spawn_cell(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &mut HexWfcVisualAssets,
    (world, geometry): (
        &HexWfcWorld,
        &observed_match::hex_wfc::HexWfcGeometrySnapshot,
    ),
    at: HexCoord,
) -> Option<SkinEntities> {
    let skin = cell_skin(world, at)?;
    let register = world
        .architecture
        .get(&at)
        .copied()
        .unwrap_or(ArchitectureRegister::ALL[0]);
    let has_shell = !(skin.walls.is_empty() && skin.caps.is_empty() && skin.lips.is_empty());
    let windows = skin.windows;
    let projected = world.initial_module_variant(at).is_some()
        || (world.placements[&at].space == observed_facility::hex_wfc::HexSpace::Hall
            && matches!(
                world.placements[&at].archetype,
                observed_facility::hex_wfc::HexArchetype::Straight
                    | observed_facility::hex_wfc::HexArchetype::Corner
                    | observed_facility::hex_wfc::HexArchetype::Junction
                    | observed_facility::hex_wfc::HexArchetype::Expanse
            ));
    let shell = if projected {
        authored::spawn(commands, meshes, assets, geometry, at, register)
    } else {
        has_shell.then(|| {
            commands
                .spawn((
                    ExteriorShell(at),
                    Transform::IDENTITY,
                    Visibility::default(),
                    DespawnOnExit(GameState::HexWfc),
                    Name::new(format!("Hex exterior q{} r{} L{}", at.q, at.r, at.level)),
                ))
                .id()
        })
    };
    let mut part = |data: SkinData, group: MeshGroupKey, parent: Option<Entity>| {
        if data.is_empty() {
            return None;
        }
        let mut entity = commands.spawn((
            Mesh3d(meshes.add(data.mesh())),
            MeshMaterial3d(assets.material_for_group(register, group)),
            Transform::IDENTITY,
            NotShadowCaster,
            crate::hex_wfc::view::NeverShadowCaster,
        ));
        match parent {
            Some(parent) => {
                entity.insert(ChildOf(parent));
            }
            None => {
                entity.insert((
                    ExteriorKeel {
                        flat_cell: skin.flat_underside.then_some(at),
                    },
                    DespawnOnExit(GameState::HexWfc),
                    Name::new("Hex keel"),
                ));
            }
        }
        Some(entity.id())
    };
    // Projected hall shells already contain the exact floor underside.
    // A second plate at the same height fights it, even in full-world captures.
    let keel = if projected && skin.flat_underside {
        None
    } else {
        part(skin.keel, MeshGroupKey::Truss, None)
    };
    if let Some(parent) = shell.filter(|_| !projected) {
        part(skin.walls, MeshGroupKey::Facade, Some(parent));
        part(skin.caps, MeshGroupKey::Roof, Some(parent));
        part(skin.lips, MeshGroupKey::Lip, Some(parent));
        part(windows, MeshGroupKey::Window, Some(parent));
    }
    (shell.is_some() || keel.is_some()).then_some(SkinEntities { shell, keel })
}

/// Build the whole exterior once, on entering the facility.
pub(super) fn spawn_all(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &mut HexWfcVisualAssets,
    (world, geometry): (
        &HexWfcWorld,
        &observed_match::hex_wfc::HexWfcGeometrySnapshot,
    ),
) -> ExteriorSkin {
    let cells = world
        .placements
        .values()
        .filter(|placement| placement.space.built())
        .filter_map(|placement| {
            spawn_cell(commands, meshes, assets, (world, geometry), placement.coord)
                .map(|entities| (placement.coord, entities))
        })
        .collect();
    ExteriorSkin {
        cells,
        pending: BTreeSet::new(),
    }
}

/// How long one frame may spend rebuilding exterior skins after a relayout. A wide
/// rewrite touches dozens of cells and their neighbours; rebuilt at once they cost up to
/// 17 ms on the commit frame (`docs/evidence/rewrite_hitch_2026_10_09`). Spread over the
/// following frames, the far silhouette lags by a few frames instead. Near cells are
/// drawn by their detailed geometry, which hides their skin (`sync_visibility`), so the
/// lag shows only at distance.
const REBUILD_BUDGET: std::time::Duration = std::time::Duration::from_millis(2);

/// A relayout changed some cells; their skins, and their neighbours', follow. Runs
/// before [`super::sync_changed_geometry`] takes the pending set, queues what changed,
/// and rebuilds the queue within [`REBUILD_BUDGET`] a frame. Each old skin stays until
/// its replacement is spawned in the same frame, so a queued cell never shows a hole.
/// Captures that need deterministic residency rebuild everything at once.
pub(in crate::hex_wfc) fn rebuild_changed(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    runtime: Res<crate::hex_wfc::sim::HexWfcRuntime>,
    assets: Option<ResMut<HexWfcVisualAssets>>,
    skin: Option<ResMut<ExteriorSkin>>,
    residency: Option<Res<super::HexPresentationResidency>>,
    mut perf: Option<ResMut<crate::hex_wfc::perf::HexPerfMetrics>>,
) {
    let (Some(mut assets), Some(mut skin)) = (assets, skin) else {
        return;
    };
    let world = &runtime.match_state.facility;
    let grid = world.config.grid();
    skin.pending
        .extend(runtime.pending_visual_cells.iter().flat_map(|&cell| {
            std::iter::once(cell).chain(
                HexFace::ALL
                    .into_iter()
                    .filter_map(move |face| grid.neighbor(cell, face)),
            )
        }));
    if skin.pending.is_empty() {
        return;
    }
    let budget = if residency.is_some_and(|residency| residency.capture_unbounded) {
        None
    } else {
        Some(REBUILD_BUDGET)
    };
    let started = std::time::Instant::now();
    let skin = &mut *skin;
    drain_within(&mut skin.pending, started, budget, |at| {
        let replacement = spawn_cell(
            &mut commands,
            &mut meshes,
            &mut assets,
            (world, &runtime.match_state.geometry),
            at,
        );
        let old = match replacement {
            Some(entities) => skin.cells.insert(at, entities),
            None => skin.cells.remove(&at),
        };
        for entity in old
            .into_iter()
            .flat_map(|old| [old.shell, old.keel])
            .flatten()
        {
            commands.entity(entity).despawn();
        }
    });
    crate::hex_wfc::perf::record_view(
        &mut perf,
        crate::hex_wfc::perf::ViewTimingKind::ExteriorRebuild,
        &runtime,
        started.elapsed(),
    );
}

/// Take cells from `pending` in order and hand each to `rebuild` until `budget` has
/// passed since `started`. At least one cell is rebuilt per call, so the queue always
/// drains; with no budget, all of them are.
fn drain_within(
    pending: &mut BTreeSet<HexCoord>,
    started: std::time::Instant,
    budget: Option<std::time::Duration>,
    mut rebuild: impl FnMut(HexCoord),
) {
    while let Some(at) = pending.pop_first() {
        rebuild(at);
        if budget.is_some_and(|budget| started.elapsed() >= budget) {
            break;
        }
    }
}

fn detailed_coverage(
    catalog: &super::shell::HexGeometryCatalog,
    resident: &BTreeMap<HexCoord, super::ResidentCell>,
) -> BTreeSet<HexCoord> {
    resident
        .iter()
        .filter(|(_, cell)| cell.shown)
        .flat_map(|(owner, _)| {
            catalog
                .cells
                .get(owner)
                .into_iter()
                .flat_map(|cell| cell.footprint.iter().copied())
        })
        .collect()
}

/// A cell's exterior is hidden exactly while its detailed geometry is resident - and
/// all of it, keels included, while the spectator overview is up. The overview looks
/// in from outside the building, where the skin is a lid over the cutaway: the body
/// vanished under every cell beyond its reach. It shows real tiles and nothing else,
/// and lifts the boundary shell for the same reason (`spectate::sync_detail_window`).
pub(in crate::hex_wfc) fn sync_visibility(
    residency: Option<Res<super::HexPresentationResidency>>,
    overview: Res<super::spectate::SpectatorOverview>,
    mut shells: Query<(&ExteriorShell, &mut Visibility), Without<ExteriorKeel>>,
    mut keels: Query<(&ExteriorKeel, &mut Visibility)>,
) {
    let Some(residency) = residency else {
        return;
    };
    let covered = detailed_coverage(&residency.catalog, &residency.resident);
    let shown = |yes: bool| {
        if yes {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (shell, mut visibility) in &mut shells {
        let wanted = shown(!overview.active && !covered.contains(&shell.0));
        visibility.set_if_neq(wanted);
    }
    for (keel, mut visibility) in &mut keels {
        let covered_plate = keel.flat_cell.is_some_and(|cell| covered.contains(&cell));
        visibility.set_if_neq(shown(!overview.active && !covered_plate));
    }
}

#[cfg(test)]
mod tests;

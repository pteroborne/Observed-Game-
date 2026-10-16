//! The board on a table: what the floor in view stands on, so the board reads as a game
//! laid out to play rather than a diagram floating in the dark.
//!
//! The 2026-10-15 playtests asked for the board to look "fun", and then for every floor to
//! be stylised as the place it is. A board game's board is a thing: thick, edged, lying on
//! a table under a lamp, and here each floor's is dressed as its place
//! (`observed_style::board_theme`). So:
//!
//! - **The table**: the floor's tabletop (`tabletops`) under the board, carried on past
//!   its edge in its dark, and the sky past that.
//! - **The board**: one hexagonal slab under a hexagon's floor (every floor of the
//!   Ascent's, `ascent::plan::facility`), or a plinth under every cell of a parallelogram,
//!   in the floor's material, its top a board's face for the floor's tiles and empty slots.
//! - **The rim**: round the board's edge, in the floor's trim: gold leaf, chrome,
//!   vermilion, hazard stripes, or light in the joint.
//! - **The light**: Lumen casts no shadow.
//!
//! Rebuilt when the floor in view changes; nothing on it moves.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_hex::{HexCoord, HexFace, hex_origin};
use observed_match::ascent::sim::{ArchitectLab, District};
use observed_style::board_theme::board_theme;

use super::ArchitectDesk;
use super::board::{BOARD_LAYER, BoardCamera, BoardKey};
use super::pick::{self, BOARD_ORIGIN, CELL_RADIUS};
use super::tabletops;
use crate::GameState;
use crate::hex_wfc::equipment::hex_prism;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How deep the board is under its deck, and where the table lies under that.
const PLINTH_DEPTH: f32 = 2.6;
const TABLE_DROP: f32 = 3.0;
/// The table's side, far wider than any floor.
const TABLE_SIZE: f32 = 6_000.0;
/// How far an opening's board stands out past its outermost cells' centres, in metres.
const BORDER: f32 = 13.0;

#[derive(Component)]
pub(super) struct TablePiece;

/// The floor the table was laid for.
#[derive(Resource, Default)]
pub(super) struct Table {
    floor: Option<u8>,
}

/// From a cell's centre to its neighbour's behind `face`, in metres, whether or not the
/// lattice goes on there (`observed_hex::hex_origin_plan`).
fn outward(face: HexFace) -> Vec3 {
    let (dq, dr, _) = face.delta();
    #[allow(clippy::cast_precision_loss)]
    Vec3::new((dq * 14 + dr * 7) as f32, 0.0, (dr * 12) as f32)
}

/// The hexagon `floor` is, its centre and radius: every floor of a hexagon lattice, or an
/// opening's floor carved to one out of a parallelogram.
fn hexagon(rules: &ArchitectLab, floor: u8) -> Option<(HexCoord, u16)> {
    rules.world.config.grid().hexagon_centre(floor).or(rules
        .opening_hexagon
        .filter(|(centre, _)| centre.level == floor))
}

/// The cells of `floor` the board stands under: an opening's hexagon, or the lattice.
fn cells(rules: &ArchitectLab, floor: u8) -> Vec<HexCoord> {
    let config = rules.world.config;
    config
        .grid()
        .cells()
        .filter(|cell| cell.level == floor)
        .filter(|&cell| !rules.outside_opening(cell))
        .collect()
}

/// Where the board of `floor` is centred, and how far from there its edge stands, in
/// metres: the table, and the weather over it, are laid round this.
#[must_use]
pub(super) fn footprint(rules: &ArchitectLab, floor: u8) -> (Vec3, f32) {
    let cells = cells(rules, floor);
    let middle = cells.iter().fold(Vec3::ZERO, |sum, &cell| {
        sum + Vec3::from_array(hex_origin(cell))
    }) / cells.len().max(1) as f32;
    let reach = hexagon(rules, floor).map_or_else(
        || {
            cells
                .iter()
                .map(|&cell| Vec3::from_array(hex_origin(cell)).distance(middle))
                .fold(0.0, f32::max)
                + CELL_RADIUS
        },
        |(_, radius)| f32::from(radius) * pick::CELL_SPACING + BORDER,
    );
    (middle, reach)
}

/// The board's camera and key, which each floor lights its own way.
type Lighting<'w, 's> = (
    Query<'w, 's, &'static mut Camera, With<BoardCamera>>,
    Query<'w, 's, &'static mut DirectionalLight, With<BoardKey>>,
);

/// Lay the table, the board and its trim under the floor in view, when it changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn lay(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut table: ResMut<Table>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    laid: Query<Entity, With<TablePiece>>,
    mut lit: Lighting,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    if table.floor == Some(desk.floor) {
        return;
    }
    table.floor = Some(desk.floor);
    for entity in &laid {
        commands.entity(entity).despawn();
    }
    let rules = ascent.rules();
    let floor = desk.floor;
    let config = rules.world.config;
    let theme = board_theme(District::for_floor(floor, config.levels).register());
    let deck = pick::deck(floor);
    let layer = RenderLayers::layer(BOARD_LAYER);
    for mut camera in &mut lit.0 {
        camera.clear_color = theme.sky.into();
    }
    for mut key in &mut lit.1 {
        key.shadow_maps_enabled = theme.shadows;
    }
    let cells = cells(rules, floor);
    let spawn = |commands: &mut Commands, mesh: Handle<Mesh>, material, at: Transform| {
        commands.spawn((
            TablePiece,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            at,
            layer.clone(),
        ));
    };

    // The table: the floor's tabletop under the board, its dark carried on past it.
    let (middle, reach) = footprint(rules, floor);
    let hexagon = hexagon(rules, floor);
    let under = BOARD_ORIGIN + Vec3::new(middle.x, deck - PLINTH_DEPTH - TABLE_DROP, middle.z);
    let top = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(super::tabletops::image(&theme, reach))),
        unlit: true,
        ..default()
    });
    spawn(
        &mut commands,
        meshes.add(
            Plane3d::default()
                .mesh()
                .size(tabletops::METRES, tabletops::METRES),
        ),
        top,
        Transform::from_translation(under + Vec3::Y * 0.05),
    );
    let beyond = materials.add(StandardMaterial {
        base_color: theme.table_dark,
        unlit: true,
        ..default()
    });
    spawn(
        &mut commands,
        meshes.add(Plane3d::default().mesh().size(TABLE_SIZE, TABLE_SIZE)),
        beyond,
        Transform::from_translation(under),
    );

    // The board: on a hexagon's floor one hexagonal slab, its frame standing out past the
    // cells, as a game board's printed play area sits inside its border; on a
    // parallelogram's a slab under every cell, fused.
    let wood = materials.add(StandardMaterial {
        base_color: theme.frame,
        metallic: theme.frame_metallic,
        perceptual_roughness: theme.frame_roughness,
        ..default()
    });
    if let Some((centre, _)) = hexagon {
        let at = hex_origin(centre);
        spawn(
            &mut commands,
            meshes.add(hex_prism(reach + 0.8, reach, -PLINTH_DEPTH, -0.42)),
            wood,
            Transform::from_translation(BOARD_ORIGIN + Vec3::new(at[0], deck, at[2]))
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_6)),
        );
    } else {
        let slab = meshes.add(hex_prism(
            CELL_RADIUS + 0.15,
            CELL_RADIUS + 0.15,
            -PLINTH_DEPTH,
            -0.42,
        ));
        for &cell in &cells {
            let at = hex_origin(cell);
            spawn(
                &mut commands,
                slab.clone(),
                wood.clone(),
                Transform::from_translation(BOARD_ORIGIN + Vec3::new(at[0], deck, at[2])),
            );
        }
    }

    // The rim: the floor's trim along every outer edge of the board, where a cell meets the
    // rock or the lattice ends, in three lengths an edge, alternating where it is striped.
    {
        let trim = theme.trim.map(|colour| {
            materials.add(StandardMaterial {
                base_color: colour,
                emissive: if theme.trim_glows {
                    colour.to_linear() * 4.0
                } else {
                    LinearRgba::BLACK
                },
                metallic: 0.6,
                perceptual_roughness: 0.35,
                ..default()
            })
        });
        let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        let grid = config.grid();
        let mut stripe = 0_usize;
        for &cell in &cells {
            let here = Vec3::from_array(hex_origin(cell));
            for face in HexFace::LATERAL {
                if grid
                    .neighbor(cell, face)
                    .is_some_and(|next| !rules.outside_opening(next))
                {
                    continue;
                }
                let out = outward(face);
                let along = Vec3::Y.cross(out).normalize();
                let length = (CELL_RADIUS + 0.3) / 3.0;
                let edge = here + out * 0.5 + out.normalize() * 0.25;
                for third in [-1.0, 0.0, 1.0] {
                    let at = edge + along * third * length;
                    stripe += 1;
                    spawn(
                        &mut commands,
                        bar.clone(),
                        trim[stripe % 2].clone(),
                        Transform::from_translation(
                            BOARD_ORIGIN + Vec3::new(at.x, deck - 0.2, at.z),
                        )
                        .with_rotation(Quat::from_rotation_arc(Vec3::Z, out.normalize()))
                        .with_scale(Vec3::new(length, 0.7, 0.5)),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rim's outward step is the step to the neighbour, where there is one.
    #[test]
    fn outward_is_the_step_to_the_neighbour() {
        let grid = observed_facility::hex_wfc::HexWfcConfig::default().grid();
        let cell = HexCoord {
            q: 5,
            r: 5,
            level: 0,
        };
        for face in HexFace::LATERAL {
            let next = grid.neighbor(cell, face).expect("an inner cell");
            let step = Vec3::from_array(hex_origin(next)) - Vec3::from_array(hex_origin(cell));
            assert!((step - outward(face)).length() < 1e-4, "{face:?}");
        }
    }
}

//! The board on a table: what the floor in view stands on, so the board reads as a game
//! laid out to play rather than a diagram floating in the dark.
//!
//! The 2026-10-15 playtest asked for the board to look "fun". A board game's board is a
//! thing: thick, edged, lying on a table under a lamp. So:
//!
//! - **The table**: felt, lit from over the middle of the board and falling off to dark at
//!   the edges, with a grain, under everything.
//! - **The board**: a plinth under every cell of the floor (the hexagon of an opening's
//!   floor, the whole lattice elsewhere), its top a board's face for the floor's tiles and
//!   empty slots to sit on.
//! - **The trim**: a gold edge round an opening's hexagon, as a game board's printed rim.
//!
//! Rebuilt when the floor in view changes; nothing on it moves.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use observed_hex::{HexCoord, HexFace, hex_origin};

use super::ArchitectDesk;
use super::board::BOARD_LAYER;
use super::pick::{self, BOARD_ORIGIN, CELL_RADIUS};
use crate::GameState;
use crate::hex_wfc::equipment::hex_prism;
use crate::hex_wfc::sim::HexWfcRuntime;

/// How deep the board is under its deck, and where the table lies under that.
const PLINTH_DEPTH: f32 = 2.6;
const TABLE_DROP: f32 = 3.0;
/// The table's side, far wider than any floor, and its texture's.
const TABLE_SIZE: f32 = 4_000.0;
/// How far an opening's board stands out past its outermost cells' centres, in metres.
const BORDER: f32 = 13.0;
const TABLE_TEXTURE: u32 = 256;

#[derive(Component)]
pub(super) struct TablePiece;

/// The floor the table was laid for.
#[derive(Resource, Default)]
pub(super) struct Table {
    floor: Option<u8>,
}

/// The felt's colour at `distance` from the middle, 0 to 1, and its grain at a texel:
/// lit in the middle, dark at the edges.
#[must_use]
pub(super) fn felt(distance: f32, grain: f32) -> [f32; 3] {
    let light = (1.0 - distance.clamp(0.0, 1.0)).powf(1.6);
    let lit = [0.11, 0.19, 0.18];
    let dark = [0.012, 0.02, 0.024];
    let grain = 1.0 + (grain - 0.5) * 0.12;
    std::array::from_fn(|channel| (dark[channel] + (lit[channel] - dark[channel]) * light) * grain)
}

fn table_image() -> Image {
    let size = TABLE_TEXTURE;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let mut seed: u32 = 0x9e37_79b9;
    for y in 0..size {
        for x in 0..size {
            #[allow(clippy::cast_precision_loss)]
            let (u, v) = (x as f32 / size as f32 - 0.5, y as f32 / size as f32 - 0.5);
            // A cheap grain: a xorshift, the same every time.
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            #[allow(clippy::cast_precision_loss)]
            let grain = (seed % 1000) as f32 / 1000.0;
            let colour = felt((u * u + v * v).sqrt() * 2.2, grain);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixels.extend(
                colour
                    .map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)
                    .into_iter()
                    .chain([255]),
            );
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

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
    let deck = pick::deck(floor);
    let layer = RenderLayers::layer(BOARD_LAYER);
    let cells: Vec<HexCoord> = (0..config.cols)
        .flat_map(|q| (0..config.rows).map(move |r| HexCoord { q, r, level: floor }))
        .filter(|&cell| !rules.outside_opening(cell))
        .collect();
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

    // The table: felt, under the middle of the floor's cells.
    let middle = cells.iter().fold(Vec3::ZERO, |sum, &cell| {
        sum + Vec3::from_array(hex_origin(cell))
    }) / cells.len().max(1) as f32;
    let felt = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(table_image())),
        unlit: true,
        ..default()
    });
    spawn(
        &mut commands,
        meshes.add(Plane3d::default().mesh().size(TABLE_SIZE, TABLE_SIZE)),
        felt,
        Transform::from_translation(
            BOARD_ORIGIN + Vec3::new(middle.x, deck - PLINTH_DEPTH - TABLE_DROP, middle.z),
        ),
    );

    // The board: on an opening's floor one hexagonal slab, its wooden frame standing out
    // past the cells, as a game board's printed play area sits inside its border; on any
    // other floor a slab under every cell, fused.
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.16, 0.1),
        perceptual_roughness: 0.7,
        ..default()
    });
    if let Some((centre, radius)) = rules
        .opening_hexagon
        .filter(|(centre, _)| centre.level == floor)
    {
        let at = hex_origin(centre);
        let reach = f32::from(radius) * pick::CELL_SPACING + BORDER;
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

    // The trim: gold along every edge of the hexagon, where a cell meets the rock.
    if rules
        .opening_hexagon
        .is_some_and(|(centre, _)| centre.level == floor)
    {
        let gold = materials.add(StandardMaterial {
            base_color: Color::srgb(0.78, 0.6, 0.3),
            metallic: 0.6,
            perceptual_roughness: 0.35,
            ..default()
        });
        let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        let grid = config.grid();
        for &cell in &cells {
            let here = Vec3::from_array(hex_origin(cell));
            for face in HexFace::LATERAL {
                let Some(next) = grid.neighbor(cell, face) else {
                    continue;
                };
                if !rules.outside_opening(next) {
                    continue;
                }
                let out = (Vec3::from_array(hex_origin(next)) - here).with_y(0.0);
                let length = CELL_RADIUS + 0.3;
                let edge = here + out * 0.5 + out.normalize() * 0.25;
                spawn(
                    &mut commands,
                    bar.clone(),
                    gold.clone(),
                    Transform::from_translation(
                        BOARD_ORIGIN + Vec3::new(edge.x, deck - 0.2, edge.z),
                    )
                    .with_rotation(Quat::from_rotation_arc(Vec3::Z, out.normalize()))
                    .with_scale(Vec3::new(length, 0.7, 0.5)),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The felt is lit in the middle and falls off to dark at the edge, never brighter
    /// than its lit colour nor below black.
    #[test]
    fn the_felt_falls_off_from_the_middle() {
        let middle = felt(0.0, 0.5);
        let edge = felt(1.0, 0.5);
        let half = felt(0.5, 0.5);
        for channel in 0..3 {
            assert!(middle[channel] > half[channel] && half[channel] > edge[channel]);
            assert!(edge[channel] > 0.0 && middle[channel] < 0.2);
        }
    }
}

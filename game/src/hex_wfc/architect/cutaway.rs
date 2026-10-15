//! The cutaway: a tile's real hulls as the board shows them, ceilings dropped, the walls
//! nearest the camera taken away and the rest capped low, every room open to a camera
//! looking down at the isometric pitch (`building`, and the cards' and ghosts' miniatures).
//!
//! Floors carry texture coordinates in world space, so a floor's pattern runs on from one
//! tile into the next (`building::floor_pattern`).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use observed_hex::{TILE_LEVEL_HEIGHT, hex_origin};
use observed_match::hex_wfc::{HexPiecePart, HexStructurePiece};
use observed_style::architect::CUT_SURFACE_MULTIPLIER;
use observed_style::iso::{HullRegion, hull_region};
use observed_traversal::{ColliderShape, ConvexRenderMesh};

use super::pick;

/// Walls are capped this high above their floor, and the near ones lower still, so a
/// room is open to the camera and its doorways still read.
const WALL_CAP: f32 = 2.6;
const NEAR_WALL_CAP: f32 = 1.5;
/// How many metres of floor one repeat of the floor's pattern covers.
pub(super) const PATTERN_METRES: f32 = 4.0;
/// The pattern image's side, in pixels.
const PATTERN_SIZE: u32 = 128;

/// How light the floor's pattern is at a pixel of its image: flagstones two metres
/// across, each a little lighter or darker than the next, a grout line between them and a
/// fine grain over all. Near 1, so the floor's own colour shows through it (the 2026-10-15
/// playtest asked for tiles in more detail at a closer zoom).
#[must_use]
pub(super) fn pattern_shade(x: u32, y: u32) -> f32 {
    let stone = PATTERN_SIZE / 2;
    let (sx, sy) = (x / stone, y / stone);
    let (ix, iy) = (x % stone, y % stone);
    let grout = ix < 2 || iy < 2;
    // A hash of the stone, and of the pixel, the same every time.
    let hash = |a: u32, b: u32| {
        let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        #[allow(clippy::cast_precision_loss)]
        let unit = (h % 1000) as f32 / 1000.0;
        unit
    };
    if grout {
        0.62
    } else {
        0.9 + 0.08 * hash(sx + 7, sy + 13) + 0.04 * (hash(x, y) - 0.5)
    }
}

/// The floor's pattern, repeating (`pattern_shade`).
#[must_use]
pub(super) fn floor_pattern() -> Image {
    let mut pixels = Vec::with_capacity((PATTERN_SIZE * PATTERN_SIZE * 4) as usize);
    for y in 0..PATTERN_SIZE {
        for x in 0..PATTERN_SIZE {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let shade = (pattern_shade(x, y).clamp(0.0, 1.0) * 255.0) as u8;
            pixels.extend([shade, shade, shade, 255]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: PATTERN_SIZE,
            height: PATTERN_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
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
pub(super) fn capped_mesh(
    pieces: &[HexStructurePiece],
    floor: bool,
    bearing: Vec2,
    height: f32,
) -> Option<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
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
            uvs.push([position[0] / PATTERN_METRES, position[2] / PATTERN_METRES]);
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
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// A piece's hull corners in world space.
pub(super) fn world_points(piece: &HexStructurePiece) -> Vec<Vec3> {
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

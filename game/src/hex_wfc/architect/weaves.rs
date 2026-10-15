//! What each floor's tiles are laid with: the floor's weave underfoot, its walls' face, and
//! the plan's blueprint grid, as repeating images the board's and the cards' tiles carry.
//!
//! The 2026-10-15 playtest asked every floor to be stylised as the place it is
//! (`observed_style::board_theme`): the Backrooms are carpeted and papered, the Library
//! is parquet and book spines, Lumen is terrazzo, Zen is tatami and timber, the Monument
//! is faceted stone with light in its joints, the Reactor is tread plate and ribbed steel,
//! and the Sky is deck boards. Each image is a shade near 1 that multiplies the theme's
//! colour, laid in world space (`cutaway::PATTERN_METRES` a repeat) so it runs on from
//! tile to tile.
//!
//! A wall's texture coordinates are its floor plan's, so along a wall the image is read
//! along one line: a wall's face is drawn as stripes across `3u + v`, which no side of a
//! hex runs along, so every wall shows them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use observed_content::ArchitectureRegister;
use observed_style::board_theme::{Weave, board_theme};

/// The images' side, in pixels: one repeat, `PATTERN_METRES` across.
pub(super) const SIZE: u32 = 128;
/// Pixels to the metre.
const METRE: u32 = SIZE / 4;

/// Every image made, by what it is for.
#[derive(Resource, Default)]
pub(super) struct Weaves {
    made: HashMap<(ArchitectureRegister, Face), Handle<Image>>,
    plan: Option<Handle<Image>>,
}

/// Which face of a tile an image is for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Face {
    Floor,
    Wall,
}

impl Weaves {
    /// The image a tile of `register` carries on `face`, made the first time it is asked.
    pub(super) fn get(
        &mut self,
        register: ArchitectureRegister,
        face: Face,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        self.made
            .entry((register, face))
            .or_insert_with(|| {
                let weave = board_theme(register).weave;
                images.add(image(|x, y| match face {
                    Face::Floor => floor_shade(weave, x, y),
                    Face::Wall => wall_shade(weave, x, y),
                }))
            })
            .clone()
    }

    /// The plan's blueprint grid.
    pub(super) fn plan(&mut self, images: &mut Assets<Image>) -> Handle<Image> {
        self.plan
            .get_or_insert_with(|| images.add(image(blueprint_shade)))
            .clone()
    }
}

/// A hash of two numbers, 0 to 1, the same every time.
#[must_use]
pub(super) fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    #[allow(clippy::cast_precision_loss)]
    let unit = (h % 1000) as f32 / 1000.0;
    unit
}

/// Smooth noise over a `cells`-square lattice wrapping at the image's edge, 0 to 1.
#[must_use]
pub(super) fn noise(x: u32, y: u32, cells: u32, seed: u32) -> f32 {
    let span = SIZE / cells;
    let (cx, cy) = (x / span, y / span);
    #[allow(clippy::cast_precision_loss)]
    let (fx, fy) = (
        (x % span) as f32 / span as f32,
        (y % span) as f32 / span as f32,
    );
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let corner = |i: u32, j: u32| hash((cx + i) % cells + seed * 97, (cy + j) % cells);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * smooth(fx);
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * smooth(fx);
    top + (bottom - top) * smooth(fy)
}

/// How light a walked floor of `weave` is at a pixel, per channel.
#[must_use]
pub(super) fn floor_shade(weave: Weave, x: u32, y: u32) -> [f32; 3] {
    let grain = hash(x, y) - 0.5;
    let grey = |s: f32| [s; 3];
    match weave {
        Weave::Carpet => {
            let stain = noise(x, y, 2, 1);
            let damp = ((stain - 0.66) / 0.2).clamp(0.0, 1.0);
            // Rows of pile, and the pile's own speckle.
            let row = if (y / 2).is_multiple_of(2) { 1.0 } else { 0.96 };
            let pile = row * (0.95 + 0.1 * grain);
            // A damp patch is a little darker and browner.
            [
                pile * (1.0 - 0.1 * damp),
                pile * (1.0 - 0.13 * damp),
                pile * (1.0 - 0.2 * damp),
            ]
        }
        Weave::Parquet => {
            // Basket weave: metre squares of four strips, turning square by square.
            let (sx, sy) = (x / METRE, y / METRE);
            let across = (sx + sy) % 2 == 0;
            let (along, side) = if across {
                (x % METRE, y % METRE)
            } else {
                (y % METRE, x % METRE)
            };
            let strip = side / (METRE / 4);
            let edge = side % (METRE / 4) == 0 || along == 0;
            let tone = 0.82 + 0.16 * hash(sx * 8 + strip, sy);
            let line = 0.04 * ((along as f32 * 0.9 + strip as f32 * 3.0).sin());
            if edge {
                grey(0.55)
            } else {
                [tone + line + 0.03 * grain, tone + line, tone + line - 0.02]
            }
        }
        Weave::Terrazzo => {
            let tile = METRE * 2;
            if x.is_multiple_of(tile) || y.is_multiple_of(tile) {
                return grey(0.8);
            }
            let chip = hash(x / 2 + 3, y / 2 + 5);
            let base = 0.95 + 0.04 * hash(x / tile, y / tile);
            if chip > 0.9 {
                grey(base - 0.3)
            } else if chip < 0.05 {
                [base, base - 0.03, base - 0.1]
            } else {
                grey(base + 0.02 * grain)
            }
        }
        Weave::Tatami => {
            // Two-by-one metre mats in a running bond, each edged in dark cloth.
            let (long, wide) = (METRE * 2, METRE);
            let row = y / wide;
            let shifted = x + if row.is_multiple_of(2) { 0 } else { METRE };
            let (along, across) = (shifted % long, y % wide);
            if across < 2 || across >= wide - 1 {
                return [0.30, 0.26, 0.22];
            }
            if along == 0 {
                return grey(0.6);
            }
            let rush = if (along / 2).is_multiple_of(2) {
                1.0
            } else {
                0.93
            };
            let tone = 0.95 + 0.05 * hash(shifted / long, row);
            grey(tone * rush + 0.03 * grain)
        }
        Weave::Facets => {
            // Metre squares cut into triangles, each its own shade, the joints lit.
            let (sx, sy) = (x / METRE, y / METRE);
            let (ix, iy) = (x % METRE, y % METRE);
            let flip = (sx + sy) % 2 == 0;
            let upper = if flip { ix > iy } else { ix + iy < METRE };
            let joint = ix == 0 || iy == 0 || if flip { ix == iy } else { ix + iy == METRE - 1 };
            if joint {
                return [1.0, 0.96, 0.84];
            }
            grey(0.76 + 0.16 * hash(sx * 2 + u32::from(upper), sy) + 0.02 * grain)
        }
        Weave::TreadPlate => {
            // Raised lugs on a plate, turning each way in a checker.
            let cell = METRE / 2;
            let (cx, cy) = (x / cell, y / cell);
            #[allow(clippy::cast_precision_loss)]
            let (px, py) = (
                (x % cell) as f32 / cell as f32 - 0.5,
                (y % cell) as f32 / cell as f32 - 0.5,
            );
            let (a, b) = if (cx + cy) % 2 == 0 {
                (px + py, px - py)
            } else {
                (px - py, px + py)
            };
            let lug = (a / 0.42).powi(2) + (b / 0.11).powi(2) < 1.0;
            if lug {
                grey(1.0 - 0.12 * (a + 0.3).max(0.0))
            } else {
                grey(0.78 + 0.05 * noise(x, y, 8, 3) + 0.04 * grain)
            }
        }
        Weave::Planks => {
            // Half-metre boards, two metres long, ends staggered, grain along them.
            let (wide, long) = (METRE / 2, METRE * 2);
            let board = y / wide;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let stagger = (hash(board, 11) * long as f32) as u32;
            let along = (x + stagger) % long;
            if y.is_multiple_of(wide) || along == 0 {
                return grey(0.5);
            }
            let piece = (x + stagger) / long;
            let tone = 0.84 + 0.14 * hash(piece, board);
            #[allow(clippy::cast_precision_loss)]
            let streak = 0.04 * ((y as f32 * 1.7 + hash(piece, board) * 9.0).sin());
            grey(tone + streak + 0.03 * grain)
        }
    }
}

/// How light a wall of a floor laid in `weave` is at a pixel: stripes across `3u + v`.
#[must_use]
pub(super) fn wall_shade(weave: Weave, x: u32, y: u32) -> [f32; 3] {
    // Where along the wall, in pixels of a repeat.
    let along = (x * 3 + y) % SIZE;
    let grey = |s: f32| [s; 3];
    match weave {
        // Wallpaper: a pale stripe and a thin dark line.
        Weave::Carpet => {
            let s = along % 8;
            grey(if s == 0 {
                0.78
            } else if s < 4 {
                1.0
            } else {
                0.93
            })
        }
        // Book spines, each its own binding.
        Weave::Parquet => {
            let book = along / 4;
            let hue = hash(book, 7);
            let shade = 0.85 + 0.2 * hash(book, 13);
            if along.is_multiple_of(4) {
                grey(0.5)
            } else if hue < 0.3 {
                [shade * 1.15, shade * 0.7, shade * 0.62]
            } else if hue < 0.55 {
                [shade * 0.7, shade * 1.0, shade * 0.75]
            } else if hue < 0.75 {
                [shade * 0.7, shade * 0.78, shade * 1.15]
            } else {
                [shade * 1.1, shade * 1.0, shade * 0.78]
            }
        }
        // Even panels, hairline seams.
        Weave::Terrazzo => grey(if along.is_multiple_of(32) { 0.82 } else { 1.0 }),
        // Timber slats, light and dark.
        Weave::Tatami => grey(if (along / 4).is_multiple_of(2) {
            1.0
        } else {
            0.7
        }),
        // Stone courses, the joint lit.
        Weave::Facets => {
            if along.is_multiple_of(16) {
                [1.0, 0.97, 0.86]
            } else {
                grey(0.72 + 0.1 * hash(along / 16, 3))
            }
        }
        // Ribbed steel.
        Weave::TreadPlate => {
            #[allow(clippy::cast_precision_loss)]
            let rib = (along as f32 * std::f32::consts::TAU / 6.0).sin();
            grey(0.82 + 0.14 * rib)
        }
        // Posts and the light between them.
        Weave::Planks => grey(if along % 16 < 3 { 0.7 } else { 0.95 }),
    }
}

/// The plan's blueprint: a fine grid every metre, a bold one every repeat.
#[must_use]
pub(super) fn blueprint_shade(x: u32, y: u32) -> [f32; 3] {
    let bold = x % SIZE < 2 || y % SIZE < 2;
    let fine = x.is_multiple_of(METRE) || y.is_multiple_of(METRE);
    if bold {
        [1.0; 3]
    } else if fine {
        [0.92, 0.95, 1.0]
    } else {
        [0.74, 0.76, 0.8]
    }
}

/// A repeating image of `shade`.
fn image(shade: impl Fn(u32, u32) -> [f32; 3]) -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixels.extend(
                shade(x, y)
                    .map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)
                    .into_iter()
                    .chain([255]),
            );
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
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

#[cfg(test)]
mod tests {
    use super::*;

    const WEAVES: [Weave; 7] = [
        Weave::Carpet,
        Weave::Parquet,
        Weave::Terrazzo,
        Weave::Tatami,
        Weave::Facets,
        Weave::TreadPlate,
        Weave::Planks,
    ];

    fn mean(shade: impl Fn(u32, u32) -> [f32; 3]) -> f32 {
        let mut sum = 0.0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                sum += shade(x, y).iter().sum::<f32>() / 3.0;
            }
        }
        sum / (SIZE * SIZE) as f32
    }

    /// Every weave is a texture, not a tint: on average near the floor's own colour, so
    /// the theme's colour is what the floor reads as, with detail in it.
    #[test]
    fn every_weave_keeps_its_floors_colour() {
        for weave in WEAVES {
            let floor = mean(|x, y| floor_shade(weave, x, y));
            let wall = mean(|x, y| wall_shade(weave, x, y));
            assert!((0.72..=1.0).contains(&floor), "{weave:?} floor {floor}");
            assert!((0.72..=1.0).contains(&wall), "{weave:?} wall {wall}");
        }
    }

    /// A weave repeats without a seam: its first column matches what would follow its
    /// last, as often as any two neighbouring columns do.
    #[test]
    fn noise_wraps_at_the_edge() {
        for y in 0..SIZE {
            let first = noise(0, y, 4, 1);
            let last = noise(SIZE - 1, y, 4, 1);
            assert!((first - last).abs() < 0.1, "row {y}");
        }
    }

    /// Every wall's stripes vary along each side of a hex, whichever way the hex lies.
    #[test]
    fn walls_are_striped_along_every_side() {
        for degrees in [0.0_f32, 30.0, 60.0, 90.0, 120.0, 150.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            assert!((3.0 * cos + sin).abs() > 0.5, "{degrees}");
        }
    }
}

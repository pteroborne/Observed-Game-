//! What the board lies on, floor by floor (`observed_style::board_theme::Tabletop`): one
//! image laid in metres round the board, lit under it and falling off to the theme's dark
//! at its edge, where a plain plane in that dark carries on to the horizon (`table`).
//!
//! The Backrooms' board lies on damp carpet, the Library's on a desk's leather inside a
//! tooled gold border, Lumen's on a lightbox, Zen's in raked sand combed round it as round
//! a stone, the Monument's on black stone with lines of light running in to it and
//! stepping back from it three times, the Reactor's on grating over a glow, and the Sky's
//! on cloud.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use observed_style::board_theme::{BoardTheme, Tabletop};

/// The image's side in pixels, and in metres.
const PIXELS: u32 = 768;
pub(super) const METRES: f32 = 900.0;

/// A hash of a lattice point, 0 to 1.
fn hash(x: i32, z: i32, seed: u32) -> f32 {
    #[allow(clippy::cast_sign_loss)]
    let (a, b) = (x as u32, z as u32);
    super::weaves::hash(a ^ seed.wrapping_mul(0x27d4_eb2d), b.wrapping_add(seed))
}

/// Smooth noise in metres, its lattice `scale` metres apart, 0 to 1.
fn noise(x: f32, z: f32, scale: f32, seed: u32) -> f32 {
    let (u, v) = (x / scale, z / scale);
    let (i, j) = (u.floor(), v.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (smooth(u - i), smooth(v - j));
    #[allow(clippy::cast_possible_truncation)]
    let (i, j) = (i as i32, j as i32);
    let at = |di: i32, dj: i32| hash(i + di, j + dj, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fu;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fu;
    top + (bottom - top) * fv
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

fn rgb(color: Color) -> [f32; 3] {
    let c = color.to_srgba();
    [c.red, c.green, c.blue]
}

/// How near a line `width` wide a coordinate is to one every `every` metres, 1 on it.
fn line(at: f32, every: f32, width: f32) -> f32 {
    let off = (at.rem_euclid(every)).min(every - at.rem_euclid(every));
    (1.0 - off / width).clamp(0.0, 1.0)
}

/// The table's colour at `x`, `z` metres from the board's middle, for a board `reach`
/// metres from its middle to its edge.
#[must_use]
pub(super) fn tabletop(theme: &BoardTheme, x: f32, z: f32, reach: f32) -> [f32; 3] {
    let (lit, dark, mark) = (
        rgb(theme.table_lit),
        rgb(theme.table_dark),
        rgb(theme.table_mark),
    );
    let r = x.hypot(z);
    // Lit under the board, dark by the image's edge.
    let falloff = (reach * 2.6).min(METRES * 0.47);
    let light = (1.0 - ((r - reach * 0.6) / (falloff - reach * 0.6)).clamp(0.0, 1.0)).powf(1.4);
    let ground = mix(dark, lit, light);
    let grain = hash(
        (x * 1.3).floor() as i32,
        (z * 1.3).floor() as i32,
        theme.table as u32,
    ) - 0.5;
    let grained = |c: [f32; 3], amount: f32| c.map(|v| v * (1.0 + grain * amount));
    match theme.table {
        Tabletop::Carpet => {
            let damp = ((noise(x, z, 38.0, 3) - 0.55) / 0.2).clamp(0.0, 1.0);
            let ring = (1.0 - ((noise(x, z, 38.0, 3) - 0.55).abs() / 0.015)).clamp(0.0, 1.0);
            let stained = mix(
                ground,
                mix(ground, mark, light.max(0.3)),
                damp * 0.7 + ring * 0.3,
            );
            grained(stained, 0.18)
        }
        Tabletop::Leather => {
            let tooled = {
                let edge = x.abs().max(z.abs() * 1.15);
                line(edge - reach - 16.0, 1.0e6, 0.9).max(line(edge - reach - 20.0, 1.0e6, 0.5))
            };
            let creased = noise(x, z, 9.0, 5) * 0.12;
            mix(
                grained(ground, 0.1).map(|v| v * (0.94 + creased)),
                mark,
                tooled * light.max(0.4),
            )
        }
        Tabletop::Lightbox => {
            let grid = line(x, 12.0, 0.35).max(line(z, 12.0, 0.35));
            mix(ground, mark, grid)
        }
        Tabletop::RakedSand => {
            // Combed round the board, and round three stones set in the sand, each the
            // nearest it lies to; straight beyond.
            let stones = [(-1.55_f32, 9.0), (0.6, 7.0), (2.4, 11.0)];
            let mut field = r - reach;
            let mut on_stone = false;
            for (angle, size) in stones {
                let (sz, sx) = angle.sin_cos();
                let at = Vec2::new(sx, sz) * (reach + 70.0);
                let from = Vec2::new(x, z).distance(at) - size;
                on_stone |= from < 0.0;
                field = field.min(from);
            }
            if on_stone {
                return grained(dark.map(|v| v * 2.2 + 0.03), 0.4);
            }
            let combed = if field < 90.0 {
                (field * std::f32::consts::TAU / 3.2).cos()
            } else {
                (z * std::f32::consts::TAU / 3.2).cos()
            };
            let groove = (combed * 0.5 + 0.5).powf(2.0);
            grained(mix(ground, mix(ground, mark, light), groove * 0.8), 0.12)
        }
        Tabletop::Basalt => {
            // Rays running in to a vanishing point under the board, and three steps back.
            let angle = z.atan2(x).to_degrees();
            let ray = line(angle, 15.0, 0.25) * (1.0 - (r / (METRES * 0.5)).min(1.0));
            let hex = x.abs().max(x.abs() * 0.5 + z.abs() * 0.866);
            let steps = [12.0, 32.0, 64.0]
                .map(|step| line(hex - reach - step, 1.0e6, 0.7))
                .into_iter()
                .fold(0.0_f32, f32::max);
            let stone = grained(ground, 0.25).map(|v| v * (0.85 + 0.3 * noise(x, z, 14.0, 7)));
            mix(
                stone,
                mark,
                (ray * 0.8).max(steps * 0.9) * (0.35 + 0.65 * light),
            )
        }
        Tabletop::Grating => {
            let bars = line(x, 2.5, 0.45).max(line(z, 2.5, 0.45));
            let beams = line(x, 25.0, 1.4).max(line(z, 25.0, 1.4));
            let heat = 0.7 + 0.3 * noise(x, z, 20.0, 9);
            let glow = ground.map(|v| v * heat);
            mix(glow, grained(mark, 0.3), bars.max(beams))
        }
        Tabletop::Clouds => {
            let billow = noise(x, z, 70.0, 11) * 0.65 + noise(x, z, 24.0, 12) * 0.35;
            let cloud = ((billow - 0.5) / 0.18).clamp(0.0, 1.0);
            mix(ground, mark, cloud * (0.1 + 0.9 * light))
        }
    }
}

/// The table's image for `theme`, round a board `reach` metres to its edge.
#[must_use]
pub(super) fn image(theme: &BoardTheme, reach: f32) -> Image {
    let mut pixels = Vec::with_capacity((PIXELS * PIXELS * 4) as usize);
    #[allow(clippy::cast_precision_loss)]
    let metre = METRES / PIXELS as f32;
    for y in 0..PIXELS {
        for x in 0..PIXELS {
            #[allow(clippy::cast_precision_loss)]
            let (mx, mz) = (
                (x as f32 + 0.5) * metre - METRES * 0.5,
                (y as f32 + 0.5) * metre - METRES * 0.5,
            );
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixels.extend(
                tabletop(theme, mx, mz, reach)
                    .map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8)
                    .into_iter()
                    .chain([255]),
            );
        }
    }
    Image::new(
        Extent3d {
            width: PIXELS,
            height: PIXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use observed_content::ArchitectureRegister;
    use observed_style::board_theme::board_theme;

    /// Every table meets the plain plane past its edge without a seam: at the image's edge
    /// it is the theme's dark, give or take its texture.
    #[test]
    fn every_table_fades_to_its_dark_at_the_edge() {
        for register in ArchitectureRegister::ALL {
            let theme = board_theme(register);
            let dark = rgb(theme.table_dark);
            for reach in [125.0, 200.0] {
                for (x, z) in [
                    (METRES * 0.5, 0.0),
                    (0.0, -METRES * 0.5),
                    (-METRES * 0.5, 7.0),
                ] {
                    let edge = tabletop(&theme, x, z, reach);
                    let lit = rgb(theme.table_lit);
                    let off: f32 = (0..3).map(|c| (edge[c] - dark[c]).abs()).sum();
                    let span: f32 = (0..3).map(|c| (lit[c] - dark[c]).abs()).sum::<f32>() + 0.05;
                    assert!(off < span * 0.6, "{register:?} at {x},{z}: {off} of {span}");
                }
            }
        }
    }
}

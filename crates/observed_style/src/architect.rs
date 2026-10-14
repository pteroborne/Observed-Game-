//! Quiet tactical chrome for the Architect cutaway. Signals use both colour and
//! a shape/text cue: amber ring = selection, cyan eye = Observer, red pyramid =
//! Guardian, red cross = instability, violet cage = protected prison.
//!
//! Unbuilt space is two things and reads as two things. Open air is sky: a cool
//! well, deepest straight down, hazing outward, under the deck's cast shadow.
//! Sealed rock is an opaque block. Anything between them would say "hole".
use bevy::color::{Color, Mix};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub enum Role {
    Background,
    Panel,
    Card,
    Hover,
    Border,
    Text,
    Muted,
    Selected,
    Observer,
    Guardian,
    Valid,
    Prison,
    Context,
    Fixture,
    /// Open air straight down: the darkest thing on the board.
    SkyDeep,
    /// Open air towards the edge of view, where haze gathers.
    SkyHaze,
    /// Sealed rock: unbuilt mass that is not air, and cannot be fallen through.
    Rock,
}

#[must_use]
pub fn color(role: Role) -> Color {
    match role {
        Role::Background => Color::srgb(0.022, 0.031, 0.038),
        Role::Panel => Color::srgb(0.038, 0.050, 0.059),
        Role::Card => Color::srgb(0.052, 0.067, 0.077),
        Role::Hover => Color::srgb(0.092, 0.116, 0.126),
        Role::Border => Color::srgb(0.23, 0.29, 0.32),
        Role::Text => Color::srgb(0.94, 0.93, 0.86),
        Role::Muted => Color::srgb(0.59, 0.66, 0.68),
        Role::Selected => Color::srgb(1.0, 0.72, 0.28),
        Role::Observer => Color::srgb(0.28, 0.91, 0.96),
        Role::Guardian => Color::srgb(1.0, 0.35, 0.29),
        Role::Valid => Color::srgb(0.38, 0.88, 0.67),
        Role::Prison => Color::srgb(0.68, 0.57, 0.90),
        Role::Context => Color::srgb(0.09, 0.13, 0.15),
        Role::Fixture => Color::srgb(1.0, 0.85, 0.52),
        Role::SkyDeep => Color::srgb(0.012, 0.024, 0.038),
        Role::SkyHaze => Color::srgb(0.090, 0.157, 0.207),
        Role::Rock => Color::srgb(0.16, 0.17, 0.165),
    }
}

/// Open air in the deck's shadow: `depth` (0..=1) of the way from the haze to black.
#[must_use]
pub fn shadowed(depth: f32) -> Color {
    let haze = color(Role::SkyDeep)
        .mix(&color(Role::SkyHaze), 0.45)
        .to_linear();
    let t = 1.0 - depth.clamp(0.0, 1.0);
    Color::linear_rgb(haze.red * t, haze.green * t, haze.blue * t)
}

/// `role` seen through `amount` (0..=1) of haze: how a deck further down the
/// drop reads, so depth comes from atmosphere rather than from dimming alone.
#[must_use]
pub fn hazed(role: Role, amount: f32) -> Color {
    let near = color(role).to_linear();
    let haze = color(Role::SkyHaze).to_linear();
    let t = amount.clamp(0.0, 1.0);
    Color::linear_rgb(
        near.red + (haze.red - near.red) * t,
        near.green + (haze.green - near.green) * t,
        near.blue + (haze.blue - near.blue) * t,
    )
}

/// Model-scale concrete: brighter than the first-person shell because the
/// cutaway compresses walkable surfaces to a few pixels. District hue remains
/// subordinate to selection and actor signals.
#[must_use]
pub fn surface(register: observed_content::ArchitectureRegister, floor: bool) -> Color {
    let tint = crate::architecture_surface(register, crate::ArchitectureSurfaceRole::Wall)
        .base_color
        .to_srgba();
    let base = if floor {
        [0.34, 0.33, 0.29]
    } else {
        [0.43, 0.43, 0.39]
    };
    Color::srgb(
        base[0] + tint.red * 0.22,
        base[1] + tint.green * 0.22,
        base[2] + tint.blue * 0.22,
    )
}

/// A room's floor: the district's concrete lifted and warmed, so rooms stand out of the
/// halls that join them the way a board game's terrain types stand apart.
#[must_use]
pub fn room_floor(register: observed_content::ArchitectureRegister) -> Color {
    surface(register, true).mix(&color(Role::Fixture), 0.22)
}

/// Structure known only from the blueprints, never walked: drafting-paper blue, floors
/// deep and walls pale, so the team's territory reads as painted tiles and the rest of
/// the building as a plan.
#[must_use]
pub fn plan(floor: bool) -> Color {
    if floor {
        Color::srgb(0.060, 0.135, 0.225)
    } else {
        Color::srgb(0.27, 0.45, 0.60)
    }
}

/// Linear vertex multiplier for a sawn wall cap; walkable floors stay brighter.
pub const CUT_SURFACE_MULTIPLIER: [f32; 4] = [0.18, 0.20, 0.21, 1.0];

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: Color) -> f32 {
        let c = c.to_linear();
        c.red * 0.2126 + c.green * 0.7152 + c.blue * 0.0722
    }
    #[test]
    fn tactical_signals_and_copy_remain_readable_on_the_panel() {
        for role in [
            Role::Text,
            Role::Muted,
            Role::Selected,
            Role::Observer,
            Role::Guardian,
            Role::Valid,
            Role::Prison,
        ] {
            let contrast = (luminance(color(role)) + 0.05) / (luminance(color(Role::Panel)) + 0.05);
            assert!(contrast > 4.5, "{role:?} contrast: {contrast}");
        }
    }
}

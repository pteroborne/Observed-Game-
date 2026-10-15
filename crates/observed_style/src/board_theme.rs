//! Each floor's dress on the Architect's board: what its table, its board, its tiles and
//! its air look like, so a floor reads as the place it is before a word of it is read.
//!
//! The climb is a passage through distinct places (`ArchitectureRegister::CLIMB`), each
//! somebody's answer to a building that only stays put while it is looked at
//! (`docs/district_fiction.md`). The 2026-10-15 playtest asked the board to lean into
//! that: the Backrooms' damp carpet and buzzing tubes, the Library's leather and gold
//! leaf, Lumen's shadowless noon, Zen's raked sand and rain, the Monument's light in the
//! joint, the Reactor's hazard stripes and embers, and the Sky's clouds.
//!
//! A theme varies only the dress. Signals (`architect::Role`) keep their colours on every
//! floor, and the tests below hold each floor's ground dark or plain enough for them.

use bevy::color::Color;
use observed_content::ArchitectureRegister;

/// What a walked floor is laid with, repeating from tile to tile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Weave {
    /// Short-pile carpet, speckled and stained.
    Carpet,
    /// Wood blocks in a herringbone.
    Parquet,
    /// Large square tiles, chips set in them.
    Terrazzo,
    /// Rush mats, a dark cloth edge round each, laid in a running bond.
    Tatami,
    /// Triangular facets, each a little lighter or darker than the next.
    Facets,
    /// Steel tread plate: raised diamonds on a plate.
    TreadPlate,
    /// Deck boards, ends staggered, grain along them.
    Planks,
}

/// What the table under the board is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tabletop {
    /// Wall-to-wall carpet, damp in patches.
    Carpet,
    /// A desk's leather, a tooled gold border round the board.
    Leather,
    /// A lightbox: even, a grid of large tiles, no fall-off.
    Lightbox,
    /// Raked sand, combed in rings round the board as round a stone.
    RakedSand,
    /// Black stone, lines of light running in from a vanishing point.
    Basalt,
    /// Floor grating over a glow.
    Grating,
    /// Open sky and cloud.
    Clouds,
}

/// What hangs in the air over the board.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Weather {
    /// Nothing moves.
    Still,
    /// Dust, drifting.
    Dust,
    /// Scraps of paper, falling and turning.
    Pages,
    /// Rain.
    Rain,
    /// Motes of light, rising.
    Motes,
    /// Embers, rising and flaring.
    Embers,
    /// Cloud, drifting past below the board.
    Clouds,
}

/// A floor's dress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardTheme {
    /// What the floor is called at the desk.
    pub place: &'static str,
    /// One line of what the place is.
    pub motto: &'static str,
    /// The desk's accent on this floor: the title, the panels' edges.
    pub accent: Color,
    /// What shows past the table's edge.
    pub sky: Color,
    pub table: Tabletop,
    /// The table lit under the board, dark at its edges, and the marks in it.
    pub table_lit: Color,
    pub table_dark: Color,
    pub table_mark: Color,
    /// The board's body.
    pub frame: Color,
    pub frame_metallic: f32,
    pub frame_roughness: f32,
    /// The rim round the board, alternating along it: stripes when the two differ.
    pub trim: [Color; 2],
    /// The rim gives its own light.
    pub trim_glows: bool,
    /// A known cell with nothing built on it.
    pub slot: Color,
    /// A walked hall's floor, a room's, and the walls.
    pub hall: Color,
    pub room: Color,
    pub wall: Color,
    pub weave: Weave,
    /// The lamps' light, and whether the tubes buzz.
    pub lamp: Color,
    pub lamp_flickers: bool,
    pub weather: Weather,
    pub weather_color: Color,
    /// Whether anything casts a shadow here.
    pub shadows: bool,
}

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}

/// The dress of a floor built in `register`.
#[must_use]
pub fn board_theme(register: ArchitectureRegister) -> BoardTheme {
    use ArchitectureRegister as R;
    match register {
        R::LiminalGrid => BoardTheme {
            place: "THE BACKROOMS",
            motto: "Nobody was ever supposed to be here.",
            accent: rgb(0.93, 0.84, 0.42),
            sky: rgb(0.05, 0.045, 0.025),
            table: Tabletop::Carpet,
            table_lit: rgb(0.40, 0.34, 0.16),
            table_dark: rgb(0.05, 0.045, 0.02),
            table_mark: rgb(0.22, 0.18, 0.07),
            frame: rgb(0.64, 0.61, 0.50),
            frame_metallic: 0.0,
            frame_roughness: 0.95,
            trim: [rgb(0.50, 0.44, 0.26); 2],
            trim_glows: false,
            slot: rgb(0.17, 0.155, 0.09),
            hall: rgb(0.64, 0.56, 0.29),
            room: rgb(0.72, 0.64, 0.35),
            wall: rgb(0.82, 0.76, 0.48),
            weave: Weave::Carpet,
            lamp: rgb(0.94, 0.97, 0.84),
            lamp_flickers: true,
            weather: Weather::Dust,
            weather_color: rgb(0.92, 0.86, 0.62),
            shadows: true,
        },
        R::InfiniteGallery => BoardTheme {
            place: "THE LIBRARY",
            motto: "Every shelf is labelled. None of the labels are current.",
            accent: rgb(0.88, 0.71, 0.38),
            sky: rgb(0.02, 0.035, 0.025),
            table: Tabletop::Leather,
            table_lit: rgb(0.11, 0.26, 0.18),
            table_dark: rgb(0.01, 0.03, 0.02),
            table_mark: rgb(0.66, 0.51, 0.24),
            frame: rgb(0.34, 0.09, 0.07),
            frame_metallic: 0.0,
            frame_roughness: 0.55,
            trim: [rgb(0.86, 0.67, 0.30); 2],
            trim_glows: false,
            slot: rgb(0.16, 0.11, 0.07),
            hall: rgb(0.56, 0.36, 0.20),
            room: rgb(0.64, 0.45, 0.26),
            wall: rgb(0.40, 0.24, 0.15),
            weave: Weave::Parquet,
            lamp: rgb(1.0, 0.82, 0.50),
            lamp_flickers: false,
            weather: Weather::Pages,
            weather_color: rgb(0.93, 0.88, 0.74),
            shadows: true,
        },
        R::OverlitGrid => BoardTheme {
            place: "LUMEN",
            motto: "It is always noon here.",
            accent: rgb(0.96, 0.95, 0.88),
            sky: rgb(0.62, 0.62, 0.60),
            table: Tabletop::Lightbox,
            table_lit: rgb(0.80, 0.80, 0.78),
            table_dark: rgb(0.62, 0.62, 0.60),
            table_mark: rgb(0.70, 0.70, 0.68),
            frame: rgb(0.93, 0.93, 0.91),
            frame_metallic: 0.0,
            frame_roughness: 0.3,
            trim: [rgb(0.78, 0.80, 0.84); 2],
            trim_glows: false,
            slot: rgb(0.30, 0.31, 0.32),
            hall: rgb(0.66, 0.66, 0.62),
            room: rgb(0.74, 0.73, 0.68),
            wall: rgb(0.88, 0.88, 0.84),
            weave: Weave::Terrazzo,
            lamp: rgb(1.0, 1.0, 0.97),
            lamp_flickers: false,
            weather: Weather::Still,
            weather_color: rgb(1.0, 1.0, 1.0),
            shadows: false,
        },
        R::ShadowScreen => BoardTheme {
            place: "ZEN",
            motto: "The light is behind the screens.",
            accent: rgb(0.92, 0.38, 0.24),
            sky: rgb(0.035, 0.035, 0.035),
            table: Tabletop::RakedSand,
            table_lit: rgb(0.58, 0.55, 0.48),
            table_dark: rgb(0.07, 0.07, 0.065),
            table_mark: rgb(0.38, 0.36, 0.31),
            frame: rgb(0.05, 0.04, 0.04),
            frame_metallic: 0.0,
            frame_roughness: 0.2,
            trim: [rgb(0.78, 0.22, 0.12); 2],
            trim_glows: false,
            slot: rgb(0.13, 0.12, 0.10),
            hall: rgb(0.62, 0.58, 0.40),
            room: rgb(0.68, 0.63, 0.43),
            wall: rgb(0.32, 0.21, 0.14),
            weave: Weave::Tatami,
            lamp: rgb(1.0, 0.76, 0.50),
            lamp_flickers: false,
            weather: Weather::Rain,
            weather_color: rgb(0.70, 0.76, 0.84),
            shadows: true,
        },
        R::FacetMonument => BoardTheme {
            place: "THE MONUMENT",
            motto: "Built for a guest who never came.",
            accent: rgb(0.98, 0.86, 0.56),
            sky: rgb(0.01, 0.012, 0.02),
            table: Tabletop::Basalt,
            table_lit: rgb(0.11, 0.11, 0.13),
            table_dark: rgb(0.01, 0.01, 0.015),
            table_mark: rgb(0.95, 0.80, 0.45),
            frame: rgb(0.13, 0.13, 0.15),
            frame_metallic: 0.3,
            frame_roughness: 0.2,
            trim: [rgb(1.0, 0.86, 0.52); 2],
            trim_glows: true,
            slot: rgb(0.08, 0.08, 0.10),
            hall: rgb(0.58, 0.56, 0.52),
            room: rgb(0.67, 0.63, 0.55),
            wall: rgb(0.45, 0.44, 0.43),
            weave: Weave::Facets,
            lamp: rgb(1.0, 0.90, 0.70),
            lamp_flickers: false,
            weather: Weather::Motes,
            weather_color: rgb(1.0, 0.88, 0.60),
            shadows: true,
        },
        R::Megastructure => BoardTheme {
            place: "THE REACTOR",
            motto: "Nothing here is human-sized.",
            accent: rgb(1.0, 0.56, 0.14),
            sky: rgb(0.03, 0.012, 0.006),
            table: Tabletop::Grating,
            table_lit: rgb(0.34, 0.13, 0.04),
            table_dark: rgb(0.02, 0.015, 0.012),
            table_mark: rgb(0.06, 0.06, 0.065),
            frame: rgb(0.20, 0.21, 0.23),
            frame_metallic: 0.7,
            frame_roughness: 0.45,
            trim: [rgb(0.95, 0.72, 0.10), rgb(0.06, 0.06, 0.06)],
            trim_glows: false,
            slot: rgb(0.10, 0.10, 0.11),
            hall: rgb(0.43, 0.44, 0.46),
            room: rgb(0.52, 0.49, 0.44),
            wall: rgb(0.31, 0.32, 0.34),
            weave: Weave::TreadPlate,
            lamp: rgb(1.0, 0.45, 0.20),
            lamp_flickers: false,
            weather: Weather::Embers,
            weather_color: rgb(1.0, 0.50, 0.15),
            shadows: true,
        },
        R::Thinning => BoardTheme {
            place: "THE SKY",
            motto: "Own so little there is nothing to take.",
            accent: rgb(0.56, 0.80, 0.98),
            sky: rgb(0.40, 0.60, 0.80),
            table: Tabletop::Clouds,
            table_lit: rgb(0.60, 0.75, 0.90),
            table_dark: rgb(0.28, 0.46, 0.68),
            table_mark: rgb(0.95, 0.96, 0.98),
            frame: rgb(0.62, 0.52, 0.40),
            frame_metallic: 0.0,
            frame_roughness: 0.9,
            trim: [rgb(0.93, 0.93, 0.90); 2],
            trim_glows: false,
            slot: rgb(0.17, 0.14, 0.12),
            hall: rgb(0.66, 0.56, 0.42),
            room: rgb(0.73, 0.62, 0.46),
            wall: rgb(0.50, 0.38, 0.26),
            weave: Weave::Planks,
            lamp: rgb(1.0, 0.95, 0.85),
            lamp_flickers: false,
            weather: Weather::Clouds,
            weather_color: rgb(1.0, 1.0, 1.0),
            shadows: true,
        },
        // Not on the climb: each borrows the nearest place's dress, in its own material.
        R::Monolith => BoardTheme {
            place: "THE MONOLITH",
            motto: "Mass, held still by its own weight.",
            hall: rgb(0.50, 0.50, 0.49),
            room: rgb(0.58, 0.58, 0.56),
            wall: rgb(0.42, 0.42, 0.41),
            weave: Weave::Terrazzo,
            weather: Weather::Dust,
            weather_color: rgb(0.8, 0.8, 0.78),
            trim_glows: false,
            ..board_theme(R::FacetMonument)
        },
        R::Institutional => BoardTheme {
            place: "THE WARD",
            motto: "Visiting hours are over.",
            hall: rgb(0.55, 0.62, 0.55),
            room: rgb(0.62, 0.68, 0.60),
            wall: rgb(0.76, 0.80, 0.72),
            ..board_theme(R::OverlitGrid)
        },
        R::Wellshaft => BoardTheme {
            place: "THE SILO",
            motto: "Never stop looking, in shifts, forever.",
            hall: rgb(0.48, 0.36, 0.28),
            room: rgb(0.56, 0.42, 0.32),
            wall: rgb(0.40, 0.28, 0.22),
            weather: Weather::Dust,
            weather_color: rgb(0.85, 0.65, 0.45),
            ..board_theme(R::Megastructure)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architect::{Role, color};

    fn luminance(c: Color) -> f32 {
        let c = c.to_linear();
        c.red * 0.2126 + c.green * 0.7152 + c.blue * 0.0722
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    /// Every floor's empty slots stay dark enough that a play's ring, the selection and an
    /// Observer read on them: the slot is where a play lands.
    #[test]
    fn signals_read_on_every_floors_empty_slots() {
        for register in ArchitectureRegister::ALL {
            let theme = board_theme(register);
            for role in [Role::Valid, Role::Selected, Role::Observer] {
                let c = contrast(color(role), theme.slot);
                assert!(c > 4.0, "{register:?} {role:?} on its slot: {c}");
            }
        }
    }

    /// A walked floor is never so pale it washes out (the 2026-10-13 playtest's complaint),
    /// nor so dark it reads as a hole: a walked tile stands out of its slot.
    #[test]
    fn walked_floors_stand_between_washed_out_and_a_hole() {
        for register in ArchitectureRegister::ALL {
            let theme = board_theme(register);
            for ground in [theme.hall, theme.room] {
                let l = luminance(ground);
                assert!((0.12..0.5).contains(&l), "{register:?}: {l}");
                assert!(contrast(ground, theme.slot) > 2.0, "{register:?}");
            }
        }
    }

    /// An empty slot is never the blueprint's blue: the plan is blue, on every floor, and an
    /// empty slot must not read as a plan (the Sky's first slots did).
    #[test]
    fn an_empty_slot_is_never_blueprint_blue() {
        for register in ArchitectureRegister::ALL {
            let slot = board_theme(register).slot.to_srgba();
            assert!(
                slot.blue - slot.red.max(slot.green) < 0.05,
                "{register:?}: {slot:?}"
            );
        }
    }

    /// The desk names every floor and says what it is, in ASCII.
    #[test]
    fn every_floor_has_an_ascii_name_and_motto() {
        for register in ArchitectureRegister::ALL {
            let theme = board_theme(register);
            assert!(theme.place.is_ascii() && !theme.place.is_empty());
            assert!(
                theme.motto.is_ascii() && theme.motto.len() < 60,
                "{register:?}"
            );
        }
    }

    /// Each floor of the climb is dressed as its own place: no two share a table, a weave
    /// or a name.
    #[test]
    fn each_floor_of_the_climb_is_its_own_place() {
        let mut seen: Vec<ArchitectureRegister> = Vec::new();
        for register in ArchitectureRegister::CLIMB {
            if seen.contains(&register) {
                continue;
            }
            let theme = board_theme(register);
            for other in &seen {
                let them = board_theme(*other);
                assert_ne!(theme.place, them.place);
                assert_ne!(theme.table, them.table, "{register:?} {other:?}");
                assert_ne!(theme.weave, them.weave, "{register:?} {other:?}");
            }
            seen.push(register);
        }
    }
}

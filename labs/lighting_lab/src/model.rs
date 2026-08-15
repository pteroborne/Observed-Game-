//! Pure scene selection and capture-launch configuration.

use std::path::Path;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum Diorama {
    #[default]
    JapaneseSlats = 1,
    BrutalistMass = 2,
    Backrooms = 3,
    Severance = 4,
    HaloHall = 5,
    BlameVoid = 6,
    SiloShaft = 7,
    BabelGallery = 8,
    RudonsPlane = 9,
}

impl Diorama {
    pub const ALL: [Self; 9] = [
        Self::JapaneseSlats,
        Self::BrutalistMass,
        Self::Backrooms,
        Self::Severance,
        Self::HaloHall,
        Self::BlameVoid,
        Self::SiloShaft,
        Self::BabelGallery,
        Self::RudonsPlane,
    ];

    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|scene| scene.number() == number)
    }

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::JapaneseSlats => "Shadow as Material",
            Self::BrutalistMass => "Weight of the Aperture",
            Self::Backrooms => "The Overlit Nowhere",
            Self::Severance => "The Pristine Institution",
            Self::HaloHall => "Monumental Indifference",
            Self::BlameVoid => "The Megastructure Void",
            Self::SiloShaft => "Islands in the Well",
            Self::BabelGallery => "Infinity by Repetition",
            Self::RudonsPlane => "The Long Decay",
        }
    }

    pub const fn reference(self) -> &'static str {
        match self {
            Self::JapaneseSlats => "Japanese architecture",
            Self::BrutalistMass => "Brutalist architecture",
            Self::Backrooms => "Backrooms",
            Self::Severance => "Severance / Lumon",
            Self::HaloHall => "Halo CE / Forerunner",
            Self::BlameVoid => "BLAME!",
            Self::SiloShaft => "Silo",
            Self::BabelGallery => "Library of Babel",
            Self::RudonsPlane => "Rudon's Plane",
        }
    }

    pub const fn register(self) -> &'static str {
        match self {
            Self::JapaneseSlats | Self::BrutalistMass => "DARK / DIRECTIONAL",
            Self::Backrooms | Self::Severance => "OVERLIT / SHADOWLESS",
            Self::HaloHall | Self::BlameVoid => "DARK / MONUMENTAL",
            Self::SiloShaft => "DARK / RHYTHMIC",
            Self::BabelGallery => "REPETITION",
            Self::RudonsPlane => "REPETITION / GRADIENT",
        }
    }

    pub const fn thesis(self) -> &'static str {
        match self {
            Self::JapaneseSlats => "a low warm key turns thin slat shadows into floor geometry",
            Self::BrutalistMass => {
                "one hard shaft reveals mass; everything else earns its darkness"
            }
            Self::Backrooms => "flat yellow abundance removes hierarchy and makes sameness uncanny",
            Self::Severance => "cold symmetry and a continuous strip imply immaculate maintenance",
            Self::HaloHall => "one broad shaft and cove seams make human scale feel irrelevant",
            Self::BlameVoid => {
                "fog and one remote source reduce architecture to impossible silhouettes"
            }
            Self::SiloShaft => {
                "tight warm practicals punctuate depth without filling the dark between"
            }
            Self::BabelGallery => {
                "alternating thresholds repeat one lit hexagon beyond every choice"
            }
            Self::RudonsPlane => {
                "spacing, trim, and chroma decay until the corridor forgets itself"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VolumetricMode {
    Off,
    #[default]
    Heavy,
}

impl VolumetricMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Heavy => "HEAVY",
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Off => Self::Heavy,
            Self::Heavy => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MatrixCorner {
    pub volumetrics: VolumetricMode,
    pub bloom: bool,
}

impl Default for MatrixCorner {
    fn default() -> Self {
        Self {
            volumetrics: VolumetricMode::Heavy,
            bloom: true,
        }
    }
}

impl MatrixCorner {
    pub const ALL: [Self; 4] = [
        Self {
            volumetrics: VolumetricMode::Off,
            bloom: false,
        },
        Self {
            volumetrics: VolumetricMode::Off,
            bloom: true,
        },
        Self {
            volumetrics: VolumetricMode::Heavy,
            bloom: false,
        },
        Self {
            volumetrics: VolumetricMode::Heavy,
            bloom: true,
        },
    ];

    pub const fn label(self) -> &'static str {
        match (self.volumetrics, self.bloom) {
            (VolumetricMode::Off, false) => "FOG OFF / BLOOM OFF",
            (VolumetricMode::Off, true) => "FOG OFF / BLOOM ON",
            (VolumetricMode::Heavy, false) => "FOG HEAVY / BLOOM OFF",
            (VolumetricMode::Heavy, true) => "FOG HEAVY / BLOOM ON",
        }
    }

    pub const fn slug(self) -> &'static str {
        match (self.volumetrics, self.bloom) {
            (VolumetricMode::Off, false) => "fog_off_bloom_off",
            (VolumetricMode::Off, true) => "fog_off_bloom_on",
            (VolumetricMode::Heavy, false) => "fog_heavy_bloom_off",
            (VolumetricMode::Heavy, true) => "fog_heavy_bloom_on",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaunchOptions {
    pub scene: Diorama,
    pub matrix: MatrixCorner,
    pub capture_path: Option<String>,
    pub benchmark: bool,
}

impl LaunchOptions {
    pub fn from_values(
        capture_path: Option<String>,
        scene: Option<&str>,
        matrix: Option<&str>,
        benchmark: bool,
    ) -> Result<Self, String> {
        let inferred = capture_path.as_deref().and_then(infer_scene_from_path);
        let scene = match scene {
            Some(value) => parse_scene(value)?,
            None => inferred.unwrap_or_default(),
        };
        let matrix = match matrix {
            Some(value) => parse_matrix(value)?,
            None => capture_path
                .as_deref()
                .and_then(infer_matrix_from_path)
                .unwrap_or_default(),
        };
        if matrix != MatrixCorner::default() && scene != Diorama::HaloHall {
            return Err("the volumetrics x bloom matrix belongs to scene 5".to_string());
        }
        if benchmark && capture_path.is_some() {
            return Err(
                "OBSERVED2_LIGHTING_BENCH and OBSERVED2_CAPTURE are mutually exclusive".to_string(),
            );
        }
        if benchmark {
            return Ok(Self {
                scene: Diorama::default(),
                matrix: MatrixCorner::default(),
                capture_path: None,
                benchmark: true,
            });
        }
        Ok(Self {
            scene,
            matrix,
            capture_path,
            benchmark,
        })
    }

    pub fn from_env() -> Result<Self, String> {
        Self::from_values(
            std::env::var("OBSERVED2_CAPTURE").ok(),
            std::env::var("OBSERVED2_LIGHTING_SCENE").ok().as_deref(),
            std::env::var("OBSERVED2_LIGHTING_MATRIX").ok().as_deref(),
            std::env::var_os("OBSERVED2_LIGHTING_BENCH").is_some(),
        )
    }
}

fn parse_scene(value: &str) -> Result<Diorama, String> {
    value
        .parse::<u8>()
        .ok()
        .and_then(Diorama::from_number)
        .ok_or_else(|| format!("OBSERVED2_LIGHTING_SCENE must be 1..=9, got {value:?}"))
}

fn parse_matrix(value: &str) -> Result<MatrixCorner, String> {
    let normalized = value.to_ascii_lowercase().replace(['-', '/', ' '], "_");
    MatrixCorner::ALL
        .into_iter()
        .find(|corner| normalized == corner.slug())
        .ok_or_else(|| {
            format!(
                "OBSERVED2_LIGHTING_MATRIX must be fog_(off|heavy)_bloom_(off|on), got {value:?}"
            )
        })
}

fn infer_scene_from_path(path: &str) -> Option<Diorama> {
    let stem = Path::new(path).file_stem()?.to_string_lossy();
    let index = stem.find("scene_")? + "scene_".len();
    stem.as_bytes()
        .get(index)
        .and_then(|byte| byte.is_ascii_digit().then_some(byte - b'0'))
        .and_then(Diorama::from_number)
}

fn infer_matrix_from_path(path: &str) -> Option<MatrixCorner> {
    let stem = Path::new(path).file_stem()?.to_string_lossy();
    MatrixCorner::ALL
        .into_iter()
        .find(|corner| stem.contains(corner.slug()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_a_total_unique_one_through_nine_mapping() {
        let numbers = Diorama::ALL.map(Diorama::number);
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        for scene in Diorama::ALL {
            assert_eq!(Diorama::from_number(scene.number()), Some(scene));
            assert!(!scene.title().is_empty());
            assert!(!scene.thesis().is_empty());
        }
    }

    #[test]
    fn capture_filename_can_select_a_scene_without_gui_input() {
        let options = LaunchOptions::from_values(
            Some("docs/evidence/lighting_lab/scene_7.png".into()),
            None,
            None,
            false,
        )
        .unwrap();
        assert_eq!(options.scene, Diorama::SiloShaft);
    }

    #[test]
    fn explicit_scene_wins_over_capture_filename() {
        let options =
            LaunchOptions::from_values(Some("scene_2.png".into()), Some("8"), None, false).unwrap();
        assert_eq!(options.scene, Diorama::BabelGallery);
    }

    #[test]
    fn all_matrix_corners_have_distinct_round_trippable_names() {
        for corner in MatrixCorner::ALL {
            assert_eq!(parse_matrix(corner.slug()).unwrap(), corner);
        }
    }

    #[test]
    fn non_halo_scene_rejects_non_default_matrix_corner() {
        let error = LaunchOptions::from_values(None, Some("3"), Some("fog_off_bloom_off"), false)
            .unwrap_err();
        assert!(error.contains("scene 5"));
    }

    #[test]
    fn benchmark_rejects_capture_and_normalizes_stale_scene_selection() {
        let error = LaunchOptions::from_values(Some("scene_5.png".into()), Some("5"), None, true)
            .unwrap_err();
        assert!(error.contains("mutually exclusive"));

        let options = LaunchOptions::from_values(None, Some("5"), None, true).unwrap();
        assert_eq!(options.scene, Diorama::JapaneseSlats);
        assert_eq!(options.matrix, MatrixCorner::default());
    }
}

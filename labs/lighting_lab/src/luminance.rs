//! Pure luminance-corridor analysis for captured PNGs.
//!
//! Screenshot pixels are interpreted as sRGB, converted channel-by-channel to
//! linear light, and reduced to Rec. 709 relative luminance. The corridor uses
//! nearest-rank percentiles instead of extrema so a handful of emissive signal
//! pixels or compression outliers cannot decide the result:
//!
//! - the 50th percentile must clear a darkness floor, ensuring that a meaningful
//!   portion of the frame contains readable structure;
//! - the 99th percentile must stay below a blowout ceiling, allowing small signal
//!   highlights while rejecting broadly clipped captures.
//!
//! The default thresholds are intentionally provisional. They separate the
//! archived near-black Phase 62 capture and an all-white fixture from ordinary
//! mid-range imagery, but must be tuned against the nine viewed lighting-lab
//! captures before this module is promoted into the game's visual audit.

use std::{fmt, fs, io, path::Path};

use image::{DynamicImage, ImageError, ImageFormat};

/// Median luminance is used for the darkness gate.
pub const DEFAULT_LOW_PERCENTILE: f32 = 0.50;
/// The brightest one percent may contain intentional emissive signals.
pub const DEFAULT_HIGH_PERCENTILE: f32 = 0.99;
/// Initial linear-luminance floor, chosen to reject the archived near-black capture.
pub const DEFAULT_LUMINANCE_FLOOR: f32 = 0.010;
/// Initial linear-luminance ceiling, chosen to reject broadly clipped white frames.
pub const DEFAULT_LUMINANCE_CEILING: f32 = 0.980;

/// Parameters for the percentile luminance corridor.
///
/// Percentiles and thresholds are normalized to `0.0..=1.0`. A capture passes
/// when its low-percentile luminance is at least `luminance_floor` and its
/// high-percentile luminance is at most `luminance_ceiling`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LuminanceCorridorConfig {
    pub low_percentile: f32,
    pub high_percentile: f32,
    pub luminance_floor: f32,
    pub luminance_ceiling: f32,
}

impl Default for LuminanceCorridorConfig {
    fn default() -> Self {
        Self {
            low_percentile: DEFAULT_LOW_PERCENTILE,
            high_percentile: DEFAULT_HIGH_PERCENTILE,
            luminance_floor: DEFAULT_LUMINANCE_FLOOR,
            luminance_ceiling: DEFAULT_LUMINANCE_CEILING,
        }
    }
}

impl LuminanceCorridorConfig {
    fn validate(self) -> Result<(), LuminanceConfigError> {
        for (name, value) in [
            ("low_percentile", self.low_percentile),
            ("high_percentile", self.high_percentile),
            ("luminance_floor", self.luminance_floor),
            ("luminance_ceiling", self.luminance_ceiling),
        ] {
            if !value.is_finite() {
                return Err(LuminanceConfigError::NonFinite(name));
            }
        }

        for (name, value) in [
            ("low_percentile", self.low_percentile),
            ("high_percentile", self.high_percentile),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(LuminanceConfigError::PercentileOutOfRange(name));
            }
        }
        if self.low_percentile > self.high_percentile {
            return Err(LuminanceConfigError::PercentilesOutOfOrder);
        }

        for (name, value) in [
            ("luminance_floor", self.luminance_floor),
            ("luminance_ceiling", self.luminance_ceiling),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(LuminanceConfigError::ThresholdOutOfRange(name));
            }
        }
        if self.luminance_floor > self.luminance_ceiling {
            return Err(LuminanceConfigError::ThresholdsOutOfOrder);
        }

        Ok(())
    }
}

/// A failed side of the luminance corridor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LuminanceFailure {
    BelowFloor { measured: f32, required: f32 },
    AboveCeiling { measured: f32, allowed: f32 },
}

/// Measurements and failures produced for one capture.
#[derive(Clone, Debug, PartialEq)]
pub struct LuminanceReport {
    pub config: LuminanceCorridorConfig,
    pub pixel_count: usize,
    pub low_percentile_luminance: f32,
    pub high_percentile_luminance: f32,
    pub failures: Vec<LuminanceFailure>,
}

impl LuminanceReport {
    pub fn passes(&self) -> bool {
        self.failures.is_empty()
    }

    pub fn floor_failed(&self) -> bool {
        self.failures
            .iter()
            .any(|failure| matches!(failure, LuminanceFailure::BelowFloor { .. }))
    }

    pub fn ceiling_failed(&self) -> bool {
        self.failures
            .iter()
            .any(|failure| matches!(failure, LuminanceFailure::AboveCeiling { .. }))
    }
}

/// Invalid luminance-corridor configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LuminanceConfigError {
    NonFinite(&'static str),
    PercentileOutOfRange(&'static str),
    PercentilesOutOfOrder,
    ThresholdOutOfRange(&'static str),
    ThresholdsOutOfOrder,
}

impl fmt::Display for LuminanceConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite(name) => write!(formatter, "{name} must be finite"),
            Self::PercentileOutOfRange(name) => {
                write!(formatter, "{name} must be in 0.0..=1.0")
            }
            Self::PercentilesOutOfOrder => {
                formatter.write_str("low_percentile must not exceed high_percentile")
            }
            Self::ThresholdOutOfRange(name) => {
                write!(formatter, "{name} must be in 0.0..=1.0")
            }
            Self::ThresholdsOutOfOrder => {
                formatter.write_str("luminance_floor must not exceed luminance_ceiling")
            }
        }
    }
}

impl std::error::Error for LuminanceConfigError {}

/// Failure to read, decode, or analyze a capture.
#[derive(Debug)]
pub enum LuminanceError {
    Io(io::Error),
    Decode(ImageError),
    InvalidConfig(LuminanceConfigError),
    EmptyImage,
}

impl fmt::Display for LuminanceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "could not read capture: {error}"),
            Self::Decode(error) => write!(formatter, "could not decode capture PNG: {error}"),
            Self::InvalidConfig(error) => write!(formatter, "invalid luminance config: {error}"),
            Self::EmptyImage => formatter.write_str("capture contains no pixels"),
        }
    }
}

impl std::error::Error for LuminanceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Decode(error) => Some(error),
            Self::InvalidConfig(error) => Some(error),
            Self::EmptyImage => None,
        }
    }
}

impl From<io::Error> for LuminanceError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ImageError> for LuminanceError {
    fn from(error: ImageError) -> Self {
        Self::Decode(error)
    }
}

impl From<LuminanceConfigError> for LuminanceError {
    fn from(error: LuminanceConfigError) -> Self {
        Self::InvalidConfig(error)
    }
}

/// Reads and analyzes an opaque or RGBA PNG capture from disk.
pub fn analyze_png_path(
    path: impl AsRef<Path>,
    config: LuminanceCorridorConfig,
) -> Result<LuminanceReport, LuminanceError> {
    analyze_png_bytes(&fs::read(path)?, config)
}

/// Decodes and analyzes PNG bytes.
///
/// Alpha is composited over black in linear light. Normal Bevy screenshots are
/// opaque, while this behavior prevents invisible RGB values in transparent
/// pixels from inflating the captured luminance.
pub fn analyze_png_bytes(
    png_bytes: &[u8],
    config: LuminanceCorridorConfig,
) -> Result<LuminanceReport, LuminanceError> {
    let image = image::load_from_memory_with_format(png_bytes, ImageFormat::Png)?;
    analyze_dynamic_image(&image, config)
}

/// Analyzes already-decoded straight-alpha sRGBA8 pixels.
///
/// This is the promotion seam for callers that already own decoded capture data.
pub fn analyze_srgba8_pixels(
    pixels: &[[u8; 4]],
    config: LuminanceCorridorConfig,
) -> Result<LuminanceReport, LuminanceError> {
    analyze_luminances(
        pixels.iter().copied().map(srgba8_to_linear_luminance),
        config,
    )
}

fn analyze_dynamic_image(
    image: &DynamicImage,
    config: LuminanceCorridorConfig,
) -> Result<LuminanceReport, LuminanceError> {
    let rgba = image.to_rgba8();
    analyze_luminances(
        rgba.pixels()
            .map(|pixel| srgba8_to_linear_luminance(pixel.0)),
        config,
    )
}

fn analyze_luminances(
    luminances: impl IntoIterator<Item = f32>,
    config: LuminanceCorridorConfig,
) -> Result<LuminanceReport, LuminanceError> {
    config.validate()?;
    let mut luminances: Vec<f32> = luminances.into_iter().collect();
    if luminances.is_empty() {
        return Err(LuminanceError::EmptyImage);
    }
    luminances.sort_unstable_by(f32::total_cmp);

    let low = nearest_rank_percentile(&luminances, config.low_percentile);
    let high = nearest_rank_percentile(&luminances, config.high_percentile);
    let mut failures = Vec::with_capacity(2);
    if low < config.luminance_floor {
        failures.push(LuminanceFailure::BelowFloor {
            measured: low,
            required: config.luminance_floor,
        });
    }
    if high > config.luminance_ceiling {
        failures.push(LuminanceFailure::AboveCeiling {
            measured: high,
            allowed: config.luminance_ceiling,
        });
    }

    Ok(LuminanceReport {
        config,
        pixel_count: luminances.len(),
        low_percentile_luminance: low,
        high_percentile_luminance: high,
        failures,
    })
}

/// Converts one normalized sRGB channel to linear light using IEC 61966-2-1.
pub fn srgb_channel_to_linear(channel: f32) -> f32 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a straight-alpha sRGBA8 pixel to linear Rec. 709 luminance.
///
/// RGB is linearized before alpha is applied, which is equivalent to compositing
/// the pixel over black in linear light.
pub fn srgba8_to_linear_luminance([red, green, blue, alpha]: [u8; 4]) -> f32 {
    let alpha = f32::from(alpha) / 255.0;
    let red = srgb_channel_to_linear(f32::from(red) / 255.0) * alpha;
    let green = srgb_channel_to_linear(f32::from(green) / 255.0) * alpha;
    let blue = srgb_channel_to_linear(f32::from(blue) / 255.0) * alpha;
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// Returns the nearest-rank percentile from an ascending non-empty slice.
fn nearest_rank_percentile(sorted: &[f32], percentile: f32) -> f32 {
    let rank = (percentile * sorted.len() as f32).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

#[cfg(test)]
mod tests {
    use std::{io::Cursor, path::PathBuf};

    use image::{ImageBuffer, Rgba};

    use super::*;

    fn default_config() -> LuminanceCorridorConfig {
        LuminanceCorridorConfig::default()
    }

    #[test]
    fn archived_near_black_capture_fails_the_floor() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/evidence/phase_62_long_hallway.png");
        let report = analyze_png_path(&fixture, default_config())
            .unwrap_or_else(|error| panic!("failed to analyze {}: {error}", fixture.display()));

        assert!(report.floor_failed(), "report was {report:?}");
        assert!(!report.ceiling_failed(), "report was {report:?}");
        assert!(!report.passes());
    }

    #[test]
    fn generated_all_white_rgba_png_fails_the_ceiling() {
        let image = ImageBuffer::from_pixel(32, 32, Rgba([255, 255, 255, 255]));
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut png, ImageFormat::Png)
            .expect("white fixture should encode as PNG");

        let report = analyze_png_bytes(png.get_ref(), default_config())
            .expect("white fixture should decode");
        assert!(!report.floor_failed(), "report was {report:?}");
        assert!(report.ceiling_failed(), "report was {report:?}");
        assert!(!report.passes());
    }

    #[test]
    fn representative_balanced_pixels_pass_both_sides() {
        let mut pixels = vec![[64, 64, 64, 255]; 60];
        pixels.extend([[180, 180, 180, 255]; 40]);

        let report = analyze_srgba8_pixels(&pixels, default_config()).expect("valid fixture");
        assert!(report.passes(), "report was {report:?}");
        assert_eq!(report.pixel_count, 100);
        assert!(report.low_percentile_luminance > DEFAULT_LUMINANCE_FLOOR);
        assert!(report.high_percentile_luminance < DEFAULT_LUMINANCE_CEILING);
    }

    #[test]
    fn representative_dark_pixels_fail_only_the_floor() {
        let pixels = vec![[16, 16, 16, 255]; 100];

        let report = analyze_srgba8_pixels(&pixels, default_config()).expect("valid fixture");
        assert!(report.floor_failed(), "report was {report:?}");
        assert!(!report.ceiling_failed(), "report was {report:?}");
    }

    #[test]
    fn srgb_conversion_uses_linear_rec_709_luminance() {
        let tolerance = 1.0e-6;
        assert!((srgb_channel_to_linear(0.0) - 0.0).abs() < tolerance);
        assert!((srgb_channel_to_linear(1.0) - 1.0).abs() < tolerance);
        assert!((srgba8_to_linear_luminance([255, 0, 0, 255]) - 0.2126).abs() < tolerance);
        assert!((srgba8_to_linear_luminance([0, 255, 0, 255]) - 0.7152).abs() < tolerance);
        assert!((srgba8_to_linear_luminance([0, 0, 255, 255]) - 0.0722).abs() < tolerance);
        assert_eq!(srgba8_to_linear_luminance([255, 255, 255, 0]), 0.0);
    }

    #[test]
    fn invalid_config_is_reported_instead_of_panicking() {
        let invalid = LuminanceCorridorConfig {
            low_percentile: 0.9,
            high_percentile: 0.1,
            ..default_config()
        };
        let error = analyze_srgba8_pixels(&[[128, 128, 128, 255]], invalid)
            .expect_err("reversed percentile bounds must fail");
        assert!(matches!(
            error,
            LuminanceError::InvalidConfig(LuminanceConfigError::PercentilesOutOfOrder)
        ));
    }

    #[test]
    fn empty_pixel_set_is_rejected() {
        let error = analyze_srgba8_pixels(&[], default_config())
            .expect_err("empty captures must not produce a report");
        assert!(matches!(error, LuminanceError::EmptyImage));
    }
}

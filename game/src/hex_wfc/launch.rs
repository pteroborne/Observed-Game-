//! Prepared-launch boundary for the canonical hex facility.
//!
//! Callers finalize seed policy and [`HexMatchConfig`] before crossing this
//! boundary. That keeps match construction independent from Bevy resources and
//! makes the same operation safe to move onto a loading worker later.

use std::sync::{Arc, OnceLock};

use observed_content::ArchitectureRegister;
use observed_match::hex_wfc::{HexMatchConfig, HexMatchContent, HexMatchError, HexWfcMatch};

const NEARBY_SEED_ATTEMPTS: u64 = 64;

/// How strictly match construction must honor the requested seed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HexSeedPolicy {
    /// Try the requested seed, then the next 63 seeds after solve contradictions.
    Nearby,
    /// Use only the requested seed and require the authoritative content hash.
    Exact { expected_content_hash: [u8; 32] },
}

/// Complete, immutable input to canonical hex-match construction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct HexLaunchSpec {
    pub requested_seed: u64,
    pub config: HexMatchConfig,
    pub seed_policy: HexSeedPolicy,
}

/// Fully constructed simulation plus the metadata needed by the loading/runtime seam.
#[derive(Debug)]
pub(crate) struct PreparedHexLaunch {
    pub match_state: HexWfcMatch,
    pub requested_seed: u64,
    pub selected_seed: u64,
    pub seed_offset: u64,
    pub simulation_content_hash: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HexLaunchError {
    CatalogLoad(String),
    ContentHashMismatch {
        expected: [u8; 32],
        actual: [u8; 32],
    },
    ExactSeedRejected {
        seed: u64,
        error: HexMatchError,
    },
    NearbySeedsExhausted {
        requested_seed: u64,
        attempts: u64,
        last_error: Option<HexMatchError>,
    },
}

impl std::fmt::Display for HexLaunchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CatalogLoad(error) => write!(formatter, "load authored hex corpus: {error}"),
            Self::ContentHashMismatch { .. } => {
                formatter.write_str("server simulation content does not match this client")
            }
            Self::ExactSeedRejected { seed, error } => {
                write!(
                    formatter,
                    "construct exact hex match for seed {seed}: {error:?}"
                )
            }
            Self::NearbySeedsExhausted {
                requested_seed,
                attempts,
                last_error,
            } => write!(
                formatter,
                "no solvable hex match in {attempts} seeds from {requested_seed}; last error: {last_error:?}"
            ),
        }
    }
}

impl std::error::Error for HexLaunchError {}

/// Load the current committed corpus and construct the exact simulation described by
/// `spec`. This function reads no settings or other mutable application resources.
pub(crate) fn prepare(spec: HexLaunchSpec) -> Result<PreparedHexLaunch, HexLaunchError> {
    prepare_launch(spec, false)
}

/// [`prepare`], solving an Ascent match with its opening's pins when `opening` asks: its
/// floor-one stair at the centre (`observed_match::ascent::plan::opening_pins`). Every
/// peer of a match prepares it alike, from the launch's rules.
pub(crate) fn prepare_launch(
    spec: HexLaunchSpec,
    opening: bool,
) -> Result<PreparedHexLaunch, HexLaunchError> {
    let content = load_current_content()?;
    prepare_with_content(spec, &content, opening)
}

/// A match for `seed`, solved with the opening's pins when `opening` asks, and refused
/// when its opening would leave no way up.
fn solve(
    seed: u64,
    spec: HexLaunchSpec,
    content: &Arc<HexMatchContent>,
    opening: bool,
) -> Result<HexWfcMatch, HexMatchError> {
    // An opening that would leave its stair no way up refuses the seed, so a launch that
    // may move its seed moves on (`ascent::plan::solve_opening`).
    if opening && observed_match::ascent::plan::opening_pins(spec.config.wfc).is_some() {
        return observed_match::ascent::plan::solve_opening(seed, spec.config, Arc::clone(content));
    }
    HexWfcMatch::new_with_pins(seed, spec.config, Arc::clone(content), None)
}

pub(super) fn tile_dir() -> std::path::PathBuf {
    let installed = observed_assets::assets_root().join("tiles");
    if installed.exists() {
        installed
    } else {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/tiles")
    }
}

/// `OBSERVED2_HEX_VOID_SHARE=<share>` plays the committed catalog under a different
/// void share: an authoring experiment, for seeing a composition in the game before
/// it is committed. The share is folded into the simulation content hash, so a LAN
/// peer running another composition refuses the match exactly as it would refuse a
/// different catalog.
fn with_composition_experiment(
    mut catalog: observed_authoring::RuntimeHexCatalog,
) -> observed_authoring::RuntimeHexCatalog {
    let Some(void) = std::env::var("OBSERVED2_HEX_VOID_SHARE")
        .ok()
        .and_then(|share| share.trim().parse::<f64>().ok())
        .filter(|share| share.is_finite() && *share > 0.0)
    else {
        return catalog;
    };
    catalog.composition.space_mix.void = void;
    for (byte, fold) in catalog
        .simulation_content_hash
        .iter_mut()
        .zip(void.to_bits().to_le_bytes())
    {
        *byte ^= fold;
    }
    catalog
}

pub(super) fn load_current_content() -> Result<Arc<HexMatchContent>, HexLaunchError> {
    static CONTENT: OnceLock<Result<Arc<HexMatchContent>, String>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            let register_slugs = ArchitectureRegister::ALL.map(ArchitectureRegister::slug);
            observed_authoring::RuntimeHexCatalog::load(&tile_dir(), &register_slugs)
                .map(with_composition_experiment)
                .map(HexMatchContent::from_runtime_catalog)
                .map(Arc::new)
        })
        .clone()
        .map_err(HexLaunchError::CatalogLoad)
}

fn prepare_with_content(
    spec: HexLaunchSpec,
    content: &Arc<HexMatchContent>,
    opening: bool,
) -> Result<PreparedHexLaunch, HexLaunchError> {
    match spec.seed_policy {
        HexSeedPolicy::Exact {
            expected_content_hash,
        } => {
            if content.simulation_content_hash() != expected_content_hash {
                return Err(HexLaunchError::ContentHashMismatch {
                    expected: expected_content_hash,
                    actual: content.simulation_content_hash(),
                });
            }
            let match_state =
                solve(spec.requested_seed, spec, content, opening).map_err(|error| {
                    HexLaunchError::ExactSeedRejected {
                        seed: spec.requested_seed,
                        error,
                    }
                })?;
            Ok(finish_preparation(spec, match_state, 0, content))
        }
        HexSeedPolicy::Nearby => {
            let mut last_error = None;
            for seed_offset in 0..NEARBY_SEED_ATTEMPTS {
                let selected_seed = spec.requested_seed.wrapping_add(seed_offset);
                match solve(selected_seed, spec, content, opening) {
                    Ok(match_state) => {
                        return Ok(finish_preparation(spec, match_state, seed_offset, content));
                    }
                    Err(error) => last_error = Some(error),
                }
            }
            Err(HexLaunchError::NearbySeedsExhausted {
                requested_seed: spec.requested_seed,
                attempts: NEARBY_SEED_ATTEMPTS,
                last_error,
            })
        }
    }
}

fn finish_preparation(
    spec: HexLaunchSpec,
    match_state: HexWfcMatch,
    seed_offset: u64,
    content: &HexMatchContent,
) -> PreparedHexLaunch {
    debug_assert_eq!(
        match_state.simulation_content_hash,
        content.simulation_content_hash()
    );
    PreparedHexLaunch {
        match_state,
        requested_seed: spec.requested_seed,
        selected_seed: spec.requested_seed.wrapping_add(seed_offset),
        seed_offset,
        simulation_content_hash: content.simulation_content_hash(),
    }
}

#[cfg(test)]
mod tests {
    use observed_authoring::RuntimeHexCatalog;
    use observed_facility::hex_wfc::HexWfcConfig;

    use super::*;

    fn compact_config() -> HexMatchConfig {
        HexMatchConfig {
            teams: 2,
            members_per_team: 2,
            guardian: true,
            wfc: HexWfcConfig {
                cols: 12,
                rows: 9,
                levels: 1,
                min_rooms: 4,
                max_rooms: 8,
                retry_budget: 100,
                min_room_distance: 2,
                shape: observed_facility::hex_wfc::LatticeShape::Parallelogram,
            },
        }
    }

    #[test]
    fn exact_launch_rejects_a_different_simulation_content_hash() {
        let content = load_current_content().expect("committed authoring corpus loads");
        let mut incompatible_hash = content.simulation_content_hash();
        incompatible_hash[0] ^= 0xFF;
        let error = prepare(HexLaunchSpec {
            requested_seed: 44,
            config: compact_config(),
            seed_policy: HexSeedPolicy::Exact {
                expected_content_hash: incompatible_hash,
            },
        })
        .expect_err("an exact LAN launch must reject different simulation content");

        assert_eq!(
            error,
            HexLaunchError::ContentHashMismatch {
                expected: incompatible_hash,
                actual: content.simulation_content_hash(),
            }
        );
    }

    /// The corpus's composition profile must reach the solve, not merely be
    /// loaded and hashed. Without this, authoring a profile would change the
    /// simulation content hash — locking peers out — while building the exact
    /// same facility, which is the worst of both outcomes. The committed profile
    /// is authored (the open-air void share), so it must build something the
    /// baseline does not.
    #[test]
    fn the_corpus_composition_profile_reaches_the_prepared_facility() {
        let content = load_current_content().expect("committed authoring corpus loads");
        assert!(
            !content.composition().is_baseline(),
            "the committed profile is the baseline again; update this test's expectation"
        );
        let spec = HexLaunchSpec {
            requested_seed: 0xF011_FAC1_1177,
            config: compact_config(),
            seed_policy: HexSeedPolicy::Nearby,
        };

        let committed = prepare_with_content(spec, &content, false).expect("committed prepares");
        let baseline_catalog = RuntimeHexCatalog {
            cells: content.cells().to_vec(),
            rooms: content.rooms().to_vec(),
            composition: observed_facility::hex_wfc::HexCompositionProfile::baseline(),
            simulation_content_hash: content.simulation_content_hash(),
        };
        let baseline = Arc::new(HexMatchContent::from_runtime_catalog(baseline_catalog));
        let unprofiled =
            prepare_with_content(spec, &baseline, false).expect("baseline still solves");

        assert_ne!(
            committed.match_state.facility.placements, unprofiled.match_state.facility.placements,
            "the committed composition profile must change what the solver builds"
        );
    }

    #[test]
    fn nearby_launch_matches_the_former_selection_loop_and_snapshot() {
        let content = load_current_content().expect("committed authoring corpus loads");
        let spec = HexLaunchSpec {
            requested_seed: 0xF011_FAC1_1177,
            config: compact_config(),
            seed_policy: HexSeedPolicy::Nearby,
        };
        let (mut former_match, former_offset) = (0..NEARBY_SEED_ATTEMPTS)
            .find_map(|seed_offset| {
                // Through the committed content, composition and all: the room-list
                // constructor solves under the baseline profile, and agreed with the
                // launch only while the committed profile was the baseline.
                HexWfcMatch::new_with_content(
                    spec.requested_seed.wrapping_add(seed_offset),
                    spec.config,
                    content.clone(),
                )
                .ok()
                .map(|match_state| (match_state, seed_offset))
            })
            .expect("compact corpus has a solvable nearby seed");
        former_match.bind_simulation_content_hash(content.simulation_content_hash());

        let first = prepare_with_content(spec, &content, false).expect("first prepared launch");
        let second = prepare_with_content(spec, &content, false).expect("second prepared launch");

        assert_eq!(first.requested_seed, spec.requested_seed);
        assert_eq!(first.seed_offset, former_offset);
        assert_eq!(
            first.selected_seed,
            spec.requested_seed.wrapping_add(former_offset)
        );
        assert_eq!(
            first.simulation_content_hash,
            content.simulation_content_hash()
        );
        assert_eq!(first.match_state.snapshot(), former_match.snapshot());
        assert_eq!(
            first.match_state.geometry, former_match.geometry,
            "content ownership must not change selected tiles or stable collider IDs"
        );
        assert_eq!(first.match_state.snapshot(), second.match_state.snapshot());
    }
}

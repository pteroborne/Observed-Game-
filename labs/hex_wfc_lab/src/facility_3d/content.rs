//! Loading the runtime tile catalog for the lab, and pinning modules in it.

use std::sync::Arc;

use observed_content::ArchitectureRegister;
use observed_match::hex_wfc::HexMatchContent;

use observed_facility::hex_wfc::HexWfcWorld;
use observed_match::hex_wfc::HexWfcGeometrySnapshot;

use super::{ArenaSpec, RapierTraversalScene, tile_dir};

pub(super) fn load_content() -> Arc<HexMatchContent> {
    let base = tile_dir();
    let slugs = ArchitectureRegister::ALL.map(ArchitectureRegister::slug);
    let mut catalog = observed_authoring::RuntimeHexCatalog::load(&base, &slugs)
        .expect("canonical runtime tile catalog loads");
    pin_modules(&mut catalog);
    Arc::new(HexMatchContent::from_runtime_catalog(catalog))
}

/// Force chosen modules to win selection, so a picture can be taken *of a
/// specific tile* rather than of whatever the solver happened to pick.
///
/// `OBSERVED2_HEX_PIN=facet_monument:hall_straight=authored/hall_rib_monument`,
/// comma-separated for several.
///
/// The runtime key is `(archetype, register, variant)` and variant is
/// `authored_variant * 6 + rotation`, so every module authored at variant zero
/// shares a key with all its siblings and selection between them is by weight
/// alone. Correct for the solver, and useless for a person: there was no way
/// to say "show me *that* tile". Three rounds of portraits in a row came back
/// byte-identical after the corpus underneath them had changed, and each time
/// the first reading was "the change did nothing".
///
/// This biases rather than filters. The losing modules keep weight 1 instead of
/// being removed, so the solver's alphabet is exactly what it was and a pin can
/// never make a facility unsolvable - it can only make one very unlikely.
fn pin_modules(catalog: &mut observed_authoring::RuntimeHexCatalog) {
    let Ok(spec) = std::env::var("OBSERVED2_HEX_PIN") else {
        return;
    };
    for clause in spec.split(',').filter(|c| !c.trim().is_empty()) {
        let Some((scope, wanted)) = clause.trim().split_once('=') else {
            continue;
        };
        let Some((register, archetype)) = scope.split_once(':') else {
            continue;
        };
        let mut hits = 0usize;
        for cell in &mut catalog.cells {
            if cell.key.register != register || cell.key.archetype != archetype {
                continue;
            }
            if cell.source_id == wanted {
                cell.weight = 60_000;
                hits += 1;
            } else {
                cell.weight = 1;
            }
        }
        assert!(
            hits > 0,
            "OBSERVED2_HEX_PIN found no module {wanted} for {register}/{archetype}",
        );
    }
}

pub(super) fn is_production_world(world: &HexWfcWorld) -> bool {
    world.config.cols >= 28 && world.config.rows >= 20 && world.config.levels >= 10
}

pub(super) fn scene_for_world(
    snapshot: &HexWfcGeometrySnapshot,
    production: bool,
) -> RapierTraversalScene {
    if !production {
        return snapshot.rapier_scene();
    }
    // Production-corpus mode is a free-fly visual atlas. Avoid constructing a
    // second, facility-wide Rapier world that cannot be used in this mode.
    let arena = ArenaSpec {
        colliders: Vec::new(),
        floor_y: snapshot.arena.floor_y,
        safety_center: snapshot.arena.safety_center,
        safety_half: snapshot.arena.safety_half,
    };
    RapierTraversalScene::from_arena_spec(&arena)
}

//! Loading the runtime tile catalog for the lab, and pinning modules in it.

use std::collections::{BTreeMap, BTreeSet};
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
        // What the pinned module can actually be chosen *instead of*. Selection
        // buckets by port signature and by assembly family before weight is
        // ever consulted, so raising one module's weight only reaches the cells
        // whose signature it serves. Every other cell in the district draws
        // from a bucket the pin never touched, and a reviewer reading four
        // byte-identical portraits has no way to tell that from "the tile
        // changed nothing".
        let mut reachable: BTreeSet<(u16, String, u8)> = BTreeSet::new();
        let mut pool: BTreeMap<(u16, String, u8), Vec<String>> = BTreeMap::new();
        for cell in &mut catalog.cells {
            if cell.key.register != register || cell.key.archetype != archetype {
                continue;
            }
            let bucket = (
                cell.signature.0,
                cell.assembly
                    .as_ref()
                    .map(|a| a.variant.family.0.clone())
                    .unwrap_or_default(),
                cell.assembly.as_ref().map_or(0, |a| a.variant.rotation),
            );
            pool.entry(bucket.clone())
                .or_default()
                .push(cell.source_id.clone());
            if cell.source_id == wanted {
                cell.weight = 60_000;
                reachable.insert(bucket);
                hits += 1;
            } else {
                cell.weight = 1;
            }
        }
        assert!(
            hits > 0,
            "OBSERVED2_HEX_PIN found no module {wanted} for {register}/{archetype}",
        );
        let shared: usize = pool
            .iter()
            .filter(|(bucket, _)| reachable.contains(bucket))
            .map(|(_, members)| members.len())
            .sum();
        let hulls = catalog
            .cells
            .iter()
            .find(|cell| cell.source_id == wanted)
            .map_or(0, |cell| cell.hulls.len());
        eprintln!(
            "pin {register}/{archetype}={wanted}: {hits} rotations, {hulls} hulls, \
             reaching {} of {} selection buckets ({shared} modules compete)",
            reachable.len(),
            pool.len(),
        );
        // The full pool is worth seeing when a pin appears to do nothing, and
        // is far too long to print on every run.
        if std::env::var("OBSERVED2_HEX_PIN_VERBOSE").is_ok() {
            for (bucket, members) in &pool {
                let mark = if reachable.contains(bucket) { '*' } else { ' ' };
                eprintln!(
                    "  {mark} sig {:#06x} family {:?} rot {} <- {}",
                    bucket.0,
                    bucket.1,
                    bucket.2,
                    members.join(", ")
                );
            }
        }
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

//! Does every playable tile look like its card? Each flat hall module's walls, measured
//! against the doorways it declares (the 2026-10-14 playtest: "a lot of tiles which are
//! open on multiple sides don't quite line up with the card that plays them").
//!
//! A tile card shows a hall's doorways, and the rules join it by them alone. A module that
//! leaves a wall face open shows a way out the card never offered, and a body can walk
//! out of it where the rules say there is a wall. A face is measured by rays at body height
//! from the cell's centre out through it: open where one meets nothing.

use observed_authoring::{CompiledModule, CompiledTileCatalog};
use observed_hex::{HexCoord, HexFace, HexGridSize, hex_origin};
use rapier3d::parry::query::Ray;
use rapier3d::prelude::{SharedShape, Vector};

use super::launch::tile_dir;

/// The hall archetypes a tile card builds (`placement_tile_archetype`).
pub(super) const PLAYABLE: [&str; 5] = [
    "hall_straight",
    "hall_turn_60",
    "hall_turn_120",
    "hall_junction_3way",
    "hall_junction_4way",
];

/// The outward direction (x, z) and edge distance of each lateral face, in tile-local
/// metres, east first.
fn faces() -> [((f32, f32), f32); 6] {
    let grid = HexGridSize {
        cols: 10,
        rows: 10,
        levels: 1,
    };
    let centre = HexCoord {
        q: 5,
        r: 5,
        level: 0,
    };
    let at = hex_origin(centre);
    HexFace::LATERAL.map(|face| {
        let next = hex_origin(grid.neighbor(centre, face).expect("inside the grid"));
        let (dx, dz) = (next[0] - at[0], next[2] - at[2]);
        let length = (dx * dx + dz * dz).sqrt();
        ((dx / length, dz / length), length / 2.0)
    })
}

/// The faces a body could leave `hulls` by, east first: a ray at body height from
/// `inset` metres inside the face out through its middle, or a metre to either side, that
/// meets nothing. From the centre (`inset` the edge distance), a face open to it; from
/// near the edge, a doorway in the wall whatever stands in the room.
pub(super) fn open_faces(hulls: &[Vec<[f32; 3]>], inset: Option<f32>) -> [bool; 6] {
    let shapes: Vec<SharedShape> = hulls
        .iter()
        .filter_map(|hull| {
            let points: Vec<Vector> = hull.iter().map(|p| Vector::new(p[0], p[1], p[2])).collect();
            SharedShape::convex_hull(&points)
        })
        .collect();
    faces().map(|((dx, dz), edge)| {
        let (sx, sz) = (-dz, dx);
        let from = edge - inset.unwrap_or(edge);
        [-1.0_f32, 0.0, 1.0].into_iter().any(|side| {
            let ray = Ray::new(
                Vector::new(dx * from + sx * side, 1.5, dz * from + sz * side),
                Vector::new(dx, 0.0, dz),
            );
            !shapes.iter().any(|shape| {
                shape
                    .cast_local_ray(&ray, edge - from + 0.5, true)
                    .is_some()
            })
        })
    })
}

/// The doorways `module` declares on its one cell, east first.
fn declared(module: &CompiledModule) -> [bool; 6] {
    const NAMES: [&str; 6] = [
        "east",
        "south_east",
        "south_west",
        "west",
        "north_west",
        "north_east",
    ];
    NAMES.map(|name| {
        module
            .ports
            .iter()
            .any(|port| port.face == name && port.class != "sealed")
    })
}

/// A source module that disagrees with its doorways: its id, the districts it ships to,
/// the faces it declares doorways on, and the faces it is open on, east first.
pub(super) struct Mismatch {
    id: String,
    registers: Vec<String>,
    declared: [bool; 6],
    open: [bool; 6],
}

/// Every shipped playable source module whose open faces are not exactly its doorways.
pub(super) fn mismatched() -> Vec<Mismatch> {
    let text = std::fs::read_to_string(tile_dir().join("compiled_catalog.ron"))
        .expect("the compiled catalog");
    let catalog = CompiledTileCatalog::from_ron(&text).expect("it parses");
    let hulls: std::collections::BTreeMap<&str, &Vec<Vec<[f32; 3]>>> = catalog
        .hull_sets
        .iter()
        .map(|set| (set.structural_hash.as_str(), &set.hulls))
        .collect();
    catalog
        .modules
        .iter()
        .filter(|module| PLAYABLE.contains(&module.archetype.as_str()) && module.levels == 1)
        .filter_map(|module| {
            let hulls = hulls.get(module.structural_hash.as_str())?;
            let doors = declared(module);
            // Open to the centre where the card shows no doorway, or walled near the edge
            // where it shows one.
            let leaks = open_faces(hulls, None);
            let doorways = open_faces(hulls, Some(2.5));
            let open: [bool; 6] = std::array::from_fn(|face| {
                if doors[face] {
                    doorways[face]
                } else {
                    leaks[face]
                }
            });
            (open != doors).then(|| Mismatch {
                id: module.id.clone(),
                registers: module.register_scope.clone(),
                declared: doors,
                open,
            })
        })
        .collect()
}

/// Every shipped tile a card builds looks like its card: open to its centre on each face
/// it declares a doorway, and on none other. The forge's hall shell once carried each
/// doorway's channel on through the cell, so every turn and T above floor one had a
/// doorway's width open in the wall facing each real doorway: a turn read as a cross, on
/// the board and on foot (the 2026-10-14 playtest).
#[test]
fn every_playable_tile_looks_like_its_card() {
    let wrong = mismatched();
    let report: Vec<String> = wrong
        .iter()
        .map(|wrong| {
            format!(
                "{} {:?}: declared {:?}, open {:?}",
                wrong.id,
                wrong.registers,
                wrong.declared.map(u8::from),
                wrong.open.map(u8::from)
            )
        })
        .collect();
    assert!(report.is_empty(), "{}", report.join("\n"));
}

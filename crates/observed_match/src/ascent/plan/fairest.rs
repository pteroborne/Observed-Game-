//! The fallback opening: floor one laid around the fairest stair the solve made.
//!
//! Where the lattice has no room for the hexagon, or the solve did not honour its pinned
//! stair (`super::hexagon`), floor one keeps the stair up the furthest team is nearest
//! that still leads to the summit once floor one is cleared, its rooms as islands, and a
//! pocket at a corner of the lattice for each team. Everything else is cleared, and the
//! other stairs up go with their landings.

use std::collections::{BTreeMap, BTreeSet};

use observed_core::TeamId;
use observed_facility::hex_wfc::{ClimbPart, HexArchetype, HexPlacement};
use observed_hex::{HexCoord, HexFace, lateral_distance};

use super::{OpeningError, OpeningFloor, unbuilt};
use crate::hex_wfc::HexWfcMatch;

/// The corners teams start in, in team order: opposite corners first, so two teams are as
/// far apart as the floor allows.
fn corners(cols: u16, rows: u16) -> [(u16, u16); 4] {
    let (q, r) = (cols.saturating_sub(1), rows.saturating_sub(1));
    [(0, 0), (q, r), (q, 0), (0, r)]
}

/// Lay floor one of `physical` out around the fairest generated stair, and stand each
/// team in a corner of the lattice.
pub(super) fn prepare(physical: &mut HexWfcMatch) -> Result<OpeningFloor, OpeningError> {
    let world = &physical.facility;
    let config = world.config;
    let grid = config.grid();
    let floor: BTreeMap<HexCoord, HexPlacement> = world
        .placements
        .iter()
        .filter(|(cell, _)| cell.level == 0)
        .map(|(&cell, &placement)| (cell, placement))
        .collect();
    let climbing =
        |placement: &HexPlacement| matches!(placement.archetype, HexArchetype::Climb { .. });

    // Each flight: a stair's cells on this floor, found by touching each other.
    let mut flights: Vec<BTreeSet<HexCoord>> = Vec::new();
    let mut placed: BTreeSet<HexCoord> = BTreeSet::new();
    for (&cell, placement) in &floor {
        if !climbing(placement) || placed.contains(&cell) {
            continue;
        }
        let mut flight = BTreeSet::from([cell]);
        let mut open = vec![cell];
        while let Some(at) = open.pop() {
            for face in HexFace::LATERAL {
                if let Some(next) = grid.neighbor(at, face)
                    && floor.get(&next).is_some_and(climbing)
                    && flight.insert(next)
                {
                    open.push(next);
                }
            }
        }
        placed.extend(flight.iter().copied());
        flights.push(flight);
    }
    let centre = HexCoord {
        q: config.cols / 2,
        r: config.rows / 2,
        level: 0,
    };
    let foot = |cell: &HexCoord| {
        floor.get(cell).is_some_and(|placement| {
            matches!(
                placement.archetype,
                HexArchetype::Climb {
                    part: ClimbPart::Foot,
                    ..
                }
            )
        })
    };
    // The rooms, as islands.
    let mut kept: BTreeSet<HexCoord> = world
        .blueprints
        .iter()
        .flat_map(|blueprint| blueprint.cells.iter().copied())
        .filter(|cell| cell.level == 0)
        .collect();

    // Each team's start: the built cell nearest its corner, with the cells its doors open
    // onto, so a route has doorways to grow from.
    let teams: Vec<TeamId> = physical.teams.keys().copied().collect();
    let mut starts = BTreeMap::new();
    for (index, &team) in teams.iter().enumerate() {
        let (q, r) = corners(config.cols, config.rows)[index % 4];
        let corner = HexCoord { q, r, level: 0 };
        let start = floor
            .iter()
            .filter(|(cell, placement)| {
                placement.space.built()
                    && !placed.contains(cell)
                    && !starts.values().any(|s| s == *cell)
            })
            .map(|(&cell, _)| cell)
            .min_by_key(|&cell| (lateral_distance(cell, corner), cell))
            .ok_or(OpeningError::NoStart(team))?;
        kept.insert(start);
        for face in HexFace::LATERAL {
            if let Some(next) = grid.neighbor(start, face)
                && floor[&start].is_open(face)
                && floor.get(&next).is_some_and(|other| {
                    other.space.built() && other.is_open(face.opposite()) && !climbing(other)
                })
            {
                kept.insert(next);
            }
        }
        starts.insert(team, start);
    }

    // What clearing everything but `keep` changes: the floor's other built cells, and the
    // landings of the stairs that go with them.
    let clearing = |keep: &BTreeSet<HexCoord>| {
        let mut changes: BTreeMap<HexCoord, HexPlacement> = floor
            .iter()
            .filter(|(cell, placement)| placement.space.built() && !keep.contains(cell))
            .map(|(&cell, _)| (cell, unbuilt(cell)))
            .collect();
        for cell in placed.iter().filter(|cell| !keep.contains(cell)) {
            let above = HexCoord { level: 1, ..*cell };
            if world.placements.get(&above).is_some_and(|placement| {
                matches!(
                    placement.archetype,
                    HexArchetype::Climb {
                        part: ClimbPart::Landing { .. },
                        ..
                    }
                )
            }) {
                changes.insert(above, unbuilt(above));
            }
        }
        changes
    };

    // The fairest stair that still leads to the summit once the floor is
    // cleared. Floor one can be the hub that joins the regions of floor two, so a stair
    // whose landing reached the summit only back through floor one leads nowhere now.
    let mut feet: Vec<(HexCoord, usize)> = flights
        .iter()
        .enumerate()
        .flat_map(|(index, flight)| flight.iter().filter(|c| foot(c)).map(move |&c| (c, index)))
        .collect();
    // Fair first: the stair the furthest team is nearest; then the most central.
    feet.sort_by_key(|&(cell, _)| {
        let furthest = starts
            .values()
            .map(|&start| lateral_distance(start, cell))
            .max()
            .unwrap_or(0);
        (furthest, lateral_distance(cell, centre), cell)
    });
    let exit = config.exit();
    let (stair, changes) = feet
        .into_iter()
        .find_map(|(stair, index)| {
            let mut keep = kept.clone();
            keep.extend(flights[index].iter().copied());
            let changes = clearing(&keep);
            let mut cleared = world.clone();
            cleared
                .placements
                .extend(changes.iter().map(|(&cell, &placement)| (cell, placement)));
            cleared
                .route_between(stair, exit)
                .is_some()
                .then_some((stair, changes))
        })
        .ok_or(OpeningError::NoStair)?;
    physical
        .apply_directed_change(changes)
        .map_err(|_| OpeningError::Clearing)?;
    for (&team, &start) in &starts {
        physical
            .place_team(team, start, stair)
            .map_err(|_| OpeningError::Blocked(team))?;
    }
    Ok(OpeningFloor {
        stair,
        starts,
        hexagon: None,
        wonders: Vec::new(),
        lairs: Vec::new(),
        ring: Vec::new(),
        planning: super::OPENING_TICKS,
    })
}

//! The opening: floor one laid by the Architects before anybody walks it.
//!
//! The 2026-10-10 playtest's bots climbed six floors in 3.8 minutes while their Architect
//! made two plays, and won without needing one. The generated building already has its way
//! up, so an Architect is never on the team's critical path. This is the first experiment
//! in putting them there (docs/playtests/2026-10-10-solo-playtest.md, "Pacing").
//!
//! Floor one starts unbuilt between each team's corner and the stair up, and the match
//! opens with [`OPENING_TICKS`] in which the bodies stand and the Architects lay the
//! route (`ArchitectLab::opening_until`). Kept on floor one:
//!
//! - the stair up nearest the floor's centre: the goal every team builds toward;
//! - the floor's rooms, its generator among them, as islands to route through or past;
//! - a pocket at each team's corner, where its bodies start.
//!
//! Everything else on floor one is cleared to unbuilt ground an Architect can build on.
//! The other stairs up from it go with their landings, so the centre's is the one way up.

use std::collections::{BTreeMap, BTreeSet};

use observed_core::TeamId;
use observed_facility::hex_wfc::{ClimbPart, HexArchetype, HexPlacement, HexSpace};
use observed_hex::{HexCoord, HexFace, PortClass, lateral_distance};

use crate::hex_wfc::HexWfcMatch;

/// How long the opening lasts: ninety seconds at sixty ticks a second.
pub const OPENING_TICKS: u64 = 90 * 60;

/// What the opening laid out on floor one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpeningFloor {
    /// The foot of the stair up: where every team's route leads.
    pub stair: HexCoord,
    /// The cell each team starts on.
    pub starts: BTreeMap<TeamId, HexCoord>,
}

/// Why floor one could not be laid out for an opening.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpeningError {
    /// Floor one has no stair up.
    NoStair,
    /// Nowhere on floor one to start a team.
    NoStart(TeamId),
    /// The facility refused the clearing.
    Clearing,
    /// A team's bodies would not fit at its start.
    Blocked(TeamId),
}

/// The corners teams start in, in team order: opposite corners first, so two teams are as
/// far apart as the floor allows.
fn corners(cols: u16, rows: u16) -> [(u16, u16); 4] {
    let (q, r) = (cols.saturating_sub(1), rows.saturating_sub(1));
    [(0, 0), (q, r), (q, 0), (0, r)]
}

fn unbuilt(coord: HexCoord) -> HexPlacement {
    HexPlacement {
        coord,
        space: HexSpace::Void,
        archetype: HexArchetype::Void,
        doors: 0,
        low_doors: 0,
        up: PortClass::Sealed,
        down: PortClass::Sealed,
    }
}

/// Lay floor one of `physical` out for an opening, and stand each team at its start.
/// Before the first tick, and before the Ascent rules are made from the facility.
pub fn prepare(physical: &mut HexWfcMatch) -> Result<OpeningFloor, OpeningError> {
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
    Ok(OpeningFloor { stair, starts })
}

#[cfg(test)]
mod tests;

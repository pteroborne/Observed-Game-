//! The Rogue's debt (docs/plans/opening_lab_into_the_game.md, step 7; the Opening Lab).
//!
//! On an opening's floor the bot Rogue lays no tiles of its own choosing. It is owed a tile
//! for every doorway a loyal play leaves open onto open ground, and lays what a team owes
//! it when that team's cooldown ends: so a hall or a junction, which leave doorways open,
//! costs more than it gives, and a route laid tight costs little.
//!
//! The Rogue builds only beside loyal tiles that have stood for [`STALE_COOLDOWNS`]
//! cooldowns: it works on what a team left behind, never at the front it is building. The
//! lab found that a Rogue building on fresh tiles snowballs, and that at this rule its
//! full rate of one tile a doorway leaves every floor finishable. First it grows a
//! corridor from a sealed lair toward the team's route, and opens it into the route; with
//! no lair left sealed, it takes the cell the route needs next among the stale ones and
//! turns it the wrong way, joined to the route so that it lengthens it rather than capping
//! it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use observed_facility::hex_wfc::{HexPlacement, authored_hall};
use observed_hex::{HexCoord, HexFace, lateral_distance};

use super::{ARCHITECT_COOLDOWN_TICKS, ArchitectLab, ObserverState, TeamId, TileShape};

/// How many cooldowns a loyal tile is fresh for: the Rogue builds beside none younger.
pub const STALE_COOLDOWNS: u64 = 2;

/// How long the Rogue lets a match run before it is owed anything: a minute. With the
/// ring road there is no planning phase, and owed from the first play it opened both lairs
/// onto the ring within twenty seconds, minors loose where the Observers were running
/// before any route existed (the production seeds, 2026-10-13).
pub const ROGUE_GRACE_TICKS: u64 = 60 * 60;

impl ArchitectLab {
    /// Whether the Rogue builds by debt here: on an opening's floor, against a bot Rogue.
    #[must_use]
    pub fn rogue_by_debt(&self) -> bool {
        self.opening_hexagon.is_some()
    }

    /// Owe the Rogue a tile for each doorway `placement`, just built by `team`, leaves open
    /// onto open ground; and stamp the cell's age.
    pub(crate) fn owe_rogue(&mut self, team: TeamId, placement: HexPlacement) {
        self.built_at.insert(placement.coord, (team, self.tick));
        // The opening is planning: it owes the Rogue nothing, as it raises no pressure;
        // nor does a match's first minute.
        if !self.rogue_by_debt() || self.in_opening() || self.tick < ROGUE_GRACE_TICKS {
            return;
        }
        let grid = self.world.config.grid();
        let open = HexFace::LATERAL
            .into_iter()
            .filter(|&face| placement.is_open(face))
            .filter_map(|face| grid.neighbor(placement.coord, face))
            .filter(|next| {
                !self.outside_opening(*next)
                    && self
                        .world
                        .placements
                        .get(next)
                        .is_some_and(|other| !other.space.built())
            })
            .count();
        *self.rogue_debt.entry(team).or_default() += u32::try_from(open).unwrap_or(u32::MAX);
    }

    /// Whether `cell` is outside an opening's hexagon.
    #[must_use]
    pub fn outside_opening(&self, cell: HexCoord) -> bool {
        self.opening_hexagon.is_some_and(|(centre, radius)| {
            cell.level == centre.level && lateral_distance(cell, centre) > u32::from(radius)
        })
    }

    /// Whether a loyal tile beside `cell` is still fresh.
    fn fresh_beside(&self, cell: HexCoord) -> bool {
        let grid = self.world.config.grid();
        let fresh_for = STALE_COOLDOWNS * u64::from(ARCHITECT_COOLDOWN_TICKS);
        HexFace::LATERAL.into_iter().any(|face| {
            grid.neighbor(cell, face).is_some_and(|next| {
                self.built_at
                    .get(&next)
                    .is_some_and(|&(_, at)| self.tick.saturating_sub(at) < fresh_for)
            })
        })
    }

    /// Lay what `team` owes the Rogue, as far as there is anywhere to lay it.
    pub(crate) fn pay_rogue(&mut self, team: TeamId) {
        let owed = self.rogue_debt.remove(&team).unwrap_or(0);
        for _ in 0..owed {
            let Some(placement) = self.rogue_tile(team) else {
                break;
            };
            self.rewrite(placement);
            self.rogue_tiles.insert(placement.coord);
        }
        if owed > 0 {
            self.refresh_contradictions();
        }
    }

    /// Where the Rogue may put a tile at all: open ground (or a tile of its own) in the
    /// floor, unwatched, unoccupied, unanchored, beside no fresh loyal tile, walling off no
    /// stair, opening onto nothing outside the floor, and meeting every built neighbour
    /// doorway for doorway. A mismatch is a contradiction, which retracts the loyal tiles
    /// around it one after another: the Rogue lengthens a route, it does not unbuild it.
    fn rogue_may_build(&self, placement: &HexPlacement) -> bool {
        let cell = placement.coord;
        let grid = self.world.config.grid();
        let Some(here) = self.world.placements.get(&cell) else {
            return false;
        };
        (!here.space.built() || self.rogue_tiles.contains(&cell))
            && !self.outside_opening(cell)
            && !self.observed.contains(&cell)
            && !self.occupied().contains(&cell)
            && !self.anchored.contains(&cell)
            && !self.prison_core.contains(&cell)
            && !self.fresh_beside(cell)
            && !self.walls_off_stair(cell, placement.doors)
            && self.mismatches_around(&[*placement]).1 == 0
            && HexFace::LATERAL.into_iter().all(|face| {
                !placement.is_open(face)
                    || grid
                        .neighbor(cell, face)
                        .is_some_and(|next| !self.outside_opening(next))
            })
    }

    /// The Rogue's next tile against `team`: a lair's corridor toward its route, or a
    /// wrong turn on it.
    fn rogue_tile(&self, team: TeamId) -> Option<HexPlacement> {
        let grid = self.world.config.grid();
        let from: Vec<HexCoord> = self
            .observers
            .values()
            .filter(|o| o.team == team && o.state == ObserverState::Active)
            .map(|o| o.cell)
            .collect();
        if from.is_empty() {
            return None;
        }
        let ground = self.floor_ground(from);
        let front = self.frontier(&ground);
        // How far each open cell is from the team's route, across open ground.
        let mut near: BTreeMap<HexCoord, u32> = front.iter().map(|&c| (c, 0)).collect();
        let mut queue: VecDeque<HexCoord> = front.iter().copied().collect();
        while let Some(cell) = queue.pop_front() {
            let next_near = near[&cell] + 1;
            for face in HexFace::LATERAL {
                if let Some(next) = grid.neighbor(cell, face)
                    && self
                        .world
                        .placements
                        .get(&next)
                        .is_some_and(|p| !p.space.built())
                    && !self.outside_opening(next)
                    && !near.contains_key(&next)
                {
                    near.insert(next, next_near);
                    queue.push_back(next);
                }
            }
        }
        let shapes: Vec<u8> = TileShape::AUTHORED
            .into_iter()
            .flat_map(|shape| (0..6).map(move |rotation| shape.doors(rotation)))
            .collect::<BTreeSet<u8>>()
            .into_iter()
            .collect();
        let joins = |placement: &HexPlacement, into: &dyn Fn(HexCoord) -> bool| {
            HexFace::LATERAL.into_iter().any(|face| {
                placement.is_open(face)
                    && grid.neighbor(placement.coord, face).is_some_and(|next| {
                        into(next)
                            && self.world.placements.get(&next).is_some_and(|other| {
                                other.space.built() && other.is_open(face.opposite())
                            })
                    })
            })
        };
        // 1. A sealed lair: grow its corridor toward the team, and open it into the route.
        let mut best: Option<((u8, u32), HexPlacement)> = None;
        for lair in self.lairs.iter().filter(|lair| lair.released.is_none()) {
            let Some(&seed) = lair.cells.iter().next() else {
                continue;
            };
            let network = self.floor_ground(vec![seed]);
            if network.iter().any(|cell| ground.contains(cell)) {
                continue;
            }
            for cell in self.frontier(&network) {
                let Some(&here) = near.get(&cell) else {
                    continue;
                };
                for &doors in &shapes {
                    let Some(placement) = authored_hall(cell, doors) else {
                        continue;
                    };
                    if !self.rogue_may_build(&placement)
                        || !joins(&placement, &|n| network.contains(&n))
                    {
                        continue;
                    }
                    let opens = joins(&placement, &|n| ground.contains(&n));
                    let toward = HexFace::LATERAL.into_iter().any(|face| {
                        placement.is_open(face)
                            && grid
                                .neighbor(cell, face)
                                .and_then(|next| near.get(&next))
                                .is_some_and(|&d| d < here)
                    });
                    if !opens && !toward {
                        continue;
                    }
                    let score = (u8::from(!opens), here);
                    if best.is_none_or(|(b, _)| score < b) {
                        best = Some((score, placement));
                    }
                }
            }
        }
        if let Some((_, placement)) = best {
            return Some(placement);
        }
        // 2. A wrong turn: the stale cell the route needs next, joined to it and leading
        // away from the stair.
        let stair = self.opening_stair?;
        let goal = self.opening_goal(stair);
        let distances = self.build_distances(&goal.1);
        let mut best: Option<(u32, HexPlacement)> = None;
        for &cell in &front {
            let Some(&at) = distances.get(&cell) else {
                continue;
            };
            for &doors in &shapes {
                let Some(placement) = authored_hall(cell, doors) else {
                    continue;
                };
                if !self.rogue_may_build(&placement) || !joins(&placement, &|n| ground.contains(&n))
                {
                    continue;
                }
                let mut onward = false;
                let mut helps = joins(&placement, &|n| goal.0.contains(&n));
                for face in HexFace::LATERAL
                    .into_iter()
                    .filter(|&f| placement.is_open(f))
                {
                    if let Some(&d) = grid
                        .neighbor(cell, face)
                        .and_then(|next| distances.get(&next))
                    {
                        onward = true;
                        helps |= d < at;
                    }
                }
                if !onward || helps {
                    continue;
                }
                if best.is_none_or(|(b, _)| at < b) {
                    best = Some((at, placement));
                }
            }
        }
        best.map(|(_, placement)| placement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compact lab, playing by debt: an opening's hexagon wide enough to cover it.
    fn lab() -> ArchitectLab {
        let mut sim = ArchitectLab::new(7).expect("the pinned compact facility solves");
        let config = sim.world.config;
        sim.opening_hexagon = Some((
            HexCoord {
                q: config.cols / 2,
                r: config.rows / 2,
                level: 0,
            },
            config.cols + config.rows,
        ));
        sim
    }

    /// A built cell with at least one doorway onto open ground.
    fn open_tile(sim: &ArchitectLab) -> HexPlacement {
        let grid = sim.world.config.grid();
        *sim.world
            .placements
            .values()
            .find(|placement| {
                placement.space.built()
                    && HexFace::LATERAL.into_iter().any(|face| {
                        placement.is_open(face)
                            && grid.neighbor(placement.coord, face).is_some_and(|next| {
                                sim.world
                                    .placements
                                    .get(&next)
                                    .is_some_and(|p| !p.space.built())
                            })
                    })
            })
            .expect("a tile with an open doorway")
    }

    #[test]
    fn a_tile_owes_the_rogue_a_tile_per_doorway_it_leaves_open() {
        let mut sim = lab();
        sim.tick = ROGUE_GRACE_TICKS;
        let placement = open_tile(&sim);
        let grid = sim.world.config.grid();
        let open = HexFace::LATERAL
            .into_iter()
            .filter(|&face| placement.is_open(face))
            .filter(|&face| {
                grid.neighbor(placement.coord, face).is_some_and(|next| {
                    sim.world
                        .placements
                        .get(&next)
                        .is_some_and(|p| !p.space.built())
                })
            })
            .count();
        sim.owe_rogue(TeamId(0), placement);
        assert_eq!(sim.rogue_debt[&TeamId(0)], u32::try_from(open).unwrap());
        assert_eq!(sim.built_at[&placement.coord], (TeamId(0), sim.tick));
    }

    /// A match's first minute owes the Rogue nothing, though it still dates the tile.
    #[test]
    fn the_rogue_is_owed_nothing_in_a_matchs_first_minute() {
        let mut sim = lab();
        sim.tick = ROGUE_GRACE_TICKS - 1;
        let placement = open_tile(&sim);
        sim.owe_rogue(TeamId(0), placement);
        assert_eq!(sim.rogue_debt.get(&TeamId(0)).copied().unwrap_or(0), 0);
        assert_eq!(sim.built_at[&placement.coord], (TeamId(0), sim.tick));
    }

    /// The Rogue builds beside no loyal tile younger than the stale age.
    #[test]
    fn the_rogue_waits_until_a_tile_is_stale() {
        let mut sim = lab();
        let placement = open_tile(&sim);
        sim.owe_rogue(TeamId(0), placement);
        let grid = sim.world.config.grid();
        let beside = HexFace::LATERAL
            .into_iter()
            .filter_map(|face| grid.neighbor(placement.coord, face))
            .find(|next| {
                sim.world
                    .placements
                    .get(next)
                    .is_some_and(|p| !p.space.built())
            })
            .expect("open ground beside it");
        assert!(sim.fresh_beside(beside));
        sim.tick += STALE_COOLDOWNS * u64::from(ARCHITECT_COOLDOWN_TICKS);
        assert!(!sim.fresh_beside(beside));
    }
}

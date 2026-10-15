//! The loyal bot in an opening: laying its team's route from its corner to floor one's
//! stair up (`ascent::plan`).
//!
//! The ordinary tree builds only what shortens a way up that already exists, and on a
//! floor cleared for an opening there is none: it would hold every card. Here the bot
//! grows the ground its team can walk toward the stair's doorway instead, a tile a play,
//! and turns its hand over when nothing in it helps.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use observed_facility::hex_wfc::{HexPlacement, authored_hall};
use observed_hex::{HexCoord, HexFace, lateral_distance};

use super::util::command_key;
use super::{ArchitectCommand, ArchitectLab, CardId, CardKind, ObserverState, TeamId, TileShape};

/// How many tiles out of its way the bot builds to reach a wonder its team can claim (the
/// Opening Lab's detour budget).
const WONDER_DETOUR: u32 = 3;

impl ArchitectLab {
    /// What a route joins to reach floor one's stair: every cell walkable from the stair on
    /// its floor (a rival's finished route among them), and the unbuilt ground their
    /// doorways open onto, which is where the joining tile goes.
    pub(crate) fn opening_goal(&self, stair: HexCoord) -> (BTreeSet<HexCoord>, BTreeSet<HexCoord>) {
        let grid = self.world.config.grid();
        let network = self.floor_ground(vec![stair]);
        let doorsteps: BTreeSet<HexCoord> = network
            .iter()
            .flat_map(|&cell| {
                let here = self.world.placements[&cell];
                HexFace::LATERAL
                    .into_iter()
                    .filter(move |&face| here.is_open(face))
                    .filter_map(move |face| grid.neighbor(cell, face))
            })
            .filter(|next| self.buildable(*next) && self.finishable(*next, None))
            .collect();
        (network, doorsteps)
    }

    /// How many tiles each unbuilt cell of the stair's floor is from joining the stair's
    /// network: none at a doorstep, and one more for each unbuilt cell between, walked
    /// across open ground alone. A route that heads straight for the stair can run into a
    /// room or its own dead end; counted this way, the nearest ground is the ground a route
    /// can actually be laid across.
    pub(super) fn build_distances(
        &self,
        doorsteps: &BTreeSet<HexCoord>,
    ) -> BTreeMap<HexCoord, u32> {
        let grid = self.world.config.grid();
        let mut distance: BTreeMap<HexCoord, u32> =
            doorsteps.iter().map(|&cell| (cell, 0)).collect();
        let mut queue: VecDeque<HexCoord> = doorsteps.iter().copied().collect();
        while let Some(cell) = queue.pop_front() {
            let next_distance = distance[&cell] + 1;
            for face in HexFace::LATERAL {
                if let Some(next) = grid.neighbor(cell, face)
                    && self.buildable(next)
                    && !distance.contains_key(&next)
                {
                    distance.insert(next, next_distance);
                    queue.push_back(next);
                }
            }
        }
        distance
    }

    /// The unbuilt cells `ground`'s doorways open onto: where a tile can join it.
    pub(super) fn frontier(&self, ground: &BTreeSet<HexCoord>) -> BTreeSet<HexCoord> {
        let grid = self.world.config.grid();
        ground
            .iter()
            .flat_map(|&cell| {
                let here = self.world.placements[&cell];
                HexFace::LATERAL
                    .into_iter()
                    .filter(move |&face| here.is_open(face))
                    .filter_map(move |face| grid.neighbor(cell, face))
            })
            .filter(|cell| !ground.contains(cell) && self.buildable(*cell))
            .collect()
    }

    /// Whether a route can be laid across `cell`: open ground, or a tile the Rogue laid by
    /// debt, which a loyal Architect may build over (the Opening Lab: a bot that cannot
    /// reads the Rogue's corridors as walls, and stalls behind them).
    pub(super) fn buildable(&self, cell: HexCoord) -> bool {
        self.rogue_tiles.contains(&cell)
            || self
                .world
                .placements
                .get(&cell)
                .is_some_and(|placement| !placement.space.built())
    }

    /// How many tiles `team`'s route is short of the opening's stair, across open ground.
    /// `Some(0)` once it can walk to the stair; `None` without an opening, with nobody on
    /// its floor, or with no open ground between.
    #[must_use]
    pub fn opening_gap(&self, team: TeamId) -> Option<u32> {
        let stair = self.opening_stair?;
        let from: Vec<HexCoord> = self
            .observers
            .values()
            .filter(|o| o.team == team && o.state == ObserverState::Active)
            .map(|o| o.cell)
            .filter(|cell| cell.level == stair.level)
            .collect();
        if from.is_empty() {
            return None;
        }
        let ground = self.floor_ground(from);
        if ground.contains(&stair) {
            return Some(0);
        }
        let (_, doorsteps) = self.opening_goal(stair);
        let distances = self.build_distances(&doorsteps);
        self.frontier(&ground)
            .iter()
            .filter_map(|cell| distances.get(cell))
            .map(|distance| distance + 1)
            .min()
    }

    /// Whether some tile the corpus builds could fill empty `cell`, with `play` built
    /// beside it: a shape whose doorways meet every open doorway facing it, and open onto
    /// no wall, no edge of the lattice, and nothing outside an opening's hexagon. Three of
    /// a team's own doorways facing one cell from three sides in a row is a cell nothing
    /// fills (no tile has three doorways in a row), and a play that fits only by
    /// mismatching a doorway there is a contradiction.
    fn fillable(&self, cell: HexCoord, play: &HexPlacement) -> bool {
        let (needed, walled) = self.needs(cell, Some(play));
        TileShape::AUTHORED.into_iter().any(|shape| {
            (0..6).any(|rotation| {
                let doors = shape.doors(rotation);
                doors & needed == needed && doors & walled == 0
            })
        })
    }

    /// What a tile on empty `cell` must open (`needed`) and must not (`walled`), as door
    /// masks, with `play` built beside it: the doorways facing it, and the walls, the
    /// lattice's edge and the rock outside an opening's hexagon.
    fn needs(&self, cell: HexCoord, play: Option<&HexPlacement>) -> (u8, u8) {
        let grid = self.world.config.grid();
        let outside = |at: HexCoord| {
            self.opening_hexagon.is_some_and(|(centre, radius)| {
                at.level == centre.level && lateral_distance(at, centre) > u32::from(radius)
            })
        };
        let (mut needed, mut walled) = (0u8, 0u8);
        for face in HexFace::LATERAL {
            let bit = 1u8 << face.index();
            let Some(next) = grid.neighbor(cell, face) else {
                walled |= bit;
                continue;
            };
            if outside(next) {
                walled |= bit;
                continue;
            }
            let there = match play {
                Some(play) if next == play.coord => Some(*play),
                _ => self.world.placements.get(&next).copied(),
            };
            match there {
                Some(other) if other.space.built() => {
                    if other.is_open(face.opposite()) {
                        needed |= bit;
                    } else {
                        walled |= bit;
                    }
                }
                _ => {}
            }
        }
        (needed, walled)
    }

    /// Whether a route can still be finished through empty `cell`, with `play` built
    /// beside it: some authored tile meets it (`needs`), turns its back on no stair, and
    /// leaves every cell beside it fillable in turn. Two steps of [`Self::fillable`], for
    /// the stair's doorsteps alone: the corpus has no wide turn, so a doorstep beside the
    /// stair's foot reached from the wrong side can be a cell no tile will ever finish,
    /// and a route that counts it as the way in stops one tile short for good.
    fn finishable(&self, cell: HexCoord, play: Option<&HexPlacement>) -> bool {
        let (needed, walled) = self.needs(cell, play);
        TileShape::AUTHORED.into_iter().any(|shape| {
            (0..6).any(|rotation| {
                let doors = shape.doors(rotation);
                doors & needed == needed
                    && doors & walled == 0
                    && !self.walls_off_stair(cell, doors)
                    && authored_hall(cell, doors).is_some_and(|tile| self.leaves_fillable(&tile))
            })
        })
    }

    /// Whether `play` leaves every empty cell beside it in the floor fillable (`fillable`).
    /// Rock outside an opening's hexagon is never filled, so never asked.
    fn leaves_fillable(&self, play: &HexPlacement) -> bool {
        let grid = self.world.config.grid();
        HexFace::LATERAL.into_iter().all(|face| {
            grid.neighbor(play.coord, face).is_none_or(|next| {
                self.outside_opening(next)
                    || self
                        .world
                        .placements
                        .get(&next)
                        .is_some_and(|placement| placement.space.built())
                    || self.fillable(next, play)
            })
        })
    }

    /// The cells walkable from `from` without leaving their floor: what a team on an
    /// opening's floor can reach. Kept to the floor so the question costs a floor's walk,
    /// not the whole building's.
    pub(super) fn floor_ground(&self, from: Vec<HexCoord>) -> BTreeSet<HexCoord> {
        let mut ground: BTreeSet<HexCoord> = from.iter().copied().collect();
        let mut open = from;
        while let Some(cell) = open.pop() {
            for next in self.exits(cell) {
                if next.level == cell.level && ground.insert(next) {
                    open.push(next);
                }
            }
        }
        ground
    }

    /// Whether all of `team` that is free stands on an opening's floor: none of it has
    /// climbed yet. A stair or a wonder card is for the floors above, and floor one refuses
    /// both (the 2026-10-14 playtest dealt them once the route was open, and refused them).
    #[must_use]
    pub fn all_on_opening_floor(&self, team: TeamId) -> bool {
        let Some(stair) = self.opening_stair else {
            return false;
        };
        let mut active = self
            .observers
            .values()
            .filter(|o| o.team == team && o.state == ObserverState::Active)
            .peekable();
        active.peek().is_some() && active.all(|o| o.cell.level == stair.level)
    }

    /// Whether `team` still has an opening's route to lay: some of it stands on floor
    /// one, and none of it can walk to the stair yet.
    #[must_use]
    pub fn lays_opening_route(&self, team: TeamId) -> bool {
        let Some(stair) = self.opening_stair else {
            return false;
        };
        let from: Vec<HexCoord> = self
            .observers
            .values()
            .filter(|o| o.team == team && o.state == ObserverState::Active)
            .map(|o| o.cell)
            .filter(|cell| cell.level == stair.level)
            .collect();
        !from.is_empty() && !self.floor_ground(from).contains(&stair)
    }

    /// The play that brings `own`'s walkable ground nearest the opening's stair, while some
    /// of the team stands on its floor and none can walk to it yet. A discard when nothing
    /// in hand helps. `None` once the way is open, or outside an opening's floor.
    pub(super) fn toward_opening(
        &self,
        team: TeamId,
        own: &[HexCoord],
    ) -> Option<ArchitectCommand> {
        let stair = self.opening_stair?;
        let from: Vec<HexCoord> = own
            .iter()
            .copied()
            .filter(|cell| cell.level == stair.level)
            .collect();
        if from.is_empty() {
            return None;
        }
        let ground = self.floor_ground(from);
        if ground.contains(&stair) {
            return None;
        }
        // A wonder the team can still claim, a few tiles out of the way: build to it first,
        // as the Opening Lab's bot does (its rewards outlast the floor). Out of the way is
        // the route through the wonder against the route straight on, so a wonder near the
        // route but behind it is one the bot leaves; and one the route is already passing
        // costs nothing, so the bot keeps to it once started. Where the floor has a planning
        // phase, only during it: once the bodies walk there, a detour is tiles the Rogue is
        // owed for while they wait at an unfinished route (seed 5 of the production run
        // chained a dozen tiles of detours with its route four short). On the ring there is
        // none, and the bodies run the ring meanwhile.
        let frontier = self.frontier(&ground);
        let stair_goal = self.opening_goal(stair);
        let to_stair = self.build_distances(&stair_goal.1);
        let gap_of = |distances: &BTreeMap<HexCoord, u32>, from: &BTreeSet<HexCoord>| {
            from.iter()
                .filter_map(|c| distances.get(c))
                .min()
                .map(|d| d + 1)
        };
        let straight = gap_of(&to_stair, &frontier);
        let detour = self
            .wonders
            .iter()
            .filter(|wonder| {
                (self.opening_until == 0 || self.in_opening())
                    && !self.has_reward(team, wonder.kind)
                    && wonder.claimed_by.is_none_or(|owner| owner == team)
                    && !wonder.cells.iter().any(|cell| ground.contains(cell))
            })
            .filter_map(|wonder| {
                let cell = *wonder.cells.iter().next()?;
                let (_, doorsteps) = self.opening_goal(cell);
                let there = gap_of(&self.build_distances(&doorsteps), &frontier)?;
                // The tile on the wonder's doorstep is counted once, in `there`.
                let on = gap_of(&to_stair, &doorsteps)? - 1;
                let extra = (there + on).saturating_sub(straight?);
                (extra <= WONDER_DETOUR).then_some((extra, there, cell))
            })
            .min();
        let (goal, distances) = match detour {
            Some((.., cell)) => {
                let goal = self.opening_goal(cell);
                let distances = self.build_distances(&goal.1);
                (goal, distances)
            }
            None => (stair_goal.clone(), to_stair.clone()),
        };
        let grid = self.world.config.grid();
        // A sealed lair's cells: a play that opens one lets its Guardian out.
        let lair: BTreeSet<HexCoord> = self
            .lairs
            .iter()
            .filter(|lair| lair.released.is_none())
            .flat_map(|lair| lair.cells.iter().copied())
            .collect();
        // A doorway between the play and a cell `wanted` admits, open on both sides.
        let opens_onto = |placement: &HexPlacement, wanted: &dyn Fn(HexCoord) -> bool| {
            HexFace::LATERAL.into_iter().any(|face| {
                placement.is_open(face)
                    && grid.neighbor(placement.coord, face).is_some_and(|next| {
                        wanted(next)
                            && self
                                .world
                                .placements
                                .get(&next)
                                .is_some_and(|other| other.is_open(face.opposite()))
                    })
            })
        };
        // Doorways the play leaves onto open ground, by whether they lead nearer joining
        // than the play's own cell, as near, or further: where the next play goes.
        let onward = |placement: &HexPlacement, at: u32| {
            let mut leads = (0usize, 0usize, 0usize);
            for face in HexFace::LATERAL {
                if !placement.is_open(face) {
                    continue;
                }
                let Some(&d) = grid
                    .neighbor(placement.coord, face)
                    .and_then(|next| distances.get(&next))
                else {
                    continue;
                };
                match d.cmp(&at) {
                    std::cmp::Ordering::Less => leads.0 += 1,
                    std::cmp::Ordering::Equal => leads.1 += 1,
                    std::cmp::Ordering::Greater => leads.2 += 1,
                }
            }
            leads
        };
        // Tiles only, six turns each, on the frontier alone: the general search tries every
        // card at every turn around the team, a stair's hundred and twenty among them.
        let tiles: Vec<(CardId, TileShape)> = self
            .deck
            .hand
            .iter()
            .filter_map(|card| match card.kind {
                CardKind::Tile(shape) => Some((card.id, shape)),
                _ => None,
            })
            .collect();
        let play = frontier
            .iter()
            .flat_map(|&target| {
                tiles.iter().flat_map(move |&(card, shape)| {
                    (0..6).map(move |rotation| (card, shape, target, rotation))
                })
            })
            .filter_map(|(card, shape, target, rotation)| {
                let command = ArchitectCommand::Play {
                    card,
                    target,
                    rotation,
                };
                self.refusal(command).is_none().then(|| {
                    (
                        command,
                        vec![self.played_placement(shape, target, rotation)],
                    )
                })
            })
            .filter(|(_, changes)| self.mismatches_around(changes).1 == 0)
            // Never leave an empty cell beside the play that no tile could fill.
            .filter(|(_, changes)| self.leaves_fillable(&changes[0]))
            // Nor a doorstep of the stair that no tile could finish the route through.
            .filter(|(_, changes)| {
                HexFace::LATERAL.into_iter().all(|face| {
                    grid.neighbor(changes[0].coord, face).is_none_or(|next| {
                        !stair_goal.1.contains(&next) || self.finishable(next, Some(&changes[0]))
                    })
                })
            })
            .filter(|(_, changes)| opens_onto(&changes[0], &|next| ground.contains(&next)))
            .filter_map(|(command, changes)| {
                let placement = changes[0];
                let arrives = opens_onto(&placement, &|next| goal.0.contains(&next));
                let at = *distances.get(&placement.coord)?;
                let (ahead, side, away) = onward(&placement, at);
                // Nearer first; sideways, round a room or a stair, when nothing nearer fits;
                // a step away, out of a pocket, last (the Opening Lab's tiers).
                let tier = if arrives {
                    0
                } else if ahead > 0 {
                    1
                } else if side > 0 {
                    2
                } else if away > 0 {
                    3
                } else {
                    return None;
                };
                // Into a lair only when nothing else will do; and the route finished
                // before any wonder, however near. Between plays as good, the one nearest
                // the team's own bodies: on the ring every team's ground is the whole edge,
                // and without it both would build out from the same doorway.
                let opens_lair = opens_onto(&placement, &|next| lair.contains(&next));
                let finishes = opens_onto(&placement, &|next| stair_goal.0.contains(&next));
                let near_own = own
                    .iter()
                    .map(|&cell| lateral_distance(cell, placement.coord))
                    .min()
                    .unwrap_or(u32::MAX);
                Some((
                    (
                        opens_lair,
                        !finishes,
                        tier,
                        at,
                        usize::MAX - ahead,
                        near_own,
                        command_key(command),
                    ),
                    command,
                ))
            })
            .min_by_key(|(key, _)| *key);
        // One tile from the stair, a play that does not finish the route only spends a
        // card and owes the Rogue for its doorways: dig for the tile that does instead.
        let one_short = frontier.iter().any(|cell| to_stair.get(cell) == Some(&0));
        if let Some(((_, unfinished, ..), command)) = play
            && !(one_short && unfinished)
        {
            return Some(command);
        }
        // Nothing in hand lays the route: turn over the card least likely to, a card
        // that builds nothing first.
        self.deck
            .hand
            .iter()
            .min_by_key(|card| (matches!(card.kind, CardKind::Tile(_)), card.id))
            .map(|card| ArchitectCommand::Discard { card: card.id })
    }
}

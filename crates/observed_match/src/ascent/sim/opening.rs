//! The loyal bot in an opening: laying its team's route from its corner to floor one's
//! stair up (`ascent::plan`).
//!
//! The ordinary tree builds only what shortens a way up that already exists, and on a
//! floor cleared for an opening there is none: it would hold every card. Here the bot
//! grows the ground its team can walk toward the stair's doorway instead, a tile a play,
//! and turns its hand over when nothing in it helps.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use observed_facility::hex_wfc::HexPlacement;
use observed_hex::{HexCoord, HexFace};

use super::util::command_key;
use super::{ArchitectCommand, ArchitectLab, CardId, CardKind, ObserverState, TeamId, TileShape};

impl ArchitectLab {
    /// What a route joins to reach floor one's stair: every cell walkable from the stair on
    /// its floor (a rival's finished route among them), and the unbuilt ground their
    /// doorways open onto, which is where the joining tile goes.
    fn opening_goal(&self, stair: HexCoord) -> (BTreeSet<HexCoord>, BTreeSet<HexCoord>) {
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
            .filter(|next| {
                self.world
                    .placements
                    .get(next)
                    .is_some_and(|placement| !placement.space.built())
            })
            .collect();
        (network, doorsteps)
    }

    /// How many tiles each unbuilt cell of the stair's floor is from joining the stair's
    /// network: none at a doorstep, and one more for each unbuilt cell between, walked
    /// across open ground alone. A route that heads straight for the stair can run into a
    /// room or its own dead end; counted this way, the nearest ground is the ground a route
    /// can actually be laid across.
    fn build_distances(&self, doorsteps: &BTreeSet<HexCoord>) -> BTreeMap<HexCoord, u32> {
        let grid = self.world.config.grid();
        let mut distance: BTreeMap<HexCoord, u32> =
            doorsteps.iter().map(|&cell| (cell, 0)).collect();
        let mut queue: VecDeque<HexCoord> = doorsteps.iter().copied().collect();
        while let Some(cell) = queue.pop_front() {
            let next_distance = distance[&cell] + 1;
            for face in HexFace::LATERAL {
                if let Some(next) = grid.neighbor(cell, face)
                    && self
                        .world
                        .placements
                        .get(&next)
                        .is_some_and(|placement| !placement.space.built())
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
    fn frontier(&self, ground: &BTreeSet<HexCoord>) -> BTreeSet<HexCoord> {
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
            .filter(|cell| {
                self.world
                    .placements
                    .get(cell)
                    .is_some_and(|placement| !placement.space.built())
            })
            .collect()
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

    /// The cells walkable from `from` without leaving their floor: what a team on an
    /// opening's floor can reach. Kept to the floor so the question costs a floor's walk,
    /// not the whole building's.
    fn floor_ground(&self, from: Vec<HexCoord>) -> BTreeSet<HexCoord> {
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
    pub(super) fn toward_opening(&self, own: &[HexCoord]) -> Option<ArchitectCommand> {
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
        let goal = self.opening_goal(stair);
        let distances = self.build_distances(&goal.1);
        let grid = self.world.config.grid();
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
        // Doorways the play leaves onto ground nearer joining: where the next play goes.
        let onward = |placement: &HexPlacement, at: u32| {
            HexFace::LATERAL
                .into_iter()
                .filter(|&face| placement.is_open(face))
                .filter_map(|face| grid.neighbor(placement.coord, face))
                .filter(|next| distances.get(next).is_some_and(|&d| d < at))
                .count()
        };
        let frontier = self.frontier(&ground);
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
            .filter(|(_, changes)| opens_onto(&changes[0], &|next| ground.contains(&next)))
            .filter_map(|(command, changes)| {
                let placement = changes[0];
                let arrives = opens_onto(&placement, &|next| goal.0.contains(&next));
                let at = *distances.get(&placement.coord)?;
                let ahead = onward(&placement, at);
                (arrives || ahead > 0).then_some((
                    (!arrives, at, usize::MAX - ahead, command_key(command)),
                    command,
                ))
            })
            .min_by_key(|(key, _)| *key)
            .map(|(_, command)| command);
        if play.is_some() {
            return play;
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

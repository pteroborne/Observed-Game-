//! The loyal Architect bot: a behaviour tree that builds for its own team.
//!
//! The design admits a loyal bot only through the command boundary the Rogue bot proved
//! (`docs/architect_ascent_design.md`, section 9): it asks the same legality query a
//! human's preview asks, and its choice is submitted exactly as a human play is. It is
//! called in its team's context - that team's hand, cooldown and knowledge - by the
//! session, so it can neither see nor play what its human counterpart could not.
//!
//! It judges a play without making it. Previewing each candidate on a copy of the rules
//! cost 190 ms a decision on a production facility, because every copy carries the whole
//! facility. A tile play changes one cell, so what it does is local: the doorways around
//! that cell, and whether its doors join a cell the team can reach to a cell nearer the
//! summit. One search from the summit and one from each Observer answer the second for
//! every candidate at once.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use observed_facility::hex_wfc::HexPlacement;
use observed_hex::{HexCoord, HexFace, PortClass, ports_compatible, travel_distance};

use super::util::lateral_face;
use super::{
    ArchitectCommand, ArchitectLab, BehaviorTrace, CardKind, ObserverState, TeamId, command_key,
};

/// How far from its own Observers the bot looks for a play, in cells. A route is built
/// where the team is, and the bound keeps a production facility's decision in budget.
pub(super) const REACH: u32 = 3;
/// What an Observer with no way up costs the score: far more than any real route.
pub(super) const NO_WAY_UP: usize = 10_000;
/// How far an Observer's own search runs, in steps: past every cell a candidate within
/// [`REACH`] can join, with room for the walk to wind.
const OWN_SEARCH_STEPS: usize = 12;

/// One candidate, judged: mismatched doorways around its cell after the play, before
/// it, and the team's way up after it.
struct Judged {
    after: usize,
    before: usize,
    way_up: usize,
    command: ArchitectCommand,
}

impl ArchitectLab {
    /// The loyal Architect's intent for `team`, in that team's hand context.
    ///
    /// 1. Wait for the cooldown.
    /// 2. On an opening's floor, lay the route to its stair (`opening`).
    /// 3. Repair: play what mends mismatched doorways, before a floor starts retracting.
    /// 4. Answer: build within reach of a route the team `asked` for, nearest the oldest
    ///    ask first, breaking nothing and losing none of the way up.
    /// 5. Build up: play what shortens the team's way to the summit, breaking nothing.
    /// 6. Otherwise hold the card.
    #[must_use]
    pub fn loyal_intent(
        &self,
        team: TeamId,
        asked: &[HexCoord],
    ) -> (Option<ArchitectCommand>, BehaviorTrace) {
        let mut trace = BehaviorTrace::default();
        if trace.test("wait for cooldown", self.cooldown > 0) {
            return (None, trace);
        }
        let own: Vec<HexCoord> = self
            .observers
            .values()
            .filter(|o| o.team == team && o.state == ObserverState::Active)
            .map(|o| o.cell)
            .collect();
        // An opening's floor: lay the route to its stair before anything else
        // (`ascent::plan`).
        let opening = self.toward_opening(team, &own);
        if trace.test("lay the opening's route", opening.is_some()) {
            return (opening, trace);
        }
        // A team without a powered-floor cradle eventually loses its only
        // answer to minor Guardians. Install one on a known, reachable site
        // before spending this beat on optional route improvements.
        let station = self
            .deck
            .hand
            .iter()
            .find(|card| card.kind == CardKind::Station)
            .and_then(|card| {
                own.iter()
                    .filter(|from| {
                        !self
                            .economy
                            .stations
                            .iter()
                            .any(|site| site.level == from.level)
                    })
                    .flat_map(|&from| {
                        self.station_sites
                            .iter()
                            .copied()
                            .filter(move |site| {
                                site.level == from.level && travel_distance(from, *site) <= REACH
                            })
                            .filter_map(move |target| {
                                let command = ArchitectCommand::Play {
                                    card: card.id,
                                    target,
                                    rotation: 0,
                                };
                                (self.refusal(command).is_none()).then_some((from, target, command))
                            })
                    })
                    .filter_map(|(from, target, command)| {
                        self.route(from, target)
                            .map(|route| (route.len(), target, command))
                    })
                    .min_by_key(|(length, target, _)| (*length, *target))
                    .map(|(_, _, command)| command)
            });
        if trace.test("deploy recharge station", station.is_some()) {
            return (station, trace);
        }
        // Candidates around the team, and around where it has asked for a route.
        let anchors: Vec<HexCoord> = own.iter().chain(asked).copied().collect();
        let candidates = self.candidates(&anchors);
        if candidates.is_empty() {
            trace.test("hold card", true);
            return (None, trace);
        }
        // One search from the summit over the whole facility. Walks are symmetric, so it
        // also says how far each Observer is from the summit now. Each Observer's own
        // search need only reach the cells a candidate can touch.
        let from_summit = self.distances_from(self.world.config.exit(), usize::MAX);
        let from_own: Vec<BTreeMap<HexCoord, usize>> = own
            .iter()
            .map(|&cell| self.distances_from(cell, OWN_SEARCH_STEPS))
            .collect();
        let current: Vec<usize> = own
            .iter()
            .map(|cell| from_summit.get(cell).copied().unwrap_or(NO_WAY_UP))
            .collect();
        // Replacing a cell on a shortest way up could cut the way the team has.
        let in_use = |cell: HexCoord| {
            from_own.iter().zip(&current).any(|(reach, &now)| {
                matches!(
                    (reach.get(&cell), from_summit.get(&cell)),
                    (Some(to), Some(on)) if to + on == now
                )
            })
        };

        // Two cards of one shape, or a symmetric shape's turns, build the same cells: judge
        // each build once. Candidates come in command order, so the one kept is the one
        // the ties below would choose anyway.
        let mut built = BTreeSet::new();
        let judged: Vec<Judged> = candidates
            .into_iter()
            .filter(|(_, changes)| {
                built.insert(
                    changes
                        .iter()
                        .map(|change| {
                            (
                                change.coord,
                                change.archetype,
                                change.doors,
                                change.low_doors,
                            )
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .filter_map(|(command, changes)| {
                let ArchitectCommand::Play {
                    target, rotation, ..
                } = command
                else {
                    return None;
                };
                let (before, after) = self.mismatches_around(&changes);
                // A stair's two cells, or a tile's one.
                let stair = changes.len() == 2;
                let way_up = if changes.iter().any(|change| in_use(change.coord)) {
                    current.iter().sum()
                } else {
                    from_own
                        .iter()
                        .zip(&current)
                        .map(|(reach, &now)| {
                            now.min(if stair {
                                self.up_stair(target, lateral_face(rotation), reach, &from_summit)
                            } else {
                                self.through(target, changes[0], reach, &from_summit)
                            })
                        })
                        .sum()
                };
                Some(Judged {
                    after,
                    before,
                    way_up,
                    command,
                })
            })
            .collect();

        let key = |judged: &&Judged| command_key(judged.command);
        let repair = judged
            .iter()
            .filter(|j| j.after < j.before)
            .min_by_key(|j| (j.after, j.way_up, key(j)));
        if trace.test("repair a contradiction", repair.is_some()) {
            return (repair.map(|j| j.command), trace);
        }
        let now: usize = current.iter().sum();
        // How near a play is to an ask: to the oldest ask it answers, then how near.
        let answers = |j: &Judged| {
            let ArchitectCommand::Play { target, .. } = j.command else {
                return None;
            };
            asked
                .iter()
                .enumerate()
                .map(|(age, &at)| (age, travel_distance(at, target)))
                .filter(|&(_, distance)| distance <= REACH)
                .min()
        };
        let answer = judged
            .iter()
            .filter(|j| j.after == 0 && j.way_up <= now)
            .filter_map(|j| Some((answers(j)?, j)))
            .min_by_key(|(near, j)| (*near, j.way_up, key(j)))
            .map(|(_, j)| j);
        if trace.test("answer a request", answer.is_some()) {
            return (answer.map(|j| j.command), trace);
        }
        let build = judged
            .iter()
            .filter(|j| j.after == 0 && j.way_up < now)
            .min_by_key(|j| (j.way_up, key(j)));
        if trace.test("shorten the way up", build.is_some()) {
            return (build.map(|j| j.command), trace);
        }
        trace.test("hold card", true);
        (None, trace)
    }

    /// Every legal tile or stair play within reach of the team, with the cells it would
    /// build.
    pub(super) fn candidates(
        &self,
        own: &[HexCoord],
    ) -> Vec<(ArchitectCommand, Vec<HexPlacement>)> {
        let near: BTreeSet<HexCoord> = self
            .known
            .iter()
            .copied()
            .filter(|&cell| own.iter().any(|&at| travel_distance(at, cell) <= REACH))
            .collect();
        let mut out = Vec::new();
        for card in &self.deck.hand {
            if !matches!(
                card.kind,
                CardKind::Tile(_)
                    | CardKind::Stair
                    | CardKind::Cistern
                    | CardKind::Chargeworks
                    | CardKind::ArchiveWell
                    | CardKind::LastPromenade
                    | CardKind::JadeNave
                    | CardKind::SwitchingConcourse
                    | CardKind::RainCourt
            ) {
                continue;
            }
            let max_rotations = match card.kind {
                CardKind::Stair => 120,
                _ => 6,
            };
            for &target in &near {
                // A tile on unbuilt ground has to join a doorway that opens onto it; ground
                // nothing opens onto takes none of the card's six turns.
                if matches!(card.kind, CardKind::Tile(_)) && !self.joinable(target) {
                    continue;
                }
                // An opening's floor is open ground laid by the opening's own play
                // (`opening`): building out over it does nothing for a way up, and there is
                // so much of it that judging it all costs a frame.
                if self.opening_ground(target) {
                    continue;
                }
                for rotation in 0..max_rotations {
                    // A stair is entered off a walkway behind its foot: a heading with
                    // nothing to enter from cannot be legal at any of its twenty shapes, and
                    // asking the rules builds the whole climb before they say so.
                    if card.kind == CardKind::Stair && !self.stair_has_entrance(target, rotation) {
                        continue;
                    }
                    let command = ArchitectCommand::Play {
                        card: card.id,
                        target,
                        rotation,
                    };
                    if self.refusal(command).is_some() {
                        continue;
                    }
                    let changes = match card.kind {
                        CardKind::Tile(shape) => {
                            vec![self.played_placement(shape, target, rotation)]
                        }
                        CardKind::Cistern
                        | CardKind::Chargeworks
                        | CardKind::ArchiveWell
                        | CardKind::LastPromenade
                        | CardKind::JadeNave
                        | CardKind::SwitchingConcourse
                        | CardKind::RainCourt => {
                            self.played_wonder(card.kind, target, rotation).to_vec()
                        }
                        _ => self.played_stair(target, rotation).to_vec(),
                    };
                    out.push((command, changes));
                }
            }
        }
        out.sort_by_key(|(command, _)| command_key(*command));
        out
    }

    /// Whether `cell` is unbuilt ground on an opening's floor (`ascent::plan`).
    fn opening_ground(&self, cell: HexCoord) -> bool {
        self.opening_stair
            .is_some_and(|stair| stair.level == cell.level)
            && self
                .world
                .placements
                .get(&cell)
                .is_some_and(|placement| !placement.space.built())
    }

    /// Whether a tile could join `cell`: it is built, or a built neighbour's doorway opens
    /// onto it. The rules' own attachment test (`refusal_in_context`) asks the same of each
    /// turn of each card; this asks it once of the cell.
    fn joinable(&self, cell: HexCoord) -> bool {
        let grid = self.world.config.grid();
        self.world
            .placements
            .get(&cell)
            .is_some_and(|here| here.space.built())
            || HexFace::LATERAL.into_iter().any(|face| {
                grid.neighbor(cell, face)
                    .and_then(|next| self.world.placements.get(&next))
                    .is_some_and(|next| next.space.built() && next.is_open(face.opposite()))
            })
    }

    /// Whether a stair at `foot`, turned `rotation`, has a walkway to enter it from: the
    /// rules' last test of a stair (`refusal_in_context`), cheap enough to ask first.
    fn stair_has_entrance(&self, foot: HexCoord, rotation: u8) -> bool {
        let (heading, ..) = observed_facility::hex_wfc::stair_shape(rotation);
        let entrance = heading.opposite();
        self.world
            .config
            .grid()
            .neighbor(foot, entrance)
            .and_then(|next| self.world.placements.get(&next))
            .is_some_and(|next| next.space.built() && next.is_open(entrance.opposite()))
    }

    /// Mismatched doorways between `cell` and its neighbours: as it stands, and if it
    /// held `placement`. A doorway is mismatched where two built cells' ports disagree, or
    /// where an open port faces a retracted cell.
    pub(super) fn mismatches_around(&self, changes: &[HexPlacement]) -> (usize, usize) {
        changes
            .iter()
            .map(|placement| self.mismatches_of(placement.coord, *placement, changes))
            .fold((0, 0), |(b, a), (before, after)| (b + before, a + after))
    }

    /// [`Self::mismatches_around`] for one cell of a play that builds `changes` together:
    /// a neighbour in the same play is judged as it will be, not as it is.
    fn mismatches_of(
        &self,
        cell: HexCoord,
        placement: HexPlacement,
        changes: &[HexPlacement],
    ) -> (usize, usize) {
        let grid = self.world.config.grid();
        let current = self.world.placements[&cell];
        let bad = |here: &HexPlacement, retracted: bool, face: HexFace, planned: bool| {
            let Some(next) = grid.neighbor(cell, face) else {
                return false;
            };
            let other = planned
                .then(|| changes.iter().find(|change| change.coord == next))
                .flatten()
                .or_else(|| self.world.placements.get(&next));
            let Some(other) = other else {
                return false;
            };
            let mine = here.ports().port(face);
            let theirs = other.ports().port(face.opposite());
            (here.space.built() && other.space.built() && !ports_compatible(mine, theirs))
                || (here.space.built()
                    && self.retracted.contains(&next)
                    && mine != PortClass::Sealed)
                || (retracted && other.space.built() && theirs != PortClass::Sealed)
        };
        let before = HexFace::ALL
            .into_iter()
            .filter(|&face| bad(&current, self.retracted.contains(&cell), face, false))
            .count();
        let after = HexFace::ALL
            .into_iter()
            .filter(|&face| bad(&placement, false, face, true))
            .count();
        (before, after)
    }

    /// The shortest walk from an Observer to the summit up a stair built from `foot`
    /// toward `heading`: to the cell in front of its foot, three steps up and out, and on
    /// from the cell its head leaves into, if that leads anywhere.
    fn up_stair(
        &self,
        foot: HexCoord,
        heading: HexFace,
        from_observer: &BTreeMap<HexCoord, usize>,
        from_summit: &BTreeMap<HexCoord, usize>,
    ) -> usize {
        let grid = self.world.config.grid();
        let head = HexCoord {
            level: foot.level + 1,
            ..foot
        };
        let entry = grid.neighbor(foot, heading.opposite());
        let exit = grid.neighbor(head, heading).filter(|&next| {
            self.world
                .placements
                .get(&next)
                .is_some_and(|p| p.space.built() && p.is_open(heading.opposite()))
        });
        match (
            entry.and_then(|cell| from_observer.get(&cell)),
            exit.and_then(|cell| from_summit.get(&cell)),
        ) {
            (Some(to), Some(on)) => to + 3 + on,
            _ => NO_WAY_UP,
        }
    }

    /// The shortest walk from an Observer to the summit through `cell` holding
    /// `placement`, in steps, given the Observer's and the summit's distances to every
    /// cell as the facility stands.
    pub(super) fn through(
        &self,
        cell: HexCoord,
        placement: HexPlacement,
        from_observer: &BTreeMap<HexCoord, usize>,
        from_summit: &BTreeMap<HexCoord, usize>,
    ) -> usize {
        let grid = self.world.config.grid();
        let linked: Vec<HexCoord> = HexFace::LATERAL
            .into_iter()
            .filter(|&face| placement.is_open(face))
            .filter_map(|face| {
                let next = grid.neighbor(cell, face)?;
                let other = self.world.placements.get(&next)?;
                (other.space.built() && other.is_open(face.opposite())).then_some(next)
            })
            .collect();
        let mut best = NO_WAY_UP;
        for &entry in &linked {
            for &exit in &linked {
                if entry == exit {
                    continue;
                }
                if let (Some(&to), Some(&onward)) =
                    (from_observer.get(&entry), from_summit.get(&exit))
                {
                    best = best.min(to + 2 + onward);
                }
            }
        }
        best
    }

    /// Steps from `origin` to every cell a walk of at most `limit` steps reaches, through
    /// the rules' own exits.
    pub(super) fn distances_from(
        &self,
        origin: HexCoord,
        limit: usize,
    ) -> BTreeMap<HexCoord, usize> {
        self.distances_from_many([origin], limit)
    }

    /// Distance to the nearest origin. Equivalent to taking the pointwise
    /// minimum of individual bounded searches, including duplicate origins.
    pub(super) fn distances_from_many(
        &self,
        origins: impl IntoIterator<Item = HexCoord>,
        limit: usize,
    ) -> BTreeMap<HexCoord, usize> {
        let mut distance: BTreeMap<_, _> = origins.into_iter().map(|origin| (origin, 0)).collect();
        let mut queue: VecDeque<_> = distance.keys().copied().collect();
        while let Some(cell) = queue.pop_front() {
            let steps = distance[&cell];
            if steps >= limit {
                continue;
            }
            for next in self.exits(cell) {
                if let std::collections::btree_map::Entry::Vacant(entry) = distance.entry(next) {
                    entry.insert(steps + 1);
                    queue.push_back(next);
                }
            }
        }
        distance
    }
}

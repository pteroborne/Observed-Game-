//! An opening's wonders and lairs, as rules (docs/plans/opening_lab_into_the_game.md,
//! steps 5 and 6; `ascent::plan` lays them out).
//!
//! A wonder empowers the Architect of the first team whose Observer walks into it: a
//! generator cuts that team's cooldown to three fifths, a station deals its hand a sixth
//! card, an archive makes its discards free. A team claims each kind once. The Opening Lab
//! tuned these, and found they are what makes a route a choice rather than a line.
//!
//! A lair is a sealed room with a minor Guardian in it. It stays sealed until a tile is
//! built into one of its doorways, by anyone, and then lets its Guardian out into whatever
//! the tile joined.

use std::collections::BTreeSet;

use observed_hex::{HexCoord, HexFace};

use super::{
    ARCHITECT_COOLDOWN_TICKS, ArchitectCommand, ArchitectLab, CommandRefusal, Guardian, GuardianId,
    GuardianKind, LabEventKind, ObserverState, TeamId,
};
use crate::ascent::plan::WonderKind;

/// A claimed generator's cooldown, as a share of the ordinary one: the lab's 40 % cut.
pub const GENERATOR_COOLDOWN: (u32, u32) = (3, 5);

/// A wonder an opening placed, and the team that has claimed it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wonder {
    pub kind: WonderKind,
    pub cells: BTreeSet<HexCoord>,
    /// Whose half of the floor it stands in.
    pub home: TeamId,
    /// The first team whose Observer walked in: only it is rewarded.
    pub claimed_by: Option<TeamId>,
}

/// A lair an opening placed, and the Guardian it let out, once it has.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lair {
    pub cells: BTreeSet<HexCoord>,
    pub home: TeamId,
    pub released: Option<GuardianId>,
}

impl ArchitectLab {
    /// Whether `team` has claimed a wonder of `kind`.
    #[must_use]
    pub fn has_reward(&self, team: TeamId, kind: WonderKind) -> bool {
        self.team_rewards
            .get(&team)
            .is_some_and(|rewards| rewards.contains(&kind))
    }

    /// A loyal team's command, in its context (its hand and cooldown swapped in): submitted
    /// as any is, then the team's rewards applied to the cooldown it started. A discard is
    /// free with an archive; anything else recharges faster with a generator.
    pub(crate) fn submit_loyal(
        &mut self,
        command: ArchitectCommand,
        team: TeamId,
    ) -> Result<(), CommandRefusal> {
        // Judged after the ordinary rules, so a play refused for its cooldown says so.
        if self.refusal(command).is_none()
            && let Some(refusal) = self.mismatch_refusal(command, &self.deck)
        {
            return Err(refusal);
        }
        self.submit_for_faction(command, Some(team))?;
        // A tile owes the Rogue its open doorways (`rogue_debt`), and a rebuilt Rogue tile
        // is the team's now.
        if let ArchitectCommand::Play { target, .. } = command
            && let Some(placement) = self.world.placements.get(&target).copied()
            && placement.space.built()
            && matches!(
                placement.archetype,
                observed_facility::hex_wfc::HexArchetype::Straight
                    | observed_facility::hex_wfc::HexArchetype::Corner
                    | observed_facility::hex_wfc::HexArchetype::Junction
            )
        {
            self.rogue_tiles.remove(&target);
            self.owe_rogue(team, placement);
        }
        if self.cooldown == ARCHITECT_COOLDOWN_TICKS {
            if matches!(command, ArchitectCommand::Discard { .. })
                && self.has_reward(team, WonderKind::Archive)
            {
                self.cooldown = 0;
            } else if self.has_reward(team, WonderKind::Generator) {
                let (share, of) = GENERATOR_COOLDOWN;
                self.cooldown = ARCHITECT_COOLDOWN_TICKS * share / of;
            }
        }
        Ok(())
    }

    /// [`CommandRefusal::Mismatched`] for a team's tile, played from `deck`, whose
    /// doorways would disagree with a built neighbour's or open onto a retracted hole. A
    /// repair that leaves fewer mismatches than the cell has now is allowed: it is how a
    /// collapse the Rogue started is closed, a doorway at a time.
    #[must_use]
    pub(crate) fn mismatch_refusal(
        &self,
        command: ArchitectCommand,
        deck: &super::Deck,
    ) -> Option<CommandRefusal> {
        let ArchitectCommand::Play {
            card,
            target,
            rotation,
        } = command
        else {
            return None;
        };
        let super::CardKind::Tile(shape) = deck.hand.iter().find(|held| held.id == card)?.kind
        else {
            return None;
        };
        self.world.placements.get(&target)?;
        let placement = self.played_placement(shape, target, rotation);
        let (before, after) = self.mismatches_around(&[placement]);
        (after > 0 && after >= before).then_some(CommandRefusal::Mismatched)
    }

    /// Claim every wonder an Active Observer stands in, for its team: the first team in
    /// claims it, and a team claims each kind once. The claims made.
    pub(crate) fn claim_wonders(&mut self) -> Vec<(TeamId, WonderKind)> {
        let standing: Vec<(TeamId, HexCoord)> = self
            .observers
            .values()
            .filter(|observer| observer.state == ObserverState::Active)
            .map(|observer| (observer.team, observer.cell))
            .collect();
        let mut claims = Vec::new();
        for (team, cell) in standing {
            let Some(index) = self.wonders.iter().position(|wonder| {
                wonder.cells.contains(&cell) && wonder.claimed_by.is_none_or(|owner| owner == team)
            }) else {
                continue;
            };
            let kind = self.wonders[index].kind;
            if self.has_reward(team, kind) {
                continue;
            }
            self.wonders[index].claimed_by = Some(team);
            self.team_rewards.entry(team).or_default().insert(kind);
            self.record_event(LabEventKind::Played, Some(cell), "A wonder claimed.");
            claims.push((team, kind));
        }
        claims
    }

    /// Let out the Guardian of every lair a tile has been built into: a doorway of the
    /// lair, open, met by an open doorway of a built cell outside it.
    pub(crate) fn open_lairs(&mut self) {
        let grid = self.world.config.grid();
        let opened: Vec<usize> = self
            .lairs
            .iter()
            .enumerate()
            .filter(|(_, lair)| lair.released.is_none())
            .filter(|(_, lair)| {
                lair.cells.iter().any(|&cell| {
                    let Some(here) = self.world.placements.get(&cell) else {
                        return false;
                    };
                    HexFace::LATERAL.into_iter().any(|face| {
                        here.is_open(face)
                            && grid.neighbor(cell, face).is_some_and(|next| {
                                !lair.cells.contains(&next)
                                    && self.world.placements.get(&next).is_some_and(|other| {
                                        other.space.built() && other.is_open(face.opposite())
                                    })
                            })
                    })
                })
            })
            .map(|(index, _)| index)
            .collect();
        for index in opened {
            let Some(&cell) = self.lairs[index].cells.iter().next() else {
                continue;
            };
            let id = GuardianId(self.economy.alloc_minor_id());
            self.release(Guardian {
                id,
                cell,
                last_detection: None,
                kind: GuardianKind::Minor,
            });
            self.lairs[index].released = Some(id);
            self.record_event(LabEventKind::Warning, Some(cell), "A lair is open.");
        }
    }

    /// Whether a tile with `doors` at `target` would wall off a doorway of a stair, or of
    /// an opening's hub: nobody caps the way up.
    pub(crate) fn walls_off_stair(&self, target: HexCoord, doors: u8) -> bool {
        let grid = self.world.config.grid();
        let hub = self.opening_hexagon.map(|(centre, _)| centre);
        HexFace::LATERAL.into_iter().any(|face| {
            doors & (1 << face.index()) == 0
                && grid.neighbor(target, face).is_some_and(|next| {
                    self.world.placements.get(&next).is_some_and(|other| {
                        other.is_open(face.opposite())
                            && (Some(next) == hub
                                || matches!(
                                    other.archetype,
                                    observed_facility::hex_wfc::HexArchetype::Climb {
                                        part: observed_facility::hex_wfc::ClimbPart::Foot,
                                        ..
                                    }
                                ))
                    })
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab() -> ArchitectLab {
        ArchitectLab::new(7).expect("the pinned compact facility solves")
    }

    /// The first two Active Observers: the claimant, and a rival to put on another team.
    fn two_observers(sim: &ArchitectLab) -> (super::super::ObserverId, super::super::ObserverId) {
        let mut active = sim
            .observers
            .values()
            .filter(|observer| observer.state == ObserverState::Active)
            .map(|observer| observer.id);
        (
            active.next().expect("an Observer"),
            active.next().expect("a second"),
        )
    }

    #[test]
    fn the_first_team_in_claims_a_wonder_and_each_kind_once() {
        let mut sim = lab();
        let (first, second) = two_observers(&sim);
        let cell = sim.observers[&first].cell;
        let team = sim.observers[&first].team;
        let rival = TeamId(team.0 + 1);
        sim.observers.get_mut(&second).expect("observer").team = rival;
        sim.observers.get_mut(&second).expect("observer").cell = cell;
        sim.wonders = vec![Wonder {
            kind: WonderKind::Station,
            cells: BTreeSet::from([cell]),
            home: team,
            claimed_by: None,
        }];
        let claims = sim.claim_wonders();
        // Both stand in it; the first listed claims it, the other is shut out.
        assert_eq!(claims.len(), 1, "{claims:?}");
        let (claimant, kind) = claims[0];
        assert_eq!(kind, WonderKind::Station);
        assert_eq!(sim.wonders[0].claimed_by, Some(claimant));
        assert!(sim.has_reward(claimant, WonderKind::Station));
        let other = if claimant == team { rival } else { team };
        assert!(!sim.has_reward(other, WonderKind::Station));
        // Standing there again claims nothing more.
        assert!(sim.claim_wonders().is_empty());
    }

    /// A generator recharges a team faster; an archive makes its discards free; neither
    /// touches another team.
    #[test]
    fn rewards_shorten_the_cooldown_a_command_starts() {
        let cooldown_after = |reward: Option<WonderKind>| {
            let mut sim = lab();
            let team = TeamId(0);
            if let Some(kind) = reward {
                sim.team_rewards.entry(team).or_default().insert(kind);
            }
            sim.cooldown = 0;
            let card = sim.deck.hand[0].id;
            sim.submit_loyal(ArchitectCommand::Discard { card }, team)
                .expect("a discard is legal when ready");
            sim.cooldown
        };
        assert_eq!(cooldown_after(None), ARCHITECT_COOLDOWN_TICKS);
        assert_eq!(
            cooldown_after(Some(WonderKind::Generator)),
            ARCHITECT_COOLDOWN_TICKS * 3 / 5
        );
        assert_eq!(cooldown_after(Some(WonderKind::Archive)), 0);
        assert_eq!(
            cooldown_after(Some(WonderKind::Station)),
            ARCHITECT_COOLDOWN_TICKS
        );
    }

    /// A lair stays sealed while nothing built meets its doorways, and lets a minor out
    /// once something does.
    #[test]
    fn a_lair_opens_when_a_tile_meets_its_doorway() {
        let mut sim = lab();
        let grid = sim.world.config.grid();
        // A built cell with a doorway into another built cell.
        let (cell, face) = sim
            .world
            .placements
            .iter()
            .filter(|(_, p)| p.space.built())
            .find_map(|(&cell, p)| {
                HexFace::LATERAL.into_iter().find_map(|face| {
                    let next = grid.neighbor(cell, face)?;
                    let other = sim.world.placements.get(&next)?;
                    (p.is_open(face) && other.space.built() && other.is_open(face.opposite()))
                        .then_some((cell, face))
                })
            })
            .expect("a joined doorway");
        let next = grid.neighbor(cell, face).expect("neighbour");
        let joined = sim.world.placements[&next];
        // Unbuild the neighbour: sealed.
        let mut void = joined;
        void.space = observed_facility::hex_wfc::HexSpace::Void;
        void.archetype = observed_facility::hex_wfc::HexArchetype::Void;
        void.doors = 0;
        sim.world.placements.insert(next, void);
        let others_built = HexFace::LATERAL.into_iter().any(|f| {
            f != face
                && sim.world.placements[&cell].is_open(f)
                && grid.neighbor(cell, f).is_some_and(|n| {
                    sim.world
                        .placements
                        .get(&n)
                        .is_some_and(|o| o.space.built() && o.is_open(f.opposite()))
                })
        });
        sim.lairs = vec![Lair {
            cells: BTreeSet::from([cell]),
            home: TeamId(0),
            released: None,
        }];
        let before = sim.guardians.len();
        sim.open_lairs();
        if !others_built {
            assert!(sim.lairs[0].released.is_none(), "opened while sealed");
            assert_eq!(sim.guardians.len(), before);
        }
        // Build the neighbour back: the lair opens, and a minor is out.
        sim.world.placements.insert(next, joined);
        sim.lairs[0].released = None;
        sim.open_lairs();
        let id = sim.lairs[0].released.expect("opened");
        assert_eq!(sim.guardians[&id].kind, GuardianKind::Minor);
        assert_eq!(sim.guardians[&id].cell, cell);
    }

    /// A claimed station deals the team's hand a card more, at once and on every refill.
    #[test]
    fn a_station_grows_the_hand() {
        let mut deck = lab().deck;
        assert_eq!(deck.hand.len(), super::super::HAND_SIZE);
        deck.grow_hand();
        assert_eq!(deck.hand.len(), super::super::HAND_SIZE + 1);
    }
}

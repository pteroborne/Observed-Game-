//! Where an Architect Ascent match's time goes.
//!
//! The quality bar's target is a 20-30 minute successful match, and it asks for waiting,
//! travel, recharge, capture/rescue and recovery to be measured separately
//! (`docs/quality/aaa_bar.md`, "Complete match experience"). [`PacingLedger`] reads a
//! match after every tick and sorts each Observer's tick and each Architect's tick into
//! one of those buckets. It only reads, so a host can keep one beside any match - the
//! bot instrument, or a human playing the game - without changing what the match does.
//!
//! The buckets are deliberately physical rather than inferred: "still" is a body that did
//! not move, whatever the reason; "below best" is a body walking a floor beneath the
//! highest it has reached, which covers both being sent back and being lost. A person
//! reading the numbers supplies the why.

use std::collections::BTreeMap;

use glam::Vec3;
use observed_core::{PlayerId, TeamId};

use super::facility::AscentRules;
use super::sim::{MatchOutcome, ObserverState};
use crate::hex_wfc::{HexBodyPlace, HexWfcMatch};

/// Below this plan-view speed, m/s, a body in the facility counts as standing still. A
/// slow walk is 3-4 m/s; turning on the spot or nudging against a wall stays under this.
pub const STILL_SPEED: f32 = 0.5;

/// The fixed simulation rate, as the first-person match steps it.
pub const TICKS_PER_SECOND: f32 = 60.0;

/// One Observer body's match, tick by tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyPacing {
    /// The team it climbs for, as the first-person match numbers it.
    pub team: u8,
    /// The first tick each new highest floor was reached, starting with the spawn floor.
    pub floor_arrivals: Vec<(u8, u64)>,
    /// In the facility and moving.
    pub travel_ticks: u64,
    /// In the facility and standing still.
    pub still_ticks: u64,
    /// The longest unbroken run of `still_ticks`.
    pub longest_still_ticks: u64,
    /// In the facility on a floor below the highest it has reached.
    pub below_best_ticks: u64,
    /// In its team's prison maze.
    pub prison_ticks: u64,
    /// Corrupted: fallen into true void, now playing for the Rogue.
    pub corrupted_ticks: u64,
    /// Escaped, or its team has reached the summit.
    pub finished_ticks: u64,
    pub catches: u32,
    /// Releases from prison, by rescue or otherwise.
    pub releases: u32,
    /// Ticks from each release until the body was back on the highest floor it had
    /// reached before it was caught. A release still recovering when the match ends is
    /// not counted.
    pub recoveries: Vec<u64>,
    still_run: u64,
    last_position: Option<Vec3>,
    last_state: Option<ObserverState>,
    /// The release tick and the floor to get back to, while recovering.
    recovering: Option<(u64, u8)>,
}

impl BodyPacing {
    /// The highest floor reached so far.
    #[must_use]
    pub fn best_floor(&self) -> Option<u8> {
        self.floor_arrivals.last().map(|&(level, _)| level)
    }
}

/// One team's Architect seat, tick by tick.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ArchitectPacing {
    /// The seat could play: its cooldown had run out.
    pub ready_ticks: u64,
    /// The seat was recharging after a play.
    pub cooldown_ticks: u64,
    /// The longest unbroken run of `ready_ticks`: the longest the seat sat able to play
    /// without playing.
    pub longest_ready_ticks: u64,
    /// Plays, counted as the cooldown restarting.
    pub plays: u32,
    ready_run: u64,
    last_cooldown: u32,
}

/// Every Observer's and every Architect's time in one Ascent match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PacingLedger {
    /// The last tick observed.
    pub tick: u64,
    pub bodies: BTreeMap<PlayerId, BodyPacing>,
    pub architects: BTreeMap<TeamId, ArchitectPacing>,
    /// The tick the rules decided the match, and how.
    pub decided: Option<(u64, MatchOutcome)>,
}

impl PacingLedger {
    /// Read `physical` and `rules` once, after a tick. Observing the same tick twice
    /// changes nothing, so a host may call this from a frame that did not advance.
    pub fn observe(&mut self, physical: &HexWfcMatch, rules: &AscentRules) {
        if physical.tick <= self.tick && !self.bodies.is_empty() {
            return;
        }
        let elapsed = physical.tick.saturating_sub(self.tick).max(1);
        self.tick = physical.tick;
        let lab = rules.rules();
        let summit = lab.summit_team;
        for (&player, state) in &physical.players {
            let Some(observer) = rules
                .observer_for(player)
                .and_then(|id| lab.observers.get(&id))
            else {
                continue;
            };
            let body = self.bodies.entry(player).or_insert_with(|| BodyPacing {
                team: state.team.0,
                ..BodyPacing::default()
            });
            let finished = state.escaped || summit.is_some_and(|team| team.0 == state.team.0);
            let in_facility = state.place == HexBodyPlace::Facility && !finished;

            match (body.last_state, observer.state) {
                (Some(ObserverState::Active), ObserverState::Jailed) => {
                    body.catches += 1;
                    body.recovering = None;
                }
                (Some(ObserverState::Jailed), ObserverState::Active) => {
                    body.releases += 1;
                    body.recovering = body.best_floor().map(|floor| (physical.tick, floor));
                }
                _ => {}
            }
            body.last_state = Some(observer.state);

            if finished {
                body.finished_ticks += elapsed;
            } else if observer.state == ObserverState::Corrupted
                || state.place == HexBodyPlace::Void
            {
                body.corrupted_ticks += elapsed;
            } else if state.place == HexBodyPlace::Prison {
                body.prison_ticks += elapsed;
            }

            if !in_facility || observer.state != ObserverState::Active {
                body.still_run = 0;
                body.last_position = None;
                continue;
            }
            let level = state.cell.level;
            if body.best_floor().is_none_or(|best| level > best) {
                body.floor_arrivals.push((level, physical.tick));
            }
            if let Some((released, floor)) = body.recovering
                && level >= floor
            {
                body.recoveries.push(physical.tick - released);
                body.recovering = None;
            }
            if body.best_floor().is_some_and(|best| level < best) {
                body.below_best_ticks += elapsed;
            }
            let moved = body
                .last_position
                .map_or(0.0, |last| (state.position - last).with_y(0.0).length());
            body.last_position = Some(state.position);
            let speed = moved * TICKS_PER_SECOND / elapsed as f32;
            if speed < STILL_SPEED {
                body.still_ticks += elapsed;
                body.still_run += elapsed;
                body.longest_still_ticks = body.longest_still_ticks.max(body.still_run);
            } else {
                body.travel_ticks += elapsed;
                body.still_run = 0;
            }
        }

        for (&team, hand) in &rules.session().hands {
            let seat = self.architects.entry(TeamId(team.0)).or_default();
            if hand.cooldown > seat.last_cooldown {
                seat.plays += 1;
            }
            seat.last_cooldown = hand.cooldown;
            if hand.cooldown == 0 {
                seat.ready_ticks += elapsed;
                seat.ready_run += elapsed;
                seat.longest_ready_ticks = seat.longest_ready_ticks.max(seat.ready_run);
            } else {
                seat.cooldown_ticks += elapsed;
                seat.ready_run = 0;
            }
        }

        if self.decided.is_none() && lab.outcome != MatchOutcome::Running {
            self.decided = Some((physical.tick, lab.outcome));
        }
    }
}

/// Ticks to minutes, for reports.
#[must_use]
pub fn minutes(ticks: u64) -> f64 {
    ticks as f64 / f64::from(TICKS_PER_SECOND) / 60.0
}

#[cfg(test)]
mod tests;

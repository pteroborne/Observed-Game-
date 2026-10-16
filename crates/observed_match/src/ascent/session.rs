//! Stable seats and team-scoped commands over the single Ascent simulation.
//!
//! A transport authenticates a PlayerId; it never accepts a client-supplied role,
//! team, ObserverId, or authoritative position. Both local and remote adapters
//! feed the same versioned frames into this boundary.

use std::collections::BTreeMap;

use observed_core::PlayerId;
use observed_hex::HexCoord;

use super::sim::{
    ArchitectCommand, ArchitectLab, CommandRefusal, Deck, District, MatchOutcome, ObserverCommand,
    ObserverId, ObserverRefusal, ObserverState, TeamId,
};

mod requests;
mod snapshot;
pub use requests::STALL_BEATS;
pub use snapshot::{CellRead, GuardianRead, ObserverRead, SeatSnapshot};

/// The cells a team's play may be judged against.
#[derive(Clone, Copy)]
enum Scope {
    /// Every placed cell: a loyal Architect holds the building's blueprints (2026-10-10),
    /// as `architect_refusal` previews, so every play a seat submits is judged so.
    Blueprint,
    /// What the team has discovered: where a bot Architect looks for its plays. Every
    /// one it finds is legal under the blueprints too; searching the whole building cost
    /// each decision 9-15 ms instead of ~3.
    Discovered,
}

/// Version 2: bot Architects decide half a beat off the rules beat (`run_bot_architects`).
/// Version 3: ordinary tiles and stairs take the floor's district, and a seat may
/// discard a card (`ArchitectCommand::Discard`).
/// Version 4: a loyal Architect's plays are judged against the whole building
/// (the blueprints, `Scope::Blueprint`).
/// Version 5: a match may open with floor one laid by the Architects while the bodies
/// stand (`ascent::plan`), and a bot Architect lays that route.
/// Version 6: while a team's opening route is unfinished, every card it draws is a tile.
/// Version 7: floor one opens as the Opening Lab's hexagon (`plan::hexagon`): nothing is
/// built outside it, each team has a lobby in its corner, and the bot keeps the cells
/// beside its plays fillable and builds sideways round what is in its way.
/// Version 8: an opening's wonders reward the team that claims them, its lairs release
/// minors, nobody walls off the stair, and the bot Rogue lays tiles by debt there.
/// Version 9: the Rogue's debt tiles meet every built neighbour doorway for doorway, and
/// the bot Architect detours to wonders during the opening alone, finishes before any
/// detour, digs for the last tile, and routes only through doorsteps a tile can finish.
/// Version 10: a team's tile that would leave a mismatched doorway is refused, other
/// than a repair that leaves fewer (`CommandRefusal::Mismatched`).
/// Version 11: a T junction card (`TileShape::Tee`) is dealt in every district.
/// Version 12: floor one's hexagon has a ring road and no planning phase, the Rogue is
/// owed nothing in a match's first minute, and the bot Architect builds nearest its own
/// bodies among plays as good.
/// Version 13: a wide turn card (`TileShape::WideBend`) is dealt in every district.
/// Version 14: a fan card (`TileShape::Fan`, three doorways side by side) is dealt in
/// every district, and a team's hand is kept to tiles while all of it is on floor one.
/// Version 15: every floor is a hexagon (`plan::facility`), its summit in the middle of
/// the top floor, and floor one's hands take tiles from the discards when none is left to
/// draw.
pub const ASCENT_INPUT_VERSION: u16 = 15;
pub const REQUEST_LIFETIME_TICKS: u64 = 900;
/// How many ticks apart bot Architects of consecutive teams decide within a beat.
const BOT_STAGGER_TICKS: u64 = 13;
/// Where in the beat team 0's bot Architect decides: half a beat from the rules' own beat,
/// which runs the Rogue, every Observer bot, the economy and the Guardians. A decision
/// that plays commits a rewrite on the same tick, so on the beat the two stacked into
/// the match's slowest frame (`docs/evidence/rewrite_hitch_2026_10_09`).
const BOT_BEAT_OFFSET_TICKS: u64 = 30;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Architect(TeamId),
    Observer(ObserverId),
    Rogue,
    Spectator(TeamId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Seat {
    pub role: Role,
    pub bot: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestKind {
    Route,
    Power,
    Recharge,
    Rescue,
    HoldObservation,
    ReleaseObservation,
}

impl RequestKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Route => "Build a route",
            Self::Power => "Restore power",
            Self::Recharge => "Need recharge",
            Self::Rescue => "Need rescue",
            Self::HoldObservation => "Hold this in view",
            Self::ReleaseObservation => "Look away for construction",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TeamRequest {
    pub author: PlayerId,
    pub team: TeamId,
    pub kind: RequestKind,
    pub target: HexCoord,
    pub created_at: u64,
    pub acknowledged_by: Option<PlayerId>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SeatCommand {
    #[default]
    None,
    Architect(ArchitectCommand),
    Observer(ObserverCommand),
    Request {
        kind: RequestKind,
        target: HexCoord,
    },
    Acknowledge {
        author: PlayerId,
        created_at: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputFrame {
    pub version: u16,
    pub tick: u64,
    pub commands: BTreeMap<PlayerId, SeatCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Version,
    Tick,
    Roster,
    UnknownSeat,
    WrongRole,
    UnknownTarget,
    RequestExpired,
    MatchFinished,
    Architect(CommandRefusal),
    Observer(ObserverRefusal),
    /// Floor one could not be laid out for an opening (`ascent::plan`).
    Opening(crate::ascent::plan::OpeningError),
}

#[derive(Clone, Debug)]
pub struct LoyalHand {
    pub deck: Deck,
    pub cooldown: u32,
}

#[derive(Clone, Debug)]
pub struct AscentSession {
    pub sim: ArchitectLab,
    seats: BTreeMap<PlayerId, Seat>,
    pub hands: BTreeMap<TeamId, LoyalHand>,
    /// The hand and cooldown of each player who joined the Rogue by corruption. The rules'
    /// own (`sim.deck`, `sim.cooldown`) stay the Rogue's seated operators', the bot's among
    /// them, so a player at the Rogue board neither waits on the bot's clock nor loses a
    /// card from under the cursor to its play.
    pub rogue_hands: BTreeMap<PlayerId, LoyalHand>,
    /// The match's seed, which a joining Rogue's deck is dealt from.
    seed: u64,
    pub requests: BTreeMap<PlayerId, TeamRequest>,
    /// Where each Observer has stood since when, for a bot's sense of being stuck.
    stalls: BTreeMap<ObserverId, (HexCoord, u64)>,
    /// Observer seats whose bodies a bot drives outside the rules, which the rules voice
    /// the requests of as they do a bot seat's (`voice`).
    voiced: std::collections::BTreeSet<PlayerId>,
}

impl AscentSession {
    /// Bind each Observer exactly once and each loyal Architect at most once.
    /// Every participating team has one Architect; bots occupy ordinary seats.
    pub fn new(
        mut sim: ArchitectLab,
        seed: u64,
        seats: BTreeMap<PlayerId, Seat>,
    ) -> Result<Self, Refusal> {
        if seats.is_empty() || seats.len() > 16 {
            return Err(Refusal::Roster);
        }
        let mut observers = std::collections::BTreeSet::new();
        let mut architects = std::collections::BTreeSet::new();
        for seat in seats.values() {
            match seat.role {
                Role::Observer(id) if !sim.observers.contains_key(&id) || !observers.insert(id) => {
                    return Err(Refusal::Roster);
                }
                Role::Architect(team) if !architects.insert(team) => return Err(Refusal::Roster),
                _ => {}
            }
        }
        if observers.len() != sim.observers.len()
            || seats.values().any(
                |seat| matches!(seat.role, Role::Spectator(team) if !architects.contains(&team)),
            )
            || sim
                .observers
                .values()
                .any(|o| !architects.contains(&o.team))
            || architects
                .iter()
                .any(|team| !sim.observers.values().any(|o| o.team == *team))
        {
            return Err(Refusal::Roster);
        }
        sim.bot_architect = false;
        sim.planning = false;
        sim.setup_placements_left = 0;
        sim.refresh_observation();
        let hands = architects
            .into_iter()
            .map(|team| {
                (
                    team,
                    LoyalHand {
                        deck: sim
                            .new_deck(seed ^ (u64::from(team.0) + 1).wrapping_mul(0x9E37_79B9)),
                        cooldown: 0,
                    },
                )
            })
            .collect();
        Ok(Self {
            sim,
            seats,
            hands,
            rogue_hands: BTreeMap::new(),
            seed,
            requests: BTreeMap::new(),
            stalls: BTreeMap::new(),
            voiced: std::collections::BTreeSet::new(),
        })
    }

    pub fn seats(&self) -> &BTreeMap<PlayerId, Seat> {
        &self.seats
    }

    pub fn team(&self, player: PlayerId) -> Option<TeamId> {
        match self.seats.get(&player)?.role {
            Role::Architect(team) | Role::Spectator(team) => Some(team),
            Role::Observer(id) => self.sim.observers.get(&id).map(|o| o.team),
            Role::Rogue => None,
        }
    }

    /// Inspect a card preview without advancing time, consuming a card, or
    /// copying the world. Commit rechecks these same rules against current state.
    pub fn architect_refusal(
        &self,
        player: PlayerId,
        command: ArchitectCommand,
    ) -> Option<Refusal> {
        self.architect_refusal_after(player, command, false)
    }

    /// As [`Self::architect_refusal`], as if the seat's cooldown had run out: where a card
    /// *could* go, which a desk shows through its recharge rather than hiding every target
    /// for five seconds after each play. A play is still judged by `architect_refusal`.
    pub fn architect_refusal_when_ready(
        &self,
        player: PlayerId,
        command: ArchitectCommand,
    ) -> Option<Refusal> {
        self.architect_refusal_after(player, command, true)
    }

    fn architect_refusal_after(
        &self,
        player: PlayerId,
        command: ArchitectCommand,
        ready: bool,
    ) -> Option<Refusal> {
        let cooldown = |cooldown: u32| if ready { 0 } else { cooldown };
        let Some(seat) = self.seats.get(&player) else {
            return Some(Refusal::UnknownSeat);
        };
        match seat.role {
            Role::Rogue => match self.rogue_hands.get(&player) {
                Some(hand) => self
                    .sim
                    .refusal_in_context(
                        command,
                        &hand.deck,
                        cooldown(hand.cooldown),
                        Some(&self.sim.known),
                    )
                    .map(Refusal::Architect),
                None => self
                    .sim
                    .refusal_in_context(
                        command,
                        &self.sim.deck,
                        cooldown(self.sim.cooldown),
                        Some(&self.sim.known),
                    )
                    .map(Refusal::Architect),
            },
            Role::Architect(team) => {
                let hand = &self.hands[&team];
                if let ArchitectCommand::Play { card, .. } = command
                    && hand
                        .deck
                        .hand
                        .iter()
                        .any(|held| held.id == card && held.kind.rogue_only())
                {
                    return Some(Refusal::Architect(CommandRefusal::RogueOnly));
                }
                // A loyal Architect holds the building's blueprints: every placed cell,
                // whether or not the team has walked it (2026-10-10). What the team has
                // seen still bounds the actors it knows of, not the structure.
                self.sim
                    .refusal_in_context(command, &hand.deck, cooldown(hand.cooldown), None)
                    .or_else(|| self.sim.mismatch_refusal(command, &hand.deck))
                    .map(Refusal::Architect)
            }
            _ => Some(Refusal::WrongRole),
        }
    }

    /// Apply authoritative per-tick desk ownership before advancing the shared rules.
    /// Hands, knowledge, cooldowns and seat IDs survive bot/human takeover unchanged.
    pub fn set_human_architects(&mut self, human: impl Fn(TeamId) -> bool) {
        for seat in self.seats.values_mut() {
            if let Role::Architect(team) = seat.role {
                seat.bot = !human(team);
            }
        }
    }

    /// An entire mismatched or repeated frame is refused before any command mutates
    /// state. Individual refusals do not stop other seats from acting this tick.
    pub fn advance(&mut self, frame: &InputFrame) -> Result<BTreeMap<PlayerId, Refusal>, Refusal> {
        self.advance_profiled(frame, |_| {})
    }

    /// Diagnostic marks only; command ordering and all rule checks are identical.
    pub(crate) fn advance_profiled(
        &mut self,
        frame: &InputFrame,
        mut mark: impl FnMut(&'static str),
    ) -> Result<BTreeMap<PlayerId, Refusal>, Refusal> {
        if frame.version != ASCENT_INPUT_VERSION {
            return Err(Refusal::Version);
        }
        if frame.tick != self.sim.tick + 1 {
            return Err(Refusal::Tick);
        }
        if self.sim.outcome != MatchOutcome::Running {
            return Err(Refusal::MatchFinished);
        }
        let mut refusals = BTreeMap::new();
        let mut observers = BTreeMap::new();
        for seat in self.seats.values() {
            if let Role::Observer(id) = seat.role
                && !seat.bot
            {
                observers.insert(id, ObserverCommand::default());
            }
        }
        for (&player, &command) in &frame.commands {
            match self.accept(player, command) {
                Ok(Some((id, command))) => {
                    observers.insert(id, command);
                }
                Ok(None) => {}
                Err(reason) => {
                    refusals.insert(player, reason);
                }
            }
        }
        mark("seat_commands");
        self.keep_hands_live();
        mark("hand_refresh");
        self.run_bot_architects();
        mark("loyal_architects");
        self.keep_opening_hands_tiled();
        // A team's cooldown ending pays what it owes the Rogue (`sim::rogue_debt`).
        let ready: Vec<TeamId> = self
            .hands
            .iter()
            .filter(|(_, hand)| hand.cooldown == 1)
            .map(|(&team, _)| team)
            .collect();
        for hand in self.hands.values_mut().chain(self.rogue_hands.values_mut()) {
            hand.cooldown = hand.cooldown.saturating_sub(1);
        }
        for team in ready {
            self.sim.pay_rogue(team);
        }
        self.sim.tick_with_observers(&observers);
        mark("rules_tick");
        // An opening's wonders, claimed by the Observers standing in them, and its lairs,
        // opened by the tiles built into them (`sim::wonders`).
        for (team, kind) in self.sim.claim_wonders() {
            let on_floor_one = self.sim.all_on_opening_floor(team);
            if kind == crate::ascent::plan::WonderKind::Station
                && let Some(hand) = self.hands.get_mut(&team)
            {
                hand.deck.grow_hand();
                // The card the station deals is a tile too, while the team is on floor one.
                if on_floor_one {
                    hand.deck.deal_tiles();
                }
            }
        }
        self.sim.open_lairs();
        self.requests.retain(|_, request| {
            self.sim.tick.saturating_sub(request.created_at) < REQUEST_LIFETIME_TICKS
        });
        self.run_bot_requests();
        for (&player, seat) in &mut self.seats {
            match seat.role {
                Role::Observer(id) if self.sim.observers[&id].state == ObserverState::Corrupted => {
                    seat.role = Role::Rogue;
                    // A player joins with a hand of their own; a bot body's seat plays
                    // nothing, since the bot Rogue already plays the rules' hand.
                    if !seat.bot {
                        let deck = self.sim.new_rogue_deck(
                            self.seed ^ (u64::from(player.0) + 1).wrapping_mul(0xC2B2_AE3D),
                        );
                        self.rogue_hands
                            .insert(player, LoyalHand { deck, cooldown: 0 });
                    }
                }
                Role::Architect(team)
                    if !self
                        .sim
                        .observers
                        .values()
                        .any(|o| o.team == team && o.state != ObserverState::Corrupted) =>
                {
                    seat.role = Role::Spectator(team)
                }
                _ => {}
            }
        }
        Ok(refusals)
    }

    fn accept(
        &mut self,
        player: PlayerId,
        command: SeatCommand,
    ) -> Result<Option<(ObserverId, ObserverCommand)>, Refusal> {
        let seat = *self.seats.get(&player).ok_or(Refusal::UnknownSeat)?;
        match command {
            SeatCommand::None => Ok(None),
            SeatCommand::Observer(command) => {
                let Role::Observer(id) = seat.role else {
                    return Err(Refusal::WrongRole);
                };
                self.sim
                    .submit_observer(id, command)
                    .map_err(Refusal::Observer)?;
                Ok(Some((id, ObserverCommand::default())))
            }
            SeatCommand::Architect(command) => {
                match seat.role {
                    Role::Rogue => self.submit_rogue(player, command)?,
                    Role::Architect(team) => self.submit_loyal(team, command)?,
                    _ => return Err(Refusal::WrongRole),
                }
                Ok(None)
            }
            SeatCommand::Request { kind, target } => {
                if matches!(seat.role, Role::Spectator(_)) {
                    return Err(Refusal::WrongRole);
                }
                let team = self.team(player).ok_or(Refusal::WrongRole)?;
                // A request points at a cell the team has found - or, for a rescue, at the
                // prison's lobby, which every team knows as the way back out.
                let landmark =
                    kind == RequestKind::Rescue && self.sim.prison.cells.contains(&target);
                if !landmark
                    && !self
                        .sim
                        .team_knowledge(team)
                        .discovered_cells
                        .contains(&target)
                {
                    return Err(Refusal::UnknownTarget);
                }
                self.requests.insert(
                    player,
                    TeamRequest {
                        author: player,
                        team,
                        kind,
                        target,
                        created_at: self.sim.tick,
                        acknowledged_by: None,
                    },
                );
                Ok(None)
            }
            SeatCommand::Acknowledge { author, created_at } => {
                if matches!(seat.role, Role::Spectator(_)) {
                    return Err(Refusal::WrongRole);
                }
                let team = self.team(player).ok_or(Refusal::WrongRole)?;
                let request = self
                    .requests
                    .get_mut(&author)
                    .ok_or(Refusal::RequestExpired)?;
                if request.team != team {
                    return Err(Refusal::WrongRole);
                }
                if request.created_at != created_at
                    || self.sim.tick.saturating_sub(created_at) >= REQUEST_LIFETIME_TICKS
                {
                    return Err(Refusal::RequestExpired);
                }
                request.acknowledged_by = Some(player);
                Ok(None)
            }
        }
    }

    /// A Rogue seat's command, from the hand it joined with if it has one.
    fn submit_rogue(&mut self, player: PlayerId, command: ArchitectCommand) -> Result<(), Refusal> {
        let Some(hand) = self.rogue_hands.get_mut(&player) else {
            return self.sim.submit(command).map_err(Refusal::Architect);
        };
        std::mem::swap(&mut self.sim.deck, &mut hand.deck);
        std::mem::swap(&mut self.sim.cooldown, &mut hand.cooldown);
        let result = self.sim.submit(command);
        std::mem::swap(&mut self.sim.deck, &mut hand.deck);
        std::mem::swap(&mut self.sim.cooldown, &mut hand.cooldown);
        result.map_err(Refusal::Architect)
    }

    fn submit_loyal(&mut self, team: TeamId, command: ArchitectCommand) -> Result<(), Refusal> {
        self.in_team_context(team, Scope::Blueprint, |sim| {
            sim.submit_loyal(command, team)
        })
        .ok_or(Refusal::WrongRole)?
        .map_err(Refusal::Architect)
    }

    /// Run `act` with `team`'s hand, cooldown and knowledge swapped in. There is still
    /// exactly one facility, economy, Guardian population and authoritative mutation
    /// path; only the acting faction's command context changes.
    fn in_team_context<R>(
        &mut self,
        team: TeamId,
        scope: Scope,
        act: impl FnOnce(&mut ArchitectLab) -> R,
    ) -> Option<R> {
        let hand = self.hands.get_mut(&team)?;
        std::mem::swap(&mut self.sim.deck, &mut hand.deck);
        std::mem::swap(&mut self.sim.cooldown, &mut hand.cooldown);
        let known = match scope {
            Scope::Blueprint => self.sim.world.placements.keys().copied().collect(),
            Scope::Discovered => self.sim.team_knowledge(team).discovered_cells,
        };
        let rogue_known = std::mem::replace(&mut self.sim.known, known);
        let result = act(&mut self.sim);
        self.sim.known = rogue_known;
        std::mem::swap(&mut self.sim.deck, &mut hand.deck);
        std::mem::swap(&mut self.sim.cooldown, &mut hand.cooldown);
        Some(result)
    }

    /// Bot Architects decide once a beat, in their team's context, and play through the
    /// same submission a human's play takes. A Rogue seat held by a bot drives the
    /// rules' own Rogue tree.
    /// Refill "must leave at least one card with a legal target in a currently placeable
    /// district" (`docs/architect_ascent_design.md`, section 2): once a beat, a loyal hand
    /// holding no tile for any floor its team stands on draws one in, in place of its
    /// first card, from its own deck. The Rogue can play throughout the facility, so its
    /// seated and joined players' hands use districts with mutable targets instead.
    fn keep_hands_live(&mut self) {
        let beat = u64::from(super::sim::ACTOR_BEAT_TICKS);
        if !self.sim.tick.is_multiple_of(beat) {
            return;
        }
        let bot_teams: std::collections::BTreeSet<TeamId> = self
            .seats
            .values()
            .filter(|seat| seat.bot)
            .filter_map(|seat| match seat.role {
                Role::Architect(team) => Some(team),
                _ => None,
            })
            .collect();
        for (team, hand) in &mut self.hands {
            let districts: Vec<District> = self
                .sim
                .observers
                .values()
                .filter(|o| o.team == *team && o.state == ObserverState::Active)
                .map(|o| self.sim.district(o.cell.level))
                .collect();
            // Reaching a floor makes its district the team's to be dealt (design section 6).
            for &district in &districts {
                hand.deck.open_through(district);
            }
            if let Some(&district) = districts.first()
                && !districts.iter().any(|&d| hand.deck.has_tile_for(d))
            {
                hand.deck.offer_any_tile(district);
            }
            if self.sim.is_authored()
                && bot_teams.contains(team)
                && self.sim.observers.values().any(|observer| {
                    observer.team == *team
                        && observer.state == ObserverState::Active
                        && !self
                            .sim
                            .economy
                            .stations
                            .iter()
                            .any(|site| site.level == observer.cell.level)
                })
            {
                hand.deck.offer_kind(super::sim::CardKind::Station);
            }
        }
        let rogue_districts: Vec<District> = self
            .sim
            .mutable_targets()
            .into_iter()
            .map(|cell| self.sim.district(cell.level))
            .collect();
        let offer_if_dead = |deck: &mut Deck| {
            if let Some(&district) = rogue_districts.first()
                && !rogue_districts.iter().any(|&d| deck.has_tile_for(d))
            {
                deck.offer_any_tile(district);
            }
        };
        offer_if_dead(&mut self.sim.deck);
        for hand in self.rogue_hands.values_mut() {
            offer_if_dead(&mut hand.deck);
        }
        // With nobody detected, the bot Rogue's only useful opening is a sensor
        // at a climb. A seeded hand can have none; offer one on the same beat as
        // the tile guarantee, preserving that tile in the five-card hand.
        if self
            .seats
            .values()
            .any(|seat| seat.bot && seat.role == Role::Rogue)
            && self.sim.rogue_detected().is_empty()
            && self.sim.sensors.len() < super::sim::MAX_SENSORS
        {
            self.sim.deck.offer_kind(super::sim::CardKind::Sensor);
        }
    }

    /// While all of a team stands on an opening's floor, every card it holds is a tile. A
    /// stair or a wonder cannot be built on floor one's open ground, since both are refused
    /// on open air, so the cards drawn after the opening's first hand sat dead in it (the
    /// 2026-10-10 playtest); and kept to tiles only while the route was unfinished, they
    /// were dealt again the moment it opened, with the team still on floor one (the
    /// 2026-10-14 playtest). Drawn after every play, so a dead card is never seen.
    fn keep_opening_hands_tiled(&mut self) {
        if self.sim.opening_stair.is_none() {
            return;
        }
        let holding: Vec<TeamId> = self
            .hands
            .iter()
            .filter(|(_, hand)| {
                hand.deck
                    .hand
                    .iter()
                    .any(|card| !matches!(card.kind, super::sim::CardKind::Tile(_)))
            })
            .map(|(&team, _)| team)
            .collect();
        for team in holding {
            if self.sim.all_on_opening_floor(team)
                && let Some(hand) = self.hands.get_mut(&team)
            {
                hand.deck.deal_tiles();
            }
        }
    }

    fn run_bot_architects(&mut self) {
        self.sim.bot_architect = self
            .seats
            .values()
            .any(|seat| seat.bot && seat.role == Role::Rogue);
        // Once a beat each, on different ticks, so no one frame pays for two decisions,
        // and none on the rules' beat itself (`BOT_BEAT_OFFSET_TICKS`).
        let beat = u64::from(super::sim::ACTOR_BEAT_TICKS);
        let phase = (self.sim.tick + 1) % beat;
        let teams: Vec<TeamId> = self
            .seats
            .values()
            .filter(|seat| seat.bot)
            .filter_map(|seat| match seat.role {
                Role::Architect(team) => Some(team),
                _ => None,
            })
            .filter(|&team| bot_decision_phase(team) == phase)
            .collect();
        for team in teams {
            self.acknowledge_as_bot(team);
            let asked = self.asked_routes(team);
            // An opening's route is laid across ground nobody has walked, so until it is
            // open the bot reads the blueprints; then, as ever, what its team discovered.
            let scope = if self.sim.lays_opening_route(team) {
                Scope::Blueprint
            } else {
                Scope::Discovered
            };
            let decided = self.in_team_context(team, scope, |sim| {
                let (command, trace) = sim.loyal_intent(team, &asked);
                sim.traces.insert(format!("Architect {}", team.0), trace);
                command.map(|command| sim.submit_loyal(command, team))
            });
            debug_assert!(
                !matches!(decided, Some(Some(Err(_)))),
                "a bot plays only what its own legality query admitted"
            );
        }
    }
}

/// The phase of the beat, `(tick + 1) % ACTOR_BEAT_TICKS`, on which `team`'s bot
/// Architect decides. Phase 0 is the tick the rules' own beat runs on.
fn bot_decision_phase(team: TeamId) -> u64 {
    let beat = u64::from(super::sim::ACTOR_BEAT_TICKS);
    (u64::from(team.0) * BOT_STAGGER_TICKS + BOT_BEAT_OFFSET_TICKS) % beat
}

#[cfg(test)]
mod tests;

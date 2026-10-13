//! Bevy-free authoritative LAN server shared by the dedicated binary and listen host.

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use observed_content::ArchitectureRegister;
use observed_core::{
    PlayerId, TeamId,
    cosmetics::CosmeticLook,
    lan::{LanRole, LanSeatId},
};
use observed_facility::hex_wfc::HexWfcConfig;
use observed_match::ascent::facility::AscentRules;
use observed_match::ascent::session::{ASCENT_INPUT_VERSION, InputFrame};
use observed_match::hex_wfc::{
    HEX_INPUT_VERSION, HexBotDriver, HexInputFrame, HexMatchConfig, HexMatchContent,
    HexMatchStatus, HexPlayerCommand, HexWfcMatch,
};
use observed_net::lan::{
    LanPacket, LobbyAction, MAX_DATAGRAM, WireArchitectSeat, WireFrame, WireHexCommand, WirePhase,
    WireSeat, WireSeatCommand, WireSeatOccupant, frames_per_bundle,
    frames_per_bundle_with_architects,
};
use observed_progression::session::lan::{
    LAN_DEFAULT_ROSTER, LAN_MAX_SEATS, LAN_RECONNECT_GRACE_TICKS, LanRoster,
};
use observed_progression::session::{AccountId, LanPhase, LanSeatOccupant, LanSession, SessionId};

pub const SERVER_HZ: u64 = 60;
const CLIENT_TIMEOUT: Duration = Duration::from_secs(2);
/// Bundles a tick a client behind the live tick is sent, at most: twelve datagrams a tick,
/// about 700 kB/s on a LAN, comfortably ahead of how fast a client replays.
const CATCH_UP_BUNDLES: usize = 12;

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub bind: SocketAddr,
    pub name: String,
    /// Teams and seats per team. One team is co-op.
    pub roster: LanRoster,
    pub min_humans: u8,
    /// When false, every configured seat must be occupied by a connected human
    /// before countdown and bot seats are presented as explicitly empty.
    pub fill_empty_seats: bool,
    pub base_seed: u64,
    pub discovery: bool,
    pub tile_dir: PathBuf,
    match_config: HexMatchConfig,
    /// Play the Architect Ascent rules, with a bot Architect for every team.
    pub ascent: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::from((Ipv4Addr::UNSPECIFIED, observed_net::lan::DEFAULT_LAN_PORT)),
            name: "Observed 2 LAN".to_string(),
            roster: LAN_DEFAULT_ROSTER,
            min_humans: 1,
            fill_empty_seats: true,
            base_seed: time_seed(),
            discovery: true,
            tile_dir: default_tile_dir(),
            match_config: HexMatchConfig {
                guardian: true,
                teams: 2,
                members_per_team: 2,
                wfc: HexWfcConfig::arc_default(),
            },
            ascent: false,
        }
    }
}

impl ServerConfig {
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut config = Self::default();
        let mut args = args.into_iter();
        let _binary = args.next();
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--bind" => {
                    config.bind = args
                        .next()
                        .ok_or("--bind requires an IP:port")?
                        .parse()
                        .map_err(|_| "--bind is not a valid IP:port")?;
                }
                "--name" => config.name = args.next().ok_or("--name requires text")?,
                "--ascent" => config.ascent = true,
                "--min-humans" => {
                    config.min_humans = args
                        .next()
                        .ok_or("--min-humans requires 1..32")?
                        .parse::<u8>()
                        .map_err(|_| "--min-humans requires 1..32")?
                        .clamp(1, (LAN_MAX_SEATS * 2) as u8);
                }
                "--teams" => {
                    config.roster.teams = args
                        .next()
                        .ok_or("--teams requires 1..16")?
                        .parse::<u8>()
                        .map_err(|_| "--teams requires 1..16")?;
                }
                "--team-size" => {
                    config.roster.members_per_team = args
                        .next()
                        .ok_or("--team-size requires 1..16")?
                        .parse::<u8>()
                        .map_err(|_| "--team-size requires 1..16")?;
                }
                "--co-op" => {
                    let members = args
                        .next()
                        .ok_or("--co-op requires a team size of 1..16")?
                        .parse::<u8>()
                        .map_err(|_| "--co-op requires a team size of 1..16")?;
                    config.roster = LanRoster::co_op(members);
                }
                "--seed" => {
                    let value = args.next().ok_or("--seed requires an integer")?;
                    config.base_seed = parse_seed(&value)?;
                }
                "--tiles" => {
                    config.tile_dir = PathBuf::from(args.next().ok_or("--tiles requires a path")?)
                }
                "--no-discovery" => config.discovery = false,
                "--require-full-roster" => config.fill_empty_seats = false,
                "--no-guardian" => config.match_config.guardian = false,
                "--help" | "-h" => return Err(help_text().to_string()),
                unknown => return Err(format!("unknown option {unknown}\n{}", help_text())),
            }
        }
        if config.name.is_empty() || config.name.len() > 96 {
            return Err("--name must contain 1..96 bytes".to_string());
        }
        Ok(config)
    }
}

pub fn help_text() -> &'static str {
    "observed_server [--bind 0.0.0.0:47624] [--name TEXT] [--ascent (1..3 Observers per team)] [--min-humans 1..32] [--teams 1..16] [--team-size 1..16] [--require-full-roster] [--seed INTEGER] [--tiles PATH] [--no-discovery]"
}

fn parse_seed(value: &str) -> Result<u64, String> {
    value
        .strip_prefix("0x")
        .map_or_else(|| value.parse::<u64>(), |hex| u64::from_str_radix(hex, 16))
        .map_err(|_| "--seed must be a decimal integer or 0x-prefixed hex".to_string())
}

fn time_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0xF011_FAC1_1177, |duration| duration.as_nanos() as u64)
}

fn default_tile_dir() -> PathBuf {
    observed_assets::assets_root().join("tiles")
}

#[derive(Clone, Debug)]
struct ClientConnection {
    account: AccountId,
    appearance: CosmeticLook,
    token: u64,
    assignment: LanSeatId,
    assignment_revision: u32,
    address: SocketAddr,
    last_seen: Instant,
    ack_through: u64,
    synchronizing: bool,
    launch_ready_for: Option<u32>,
}

pub struct AuthoritativeServer {
    socket: UdpSocket,
    pub config: ServerConfig,
    content: Arc<HexMatchContent>,
    pub session: LanSession,
    clients: BTreeMap<u64, ClientConnection>,
    inputs: BTreeMap<(LanSeatId, u64), WireHexCommand>,
    match_state: Option<HexWfcMatch>,
    /// The Architect Ascent rules riding beside the match, when it plays them.
    ascent: Option<AscentRules>,
    /// The seats whose humans sit at their team's Architect desk this match, one bit a
    /// seat: their bodies walk by the bot, and their seat commands are the Architect's.
    launch_architects: u16,
    launch_appearances: Vec<CosmeticLook>,
    bot_driver: HexBotDriver,
    launch_config: Option<HexMatchConfig>,
    launch_started: Option<u32>,
    frames: Vec<WireFrame>,
    server_tick: u64,
    token_cursor: u64,
}

impl AuthoritativeServer {
    pub fn bind(mut config: ServerConfig) -> Result<Self, String> {
        // The wire format used to require exactly 2v2, because a frame carried a
        // fixed four commands. It now carries a counted list, so the only limit
        // left is the cap the count byte and the datagram budget imply.
        if config.ascent
            && !(1..=observed_match::ascent::MAX_OBSERVERS_PER_TEAM)
                .contains(&config.roster.members_per_team)
        {
            return Err(
                "Architect Ascent requires 1-3 Observer bodies plus one Architect per team".into(),
            );
        }
        let roster = config.roster.clamped();
        if !roster.is_valid() {
            return Err(format!(
                "a roster of {} teams x {} is not seatable (1..={LAN_MAX_SEATS} seats)",
                roster.teams, roster.members_per_team
            ));
        }
        config.match_config.teams = roster.teams;
        config.match_config.members_per_team = roster.members_per_team;
        let register_slugs = ArchitectureRegister::ALL.map(ArchitectureRegister::slug);
        let content = Arc::new(
            HexMatchContent::load(&config.tile_dir, &register_slugs)
                .map_err(|error| format!("load runtime hex catalog: {error}"))?,
        );
        let socket = UdpSocket::bind(config.bind)
            .map_err(|error| format!("bind {}: {error}", config.bind))?;
        socket
            .set_nonblocking(true)
            .map_err(|error| format!("nonblocking socket: {error}"))?;
        socket
            .set_broadcast(true)
            .map_err(|error| format!("broadcast socket: {error}"))?;
        let local = socket
            .local_addr()
            .map_err(|error| format!("local address: {error}"))?;
        let session_id =
            SessionId((config.base_seed as u32).rotate_left(7) ^ u32::from(local.port()));
        let min_humans = if config.fill_empty_seats {
            config.min_humans
        } else {
            (roster.seats()
                + if config.ascent {
                    usize::from(roster.teams)
                } else {
                    0
                }) as u8
        };
        let session = if config.ascent {
            LanSession::with_architects(session_id, min_humans, roster)
        } else {
            LanSession::with_roster(session_id, min_humans, roster)
        };
        Ok(Self {
            socket,
            session,
            config,
            content,
            clients: BTreeMap::new(),
            inputs: BTreeMap::new(),
            match_state: None,
            ascent: None,
            launch_architects: 0,
            launch_appearances: Vec::new(),
            bot_driver: HexBotDriver::new(),
            launch_config: None,
            launch_started: None,
            frames: Vec::new(),
            server_tick: 0,
            token_cursor: time_seed() | 1,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }
    pub fn match_state(&self) -> Option<&HexWfcMatch> {
        self.match_state.as_ref()
    }

    pub fn run(mut self, stop: Arc<AtomicBool>) -> Result<(), String> {
        let frame = Duration::from_nanos(1_000_000_000 / SERVER_HZ);
        let mut next = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            self.poll_network();
            let now = Instant::now();
            if now >= next {
                self.fixed_tick()?;
                next += frame;
                if now > next + frame * 4 {
                    next = now + frame;
                }
            } else {
                thread::sleep((next - now).min(Duration::from_millis(2)));
            }
        }
        Ok(())
    }

    /// One deterministic server tick, public for labs and loopback integration tests.
    pub fn fixed_tick(&mut self) -> Result<(), String> {
        self.poll_network();
        self.server_tick = self.server_tick.wrapping_add(1);
        self.disconnect_timed_out_clients();
        self.session.expire_reservations(self.server_tick);
        self.clients
            .retain(|_, client| self.session.assignment(client.account) == Some(client.assignment));
        let previous_phase = self.session.phase;
        let seed = self
            .config
            .base_seed
            .wrapping_add(u64::from(self.session.match_number + 1));
        if let Some(launch) = self.session.tick(seed) {
            self.start_match(launch.seed)?;
        }
        if matches!(self.session.phase, LanPhase::InMatch) {
            if self.launch_started.is_none() && self.launch_barrier_ready() {
                self.open_launch_barrier();
            }
            if self.launch_started == Some(self.session.match_number) {
                self.step_match();
            }
        } else if matches!(previous_phase, LanPhase::PostMatch { .. })
            && matches!(self.session.phase, LanPhase::Lobby)
        {
            self.match_state = None;
            self.launch_config = None;
            self.launch_started = None;
            self.frames.clear();
            self.inputs.clear();
        }
        if self.server_tick.is_multiple_of(15) || self.session.phase != previous_phase {
            self.broadcast_lobby();
            self.broadcast_launch_progress();
        }
        self.broadcast_frame_windows();
        Ok(())
    }

    pub fn poll_network(&mut self) {
        let mut buffer = [0_u8; MAX_DATAGRAM];
        loop {
            match self.socket.recv_from(&mut buffer) {
                Ok((len, address)) => {
                    if let Ok(packet) = LanPacket::decode(&buffer[..len]) {
                        self.handle_packet(address, packet);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
    }

    fn handle_packet(&mut self, address: SocketAddr, packet: LanPacket) {
        match packet {
            LanPacket::DiscoveryProbe if self.config.discovery => {
                let _ = self.send_to(
                    address,
                    &LanPacket::DiscoveryReply {
                        name: self.config.name.clone(),
                        phase: wire_phase(self.session.phase),
                        humans: self.session.human_count() as u8,
                        joinable: self.session.joinable(),
                    },
                );
            }
            LanPacket::Hello {
                account,
                requested_team,
                resume_token,
                input_version,
                simulation_content_hash,
                appearance,
                role,
            } => self.handle_hello(
                address,
                (AccountId(account), appearance, role),
                requested_team,
                resume_token,
                input_version,
                simulation_content_hash,
            ),
            LanPacket::LobbyCommand { token, action } => {
                if let Some((account, _)) = self.validate_client(address, token) {
                    match action {
                        LobbyAction::Ready(ready) => {
                            self.session.set_ready(account, ready);
                        }
                        LobbyAction::ClaimArchitect(claim) => {
                            if !self.session.claim_architect(account, claim) {
                                self.reject(address, "role change unavailable: the target slot is occupied or the match has started");
                            }
                        }
                        LobbyAction::RequestTeam(team) => {
                            if self
                                .session
                                .request_assignment_team(account, team)
                                .is_none()
                            {
                                self.reject(address, "team change unavailable for your role");
                            }
                        }
                    }
                    if let Some(assignment) = self.session.assignment(account) {
                        if let Some(client) = self.clients.get_mut(&token)
                            && client.assignment != assignment
                        {
                            self.inputs
                                .retain(|(seat, _), _| *seat != client.assignment);
                            client.assignment_revision =
                                client.assignment_revision.wrapping_add(1).max(1);
                            client.assignment = assignment;
                        }
                        let phase = wire_phase(self.session.phase);
                        let live_tick = self.match_state.as_ref().map_or(0, |game| game.tick);
                        self.welcome(address, token, assignment, phase, live_tick);
                    }
                    self.broadcast_lobby();
                }
            }
            LanPacket::InputBundle { token, commands } => {
                if let Some((_, player)) = self.validate_client(address, token) {
                    for (tick, command) in commands {
                        if tick > self.match_state.as_ref().map_or(0, |game| game.tick)
                            && tick <= self.match_state.as_ref().map_or(0, |game| game.tick) + 120
                        {
                            self.inputs.entry((player, tick)).or_insert(command);
                        }
                    }
                }
            }
            LanPacket::Ack {
                token,
                through_tick,
            } => {
                let live_tick = self.match_state.as_ref().map_or(0, |game| game.tick);
                if self.validate_client(address, token).is_some()
                    && let Some(client) = self.clients.get_mut(&token)
                {
                    client.ack_through = client.ack_through.max(through_tick.min(live_tick));
                    if self.launch_started == Some(self.session.match_number)
                        && live_tick > 0
                        && client.ack_through >= live_tick
                    {
                        client.synchronizing = false;
                    }
                }
            }
            LanPacket::Resync { token } => {
                if self.validate_client(address, token).is_some() {
                    if let Some(client) = self.clients.get_mut(&token) {
                        client.ack_through = 0;
                        client.synchronizing = true;
                    }
                    self.send_launch_to(token);
                    self.broadcast_lobby();
                }
            }
            LanPacket::LaunchReady {
                token,
                match_number,
            } => {
                if self.validate_client(address, token).is_none() {
                    return;
                }
                if matches!(self.session.phase, LanPhase::InMatch)
                    && match_number == self.session.match_number
                    && self.match_state.is_some()
                {
                    if let Some(client) = self.clients.get_mut(&token) {
                        client.launch_ready_for = Some(match_number);
                    }
                    if self.launch_started == Some(match_number) {
                        self.send_launch_start_to(token);
                    }
                    self.broadcast_lobby();
                } else {
                    self.send_launch_to(token);
                }
            }
            LanPacket::Goodbye { token } => self.disconnect_token(address, token),
            _ => {}
        }
    }

    fn handle_hello(
        &mut self,
        address: SocketAddr,
        identity: (AccountId, CosmeticLook, LanRole),
        requested_team: Option<TeamId>,
        resume_token: Option<u64>,
        input_version: u16,
        simulation_content_hash: [u8; 32],
    ) {
        let (account, appearance, role) = identity;
        if role == LanRole::Architect && !self.config.ascent {
            self.reject(address, "Architect requires an Ascent host");
            return;
        }
        if input_version != HEX_INPUT_VERSION {
            self.reject(address, "hex input version mismatch");
            return;
        }
        if simulation_content_hash != self.content.simulation_content_hash() {
            self.reject(address, "simulation content mismatch");
            return;
        }
        if let Some(token) = resume_token
            && let Some(existing) = self.clients.get(&token).cloned()
            && existing.account == account
            && (self.session.reconnect(account, self.server_tick).is_some()
                || self
                    .session
                    .occupant(existing.assignment)
                    .and_then(LanSeatOccupant::connected_human)
                    == Some(account))
        {
            let phase = wire_phase(self.session.phase);
            let live_tick = self.match_state.as_ref().map_or(0, |game| game.tick);
            if let Some(client) = self.clients.get_mut(&token) {
                client.address = address;
                client.appearance = appearance;
                client.last_seen = Instant::now();
                client.synchronizing = matches!(self.session.phase, LanPhase::InMatch);
                client.ack_through = 0;
                client.launch_ready_for = None;
            }
            self.welcome(address, token, existing.assignment, phase, live_tick);
            self.send_launch_to(token);
            self.broadcast_lobby();
            return;
        }
        // A retried initial Hello uses no resume token. If its Welcome was the
        // datagram that vanished, answer idempotently instead of rejecting the
        // already-created seat.
        if let Some(existing) = self
            .clients
            .values()
            .find(|client| {
                client.account == account
                    && client.address == address
                    && self.session.assignment(account) == Some(client.assignment)
            })
            .cloned()
        {
            if let Some(client) = self.clients.get_mut(&existing.token) {
                client.last_seen = Instant::now();
            }
            let phase = wire_phase(self.session.phase);
            let live_tick = self.match_state.as_ref().map_or(0, |game| game.tick);
            self.welcome(
                address,
                existing.token,
                existing.assignment,
                phase,
                live_tick,
            );
            self.send_launch_to(existing.token);
            return;
        }
        let assignment = match role {
            LanRole::Observer => self
                .session
                .join(account, requested_team)
                .map(LanSeatId::Observer),
            LanRole::Architect => self.session.join_architect(account, requested_team),
        };
        let assignment = match assignment {
            Ok(assignment) => assignment,
            Err(error) => {
                self.reject(address, &format!("join rejected: {error:?}"));
                return;
            }
        };
        let token = self.allocate_token(account, assignment);
        let phase = wire_phase(self.session.phase);
        let live_tick = self.match_state.as_ref().map_or(0, |game| game.tick);
        self.clients.insert(
            token,
            ClientConnection {
                account,
                appearance,
                token,
                assignment,
                assignment_revision: 1,
                address,
                last_seen: Instant::now(),
                ack_through: 0,
                synchronizing: matches!(self.session.phase, LanPhase::InMatch),
                launch_ready_for: None,
            },
        );
        self.welcome(address, token, assignment, phase, live_tick);
        self.send_launch_to(token);
        self.broadcast_lobby();
    }

    fn start_match(&mut self, seed: u64) -> Result<(), String> {
        let config = self.config.match_config;
        let (game, selected_seed) = (0..64u64)
            .find_map(|offset| {
                let seed = seed.wrapping_add(offset);
                // An Ascent match opens on floor one's hexagon, its stair pinned at the
                // centre, as every client solves it from the launch.
                HexWfcMatch::new_with_pins(
                    seed,
                    config,
                    Arc::clone(&self.content),
                    self.config
                        .ascent
                        .then(|| observed_match::ascent::plan::opening_pins(config.wfc))
                        .flatten(),
                )
                .ok()
                .map(|game| (game, seed))
            })
            .ok_or("no solvable nearby server seed")?;
        self.config.base_seed = selected_seed.wrapping_sub(u64::from(self.session.match_number));
        // Every peer builds the same rules from the same launch: an Architect a team, a
        // human's where a connected human claimed the desk, a bot's everywhere else.
        let mut game = game;
        self.launch_appearances = self
            .session
            .seats
            .iter()
            .map(|seat| {
                seat.connected_human()
                    .and_then(|account| {
                        self.clients
                            .values()
                            .find(|client| client.account == account)
                            .map(|client| client.appearance)
                    })
                    .unwrap_or_default()
            })
            .collect();
        self.launch_architects = if self.config.ascent {
            self.session
                .architects
                .iter()
                .filter(|seat| seat.occupant.connected_human().is_some())
                .fold(0, |mask, seat| mask | (1 << seat.team.0))
        } else {
            0
        };
        let architects = self.launch_architects;
        let at_desk = |team: TeamId| architects & (1 << team.0) != 0;
        self.ascent = if self.config.ascent {
            let seats = observed_match::ascent::facility::architect_seats_where(&game, at_desk);
            Some(
                // Opening with floor one laid by the Architects, as every client builds it
                // from the launch (`observed_match::ascent::plan`).
                AscentRules::with_opening(&mut game, selected_seed, seats)
                    .map_err(|refusal| format!("Architect Ascent could not start: {refusal:?}"))?,
            )
        } else {
            None
        };
        self.match_state = Some(game);
        self.bot_driver.reset();
        self.launch_config = Some(config);
        self.launch_started = None;
        self.frames.clear();
        self.inputs.clear();
        for client in self.clients.values_mut().filter(|client| {
            self.session
                .occupant(client.assignment)
                .and_then(LanSeatOccupant::connected_human)
                .is_some()
        }) {
            client.ack_through = 0;
            client.synchronizing = true;
            client.launch_ready_for = None;
        }
        for token in self.clients.keys() {
            self.send_launch_to(*token);
        }
        Ok(())
    }

    /// The barrier follows the session's connected humans rather than the set of
    /// clients present when countdown ended. A join during preparation must prepare;
    /// a disconnect immediately stops being a reason to hold everyone else.
    fn launch_barrier_ready(&self) -> bool {
        let generation = self.session.match_number;
        self.session
            .participants()
            .filter_map(|(_, occupant, _)| occupant.connected_human())
            .all(|account| {
                self.clients.values().any(|client| {
                    client.account == account && client.launch_ready_for == Some(generation)
                })
            })
    }

    fn open_launch_barrier(&mut self) {
        let generation = self.session.match_number;
        if self.match_state.is_none() || self.launch_started == Some(generation) {
            return;
        }
        self.launch_started = Some(generation);
        for client in self.clients.values_mut() {
            if client.launch_ready_for == Some(generation) {
                client.synchronizing = false;
            }
        }
        self.broadcast(&LanPacket::LaunchStart {
            match_number: generation,
        });
    }

    fn step_match(&mut self) {
        let human_controls = (0..self.session.seats.len())
            .map(|index| self.human_controls(LanSeatId::Observer(PlayerId(index as u16))))
            .collect::<Vec<_>>();
        let human_architects = self
            .session
            .architects
            .iter()
            .filter(|seat| self.human_controls(LanSeatId::Architect(seat.team)))
            .map(|seat| seat.team)
            .collect::<Vec<_>>();
        let Some(game) = self.match_state.as_mut() else {
            return;
        };
        if game.status == HexMatchStatus::Finished {
            return;
        }
        let tick = game.tick + 1;
        let mut wire = vec![WireHexCommand::default(); self.session.seats.len()];
        let mut commands = BTreeMap::new();
        let mut seat_commands = BTreeMap::new();
        for seat in &self.session.seats {
            let input = human_controls[seat.player.index()]
                .then(|| {
                    self.inputs
                        .remove(&(LanSeatId::Observer(seat.player), tick))
                })
                .flatten();
            // Only an Observer connection owns body movement.
            let body = if human_controls[seat.player.index()] {
                self.bot_driver.clear_player(seat.player);
                input.map_or_else(HexPlayerCommand::default, WireHexCommand::to_command)
            } else {
                match self.ascent.as_ref() {
                    Some(ascent) => {
                        ascent.bot_body_command(game, &mut self.bot_driver, seat.player)
                    }
                    None => self.bot_driver.command(game, seat.player),
                }
            };
            let said = input.map_or(WireSeatCommand::None, |input| input.seat);
            // The canonical command is the one on the wire. Encoding rounds a command
            // (its look, for one), and every client steps the decoded frame, so the
            // server must step exactly that or every client parts from it at once.
            let wired = WireHexCommand::from_command(body).with_seat(said);
            wire[seat.player.index()] = wired;
            commands.insert(seat.player, wired.to_command());
            if let Some(command) = said.to_seat() {
                let rules_seat = seat.player;
                seat_commands.insert(rules_seat, command);
            }
        }
        let architects: Vec<_> = human_architects
            .iter()
            .map(|&team| {
                let said = self
                    .inputs
                    .remove(&(LanSeatId::Architect(team), tick))
                    .map_or(WireSeatCommand::None, |input| input.seat);
                if let Some(command) = said.to_seat() {
                    seat_commands.insert(
                        observed_match::ascent::facility::architect_seat(team),
                        command,
                    );
                }
                (team, said)
            })
            .collect();
        if let Some(rules) = self.ascent.as_mut() {
            rules.set_human_architects(&human_architects);
        }
        let frame = HexInputFrame {
            version: HEX_INPUT_VERSION,
            tick,
            commands,
        };
        // Through the rules when the match plays them, with every seat's say.
        match self.ascent.as_mut() {
            Some(rules) => {
                let seats = InputFrame {
                    version: ASCENT_INPUT_VERSION,
                    tick,
                    commands: seat_commands,
                };
                let _ = rules.step(game, &frame, &seats);
            }
            None => {
                game.step(&frame);
            }
        }
        let digest = game.snapshot().digest;
        self.frames.push(WireFrame {
            tick: game.tick,
            commands: wire,
            architects,
            digest,
        });
        self.inputs.retain(|(_, frame), _| *frame > game.tick);
        if game.status == HexMatchStatus::Finished {
            let escape_order = game.escape_order.clone();
            self.broadcast(&LanPacket::MatchEnded { escape_order });
            self.session.finish_match();
            self.broadcast_lobby();
        }
    }

    fn human_controls(&self, assignment: LanSeatId) -> bool {
        let Some(account) = self
            .session
            .occupant(assignment)
            .and_then(LanSeatOccupant::connected_human)
        else {
            return false;
        };
        self.clients.values().any(|client| {
            client.account == account && client.assignment == assignment && !client.synchronizing
        })
    }

    fn send_launch_to(&self, token: u64) {
        let (Some(game), Some(config), Some(client)) = (
            self.match_state.as_ref(),
            self.launch_config,
            self.clients.get(&token),
        ) else {
            return;
        };
        let _ = self.send_to(
            client.address,
            &LanPacket::Launch {
                seed: game.seed,
                match_number: self.session.match_number,
                config,
                simulation_content_hash: self.content.simulation_content_hash(),
                ascent: self.ascent.is_some(),
                architects: self.launch_architects,
                appearances: self.launch_appearances.clone(),
                assignment: client.assignment,
                assignment_revision: client.assignment_revision,
            },
        );
    }

    fn send_launch_start_to(&self, token: u64) {
        let generation = self.session.match_number;
        let Some(client) = self.clients.get(&token) else {
            return;
        };
        if self.launch_started == Some(generation) {
            let _ = self.send_to(
                client.address,
                &LanPacket::LaunchStart {
                    match_number: generation,
                },
            );
        }
    }

    fn broadcast_launch_progress(&self) {
        if !matches!(self.session.phase, LanPhase::InMatch) || self.match_state.is_none() {
            return;
        }
        let generation = self.session.match_number;
        for client in self.clients.values() {
            if client.launch_ready_for != Some(generation) {
                self.send_launch_to(client.token);
            }
            if self.launch_started == Some(generation) && client.ack_through == 0 {
                self.send_launch_start_to(client.token);
            }
        }
    }

    fn broadcast_frame_windows(&self) {
        if self.frames.is_empty() {
            return;
        }
        for client in self.clients.values() {
            // Launch is idempotent and repeated until the first frame ACK so one
            // lost datagram cannot strand a welcomed client in the lobby UI.
            if client.ack_through == 0 {
                self.send_launch_to(client.token);
                self.send_launch_start_to(client.token);
            }
            let start = client.ack_through.saturating_add(1);
            let per_bundle = if self.session.architects.is_empty() {
                frames_per_bundle(self.session.seats.len())
            } else {
                frames_per_bundle_with_architects(
                    self.session.seats.len(),
                    self.session.architects.len(),
                )
            };
            // A client in step needs one bundle a tick. One behind - joining late,
            // reconnecting, resyncing - gets several, consecutive from what it has applied,
            // so it catches up at the rate it can replay rather than a datagram's worth a
            // tick: at sixteen seats a bundle holds three frames, and one a tick took ten
            // minutes to bring a joiner at minute twenty into step.
            let behind = self
                .frames
                .last()
                .map_or(0, |last| last.tick.saturating_sub(client.ack_through));
            let bundles = if behind > per_bundle as u64 {
                CATCH_UP_BUNDLES
            } else {
                1
            };
            // History is kept in tick order; find where the client is, not scan to it.
            let from = self.frames.partition_point(|frame| frame.tick < start);
            let pending: Vec<_> = self.frames[from..]
                .iter()
                .take(per_bundle * bundles)
                .cloned()
                .collect();
            for frames in pending.chunks(per_bundle) {
                let _ = self.send_to(
                    client.address,
                    &LanPacket::FrameBundle {
                        frames: frames.to_vec(),
                    },
                );
            }
        }
    }

    fn broadcast_lobby(&self) {
        let countdown_ticks = match self.session.phase {
            LanPhase::Countdown { remaining } => remaining,
            _ => 0,
        };
        let seats = self
            .session
            .seats
            .iter()
            .map(|seat| WireSeat {
                player: seat.player,
                team: seat.team,
                occupant: match seat.occupant {
                    LanSeatOccupant::Bot if self.config.fill_empty_seats => WireSeatOccupant::Bot,
                    LanSeatOccupant::Bot => WireSeatOccupant::Empty,
                    LanSeatOccupant::Human {
                        connected: false, ..
                    } => WireSeatOccupant::ReservedHuman,
                    LanSeatOccupant::Human {
                        account,
                        connected: true,
                        ..
                    } => {
                        if self
                            .clients
                            .values()
                            .any(|client| client.account == account && client.synchronizing)
                        {
                            WireSeatOccupant::SynchronizingHuman
                        } else {
                            WireSeatOccupant::Human
                        }
                    }
                },
                ready: seat.ready,
            })
            .collect();
        let architect_seats = self
            .session
            .architects
            .iter()
            .map(|seat| WireArchitectSeat {
                team: seat.team,
                occupant: self.wire_occupant(seat.occupant),
                ready: seat.ready,
            })
            .collect();
        // Retry personal assignment acknowledgement so a dropped Welcome cannot strand a role switch.
        for client in self.clients.values() {
            self.welcome(
                client.address,
                client.token,
                client.assignment,
                wire_phase(self.session.phase),
                self.match_state.as_ref().map_or(0, |game| game.tick),
            );
        }
        self.broadcast(&LanPacket::LobbySnapshot {
            session: self.session.id.0,
            match_number: self.session.match_number,
            server_tick: self.server_tick,
            phase: wire_phase(self.session.phase),
            countdown_ticks,
            ascent: self.config.ascent,
            fill_empty_seats: self.config.fill_empty_seats,
            seats,
            architect_seats,
        });
    }

    fn disconnect_timed_out_clients(&mut self) {
        let awaiting_launch = self.awaiting_launch_barrier();
        let timed_out = self
            .clients
            .values()
            .filter(|client| client.last_seen.elapsed() > CLIENT_TIMEOUT)
            .map(|client| (client.token, client.account))
            .collect::<Vec<_>>();
        let had_timeout = !timed_out.is_empty();
        for (token, account) in timed_out {
            if let Some(assignment) = self.session.disconnect(account, self.server_tick) {
                self.inputs.retain(|(seat, _), _| *seat != assignment);
            }
            if awaiting_launch && !self.config.fill_empty_seats {
                self.clients.remove(&token);
                self.release_account_seat(account);
            } else if let Some(client) = self.clients.get_mut(&token) {
                client.synchronizing = true;
                client.launch_ready_for = None;
                client.last_seen =
                    Instant::now() + Duration::from_secs(LAN_RECONNECT_GRACE_TICKS / SERVER_HZ);
            }
        }
        if had_timeout && awaiting_launch && !self.config.fill_empty_seats {
            self.abort_pending_launch();
        }
    }

    fn disconnect_token(&mut self, address: SocketAddr, token: u64) {
        let awaiting_launch = self.awaiting_launch_barrier();
        if self
            .clients
            .get(&token)
            .is_some_and(|client| client.address == address)
            && let Some(client) = self.clients.remove(&token)
        {
            self.inputs
                .retain(|(seat, _), _| *seat != client.assignment);
            self.session.disconnect(client.account, self.server_tick);
            self.release_account_seat(client.account);
            if awaiting_launch && !self.config.fill_empty_seats {
                self.abort_pending_launch();
            }
        }
        self.broadcast_lobby();
    }

    fn awaiting_launch_barrier(&self) -> bool {
        matches!(self.session.phase, LanPhase::InMatch)
            && self.match_state.is_some()
            && self.launch_started != Some(self.session.match_number)
    }

    fn wire_occupant(&self, occupant: LanSeatOccupant) -> WireSeatOccupant {
        match occupant {
            LanSeatOccupant::Bot if self.config.fill_empty_seats => WireSeatOccupant::Bot,
            LanSeatOccupant::Bot => WireSeatOccupant::Empty,
            LanSeatOccupant::Human {
                connected: false, ..
            } => WireSeatOccupant::ReservedHuman,
            LanSeatOccupant::Human { account, .. } => {
                if self
                    .clients
                    .values()
                    .any(|c| c.account == account && c.synchronizing)
                {
                    WireSeatOccupant::SynchronizingHuman
                } else {
                    WireSeatOccupant::Human
                }
            }
        }
    }
    fn release_account_seat(&mut self, account: AccountId) {
        self.session.release(account);
    }

    fn abort_pending_launch(&mut self) {
        if !self.awaiting_launch_barrier() {
            return;
        }
        self.session.phase = LanPhase::Lobby;
        self.session.clear_ready();
        for client in self.clients.values_mut() {
            client.ack_through = 0;
            client.synchronizing = false;
            client.launch_ready_for = None;
        }
        self.match_state = None;
        self.launch_config = None;
        self.launch_started = None;
        self.frames.clear();
        self.inputs.clear();
    }

    /// Validate a token/address pair, touch its heartbeat, and transparently reclaim
    /// a reserved seat after a transient timeout. In-match control stays with the bot
    /// until the client's authoritative-history acknowledgement catches up.
    fn validate_client(
        &mut self,
        address: SocketAddr,
        token: u64,
    ) -> Option<(AccountId, LanSeatId)> {
        let (account, player) = {
            let client = self.clients.get_mut(&token)?;
            if client.address != address
                || self.session.assignment(client.account) != Some(client.assignment)
            {
                return None;
            }
            client.last_seen = Instant::now();
            (client.account, client.assignment)
        };
        if self.session.reconnect(account, self.server_tick).is_some()
            && let Some(client) = self.clients.get_mut(&token)
        {
            client.ack_through = 0;
            client.synchronizing = matches!(self.session.phase, LanPhase::InMatch);
            client.launch_ready_for = None;
        }
        Some((account, player))
    }

    fn allocate_token(&mut self, account: AccountId, assignment: LanSeatId) -> u64 {
        self.token_cursor = self
            .token_cursor
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(17)
            ^ u64::from(account.0)
            ^ assignment.token_key();
        self.token_cursor | 1
    }

    fn welcome(
        &self,
        address: SocketAddr,
        token: u64,
        assignment: LanSeatId,
        phase: WirePhase,
        server_tick: u64,
    ) {
        let Some(team) = self.session.team_for(assignment) else {
            return;
        };
        let _ = self.send_to(
            address,
            &LanPacket::Welcome {
                session: self.session.id.0,
                resume_token: token,
                assignment,
                assignment_revision: self
                    .clients
                    .get(&token)
                    .map_or(1, |client| client.assignment_revision),
                team,
                phase,
                server_tick,
            },
        );
    }
    fn reject(&self, address: SocketAddr, reason: &str) {
        let _ = self.send_to(
            address,
            &LanPacket::Reject {
                reason: reason.to_string(),
            },
        );
    }
    fn broadcast(&self, packet: &LanPacket) {
        for client in self.clients.values() {
            let _ = self.send_to(client.address, packet);
        }
    }
    fn send_to(&self, address: SocketAddr, packet: &LanPacket) -> io::Result<()> {
        let bytes = packet
            .encode()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{error:?}")))?;
        self.socket.send_to(&bytes, address)?;
        Ok(())
    }
}

fn wire_phase(phase: LanPhase) -> WirePhase {
    match phase {
        LanPhase::Lobby => WirePhase::Lobby,
        LanPhase::Countdown { .. } => WirePhase::Countdown,
        LanPhase::InMatch => WirePhase::InMatch,
        LanPhase::PostMatch { .. } => WirePhase::PostMatch,
    }
}

pub struct ServerHandle {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<Result<(), String>>>,
}

impl ServerHandle {
    pub fn spawn(config: ServerConfig) -> Result<Self, String> {
        let server = AuthoritativeServer::bind(config)?;
        let address = server.local_addr().map_err(|error| error.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("observed-lan-server".to_string())
            .spawn(move || server.run(thread_stop))
            .map_err(|error| format!("spawn server thread: {error}"))?;
        Ok(Self {
            address,
            stop,
            join: Some(join),
        })
    }

    pub fn shutdown(&mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            join.join()
                .map_err(|_| "server thread panicked".to_string())??;
        }
        Ok(())
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observed_net::lan::{LanClient, WireSeatOccupant};

    #[test]
    fn cli_defaults_and_overrides_are_stable() {
        let config = ServerConfig::from_args([
            "observed_server".to_string(),
            "--bind".to_string(),
            "127.0.0.1:0".to_string(),
            "--name".to_string(),
            "Test Facility".to_string(),
            "--min-humans".to_string(),
            "3".to_string(),
            "--seed".to_string(),
            "0x2a".to_string(),
            "--no-discovery".to_string(),
        ])
        .expect("config");
        assert_eq!(config.bind, "127.0.0.1:0".parse().unwrap());
        assert_eq!(config.name, "Test Facility");
        assert_eq!(config.min_humans, 3);
        assert_eq!(config.base_seed, 42);
        assert!(!config.discovery);
    }

    #[test]
    fn real_udp_client_switches_team_and_receives_authoritative_frames() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().expect("loopback address"),
            discovery: false,
            match_config: HexMatchConfig::default(),
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("server binds");
        let hash = server.content.simulation_content_hash();
        let address = server.local_addr().expect("server address");
        let mut client = LanClient::connect(address, 77, None, None, hash).expect("client binds");

        drive_until(&mut server, &mut client, |client| client.token.is_some());
        assert_eq!(client.player, Some(PlayerId(0)));
        client.request_team(TeamId(1)).expect("request team");
        drive_until(&mut server, &mut client, |client| {
            client.team == Some(TeamId(1))
        });
        assert_eq!(client.player, Some(PlayerId(2)));

        client.set_ready(true).expect("ready");
        drive_until(&mut server, &mut client, |client| client.launch.is_some());
        assert_eq!(
            server.match_state().map(|game| game.tick),
            Some(0),
            "the descriptor must not authorize tick one"
        );
        let generation = client.launch.expect("launch descriptor").match_number;
        client
            .mark_launch_ready(generation)
            .expect("prepared client announces readiness");
        let mut received = Vec::new();
        for _ in 0..64 {
            server.fixed_tick().expect("server tick");
            client.poll();
            received.extend(client.take_ready_frames(observed_net::lan::FRAME_WINDOW));
            if !received.is_empty() {
                break;
            }
            thread::yield_now();
        }
        assert_eq!(received.first().map(|frame| frame.tick), Some(1));
        assert_eq!(server.match_state().map(|game| game.tick > 0), Some(true));

        let token = client.token.expect("resume token");
        server.poll_network();
        server
            .clients
            .get_mut(&token)
            .expect("connection")
            .last_seen = Instant::now() - CLIENT_TIMEOUT - Duration::from_millis(1);
        server.disconnect_timed_out_clients();
        assert!(server.session.seats[2].is_bot_controlled());
        let future_tick = server.match_state().expect("match").tick + 3;
        client
            .queue_input(
                future_tick,
                HexPlayerCommand::default(),
                WireSeatCommand::None,
            )
            .expect("resume heartbeat");
        server.fixed_tick().expect("reconnect tick");
        assert_eq!(
            server.session.seats[2].connected_human(),
            Some(AccountId(77))
        );
        assert!(server.clients[&token].synchronizing);

        client.request_resync().expect("request history replay");
        let mut replayed = Vec::new();
        for _ in 0..64 {
            server.fixed_tick().expect("server tick");
            client.poll();
            replayed.extend(client.take_ready_frames(observed_net::lan::FRAME_WINDOW));
            if !replayed.is_empty() {
                break;
            }
            thread::yield_now();
        }
        assert_eq!(replayed.first().map(|frame| frame.tick), Some(1));
    }

    /// A client that rebuilds the match - and, for Ascent, the rules - from the launch
    /// alone, as the game does, replays the server's frames digest for digest. This
    /// failed at tick 2 while the server stepped its own commands rather than the ones
    /// it put on the wire, which encoding rounds.
    fn replays_in_step(ascent: bool) {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().expect("loopback address"),
            discovery: false,
            match_config: HexMatchConfig::default(),
            ascent,
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("server binds");
        let content = Arc::clone(&server.content);
        let address = server.local_addr().expect("server address");
        let mut client =
            LanClient::connect(address, 78, None, None, content.simulation_content_hash())
                .expect("client binds");
        drive_until(&mut server, &mut client, |client| client.token.is_some());
        client.set_ready(true).expect("ready");
        drive_until(&mut server, &mut client, |client| client.launch.is_some());
        let launch = client.launch.expect("launch descriptor");
        assert_eq!(launch.ascent, ascent, "the launch says what rules it plays");
        assert_eq!(
            server
                .match_state()
                .is_some_and(|game| game.prison.is_some()),
            ascent,
            "and the server's match plays them"
        );

        let mut replica = HexWfcMatch::new_with_pins(
            launch.seed,
            launch.config,
            content,
            launch
                .ascent
                .then(|| observed_match::ascent::plan::opening_pins(launch.config.wfc))
                .flatten(),
        )
        .expect("the launch reconstructs");
        let seats = observed_match::ascent::facility::architect_seats(&replica, None);
        let seed = replica.seed;
        let mut rules = ascent
            .then(|| AscentRules::with_opening(&mut replica, seed, seats).expect("the same rules"));
        client
            .mark_launch_ready(launch.match_number)
            .expect("prepared client announces readiness");
        let mut replayed = 0;
        for _ in 0..4_000 {
            server.fixed_tick().expect("server tick");
            client.poll();
            for frame in client.take_ready_frames(observed_net::lan::FRAME_WINDOW) {
                let seats = InputFrame {
                    version: ASCENT_INPUT_VERSION,
                    tick: frame.tick,
                    commands: BTreeMap::new(),
                };
                match rules.as_mut() {
                    Some(rules) => {
                        let _ = rules.step(&mut replica, &frame.to_input_frame(), &seats);
                    }
                    None => {
                        replica.step(&frame.to_input_frame());
                    }
                }
                assert_eq!(
                    replica.snapshot().digest,
                    frame.digest,
                    "the replica parted from the server at tick {}",
                    frame.tick
                );
                replayed += 1;
            }
            if replayed >= 180 {
                break;
            }
            thread::yield_now();
        }
        assert!(
            replayed >= 180,
            "three seconds of frames replayed, got {replayed}"
        );
    }

    /// A client behind the live tick - joining late, reconnecting, resyncing - is streamed
    /// many bundles a tick, so it catches up as fast as it can replay. One a tick held a
    /// joiner to a datagram's worth of frames a tick: at sixteen seats, three.
    #[test]
    fn a_client_behind_is_streamed_many_bundles_a_tick() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().expect("loopback address"),
            discovery: false,
            match_config: HexMatchConfig::default(),
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("server binds");
        let hash = server.content.simulation_content_hash();
        let address = server.local_addr().expect("server address");
        let mut client = LanClient::connect(address, 79, None, None, hash).expect("client binds");
        drive_until(&mut server, &mut client, |client| client.token.is_some());
        client.set_ready(true).expect("ready");
        drive_until(&mut server, &mut client, |client| client.launch.is_some());
        let launch = client.launch.expect("launch descriptor");
        client
            .mark_launch_ready(launch.match_number)
            .expect("prepared client announces readiness");
        // The match runs on while this client applies nothing: it falls behind.
        for _ in 0..400 {
            server.fixed_tick().expect("server tick");
            client.poll();
            thread::yield_now();
        }
        let per_bundle = frames_per_bundle(server.session.seats.len());
        let buffered = client.take_ready_frames(usize::MAX).len();
        assert!(
            buffered >= per_bundle * CATCH_UP_BUNDLES,
            "a client behind was streamed {buffered} frames, a bundle being {per_bundle}"
        );
    }

    #[test]
    fn a_race_is_replayed_in_step_by_its_clients() {
        replays_in_step(false);
    }

    #[test]
    fn an_ascent_launch_is_replayed_in_step_by_a_client_building_the_same_rules() {
        replays_in_step(true);
    }

    #[test]
    fn authoritative_tick_one_waits_for_every_connected_human() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().expect("loopback address"),
            discovery: false,
            min_humans: 2,
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("server binds");
        let hash = server.content.simulation_content_hash();
        let address = server.local_addr().expect("server address");
        let mut first = LanClient::connect(address, 71, None, None, hash).expect("first binds");
        let mut second = LanClient::connect(address, 72, None, None, hash).expect("second binds");

        drive_pair_until(&mut server, &mut first, &mut second, |first, second| {
            first.token.is_some() && second.token.is_some()
        });
        first.set_ready(true).expect("first ready");
        second.set_ready(true).expect("second ready");
        drive_pair_until(&mut server, &mut first, &mut second, |first, second| {
            first.launch.is_some() && second.launch.is_some()
        });
        let generation = first.launch.expect("first launch").match_number;
        assert_eq!(
            second.launch.expect("second launch").match_number,
            generation
        );
        assert_eq!(server.match_state().map(|game| game.tick), Some(0));

        first.mark_launch_ready(generation).expect("first prepared");
        first
            .mark_launch_ready(generation)
            .expect("duplicate preparation is idempotent");
        for _ in 0..16 {
            server.fixed_tick().expect("server tick");
            first.poll();
            second.poll();
        }
        assert_eq!(server.match_state().map(|game| game.tick), Some(0));
        assert!(!first.launch_has_started(generation));

        second
            .mark_launch_ready(generation)
            .expect("second prepared");
        drive_pair_until(&mut server, &mut first, &mut second, |first, second| {
            first.launch_has_started(generation) && second.launch_has_started(generation)
        });
        assert!(server.match_state().is_some_and(|game| game.tick >= 1));
    }

    #[test]
    fn humans_only_roster_exposes_empty_seats_and_aborts_if_a_loader_times_out() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().expect("loopback address"),
            discovery: false,
            roster: LanRoster::co_op(2),
            min_humans: 1,
            fill_empty_seats: false,
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("server binds");
        assert_eq!(server.session.min_humans, 2);
        let hash = server.content.simulation_content_hash();
        let address = server.local_addr().expect("server address");
        let mut first = LanClient::connect(address, 81, None, None, hash).expect("first binds");
        drive_until(&mut server, &mut first, |client| client.lobby.is_some());
        let seats = &first.lobby.as_ref().expect("roster").seats;
        assert_eq!(seats.len(), 2);
        assert_eq!(seats[1].occupant, WireSeatOccupant::Empty);

        first.set_ready(true).expect("first ready");
        for _ in 0..observed_progression::session::lan::LAN_COUNTDOWN_TICKS + 5 {
            server.fixed_tick().expect("server tick");
            first.poll();
        }
        assert!(matches!(server.session.phase, LanPhase::Lobby));

        let mut second = LanClient::connect(address, 82, None, None, hash).expect("second binds");
        drive_pair_until(&mut server, &mut first, &mut second, |first, second| {
            first.token.is_some() && second.token.is_some()
        });
        second.set_ready(true).expect("second ready");
        drive_pair_until(&mut server, &mut first, &mut second, |first, second| {
            first.launch.is_some() && second.launch.is_some()
        });
        let first_generation = first.launch.expect("launch").match_number;
        first
            .mark_launch_ready(first_generation)
            .expect("first prepared");

        let second_token = second.token.expect("second token");
        server
            .clients
            .get_mut(&second_token)
            .expect("second connection")
            .last_seen = Instant::now() - CLIENT_TIMEOUT - Duration::from_millis(1);
        server.disconnect_timed_out_clients();
        assert!(matches!(server.session.phase, LanPhase::Lobby));
        assert!(server.match_state().is_none());
        assert_eq!(
            server.session.seats[1].occupant,
            LanSeatOccupant::Bot,
            "the timed-out human-only seat is immediately available"
        );
    }

    #[test]
    fn ascent_rejects_four_observers_before_loading_content() {
        let config = ServerConfig {
            ascent: true,
            roster: LanRoster::co_op(4),
            tile_dir: PathBuf::from("not-a-catalog"),
            ..ServerConfig::default()
        };
        let error = AuthoritativeServer::bind(config)
            .err()
            .expect("four Observers must be rejected");
        assert!(error.contains("1-3 Observer"));
    }

    #[test]
    fn three_observer_lan_launch_freezes_each_look_across_reconnect() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            discovery: false,
            ascent: true,
            roster: LanRoster::co_op(3),
            base_seed: 0xF011_FAC1_1177,
            min_humans: 2,
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).expect("canonical server");
        let address = server.local_addr().unwrap();
        let hash = server.content.simulation_content_hash();
        let amber = CosmeticLook {
            color: 1,
            trail: 5,
            badge: 8,
        };
        let cobalt = CosmeticLook {
            color: 2,
            trail: 6,
            badge: 9,
        };
        let mut first =
            LanClient::connect_with_appearance(address, 901, None, None, hash, amber).unwrap();
        let mut second =
            LanClient::connect_with_appearance(address, 902, None, None, hash, cobalt).unwrap();
        drive_pair_until(&mut server, &mut first, &mut second, |a, b| {
            a.token.is_some() && b.token.is_some()
        });
        first.set_ready(true).unwrap();
        second.set_ready(true).unwrap();
        drive_pair_until(&mut server, &mut first, &mut second, |a, b| {
            a.launch.is_some() && b.launch.is_some()
        });
        let a = first.player.unwrap();
        let b = second.player.unwrap();
        assert_eq!(first.appearances[a.index()], amber);
        assert_eq!(first.appearances[b.index()], cobalt);
        assert_eq!(first.appearances, second.appearances);
        assert_eq!(first.appearances.len(), 3);
        assert!(!first.is_architect());
        assert_eq!(
            server.match_state().unwrap().players.len(),
            3,
            "the Architect adds no fourth body"
        );
        assert_eq!(server.ascent.as_ref().unwrap().rules().observers.len(), 3);
        let lobby = first.lobby.as_ref().unwrap();
        assert!(lobby.ascent && lobby.fill_empty_seats);
        let token = first.token.unwrap();
        drop(first);
        server.clients.get_mut(&token).unwrap().last_seen = Instant::now() - Duration::from_secs(3);
        server.disconnect_timed_out_clients();
        let mut resumed =
            LanClient::connect_with_appearance(address, 901, None, Some(token), hash, cobalt)
                .unwrap();
        drive_pair_until(&mut server, &mut resumed, &mut second, |a, _| {
            a.launch.is_some()
        });
        assert_eq!(
            resumed.appearances[a.index()],
            amber,
            "reconnect cannot rewrite this launch's look"
        );
        assert_eq!(
            server.clients[&token].appearance, cobalt,
            "new choice is retained for the next match"
        );
        resumed
            .mark_launch_ready(resumed.launch.unwrap().match_number)
            .unwrap();
        second
            .mark_launch_ready(second.launch.unwrap().match_number)
            .unwrap();
        drive_pair_until(&mut server, &mut resumed, &mut second, |a, b| {
            a.launch_has_started(a.launch.unwrap().match_number)
                && b.launch_has_started(b.launch.unwrap().match_number)
        });
    }

    #[test]
    fn independent_architect_and_three_observers_launch_reconnect_and_keep_separate_inputs() {
        let config = ServerConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            discovery: false,
            ascent: true,
            roster: LanRoster::co_op(3),
            min_humans: 4,
            fill_empty_seats: false,
            base_seed: 0xF011_FAC1_1177,
            ..ServerConfig::default()
        };
        let mut server = AuthoritativeServer::bind(config).unwrap();
        let address = server.local_addr().unwrap();
        let hash = server.content.simulation_content_hash();
        let mut peers = vec![
            LanClient::connect_with_role(
                address,
                920,
                None,
                None,
                hash,
                CosmeticLook::default(),
                LanRole::Architect,
            )
            .unwrap(),
        ];
        for account in 921..924 {
            peers.push(LanClient::connect(address, account, None, None, hash).unwrap());
        }
        drive_group_until(&mut server, &mut peers, |peers| {
            peers.iter().all(|c| c.token.is_some() && c.lobby.is_some())
        });
        assert!(peers[0].is_architect());
        assert_eq!(peers[0].player, None);
        let bodies: std::collections::BTreeSet<_> =
            peers[1..].iter().map(|c| c.player.unwrap()).collect();
        assert_eq!(
            bodies,
            [PlayerId(0), PlayerId(1), PlayerId(2)]
                .into_iter()
                .collect()
        );
        assert_eq!(
            (server.session.human_count(), server.session.capacity()),
            (4, 4)
        );
        assert_eq!(peers[0].lobby.as_ref().unwrap().architect_seats.len(), 1);
        for peer in &peers {
            peer.set_ready(true).unwrap();
        }
        drive_group_until(&mut server, &mut peers, |peers| {
            peers.iter().all(|c| c.launch.is_some())
        });
        let launch = peers[0].launch.unwrap();
        assert!(launch.human_architect(TeamId(0)));
        assert_eq!(server.match_state().unwrap().players.len(), 3);
        for peer in &mut peers[1..] {
            peer.mark_launch_ready(launch.match_number).unwrap();
        }
        for _ in 0..30 {
            server.fixed_tick().unwrap();
            for peer in &mut peers {
                peer.poll();
            }
        }
        assert_eq!(
            server.match_state().unwrap().tick,
            0,
            "desk preparation participates in the barrier"
        );
        peers[0].mark_launch_ready(launch.match_number).unwrap();
        drive_group_until(&mut server, &mut peers, |peers| {
            peers
                .iter()
                .all(|c| c.launch_has_started(launch.match_number))
        });
        let tick = server.match_state().unwrap().tick + 1;
        let mut moving = HexPlayerCommand::default();
        moving.intent.movement.x = 1.0;
        peers[0]
            .queue_input(tick, moving, WireSeatCommand::Requisition)
            .unwrap();
        for peer in &mut peers[1..] {
            peer.queue_input(tick, HexPlayerCommand::default(), WireSeatCommand::None)
                .unwrap();
        }
        server.poll_network();
        server.fixed_tick().unwrap();
        let frame = server.frames.last().unwrap();
        assert_eq!(frame.commands.len(), 3);
        assert!(
            frame
                .commands
                .iter()
                .all(|c| c.intent.movement_x == 0 && c.intent.movement_y == 0),
            "desk movement cannot hijack an Observer"
        );
        assert_eq!(
            frame.architects,
            vec![(TeamId(0), WireSeatCommand::Requisition)]
        );
        let token = peers[0].token.unwrap();
        drop(peers.remove(0));
        server.clients.get_mut(&token).unwrap().last_seen = Instant::now() - Duration::from_secs(3);
        server.disconnect_timed_out_clients();
        server.fixed_tick().unwrap();
        assert!(server.frames.last().unwrap().architects.is_empty());
        let rules_seat = observed_match::ascent::facility::architect_seat(TeamId(0));
        assert!(server.ascent.as_ref().unwrap().session().seats()[&rules_seat].bot);
        let mut resumed = LanClient::connect_with_role(
            address,
            920,
            None,
            Some(token),
            hash,
            CosmeticLook::default(),
            LanRole::Architect,
        )
        .unwrap();
        for _ in 0..1000 {
            server.poll_network();
            server.broadcast_frame_windows();
            resumed.poll();
            if resumed.launch.is_some() {
                resumed.mark_launch_ready(launch.match_number).unwrap();
                resumed.take_ready_frames(observed_net::lan::FRAME_WINDOW);
            }
            server.poll_network();
            if server.human_controls(LanSeatId::Architect(TeamId(0))) {
                break;
            }
        }
        assert_eq!(resumed.assignment, Some(LanSeatId::Architect(TeamId(0))));
        assert_eq!(resumed.player, None);
        assert_eq!(resumed.launch, Some(launch));
        assert!(server.human_controls(LanSeatId::Architect(TeamId(0))));
        server.fixed_tick().unwrap();
        assert!(!server.ascent.as_ref().unwrap().session().seats()[&rules_seat].bot);
        assert_eq!(server.match_state().unwrap().players.len(), 3);
        server.clients.get_mut(&token).unwrap().last_seen = Instant::now() - Duration::from_secs(3);
        server.disconnect_timed_out_clients();
        server.server_tick += LAN_RECONNECT_GRACE_TICKS + 1;
        server.fixed_tick().unwrap();
        assert!(
            !server.clients.contains_key(&token),
            "expired ownership retires its token"
        );
    }

    fn drive_group_until(
        server: &mut AuthoritativeServer,
        peers: &mut [LanClient],
        ready: impl Fn(&[LanClient]) -> bool,
    ) {
        for _ in 0..20_000 {
            server.fixed_tick().unwrap();
            for peer in peers.iter_mut() {
                peer.poll();
            }
            if ready(peers) {
                return;
            }
            thread::yield_now();
        }
        panic!("group transport condition was not reached");
    }

    fn drive_until(
        server: &mut AuthoritativeServer,
        client: &mut LanClient,
        condition: impl Fn(&LanClient) -> bool,
    ) {
        for _ in 0..512 {
            server.fixed_tick().expect("server tick");
            client.poll();
            if condition(client) {
                return;
            }
            thread::yield_now();
        }
        panic!("loopback condition was not reached");
    }

    fn drive_pair_until(
        server: &mut AuthoritativeServer,
        first: &mut LanClient,
        second: &mut LanClient,
        condition: impl Fn(&LanClient, &LanClient) -> bool,
    ) {
        for _ in 0..768 {
            server.fixed_tick().expect("server tick");
            first.poll();
            second.poll();
            if condition(first, second) {
                return;
            }
            thread::yield_now();
        }
        panic!(
            "loopback pair condition was not reached: server={:?}, first=({:?}, {:?}, {:?}), second=({:?}, {:?}, {:?})",
            server.session.phase,
            first.token,
            first.launch,
            first.rejection,
            second.token,
            second.launch,
            second.rejection
        );
    }
}

//! Deterministic match layer over the hex facility: players on Rapier bodies,
//! physical stair/ramp walking, threshold-keyed door states, and the
//! observation frames that pin them — everything Phase 95's game shell drives.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::Vec3;
use observed_authoring::{RoomPrototype, TilePrototype};
use observed_core::{CorridorId, PlayerId, RoomId, TeamId};
use observed_facility::hex_wfc::{
    HexCompositionProfile, HexObservationFrame, HexRelayoutCandidate, HexRelayoutDelta,
    HexRelayoutWork, HexRoomQuotas, HexThresholdKey, HexWfcConfig, HexWfcError, HexWfcWorld,
    blueprint_for_role,
};
use observed_hex::{HexCoord, HexFace, hex_origin};
use observed_traversal::{FpsBody, FpsConfig, rapier_controller::RapierTraversalScene};

use super::content::HexMatchContent;
use player_input::PlayerIntent;

use super::geometry::{HexGeometryError, HexWfcGeometrySnapshot};

mod bot;
mod directed;
mod doors;
mod sensors;
pub use directed::HexDirectedError;
pub use doors::{DOOR_HALF_WIDTH, DOOR_HEIGHT, DOOR_REACH, HexDoor, door_pose};
pub use sensors::{SENSOR_HANG, SENSOR_REACH};
mod equipment;
mod guardian;
mod interaction;
mod kinetic;
mod knowledge;
pub mod prison;
pub use interaction::{HexInteraction, HexInteractionAction};
mod ceilings;
mod targeting;
pub use targeting::AimCandidate;
mod movement;
mod mutation;
mod mutation_profile;
mod objectives;
mod pad;
#[cfg(test)]
mod pad_tests;
mod released;
mod sight;
mod snapshot;
#[cfg(test)]
mod tests;

pub use bot::HexBotDriver;
pub use equipment::{HexAnchorSite, HexDeployedLantern, HexLanternCache, HexLanternState};
pub use guardian::{
    HexGuardianState, HexGuardianStatus, MAJOR_HALF_HEIGHT, MAJOR_MODEL_SCALE, MAJOR_RADIUS,
};
pub use kinetic::{
    HexKillingPush, HexKineticTarget, HexKineticVerb, KINETIC_COOLDOWN_TICKS, KINETIC_PULL_SPEED,
    KINETIC_PUSH_SPEED, KINETIC_REACH, KINETIC_STAGGER_FRICTION, KINETIC_STAGGER_TICKS,
    PLUMB_COOLDOWN_TICKS, PLUMB_TICKS,
};
pub use knowledge::{HexMapCellKnowledge, HexMapDiscovery, HexPlayerMapKnowledge};
pub use objectives::{DUAL_STATION_HOLD_TICKS, HexObjectiveState, KEYSTONES_REQUIRED};
pub use pad::{HexDeployedPad, HexPadState, PAD_CONTACT_RADIUS, PAD_REARM_TICKS, PADS_PER_PLAYER};
pub use released::{
    HexMinorState, HexReleasedGuardian, HexReleasedKind, MINOR_BREAKING_DROP, MINOR_SIGHT_STEPS,
};
pub use sight::{HexSight, SIGHT_REACH, SIGHT_REFRESH_TICKS};
pub use snapshot::{HexMapCellSnapshot, HexMatchSnapshot, HexPlayerSnapshot, HexTeamSnapshot};

pub(super) const FIXED_DT: f32 = 1.0 / 60.0;
/// Height of the authored floor surface above a cell's level origin.
///
/// Tile intake is standardized at 16 TrenchBroom units per metre and every
/// production cell uses an 8-unit floor slab. Spawn, recovery, and scripted
/// traversal must all agree on this surface or a capsule starts half embedded
/// in collision.
pub(super) use observed_hex::FLOOR_SLAB_TOP;
/// Bumped to 6 when `deploy_pad` joined [`HexActionButtons`], to 7 when the kinetic
/// tool's push and pull did, and to 8 when the plumb's aim joined [`HexPlayerCommand`]. The handshake compares this, so a peer built before a
/// button is refused outright rather than connecting and then disagreeing about a bit
/// it never sends.
// Version 10 adds district doorway clearances and correct stamped-room material ownership.
// Version 11 adds descending enclosure-ceiling passage; 12 preserves ramp surface speed.
// Version 13 gives majors continuous collision-resolved movement and one visible sight pose.
// Version 14: an anchored lantern freezes a major it can see in any direction, not one
// standing in its room.
pub const HEX_INPUT_VERSION: u16 = 14;

/// Most players one match may hold. Agrees with `observed_net::lan::MAX_SEATS`
/// and `observed_progression::session::lan::LAN_MAX_SEATS`; a mismatch shows up
/// as a lobby that fills and a match that then refuses to start.
pub const MAX_ROSTER: u8 = 16;

/// Ticks of forewarning between a [`HexMatchEventKind::MutationWarning`] and the
/// deterministic commit tick, so observation has a window to pin structure. Mirrors
/// the square lattice's `MUTATION_WARNING_TICKS`.
pub(super) const MUTATION_WARNING_TICKS: u64 = 120;
/// Deterministic local-breath interval range (8--12 seconds at 60 Hz).
pub(super) const MIN_MUTATION_TICKS: u64 = 480;
pub(crate) const MAX_MUTATION_TICKS: u64 = 720;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HexActionButtons {
    pub interact: bool,
    pub deploy_lantern: bool,
    pub recover_lantern: bool,
    /// Place a teleport plate underfoot. There is no matching "activate": a pad
    /// fires on contact, so the only button it needs is the one that puts it
    /// down. See [`pad`].
    pub deploy_pad: bool,
    /// Push with the kinetic tool: shove the minor in the crosshair away (`kinetic`).
    pub kinetic_push: bool,
    /// Pull with the kinetic tool: draw the minor in the crosshair back.
    pub kinetic_pull: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HexPlayerCommand {
    pub intent: PlayerIntent,
    pub actions: HexActionButtons,
    /// Plumb the minor in the crosshair, armed this way (`kinetic::plumb`). Arming is the
    /// player's own business until a plumb is fired: only the aim travels.
    pub plumb: Option<HexPlumbAim>,
}

/// Which way a plumb is armed, relative to the way the body faces, in whole degrees: up
/// positive, and right of the facing positive. Whole degrees so it travels in three bytes
/// and every peer turns the same aim into the same direction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HexPlumbAim {
    /// -90 to 90.
    pub pitch: i8,
    /// -180 to 180.
    pub yaw: i16,
}

impl HexPlumbAim {
    /// The aim nearest `pitch` and `yaw`, radians.
    #[must_use]
    pub fn from_radians(pitch: f32, yaw: f32) -> Self {
        let yaw = (yaw.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        Self {
            pitch: pitch.to_degrees().round().clamp(-90.0, 90.0) as i8,
            yaw: yaw.round() as i16,
        }
    }

    /// Its direction in the facing: `-Z` ahead, `+Y` up, `+X` right.
    #[must_use]
    pub fn in_facing(self) -> Vec3 {
        let (sin_pitch, cos_pitch) = f32::from(self.pitch).to_radians().sin_cos();
        let (sin_yaw, cos_yaw) = f32::from(self.yaw).to_radians().sin_cos();
        Vec3::new(cos_pitch * sin_yaw, sin_pitch, -cos_pitch * cos_yaw)
    }

    /// Its direction in the world, for a body facing `yaw` (radians, the body's own).
    #[must_use]
    pub fn in_world(self, yaw: f32) -> Vec3 {
        glam::Quat::from_rotation_y(-yaw) * self.in_facing()
    }
}

/// One simulation input frame: sanitized commands keyed by stable player ID.
#[derive(Clone, Debug, PartialEq)]
pub struct HexInputFrame {
    pub version: u16,
    pub tick: u64,
    pub commands: BTreeMap<PlayerId, HexPlayerCommand>,
}

impl Default for HexInputFrame {
    fn default() -> Self {
        Self {
            version: HEX_INPUT_VERSION,
            tick: 0,
            commands: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HexMatchStatus {
    Running,
    Finished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HexMatchEventKind {
    PlayerEscaped,
    /// A body left the world volume (NaN or below the arena floor) and was
    /// deterministically reset to its logical cell anchor. Ordinary drops —
    /// including full 8 m stairwell/ramp falls — are survivable-by-design and do
    /// not raise this.
    PlayerRecovered,
    /// A deterministic relayout warning fired: unobserved structure has begun to
    /// breathe and will re-collapse at the scheduled commit tick unless pinned.
    MutationWarning,
    /// A relayout re-collapse committed: `facility.generation` incremented and
    /// unobserved cells mutated. Presentation re-snapshots geometry on this.
    MutationCommitted,
    /// The relayout stream advanced but solved back to identical structure.
    /// This is neither a mutation nor an observation hold.
    MutationNoChange,
    /// A pending relayout was rejected — observation held the structure, the
    /// re-collapse failed, or the candidate no longer projected.
    MutationCancelled,
    LanternCacheCollected,
    KeystoneCollected,
    DualStationProgress,
    DualStationCompleted,
    MonitorSurveyed,
    ExitDenied,
    AnchorDeployed,
    AnchorRecovered,
    /// A teleport plate was set down.
    PadDeployed,
    /// A body stood on one plate and was moved to its team's other plate.
    PadTraversed,
    GuardianCatch,
    /// A Guardian was released into the facility after the match began, at `cell`.
    GuardianReleased,
    /// A released Guardian fell out of the facility, over `cell`, and is gone.
    GuardianLost,
    /// A caught body woke in its team's prison maze.
    PlayerJailed,
    /// A jailed body walked out of the maze into the prison lobby.
    PlayerReleased,
    /// A teammate held the prison lobby and brought this jailed body out into it. One
    /// event for each body freed.
    Jailbreak,
    /// A body fell out of the facility into true void and has left first-person play.
    PlayerLost,
    /// `player`'s kinetic tool pushed a minor, standing in `cell`, away.
    KineticPush,
    /// `player`'s kinetic tool pulled a minor, standing in `cell`, back.
    KineticPull,
    /// `player`'s kinetic tool plumbed a minor standing in `cell`: it falls the armed way.
    KineticPlumb,
    MatchFinished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexMatchEvent {
    pub tick: u64,
    pub kind: HexMatchEventKind,
    pub player: Option<PlayerId>,
    pub cell: Option<HexCoord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HexPlayerState {
    pub id: PlayerId,
    pub team: TeamId,
    pub cell: HexCoord,
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub escaped: bool,
    /// Which space the body is in. Outside the facility, `cell` and `position` are in
    /// that space's own lattice.
    pub place: HexBodyPlace,
}

impl HexPlayerState {
    /// Whether the body is walking the facility: not escaped, jailed or lost. Everything
    /// that sees, is seen, collects, deploys or is hunted asks this.
    #[must_use]
    pub fn in_facility(&self) -> bool {
        !self.escaped && self.place == HexBodyPlace::Facility
    }
}

/// Where a body is. Only a match that sends catches to prison
/// ([`HexWfcMatch::send_catches_to_prison`]) ever has a body anywhere but the facility.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum HexBodyPlace {
    #[default]
    Facility,
    /// In its team's prison maze (`prison::HexPrisonMaze`).
    Prison,
    /// Fell out of the facility into true void. It does not come back.
    Void,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HexTeamState {
    pub id: TeamId,
    pub members: Vec<PlayerId>,
    pub escaped: bool,
    pub finish_tick: Option<u64>,
    pub objectives: HexTeamObjectiveState,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HexTeamObjectiveState {
    pub keystones: u8,
    pub dual_station_ticks: u16,
    pub dual_station_complete: bool,
    pub dual_station_room: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexMatchConfig {
    pub teams: u8,
    pub members_per_team: u8,
    /// Whether the Guardian hunts. Off, it is still constructed and still
    /// snapshotted — so the digest keeps its shape and a co-op lobby and a
    /// versus lobby stay wire-compatible — but it does not move and applies no
    /// pressure. A match without a Guardian is an exploration mode, which is
    /// what co-op with the bots off amounts to.
    pub guardian: bool,
    pub wfc: HexWfcConfig,
}

impl Default for HexMatchConfig {
    fn default() -> Self {
        Self {
            teams: 2,
            members_per_team: 2,
            guardian: true,
            wfc: HexWfcConfig {
                levels: 4,
                ..HexWfcConfig::default()
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HexMatchError {
    InvalidRoster,
    BlockedSpawn(PlayerId),
    Facility(HexWfcError),
    Geometry(HexGeometryError),
    /// An Ascent's opening would clear floor one and leave its stair no way to the summit
    /// (`ascent::plan::solve_opening`).
    OpeningCutOff,
}

impl From<HexWfcError> for HexMatchError {
    fn from(value: HexWfcError) -> Self {
        Self::Facility(value)
    }
}

impl From<HexGeometryError> for HexMatchError {
    fn from(value: HexGeometryError) -> Self {
        Self::Geometry(value)
    }
}

/// The live state of one named blueprint door port. `key` is the stable
/// threshold identity that observation frames pin; `open` is driven entirely
/// by the facility's solved ports (boundary-stamped ports stay sealed).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexDoorState {
    pub key: HexThresholdKey,
    pub room: RoomId,
    pub room_cell: HexCoord,
    pub face: HexFace,
    /// The corridor attached through this port, when open and hall-adjacent.
    pub corridor: Option<CorridorId>,
    pub open: bool,
}

/// Deterministic fixed-step hex match: same inputs, same snapshots, headless
/// or interactive.
#[cfg_attr(feature = "bevy", derive(bevy::prelude::Resource))]
#[derive(Clone, Debug)]
pub struct HexWfcMatch {
    pub seed: u64,
    /// Canonical authored simulation-content identity supplied by the host
    /// before tick zero. Snapshots/replays carry it so peers cannot silently
    /// simulate different collision catalogues with identical input frames.
    pub simulation_content_hash: [u8; 32],
    pub tick: u64,
    pub facility: HexWfcWorld,
    pub geometry: HexWfcGeometrySnapshot,
    pub players: BTreeMap<PlayerId, HexPlayerState>,
    pub teams: BTreeMap<TeamId, HexTeamState>,
    pub lanterns: HexLanternState,
    pub pads: HexPadState,
    pub guardian: HexGuardianState,
    /// Guardians released after tick zero, under the rules' ids for them.
    pub released: BTreeMap<u16, HexReleasedGuardian>,
    pub objectives: HexObjectiveState,
    /// Whether the Guardian hunts this match. See `HexMatchConfig::guardian`.
    pub(super) guardian_active: bool,
    pub map_knowledge: BTreeMap<TeamId, HexPlayerMapKnowledge>,
    pub status: HexMatchStatus,
    pub escape_order: Vec<TeamId>,
    pub player_escape_order: Vec<PlayerId>,
    pub recent_events: Vec<HexMatchEvent>,
    /// Accepted bounded relayout from the current step, if any. Presentation
    /// and map-knowledge consumers can update exact cells without inferring a
    /// global rebuild from `facility.generation`.
    pub last_relayout_delta: Option<HexRelayoutDelta>,
    /// Actual projection owners and neighbours touched this tick, including whole rooms.
    pub last_geometry_cells: BTreeSet<HexCoord>,
    mutation_profile: mutation_profile::MutationProfile,
    /// The latest simulation-frame observation projection (occupied cells and
    /// the looked-at blueprint thresholds). Relayout directors consume this to
    /// pin geometry exactly as on the square lattice.
    pub observation: HexObservationFrame,
    pub(super) bodies: BTreeMap<PlayerId, FpsBody>,
    pub(super) physics: RapierTraversalScene,
    /// Consecutive ticks each non-escaped player's body has failed to make net
    /// progress (wedged against geometry). The objective bot reads this to
    /// trigger a sideways unstick sweep; real net motion resets it. Measured
    /// against [`Self::progress_anchor`] so a body jittering
    /// in place still counts as stuck.
    ///
    /// Compatibility seam: unlike route selection and traversal leases, this
    /// watch is still updated by the authoritative movement step. Snapshots
    /// allowlist their fields and omit both maps, so replay/digest identity is
    /// unchanged; moving the watch beside [`HexBotDriver`] is the next derived-
    /// state extraction and is intentionally outside this focused packet.
    pub(super) stuck_ticks: BTreeMap<PlayerId, u16>,
    /// The last position from which a player made clear net progress; the
    /// reference the stuck tracker measures displacement against.
    pub(super) progress_anchor: BTreeMap<PlayerId, Vec3>,
    /// Consecutive ticks each player has stood outside every built cell: on a roof,
    /// after a fall from an open edge. Omitted from snapshots for the same reason as
    /// [`Self::stuck_ticks`]; it only ever counts toward a recovery.
    pub(super) stranded_ticks: BTreeMap<PlayerId, u16>,
    roof_passages: ceilings::RoofPassages,
    /// Ticks before each body's kinetic tool fires again; absent is ready. Omitted from
    /// snapshots like [`Self::stuck_ticks`]: late joiners replay from tick one.
    pub(super) kinetic_cooldowns: BTreeMap<PlayerId, u8>,
    /// Doors an Architect has deployed on thresholds, open or closed (`doors`). Empty in a
    /// match without Architects. Omitted from snapshots: they follow the rules, which a
    /// late joiner replays.
    pub(super) doors: BTreeMap<(HexCoord, HexFace), doors::HexDoor>,
    /// Floors without power, as the Ascent rules last said (`set_dark_floors`): a plate on
    /// one, or linked to one, carries nobody. Empty in a match without the rules. Omitted
    /// from snapshots for the same reason as the doors.
    pub(super) dark_floors: BTreeSet<u8>,
    /// What each body walking the facility sees (`sight`), refreshed on a fixed cadence.
    /// Derived from positions and colliders, so snapshots leave it out.
    pub(super) sight: BTreeMap<PlayerId, sight::HexSight>,
    /// The next collider id a deployed door takes.
    pub(super) next_door_collider: u32,
    /// Where the Rogue has sent the major Guardians (`direct_guardians`), which follow
    /// the rules like the doors and are omitted from snapshots the same way.
    pub(super) guardian_directive: Option<HexCoord>,
    /// The Rogue's sensors, where they hang (`sensors`); they follow the rules like the
    /// doors, and are omitted from snapshots the same way.
    pub(super) sensors: sensors::HexSensors,
    /// Immutable content retained so relayout uses the same catalog,
    /// composition, movement profile, and network identity as initial solve.
    pub(super) content: Arc<HexMatchContent>,
    /// In-flight observation-safe relayout, if any. `None` between cycles.
    pub(super) pending_relayout: Option<PendingRelayout>,
    /// The deterministic tick at which the next relayout commits. The paired
    /// warning fires [`MUTATION_WARNING_TICKS`] earlier.
    pub(super) next_mutation_tick: u64,
    /// The facility changes only when told to (`apply_directed_change`), never on the
    /// director's schedule. Set before tick zero by an Architect-driven match.
    pub(super) directed: bool,
    /// The prison a catch sends a body to, when this match has one.
    pub prison: Option<prison::HexPrison>,
    /// Route cost from spawn to exit, the denominator [`Self::lantern_proximity`]
    /// normalises against.
    ///
    /// Derived, not authoritative: a pure function of `facility`, cleared wherever the
    /// facility changes and computed on first use. Cached because presentation calls
    /// `lantern_proximity` every frame, per lantern, and this term is identical for all of
    /// them — recomputing a facility-wide A* per call was the cost that survived the
    /// bounding pass. Lazy because the commit tick is the match's busiest, and this 2 ms
    /// search has no reader in the simulation (`docs/evidence/rewrite_hitch_2026_10_09`).
    /// Excluded from [`HexMatchSnapshot`], which allowlists its fields, so it cannot
    /// affect the digest.
    pub(super) spawn_to_exit_cost: std::sync::OnceLock<u32>,
}

/// The two phases of one relayout cycle: an incremental solve, then a solved
/// candidate awaiting its commit tick. Mirrors the square `PendingRelayout`.
#[derive(Clone, Debug)]
pub(super) enum PendingRelayout {
    Solving(HexRelayoutWork),
    Ready(HexRelayoutCandidate),
}

impl HexWfcMatch {
    pub fn new(
        seed: u64,
        config: HexMatchConfig,
        prototypes: &[TilePrototype],
    ) -> Result<Self, HexMatchError> {
        Self::new_with_rooms(seed, config, prototypes, &[])
    }

    pub fn new_with_rooms(
        seed: u64,
        config: HexMatchConfig,
        prototypes: &[TilePrototype],
        room_prototypes: &[RoomPrototype],
    ) -> Result<Self, HexMatchError> {
        Self::new_with_profile(
            seed,
            config,
            prototypes,
            room_prototypes,
            &HexCompositionProfile::baseline(),
        )
    }

    /// Build a match under an authored composition profile.
    ///
    /// The profile is content, hashed alongside the tile catalog into the
    /// simulation content hash, so every peer in a session solves the same
    /// facility. A baseline profile is byte-identical to [`Self::new_with_rooms`].
    pub fn new_with_profile(
        seed: u64,
        config: HexMatchConfig,
        prototypes: &[TilePrototype],
        room_prototypes: &[RoomPrototype],
        composition: &HexCompositionProfile,
    ) -> Result<Self, HexMatchError> {
        Self::new_with_content(
            seed,
            config,
            Arc::new(HexMatchContent::compatibility(
                prototypes,
                room_prototypes,
                composition,
            )),
        )
    }

    /// Build a match from one immutable, host-loaded content value.
    pub fn new_with_content(
        seed: u64,
        config: HexMatchConfig,
        content: Arc<HexMatchContent>,
    ) -> Result<Self, HexMatchError> {
        Self::new_with_pins(seed, config, content, None)
    }

    /// [`Self::new_with_content`], the solve also honouring `pins`: an Ascent match's
    /// opening pins its floor-one stair to the centre (`ascent::plan::opening_pins`). Pins
    /// change the layout a seed solves to, so every peer of a match passes the same ones.
    pub fn new_with_pins(
        seed: u64,
        config: HexMatchConfig,
        content: Arc<HexMatchContent>,
        pins: Option<observed_facility::hex_wfc::PinSet>,
    ) -> Result<Self, HexMatchError> {
        let player_count = config.teams.saturating_mul(config.members_per_team);
        // Sixteen, matching `observed_net::lan::MAX_SEATS`. The old ceiling of 8
        // was below what the wire could carry once frames stopped being a fixed
        // four commands, and a simulation that refuses a roster the transport
        // accepts fails at match start rather than at configuration time.
        if config.teams == 0
            || config.members_per_team == 0
            || player_count == 0
            || player_count > MAX_ROSTER
        {
            return Err(HexMatchError::InvalidRoster);
        }
        let production_scale =
            config.wfc.cols >= 28 && config.wfc.rows >= 20 && config.wfc.levels >= 10;
        let quotas = production_scale.then(|| HexRoomQuotas::for_team_count(config.teams));
        let pinned = pins.map(|pins| {
            let mut profile = content.composition().clone();
            profile.pin_sets.push(pins);
            profile
        });
        let profile = pinned.as_ref().unwrap_or_else(|| content.composition());
        let mut facility = HexWfcWorld::generate_with_profile(seed, config.wfc, quotas, profile)?;
        observed_authoring::initial_composition::seed_initial_halls(
            &mut facility,
            content.cells(),
            content.composition(),
        );
        // Sky and rock are different things; the facility says which is which, and keeps
        // saying so across every relayout (see `HexWfcWorld::open_air`).
        let _ = facility.mark_open_air();
        let geometry = HexWfcGeometrySnapshot::project_with_rooms(
            &facility,
            content.cells(),
            content.rooms(),
        )?;
        let mut physics = geometry.rapier_scene();
        physics.warm_convex_hulls(content.cells().iter().flat_map(|tile| &tile.hulls));
        physics.warm_convex_hulls(content.rooms().iter().flat_map(|room| &room.hulls));
        let traversal_config = content.traversal_config();
        let spawn = facility.config.spawn();
        let spawn_yaw = initial_spawn_yaw(&facility);
        let spawn_origin = Vec3::from_array(hex_origin(spawn));
        let mut players = BTreeMap::new();
        let mut bodies = BTreeMap::new();
        let mut teams = BTreeMap::new();
        for team_index in 0..config.teams {
            let team = TeamId(team_index);
            let first = u16::from(team_index) * u16::from(config.members_per_team);
            let members = (0..config.members_per_team)
                .map(|member| PlayerId(first + u16::from(member)))
                .collect();
            teams.insert(
                team,
                HexTeamState {
                    id: team,
                    members,
                    escaped: false,
                    finish_tick: None,
                    objectives: HexTeamObjectiveState::default(),
                },
            );
        }
        for index in 0..player_count {
            let id = PlayerId(u16::from(index));
            let team = TeamId(index / config.members_per_team);
            let position = clear_spawn_position(&physics, spawn_origin, &traversal_config, index)
                .ok_or(HexMatchError::BlockedSpawn(id))?;
            players.insert(
                id,
                HexPlayerState {
                    id,
                    team,
                    cell: spawn,
                    position,
                    yaw: spawn_yaw,
                    pitch: 0.0,
                    escaped: false,
                    place: HexBodyPlace::Facility,
                },
            );
            bodies.insert(id, FpsBody::spawned(position, spawn_yaw));
        }
        let lanterns = HexLanternState::new(players.keys().copied(), &facility);
        let pads = HexPadState::new(players.keys().copied());
        let guardian = HexGuardianState::new(&facility);
        let guardian_active = config.guardian;
        let map_knowledge = teams
            .keys()
            .copied()
            .map(|team| (team, HexPlayerMapKnowledge::default()))
            .collect();
        let mut game = Self {
            seed,
            simulation_content_hash: content.simulation_content_hash(),
            tick: 0,
            facility,
            geometry,
            players,
            teams,
            lanterns,
            pads,
            guardian,
            released: BTreeMap::new(),
            objectives: HexObjectiveState {
                enabled: false,
                keystones_required: objectives::KEYSTONES_REQUIRED,
                available_keystones: BTreeSet::new(),
                surveyed_monitors: BTreeSet::new(),
            },
            guardian_active,
            map_knowledge,
            status: HexMatchStatus::Running,
            escape_order: Vec::new(),
            player_escape_order: Vec::new(),
            recent_events: Vec::new(),
            last_relayout_delta: None,
            last_geometry_cells: BTreeSet::new(),
            mutation_profile: mutation_profile::MutationProfile::default(),
            observation: HexObservationFrame::default(),
            bodies,
            physics,
            stuck_ticks: BTreeMap::new(),
            stranded_ticks: BTreeMap::new(),
            roof_passages: ceilings::RoofPassages::default(),
            kinetic_cooldowns: BTreeMap::new(),
            doors: BTreeMap::new(),
            dark_floors: BTreeSet::new(),
            sight: BTreeMap::new(),
            guardian_directive: None,
            sensors: sensors::HexSensors::default(),
            next_door_collider: 0,
            progress_anchor: BTreeMap::new(),
            content,
            pending_relayout: None,
            next_mutation_tick: mutation::scheduled_mutation_tick(seed, 0),
            directed: false,
            prison: None,
            spawn_to_exit_cost: std::sync::OnceLock::new(),
        };
        if game.guardian_active {
            let mut major = game.guardian.clone();
            game.prepare_major(&mut major);
            game.guardian = major;
        }
        game.objectives = HexObjectiveState::new(&game);
        game.refresh_spawn_to_exit_cost();
        game.observation = game.build_observation();
        game.refresh_sight();
        game.update_map_knowledge();
        Ok(game)
    }

    /// Stand team `team`'s bodies at `cell`, facing `toward`, before the first tick: where
    /// a planned match starts each team, in a corner of its own (`ascent::plan`). What the
    /// team had mapped from the shared spawn is forgotten and mapped again from here.
    pub fn place_team(
        &mut self,
        team: TeamId,
        cell: HexCoord,
        toward: HexCoord,
    ) -> Result<(), HexMatchError> {
        let origin = Vec3::from_array(hex_origin(cell));
        let delta = Vec3::from_array(hex_origin(toward)) - origin;
        let yaw = delta.x.atan2(-delta.z);
        let config = self.content.traversal_config();
        let members: Vec<PlayerId> = self
            .players
            .values()
            .filter(|player| player.team == team)
            .map(|player| player.id)
            .collect();
        for (index, id) in members.into_iter().enumerate() {
            let index = u8::try_from(index).unwrap_or(u8::MAX);
            let position = clear_spawn_position(&self.physics, origin, &config, index)
                .ok_or(HexMatchError::BlockedSpawn(id))?;
            if let Some(player) = self.players.get_mut(&id) {
                player.cell = cell;
                player.position = position;
                player.yaw = yaw;
            }
            self.bodies.insert(id, FpsBody::spawned(position, yaw));
        }
        self.map_knowledge
            .insert(team, HexPlayerMapKnowledge::default());
        self.observation = self.build_observation();
        self.refresh_sight();
        self.update_map_knowledge();
        Ok(())
    }

    /// The immutable authored/runtime input this match retains for relayout.
    /// Whether the controller is supported, for grounded movement feedback.
    #[must_use]
    pub fn body_grounded(&self, player: PlayerId) -> bool {
        self.bodies.get(&player).is_some_and(|body| body.grounded)
    }

    #[must_use]
    pub fn content(&self) -> &HexMatchContent {
        &self.content
    }

    /// Compatibility adapter for slice-built tests that supply an artificial
    /// identity after construction. Production constructors receive their hash
    /// through [`HexMatchContent`] and do not call this method.
    ///
    /// Bind the compiled authoring catalogue before the first input frame.
    /// Keeping filesystem discovery in the host preserves the pure simulation
    /// boundary while making content mismatch part of authoritative state.
    pub fn bind_simulation_content_hash(&mut self, hash: [u8; 32]) {
        assert_eq!(
            self.tick, 0,
            "simulation content must be bound before tick zero"
        );
        self.simulation_content_hash = hash;
    }

    pub fn step(&mut self, frame: &HexInputFrame) -> &[HexMatchEvent] {
        self.begin_mutation_profile();
        self.recent_events.clear();
        self.last_relayout_delta = None;
        self.last_geometry_cells.clear();
        if self.status == HexMatchStatus::Finished || frame.version != HEX_INPUT_VERSION {
            return &self.recent_events;
        }
        self.tick = self.tick.wrapping_add(1);
        self.sync_teleports_to_bodies();
        for id in self.players.keys().copied().collect::<Vec<_>>() {
            let command = frame.commands.get(&id).copied().unwrap_or_default();
            self.move_player(id, command.intent.sanitized());
            self.step_lantern_actions(id, command.actions);
            self.step_pad_actions(id, command.actions);
            self.step_kinetic_actions(id, command.actions, command.plumb);
        }
        // After every body has moved, so contact is judged where a player ended
        // the tick; the `sync_teleports_to_bodies` below carries any jump into
        // the physics body.
        self.step_pad_contacts();
        self.step_objectives(frame);
        self.update_stuck_ticks();
        self.recover_fallen_bodies();
        self.observation = self.build_observation();
        self.step_mutation();
        if self.guardian_active {
            let mut major = self.guardian.clone();
            self.step_major(&mut major);
            self.guardian = major;
        }
        self.step_released();
        self.step_prison();
        self.sync_teleports_to_bodies();
        self.refresh_sight();
        self.update_map_knowledge();
        // In a match the Architects direct, the Ascent rules decide who has won.
        if !self.directed {
            self.resolve_escapes();
        }
        &self.recent_events
    }

    /// The observation-frame projection of the current tick: occupied and
    /// visible cells plus the stable `HexThresholdKey`s of blueprint ports the
    /// occupants are looking at. Feeding this to the facility relayout API
    /// pins those thresholds exactly as `ThresholdKey { room, face }` does on
    /// the square lattice.
    #[must_use]
    pub fn build_observation(&self) -> HexObservationFrame {
        let mut frame = HexObservationFrame::default();
        for player in self.players.values().filter(|player| player.in_facility()) {
            frame.visible_cells.insert(player.cell);
            frame.occupied_cells.insert(player.id, player.cell);
            if let Some(key) = self.looked_at_threshold(player) {
                frame.visible_thresholds.insert(key);
            }
        }
        self.lanterns.apply_mutation_pins(&mut frame);
        frame.landmark_cells.extend(
            self.facility
                .blueprints
                .iter()
                .flat_map(|blueprint| blueprint.cells.iter().copied()),
        );
        frame.landmark_cells.insert(self.guardian.cell);
        frame.objective_cells = self.incomplete_objective_cells();
        frame
    }

    pub(super) fn looked_at_threshold(&self, player: &HexPlayerState) -> Option<HexThresholdKey> {
        let blueprint = self
            .facility
            .blueprints
            .iter()
            .find(|blueprint| blueprint.cells.contains(&player.cell))?;
        let face = movement::look_face(player.yaw, player.pitch);
        if !face.is_lateral() {
            return None;
        }
        let definition = blueprint_for_role(blueprint.role);
        let index = blueprint
            .cells
            .iter()
            .position(|&cell| cell == player.cell)?;
        let offset = definition.cells[index];
        let (name, _, _) = definition
            .named_ports
            .iter()
            .find(|&&(_, port_offset, port_face)| port_offset == offset && port_face == face)?;
        Some(HexThresholdKey {
            room_generation_key: blueprint.generation_key(),
            port: name,
        })
    }

    /// Door states for every named blueprint port, keyed by the stable
    /// threshold identity. Presentation drives door visuals from this list;
    /// simulation traversability is the underlying solved port itself.
    #[must_use]
    pub fn door_states(&self) -> Vec<HexDoorState> {
        let rooms: BTreeMap<u64, RoomId> = self
            .facility
            .rooms()
            .into_iter()
            .map(|room| (room.generation_key, room.id))
            .collect();
        let attachments = self.facility.threshold_attachments();
        let mut states = Vec::new();
        for blueprint in &self.facility.blueprints {
            let definition = blueprint_for_role(blueprint.role);
            let generation_key = blueprint.generation_key();
            for &(name, offset, face) in &definition.named_ports {
                let Some(index) = definition.cells.iter().position(|&cell| cell == offset) else {
                    continue;
                };
                let room_cell = blueprint.cells[index];
                let open = self.facility.placements[&room_cell].is_open(face);
                let corridor = attachments
                    .iter()
                    .find(|attachment| attachment.room_cell == room_cell && attachment.face == face)
                    .map(|attachment| attachment.corridor);
                states.push(HexDoorState {
                    key: HexThresholdKey {
                        room_generation_key: generation_key,
                        port: name,
                    },
                    room: rooms[&generation_key],
                    room_cell,
                    face,
                    corridor,
                    open,
                });
            }
        }
        states
    }

    /// Forget [`Self::spawn_to_exit_cost`]. Called at construction and after every
    /// committed relayout — the only two moments `facility` can change.
    pub(super) fn refresh_spawn_to_exit_cost(&mut self) {
        self.spawn_to_exit_cost = std::sync::OnceLock::new();
    }

    /// Route cost from spawn to exit over the current facility, at least 1.
    pub(super) fn spawn_to_exit_cost(&self) -> u32 {
        *self.spawn_to_exit_cost.get_or_init(|| {
            let config = self.facility.config;
            self.facility
                .route_between_cells(config.spawn(), config.exit())
                .map_or(1, |route| route.cost_millis.max(1))
        })
    }

    #[must_use]
    pub fn lantern_proximity(&self, player: PlayerId) -> f32 {
        if self.lanterns.inventory(player) == 0 {
            return 0.0;
        }
        let Some(player) = self.players.get(&player) else {
            return 0.0;
        };
        let exit = self.facility.config.exit();
        let baseline = self.spawn_to_exit_cost();
        // Bounded at the baseline, where the formula saturates: `1 - remaining/baseline`
        // is <= 0 once `remaining` reaches it, and the clamp floors that at 0.0 — the same
        // value the `None` arm substitutes. A route priced at or past the baseline is
        // therefore indistinguishable from no route, so searching beyond it is wasted.
        // Presentation calls this per lantern per frame.
        let remaining = self
            .facility
            .route_within_cost(player.cell, exit, baseline)
            .map_or(baseline, |route| route.cost_millis);
        (1.0 - remaining as f32 / baseline as f32).clamp(0.0, 1.0)
    }

    /// Hold architecture and threats while a reference viewer walks the real
    /// controller scene. Opt-in evidence only; ordinary matches never call this.
    pub fn hold_environment_for_reference(&mut self) {
        self.next_mutation_tick = u64::MAX;
        self.pending_relayout = None;
        self.guardian_active = false;
    }

    /// Whether the Guardian hunts this match (`HexMatchConfig::guardian`).
    #[must_use]
    pub const fn guardian_hunts(&self) -> bool {
        self.guardian_active
    }

    #[must_use]
    pub fn guardian_pressure(&self, player: PlayerId) -> f32 {
        self.players.get(&player).map_or(0.0, |player| {
            self.guardian.pressure_for(&self.facility, player)
        })
    }

    #[must_use]
    pub fn player_map(&self, player: PlayerId) -> Option<&HexPlayerMapKnowledge> {
        self.players
            .get(&player)
            .and_then(|player| self.map_knowledge.get(&player.team))
    }

    #[must_use]
    pub fn team_map(&self, team: TeamId) -> Option<&HexPlayerMapKnowledge> {
        self.map_knowledge.get(&team)
    }

    fn update_map_knowledge(&mut self) {
        for (&team, state) in &self.teams {
            let players = state.members.iter().filter_map(|id| self.players.get(id));
            self.map_knowledge.entry(team).or_default().observe_team(
                team,
                &self.facility,
                players,
                &self.lanterns,
                &self.sight,
            );
        }
    }

    fn resolve_escapes(&mut self) {
        let exit = self.facility.config.exit();
        let finished_teams = self
            .teams
            .iter()
            .filter_map(|(&team, state)| {
                (!state.escaped
                    && self.team_authorized_for_exit(team)
                    && state.members.iter().all(|player| {
                        self.players[player].in_facility() && self.players[player].cell == exit
                    }))
                .then_some(team)
            })
            .collect::<Vec<_>>();
        for team in finished_teams {
            for id in self.teams[&team].members.clone() {
                self.players.get_mut(&id).expect("player").escaped = true;
                self.player_escape_order.push(id);
                self.recent_events.push(HexMatchEvent {
                    tick: self.tick,
                    kind: HexMatchEventKind::PlayerEscaped,
                    player: Some(id),
                    cell: Some(exit),
                });
            }
            let state = self.teams.get_mut(&team).expect("team");
            state.escaped = true;
            state.finish_tick = Some(self.tick);
            self.escape_order.push(team);
        }
        if self.objectives.enabled && self.tick.is_multiple_of(60) {
            for (&team, state) in &self.teams {
                if !state.escaped
                    && !self.team_authorized_for_exit(team)
                    && let Some(&player) = state
                        .members
                        .iter()
                        .find(|player| self.players[player].cell == exit)
                {
                    self.recent_events.push(HexMatchEvent {
                        tick: self.tick,
                        kind: HexMatchEventKind::ExitDenied,
                        player: Some(player),
                        cell: Some(exit),
                    });
                }
            }
        }
        if self.status == HexMatchStatus::Running && self.teams.values().all(|team| team.escaped) {
            self.status = HexMatchStatus::Finished;
            self.recent_events.push(HexMatchEvent {
                tick: self.tick,
                kind: HexMatchEventKind::MatchFinished,
                player: None,
                cell: None,
            });
        }
    }
}

/// Pick a deterministic, collision-proven point on the spawn cell's walkable
/// floor. Authored rooms are allowed to occupy their centre with machinery or
/// landmarks, so a fixed-radius ring is not a valid spawn contract.
fn clear_spawn_position(
    physics: &RapierTraversalScene,
    origin: Vec3,
    config: &FpsConfig,
    player_index: u8,
) -> Option<Vec3> {
    const RADII: [f32; 4] = [4.0, 5.0, 3.0, 1.5];
    const ANGLE_STEPS: u8 = 16;
    const CLEARANCE: f32 = 0.02;

    let preferred = f32::from(player_index) * std::f32::consts::TAU / 8.0;
    let y = origin.y + FLOOR_SLAB_TOP + config.half_height + CLEARANCE;
    for radius in RADII {
        for step in 0..ANGLE_STEPS {
            let angle =
                preferred + f32::from(step) * std::f32::consts::TAU / f32::from(ANGLE_STEPS);
            let candidate = Vec3::new(
                origin.x + angle.cos() * radius,
                y,
                origin.z + angle.sin() * radius,
            );
            if physics.capsule_is_clear(candidate, config.radius, config.half_height) {
                return Some(candidate);
            }
        }
    }
    None
}

fn initial_spawn_yaw(world: &HexWfcWorld) -> f32 {
    let spawn = world.config.spawn();
    world
        .route_between(spawn, world.config.exit())
        .and_then(|route| route.get(1).copied())
        .map(|next| {
            let delta = Vec3::from_array(hex_origin(next)) - Vec3::from_array(hex_origin(spawn));
            delta.x.atan2(-delta.z)
        })
        .unwrap_or(0.0)
}

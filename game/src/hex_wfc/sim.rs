//! Bevy wrapper, deterministic construction, and fixed-step command threading for the
//! pure authoritative hex-facility match.

use std::collections::{BTreeMap, BTreeSet};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use observed_authoring::TilePrototype;
use observed_core::PlayerId;
use observed_facility::hex_wfc::{HexCoord, HexWfcConfig};
use observed_match::hex_wfc::{
    HexActionButtons, HexBotDriver, HexInputFrame, HexMatchConfig, HexMatchStatus,
    HexPlayerCommand, HexWfcMatch,
};
use player_input::PlayerIntent;

use crate::flow::ActiveMatchSeed;

mod revisions;
#[cfg(test)]
use revisions::changed_revisions;
pub(super) use revisions::record_generation_changes;

use super::HexOnboardingGate;
use super::launch::{HexLaunchError, HexLaunchSpec, HexSeedPolicy, prepare};
use super::loading::{HexLaunchRequest, PreparedHexLaunchSlot};
use super::overlay::{MatchOverlayState, SimulationPolicy, simulation_policy};

pub(super) const LOCAL_PLAYER: PlayerId = PlayerId(0);
/// Camera eye rise above the simulation body centre, in metres.
pub(super) const EYE_OFFSET: f32 = 0.70;

/// One-shot + held local input for the current tick, sanitized into a [`PlayerIntent`].
#[derive(Resource, Default)]
pub(super) struct HexWfcIntent {
    pub intent: PlayerIntent,
    pub actions: HexActionButtons,
    /// A plumb fired this frame, and its aim (`kinetic`'s armed direction).
    pub plumb: Option<observed_match::hex_wfc::HexPlumbAim>,
    /// One-shot survivor-map floor browse request (`1` up, `-1` down).
    pub browse_map_level: i8,
}

#[derive(Resource)]
pub struct HexWfcRuntime {
    pub match_state: HexWfcMatch,
    pub bot_driver: HexBotDriver,
    pub local_player: PlayerId,
    /// Cells whose visuals must be (re)spawned after entry or relayout.
    pub pending_visual_cells: BTreeSet<HexCoord>,
    pub presented_revisions: BTreeMap<HexCoord, u32>,
    pub status: String,
    pub map_open: bool,
    /// Floor currently shown by the active-level survivor sketch.
    pub map_level: u8,
    pub results_delay_frames: u16,
    pub networked: bool,
    /// One history replay is allowed before a repeated desync disconnects.
    pub resync_attempts: u8,
    /// The Architect Ascent rules riding beside the match, when it plays them.
    pub ascent: Option<observed_match::ascent::facility::AscentRules>,
    /// The body the world is presented from, when not the local one (`viewed`).
    pub viewed_player: Option<PlayerId>,
}

impl HexWfcRuntime {
    pub fn local(&self) -> &observed_match::hex_wfc::HexPlayerState {
        &self.match_state.players[&self.local_player]
    }

    /// The physical bot's command, with Ascent's generator and recharge
    /// priorities when those rules govern this match.
    pub(in crate::hex_wfc) fn bot_command(&mut self, player: PlayerId) -> HexPlayerCommand {
        match self.ascent.as_ref() {
            Some(ascent) => {
                ascent.bot_body_command(&self.match_state, &mut self.bot_driver, player)
            }
            None => self.bot_driver.command(&self.match_state, player),
        }
    }
}

/// Resolve the workspace tile directory without involving presentation.
#[cfg(test)]
fn tile_dir() -> std::path::PathBuf {
    // `launch::tile_dir` is `assets_root()/tiles` with a workspace fallback, so
    // it covers the packaged layout origin/main added *and* still resolves when
    // the tests run from the source tree.
    super::launch::tile_dir()
}

/// Load the same authored-plus-compatibility corpus used by tests and evidence.
pub(crate) fn load_prototypes() -> Vec<TilePrototype> {
    load_authoring_corpus().cells().to_vec()
}

pub(crate) fn simulation_content_hash() -> [u8; 32] {
    load_authoring_corpus().simulation_content_hash()
}

pub(crate) fn match_from_launch(
    seed: u64,
    config: HexMatchConfig,
    expected_hash: [u8; 32],
    opening: bool,
) -> Result<HexWfcMatch, HexLaunchError> {
    super::launch::prepare_launch(
        HexLaunchSpec {
            requested_seed: seed,
            config,
            seed_policy: HexSeedPolicy::Exact {
                expected_content_hash: expected_hash,
            },
        },
        opening,
    )
    .map(|prepared| prepared.match_state)
}

fn load_authoring_corpus() -> std::sync::Arc<observed_match::hex_wfc::HexMatchContent> {
    super::launch::load_current_content().expect("committed runtime hex catalog loads")
}

/// Tests swap the production 28×20×10 solve for the compact showcase fixture.
fn is_test_binary() -> bool {
    std::env::current_exe()
        .map(|path| {
            let s = path.to_string_lossy().to_lowercase();
            s.contains("deps") || s.contains("test")
        })
        .unwrap_or(false)
}

/// Production uses `arc_default`; tests and relayout evidence use the compact fixture
/// so its pinned warning@546 / commit@666 mutation timeline remains reproducible.
/// The match configuration a given set of settings asks for.
///
/// Bot fill is a *roster* decision, not a per-tick one. Turning it off shrinks
/// the match to the seats a human occupies rather than leaving bot-shaped bodies
/// standing in the facility, which is what filling a seat with no driver would
/// mean.
pub(crate) fn runtime_config_for(play_setup: &crate::play_setup::PlaySetupDraft) -> HexMatchConfig {
    let validated = play_setup
        .validate()
        .expect("persisted play setup is validated before launch");
    let mut config = validated.local_match_config(HexMatchConfig::default().wfc);
    let relayout_capture = std::env::var("OBSERVED2_CAPTURE_HEX_WFC_RELAYOUT").is_ok();
    let traversal_capture = std::env::var("OBSERVED2_CAPTURE_HEX_WFC_TRAVERSAL").is_ok();
    let playtest = std::env::var("OBSERVED2_HEX_PLAYTEST")
        .ok()
        .map(|value| value.trim().to_ascii_lowercase());
    if traversal_capture || playtest.as_deref() == Some("gate") {
        // Pinned five-level route fixture: two ramp transitions plus two physical
        // stair transitions. `OBSERVED2_HEX_PLAYTEST=gate` exposes the same compact
        // fixture for the required hands-on traversal/complete-match gate.
        config.wfc.levels = 5;
    } else if !is_test_binary() && !relayout_capture && playtest.as_deref() != Some("relayout") {
        // An Ascent's floors are boards: hexagons, every corner alike.
        let ascent = play_setup.rules == crate::play_setup::PlayRules::Ascent;
        config.wfc = (ascent.then(observed_match::ascent::plan::facility))
            .unwrap_or_else(HexWfcConfig::arc_default);
    }
    apply_facility_override(&mut config);
    config
}

/// `OBSERVED2_HEX_FACILITY=<cols>x<rows>x<levels>` resizes the facility.
///
/// A production facility is 24x17x8 with a handful of rooms scattered through
/// it, which is the right thing to play and the wrong thing to inspect: a
/// feature that appears once per room - a threshold, its doorway - can be
/// working perfectly and still not appear in any capture, because nothing
/// walked past one. A small single-storey facility puts every room within sight
/// of the spawn.
///
/// Ignored unless well-formed, and clamped to what the solver can actually
/// fill, so a typo resizes nothing rather than producing an unsolvable request.
fn apply_facility_override(config: &mut HexMatchConfig) {
    let Ok(raw) = std::env::var("OBSERVED2_HEX_FACILITY") else {
        return;
    };
    let parts: Vec<&str> = raw.trim().split(['x', 'X']).collect();
    let [cols, rows, levels] = parts.as_slice() else {
        return;
    };
    let (Ok(cols), Ok(rows), Ok(levels)) = (
        cols.trim().parse::<u16>(),
        rows.trim().parse::<u16>(),
        levels.trim().parse::<u8>(),
    ) else {
        return;
    };
    if cols < 4 || rows < 4 || levels == 0 {
        return;
    }
    config.wfc.cols = cols;
    config.wfc.rows = rows;
    config.wfc.levels = levels;
    // Room count has to follow the area or the solver spends its whole retry
    // budget trying to fit the production spread into a tenth of the floor.
    let cells = u32::from(cols) * u32::from(rows) * u32::from(levels);
    let max_rooms = (cells / 24).clamp(2, 8) as usize;
    config.wfc.max_rooms = max_rooms;
    config.wfc.min_rooms = config.wfc.min_rooms.min(max_rooms).max(2);
    config.wfc.min_room_distance = config.wfc.min_room_distance.min(2);
}

/// What else a launch reads: a spectator's bot, an evidence capture, and whether the match
/// goes without an opening (`opening::WithoutOpening`).
type LaunchContext<'w> = (
    Option<Res<'w, crate::sim::state::SpectatorBot>>,
    Option<Res<'w, super::HexWfcCapture>>,
    Option<Res<'w, super::opening::WithoutOpening>>,
);

pub(super) fn setup_runtime(
    mut commands: Commands,
    mut seed: Option<ResMut<ActiveMatchSeed>>,
    mut career: ResMut<crate::flow::Career>,
    (play_setup, lan): (
        Res<crate::play_setup::PlaySetupDraft>,
        Res<crate::lan::LanRuntime>,
    ),
    request: Option<Res<HexLaunchRequest>>,
    mut prepared_slot: Option<ResMut<PreparedHexLaunchSlot>>,
    (direct_driver, capture, without_opening): LaunchContext,
) {
    career.begin_match();
    let handed_off = prepared_slot
        .as_deref_mut()
        .and_then(PreparedHexLaunchSlot::take);
    let (prepared, local_player, networked, spectator, context, launch_config) = if let Some(
        prepared,
    ) = handed_off
    {
        let request = request
            .as_deref()
            .expect("a prepared hex launch retains its finalized request metadata");
        (
            prepared,
            request.local_player,
            request.networked,
            request.spectator,
            Some(request.context),
            request.spec.config,
        )
    } else {
        assert!(
            request.is_none(),
            "a finalized hex launch request must pass through Loading before HexWfc"
        );
        assert!(
            is_test_binary() || direct_driver.is_some(),
            "HexWfc entered without a prepared launch; production launches must pass through Loading"
        );
        // Regression tests and autonomous evidence captures intentionally enter
        // HexWfc directly. Keep that private harness path deterministic while all
        // player-facing launches consume the asynchronous prepared handoff above.
        let requested_seed = seed.as_deref().map_or(0xF011_FAC1_1177, |seed| seed.0);
        let config = runtime_config_for(&play_setup);
        let prepared = prepare(HexLaunchSpec {
            requested_seed,
            config,
            seed_policy: HexSeedPolicy::Nearby,
        })
        .expect("the hex authoring catalog must contain a solvable nearby seed");
        debug_assert_eq!(prepared.requested_seed, requested_seed);
        debug_assert_eq!(prepared.selected_seed, prepared.match_state.seed);
        debug_assert_eq!(
            prepared.simulation_content_hash,
            prepared.match_state.simulation_content_hash
        );
        (
            prepared,
            LOCAL_PLAYER,
            false,
            direct_driver.is_some(),
            None,
            config,
        )
    };
    debug_assert_eq!(prepared.selected_seed, prepared.match_state.seed);
    debug_assert_eq!(
        prepared.simulation_content_hash,
        prepared.match_state.simulation_content_hash
    );
    if let Some(seed) = seed.as_deref_mut() {
        seed.0 = prepared.selected_seed;
    } else {
        commands.insert_resource(ActiveMatchSeed(prepared.selected_seed));
    }
    if spectator && direct_driver.is_none() {
        commands.insert_resource(crate::sim::state::SpectatorBot::for_seed(
            prepared.selected_seed,
        ));
    }
    commands.insert_resource(crate::play_setup::ActivePlaySession::from_launch(
        launch_config,
        spectator,
        networked,
    ));
    let seed_offset = prepared.seed_offset;
    let mut match_state = prepared.match_state;
    let finalized_setup = request
        .as_ref()
        .map(|request| crate::play_setup::PlaySetupDraft {
            rules: request.rules,
            seat: request.seat,
            ..play_setup.clone()
        });
    let play_setup = finalized_setup.as_ref().unwrap_or(&play_setup);
    // A LAN match plays the rules its launch names.
    let lan = networked.then(|| lan.client.as_ref().and_then(|client| client.launch));
    // Every match opens with floor one laid by the Architects, but for a check that
    // compares it with a bare step, or a capture staging something of its own.
    let opening = without_opening.is_none()
        && capture
            .as_ref()
            .is_none_or(|capture| capture.mode == super::HexWfcCaptureMode::Architect);
    let ascent = super::ascent::seat(
        &mut commands,
        &mut match_state,
        local_player,
        play_setup,
        lan,
        opening,
    );
    let architect = ascent.is_some() && play_setup.seat == crate::play_setup::PlaySeat::Architect;
    let replay = super::ascent::begin_replay(
        &match_state,
        local_player,
        ascent.as_ref(),
        architect,
        spectator,
    );
    if !networked {
        commands.insert_resource(crate::play_setup::LaunchedPlaySetup(play_setup.clone()));
    }
    let map_level = match_state.players[&local_player].cell.level;
    let presented_revisions = match_state.facility.cell_revisions.clone();
    commands.insert_resource(HexWfcRuntime {
        match_state,
        bot_driver: HexBotDriver::new(),
        local_player,
        pending_visual_cells: BTreeSet::new(),
        presented_revisions,
        status: if seed_offset == 0 {
            match context {
                Some(crate::play_setup::LaunchContext::Local) => {
                    "local hex facility ready".to_string()
                }
                Some(crate::play_setup::LaunchContext::Rematch) => {
                    "rematch hex facility ready".to_string()
                }
                Some(crate::play_setup::LaunchContext::Lan) => "LAN hex facility ready".to_string(),
                None => "authoritative hex facility ready".to_string(),
            }
        } else {
            format!("seed advanced by {seed_offset} after solve contradictions")
        },
        map_open: false,
        map_level,
        results_delay_frames: 0,
        networked,
        resync_attempts: 0,
        ascent,
        viewed_player: None,
    });
    commands.insert_resource(HexWfcIntent::default());
    commands.insert_resource(replay);
    commands.remove_resource::<PreparedHexLaunchSlot>();
    commands.remove_resource::<HexLaunchRequest>();
}

pub(super) fn finish_runtime(
    capture: Option<Res<super::HexWfcCapture>>,
    desk: Option<Res<super::architect::ArchitectDesk>>,
    spectator: Option<Res<crate::sim::state::SpectatorBot>>,
    mut runtime: ResMut<HexWfcRuntime>,
    mut career: ResMut<crate::flow::Career>,
    mut replay: Option<ResMut<crate::sim::replay::ReplayTape>>,
    mut next: ResMut<NextState<crate::GameState>>,
) {
    if runtime.match_state.status != HexMatchStatus::Finished
        || capture
            .as_ref()
            .is_some_and(|capture| capture.mode == super::HexWfcCaptureMode::Map)
    {
        return;
    }
    runtime.results_delay_frames = runtime.results_delay_frames.saturating_add(1);
    if runtime.results_delay_frames < 90 {
        return;
    }
    let result = match &runtime.ascent {
        Some(rules) => super::ascent::result_for(
            rules,
            &runtime.match_state,
            runtime.local_player,
            desk.as_ref().is_some_and(|desk| !desk.rogue),
        ),
        None => crate::flow::resolve_hex_wfc_for_player(&runtime.match_state, runtime.local_player),
    };
    let ascent_result = runtime.ascent.as_ref().map(|rules| {
        super::ascent::completion_for(
            rules,
            &runtime.match_state,
            runtime.local_player,
            desk.as_ref().is_some_and(|desk| !desk.rogue),
            spectator.is_some(),
        )
    });
    if let Some(replay) = replay.as_deref_mut() {
        if let Some(rules) = &runtime.ascent {
            replay.record_ascent(&runtime.match_state, rules);
        }
        replay.result = Some(result.clone());
        replay.ascent_result = ascent_result;
    }
    career.record(result);
    career.last_ascent_result = ascent_result;
    next.set(crate::GameState::Results);
}

pub(super) fn cleanup_runtime(mut commands: Commands) {
    commands.remove_resource::<HexWfcRuntime>();
    commands.remove_resource::<HexWfcIntent>();
    commands.remove_resource::<super::architect::ArchitectDesk>();
    commands.remove_resource::<super::ask::AskTheArchitect>();
    commands.remove_resource::<crate::sim::state::SpectatorBot>();
}

#[derive(SystemParam)]
pub(super) struct SimulationControl<'w> {
    overlay: Res<'w, MatchOverlayState>,
    onboarding: Res<'w, HexOnboardingGate>,
    desk: Option<ResMut<'w, super::architect::ArchitectDesk>>,
    ask: Option<ResMut<'w, super::ask::AskTheArchitect>>,
}

pub(super) fn step_runtime(
    mut intent: ResMut<HexWfcIntent>,
    mut runtime: ResMut<HexWfcRuntime>,
    mut control: SimulationControl,
    mut replay: Option<ResMut<crate::sim::replay::ReplayTape>>,
    spectator_bot: Option<Res<crate::sim::state::SpectatorBot>>,
    mut lan: ResMut<crate::lan::LanRuntime>,
    mut next: ResMut<NextState<crate::GameState>>,
) {
    if runtime.map_open && intent.browse_map_level != 0 {
        let discovered = runtime
            .match_state
            .player_map(runtime.local_player)
            .map(|knowledge| knowledge.cells.keys().copied().collect())
            .unwrap_or_default();
        runtime.map_level = browsed_level(&discovered, runtime.map_level, intent.browse_map_level);
    }
    intent.browse_map_level = 0;
    let policy = simulation_policy(
        *control.overlay,
        runtime.networked,
        control.onboarding.active,
    );
    if policy == SimulationPolicy::Stop {
        neutralize_input(&mut intent);
        return;
    }
    if runtime.match_state.status == HexMatchStatus::Finished {
        finish_input_tick(&mut intent, policy);
        return;
    }
    let local_player = runtime.local_player;
    // A spectator's map owns camera input, not the followed bot's controls.
    // Offline pause has already returned above and still stops every actor.
    let local_command = if spectator_bot.is_some() {
        runtime.bot_command(local_player)
    } else if policy.sends_neutral_input() {
        runtime.bot_driver.clear_player(local_player);
        HexPlayerCommand::default()
    } else if control.desk.is_some() {
        // A network desk owns no movement input. Local desk play still drives bot bodies.
        if runtime.networked {
            HexPlayerCommand::default()
        } else {
            runtime.bot_command(local_player)
        }
    } else {
        runtime.bot_driver.clear_player(local_player);
        HexPlayerCommand {
            intent: intent.intent,
            actions: intent.actions,
            plumb: intent.plumb,
        }
    };
    if runtime.networked {
        let seats = (control.desk.as_deref_mut(), control.ask.as_deref_mut());
        let leave = super::net::step(
            &mut runtime,
            &mut lan,
            replay.as_deref_mut(),
            local_command,
            seats,
        );
        finish_input_tick(&mut intent, policy);
        if leave {
            lan.leave();
            next.set(crate::GameState::MainMenu);
        }
        return;
    }
    let mut frame = HexInputFrame {
        tick: runtime.match_state.tick + 1,
        ..Default::default()
    };
    frame.commands.insert(runtime.local_player, local_command);
    for id in runtime
        .match_state
        .players
        .keys()
        .copied()
        .collect::<Vec<_>>()
    {
        if id != runtime.local_player {
            let command = runtime.bot_command(id);
            frame.commands.insert(id, command);
        }
    }
    let previous_generation = runtime.match_state.facility.generation;
    let (desk, ask) = (control.desk.as_deref_mut(), control.ask.as_deref_mut());
    if !super::ascent::step(&mut runtime, &frame, desk, ask) {
        runtime.match_state.step(&frame);
    }
    if let Some(replay) = replay.as_deref_mut() {
        if let Some(rules) = &runtime.ascent {
            replay.record_ascent(&runtime.match_state, rules);
        } else {
            replay.record_hex_wfc(&runtime.match_state);
        }
    }
    runtime.match_state.mark_mutation_phase("replay_recording");
    record_generation_changes(&mut runtime, previous_generation);
    runtime.match_state.mark_mutation_phase("revision_tracking");
    // Survivor-map knowledge is simulation-owned and player-local. Presentation
    // reads it directly; rival occupancy never enters the local ledger.
    if let Some(event) = runtime.match_state.recent_events.last() {
        runtime.status = super::cues::cue_for(event.kind).label.to_string();
    }
    finish_input_tick(&mut intent, policy);
}

fn clear_one_shot_input(intent: &mut PlayerIntent) {
    intent.look = Vec2::ZERO;
    intent.jump_pressed = false;
}

fn neutralize_input(intent: &mut HexWfcIntent) {
    intent.intent = PlayerIntent::default();
    intent.actions = HexActionButtons::default();
    intent.plumb = None;
    intent.browse_map_level = 0;
}

fn finish_input_tick(intent: &mut HexWfcIntent, policy: SimulationPolicy) {
    if policy.sends_neutral_input() {
        intent.intent = PlayerIntent::default();
    } else {
        clear_one_shot_input(&mut intent.intent);
    }
    intent.actions = HexActionButtons::default();
    intent.plumb = None;
}

fn browsed_level(discovered: &BTreeSet<HexCoord>, current: u8, direction: i8) -> u8 {
    let levels = discovered
        .iter()
        .map(|cell| cell.level)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if direction > 0 {
        levels
            .into_iter()
            .find(|&level| level > current)
            .unwrap_or(current)
    } else {
        levels
            .into_iter()
            .rev()
            .find(|&level| level < current)
            .unwrap_or(current)
    }
}

#[cfg(test)]
#[path = "sim_catalog_tests.rs"]
mod catalog_tests;

#[cfg(test)]
#[path = "sim_tests.rs"]
mod tests;

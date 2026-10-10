//! Every human Ascent match writes where its time went.
//!
//! The pacing ledger ([`PacingLedger`]) reads the match after each fixed tick. When the
//! match ends - decided, left or abandoned - its report is written beside the playtest
//! markers (`playtest_marker`), so a session answers the 20-30 minute question with
//! numbers whether or not anyone pressed F8. Paused time does not advance the match, so
//! the report carries real elapsed seconds beside its tick counts.
//!
//! Spectated and captured matches have no human playing and write nothing. Closing the
//! window mid-match writes the report too (`write_on_app_exit`): the 2026-10-10
//! playtest's Architect match ended that way and left none.

use std::path::PathBuf;
use std::time::Instant;

use bevy::prelude::*;
use observed_match::ascent::pacing::{PacingLedger, minutes};
use serde::Serialize;

use super::sim::HexWfcRuntime;
use crate::GameState;

#[derive(Resource, Default)]
pub(super) struct MatchPacing {
    pub(super) ledger: PacingLedger,
    seed: u64,
    local_player: u16,
    networked: bool,
    architect_desk: bool,
    started: Option<Instant>,
    /// Real seconds since the match's first tick, pauses included.
    wall_seconds: f64,
    human: bool,
    /// Already written: a closed window writes it before the match's own exit could.
    written: bool,
}

#[derive(Serialize)]
pub(super) struct PacingReport {
    pub(super) seed: u64,
    pub(super) local_player: u16,
    pub(super) local_role: &'static str,
    pub(super) networked: bool,
    pub(super) ticks: u64,
    pub(super) match_minutes: f64,
    pub(super) wall_minutes: f64,
    pub(super) outcome: Option<String>,
    pub(super) decided_minutes: Option<f64>,
    pub(super) bodies: Vec<BodyReport>,
    pub(super) architects: Vec<ArchitectReport>,
}

#[derive(Serialize)]
pub(super) struct BodyReport {
    pub(super) player: u16,
    pub(super) team: u8,
    /// `[level, minute]` for each new highest floor.
    pub(super) floor_arrivals: Vec<(u8, f64)>,
    pub(super) travel_minutes: f64,
    pub(super) still_minutes: f64,
    pub(super) longest_still_minutes: f64,
    pub(super) below_best_minutes: f64,
    pub(super) prison_minutes: f64,
    pub(super) corrupted_minutes: f64,
    pub(super) finished_minutes: f64,
    pub(super) catches: u32,
    pub(super) releases: u32,
    pub(super) recovery_minutes: Vec<f64>,
}

#[derive(Serialize)]
pub(super) struct ArchitectReport {
    pub(super) team: u8,
    pub(super) plays: u32,
    pub(super) ready_minutes: f64,
    pub(super) longest_ready_minutes: f64,
    pub(super) cooldown_minutes: f64,
}

pub(super) fn configure(app: &mut App) {
    app.init_resource::<MatchPacing>()
        .add_systems(OnEnter(GameState::HexWfc), reset)
        .add_systems(OnExit(GameState::HexWfc), write_report)
        .add_systems(Last, write_on_app_exit.run_if(in_state(GameState::HexWfc)));
}

/// After `sim::step_runtime`, in the same fixed step.
pub(super) fn observe(
    runtime: Res<HexWfcRuntime>,
    desk: Option<Res<super::architect::ArchitectDesk>>,
    spectator: Option<Res<crate::sim::state::SpectatorBot>>,
    capture: Option<Res<super::HexWfcCapture>>,
    mut pacing: ResMut<MatchPacing>,
) {
    let Some(rules) = runtime.ascent.as_ref() else {
        return;
    };
    let started = *pacing.started.get_or_insert_with(Instant::now);
    pacing.wall_seconds = started.elapsed().as_secs_f64();
    pacing.seed = runtime.match_state.seed;
    pacing.local_player = runtime.local_player.0;
    pacing.networked = runtime.networked;
    pacing.architect_desk = desk.is_some();
    pacing.human = spectator.is_none() && capture.is_none();
    pacing.ledger.observe(&runtime.match_state, rules);
}

fn reset(mut pacing: ResMut<MatchPacing>) {
    *pacing = MatchPacing::default();
}

/// The app is closing mid-match, so the match will never exit: write its report now.
fn write_on_app_exit(
    mut exits: MessageReader<AppExit>,
    pacing: ResMut<MatchPacing>,
    session: ResMut<super::playtest_marker::MarkerSession>,
) {
    if exits.read().next().is_some() {
        write_report(pacing, session);
    }
}

fn write_report(
    mut pacing: ResMut<MatchPacing>,
    mut session: ResMut<super::playtest_marker::MarkerSession>,
) {
    if !pacing.human || pacing.written || pacing.ledger.bodies.is_empty() {
        return;
    }
    pacing.written = true;
    let report = report(&pacing);
    let Some(directory) = session.directory() else {
        return;
    };
    let path: PathBuf = directory.join(format!(
        "pacing-seed{}-tick{}.json",
        report.seed, report.ticks
    ));
    match serde_json::to_string_pretty(&report) {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(()) => info!(
                "match pacing: {:.1} min, {:?}, saved to {}",
                report.match_minutes,
                report.outcome,
                path.display()
            ),
            Err(error) => warn!("match pacing: write {}: {error}", path.display()),
        },
        Err(error) => warn!("match pacing: serialise: {error}"),
    }
}

pub(super) fn report(pacing: &MatchPacing) -> PacingReport {
    let ledger = &pacing.ledger;
    PacingReport {
        seed: pacing.seed,
        local_player: pacing.local_player,
        local_role: if pacing.architect_desk {
            "architect"
        } else {
            "observer"
        },
        networked: pacing.networked,
        ticks: ledger.tick,
        match_minutes: minutes(ledger.tick),
        wall_minutes: pacing.wall_seconds / 60.0,
        outcome: ledger.decided.map(|(_, outcome)| format!("{outcome:?}")),
        decided_minutes: ledger.decided.map(|(tick, _)| minutes(tick)),
        bodies: ledger
            .bodies
            .iter()
            .map(|(player, body)| BodyReport {
                player: player.0,
                team: body.team,
                floor_arrivals: body
                    .floor_arrivals
                    .iter()
                    .map(|&(level, tick)| (level, minutes(tick)))
                    .collect(),
                travel_minutes: minutes(body.travel_ticks),
                still_minutes: minutes(body.still_ticks),
                longest_still_minutes: minutes(body.longest_still_ticks),
                below_best_minutes: minutes(body.below_best_ticks),
                prison_minutes: minutes(body.prison_ticks),
                corrupted_minutes: minutes(body.corrupted_ticks),
                finished_minutes: minutes(body.finished_ticks),
                catches: body.catches,
                releases: body.releases,
                recovery_minutes: body
                    .recoveries
                    .iter()
                    .map(|&ticks| minutes(ticks))
                    .collect(),
            })
            .collect(),
        architects: ledger
            .architects
            .iter()
            .map(|(team, seat)| ArchitectReport {
                team: team.0,
                plays: seat.plays,
                ready_minutes: minutes(seat.ready_ticks),
                longest_ready_minutes: minutes(seat.longest_ready_ticks),
                cooldown_minutes: minutes(seat.cooldown_ticks),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::hex_wfc::playtest_marker::MarkerSession;

    fn world_with_ascent() -> World {
        let mut runtime = crate::hex_wfc::view::tests::test_runtime();
        let local = runtime.local_player;
        runtime.ascent = crate::hex_wfc::ascent::rules_for(&mut runtime.match_state, local, None);
        assert!(runtime.ascent.is_some(), "the fixture hosts Ascent rules");
        let mut world = World::new();
        world.insert_resource(runtime);
        world.init_resource::<MatchPacing>();
        world.init_resource::<MarkerSession>();
        world
    }

    fn with_config_dir<R>(test: &str, body: impl FnOnce(&std::path::Path) -> R) -> R {
        let root =
            std::env::temp_dir().join(format!("observed2-pacing-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = Some(root.clone()));
        let result = body(&root);
        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&root);
        result
    }

    fn reports(root: &std::path::Path) -> Vec<PathBuf> {
        let Ok(sessions) = std::fs::read_dir(root.join("playtest_markers")) else {
            return Vec::new();
        };
        sessions
            .flatten()
            .flat_map(|session| std::fs::read_dir(session.path()).into_iter().flatten())
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("pacing-"))
            })
            .collect()
    }

    #[test]
    fn a_played_ascent_match_writes_its_pacing_when_it_ends() {
        with_config_dir("played", |root| {
            let mut world = world_with_ascent();
            world.run_system_once(observe).expect("observe runs");
            let pacing = world.resource::<MatchPacing>();
            assert!(pacing.human);
            assert_eq!(pacing.ledger.bodies.len(), 2, "both bodies are tracked");

            world.run_system_once(write_report).expect("report runs");
            let written = reports(root);
            assert_eq!(written.len(), 1, "one report: {written:?}");
            let json = std::fs::read_to_string(&written[0]).expect("readable");
            let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
            assert_eq!(value["local_role"], "observer");
            assert_eq!(value["bodies"].as_array().map(Vec::len), Some(2));
        });
    }

    /// Closing the window mid-match writes the report once, and the match's own exit,
    /// should it follow, does not write it again.
    #[test]
    fn closing_the_window_writes_the_report_once() {
        with_config_dir("closed", |root| {
            let mut world = world_with_ascent();
            world.init_resource::<Messages<AppExit>>();
            world.run_system_once(observe).expect("observe runs");
            world.write_message(AppExit::Success);
            world.run_system_once(write_on_app_exit).expect("exit runs");
            assert_eq!(reports(root).len(), 1);
            world.run_system_once(write_report).expect("report runs");
            assert_eq!(reports(root).len(), 1, "written once");
        });
    }

    #[test]
    fn a_spectated_match_writes_nothing() {
        with_config_dir("spectated", |root| {
            let mut world = world_with_ascent();
            let seed = world.resource::<HexWfcRuntime>().match_state.seed;
            world.insert_resource(crate::sim::state::SpectatorBot::for_seed(seed));
            world.run_system_once(observe).expect("observe runs");
            world.run_system_once(write_report).expect("report runs");
            assert!(reports(root).is_empty());
        });
    }
}

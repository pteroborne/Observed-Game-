use std::collections::BTreeMap;

use glam::Vec2;
use observed_facility::hex_wfc::HexWfcConfig;
use player_input::PlayerIntent;

use super::*;
use crate::ascent::facility::{AscentMatch, architect_seats};
use crate::ascent::session::{ASCENT_INPUT_VERSION, InputFrame};
use crate::hex_wfc::{HEX_INPUT_VERSION, HexInputFrame, HexMatchConfig, HexPlayerCommand};

const BODY: PlayerId = PlayerId(0);

/// One body and its bot Architect, on a two-level facility.
fn game(seed: u64) -> AscentMatch {
    let config = HexMatchConfig {
        teams: 1,
        members_per_team: 1,
        guardian: false,
        wfc: HexWfcConfig {
            levels: 2,
            ..HexWfcConfig::default()
        },
    };
    let physical = HexWfcMatch::new_with_content(
        seed,
        config,
        crate::hex_wfc::compatibility_test_content().clone(),
    )
    .expect("a two-level facility solves");
    let seats = architect_seats(&physical, None);
    AscentMatch::new(physical, seed, seats).expect("a team and its Architect")
}

/// Step `ticks` ticks with the body either exploring as the game's bot does or standing.
fn run(game: &mut AscentMatch, ledger: &mut PacingLedger, ticks: u64, explore: bool) {
    for _ in 0..ticks {
        let tick = game.rules().tick + 1;
        let command = if explore {
            game.physical().bot_player_command(BODY)
        } else {
            HexPlayerCommand {
                intent: PlayerIntent {
                    look: Vec2::new(0.02, 0.0),
                    ..PlayerIntent::default()
                },
                ..HexPlayerCommand::default()
            }
        };
        let bodies = HexInputFrame {
            version: HEX_INPUT_VERSION,
            tick,
            commands: BTreeMap::from([(BODY, command)]),
        };
        let seats = InputFrame {
            version: ASCENT_INPUT_VERSION,
            tick,
            commands: BTreeMap::new(),
        };
        game.step(&bodies, &seats).expect("a well-formed frame");
        ledger.observe(game.physical(), game.ascent());
    }
}

#[test]
fn a_standing_body_spends_every_tick_still_on_its_spawn_floor() {
    let mut game = game(3);
    let mut ledger = PacingLedger::default();
    run(&mut game, &mut ledger, 240, false);

    let body = &ledger.bodies[&BODY];
    let spawn = game.physical().players[&BODY].cell.level;
    assert_eq!(body.floor_arrivals, vec![(spawn, 1)]);
    assert_eq!(body.still_ticks, 240);
    assert_eq!(body.longest_still_ticks, 240);
    assert_eq!(body.travel_ticks, 0);
    assert_eq!(
        body.prison_ticks + body.corrupted_ticks + body.finished_ticks,
        0
    );
}

#[test]
fn every_tick_is_sorted_into_exactly_one_bucket() {
    let mut game = game(5);
    let mut ledger = PacingLedger::default();
    run(&mut game, &mut ledger, 900, true);

    let body = &ledger.bodies[&BODY];
    assert!(body.travel_ticks > 0, "the exploring bot moves: {body:?}");
    let sorted = body.travel_ticks
        + body.still_ticks
        + body.prison_ticks
        + body.corrupted_ticks
        + body.finished_ticks;
    assert_eq!(sorted, 900);
    assert!(body.longest_still_ticks <= body.still_ticks);
    assert!(body.below_best_ticks <= body.travel_ticks + body.still_ticks);

    assert_eq!(ledger.architects.len(), 1);
    let seat = ledger
        .architects
        .values()
        .next()
        .expect("the team's Architect");
    assert_eq!(seat.ready_ticks + seat.cooldown_ticks, 900);
    assert!(
        seat.plays > 0,
        "a bot Architect plays within fifteen seconds of exploration: {seat:?}"
    );
}

#[test]
fn observing_a_tick_twice_counts_it_once() {
    let mut game = game(3);
    let mut ledger = PacingLedger::default();
    run(&mut game, &mut ledger, 60, true);
    let before = ledger.clone();
    ledger.observe(game.physical(), game.ascent());
    assert_eq!(ledger, before);
}

#[test]
fn minutes_follow_the_fixed_rate() {
    assert!((minutes(3_600) - 1.0).abs() < 1e-9);
    assert!((minutes(108_000) - 30.0).abs() < 1e-9);
}

/// Evidence, not regression cover: where a production Ascent match's time goes when
/// bots play every seat. The solo and two-Observer rosters are the ones a playtest uses,
/// on the production facility, each run to its outcome or to a 45 minute cap. Bots are
/// not people - they never hesitate, and they play the moment a cooldown ends - so this
/// is the floor a human session is compared against, not the session itself.
#[test]
#[ignore = "several minutes of full production matches; prints pacing, asserts nothing. cargo dev-test-all"]
fn production_ascent_pacing() {
    const CAP: u64 = 45 * 60 * 60;
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    for members in [1u8, 2] {
        for seed in 1u64..=4 {
            let config = HexMatchConfig {
                teams: 1,
                members_per_team: members,
                guardian: true,
                wfc: HexWfcConfig::arc_default(),
            };
            let Ok(physical) = HexWfcMatch::new_with_content(seed, config, content.clone()) else {
                eprintln!("{members} body seed {seed}: does not solve");
                continue;
            };
            let seats = architect_seats(&physical, None);
            let mut game = AscentMatch::new(physical, seed, seats).expect("Ascent rules");
            // As the game drives bot bodies (`HexWfcRuntime::bot_command`): Ascent's
            // generator and recharge priorities over one persistent route driver, and each
            // body voicing its requests to its Architect (`hex_wfc::ascent::rules_for`).
            let players: Vec<PlayerId> = game.physical().players.keys().copied().collect();
            game.voice(players.iter().copied());
            let mut driver = crate::hex_wfc::HexBotDriver::new();
            let mut ledger = PacingLedger::default();
            let started = std::time::Instant::now();
            while ledger.decided.is_none() && game.rules().tick < CAP {
                let tick = game.rules().tick + 1;
                let commands = players
                    .iter()
                    .map(|&p| {
                        let command =
                            game.ascent()
                                .bot_body_command(game.physical(), &mut driver, p);
                        (p, command)
                    })
                    .collect();
                let bodies = HexInputFrame {
                    version: HEX_INPUT_VERSION,
                    tick,
                    commands,
                };
                let seats = InputFrame {
                    version: ASCENT_INPUT_VERSION,
                    tick,
                    commands: BTreeMap::new(),
                };
                if game.step(&bodies, &seats).is_err() {
                    break;
                }
                ledger.observe(game.physical(), game.ascent());
            }
            print_pacing(members, seed, &ledger, started.elapsed());
        }
    }
}

fn print_pacing(members: u8, seed: u64, ledger: &PacingLedger, wall: std::time::Duration) {
    let m = |ticks: u64| format!("{:.1}", minutes(ticks));
    let outcome = ledger.decided.map_or_else(
        || format!("undecided at {} min", m(ledger.tick)),
        |(tick, outcome)| format!("{outcome:?} at {} min", m(tick)),
    );
    eprintln!("\n{members} body seed {seed}: {outcome} (wall {wall:.1?})");
    for (player, body) in &ledger.bodies {
        let arrivals: Vec<String> = body
            .floor_arrivals
            .iter()
            .map(|&(level, tick)| format!("L{level}@{}", m(tick)))
            .collect();
        eprintln!(
            "  body {}: travel {} still {} (longest {}) below-best {} prison {} \
             corrupted {} finished {} | catches {} releases {} recoveries {:?} min",
            player.0,
            m(body.travel_ticks),
            m(body.still_ticks),
            m(body.longest_still_ticks),
            m(body.below_best_ticks),
            m(body.prison_ticks),
            m(body.corrupted_ticks),
            m(body.finished_ticks),
            body.catches,
            body.releases,
            body.recoveries.iter().map(|&t| m(t)).collect::<Vec<_>>(),
        );
        eprintln!("    floors {}", arrivals.join(" "));
    }
    for (team, seat) in &ledger.architects {
        eprintln!(
            "  architect {}: plays {} ready {} (longest {}) cooldown {} min",
            team.0,
            seat.plays,
            m(seat.ready_ticks),
            m(seat.longest_ready_ticks),
            m(seat.cooldown_ticks),
        );
    }
}

use std::collections::BTreeMap;

use observed_core::PlayerId;
use observed_facility::hex_wfc::{ClimbPart, HexArchetype, HexWfcConfig};
use observed_hex::{HexCoord, lateral_distance};

use super::OPENING_TICKS;
use crate::ascent::facility::{AscentMatch, architect_seats};
use crate::ascent::session::{ASCENT_INPUT_VERSION, InputFrame};
use crate::ascent::sim::{ArchitectCommand, CardKind, TeamId};
use crate::hex_wfc::{HEX_INPUT_VERSION, HexBotDriver, HexInputFrame, HexMatchConfig, HexWfcMatch};

/// A production facility of two teams of two, opened. Seed 2 is one both bot Architects
/// finish a route on.
fn opened() -> AscentMatch {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    let config = HexMatchConfig {
        teams: 2,
        members_per_team: 2,
        guardian: true,
        wfc: HexWfcConfig::arc_default(),
    };
    let physical = HexWfcMatch::new_with_content(2, config, content).expect("seed 2 solves");
    let seats = architect_seats(&physical, None);
    AscentMatch::with_opening(physical, 2, seats).expect("an opening")
}

/// Step `game` `ticks` ticks with every body and seat a bot's.
fn play(game: &mut AscentMatch, driver: &mut HexBotDriver, ticks: u64) {
    let players: Vec<PlayerId> = game.physical().players.keys().copied().collect();
    for _ in 0..ticks {
        let tick = game.rules().tick + 1;
        let commands = players
            .iter()
            .map(|&p| {
                (
                    p,
                    game.ascent().bot_body_command(game.physical(), driver, p),
                )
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
        game.step(&bodies, &seats).expect("a bot frame steps");
    }
}

#[test]
fn an_opening_leaves_floor_one_its_stair_its_rooms_and_a_corner_for_each_team() {
    let game = opened();
    let (stair, left) = game.ascent().opening().expect("in the opening");
    assert_eq!(left, OPENING_TICKS);
    let facility = &game.physical().facility;
    assert!(matches!(
        facility.placements[&stair].archetype,
        HexArchetype::Climb {
            part: ClimbPart::Foot,
            ..
        }
    ));
    // Hundreds of built cells before; a stair, a few rooms and two corners after.
    let built = facility
        .placements
        .iter()
        .filter(|(cell, placement)| cell.level == 0 && placement.space.built())
        .count();
    assert!(built <= 24, "floor one keeps {built} built cells");
    let config = facility.config;
    let corner = |q, r| HexCoord { q, r, level: 0 };
    for player in game.physical().players.values() {
        let mine = if player.team.0 == 0 {
            corner(0, 0)
        } else {
            corner(config.cols - 1, config.rows - 1)
        };
        assert!(
            lateral_distance(player.cell, mine) <= 3,
            "team {} starts at {:?}",
            player.team.0,
            player.cell
        );
        // Nothing is laid yet: no way from a corner to the stair.
        assert!(facility.route_between(player.cell, stair).is_none());
    }
    // The stair still leads to the summit with floor one cleared.
    assert!(facility.route_between(stair, config.exit()).is_some());
}

#[test]
fn an_opening_holds_the_bodies_wards_nothing_and_wakes_nothing() {
    let mut game = opened();
    let mut driver = HexBotDriver::new();
    let before: Vec<_> = game
        .physical()
        .players
        .values()
        .map(|player| player.position)
        .collect();
    play(&mut game, &mut driver, 1_200);
    let after: Vec<_> = game
        .physical()
        .players
        .values()
        .map(|player| player.position)
        .collect();
    for (was, is) in before.iter().zip(&after) {
        assert!(was.distance(*is) < 0.05, "a body moved from {was} to {is}");
    }
    assert!(game.rules().observed.is_empty(), "sight warded a cell");
    // The bots built on floor one, and it raised no pressure.
    let plays = game
        .rules()
        .command_log
        .iter()
        .filter(|(_, command)| matches!(command, ArchitectCommand::Play { target, .. } if target.level == 0))
        .count();
    assert!(plays > 0, "nobody built");
    assert_eq!(game.rules().economy.disturbance(0), 0);
}

#[test]
fn bot_architects_lay_both_routes_to_the_stair() {
    let mut game = opened();
    let mut driver = HexBotDriver::new();
    let gaps =
        |game: &AscentMatch| [TeamId(0), TeamId(1)].map(|team| game.rules().opening_gap(team));
    let first = gaps(&game);
    play(&mut game, &mut driver, OPENING_TICKS);
    let opened_with = gaps(&game);
    for (start, end) in first.iter().zip(&opened_with) {
        assert!(end < start, "a route grew from {start:?} only to {end:?}");
    }
    let mut open = [false; 2];
    for _ in 0..20 {
        play(&mut game, &mut driver, 600);
        for (team, done) in open.iter_mut().enumerate() {
            // Open, or already climbed off floor one.
            let gap = game.rules().opening_gap(TeamId(team as u8));
            *done |= gap.is_none_or(|gap| gap == 0);
        }
        if open == [true; 2] {
            return;
        }
    }
    panic!("routes open {open:?}, gaps {:?}", gaps(&game));
}

/// Not only the first hand: every card drawn while the route is unfinished is a tile, so a
/// stair or a wonder, which floor one's open ground refuses, is never dealt into it.
#[test]
fn a_team_laying_its_route_only_ever_holds_tiles() {
    let mut game = opened();
    let mut driver = HexBotDriver::new();
    let mut checked = 0;
    for _ in 0..OPENING_TICKS / 60 {
        play(&mut game, &mut driver, 60);
        for (&team, hand) in &game.ascent().session().hands {
            if game.rules().lays_opening_route(team) {
                checked += 1;
                assert!(
                    hand.deck
                        .hand
                        .iter()
                        .all(|card| matches!(card.kind, CardKind::Tile(_))),
                    "team {} holds {:?} at tick {}",
                    team.0,
                    hand.deck.hand,
                    game.rules().tick
                );
            }
        }
    }
    assert!(checked > 0, "no team was laying a route");
}

#[test]
fn an_openings_first_hand_is_all_tiles() {
    let game = opened();
    for hand in game.ascent().session().hands.values() {
        assert!(
            hand.deck
                .hand
                .iter()
                .all(|card| matches!(card.kind, CardKind::Tile(_))),
            "{:?}",
            hand.deck.hand
        );
    }
}

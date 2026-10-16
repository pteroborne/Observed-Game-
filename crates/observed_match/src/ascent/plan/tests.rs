use std::collections::BTreeMap;

use observed_core::PlayerId;
use observed_facility::hex_wfc::{ClimbPart, HexArchetype, HexWfcConfig};
use observed_hex::{HexCoord, lateral_distance};

use super::OPENING_TICKS;
use crate::ascent::facility::{AscentMatch, architect_seats};
use crate::ascent::session::{ASCENT_INPUT_VERSION, InputFrame};
use crate::ascent::sim::{ArchitectCommand, CardKind, TeamId};
use crate::hex_wfc::{HEX_INPUT_VERSION, HexBotDriver, HexInputFrame, HexMatchConfig, HexWfcMatch};

/// A production facility of two teams of two, solved without the opening's pins and opened
/// around the fairest stair it made (`plan::fairest`). Seed 2 is one both bot Architects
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
        if game.rules().outcome != crate::ascent::sim::MatchOutcome::Running {
            return;
        }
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

/// Not only the first hand: every card drawn while the whole team is on floor one is a
/// tile, route open or not, so a stair or a wonder, which floor one's open ground refuses,
/// is never dealt into it. Kept to tiles only while the route was unfinished, the
/// 2026-10-14 playtest's hand was dealt both the moment it opened. The hexagon's ring
/// opens routes early, so this plays well past them.
#[test]
fn a_team_on_floor_one_only_ever_holds_tiles() {
    let mut game = opened_hexagon(1);
    let mut driver = HexBotDriver::new();
    let mut checked = 0;
    let mut open = 0;
    for _ in 0..120 {
        play(&mut game, &mut driver, 60);
        for (&team, hand) in &game.ascent().session().hands {
            if game.rules().all_on_opening_floor(team) {
                open += usize::from(game.rules().opening_gap(team) == Some(0));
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
    assert!(checked > 0, "no team was on floor one");
    assert!(
        open > 0,
        "no team's route opened while it was still on floor one"
    );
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

/// The Ascent's facility (`plan::facility`, every floor a hexagon) for two teams of two,
/// solved with the opening's pins and opened as the lab's hexagon (`plan::hexagon`).
fn opened_hexagon(seed: u64) -> AscentMatch {
    opened_hexagon_of(seed, 2)
}

/// [`opened_hexagon`], for `teams` teams.
fn opened_hexagon_of(seed: u64, teams: u8) -> AscentMatch {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    let config = HexMatchConfig {
        teams,
        members_per_team: 2,
        guardian: true,
        wfc: super::facility(),
    };
    // The seed asked for or the next that opens with a way up, as a launch takes it
    // (`plan::solve_opening`; seed 4 is the first that does not).
    let (seed, physical) = (seed..seed + 8)
        .find_map(|seed| {
            super::solve_opening(seed, config, content.clone())
                .ok()
                .map(|physical| (seed, physical))
        })
        .expect("a nearby seed opens");
    let seats = architect_seats(&physical, None);
    AscentMatch::with_opening(physical, seed, seats).expect("an opening")
}

/// The lab's floor: a hexagon with each team in an opposite corner exactly as far from the
/// stair, every wonder turned into the other half, power at the hub, a lobby in each
/// corner, and nothing built outside it.
#[test]
fn a_hexagon_opening_faces_both_teams_with_the_same_floor() {
    let game = opened_hexagon(1);
    let floor = game.ascent().opening_floor().expect("an opening").clone();
    let (centre, radius) = floor.hexagon.expect("the hexagon");
    assert_eq!(radius, 8);
    let facility = &game.physical().facility;
    // The pinned hub, and the stair behind it.
    assert!(matches!(
        facility.placements[&floor.stair].archetype,
        HexArchetype::Climb {
            part: ClimbPart::Foot,
            ..
        }
    ));
    assert_eq!(lateral_distance(floor.stair, centre), 1);
    // Opposite corners, the same distance from a stair neither can reach yet.
    let starts: Vec<HexCoord> = floor.starts.values().copied().collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(lateral_distance(starts[0], centre), u32::from(radius));
    assert_eq!(lateral_distance(starts[1], centre), u32::from(radius));
    let gaps = [TeamId(0), TeamId(1)].map(|team| game.rules().opening_gap(team));
    assert!(gaps[0].is_some_and(|gap| gap > 0), "{gaps:?}");
    assert_eq!(gaps[0], gaps[1]);
    // Every wonder has its mirror, of the same kind, in the other team's half.
    assert_eq!(floor.wonders.len(), 6);
    assert_eq!(floor.lairs.len(), 2);
    let turned = |cell: HexCoord| HexCoord {
        q: 2 * centre.q - cell.q,
        r: 2 * centre.r - cell.r,
        level: 0,
    };
    for room in floor.wonders.iter().chain(&floor.lairs) {
        let mirror = floor
            .wonders
            .iter()
            .chain(&floor.lairs)
            .find(|other| {
                other.team != room.team
                    && other.kind == room.kind
                    && other.cells.contains(&turned(room.cells[0]))
            })
            .unwrap_or_else(|| panic!("no mirror for {room:?}"));
        assert_eq!(mirror.cells.len(), room.cells.len());
    }
    // Power at the hub; a lobby in each team's corner.
    assert_eq!(game.rules().economy.generators.get(&0), Some(&centre));
    let prison = game.physical().prison.as_ref().expect("a prison");
    assert_eq!(
        prison.team_lobbies.values().copied().collect::<Vec<_>>(),
        starts
    );
    // Nothing built outside the hexagon on floor one.
    assert!(facility.placements.iter().all(|(cell, placement)| {
        cell.level != 0
            || !placement.space.built()
            || lateral_distance(*cell, centre) <= u32::from(radius)
    }));
}

/// Outside the hexagon there is no floor to build on. On a parallelogram lattice whose
/// floor one is carved to a hexagon, its corners are rock, refused as outside the floor;
/// on the Ascent's facility, every floor a hexagon, they are not cells at all.
#[test]
fn nothing_is_built_outside_the_hexagon() {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    let carved = HexMatchConfig::default();
    let physical = HexWfcMatch::new_with_pins(1, carved, content, super::opening_pins(carved.wfc))
        .expect("the compact lattice solves");
    let seats = architect_seats(&physical, None);
    let carved = AscentMatch::with_opening(physical, 1, seats).expect("an opening");
    for (mut game, refused) in [
        (carved, crate::ascent::sim::CommandRefusal::OutsideFloor),
        (
            opened_hexagon(1),
            crate::ascent::sim::CommandRefusal::UnknownTarget,
        ),
    ] {
        let seat = crate::ascent::facility::architect_seat(observed_core::TeamId(0));
        let card = game
            .ascent_mut()
            .stage_card(
                seat,
                CardKind::Tile(crate::ascent::sim::TileShape::Corridor),
            )
            .expect("a corridor in the deck");
        let corner = HexCoord {
            q: 0,
            r: 0,
            level: 0,
        };
        let refusal = game.session().architect_refusal_when_ready(
            seat,
            ArchitectCommand::Play {
                card,
                target: corner,
                rotation: 0,
            },
        );
        assert_eq!(
            refusal,
            Some(crate::ascent::session::Refusal::Architect(refused))
        );
    }
}

/// The bots lay both routes across the hexagon and both teams climb.
#[test]
fn bots_lay_both_routes_across_the_hexagon() {
    let mut game = opened_hexagon(1);
    let mut driver = HexBotDriver::new();
    for _ in 0..30 {
        play(&mut game, &mut driver, 600);
        let up = |team: u8| {
            game.physical()
                .players
                .values()
                .any(|player| player.team.0 == team && player.cell.level >= 1)
        };
        if up(0) && up(1) {
            return;
        }
    }
    panic!(
        "gaps {:?}",
        [TeamId(0), TeamId(1)].map(|team| game.rules().opening_gap(team))
    );
}

/// A caught body comes back to its own team's corner, never to a lobby nearer the stair.
#[test]
fn a_rescued_body_comes_back_to_its_own_corner() {
    let mut game = opened_hexagon(1);
    let floor = game.ascent().opening_floor().expect("an opening").clone();
    let caught = PlayerId(0);
    let team = game.physical().players[&caught].team;
    game.physical_mut().jail(caught);
    // Its teammate stands in their corner, the team's lobby, and brings it out: told to
    // stand, as everyone runs the ring from the first tick.
    let mut driver = HexBotDriver::new();
    for _ in 0..40 * 60 {
        let tick = game.rules().tick + 1;
        let commands = game
            .physical()
            .players
            .keys()
            .map(|&p| {
                let command = if game.physical().players[&p].team == team && p != caught {
                    crate::hex_wfc::HexPlayerCommand::default()
                } else {
                    game.ascent()
                        .bot_body_command(game.physical(), &mut driver, p)
                };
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
        game.step(&bodies, &seats).expect("a bot frame steps");
        let body = &game.physical().players[&caught];
        if body.in_facility() {
            assert_eq!(body.cell, floor.starts[&team]);
            return;
        }
    }
    panic!("never released");
}

/// A solo playtest's match is one team: it opens on the hexagon too, from the east corner,
/// with the whole floor's rooms its own.
#[test]
fn one_team_opens_on_the_hexagon_from_the_east_corner() {
    let game = opened_hexagon_of(1, 1);
    let floor = game.ascent().opening_floor().expect("an opening");
    let (centre, radius) = floor.hexagon.expect("the hexagon, for one team");
    let start = floor.starts[&observed_core::TeamId(0)];
    assert_eq!(
        start,
        HexCoord {
            q: centre.q + radius,
            ..centre
        }
    );
    assert_eq!(floor.starts.len(), 1);
    assert!(floor.wonders.iter().all(|room| room.team.0 == 0));
    assert_eq!(floor.wonders.len(), 6);
    // A freshly laid floor contradicts nothing.
    assert!(
        game.rules().contradictions.is_empty(),
        "contradictions at {:?}",
        game.rules().contradictions
    );
}

/// Nobody caps the way up: a tile beside the hub must open onto the hub's doorway.
#[test]
fn no_tile_walls_off_the_hub() {
    let mut game = opened_hexagon(1);
    let (centre, _) = game
        .ascent()
        .opening_floor()
        .expect("an opening")
        .hexagon
        .expect("hexagon");
    let seat = crate::ascent::facility::architect_seat(observed_core::TeamId(0));
    let card = game
        .ascent_mut()
        .stage_card(
            seat,
            CardKind::Tile(crate::ascent::sim::TileShape::Corridor),
        )
        .expect("a corridor");
    let doorstep = HexCoord {
        q: centre.q + 1,
        ..centre
    };
    let refusal = |game: &AscentMatch, rotation: u8| {
        game.session().architect_refusal_when_ready(
            seat,
            ArchitectCommand::Play {
                card,
                target: doorstep,
                rotation,
            },
        )
    };
    // Turned north-west to south-east, its back is to the hub's east doorway.
    assert_eq!(
        refusal(&game, 1),
        Some(crate::ascent::session::Refusal::Architect(
            crate::ascent::sim::CommandRefusal::WallsOffStair
        ))
    );
    // East to west, it opens onto the hub.
    assert_ne!(
        refusal(&game, 0),
        Some(crate::ascent::session::Refusal::Architect(
            crate::ascent::sim::CommandRefusal::WallsOffStair
        ))
    );
}

/// With the Rogue building by debt and the lairs sealed, both teams still climb off the
/// opening's floor.
#[test]
fn the_floor_stays_finishable_under_the_rogue() {
    let mut game = opened_hexagon(1);
    let mut driver = HexBotDriver::new();
    let up = |game: &AscentMatch, team: u8| {
        game.physical()
            .players
            .values()
            .any(|player| player.team.0 == team && player.cell.level >= 1)
    };
    let mut climbed = [false; 2];
    for _ in 0..36 {
        play(&mut game, &mut driver, 600);
        for (team, done) in climbed.iter_mut().enumerate() {
            *done |= up(&game, u8::try_from(team).unwrap());
        }
        if climbed == [true; 2] || game.rules().outcome != crate::ascent::sim::MatchOutcome::Running
        {
            break;
        }
    }
    assert_eq!(
        climbed,
        [true; 2],
        "outcome {:?}, gaps {:?}, Rogue tiles {}",
        game.rules().outcome,
        [TeamId(0), TeamId(1)].map(|team| game.rules().opening_gap(team)),
        game.rules().rogue_tiles.len()
    );
}

/// Owed tiles, with stale ground to lay them on, the Rogue lays them: first a corridor
/// from a sealed lair toward the team, every tile joined to something built.
#[test]
fn the_rogue_lays_what_it_is_owed() {
    let mut game = opened_hexagon(1);
    let mut driver = HexBotDriver::new();
    play(&mut game, &mut driver, 600);
    let sim = game.ascent_mut().sim_mut();
    // Every loyal tile stale; the east team owes three.
    sim.built_at.clear();
    sim.rogue_debt.insert(TeamId(0), 3);
    sim.pay_rogue(TeamId(0));
    assert!(!sim.rogue_tiles.is_empty(), "nothing laid");
    assert!(!sim.rogue_debt.contains_key(&TeamId(0)), "the debt is paid");
    let grid = sim.world.config.grid();
    for &cell in &sim.rogue_tiles {
        let placement = sim.world.placements[&cell];
        assert!(placement.space.built());
        assert!(observed_hex::HexFace::LATERAL.into_iter().any(|face| {
            placement.is_open(face)
                && grid.neighbor(cell, face).is_some_and(|next| {
                    sim.world
                        .placements
                        .get(&next)
                        .is_some_and(|o| o.space.built() && o.is_open(face.opposite()))
                })
        }));
    }
}

/// The opening's balance on six production seeds, two bot teams of two: when each team
/// first climbs, the outcome, the Rogue's tiles, the lairs opened, the minors about, the
/// jailed, the rewards claimed. Evidence for tuning the Opening Lab's rules in the game.
#[test]
#[ignore = "about a minute of production matches; prints the opening's balance, asserts nothing. cargo dev-test-all"]
fn opening_balance_on_production_seeds() {
    for seed in 1u64..=6 {
        let mut game = opened_hexagon(seed);
        let mut driver = HexBotDriver::new();
        let mut first_up = [None, None];
        for _ in 0..(8 * 60) {
            play(&mut game, &mut driver, 60);
            for p in game.physical().players.values() {
                let t = usize::from(p.team.0);
                if p.cell.level >= 1 && first_up[t].is_none() {
                    first_up[t] = Some(game.rules().tick / 60);
                }
            }
            if game.rules().outcome != crate::ascent::sim::MatchOutcome::Running
                || first_up.iter().all(Option::is_some)
            {
                break;
            }
        }
        let r = game.rules();
        let minors = r
            .guardians
            .values()
            .filter(|g| g.kind == crate::ascent::economy::GuardianKind::Minor)
            .count();
        let lairs = r.lairs.iter().filter(|l| l.released.is_some()).count();
        let rewards: Vec<_> = r.team_rewards.iter().map(|(t, k)| (t.0, k.len())).collect();
        let jailed = game
            .physical()
            .players
            .values()
            .filter(|p| p.place == crate::hex_wfc::HexBodyPlace::Prison)
            .count();
        eprintln!(
            "seed {seed}: {:?} at {} s; first up {first_up:?}; Rogue tiles {}; lairs open {lairs}; minors {minors}; jailed {jailed}; rewards {rewards:?}; disturbance f1 {}",
            r.outcome,
            r.tick / 60,
            r.rogue_tiles.len(),
            r.economy.disturbance(0)
        );
    }
}

/// A doorstep of the stair that no tile could finish a route through is not the way in.
/// Beside the stair's foot, the hub's east doorstep met by three routes, from the east,
/// the south-east and the south-west, needs doorways on four faces in a row, its back to
/// the stair: no card has that shape. Seed 6 left a bot one tile short at a doorstep like
/// it for good until the doorstep stopped counting; that one needed a wide turn, and the
/// next trap this test built, three doorways in a row, a fan: both are cards now.
#[test]
fn a_doorstep_no_tile_can_finish_is_not_the_way_in() {
    use observed_facility::hex_wfc::authored_hall;
    use observed_hex::HexFace;
    let mut game = opened_hexagon(1);
    let sim = game.ascent_mut().sim_mut();
    let stair = sim.opening_stair.expect("a stair");
    let (hub, _) = sim.opening_hexagon.expect("a hexagon");
    let grid = sim.world.config.grid();
    let step = |cell: HexCoord, face: HexFace| grid.neighbor(cell, face).expect("in the lattice");
    let doorstep = step(hub, HexFace::East);
    assert!(
        sim.opening_goal(stair).1.contains(&doorstep),
        "open to begin with"
    );
    let door = |faces: &[HexFace]| {
        faces
            .iter()
            .fold(0u8, |doors, face| doors | 1 << face.index())
    };
    for (cell, faces) in [
        (
            step(doorstep, HexFace::SouthEast),
            [HexFace::NorthWest, HexFace::SouthEast],
        ),
        (
            step(doorstep, HexFace::SouthWest),
            [HexFace::NorthEast, HexFace::SouthWest],
        ),
        (
            step(doorstep, HexFace::East),
            [HexFace::West, HexFace::East],
        ),
    ] {
        sim.rewrite(authored_hall(cell, door(&faces)).expect("a hall"));
    }
    assert!(!sim.opening_goal(stair).1.contains(&doorstep));
}

/// The opening's floor starts without a contradiction: no room or corner is stamped over a
/// climb whose landing on floor two is left opening down onto it. Seed 1 put an archive
/// under one, and its ring showed from the first tick.
#[test]
fn the_opening_floor_starts_without_a_contradiction() {
    for seed in [1, 2] {
        let mut game = opened_hexagon(seed);
        let mut driver = HexBotDriver::new();
        // Contradictions are counted when a tile is played: the bots' first, in a second.
        play(&mut game, &mut driver, 60);
        let contradictions: Vec<HexCoord> = game.rules().contradictions.iter().copied().collect();
        assert!(contradictions.is_empty(), "seed {seed}: {contradictions:?}");
    }
}

/// A team's tile whose doorways would not meet a built neighbour's is refused, at the desk
/// and when it is played: only the Rogue starts a collapse. The 2026-10-13 playtest's
/// Architect laid one where the desk showed green, and watched the route retract under it.
#[test]
fn a_team_cannot_lay_a_mismatched_tile() {
    use crate::ascent::facility::architect_seat;
    use crate::ascent::session::{Refusal, SeatCommand};
    use crate::ascent::sim::CommandRefusal;
    use observed_hex::HexFace;
    let mut game = opened_hexagon(1);
    let seat = architect_seat(observed_core::TeamId(0));
    let rules = game.rules();
    let grid = rules.world.config.grid();
    // Any empty cell beside a built doorway, with a tile and turn that meets that doorway
    // but turns a wall to another doorway or a doorway to another wall.
    let hand = &game.session().hands[&TeamId(0)].deck.hand;
    let mismatched = rules
        .world
        .placements
        .keys()
        .copied()
        .filter(|cell| cell.level == 0)
        .flat_map(|target| {
            hand.iter().flat_map(move |card| {
                (0..6).map(move |rotation| ArchitectCommand::Play {
                    card: card.id,
                    target,
                    rotation,
                })
            })
        })
        .find(|&command| {
            game.session().architect_refusal_when_ready(seat, command)
                == Some(Refusal::Architect(CommandRefusal::Mismatched))
        })
        .expect("some play in hand would mismatch a neighbour");
    let ArchitectCommand::Play { target, .. } = mismatched else {
        unreachable!()
    };
    assert!(
        HexFace::LATERAL
            .into_iter()
            .filter_map(|face| grid.neighbor(target, face))
            .any(|next| rules.world.placements[&next].space.built()),
        "beside the built floor"
    );
    let tick = game.rules().tick + 1;
    let bodies = HexInputFrame {
        version: HEX_INPUT_VERSION,
        tick,
        commands: BTreeMap::new(),
    };
    let seats = InputFrame {
        version: ASCENT_INPUT_VERSION,
        tick,
        commands: BTreeMap::from([(seat, SeatCommand::Architect(mismatched))]),
    };
    let refusals = game.step(&bodies, &seats).expect("the frame steps");
    assert_eq!(
        refusals.get(&seat),
        Some(&Refusal::Architect(CommandRefusal::Mismatched))
    );
}

/// The hexagon's ring road: every cell of its edge built from the start, open to the two
/// beside it on the edge and by exactly one doorway inward, the same on both halves; and
/// nobody stands waiting, as the Observers run the ring while their Architects build.
#[test]
fn a_ring_road_runs_round_the_hexagon_from_the_first_tick() {
    use observed_hex::HexFace;
    let game = opened_hexagon(1);
    let floor = game.ascent().opening_floor().expect("an opening").clone();
    let (centre, radius) = floor.hexagon.expect("the hexagon");
    let rules = game.rules();
    let grid = rules.world.config.grid();
    assert_eq!(floor.ring.len(), 6 * usize::from(radius));
    let on_ring: std::collections::BTreeSet<HexCoord> = floor.ring.iter().copied().collect();
    for &cell in &floor.ring {
        let placement = rules.world.placements[&cell];
        assert!(placement.space.built(), "{cell:?} built");
        let open: Vec<HexFace> = HexFace::LATERAL
            .into_iter()
            .filter(|&face| placement.is_open(face))
            .collect();
        let along = open
            .iter()
            .filter(|&&face| {
                grid.neighbor(cell, face)
                    .is_some_and(|n| on_ring.contains(&n))
            })
            .count();
        let inward = open
            .iter()
            .filter(|&&face| {
                grid.neighbor(cell, face)
                    .is_some_and(|n| lateral_distance(n, centre) + 1 == u32::from(radius))
            })
            .count();
        assert_eq!((along, inward, open.len()), (2, 1, 3), "{cell:?}");
        // The half turn about the hub: the same cell, turned.
        let q = 2 * i32::from(centre.q) - i32::from(cell.q);
        let r = 2 * i32::from(centre.r) - i32::from(cell.r);
        let turned = HexCoord {
            q: u16::try_from(q).unwrap(),
            r: u16::try_from(r).unwrap(),
            level: 0,
        };
        let other = rules.world.placements[&turned];
        assert_eq!(
            other.doors,
            ((placement.doors << 3) | (placement.doors >> 3)) & 0b11_1111,
            "{cell:?} and {turned:?}"
        );
    }
    for start in floor.starts.values() {
        assert!(on_ring.contains(start), "a team starts on the ring");
    }
    assert!(!rules.in_opening(), "no one waits for a planning phase");
    assert!(game.ascent().opening().is_none());
}

/// On the LAN server's default lattice, rooms reaching from floor one into floor two can
/// stand on the hexagon's edge: the ring goes round them rather than over them, and the
/// opening opens, with no contradiction. Seeds 23, 24 and 27 laid the ring over one, the
/// facility refused the whole opening, and a launch there could not start (2026-10-14).
#[test]
fn the_ring_goes_round_rooms_the_opening_keeps() {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    let config = HexMatchConfig::default();
    for seed in [23, 24, 27] {
        let physical = HexWfcMatch::new_with_pins(
            seed,
            config,
            content.clone(),
            super::opening_pins(config.wfc),
        )
        .expect("the lattice solves");
        let seats = architect_seats(&physical, None);
        let mut game = AscentMatch::with_opening(physical, seed, seats)
            .unwrap_or_else(|error| panic!("seed {seed}: {error:?}"));
        let mut driver = HexBotDriver::new();
        play(&mut game, &mut driver, 60);
        let contradictions: Vec<HexCoord> = game.rules().contradictions.iter().copied().collect();
        assert!(contradictions.is_empty(), "seed {seed}: {contradictions:?}");
    }
}

/// What a hexagon facility costs to solve at each radius worth playing, with the opening's
/// pins, on sixteen seeds: how long, and whether the stair at the centre still leads to the
/// summit at the middle of the top floor. The measurement behind `plan::FLOOR_RADIUS`.
#[test]
#[ignore = "a few seconds to a minute of solves; prints the cost per radius, asserts nothing. cargo dev-test-all"]
fn hexagon_floors_solve_at_each_radius() {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    const SEEDS: u64 = 16;
    for radius in [8, 10, 12] {
        let wfc = HexWfcConfig::hexagon(radius);
        let config = HexMatchConfig {
            wfc,
            ..HexMatchConfig::default()
        };
        let (mut solved, mut summit, mut opened) = (0, 0, 0);
        let mut times = Vec::new();
        for seed in 1..=SEEDS {
            let started = std::time::Instant::now();
            let physical =
                HexWfcMatch::new_with_pins(seed, config, content.clone(), super::opening_pins(wfc));
            times.push(started.elapsed());
            let physical = match physical {
                Ok(physical) => physical,
                Err(error) => {
                    println!("radius {radius} seed {seed}: unsolved, {error:?}");
                    continue;
                }
            };
            solved += 1;
            let (centre, _) = super::opening_hexagon(wfc).expect("a hexagon");
            let stair = super::centre_stair(wfc, centre).expect("a stair")[0].coord;
            if physical.facility.route_between(stair, wfc.exit()).is_some() {
                summit += 1;
            }
            if super::opening_leads_up(&physical) {
                opened += 1;
            }
        }
        times.sort();
        println!(
            "radius {radius}: {} cells a floor, solved {solved}/{SEEDS}, stair reaches summit \
             {summit}/{SEEDS}, and once floor one is opened {opened}/{SEEDS}, median {:?}, \
             slowest {:?}",
            wfc.grid().floor_cells(),
            times[times.len() / 2],
            times[times.len() - 1],
        );
    }
}

/// A facility whose opening would clear floor one's only way up is refused at the solve,
/// so a launch moves on to the next seed: seed 4 of the hexagon facility routed its climb
/// to the summit through floor one, and both teams stood at a stair that led nowhere
/// (2026-10-15). The next seed opens with a way up.
#[test]
fn an_opening_that_would_cut_off_the_summit_is_refused() {
    let content = std::sync::Arc::new(crate::hex_wfc::HexMatchContent::from_runtime_catalog(
        crate::hex_wfc::test_catalog().clone(),
    ));
    let config = HexMatchConfig {
        wfc: super::facility(),
        ..HexMatchConfig::default()
    };
    assert!(matches!(
        super::solve_opening(4, config, content.clone()),
        Err(crate::hex_wfc::HexMatchError::OpeningCutOff)
    ));
    let physical = super::solve_opening(5, config, content).expect("seed 5 opens");
    assert!(super::opening_leads_up(&physical));
}

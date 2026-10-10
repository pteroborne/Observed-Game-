//! The desk a local Architect sits at: seated after its help, entered and left through
//! an Observer's eyes, and built afresh for every match (the 2026-10-09 playtest).
use super::*;

/// A solo player who chose the Architect seat sits at the desk once its help is read:
/// the board camera draws over the facility, the desk's own UI is shown, the world is
/// not presented from another body, and nothing offers to ask an Architect for help.
/// The 2026-10-09 solo playtest saw a body's view with the Observer's HUD instead
/// (`docs/playtests/2026-10-09-solo-playtest.md`, item 1).
#[test]
fn a_solo_architect_takes_the_desk_after_its_help() {
    use bevy::prelude::*;

    use crate::play_setup::{PlaySeat, PlaySetupDraft};
    use crate::screens::onboarding::OnboardingState;
    use crate::tests::{go, tap_update, test_app};

    let mut app = test_app();
    app.insert_resource(crate::settings::Settings::default());
    app.insert_resource(PlaySetupDraft {
        seat: PlaySeat::Architect,
        ..PlaySetupDraft::default()
    });
    go(&mut app, crate::GameState::HexWfc);
    for _ in 0..8 {
        if !app.world().contains_resource::<OnboardingState>() {
            break;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        tap_update(&mut app, KeyCode::Enter);
    }
    assert!(!app.world().contains_resource::<OnboardingState>());
    for _ in 0..5 {
        app.update();
    }

    let world = app.world_mut();
    assert!(
        world.contains_resource::<ArchitectDesk>(),
        "the desk is seated"
    );
    assert!(
        !world.contains_resource::<crate::hex_wfc::ask::AskTheArchitect>(),
        "an Architect is not offered its own help"
    );
    assert_eq!(
        world.resource::<HexWfcRuntime>().viewed_player,
        None,
        "the desk does not start through an Observer's eyes"
    );
    let mut boards = world.query_filtered::<&Camera, With<super::super::board::BoardCamera>>();
    let boards: Vec<bool> = boards.iter(world).map(|camera| camera.is_active).collect();
    assert_eq!(boards, vec![true], "one active board camera");
    let mut desk = world.query_filtered::<&Visibility, With<super::super::desk::DeskUi>>();
    let desk: Vec<Visibility> = desk.iter(world).copied().collect();
    assert_eq!(desk, vec![Visibility::Inherited], "the desk's UI is shown");
}

/// The bar over an Observer's view promises "V / Esc  back to the desk"; both must work.
#[test]
fn escape_and_v_both_return_from_an_observers_eyes() {
    use bevy::prelude::*;

    use crate::play_setup::{PlaySeat, PlaySetupDraft};
    use crate::screens::onboarding::OnboardingState;
    use crate::tests::{go, tap_update, test_app};

    let mut app = test_app();
    app.insert_resource(crate::settings::Settings::default());
    app.insert_resource(PlaySetupDraft {
        seat: PlaySeat::Architect,
        ..PlaySetupDraft::default()
    });
    go(&mut app, crate::GameState::HexWfc);
    for _ in 0..8 {
        if !app.world().contains_resource::<OnboardingState>() {
            break;
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        tap_update(&mut app, KeyCode::Enter);
    }
    app.update();
    for back in [KeyCode::KeyV, KeyCode::Escape] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        tap_update(&mut app, KeyCode::KeyV);
        assert!(
            app.world().resource::<ArchitectDesk>().eyes.is_some(),
            "V steps into an Observer's eyes"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        tap_update(&mut app, back);
        app.update();
        assert_eq!(
            app.world().resource::<ArchitectDesk>().eyes,
            None,
            "{back:?} returns to the desk"
        );
        assert_eq!(
            *app.world()
                .resource::<crate::hex_wfc::overlay::MatchOverlayState>(),
            crate::hex_wfc::overlay::MatchOverlayState::Playing,
            "{back:?} leaves no menu open over the desk"
        );
    }
}

/// Every desk is built afresh. The desk's cameras leave with the match, so the resources
/// that say they were built must leave too: the 2026-10-09 playtest's Architect match
/// came after one that had ended at the Rogue desk, found the last match's board, built
/// no camera, and so never showed a desk.
#[test]
fn a_second_desk_is_built_after_a_first_match_ends() {
    use bevy::prelude::*;

    use crate::play_setup::{PlaySeat, PlaySetupDraft};
    use crate::screens::onboarding::OnboardingState;
    use crate::tests::{go, tap_update, test_app};

    let mut app = test_app();
    let mut settings = crate::settings::Settings::default();
    settings.complete_help(crate::settings::OnboardingKind::Architect);
    app.insert_resource(settings);
    app.insert_resource(PlaySetupDraft {
        seat: PlaySeat::Architect,
        ..PlaySetupDraft::default()
    });
    for round in 0..2 {
        go(&mut app, crate::GameState::HexWfc);
        for _ in 0..8 {
            if !app.world().contains_resource::<OnboardingState>() {
                break;
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            tap_update(&mut app, KeyCode::Enter);
        }
        for _ in 0..5 {
            app.update();
        }
        let world = app.world_mut();
        let mut boards = world.query_filtered::<&Camera, With<super::super::board::BoardCamera>>();
        assert_eq!(
            boards.iter(world).count(),
            1,
            "match {round}: a board camera"
        );
        let mut desk = world.query_filtered::<(), With<super::super::desk::DeskUi>>();
        assert_eq!(desk.iter(world).count(), 1, "match {round}: the desk's UI");
        go(&mut app, crate::GameState::MainMenu);
    }
}

/// Measurement for the desk's placement guidance: what one legality check costs on a
/// production-sized facility, every card in the opening hand against every cell of
/// floor 1 at every rotation. Prints, asserts nothing.
#[test]
#[ignore = "builds a production facility; prints the cost of legality checks"]
fn what_a_legality_check_costs() {
    use observed_facility::hex_wfc::HexWfcConfig;
    use observed_match::ascent::sim::ArchitectCommand;
    use observed_match::hex_wfc::{HexMatchConfig, HexWfcMatch};

    let config = HexMatchConfig {
        teams: 1,
        members_per_team: 1,
        guardian: true,
        wfc: HexWfcConfig::arc_default(),
    };
    let prototypes = crate::hex_wfc::sim::load_prototypes();
    let mut game = HexWfcMatch::new(1, config, &prototypes).expect("solves");
    let team = game.players[&observed_core::PlayerId(0)].team;
    let rules =
        crate::hex_wfc::ascent::rules_for(&mut game, observed_core::PlayerId(0), Some(team))
            .expect("Ascent rules");
    let seat = crate::hex_wfc::ascent::architect_seat(team);
    let hand = &rules.session().hands[&observed_match::ascent::sim::TeamId(team.0)];
    let cells: Vec<_> = game
        .facility
        .placements
        .keys()
        .copied()
        .filter(|cell| cell.level == 0)
        .collect();
    let started = std::time::Instant::now();
    let mut checks = 0u32;
    let mut legal = 0u32;
    for card in &hand.deck.hand {
        for &target in &cells {
            for rotation in 0..6 {
                checks += 1;
                let refused = rules.session().architect_refusal(
                    seat,
                    ArchitectCommand::Play {
                        card: card.id,
                        target,
                        rotation,
                    },
                );
                legal += u32::from(refused.is_none());
            }
        }
    }
    let elapsed = started.elapsed();
    eprintln!(
        "{checks} checks over {} cells in {elapsed:?}: {:?} each; {legal} legal",
        cells.len(),
        elapsed / checks.max(1)
    );
}

/// Where a card fits, before it is aimed: the scan finds the floor of a play the rules
/// would take, the card's badge says so, a cell it fits only turned turns it, and the
/// GO TO button's floor is that one (the 2026-10-10 playtest: "I'd pick a tile and
/// either have no option to play it, or didn't know how to place it").
#[test]
fn the_desk_says_where_a_card_fits_and_turns_it_to_fit() {
    use bevy::prelude::*;
    use observed_match::ascent::sim::ArchitectCommand;

    let mut runtime = runtime();
    let mut desk = desk();
    let mut play = None;
    for _ in 0..4_000 {
        play = a_legal_play(&runtime, &desk);
        if play.is_some() {
            break;
        }
        tick(&mut runtime, &mut desk);
    }
    let Some(ArchitectCommand::Play {
        card,
        target,
        rotation,
    }) = play
    else {
        panic!("the team never found a play");
    };
    let (index, held) = {
        let ascent = runtime.ascent.as_ref().expect("ascent");
        let hand = &ascent.session().hands[&desk.team].deck.hand;
        let index = hand.iter().position(|held| held.id == card).expect("held");
        (index, hand[index])
    };

    // Viewed from another floor, the scan finds the play's floor for the card.
    let elsewhere = (target.level + 1) % runtime.match_state.facility.config.levels;
    desk.look_at(elsewhere);
    let mut world = World::new();
    world.insert_resource(runtime);
    world.insert_resource(desk);
    world.init_resource::<super::super::fit::HandFit>();
    let scan = world.register_system(super::super::fit::scan);
    for _ in 0..64 {
        world.run_system(scan).expect("scan runs");
    }
    let fit = world.resource::<super::super::fit::HandFit>();
    let found = &fit.cards[index];
    assert!(found.fits.contains(&target.level), "{found:?}");
    assert_eq!(found.nearest_other(elsewhere), Some(target.level));
    let (badge, here) = super::super::fit::badge(Some(found), elsewhere, 2);
    assert!(!here, "{badge}");
    assert!(badge.contains(&(target.level + 1).to_string()), "{badge}");

    // Aimed at the cell turned the wrong way, it turns to a rotation that fits.
    let runtime = world.resource::<HexWfcRuntime>();
    let desk = world.resource::<ArchitectDesk>();
    let ascent = runtime.ascent.as_ref().expect("ascent");
    let wrong = (rotation + 3) % 6;
    let turned = super::super::fit::fitting_rotation(ascent, desk, held, target, wrong)
        .expect("a rotation fits");
    assert!(super::super::fit::takes(ascent, desk, card, target, turned));
    assert_eq!(
        super::super::fit::fitting_rotation(ascent, desk, held, target, rotation),
        Some(rotation),
        "a rotation that fits is kept"
    );
}

/// The loyal desk draws from the blueprints: every placed cell of the building, while
/// the actors it shows stay the ones its team knows of (2026-10-10).
#[test]
fn the_desk_shows_the_whole_building_and_only_the_team_s_actors() {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;

    let mut world = World::new();
    world.insert_resource(runtime());
    world.insert_resource(desk());
    world
        .run_system_once(super::super::refresh_blueprint)
        .expect("blueprint drawn");
    let runtime = world.resource::<HexWfcRuntime>();
    let desk = world.resource::<ArchitectDesk>();
    let rules = runtime.ascent.as_ref().expect("ascent").rules();
    let team = &rules.team_knowledge[&desk.team];
    let shown = desk.knowledge(rules).expect("a view");
    assert_eq!(
        shown.cells.keys().collect::<Vec<_>>(),
        rules.world.placements.keys().collect::<Vec<_>>(),
        "every placed cell"
    );
    assert!(
        shown.cells.len() > team.cells.len(),
        "more than the team has walked"
    );
    assert_eq!(shown.known_observers, team.known_observers);
    assert_eq!(shown.visible_guardians, team.visible_guardians);
    assert_eq!(shown.visible_cells, team.visible_cells);
}

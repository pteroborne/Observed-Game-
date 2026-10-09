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

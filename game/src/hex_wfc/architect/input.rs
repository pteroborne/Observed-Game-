//! The Architect's hands: keys and the mouse, turned into the desk's state and plays.
//!
//! Nothing is read while a pause page or another captured overlay is up. A click on the
//! board aims the card in hand; a second click on the aim, Space, Enter or
//! PLAY confirms it. A confirmed play goes to the rules only when their own inspection
//! would take it; otherwise the desk shows why not and nothing is sent. Either way the
//! rules decide on the tick.

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use observed_match::ascent::sim::ArchitectCommand;

use super::ArchitectDesk;
use super::board::{Board, margins as board_margins};
use super::desk::{DeskButton, Slot};
use super::pick;
use crate::hex_wfc::overlay::MatchOverlayState;
use crate::hex_wfc::sim::HexWfcRuntime;
use crate::screens::widgets::UiInputCapture;

/// How much one step of the wheel, + or - zooms the board.
const ZOOM_STEP: f32 = 1.2;

/// A card's number key: six, for a hand a claimed station has grown.
const CARD_KEYS: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];

/// Whether the desk is live, and what the mouse has done: where the cursor last was, the
/// wheel's turns, and where a middle-drag last held the floor.
type DeskSenses<'w, 's> = (
    Res<'w, MatchOverlayState>,
    Res<'w, UiInputCapture>,
    Local<'s, Option<Vec2>>,
    MessageReader<'w, 's, MouseWheel>,
    Local<'s, Option<Vec2>>,
);

/// The hand's cards and the desk's buttons, as the pointer finds them.
type DeskPresses<'w, 's> = (
    Query<'w, 's, (&'static Slot, &'static Interaction)>,
    Query<'w, 's, (&'static DeskButton, &'static Interaction)>,
);

/// Whether the desk has the player's hands: not while a pause page or any other captured
/// overlay is up, which owns the keys and the pad until it closes.
pub(super) fn desk_live(overlay: &MatchOverlayState, capture: &UiInputCapture) -> bool {
    *overlay == MatchOverlayState::Playing && !capture.is_active()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut board: ResMut<Board>,
    (runtime, fit): (Res<HexWfcRuntime>, Option<Res<super::fit::HandFit>>),
    mut desk: ResMut<ArchitectDesk>,
    (cards, controls): DeskPresses,
    (overlay, capture, mut last_cursor, mut wheel, mut dragged_from): DeskSenses,
) {
    // The wheel's turns are read every frame, so none left over from elsewhere zoom later.
    let scrolled: f32 = wheel.read().map(|turn| turn.y).sum();
    // Looking through an Observer's eyes, the desk hears nothing (`eyes`).
    if !desk_live(&overlay, &capture) || desk.eyes.is_some() {
        return;
    }
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    let held = hand.deck.hand.len();
    let clicked = buttons.just_pressed(MouseButton::Left);
    // Any key or click is the keyboard and mouse at the desk again.
    if keys.get_just_pressed().next().is_some() || buttons.get_just_pressed().next().is_some() {
        desk.pad = false;
    }
    for (index, key) in CARD_KEYS.into_iter().enumerate() {
        if keys.just_pressed(key) {
            desk.pick_up(index, held);
        }
    }
    for (slot, interaction) in &cards {
        if *interaction == Interaction::Pressed && clicked {
            desk.pick_up(slot.0, held);
        }
    }
    // The desk's buttons do what their keys do.
    let pressed = |action: DeskButton| {
        clicked
            && controls.iter().any(|(button, interaction)| {
                *button == action && *interaction == Interaction::Pressed
            })
    };
    let over_the_ui = cards
        .iter()
        .map(|(_, interaction)| interaction)
        .chain(controls.iter().map(|(_, interaction)| interaction))
        .any(|interaction| *interaction != Interaction::None);

    let is_stair = desk
        .selected
        .and_then(|i| hand.deck.hand.get(i))
        .is_some_and(|c| c.kind == observed_match::ascent::sim::CardKind::Stair);

    if keys.just_pressed(KeyCode::KeyQ) || pressed(DeskButton::TurnLeft) {
        if is_stair {
            let heading = (desk.rotation % 6 + 5) % 6;
            let shape = (desk.rotation / 6) % 20;
            desk.rotation = shape * 6 + heading;
        } else {
            desk.rotation = (desk.rotation + 5) % 6;
        }
    }
    if keys.just_pressed(KeyCode::KeyE) || pressed(DeskButton::TurnRight) {
        if is_stair {
            let heading = (desk.rotation % 6 + 1) % 6;
            let shape = (desk.rotation / 6) % 20;
            desk.rotation = shape * 6 + heading;
        } else {
            desk.rotation = (desk.rotation + 1) % 6;
        }
    }
    if is_stair && keys.just_pressed(KeyCode::KeyT) {
        let heading = desk.rotation % 6;
        let shape = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            (desk.rotation / 6 + 19) % 20
        } else {
            (desk.rotation / 6 + 1) % 20
        };
        desk.rotation = shape * 6 + heading;
    }
    let levels = runtime.match_state.facility.config.levels;
    if keys.just_pressed(KeyCode::BracketLeft) || pressed(DeskButton::FloorDown) {
        let floor = desk.floor.saturating_sub(1);
        desk.look_at(floor);
    }
    if keys.just_pressed(KeyCode::BracketRight) || pressed(DeskButton::FloorUp) {
        let floor = (desk.floor + 1).min(levels.saturating_sub(1));
        desk.look_at(floor);
    }
    // To a floor the card in hand fits on, and to the team's Observers (`fit`).
    if keys.just_pressed(KeyCode::KeyG) || pressed(DeskButton::GoToFit) {
        let elsewhere = desk
            .selected
            .and_then(|index| fit.as_ref()?.cards.get(index))
            .and_then(|card| card.nearest_other(desk.floor));
        if let Some(floor) = elsewhere {
            desk.look_at(floor);
        }
    }
    if (keys.just_pressed(KeyCode::KeyO) || pressed(DeskButton::Observers))
        && let Some(floor) = observers_floor(&runtime, &desk)
    {
        desk.look_at(floor);
    }
    // Discard the card in hand for another, judged by the rules as a play is.
    if (keys.just_pressed(KeyCode::KeyX) || pressed(DeskButton::Discard))
        && let Some(card) = desk.selected.and_then(|index| hand.deck.hand.get(index))
    {
        let discard = ArchitectCommand::Discard { card: card.id };
        let refusal = ascent.session().architect_refusal(desk.seat, discard);
        desk.settle(discard, refusal);
    }
    // Zoom: Z between the team's ground and the whole floor, setting the view back; the
    // wheel, + and - (on the keyboard's row or the keypad), in and out by steps (the
    // 2026-10-14 playtest's wheel was unreliable).
    if keys.just_pressed(KeyCode::KeyZ) {
        desk.whole_floor = !desk.whole_floor;
        desk.pan = Vec2::ZERO;
        desk.zoom = 1.0;
    }
    let mut steps = if over_the_ui {
        0.0
    } else {
        -scrolled.clamp(-3.0, 3.0)
    };
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        steps -= 1.0;
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        steps += 1.0;
    }
    if steps != 0.0 {
        desk.zoom = (desk.zoom * ZOOM_STEP.powf(steps)).clamp(pick::ZOOM.0, pick::ZOOM.1);
    }
    if keys.just_pressed(KeyCode::KeyR) && !desk.rogue {
        desk.pending = Some(ArchitectCommand::Requisition);
    }
    if keys.just_pressed(KeyCode::KeyF) || pressed(DeskButton::Answer) {
        super::requests::answer_oldest(&mut desk, &runtime);
    }
    if buttons.just_pressed(MouseButton::Right) {
        desk.put_down();
    }
    // The help card: H or its button, out and away; Esc puts it away before anything else.
    if keys.just_pressed(KeyCode::KeyH) || pressed(DeskButton::Help) {
        desk.help = !desk.help;
    } else if desk.help && keys.just_pressed(KeyCode::Escape) {
        desk.help = false;
    } else if keys.just_pressed(KeyCode::Escape) || pressed(DeskButton::Cancel) {
        desk.cancel();
    }

    // The cell under the cursor. A cursor off the window leaves the last one in place; one
    // over the desk is not over the board, whatever is drawn beneath it. While a controller
    // is pointing, the mouse takes the board back only by moving.
    let cursor = windows.single().ok().and_then(Window::cursor_position);
    if cursor != *last_cursor {
        *last_cursor = cursor;
        if cursor.is_some() {
            desk.pad_cursor = None;
            desk.pad = false;
        }
    }
    // Middle-drag pans: the floor under the cursor stays under it, the board moved at
    // once rather than eased after, so it is held like a table's map.
    if buttons.pressed(MouseButton::Middle)
        && !buttons.just_pressed(MouseButton::Middle)
        && let (Some(was), Some(now), Some((framing, size))) =
            (*dragged_from, cursor, board.framing)
        && was != now
    {
        let on = |pixel| {
            pick::on_deck(
                pick::ray(board.camera, framing.metres_per_pixel, size, pixel),
                desk.floor,
            )
        };
        if let (Some(from), Some(to)) = (on(was), on(now)) {
            let moved = from - to;
            desk.pan += moved;
            if let Some((framing, _)) = &mut board.framing {
                framing.focus += Vec3::new(moved.x, 0.0, moved.y);
            }
            board.camera.translation += Vec3::new(moved.x, 0.0, moved.y);
        }
    }
    *dragged_from = cursor.filter(|_| buttons.pressed(MouseButton::Middle));
    let margins = board_margins(desk.selected.is_some());
    let over_the_desk = over_the_ui
        || cursor
            .zip(board.framing)
            .is_some_and(|(pixel, (_, size))| !margins.contain(size, pixel));
    if desk.pad_cursor.is_some() {
        // The controller's cursor has the board (`pad`).
    } else if over_the_desk {
        desk.hovered = None;
    } else if let (Some(pixel), Some((framing, size))) = (cursor, board.framing) {
        // Traced onto the floor in view, so the pick is exact at the isometric pitch.
        let ray = pick::ray(board.camera, framing.metres_per_pixel, size, pixel);
        desk.hovered = pick::on_deck(ray, desk.floor).and_then(|point| {
            pick::cell_at(runtime.match_state.facility.config, point, desk.floor)
        });
    }

    // A click on the board aims; a second click on the aim, Space, Enter or PLAY confirms.
    let mut confirm = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Enter)
        || pressed(DeskButton::Play);
    if clicked
        && !over_the_desk
        && let Some(cell) = desk.hovered
    {
        confirm |= desk.click_cell(cell);
        turn_to_fit(&mut desk, ascent, hand, cell);
    }
    if confirm {
        confirm_play(&mut desk, &runtime);
    }
}

/// Turn the card in hand to fit `cell` when it fits there only turned: the nearest
/// rotation the rules would take. A card that fits as it is stays as it is.
fn turn_to_fit(
    desk: &mut ArchitectDesk,
    ascent: &observed_match::ascent::facility::AscentRules,
    hand: super::HandView,
    cell: observed_hex::HexCoord,
) {
    let Some(card) = desk.selected.and_then(|index| hand.deck.hand.get(index)) else {
        return;
    };
    if let Some(rotation) = super::fit::fitting_rotation(ascent, desk, *card, cell, desk.rotation) {
        desk.rotation = rotation;
    }
}

/// The floor the team's Observers are on: the lowest, among those still in the facility.
fn observers_floor(runtime: &HexWfcRuntime, desk: &ArchitectDesk) -> Option<u8> {
    let rules = runtime.ascent.as_ref()?.rules();
    rules
        .observers
        .values()
        .filter(|observer| {
            observer.team == desk.team
                && observer.state == observed_match::ascent::sim::ObserverState::Active
        })
        .map(|observer| observer.cell.level)
        .min()
}

/// Send the play aimed, if the rules would take it; otherwise keep it, with their reason.
pub(super) fn confirm_play(desk: &mut ArchitectDesk, runtime: &HexWfcRuntime) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    if let (Some(index), Some(target)) = (desk.selected, desk.aimed)
        && let Some(card) = hand.deck.hand.get(index)
    {
        let play = ArchitectCommand::Play {
            card: card.id,
            target,
            rotation: desk.rotation,
        };
        let refusal = ascent.session().architect_refusal(desk.seat, play);
        desk.settle(play, refusal);
    }
}

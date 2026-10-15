//! The Architect's desk: the chrome around the board, laid out as `architect_lab` lays
//! out its own.
//!
//! - **The top bar** names the seat and the team, says whether the hand is charged, and
//!   switches floors.
//! - **The side panel** holds the team's Observers, their requests and the button that
//!   answers them (`requests`), the climb (`stack`) and the key.
//! - **The hand** runs along the bottom: five cards, six with a claimed station, held
//!   fanned (`hand`), each a miniature of the real tile it will build (`cards`) with its
//!   road glyph, and the controls in a line beneath.
//! - **The card panel** stands at the right while a card is picked up: the tile large,
//!   where it is aimed and how it is turned, the rules' verdict, and the buttons that turn
//!   it, play it and put it down. A play is aimed and then confirmed, so the amber preview
//!   can be inspected before it is built.
//!
//! In the lab's palette (`observed_style::architect`). The UI belongs to the board's
//! camera, which draws over the world; `readout` keeps what it says current.

use bevy::prelude::*;
use bevy::ui::UiTargetCamera;
use observed_style::architect::{Role, color};

use super::board::BoardCamera;
use super::cards::{CardArt, HAND};
use crate::GameState;

/// The desk's measures, in pixels, which the board frames itself inside.
pub(super) const TOP_BAR: f32 = 56.0;
pub(super) const PANEL_WIDTH: f32 = 250.0;
pub(super) const CARD_PANEL_WIDTH: f32 = 270.0;
pub(super) const GAP: f32 = 16.0;
// Room for three detail lines, and one more for where the card fits (`fit::badge`).
pub(super) const CARD: Vec2 = Vec2::new(176.0, 230.0);
/// How much of a card in hand shows while it rests: its name, glyph and most of its tile.
/// The rest is below the window's edge, as a held hand is, and a card pointed at rises
/// whole (`hand`): the 2026-10-15 playtest found the hand took a third of the screen.
pub(super) const PEEK: f32 = 150.0;
pub(super) const HAND_HEIGHT: f32 = PEEK + 8.0;
/// A card's miniature, in the image's proportions.
const ART: Vec2 = Vec2::new(154.0, 98.0);
/// How far each card overlaps the one before it, as cards held in a hand do: six fit
/// beside the side panel at 1280 pixels (a claimed station's sixth card).
const OVERLAP: f32 = 22.0;
/// The road glyph in a card's corner, in pixels.
const GLYPH_SIZE: f32 = 28.0;

#[derive(Component)]
pub(super) struct DeskUi;

/// A text the desk keeps current.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Line {
    /// The side panel's heading: the team, or at the Rogue board who it can see.
    Heading,
    SeatName,
    Team,
    Phase,
    Floor,
    /// What the floor in view is, in a line (`observed_style::board_theme`).
    Motto,
    Pressure,
    /// An opening's floor: the team's claimed rewards and what it owes the Rogue, or at
    /// the Rogue board what each team owes it.
    Rewards,
    Observers,
    Requests,
    Message,
    CardName,
    CardDistrict,
    CardWhere,
    Verdict,
    /// Where the card in hand fits, across every floor (`fit`).
    CardFits,
}

/// Part of the desk only a team's Architect has: taken out at the Rogue board.
#[derive(Component)]
pub(super) struct TeamOnly;

/// One card's place in the hand.
#[derive(Component)]
pub(super) struct Slot(pub(super) usize);

/// A text on a card.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CardLine {
    Name,
    District,
    Detail,
    /// Where it fits: this floor, others, or not yet anywhere (`fit::badge`).
    Fit,
}

/// What a desk button does; `input` acts on the press.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DeskButton {
    FloorDown,
    FloorUp,
    /// To the nearest floor the card in hand fits on (`fit`).
    GoToFit,
    /// To the floor the team's Observers are on.
    Observers,
    /// Discard the card in hand and draw another, at the ordinary cooldown.
    Discard,
    TurnLeft,
    TurnRight,
    Play,
    Cancel,
    Answer,
    Look,
    /// The keys and the legend, on a card over the board (`chrome`).
    Help,
}

#[derive(Component)]
pub(super) struct CardPanel;

#[derive(Component)]
pub(super) struct PlayLabel;

/// A button's text, which names the key or the controller button (`words::button_label`).
#[derive(Component)]
pub(super) struct ButtonLabel(pub(super) DeskButton);

/// The list of controls, on the help card (`chrome`).
#[derive(Component)]
pub(super) struct ControlStrip;

pub(super) fn spawn(
    mut commands: Commands,
    camera: Query<Entity, With<BoardCamera>>,
    art: Option<Res<CardArt>>,
    existing: Query<(), With<DeskUi>>,
) {
    let (Ok(camera), Some(art)) = (camera.single(), art) else {
        return;
    };
    if !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            DeskUi,
            UiTargetCamera(camera),
            DespawnOnExit(GameState::HexWfc),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            top_bar(root);
            side_panel(root);
            hand(root, &art);
            card_panel(root);
            super::chrome::help_card(root);
            root.spawn((
                Line::Message,
                Text::new(""),
                text_font(15.0),
                TextColor(color(Role::Guardian)),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(TOP_BAR + 14.0),
                    left: px(PANEL_WIDTH + 24.0),
                    max_width: percent(53),
                    ..default()
                },
            ));
        });
}

fn text_font(size: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn label(text: &str, size: f32, role: Role) -> impl Bundle {
    (Text::new(text), text_font(size), TextColor(color(role)))
}

/// A bordered button saying what `action` does, its label `size` pixels high.
fn button_sized(parent: &mut ChildSpawnerCommands, action: DeskButton, grow: bool, size: f32) {
    let text = super::words::button_label(action, false);
    parent
        .spawn((
            action,
            Button,
            Node {
                padding: UiRect::axes(px(if size < 14.0 { 8.0 } else { 12.0 }), px(8)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                justify_content: JustifyContent::Center,
                flex_grow: if grow { 1.0 } else { 0.0 },
                ..default()
            },
            BackgroundColor(color(Role::Card)),
            BorderColor::all(color(Role::Border)),
        ))
        .with_children(|button| {
            // On one line: a label wrapped in a half-width button read as two buttons.
            let mut text = button.spawn((
                ButtonLabel(action),
                label(text, size, Role::Text),
                TextLayout::no_wrap(),
            ));
            if action == DeskButton::Play {
                text.insert(PlayLabel);
            }
        });
}

fn top_bar(root: &mut ChildSpawnerCommands) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            height: px(TOP_BAR),
            padding: UiRect::horizontal(px(20)),
            align_items: AlignItems::Center,
            column_gap: px(28),
            border: UiRect::bottom(px(2)),
            ..default()
        },
        BackgroundColor(color(Role::Panel)),
        BorderColor::all(color(Role::Border)),
        super::chrome::Edged,
    ))
    .with_children(|bar| {
        bar.spawn(Node {
            width: px(PANEL_WIDTH - 48.0),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|name| {
            name.spawn((Line::SeatName, label("", 22.0, Role::Text)));
            name.spawn((Line::Team, label("", 12.0, Role::Muted)));
        });
        // A fixed width, so the floor switcher does not move as the charge counts down.
        bar.spawn((
            Line::Phase,
            label("", 14.0, Role::Valid),
            TextLayout::no_wrap(),
            Node {
                width: px(190),
                ..default()
            },
        ));
        // The floor switcher, centred in what is left.
        bar.spawn(Node {
            flex_grow: 1.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|switcher| {
            // Large enough to be found: the 2026-10-10 playtest's Architect did not see
            // there was a way between floors at all.
            button_sized(switcher, DeskButton::FloorDown, false, 16.0);
            switcher
                .spawn(Node {
                    min_width: px(300),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|title| {
                    title.spawn((
                        Line::Floor,
                        label("", 16.0, Role::Text),
                        TextLayout::no_wrap(),
                    ));
                    title.spawn((
                        Line::Motto,
                        label("", 11.0, Role::Muted),
                        TextLayout::no_wrap(),
                    ));
                });
            button_sized(switcher, DeskButton::FloorUp, false, 16.0);
        });
        bar.spawn(Node {
            width: px(PANEL_WIDTH - 48.0),
            ..default()
        });
    });
}

fn side_panel(root: &mut ChildSpawnerCommands) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(TOP_BAR),
            bottom: px(0),
            width: px(PANEL_WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            padding: UiRect::all(px(18)),
            border: UiRect::right(px(2)),
            ..default()
        },
        BackgroundColor(color(Role::Panel)),
        BorderColor::all(color(Role::Border)),
        super::chrome::Edged,
    ))
    .with_children(|panel| {
        panel.spawn((Line::Heading, label("THE TEAM", 12.0, Role::Muted)));
        panel.spawn((Line::Observers, label("", 13.0, Role::Text)));
        panel.spawn((Line::Pressure, label("", 12.0, Role::Guardian)));
        panel.spawn((Line::Rewards, label("", 12.0, Role::Fixture)));
        // To the team: its floor, and (a team's alone) its eyes, side by side.
        panel
            .spawn(Node {
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                button_sized(row, DeskButton::Observers, true, 12.0);
                row.spawn((
                    TeamOnly,
                    Node {
                        flex_grow: 1.0,
                        ..default()
                    },
                ))
                .with_children(|look| button_sized(look, DeskButton::Look, true, 12.0));
            });
        // A team's alone: its requests. The Rogue board has none.
        panel
            .spawn((
                TeamOnly,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    margin: UiRect::top(px(6)),
                    ..default()
                },
            ))
            .with_children(|team| {
                team.spawn(label("REQUESTS", 12.0, Role::Muted));
                team.spawn((Line::Requests, label("", 12.0, Role::Text)));
                button_sized(team, DeskButton::Answer, false, 12.0);
            });
        panel.spawn((
            label("THE CLIMB  (click a floor)", 12.0, Role::Muted),
            Node {
                margin: UiRect::top(px(10)),
                ..default()
            },
        ));
        // Every floor at once: the stack's camera draws into this space.
        panel.spawn((
            super::stack::StackSpace,
            Node {
                width: percent(100),
                height: px(240),
                ..default()
            },
        ));
        // The Architect's corner of the table: the deck, the hourglass, the chips (`tray`).
        panel.spawn((
            super::tray::TraySpace,
            Node {
                width: percent(100),
                height: px(118),
                margin: UiRect::top(Val::Auto),
                ..default()
            },
        ));
        // The key and the controls are a card over the board, on H (`chrome`): seventeen
        // lines of legend here crowded everything above them.
        panel
            .spawn(Node::default())
            .with_children(|foot| button_sized(foot, DeskButton::Help, true, 12.0));
    });
}

fn hand(root: &mut ChildSpawnerCommands, art: &CardArt) {
    // The hand, held (`hand`): the cards overlap, fanned, and each is framed in its
    // district's colour, with its number key, its road glyph and its tile in a window.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: px(PANEL_WIDTH),
        right: px(0),
        // Held low: only the top of each card shows until it is pointed at.
        bottom: px(PEEK - CARD.y),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|row| {
        for index in 0..HAND {
            row.spawn((
                Slot(index),
                Button,
                super::hand::CardMotion::default(),
                UiTransform::default(),
                ZIndex(i32::try_from(index).unwrap_or(0)),
                Node {
                    width: px(CARD.x),
                    height: px(CARD.y),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4),
                    padding: UiRect::all(px(9)),
                    margin: UiRect::left(px(if index == 0 { 0.0 } else { -OVERLAP })),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(color(Role::Card)),
                BorderColor::all(color(Role::Border)),
            ))
            .with_children(|card| {
                card.spawn(Node {
                    column_gap: px(7),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|head| {
                    // The number key, as a keycap.
                    head.spawn((
                        Node {
                            padding: UiRect::axes(px(5), px(0)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BorderColor::all(color(Role::Border)),
                    ))
                    .with_children(|key| {
                        key.spawn(label(&format!("{}", index + 1), 12.0, Role::Muted));
                    });
                    // The road glyph on the left, where the card overlapping this one
                    // never covers it.
                    head.spawn((
                        super::hand::CardGlyph(index),
                        ImageNode::default(),
                        Node {
                            width: px(GLYPH_SIZE),
                            height: px(GLYPH_SIZE),
                            ..default()
                        },
                    ));
                    head.spawn((CardLine::Name, label("", 14.0, Role::Text)));
                });
                card.spawn((CardLine::District, label("", 10.0, Role::Muted)));
                // The tile itself, drawn by the card's own camera (`cards`), in a window.
                card.spawn((
                    Node {
                        width: px(ART.x),
                        height: px(ART.y),
                        margin: UiRect::vertical(px(2)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(color(Role::Background)),
                    BorderColor::all(color(Role::Border)),
                ))
                .with_children(|window| {
                    window.spawn((
                        ImageNode::new(art.images[index].clone()),
                        Node {
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                    ));
                });
                card.spawn((CardLine::Detail, label("", 11.0, Role::Muted)));
                // Where it fits, as a badge: green on this floor.
                card.spawn((
                    super::hand::CardPill(index),
                    Node {
                        padding: UiRect::axes(px(7), px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        align_self: AlignSelf::FlexStart,
                        ..default()
                    },
                    BackgroundColor(color(Role::Card)),
                ))
                .with_children(|pill| {
                    pill.spawn((CardLine::Fit, label("", 10.5, Role::Valid)));
                });
            });
        }
    });
}

/// The card picked up, at the right: what it is, where it is aimed, the rules' verdict,
/// and turn, play, discard or put it down. The card itself shows the tile, raised from the
/// hand, so the panel does not show it again; and it ends above the hand.
fn card_panel(root: &mut ChildSpawnerCommands) {
    root.spawn((
        CardPanel,
        Node {
            position_type: PositionType::Absolute,
            right: px(GAP),
            top: px(TOP_BAR + GAP),
            width: px(CARD_PANEL_WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(9),
            padding: UiRect::all(px(16)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(color(Role::Panel)),
        BorderColor::all(color(Role::Border)),
        Visibility::Hidden,
    ))
    .with_children(|panel| {
        panel.spawn((Line::CardName, label("", 20.0, Role::Text)));
        panel.spawn((Line::CardDistrict, label("", 12.0, Role::Muted)));
        panel.spawn((Line::CardWhere, label("", 13.0, Role::Muted)));
        panel.spawn((Line::Verdict, label("", 15.0, Role::Valid)));
        panel.spawn((Line::CardFits, label("", 12.0, Role::Text)));
        // Only while the card fits somewhere other than this floor (`chrome`).
        panel
            .spawn((super::chrome::GoToFitRow, Node::default()))
            .with_children(|row| button_sized(row, DeskButton::GoToFit, true, 12.0));
        panel
            .spawn(Node {
                column_gap: px(6),
                margin: UiRect::top(px(4)),
                ..default()
            })
            .with_children(|row| {
                button_sized(row, DeskButton::TurnLeft, false, 13.0);
                button_sized(row, DeskButton::Play, true, 13.0);
                button_sized(row, DeskButton::TurnRight, false, 13.0);
            });
        panel
            .spawn(Node {
                column_gap: px(6),
                ..default()
            })
            .with_children(|row| {
                button_sized(row, DeskButton::Discard, true, 12.0);
                button_sized(row, DeskButton::Cancel, true, 12.0);
            });
        panel.spawn(label(
            "Click a cell to aim; click it again, or Space, to play.",
            11.0,
            Role::Muted,
        ));
    });
}

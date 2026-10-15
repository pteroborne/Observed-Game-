//! What the desk shows only when it is wanted.
//!
//! The 2026-10-15 playtest found the desk cluttered: a seventeen-line key filled the foot
//! of the side panel, a line of controls ran under the hand, and the card panel offered to
//! go to another floor even when the card fitted this one. So:
//!
//! - **The help card**: the legend and the controls together, on a card over the board,
//!   shown by H or its button and put away by either, or by Esc.
//! - **Go to a floor it fits**: on the card panel only while the card picked up fits
//!   somewhere, and not on the floor in view.

use bevy::color::Mix;
use bevy::prelude::*;
use observed_match::ascent::sim::District;
use observed_style::architect::{Role, color};
use observed_style::board_theme::board_theme;

use super::ArchitectDesk;
use super::desk::{CARD_PANEL_WIDTH, ControlStrip, GAP, PANEL_WIDTH, TOP_BAR};
use crate::hex_wfc::sim::HexWfcRuntime;

/// The help card.
#[derive(Component)]
pub(super) struct HelpCard;

/// A panel whose edge is drawn in the floor in view's accent, so the desk is dressed as the
/// floor it shows (`observed_style::board_theme`).
#[derive(Component)]
pub(super) struct Edged;

/// The card panel's row holding "go to a floor it fits".
#[derive(Component)]
pub(super) struct GoToFitRow;

/// What every mark on the board means.
pub(super) const LEGEND: &str = "Cyan pawn      an Observer\n\
Red pyramid    a Guardian\n\
Red eye        a Rogue sensor\n\
Blue tiles     plan, not walked\n\
Thin blue road a plan's way through\n\
Gold stack     the generator\n\
Cyan plinth    a station\n\
Gold base      a wonder to claim\n\
Barred red     a sealed lair\n\
Red diamond    a Rogue tile\n\
Green flag     the goal\n\
Road           cyan yours, amber rival\n\
Green ring     can build here\n\
Red ring       a contradiction\n\
Red beacon     the next to collapse\n\
Violet ring    the prison lobby\n\
Chevron        a stair or ramp\n\
Lamp           a light; dark, no power\n\
Dust, rain...  the floor's air, nothing more\n\
\n\
BY THE BOARD (lower left)\n\
Card stack     cards left to draw\n\
Hourglass      the cooldown\n\
Gold chip      a wonder claimed\n\
Red chip       owed to the Rogue";

fn text(said: &str, size: f32, role: Role) -> impl Bundle {
    (
        Text::new(said),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color(role)),
    )
}

/// The help card, hidden: a panel over the board, legend on the left and controls on the
/// right.
pub(super) fn help_card(root: &mut ChildSpawnerCommands) {
    root.spawn((
        HelpCard,
        Node {
            position_type: PositionType::Absolute,
            left: px(PANEL_WIDTH + GAP * 2.0),
            right: px(CARD_PANEL_WIDTH + GAP * 2.0),
            top: px(TOP_BAR + GAP * 2.0),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            padding: UiRect::all(px(20)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(12)),
            ..default()
        },
        BackgroundColor(color(Role::Panel).with_alpha(0.96)),
        BorderColor::all(color(Role::Selected)),
        ZIndex(60),
        Visibility::Hidden,
    ))
    .with_children(|card| {
        card.spawn(text("KEYS AND LEGEND", 18.0, Role::Text));
        card.spawn(text("H or Esc to put away", 11.0, Role::Muted));
        card.spawn(Node {
            column_gap: px(28),
            ..default()
        })
        .with_children(|columns| {
            columns
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|legend| {
                    legend.spawn(text("ON THE BOARD", 12.0, Role::Selected));
                    legend.spawn(text(LEGEND, 12.0, Role::Text));
                });
            columns
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|controls| {
                    controls.spawn(text("CONTROLS", 12.0, Role::Selected));
                    controls.spawn((ControlStrip, text("", 12.0, Role::Text)));
                });
        });
    });
}

/// Show the help card while it is wanted, and "go to a floor it fits" only while the card
/// picked up fits somewhere other than the floor in view.
pub(super) fn sync(
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    fit: Option<Res<super::fit::HandFit>>,
    mut help: Query<&mut Visibility, With<HelpCard>>,
    mut go_to: Query<&mut Node, With<GoToFitRow>>,
    mut edges: Query<&mut BorderColor, With<Edged>>,
) {
    let floors = runtime.match_state.facility.config.levels;
    let accent = board_theme(District::for_floor(desk.floor, floors).register()).accent;
    let edge = BorderColor::all(color(Role::Border).mix(&accent, 0.55));
    for mut border in &mut edges {
        if *border != edge {
            *border = edge;
        }
    }
    let wanted = if desk.help {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut help {
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
    let card_fit = desk
        .selected
        .and_then(|index| fit.as_ref().and_then(|fit| fit.cards.get(index)));
    let here = super::fit::badge(card_fit, desk.floor, floors).1;
    let elsewhere = card_fit.and_then(|fit| fit.nearest_other(desk.floor));
    let display = if !here && elsewhere.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut go_to {
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_legend_is_ascii_and_names_every_mark_once() {
        assert!(LEGEND.is_ascii());
        let lines: Vec<&str> = LEGEND.lines().collect();
        let marks: Vec<&str> = lines
            .iter()
            .filter(|line| line.contains("  "))
            .map(|line| line.split("  ").next().unwrap_or(""))
            .collect();
        let names: std::collections::BTreeSet<&str> = marks.iter().copied().collect();
        assert_eq!(names.len(), marks.len(), "a mark named twice");
    }
}

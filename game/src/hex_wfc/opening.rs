//! The opening, as the players see it (`observed_match::ascent::plan`).
//!
//! A match opens with ninety seconds in which the bodies stand and the Architects lay
//! floor one's route from each team's corner to the stair. A body sees a banner, top
//! centre under the notice line: the clock, and how far its Architect's route is from the
//! stair. It stays, without the clock, while the route is still short after the opening,
//! so a team walking up to an unfinished route knows why it stops. The Architect reads the
//! same words on the desk (`architect::readout`).

use bevy::prelude::*;
use observed_match::ascent::sim::TeamId as AscentTeam;

use super::architect::ArchitectDesk;
use super::sim::HexWfcRuntime;
use crate::GameState;
use crate::view::theme::{ACCENT, DIM, PANEL, TITLE};

/// The opening's clock, from ticks left at sixty a second: minutes and seconds.
#[must_use]
pub(super) fn clock(ticks_left: u64) -> String {
    let seconds = ticks_left.div_ceil(60);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// How far a team's route is from the stair, as a line: `None` without one to report.
#[must_use]
pub(super) fn route(gap: Option<u32>) -> Option<String> {
    match gap? {
        0 => Some("ROUTE OPEN TO THE STAIR".to_owned()),
        1 => Some("ROUTE: 1 TILE TO THE STAIR".to_owned()),
        tiles => Some(format!("ROUTE: {tiles} TILES TO THE STAIR")),
    }
}

/// What the banner says to a body, given the clock (while the opening lasts) and its
/// team's gap; `None` when there is nothing to say.
#[must_use]
pub(super) fn banner(ticks_left: Option<u64>, gap: Option<u32>) -> Option<(String, String)> {
    let route = route(gap);
    match ticks_left {
        Some(left) => Some((
            format!("PLANNING  {}", clock(left)),
            format!(
                "Your Architect is laying the route to the stair.{}",
                route.map(|line| format!("\n{line}")).unwrap_or_default()
            ),
        )),
        None if gap.is_some_and(|tiles| tiles > 0) => Some((
            "THE ROUTE IS NOT FINISHED".to_owned(),
            route.unwrap_or_default(),
        )),
        None => None,
    }
}

/// A local match without an opening: for a check that compares the match against a
/// bare physical step, which an opening's standing bodies would part from. Evidence
/// captures other than the Architect's go without one too (`sim::setup_runtime`), so
/// what they stage happens from the first tick as it always has.
#[derive(Resource, Default)]
pub(crate) struct WithoutOpening;

#[derive(Component)]
pub(super) struct OpeningBanner;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum BannerLine {
    Title,
    Detail,
}

pub(super) fn setup(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(GameState::HexWfc),
            Node {
                position_type: PositionType::Absolute,
                top: px(70),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(30),
            Name::new("Opening banner"),
        ))
        .with_children(|row| {
            row.spawn((
                OpeningBanner,
                Node {
                    max_width: percent(34),
                    padding: UiRect::axes(px(16), px(10)),
                    border_radius: BorderRadius::all(px(3)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    ..default()
                },
                BackgroundColor(PANEL),
                Visibility::Hidden,
            ))
            .with_children(|panel| {
                for (line, size, color) in [
                    (BannerLine::Title, 22.0, ACCENT),
                    (BannerLine::Detail, 14.0, DIM),
                ] {
                    panel.spawn((
                        line,
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(size),
                            ..default()
                        },
                        TextColor(if line == BannerLine::Title {
                            color
                        } else {
                            TITLE
                        }),
                        TextLayout::justify(Justify::Center),
                    ));
                }
            });
        });
}

/// Show the banner to a body while there is something to say. At the desk the desk says
/// it.
pub(super) fn sync(
    runtime: Res<HexWfcRuntime>,
    desk: Option<Res<ArchitectDesk>>,
    mut banner_panel: Query<&mut Visibility, With<OpeningBanner>>,
    mut lines: Query<(&BannerLine, &mut Text)>,
) {
    let Ok(mut visibility) = banner_panel.single_mut() else {
        return;
    };
    let said = runtime
        .ascent
        .as_ref()
        .filter(|_| desk.is_none())
        .and_then(|ascent| {
            let team = AscentTeam(runtime.local().team.0);
            banner(
                ascent.opening().map(|(_, left)| left),
                ascent.rules().opening_gap(team),
            )
        });
    let wanted = if said.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if *visibility != wanted {
        *visibility = wanted;
    }
    let Some((title, detail)) = said else {
        return;
    };
    for (line, mut text) in &mut lines {
        let wanted = match line {
            BannerLine::Title => &title,
            BannerLine::Detail => &detail,
        };
        if text.0 != *wanted {
            text.0.clone_from(wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_counts_down_in_minutes_and_seconds() {
        assert_eq!(clock(90 * 60), "1:30");
        assert_eq!(clock(61 * 60 + 1), "1:02");
        assert_eq!(clock(1), "0:01");
        assert_eq!(clock(0), "0:00");
    }

    #[test]
    fn the_route_line_counts_tiles() {
        assert_eq!(route(None), None);
        assert_eq!(route(Some(0)).as_deref(), Some("ROUTE OPEN TO THE STAIR"));
        assert_eq!(
            route(Some(1)).as_deref(),
            Some("ROUTE: 1 TILE TO THE STAIR")
        );
        assert_eq!(
            route(Some(7)).as_deref(),
            Some("ROUTE: 7 TILES TO THE STAIR")
        );
    }

    /// After the opening the banner stays only while the route is short.
    #[test]
    fn the_banner_outlives_the_clock_only_while_the_route_is_short() {
        let (title, detail) = banner(Some(600), Some(3)).expect("in the opening");
        assert_eq!(title, "PLANNING  0:10");
        assert!(detail.ends_with("ROUTE: 3 TILES TO THE STAIR"));
        assert_eq!(
            banner(None, Some(2)).map(|(t, _)| t).as_deref(),
            Some("THE ROUTE IS NOT FINISHED")
        );
        assert_eq!(banner(None, Some(0)), None);
        assert_eq!(banner(None, None), None);
    }

    /// A body in an opening match sees the clock and its route; at the desk, the desk
    /// says it instead.
    #[test]
    fn a_body_in_an_opening_sees_the_banner() {
        use bevy::ecs::system::RunSystemOnce;
        let mut runtime = crate::hex_wfc::view::tests::test_runtime();
        let local = runtime.local_player;
        runtime.ascent =
            crate::hex_wfc::ascent::opening_rules_for(&mut runtime.match_state, local, None);
        assert!(runtime.ascent.is_some(), "the fixture opens");
        let mut world = World::new();
        world.insert_resource(runtime);
        world.run_system_once(setup).expect("setup runs");
        world.flush();
        world.run_system_once(sync).expect("sync runs");
        let shown = world
            .query_filtered::<&Visibility, With<OpeningBanner>>()
            .single(&world)
            .copied()
            .expect("one banner");
        assert_eq!(shown, Visibility::Inherited);
        let texts: Vec<String> = world
            .query::<(&BannerLine, &Text)>()
            .iter(&world)
            .map(|(_, text)| text.0.clone())
            .collect();
        assert!(texts.iter().any(|t| t == "PLANNING  1:30"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("TO THE STAIR")),
            "{texts:?}"
        );
    }

    #[test]
    fn everything_it_prints_is_ascii() {
        let printed = [banner(Some(5400), Some(12)), banner(None, Some(1))];
        for (title, detail) in printed.into_iter().flatten() {
            assert!(title.is_ascii() && detail.is_ascii(), "{title} / {detail}");
        }
    }
}

//! The opening, as the players see it (`observed_match::ascent::plan`).
//!
//! On the hexagon a ring road runs round floor one's edge, and everyone moves from the
//! first tick: the Observers run the ring while their Architect builds a way in from it to
//! the stair. Elsewhere the match opens with ninety seconds in which the bodies stand and
//! the Architects lay the route. A body sees a banner, top centre under the notice line:
//! the clock while there is one, and how far its Architect's route is from the stair, until
//! it is open. The Architect reads the same words on the desk (`architect::readout`).
//!
//! The opening's wonders and lairs are news to a body as they happen: a notice when a team
//! claims a wonder, saying what it gives the body's own Architect, and a warning when a
//! lair on its floor lets its Guardian out (`read_news`).

use bevy::prelude::*;
use observed_match::ascent::plan::WonderKind;
use observed_match::ascent::sim::TeamId as AscentTeam;

use super::architect::ArchitectDesk;
use super::hud::play::HudNotice;
use super::hud::words::Tone;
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

/// What the banner says to a body, given the clock (while the opening lasts), its team's
/// gap, and whether floor one has a ring road to run; `None` when there is nothing to say.
#[must_use]
pub(super) fn banner(
    ticks_left: Option<u64>,
    gap: Option<u32>,
    ring: bool,
) -> Option<(String, String)> {
    let route = route(gap);
    match ticks_left {
        None if ring && gap.is_some_and(|tiles| tiles > 0) => Some((
            "RUN THE RING".to_owned(),
            format!(
                "Your Architect is building the way in to the stair.\n{}",
                route.unwrap_or_default()
            ),
        )),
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

/// What a body has been told of the opening's wonders and lairs: who had claimed each
/// wonder, and whether each lair was open. Empty until the first look, which tells nothing.
#[derive(Resource, Default)]
pub(super) struct Heard {
    wonders: Vec<Option<AscentTeam>>,
    lairs: Vec<bool>,
}

/// The news since `heard`, for a body of `team` on `floor`: a lair opening on its floor
/// first, as it is a danger, then a wonder claimed. `wonders` and `lairs` are as they now
/// stand: each wonder's kind and claim, each lair's floor and whether it is open.
#[must_use]
pub(super) fn news(
    heard: &Heard,
    wonders: &[(WonderKind, Option<AscentTeam>)],
    lairs: &[(u8, bool)],
    team: AscentTeam,
    floor: u8,
) -> Option<(&'static str, Tone)> {
    let opened = lairs.iter().enumerate().any(|(index, &(level, open))| {
        open && level == floor && heard.lairs.get(index) == Some(&false)
    });
    if opened {
        return Some((
            "A lair has opened: a Guardian is loose on this floor",
            Tone::Against,
        ));
    }
    wonders
        .iter()
        .enumerate()
        .filter(|&(index, &(_, claim))| claim.is_some() && heard.wonders.get(index) == Some(&None))
        .map(|(_, &(kind, claim))| {
            if claim == Some(team) {
                let said = match kind {
                    WonderKind::Generator => "Generator claimed: your Architect recharges faster",
                    WonderKind::Station => "Station claimed: your Architect holds one more card",
                    WonderKind::Archive => "Archive claimed: your Architect discards for free",
                };
                (said, Tone::Good)
            } else {
                ("The rival team has claimed a wonder", Tone::Against)
            }
        })
        .next()
}

/// Tell a body of the opening's wonders and lairs as they change. At the desk the desk's
/// tokens and rewards line say it.
pub(super) fn read_news(
    runtime: Res<HexWfcRuntime>,
    desk: Option<Res<ArchitectDesk>>,
    time: Res<Time>,
    mut heard: ResMut<Heard>,
    mut notice: ResMut<HudNotice>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let rules = ascent.rules();
    let wonders: Vec<(WonderKind, Option<AscentTeam>)> = rules
        .wonders
        .iter()
        .map(|wonder| (wonder.kind, wonder.claimed_by))
        .collect();
    let lairs: Vec<(u8, bool)> = rules
        .lairs
        .iter()
        .map(|lair| {
            let level = lair.cells.iter().next().map_or(0, |cell| cell.level);
            (level, lair.released.is_some())
        })
        .collect();
    if desk.is_none() && runtime.local().in_facility() {
        let local = runtime.local();
        if let Some((said, tone)) = news(
            &heard,
            &wonders,
            &lairs,
            AscentTeam(local.team.0),
            local.cell.level,
        ) {
            notice.show(said, tone, time.elapsed_secs_f64());
        }
    }
    heard.wonders = wonders.into_iter().map(|(_, claim)| claim).collect();
    heard.lairs = lairs.into_iter().map(|(_, open)| open).collect();
}

pub(super) fn setup(mut commands: Commands) {
    commands.insert_resource(Heard::default());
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
                ascent
                    .opening_floor()
                    .is_some_and(|floor| !floor.ring.is_empty()),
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
        let (title, detail) = banner(Some(600), Some(3), false).expect("in the opening");
        assert_eq!(title, "PLANNING  0:10");
        assert!(detail.ends_with("ROUTE: 3 TILES TO THE STAIR"));
        assert_eq!(
            banner(None, Some(2), false).map(|(t, _)| t).as_deref(),
            Some("THE ROUTE IS NOT FINISHED")
        );
        assert_eq!(banner(None, Some(0), false), None);
        assert_eq!(banner(None, None, false), None);
    }

    /// On the ring there is no clock: a body is told to run the ring while the way in is
    /// built, and nothing once it is open.
    #[test]
    fn on_the_ring_a_body_runs_it_while_the_way_in_is_built() {
        let (title, detail) = banner(None, Some(4), true).expect("a route to wait for");
        assert_eq!(title, "RUN THE RING");
        assert!(detail.ends_with("ROUTE: 4 TILES TO THE STAIR"), "{detail}");
        assert_eq!(banner(None, Some(0), true), None);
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

    /// A body hears of a claim once, in words for its own team or the rival's, and of a
    /// lair only on its own floor; the first look tells nothing.
    #[test]
    fn a_body_hears_of_claims_and_of_lairs_on_its_floor() {
        let us = AscentTeam(0);
        let them = AscentTeam(1);
        let quiet = [(WonderKind::Station, None)];
        assert_eq!(
            news(
                &Heard::default(),
                &[(WonderKind::Station, Some(us))],
                &[(0, true)],
                us,
                0
            ),
            None
        );
        let heard = Heard {
            wonders: vec![None],
            lairs: vec![false],
        };
        assert_eq!(
            news(
                &heard,
                &[(WonderKind::Station, Some(us))],
                &[(0, false)],
                us,
                0
            ),
            Some((
                "Station claimed: your Architect holds one more card",
                Tone::Good
            ))
        );
        assert_eq!(
            news(
                &heard,
                &[(WonderKind::Station, Some(them))],
                &[(0, false)],
                us,
                0
            ),
            Some(("The rival team has claimed a wonder", Tone::Against))
        );
        assert_eq!(
            news(&heard, &quiet, &[(0, true)], us, 0).map(|(_, tone)| tone),
            Some(Tone::Against)
        );
        assert_eq!(news(&heard, &quiet, &[(0, true)], us, 1), None);
        let told = Heard {
            wonders: vec![Some(us)],
            lairs: vec![true],
        };
        assert_eq!(
            news(
                &told,
                &[(WonderKind::Station, Some(us))],
                &[(0, true)],
                us,
                0
            ),
            None
        );
    }

    #[test]
    fn everything_it_prints_is_ascii() {
        let printed = [
            banner(Some(5400), Some(12), false),
            banner(None, Some(1), false),
            banner(None, Some(4), true),
        ];
        for (title, detail) in printed.into_iter().flatten() {
            assert!(title.is_ascii() && detail.is_ascii(), "{title} / {detail}");
        }
        let heard = Heard {
            wonders: vec![None; 3],
            lairs: vec![false],
        };
        for team in [AscentTeam(0), AscentTeam(1)] {
            for kind in WonderKind::ALL {
                let (said, _) = news(&heard, &[(kind, Some(AscentTeam(0)))], &[], team, 0)
                    .expect("news of a claim");
                assert!(said.is_ascii(), "{said}");
            }
        }
        let (said, _) = news(&heard, &[], &[(0, true)], AscentTeam(0), 0).expect("a lair");
        assert!(said.is_ascii(), "{said}");
    }
}

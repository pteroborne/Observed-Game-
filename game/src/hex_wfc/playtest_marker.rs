//! Playtest markers: one key press saves what the player sees and where they are.
//!
//! A playtest report that says "the Guardian sank into a ramp" cannot be reproduced
//! without the seed, the tick and the pose, and the 2026-10-07 solo report had none of
//! them (`docs/playtests/2026-10-07-solo-quality.md`). Pressing [`MARKER_KEY`] in a match
//! writes a numbered screenshot and a JSON record beside it: build and content identity,
//! seed, tick, the viewed body's pose and cell, every major Guardian's feet and status,
//! and the recent frame times, so "that hitched" carries its own measurement.
//!
//! This is presentation-side tooling. It reads the runtime and never writes to it, so a
//! marker changes no simulation input, digest or LAN identity.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use observed_core::PlayerId;
use observed_hex::HexCoord;
use observed_match::hex_wfc::{
    HEX_INPUT_VERSION, HexBodyPlace, HexGuardianState, HexReleasedGuardian, HexWfcMatch,
};
use serde::Serialize;

use super::sim::HexWfcRuntime;
use crate::GameState;
use crate::view::components::GameCam;

/// Not rebindable: it is a reporting tool, not a game action, and a fixed key keeps the
/// playtest checklist's instructions true for every profile.
pub(super) const MARKER_KEY: KeyCode = KeyCode::F8;
/// Five seconds at 60 fps: long enough to contain a hitch the player reacted to.
const RECENT_FRAMES: usize = 300;
/// The confirmation waits this many frames so the screenshot does not contain it.
const NOTICE_DELAY_FRAMES: u8 = 4;
const NOTICE_SECONDS: f32 = 3.0;

/// Recent real frame durations, in microseconds, oldest first.
#[derive(Resource, Default)]
pub(super) struct RecentFrames(VecDeque<u64>);

/// One directory per game launch, created on the first marker or match report.
#[derive(Resource, Default)]
pub(super) struct MarkerSession {
    directory: Option<PathBuf>,
    count: u16,
}

impl MarkerSession {
    /// This launch's directory, created if it does not exist yet. `None`, with a warning,
    /// when it cannot be created.
    pub(super) fn directory(&mut self) -> Option<PathBuf> {
        // Tests that run whole matches would otherwise write into the player's own
        // config folder: only a test that chose a folder of its own may write.
        #[cfg(test)]
        if crate::settings::TEST_CONFIG_DIR.with(|path| path.borrow().is_none()) {
            return None;
        }
        let directory = self
            .directory
            .get_or_insert_with(|| {
                crate::settings::config_dir()
                    .join("playtest_markers")
                    .join(format!("session-{}", unix_now()))
            })
            .clone();
        match std::fs::create_dir_all(&directory) {
            Ok(()) => Some(directory),
            Err(error) => {
                warn!("playtest markers: create {}: {error}", directory.display());
                None
            }
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[derive(Component)]
pub(super) struct MarkerNotice {
    delay: u8,
    remaining: f32,
}

#[derive(Serialize)]
pub(super) struct MarkerRecord {
    pub(super) marker: u16,
    pub(super) unix_seconds: u64,
    pub(super) build_version: &'static str,
    pub(super) input_version: u16,
    pub(super) simulation_content_hash: String,
    pub(super) seed: u64,
    pub(super) tick: u64,
    pub(super) status: String,
    pub(super) networked: bool,
    pub(super) ascent: bool,
    pub(super) presentation_preset: String,
    pub(super) local_player: u32,
    pub(super) viewed_player: u32,
    pub(super) body: Option<MarkerBody>,
    pub(super) camera: Option<MarkerCamera>,
    pub(super) majors: Vec<MarkerMajor>,
    pub(super) frames: MarkerFrames,
    /// The match's pacing so far, for an Ascent match (`pacing`).
    pub(super) pacing: Option<super::pacing::PacingReport>,
}

#[derive(Serialize)]
pub(super) struct MarkerBody {
    pub(super) team: u32,
    pub(super) place: &'static str,
    pub(super) cell: [u32; 3],
    pub(super) cell_revision: Option<u32>,
    pub(super) presented_revision: Option<u32>,
    pub(super) position: [f32; 3],
    pub(super) yaw: f32,
    pub(super) pitch: f32,
}

#[derive(Serialize)]
pub(super) struct MarkerCamera {
    pub(super) translation: [f32; 3],
    pub(super) forward: [f32; 3],
}

#[derive(Serialize)]
pub(super) struct MarkerMajor {
    /// `None` for the match's own Guardian; otherwise the rules' id for a released one.
    pub(super) released_id: Option<u16>,
    pub(super) cell: [u32; 3],
    pub(super) feet: [f32; 3],
    pub(super) status: String,
    pub(super) target: Option<u32>,
    /// Plan-view and vertical distance from the viewed body, when it is in the facility.
    pub(super) from_body: Option<[f32; 2]>,
}

#[derive(Serialize, Default)]
pub(super) struct MarkerFrames {
    pub(super) samples: usize,
    pub(super) median_microseconds: u64,
    pub(super) maximum_microseconds: u64,
    /// Frames longer than 33.33 ms in the window: the budget's event threshold.
    pub(super) over_33ms: usize,
    pub(super) recent_microseconds: Vec<u64>,
}

pub(super) fn configure(app: &mut App) {
    app.init_resource::<RecentFrames>()
        .init_resource::<MarkerSession>()
        .add_systems(
            Update,
            (record_frame, place_marker, show_notice)
                .chain()
                .run_if(in_state(GameState::HexWfc)),
        );
}

fn record_frame(time: Res<Time<Real>>, mut frames: ResMut<RecentFrames>) {
    let micros = u64::try_from(time.delta().as_micros()).unwrap_or(u64::MAX);
    if frames.0.len() == RECENT_FRAMES {
        frames.0.pop_front();
    }
    frames.0.push_back(micros);
}

fn place_marker(
    mut commands: Commands,
    keyboard: Res<ButtonInput<KeyCode>>,
    runtime: Option<Res<HexWfcRuntime>>,
    (settings, frames, pacing): (
        Res<crate::settings::Settings>,
        Res<RecentFrames>,
        Res<super::pacing::MatchPacing>,
    ),
    camera: Query<&GlobalTransform, With<GameCam>>,
    mut session: ResMut<MarkerSession>,
) {
    if !keyboard.just_pressed(MARKER_KEY) {
        return;
    }
    let Some(runtime) = runtime else {
        return;
    };
    let unix_seconds = unix_now();
    let Some(directory) = session.directory() else {
        return;
    };
    session.count = session.count.saturating_add(1);
    let mut record = marker_record(
        &runtime,
        session.count,
        unix_seconds,
        &frames.0,
        camera.single().ok(),
    );
    record.presentation_preset = format!("{:?}", settings.presentation_preset);
    if !pacing.ledger.bodies.is_empty() {
        record.pacing = Some(super::pacing::report(&pacing));
    }
    let stem = format!("marker-{:03}", record.marker);
    let json_path = directory.join(format!("{stem}.json"));
    let written = serde_json::to_string_pretty(&record)
        .map_err(|error| error.to_string())
        .and_then(|json| std::fs::write(&json_path, json).map_err(|error| error.to_string()));
    if let Err(error) = written {
        warn!("playtest marker: write {}: {error}", json_path.display());
        return;
    }
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(directory.join(format!("{stem}.png"))));
    info!(
        "playtest marker {} saved: seed {} tick {} in {}",
        record.marker,
        record.seed,
        record.tick,
        directory.display()
    );
    commands.spawn((
        MarkerNotice {
            delay: NOTICE_DELAY_FRAMES,
            remaining: NOTICE_SECONDS,
        },
        Text::new(format!(
            "Marker {} saved - tick {}\n{}",
            record.marker,
            record.tick,
            directory.display()
        )),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::srgb(0.88, 0.95, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            right: px(18),
            bottom: px(18),
            padding: UiRect::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.008, 0.018, 0.035, 0.85)),
        GlobalZIndex(60),
        Visibility::Hidden,
        DespawnOnExit(GameState::HexWfc),
    ));
}

fn show_notice(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut notices: Query<(Entity, &mut MarkerNotice, &mut Visibility)>,
) {
    for (entity, mut notice, mut visibility) in &mut notices {
        if notice.delay > 0 {
            notice.delay -= 1;
            if notice.delay == 0 {
                *visibility = Visibility::Inherited;
            }
            continue;
        }
        notice.remaining -= time.delta_secs();
        if notice.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Everything the marker records except the presentation preset, which lives in settings.
pub(super) fn marker_record(
    runtime: &HexWfcRuntime,
    marker: u16,
    unix_seconds: u64,
    frames: &VecDeque<u64>,
    camera: Option<&GlobalTransform>,
) -> MarkerRecord {
    let game = &runtime.match_state;
    let viewed = runtime.viewed_player.unwrap_or(runtime.local_player);
    let body = game.players.get(&viewed).map(|player| MarkerBody {
        team: u32::from(player.team.0),
        place: match player.place {
            HexBodyPlace::Facility if player.escaped => "escaped",
            HexBodyPlace::Facility => "facility",
            HexBodyPlace::Prison => "prison",
            HexBodyPlace::Void => "void",
        },
        cell: cell(player.cell),
        cell_revision: game.facility.cell_revisions.get(&player.cell).copied(),
        presented_revision: runtime.presented_revisions.get(&player.cell).copied(),
        position: player.position.to_array(),
        yaw: player.yaw,
        pitch: player.pitch,
    });
    let in_facility = game
        .players
        .get(&viewed)
        .filter(|player| player.in_facility())
        .map(|player| player.position);
    MarkerRecord {
        marker,
        unix_seconds,
        build_version: env!("CARGO_PKG_VERSION"),
        input_version: HEX_INPUT_VERSION,
        simulation_content_hash: hex(&game.simulation_content_hash),
        seed: game.seed,
        tick: game.tick,
        status: format!("{:?}", game.status),
        networked: runtime.networked,
        ascent: runtime.ascent.is_some(),
        presentation_preset: String::new(),
        local_player: player_number(runtime.local_player),
        viewed_player: player_number(viewed),
        body,
        camera: camera.map(|transform| MarkerCamera {
            translation: transform.translation().to_array(),
            forward: transform.forward().as_vec3().to_array(),
        }),
        majors: majors(game, in_facility),
        frames: frame_summary(frames),
        pacing: None,
    }
}

fn majors(game: &HexWfcMatch, body: Option<Vec3>) -> Vec<MarkerMajor> {
    let major = |released_id: Option<u16>, guardian: &HexGuardianState| {
        let feet = guardian.feet();
        MarkerMajor {
            released_id,
            cell: cell(guardian.cell),
            feet: feet.to_array(),
            status: format!("{:?}", guardian.status),
            target: guardian.target.map(player_number),
            from_body: body.map(|body| {
                let offset = feet - body;
                [offset.with_y(0.0).length(), offset.y]
            }),
        }
    };
    let mut majors = vec![major(None, &game.guardian)];
    majors.extend(
        game.released
            .iter()
            .filter_map(|(&id, released)| match released {
                HexReleasedGuardian::Major(guardian) => Some(major(Some(id), guardian)),
                HexReleasedGuardian::Minor(_) => None,
            }),
    );
    majors
}

pub(super) fn frame_summary(frames: &VecDeque<u64>) -> MarkerFrames {
    if frames.is_empty() {
        return MarkerFrames::default();
    }
    let mut sorted: Vec<u64> = frames.iter().copied().collect();
    sorted.sort_unstable();
    MarkerFrames {
        samples: sorted.len(),
        median_microseconds: sorted[(sorted.len() - 1) / 2],
        maximum_microseconds: sorted[sorted.len() - 1],
        over_33ms: sorted.iter().filter(|&&frame| frame > 33_333).count(),
        recent_microseconds: frames.iter().copied().collect(),
    }
}

fn cell(coord: HexCoord) -> [u32; 3] {
    [
        u32::from(coord.q),
        u32::from(coord.r),
        u32::from(coord.level),
    ]
}

fn player_number(player: PlayerId) -> u32 {
    u32::from(player.0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_records_the_viewed_body_and_match_identity() {
        let mut runtime = crate::hex_wfc::view::tests::test_runtime();
        runtime.match_state.tick = 1234;
        let frames: VecDeque<u64> = [16_000, 17_000, 50_000].into_iter().collect();
        let record = marker_record(&runtime, 3, 99, &frames, None);

        assert_eq!(record.marker, 3);
        assert_eq!(record.seed, runtime.match_state.seed);
        assert_eq!(record.tick, 1234);
        assert_eq!(record.simulation_content_hash.len(), 64);
        let local = runtime.local();
        let body = record.body.as_ref().expect("the local body is recorded");
        assert_eq!(body.position, local.position.to_array());
        assert_eq!(body.place, "facility");
        assert_eq!(
            body.cell_revision,
            runtime
                .match_state
                .facility
                .cell_revisions
                .get(&local.cell)
                .copied()
        );
        assert_eq!(record.frames.maximum_microseconds, 50_000);
        assert_eq!(record.frames.median_microseconds, 17_000);
        assert_eq!(record.frames.over_33ms, 1);
        assert!(serde_json::to_string(&record).is_ok());
    }

    #[test]
    fn a_marker_follows_the_body_the_world_is_presented_from() {
        let mut runtime = crate::hex_wfc::view::tests::test_runtime();
        let other = *runtime
            .match_state
            .players
            .keys()
            .find(|&&player| player != runtime.local_player)
            .expect("the fixture has a second player");
        runtime.viewed_player = Some(other);
        let record = marker_record(&runtime, 1, 0, &VecDeque::new(), None);

        assert_eq!(record.viewed_player, player_number(other));
        assert_eq!(
            record.body.expect("viewed body").position,
            runtime.match_state.players[&other].position.to_array()
        );
        assert_eq!(record.frames.samples, 0);
    }

    #[test]
    fn pressing_the_marker_key_writes_a_numbered_record() {
        use bevy::ecs::system::RunSystemOnce;

        let root =
            std::env::temp_dir().join(format!("observed2-marker-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = Some(root.clone()));

        let mut world = World::new();
        let mut keyboard = ButtonInput::<KeyCode>::default();
        keyboard.press(MARKER_KEY);
        world.insert_resource(keyboard);
        world.insert_resource(crate::hex_wfc::view::tests::test_runtime());
        world.insert_resource(crate::settings::Settings::default());
        world.init_resource::<RecentFrames>();
        world.init_resource::<MarkerSession>();
        world.init_resource::<crate::hex_wfc::pacing::MatchPacing>();
        world
            .run_system_once(place_marker)
            .expect("marker system runs");
        // The next frame, still held (the input plugin clears `just_pressed` between
        // frames): no second marker.
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world
            .run_system_once(place_marker)
            .expect("marker system runs");

        let session = world.resource::<MarkerSession>();
        assert_eq!(session.count, 1);
        let directory = session.directory.clone().expect("session directory");
        assert!(directory.starts_with(root.join("playtest_markers")));
        let json = std::fs::read_to_string(directory.join("marker-001.json"))
            .expect("marker record written");
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(value["marker"], 1);
        assert_eq!(
            value["seed"],
            world.resource::<HexWfcRuntime>().match_state.seed
        );
        assert_eq!(value["presentation_preset"], "Desktop");
        assert!(!directory.join("marker-002.json").exists());

        crate::settings::TEST_CONFIG_DIR.with(|path| *path.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

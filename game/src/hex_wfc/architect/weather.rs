//! The air over the board, floor by floor (`observed_style::board_theme::Weather`): dust
//! in the Backrooms, paper falling in the Library, nothing at all in Lumen's noon, rain in
//! Zen, motes of light rising off the Monument, embers off the Reactor, and cloud drifting
//! under the Sky's board.
//!
//! Weather is dress, never a signal: small, faint, and moving slowly enough (rain aside)
//! that it never reads as an event, and it never lands in front of a piece for long.
//! Every particle's place is a function of the time alone (`place`), wrapped inside a box
//! over the board, so the air never thins or drifts away.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_match::ascent::sim::District;
use observed_style::board_theme::{Weather, board_theme};

use super::ArchitectDesk;
use super::board::BOARD_LAYER;
use super::pick::{self, BOARD_ORIGIN};
use super::weaves::hash;
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// One particle of weather: where in its box it starts, and its own variation, 0 to 1.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Mote {
    start: Vec3,
    seed: f32,
}

/// The box the weather keeps to, and what it is.
#[derive(Resource, Default)]
pub(super) struct Air {
    floor: Option<u8>,
    weather: Option<Weather>,
    /// The box's corner and size, in board space.
    low: Vec3,
    size: Vec3,
}

/// How many particles, and how big each is.
fn count(weather: Weather) -> u32 {
    match weather {
        Weather::Still => 0,
        Weather::Dust => 160,
        Weather::Pages => 36,
        Weather::Rain => 420,
        Weather::Motes => 110,
        Weather::Embers => 150,
        Weather::Clouds => 26,
    }
}

/// Where a particle of `weather` is `seconds` in, as a share (0 to 1) of its box each way.
#[must_use]
pub(super) fn place(weather: Weather, start: Vec3, seed: f32, seconds: f32) -> Vec3 {
    let wobble = |rate: f32, amount: f32| (seconds * rate + seed * 40.0).sin() * amount;
    let drift = match weather {
        Weather::Still => Vec3::ZERO,
        Weather::Dust => Vec3::new(
            0.004 * (seed - 0.5) * seconds + wobble(0.3, 0.01),
            0.002 * seconds * (seed - 0.4) + wobble(0.5, 0.02),
            wobble(0.23, 0.012),
        ),
        Weather::Pages => Vec3::new(
            wobble(0.8, 0.02) + 0.003 * seconds,
            -(0.025 + 0.015 * seed) * seconds,
            wobble(0.6, 0.015),
        ),
        Weather::Rain => Vec3::new(0.06 * seconds, -(0.45 + 0.15 * seed) * seconds, 0.0),
        Weather::Motes => Vec3::new(
            wobble(0.4, 0.01),
            (0.02 + 0.02 * seed) * seconds,
            wobble(0.35, 0.01),
        ),
        Weather::Embers => Vec3::new(
            wobble(1.3, 0.01) + 0.004 * seconds,
            (0.06 + 0.05 * seed) * seconds,
            wobble(1.1, 0.01),
        ),
        Weather::Clouds => Vec3::new((0.004 + 0.003 * seed) * seconds, 0.0, wobble(0.05, 0.01)),
    };
    (start + drift).map(|share| share.rem_euclid(1.0))
}

/// Lay the weather over the floor in view, when it changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn gather(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut air: ResMut<Air>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    blown: Query<Entity, With<Mote>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    if air.floor == Some(desk.floor) {
        return;
    }
    air.floor = Some(desk.floor);
    for entity in &blown {
        commands.entity(entity).despawn();
    }
    let rules = ascent.rules();
    let theme = board_theme(District::for_floor(desk.floor, rules.world.config.levels).register());
    let weather = theme.weather;
    air.weather = Some(weather);
    let (middle, reach) = super::table::footprint(rules, desk.floor);
    let deck = pick::deck(desk.floor);
    // Clouds pass under the board, round it; everything else hangs over it.
    let (spread, low, high) = match weather {
        Weather::Clouds => (reach * 1.9, -5.2, -3.4),
        Weather::Rain => (reach * 1.1, 0.0, 60.0),
        _ => (reach * 1.05, 0.5, 28.0),
    };
    air.low = BOARD_ORIGIN + Vec3::new(middle.x - spread, deck + low, middle.z - spread);
    air.size = Vec3::new(spread * 2.0, high - low, spread * 2.0);
    let colour = theme.weather_color;
    let (mesh, alpha, additive) = match weather {
        Weather::Still => return,
        Weather::Dust => (meshes.add(Sphere::new(0.32)), 0.4, false),
        Weather::Pages => (meshes.add(Cuboid::new(1.8, 0.05, 2.4)), 0.9, false),
        Weather::Rain => (meshes.add(Cuboid::new(0.14, 4.5, 0.14)), 0.4, false),
        Weather::Motes => (meshes.add(Sphere::new(0.45)), 0.85, true),
        Weather::Embers => (meshes.add(Sphere::new(0.4)), 1.0, true),
        Weather::Clouds => (meshes.add(Sphere::new(1.0)), 0.3, false),
    };
    let material = materials.add(StandardMaterial {
        base_color: colour.with_alpha(alpha),
        alpha_mode: if additive {
            AlphaMode::Add
        } else {
            AlphaMode::Blend
        },
        unlit: true,
        ..default()
    });
    let layer = RenderLayers::layer(BOARD_LAYER);
    for index in 0..count(weather) {
        let start = Vec3::new(hash(index, 1), hash(index, 2), hash(index, 3));
        let seed = hash(index, 4);
        let scale = match weather {
            Weather::Clouds => Vec3::new(18.0 + 20.0 * seed, 1.4, 11.0 + 12.0 * seed),
            _ => Vec3::splat(0.7 + 0.6 * seed),
        };
        commands.spawn((
            Mote { start, seed },
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(air.low + start * air.size).with_scale(scale),
            layer.clone(),
        ));
    }
}

/// Move the weather.
pub(super) fn blow(time: Res<Time>, air: Res<Air>, mut motes: Query<(&Mote, &mut Transform)>) {
    let Some(weather) = air.weather else {
        return;
    };
    let seconds = time.elapsed_secs();
    for (mote, mut transform) in &mut motes {
        transform.translation = air.low + place(weather, mote.start, mote.seed, seconds) * air.size;
        match weather {
            Weather::Pages => {
                transform.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    (seconds * 1.7 + mote.seed * 9.0).sin() * 0.9,
                    seconds * (0.5 + mote.seed),
                    (seconds * 1.3 + mote.seed * 5.0).cos() * 0.7,
                );
            }
            Weather::Rain => transform.rotation = Quat::from_rotation_z(-0.07),
            Weather::Embers => {
                let flare = 0.6 + 0.5 * (seconds * 9.0 + mote.seed * 30.0).sin().abs();
                transform.scale = Vec3::splat(flare * (0.7 + 0.6 * mote.seed));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Weather; 7] = [
        Weather::Still,
        Weather::Dust,
        Weather::Pages,
        Weather::Rain,
        Weather::Motes,
        Weather::Embers,
        Weather::Clouds,
    ];

    /// Every particle stays in its box however long the board is watched: the air neither
    /// thins nor drifts away.
    #[test]
    fn weather_stays_in_its_box() {
        for weather in ALL {
            for index in 0..50 {
                let start = Vec3::new(hash(index, 1), hash(index, 2), hash(index, 3));
                for step in 0..400 {
                    #[allow(clippy::cast_precision_loss)]
                    let at = place(weather, start, hash(index, 4), step as f32 * 7.3);
                    assert!(
                        at.min_element() >= 0.0 && at.max_element() <= 1.0,
                        "{weather:?}"
                    );
                }
            }
        }
    }

    /// Rain falls and embers and motes rise; nothing else moves fast.
    #[test]
    fn weather_moves_the_way_it_should() {
        let start = Vec3::splat(0.5);
        let after = |weather| place(weather, start, 0.5, 0.1) - place(weather, start, 0.5, 0.0);
        assert!(after(Weather::Rain).y < -0.04);
        assert!(after(Weather::Embers).y > 0.0);
        assert!(after(Weather::Motes).y > 0.0);
        assert!(after(Weather::Pages).y < 0.0);
        for weather in [Weather::Dust, Weather::Clouds, Weather::Still] {
            assert!(after(weather).length() < 0.05, "{weather:?}");
        }
    }
}

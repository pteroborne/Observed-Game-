//! The board's pieces, alive while nothing is happening: the way a board game's pieces sit
//! in the light rather than in a diagram.
//!
//! An Observer's pawn bobs on its base, a Guardian hovers and turns, a wonder's prize
//! turns slowly on its base, a sealed lair's bar breathes, and the goal's flag flutters.
//! Small, slow and out of step with each other, so the board feels lived in without
//! anything reading as an event: events are what pulses and beacons are for (`feedback`).

use bevy::prelude::*;

/// How a piece moves while the board is idle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Motion {
    /// Up and down on its base: an Observer's pawn.
    Bob,
    /// Up and down, and slowly round: a Guardian.
    Hover,
    /// Slowly round, in place: a wonder's prize.
    Spin,
    /// A little larger and back: a sealed lair's bar.
    Pulse,
    /// Stretched along its length and back: a flag in a breeze.
    Flutter,
}

/// A piece that moves while idle, about where it rests.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Idle {
    pub(super) rest: Transform,
    pub(super) motion: Motion,
    /// Where in its cycle it starts, in seconds, so pieces move out of step.
    pub(super) phase: f32,
}

/// `rest` as `motion` has it `seconds` in.
#[must_use]
pub(super) fn pose(rest: Transform, motion: Motion, seconds: f32) -> Transform {
    let mut at = rest;
    match motion {
        Motion::Bob => at.translation.y += 0.35 * (seconds * 2.4).sin(),
        Motion::Hover => {
            at.translation.y += 0.45 * (seconds * 1.6).sin();
            at.rotation = Quat::from_rotation_y(seconds * 0.7) * rest.rotation;
        }
        Motion::Spin => at.rotation = Quat::from_rotation_y(seconds * 0.5) * rest.rotation,
        Motion::Pulse => at.scale = rest.scale * (1.0 + 0.08 * (seconds * 3.0).sin()),
        Motion::Flutter => {
            at.scale.x = rest.scale.x * (1.0 + 0.1 * (seconds * 5.0).sin());
        }
    }
    at
}

/// Move every idle piece.
pub(super) fn animate(time: Res<Time>, mut pieces: Query<(&Idle, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (idle, mut transform) in &mut pieces {
        *transform = pose(idle.rest, idle.motion, now + idle.phase);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every motion stays near where the piece rests: a piece never wanders off its cell.
    #[test]
    fn idle_motion_stays_on_its_cell() {
        let rest = Transform::from_xyz(10.0, 2.0, -4.0).with_scale(Vec3::splat(1.5));
        for motion in [
            Motion::Bob,
            Motion::Hover,
            Motion::Spin,
            Motion::Pulse,
            Motion::Flutter,
        ] {
            for step in 0..200 {
                #[allow(clippy::cast_precision_loss)]
                let at = pose(rest, motion, step as f32 * 0.05);
                assert!(
                    at.translation.distance(rest.translation) < 0.5,
                    "{motion:?}"
                );
                assert!(
                    (at.scale - rest.scale).abs().max_element() < 0.2,
                    "{motion:?}"
                );
            }
        }
    }

    /// A pulse and a bob come back to rest, so the cycle is seamless.
    #[test]
    fn idle_motion_cycles() {
        let rest = Transform::from_xyz(1.0, 2.0, 3.0);
        let period = std::f32::consts::TAU / 2.4;
        let bobbed = pose(rest, Motion::Bob, period);
        assert!(bobbed.translation.distance(rest.translation) < 1e-3);
    }
}

//! A card's tile, turned, spins into its new turn (`cards`): the new model starts where the
//! old one stood, turned back about the tile's own centre, and eases to rest, so a Q or E
//! turns the tile in hand rather than swapping it for another picture.

use bevy::prelude::*;
use observed_hex::{HexFace, hex_origin};

use super::cards::{CardArt, CardModel};

/// Where a card's model piece stands at rest, and the point its card's tile turns about.
#[derive(Component)]
pub(super) struct ModelBase {
    pub(super) rest: Transform,
    pub(super) pivot: Vec3,
}

/// The angle, about the vertical, that turns a tile one sixth on (its doorways each one
/// face round, as `TileShape::doors` turns them), in radians.
#[must_use]
pub(super) fn sixth_turn() -> f32 {
    let grid = observed_hex::HexGridSize {
        cols: 4,
        rows: 4,
        levels: 1,
    };
    let centre = observed_hex::HexCoord {
        q: 2,
        r: 2,
        level: 0,
    };
    let out = |face: HexFace| {
        let next = grid.neighbor(centre, face).expect("inside the grid");
        (Vec3::from_array(hex_origin(next)) - Vec3::from_array(hex_origin(centre)))
            .with_y(0.0)
            .normalize()
    };
    let (axis, angle) =
        Quat::from_rotation_arc(out(HexFace::LATERAL[0]), out(HexFace::LATERAL[1])).to_axis_angle();
    angle * axis.y.signum()
}

/// Spin each turned card's tile into its new turn, about its centre, easing to rest.
pub(super) fn spin(
    time: Res<Time>,
    art: Res<CardArt>,
    mut models: Query<(&CardModel, &ModelBase, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    let sixth = sixth_turn();
    for (model, base, mut transform) in &mut models {
        let Some((began, sixths)) = art.spins[model.0] else {
            continue;
        };
        let t = (now - began) / super::hand::SPIN_SECONDS;
        if t > 2.0 {
            continue;
        }
        let left = 1.0 - t.clamp(0.0, 1.0);
        let eased = left * left * (3.0 - 2.0 * left);
        let turn = Quat::from_rotation_y(-f32::from(sixths) * sixth * eased);
        transform.translation = base.pivot + turn * (base.rest.translation - base.pivot);
        transform.rotation = turn * base.rest.rotation;
    }
}

#[cfg(test)]
mod tests {
    use super::super::cards::HAND;
    use super::*;

    /// A turned card's tile starts where the old turn stood, a sixth back about its own
    /// centre, and spins to rest exactly where it is built.
    #[test]
    fn a_turned_tile_spins_into_its_new_turn() {
        use bevy::ecs::system::RunSystemOnce;
        use std::time::Duration;

        let mut world = World::new();
        let mut spins = [None; HAND];
        spins[0] = Some((0.0, 1));
        world.insert_resource(CardArt {
            images: std::array::from_fn(|_| Handle::default()),
            shown: [None; HAND],
            spins,
            pattern: Handle::default(),
        });
        world.insert_resource(Time::<()>::default());
        let pivot = Vec3::new(-20_000.0, 0.0, 0.0);
        let rest = Transform::from_translation(pivot + Vec3::X * 4.0);
        let piece = world
            .spawn((CardModel(0), ModelBase { rest, pivot }, rest))
            .id();
        world.run_system_once(spin).expect("spins");
        let start = *world.get::<Transform>(piece).expect("a piece");
        let turned = (start.translation - pivot).normalize();
        let angle = turned.angle_between(Vec3::X);
        assert!(
            (angle.to_degrees() - 60.0).abs() < 1.0,
            "{}",
            angle.to_degrees()
        );
        assert!(
            ((start.translation - pivot).length() - 4.0).abs() < 1e-3,
            "about its centre"
        );
        world
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(
                super::super::hand::SPIN_SECONDS * 1.1,
            ));
        world.run_system_once(spin).expect("spins");
        let end = *world.get::<Transform>(piece).expect("a piece");
        assert!(end.translation.distance(rest.translation) < 1e-4, "at rest");
    }

    /// A card's tile turns a sixth of a full turn for each turn of the card: within half a
    /// degree, as the lattice's hexagon is quantized a little irregular.
    #[test]
    fn a_sixth_turn_is_a_sixth_of_a_turn() {
        let degrees = sixth_turn().to_degrees().abs();
        assert!((degrees - 60.0).abs() < 0.5, "{degrees}");
    }
}

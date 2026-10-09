//! A waiting room nobody waits in: the first of the Backrooms' curiosities.
//!
//! Ordinary office furniture in an ordinary junction, arranged slightly wrong. Three
//! moulded chairs face the wall an arm's length away. Across the corner a door with no
//! handle stands flush on a wall with nothing behind it. A water cooler waits in the corner and a
//! coat stand holds no coats. Nothing here is a signal or an objective: it is a place
//! to wonder about (the 2026-10-09 playtest asked for "I wonder why this is here?").
//!
//! Everything stands against the two walled faces, off the module's route, which runs
//! only along its four doors (`route`). Every piece is solid: bodies walk round it.

use super::super::entities::deck_node;
use super::super::geometry::{FLOOR_TOP, P2, WALL, corners, edge, lerp, offset_inward, prism};

/// The two walled faces of the four-door junction: the chairs' wall and the door's.
const CHAIR_WALL: usize = 4;
const DOOR_WALL: usize = 5;

fn trim(brush: String) -> String {
    brush.replace("__TB_empty", "observed_trim")
}

/// A point `along` the face (0 to 1, corner to corner) and `inset` units in from its
/// outer edge.
fn at(face: usize, along: f64, inset: f64) -> P2 {
    let (a, b) = edge(face);
    let (a, b) = offset_inward(a, b, inset);
    lerp(a, b, along)
}

/// The face's length, in units.
fn length(face: usize) -> f64 {
    let (a, b) = edge(face);
    (b.0 - a.0).hypot(b.1 - a.1)
}

/// A block square to `face`: centred `along` it, `width` units wide, from `inset` to
/// `inset + depth` in from the face, `z0` to `z1` high.
fn block(face: usize, along: f64, width: f64, inset: f64, depth: f64, z0: f64, z1: f64) -> String {
    let half = width / (2.0 * length(face));
    prism(
        &[
            at(face, along - half, inset),
            at(face, along + half, inset),
            at(face, along + half, inset + depth),
            at(face, along - half, inset + depth),
        ],
        z0,
        z1,
        None,
        0.0,
        0.0,
    )
}

/// A moulded chair at `along`, its seat front `inset` from the face, facing the face:
/// one solid moulding from the floor to the seat, and the backrest on the room's side.
fn chair(face: usize, along: f64, inset: f64) -> String {
    // Moulded in the trim's finish, so it reads as furniture against the wall.
    let seat = FLOOR_TOP + 7.2;
    let mut out = trim(block(face, along, 7.2, inset, 7.2, FLOOR_TOP, seat));
    out.push_str(&trim(block(
        face,
        along,
        7.2,
        inset + 7.2,
        1.0,
        seat,
        seat + 7.2,
    )));
    out
}

/// A door on a solid wall, with nothing behind it: a slab a little proud of the wall
/// and a frame, and no handle to open it with.
fn door(face: usize, along: f64) -> String {
    let top = FLOOR_TOP + 33.6;
    let half = 7.2;
    let mut out = block(face, along, half * 2.0, WALL, 0.6, FLOOR_TOP, top);
    for side in [-1.0, 1.0] {
        let jamb = along + side * (half + 0.6) / length(face);
        out.push_str(&trim(block(
            face,
            jamb,
            1.2,
            WALL,
            1.4,
            FLOOR_TOP,
            top + 1.2,
        )));
    }
    out.push_str(&trim(block(
        face,
        along,
        half * 2.0 + 2.4,
        WALL,
        1.4,
        top,
        top + 1.2,
    )));
    out
}

/// A water cooler: a cabinet, and its bottle on top.
fn cooler(face: usize, along: f64) -> String {
    let mut out = block(
        face,
        along,
        4.8,
        WALL + 1.0,
        4.8,
        FLOOR_TOP,
        FLOOR_TOP + 15.0,
    );
    out.push_str(&trim(block(
        face,
        along,
        3.4,
        WALL + 1.7,
        3.4,
        FLOOR_TOP + 15.0,
        FLOOR_TOP + 21.0,
    )));
    out
}

/// A coat stand with no coats: a foot, a pole, and one bare arm.
fn coat_stand(face: usize, along: f64) -> String {
    let inset = WALL + 4.0;
    let mut out = trim(block(
        face,
        along,
        4.0,
        inset - 1.5,
        4.0,
        FLOOR_TOP,
        FLOOR_TOP + 1.0,
    ));
    out.push_str(&trim(block(
        face,
        along,
        1.0,
        inset,
        1.0,
        FLOOR_TOP + 1.0,
        FLOOR_TOP + 28.0,
    )));
    out.push_str(&trim(block(
        face,
        along,
        5.0,
        inset,
        1.0,
        FLOOR_TOP + 25.0,
        FLOOR_TOP + 26.0,
    )));
    out
}

/// The furniture, as brushes.
pub(super) fn furniture() -> String {
    let mut out = String::new();
    let spacing = 10.0 / length(CHAIR_WALL);
    for index in 0..3 {
        let along = 0.5 + (f64::from(index) - 1.0) * spacing;
        // An arm's length of empty floor between each seat and the wall it faces.
        out.push_str(&chair(CHAIR_WALL, along, WALL + 12.0));
    }
    out.push_str(&door(DOOR_WALL, 0.55));
    out.push_str(&coat_stand(DOOR_WALL, 0.80));
    // The corner the two walls share is the chair wall's far end and the door wall's
    // near one.
    out.push_str(&cooler(DOOR_WALL, 0.07));
    out
}

/// The route along the four doors only: corners and face middles from the east door's
/// corner round to the west door's, at the scale the Third Light's own route uses, so
/// it never crosses the furnished side.
pub(super) fn route() -> String {
    let mut out = String::new();
    let mut index = 0u16;
    for face in 0..4 {
        let a = corners()[face];
        let b = corners()[(face + 1) % 6];
        for p in [a, lerp(a, b, 0.5)] {
            let scale = if p.0.abs() < 0.1 { 0.64 } else { 0.70 };
            out.push_str(&deck_node(index, p.0 * scale, p.1 * scale, FLOOR_TOP));
            index += 1;
        }
    }
    let end = corners()[4];
    out.push_str(&deck_node(index, end.0 * 0.70, end.1 * 0.70, FLOOR_TOP));
    out
}

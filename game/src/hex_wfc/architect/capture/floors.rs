//! `OBSERVED2_CAPTURE_FLOORS=1` beside the Architect capture: once the floor is mapped,
//! every floor of the climb in turn, close and whole (`floorN-close`, `floorN-whole`),
//! so each floor's dress (`observed_style::board_theme`) can be seen, then exit.

use bevy::prelude::*;

use super::super::ArchitectDesk;
use crate::hex_wfc::HexWfcCapture;

/// The first stage of the tour, past the ordinary capture's stages.
pub(super) const FIRST: u8 = 100;
/// Frames each view settles before its still: the table, the weather and the tiles.
const SETTLE: u16 = 90;

/// Whether the tour was asked for.
pub(super) fn wanted() -> bool {
    std::env::var_os("OBSERVED2_CAPTURE_FLOORS").is_some()
}

/// One frame of the tour: point the desk at the stage's floor and view, and take the
/// still once it has settled; `true` once every floor is taken.
pub(super) fn tour(
    desk: &mut ArchitectDesk,
    request: &mut HexWfcCapture,
    levels: u8,
    mut shoot: impl FnMut(&str),
) -> bool {
    if request.stills < FIRST {
        request.stills = FIRST;
        request.last_shot_tick = u64::from(request.frame);
    }
    let stage = request.stills - FIRST;
    let (floor, whole) = (stage / 2, stage % 2 == 1);
    if floor >= levels {
        // Long enough for the last still to be written before the app exits.
        return u64::from(request.frame) >= request.last_shot_tick + 30;
    }
    desk.look_at(floor);
    desk.whole_floor = whole;
    if u64::from(request.frame) >= request.last_shot_tick + u64::from(SETTLE) {
        shoot(&format!(
            "floor{}-{}",
            floor + 1,
            if whole { "whole" } else { "close" }
        ));
        request.stills += 1;
        request.last_shot_tick = u64::from(request.frame);
    }
    false
}

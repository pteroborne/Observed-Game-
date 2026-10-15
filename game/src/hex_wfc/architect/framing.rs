//! Where the board's camera looks: the team's work, close, by default, or the whole floor
//! (Z), eased toward as the team builds and as the floor in view changes; moved by the
//! player's pan and zoom (`ArchitectDesk::pan`, `zoom`).

use bevy::prelude::*;
use observed_hex::HexCoord;

use super::ArchitectDesk;
use super::board::{Board, BoardCamera, margins};
use super::pick::{self, BOARD_ORIGIN};
use crate::hex_wfc::sim::HexWfcRuntime;

/// How fast the board glides to a new framing: the share of the gap closed per second.
const GLIDE: f32 = 4.0;
/// How many cells about the team's work the board frames, to build ahead into: close, so
/// the tiles read in detail (the 2026-10-15 playtest); Z frames the whole floor.
const AROUND: u16 = 2;

/// Frame the team's ground on the floor in view, and ease the camera to it: over the map
/// as the team explores, and up and down the climb as the floor changes.
///
/// The blueprints show the whole floor, and framed whole the team's corner of it is a
/// speck. Like a board game's table, the board centres the action: what the team has
/// walked, its Observers and this Architect's builds, with [`AROUND`] cells about them to
/// build into. Z or the wheel frames the whole floor (`ArchitectDesk::whole_floor`), as
/// does a floor the team has no ground on.
pub(super) fn frame(
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    windows: Query<&Window>,
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut camera: Query<(&mut Transform, &mut Projection), With<BoardCamera>>,
) {
    let (Ok(window), Ok((mut transform, mut projection))) = (windows.single(), camera.single_mut())
    else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let config = runtime.match_state.facility.config;
    let margins = margins(desk.selected.is_some());
    let known = runtime.ascent.as_ref().and_then(|ascent| {
        let rules = ascent.rules();
        let knowledge = desk.knowledge(rules)?;
        let observers = rules
            .observers
            .values()
            .filter(|observer| desk.shows(observer, knowledge))
            .map(|observer| observer.cell);
        // The team's work, framed close by default (the 2026-10-15 playtest): its bodies,
        // what this Architect and its team have built, and the stair it is building to. On
        // an opening's floor the team has walked the whole ring, so what it has walked
        // would frame the whole board; there, its building is what it is working on.
        let hexagon = rules
            .opening_hexagon
            .is_some_and(|(centre, _)| centre.level == desk.floor);
        let walked = knowledge.discovered_cells.iter().filter(|_| !hexagon);
        let built = rules
            .built_at
            .iter()
            .filter(|(_, (team, _))| !desk.rogue && *team == desk.team)
            .map(|(cell, _)| cell);
        let ground: Vec<HexCoord> = walked
            .chain(built)
            .chain(desk.built.keys())
            .copied()
            .chain(observers.clone())
            // An opening's stair, so its route is laid in view of where it goes.
            .chain(rules.opening_stair)
            .filter(|cell| cell.level == desk.floor)
            .collect();
        if desk.whole_floor || ground.is_empty() {
            // An opening's floor is its hexagon; the rock round it is nothing to frame.
            let cells = knowledge
                .cells
                .keys()
                .copied()
                .chain(observers)
                .filter(|&cell| !rules.outside_opening(cell));
            return pick::frame(
                cells.filter(|cell| cell.level == desk.floor),
                desk.floor,
                size,
                margins,
            );
        }
        // The work and every cell within reach of it, none of them rock.
        let near = (0..config.cols)
            .flat_map(|q| (0..config.rows).map(move |r| (q, r)))
            .map(|(q, r)| HexCoord {
                q,
                r,
                level: desk.floor,
            })
            .filter(|&cell| {
                !rules.outside_opening(cell)
                    && ground
                        .iter()
                        .any(|&at| observed_hex::lateral_distance(at, cell) <= u32::from(AROUND))
            });
        pick::frame(near, desk.floor, size, margins)
    });
    // Nothing known on this floor yet: the whole of it.
    let target = known.unwrap_or_else(|| {
        let corners = [
            (0, 0),
            (config.cols - 1, 0),
            (0, config.rows - 1),
            (config.cols - 1, config.rows - 1),
        ];
        pick::frame(
            corners.map(|(q, r)| HexCoord {
                q,
                r,
                level: desk.floor,
            }),
            desk.floor,
            size,
            margins,
        )
        .expect("a lattice has corners")
    });
    let target = pick::adjusted(target, desk.pan, desk.zoom);
    let (framing, margins) = match (board.framing, board.margins) {
        (Some((from, was)), Some(margins_were)) if was == size => (
            pick::ease(from, target, GLIDE, time.delta_secs()),
            margins_were.toward(margins, GLIDE * time.delta_secs()),
        ),
        _ => (target, margins),
    };
    board.framing = Some((framing, size));
    board.margins = Some(margins);
    board.camera = pick::camera(framing, margins);
    *transform = board
        .camera
        .with_translation(board.camera.translation + BOARD_ORIGIN);
    *projection = Projection::Orthographic(OrthographicProjection {
        scale: framing.metres_per_pixel,
        near: 1.0,
        far: 3_000.0,
        ..OrthographicProjection::default_3d()
    });
}

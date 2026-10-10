//! The play being made, over the board: a ring on each cell the card in hand can be
//! played on at this rotation, a dim one where it fits only turned (aiming there turns
//! it, `input::turn_to_fit`), and on the cell the play is about - aimed at, or under the
//! cursor - an amber ring if the rules would take it and a red one if not, with the lab's
//! amber ghost of the actual tile standing there, turned as it would be played. A cursor
//! that has left the aim wears a plain ring of its own. Rebuilt when the card, the
//! rotation, the aim or the cell changes.
//!
//! A card that fits a handful of cells rings them all. One that fits most of a floor, as
//! ordinary tiles do with the blueprints, rings only those within [`REACH`] of the cursor:
//! a ring on every cell said nothing and turned the board into a sea of them, where a
//! board game lights only the spaces near the piece in hand.
//!
//! Nothing here decides legality: the rings are the rules' own answers for this seat,
//! asked as if it were ready (`AscentSession::architect_refusal_when_ready`), so they
//! stay up through the recharge after a play.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_hex::{HexCoord, hex_origin, lateral_distance};
use observed_match::ascent::sim::CardKind;
use observed_style::architect::{Role, color};

use super::ArchitectDesk;
use super::board::{BOARD_LAYER, Board, signal};
use super::building;
use super::feedback::Pulse;
use super::pick::{self, BOARD_ORIGIN};
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

#[derive(Component)]
pub(super) struct BoardOverlay;

/// A card with no more targets than this on the floor has every one ringed.
const SPARSE: usize = 24;
/// How far from the cursor the rings of a card that fits widely reach, in cells.
const REACH: u32 = 3;

/// The rings last asked for, and what they were asked for.
#[derive(Default)]
pub(super) struct Rings {
    key: Option<u64>,
    legal: BTreeSet<HexCoord>,
    turned: BTreeSet<HexCoord>,
}

/// Redraw the play being made: legal targets, and the ghost under the cursor.
pub(super) fn draw(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut board: ResMut<Board>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    drawn: Query<Entity, With<BoardOverlay>>,
    mut rings: Local<Rings>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let mut hasher = std::hash::DefaultHasher::new();
    // Observation moves on each beat, and with it where a card may go.
    (ascent.rules().tick / 60).hash(&mut hasher);
    (
        desk.selected,
        desk.rotation,
        desk.hovered,
        desk.aimed,
        desk.floor,
        desk.pad_cursor.is_some(),
    )
        .hash(&mut hasher);
    board.marks_signature.hash(&mut hasher);
    runtime.match_state.geometry.generation.hash(&mut hasher);
    let hand = desk.hand(ascent.session());
    hand.map(|hand| (hand.cooldown == 0, hand.deck.hand.len()))
        .hash(&mut hasher);
    let signature = hasher.finish();
    if signature == board.play_signature {
        return;
    }
    board.play_signature = signature;
    for entity in &drawn {
        commands.entity(entity).despawn();
    }
    let layer = RenderLayers::layer(BOARD_LAYER);
    let on_deck = |cell: HexCoord, rise: f32| {
        let at = hex_origin(cell);
        BOARD_ORIGIN + Vec3::new(at[0], pick::deck(cell.level) + rise, at[2])
    };
    let Some(card) = desk
        .selected
        .and_then(|index| hand?.deck.hand.get(index))
        .copied()
    else {
        // No card in hand: a controller's cursor still needs to be seen to be steered.
        if desk.pad_cursor.is_some()
            && let Some(hovered) = desk.hovered
        {
            commands.spawn((
                BoardOverlay,
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(board.thin_ring.clone()),
                MeshMaterial3d(materials.add(signal(Role::Muted))),
                Transform::from_translation(on_deck(hovered, 0.18)),
                layer.clone(),
            ));
        }
        return;
    };
    let rules = ascent.rules();
    let Some(knowledge) = desk.knowledge(rules) else {
        return;
    };
    // The rings are asked for once per card, turn, floor, building and beat, not for every
    // cell the cursor crosses: with the whole building as candidates, each costs ~1 µs.
    let key = {
        let mut hasher = std::hash::DefaultHasher::new();
        (
            card.id,
            desk.rotation,
            desk.floor,
            runtime.match_state.geometry.generation,
            rules.tick / 60,
        )
            .hash(&mut hasher);
        hasher.finish()
    };
    if rings.key != Some(key) {
        let on_floor: Vec<HexCoord> = knowledge
            .cells
            .keys()
            .copied()
            .filter(|cell| cell.level == desk.floor)
            .collect();
        let legal = legal_targets(ascent, &desk, card.id, on_floor.iter().copied());
        // A stair's turns are its six headings at the shape in hand; T cycles shapes, and
        // aiming still turns it to any shape that fits (`input::turn_to_fit`).
        let shape = desk.rotation / 6;
        let turned = on_floor
            .iter()
            .copied()
            .filter(|cell| !legal.contains(cell))
            .filter(|&cell| {
                super::fit::rotations(card.kind)
                    .filter(|rotation| card.kind != CardKind::Stair || rotation / 6 == shape)
                    .any(|rotation| super::fit::takes(ascent, &desk, card.id, cell, rotation))
            })
            .collect();
        *rings = Rings {
            key: Some(key),
            legal,
            turned,
        };
    }
    let legal = &rings.legal;
    let cursor = desk.hovered.or(desk.aimed);
    let shown = |cell: &&HexCoord| {
        legal.len() + rings.turned.len() <= SPARSE
            || cursor.is_some_and(|at| lateral_distance(at, **cell) <= REACH)
    };
    let valid = materials.add(signal(Role::Valid));
    for &cell in legal.iter().filter(shown) {
        commands.spawn((
            BoardOverlay,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.thin_ring.clone()),
            MeshMaterial3d(valid.clone()),
            Transform::from_translation(on_deck(cell, 0.15)),
            layer.clone(),
        ));
    }
    // Where it fits only turned: dim, so the bright rings stay the answer for this turn.
    let turned = materials.add(signal(Role::Muted));
    for &cell in rings.turned.iter().filter(shown) {
        commands.spawn((
            BoardOverlay,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.thin_ring.clone()),
            MeshMaterial3d(turned.clone()),
            Transform::from_translation(on_deck(cell, 0.15)),
            layer.clone(),
        ));
    }
    // The cursor, when it has left the aim: a plain ring, the aim still standing.
    if let (Some(aimed), Some(hovered)) = (desk.aimed, desk.hovered)
        && aimed != hovered
    {
        let pointer = materials.add(signal(Role::Muted));
        commands.spawn((
            BoardOverlay,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.thin_ring.clone()),
            MeshMaterial3d(pointer),
            Transform::from_translation(on_deck(hovered, 0.18)),
            layer.clone(),
        ));
    }
    let Some(focus) = desk.focus() else {
        return;
    };
    let takes_it = legal.contains(&focus);
    let verdict = if takes_it {
        Role::Selected
    } else {
        Role::Guardian
    };
    let mut edge = commands.spawn((
        BoardOverlay,
        DespawnOnExit(GameState::HexWfc),
        Mesh3d(board.ring.clone()),
        MeshMaterial3d(materials.add(signal(verdict))),
        Transform::from_translation(on_deck(focus, 0.2)),
        layer.clone(),
    ));
    // An aim breathes while it waits to be confirmed.
    if desk.aimed == Some(focus) {
        edge.insert(Pulse::ring(verdict));
    }
    // The tile itself, as it would be played: the lab's amber ghost of its real hulls,
    // floors and walls, turned as the desk has it.
    // The corpus's hall for these doorways, or the stair's two cells, as a play builds
    // them (not `played_placement`, which may assume legality this cell has not been
    // granted).
    let Some(pieces) = building::built_by(&runtime.match_state, card.kind, focus, desk.rotation)
    else {
        return;
    };
    let ghost = materials.add(StandardMaterial {
        base_color: color(Role::Selected).with_alpha(0.45),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    for floors in [true, false] {
        if let Some(mesh) = building::cutaway_mesh(&pieces, floors, building::bearing()) {
            commands.spawn((
                BoardOverlay,
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(ghost.clone()),
                // Just proud of whatever stands there now, so it is seen over it.
                Transform::from_translation(BOARD_ORIGIN + Vec3::Y * 0.08),
                layer.clone(),
            ));
        }
    }
}

/// The cells among `cells` where the rules would take card `card` at the desk's rotation.
fn legal_targets(
    ascent: &observed_match::ascent::facility::AscentRules,
    desk: &ArchitectDesk,
    card: observed_match::ascent::sim::CardId,
    cells: impl Iterator<Item = HexCoord>,
) -> BTreeSet<HexCoord> {
    cells
        .filter(|&target| super::fit::takes(ascent, desk, card, target, desk.rotation))
        .collect()
}

//! The board's tokens: the few places and pieces a player looks for first, raised off the
//! tiles the way a board game's pieces stand on its board.
//!
//! A board of tiles alone reads as a sea of them (the 2026-10-10 playtest's board). A board
//! game gives the eye anchors: the pieces have coloured bases, and the places that matter
//! carry a token rather than a print on the tile. Here the Observers and the Guardians the
//! team can see stand on discs in their colours; a floor's generator is a stacked gold
//! token with a bolt standing up while the floor has power; a station is a cyan plinth,
//! grey while its floor is dark; and the summit flies a green flag, as does floor one's
//! stair in a match with an opening, the goal its route is laid toward.
//!
//! Only where they are: the marks drawn from them are `board::draw_marks`'s, rebuilt with
//! the rest of the floor's marks.

use bevy::prelude::*;
use observed_hex::HexCoord;
use observed_match::ascent::sim::{ArchitectLab, ObserverState, TeamKnowledge};
use observed_style::architect::Role;

/// What a token is made of: a unit disc or a unit block, scaled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Piece {
    Disc,
    Block,
}

/// One piece of a token: its shape, colour, and where it stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Token {
    pub(super) piece: Piece,
    pub(super) role: Role,
    pub(super) at: Transform,
}

/// A disc `radius` across and `height` tall, standing `rise` above `cell`'s deck.
fn disc(
    on_deck: &impl Fn(HexCoord, f32) -> Vec3,
    cell: HexCoord,
    radius: f32,
    height: f32,
    rise: f32,
    role: Role,
) -> Token {
    Token {
        piece: Piece::Disc,
        role,
        at: Transform::from_translation(on_deck(cell, rise + height / 2.0))
            .with_scale(Vec3::new(radius, height, radius)),
    }
}

/// A block `size` big, its foot `rise` above `cell`'s deck and `offset` across it.
fn block(
    on_deck: &impl Fn(HexCoord, f32) -> Vec3,
    cell: HexCoord,
    size: Vec3,
    rise: f32,
    offset: Vec3,
    role: Role,
) -> Token {
    Token {
        piece: Piece::Block,
        role,
        at: Transform::from_translation(on_deck(cell, rise + size.y / 2.0) + offset)
            .with_scale(size),
    }
}

/// The tokens on `floor`: the bases under the pieces the team can see, and the places the
/// blueprints show.
pub(super) fn tokens(
    rules: &ArchitectLab,
    knowledge: &TeamKnowledge,
    floor: u8,
    shows_observer: impl Fn(&observed_match::ascent::sim::Observer) -> bool,
    on_deck: impl Fn(HexCoord, f32) -> Vec3,
) -> Vec<Token> {
    let mut out = Vec::new();
    let known = |cell: &HexCoord| cell.level == floor && knowledge.cells.contains_key(cell);
    let powered = rules.economy.is_powered(floor);

    // The pieces' bases: a disc in the piece's colour, so it reads as a piece on the board.
    for observer in rules.observers.values() {
        if shows_observer(observer)
            && observer.state == ObserverState::Active
            && observer.cell.level == floor
        {
            out.push(disc(&on_deck, observer.cell, 2.6, 0.5, 0.0, Role::Observer));
        }
    }
    for id in &knowledge.visible_guardians {
        if let Some(guardian) = rules.guardians.get(id)
            && guardian.cell.level == floor
        {
            out.push(disc(&on_deck, guardian.cell, 3.2, 0.5, 0.0, Role::Guardian));
        }
    }

    // The generator: two gold tiers, a bolt standing on them while the floor has power.
    if let Some(&cell) = rules
        .economy
        .generators
        .get(&floor)
        .filter(|cell| known(cell))
    {
        out.push(disc(&on_deck, cell, 3.6, 0.7, 0.0, Role::Fixture));
        let top = if powered { Role::Fixture } else { Role::Muted };
        out.push(disc(&on_deck, cell, 2.3, 0.7, 0.7, top));
        if powered {
            out.push(block(
                &on_deck,
                cell,
                Vec3::new(0.9, 6.0, 0.9),
                1.4,
                Vec3::ZERO,
                Role::Fixture,
            ));
        }
    }

    // Stations: a cyan plinth where the Observers recharge, grey while the floor is dark.
    let station = if powered { Role::Observer } else { Role::Muted };
    for &cell in rules.economy.stations.iter().filter(|cell| known(cell)) {
        out.push(block(
            &on_deck,
            cell,
            Vec3::new(3.0, 0.6, 3.0),
            0.0,
            Vec3::ZERO,
            station,
        ));
        out.push(block(
            &on_deck,
            cell,
            Vec3::new(1.0, 2.6, 1.0),
            0.6,
            Vec3::ZERO,
            station,
        ));
    }

    // The summit, and an opening's stair (`observed_match::ascent::plan`): a green flag,
    // the goal, tall enough to find across the floor.
    let summit = rules.world.config.exit();
    for goal in std::iter::once(summit).chain(rules.opening_stair) {
        if !known(&goal) {
            continue;
        }
        let pole = Vec3::new(-1.6, 0.0, 0.0);
        out.push(block(
            &on_deck,
            goal,
            Vec3::new(0.5, 16.0, 0.5),
            0.0,
            pole,
            Role::Valid,
        ));
        out.push(block(
            &on_deck,
            goal,
            Vec3::new(4.0, 2.8, 0.4),
            13.2,
            pole + Vec3::new(2.2, 0.0, 0.0),
            Role::Valid,
        ));
    }
    out
}

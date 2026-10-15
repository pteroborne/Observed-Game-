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
//! An opening's floor (`observed_match::ascent::plan`) adds its prizes and its dangers. A
//! wonder stands on a wide base across its three cells: gold while any team may still
//! claim it, green once the desk's own team has, grey once a rival has; on it a generator
//! is a bolt, a station a cyan plinth, an archive a stack of pale leaves. A sealed lair is a
//! red disc with a dark bar across, grey once its Guardian is out; and every tile the Rogue
//! laid by debt carries a small red diamond, so its corridors read as its own.
//!
//! Only where they are: the marks drawn from them are `board::draw_marks`'s, rebuilt with
//! the rest of the floor's marks.

use bevy::prelude::*;
use observed_hex::HexCoord;
use observed_match::ascent::plan::WonderKind;
use observed_match::ascent::sim::{ArchitectLab, ObserverState, TeamId, TeamKnowledge};
use observed_style::architect::Role;

use super::idle::Motion;

/// What a token is made of: a unit disc or a unit block, scaled; or an Observer's eye or a
/// Guardian's pyramid, as the board draws them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Piece {
    Disc,
    Block,
    Eye,
    Pyramid,
}

/// One piece of a token: its shape, colour, where it stands, and how it moves while the
/// board is idle (`idle`), from where in its cycle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Token {
    pub(super) piece: Piece,
    pub(super) role: Role,
    pub(super) at: Transform,
    pub(super) motion: Option<(Motion, f32)>,
}

impl Token {
    /// This piece, moving `motion` while idle, `phase` seconds into its cycle.
    #[must_use]
    fn moving(mut self, motion: Motion, phase: f32) -> Self {
        self.motion = Some((motion, phase));
        self
    }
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
        motion: None,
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
        motion: None,
    }
}

/// The middle of a room's `cells`, `rise` above their deck: where a token for the whole
/// room stands.
fn middle(on_deck: &impl Fn(HexCoord, f32) -> Vec3, cells: &[HexCoord], rise: f32) -> Vec3 {
    let sum: Vec3 = cells.iter().map(|&cell| on_deck(cell, rise)).sum();
    sum / cells.len().max(1) as f32
}

/// A piece `scale` big standing `rise` above the middle of `cells`, turned `turn` about
/// the vertical.
fn across(
    on_deck: &impl Fn(HexCoord, f32) -> Vec3,
    cells: &[HexCoord],
    piece: Piece,
    scale: Vec3,
    rise: f32,
    turn: f32,
    role: Role,
) -> Token {
    Token {
        piece,
        role,
        at: Transform::from_translation(middle(on_deck, cells, rise + scale.y / 2.0))
            .with_rotation(Quat::from_rotation_y(turn))
            .with_scale(scale),
        motion: None,
    }
}

/// The base colour of a wonder for the desk of `team` (`None` at the Rogue board): gold
/// while it can still be claimed, green once `team` has, grey once anyone else has.
#[must_use]
pub(super) fn wonder_base(claimed_by: Option<TeamId>, team: Option<TeamId>) -> Role {
    match claimed_by {
        None => Role::Fixture,
        Some(owner) if Some(owner) == team => Role::Valid,
        Some(_) => Role::Muted,
    }
}

/// The tokens on `floor` for the desk of `team` (`None` at the Rogue board): the bases
/// under the pieces the team can see, and the places the blueprints show.
pub(super) fn tokens(
    rules: &ArchitectLab,
    knowledge: &TeamKnowledge,
    floor: u8,
    team: Option<TeamId>,
    shows_observer: impl Fn(&observed_match::ascent::sim::Observer) -> bool,
    on_deck: impl Fn(HexCoord, f32) -> Vec3,
) -> Vec<Token> {
    let mut out = Vec::new();
    let known = |cell: &HexCoord| cell.level == floor && knowledge.cells.contains_key(cell);
    let room_known = |cells: &std::collections::BTreeSet<HexCoord>| cells.iter().any(known);
    let powered = rules.economy.is_powered(floor);

    // The pieces' bases: a disc in the piece's colour, so it reads as a piece on the board.
    for observer in rules.observers.values() {
        if shows_observer(observer)
            && observer.state == ObserverState::Active
            && observer.cell.level == floor
        {
            // A pawn: its base, a body, and its eye for a head, bobbing together.
            let phase = f32::from(observer.id.0) * 1.7;
            out.push(disc(&on_deck, observer.cell, 3.0, 0.5, 0.0, Role::Observer));
            out.push(
                disc(&on_deck, observer.cell, 1.3, 3.0, 0.5, Role::Observer)
                    .moving(Motion::Bob, phase),
            );
            out.push(
                Token {
                    piece: Piece::Eye,
                    role: Role::Observer,
                    at: Transform::from_translation(on_deck(observer.cell, 5.0)),
                    motion: None,
                }
                .moving(Motion::Bob, phase),
            );
        }
    }
    for id in &knowledge.visible_guardians {
        if let Some(guardian) = rules.guardians.get(id)
            && guardian.cell.level == floor
        {
            let phase = f32::from(id.0) * 2.3;
            out.push(disc(&on_deck, guardian.cell, 3.2, 0.5, 0.0, Role::Guardian));
            out.push(
                Token {
                    piece: Piece::Pyramid,
                    role: Role::Guardian,
                    at: Transform::from_translation(on_deck(guardian.cell, 0.9)),
                    motion: None,
                }
                .moving(Motion::Hover, phase),
            );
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

    // An opening's wonders: a wide base in the claim's colour, and the prize on it.
    for wonder in rules
        .wonders
        .iter()
        .filter(|wonder| room_known(&wonder.cells))
    {
        let cells: Vec<HexCoord> = wonder.cells.iter().copied().collect();
        let base = wonder_base(wonder.claimed_by, team);
        out.push(across(
            &on_deck,
            &cells,
            Piece::Disc,
            Vec3::new(6.0, 0.4, 6.0),
            0.0,
            0.0,
            base,
        ));
        // The prize turns slowly on its base.
        let prize = out.len();
        match wonder.kind {
            WonderKind::Generator => {
                out.push(across(
                    &on_deck,
                    &cells,
                    Piece::Disc,
                    Vec3::new(2.6, 0.7, 2.6),
                    0.4,
                    0.0,
                    Role::Fixture,
                ));
                out.push(across(
                    &on_deck,
                    &cells,
                    Piece::Block,
                    Vec3::new(0.9, 6.0, 0.9),
                    1.1,
                    0.0,
                    Role::Fixture,
                ));
            }
            WonderKind::Station => {
                out.push(across(
                    &on_deck,
                    &cells,
                    Piece::Block,
                    Vec3::new(3.0, 0.6, 3.0),
                    0.4,
                    0.0,
                    Role::Observer,
                ));
                out.push(across(
                    &on_deck,
                    &cells,
                    Piece::Block,
                    Vec3::new(1.0, 2.6, 1.0),
                    1.0,
                    0.0,
                    Role::Observer,
                ));
            }
            WonderKind::Archive => {
                for (leaf, turn) in [0.0_f32, 0.35, -0.3].into_iter().enumerate() {
                    out.push(across(
                        &on_deck,
                        &cells,
                        Piece::Block,
                        Vec3::new(3.4, 0.5, 2.4),
                        0.4 + 0.6 * leaf as f32,
                        turn,
                        Role::Text,
                    ));
                }
            }
        }
        for token in &mut out[prize..] {
            token.motion = Some((Motion::Spin, 0.0));
        }
    }

    // An opening's lairs: a red disc with a dark bar across while sealed, grey once open,
    // the bar breathing while the lair holds its Guardian.
    for lair in rules.lairs.iter().filter(|lair| room_known(&lair.cells)) {
        let cells: Vec<HexCoord> = lair.cells.iter().copied().collect();
        let sealed = lair.released.is_none();
        let role = if sealed { Role::Guardian } else { Role::Muted };
        out.push(across(
            &on_deck,
            &cells,
            Piece::Disc,
            Vec3::new(3.4, 0.5, 3.4),
            0.0,
            0.0,
            role,
        ));
        if sealed {
            out.push(
                across(
                    &on_deck,
                    &cells,
                    Piece::Block,
                    Vec3::new(5.2, 0.8, 0.8),
                    0.5,
                    std::f32::consts::FRAC_PI_4,
                    Role::Background,
                )
                .moving(Motion::Pulse, 0.0),
            );
        }
    }

    // The Rogue's tiles, laid by debt: a small red diamond on each.
    for &cell in rules.rogue_tiles.iter().filter(|cell| known(cell)) {
        out.push(Token {
            piece: Piece::Block,
            role: Role::Guardian,
            at: Transform::from_translation(on_deck(cell, 0.2))
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4))
                .with_scale(Vec3::new(1.3, 0.4, 1.3)),
            motion: None,
        });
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
        out.push(
            block(
                &on_deck,
                goal,
                Vec3::new(4.0, 2.8, 0.4),
                13.2,
                pole + Vec3::new(2.2, 0.0, 0.0),
                Role::Valid,
            )
            .moving(Motion::Flutter, 0.0),
        );
    }
    out
}

/// The two bars of a chevron standing over a cell, pointing up (`up`) or down.
pub(super) fn chevron(at: Vec3, up: bool) -> [Transform; 2] {
    let tilt = if up { 0.75 } else { -0.75 };
    let bar = |x: f32, lean: f32| {
        Transform::from_translation(at + Vec3::new(x, 0.0, 0.0))
            .with_rotation(Quat::from_rotation_z(lean))
            .with_scale(Vec3::new(3.4, 0.9, 0.9))
    };
    [bar(-1.1, tilt), bar(1.1, -tilt)]
}

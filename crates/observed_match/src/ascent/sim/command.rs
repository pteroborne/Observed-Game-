//! Stable Architect command shape and named authority refusals.

use observed_hex::{HexCoord, HexFace};

use super::CardId;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ThresholdKey {
    pub cell: HexCoord,
    pub face: HexFace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoorState {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchitectCommand {
    Play {
        card: CardId,
        target: HexCoord,
        rotation: u8,
    },
    Requisition,
    /// Put one card from the hand on the discard pile and draw its replacement, at the
    /// price of the ordinary placement cooldown (2026-10-10): cards that will not fit
    /// now cycle quickly, without the requisition's Guardian.
    Discard {
        card: CardId,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandRefusal {
    MatchFinished,
    Cooldown,
    CardNotInHand,
    UnknownTarget,
    VoidTarget,
    CollapsedFloor,
    NoChange,
    WrongDistrict,
    Observed,
    Occupied,
    Anchored,
    PrisonCore,
    NoLocalAttachment,
    InvalidThreshold,
    DoorAlreadyPresent,
    /// A stamped room or a vertical link: in a first-person facility these are built
    /// whole, and one cell of them cannot be rewritten alone.
    FixedStructure,
    /// The authored tile corpus has no tile of this shape.
    Unbuildable,
    /// A directive or sensor card is the Rogue's to play, not a team's.
    RogueOnly,
    /// A door on a doorway of the room a floor's generator stands in: the generator is
    /// contested, and nobody may shut the others out of it (2026-10-10).
    GeneratorDoorway,
    /// Outside floor one's hexagon, in a match that opened on one: rock.
    OutsideFloor,
    /// A tile with its back to a doorway of a stair, or of an opening's hub.
    WallsOffStair,
    /// A team's tile whose doorways would disagree with a built neighbour's, or open onto
    /// a retracted hole, other than a repair that leaves fewer: a contradiction, which
    /// retracts tiles until it is closed. Only the Rogue builds one (the 2026-10-13 playtest: a team's own mismatch set its route
    /// retracting under it, tile after tile, with nothing on the desk saying why).
    Mismatched,
}

impl CommandRefusal {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::MatchFinished => "the match has ended",
            Self::Cooldown => "Architect cooldown is active",
            Self::CardNotInHand => "that card is not in hand",
            Self::UnknownTarget => "that cell has not been mapped",
            Self::CollapsedFloor => "this floor has permanently collapsed",
            Self::NoChange => {
                "this would leave the same connections; rotate or choose another tile"
            }
            Self::VoidTarget => "there is no tile at that target",
            Self::WrongDistrict => "the card belongs to the other district",
            Self::Observed => "an Observer is holding that tile in view",
            Self::Occupied => "an actor occupies that tile",
            Self::Anchored => "an anchor or open door holds that tile",
            Self::PrisonCore => "the prison core cannot be rewritten",
            Self::NoLocalAttachment => "the tile does not fit any selected boundary",
            Self::InvalidThreshold => "that face is not an open threshold",
            Self::DoorAlreadyPresent => "a deployable door already owns that threshold",
            Self::GeneratorDoorway => "the generator room's doorways stay open to every team",
            Self::OutsideFloor => "that is solid rock, outside the floor",
            Self::WallsOffStair => "it would wall off the way up: open a doorway onto the stair",
            Self::Mismatched => {
                "its doorways would not meet its neighbours': turn it until every doorway matches"
            }
            Self::FixedStructure => "rooms and stairs are built whole and cannot be rewritten",
            Self::Unbuildable => "no authored tile has that shape",
            Self::RogueOnly => "only the Rogue directs the Guardians or installs sensors",
        }
    }
}

//! The opening: floor one laid by the Architects before anybody walks it.
//!
//! The 2026-10-10 playtest's bots climbed six floors in 3.8 minutes while their Architect
//! made two plays, and won without needing one. The generated building already has its way
//! up, so an Architect is never on the team's critical path. The opening puts them there
//! (docs/playtests/2026-10-10-solo-playtest.md, "Pacing"), and the Opening Lab
//! (`tools/opening_lab`) tuned how (docs/plans/opening_lab_into_the_game.md).
//!
//! Floor one starts unbuilt between each team's corner and the stair up, and the match
//! opens with [`OPENING_TICKS`] in which the bodies stand and the Architects lay the
//! route (`ArchitectLab::opening_until`). The layout is the lab's (`hexagon`): a hexagon
//! whose corners are all alike, the stair at its centre behind a hub hall that faces both
//! teams, wonders and lairs mirrored so each team faces the same floor. The solve pins the
//! stair there ([`opening_pins`]); a facility that does not have it falls back to the
//! fairest stair the solve made (`fairest`).

use std::collections::BTreeMap;

use observed_core::TeamId;
use observed_facility::hex_wfc::{
    ClimbTurn, HexArchetype, HexPin, HexPlacement, HexSpace, HexWfcConfig, PinIntent, PinPortClass,
    PinSet, authored_climb_shaped, lateral_bit,
};
use observed_hex::{HexCoord, HexFace, PortClass};

use crate::hex_wfc::{HexMatchConfig, HexMatchContent, HexMatchError, HexWfcMatch};

mod fairest;
mod hexagon;

/// How long an opening without a ring road lasts (`fairest`): ninety seconds at sixty
/// ticks a second. The hexagon's ring replaces it (the 2026-10-13 playtest: "if we have
/// the ring, then we don't need a setup phase").
pub const OPENING_TICKS: u64 = 90 * 60;

/// The kinds of wonder a team's sector holds, in the order they are placed.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum WonderKind {
    Generator,
    Station,
    Archive,
}

impl WonderKind {
    pub const ALL: [Self; 3] = [Self::Generator, Self::Station, Self::Archive];
}

/// A room the opening placed for one team's sector, and its mirror in the other's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpeningRoom {
    /// Whose sector it stands in.
    pub team: TeamId,
    /// A wonder's reward; `None` for a lair.
    pub kind: Option<WonderKind>,
    pub cells: Vec<HexCoord>,
}

/// What the opening laid out on floor one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpeningFloor {
    /// The foot of the stair up: where every team's route leads.
    pub stair: HexCoord,
    /// The cell each team starts on.
    pub starts: BTreeMap<TeamId, HexCoord>,
    /// The hexagon floor one is, its centre and radius, when the lattice has one.
    pub hexagon: Option<(HexCoord, u16)>,
    pub wonders: Vec<OpeningRoom>,
    pub lairs: Vec<OpeningRoom>,
    /// The ring road round the hexagon's edge, built from the start (`hexagon`).
    pub ring: Vec<HexCoord>,
    /// How long the bodies stand while the routes are laid: [`OPENING_TICKS`] without a
    /// ring, none with one, whose Observers run the ring while their Architect builds.
    pub planning: u64,
}

/// Why floor one could not be laid out for an opening.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpeningError {
    /// Floor one has no stair up.
    NoStair,
    /// Nowhere on floor one to start a team.
    NoStart(TeamId),
    /// The facility refused the clearing.
    Clearing,
    /// A team's bodies would not fit at its start.
    Blocked(TeamId),
}

/// How many cells it is from the middle of each of an Ascent's floors to its corners. Every
/// floor is a hexagon (2026-10-15, Will: "use a hexagon shape for all the floors ... could
/// be radius 8"), floor one's board as the lab plays it.
pub const FLOOR_RADIUS: u16 = 8;

/// The Ascent's facility: the production lattice, every floor a hexagon of
/// [`FLOOR_RADIUS`], the summit in the middle of the top floor.
#[must_use]
pub const fn facility() -> HexWfcConfig {
    HexWfcConfig::hexagon(FLOOR_RADIUS)
}

/// Floor one's hexagon on `config`'s lattice: its centre and radius. The largest that
/// fits, centred on the lattice; `None` where it would be too small to play on, or there is
/// no floor above for its stair to reach. A 24 by 17 lattice holds a radius of 8.
#[must_use]
pub fn opening_hexagon(config: HexWfcConfig) -> Option<(HexCoord, u16)> {
    let radius = (config.rows.saturating_sub(1) / 2).min(config.cols.saturating_sub(1) / 2);
    if config.levels < 2 || radius < 4 {
        return None;
    }
    let centre = HexCoord {
        q: config.cols.saturating_sub(1) / 2,
        r: config.rows.saturating_sub(1) / 2,
        level: 0,
    };
    Some((centre, radius))
}

/// The hub hall at the hexagon's centre: a doorway toward each team's corner, east and
/// west, the stair's foot to the north-east, and the south-west to keep it symmetric
/// under a half turn.
fn hub_doors() -> u8 {
    lateral_bit(HexFace::East)
        | lateral_bit(HexFace::NorthEast)
        | lateral_bit(HexFace::West)
        | lateral_bit(HexFace::SouthWest)
}

/// The stair the hub leads to: a straight flight climbing north-east from the cell beside
/// the hub, its landing on floor two.
fn centre_stair(config: HexWfcConfig, hub: HexCoord) -> Option<[HexPlacement; 4]> {
    let foot = config.grid().neighbor(hub, HexFace::NorthEast)?;
    authored_climb_shaped(
        config,
        foot,
        HexFace::NorthEast,
        ClimbTurn::Ahead,
        ClimbTurn::Ahead,
    )
}

/// What an opening match's solve must honour: the hub at the centre of floor one's
/// hexagon and the stair behind it, so the solve builds floor two to meet the stair. A
/// stair chosen after the solve can land in a region of floor two with no way on, once
/// floor one is cleared; a pinned one cannot. Proved on eight production seeds
/// (2026-10-12): every one solved, and every stair still reached the summit with floor one
/// cleared. `None` where the lattice has no hexagon.
#[must_use]
pub fn opening_pins(config: HexWfcConfig) -> Option<PinSet> {
    let (hub, _) = opening_hexagon(config)?;
    let stair = centre_stair(config, hub)?;
    let mut pins = vec![HexPin {
        q: hub.q,
        r: hub.r,
        level: hub.level,
        intent: PinIntent::Ports {
            doors: hub_doors(),
            up: PinPortClass::Sealed,
            down: PinPortClass::Sealed,
        },
    }];
    pins.extend(stair.iter().map(|placement| HexPin {
        q: placement.coord.q,
        r: placement.coord.r,
        level: placement.coord.level,
        intent: PinIntent::Archetype(placement.archetype),
    }));
    Some(PinSet {
        id: "ascent-opening".to_owned(),
        note: "Floor one's hub and stair, at the centre of its hexagon".to_owned(),
        cols: config.cols,
        rows: config.rows,
        levels: config.levels,
        pins,
    })
}

/// Lay floor one of `physical` out for an opening, and stand each team at its start:
/// the hexagon where the solve honoured its pins, the fairest stair otherwise. Before the
/// first tick, and before the Ascent rules are made from the facility.
pub fn prepare(physical: &mut HexWfcMatch) -> Result<OpeningFloor, OpeningError> {
    if hexagon::honoured(physical) {
        hexagon::prepare(physical)
    } else {
        fairest::prepare(physical)
    }
}

/// Whether an opening of `physical` leaves its stair a way to the summit: floor one laid
/// out as the opening lays it, on a copy, then the climb from the stair. The solve
/// guarantees a way from its spawn to its summit, and floor one can carry that way; an
/// opening clears floor one, and on the hexagon facility one seed in a few loses it.
#[must_use]
pub fn opening_leads_up(physical: &HexWfcMatch) -> bool {
    let mut trial = physical.clone();
    prepare(&mut trial).is_ok_and(|floor| {
        trial
            .facility
            .route_between(floor.stair, trial.facility.config.exit())
            .is_some()
    })
}

/// An Ascent's facility for `seed`: solved with the opening's pins, and refused
/// ([`HexMatchError::OpeningCutOff`]) when its opening would leave no way up
/// ([`opening_leads_up`]), so a launch that may move its seed moves on to the next.
pub fn solve_opening(
    seed: u64,
    config: HexMatchConfig,
    content: std::sync::Arc<HexMatchContent>,
) -> Result<HexWfcMatch, HexMatchError> {
    let physical = HexWfcMatch::new_with_pins(seed, config, content, opening_pins(config.wfc))?;
    if opening_leads_up(&physical) {
        Ok(physical)
    } else {
        Err(HexMatchError::OpeningCutOff)
    }
}

fn unbuilt(coord: HexCoord) -> HexPlacement {
    HexPlacement {
        coord,
        space: HexSpace::Void,
        archetype: HexArchetype::Void,
        doors: 0,
        low_doors: 0,
        up: PortClass::Sealed,
        down: PortClass::Sealed,
    }
}

#[cfg(test)]
mod tests;

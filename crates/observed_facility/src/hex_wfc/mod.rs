//! The Arc L hex-prism WFC facility solver.
//!
//! Sibling of [`crate::full_wfc`] built on the [`observed_hex`] grid
//! vocabulary. Phase 90 scope: full 3D (lateral `Door` ports plus vertical
//! `ShaftOpen`/`RampOpen` ports), multi-hex room blueprints stamped before
//! collapse, deterministic collapse with a forced spawn→exit route that may
//! climb, an optional [`trace::SolveStep`] log so the lab can replay a solve
//! step by step, and incremental observation-safe relayout.

pub mod blueprint;
mod collapse;
mod constraints;
mod context;
mod directed;
pub mod exposure;
pub mod maze;
pub mod neighborhood;
#[cfg(test)]
mod neighborhood_tests;
pub mod pins;
pub mod profile;
pub mod region;
mod relayout;
#[cfg(test)]
mod relayout_tests;
mod routing;
pub mod score;
#[cfg(test)]
mod tests;
mod topology;
mod trace;
#[cfg(test)]
mod trace_tests;
mod validate;
mod variants;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use observed_content::ArchitectureRegister;
use observed_core::{CorridorId, RoomId};

pub use blueprint::{
    RoomBlueprint, StampedBlueprint, blueprint_cell_archetype, blueprint_for_role,
};
pub use context::{HexInfluenceField, PROFILE_MAX, PROFILE_MIN};
pub use directed::{
    authored_archive_well, authored_chargeworks, authored_cistern_room, authored_climb,
    authored_climb_shaped, authored_hall, authored_jade_nave, authored_last_promenade,
    authored_rain_court, authored_switching_concourse, stair_rotation, stair_shape,
};
pub use neighborhood::{
    FaceDomain, NeighborCandidate, Neighborhood, NeighborhoodError, neighborhood,
};
pub use observed_hex::{HexCoord, HexFace, HexGridSize, LatticeShape, PortClass, PortSignature};
pub use pins::{PinDiagnostic, PinFailure, diagnose_pins, resolved_pins};
pub use profile::{
    ArchetypeBias, COMPOSITION_PROFILE_VERSION, CompositionTendencies, DistrictBias,
    HexCompositionProfile, HexPin, PinIntent, PinPortClass, PinSet, ProfileDefect, ScoreWeights,
    SearchPolicy,
};
pub use region::{Gateway, Region, RegionKey, RegionPlan, region_plan};
pub use relayout::{
    DEFAULT_MUTATION_MAX_CELLS, DEFAULT_MUTATION_TARGET_CELLS, DistrictSite, HexMutationRegion,
    HexObservationFrame, HexRelayoutCandidate, HexRelayoutDelta, HexRelayoutProgress,
    HexRelayoutWork, HexThresholdKey, district_sites,
};
pub use score::{LayoutScore, score_layout, score_layout_with};
pub use topology::{HexRoute, MAX_CONNECTION_COST, components, disconnected_cells};
pub use trace::{
    CellTrace, SolveStep, TraceSummary, cells_from_world, fold_trace, summarise_trace,
};
pub use variants::{
    HexGeometryDemand, climb_bond, climb_tile_archetype, demandable_signatures, geometry_demands,
    placement_tile_archetype, spans_join,
};

/// What a collapsed cell is, coarsely.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum HexSpace {
    /// Unbuilt mass. Opaque, impassable, and not somewhere anything can be put.
    Void,
    /// Open air: outside the building, or the hollow core of it.
    ///
    /// Impassable like `Void` and distinguished from it by one thing that matters —
    /// **sight passes through**. `Void` meant both "solid rock" and "outside", and
    /// conflating them is why an Observer cannot see out of a window or across an atrium.
    ///
    /// Measured before it was added: letting observation cross open space multiplies
    /// what a watcher covers by 2.6x to 3.2x across the four scenario shapes, and
    /// saturates by a range of four cells. See `labs/suspension_lab`.
    ///
    /// The collapse never produces this. It is applied afterwards by
    /// [`HexWfcWorld::mark_open_air`], so a facility that does not ask for it is byte for
    /// byte what it was.
    Air,
    Room,
    Hall,
}

impl HexSpace {
    /// Structure: somewhere an actor can be.
    ///
    /// Use this rather than comparing against `Void`. Before [`HexSpace::Air`] existed
    /// `space != Void` meant exactly "built", and fifty-two call sites across two crates
    /// were written that way — adding a second unbuilt state made every one of them
    /// silently treat open air as floor, which is how a falling Observer came to land in
    /// mid-air. A predicate keeps the intent where the reader can see it.
    #[must_use]
    pub const fn built(self) -> bool {
        matches!(self, Self::Room | Self::Hall)
    }

    /// Not structure: unbuilt mass, or open air.
    #[must_use]
    pub const fn unbuilt(self) -> bool {
        matches!(self, Self::Void | Self::Air)
    }

    /// Stops a line of sight. The one place air and rock differ.
    #[must_use]
    pub const fn opaque(self) -> bool {
        !matches!(self, Self::Air)
    }

    /// The space as the collapse drew it. The collapse never draws air: a cell classified
    /// as air was drawn as `Void`, and that is the catalogue variant it corresponds to.
    /// Anything that matches a placement against the catalogue compares this, or an air
    /// cell matches no variant at all.
    #[must_use]
    pub const fn as_drawn(self) -> Self {
        match self {
            Self::Air => Self::Void,
            other => other,
        }
    }
}

/// Traversal grammar of a collapsed cell (Phase 88 lateral subset).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum HexArchetype {
    Void,
    Room,
    Straight,
    Corner,
    Junction,
    /// Open floor with no perimeter walls of its own. Adjacent `Expanse` cells
    /// leave their shared faces open, so a run of them reads as one continuous
    /// volume rather than as a row of tiles — the vocabulary the solver was
    /// missing for a vast space.
    Expanse,
    /// A manufacturing wonder sector, selected by role and exact lattice heading.
    Chargeworks {
        part: ChargeworksPart,
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// A reservoir sector with two full-height spans and an exact lattice heading.
    Cistern {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// One cell of a climb composition: a flight that rises a storey across several
    /// cells rather than inside one (`docs/climb_compositions_plan.md`). `heading` is
    /// the lateral direction the flight climbs toward. The cells find each other
    /// through [`PortClass::Span`] faces, in [`ClimbPart`] order along one heading.
    Climb {
        part: ClimbPart,
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// A Library reading chamber sector with connected elevated galleries.
    ArchiveWell {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },

    /// A Zen rain garden sector, with opaque screens and a covered veranda.
    RainCourt {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// A Lumen transit hall sector, with fixed canopy lighting and three approaches.
    SwitchingConcourse {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// Monument piers, exposed upper crossings and sheltered watching landings.
    JadeNave {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
    /// Sky bridges and sheltered landings around genuine open floor.
    LastPromenade {
        #[cfg_attr(feature = "serde", serde(with = "serde_face"))]
        heading: HexFace,
    },
}

/// Three distinct spaces in the Chargeworks card composition.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ChargeworksPart {
    Fabricator,
    Transfer,
    Receiver,
}

/// One cell of a climb composition, in the order a body climbs through it.
///
/// A composition's shape is carried by the two cells it changes: the mid cell's
/// flight may turn as it crosses, and the landing may be left by any of four faces.
/// The foot and the high cell are the same in every shape.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ClimbPart {
    /// Entered by its doors on the low side; the flight starts here.
    Foot,
    /// The flight carried on, span to span, entered along the heading and left by
    /// `turn`: straight across, or round a turn.
    Mid { turn: ClimbTurn },
    /// The flight reaching the next floor, open to the landing above.
    High,
    /// The storey above the high cell: open over the flight, left by the face `exit`
    /// names from the flight's own heading.
    Landing { exit: ClimbTurn },
}

impl ClimbPart {
    /// Every part in every shape the catalogue builds.
    pub const ALL: [Self; 11] = [
        Self::Foot,
        Self::Mid {
            turn: ClimbTurn::Ahead,
        },
        Self::Mid {
            turn: ClimbTurn::Left,
        },
        Self::Mid {
            turn: ClimbTurn::SharpLeft,
        },
        Self::Mid {
            turn: ClimbTurn::SharpRight,
        },
        Self::Mid {
            turn: ClimbTurn::Right,
        },
        Self::High,
        Self::Landing {
            exit: ClimbTurn::Ahead,
        },
        Self::Landing {
            exit: ClimbTurn::Left,
        },
        Self::Landing {
            exit: ClimbTurn::Right,
        },
        Self::Landing {
            exit: ClimbTurn::Back,
        },
    ];

    /// The straight mid cell.
    pub const MID: Self = Self::Mid {
        turn: ClimbTurn::Ahead,
    };
    /// The landing left straight on.
    pub const LANDING: Self = Self::Landing {
        exit: ClimbTurn::Ahead,
    };

    /// Whether this is a mid cell, of any shape.
    #[must_use]
    pub const fn is_mid(self) -> bool {
        matches!(self, Self::Mid { .. })
    }

    /// Whether this is a landing, of any shape.
    #[must_use]
    pub const fn is_landing(self) -> bool {
        matches!(self, Self::Landing { .. })
    }
}

/// A direction relative to a climb's heading, as whole lateral faces counted from the
/// heading toward its right: `Right` is the next face in [`HexFace::LATERAL`] order,
/// `Back` the face behind.
///
/// Face order runs East, SouthEast, SouthWest: clockwise seen from above, so the next
/// face is on a climbing body's right. The forge authors every climb heading east and
/// numbers its faces the same way.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum ClimbTurn {
    Ahead,
    /// 60 degrees right.
    Right,
    /// 120 degrees right.
    SharpRight,
    Back,
    /// 120 degrees left.
    SharpLeft,
    /// 60 degrees left.
    Left,
}

impl ClimbTurn {
    /// The turns a mid cell's flight takes: every one but straight back.
    pub const BENDS: [Self; 5] = [
        Self::Ahead,
        Self::Left,
        Self::SharpLeft,
        Self::SharpRight,
        Self::Right,
    ];

    /// The faces a landing is left by. Not the two beside the face behind: from the
    /// pad where the flight arrives, both are as far round as the face behind, which
    /// is the one a switchback needs.
    pub const EXITS: [Self; 4] = [Self::Ahead, Self::Left, Self::Right, Self::Back];

    /// How many lateral faces round to the right of the heading.
    #[must_use]
    pub const fn offset(self) -> usize {
        self as usize
    }

    /// The face this turn names from `heading`.
    #[must_use]
    pub const fn apply(self, heading: HexFace) -> HexFace {
        HexFace::LATERAL[(heading.index() + self.offset()) % 6]
    }

    /// The turn that takes `heading` to `face`, for a lateral `face`.
    #[must_use]
    pub const fn between(heading: HexFace, face: HexFace) -> Self {
        match (face.index() + 6 - heading.index()) % 6 {
            0 => Self::Ahead,
            1 => Self::Right,
            2 => Self::SharpRight,
            3 => Self::Back,
            4 => Self::SharpLeft,
            _ => Self::Left,
        }
    }
}

impl HexArchetype {
    /// The lateral faces, as a door mask, where this cell's flight runs on into the
    /// next cell of its composition. They are open like doors, so routes and topology
    /// cross them unchanged, and they present [`PortClass::Span`] rather than `Door`.
    #[must_use]
    pub const fn span_mask(self) -> u8 {
        match self {
            Self::LastPromenade { heading }
            | Self::JadeNave { heading }
            | Self::SwitchingConcourse { heading }
            | Self::RainCourt { heading }
            | Self::ArchiveWell { heading }
            | Self::Cistern { heading }
            | Self::Chargeworks { heading, .. } => {
                lateral_bit(heading) | lateral_bit(HexFace::LATERAL[(heading.index() + 1) % 6])
            }
            Self::Climb { part, heading } => match part {
                ClimbPart::Foot => lateral_bit(heading),
                ClimbPart::Mid { turn } => {
                    lateral_bit(heading.opposite()) | lateral_bit(turn.apply(heading))
                }
                ClimbPart::High => lateral_bit(heading.opposite()),
                ClimbPart::Landing { .. } => 0,
            },
            _ => 0,
        }
    }

    /// The faces a climb cell's flight enters by and leaves by, where it has them.
    /// The heading is the way the flight runs through the cell, so a mid cell's
    /// heading is the way it was entered and its high cell's the way it was left.
    #[must_use]
    pub const fn flight_faces(self) -> Option<(Option<HexFace>, Option<HexFace>)> {
        match self {
            Self::Climb { part, heading } => Some(match part {
                ClimbPart::Foot => (None, Some(heading)),
                ClimbPart::Mid { turn } => (Some(heading.opposite()), Some(turn.apply(heading))),
                ClimbPart::High => (Some(heading.opposite()), None),
                ClimbPart::Landing { .. } => (None, None),
            }),
            _ => None,
        }
    }
}

/// The four cells of the climb composition the cell at `coord` belongs to, foot first,
/// if `archetype_at` reads a climb there and the lattice holds the whole of it. A
/// composition is one unit: whatever pins, pockets or rewrites one of its cells takes
/// all four.
///
/// A composition's shape is its mid cell's turn, so the mid cell is read from
/// `archetype_at` wherever `coord` is not it: `None` where it is missing or is not
/// the mid cell this one's flight runs through.
#[must_use]
pub fn composition_cells(
    grid: observed_hex::HexGridSize,
    coord: HexCoord,
    archetype_at: impl Fn(HexCoord) -> Option<HexArchetype>,
) -> Option<[HexCoord; 4]> {
    let HexArchetype::Climb { part, heading } = archetype_at(coord)? else {
        return None;
    };
    let mid = match part {
        ClimbPart::Foot => grid.neighbor(coord, heading)?,
        ClimbPart::Mid { .. } => coord,
        ClimbPart::High => grid.neighbor(coord, heading.opposite())?,
        ClimbPart::Landing { .. } => {
            grid.neighbor(grid.neighbor(coord, HexFace::Down)?, heading.opposite())?
        }
    };
    let HexArchetype::Climb {
        part: ClimbPart::Mid { turn },
        heading: entered,
    } = archetype_at(mid)?
    else {
        return None;
    };
    let foot = grid.neighbor(mid, entered.opposite())?;
    let high = grid.neighbor(mid, turn.apply(entered))?;
    let landing = grid.neighbor(high, HexFace::Up)?;
    let cells = [foot, mid, high, landing];
    // The cell asked about must be the one of this composition its part says.
    let index = match part {
        ClimbPart::Foot => 0,
        ClimbPart::Mid { .. } => 1,
        ClimbPart::High => 2,
        ClimbPart::Landing { .. } => 3,
    };
    (cells[index] == coord).then_some(cells)
}

/// [`composition_cells`] read from a facility's placements.
#[must_use]
pub fn composition_in(
    grid: observed_hex::HexGridSize,
    placements: &BTreeMap<HexCoord, HexPlacement>,
    coord: HexCoord,
) -> Option<[HexCoord; 4]> {
    composition_cells(grid, coord, |cell| {
        placements.get(&cell).map(|placement| placement.archetype)
    })
}

/// A climb's heading as its face index, for the optional serialised form:
/// `observed_hex` stays dependency-free.
#[cfg(feature = "serde")]
mod serde_face {
    use observed_hex::HexFace;

    pub fn serialize<S: serde::Serializer>(face: &HexFace, out: S) -> Result<S::Ok, S::Error> {
        #[allow(clippy::cast_possible_truncation)]
        out.serialize_u8(face.index() as u8)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(input: D) -> Result<HexFace, D::Error> {
        let index = <u8 as serde::Deserialize>::deserialize(input)?;
        HexFace::LATERAL
            .get(usize::from(index))
            .copied()
            .ok_or_else(|| serde::de::Error::custom("a climb heads along a lateral face"))
    }
}

/// One collapsed cell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexPlacement {
    pub coord: HexCoord,
    pub space: HexSpace,
    pub archetype: HexArchetype,
    /// Lateral door mask, bit `face.index()` for the six lateral faces.
    pub doors: u8,
    /// Open lateral doorway faces with three metres of clearance. Never includes spans.
    pub low_doors: u8,
    pub up: PortClass,
    pub down: PortClass,
}

impl HexPlacement {
    #[must_use]
    pub const fn is_open(&self, face: HexFace) -> bool {
        face.is_lateral() && self.doors & lateral_bit(face) != 0
    }

    /// Specialize clearances from the canonical floor district before validating
    /// connections. Topology domains remain shared because lowering both ends of
    /// every doorway on one storey preserves their compatibility relation.
    #[must_use]
    pub fn on_floor(mut self, levels: u8) -> Self {
        self.low_doors = if ArchitectureRegister::for_floor(self.coord.level, levels)
            == ArchitectureRegister::LiminalGrid
        {
            self.doors & !self.archetype.span_mask()
        } else {
            0
        };
        self
    }

    /// The typed port view of this cell: doors, a climb's spans, and its vertical
    /// ports.
    #[must_use]
    pub fn ports(&self) -> PortSignature {
        let mut ports = [PortClass::Sealed; 8];
        let spans = self.archetype.span_mask();
        for face in HexFace::LATERAL {
            if self.is_open(face) {
                ports[face.index()] = if spans & lateral_bit(face) != 0 {
                    PortClass::Span
                } else if self.low_doors & lateral_bit(face) != 0 {
                    PortClass::LowDoor
                } else {
                    PortClass::Door
                };
            }
        }
        ports[HexFace::Up.index()] = self.up;
        ports[HexFace::Down.index()] = self.down;
        PortSignature::try_from_ports(ports).expect("lateral doors are always a valid signature")
    }
}

/// Bit for a lateral face in a door mask.
#[must_use]
pub const fn lateral_bit(face: HexFace) -> u8 {
    debug_assert!(face.is_lateral());
    1 << (face as u8)
}

/// Solver configuration. Defaults give a mid-size single-level rhombus that
/// the corpus tests prove solvable across seeds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexWfcConfig {
    pub cols: u16,
    pub rows: u16,
    pub levels: u8,
    pub min_rooms: usize,
    pub max_rooms: usize,
    pub retry_budget: u32,
    /// Minimum lateral hex distance between any two rooms.
    pub min_room_distance: u32,
    /// The floors' outline: the parallelogram `cols` by `rows`, or the hexagon inside
    /// it ([`HexWfcConfig::hexagon`]).
    pub shape: LatticeShape,
}

/// What one candidate layout produced in a multi-candidate search.
///
/// The whole ladder is returned, losers included, because an author choosing a
/// candidate count needs to see whether the extra solves are buying anything.
/// A search that reports only its winner cannot answer "was four candidates
/// worth four times the solve time" - the spread between best and worst is the
/// answer, and it is only visible if the losers are kept.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidateOutcome {
    /// Position in the search, where 0 is `seed` itself.
    pub index: u32,
    /// The seed this candidate was actually solved at.
    pub seed: u64,
    /// `None` when this candidate failed to solve. A failed candidate is
    /// skipped rather than fatal, so it is recorded rather than dropped: a
    /// ladder with a hole in it is a solvability signal.
    pub score: Option<LayoutScore>,
    /// Whether this candidate won and is the layout being returned.
    pub winner: bool,
}

/// Minimum authored-room distribution for a production match.
///
/// The compact lab fixtures keep using [`HexWfcConfig::min_rooms`] and
/// [`HexWfcConfig::max_rooms`]. The canonical match supplies this explicit
/// quota so multiple rooms of the same role are intentional and the amount of
/// contested keystone supply scales with the number of teams.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexRoomQuotas {
    pub decision: usize,
    pub decoherence_fork: usize,
    pub dual_station: usize,
    pub monitor: usize,
    pub anchor_checkpoint: usize,
    pub recovery: usize,
    pub guardian_control: usize,
    pub keystone: usize,
}

impl HexRoomQuotas {
    #[must_use]
    pub const fn for_team_count(team_count: u8) -> Self {
        let scaled_keystones = (team_count as usize * 5).div_ceil(2);
        Self {
            decision: 6,
            decoherence_fork: 4,
            dual_station: 3,
            monitor: 3,
            anchor_checkpoint: 3,
            recovery: 3,
            guardian_control: 1,
            keystone: if scaled_keystones < 4 {
                4
            } else {
                scaled_keystones
            },
        }
    }

    #[must_use]
    pub const fn total_with_start_and_exit(self) -> usize {
        2 + self.decision
            + self.decoherence_fork
            + self.dual_station
            + self.monitor
            + self.anchor_checkpoint
            + self.recovery
            + self.guardian_control
            + self.keystone
    }
}

impl Default for HexWfcConfig {
    fn default() -> Self {
        Self {
            cols: 12,
            rows: 9,
            levels: 1,
            min_rooms: 4,
            max_rooms: 8,
            retry_budget: 100,
            min_room_distance: 2,
            shape: LatticeShape::Parallelogram,
        }
    }
}

impl HexWfcConfig {
    /// Production facility dimensions. [`Default`] remains the compact
    /// solver/corpus fixture; benchmarks and yield audits use this explicit
    /// 3,264-cell configuration.
    ///
    /// **Was 28x20x10, 5,600 cells, until Arc T's T-4 measured it.** The finding
    /// (backlog #33) was that a match is spent traversing rather than deciding,
    /// and the instruction was to treat size as a measurement rather than a
    /// guess. Twelve lattices against the six baseline seeds:
    ///
    /// ```text
    /// lattice      cells  attempts  slowest  route  cells/module  deg4+%
    /// 28x20x10      5600         2    1.07s     60          44.6    28.4
    /// 28x20x8       4480         1    0.40s     57          35.0    28.4
    /// 24x17x10      4080         3    0.77s     54          31.7    26.8
    /// 24x17x8       3264         1    0.25s     52          25.6    27.4
    /// 24x17x6       2448         3    0.40s     49          19.0    26.8
    /// 22x16x8       2816         6    1.17s     47          21.9    26.0
    /// 21x15x8       2520        10    1.65s     47          19.3    24.9
    /// 20x14x8       2240        16    2.10s     42          17.1    26.2
    /// 18x13x8       1872        24    2.48s     40          14.1    25.0
    /// 16x12x8       1536  UNSOLVED at every seed
    /// ```
    ///
    /// **Floor area drives the cost, not height.** At 28x20 and 24x17 the level
    /// count barely moves solve attempts; below roughly four hundred cells of
    /// floor the retry count climbs fast and then stops solving. Thirty rooms
    /// at `min_room_distance` need ground rather than storeys, so the axis to
    /// cut is the one that was not obvious.
    ///
    /// This size is the best-cost row of the sweep - one attempt and a quarter
    /// second, four times faster than the size it replaces, against a 2 s LAN
    /// client timeout the old size was within a factor of two of. It also cuts
    /// the spawn-to-exit route from 60 cells to 52 and takes each authored
    /// module from covering 44.6 cells to 25.6.
    ///
    /// 24x17x6 is the next step down and was not taken: it is denser again
    /// (19.0) and shorter again (49) at three attempts, but it spends a quarter
    /// of the facility's verticality, which is an identity the districts, the
    /// ramp kit and the stair towers are all built around. If a playtest still
    /// reports too much traversing, that is the row to take, and the cliff is
    /// not until 22x16.
    ///
    /// Unlike the composition profile, this is **not** a LAN lockout: the match
    /// config carries `cols`/`rows`/`levels` over the wire, so peers agree on
    /// whatever the host sends rather than on a compiled-in constant.
    #[must_use]
    pub const fn arc_default() -> Self {
        Self {
            cols: 24,
            rows: 17,
            levels: 8,
            // Start + exit + every current authored gameplay role. Production
            // must never silently omit the lantern caches or Guardian origin.
            min_rooms: 9,
            max_rooms: 10,
            retry_budget: 100,
            min_room_distance: 2,
            shape: LatticeShape::Parallelogram,
        }
    }

    /// [`HexWfcConfig::arc_default`]'s floors as hexagons of `radius`, every corner alike:
    /// the Architect Ascent's facility, whose floors are boards (2026-10-15, Will: "use a
    /// hexagon shape for all the floors"). The way in is on floor one's west corner, the
    /// summit at the middle of the top floor.
    #[must_use]
    pub const fn hexagon(radius: u16) -> Self {
        Self {
            cols: 2 * radius + 1,
            rows: 2 * radius + 1,
            shape: LatticeShape::Hexagon,
            ..Self::arc_default()
        }
    }

    #[must_use]
    pub const fn grid(&self) -> HexGridSize {
        HexGridSize {
            cols: self.cols,
            rows: self.rows,
            levels: self.levels,
            shape: self.shape,
        }
    }

    #[must_use]
    pub const fn spawn(&self) -> HexCoord {
        match self.grid().hexagon_centre(0) {
            // The west corner.
            Some((centre, _)) => HexCoord { q: 0, ..centre },
            None => HexCoord {
                q: 0,
                r: 0,
                level: 0,
            },
        }
    }

    #[must_use]
    pub const fn exit(&self) -> HexCoord {
        let top = self.levels.saturating_sub(1);
        match self.grid().hexagon_centre(top) {
            // The middle of the top floor.
            Some((centre, _)) => centre,
            None => HexCoord {
                q: self.cols - 1,
                r: self.rows - 1,
                level: top,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HexWfcError {
    RetryBudgetExhausted {
        attempts: u32,
        /// Why the final attempt was rejected — retry-budget tuning signal.
        last_failure: Option<&'static str>,
    },
    InvalidConfig,
    StaleCandidate,
    UnsafeChange(HexCoord),
    MissingPlayerRoute(observed_core::PlayerId),
    MissingObjectiveRoute(HexCoord),
    /// A commit would leave a stamped room with no route to the exit.
    ///
    /// Distinct from `MissingObjectiveRoute` because it fires for rooms that
    /// carry no objective yet: a Decision or Recovery room cut off by a pocket
    /// is still a room the match promised and can no longer deliver, and it
    /// would otherwise be found only when a player walked to it.
    StrandedRoom(observed_core::RoomId),
    /// A production relayout would destroy the guaranteed open/decision cadence.
    OpenVolumeContract,
    NoMutationRegion,
    /// An authored pin can never be satisfied on this lattice.
    ///
    /// Raised before the first attempt, so it names the mistake instead of
    /// surfacing as [`Self::RetryBudgetExhausted`] once the budget runs out.
    PinContradiction {
        coord: HexCoord,
        reason: pins::PinFailure,
    },
}

/// Stable room identity projected from a blueprint's generation key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexRoomInstance {
    pub id: RoomId,
    pub generation_key: u64,
    pub anchor: HexCoord,
}

/// Stable corridor identity projected from its exact connected cell set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HexCorridorInstance {
    pub id: CorridorId,
    pub generation_key: u64,
    pub cells: std::collections::BTreeSet<HexCoord>,
}

/// A stable named blueprint port re-derived against the current corridor map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HexThresholdAttachment {
    pub room: RoomId,
    pub port_name: &'static str,
    pub room_cell: HexCoord,
    pub face: HexFace,
    pub corridor: CorridorId,
}

/// Facility-owned semantic geometry selection identity. Presentation may map
/// this to an authored prefab, but must not add relayout generation to the key:
/// a pinned cell's exact hull selection is part of its frozen geometry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexGeometryIdentity {
    pub placement: HexPlacement,
    pub architecture: ArchitectureRegister,
    pub variation_key: u64,
    pub initial_module_variant: Option<u16>,
}

/// A solved hex facility.
#[derive(Clone, Debug, PartialEq)]
pub struct HexWfcWorld {
    pub seed: u64,
    pub generation: u32,
    pub config: HexWfcConfig,
    pub placements: BTreeMap<HexCoord, HexPlacement>,
    /// The room blueprints stamped into this solve, in stamp order.
    pub blueprints: Vec<StampedBlueprint>,
    /// Presentation-independent architectural treatment. The fallback relayout
    /// changes this while preserving the cell's exact traversal ports.
    pub architecture: BTreeMap<HexCoord, ArchitectureRegister>,
    /// Per-cell topology/presentation revision. A local relayout increments
    /// only cells whose placement or architectural treatment changed.
    pub cell_revisions: BTreeMap<HexCoord, u32>,
    /// Authored module variants selected for initial, mutable hall compositions.
    /// Effective only at revision zero. These never protect cells from rewrites.
    pub initial_modules: BTreeMap<HexCoord, u16>,
    /// Attempts consumed by the accepted solve (1-based).
    pub last_attempts: u32,
    /// Cells an author pinned in the profile this world was solved under.
    ///
    /// Carried on the world because relayout has to know: it rewires cells at
    /// runtime, and without this it would happily reroll a cell somebody
    /// deliberately placed, silently erasing authored intent between one tick
    /// and the next.
    pub authored_pins: BTreeSet<HexCoord>,
    /// The space mix this world was solved under.
    ///
    /// Kept for the same reason as `authored_pins`: a mid-match relayout
    /// re-collapses a pocket and has no profile to hand, so without this it
    /// would refill the hole at the alphabet's own hall-heavy ratio and undo,
    /// a pocket at a time, whatever emptiness the facility was authored with.
    pub space_mix: super::hex_wfc::profile::SpaceMix,
    /// Whether this world's corridors were routed rather than weighted.
    ///
    /// Carried for the same reason as `space_mix`, and against the same
    /// failure: a relayout re-collapses a pocket with no profile to hand, and
    /// one that did not know the corridors were routed would refill them from
    /// the lottery and widen them back out, undoing the routing a pocket at a
    /// time. The skeleton itself is not stored - it is a function of the config
    /// and the stamped blueprints, and both are pinned across a relayout, so it
    /// is cheaper to recompute than to keep in sync.
    pub route_corridors: bool,
    /// Whether this world's unrouted cells were carved to `Void`.
    ///
    /// Carried for the third time and for the third instance of the same
    /// failure. A pocket that did not know the facility was carved would refill
    /// its hole with hall, and the carve would erode exactly the way the routing
    /// and the space mix would have - quietly, a pocket at a time, with nothing
    /// erroring anywhere.
    pub carve_unrouted: bool,
    /// Whether this world classifies its unbuilt cells into air and rock.
    ///
    /// Carried a fourth time, against a failure of the same family with a new shape.
    /// A relayout re-collapses a pocket from the lottery, and the lottery never draws
    /// air, so every air cell it touches comes back as rock; and a pocket that closes
    /// can entomb air elsewhere that no longer has any path to the sky. Set by
    /// [`HexWfcWorld::mark_open_air`], and re-derived after every committed or
    /// reverted relayout while it is set.
    pub open_air: bool,
    /// A world with no outside at all, like a prison maze: no wall of it opens onto the
    /// cells around it and no railing stands on its edge. Every facility is unsealed.
    pub sealed: bool,
}

impl HexWfcWorld {
    /// Solve a fresh world. Deterministic in `(seed, generation)`.
    ///
    /// Uses [`HexCompositionProfile::baseline`]; see
    /// [`Self::generate_with_profile`] for the authored-composition entry point.
    pub fn generate(seed: u64, config: HexWfcConfig) -> Result<HexWfcWorld, HexWfcError> {
        Self::generate_inner(seed, config, None, &HexCompositionProfile::baseline(), None)
            .map(|(world, _)| world)
    }

    /// Solve a production facility with an explicit repeated-role room quota
    /// and the open-volume/cadence gate enabled.
    pub fn generate_with_room_quotas(
        seed: u64,
        config: HexWfcConfig,
        quotas: HexRoomQuotas,
    ) -> Result<HexWfcWorld, HexWfcError> {
        Self::generate_inner(
            seed,
            config,
            Some(quotas),
            &HexCompositionProfile::baseline(),
            None,
        )
        .map(|(world, _)| world)
    }

    /// Solve under an authored composition profile.
    ///
    /// Deterministic in `(seed, generation, profile)`. The profile bends the
    /// weighted lottery only — it can neither zero a legal variant nor change
    /// how many random draws the collapse makes — so a baseline profile is
    /// byte-identical to [`Self::generate`].
    pub fn generate_with_profile(
        seed: u64,
        config: HexWfcConfig,
        quotas: Option<HexRoomQuotas>,
        profile: &HexCompositionProfile,
    ) -> Result<HexWfcWorld, HexWfcError> {
        Self::generate_searched_with_profile(seed, config, quotas, profile).map(|(world, _)| world)
    }

    /// Solve `profile.search.candidates` layouts and keep the highest-scoring
    /// one, returning the whole ladder so an authoring tool can show the losers
    /// as well as the winner.
    ///
    /// **Candidate 0 is `seed` itself**, and the rest are derived. That makes
    /// raising `candidates` strictly additive: the layout you already had stays
    /// in the running, and the seed only maps to a different facility when a
    /// candidate genuinely scored higher. Deriving candidate 0 too - which is
    /// what this function replaced - meant that merely turning the search on
    /// discarded the facility you had been tuning, with no way to say "keep it
    /// unless something beats it".
    ///
    /// Ties keep the lower index: candidates are scanned in ascending order and
    /// the incumbent is only replaced on a **strictly** higher total, so the
    /// result is stable across repeated calls and a tie prefers `seed` itself.
    ///
    /// Candidates that fail to solve are recorded and skipped. Only if every
    /// candidate fails is the last error returned.
    ///
    /// Scoring uses the profile's own [`ScoreWeights`], so what the search
    /// optimises for is authored content, not a compile-time constant.
    pub fn generate_searched_with_profile(
        seed: u64,
        config: HexWfcConfig,
        quotas: Option<HexRoomQuotas>,
        profile: &HexCompositionProfile,
    ) -> Result<(HexWfcWorld, Vec<CandidateOutcome>), HexWfcError> {
        let candidates = profile.search.candidates.max(1);
        let mut outcomes: Vec<CandidateOutcome> = Vec::with_capacity(candidates as usize);
        let mut best: Option<(HexWfcWorld, f64, usize)> = None;
        let mut last_err: Option<HexWfcError> = None;

        for index in 0..candidates {
            let candidate_seed = if index == 0 {
                seed
            } else {
                score::candidate_seed(seed, index)
            };
            match Self::generate_inner(candidate_seed, config, quotas, profile, None) {
                Ok((world, _)) => {
                    let score = score::score_layout_with(&world, profile.score);
                    let total = score.total;
                    outcomes.push(CandidateOutcome {
                        index,
                        seed: candidate_seed,
                        score: Some(score),
                        winner: false,
                    });
                    let better = match &best {
                        Some((_, best_total, _)) => total > *best_total,
                        None => true,
                    };
                    if better {
                        best = Some((world, total, outcomes.len() - 1));
                    }
                }
                Err(err) => {
                    outcomes.push(CandidateOutcome {
                        index,
                        seed: candidate_seed,
                        score: None,
                        winner: false,
                    });
                    last_err = Some(err);
                }
            }
        }

        match best {
            Some((world, _, at)) => {
                outcomes[at].winner = true;
                Ok((world, outcomes))
            }
            None => Err(last_err.unwrap_or(HexWfcError::InvalidConfig)),
        }
    }

    /// Solve while recording every step for the lab's animated replay.
    pub fn generate_traced(
        seed: u64,
        config: HexWfcConfig,
    ) -> Result<(HexWfcWorld, Vec<SolveStep>), HexWfcError> {
        Self::generate_traced_with_profile(seed, config, &HexCompositionProfile::baseline())
    }

    /// [`Self::generate_traced`] under an authored composition profile.
    ///
    /// The step log is what pins the "same RNG draw sequence" invariant: a
    /// baseline profile must produce an identical `Vec<SolveStep>`.
    pub fn generate_traced_with_profile(
        seed: u64,
        config: HexWfcConfig,
        profile: &HexCompositionProfile,
    ) -> Result<(HexWfcWorld, Vec<SolveStep>), HexWfcError> {
        let mut steps = Vec::new();
        Self::generate_inner(seed, config, None, profile, Some(&mut steps))
            .map(|(world, _)| world)
            .map(|world| (world, steps))
    }

    /// Solve `candidates` layouts from `seed` at the **baseline** profile and
    /// keep the highest-scoring one.
    ///
    /// A thin wrapper over [`Self::generate_searched_with_profile`], which is
    /// where the selection rule and its guarantees are documented. Prefer that
    /// function when a profile is in hand: this one scores with baseline
    /// weights, so it optimises for something the author may not have asked
    /// for.
    pub fn generate_best(
        seed: u64,
        config: HexWfcConfig,
        candidates: u32,
    ) -> Result<HexWfcWorld, HexWfcError> {
        let mut profile = HexCompositionProfile::baseline();
        profile.search.candidates = candidates.max(1);
        Self::generate_searched_with_profile(seed, config, None, &profile).map(|(world, _)| world)
    }

    fn generate_inner(
        seed: u64,
        config: HexWfcConfig,
        room_quotas: Option<HexRoomQuotas>,
        profile: &HexCompositionProfile,
        trace: Option<&mut Vec<SolveStep>>,
    ) -> Result<(HexWfcWorld, u32), HexWfcError> {
        if config.cols < 3 || config.rows < 3 || config.min_rooms < 2 {
            return Err(HexWfcError::InvalidConfig);
        }
        let generation = 0;
        let (placements, blueprints, attempts) =
            collapse::collapse(seed, generation, config, room_quotas, profile, trace)?;
        let architecture = relayout::initial_architecture(seed, config, &placements, &blueprints);
        let cell_revisions = placements.keys().copied().map(|coord| (coord, 0)).collect();
        Ok((
            HexWfcWorld {
                seed,
                generation,
                config,
                placements,
                blueprints,
                architecture,
                cell_revisions,
                initial_modules: BTreeMap::new(),
                last_attempts: attempts,
                authored_pins: pins::resolved_pins(config, profile).0.into_keys().collect(),
                space_mix: profile.space_mix,
                route_corridors: profile.route_corridors,
                carve_unrouted: profile.carve_unrouted,
                open_air: false,
                sealed: false,
            },
            attempts,
        ))
    }

    /// Breadth-first route between two cells over open doors.
    #[must_use]
    /// Re-read the facility's unbuilt cells, and call the ones open to the outside `Air`.
    ///
    /// The collapse never places [`HexSpace::Air`]; it is a property of a solved shape
    /// rather than a thing the lottery can draw. A `Void` cell becomes `Air` when a path
    /// of unbuilt cells connects it to the edge of the lattice — so the sky around the
    /// building, and any atrium or shaft open to it, is air, while a sealed pocket
    /// entombed in unbuilt mass stays rock.
    ///
    /// That distinction earns its place because **sight passes through air and not through
    /// rock**. Measured across the four scenario shapes and eight seeds each, it
    /// multiplies what a watcher covers by 2.6x to 3.2x and saturates by a range of four
    /// cells — see `labs/suspension_lab`.
    ///
    /// It is a derivation, not an accumulation: air that has lost its path to the edge —
    /// because a relayout built across the mouth of an atrium — goes back to rock. The
    /// first call also marks the world as one that [classifies air](Self::open_air),
    /// which is what keeps the classification true across relayouts.
    ///
    /// Deterministic, and idempotent: running it twice changes nothing the second time.
    /// Returns how many cells were reclassified, in either direction.
    pub fn mark_open_air(&mut self) -> usize {
        let grid = self.config.grid();
        let unbuilt = |placements: &BTreeMap<HexCoord, HexPlacement>, at: HexCoord| {
            placements
                .get(&at)
                .is_none_or(|placement| matches!(placement.space, HexSpace::Void | HexSpace::Air))
        };

        // Seed from every unbuilt cell on the lattice boundary: that is what "outside"
        // means when the world is a box.
        let mut open: BTreeSet<HexCoord> = BTreeSet::new();
        let mut queue: VecDeque<HexCoord> = VecDeque::new();
        for &at in self.placements.keys() {
            // Whatever the floors' outline: a cell missing a neighbour is on the edge.
            let on_the_edge = HexFace::ALL
                .into_iter()
                .any(|face| grid.neighbor(at, face).is_none());
            if on_the_edge && unbuilt(&self.placements, at) && open.insert(at) {
                queue.push_back(at);
            }
        }
        while let Some(at) = queue.pop_front() {
            for face in HexFace::ALL {
                let Some(next) = grid.neighbor(at, face) else {
                    continue;
                };
                if unbuilt(&self.placements, next) && open.insert(next) {
                    queue.push_back(next);
                }
            }
        }

        self.open_air = true;
        let mut changed = 0;
        for (at, placement) in &mut self.placements {
            // Only a flip counts: a cell already in the right class must not, or the pass
            // stops being idempotent and reports its own previous work every time it runs.
            let classified = match placement.space {
                HexSpace::Void if open.contains(at) => HexSpace::Air,
                HexSpace::Air if !open.contains(at) => HexSpace::Void,
                _ => continue,
            };
            placement.space = classified;
            changed += 1;
        }
        changed
    }

    pub fn route_between(&self, from: HexCoord, to: HexCoord) -> Option<Vec<HexCoord>> {
        topology::route_between(self.config, &self.placements, from, to)
    }

    /// Weighted route between two live cells with per-port-class costs
    /// (`Door` lateral = hall tier, `RampOpen` = climb tier, `ShaftOpen` =
    /// shaft tier). The shared traversal oracle for match systems such as
    /// bots; callers must not cache it across a relayout generation.
    #[must_use]
    pub fn route_between_cells(&self, from: HexCoord, to: HexCoord) -> Option<HexRoute> {
        topology::costed_route_between(self.config, &self.placements, from, to)
    }

    /// [`Self::route_between_cells`], abandoned once no route within `max_cost` remains.
    ///
    /// For callers whose answer saturates past a known cost, an unbounded search is pure
    /// waste: it expands the entire reachable component just to report `None` for a pair
    /// that is far apart or disconnected. Inside the bound this returns exactly what the
    /// unbounded search returns.
    #[must_use]
    pub fn route_within_cost(
        &self,
        from: HexCoord,
        to: HexCoord,
        max_cost: u32,
    ) -> Option<HexRoute> {
        topology::costed_route_within(self.config, &self.placements, from, to, max_cost)
    }

    #[must_use]
    pub fn room_count(&self) -> usize {
        self.placements
            .values()
            .filter(|placement| placement.space == HexSpace::Room)
            .count()
    }

    /// Logical rooms with IDs derived from blueprint generation keys. A room
    /// therefore retains its ID whenever role and anchor survive a relayout.
    #[must_use]
    pub fn rooms(&self) -> Vec<HexRoomInstance> {
        self.blueprints
            .iter()
            .map(|blueprint| {
                let generation_key = blueprint.generation_key();
                HexRoomInstance {
                    id: RoomId(relayout::fold_generation_key(generation_key)),
                    generation_key,
                    anchor: blueprint.anchor,
                }
            })
            .collect()
    }

    #[must_use]
    pub fn room_id_at(&self, coord: HexCoord) -> Option<RoomId> {
        self.blueprints.iter().find_map(|blueprint| {
            blueprint
                .cells
                .contains(&coord)
                .then(|| RoomId(relayout::fold_generation_key(blueprint.generation_key())))
        })
    }

    /// Logical corridors: connected hall components, identified by the named
    /// room thresholds they join rather than by the cells they occupy.
    #[must_use]
    pub fn corridors(&self) -> Vec<HexCorridorInstance> {
        topology::corridor_instances(self.config, &self.placements, &self.blueprints)
    }

    #[must_use]
    pub fn corridor_id_at(&self, coord: HexCoord) -> Option<CorridorId> {
        self.corridors()
            .into_iter()
            .find_map(|corridor| corridor.cells.contains(&coord).then_some(corridor.id))
    }

    /// Rebuild stable named room-to-corridor attachments from current geometry.
    #[must_use]
    pub fn threshold_attachments(&self) -> Vec<HexThresholdAttachment> {
        topology::threshold_attachments(self)
    }

    /// Stable projector key for selecting among authored variations at a cell.
    /// It is intentionally independent of relayout generation.
    #[must_use]
    pub fn tile_variation_key(&self, coord: HexCoord) -> u64 {
        let coord_key =
            u64::from(coord.q) | (u64::from(coord.r) << 16) | (u64::from(coord.level) << 32);
        let mut rng =
            observed_core::SplitMix::new(self.seed ^ coord_key.wrapping_mul(0xD6E8_FEB8_6659_FD93));
        rng.next_u64()
    }

    #[must_use]
    pub fn geometry_identity(&self, coord: HexCoord) -> Option<HexGeometryIdentity> {
        Some(HexGeometryIdentity {
            placement: *self.placements.get(&coord)?,
            architecture: *self.architecture.get(&coord)?,
            variation_key: self.tile_variation_key(coord),
            initial_module_variant: self.initial_module_variant(coord),
        })
    }

    /// Initial physical module choice, relinquished when this cell is rewritten.
    #[must_use]
    pub fn initial_module_variant(&self, coord: HexCoord) -> Option<u16> {
        (self.cell_revision(coord) == Some(0))
            .then(|| self.initial_modules.get(&coord).copied())
            .flatten()
    }

    #[must_use]
    pub fn cell_revision(&self, coord: HexCoord) -> Option<u32> {
        self.cell_revisions.get(&coord).copied()
    }
}

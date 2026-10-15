//! The lab's floor one (`tools/opening_lab`): a hexagon whose corners are all alike.
//!
//! A ring road runs round its edge, built from the start, and two teams start on it in
//! opposite corners, east and west: their Observers run the ring while their Architects
//! build inward from it. The centre is the hub hall the solve was pinned to, a doorway
//! toward each team and the stair's foot behind it. Each team's half holds a wonder of each kind
//! (a three-sector Cistern, a doorway out of each sector) and a lair, and every room in one
//! half is the other's turned about the hub, so both teams face the same floor. Everything
//! else on floor one, the cells outside the hexagon among it, is cleared to open ground.

use std::collections::{BTreeMap, BTreeSet};

use observed_core::TeamId;
use observed_facility::hex_wfc::{
    ClimbPart, HexArchetype, HexPlacement, authored_cistern_room, authored_hall, lateral_bit,
};
use observed_hex::{HexCoord, HexFace, HexGridSize, lateral_distance};

use super::{
    OpeningError, OpeningFloor, OpeningRoom, WonderKind, centre_stair, hub_doors, opening_hexagon,
    unbuilt,
};
use crate::hex_wfc::HexWfcMatch;

/// How many tries a room gets to find a place that fits, mirror and all.
const TRIES: usize = 400;
/// How far rooms keep from each team's corner and from the hub, in cells: a room beside
/// a corner boxes its team in against the hexagon's edge before it has laid a tile.
const CLEAR_OF_CORNERS: u32 = 4;
const CLEAR_OF_HUB: u32 = 3;
/// How much longer than the straight line a team's way to the hub across open ground may
/// be, once the rooms are placed.
const DETOUR: u32 = 3;

/// Whether the solve honoured the opening's pins: the hub and the stair stand at the
/// centre of the hexagon, and two teams play.
pub(super) fn honoured(physical: &HexWfcMatch) -> bool {
    let config = physical.facility.config;
    let Some((hub, _)) = opening_hexagon(config) else {
        return false;
    };
    let Some(stair) = centre_stair(config, hub) else {
        return false;
    };
    let placements = &physical.facility.placements;
    (1..=2).contains(&physical.teams.len())
        && placements
            .get(&hub)
            .is_some_and(|placement| placement.doors == hub_doors())
        && stair.iter().all(|pinned| {
            placements
                .get(&pinned.coord)
                .is_some_and(|placement| placement.archetype == pinned.archetype)
        })
}

/// A deterministic stream from the match's seed, for where the rooms go.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n.max(1) as u64)).unwrap_or(0)
    }
}

/// What builds a room's cells at an anchor and a rotation: a wonder's, or a lair's.
type Make<'a> = &'a dyn Fn(HexCoord, u8) -> Option<Vec<HexPlacement>>;

/// A lateral door mask turned half round: each doorway to the opposite face.
const fn half_turned(doors: u8) -> u8 {
    ((doors << 3) | (doors >> 3)) & 0b11_1111
}

/// Lay floor one out as the lab's hexagon. The solve honoured its pins (`honoured`).
pub(super) fn prepare(physical: &mut HexWfcMatch) -> Result<OpeningFloor, OpeningError> {
    let config = physical.facility.config;
    let (centre, radius) = opening_hexagon(config).ok_or(OpeningError::NoStair)?;
    let stair = centre_stair(config, centre).ok_or(OpeningError::NoStair)?;
    let foot = stair[0].coord;
    let grid = config.grid();
    let from_centre = |cell: HexCoord| lateral_distance(cell, centre);
    // The half turn about the hub: every room in one team's half is the other's, turned.
    let mirror = |cell: HexCoord| -> Option<HexCoord> {
        let q = 2 * i32::from(centre.q) - i32::from(cell.q);
        let r = 2 * i32::from(centre.r) - i32::from(cell.r);
        let mirrored = HexCoord {
            q: u16::try_from(q).ok()?,
            r: u16::try_from(r).ok()?,
            level: cell.level,
        };
        grid.contains(mirrored).then_some(mirrored)
    };

    // What stays: the hub, the stair's cells on floor one, and any room that reaches up
    // through floor one into another.
    let mut taken: BTreeSet<HexCoord> = std::iter::once(centre)
        .chain(stair.iter().map(|placement| placement.coord))
        .filter(|cell| cell.level == 0)
        .collect();
    let spanning: Vec<HexCoord> = physical
        .facility
        .blueprints
        .iter()
        .filter(|room| {
            room.cells.iter().any(|c| c.level == 0) && room.cells.iter().any(|c| c.level != 0)
        })
        .flat_map(|room| room.cells.iter().copied().filter(|c| c.level == 0))
        .collect();
    taken.extend(spanning);

    let mut builds: BTreeMap<HexCoord, HexPlacement> = BTreeMap::new();
    // The ring road, and each team's corner on it.
    let ring = ring_road(grid, &physical.facility.placements, centre, radius, &taken)
        .ok_or(OpeningError::NoStart(TeamId(0)))?;
    for placement in &ring {
        builds.insert(placement.coord, *placement);
        taken.insert(placement.coord);
    }
    let teams: Vec<TeamId> = physical.teams.keys().copied().collect();
    let east = HexCoord {
        q: centre.q + radius,
        r: centre.r,
        level: 0,
    };
    // A match of one team plays the east half, and the west stays the same floor turned,
    // its rooms the one team's too.
    let (first, second) = (teams[0], teams.get(1).copied());
    let west_team = second.unwrap_or(first);
    let west = mirror(east).ok_or(OpeningError::NoStart(west_team))?;
    let mut starts = BTreeMap::from([(first, east)]);
    if let Some(second) = second {
        starts.insert(second, west);
    }

    // Rooms, each placed once and turned into the other half: wonders, then lairs.
    let mut draw = Draw(physical.seed ^ 0x6f70_656e_696e_6721);
    let inner: Vec<HexCoord> = physical
        .facility
        .placements
        .keys()
        .copied()
        .filter(|&cell| cell.level == 0 && from_centre(cell) + 2 <= u32::from(radius))
        .collect();
    // Clear of everything placed, a cell apart, with every doorway onto open floor inside
    // the hexagon.
    let fits = |cells: &[HexPlacement], taken: &BTreeSet<HexCoord>| {
        cells.iter().all(|placement| {
            let cell = placement.coord;
            from_centre(cell) < u32::from(radius)
                && taken
                    .iter()
                    .all(|&other| lateral_distance(cell, other) >= 2)
                && HexFace::LATERAL.into_iter().all(|face| {
                    placement.doors & lateral_bit(face) == 0
                        || grid.neighbor(cell, face).is_some_and(|next| {
                            cells.iter().any(|p| p.coord == next)
                                || (from_centre(next) <= u32::from(radius)
                                    && !taken.contains(&next))
                        })
                })
        })
    };
    let mirrored = |cells: &[HexPlacement], made: Make<'_>| {
        let anchor = mirror(cells[0].coord)?;
        (0..6).find_map(|rotation| {
            let turned = made(anchor, rotation)?;
            let matches = cells.iter().all(|placement| {
                mirror(placement.coord).is_some_and(|at| {
                    turned
                        .iter()
                        .any(|t| t.coord == at && t.doors == half_turned(placement.doors))
                })
            });
            matches.then_some(turned)
        })
    };
    // Whether a corner still has a way to the hub across open ground no more than
    // `DETOUR` cells longer than the straight line, with `blocked` built.
    let open_way = |corner: HexCoord, blocked: &BTreeSet<HexCoord>| {
        let straight = lateral_distance(corner, centre);
        let mut seen = BTreeMap::from([(corner, 0u32)]);
        let mut queue = std::collections::VecDeque::from([corner]);
        while let Some(cell) = queue.pop_front() {
            let steps = seen[&cell];
            if lateral_distance(cell, centre) == 1 {
                return steps < straight + DETOUR;
            }
            for face in HexFace::LATERAL {
                if let Some(next) = grid.neighbor(cell, face)
                    && next != centre
                    && from_centre(next) <= u32::from(radius)
                    && (!blocked.contains(&next) || next == corner)
                    && !seen.contains_key(&next)
                {
                    seen.insert(next, steps + 1);
                    queue.push_back(next);
                }
            }
        }
        false
    };
    let wonder = |anchor: HexCoord, rotation: u8| {
        authored_cistern_room(config, anchor, rotation).map(|cells| cells.to_vec())
    };
    let lair = |cell: HexCoord, rotation: u8| {
        let face = HexFace::LATERAL[usize::from(rotation % 3)];
        authored_hall(cell, lateral_bit(face) | lateral_bit(face.opposite())).map(|p| vec![p])
    };
    let mut wonders = Vec::new();
    let mut lairs = Vec::new();
    let rooms: Vec<(Option<WonderKind>, Make<'_>)> = WonderKind::ALL
        .into_iter()
        .map(|kind| (Some(kind), &wonder as Make<'_>))
        .chain(std::iter::once((None, &lair as Make<'_>)))
        .collect();
    for (kind, made) in rooms {
        for _ in 0..TRIES {
            let anchor = inner[draw.below(inner.len())];
            let rotation = u8::try_from(draw.below(6)).unwrap_or(0);
            let Some(one) = made(anchor, rotation) else {
                continue;
            };
            if !fits(&one, &taken) {
                continue;
            }
            let Some(other) = mirrored(&one, made) else {
                continue;
            };
            let mut with_one = taken.clone();
            with_one.extend(one.iter().map(|p| p.coord));
            if !fits(&other, &with_one) {
                continue;
            }
            let clear = one.iter().chain(other.iter()).all(|p| {
                lateral_distance(p.coord, east).min(lateral_distance(p.coord, west))
                    >= CLEAR_OF_CORNERS
                    && lateral_distance(p.coord, centre) >= CLEAR_OF_HUB
            });
            let mut with_both = with_one.clone();
            with_both.extend(other.iter().map(|p| p.coord));
            if !clear || !open_way(east, &with_both) || !open_way(west, &with_both) {
                continue;
            }
            // The copy nearer a team's corner is that team's.
            let nearer_east = |cells: &[HexPlacement]| {
                cells
                    .iter()
                    .map(|p| lateral_distance(p.coord, east))
                    .sum::<u32>()
                    <= cells
                        .iter()
                        .map(|p| lateral_distance(p.coord, west))
                        .sum::<u32>()
            };
            for (cells, team) in [
                (&one, if nearer_east(&one) { first } else { west_team }),
                (&other, if nearer_east(&one) { west_team } else { first }),
            ] {
                for placement in cells.iter() {
                    builds.insert(placement.coord, *placement);
                    taken.insert(placement.coord);
                }
                let room = OpeningRoom {
                    team,
                    kind,
                    cells: cells.iter().map(|p| p.coord).collect(),
                };
                if kind.is_some() {
                    wonders.push(room);
                } else {
                    lairs.push(room);
                }
            }
            break;
        }
    }

    // Clear the rest of floor one, and the landings of the stairs that go with it: a climb
    // cleared, or built over by a room or a corner, leaves a landing on floor two whose
    // ramp opens down onto a sealed ceiling, a contradiction from the first tick (seed 1
    // stamped an archive under one). Floor one's rooms go from the facility's list with
    // their cells, so nothing keeps a room (the prison's lobby among them) in open ground.
    let world = &physical.facility;
    let mut changes: BTreeMap<HexCoord, HexPlacement> = world
        .placements
        .iter()
        .filter(|(cell, placement)| {
            cell.level == 0 && placement.space.built() && !taken.contains(cell)
        })
        .map(|(&cell, _)| (cell, unbuilt(cell)))
        .collect();
    for (&cell, placement) in &world.placements {
        if cell.level == 0
            && (!taken.contains(&cell) || builds.contains_key(&cell))
            && matches!(placement.archetype, HexArchetype::Climb { .. })
        {
            let above = HexCoord { level: 1, ..cell };
            if world.placements.get(&above).is_some_and(|p| {
                matches!(
                    p.archetype,
                    HexArchetype::Climb {
                        part: ClimbPart::Landing { .. },
                        ..
                    }
                )
            }) && !stair.iter().any(|s| s.coord == above)
            {
                changes.insert(above, unbuilt(above));
            }
        }
    }
    changes.extend(builds);
    physical
        .facility
        .blueprints
        .retain(|room| room.cells.iter().any(|c| c.level != 0));
    physical
        .apply_directed_change(changes)
        .map_err(|_| OpeningError::Clearing)?;
    for (&team, &start) in &starts {
        physical
            .place_team(team, start, centre)
            .map_err(|_| OpeningError::Blocked(team))?;
    }
    Ok(OpeningFloor {
        stair: foot,
        starts,
        hexagon: Some((centre, radius)),
        wonders,
        lairs,
        ring: ring.iter().map(|placement| placement.coord).collect(),
        planning: 0,
    })
}

/// The ring road round the hexagon of `radius` about `centre` (the lab's): every cell of
/// its edge, open to the two beside it on the edge and by one doorway inward. A side cell
/// is a T, open inward by the face beside the one it leads on by, going round one way, the
/// same on every side, so the half turn that makes the floor fair keeps it; a corner is
/// open both ways round and straight in. `None` where the edge leaves the lattice.
///
/// It goes round what the opening `kept`: a room reaching up from floor one into the
/// next is built whole, and none of its cells may be rewritten (on a small lattice one
/// stood on the ring, and the facility refused the whole opening). A ring cell beside one
/// opens onto it only where the room opens onto the ring, so nothing mismatches; a ring
/// cell left fewer than two doorways is left open ground.
fn ring_road(
    grid: HexGridSize,
    placements: &BTreeMap<HexCoord, HexPlacement>,
    centre: HexCoord,
    radius: u16,
    kept: &BTreeSet<HexCoord>,
) -> Option<Vec<HexPlacement>> {
    let on_ring = |cell: &HexCoord| {
        cell.level == centre.level && lateral_distance(*cell, centre) == u32::from(radius)
    };
    let cells: Vec<HexCoord> = placements.keys().copied().filter(on_ring).collect();
    if cells.len() != 6 * usize::from(radius) {
        return None;
    }
    let offset = |from: HexCoord, to: HexCoord| {
        (
            i32::from(to.q) - i32::from(from.q),
            i32::from(to.r) - i32::from(from.r),
        )
    };
    let mut ring = Vec::new();
    for &cell in cells.iter().filter(|cell| !kept.contains(cell)) {
        let built = {
            let beside = |face: HexFace| grid.neighbor(cell, face);
            let along: Vec<HexFace> = HexFace::LATERAL
                .into_iter()
                .filter(|&face| beside(face).is_some_and(|next| on_ring(&next)))
                .collect();
            let inward: Vec<HexFace> = HexFace::LATERAL
                .into_iter()
                .filter(|&face| {
                    beside(face)
                        .is_some_and(|next| lateral_distance(next, centre) + 1 == u32::from(radius))
                })
                .collect();
            // The way round: the neighbour on the edge that turns about the centre one
            // way, by the sign of the turn from the centre to here to there.
            let (out_q, out_r) = offset(centre, cell);
            let ahead = *along.iter().find(|&&face| {
                beside(face).is_some_and(|next| {
                    let (step_q, step_r) = offset(cell, next);
                    out_q * step_r - out_r * step_q > 0
                })
            })?;
            let adjacent = |a: HexFace, b: HexFace| {
                (a.index() + 1) % 6 == b.index() || (b.index() + 1) % 6 == a.index()
            };
            let door = match inward.as_slice() {
                [only] => *only,
                _ => *inward.iter().find(|&&face| adjacent(face, ahead))?,
            };
            // Onto what the opening kept, only where it opens back.
            let open_toward = |face: HexFace| {
                beside(face).is_none_or(|next| {
                    !kept.contains(&next)
                        || placements
                            .get(&next)
                            .is_some_and(|there| there.is_open(face.opposite()))
                })
            };
            let kept_doors = HexFace::LATERAL.into_iter().filter(|&face| {
                beside(face).is_some_and(|next| {
                    kept.contains(&next)
                        && placements
                            .get(&next)
                            .is_some_and(|there| there.is_open(face.opposite()))
                })
            });
            let doors = along
                .iter()
                .copied()
                .chain(std::iter::once(door))
                .filter(|&face| open_toward(face))
                .chain(kept_doors)
                .fold(0u8, |doors, face| doors | lateral_bit(face));
            authored_hall(cell, doors)
        };
        ring.extend(built);
    }
    Some(ring)
}

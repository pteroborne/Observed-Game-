//! Axial hex coordinates on a rhombic-bounded, level-stacked lattice.

use crate::faces::HexFace;

/// One cell of the hex-prism lattice: axial `(q, r)` in plan view plus a
/// vertical `level`. Bounds are rhombic — every `(q, r)` in
/// `0..cols x 0..rows` is a cell — so indexing needs no offset-parity
/// branches and the world footprint is a parallelogram.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HexCoord {
    pub q: u16,
    pub r: u16,
    pub level: u8,
}

/// The plan-view outline of a lattice's floors.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum LatticeShape {
    /// Every `(q, r)` in `0..cols x 0..rows`: a parallelogram in the world.
    #[default]
    Parallelogram,
    /// The cells within `(cols.min(rows) - 1) / 2` steps of the middle cell: a
    /// hexagon whose six corners are alike. Indexing stays the bounding
    /// parallelogram's, so a cell's index never moves; the corners outside the
    /// hexagon are simply not cells, and every neighbour lookup passes through
    /// [`HexGridSize::contains`].
    Hexagon,
}

/// Lattice dimensions plus the coordinate/index bookkeeping shared by every
/// consumer (mirrors the `full_wfc` config API shape).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HexGridSize {
    pub cols: u16,
    pub rows: u16,
    pub levels: u8,
    pub shape: LatticeShape,
}

impl HexGridSize {
    /// A parallelogram lattice.
    #[must_use]
    pub const fn new(cols: u16, rows: u16, levels: u8) -> Self {
        Self {
            cols,
            rows,
            levels,
            shape: LatticeShape::Parallelogram,
        }
    }

    /// A hexagonal lattice of `radius` steps from its middle cell to each corner.
    #[must_use]
    pub const fn hexagon(radius: u16, levels: u8) -> Self {
        Self {
            cols: 2 * radius + 1,
            rows: 2 * radius + 1,
            levels,
            shape: LatticeShape::Hexagon,
        }
    }

    /// A hexagon's middle cell on `level` and its radius; `None` for a parallelogram.
    #[must_use]
    pub const fn hexagon_centre(self, level: u8) -> Option<(HexCoord, u16)> {
        match self.shape {
            LatticeShape::Parallelogram => None,
            LatticeShape::Hexagon => {
                let radius = (if self.cols < self.rows {
                    self.cols
                } else {
                    self.rows
                })
                .saturating_sub(1)
                    / 2;
                Some((
                    HexCoord {
                        q: radius,
                        r: radius,
                        level,
                    },
                    radius,
                ))
            }
        }
    }

    /// Every cell of the lattice, in index order.
    pub fn cells(self) -> impl Iterator<Item = HexCoord> {
        (0..self.cell_count())
            .map(move |index| self.coord(index))
            .filter(move |&coord| self.contains(coord))
    }

    /// How many cells one floor holds.
    #[must_use]
    pub fn floor_cells(self) -> usize {
        self.cells().filter(|coord| coord.level == 0).count()
    }
    /// The bounding parallelogram's cell count: the length of an array indexed by
    /// [`HexGridSize::index`]. On a hexagon, its corners are not cells
    /// ([`HexGridSize::cells`]).
    #[must_use]
    pub const fn cell_count(self) -> usize {
        self.cols as usize * self.rows as usize * self.levels as usize
    }

    #[must_use]
    pub const fn contains(self, coord: HexCoord) -> bool {
        if coord.q >= self.cols || coord.r >= self.rows || coord.level >= self.levels {
            return false;
        }
        match self.hexagon_centre(coord.level) {
            None => true,
            Some((centre, radius)) => {
                let dq = coord.q as i32 - centre.q as i32;
                let dr = coord.r as i32 - centre.r as i32;
                (dq.abs() + dr.abs() + (dq + dr).abs()) / 2 <= radius as i32
            }
        }
    }

    /// Row-major flatten: `level * cols * rows + r * cols + q`.
    #[must_use]
    pub const fn index(self, coord: HexCoord) -> usize {
        debug_assert!(self.contains(coord));
        coord.level as usize * self.cols as usize * self.rows as usize
            + coord.r as usize * self.cols as usize
            + coord.q as usize
    }

    /// Inverse of [`HexGridSize::index`].
    #[must_use]
    pub const fn coord(self, index: usize) -> HexCoord {
        let per_level = self.cols as usize * self.rows as usize;
        HexCoord {
            q: (index % self.cols as usize) as u16,
            r: (index % per_level / self.cols as usize) as u16,
            level: (index / per_level) as u8,
        }
    }

    /// The neighbor behind `face`, or `None` at the lattice boundary.
    #[must_use]
    pub fn neighbor(self, coord: HexCoord, face: HexFace) -> Option<HexCoord> {
        let (dq, dr, dl) = face.delta();
        let q = i32::from(coord.q) + dq;
        let r = i32::from(coord.r) + dr;
        let level = i32::from(coord.level) + dl;
        let next = HexCoord {
            q: u16::try_from(q).ok()?,
            r: u16::try_from(r).ok()?,
            level: u8::try_from(level).ok()?,
        };
        self.contains(next).then_some(next)
    }
}

/// Lateral (in-plane) hex distance between two cells:
/// `(|dq| + |dr| + |dq + dr|) / 2` in axial coordinates.
#[must_use]
pub fn lateral_distance(a: HexCoord, b: HexCoord) -> u32 {
    let dq = i32::from(b.q) - i32::from(a.q);
    let dr = i32::from(b.r) - i32::from(a.r);
    ((dq.abs() + dr.abs() + (dq + dr).abs()) / 2) as u32
}

/// Travel-shaped distance: lateral hex distance plus a 2x-weighted level term,
/// mirroring the square lattice's routing heuristic where vertical moves cost
/// twice a lateral step.
#[must_use]
pub fn travel_distance(a: HexCoord, b: HexCoord) -> u32 {
    let dl = (i32::from(b.level) - i32::from(a.level)).unsigned_abs();
    lateral_distance(a, b) + 2 * dl
}

#[cfg(test)]
mod tests {
    use super::{HexCoord, HexGridSize, lateral_distance, travel_distance};
    use crate::faces::HexFace;

    const GRID: HexGridSize = HexGridSize::new(7, 5, 3);

    fn all_coords() -> impl Iterator<Item = HexCoord> {
        (0..GRID.cell_count()).map(|i| GRID.coord(i))
    }

    #[test]
    fn index_and_coord_round_trip_over_the_whole_grid() {
        for index in 0..GRID.cell_count() {
            let coord = GRID.coord(index);
            assert!(GRID.contains(coord));
            assert_eq!(GRID.index(coord), index);
        }
    }

    #[test]
    fn stepping_a_face_and_its_opposite_returns_home_and_boundaries_are_none() {
        for coord in all_coords() {
            for face in HexFace::ALL {
                match GRID.neighbor(coord, face) {
                    Some(next) => {
                        assert_eq!(GRID.neighbor(next, face.opposite()), Some(coord));
                    }
                    None => {
                        let (dq, dr, dl) = face.delta();
                        let q = i32::from(coord.q) + dq;
                        let r = i32::from(coord.r) + dr;
                        let level = i32::from(coord.level) + dl;
                        assert!(
                            q < 0
                                || r < 0
                                || level < 0
                                || q >= i32::from(GRID.cols)
                                || r >= i32::from(GRID.rows)
                                || level >= i32::from(GRID.levels),
                            "in-bounds step reported as boundary: {coord:?} {face:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lateral_distance_is_one_to_every_lateral_neighbor_and_zero_to_self() {
        let center = HexCoord {
            q: 3,
            r: 2,
            level: 1,
        };
        assert_eq!(lateral_distance(center, center), 0);
        for face in HexFace::LATERAL {
            let next = GRID.neighbor(center, face).expect("interior cell");
            assert_eq!(lateral_distance(center, next), 1, "{face:?}");
        }
    }

    #[test]
    fn travel_distance_weights_levels_double() {
        let a = HexCoord {
            q: 1,
            r: 1,
            level: 0,
        };
        let b = HexCoord {
            q: 1,
            r: 1,
            level: 2,
        };
        assert_eq!(travel_distance(a, b), 4);
        let c = HexCoord {
            q: 4,
            r: 1,
            level: 1,
        };
        assert_eq!(travel_distance(a, c), 3 + 2);
    }

    /// A hexagon of radius `r` holds `3r(r+1) + 1` cells a floor, its six corners are each
    /// `r` from the middle, and a cell on its rim has a neighbour missing.
    #[test]
    fn a_hexagon_lattice_holds_the_cells_within_its_radius() {
        for radius in [1u16, 4, 8, 12] {
            let grid = HexGridSize::hexagon(radius, 2);
            let r = usize::from(radius);
            assert_eq!(grid.floor_cells(), 3 * r * (r + 1) + 1);
            assert_eq!(grid.cells().count(), 2 * grid.floor_cells());
            let (centre, got) = grid.hexagon_centre(1).expect("a hexagon");
            assert_eq!(got, radius);
            for cell in grid.cells() {
                assert!(
                    lateral_distance(
                        cell,
                        HexCoord {
                            level: cell.level,
                            ..centre
                        }
                    ) <= u32::from(radius)
                );
            }
            // The parallelogram's corners are not cells.
            assert!(!grid.contains(HexCoord {
                q: 0,
                r: 0,
                level: 0
            }));
            assert!(grid.contains(HexCoord {
                q: 0,
                r: radius,
                level: 0
            }));
            let east = HexCoord {
                q: 2 * radius,
                r: radius,
                level: 0,
            };
            assert!(grid.neighbor(east, HexFace::East).is_none());
            assert!(grid.neighbor(centre, HexFace::East).is_some());
        }
    }
}

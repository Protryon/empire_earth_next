//! Tile-grid and mask queries, square and line marking (`Unit11.cpp`). Unsigned arithmetic wraps as the C++'s does:
//! a coordinate minus a radius below zero becomes huge and is clamped or rejected by the bound checks.

use crate::rmap::map::{is_cell_set, Grid, LandOwner};
use crate::rmap::math::{floor_unsigned, Point, Rotation, Vector, HALF_PI};

/// A cell of the random map generator. Off-map coordinates may wrap before
/// a mask or the game's tile grid checks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
}

impl Cell {
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }

    /// The candidate list is sampled by index. Keep x outermost, y innermost.
    /// Each bound wraps first, then clips independently to its end of the grid.
    pub(super) fn around(self, size: u32, radius: u32) -> impl Iterator<Item = Self> {
        let axis = |center: u32| {
            let low = center.wrapping_sub(radius);
            let high = center.wrapping_add(radius);
            let start = if low < size { low } else { 0 };
            let end = if high < size { high + 1 } else { size };
            start..end
        };
        let rows = axis(self.y);
        axis(self.x).flat_map(move |x| rows.clone().map(move |y| Self { x, y }))
    }

    /// Test the corners of the footprint. The far corners include one extra
    /// cell on both axes. An off-map corner rejects the entire footprint.
    pub(super) fn corners_fit(self, size: u32, radius: u32, mut valid: impl FnMut(u32, u32) -> bool) -> bool {
        let left = self.x.wrapping_sub(radius);
        let right = self.x.wrapping_add(radius).wrapping_add(1);
        let top = self.y.wrapping_sub(radius);
        let bottom = self.y.wrapping_add(radius).wrapping_add(1);
        left < size
            && right < size
            && top < size
            && bottom < size
            && valid(left, top)
            && valid(left, bottom)
            && valid(right, top)
            && valid(right, bottom)
    }

    /// A claim starts at the corner of a square with the given side length.
    pub(super) fn claim(self, size: u32, side: u32, mut set: impl FnMut(u32, u32)) {
        for dx in 0..side {
            let x = self.x.wrapping_add(dx);
            if x >= size {
                continue;
            }
            for dy in 0..side {
                let y = self.y.wrapping_add(dy);
                if y < size {
                    set(x, y);
                }
            }
        }
    }
}

pub fn is_any_masked_tile_clear(mask: &Grid<u8>, tiles: &Grid<u32>, center: Cell, radius: u32) -> bool {
    center.around(mask.size, radius).any(|Cell { x, y }| mask.get(x, y) != 0 && (tiles.get(x, y) & 0x7fff) == 0)
}

pub fn are_all_masked(mask: &Grid<u8>, other: &Grid<u8>, center: Cell, radius: u32) -> bool {
    center.around(mask.size, radius).all(|Cell { x, y }| mask.get(x, y) != 0 && other.get(x, y) == 0)
}

/// An open square has at least one unusable corner.
pub fn is_square_open(mask: &Grid<u8>, center: Cell, radius: u32) -> bool {
    !center.corners_fit(mask.size, radius, |x, y| mask.get(x, y) != 0)
}

/// `Unit11_1581c`: whether a land tile borders an empty one (8-neighbourhood, within the map).
pub fn is_shore_tile(tiles: &Grid<u32>, x: u32, y: u32) -> bool {
    let size = tiles.size;
    let mut result = false;
    if x < size && y < size && (tiles.get(x, y) & 0x7fff) != 0 {
        let last = (x as i32).wrapping_add(1);
        let mut i = (x as i32).wrapping_sub(1);
        while !result && i <= last {
            let mut j = (y as i32).wrapping_sub(1);
            while !result && j <= (y as i32).wrapping_add(1) {
                if (i as u32) < size && (j as u32) < size {
                    result = (tiles.get(i as u32, j as u32) & 0x7fff) == 0;
                }
                j = j.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }
    }
    result
}

/// `IsTileOfType`: whether a cell is this owner's land.
pub fn is_land_of(tiles: &Grid<u32>, x: u32, y: u32, owner: LandOwner) -> bool {
    (tiles.get(x, y) & 0x7fff) == owner.tile_mark()
}

pub fn mark_square(mask: &mut Grid<u8>, origin: Cell, side: u32) {
    origin.claim(mask.size, side, |x, y| mask.set(x, y, 1));
}

/// `MarkLine`.
pub fn mark_line(mask: &mut Grid<u8>, from: Point, to: Point, width: f32) {
    let width = width * 0.5;
    let size = mask.size;
    let rotation = Rotation::yaw(HALF_PI);
    let direction = Vector { x: to.x - from.x, y: to.y - from.y, z: 0.0 };
    let mut side = rotation.apply(direction);
    side.normalize();
    side.x *= width;
    side.y *= width;
    let mut line = Vec::new();
    let mut cross = Vec::new();
    from.interpolate_to(to, 1.0, &mut line);
    for point in &line {
        let left = Point::new(point.x + side.x, point.y + side.y);
        let right = Point::new(point.x - side.x, point.y - side.y);
        left.interpolate_to(right, 1.0, &mut cross);
        for c in &cross {
            let cx = floor_unsigned(c.x);
            let cy = floor_unsigned(c.y);
            if cx < size && cy < size {
                mask.set(cx, cy, 1);
            }
        }
    }
}

/// Whether a tile lies on the valid map (`CMUIsCellSet` on the valid-tile grid).
pub fn is_valid_cell(valid: &Grid<u8>, x: u32, y: u32) -> bool {
    is_cell_set(valid, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerId;

    fn full(size: u32) -> Grid<u8> {
        Grid::new(size, 1)
    }

    #[test]
    fn herd_candidates_are_clipped_in_generator_order() {
        let cells: Vec<_> = Cell::new(0, 2).around(3, 1).collect();
        assert_eq!(cells, [Cell::new(0, 1), Cell::new(0, 2), Cell::new(1, 1), Cell::new(1, 2)]);
        assert_eq!(Cell::new(0, 0).around(0, 1).next(), None);
        // At -1 the far bound wraps back to zero before clipping.
        assert_eq!(
            Cell::new(u32::MAX, 1).around(4, 1).collect::<Vec<_>>(),
            [Cell::new(0, 0), Cell::new(0, 1), Cell::new(0, 2)]
        );
    }

    #[test]
    fn far_corners_extend_past_the_candidate_square() {
        let mut mask = full(4);
        let center = Cell::new(1, 1);
        mask.set(3, 3, 0);
        assert!(is_square_open(&mask, center, 1));
        assert!(are_all_masked(&mask, &Grid::new(4, 0), center, 1));
        assert!(!Cell::new(0, 0).corners_fit(4, 1, |_, _| panic!("off-map corner")));
    }

    #[test]
    fn claim_wraps_each_coordinate_before_checking_the_bounds() {
        let mut cells = Vec::new();
        Cell::new(u32::MAX, 1).claim(3, 3, |x, y| cells.push((x, y)));
        assert_eq!(cells, [(0, 1), (0, 2), (1, 1), (1, 2)]);
    }

    #[test]
    fn square_open_is_false_only_when_every_corner_is_usable() {
        let mask = full(10);
        assert!(!is_square_open(&mask, Cell::new(5, 5), 1));
        // a corner off the map: wrapping makes left huge
        assert!(is_square_open(&mask, Cell::new(0, 5), 1));
        let mut hole = full(10);
        hole.set(4, 4, 0);
        assert!(is_square_open(&hole, Cell::new(5, 5), 1));
    }

    #[test]
    fn any_masked_clear_looks_at_the_clamped_square() {
        let mask = full(4);
        let mut tiles = Grid::new(4, 1u32);
        assert!(!is_any_masked_tile_clear(&mask, &tiles, Cell::new(1, 1), 1));
        tiles.set(0, 0, 0x8000); // only the low 15 bits count
        assert!(is_any_masked_tile_clear(&mask, &tiles, Cell::new(1, 1), 1));
    }

    #[test]
    fn all_masked_needs_mask_and_not_other() {
        let mask = full(4);
        let mut other = Grid::new(4, 0u8);
        assert!(are_all_masked(&mask, &other, Cell::new(1, 1), 1));
        other.set(2, 2, 1);
        assert!(!are_all_masked(&mask, &other, Cell::new(1, 1), 1));
    }

    #[test]
    fn shore_tile_needs_land_with_an_empty_neighbour() {
        let mut tiles = Grid::new(3, 1u32);
        assert!(!is_shore_tile(&tiles, 1, 1));
        tiles.set(0, 0, 0);
        assert!(is_shore_tile(&tiles, 1, 1));
        tiles.set(1, 1, 0);
        assert!(!is_shore_tile(&tiles, 1, 1));
    }

    #[test]
    fn tile_type_is_owner_plus_one_or_neutral_offset() {
        let mut tiles = Grid::new(1, 3u32);
        assert!(is_land_of(&tiles, 0, 0, LandOwner::Player(PlayerId::new(2).unwrap())));
        tiles.set(0, 0, 0x402);
        assert!(is_land_of(&tiles, 0, 0, LandOwner::Neutral(2)));
    }

    #[test]
    fn mark_square_clips_to_the_map() {
        let mut mask = Grid::new(3, 0u8);
        mark_square(&mut mask, Cell::new(2, 2), 4);
        assert_eq!(mask.data.iter().filter(|&&v| v == 1).count(), 1);
        assert_eq!(mask.get(2, 2), 1);
    }

    #[test]
    fn mark_line_sets_tiles_along_the_line() {
        let mut mask = Grid::new(8, 0u8);
        mark_line(&mut mask, Point::new(1.5, 1.5), Point::new(5.5, 1.5), 0.75);
        assert_eq!(mask.get(3, 1), 1);
        assert_eq!(mask.get(3, 5), 0);
    }
}

//! The map's unit regions (R5b.2, fifteenth round; was `RTSRegionTable<EEComplexUnit*>`, `EEMap::mUnitRegions`,
//! ctor 0x11e05e): the map cut into square regions of `size` tiles, each the list of the complex units on its tiles
//! in the order they entered (a unit is appended when it enters a region and the first copy erased when it leaves).
//! The searches walk a region's units in that order and take the first match, so the order is game state: a save
//! keeps it (`order`, `restore`, save version 0.257).
//!
//! The table is a Rust object the map owns (`EEMap::mUnitRegions` is its pointer); an entry is `None`
//! for a part with no complex unit, as the original's `GetComplexUnit()` gave NULL. The callers in C++ read a
//! region as a slice (`ee_combat_regions_units`), valid until the table next changes, as the original's vector was.

use crate::ids::UnitHandle;
use crate::units::uu_tiles::TileSquare;
use std::ops::Range;

pub use crate::units::uu_tiles::TileRect;

/// A full map starts at zero. Detached search windows retain global
/// coordinates so the same bounds work on a copy and on its source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RegionLayout {
    size: i32,
    origin: [u32; 2],
    dimensions: [u32; 2],
}

impl RegionLayout {
    pub(crate) fn full(side: u32, size: i32) -> Self {
        Self { size, origin: [0; 2], dimensions: [side; 2] }
    }

    fn rect(self, TileRect { left, top, right, bottom }: TileRect) -> (i32, i32, i32, i32) {
        (left / self.size, top / self.size, right / self.size, bottom / self.size)
    }

    // Divide first. Signed division towards zero makes the region of tile
    // -1 depend on the region size. Widen before including the high edge.
    fn covered(self, tiles: TileRect) -> [Range<u32>; 2] {
        if self.size == 0 {
            return [0..0, 0..0];
        }
        let (left, top, right, bottom) = self.rect(tiles);
        let clip = |axis: usize, lo: i32, hi: i32| {
            let start = self.origin[axis];
            let first = start.max(lo.max(0) as u32);
            let end = (start + self.dimensions[axis]).min(u32::try_from(i64::from(hi) + 1).unwrap_or(0));
            first..end.max(first)
        };
        [clip(0, left, right), clip(1, top, bottom)]
    }

    /// Combat placement and the saved unit lists must agree even for a
    /// zero-width class and for a building crossing the last region.
    pub(crate) fn footprint(self, square: TileSquare) -> [Range<u32>; 2] {
        let TileSquare { origin: [x, y], side } = square;
        let last = side.wrapping_sub(1);
        self.covered(TileRect { left: x, top: y, right: x.wrapping_add(last), bottom: y.wrapping_add(last) })
    }
}

/// The unit regions of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeCombatUnitRegions {
    layout: RegionLayout,
    /// The regions, column-major as the original's array (`x * height + y`).
    regions: Vec<Vec<Option<UnitHandle>>>,
}

impl EeCombatUnitRegions {
    /// `side * side` empty regions of `size` tiles (the C++ computes `side` as the original's ceiling of the map's
    /// size over `size`).
    pub fn new(side: u32, size: i32) -> Self {
        let count = (side as usize) * (side as usize);
        EeCombatUnitRegions { layout: RegionLayout::full(side, size), regions: vec![Vec::new(); count] }
    }

    pub fn size(&self) -> i32 {
        self.layout.size
    }

    /// The number of regions.
    pub fn count(&self) -> usize {
        self.regions.len()
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        let x = x.checked_sub(self.layout.origin[0])?;
        let y = y.checked_sub(self.layout.origin[1])?;
        let [width, height] = self.layout.dimensions;
        if x >= width || y >= height {
            return None;
        }
        Some(x as usize * height as usize + y as usize)
    }

    /// `GetRegion(x, y)`: none off the grid (the coordinates unsigned, as the original's compare).
    pub fn region(&self, x: u32, y: u32) -> Option<&Vec<Option<UnitHandle>>> {
        self.index(x, y).map(|index| &self.regions[index])
    }

    fn region_mut(&mut self, x: u32, y: u32) -> Option<&mut Vec<Option<UnitHandle>>> {
        let index = self.index(x, y)?;
        Some(&mut self.regions[index])
    }

    /// Copy only the columns and rows inspected by this walk. Keep empty
    /// cells (distinct from off-map), duplicate members and insertion order.
    pub(crate) fn search_window(&self, tiles: TileRect) -> Self {
        let [xs, ys] = self.layout.covered(tiles);
        let layout = RegionLayout {
            size: self.size(),
            origin: [xs.start, ys.start],
            dimensions: [xs.len() as u32, ys.len() as u32],
        };
        let mut regions = Vec::with_capacity(xs.len() * ys.len());
        if !ys.is_empty() {
            for column in xs {
                let index = self.index(column, ys.start).expect("clipped search column");
                regions.extend_from_slice(&self.regions[index..index + ys.len()]);
            }
        }
        Self { layout, regions }
    }

    /// The region at `index` of the array.
    pub fn at(&self, index: usize) -> Option<&Vec<Option<UnitHandle>>> {
        self.regions.get(index)
    }

    /// `Add`: appends `unit` to region (x, y) when there is one.
    pub fn add(&mut self, x: u32, y: u32, unit: Option<UnitHandle>) {
        if let Some(r) = self.region_mut(x, y) {
            r.push(unit);
        }
    }

    /// `footprint` of the tiles (x, y) to (x + size - 1, y + size - 1): `unit` added to (`add`) or removed from every
    /// region under them (`EEAddBuildingRegion`, `EERemoveBuildingRegion`).
    pub fn footprint(&mut self, square: TileSquare, unit: Option<UnitHandle>, add: bool) {
        let [xs, ys] = self.layout.footprint(square);
        for rx in xs {
            for ry in ys.clone() {
                if add {
                    self.add(rx, ry, unit);
                } else {
                    self.remove(rx, ry, unit);
                }
            }
        }
    }

    /// `RTSRegion::Remove`: erases the first copy of `unit` from region (x, y) (the others keep their order).
    pub fn remove(&mut self, x: u32, y: u32, unit: Option<UnitHandle>) {
        if let Some(r) = self.region_mut(x, y) {
            if let Some(i) = r.iter().position(|&u| u == unit) {
                r.remove(i);
            }
        }
    }

    /// `GetRegions(tiles)`: the rectangle's edges in regions (C's truncating division).
    pub fn rect(&self, tiles: TileRect) -> (i32, i32, i32, i32) {
        self.layout.rect(tiles)
    }

    /// One list per covered cell, in column order. Bound both loops by
    /// the table even when a query extends far beyond the map.
    fn lists(&self, tiles: TileRect) -> impl DoubleEndedIterator<Item = &[Option<UnitHandle>]> + '_ {
        let [xs, ys] = self.layout.covered(tiles);
        xs.flat_map(move |x| ys.clone().filter_map(move |y| self.region(x, y).map(Vec::as_slice)))
    }

    /// `GetValues` walks both the region lists and their members backwards.
    pub fn values(&self, tiles: TileRect) -> Vec<Option<UnitHandle>> {
        self.lists(tiles).flatten().rev().copied().collect()
    }

    /// `EEGetUnitsInRectangle` walks columns forwards and each list backwards.
    pub fn walk(&self, tiles: TileRect) -> Vec<Option<UnitHandle>> {
        self.lists(tiles).flat_map(|units| units.iter().rev()).copied().collect()
    }

    /// The units of [`Self::values`] in no particular order, a unit in two regions twice.
    pub fn under(&self, tiles: TileRect) -> impl Iterator<Item = Option<UnitHandle>> + '_ {
        self.lists(tiles).flatten().copied()
    }

    /// `CollectValues(tiles, values, std::less)`: [`Self::values`] sorted by handle (the original's pointer order)
    /// without duplicates.
    pub fn collect(&self, tiles: TileRect) -> Vec<Option<UnitHandle>> {
        let mut v = self.values(tiles);
        v.sort();
        v.dedup();
        v
    }

    /// The saved order: the number of regions holding two units or more, then for each its index, its size and its
    /// units' ids (`id_of`; -1 for none).
    pub fn order(&self, id_of: impl Fn(Option<UnitHandle>) -> u32) -> Vec<u32> {
        let mut out = vec![0u32];
        for (index, r) in self.regions.iter().enumerate() {
            if r.len() < 2 {
                continue;
            }
            out[0] += 1;
            out.push(index as u32);
            out.push(r.len() as u32);
            out.extend(r.iter().map(|&u| if u.is_some() { id_of(u) } else { u32::MAX }));
        }
        out
    }

    /// Puts back a saved region's order: when region `index` (one of the table's) holds the units of `ids` (the same
    /// number, each id's first unit not yet taken), they are put in that order and true is answered; otherwise the
    /// region is left as it is (false).
    pub fn restore(&mut self, index: usize, ids: &[u32], id_of: impl Fn(Option<UnitHandle>) -> u32) -> bool {
        let region = &mut self.regions[index];
        if region.len() != ids.len() {
            return false;
        }
        let mut taken = vec![false; region.len()];
        let mut units = Vec::with_capacity(region.len());
        for &id in ids {
            let Some(n) = (0..region.len()).find(|&n| !taken[n] && region[n].is_some() && id_of(region[n]) == id)
            else {
                return false;
            };
            taken[n] = true;
            units.push(region[n]);
        }
        *region = units;
        true
    }
}

/// A unit's id for the saved order (the unit's `unit_id` in `w`; `u32::MAX` without a record).
fn unit_id_in(w: &crate::World, unit: Option<UnitHandle>) -> u32 {
    crate::combat::store::unit_of_in(w, unit).map_or(u32::MAX, |r| r.id)
}

/// The saved region order. An absent table encodes a count of zero.
pub fn regions_order_in(w: &crate::World, table: Option<&EeCombatUnitRegions>) -> Vec<u32> {
    match table {
        Some(t) => t.order(|u| unit_id_in(w, u)),
        None => vec![0],
    }
}

/// Restore one region's order. Returns 1 on success, 0 for a different set of units,
/// or -1 when there is no table or the region index is out of range.
pub fn regions_restore_in(w: &crate::World, table: Option<&mut EeCombatUnitRegions>, index: u32, ids: &[u32]) -> i32 {
    let Some(t) = table else {
        return -1;
    };
    if index as usize >= t.count() {
        return -1;
    }
    i32::from(t.restore(index as usize, ids, |u| unit_id_in(w, u)))
}

#[cfg(test)]
#[path = "regions_tests.rs"]
mod tests;

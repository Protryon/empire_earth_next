//! Owned map and tile storage for [`World`](crate::world::World) (Phase 3 WP-C).
//!
//! Replaces `EeTileObj` (`app_direct_ops.rs`), `TileUnitNode` / `NODE_POOL` (`rts/tile.rs`),
//! `EeMapObjects` / `MapHead`, manual 3-pointer doppelganger buffers, and raw visibility word
//! allocations with plain Rust `Map` and `Tile` structs owned by `World`.

use std::ffi::{c_long, c_ulong, c_void};

use crate::combat::regions::EeCombatUnitRegions;
use crate::ids::TilePos;
use crate::world::cxx::{EeCxxCriticalSection, EeCxxTerrainMesh};
use crate::world::map_fields::{EeMapColoredRectangle, EeMapTileRun, EeUnitsMapFields, EeUnitsRtsMapFields};

/// Visibility words per tile for `players` (two players per 32-bit word).
#[inline]
pub const fn words_per_tile(players: u32) -> usize {
    ((players >> 1) + (players & 1)) as usize
}

/// A single map tile owned by [`Map`].
#[derive(Clone, Debug, Default)]
pub struct Tile {
    /// Mirror of `units.len()` (0 when empty, non-zero otherwise), kept in sync for transitional
    /// `layout.tile_units` emptiness checks in unmigrated callers.
    pub units_len: usize,
    /// Terrain kind (`mTerrainType`).
    pub terrain_type: i32,
    /// Tile elevation (`mHeight`).
    pub height: f32,
    /// AI tile value (`mAIValue`).
    pub ai_value: i8,
    /// Transitional unit handles on this tile, in H5 prepend order (most recently added first).
    units: Vec<u64>,
    /// Per-tile visibility words (two players per `u32`, low byte of each 16-bit half).
    visibility: Vec<u32>,
    /// Building doppelganger handles visible on this tile.
    doppelgangers: Vec<u64>,
}

impl Tile {
    /// Creates a zeroed tile with `vis_words` cleared visibility words.
    pub fn with_visibility_words(vis_words: usize) -> Self {
        Self {
            units_len: 0,
            terrain_type: 0,
            height: 0.0,
            ai_value: 0,
            units: Vec::new(),
            visibility: vec![0u32; vis_words],
            doppelgangers: Vec::new(),
        }
    }

    /// Stable address of this tile inside `Map`'s fixed tile buffer (for transitional handle callers).
    #[inline]
    pub fn as_handle(&self) -> u64 {
        (self as *const Self) as usize as u64
    }

    /// Terrain kind (`mTerrainType`).
    #[inline]
    pub fn terrain_type(&self) -> i32 {
        self.terrain_type
    }

    /// Sets terrain kind (`mTerrainType`).
    #[inline]
    pub fn set_terrain_type(&mut self, kind: i32) {
        self.terrain_type = kind;
    }

    /// Tile elevation (`mHeight`).
    #[inline]
    pub fn height(&self) -> f32 {
        self.height
    }

    /// Sets tile elevation (`mHeight`).
    #[inline]
    pub fn set_height(&mut self, height: f32) {
        self.height = height;
    }

    /// AI tile value (`mAIValue`).
    #[inline]
    pub fn ai_value(&self) -> i8 {
        self.ai_value
    }

    /// Sets AI tile value (`mAIValue`).
    #[inline]
    pub fn set_ai_value(&mut self, value: i8) {
        self.ai_value = value;
    }

    // ---- Units on tile (H5 prepend order) ----

    /// Units on this tile in exact H5 order (most recently added first).
    #[inline]
    pub fn units(&self) -> &[u64] {
        &self.units
    }

    /// True if no units are on this tile.
    #[inline]
    pub fn is_units_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// True if `unit` is in this tile's unit list.
    #[inline]
    pub fn has_unit(&self, unit: u64) -> bool {
        self.units.contains(&unit)
    }

    /// Prepends `unit` to the front of this tile's unit list (without touching refcounts).
    pub fn add_unit_raw(&mut self, unit: u64) {
        self.units.insert(0, unit);
        self.units_len = self.units.len();
    }

    /// Prepends `unit` to the front of this tile's unit list, referencing `unit` when non-zero.
    pub fn add_unit(&mut self, unit: u64) {
        #[cfg(not(test))]
        if unit != 0 {
            crate::units::unit_calls::shims::reference(unit as usize);
        }
        self.add_unit_raw(unit);
    }

    /// Removes the first occurrence of `unit` from this tile's unit list (without touching refcounts).
    pub fn remove_unit_raw(&mut self, unit: u64) -> bool {
        if let Some(pos) = self.units.iter().position(|&u| u == unit) {
            self.units.remove(pos);
            self.units_len = self.units.len();
            true
        } else {
            false
        }
    }

    /// Removes the first occurrence of `unit` from this tile's unit list, dereferencing it when non-zero.
    pub fn remove_unit(&mut self, unit: u64) -> bool {
        if self.remove_unit_raw(unit) {
            #[cfg(not(test))]
            if unit != 0 {
                crate::units::unit_calls::shims::dereference(unit as usize);
            }
            true
        } else {
            false
        }
    }

    /// Clears all units from this tile, dereferencing each non-zero unit in list order.
    pub fn remove_all_units(&mut self) {
        let removed = std::mem::take(&mut self.units);
        self.units_len = 0;
        #[cfg(not(test))]
        for u in removed {
            if u != 0 {
                crate::units::unit_calls::shims::dereference(u as usize);
            }
        }
        #[cfg(test)]
        let _ = removed;
    }

    /// Replaces the unit handle at `index` in place (save/load pointer fixup; does not change refcounts).
    pub fn set_unit_at(&mut self, index: usize, unit: u64) {
        if let Some(slot) = self.units.get_mut(index) {
            *slot = unit;
        }
    }

    // ---- Visibility ----

    /// True if visibility words have been allocated for this tile.
    #[inline]
    pub fn has_visibility(&self) -> bool {
        !self.visibility.is_empty()
    }

    /// Visibility word slice for this tile.
    #[inline]
    pub fn visibility_words(&self) -> &[u32] {
        &self.visibility
    }

    /// Mutable visibility word slice for this tile.
    #[inline]
    pub fn visibility_words_mut(&mut self) -> &mut [u32] {
        &mut self.visibility
    }

    /// Pointer to the tile's visibility words (null if empty), for transitional callers.
    #[inline]
    pub fn visibility_words_ptr(&mut self) -> *mut u32 {
        if self.visibility.is_empty() {
            std::ptr::null_mut()
        } else {
            self.visibility.as_mut_ptr()
        }
    }

    /// Reads visibility word `word`, or `None` if out of bounds.
    #[inline]
    pub fn visibility_word(&self, word: usize) -> Option<u32> {
        self.visibility.get(word).copied()
    }

    /// Writes visibility word `word` if in bounds.
    #[inline]
    pub fn set_visibility_word(&mut self, word: usize, value: u32) {
        if let Some(slot) = self.visibility.get_mut(word) {
            *slot = value;
        }
    }

    /// `GetVisibility(player)`: the player's count in the low byte of its 16-bit half; 0 if unallocated.
    #[inline]
    pub fn visibility(&self, player: usize) -> u32 {
        self.visibility_word(player >> 1).map_or(0, |w| (w >> ((player & 1) << 4)) & 0xff)
    }

    /// Resizes this tile's visibility words to `new_words`, preserving existing words and zeroing new ones.
    pub fn resize_visibility(&mut self, new_words: usize) {
        self.visibility.resize(new_words, 0);
    }

    // ---- Doppelgangers ----

    /// Building doppelganger handles on this tile.
    #[inline]
    pub fn doppelgangers(&self) -> &[u64] {
        &self.doppelgangers
    }

    /// Appends a doppelganger handle to this tile.
    #[inline]
    pub fn add_doppelganger(&mut self, dop: u64) {
        self.doppelgangers.push(dop);
    }

    /// Removes the first matching doppelganger handle, if present.
    pub fn remove_doppelganger(&mut self, dop: u64) {
        if let Some(pos) = self.doppelgangers.iter().position(|&d| d == dop) {
            self.doppelgangers.remove(pos);
        }
    }

    /// Removes the doppelganger at `index`, if in bounds.
    pub fn remove_doppelganger_at(&mut self, index: usize) {
        if index < self.doppelgangers.len() {
            self.doppelgangers.remove(index);
        }
    }
}

/// Owned game map (`EEMap` + `RTSMap`) stored inside [`World`](crate::world::World).
#[derive(Debug)]
pub struct Map {
    /// Engine map scalars (dimensions, tile size, `mSize`, player count, tiles-created flag).
    pub rts: EeUnitsRtsMapFields,
    /// Game map scalars (characteristics, base/cliff terrain, checksum cursor, tile counters).
    pub fields: EeUnitsMapFields,
    /// Dense tile array (`mTileArray`), allocated once per `reserve_tiles(count)`.
    tiles: Vec<Tile>,
    /// Row-major `size * size` grid mapping `(x, y)` to an index into `tiles` (`None` outside the diamond).
    grid: Vec<Option<u32>>,
    /// Number of visibility words per tile (`(players + 1) / 2`).
    words_per_tile: usize,
    /// Unit spatial regions handle (`*mut EeCombatUnitRegions` stored as `usize`; 0 = null).
    unit_regions: usize,
    /// Effect spatial regions handle (`*mut c_void` stored as `usize`; 0 = null).
    effect_regions: usize,
    /// Terrain mesh handle (`*mut EeCxxTerrainMesh` stored as `usize`; 0 = null).
    terrain_mesh: usize,
    /// Coloured tile rectangles (`mColoredRectangles`).
    pub colored_rectangles: Vec<EeMapColoredRectangle>,
    /// Coloured rectangles critical section handle (`*mut EeCxxCriticalSection` stored as `usize`; 0 = null).
    colored_rectangles_lock: usize,
    /// Continent outline tile runs (`mTileRuns`).
    pub tile_runs: Vec<EeMapTileRun>,
    /// Legacy `mL1955EC` member (zeroed on construct).
    pub l1955ec: c_long,
}

impl Default for Map {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl Map {
    /// Creates an empty map with the given tile scale (`mF1955F4`).
    pub fn new(scale: f32) -> Self {
        let mut rts = EeUnitsRtsMapFields::default();
        rts.mF1955F4 = scale;
        Self {
            rts,
            fields: EeUnitsMapFields::default(),
            tiles: Vec::new(),
            grid: Vec::new(),
            words_per_tile: 0,
            unit_regions: 0,
            effect_regions: 0,
            terrain_mesh: 0,
            colored_rectangles: Vec::new(),
            colored_rectangles_lock: 0,
            tile_runs: Vec::new(),
            l1955ec: 0,
        }
    }

    /// Stable address of this `Box<Map>` for transitional handle callers.
    #[inline]
    pub fn as_handle(&self) -> u64 {
        (self as *const Self) as usize as u64
    }

    /// Map side length in tiles (`mSize`).
    #[inline]
    pub fn size(&self) -> i64 {
        self.rts.mSize as i64
    }

    /// Player count the tiles' visibility words are sized for (`mU19561C`).
    #[inline]
    pub fn player_count(&self) -> u64 {
        self.rts.mU19561C as u64
    }

    /// Visibility words per tile.
    #[inline]
    pub fn words_per_tile(&self) -> usize {
        words_per_tile(self.rts.mU19561C as u32)
    }

    /// Total reserved tile count (`tiles.len()`).
    #[inline]
    pub fn tile_array_len(&self) -> usize {
        self.tiles.len()
    }

    /// Grid length (`size * size`).
    #[inline]
    pub fn grid_len(&self) -> usize {
        self.grid.len()
    }

    /// Looks up a tile by [`TilePos`], returning `None` off the map or outside the diamond.
    #[inline]
    pub fn tile_at_pos(&self, pos: TilePos) -> Option<&Tile> {
        self.tile(i64::from(pos.x), i64::from(pos.y))
    }

    /// Mutably looks up a tile by [`TilePos`].
    #[inline]
    pub fn tile_at_pos_mut(&mut self, pos: TilePos) -> Option<&mut Tile> {
        self.tile_mut(i64::from(pos.x), i64::from(pos.y))
    }

    /// Looks up a tile by `(x, y)` using the original unsigned bounds check.
    #[inline]
    pub fn tile(&self, x: i64, y: i64) -> Option<&Tile> {
        let size = self.size() as u64;
        if x as u64 >= size || y as u64 >= size {
            return None;
        }
        let idx = (y as u64 * size + x as u64) as usize;
        let tile_idx = (*self.grid.get(idx)?)? as usize;
        self.tiles.get(tile_idx)
    }

    /// Mutably looks up a tile by `(x, y)`.
    #[inline]
    pub fn tile_mut(&mut self, x: i64, y: i64) -> Option<&mut Tile> {
        let size = self.size() as u64;
        if x as u64 >= size || y as u64 >= size {
            return None;
        }
        let idx = (y as u64 * size + x as u64) as usize;
        let tile_idx = (*self.grid.get(idx)?)? as usize;
        self.tiles.get_mut(tile_idx)
    }

    /// Looks up a tile by linear grid index (`0..size*size`).
    #[inline]
    pub fn tile_by_grid_index(&self, idx: usize) -> Option<&Tile> {
        let tile_idx = (*self.grid.get(idx)?)? as usize;
        self.tiles.get(tile_idx)
    }

    /// Mutably looks up a tile by linear grid index (`0..size*size`).
    #[inline]
    pub fn tile_by_grid_index_mut(&mut self, idx: usize) -> Option<&mut Tile> {
        let tile_idx = (*self.grid.get(idx)?)? as usize;
        self.tiles.get_mut(tile_idx)
    }

    /// Looks up a tile by its dense array index (`0..tiles.len()`).
    #[inline]
    pub fn tile_by_array_index(&self, idx: usize) -> Option<&Tile> {
        self.tiles.get(idx)
    }

    /// Mutably looks up a tile by its dense array index (`0..tiles.len()`).
    #[inline]
    pub fn tile_by_array_index_mut(&mut self, idx: usize) -> Option<&mut Tile> {
        self.tiles.get_mut(idx)
    }

    /// Clears all tile unit lists and drops the tile array and grid.
    pub fn clear_tiles(&mut self) {
        for tile in &mut self.tiles {
            tile.remove_all_units();
        }
        self.tiles.clear();
        self.grid.clear();
        self.fields.mNextTile = 0;
        self.fields.mTileArrayCount = 0;
    }

    /// Reserves `count` zeroed tiles (and cleared visibility words), clearing any existing tiles first.
    pub fn reserve_tiles(&mut self, count: usize) {
        self.clear_tiles();
        let wpt = self.words_per_tile();
        self.words_per_tile = wpt;
        self.tiles = (0..count).map(|_| Tile::with_visibility_words(wpt)).collect();
        self.fields.mNextTile = 0;
        self.fields.mTileArrayCount = count as c_ulong;
    }

    /// Allocates a cleared `size * size` tile grid (`None` everywhere).
    pub fn reset_grid(&mut self, count: usize) {
        self.grid = vec![None; count];
    }

    /// Takes the next reserved tile, sets its height, and returns its dense index and handle.
    pub fn take_next_tile(&mut self, height: f32) -> Option<(u32, u64)> {
        let next = self.fields.mNextTile as usize;
        let tile = self.tiles.get_mut(next)?;
        tile.height = height;
        let handle = tile.as_handle();
        self.fields.mNextTile = (next + 1) as c_ulong;
        Some((next as u32, handle))
    }

    /// Places dense tile `tile_idx` at grid slot `(x, y)` (row-major `y * size + x`).
    pub fn set_grid_slot(&mut self, x: usize, y: usize, tile_idx: Option<u32>) {
        let size = self.rts.mSize as usize;
        if let Some(slot) = self.grid.get_mut(y * size + x) {
            *slot = tile_idx;
        }
    }

    /// Finds the dense index of `tile_handle` inside `self.tiles` (pointer arithmetic within the dense slice).
    pub fn array_index_of_handle(&self, tile_handle: u64) -> Option<u32> {
        if tile_handle == 0 || self.tiles.is_empty() {
            return None;
        }
        let base = self.tiles.as_ptr() as usize;
        let stride = std::mem::size_of::<Tile>();
        let end = base + self.tiles.len() * stride;
        let addr = tile_handle as usize;
        if addr >= base && addr < end && (addr - base).is_multiple_of(stride) {
            Some(((addr - base) / stride) as u32)
        } else {
            None
        }
    }

    /// Resizes every tile's visibility words for `players`, keeping existing visibility data.
    pub fn set_player_count(&mut self, players: u32) {
        let new_words = words_per_tile(players);
        for tile in &mut self.tiles {
            tile.resize_visibility(new_words);
        }
        self.words_per_tile = new_words;
        self.rts.mU19561C = players as c_ulong;
    }

    // ---- Opaque external handles stored as `usize` for `Send + Sync` ----

    #[inline]
    pub fn unit_regions(&self) -> *mut EeCombatUnitRegions {
        self.unit_regions as *mut EeCombatUnitRegions
    }

    #[inline]
    pub fn set_unit_regions(&mut self, ptr: *mut EeCombatUnitRegions) {
        self.unit_regions = ptr as usize;
    }

    #[inline]
    pub fn effect_regions(&self) -> *mut c_void {
        self.effect_regions as *mut c_void
    }

    #[inline]
    pub fn set_effect_regions(&mut self, ptr: *mut c_void) {
        self.effect_regions = ptr as usize;
    }

    #[inline]
    pub fn terrain_mesh(&self) -> *mut EeCxxTerrainMesh {
        self.terrain_mesh as *mut EeCxxTerrainMesh
    }

    #[inline]
    pub fn set_terrain_mesh(&mut self, ptr: *mut EeCxxTerrainMesh) {
        self.terrain_mesh = ptr as usize;
    }

    #[inline]
    pub fn colored_rectangles_lock(&self) -> *mut EeCxxCriticalSection {
        self.colored_rectangles_lock as *mut EeCxxCriticalSection
    }

    #[inline]
    pub fn set_colored_rectangles_lock(&mut self, ptr: *mut EeCxxCriticalSection) {
        self.colored_rectangles_lock = ptr as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_unit_list_preserves_h5_prepend_order() {
        let mut t = Tile::with_visibility_words(2);
        assert!(t.is_units_empty());
        assert_eq!(t.units_len, 0);

        t.add_unit_raw(10);
        t.add_unit_raw(20);
        t.add_unit_raw(30);
        assert_eq!(t.units(), &[30, 20, 10]);
        assert_eq!(t.units_len, 3);
        assert!(t.has_unit(20));
        assert!(!t.has_unit(99));

        assert!(t.remove_unit_raw(20));
        assert_eq!(t.units(), &[30, 10]);
        assert_eq!(t.units_len, 2);

        t.set_unit_at(1, 100);
        assert_eq!(t.units(), &[30, 100]);

        t.remove_all_units();
        assert!(t.is_units_empty());
        assert_eq!(t.units_len, 0);
    }

    #[test]
    fn tile_visibility_and_resize_preserve_values() {
        let mut t = Tile::with_visibility_words(words_per_tile(3));
        assert_eq!(t.visibility_words().len(), 2);
        t.set_visibility_word(0, 0x0003_0005);
        t.set_visibility_word(1, 0x0000_0007);
        assert_eq!(t.visibility(0), 5);
        assert_eq!(t.visibility(1), 3);
        assert_eq!(t.visibility(2), 7);
        assert_eq!(t.visibility(3), 0);

        t.resize_visibility(words_per_tile(6));
        assert_eq!(t.visibility_words().len(), 3);
        assert_eq!(t.visibility(0), 5);
        assert_eq!(t.visibility(1), 3);
        assert_eq!(t.visibility(2), 7);
        assert_eq!(t.visibility(5), 0);
    }

    #[test]
    fn tile_doppelgangers_add_and_remove() {
        let mut t = Tile::default();
        t.add_doppelganger(101);
        t.add_doppelganger(202);
        t.add_doppelganger(303);
        assert_eq!(t.doppelgangers(), &[101, 202, 303]);
        t.remove_doppelganger(202);
        assert_eq!(t.doppelgangers(), &[101, 303]);
        t.remove_doppelganger_at(0);
        assert_eq!(t.doppelgangers(), &[303]);
    }

    #[test]
    fn map_reserve_grid_and_handle_lookup() {
        let mut m = Map::new(1.0);
        m.rts.mSize = 4;
        m.rts.mU19561C = 4;
        m.reserve_tiles(16);
        m.reset_grid(16);

        let (idx, handle) = m.take_next_tile(2.5).unwrap();
        assert_eq!(idx, 0);
        m.set_grid_slot(1, 2, Some(idx));

        assert_eq!(m.array_index_of_handle(handle), Some(0));
        assert_eq!(m.tile(1, 2).unwrap().height(), 2.5);
        assert_eq!(m.tile_at_pos(TilePos::new(1, 2)).unwrap().height(), 2.5);
        assert!(m.tile(0, 0).is_none());
        assert!(m.tile(-1, 0).is_none());
        assert!(m.tile(4, 0).is_none());

        m.set_player_count(8);
        assert_eq!(m.words_per_tile(), 4);
        assert_eq!(m.tile(1, 2).unwrap().visibility_words().len(), 4);
    }
}

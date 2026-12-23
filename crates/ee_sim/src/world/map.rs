//! Owned map and tile storage for [`World`](crate::world::World) (Phase 3 WP-C).
//!
//! Replaces `EeTileObj` (`app_direct_ops.rs`), `TileUnitNode` / `NODE_POOL` (`rts/tile.rs`),
//! `EeMapObjects` / `MapHead`, manual 3-pointer doppelganger buffers, and raw visibility word
//! allocations with plain Rust `Map` and `Tile` structs owned by `World`.

use crate::ids::{HandleKey, KeyKind, MapHandle, TileHandle, TilePos, UnitHandle};

/// A map's effect region table, kept by the renderer's effects (`ee_render` `effect_obj::EffectRegions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectRegionsId(pub std::num::NonZeroU32);
use crate::world::map_fields::{EeMapColoredRectangle, EeMapTileRun, EeUnitsMapFields, EeUnitsRtsMapFields};

/// Visibility words per tile for `players` (two players per 32-bit word).
#[inline]
pub const fn words_per_tile(players: u32) -> usize {
    ((players >> 1) + (players & 1)) as usize
}

/// A single map tile owned by [`Map`].
#[derive(Clone, Debug, Default)]
pub struct Tile {
    /// Terrain kind (`mTerrainType`).
    pub terrain_type: i32,
    /// Tile elevation (`mHeight`).
    pub height: f32,
    /// AI tile value (`mAIValue`).
    pub ai_value: i8,
    /// The units on this tile, in H5 prepend order (most recently added first).
    units: Vec<UnitHandle>,
    /// Per-tile visibility words (two players per `u32`, low byte of each 16-bit half).
    visibility: Vec<u32>,
    /// Building doppelgangers visible on this tile.
    doppelgangers: Vec<crate::ids::DoppelgangerId>,
    /// See [`tile_handle`]. None while the map is not installed.
    handle: Option<TileHandle>,
}

/// The handle of a tile: its installed map's serial and its place in the dense array.
fn tile_handle(map: MapHandle, index: usize) -> Option<TileHandle> {
    let serial = map.raw_u64() & ((1 << 48) - 1);
    assert!(serial < 1 << 24 && index < (1 << TILE_INDEX_BITS) - 1, "a tile past the range of the handles");
    TileHandle::from_u64((KeyKind::Tile as u64) << 48 | serial << TILE_INDEX_BITS | (index as u64 + 1))
}

const TILE_INDEX_BITS: u32 = 24;

impl Tile {
    /// Creates a zeroed tile with `vis_words` cleared visibility words.
    pub fn with_visibility_words(vis_words: usize) -> Self {
        Self {
            terrain_type: 0,
            height: 0.0,
            ai_value: 0,
            units: Vec::new(),
            visibility: vec![0u32; vis_words],
            doppelgangers: Vec::new(),
            handle: None,
        }
    }

    /// The tile's handle, which names its installed map and its index. A tile of a map that was never installed has
    /// none.
    #[inline]
    pub fn key(&self) -> Option<TileHandle> {
        self.handle
    }

    /// [`Self::key`] as an integer, for the callers that still pass one.
    pub fn as_handle(&self) -> u64 {
        debug_assert!(self.handle.is_some(), "a tile has no handle before its map is installed");
        TileHandle::opt_u64(self.handle)
    }

    /// Terrain kind (`mTerrainType`).
    #[inline]
    pub fn terrain_type(&self) -> i32 {
        self.terrain_type
    }

    /// Sets terrain kind (`mTerrainType`).
    #[inline]
    pub fn set_terrain_type(&mut self, terrain: i32) {
        self.terrain_type = terrain;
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
    pub fn units(&self) -> &[UnitHandle] {
        &self.units
    }

    /// Copy the unit handles in traversal order before callbacks can change the tile.
    pub fn unit_snapshot(&self) -> Vec<UnitHandle> {
        self.units().to_vec()
    }

    /// True if no units are on this tile.
    #[inline]
    pub fn is_units_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// True if `unit` is in this tile's unit list.
    #[inline]
    pub fn has_unit(&self, unit: UnitHandle) -> bool {
        self.units.contains(&unit)
    }

    /// Prepends `unit` to the front of this tile's unit list (without touching refcounts).
    pub fn add_unit_raw(&mut self, unit: UnitHandle) {
        self.units.insert(0, unit);
    }

    /// Removes the first occurrence of `unit` from this tile's unit list (without touching refcounts).
    pub fn remove_unit_raw(&mut self, unit: UnitHandle) -> bool {
        if let Some(pos) = self.units.iter().position(|&u| u == unit) {
            self.units.remove(pos);
            true
        } else {
            false
        }
    }

    /// The caller releases these holders in list order after the tile borrow ends.
    pub fn take_units(&mut self) -> Vec<UnitHandle> {
        std::mem::take(&mut self.units)
    }

    /// Replaces the unit handle at `index` in place (save/load pointer fixup; does not change refcounts).
    pub fn set_unit_at(&mut self, index: usize, unit: UnitHandle) {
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

    /// Building doppelgangers on this tile.
    #[inline]
    pub fn doppelgangers(&self) -> &[crate::ids::DoppelgangerId] {
        &self.doppelgangers
    }

    /// Appends a doppelganger to this tile.
    #[inline]
    pub fn add_doppelganger(&mut self, dop: crate::ids::DoppelgangerId) {
        self.doppelgangers.push(dop);
    }

    /// Removes the first matching doppelganger, if present.
    pub fn remove_doppelganger(&mut self, dop: crate::ids::DoppelgangerId) {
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

/// Names one region table of one map. Two are equal only while the same table is in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRegionsId {
    map: Option<MapHandle>,
    /// The map had made this many tables when it made this one.
    made: u32,
}

/// Owned game map (`EEMap` + `RTSMap`) stored inside [`World`](crate::world::World).
#[derive(Debug)]
pub struct Map {
    /// The session that installed the map records its edits, even while
    /// another map is being staged.
    pub(crate) recording: Option<std::sync::Arc<crate::app::capture::Recording>>,
    /// Engine map scalars (dimensions, tile size, `mSize`, player count, tiles-created flag).
    pub rts: EeUnitsRtsMapFields,
    /// Game map scalars (characteristics, base/cliff terrain, checksum cursor, tile counters).
    pub fields: EeUnitsMapFields,
    /// Dense tile array (`mTileArray`), allocated once per `reserve_tiles(count)`.
    tiles: Vec<Tile>,
    /// EETM stores exact tile memberships. They can differ from the
    /// source's current class footprint, including after upgrades.
    restored_images: std::collections::BTreeMap<crate::ids::DoppelgangerId, Vec<u32>>,
    /// Row-major `size * size` grid mapping `(x, y)` to an index into `tiles` (`None` outside the diamond).
    grid: Vec<Option<u32>>,
    /// Number of visibility words per tile (`(players + 1) / 2`).
    words_per_tile: usize,
    /// Owned unit spatial regions (`EEMap::mUnitRegions`).
    unit_regions: Option<Box<crate::combat::regions::EeCombatUnitRegions>>,
    /// How many region tables this map has made.
    unit_regions_made: u32,
    /// Derived from placed units on first use after standalone setup or restore.
    pub(crate) standalone_influence: Option<Box<crate::cp::influence::EeCpInfluence>>,
    /// The effects' spatial regions (`EEMap::mEffectRegions`).
    effect_regions: Option<EffectRegionsId>,
    /// The terrain height field, tiles and colours used by the simulation.
    pub terrain: crate::terrain::TerrainField,
    /// Highlights over tiles, in the order they were added. The renderer draws a copy.
    pub colored_rectangles: Vec<EeMapColoredRectangle>,
    /// Continent outline tile runs (`mTileRuns`).
    pub tile_runs: Vec<EeMapTileRun>,
    /// Legacy `mL1955EC` member (zeroed on construct).
    pub l1955ec: i32,
    /// Issued by the world that installed the map.
    key: Option<MapHandle>,
}

impl Default for Map {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl Map {
    /// The installing session records terrain edits even on a staged map.
    pub fn recording(&self) -> Option<&crate::app::capture::Recording> {
        self.recording.as_deref()
    }

    pub(crate) fn recording_owner(&self) -> Option<&std::sync::Arc<crate::app::capture::Recording>> {
        self.recording.as_ref()
    }

    /// Creates an empty map with the given tile scale (`mF1955F4`).
    pub fn new(scale: f32) -> Self {
        let rts = EeUnitsRtsMapFields { mF1955F4: scale, ..Default::default() };
        Self {
            recording: None,
            rts,
            fields: EeUnitsMapFields::default(),
            tiles: Vec::new(),
            restored_images: Default::default(),
            grid: Vec::new(),
            words_per_tile: 0,
            unit_regions: None,
            unit_regions_made: 0,
            standalone_influence: None,
            effect_regions: None,
            terrain: crate::terrain::TerrainField::default(),
            colored_rectangles: Vec::new(),
            tile_runs: Vec::new(),
            l1955ec: 0,
            key: None,
        }
    }

    /// The handle [`World::install_map`](crate::world::World::install_map) gave the map. A map that was never
    /// installed has none.
    #[inline]
    pub fn as_handle(&self) -> u64 {
        debug_assert!(self.key.is_some(), "a map has no handle before it is installed");
        MapHandle::opt_u64(self.key)
    }

    pub(crate) fn key(&self) -> Option<MapHandle> {
        self.key
    }

    pub(super) fn set_key(&mut self, key: MapHandle) {
        self.key = Some(key);
        self.name_tiles();
    }

    fn name_tiles(&mut self) {
        let Some(key) = self.key else { return };
        for (index, tile) in self.tiles.iter_mut().enumerate() {
            tile.handle = tile_handle(key, index);
        }
    }

    /// Set the playable diamond and player count as in RTSMap::Create.
    /// Width and height are the mesh dimensions. Their sum determines the
    /// side of the tile grid. Reserve tiles after changing these fields.
    pub fn configure_dimensions(&mut self, width: i32, height: i32, players: u32) {
        self.rts.mL195608 = height - 1;
        self.rts.mL195614 = width;
        self.rts.mSize = width + height;
        self.rts.mL195610 = height;
        self.rts.mU19561C = players;
        self.rts.mL19560C = self.rts.mSize + width - 1;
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
    #[allow(clippy::unnecessary_cast)] // c_ulong is u32 on Windows, u64 on LP64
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

    #[cfg(not(test))]
    pub(crate) fn link_restored_image(&mut self, index: u32, id: crate::ids::DoppelgangerId) {
        self.tiles[index as usize].add_doppelganger(id);
        self.restored_images.entry(id).or_default().push(index);
    }

    /// Detach every recorded alias before the source is released or
    /// callbacks can inspect the tiles. New images use their live footprint.
    pub(crate) fn unlink_restored_image(&mut self, id: crate::ids::DoppelgangerId) -> bool {
        let Some(tiles) = self.restored_images.remove(&id) else { return false };
        for index in tiles {
            self.tiles[index as usize].remove_doppelganger(id);
        }
        true
    }

    /// Clears all tile unit lists and drops the tile array and grid.
    pub fn clear_tiles(&mut self) {
        self.standalone_influence = None;
        debug_assert!(self.tiles.iter().all(Tile::is_units_empty), "release tile holders before clearing the grid");
        self.restored_images.clear();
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
        self.fields.mTileArrayCount = count as _;
        self.name_tiles();
    }

    /// Allocates a cleared `size * size` tile grid (`None` everywhere).
    pub fn reset_grid(&mut self, count: usize) {
        self.standalone_influence = None;
        self.grid = vec![None; count];
    }

    /// Takes the next reserved tile, sets its height, and returns its dense index and handle (0 before the
    /// map is installed).
    pub fn take_next_tile(&mut self, height: f32) -> Option<(u32, u64)> {
        let next = self.fields.mNextTile as usize;
        let tile = self.tiles.get_mut(next)?;
        tile.height = height;
        let handle = TileHandle::opt_u64(tile.handle);
        self.fields.mNextTile = (next + 1) as _;
        Some((next as u32, handle))
    }

    /// Places dense tile `tile_idx` at grid slot `(x, y)` (row-major `y * size + x`).
    pub fn set_grid_slot(&mut self, x: usize, y: usize, tile_idx: Option<u32>) {
        let size = self.rts.mSize as usize;
        if let Some(slot) = self.grid.get_mut(y * size + x) {
            *slot = tile_idx;
        }
    }

    /// The dense index of `tile_handle` if it names one of this map's tiles.
    pub fn array_index_of_handle(&self, tile: impl HandleKey<TileHandle>) -> Option<u32> {
        let key = tile.key()?;
        let index = (key.raw_u64() & ((1 << TILE_INDEX_BITS) - 1)).checked_sub(1)?;
        self.tiles.get(index as usize).filter(|tile| tile.handle == Some(key)).map(|_| index as u32)
    }

    /// Resizes every tile's visibility words for `players`, keeping existing visibility data.
    pub fn set_player_count(&mut self, players: u32) {
        let new_words = words_per_tile(players);
        for tile in &mut self.tiles {
            tile.resize_visibility(new_words);
        }
        self.words_per_tile = new_words;
        self.rts.mU19561C = players as _;
    }

    // ---- Opaque external handles stored as `usize` for `Send + Sync` ----

    /// Owned unit spatial regions (`None` before `init_unit_regions`).
    #[inline]
    pub fn unit_regions_ref(&self) -> Option<&crate::combat::regions::EeCombatUnitRegions> {
        self.unit_regions.as_deref()
    }

    /// Mutable access to the owned unit spatial regions.
    #[inline]
    pub fn unit_regions_mut(&mut self) -> Option<&mut crate::combat::regions::EeCombatUnitRegions> {
        self.unit_regions.as_deref_mut()
    }

    /// Allocates a fresh unit regions table of `side * side` regions of `size` tiles, dropping any previous table.
    #[inline]
    pub fn init_unit_regions(&mut self, side: u32, size: i32) {
        self.standalone_influence = None;
        self.unit_regions = Some(Box::new(crate::combat::regions::EeCombatUnitRegions::new(side, size)));
        self.unit_regions_made += 1;
    }

    /// Drops the owned unit spatial regions table, if any.
    #[inline]
    pub fn clear_unit_regions(&mut self) {
        self.standalone_influence = None;
        self.unit_regions = None;
    }

    /// Which region table the map has now (`None` without one).
    #[inline]
    pub fn unit_regions_id(&self) -> Option<UnitRegionsId> {
        self.unit_regions.as_ref()?;
        Some(UnitRegionsId { map: self.key, made: self.unit_regions_made })
    }

    /// The renderer's effect region table for this map (none before the map's regions are made).
    #[inline]
    pub fn effect_regions(&self) -> Option<EffectRegionsId> {
        self.effect_regions
    }

    #[inline]
    pub fn set_effect_regions(&mut self, regions: Option<EffectRegionsId>) {
        self.effect_regions = regions;
    }

    /// The live highlights in drawing order, without the expired ones.
    pub fn colored_rectangle_snapshot(&self) -> Vec<EeMapColoredRectangle> {
        self.colored_rectangles.iter().rev().filter(|rectangle| rectangle.mOpacity != 0.0).copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playable_edges_follow_the_diamond() {
        use crate::terrain::ground::is_edge_tile;
        let mut map = Map::new(1.);
        map.configure_dimensions(7, 5, 3);
        map.terrain.create_flat_mesh(7, 5);
        assert_eq!(map.size(), 12);
        assert_eq!(map.player_count(), 3);
        assert_eq!(map.rts.mL195614, 7);
        assert_eq!(map.terrain.edges(), [map.rts.mL195608, map.rts.mL195610, map.rts.mL19560C, map.rts.mL195610]);
        for (x, y) in [(2, 2), (9, 9), (1, 6), (6, 1)] {
            assert!(is_edge_tile(&map.rts, x, y));
        }
        assert!(!is_edge_tile(&map.rts, 5, 5));
        assert!(!is_edge_tile(&map.rts, 6, 6));
    }

    #[test]
    fn map_dimensions_preserve_native_arithmetic_for_degenerate_inputs() {
        let mut map = Map::new(1.);
        map.configure_dimensions(-1, 0, 0);
        assert_eq!((map.rts.mSize, map.rts.mL195608, map.rts.mL19560C), (-1, -1, -3));
        assert_eq!((map.rts.mL195614, map.rts.mL195610), (-1, 0));
    }

    #[test]
    fn snapshots_draw_the_latest_highlight_first_and_skip_expired_ones() {
        let mut map = Map::default();
        let rect = |opacity| EeMapColoredRectangle { mOpacity: opacity, ..Default::default() };
        map.colored_rectangles.extend([rect(0.5), rect(0.0), rect(1.0)]);
        let expected = [rect(1.0), rect(0.5)];
        assert_eq!(map.colored_rectangle_snapshot(), expected);
        assert_eq!(map.colored_rectangle_snapshot(), expected);
    }

    #[test]
    fn tile_unit_list_preserves_h5_prepend_order() {
        let mut t = Tile::with_visibility_words(2);
        assert!(t.is_units_empty());

        t.add_unit_raw(UnitHandle::fixture(10));
        t.add_unit_raw(UnitHandle::fixture(20));
        t.add_unit_raw(UnitHandle::fixture(30));
        assert_eq!(t.units(), [30, 20, 10].map(UnitHandle::fixture));
        assert!(t.has_unit(UnitHandle::fixture(20)));
        assert!(!t.has_unit(UnitHandle::fixture(99)));

        assert!(t.remove_unit_raw(UnitHandle::fixture(20)));
        assert_eq!(t.units(), [30, 10].map(UnitHandle::fixture));

        t.set_unit_at(1, UnitHandle::fixture(100));
        assert_eq!(t.units(), [30, 100].map(UnitHandle::fixture));

        assert_eq!(t.take_units(), [30, 100].map(UnitHandle::fixture));
        assert!(t.is_units_empty());
    }

    #[test]
    fn tile_walk_survives_mutations_and_nested_walks() {
        let mut tile = Tile::default();
        tile.add_unit_raw(UnitHandle::fixture(4));
        tile.add_unit_raw(UnitHandle::fixture(7));
        let outer = tile.unit_snapshot();
        tile.remove_unit_raw(UnitHandle::fixture(7));
        tile.add_unit_raw(UnitHandle::fixture(8));
        for _ in 0..4097 {
            assert_eq!(tile.unit_snapshot(), [8, 4].map(UnitHandle::fixture));
        }
        assert_eq!(tile.take_units(), [8, 4].map(UnitHandle::fixture));
        assert!(tile.unit_snapshot().is_empty());
        assert_eq!(outer, [7, 4].map(UnitHandle::fixture));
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
        use crate::ids::DoppelgangerId as D;
        let (a, b, c) = (D::from_parts(0, 1), D::from_parts(1, 1), D::from_parts(2, 1));
        let mut t = Tile::default();
        t.add_doppelganger(a);
        t.add_doppelganger(b);
        t.add_doppelganger(c);
        assert_eq!(t.doppelgangers(), &[a, b, c]);
        t.remove_doppelganger(b);
        assert_eq!(t.doppelgangers(), &[a, c]);
        t.remove_doppelganger_at(0);
        assert_eq!(t.doppelgangers(), &[c]);
    }

    #[test]
    fn map_reserve_grid_and_handle_lookup() {
        let mut m = Map::new(1.0);
        crate::World::new().name_map(&mut m);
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

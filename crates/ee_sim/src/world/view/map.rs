//! The views of the map and its tiles.

use super::*;

/// The map (`Map`; its handle is the one the `World` gave it).
#[derive(Clone, Copy)]
pub struct MapView<'t> {
    pub(super) map: &'t crate::world::map::Map,
}

impl<'t> MapView<'t> {
    /// The view of a borrowed [`Map`](crate::world::map::Map).
    pub fn from_map(map: &'t crate::world::map::Map) -> Self {
        MapView { map }
    }
    /// Safe view of `world`'s active [`Map`](crate::world::map::Map).
    pub fn from_world(world: &'t crate::World) -> Option<Self> {
        world.map().map(Self::from_map)
    }
    /// Safe view of `world`'s active [`Map`](crate::world::map::Map) if its handle matches `handle`.
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<MapHandle>) -> Option<Self> {
        let key = handle.key()?;
        world.map().filter(|m| m.key() == Some(key)).map(Self::from_map)
    }
    /// Underlying [`Map`](crate::world::map::Map) reference.
    pub fn as_map(&self) -> &'t crate::world::map::Map {
        self.map
    }
    pub fn key(&self) -> Option<crate::ids::MapHandle> {
        self.map.key()
    }
    /// The engine half's record (`EeUnitsRtsMapFields`, the original's RTSMap)
    pub fn rts(&self) -> Record<'t, EeUnitsRtsMapFields> {
        Record::from_ref(&self.map.rts)
    }
    /// `EEMap`'s record (`EeUnitsMapFields`)
    pub fn fields(&self) -> Record<'t, EeUnitsMapFields> {
        Record::from_ref(&self.map.fields)
    }
    /// `size` (tiles per side)
    pub fn size(&self) -> i64 {
        self.map.size()
    }
    /// `u19561c`: the player count the tiles' visibility words are for
    pub fn player_count(&self) -> u64 {
        self.map.player_count()
    }
    /// Safe shared reference to the map's unit regions for `'t` (`None` before the map has them).
    pub fn unit_regions_ref(&self) -> Option<&'t crate::combat::regions::EeCombatUnitRegions> {
        self.map.unit_regions_ref()
    }
    /// The visibility words per tile (two players a word)
    pub fn visibility_words(&self) -> usize {
        self.map.words_per_tile()
    }
    /// Static objects between two trees on the same diagonal omit their shadow.
    pub fn object_shadow(&self, world: &crate::World, x: i64, y: i64) -> bool {
        !tile_has_tree(world, self.tile(x - 1, y - 1)) || !tile_has_tree(world, self.tile(x + 1, y + 1))
    }
    /// `GetTile(x, y)`: None off the map (the unsigned compare) or where the map has no tile
    pub fn tile(&self, x: i64, y: i64) -> Option<TileView<'t>> {
        self.map.tile(x, y).map(TileView::from_tile)
    }
}

/// `GetTileHasTree`: whether a unit on the tile (none off the map) is of a tree class.
pub fn tile_has_tree(world: &crate::World, tile: Option<TileView<'_>>) -> bool {
    let mut result = false;
    if let Some(tile) = tile {
        for unit in tile.units_in(world) {
            if result {
                break;
            }
            // a node of no unit: the C++ would read through NULL; the game's nodes always hold a unit
            result = unit.and_then(|u| u.class_in(world)).is_some_and(|c| c.tree());
        }
    }
    result
}

/// A map tile (`Tile`; its handle names the map and the tile's index in it).
#[derive(Clone, Copy)]
pub struct TileView<'t> {
    pub(super) tile: &'t crate::world::map::Tile,
}

impl<'t> TileView<'t> {
    /// The view of a borrowed [`Tile`](crate::world::map::Tile).
    pub fn from_tile(tile: &'t crate::world::map::Tile) -> Self {
        TileView { tile }
    }
    /// Safe view of a tile in `world`'s map at `pos`.
    pub fn from_world(world: &'t crate::World, pos: crate::ids::TilePos) -> Option<Self> {
        world.map()?.tile_at_pos(pos).map(Self::from_tile)
    }
    /// Safe view of a tile in `world`'s map by its handle (`None` for 0 or an unknown handle).
    pub fn from_world_handle(world: &'t crate::World, handle: impl HandleKey<TileHandle>) -> Option<Self> {
        let map = world.map()?;
        let idx = map.array_index_of_handle(handle)?;
        map.tile_by_array_index(idx as usize).map(Self::from_tile)
    }
    /// Underlying [`Tile`](crate::world::map::Tile) reference.
    pub fn as_tile(&self) -> &'t crate::world::map::Tile {
        self.tile
    }
    pub fn key(&self) -> Option<TileHandle> {
        self.tile.key()
    }
    /// `terrain_type`
    pub fn terrain_type(&self) -> TerrainType {
        self.tile.terrain_type()
    }
    /// `height`
    pub fn height(&self) -> f32 {
        self.tile.height()
    }
    /// `mAIValue`
    pub fn ai_value(&self) -> i8 {
        self.tile.ai_value()
    }
    /// `mVisibility[word]`, None while the tile has no words.
    pub fn visibility_word(&self, word: usize) -> Option<u32> {
        self.tile.visibility_word(word)
    }
    /// `mVisibility != NULL` (the tile has allocated visibility words).
    pub fn has_visibility(&self) -> bool {
        self.tile.has_visibility()
    }
    /// `GetVisibility(player)`: the player's count in its 16-bit half of the word, as the C++ masks it (0xff); 0
    /// while the tile has no words.
    pub fn visibility(&self, player: usize) -> u32 {
        self.tile.visibility(player)
    }
    /// The units on the tile resolved against `world` without re-entering the global world lock.
    pub fn units_in(&self, world: &'t crate::World) -> impl Iterator<Item = Option<UnitView<'t>>> + 't {
        self.tile.units().iter().copied().map(move |unit| UnitView::from_world_handle(world, unit))
    }
}

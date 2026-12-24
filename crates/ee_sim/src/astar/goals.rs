//! Continent, hill and choke point flood goals read tile facts through `View`
//! and update their own fill state. The search ends when the open list is empty.
//! Costs and estimates are constant, with no step limit or node reopening.

use crate::astar::kinds::ContinentCategory;
use crate::game_ids::TerrainType;

/// The view queries the flood goals make (`ee/EEAIAStarView.h`).
pub trait View {
    fn has_tile(&mut self, x: i32, y: i32) -> bool;
    fn terrain(&mut self, x: i32, y: i32) -> TerrainType;
    fn is_edge(&mut self, x: i32, y: i32) -> bool;
    fn height_level(&mut self, x: i32, y: i32) -> i32;
    fn continent_id(&mut self, x: i32, y: i32) -> u16;
    /// `IsChokeTile(index)`: a flagged tile that is not an area tile, and its area serial
    fn choke_tile(&mut self, index: i32) -> Option<u32>;
}

/// `EEAIAStarContinentGoal`'s fill state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarContinentFill {
    /// `kind` (`None` until the first tile picks it)
    pub kind: Option<ContinentCategory>,
    /// `mTileCount`
    pub tile_count: i32,
}

/// 0x41575c: whether the fill takes the tile (land, deep water, space, cliff or map edge; the first tile picks the
/// kind), counting it; map edge tiles join only map edge continents.
pub fn continent_accept<V: View + ?Sized>(fill: &mut EeAStarContinentFill, view: &mut V, x: i32, y: i32) -> bool {
    if !view.has_tile(x, y) {
        return false;
    }
    let terrain = view.terrain(x, y);
    let matched = match fill.kind {
        Some(ContinentCategory::Land) => {
            terrain != TerrainType::DEEP_WATER && terrain != TerrainType::CLIFF && terrain != TerrainType::SPACE
        }
        Some(ContinentCategory::Water) => terrain == TerrainType::DEEP_WATER,
        Some(ContinentCategory::Space) => terrain == TerrainType::SPACE,
        Some(ContinentCategory::Cliff) => terrain == TerrainType::CLIFF,
        Some(ContinentCategory::MapEdge) => view.is_edge(x, y),
        None => {
            fill.kind = match terrain {
                TerrainType::DEEP_WATER => Some(ContinentCategory::Water),
                TerrainType::CLIFF => Some(ContinentCategory::Cliff),
                TerrainType::SPACE => Some(ContinentCategory::Space),
                _ => Some(ContinentCategory::Land),
            };
            if view.is_edge(x, y) {
                fill.kind = Some(ContinentCategory::MapEdge);
            }
            true
        }
    };
    if matched && view.is_edge(x, y) == (fill.kind == Some(ContinentCategory::MapEdge)) {
        fill.tile_count = fill.tile_count.wrapping_add(1);
        return true;
    }
    false
}

/// `EEAIAStarHillGoal`'s fill state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarHillFill {
    /// `mContinentID` (the first tile's; 0 between hills)
    pub continent_id: u16,
    /// `mTileCount`
    pub tile_count: i32,
    /// `mLevelSum`
    pub level_sum: i32,
}

/// 0x416db8: whether the fill takes the tile: not cliff, height level 4 or more, on the hill's continent (the first
/// tile picks it); counts the tile and adds its level to the sum.
pub fn hill_accept<V: View + ?Sized>(fill: &mut EeAStarHillFill, view: &mut V, x: i32, y: i32) -> bool {
    if !view.has_tile(x, y) {
        return false;
    }
    let level = view.height_level(x, y);
    let mut result = false;
    if view.terrain(x, y) != TerrainType::CLIFF && level >= 4 {
        if fill.continent_id != 0 {
            result = view.continent_id(x, y) == fill.continent_id;
        } else {
            fill.continent_id = view.continent_id(x, y);
            result = true;
        }
        if result {
            fill.tile_count = fill.tile_count.wrapping_add(1);
            fill.level_sum = fill.level_sum.wrapping_add(level);
        }
    }
    result
}

/// `EEAIAStarChokePointGoal`'s fill state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarChokeFill {
    /// `mWidth`, `height` (the map's size: `Attach`)
    pub width: i32,
    pub height: i32,
    /// `mTileCount`
    pub tile_count: i32,
}

/// 0x410fcc: whether the fill takes the tile (marked by the terrain pass and not an area tile), counting it; the
/// tile's area serial, which the caller appends to `mAreaSerials`.
pub fn choke_accept<V: View + ?Sized>(fill: &mut EeAStarChokeFill, view: &mut V, x: i32, y: i32) -> Option<u32> {
    if x >= 0 && x < fill.width && y >= 0 && y < fill.height {
        if let Some(serial) = view.choke_tile(fill.width.wrapping_mul(x).wrapping_add(y)) {
            fill.tile_count = fill.tile_count.wrapping_add(1);
            return Some(serial);
        }
    }
    None
}

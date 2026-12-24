//! The continent manager's tile classification (`EEAIGetTileKind`, 0x41ed2c) and a tile's wall id (`EEAIGetTileWallID`,
//! 0x41eea9), line by line, over what the caller reads of the tile: its continent's category, its terrain, its AI value
//! (`GetTileFlag`) and its units in the tile's list order.
//!
//! Part of the deterministic game (RUST_PLAN 2.1): no arithmetic, the C++'s tests in order; the unit records are
//! pure member reads, so reading every unit up front (the C++ stops at the first hit) answers the same.

use crate::astar::kinds::{ContinentCategory, TileKind};
use crate::game_ids::TerrainType;

/// One unit of a tile's list as the classification reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTileUnit {
    /// the class's resource type is wood
    pub wood: bool,
    /// `resource_amount > 0`
    pub has_amount: bool,
    /// the class's `blocks_tile`
    pub blocks: bool,
    /// the class's category is the gate's
    pub gate: bool,
    /// the class's `is_wall`
    pub wall: bool,
    /// `IsFoundation()`
    pub foundation: bool,
    /// `hit_points > 0`
    pub alive: bool,
    /// a dock or navy yard (`CreatePathAreaKind`'s water body test)
    pub dock: bool,
    /// a space dock, space turret or orbital space station (its space region test)
    pub space_dock: bool,
    /// `unit_id`
    pub id: i32,
}

/// 0x29ced `EEAIHasResourceUnit`, as a test: a wood unit on a tile not of deep water.
pub fn has_resource_unit(terrain: TerrainType, units: &[EeTileUnit]) -> bool {
    terrain != TerrainType::DEEP_WATER && units.iter().any(|u| u.wood)
}

/// 0x41ed2c `EEAIGetTileKind` of a map tile: `category` its continent's, `terrain` its type, `flag` its AI value,
/// `units` its unit list. (Off the map, no kind, is the caller's test.)
pub fn tile_kind(
    category: Option<ContinentCategory>,
    terrain: TerrainType,
    flag: i32,
    units: &[EeTileUnit],
) -> Option<TileKind> {
    let by_flag = |shore: TileKind, near: TileKind, flat: TileKind| {
        if flag < 0 {
            shore
        } else if flag > 0 {
            near
        } else {
            flat
        }
    };
    Some(match category? {
        ContinentCategory::Land => {
            let mut result = if terrain == TerrainType::SHALLOW_WATER {
                by_flag(TileKind::ShallowsShore, TileKind::ShallowsNearShore, TileKind::Shallows)
            } else {
                TileKind::Land
            };
            if has_resource_unit(terrain, units) {
                if units.iter().any(|u| u.wood && u.has_amount) {
                    result = TileKind::Forest;
                }
            } else if let Some(u) = units
                .iter()
                .find(|u| !((!u.blocks && !u.gate) || u.foundation || !u.alive || (u.wood && !u.has_amount)))
            {
                result = if u.gate {
                    TileKind::Gate
                } else if u.wall {
                    TileKind::Wall
                } else {
                    TileKind::UnitObstacle
                };
            }
            result
        }
        ContinentCategory::Water => by_flag(TileKind::Shore, TileKind::NearShore, TileKind::Water),
        ContinentCategory::Space => by_flag(TileKind::Shore, TileKind::NearShore, TileKind::Space),
        ContinentCategory::MapEdge => TileKind::MapEdge,
        ContinentCategory::Cliff => TileKind::Cliff,
    })
}

/// 0x41eea9 `EEAIGetTileWallID` of a map tile: the id of its first live, finished blocking unit or gate (wood only
/// while not used up), -1 if none.
pub fn tile_wall_id(units: &[EeTileUnit]) -> i32 {
    units
        .iter()
        .find(|u| (u.blocks || u.gate) && !u.foundation && u.alive && (!u.wood || u.has_amount))
        .map_or(-1, |u| u.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit() -> EeTileUnit {
        EeTileUnit { alive: true, id: 7, ..Default::default() }
    }

    #[test]
    fn categories_and_flags() {
        assert_eq!(tile_kind(Some(ContinentCategory::Water), TerrainType::DEEP_WATER, -3, &[]), Some(TileKind::Shore));
        assert_eq!(
            tile_kind(Some(ContinentCategory::Water), TerrainType::DEEP_WATER, 5, &[]),
            Some(TileKind::NearShore)
        );
        assert_eq!(tile_kind(Some(ContinentCategory::Water), TerrainType::DEEP_WATER, 0, &[]), Some(TileKind::Water));
        assert_eq!(tile_kind(Some(ContinentCategory::Space), TerrainType::SPACE, 0, &[]), Some(TileKind::Space));
        assert_eq!(tile_kind(Some(ContinentCategory::Space), TerrainType::SPACE, -1, &[]), Some(TileKind::Shore));
        assert_eq!(
            tile_kind(Some(ContinentCategory::MapEdge), TerrainType::LAND, 0, &[unit()]),
            Some(TileKind::MapEdge)
        );
        assert_eq!(tile_kind(Some(ContinentCategory::Cliff), TerrainType::CLIFF, 0, &[]), Some(TileKind::Cliff));
        assert_eq!(tile_kind(None, TerrainType::LAND, 0, &[]), None);
        assert_eq!(tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 9, &[]), Some(TileKind::Land));
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::SHALLOW_WATER, -1, &[]),
            Some(TileKind::ShallowsShore)
        );
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::SHALLOW_WATER, 1, &[]),
            Some(TileKind::ShallowsNearShore)
        );
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::SHALLOW_WATER, 0, &[]),
            Some(TileKind::Shallows)
        );
    }

    #[test]
    fn land_units() {
        let tree = EeTileUnit { wood: true, has_amount: true, blocks: true, ..unit() };
        let stump = EeTileUnit { has_amount: false, ..tree };
        let wall = EeTileUnit { blocks: true, wall: true, id: 9, ..unit() };
        let gate = EeTileUnit { gate: true, id: 11, ..unit() };
        // a live tree makes forest; a used-up one leaves the terrain's kind and hides the walls behind it
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 0, &[stump, tree]),
            Some(TileKind::Forest)
        );
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 0, &[stump, wall]),
            Some(TileKind::Land)
        );
        // on deep water a wood unit is no resource: the blocker test runs and skips the stump
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::DEEP_WATER, 0, &[stump, wall]),
            Some(TileKind::Wall)
        );
        assert_eq!(tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 0, &[gate, wall]), Some(TileKind::Gate));
        let block = EeTileUnit { blocks: true, ..unit() };
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::SHALLOW_WATER, 1, &[block]),
            Some(TileKind::UnitObstacle)
        );
        // foundations, dead units and non-blockers are skipped
        let skipped = [
            EeTileUnit { foundation: true, ..wall },
            EeTileUnit { alive: false, ..wall },
            EeTileUnit { blocks: false, ..wall },
        ];
        assert_eq!(tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 0, &skipped), Some(TileKind::Land));
        assert_eq!(
            tile_kind(Some(ContinentCategory::Land), TerrainType::LAND, 0, &[skipped[0], skipped[1], skipped[2], gate]),
            Some(TileKind::Gate)
        );
    }

    #[test]
    fn wall_ids() {
        let wall = EeTileUnit { blocks: true, id: 3, ..unit() };
        let tree = EeTileUnit { wood: true, has_amount: true, blocks: true, id: 4, ..unit() };
        let stump = EeTileUnit { has_amount: false, id: 5, ..tree };
        assert_eq!(tile_wall_id(&[]), -1);
        assert_eq!(tile_wall_id(&[EeTileUnit { foundation: true, ..wall }, stump, tree, wall]), 4);
        assert_eq!(tile_wall_id(&[EeTileUnit { alive: false, ..wall }, unit()]), -1);
        assert_eq!(tile_wall_id(&[EeTileUnit { gate: true, id: 8, ..unit() }]), 8);
    }
}

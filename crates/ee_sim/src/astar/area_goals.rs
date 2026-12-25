//! Path area and sector flood goals read tiles through `AreaView` and update
//! the fill state. The machine consumes the corner flag and stale sector tile.

// the C++'s shape (its nested tests and late results) is kept line by line
#![allow(clippy::collapsible_if, clippy::collapsible_match, clippy::needless_late_init)]

use crate::astar::cm_query::PathRegion;
use crate::astar::continent_grid::TilePoint;
use crate::astar::flood::EeAStarFlood;
use crate::astar::kinds::{ContinentCategory, ForestKind, TileKind};
use crate::astar::modifiers::ModView;
use crate::astar::storage::AStarRect;
use crate::game_ids::TerrainType;
use crate::ids::{PlayerId, SavedUnitId};
use std::sync::Arc;

/// A continent at a tile (`EEAIAStarContinentInfo`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarContinentInfo {
    pub id: u16,
    pub category: Option<ContinentCategory>,
}

/// A path area at a tile or by id (`EEAIAStarPathAreaInfo`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarPathAreaInfo {
    pub found: bool,
    pub id: u16,
    pub continent_id: u16,
    pub kind: Option<TileKind>,
}

/// The first blocking unit of a tile (`EEAIAStarBlocker`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeAStarBlocker {
    /// A blocker can be present before it has a saved number.
    pub unit_id: Option<SavedUnitId>,
    pub player_id: PlayerId,
    pub is_gate: bool,
    pub is_wall: bool,
}

impl EeAStarBlocker {
    fn kind(self) -> TileKind {
        if self.is_gate {
            TileKind::Gate
        } else if self.is_wall {
            TileKind::Wall
        } else {
            TileKind::UnitObstacle
        }
    }
}

fn blocking_unit(blocker: Option<EeAStarBlocker>) -> Option<SavedUnitId> {
    blocker.and_then(|b| b.unit_id)
}

fn blocking_player(blocker: Option<EeAStarBlocker>) -> PlayerId {
    blocker.map_or(PlayerId::GAIA, |b| b.player_id)
}

/// The area fills' view queries (`ee/EEAIAStarView.h`).
pub trait AreaView: ModView {
    fn has_units(&mut self, x: i32, y: i32) -> bool;
    fn continent_at(&mut self, x: i32, y: i32) -> EeAStarContinentInfo;
    fn tile_value(&mut self, x: i32, y: i32) -> i32;
    fn path_area_at(&mut self, x: i32, y: i32) -> EeAStarPathAreaInfo;
    fn path_area(&mut self, id: u16) -> EeAStarPathAreaInfo;
    /// the path area fill's id grid (`storage`: that fill's `EEAIAStarPathAreaStorage`)
    fn stored_path_area_id(&mut self, storage: Option<&EeAStarFlood>, x: i32, y: i32) -> u16;
    /// `EEAIHasResourceUnit`: 0, or the resource kind 1..3
    fn resource_kind(&mut self, x: i32, y: i32) -> Option<ForestKind>;
    fn has_blocker(&mut self, x: i32, y: i32) -> bool;
    fn first_blocker_id(&mut self, x: i32, y: i32) -> Option<SavedUnitId>;
    fn first_blocker(&mut self, x: i32, y: i32) -> Option<EeAStarBlocker>;
    fn first_obstacle_id(&mut self, x: i32, y: i32) -> Option<SavedUnitId>;
    fn own_wall_first(&mut self, x: i32, y: i32, player_id: PlayerId) -> bool;
    fn area_gate_owner(&mut self, x: i32, y: i32, player_id: PlayerId) -> Option<SavedUnitId>;
    fn sector_gate_owner(&mut self, x: i32, y: i32, player_id: PlayerId) -> Option<SavedUnitId>;
    fn live_dock(&mut self, x: i32, y: i32) -> bool;
    fn live_space_dock(&mut self, x: i32, y: i32) -> bool;
}

fn count_resource(resources: &mut [i32; 3], kind: ForestKind) {
    let count = kind.count_mut(resources);
    *count = count.wrapping_add(1);
}

/// The shore kinds of a tile value: below 0 `shore`, above 0 `near`, else `flat`.
fn by_value(value: i32, shore: TileKind, near: TileKind, flat: TileKind) -> TileKind {
    if value < 0 {
        shore
    } else if value > 0 {
        near
    } else {
        flat
    }
}

/// `EEAIAStarPathAreaGoal`'s fill state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeAStarPathAreaFill {
    /// `mode`: the region of a kind pass, `None` in the path area pass
    pub mode: Option<PathRegion>,
    /// `mContinentID`, `mContinentKind` (the first tile's continent; 0 between areas)
    pub continent_id: u16,
    pub continent_kind: Option<ContinentCategory>,
    /// `kind`
    pub kind: Option<TileKind>,
    /// The first tile's blocking unit and player.
    pub blocker: Option<EeAStarBlocker>,
    /// `mTileCount`
    pub tile_count: i32,
    /// `mResources1..3`
    pub resources: [i32; 3],
    /// `mForestID`, `mNextForestID`
    pub forest_id: u16,
    pub next_forest_id: u16,
    /// `mTileBounds`
    pub tile_bounds: AStarRect,
    /// out: the machine's `mCheckCorners` as the fill left it (-1: not written)
    pub check_corners: i32,
}

/// 0x4176c7 (`ClassifyTile`): whether a kind pass takes the tile; no kind (`*kind`) picks the kind from the first tile.
/// Water and space tiles under units pass only for working docks and space docks.
pub fn path_area_classify<V: AreaView + ?Sized>(
    fill: &EeAStarPathAreaFill,
    view: &mut V,
    x: i32,
    y: i32,
    kind: &mut Option<ContinentCategory>,
    shallows_are_water: bool,
) -> bool {
    let terrain = view.terrain(x, y);
    match *kind {
        None => {
            let picked = match terrain {
                TerrainType::DEEP_WATER => {
                    if fill.mode != Some(PathRegion::Surface) {
                        ContinentCategory::Water
                    } else {
                        ContinentCategory::Land
                    }
                }
                TerrainType::CLIFF => ContinentCategory::Cliff,
                TerrainType::SHALLOW_WATER => {
                    if fill.mode != Some(PathRegion::Surface) && shallows_are_water {
                        ContinentCategory::Water
                    } else {
                        ContinentCategory::Land
                    }
                }
                TerrainType::SPACE => ContinentCategory::Space,
                _ => ContinentCategory::Land,
            };
            *kind = Some(if view.is_edge(x, y) { ContinentCategory::MapEdge } else { picked });
            true
        }
        Some(ContinentCategory::Land) => {
            if fill.mode == Some(PathRegion::Surface) {
                terrain != TerrainType::SPACE && !view.is_edge(x, y)
            } else if terrain != TerrainType::DEEP_WATER
                && terrain != TerrainType::CLIFF
                && terrain != TerrainType::SPACE
                && !view.is_edge(x, y)
            {
                view.resource_kind(x, y).is_none()
            } else {
                false
            }
        }
        Some(ContinentCategory::Water) => {
            if (terrain == TerrainType::DEEP_WATER || terrain == TerrainType::SHALLOW_WATER) && !view.is_edge(x, y) {
                let mut result = true;
                if terrain == TerrainType::SHALLOW_WATER && view.has_units(x, y) {
                    let area = view.path_area_at(x, y);
                    if area.found {
                        result = match area.kind {
                            Some(TileKind::Water) => true,
                            Some(TileKind::UnitObstacle) => view.live_dock(x, y),
                            kind => kind.is_some_and(TileKind::is_shallows_or_shore),
                        };
                    }
                }
                result
            } else {
                false
            }
        }
        Some(ContinentCategory::Cliff) => terrain == TerrainType::CLIFF && !view.is_edge(x, y),
        Some(ContinentCategory::Space) => {
            if terrain == TerrainType::SPACE && !view.is_edge(x, y) {
                let mut result = true;
                if view.has_units(x, y) {
                    let area = view.path_area_at(x, y);
                    if area.found {
                        if area.kind != Some(TileKind::UnitObstacle) {
                            if area.kind != Some(TileKind::Space) {
                                result = false;
                            }
                        } else {
                            result = view.live_space_dock(x, y);
                        }
                    }
                }
                result
            } else {
                false
            }
        }
        Some(ContinentCategory::MapEdge) => view.is_edge(x, y),
    }
}

/// 0x417bcb (`EEAIAStarPathAreaGoal::AcceptTile`): whether the fill takes the tile into the current area, counting it
/// and growing the bounds. In the path area pass the first tile fixes the continent and the kind and later tiles must
/// match them; the area's tiles are all on or all off the map edge as its continent is a map edge one. In a kind pass
/// `path_area_classify` decides.
pub fn path_area_accept<V: AreaView + ?Sized>(fill: &mut EeAStarPathAreaFill, view: &mut V, x: i32, y: i32) -> bool {
    fill.check_corners = -1;
    let mut result = false;
    if !view.has_tile(x, y) {
        return false;
    }
    if fill.mode.is_none() {
        let continent = view.continent_at(x, y);
        let terrain = view.terrain(x, y);
        if fill.continent_id != 0 {
            if fill.continent_kind == continent.category && fill.continent_id == continent.id {
                // land and the shallows: no resource, then no blocker
                let open = |view: &mut V| view.resource_kind(x, y).is_none() && !view.has_blocker(x, y);
                match fill.kind {
                    Some(TileKind::Land) => {
                        if terrain != TerrainType::SHALLOW_WATER && terrain != TerrainType::SPACE {
                            result = open(view);
                        }
                    }
                    Some(TileKind::Water) => result = terrain == TerrainType::DEEP_WATER && view.tile_value(x, y) == 0,
                    Some(TileKind::Space) => result = terrain == TerrainType::SPACE && view.tile_value(x, y) == 0,
                    Some(TileKind::Cliff) => result = terrain == TerrainType::CLIFF,
                    Some(TileKind::Forest) => {
                        if let Some(resource) = view.resource_kind(x, y) {
                            result = true;
                            count_resource(&mut fill.resources, resource);
                        }
                    }
                    Some(TileKind::GaiaObstacle) => {
                        if view.resource_kind(x, y).is_none() {
                            result = view.first_blocker_id(x, y) == blocking_unit(fill.blocker);
                        }
                    }
                    Some(TileKind::MapEdge) => result = true,
                    Some(TileKind::Shallows) => {
                        if terrain == TerrainType::SHALLOW_WATER && view.tile_value(x, y) == 0 {
                            result = open(view);
                        }
                    }
                    Some(TileKind::ShallowsShore) => {
                        if terrain == TerrainType::SHALLOW_WATER && view.tile_value(x, y) < 0 {
                            result = open(view);
                        }
                    }
                    Some(TileKind::ShallowsNearShore) => {
                        if terrain == TerrainType::SHALLOW_WATER && view.tile_value(x, y) > 0 {
                            result = open(view);
                        }
                    }
                    Some(TileKind::Shore) => {
                        result = (terrain == TerrainType::DEEP_WATER || terrain == TerrainType::SPACE)
                            && view.tile_value(x, y) < 0
                    }
                    Some(TileKind::NearShore) => {
                        result = (terrain == TerrainType::DEEP_WATER || terrain == TerrainType::SPACE)
                            && view.tile_value(x, y) > 0
                    }
                    Some(TileKind::UnitObstacle) => {
                        if view.resource_kind(x, y).is_none() {
                            result = view.first_obstacle_id(x, y) == blocking_unit(fill.blocker);
                        }
                    }
                    Some(TileKind::Wall) => {
                        if view.resource_kind(x, y).is_none() {
                            result = view.own_wall_first(x, y, blocking_player(fill.blocker));
                        }
                    }
                    Some(TileKind::Gate) => {
                        if view.resource_kind(x, y).is_none() {
                            result = view.area_gate_owner(x, y, blocking_player(fill.blocker))
                                == blocking_unit(fill.blocker);
                        }
                    }
                    _ => {}
                }
            }
        } else {
            fill.check_corners = 1;
            fill.tile_bounds = AStarRect::at(TilePoint::new(x, y));
            fill.continent_id = continent.id;
            fill.continent_kind = continent.category;
            match fill.continent_kind {
                Some(ContinentCategory::Land) => {
                    fill.kind = Some(if terrain == TerrainType::SHALLOW_WATER {
                        by_value(
                            view.tile_value(x, y),
                            TileKind::ShallowsShore,
                            TileKind::ShallowsNearShore,
                            TileKind::Shallows,
                        )
                    } else {
                        TileKind::Land
                    });
                    if let Some(resource) = view.resource_kind(x, y) {
                        fill.forest_id = fill.next_forest_id;
                        fill.kind = Some(TileKind::Forest);
                        fill.check_corners = 0;
                        count_resource(&mut fill.resources, resource);
                    } else {
                        if let Some(blocker) = view.first_blocker(x, y) {
                            fill.blocker = Some(blocker);
                            fill.kind = Some(blocker.kind());
                            fill.check_corners = 0;
                        }
                    }
                }
                Some(ContinentCategory::Water) => {
                    fill.kind =
                        Some(by_value(view.tile_value(x, y), TileKind::Shore, TileKind::NearShore, TileKind::Water))
                }
                Some(ContinentCategory::Space) => {
                    fill.kind =
                        Some(by_value(view.tile_value(x, y), TileKind::Shore, TileKind::NearShore, TileKind::Space))
                }
                Some(ContinentCategory::MapEdge) => {
                    fill.kind = Some(TileKind::MapEdge);
                    fill.check_corners = 0;
                }
                Some(ContinentCategory::Cliff) => {
                    fill.kind = Some(TileKind::Cliff);
                    fill.check_corners = 0;
                }
                _ => {}
            }
            result = true;
        }
        if result {
            result = view.is_edge(x, y) == (fill.continent_kind == Some(ContinentCategory::MapEdge));
        }
    } else {
        if fill.tile_count == 0 {
            fill.tile_bounds = AStarRect::at(TilePoint::new(x, y));
        }
        let mut kind = fill.continent_kind;
        result = path_area_classify(fill, view, x, y, &mut kind, true);
        fill.continent_kind = kind;
    }
    if result {
        fill.tile_count = fill.tile_count.wrapping_add(1);
        fill.tile_bounds.extend(TilePoint::new(x, y));
    }
    result
}

/// `EEAIAStarPathSectorGoal`'s fill state.
#[derive(Clone)]
pub struct EeAStarPathSectorFill {
    /// `mPathAreaStorage` (the path area fill's storage, whose id grid the fill reads)
    pub path_area_storage: Option<Arc<EeAStarFlood>>,
    /// `mClassifyTiles`
    pub classify_tiles: bool,
    /// `mTileCount`, `mTileBounds`, `mSectorBounds`
    pub tile_count: i32,
    pub tile_bounds: AStarRect,
    pub sector_bounds: AStarRect,
    /// `mPathAreaID`, `mPathAreaKind`, `mContinentID`, `category`, `kind`
    pub path_area_id: u16,
    pub path_area_kind: Option<TileKind>,
    pub continent_id: u16,
    pub category: Option<ContinentCategory>,
    pub kind: Option<TileKind>,
    pub blocker: Option<EeAStarBlocker>,
    pub wa0: u16,
    pub wa2: u16,
    /// out: the machine's `mCheckCorners` as the fill left it (-1: not written)
    pub check_corners: i32,
    /// out: the tile goes to `mStaleTiles` (classified, but not in a path area of the sub-sector's kind)
    pub stale: bool,
}

/// 0x41ae1d (`EEAIAStarPathSectorGoal::ClassifyTile`): the first tile sets the sub-sector's continent and kind from
/// terrain, shore distance and blocking units; later ones must match it inside the sector bounds.
pub fn path_sector_classify<V: AreaView + ?Sized>(
    fill: &mut EeAStarPathSectorFill,
    view: &mut V,
    x: i32,
    y: i32,
) -> bool {
    let terrain = view.terrain(x, y);
    let continent = view.continent_at(x, y);
    if fill.continent_id != 0 {
        if fill.category != continent.category || continent.id != fill.continent_id {
            return false;
        }
        let matched;
        match fill.kind {
            Some(TileKind::Land) => {
                if terrain == TerrainType::SHALLOW_WATER || view.resource_kind(x, y).is_some() {
                    return false;
                }
                matched = !view.has_blocker(x, y);
            }
            Some(TileKind::Water) => {
                if terrain != TerrainType::DEEP_WATER || view.tile_flag(x, y) != 0 {
                    return false;
                }
                matched = true;
            }
            Some(TileKind::Cliff) => {
                if terrain != TerrainType::CLIFF {
                    return false;
                }
                matched = true;
            }
            Some(TileKind::Forest) => matched = view.resource_kind(x, y).is_some(),
            Some(TileKind::GaiaObstacle) => {
                if view.resource_kind(x, y).is_some() {
                    return false;
                }
                matched = view.first_blocker_id(x, y) == blocking_unit(fill.blocker);
            }
            Some(TileKind::MapEdge) => matched = true,
            Some(TileKind::Shallows) | Some(TileKind::ShallowsShore) | Some(TileKind::ShallowsNearShore) => {
                if terrain != TerrainType::SHALLOW_WATER {
                    return false;
                }
                let flag = view.tile_flag(x, y);
                let wrong = match fill.kind {
                    Some(TileKind::Shallows) => flag != 0,
                    Some(TileKind::ShallowsShore) => flag >= 0,
                    _ => flag <= 0,
                };
                if wrong || view.resource_kind(x, y).is_some() {
                    return false;
                }
                matched = !view.has_blocker(x, y);
            }
            Some(TileKind::Shore) | Some(TileKind::NearShore) => {
                if terrain != TerrainType::DEEP_WATER && terrain != TerrainType::SPACE {
                    return false;
                }
                let flag = view.tile_flag(x, y);
                if (fill.kind == Some(TileKind::Shore) && flag >= 0)
                    || (fill.kind == Some(TileKind::NearShore) && flag <= 0)
                {
                    return false;
                }
                matched = true;
            }
            Some(TileKind::UnitObstacle) => {
                if view.resource_kind(x, y).is_some() {
                    return false;
                }
                matched = view.first_obstacle_id(x, y) == blocking_unit(fill.blocker);
            }
            Some(TileKind::Wall) => {
                if view.resource_kind(x, y).is_some() || !view.own_wall_first(x, y, blocking_player(fill.blocker)) {
                    return false;
                }
                matched = true;
            }
            Some(TileKind::Gate) => {
                if view.resource_kind(x, y).is_some() {
                    return false;
                }
                matched = view.sector_gate_owner(x, y, blocking_player(fill.blocker)) == blocking_unit(fill.blocker);
            }
            Some(TileKind::Space) => {
                if terrain != TerrainType::SPACE || view.tile_flag(x, y) != 0 {
                    return false;
                }
                matched = true;
            }
            _ => return false,
        }
        if !matched || !fill.sector_bounds.contains(TilePoint::new(x, y)) {
            return false;
        }
    } else {
        fill.check_corners = 1;
        fill.continent_id = continent.id;
        fill.category = continent.category;
        let area = view.path_area_at(x, y);
        fill.path_area_id = if area.found { area.id } else { 0 };
        match fill.category {
            Some(ContinentCategory::Land) => {
                fill.kind = Some(if terrain == TerrainType::SHALLOW_WATER {
                    by_value(
                        view.tile_flag(x, y),
                        TileKind::ShallowsShore,
                        TileKind::ShallowsNearShore,
                        TileKind::Shallows,
                    )
                } else {
                    TileKind::Land
                });
                if view.resource_kind(x, y).is_some() {
                    fill.wa0 = fill.wa2;
                    fill.kind = Some(TileKind::Forest);
                } else {
                    if let Some(blocker) = view.first_blocker(x, y) {
                        fill.blocker = Some(blocker);
                        fill.kind = Some(blocker.kind());
                        fill.check_corners = 0;
                    }
                }
            }
            Some(ContinentCategory::Water) => {
                fill.kind = Some(by_value(view.tile_flag(x, y), TileKind::Shore, TileKind::NearShore, TileKind::Water))
            }
            Some(ContinentCategory::Space) => {
                fill.kind = Some(by_value(view.tile_flag(x, y), TileKind::Shore, TileKind::NearShore, TileKind::Space))
            }
            Some(ContinentCategory::MapEdge) => {
                fill.kind = Some(TileKind::MapEdge);
                fill.check_corners = 0;
            }
            Some(ContinentCategory::Cliff) => {
                fill.kind = Some(TileKind::Cliff);
                fill.check_corners = 0;
            }
            _ => {}
        }
    }
    if view.is_edge(x, y) != (fill.category == Some(ContinentCategory::MapEdge)) {
        return false;
    }
    let area = view.path_area_at(x, y);
    if !area.found || area.kind != fill.kind {
        fill.stale = true;
    }
    true
}

/// 0x41acbf (`EEAIAStarPathSectorGoal::AcceptTile`): by default the tile must lie in the first tile's path area and
/// the sector's bounds; in classify mode `path_sector_classify` decides. Accepted tiles are counted and grow the bounds.
pub fn path_sector_accept<V: AreaView + ?Sized>(
    fill: &mut EeAStarPathSectorFill,
    view: &mut V,
    x: i32,
    y: i32,
) -> bool {
    fill.check_corners = -1;
    fill.stale = false;
    if !view.has_tile(x, y) {
        return false;
    }
    if fill.tile_count == 0 {
        fill.tile_bounds = AStarRect::at(TilePoint::new(x, y));
    }
    if !fill.classify_tiles {
        if fill.path_area_id != 0 {
            if fill.path_area_id != view.stored_path_area_id(fill.path_area_storage.as_deref(), x, y) {
                return false;
            }
            if !fill.sector_bounds.contains(TilePoint::new(x, y)) {
                return false;
            }
        } else {
            fill.path_area_id = view.stored_path_area_id(fill.path_area_storage.as_deref(), x, y);
            let area = view.path_area(fill.path_area_id);
            fill.continent_id = area.continent_id;
            fill.path_area_kind = area.kind;
            let no_corners = matches!(
                fill.path_area_kind,
                Some(
                    TileKind::Cliff
                        | TileKind::GaiaObstacle
                        | TileKind::MapEdge
                        | TileKind::UnitObstacle
                        | TileKind::Wall
                        | TileKind::Gate
                )
            );
            fill.check_corners = if no_corners { 0 } else { 1 };
        }
    } else if !path_sector_classify(fill, view, x, y) {
        return false;
    }
    fill.tile_count = fill.tile_count.wrapping_add(1);
    fill.tile_bounds.extend(TilePoint::new(x, y));
    true
}

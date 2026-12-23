//! The gather goal's spot search, tile ordering and accessibility test
//! (EEGatherFindSpot, EEGatherTileFarther, EEGatherAccessible).

use crate::ids::{AreaHandle, UnitClassHandle, UnitHandle};
use crate::units::msvc_sort::sort_by;

/// `kAITile*` (ee/EEAIKindIDs.h)
const TILE_LAND: usize = 1;
const TILE_WATER: usize = 2;
const TILE_CLIFF: usize = 3;
const TILE_FOREST: usize = 4;
const TILE_SHALLOWS: usize = 7;
const TILE_SHALLOWS_SHORE: usize = 8;
const TILE_SHALLOWS_NEAR_SHORE: usize = 9;
const TILE_SHORE: usize = 10;
const TILE_NEAR_SHORE: usize = 11;
const TILE_GATE: usize = 0xe;
const TILE_SPACE: usize = 0xf;
/// `kMovementAir`
const MOVEMENT_AIR: u8 = 1;

/// The class's numbers `GetTerrainFlags` reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct TerrainClass {
    pub domains: u8,
    pub water_kind: i64,
    pub can_cross_forest: bool,
    pub unit_type: u32,
}

/// `EEUnitClass::GetTerrainFlags(unit, flags)`'s 17 flags (without `unit`, the class's; `terrain_mask` the unit's stats'
/// `mTerrainMask`). `can` is the class's virtual `CanMoveOnTerrain(unit, terrain)`, asked in the original's order;
/// `gates` whether the gates' unit set holds the class's type.
pub fn terrain_flags(
    c: TerrainClass,
    unit: Option<UnitHandle>,
    terrain_mask: u64,
    can: &mut dyn FnMut(i32) -> bool,
    gates: &mut dyn FnMut(u32) -> bool,
) -> [bool; 17] {
    let mut f = [false; 17];
    if c.domains & MOVEMENT_AIR == 0 {
        let water = can(0xa);
        f[TILE_LAND] = can(0);
        f[TILE_SHALLOWS_SHORE] = water;
        f[TILE_SHALLOWS_NEAR_SHORE] = water;
        f[TILE_SHALLOWS] = water;
        f[TILE_CLIFF] = can(9);
        f[TILE_WATER] = can(1);
        if can(1) {
            f[TILE_SHORE] = c.water_kind != 1 && c.water_kind != 2;
            f[TILE_SHALLOWS_SHORE] = water && c.water_kind != 1 && c.water_kind != 2;
            f[TILE_NEAR_SHORE] = c.water_kind != 2;
            f[TILE_SHALLOWS_NEAR_SHORE] = water && c.water_kind != 2;
        }
        if unit.is_some() {
            f[TILE_FOREST] = (terrain_mask >> 14) & 1 != 0;
        } else if c.can_cross_forest {
            f[TILE_FOREST] = true;
        }
        if gates(c.unit_type) {
            f[TILE_GATE] = true;
        }
    } else {
        f = [true; 17];
    }
    f[TILE_SPACE] = can(0xc);
    f
}

/// Everything needed to try a placement after releasing the map.
pub struct Placement {
    pub tile: [i32; 2],
    pub class: Option<UnitClassHandle>,
    pub height: f32,
}

pub trait SpotMap {
    /// the gatherer's location (x, y) and tile
    fn unit_place(&mut self, unit: UnitHandle) -> ([f32; 2], [i32; 2]);
    /// `GetPathSubSectorAt(resource)`
    fn resource_sub_sector(&mut self, resource: Option<UnitHandle>) -> Option<AreaHandle>;
    /// `GetPathSubSectorAt(x, y)`
    fn sub_sector_at(&mut self, x: i32, y: i32) -> Option<AreaHandle>;
    /// `start->IsNeighbor(other)` (false without a start)
    fn is_neighbor(&mut self, start: Option<AreaHandle>, other: Option<AreaHandle>) -> bool;
    /// the sub sector's `GetKind()`
    fn kind(&mut self, sub: Option<AreaHandle>) -> i64;
    /// the gatherer's class's `GetTerrainFlags(unit)`
    fn terrain_flags(&mut self, unit: UnitHandle) -> [bool; 17];
    fn placement(&mut self, unit: UnitHandle, tile: [i32; 2]) -> Option<Placement>;
}

pub trait SpotWorld {
    type Map<'w>: SpotMap;
    fn read<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R;
    fn resource_tiles(&mut self, resource: Option<UnitHandle>) -> Vec<[i32; 2]>;
    fn place_on_tile(&mut self, unit: UnitHandle, site: &Placement, io: &mut [f32; 3]) -> bool;
}

/// `EEGatherFindSpot`: nearest suitable tile first. Unreachable subsectors
/// are tried last, in the same order in which we encountered them.
pub fn find_spot(w: &mut impl SpotWorld, unit: UnitHandle, resource: Option<UnitHandle>) -> Option<[f32; 3]> {
    let mut tiles = w.resource_tiles(resource);
    let mut origin = None;
    let mut flags = None;
    let mut others = std::collections::VecDeque::new();
    let mut location = [0.; 3];
    // A failed placement can change the map. Resume from the next tile
    // with fresh subsectors, elevations and class. The flags are per search.
    while let Some(site) = w.read(|map| {
        let (unit_tile, start) = *origin.get_or_insert_with(|| {
            let (position, unit_tile) = map.unit_place(unit);
            // The nearest ends last. Keep MSVC's ordering of equal distances.
            let distance = |t: &[i32; 2]| {
                let (x, y) = (t[0] as f32, t[1] as f32);
                (position[0] - x) * (position[0] - x) + (position[1] - y) * (position[1] - y)
            };
            sort_by(&mut tiles, |a, b| distance(a) > distance(b));
            (unit_tile, map.resource_sub_sector(resource))
        });
        while let Some(tile) = tiles.pop() {
            let sub = map.sub_sector_at(tile[0], tile[1]);
            let reachable = sub == start
                || tile == unit_tile
                || (map.is_neighbor(start, sub) && {
                    let f = flags.get_or_insert_with(|| map.terrain_flags(unit));
                    usize::try_from(map.kind(sub)).ok().and_then(|k| f.get(k)).copied().unwrap_or(false)
                });
            if !reachable {
                others.push_back(tile);
            } else if let Some(site) = map.placement(unit, tile) {
                return Some(site);
            }
        }
        while let Some(tile) = others.pop_front() {
            if let Some(site) = map.placement(unit, tile) {
                return Some(site);
            }
        }
        None
    }) {
        if w.place_on_tile(unit, &site, &mut location) {
            return Some([location[0], location[1], site.height]);
        }
    }
    None
}

/// `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`; `kTerrainDeepWater`
const CATEGORY_LAND_CITIZEN: u64 = 6;
const CATEGORY_NAVAL_CITIZEN: u64 = 0x16;
const TERRAIN_DEEP_WATER: i64 = 1;

fn compatible_terrain(category: u64, resource_terrain: Option<i64>) -> bool {
    let Some(terrain) = resource_terrain else { return false };
    match category {
        CATEGORY_LAND_CITIZEN => terrain != TERRAIN_DEEP_WATER,
        CATEGORY_NAVAL_CITIZEN => terrain == TERRAIN_DEEP_WATER,
        _ => false,
    }
}

/// `EEGatherAccessible(unit, resource)`: a land gatherer's resource on land, a naval one's on deep water, in its
/// continent with a gather point (`same_continent` and `gather_point` asked in that order, only when needed).
pub fn accessible(
    category: u64,
    resource_terrain: Option<i64>,
    same_continent: &mut dyn FnMut() -> bool,
    gather_point: &mut dyn FnMut() -> bool,
) -> bool {
    compatible_terrain(category, resource_terrain) && same_continent() && gather_point()
}

// ------------------------------------------------------------------------------------------------ the game's world

#[cfg(not(test))]
pub(crate) use game::{class_terrain_flags_in, unit_terrain_flags_in};
#[cfg(not(test))]
pub use game::{game_accessible, game_find_spot};

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::{rec, uu_cases::View as Map};
    use crate::world::game_hooks::GameWorld;

    impl SpotMap for Map<'_> {
        fn unit_place(&mut self, unit: UnitHandle) -> ([f32; 2], [i32; 2]) {
            let u = crate::world::UnitView::from_world_handle(self.0, unit).expect("a live gatherer");
            let l = u.location_in(self.0);
            let (x, y) = u.tile_xy();
            ([l[0], l[1]], [x as i32, y as i32])
        }
        fn resource_sub_sector(&mut self, resource: Option<UnitHandle>) -> Option<AreaHandle> {
            crate::astar::cm_queries::sub_sector_at(self.0, rec::order_terrain(self.0)?, resource)
        }
        fn sub_sector_at(&mut self, x: i32, y: i32) -> Option<AreaHandle> {
            let tile = crate::astar::continent_grid::TilePoint { x, y };
            rec::order_terrain(self.0)?.sub_sector_at_in(self.0, tile)
        }
        fn is_neighbor(&mut self, start: Option<AreaHandle>, other: Option<AreaHandle>) -> bool {
            start
                .and_then(|start| {
                    crate::astar::objects::inspect_sub_in(self.0, start.raw_u64(), |s, _| {
                        s.neighbors().contains(&other)
                    })
                })
                .unwrap_or(false)
        }
        fn kind(&mut self, sub: Option<AreaHandle>) -> i64 {
            let kind =
                |sub: AreaHandle| crate::astar::objects::inspect_sub_in(self.0, sub.raw_u64(), |s, _| s.kind as i64);
            sub.and_then(kind).unwrap_or(0)
        }
        fn terrain_flags(&mut self, unit: UnitHandle) -> [bool; 17] {
            unit_terrain_flags_in(self.0, unit)
        }
        fn placement(&mut self, unit: UnitHandle, tile: [i32; 2]) -> Option<Placement> {
            // An uninstalled grid also returns zero for both subsectors.
            // That equality alone must not authorize a placement.
            rec::order_terrain(self.0)?;
            let map = rec::MapSource::Order.select(self.0)?;
            let height = map.tile(tile[0].into(), tile[1].into())?.height();
            let class = rec::unit_class_handle_in(self.0, unit);
            Some(Placement { tile, class, height })
        }
    }

    impl SpotWorld for Map<'_> {
        type Map<'w> = Map<'w>;
        fn read<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R {
            f(self)
        }
        fn resource_tiles(&mut self, resource: Option<UnitHandle>) -> Vec<[i32; 2]> {
            let mut tiles = Vec::new();
            crate::units::uu_ffi::resource_spots_in(self.0, resource, &mut tiles);
            tiles
        }
        fn place_on_tile(&mut self, unit: UnitHandle, site: &Placement, io: &mut [f32; 3]) -> bool {
            crate::units::uu_ffi::find_place_on_tile_in(
                self.0,
                (Some(unit), site.class),
                site.tile,
                1,
                site.tile,
                1,
                io,
            )
        }
    }

    fn movement_flags(
        world: &crate::World,
        unit: Option<UnitHandle>,
        class: &crate::world::UnitClass,
        stats: Option<&crate::world::UnitClassUpgrade>,
    ) -> [bool; 17] {
        let f = &class.fields;
        let tc = TerrainClass {
            domains: f.mDomains,
            water_kind: f.mWaterKind as i64,
            can_cross_forest: f.mCanCrossForest,
            unit_type: f.mUnitType,
        };
        let stats = stats.map(|s| &s.fields);
        let mask = stats.map_or(0, |s| s.mTerrainMask as u64);
        terrain_flags(
            tc,
            unit,
            mask,
            &mut |terrain| crate::units::cls_answers::can_move_on_terrain(f, stats, terrain),
            &mut |ty| crate::app::unit_sets::contains_in(world, crate::units::cls_building::GATE_SET as usize, ty),
        )
    }

    /// Resolve the class and terrain mask from the same unit as the group projection.
    pub(crate) fn unit_terrain_flags_in(world: &crate::World, unit: UnitHandle) -> [bool; 17] {
        let (record, class) = crate::units::rec::unit_and_class_in(world, unit).expect("a live unit");
        let stats = world.upgrade(crate::ids::StatsHandle::opt_u64(record.unit.mStats));
        movement_flags(world, Some(unit), class.expect("a unit's class"), stats)
    }

    /// Class, optional unit-specific terrain mask and gate set share one owner.
    pub(crate) fn class_terrain_flags_in(
        world: &crate::World,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
    ) -> [bool; 17] {
        let site =
            (crate::units::unit_queries::UnitQueries { class, unit }).resolve(world).dispatch().expect("a live class");
        let stats = site.unit.and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        movement_flags(world, unit, site.class, stats)
    }

    /// The goal host's `GATHER_SPOT`.
    pub fn game_find_spot(
        owner: &dyn GameWorld,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        crate::units::uu_cases::read_records_in(owner, |map| find_spot(map, unit, resource), sim_world)
    }

    /// The goal host's `ACCESSIBLE`.
    pub fn game_accessible(
        owner: &dyn GameWorld,
        unit: UnitHandle,
        resource: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool {
        use crate::units::{host_fwd, kinds, ucn_noted, unit_queries::UnitQueries};
        // Resolve the citizen class for the UCBD note only if the route
        // passes both checks. The gather-point search can re-enter.
        let class = (UnitQueries { unit: Some(unit), class: None }).inspect_target_for(
            owner,
            |actor| {
                let world = actor.world;
                let class = actor.view().and_then(|u| u.class_in(world));
                let category = class.as_ref().map_or(0, |c| c.category());
                let terrain = resource
                    .and_then(|resource| crate::world::UnitView::from_world_handle(world, resource))
                    .map(|r| r.tile_in(world).map_or(0, |tile| tile.terrain_type()));
                if !compatible_terrain(category, terrain)
                    || !crate::astar::cm_queries::in_same_continent(
                        world,
                        rec::order_terrain(world)?,
                        Some(unit),
                        resource,
                    )
                {
                    return None;
                }
                Some(host_fwd::class_of_kind_in(world, class.map(|c| c.handle()), kinds::EE_CLASS_KIND_BASIC_CITIZEN))
            },
            sim_world,
        );
        class.is_some_and(|class| {
            ucn_noted::has_gather_point(
                owner,
                UnitQueries { class, unit: Some(unit) },
                UnitHandle::opt_u64(resource),
                sim_world,
            )
        })
    }
}

#[cfg(test)]
#[path = "gather_spot_tests.rs"]
mod tests;

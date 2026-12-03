//! The citizens' searches' host in the game (units round 21: its last C++ statements, `ee_units_cz_host`'s, are
//! Rust's) and the entry points the `EEUnitClass` members call (citizen.rs). Absent from a test binary.

#![cfg(not(test))]

use std::ffi::c_void;

use crate::units::citizen::{self, CzHost, CzTile, EeUnitsCzUnit};

use crate::units::{unit_geom, uu_direct};

/// A unit's tile (`mTileX`, `mTileY`, 32-bit longs)
fn tile_of(u: u64) -> (i32, i32) {
    let (x, y) = unit_geom::with_unit(u, |v| v.tile_xy()).expect("a live unit");
    (x as i32, y as i32)
}

struct Game;

impl CzHost for Game {
    fn unit(&mut self, u: u64) -> EeUnitsCzUnit {
        // SAFETY: the host's unit is live
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::UnitView::of(&t, u) }.map_or_else(EeUnitsCzUnit::default, |v| cz_unit_fields(&v))
    }
    fn class_tile_size(&mut self, unit_type: i32) -> i32 {
        // SAFETY: as above (`gUnitClassTable[type]`, a listed class)
        let t = unsafe { crate::world::WorldRead::begin() };
        crate::world::view::ClassView::by_index(&t, unit_type as usize).map_or(0, |c| c.tile_size() as i32)
    }
    fn map_size(&mut self) -> (u32, u32) {
        // `gMapWidth`, `gMapHeight` (units round 20: the C++ cases of the continent manager went)
        let (w, h) = crate::units::group_host::map_dimensions();
        (w as u32, h as u32)
    }
    // the tile rings: the unit utilities' noted entry points (the C++ forwarders' replaced the list)
    fn square_ring_tiles(&mut self, x: i32, y: i32, radius: i32) -> Vec<CzTile> {
        uu_direct::square_ring_tiles(x, y, radius)
    }
    fn side_tiles(&mut self, x: i32, y: i32, size: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::square_ring(x, y, size, size, true);
    }
    fn ring_corners(&mut self, corners: i32, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::ring_corners(corners, x, y, width, height, false);
    }
    fn square_ring(&mut self, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::square_ring(x, y, width, height, false);
    }
    fn shuffle(&mut self, tiles: &mut Vec<CzTile>) {
        uu_direct::ai_random_shuffle(tiles, |lo, hi| uu_direct::with_game(|g| g.random_long(lo, hi)));
    }
    fn tile_continent(&mut self, x: i32, y: i32) -> u16 {
        // `gContinentManager.GetContinent(U2DPoint(x, y), kAIPathLandMass)` (cm_queries.rs)
        // SAFETY: the registered manager's record
        unsafe { crate::astar::cm_queries::ee_astar_cmq_region_id(crate::units::group_host::cm(), x as _, y as _, 2) }
    }
    fn unit_continent(&mut self, u: u64) -> u16 {
        // SAFETY: as above; a live unit
        unsafe { crate::astar::cm_inline::ee_astar_cmq_unit_region_id(crate::units::group_host::cm(), u, 2) }
    }
    fn block_takes(&mut self, u: u64, unit_type: i32, x: i32, y: i32, size: i32) -> bool {
        crate::units::uu_ffi::ee_units_uu_unit_block_takes(u, unit_type, x, y, size, size, 0) != 0
    }
    fn tile(&mut self, x: i32, y: i32) -> u64 {
        // SAFETY: as above
        let t = unsafe { crate::world::WorldRead::begin() };
        crate::world::WorldView::global(&t)
            .and_then(|w| w.map())
            .and_then(|m| m.tile(i64::from(x), i64::from(y)))
            .map_or(0, |v| v.handle())
    }
    fn tile_units(&mut self, tile: u64) -> Vec<u64> {
        // SAFETY: as above; the tile handle is a live tile
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::TileView::of(&t, tile) }
            .map_or_else(Vec::new, |v| v.units().map(|u| u.map_or(0, |u| u.handle())).collect())
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        // SAFETY: as above
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::TileView::of(&t, tile) }.map_or(0, |v| v.terrain_type() as i32)
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        // SAFETY: as above
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::TileView::of(&t, tile) }.map_or(0.0, |v| v.height())
    }
    fn can_gather(&mut self, u: u64, target: u64, x: i32, y: i32) -> bool {
        // `((EEComplexUnit*)u)->CanGather(target, x, y, false, false)` (eu_body.rs)
        let (u, target) = (u as usize as *mut c_void, target as usize as *mut c_void);
        // SAFETY: two live units
        unsafe { crate::units::eu_body::game::ee_units_eu_can_gather(u, target, x as i64, y as i64, 0, 0) != 0 }
    }
    fn can_get_to_unit(&mut self, a: u64, b: u64) -> bool {
        // SAFETY: two live units
        unsafe { crate::astar::cm_inline::ee_astar_cm_can_get_to_unit(a, b) }
    }
    fn distance_2d(&mut self, u: u64, x: f32, y: f32) -> f32 {
        // the unit's complex unit's DistanceSquared2D
        unit_geom::with_unit(u, |v| {
            let l = v.complex_unit().expect("a complex unit").location();
            unit_geom::distance_squared_2d([l[0], l[1]], [x, y])
        })
        .expect("a live unit")
    }
    fn tile_distance(&mut self, u: u64, center: u64) -> f32 {
        // GetTileDistanceSquared: the tiles' long differences, y first, squared and summed, then a float
        let (a, b) = (tile_of(u), tile_of(center));
        let dy = a.1.wrapping_sub(b.1);
        let dx = a.0.wrapping_sub(b.0);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
    }
    fn path_area(&mut self, x: i32, y: i32) -> u16 {
        crate::units::group_host::path_area_id_at(x as _, y as _)
    }
    // the goals' fields: their Rust records (the C++ accessors' answers)
    fn gather_storage(&mut self, goal: u64) -> u64 {
        crate::units::gather::fields_of(goal).1
    }
    fn gather_resource(&mut self, goal: u64) -> u64 {
        crate::units::gather::fields_of(goal).0
    }
    fn is_gathering(&mut self, goal: u64) -> bool {
        crate::units::gather::fields_of(goal).2
    }
    fn build_target_is_wall(&mut self, goal: u64) -> bool {
        let class = crate::units::build::target_type_and_class(goal).1;
        // SAFETY: the goal's live class (GetBuildTargetClass()->mIsWall)
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::ClassView::of(&t, class) }.expect("a build target's class").wall()
    }
    fn build_target_type(&mut self, goal: u64) -> u32 {
        crate::units::build::target_type_and_class(goal).0 as u32
    }
    fn farm_drop_sites(&mut self, farm: u64) -> Vec<u64> {
        uu_direct::farm_drop_sites(farm).1
    }
    fn can_take(&mut self, storage: u64, u: u64, resource_type: u32) -> bool {
        // `storage->CanTake(u, type)` (ee/EEUnit.h): a storage of any resource, or of this one
        let _ = u;
        // SAFETY: the live storage's unit record
        let held = unsafe { (*crate::units::host_fwd::uf(storage)).mResourceType };
        held == 1 || held as std::os::raw::c_ulong == resource_type as std::os::raw::c_ulong
    }
    fn empty_load(&mut self, u: u64, resource_type: u32) {
        // SetResourceAmount(0), SetResourceType(type): the unit record's member stores
        unit_geom::with_unit(u, |v| {
            let r = v.fields().ptr() as *mut crate::world::unit_fields::EeUnitsUnitFields;
            // SAFETY: a live unit's record, no other reference held
            unsafe {
                (*r).mResourceAmount = 0;
                (*r).mResourceType = resource_type as _;
            }
        });
    }
    fn distance_to_unit(&mut self, a: u64, b: u64) -> f32 {
        unit_geom::distance_squared_to_unit_of(a, b)
    }
    fn distance_to(&mut self, a: u64, b: u64) -> f32 {
        unit_geom::with_unit(a, |x| unit_geom::with_unit(b, |y| unit_geom::distance_squared_to(x, y)))
            .flatten()
            .expect("live units")
    }
    fn player_units(&mut self, player: u64) -> Vec<u64> {
        // SAFETY: as above; the player handle is a live player
        let t = unsafe { crate::world::WorldRead::begin() };
        unsafe { crate::world::PlayerView::of(&t, player) }
            .map_or_else(Vec::new, |p| p.units().map(|u| u.handle()).collect())
    }
}

// ---- the entry points (the `EEUnitClass` members; units and goals as their addresses)

/// `EEUnitClass::FindResourceOfKind` of a class of `category` (its `mCategory`); `taken` the `count` units of
/// `ioUnits`.
///
/// # Safety
/// `taken` is `count` units (or null for none).
#[no_mangle]
#[allow(clippy::too_many_arguments)] // the member's arguments
pub unsafe extern "C" fn ee_units_cz_find_resource_of_kind(
    category: u32,
    unit: u64,
    center: u64,
    wanted: u64,
    range: i32,
    kind: u32,
    taken: *const u64,
    count: usize,
    farms: u8,
) -> u64 {
    let taken: &[u64] = if taken.is_null() || count == 0 {
        &[]
    } else {
        // SAFETY: the caller's contract
        unsafe { std::slice::from_raw_parts(taken, count) }
    };
    citizen::find_resource_of_kind(&mut Game, category, unit, center, wanted, range, kind, taken, farms != 0)
}

/// `EEUnitClass::FindStorage(unit, any storage)`.
#[no_mangle]
pub extern "C" fn ee_units_cz_find_storage(unit: u64, any_storage: u8) -> u64 {
    citizen::find_storage(&mut Game, unit, any_storage != 0)
}

/// `EEUnitClass::HasGatherPoint(unit, resource)`.
#[no_mangle]
pub extern "C" fn ee_units_cz_has_gather_point(unit: u64, resource: u64) -> u8 {
    citizen::has_gather_point(&mut Game, unit, resource) as u8
}

/// The citizen bodies' reads of a unit (`EE_UNITS_CZ_UNIT`, once a C++ fill) over the views: the unit's, its
/// complex unit's (`mComplexUnit`) and its class's.
// (`c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there)
#[allow(clippy::unnecessary_cast)]
fn cz_unit_fields(u: &crate::world::UnitView) -> EeUnitsCzUnit {
    let class = u.class();
    let x = u.complex_unit();
    let (tx, ty) = u.tile_xy();
    let mut o = EeUnitsCzUnit {
        obj: u.handle(),
        class_obj: class.map_or(0, |c| c.handle()),
        complex: u.complex_unit_handle(),
        player: u.player().map_or(0, |p| p.handle()),
        goal_state: x.map_or(0, |x| x.goal_handle()),
        goal_kind: x.and_then(|x| x.goal()).map_or(-1, |g| i32::from(g.0)),
        tile_x: tx as i32,
        tile_y: ty as i32,
        hit_points: u.hit_points() as i32,
        resource_type: u.resource_type() as u32,
        on_map: u8::from(u.has_tile_node()),
        disabled: u8::from(x.is_some_and(|x| crate::world_field!(x.complex(), mIsDisabled))),
        built: u8::from(x.is_some_and(|x| x.is_built())),
        foundation: u8::from(x.is_some_and(|x| crate::world_field!(x.complex(), mIsFoundation))),
        ..EeUnitsCzUnit::default()
    };
    if let Some(c) = class {
        o.category = c.category() as u32;
        o.unit_type = c.unit_type() as u32;
        o.family = c.family() as u32;
        o.tile_size = c.tile_size() as i32;
        o.drop_site = u8::from(crate::units::rust_goal::class_drop_site(&c));
    }
    o
}

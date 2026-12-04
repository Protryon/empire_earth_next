//! The unit utilities' host in the game: every [`UuHost`] call one C++ function (User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp, `ee_units_uu_host_*`), and the C++ vectors the entry points read and
//! fill. Absent from a test binary.

#![cfg(not(test))]

use crate::units::uu_world_ops;
use std::ffi::{c_long, c_ulong, c_void};

use ee_base::math::types::GeTransformation;

use crate::units::uu::{EeUnitsUuClass, EeUnitsUuUnit, UuHost};
use crate::units::uu_tiles::Tile;
use crate::units::uu_world::UuWorld;
use crate::world::{ClassView, GroupView, MapView, PlayerView, TileView, UnitView, WorldRead, WorldView};

extern "C" {
    /// a fresh `std::vector<U2DPoint<long> >` (a body's local list), and its end
    fn ee_units_uu_host_tiles_new() -> *mut c_void;
    fn ee_units_uu_host_tiles_delete(v: *mut c_void);
    /// a fresh `std::vector<EEUnit*>`, and its end
    fn ee_units_uu_host_units_new() -> *mut c_void;
    fn ee_units_uu_host_units_delete(v: *mut c_void);
    fn ee_units_uu_host_set_transformation(complex: u64, m: *const f32);
    fn ee_units_uu_host_tiles_set(v: *mut c_void, tiles: *const [c_long; 2], count: u32);
    fn ee_units_uu_host_units_len(v: *const c_void) -> u32;
    fn ee_units_uu_host_units_get(v: *const c_void, out: *mut u64);
    fn ee_units_uu_host_units_set(v: *mut c_void, units: *const u64, count: u32);
    fn ee_units_uu_host_world(which: i32, a: u64, b: u64, c: u64, x: i32, y: i32, f: f32) -> u64;
}

/// `ee_units_uu_host_world`'s questions and writes (one C++ switch).
const WORLD_CAN_PRODUCE: i32 = 4;
const WORLD_REGIONS_FOOTPRINT: i32 = 8;
const WORLD_LOADING: i32 = 9;
const WORLD_CAN_TAKE: i32 = 11;
const WORLD_LAST_RESOURCE: i32 = 12;
const WORLD_DEPOSIT_EFFECT: i32 = 13;
const WORLD_ADD_RESOURCE: i32 = 14;
const WORLD_STATISTIC: i32 = 15;
const WORLD_HAS_GATHER_POINT: i32 = 18;
/// `ee_units_uu_host_world_f`'s.
const WORLD_F_GATHER_REACH: i32 = 1;
const WORLD_F_DEPOSIT_FACTOR: i32 = 4;

/// The player's active group (`mActiveGroup`: an `EESelectedGroup` is its group's record).
fn active_group(player: u64) -> *mut crate::units::group_obj::EeUnitsGroup {
    // SAFETY: a live player's objects record
    unsafe {
        (*crate::units::player_objects::objects_of(player)).mActiveGroup as *mut crate::units::group_obj::EeUnitsGroup
    }
}

/// A unit's stats record (null for none).
fn stats_of(unit: u64) -> *const crate::world::stats_fields::EeUnitsUnitClassUpgradeFields {
    if unit == 0 {
        return std::ptr::null();
    }
    // SAFETY: a live unit with stats
    unsafe { crate::units::rec::stats(unit) }
}

/// A class's record.
fn class_fields(class_obj: u64) -> *const crate::world::unit_class_fields::EeUnitsUnitClassFields {
    (class_obj as usize + crate::world::layout::layout().unit_class_fields as usize) as *const _
}
use crate::units::host_fwd::sys as fwd;

/// The mesh question of `mesh_tile_is`'s `which` (0: a valid tile, 1: a space tile)
fn fwd_q(which: i32) -> u32 {
    if which == 0 {
        crate::units::host_fwd::MAP_Q_VALID_TILE
    } else {
        crate::units::host_fwd::MAP_Q_SPACE_TILE
    }
}

/// `map->mTerrainMesh->GetZ(x, y)` (the map's mesh point's height; was EEFOFindNewTargetNearOldTarget.cpp's)
///
/// # Safety
/// A live map; the point exists.
pub(crate) unsafe fn ee_units_uu_host_mesh_z(map: u64, x: i32, y: i32) -> f32 {
    // SAFETY: the caller's contract
    f32::from_bits(
        unsafe { fwd::map_mesh_q(map, crate::units::host_fwd::MAP_Q_Z_BITS, x as c_ulong, y as c_ulong) } as u32
    )
}

/// `f` of the world map's unit regions (None before there are any).
fn with_regions<R>(f: impl FnOnce(&crate::combat::regions::EeCombatUnitRegions) -> R) -> Option<R> {
    // SAFETY: the utilities' callers hold the world
    let t = unsafe { crate::world::WorldRead::begin() };
    let map = crate::world::WorldView::global(&t)?.map()?;
    // SAFETY: the map's live table (the map owns it)
    unsafe { map.unit_regions().as_ref() }.map(f)
}

/// `f` of a read token (the utilities' callers hold the world).
fn read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    // SAFETY: the utilities run on a thread that holds the world
    let t = unsafe { WorldRead::begin() };
    f(&t)
}

/// A class's `IsLandBuilding()` and `FliesOver()` (the dispatch table's bodies, EEUnitClassKinds.cpp).
fn class_flags(c: &ClassView<'_>) -> (u8, u8) {
    use crate::units::cls_dispatch::{EE_UNITS_BODY_FLIES_OVER, EE_UNITS_BODY_IS_LAND_BUILDING, EE_UNIT_CLASS_BODIES};
    let category = c.category();
    if category >= 256 {
        return (0, 0);
    }
    let land = matches!(EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_IS_LAND_BUILDING][category as usize], 1 | 3);
    let domains: u8 = crate::world_field!(c.fields(), mDomains);
    let flies = match EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_FLIES_OVER][category as usize] {
        1 => true,
        2 => domains & MOVEMENT_AIR != 0,
        _ => false,
    };
    (u8::from(land), u8::from(flies))
}

/// `kMovementAir`
const MOVEMENT_AIR: u8 = 1;

/// A class's record (`ee_units_uu_host_class` was).
fn class_record(c: &ClassView<'_>) -> EeUnitsUuClass {
    let (land_building, flies_over) = class_flags(c);
    EeUnitsUuClass { obj: c.handle(), fields: c.fields().ptr(), land_building, flies_over }
}

/// A unit's record (`ee_units_uu_host_unit` was): its records, pointers and the class's two virtuals' answers.
fn unit_record(u: &UnitView<'_>) -> EeUnitsUuUnit {
    let complex = u.complex_unit();
    let class = u.class();
    let player = u.player();
    let (land_building, flies_over) = class.as_ref().map_or((0, 0), class_flags);
    let mut out = EeUnitsUuUnit {
        obj: u.handle(),
        rts: u.rts().ptr(),
        unit: u.fields().ptr(),
        cx: complex.as_ref().map_or(std::ptr::null(), |c| c.complex().ptr()),
        class_fields: class.as_ref().map_or(std::ptr::null(), |c| c.fields().ptr()),
        class_obj: class.as_ref().map_or(0, |c| c.handle()),
        complex: u.complex_unit_handle(),
        player: player.as_ref().map_or(0, |p| p.handle()),
        tile: u.tile().map_or(0, |t| t.handle()),
        player_id: player.as_ref().map_or(-1, |p| p.id() as i32),
        on_map: u8::from(u.has_tile_node()),
        land_building,
        flies_over,
        ..EeUnitsUuUnit::default()
    };
    let Some(c) = complex else { return out };
    out.active_group = c.active_group_handle();
    out.location = c.location();
    if let Some(s) = c.stats() {
        out.stats_max_velocity = crate::world_field!(s.fields(), mMaxVelocity);
        out.stats_attack = crate::world_field!(s.fields(), mAttack);
        out.has_stats = 1;
    }
    out.command = c.command_type() as i32;
    out
}

/// The game's world.
pub struct Game;

impl UuHost for Game {
    fn map(&mut self) -> u64 {
        read(|t| WorldView::global(t).and_then(|w| w.map()).map_or(0, |m| m.handle()))
    }
    fn map_tile(&mut self, map: u64, x: i32, y: i32) -> u64 {
        // SAFETY: a live map (or 0)
        read(|t| unsafe { MapView::of(t, map) }.and_then(|m| m.tile(x.into(), y.into())).map_or(0, |t| t.handle()))
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        // SAFETY: a live tile the utilities were given
        read(|t| unsafe { TileView::of(t, tile) }.map_or(0, |t| t.terrain_type() as i32))
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        // SAFETY: as tile_terrain
        read(|t| unsafe { TileView::of(t, tile) }.map_or(0.0, |t| t.height()))
    }
    fn tile_units(&mut self, tile: u64, out: &mut Vec<u64>) {
        // SAFETY: as tile_terrain
        *out = read(|t| {
            unsafe { TileView::of(t, tile) }.map(|t| t.units().map(|u| u.map_or(0, |u| u.handle())).collect())
        })
        .unwrap_or_default();
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        crate::units::host_fwd::is_edge_tile(x as c_long, y as c_long)
    }
    fn raised_corners(&mut self, map: u64, x: i32, y: i32) -> i32 {
        // SAFETY: as map_tile
        unsafe { fwd::gamecpp_map_raised_corners(map as usize as *mut c_void, x as c_ulong, y as c_ulong) as i32 }
    }
    fn mesh_z(&mut self, map: u64, x: i32, y: i32) -> f32 {
        // SAFETY: as map_tile
        unsafe { ee_units_uu_host_mesh_z(map, x, y) }
    }
    fn mesh_ground(&mut self, x: f32, y: f32) -> f32 {
        // SAFETY: a C++ read of the map
        unsafe { fwd::map_mesh_z(0, x, y) }
    }
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        // SAFETY: a live unit the utilities were given (0 gives the default)
        read(|t| unsafe { UnitView::of(t, obj) }.map(|u| unit_record(&u)).unwrap_or_default())
    }
    fn class_of_type(&mut self, unit_type: i32) -> EeUnitsUuClass {
        read(|t| ClassView::by_index(t, unit_type as usize).map(|c| class_record(&c)).unwrap_or_default())
    }
    fn class(&mut self, class_obj: u64) -> EeUnitsUuClass {
        // SAFETY: a live class (or 0)
        read(|t| unsafe { ClassView::of(t, class_obj) }.map(|c| class_record(&c)).unwrap_or_default())
    }
    fn position(&mut self, obj: u64) -> [f32; 3] {
        crate::units::unit_geom::position_of(obj)
    }
    fn passable_by(&mut self, obj: u64, by: u64) -> bool {
        // SAFETY: live units the C++ gave (`IsPassableBy(by)`, by kind: unit_calls.rs)
        unsafe {
            crate::units::unit_calls::game::ee_units_unit_call(
                crate::units::unit_calls::EE_UNITS_VC_IS_PASSABLE_BY,
                obj as usize as *mut c_void,
                by as i64,
                0,
                0,
                0,
            ) != 0
        }
    }
    fn is_foundation(&mut self, obj: u64) -> bool {
        // SAFETY: as passable_by
        unsafe { crate::units::cu_fwd_view::is_foundation(obj) != 0 }
    }
    fn can_move_on_terrain(&mut self, class_obj: u64, unit: u64, terrain: i32) -> bool {
        // SAFETY: as passable_by (the class's record, the unit's stats or none)
        unsafe {
            crate::units::cls_answers::ee_units_cls_can_move_on_terrain(
                class_fields(class_obj),
                stats_of(unit),
                terrain,
            ) != 0
        }
    }
    fn passable_flags(&mut self, class_obj: u64, unit: u64) -> i32 {
        // SAFETY: as passable_by
        unsafe { crate::units::cls_answers::ee_units_cls_passable_flags(class_fields(class_obj), stats_of(unit)) }
    }
    fn surrounding_tiles(&mut self, target: u64, virtual_call: bool) -> Vec<Tile> {
        // `target->mUnitClass->GetSurroundingTiles(target, tiles, 1, false)` (ucn_noted.rs) or its
        // `BaseGetSurroundingTiles` (uc_rest.rs), into a fresh C++ list as the original's local
        let class = read(|t| {
            // SAFETY: the body's live target
            unsafe { UnitView::of(t, target) }.and_then(|u| u.class()).map_or(0, |c| c.handle())
        });
        if virtual_call {
            return surrounding_tiles_of(class, target, 1);
        }
        // SAFETY: a live unit and its class; the list lives until its delete
        unsafe {
            let list = ee_units_uu_host_tiles_new();
            crate::combat::cg_query::rust_calls::ee_units_uc_rest(
                crate::units::uc_rest::EE_UNITS_UC_DO_R_BASE_SURROUNDING,
                class as usize as *mut c_void,
                target as usize as *mut c_void,
                list as usize as u64,
                1,
                0,
                std::ptr::null_mut(),
            );
            let tiles = tiles_of(list);
            ee_units_uu_host_tiles_delete(list);
            tiles
        }
    }
    fn container_continent(&mut self, container: u64, unit: u64) -> u64 {
        // SAFETY: live units: the container's class's GetContainerContinent(its complex unit, unit) (uc_rest.rs)
        unsafe {
            let u = &*crate::units::rec::unit(container);
            crate::units::uc_rest::game::ee_units_uc_rest(
                crate::units::uc_rest::EE_UNITS_UC_DO_R_CONTAINER_CONTINENT,
                u.mUnitClass as *mut c_void,
                u.mComplexUnit as *mut c_void,
                unit,
                0,
                0,
                std::ptr::null_mut(),
            ) as u64
        }
    }
    // the continent manager's lookups: its Rust record (ee_sim::astar), its entry points where the C++ called them
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        cm_lookup::continent_id(x, y)
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        cm_lookup::continent_by_id(id)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        match cm_lookup::continent_id(x, y) {
            0 => 0,
            id => cm_lookup::continent_by_id(id),
        }
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        // SAFETY: a continent the manager gave
        unsafe { crate::astar::cm_io::continent(continent).id }
    }
    fn are_connected(&mut self, a: u64, b: u64, flags: i32) -> bool {
        // SAFETY: continents the manager gave (its own CNTQ scope)
        unsafe { crate::astar::cm_queries::ee_astar_cmq_are_connected(a, b, flags as c_long) }
    }
    fn are_connected_for_unit(&mut self, unit: u64, a: u64, b: u64) -> bool {
        // SAFETY: as are_connected; a live unit
        unsafe { crate::astar::cm_unit::connected_for_unit(unit, a, b) }
    }
    fn continent_tile_flag(&mut self, x: i32, y: i32) -> i32 {
        crate::astar::world_view::ee_astar_tile_flag(x as c_long, y as c_long) as i32
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        cm_lookup::adjacent(row, column)
    }
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        crate::units::uu_world::line_blocked(self, x1, y1, x2, y2).0
    }
    fn tile_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, ends: bool, thin: bool) -> Vec<Tile> {
        // `EEGetTileLine` (uu_line.rs: one call, its CBTL record written once)
        let tiles = crate::units::uu_line::tile_line_recorded(
            &mut crate::units::uu_line::game_host(),
            x1,
            y1,
            x2,
            y2,
            ends,
            thin,
        );
        tiles.iter().map(|&(x, y)| [x, y]).collect()
    }
    fn reserved(&mut self, group: u64, point: [f32; 3]) -> bool {
        // SAFETY: a live group; three floats
        unsafe { crate::units::ag_host::ee_units_ag_reserved(group, &point, 0) != 0 }
    }
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        let mut out = [0.0; 3];
        // SAFETY: three floats each way
        unsafe { fwd::map_ground_point(0, point.as_ptr(), out.as_mut_ptr()) };
        out
    }
    fn terrain_tilt(&mut self, m: &GeTransformation, roll: bool) -> f32 {
        // SAFETY: sixteen floats
        unsafe {
            let map = crate::units::host_fwd::world_map() as usize as *mut c_void;
            if roll {
                fwd::gamecpp_map_terrain_roll(map, &m.m)
            } else {
                fwd::gamecpp_map_terrain_pitch(map, &m.m)
            }
        }
    }
    fn enemy(&mut self, player: u64, other_id: i32) -> bool {
        // SAFETY: a live player
        read(|t| unsafe { PlayerView::of(t, player) }.is_some_and(|p| p.enemy(other_id as usize) != 0))
    }
    fn is_human(&mut self, player: u64) -> bool {
        crate::units::player_kind::kind_of(player) == crate::units::player_kind::EeUnitsPlayerKindTag::Human
    }
    fn unit_set_contains(&mut self, unit_type: u32, set: i32) -> bool {
        // SAFETY: a C++ read of the unit set manager (the type in the player's place)
        crate::app::unit_sets::ee_unit_sets_contains(set as std::ffi::c_ulong as usize, unit_type as c_long as u32)
    }
    fn player_units(&mut self, index: i32) -> Vec<u64> {
        read(|t| {
            let w = WorldView::global(t);
            w.and_then(|w| w.player(index as usize))
                .map(|p| p.units().map(|u| u.handle()).collect())
                .unwrap_or_default()
        })
    }
    fn part(&mut self, complex: u64, next: bool) -> u64 {
        // SAFETY: a live complex unit
        read(|t| {
            unsafe { UnitView::of(t, complex) }.map_or(0, |u| {
                if next {
                    u.next_part_handle()
                } else {
                    u.previous_part_handle()
                }
            })
        })
    }
    fn facing_quarter(&mut self, x: i32, y: i32) -> i32 {
        crate::units::ucn_noted::ee_units_ucn_facing(2, x, y)
    }
    fn resource_users(&mut self, unit: u64) -> i32 {
        // SAFETY: a live unit
        crate::units::host_fwd::resource_users(unit)
    }
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        // SAFETY: the physics' generator
        crate::units::uc_view::physics_random_range(min as c_long, max as c_long) as i32
    }
    fn random_float(&mut self, min: f32, max: f32) -> f32 {
        // SAFETY: the physics' generator
        crate::units::uc_view::physics_generate() * (max - min) + min
    }
    fn location(&mut self, complex: u64) -> GeTransformation {
        // SAFETY: a live complex unit
        GeTransformation { m: read(|t| unsafe { UnitView::of(t, complex) }.map(|u| u.transform())).unwrap_or_default() }
    }
    fn set_animation(&mut self, complex: u64, animation: i32) {
        // SAFETY: a live complex unit
        unsafe {
            crate::units::cu_body::game::ee_units_cu_body(
                crate::units::cu_body::EE_UNITS_CU_DO_SET_ANIMATION,
                complex as usize as *mut c_void,
                animation as c_long as i64,
                -1,
                0,
            );
        }
    }
    fn set_transformation(&mut self, complex: u64, m: &GeTransformation) {
        // SAFETY: a live complex unit; sixteen floats
        unsafe { ee_units_uu_host_set_transformation(complex, m.m.as_ptr().cast()) }
    }
    fn is_tile_flat(&mut self, x: i32, y: i32) -> bool {
        // SAFETY: a C++ read of the map
        unsafe {
            fwd::gamecpp_map_tile_flat(
                crate::units::host_fwd::world_map() as usize as *mut c_void,
                x as c_ulong,
                y as c_ulong,
            )
        }
    }
    fn tile_visible_to(&mut self, tile: u64, player: u64) -> bool {
        crate::units::goal_fwd_view::tile_visible_to(tile, player)
    }
    fn group_units(&mut self, player: u64) -> i32 {
        // SAFETY: a live player
        unsafe { crate::units::group_host::ee_units_group_len(active_group(player)) as i32 }
    }
    fn group_continent(&mut self, player: u64) -> u16 {
        // SAFETY: a live player
        unsafe { crate::units::group_host::ee_units_group_get(active_group(player), 5, 0) as u16 }
    }
    fn citizen_passability(&mut self, player: u64) -> i32 {
        // SAFETY: a live player
        unsafe {
            crate::units::player_body::game::ee_units_player_body(
                player as usize as *mut c_void,
                crate::units::player_body::EE_UNITS_PLAYER_DO_CITIZEN_PASSABILITY,
                0,
                0,
                0,
                0.0,
            ) as i32
        }
    }
    fn saves_visibility(&mut self, player: u64) -> bool {
        // SAFETY: a live player
        read(|t| unsafe { PlayerView::of(t, player) }.is_some_and(|p| p.save_vis_map()))
    }
    fn continent_category(&mut self, continent: u64) -> u8 {
        // SAFETY: a continent the manager gave
        unsafe { crate::astar::cm_io::continent(continent).category }
    }
    fn are_connected_by_id(&mut self, a: u16, b: u16, flags: i32) -> bool {
        let (second, first) = (cm_lookup::continent_by_id(b), cm_lookup::continent_by_id(a));
        // SAFETY: as are_connected
        unsafe { crate::astar::cm_queries::ee_astar_cmq_are_connected(first, second, flags as c_long) }
    }
    fn regions_size(&mut self) -> i32 {
        with_regions(|r| r.size()).unwrap_or(0)
    }
    fn regions_len(&mut self, x: i32, y: i32) -> i32 {
        with_regions(|r| r.region(x as u32, y as u32).map_or(-1, |v| v.len() as i32)).unwrap_or(-1)
    }
    fn goal_kind(&mut self, unit: u64) -> i32 {
        // SAFETY: a live complex unit
        read(|t| unsafe { UnitView::of(t, unit) }.and_then(|u| u.goal()).map_or(-1, |g| i32::from(g.0)))
    }
    fn stats_range(&mut self, unit: u64) -> f32 {
        // SAFETY: a live complex unit
        read(|t| unsafe { UnitView::of(t, unit) }.and_then(|u| u.stats()).map_or(0.0, |s| s.range()))
    }
    fn center_offset(&mut self, complex: u64, x: f32, y: f32) -> (f32, f32) {
        let mut io = [x, y];
        // SAFETY: a live complex unit; two floats (AddCenterOffset: cu_more.rs)
        unsafe {
            let p = io.as_mut_ptr();
            crate::units::cu_more::game::ee_units_cu_more(
                crate::units::cu_more::EE_UNITS_CUM_DO_CENTER_OFFSET,
                complex as usize as *mut c_void,
                0,
                0,
                0,
                io[0],
                io[1],
                0.0,
                p,
                p.add(1),
            );
        }
        (io[0], io[1])
    }
    fn mesh_tile_is(&mut self, which: i32, x: u32, y: u32) -> bool {
        // SAFETY: a C++ read of the terrain mesh
        unsafe { fwd::map_mesh_q(0, fwd_q(which), x as c_ulong, y as c_ulong) != 0 }
    }
    fn shore_tile(&mut self, x: i32, y: i32) -> bool {
        // SAFETY: the registered record
        crate::astar::world_view::cm()
            .is_some_and(|r| unsafe { crate::astar::cm::ee_astar_cm_is_shore(r, x as c_long, y as c_long) })
    }
    fn continent_of(&mut self, x: i32, y: i32, kind: i32) -> u16 {
        // SAFETY: the registered record (its own CNTQ scope)
        crate::astar::world_view::cm().map_or(0, |r| unsafe {
            crate::astar::cm_queries::ee_astar_cmq_region_id(r, x as c_long, y as c_long, kind as c_long)
        })
    }
    fn footprint_continent(&mut self, complex: u64, kind: i32) -> u16 {
        crate::astar::cm_unit::footprint_region(complex, kind as c_long)
    }
    fn in_same_area(&mut self, tiles: &[Tile], kind: i32) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0] as c_long, y: t[1] as c_long }).collect();
        let Some(r) = crate::astar::world_view::cm() else { return false };
        // SAFETY: live cm record and local point slice
        unsafe { crate::astar::cm_queries::ee_astar_cmq_in_same_area(r, pts.as_ptr(), pts.len(), kind as c_long) }
    }
    fn has_shore_tile(&mut self, tiles: &[Tile]) -> bool {
        let pts: Vec<crate::astar::hull::EeHullPoint> =
            tiles.iter().map(|t| crate::astar::hull::EeHullPoint { x: t[0] as c_long, y: t[1] as c_long }).collect();
        let Some(r) = crate::astar::world_view::cm() else { return false };
        // SAFETY: live cm record and local point slice
        unsafe { crate::astar::cm_queries::ee_astar_cmq_has_shore_tile(r, pts.as_ptr(), pts.len()) }
    }
    fn drop_point(&mut self, target: u64) -> [f32; 3] {
        uu_world_ops::drop_point(&mut Ops, target)
    }
    fn part_left_out(&mut self, _piece: u64) -> bool {
        false
    }
    fn path_area_id(&mut self, x: i32, y: i32) -> u16 {
        uu_world_ops::path_area_id(&mut Ops, x, y)
    }
    fn gate_ends(&mut self, gate: u64) -> [[f32; 3]; 2] {
        uu_world_ops::gate_ends(&mut Ops, gate)
    }
}

/// `gContinentManager.CanGetTo(unit, x, y)` (the AI lane's C++: landing.rs).
pub(crate) fn can_get_to(unit: u64, x: i32, y: i32) -> bool {
    // SAFETY: a live unit
    unsafe { crate::astar::cm_unit::can_get_to_unit(unit, x as c_long, y as c_long) }
}

/// The continent manager's inline lookups (ee/EEAIContinentManager.h) over its record.
mod cm_lookup {
    use crate::astar::cm::EeAStarCmTable;
    use crate::astar::world_view::cm;
    use std::ffi::c_long;

    /// `GetContinentID(x, y)`: 0 off the map
    pub fn continent_id(x: i32, y: i32) -> u16 {
        cm().map_or(0, |r| crate::astar::cm_io::continent_id_at(r, x as c_long, y as c_long))
    }
    /// `GetContinentByID(id)` (0: none)
    pub fn continent_by_id(id: u16) -> u64 {
        cm().map_or(0, |r| {
            r.tables().tables[EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0)
        })
    }
    /// `AreAdjacent(row, column)`: `mTileFlags[row * mFlagsWidth + column]`
    pub fn adjacent(row: u16, column: u16) -> bool {
        let Some(r) = cm() else { return false };
        // SAFETY: the flags grid is mFlagsWidth squared (the C++ read it unchecked)
        unsafe { *r.tile_flags.add(row as usize * r.flags_width as usize + column as usize) }
    }
}

/// The citizen class's `HasGatherPoint(unit, resource)` (its UCBD note: gather_spot.rs's accessibility test).
pub(crate) fn has_gather_point(unit: u64, resource: u64) -> bool {
    world(WORLD_HAS_GATHER_POINT, unit, resource, 0, 0, 0, 0.0) != 0
}

/// The world host's statements as they are (uu_world_ops.rs's compound questions over them).
struct Ops;

impl uu_world_ops::UuOps for Ops {
    fn world(&mut self, which: i32, a: u64, b: u64, c: u64, x: i32, y: i32, f: f32) -> u64 {
        world(which, a, b, c, x, y, f)
    }
    fn world_f(&mut self, which: i32, a: u64, b: u64, f: f32) -> f32 {
        world_f(which, a, b, f)
    }
    // `c_long` is 64 bits off Windows: the cast is needed there
    #[allow(clippy::unnecessary_cast)]
    fn spot(&mut self, which: i32, unit: u64, _x: i32, _y: i32, out: &mut [f32; 6]) -> i32 {
        use crate::units::rec;
        // SAFETY: the objects are live ones the C++ gave; six floats (the hit points and the complex unit: the
        // record, units round 15)
        unsafe {
            match which {
                4 => (*rec::unit(unit)).mHitPoints as i32,
                5 => i32::from(rec::complex_unit(unit) != 0),
                _ => {
                    if let Some(v) = crate::units::uu_cases::spot(which, unit) {
                        return v;
                    }
                    crate::units::host_fwd::uu_spot(which, unit, out).unwrap_or(0)
                }
            }
        }
    }
    fn note_event(&mut self, a: i32, b: i32, c: i32) {
        crate::units::uu_note::ee_units_uu_note_event(a, b, c);
    }
    fn shape_wall(&mut self, complex: u64, corner: i32, raised: i32) {
        crate::units::uu_ffi::ee_units_uu_shape_wall(complex, corner, raised);
    }
}

fn world(which: i32, a: u64, b: u64, c: u64, x: i32, y: i32, f: f32) -> u64 {
    if let Some(v) = crate::units::tech_cases::world(which, b) {
        return v;
    }
    use crate::units::rec;
    use std::ptr::addr_of;
    // SAFETY: the objects are live ones the C++ gave (each question's own contract in the C++ switch); the record
    // members' questions are answered from the records (units round 15)
    unsafe {
        match which {
            WORLD_LOADING => u64::from(rec::loading_saved_game()),
            28 => (*rec::class(a)).mUnitType as u64,
            29 => rec::flag(addr_of!((*rec::class(a)).mIsDeletable)) as u64,
            30 => (*rec::unit(a)).mResourceAmount as i64 as u64,
            31 => {
                (*rec::unit(a)).mResourceAmount = 0;
                0
            }
            39 => (*rec::class(a)).mTransportCapacity as i64 as u64,
            40 => (*rec::complex(a)).mCargoRoom as i64 as u64,
            49 => {
                let class = rec::class(a);
                u64::from(rec::flag(addr_of!((*class).mIsWall)) != 0 && rec::flag(addr_of!((*class).mIsTower)) == 0)
            }
            51 => (*rec::stats(a)).mMaxHitPoints as i64 as u64,
            55 => rec::flag(addr_of!((*rec::complex(a)).mIsPaidFor)) as u64,
            56 => {
                (*rec::complex(a)).mIsPaidFor = true;
                0
            }
            57 => (*rec::class(a)).mCategory as u64,
            58 => rec::flag(addr_of!((*rec::complex(rec::complex_unit(a))).mIsBuilt)) as u64,
            _ => {
                if let Some(v) = crate::units::uu_cases::world(which, a, x) {
                    return v;
                }
                if let Some(v) = crate::units::uu_cases::calls::world(which, a, b) {
                    return v;
                }
                if let Some(v) = crate::units::uu_cases::views::world(which) {
                    return v;
                }
                if let Some(v) = crate::units::host_fwd::uu_world(which, a, b, c, x, y, f) {
                    return v;
                }
                ee_units_uu_host_world(which, a, b, c, x, y, f)
            }
        }
    }
}

fn world_f(which: i32, a: u64, b: u64, f: f32) -> f32 {
    use crate::units::rec;
    if let Some(v) = crate::units::uu_cases::world_f(which, a) {
        return v;
    }
    if let Some(v) = crate::units::uu_cases::calls::world_f(which, a, b, f) {
        return v;
    }
    // SAFETY: as `world`
    unsafe {
        match which {
            WORLD_F_DEPOSIT_FACTOR => crate::units::host_fwd::game_variant_fields().mDepositFactor,
            6 => (*rec::stats(a)).mScale,
            7 => (*rec::unit(rec::complex_unit(a))).mHitPoints as f32,
            8 => (*rec::stats(rec::complex_unit(a))).mMaxHitPoints as f32,
            _ => 0.0,
        }
    }
}

impl UuWorld for Game {
    fn line_of_sight(&mut self, complex: u64) -> f32 {
        // `GetLineOfSight()`: the stats' sight and the unit's own
        // SAFETY: a live complex unit
        read(|t| {
            let u = unsafe { UnitView::of(t, complex) }.expect("a live unit");
            let base: f32 = u.stats().map_or(0.0, |s| crate::world_field!(s.fields(), mLineOfSight));
            base + u.sight()
        })
    }
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64> {
        crate::units::uu_ffi::units_near(center, radius)
    }
    fn gather_reach(&mut self, distance: f32, unit: u64, target: u64) -> bool {
        world_f(WORLD_F_GATHER_REACH, unit, target, distance) != 0.0
    }
    fn tile_unit(&mut self, tile: u64, unit: u64, add: bool) {
        uu_world_ops::tile_unit(&mut Ops, tile, unit, add);
    }
    fn clear_ambient(&mut self, unit: u64) {
        uu_world_ops::clear_ambient(&mut Ops, unit);
    }
    fn regions_footprint(&mut self, x: i32, y: i32, size: i32, complex: u64, add: bool) {
        world(WORLD_REGIONS_FOOTPRINT, complex, u64::from(add), size as u32 as u64, x, y, 0.0);
    }
    fn loading_saved_game(&mut self) -> bool {
        world(WORLD_LOADING, 0, 0, 0, 0, 0, 0.0) != 0
    }
    fn step_aside(&mut self, complex: u64, player: u64, class: u64, x: i32, y: i32, force: bool) {
        uu_world_ops::step_aside(&mut Ops, complex, player, class, x, y, force);
    }
    fn group_len(&mut self, group: u64) -> i32 {
        // SAFETY: a live active group (an EEGroup)
        read(|t| unsafe { GroupView::of(t, group) }.map_or(0, |g| g.len() as i32))
    }
    fn group_unit(&mut self, group: u64, i: i32) -> u64 {
        // SAFETY: as group_len
        read(|t| unsafe { GroupView::of(t, group) }.map_or(0, |g| g.unit_handle(i as usize)))
    }
    fn add_build_target(&mut self, unit: u64, piece: u64) {
        uu_world_ops::add_build_target(&mut Ops, unit, piece);
    }
    fn restart_idle(&mut self, unit: u64) {
        uu_world_ops::restart_idle(&mut Ops, unit);
    }
    fn can_produce(&mut self, player: u64, class: u64) -> bool {
        world(WORLD_CAN_PRODUCE, player, class, 0, 0, 0, 0.0) != 0
    }
    fn make_wall_piece(&mut self, class: u64, player: u64, x: i32, y: i32, corner: i32, foundation: bool) -> u64 {
        uu_world_ops::make_wall_piece(&mut Ops, class, player, x, y, corner, foundation)
    }
    fn wall_rise(&mut self, wall: u64) -> f32 {
        uu_world_ops::wall_rise(&mut Ops, wall)
    }
    fn map_size(&mut self) -> i32 {
        read(|t| WorldView::global(t).and_then(|w| w.map()).map_or(0, |m| m.size() as i32))
    }
    fn find_path(
        &mut self,
        unit: u64,
        from: Tile,
        to: Tile,
        bounds: [i32; 4],
        limit: u32,
        walls: bool,
    ) -> Option<Tile> {
        // FindPath(unit, the map, from, to, (left, top, right, bottom), kind 0xb, the limit, the walls' modifier)
        let map = read(|t| WorldView::global(t).and_then(|w| w.map()).map_or(0, |m| m.handle()));
        let modifier =
            if walls { crate::astar::modifier_obj::ee_astar_modifier_new_walls() } else { std::ptr::null_mut() };
        let window = crate::astar::pm_entry::EePathWindow {
            top: bounds[1],
            left: bounds[0],
            bottom: bounds[3],
            right: bounds[2],
        };
        // SAFETY: a live unit, the live map, the modifier made here
        let path = unsafe {
            crate::astar::pm_entry::find_path(
                unit,
                map,
                (from[0], from[1]),
                (to[0], to[1]),
                window,
                0xb,
                limit as i32,
                modifier as u64,
            )
        };
        // SAFETY: made above (or null)
        unsafe { crate::astar::modifier_obj::ee_astar_modifier_release(modifier) };
        path.first().map(|p| [p.x, p.y])
    }
    fn can_take(&mut self, container: u64, unit: u64, kind: u32) {
        world(WORLD_CAN_TAKE, container, unit, 0, kind as i32, 0, 0.0);
    }
    fn deposit_factor(&mut self) -> f32 {
        world_f(WORLD_F_DEPOSIT_FACTOR, 0, 0, 0.0)
    }
    fn last_resource(&mut self, unit: u64) -> u64 {
        world(WORLD_LAST_RESOURCE, unit, 0, 0, 0, 0, 0.0)
    }
    fn distance_squared_to_unit(&mut self, complex: u64, other: u64) -> f32 {
        crate::units::unit_geom::distance_squared_to_unit_of(complex, other)
    }
    fn deposit_effect(&mut self, unit: u64) {
        world(WORLD_DEPOSIT_EFFECT, unit, 0, 0, 0, 0, 0.0);
    }
    fn add_resource(&mut self, container: u64, unit: u64, amount: i32, carried: i32, near: bool, bonus: f32) {
        world(WORLD_ADD_RESOURCE, container, unit, u64::from(near), amount, carried, bonus);
    }
    fn statistic(&mut self, container: u64, series: i32, amount: i32) {
        world(WORLD_STATISTIC, container, 0, 0, series, amount, 0.0);
    }
    fn editor_transport_takes(&mut self, player: u64, unit_type: i32) -> bool {
        uu_world_ops::editor_transport_takes(&mut Ops, player, unit_type)
    }
    fn region_units(&mut self, x: i32, y: i32) -> Vec<u64> {
        with_regions(|r| r.region(x as u32, y as u32).cloned().unwrap_or_default()).unwrap_or_default()
    }
}

/// `class->GetSurroundingTiles(unit, tiles, corners, false)` (ucn_noted.rs) into a fresh C++ list, as the
/// originals' locals: the tiles.
pub(crate) fn surrounding_tiles_of(class: u64, unit: u64, corners: i32) -> Vec<Tile> {
    // SAFETY: a live unit and class; the list lives until its delete
    unsafe {
        let list = ee_units_uu_host_tiles_new();
        crate::units::ucn_noted::ee_units_ucn_surrounding_tiles(class, unit, list as usize as u64, corners, false);
        let tiles = tiles_of(list);
        ee_units_uu_host_tiles_delete(list);
        tiles
    }
}

/// Tiles as `U2DPoint<long>` holds them (`long` pairs: 32 bits each on Windows, 64 elsewhere).
#[allow(clippy::unnecessary_cast)]
fn long_pairs(tiles: &[Tile]) -> Vec<[c_long; 2]> {
    tiles.iter().map(|t| [t[0] as c_long, t[1] as c_long]).collect()
}

/// A `std::vector<U2DPoint<long> >`'s tiles, read in place: a vector's first two words are its begin and end
/// (EEWorldLayout.cpp checks that), a tile two longs.
///
/// # Safety
/// `v` points to a live vector of tiles.
#[allow(clippy::unnecessary_cast)]
pub unsafe fn tiles_of(v: *const c_void) -> Vec<Tile> {
    // SAFETY: the caller's contract; [begin, end) holds the vector's tiles
    unsafe {
        let words = v as *const *const [c_long; 2];
        let (begin, end) = (*words, *words.add(1));
        if begin.is_null() {
            return Vec::new();
        }
        std::slice::from_raw_parts(begin, end.offset_from(begin) as usize)
            .iter()
            .map(|t| [t[0] as i32, t[1] as i32])
            .collect()
    }
}

/// Replaces a `std::vector<U2DPoint<long> >`'s tiles.
///
/// # Safety
/// `v` points to a live vector of tiles.
pub unsafe fn set_tiles(v: *mut c_void, tiles: &[Tile]) {
    let tiles = long_pairs(tiles);
    // SAFETY: the caller's contract
    unsafe { ee_units_uu_host_tiles_set(v, tiles.as_ptr(), tiles.len() as u32) }
}

/// A `std::vector<EEUnit*>`'s units.
///
/// # Safety
/// `v` points to a live vector of units.
pub unsafe fn units_of(v: *const c_void) -> Vec<u64> {
    // SAFETY: the caller's contract; the buffer holds the vector's length
    unsafe {
        let n = ee_units_uu_host_units_len(v) as usize;
        let mut out = vec![0; n];
        if n > 0 {
            ee_units_uu_host_units_get(v, out.as_mut_ptr());
        }
        out
    }
}

/// A fresh, empty `std::vector<EEUnit*>` (its owner deletes it: [`units_vector_delete`]).
pub fn units_vector_new() -> u64 {
    // SAFETY: a plain allocation
    unsafe { ee_units_uu_host_units_new() as usize as u64 }
}

/// Deletes a vector of [`units_vector_new`].
///
/// # Safety
/// `v` a vector of [`units_vector_new`], not used after.
pub unsafe fn units_vector_delete(v: u64) {
    // SAFETY: the caller's contract
    unsafe { ee_units_uu_host_units_delete(v as usize as *mut c_void) }
}

/// `f` on a fresh `std::vector<EEUnit*>` holding `units` (a body's local list; deleted after).
pub fn with_units_vector<R>(units: &[u64], f: impl FnOnce(u64) -> R) -> R {
    // SAFETY: a fresh vector, live until its delete below
    unsafe {
        let v = units_vector_new();
        set_units(v as usize as *mut c_void, units);
        let r = f(v);
        units_vector_delete(v);
        r
    }
}

/// Replaces a `std::vector<EEUnit*>`'s units.
///
/// # Safety
/// `v` points to a live vector of units.
pub unsafe fn set_units(v: *mut c_void, units: &[u64]) {
    // SAFETY: the caller's contract
    unsafe { ee_units_uu_host_units_set(v, units.as_ptr(), units.len() as u32) }
}

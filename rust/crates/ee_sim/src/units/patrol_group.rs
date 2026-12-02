//! The patrol group's bodies (`EEPPatrolGroup`, Physics Thread/EEPPatrolGroup.cpp 0x16066d..0x16100f; the physics
//! models' lane, round 2): the patrol points a group of units walks. The C++ class stays the type its holders use
//! (a reference-counted object whose members, the point list, the id and the two flags, they read); every member
//! function's body is here, over [`PatrolGroupHost`]: the group's fields, the points' units, the map's tiles, the
//! path point's creation and death, the player's selection and the saved game's typed calls.
//!
//! The id counter (`0x531d8c`) is Rust's: [`next_id`], [`reset_ids`], the saved game's raise.
//!
//! Points are handles (the units' addresses). Between `Load` and `RepairPointers` a point is the saved id in the
//! pointer's place, as the original kept it (`USavedID` reads it back as its low 32 bits).

use std::sync::atomic::{AtomicU32, Ordering};

/// The patrol group's fields that the bodies read and write (`mID`, `mIsLoop`, `mIsTownPatrol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupFields {
    pub id: u32,
    pub is_loop: bool,
    pub is_town_patrol: bool,
}

/// The C++ the bodies call (the FFI adapter; the tests' mock).
pub trait PatrolGroupHost {
    /// the group's `mPatrolPoints` and its replacement
    fn points(&mut self, group: u64) -> Vec<u64>;
    fn set_points(&mut self, group: u64, points: &[u64]);
    /// the group's `mID`, `mIsLoop`, `mIsTownPatrol` and their store
    fn fields(&mut self, group: u64) -> GroupFields;
    fn set_fields(&mut self, group: u64, fields: GroupFields);
    /// a point unit's `GetTileX()`, `GetTileY()` (its `GetTile()`)
    fn unit_tile(&mut self, unit: u64) -> (i64, i64);
    /// a unit's `DistanceSquaredToTileXY(x, y)`
    fn distance_squared_to_tile(&mut self, unit: u64, x: i64, y: i64) -> f32;
    /// the map's tile at `((long)x, (long)y)`: its `GetHeight()` and whether it `HasUnit(probe)` (probe 0: not asked)
    fn tile_at(&mut self, x: f32, y: f32, probe: u64) -> (f32, bool);
    /// a new path point unit (`gUnitClassTable[kUnitTypePathPoint]->CreateUnit((long)x, (long)y, player, 0, NULL)`)
    /// with `SetPatrolGroup(group)`
    fn create_point(&mut self, group: u64, x: f32, y: f32, player: u32) -> u64;
    /// a unit's `SetPatrolGroup(group)` (0: NULL) and its `GetPatrolGroup()`
    fn set_patrol_group(&mut self, unit: u64, group: u64);
    fn patrol_group_of(&mut self, unit: u64) -> u64;
    /// the unit's `Kill(1, 0, 0)` (when `kill`), then its player's `KillUnit(unit, false)`
    fn kill_unit(&mut self, unit: u64, kill: bool);
    /// the unit's player's `RemovePatrolGroup(group)` (may free the group: nothing reads it after)
    fn remove_from_player(&mut self, unit: u64, group: u64);
    /// the player's `TrySelectUnit(unit, flag)`
    fn try_select(&mut self, player: u64, unit: u64, flag: bool) -> bool;
    /// a point's `mUnitID`; the world's complex unit of an id (`EEUnitCast<EEComplexUnit>(GetUnit(id))`, 0: none)
    fn unit_id(&mut self, unit: u64) -> u32;
    fn find_unit(&mut self, id: u32) -> u64;
    /// `EESaveHasLiveState(major, minor)`
    fn live_state(&mut self, major: u32, minor: u32) -> bool;
    /// the file's typed calls (`unsigned long`, `bool`): the result code; a read gives back what the file left in
    /// the value it was handed
    fn write_u32(&mut self, value: u32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
    fn read_u32(&mut self, value: &mut u32) -> i32;
    fn read_bool(&mut self, value: &mut bool) -> i32;
}

/// `kErrorOK`
const OK: i32 = 0;

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// The constructor's id: the counter's next value (`mID = sPatrolGroupID++`).
pub fn next_id() -> u32 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// `ResetIDs` (0x160cdc): ids restart at 0.
pub fn reset_ids() {
    NEXT_ID.store(0, Ordering::Relaxed);
}

/// The counter (the saved game's copy; the tests).
pub fn current_id() -> u32 {
    NEXT_ID.load(Ordering::Relaxed)
}

/// `~EEPPatrolGroup` (0x1606cc): every point is detached and killed, the list emptied.
pub fn destroy(group: u64, host: &mut dyn PatrolGroupHost) {
    let points = host.points(group);
    for unit in points {
        host.set_patrol_group(unit, 0);
        host.kill_unit(unit, false);
    }
    host.set_points(group, &[]);
}

/// `AddPoint` (0x160727): a point at the end at the tile's height; a point on the first point's tile closes the loop
/// instead.
pub fn add_point(group: u64, x: f32, y: f32, player: u32, host: &mut dyn PatrolGroupHost) {
    let points = host.points(group);
    let probe = points.first().copied().unwrap_or(0);
    let (height, has) = host.tile_at(x, y, probe);
    if !points.is_empty() && has {
        let mut f = host.fields(group);
        f.is_loop = true;
        host.set_fields(group, f);
    } else {
        append_point(group, [x, y, height], player, host);
    }
}

/// `AppendPatrolPoint` (0x1607c8): after the last point.
pub fn append_point(group: u64, point: [f32; 3], player: u32, host: &mut dyn PatrolGroupHost) {
    let last = host.points(group).last().copied().unwrap_or(0);
    insert_point(group, point, player, last, host);
}

/// `GetNearest` (0x1607f4): the point nearest to the tile, the first of equals; 0 when there is none.
pub fn nearest(group: u64, x: i64, y: i64, host: &mut dyn PatrolGroupHost) -> u64 {
    let points = host.points(group);
    nearest_of(&points, x, y, host)
}

fn nearest_of(points: &[u64], x: i64, y: i64, host: &mut dyn PatrolGroupHost) -> u64 {
    let Some(&first) = points.first() else {
        return 0;
    };
    let mut result = first;
    for &unit in &points[1..] {
        let distance = host.distance_squared_to_tile(unit, x, y);
        if host.distance_squared_to_tile(result, x, y) > distance {
            result = unit;
        }
    }
    result
}

/// `IndexOf` (0x1608db): the point's index, else the index of the point nearest to the unit's tile (the list's size
/// when there is none).
pub fn index_of(group: u64, unit: u64, host: &mut dyn PatrolGroupHost) -> usize {
    let points = host.points(group);
    index_in(&points, unit, host)
}

fn index_in(points: &[u64], unit: u64, host: &mut dyn PatrolGroupHost) -> usize {
    if let Some(i) = points.iter().position(|&p| p == unit) {
        return i;
    }
    let (x, y) = host.unit_tile(unit);
    let near = nearest_of(points, x, y, host);
    if near != 0 {
        if let Some(i) = points.iter().position(|&p| p == near) {
            return i;
        }
    }
    points.len()
}

/// `GetNext` (0x16085d): the point after the unit's (the first for none); the first again in a loop or a one-point
/// patrol, else 0 past the end.
pub fn next(group: u64, unit: u64, host: &mut dyn PatrolGroupHost) -> u64 {
    let points = host.points(group);
    if points.is_empty() {
        return 0;
    }
    if unit == 0 {
        return points[0];
    }
    let index = index_in(&points, unit, host);
    if index + 1 < points.len() {
        points[index + 1]
    } else if host.fields(group).is_loop || points.len() == 1 {
        points[0]
    } else {
        0
    }
}

/// `GetPrevious` (0x16098a): the point before the unit's (the first for none); the last in a loop, else 0 at the
/// start.
pub fn previous(group: u64, unit: u64, host: &mut dyn PatrolGroupHost) -> u64 {
    let points = host.points(group);
    if points.is_empty() {
        return 0;
    }
    if unit == 0 {
        return points[0];
    }
    let index = index_in(&points, unit, host);
    if index > 0 {
        points[index - 1]
    } else if host.fields(group).is_loop {
        points[points.len() - 1]
    } else {
        0
    }
}

/// `GetLast` (0x16363e): the last point, 0 when there is none.
pub fn last(group: u64, host: &mut dyn PatrolGroupHost) -> u64 {
    host.points(group).last().copied().unwrap_or(0)
}

/// `InsertPatrolPointAt` (0x1609e4): a point at the map position, at its tile's height, after the unit's.
pub fn insert_point_at(group: u64, x: f32, y: f32, player: u32, after: u64, host: &mut dyn PatrolGroupHost) {
    let (height, _) = host.tile_at(x, y, 0);
    insert_point(group, [x, y, height], player, after, host);
}

/// `InsertPatrolPoint` (0x160a58): a new path point unit at the spot, after the given point (at the end for none).
pub fn insert_point(group: u64, point: [f32; 3], player: u32, after: u64, host: &mut dyn PatrolGroupHost) {
    let unit = host.create_point(group, point[0], point[1], player);
    let mut points = host.points(group);
    let at = if after != 0 { (index_in(&points, after, host) + 1).min(points.len()) } else { points.len() };
    points.insert(at, unit);
    host.set_points(group, &points);
}

/// `RemoveUnit` (0x160b72): drops the point; the player releases the group once it has none.
pub fn remove_unit(group: u64, unit: u64, host: &mut dyn PatrolGroupHost) {
    let mut points = host.points(group);
    if let Some(i) = points.iter().position(|&p| p == unit) {
        points.remove(i);
    }
    host.set_points(group, &points);
    if points.is_empty() {
        host.remove_from_player(unit, group);
    }
}

/// `Select` (0x160d70): the points selected for the player, up to the first that cannot be.
pub fn select(group: u64, player: u64, flag: bool, host: &mut dyn PatrolGroupHost) {
    let points = host.points(group);
    for unit in points {
        if !host.try_select(player, unit, flag) {
            break;
        }
    }
}

/// `SetPatrolPoints` (0x160da9): the route replaced by the tiles: points on no listed tile are killed, missing ones
/// added, the points ordered as listed, as a closed loop.
pub fn set_points(group: u64, tiles: &[(i64, i64)], player: u32, host: &mut dyn PatrolGroupHost) {
    let mut points = host.points(group);
    let mut i = 0;
    while i < points.len() {
        let unit = points[i];
        let tile = host.unit_tile(unit);
        if !tiles.contains(&tile) {
            host.set_patrol_group(unit, 0);
            host.kill_unit(unit, true);
            points.remove(i);
            host.set_points(group, &points);
        } else {
            i += 1;
        }
    }
    for &(x, y) in tiles {
        let points = host.points(group);
        if find_on_tile(&points, (x, y), host).is_none() {
            add_point(group, x as f32, y as f32, player, host);
        }
    }
    let points = host.points(group);
    let mut kept = Vec::with_capacity(tiles.len());
    for &tile in tiles {
        // the original dereferences find_if's result unchecked; every listed tile has its point by now
        if let Some(unit) = find_on_tile(&points, tile, host) {
            kept.push(unit);
        }
    }
    host.set_points(group, &kept);
    let mut f = host.fields(group);
    f.is_loop = true;
    host.set_fields(group, f);
}

fn find_on_tile(points: &[u64], tile: (i64, i64), host: &mut dyn PatrolGroupHost) -> Option<u64> {
    points.iter().copied().find(|&unit| host.unit_tile(unit) == tile)
}

/// `Load` (0x160ade): the id, the point ids (kept in the points' places for `RepairPointers`) and the loop flag;
/// from save 0.254 the town flag and the id counter (raised to it). The first read error.
pub fn load(group: u64, major: u32, minor: u32, host: &mut dyn PatrolGroupHost) -> i32 {
    let mut f = host.fields(group);
    let mut count = 0u32;
    let mut result = host.read_u32(&mut f.id);
    if result == OK {
        result = host.read_u32(&mut count);
        if result == OK {
            let mut points = Vec::new();
            host.set_points(group, &points);
            let mut i = 0;
            while i < count && result == OK {
                let mut id = u32::MAX;
                result = host.read_u32(&mut id);
                if result == OK {
                    points.push(u64::from(id));
                }
                i += 1;
            }
            host.set_points(group, &points);
            if result == OK {
                result = host.read_bool(&mut f.is_loop);
            }
            if result == OK && host.live_state(major, minor) {
                result = host.read_bool(&mut f.is_town_patrol);
                let mut next = 0u32;
                if result == OK {
                    result = host.read_u32(&mut next);
                }
                if result == OK && next > current_id() {
                    NEXT_ID.store(next, Ordering::Relaxed);
                }
            }
        }
    }
    host.set_fields(group, f);
    result
}

/// `RepairPointers` (0x160bf2): the loaded ids back to point units, claiming those of no group or another; 3 at the
/// first id with no unit.
pub fn repair_pointers(group: u64, host: &mut dyn PatrolGroupHost) -> i32 {
    let ids: Vec<u32> = host.points(group).iter().map(|&p| p as u32).collect();
    let mut points = Vec::new();
    host.set_points(group, &points);
    let mut result = 0;
    for id in ids {
        if result != 0 {
            break;
        }
        let unit = host.find_unit(id);
        if unit != 0 {
            if host.patrol_group_of(unit) != group {
                host.set_patrol_group(unit, group);
            }
            points.push(unit);
            host.set_points(group, &points);
        } else {
            result = 3;
        }
    }
    result
}

/// `Save` (0x160ce4): the id, the point unit ids, the loop flag; from save 0.254 the town flag and the id counter.
/// The first write error.
pub fn save(group: u64, major: u32, minor: u32, host: &mut dyn PatrolGroupHost) -> i32 {
    let f = host.fields(group);
    let mut result = host.write_u32(f.id);
    if result != OK {
        return result;
    }
    let points = host.points(group);
    result = host.write_u32(points.len() as u32);
    if result != OK {
        return result;
    }
    for &unit in &points {
        if result != OK {
            break;
        }
        let id = host.unit_id(unit);
        result = host.write_u32(id);
    }
    if result == OK {
        result = host.write_bool(f.is_loop);
    }
    if result == OK && host.live_state(major, minor) {
        result = host.write_bool(f.is_town_patrol);
        if result == OK {
            result = host.write_u32(current_id());
        }
    }
    result
}

// ---- the group's state (the units' state lane, round 1: the C++ class is gone; a group is this object)

/// A patrol group: its reference count (`UReferenceCounter`'s, 1 when made), its points (unit handles; between a
/// load and `RepairPointers` the saved ids in their place) and its fields. Its handle is the box's address; the C++
/// holders keep `EEPPatrolGroup*` (ee/EEPPatrolGroup.h: a name for this type).
#[derive(Debug)]
pub struct EeUnitsPatrolGroup {
    refs: u64,
    points: Vec<u64>,
    fields: GroupFields,
}

/// The group behind a handle, for one access (no borrow outlives the closure, so a host call may come back).
fn with_group<R>(group: u64, f: impl FnOnce(&mut EeUnitsPatrolGroup) -> R) -> R {
    // SAFETY: a live group's handle (the C++ holders' contract); the borrow ends inside `f`
    f(unsafe { &mut *(group as usize as *mut EeUnitsPatrolGroup) })
}

/// `new EEPPatrolGroup`: an empty, open group with the counter's next id and one reference.
pub fn new_group() -> u64 {
    let g = Box::new(EeUnitsPatrolGroup {
        refs: 1,
        points: Vec::new(),
        fields: GroupFields { id: next_id(), is_loop: false, is_town_patrol: false },
    });
    Box::into_raw(g) as usize as u64
}

/// `Reference()`
pub fn reference(group: u64) {
    with_group(group, |g| g.refs = g.refs.wrapping_add(1));
}

/// `Dereference()`: at 0 the destructor's body (`~EEPPatrolGroup`), then the object freed; true when freed. A
/// reference given back while the body runs (a point's `SetPatrolGroup(NULL)`) wraps the count past 0, as the
/// original's `unsigned long` did, and frees nothing.
pub fn dereference(group: u64, host: &mut dyn PatrolGroupHost) -> bool {
    let left = with_group(group, |g| {
        g.refs = g.refs.wrapping_sub(1);
        g.refs
    });
    if left != 0 {
        return false;
    }
    destroy(group, host);
    // SAFETY: the box made by new_group, no longer held by anyone
    drop(unsafe { Box::from_raw(group as usize as *mut EeUnitsPatrolGroup) });
    true
}

/// The state's side of a host: a group's points and fields are the object's own.
pub fn group_points(group: u64) -> Vec<u64> {
    with_group(group, |g| g.points.clone())
}
pub fn set_group_points(group: u64, points: &[u64]) {
    with_group(group, |g| g.points = points.to_vec());
}
pub fn group_fields(group: u64) -> GroupFields {
    with_group(group, |g| g.fields)
}
pub fn set_group_fields(group: u64, fields: GroupFields) {
    with_group(group, |g| g.fields = fields);
}

// ee_game's body the route's unit removal calls (resolved in the game's library: ee_game is above ee_sim)
/// cbindgen:ignore
#[cfg(not(test))]
mod game_calls {
    extern "C" {
        /// `RTSPlayer::KillUnit(unit, force)` (ee_game rts units.rs)
        #[link_name = "ee_rts_player_kill_unit"]
        pub(super) fn g_rts_player_kill_unit(player: *mut std::ffi::c_void, unit: *mut std::ffi::c_void, force: bool);
    }
}
#[cfg(not(test))]
use game_calls::g_rts_player_kill_unit;

/// The object as the units' C calls take it.
#[cfg(not(test))]
fn vp(obj: u64) -> *mut std::ffi::c_void {
    obj as usize as *mut std::ffi::c_void
}

/// `kUnitTypePathPoint`
#[cfg(not(test))]
const UNIT_TYPE_PATH_POINT: usize = 0xdf;

/// Unit `unit`'s view (`f` over it; the default for none).
#[cfg(not(test))]
fn with_view<R: Default>(unit: u64, f: impl FnOnce(&crate::world::UnitView<'_>) -> R) -> R {
    // SAFETY: the patrol group's calls run inside the C++ caller's hold of the world; `unit` is a live unit
    let t = unsafe { crate::world::WorldRead::begin() };
    unsafe { crate::world::UnitView::of(&t, unit) }.map_or_else(R::default, |u| f(&u))
}

/// A route's points (`mPatrolPoints`, unit handles; the dry host's route words, dry.rs).
#[cfg(not(test))]
pub(crate) fn host_points(group: u64) -> Vec<u64> {
    group_points(group)
}

/// The FFI adapter: the units' bodies, the world's views and the file the call was handed (an `FSFile*`, 0 when
/// none).
#[cfg(not(test))]
struct Ffi {
    file: u64,
}

#[cfg(not(test))]
impl Ffi {
    fn file(&self) -> ee_base::fs::cppfile::CppFile {
        ee_base::fs::cppfile::CppFile(self.file as usize as *mut std::ffi::c_void)
    }
}

#[cfg(not(test))]
impl PatrolGroupHost for Ffi {
    fn points(&mut self, group: u64) -> Vec<u64> {
        group_points(group)
    }
    fn set_points(&mut self, group: u64, points: &[u64]) {
        set_group_points(group, points)
    }
    fn fields(&mut self, group: u64) -> GroupFields {
        group_fields(group)
    }
    fn set_fields(&mut self, group: u64, fields: GroupFields) {
        set_group_fields(group, fields)
    }
    fn unit_tile(&mut self, unit: u64) -> (i64, i64) {
        // `GetTileX()`, `GetTileY()`
        with_view(unit, |u| u.tile_xy())
    }
    fn distance_squared_to_tile(&mut self, unit: u64, x: i64, y: i64) -> f32 {
        // the unit's location's squared distance to the tile's centre
        let m = with_view(unit, |u| u.transform());
        crate::units::u12a_small::distance_squared_to_tile(
            [m[0][3], m[1][3]],
            x as i32 as std::ffi::c_long,
            y as i32 as std::ffi::c_long,
        )
    }
    fn tile_at(&mut self, x: f32, y: f32, probe: u64) -> (f32, bool) {
        // the map's tile at ((long)x, (long)y): its height; whether it `HasUnit(probe)` (AddPoint's first point)
        // SAFETY: as [`with_view`]
        let t = unsafe { crate::world::WorldRead::begin() };
        let tile = crate::world::WorldView::global(&t)
            .and_then(|w| w.map())
            .and_then(|m| m.tile(x as std::ffi::c_long as i64, y as std::ffi::c_long as i64));
        let has = |tile: &crate::world::view::TileView<'_>| tile.units().any(|u| u.is_some_and(|u| u.handle() == probe));
        (tile.as_ref().map_or(0.0, |tile| tile.height()), probe != 0 && tile.as_ref().is_some_and(has))
    }
    fn create_point(&mut self, group: u64, x: f32, y: f32, player: u32) -> u64 {
        // a path point of the player's at the point (`CreateUnit`), its complex unit, its group set
        // `CreateUnit` of `gUnitClassTable[kUnitTypePathPoint]` at ((long)x, (long)y) for the player
        let class = {
            // SAFETY: as [`with_view`]
            let t = unsafe { crate::world::WorldRead::begin() };
            crate::world::view::ClassView::by_index(&t, UNIT_TYPE_PATH_POINT).map_or(0, |c| c.handle())
        };
        let at = (x as std::ffi::c_long as u32 as u64 | ((y as std::ffi::c_long as u32 as u64) << 32)) as i64;
        let owner = player as std::ffi::c_long as i64 * 2;
        // SAFETY: the live class; the body creates the unit
        let created = unsafe {
            crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                crate::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT,
                vp(class),
                std::ptr::null_mut(),
                0,
                at,
                owner,
                std::ptr::null_mut(),
            )
        } as u64;
        let unit = with_view(created, |u| u.complex_unit_handle());
        self.set_patrol_group(unit, group);
        unit
    }
    fn set_patrol_group(&mut self, unit: u64, group: u64) {
        // SAFETY: a live complex unit
        unsafe {
            crate::units::cu_body::game::ee_units_cu_body(
                crate::units::cu_world::EE_UNITS_CU_DO_SET_PATROL_GROUP,
                vp(unit),
                group as i64,
                0,
                0,
            )
        };
    }
    fn patrol_group_of(&mut self, unit: u64) -> u64 {
        with_view(unit, |u| u.patrol_group_handle())
    }
    fn kill_unit(&mut self, unit: u64, kill: bool) {
        if kill {
            // SAFETY: a live unit's `Kill(true)`
            unsafe {
                crate::units::unit_calls::game::ee_units_unit_call(
                    crate::units::unit_calls::EE_UNITS_VC_KILL,
                    vp(unit),
                    1,
                    0,
                    0,
                    0,
                )
            };
        }
        let player = with_view(unit, |u| u.player().map_or(0, |p| p.handle()));
        // SAFETY: the unit and its owner are live
        unsafe { g_rts_player_kill_unit(vp(player), vp(unit), false) };
    }
    fn remove_from_player(&mut self, unit: u64, group: u64) {
        let player = with_view(unit, |u| u.player().map_or(0, |p| p.handle()));
        // SAFETY: the unit's live owner
        unsafe {
            crate::units::player_rest::game::ee_units_player_rest(
                vp(player),
                crate::units::player_rest::EE_UNITS_PLAYER_REST_REMOVE_PATROL,
                group,
                0,
                0,
            )
        };
    }
    fn try_select(&mut self, player: u64, unit: u64, flag: bool) -> bool {
        // SAFETY: the live player and unit
        unsafe {
            crate::units::group_host::ee_units_selection(
                vp(player),
                1,
                vp(unit),
                0,
                std::ptr::null(),
                0,
                flag,
                false,
            )
        }
    }
    // `c_ulong` is 64 bits off Windows: the cast is needed there
    #[allow(clippy::unnecessary_cast)]
    fn unit_id(&mut self, unit: u64) -> u32 {
        // the unit's record (units round 15)
        unsafe { (*crate::units::rec::rts(unit)).mUnitID as u32 }
    }
    fn find_unit(&mut self, id: u32) -> u64 {
        crate::world::game_hooks::world_complex(id)
    }
    fn live_state(&mut self, major: u32, minor: u32) -> bool {
        crate::save_versions::EESaveHasLiveState(major as std::ffi::c_ulong, minor as std::ffi::c_ulong)
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        ee_base::fs::FsWrite::write_u32(&mut self.file(), value)
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file().write_bool(value)
    }
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        ee_base::fs::FsFile::read_u32(&mut self.file(), value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        self.file().read_bool(value)
    }
}

/// The members' operations of [`run`].
pub const EE_UNITS_PG_OP_NEW_ID: i32 = 0;
pub const EE_UNITS_PG_OP_RESET_IDS: i32 = 1;
pub const EE_UNITS_PG_OP_DESTROY: i32 = 2;
pub const EE_UNITS_PG_OP_ADD_POINT: i32 = 3;
pub const EE_UNITS_PG_OP_APPEND: i32 = 4;
pub const EE_UNITS_PG_OP_NEAREST: i32 = 5;
pub const EE_UNITS_PG_OP_INDEX_OF: i32 = 6;
pub const EE_UNITS_PG_OP_NEXT: i32 = 7;
pub const EE_UNITS_PG_OP_PREVIOUS: i32 = 8;
pub const EE_UNITS_PG_OP_LAST: i32 = 9;
pub const EE_UNITS_PG_OP_INSERT_AT: i32 = 10;
pub const EE_UNITS_PG_OP_INSERT: i32 = 11;
pub const EE_UNITS_PG_OP_REMOVE: i32 = 12;
pub const EE_UNITS_PG_OP_SELECT: i32 = 13;
pub const EE_UNITS_PG_OP_LOAD: i32 = 14;
pub const EE_UNITS_PG_OP_REPAIR: i32 = 15;
pub const EE_UNITS_PG_OP_SAVE: i32 = 16;

/// One call's arguments: a unit (or player, or file), a point, two integers (a player id, tile x/y, a flag, a save's
/// version).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EeUnitsPgArgs {
    pub unit: u64,
    pub file: u64,
    pub point: [f32; 3],
    pub a: i32,
    pub b: i32,
}

/// Every member's body by its operation (`EE_UNITS_PG_OP_*`) over a host (the tests drive it with their mock).
pub fn run(op: i32, group: u64, args: EeUnitsPgArgs, host: &mut dyn PatrolGroupHost) -> u64 {
    let [x, y, z] = args.point;
    match op {
        EE_UNITS_PG_OP_NEW_ID => u64::from(next_id()),
        EE_UNITS_PG_OP_RESET_IDS => {
            reset_ids();
            0
        }
        EE_UNITS_PG_OP_DESTROY => {
            destroy(group, host);
            0
        }
        EE_UNITS_PG_OP_ADD_POINT => {
            add_point(group, x, y, args.a as u32, host);
            0
        }
        EE_UNITS_PG_OP_APPEND => {
            append_point(group, args.point, args.a as u32, host);
            0
        }
        EE_UNITS_PG_OP_NEAREST => nearest(group, i64::from(args.a), i64::from(args.b), host),
        EE_UNITS_PG_OP_INDEX_OF => index_of(group, args.unit, host) as u64,
        EE_UNITS_PG_OP_NEXT => next(group, args.unit, host),
        EE_UNITS_PG_OP_PREVIOUS => previous(group, args.unit, host),
        EE_UNITS_PG_OP_LAST => last(group, host),
        EE_UNITS_PG_OP_INSERT_AT => {
            insert_point_at(group, x, y, args.a as u32, args.unit, host);
            0
        }
        EE_UNITS_PG_OP_INSERT => {
            insert_point(group, [x, y, z], args.a as u32, args.unit, host);
            0
        }
        EE_UNITS_PG_OP_REMOVE => {
            remove_unit(group, args.unit, host);
            0
        }
        EE_UNITS_PG_OP_SELECT => {
            select(group, args.unit, args.a != 0, host);
            0
        }
        EE_UNITS_PG_OP_LOAD => load(group, args.a as u32, args.b as u32, host) as u32 as u64,
        EE_UNITS_PG_OP_REPAIR => repair_pointers(group, host) as u32 as u64,
        EE_UNITS_PG_OP_SAVE => save(group, args.a as u32, args.b as u32, host) as u32 as u64,
        _ => 0,
    }
}

/// `SetPatrolPoints`'s tiles (`inPoints`, U2DPoint<long> pairs) for the group of player `player`.
///
/// # Safety
/// `tiles` holds `count` (x, y) pairs of `long`s (or is null with `count` 0), valid for the call.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_set_points(
    group: *mut EeUnitsPatrolGroup,
    tiles: *const std::ffi::c_long,
    count: u32,
    player: u32,
) {
    let pairs: Vec<(i64, i64)> = if tiles.is_null() || count == 0 {
        Vec::new()
    } else {
        // SAFETY: the function's contract
        let raw = unsafe { std::slice::from_raw_parts(tiles, count as usize * 2) };
        raw.chunks(2).map(|c| (c[0] as i64, c[1] as i64)).collect()
    };
    set_points(group as usize as u64, &pairs, player, &mut Ffi { file: 0 });
}

// ---- the class's members as entry points (the C++ class is gone; every holder calls these). For each: `group` is a
// live group's handle (`EEPPatrolGroup*`), the units live complex units, a file a live `FSFile*`.

#[cfg(not(test))]
fn g(group: *mut EeUnitsPatrolGroup) -> u64 {
    group as usize as u64
}

#[cfg(not(test))]
fn ptr(unit: u64) -> *mut std::ffi::c_void {
    unit as usize as *mut std::ffi::c_void
}

#[cfg(not(test))]
fn h(unit: *mut std::ffi::c_void) -> u64 {
    unit as usize as u64
}

/// `new EEPPatrolGroup` (one reference)
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn ee_units_pg_new() -> *mut EeUnitsPatrolGroup {
    new_group() as usize as *mut EeUnitsPatrolGroup
}
/// `Reference()`
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_reference(group: *mut EeUnitsPatrolGroup) {
    reference(g(group));
}
/// `Dereference()` (the last one detaches and kills the points and frees the group)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_dereference(group: *mut EeUnitsPatrolGroup) {
    dereference(g(group), &mut Ffi { file: 0 });
}
/// `mID`, `mIsLoop`, `mIsTownPatrol`, `mPatrolPoints.size()`, `mPatrolPoints[i]` (null past the end)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_id(group: *const EeUnitsPatrolGroup) -> std::os::raw::c_ulong {
    group_fields(g(group as *mut _)).id as std::os::raw::c_ulong
}
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_is_loop(group: *const EeUnitsPatrolGroup) -> bool {
    group_fields(g(group as *mut _)).is_loop
}
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_is_town_patrol(group: *const EeUnitsPatrolGroup) -> bool {
    group_fields(g(group as *mut _)).is_town_patrol
}
/// `mIsTownPatrol = value` (EETown's patrols)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_set_town_patrol(group: *mut EeUnitsPatrolGroup, value: bool) {
    let mut f = group_fields(g(group));
    f.is_town_patrol = value;
    set_group_fields(g(group), f);
}
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_point_count(group: *const EeUnitsPatrolGroup) -> std::os::raw::c_ulong {
    with_group(g(group as *mut _), |p| p.points.len()) as std::os::raw::c_ulong
}
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_point(group: *const EeUnitsPatrolGroup, index: usize) -> *mut std::ffi::c_void {
    ptr(with_group(g(group as *mut _), |p| p.points.get(index).copied().unwrap_or(0)))
}
/// `ResetIDs()`
#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn ee_units_pg_reset_ids() {
    reset_ids();
}
/// `AddPoint(point, player)`
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_add_point(group: *mut EeUnitsPatrolGroup, x: f32, y: f32, player: u32) {
    add_point(g(group), x, y, player, &mut Ffi { file: 0 });
}
/// `InsertPatrolPointAt(point, player, after)`
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_insert_at(
    group: *mut EeUnitsPatrolGroup,
    x: f32,
    y: f32,
    player: u32,
    after: *mut std::ffi::c_void,
) {
    insert_point_at(g(group), x, y, player, h(after), &mut Ffi { file: 0 });
}
/// `GetNearest(x, y)` (null: no point)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_nearest(group: *mut EeUnitsPatrolGroup, x: i32, y: i32) -> *mut std::ffi::c_void {
    ptr(nearest(g(group), i64::from(x), i64::from(y), &mut Ffi { file: 0 }))
}
/// `GetNext(unit)` (null: past the end)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_next(
    group: *mut EeUnitsPatrolGroup,
    unit: *mut std::ffi::c_void,
) -> *mut std::ffi::c_void {
    ptr(next(g(group), h(unit), &mut Ffi { file: 0 }))
}
/// `GetPrevious(unit)` (null: before the start)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_previous(
    group: *mut EeUnitsPatrolGroup,
    unit: *mut std::ffi::c_void,
) -> *mut std::ffi::c_void {
    ptr(previous(g(group), h(unit), &mut Ffi { file: 0 }))
}
/// `GetLast()` (null: none)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_last(group: *mut EeUnitsPatrolGroup) -> *mut std::ffi::c_void {
    ptr(last(g(group), &mut Ffi { file: 0 }))
}
/// `RemoveUnit(unit)` (the last point gone releases the group from its player)
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_remove(group: *mut EeUnitsPatrolGroup, unit: *mut std::ffi::c_void) {
    remove_unit(g(group), h(unit), &mut Ffi { file: 0 });
}
/// `Select(player, flag)` (stops at the first point the player cannot select)
///
/// # Safety
/// See above; `player` is a live `EEPlayer*`.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_select(group: *mut EeUnitsPatrolGroup, player: *mut std::ffi::c_void, flag: bool) {
    select(g(group), h(player), flag, &mut Ffi { file: 0 });
}
/// `Load(major, minor, file)`: the first read error
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_load(
    group: *mut EeUnitsPatrolGroup,
    major: u32,
    minor: u32,
    file: *mut std::ffi::c_void,
) -> i32 {
    load(g(group), major, minor, &mut Ffi { file: h(file) })
}
/// `Save(major, minor, file)`: the first write error
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_save(
    group: *mut EeUnitsPatrolGroup,
    major: u32,
    minor: u32,
    file: *mut std::ffi::c_void,
) -> i32 {
    save(g(group), major, minor, &mut Ffi { file: h(file) })
}
/// `RepairPointers()`: 3 at the first id with no unit
///
/// # Safety
/// See above.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_pg_repair(group: *mut EeUnitsPatrolGroup) -> i32 {
    repair_pointers(g(group), &mut Ffi { file: 0 })
}

#[cfg(test)]
#[path = "patrol_group_tests.rs"]
mod tests;

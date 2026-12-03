//! The herd's game host (Rust's whole since player/tech round 10: herd_world.rs; was `ee_cp_herd_host`, EEHerd.cpp)
//! and the entry points `EEHerd`'s members forward to. Absent from a test binary.

#![cfg(not(test))]
// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use super::file::SaveFile;
use super::herd::{self, EeHerdFields, EeHerdIo, EeHerdPoint, Herd, HerdHost};
use crate::units::player_save::EeUnitsPlayerSaveFn;

struct Game {
    herd: *mut c_void,
}

impl HerdHost for Game {
    fn this(&self) -> u64 {
        self.herd as u64
    }
    fn call(&mut self, op: i32, a: u64, b: u64, io: &mut EeHerdIo) -> i64 {
        // SAFETY: the herd is live for the call; io is a live value
        if let Some(r) = unsafe { world_op(self.herd as u64, op, a, b, io) } {
            return r;
        }
        // SAFETY: as above
        unsafe { super::herd_world::cpp(self.herd as u64, op, a, b, io) }
    }
}

/// The herd's operations on its area, the continent manager and the unit registry, over their Rust records (AI
/// Thread cluster round 6). `None` for the herd's other operations (herd_world.rs).
///
/// # Safety
/// `herd` the live `EEHerd*` (its `EEAIArea*`: the first base, no vtable); `a`, `b` live units or herds as the
/// operation takes them.
unsafe fn world_op(herd: u64, op: i32, a: u64, b: u64, io: &mut EeHerdIo) -> Option<i64> {
    use crate::astar::cm_io;
    use crate::astar::continent_grid::EePoint;
    use crate::astar::hull::EeHullPoint;
    use herd::*;
    let t = crate::world::WorldRead::begin();
    let cm = crate::astar::world_view::cm();
    let (x, y) = (io.v[0], io.v[1]);
    let tiles = cm_io::area_tiles(herd) as *mut ee_base::sparse::EeSparseArray;
    Some(match op {
        EE_CP_HERD_RESOLVE => {
            let id = io.v[0] as u32;
            if id == u32::MAX {
                0
            } else {
                crate::units::ffi::ee_units_resolve(id) as i64
            }
        }
        EE_CP_HERD_AREA_POINT => {
            // area `a`'s `GetRandomPoint()`, x high, y low
            let p = super::town_game::ee_cp_area_random_point(a as usize as *mut c_void);
            (i64::from(p.mX as u32) << 32) | i64::from(p.mY as u32)
        }
        EE_CP_HERD_GAME_TIME => crate::world::WorldView::global(&t)
            .and_then(|w| w.physics().map(|_| w.game_time()))
            .map_or(-1, |g| g as c_long as i64),
        EE_CP_HERD_CONTINENT_OF => {
            let Some(r) = cm else { return Some(0) };
            let (ux, uy) = crate::world::UnitView::of(&t, a).map_or((0, 0), |u| u.tile_xy());
            if (ux as c_ulong) < r.width && (uy as c_ulong) < r.height {
                i64::from(cm_io::continent_id_at(r, ux as c_long, uy as c_long))
            } else {
                0
            }
        }
        EE_CP_HERD_CONTINENT_AT => cm.map_or(0, |r| i64::from(cm_io::continent_id_at(r, x as c_long, y as c_long))),
        EE_CP_HERD_CONTINENT => {
            let c = cm
                .and_then(|r| {
                    r.tables().tables[crate::astar::cm::EeAStarCmTable::Continents as usize]
                        .get(x as u16 as usize)
                        .copied()
                })
                .unwrap_or(0);
            if c == 0 {
                return Some(0);
            }
            let bounds = cm_io::area(c).hull_bounds;
            io.v[0] = i64::from(cm_io::continent(c).category);
            io.v[1] = bounds.bottom as i64;
            io.v[2] = bounds.left as i64;
            io.v[3] = bounds.right as i64;
            io.v[4] = bounds.top as i64;
            1
        }
        EE_CP_HERD_AREA => cm.map_or(0, |r| r.tables().area(io.v[0] as c_ulong) as i64),
        EE_CP_HERD_AREA_CREATE => {
            let input = io.input as *const i64;
            let points: Vec<EePoint> = (0..io.input_len)
                .map(|i| EePoint { x: *input.add(2 * i) as i32, y: *input.add(2 * i + 1) as i32 })
                .collect();
            crate::astar::cm_host::area_create(herd, &points);
            0
        }
        EE_CP_HERD_NUM_TILES => i64::from(ee_base::sparse::ee_sparse_size(tiles)),
        EE_CP_HERD_CLOSEST_HULL => {
            let q = crate::astar::area_ops::ee_astar_area_closest_hull_point(
                cm_io::area(herd),
                EeHullPoint::new(x as c_long, y as c_long),
            );
            io.v[0] = q.x as i64;
            io.v[1] = q.y as i64;
            0
        }
        EE_CP_HERD_HULL_DISTANCE => {
            io.f[0] = crate::astar::area_ops::ee_astar_area_hull_distance_squared(cm_io::area(a), cm_io::area(b));
            0
        }
        EE_CP_HERD_TILES => {
            let mut n = 0;
            let points = ee_base::sparse::ee_sparse_points(tiles, false, 1, &mut n);
            let points: Vec<EePoint> = (0..n).map(|k| *points.add(k)).collect();
            for q in points {
                herd::ee_cp_herd_push(io.list, i64::from(q.x), i64::from(q.y), 0, 0);
            }
            0
        }
        EE_CP_HERD_PLAYER_HERDS => {
            if let Some(p) = crate::world::PlayerView::of(&t, a) {
                for i in (0..p.herds_len()).rev() {
                    herd::ee_cp_herd_push(io.list, p.herd_handle(i) as i64, 0, 0, 0);
                }
            }
            0
        }
        EE_CP_HERD_PHYSICAL => {
            let p = crate::world::UnitView::of(&t, a).map_or([0.0; 3], |u| u.location());
            io.f[0] = p[0];
            io.f[1] = p[1];
            0
        }
        EE_CP_HERD_MAP_TILE => {
            i64::from(crate::world::WorldView::global(&t).and_then(|w| w.map()).and_then(|m| m.tile(x, y)).is_some())
        }
        EE_CP_HERD_PLAYER_ID => crate::world::PlayerView::of(&t, a).map_or(0, |p| i64::from(p.id())),
        _ => {
            drop(t);
            return super::herd_world::herd_op(herd, op, a, b, io);
        }
    })
}

/// Runs `body` over the herd.
///
/// # Safety
/// `herd` is the live `EEHerd*` whose record is `f`.
unsafe fn with<R>(herd: *mut c_void, f: *mut EeHerdFields, body: impl FnOnce(&mut Herd<'_, Game>) -> R) -> R {
    let mut game = Game { herd };
    // SAFETY: the caller's contract
    let mut h = unsafe { Herd::new(&mut game, f) };
    body(&mut h)
}

/// `kAIAreaHerd` (ee/EEAIKindIDs.h)
const AREA_KIND_HERD: c_long = 9;

/// A new herd's object (player/tech round 11: was `new EEHerd`): the area as `EEAIArea()` made it, of the herd kind,
/// the record's lists made, the other members zero until the constructor's body sets them.
fn new_object() -> *mut super::herd::EeCpHerdObj {
    let mut area = crate::astar::objects::area_base();
    area.area.area_type = AREA_KIND_HERD;
    // SAFETY: the record is plain integers, pointers and flags: all zero is a valid value
    let mut herd: EeHerdFields = unsafe { std::mem::zeroed() };
    herd.mLists = herd::new_lists();
    Box::into_raw(Box::new(super::herd::EeCpHerdObj { area, herd }))
}

/// A herd's object and record (`h` its handle, the `EEAIArea*`).
fn parts(h: u64) -> (*mut c_void, *mut EeHerdFields) {
    let o = h as usize as *mut super::herd::EeCpHerdObj;
    // SAFETY: only the address is taken
    (o.cast(), unsafe { std::ptr::addr_of_mut!((*o).herd) })
}

/// `new EEHerd()`: no units, leader, target or path request, then `Clear`. Its handle (the `EEAIArea*`).
pub fn new_default() -> u64 {
    let (o, f) = parts(new_object() as u64);
    // SAFETY: the new herd, its record
    unsafe {
        (*f).mLeader = herd::EE_CP_HERD_NONE;
        (*f).mTarget = herd::EE_CP_HERD_NONE;
        with(o, f, |h| h.clear());
    }
    o as u64
}

/// `new EEHerd(player, animal, id)`: its handle.
pub fn new_herd(player: u64, animal: c_long, id: u16) -> u64 {
    let (o, f) = parts(new_object() as u64);
    // SAFETY: the new herd, its record
    unsafe { with(o, f, |h| h.construct(player, animal, id)) };
    o as u64
}

/// `delete` of a herd (0: nothing): `Clear`, the lists, then the area's hull and tile set.
///
/// # Safety
/// `h` 0 or a live herd from [`new_herd`]/[`new_default`], not used after.
pub unsafe fn delete_herd(h: u64) {
    if h == 0 {
        return;
    }
    let (o, f) = parts(h);
    // SAFETY: the caller's contract; the object is the Box new_object made
    unsafe {
        with(o, f, |h| h.clear());
        herd::free_lists((*f).mLists);
        (*f).mLists = std::ptr::null_mut();
        let mut b = Box::from_raw(o as *mut super::herd::EeCpHerdObj);
        crate::astar::objects::free_area(&mut b.area);
    }
}

/// Herd `h`'s record (the C++ reads `mIsActive` and `mAnimal` in place).
#[no_mangle]
pub extern "C" fn ee_cp_herd_record(h: u64) -> *mut EeHerdFields {
    parts(h).1
}

/// The unit's herd's `AttackBack(unit, true)` (`inAll`) or `HandleUnitHit(unit)` (ActionChanged's; was the update
/// host's, EEUnitAI.cpp).
///
/// # Safety
/// `unit` a live complex unit with a herd.
pub unsafe fn unit_herd_act(unit: u64, attack_back: bool) {
    // SAFETY: the caller's contract
    let h = unsafe { (*crate::units::rec::complex(unit)).mHerd } as usize as u64;
    let (o, f) = parts(h);
    // SAFETY: the unit's live herd
    unsafe {
        if attack_back {
            with(o, f, |x| x.attack_back(unit, true));
        } else {
            with(o, f, |x| x.handle_unit_hit(unit));
        }
    }
}

/// `AddUnit`.
///
/// # Safety
/// `herd` a live herd whose record is `f`; `unit` a live `EEComplexUnit*`.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_add_unit(herd: *mut c_void, f: *mut EeHerdFields, unit: u64) -> bool {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.add_unit(unit)) }
}

/// `RemoveUnit`.
///
/// # Safety
/// As [`ee_cp_herd_add_unit`].
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_remove_unit(herd: *mut c_void, f: *mut EeHerdFields, unit: u64) -> bool {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.remove_unit(unit)) }
}

/// `HasUnit`.
///
/// # Safety
/// As [`ee_cp_herd_add_unit`].
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_has_unit(herd: *mut c_void, f: *mut EeHerdFields, unit: u64) -> bool {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.has_unit(unit)) }
}

/// `CanTake`.
///
/// # Safety
/// As [`ee_cp_herd_add_unit`].
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_can_take(
    herd: *mut c_void,
    f: *mut EeHerdFields,
    unit: u64,
    check_range: bool,
) -> bool {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.can_take(unit, check_range)) }
}

/// `Update`.
///
/// # Safety
/// `herd` a live herd whose record is `f`.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_update(herd: *mut c_void, f: *mut EeHerdFields, time: c_ulong) {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.update(time)) }
}

/// `Create` (the area's override) over `count` tiles.
///
/// # Safety
/// `herd` a live herd whose record is `f`; `tiles` holds `count` points.
pub(crate) unsafe fn ee_cp_herd_create(
    herd: *mut c_void,
    f: *mut EeHerdFields,
    tiles: *const EeHerdPoint,
    count: usize,
) {
    // SAFETY: the caller's contract (copied before any host call)
    let tiles: Vec<EeHerdPoint> =
        if count == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(tiles, count) }.to_vec() };
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.create(&tiles)) }
}

/// `GetRandomPoint` (the area's override).
///
/// # Safety
/// `herd` a live herd whose record is `f`.
pub(crate) unsafe fn ee_cp_herd_random_point(herd: *mut c_void, f: *mut EeHerdFields) -> EeHerdPoint {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.random_point()) }
}

/// `Load` over the saved game's file (`host` its primitives).
///
/// # Safety
/// `herd` a live herd whose record is `f`; `host` accepts `ctx`.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_load(
    herd: *mut c_void,
    f: *mut EeHerdFields,
    major: u32,
    minor: u32,
    ctx: *mut c_void,
    host: EeUnitsPlayerSaveFn,
) -> i32 {
    // SAFETY: the caller's contract
    let mut file = unsafe { SaveFile::new(ctx, host) };
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.load(major, minor, &mut file)) }
}

/// `Save`.
///
/// # Safety
/// As [`ee_cp_herd_load`].
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_save(
    herd: *mut c_void,
    f: *mut EeHerdFields,
    major: u32,
    minor: u32,
    ctx: *mut c_void,
    host: EeUnitsPlayerSaveFn,
) -> i32 {
    // SAFETY: the caller's contract
    let mut file = unsafe { SaveFile::new(ctx, host) };
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.save(major, minor, &mut file)) }
}

/// `RepairPointers`.
///
/// # Safety
/// `herd` a live herd whose record is `f`.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_herd_repair_pointers(
    herd: *mut c_void,
    f: *mut EeHerdFields,
    major: u32,
    minor: u32,
) -> c_long {
    // SAFETY: the caller's contract
    unsafe { with(herd, f, |h| h.repair_pointers(major, minor)) }
}

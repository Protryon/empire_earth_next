//! The path manager's host (ee_sim::astar pm.rs `EE_PATH_*`; was EEPathManager.cpp, player/tech round 8): the
//! world's units by id, the map's closest tile, a stranded unit's computer player, and the loaded game's fix-ups.
//! `EEPathManager`'s constructor hands it to the Rust manager (ee/EEPathManager.h).

use std::ffi::{c_ulong, c_void};

use ee_sim::astar::pm::{EePathIo, EE_PATH_UNIT_STRANDED, EE_PATH_WORLD_UNIT};
use ee_sim::astar::pm_apply::EE_PATH_CLOSEST_TILE;
use ee_sim::world::{UnitView, WorldRead};

use crate::gamecpp::{h, ptr, O, P};

/// `dynamic_cast<EEComplexUnit*>(gWorld.GetUnit(id))` (0 for none: the complex unit's address is its `RTSUnit`'s).
fn world_complex_unit(id: c_ulong) -> u64 {
    let unit = crate::rts::world::g_world_unit(id) as u64;
    // SAFETY: a read of a listed unit of the one world
    let t = unsafe { WorldRead::begin() };
    // SAFETY: `GetUnit` answers a live unit or 0
    unsafe { UnitView::of(&t, unit) }.filter(|u| u.is_complex()).map_or(0, |u| u.handle())
}

/// `inUnit->mPlayer->UnitStranded(inUnit)`: a computer player's (EEComputerPlayer::UnitStranded); a human's does nothing.
fn unit_stranded(unit: u64) {
    // SAFETY: a read of the live unit and its player
    let t = unsafe { WorldRead::begin() };
    // SAFETY: the manager hands a live complex unit
    let player = unsafe { UnitView::of(&t, unit) }.and_then(|u| u.player()).map_or(0, |p| p.handle());
    drop(t);
    // SAFETY: a live player (or none) and its unit
    unsafe {
        ee_sim::units::player_kind::ee_units_player_unit_stranded(
            player as usize as *mut c_void,
            unit as usize as *mut c_void,
        )
    };
}

/// The Rust manager's host (`EePathHostFn`): one operation of pm.rs's `EE_PATH_*`.
///
/// # Safety
/// `io` is the manager's live argument record.
#[no_mangle]
pub unsafe extern "C" fn ee_game_path_host(_context: *mut c_void, op: i32, io: *mut EePathIo) -> i64 {
    // SAFETY: the caller's record
    let io = unsafe { &mut *io };
    match op {
        EE_PATH_WORLD_UNIT => world_complex_unit(io.i[0] as c_ulong) as i64,
        EE_PATH_CLOSEST_TILE => {
            // ClampTile's (pm_apply.rs): map h1's tile closest to the GE3DPoint at i2, as longs at the start of i0, i1
            let (point, x, y) = (io.i[2..].as_ptr() as i64, ptr(&mut io.i[0]), ptr(&mut io.i[1]));
            // SAFETY: the map's mesh, the caller's point and coordinates
            unsafe {
                ee_render::ge::tmobj::ee_ge_tm_closest_tile_point(
                    crate::gamecpp::rast::mesh_of(io.h[1] as P),
                    point as *const _,
                    x as *mut _,
                    y as *mut _,
                )
            };
            0
        }
        EE_PATH_UNIT_STRANDED => {
            unit_stranded(io.h[0]);
            0
        }
        _ => 0,
    }
}

/// The loaded game's fix-ups (pm.rs, request.rs): run at its first tick (`EEAfterLoad`), and after every owner's
/// own (`EEAfterLoadLast`).
extern "C" fn run_fixup(fixup: usize) {
    // SAFETY: the fn pointer the caller handed (ee_path_after_load*)
    let f: extern "C" fn() = unsafe { std::mem::transmute::<usize, extern "C" fn()>(fixup) };
    f();
}

#[no_mangle]
pub extern "C" fn ee_path_after_load(fixup: extern "C" fn()) {
    crate::gamecpp::persistent::after_load(run_fixup, fixup as usize);
}

#[no_mangle]
pub extern "C" fn ee_path_after_load_last(fixup: extern "C" fn()) {
    let run: extern "C" fn(usize) = run_fixup;
    h(O::PvAfterLoadLast, 0, &[run as usize as i64, fixup as usize as i64]);
}

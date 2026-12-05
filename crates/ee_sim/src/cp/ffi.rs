//! The C ABI of the computer player's Rust (`rust/sim/cp.h`).

// `c_ulong` is 32 bits on Windows and 64 elsewhere: the casts to the 32-bit words are needed there
#![allow(clippy::unnecessary_cast)]

use std::os::raw::c_long;

use super::fields::EeCpFields;
use super::influence::{self, EeCpInfluence, EeCpRect};
use super::timers;

/// The last save version whose computer players hold the deleted C++ managers' blocks in the original's layout.
pub const EE_CP_LEGACY_LAST_VERSION: u32 = 250;

/// `ScaleCost`.
///
/// # Safety
/// `p` is a computer player's record.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_scale_cost(p: *const EeCpFields, cost: c_long) -> c_long {
    // SAFETY: the caller's contract
    unsafe { (*p).scale_cost(cost) }
}

// ---- the influence table (cp::influence; ee/EEInfluenceTable.h is its shim)

/// `EEInfluenceTable(map, players)`: the table over a map of `map_size` tiles a side in regions of `region_size`.
#[no_mangle]
pub extern "C" fn ee_cp_influence_new(map_size: u32, region_size: i32, players: u32) -> *mut EeCpInfluence {
    Box::into_raw(Box::new(EeCpInfluence::new(map_size, region_size, players)))
}

/// `~EEInfluenceTable`.
///
/// # Safety
/// `t` is null or a table of [`ee_cp_influence_new`], not used after.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_influence_free(t: *mut EeCpInfluence) {
    if !t.is_null() {
        // SAFETY: the caller's contract
        drop(unsafe { Box::from_raw(t) });
    }
}

/// `SumValue` (`what` 0) or `SumOthersValue` (1) over the regions of `r`.
///
/// # Safety
/// `t` is a live table.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_influence_sum(t: *const EeCpInfluence, what: u32, player: u32, r: EeCpRect) -> c_long {
    // SAFETY: the caller's contract
    let t = unsafe { &*t };
    (if what == 0 { t.sum_value(player, r) } else { t.sum_others_value(player, r) }) as c_long
}

/// `AddUnit` (`add`) or `RemoveUnit`: the unit's class influence for its owner at tile (x, y).
///
/// # Safety
/// `t` is a live table; `unit` a live unit's handle (its `EEUnit*`) while the caller holds the world.
#[no_mangle]
pub unsafe extern "C" fn ee_cp_influence_unit(t: *mut EeCpInfluence, add: bool, unit: u64, x: i32, y: i32) {
    // SAFETY: the caller's contract
    let (t, read) = unsafe { (&mut *t, influence::unit_influence(unit)) };
    if let Some((player, value)) = read {
        if add {
            t.add(player, value, x, y);
        } else {
            t.remove(player, value, x, y);
        }
    }
}

/// `GetEnemyValue` (`sum` false: region (r.left, r.top)) or `SumEnemyValue` (`sum`: the regions of `r`, the start
/// corner clipped at 0): the values of the players `player` is at war with in `world` (player 0 only if
/// `with_first`).
///
/// # Safety
/// `world` is the live world (`&gWorld`) while the caller holds it.
pub unsafe fn influence_enemies(
    t: &EeCpInfluence,
    world: u64,
    player: u32,
    r: EeCpRect,
    with_first: bool,
    sum: bool,
) -> c_long {
    // SAFETY: the caller's contract
    let Some(enemies) = (unsafe { influence::world_enemies(world, player, t.players(), with_first) }) else {
        return 0;
    };
    (if sum { t.sum_enemy_value(&enemies, r) } else { t.enemy_value(&enemies, r.left, r.top) }) as c_long
}

// ---- the experiment timers and the resource state (cp::timers)

/// At the loaded game's first tick: `what` 0 puts the loaded timers in place (their claim ranges zero), 1 the
/// loaded resource state's claim ranges.
#[no_mangle]
pub extern "C" fn ee_cp_timers_apply(what: u32) {
    let mut s = timers::STATE.lock().unwrap_or_else(|e| e.into_inner());
    if what == 0 {
        if let Some(t) = s.loaded.take() {
            s.running = t;
        }
    } else if let Some((steps, last)) = s.claims.take() {
        s.running.claim_steps = steps;
        s.running.claim_last = last;
    }
}

//! A player's kind (player/tech round 9: EEPlayer's family without a vtable). The original's EEHumanPlayer and
//! EEComputerPlayer overrode 25 of EEPlayer's virtuals; the kind is now a tag in the player's first record
//! ([`EeUnitsPlayerKind`], where the vtable pointer was, so no other record moved) and each overridden call is a match
//! on it here: a computer player's body (ee_sim cp player_game.rs, which calls the player's own body below directly),
//! else the player's own (EEPlayer's: Rust over the player's records, or nothing where the original's was empty).
//! The C++ callers call these exports directly.

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64
#![cfg_attr(test, allow(dead_code, unused_variables, unused_imports))] // the bodies are the game's (not(test))

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

#[cfg(not(test))]
use crate::cp::player_game as cp;

/// What kind of player an `EEPlayer` is (`EeUnitsPlayerKind::mKind`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EeUnitsPlayerKindTag {
    /// constructing or destroying (the original's EEPlayer vtable: every override inactive)
    #[default]
    Plain = 0,
    /// a human player (was EEHumanPlayer)
    Human = 1,
    /// a computer player (an EEComputerPlayer)
    Computer = 2,
}

/// `EEPlayer`'s first record base (player/tech round 9): its kind, in the 8 bytes the vtable pointer had.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EeUnitsPlayerKind {
    pub mKind: EeUnitsPlayerKindTag,
    pub mKindPad: u32,
}

/// Player `p`'s kind (`Plain` for none).
pub fn kind_of(p: u64) -> EeUnitsPlayerKindTag {
    if p == 0 {
        return EeUnitsPlayerKindTag::Plain;
    }
    // SAFETY: a live player's first record (offset 0: PlayerHead's `kind`)
    unsafe { (*(p as usize as *const EeUnitsPlayerKind)).mKind }
}

/// Whether player `p` is a computer player.
pub fn is_computer(p: u64) -> bool {
    kind_of(p) == EeUnitsPlayerKindTag::Computer
}

/// ee_game's export (the game log's income line)
/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use std::os::raw::c_long;
    extern "C" {
        pub(super) fn ee_game_log_income(player: u64, resource: c_long, amount: c_long);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The player's own bodies (EEPlayer's), which a computer player's bodies call too

#[cfg(not(test))]
#[allow(clippy::too_many_arguments)] // ee_units_player_econ's own arguments
fn econ(p: u64, kind: u32, object: u64, a: i64, b: i64, c: i64, d: i64, e: i64, f: f32, text: u64) -> i64 {
    match crate::units::player::refs_of(p) {
        // SAFETY: a live player's records; the member's live objects
        Some(r) => unsafe {
            crate::units::player_econ::game::ee_units_player_econ(
                &r,
                kind,
                object as usize as *mut c_void,
                a,
                b,
                c,
                d,
                e,
                f,
                text as usize as *mut c_void,
            )
        },
        None => 0,
    }
}

/// `EEPlayer::AddResource`: the resource raised, the game log's income.
pub fn own_add_resource(p: u64, index: c_long, amount: c_long) {
    // SAFETY: a live player's record
    unsafe {
        let caps = &mut (*crate::world::player_fields::saved_of(p)).mResourceCaps;
        caps[index as usize] = caps[index as usize].wrapping_add(amount);
    }
    #[cfg(not(test))]
    // SAFETY: a live player
    unsafe {
        sys::ee_game_log_income(p, index, amount)
    };
}

/// `EEPlayer::TakeResource`.
pub fn own_take_resource(p: u64, index: c_long, amount: c_long) {
    // SAFETY: a live player's record
    unsafe {
        let caps = &mut (*crate::world::player_fields::saved_of(p)).mResourceCaps;
        caps[index as usize] = caps[index as usize].wrapping_sub(amount);
    }
}

/// `EEPlayer::CanProduce`.
pub fn own_can_produce(
    p: u64,
    tech: c_long,
    class: c_long,
    count: c_long,
    check: bool,
    wonder: c_long,
    reason: u64,
) -> bool {
    #[cfg(not(test))]
    return econ(
        p,
        crate::units::player_econ::EE_UNITS_ECON_CAN_PRODUCE,
        0,
        tech as i64,
        class as i64,
        count as i64,
        check as i64,
        wonder as i64,
        0.0,
        reason,
    ) != 0;
    #[cfg(test)]
    false
}

/// `EEPlayer::Pay`.
pub fn own_pay(p: u64, tech: u64, unit_type: c_long, fraction: f32) {
    #[cfg(not(test))]
    econ(p, crate::units::player_econ::EE_UNITS_ECON_PAY, tech, unit_type as i64, 0, 0, 0, 0, fraction, 0);
}

/// `EEPlayer::PayImprovement`.
pub fn own_pay_improvement(p: u64, class: u64, improvement: c_long) {
    #[cfg(not(test))]
    econ(p, crate::units::player_econ::EE_UNITS_ECON_PAY_IMPROVEMENT, class, improvement as i64, 0, 0, 0, 0, 0.0, 0);
}

/// `EEPlayer::UnitPlaced` (1), `UnitTaken` (2, `flag`: swapped), `UnitCompleted` (3): the unit bookkeeping.
pub fn own_unit(p: u64, what: u32, unit: u64, flag: bool) {
    #[cfg(not(test))]
    if let Some(r) = crate::units::player::refs_of(p) {
        // SAFETY: a live player's records and a live unit
        unsafe {
            crate::units::player_units::ee_units_player_units(&r, what, unit as usize as *mut c_void, flag, false)
        };
    }
}

/// `EEPlayer::DamageTaken`.
pub fn own_damage_taken(p: u64, attacker: c_long, amount: c_long) {
    #[cfg(not(test))]
    // SAFETY: a live player
    unsafe {
        crate::units::player_body::game::ee_units_player_body(
            p as usize as *mut c_void,
            crate::units::player_body::EE_UNITS_PLAYER_DO_DAMAGE,
            0,
            attacker as i64,
            amount as i64,
            0.0,
        )
    };
}

/// `EEPlayer::Clear`.
pub fn own_clear(p: u64) {
    #[cfg(not(test))]
    // SAFETY: a live player
    unsafe {
        crate::units::player_body::game::ee_units_player_body(
            p as usize as *mut c_void,
            crate::units::player_body::EE_UNITS_PLAYER_DO_CLEAR,
            0,
            0,
            0,
            0.0,
        )
    };
}

/// `EEPlayer::RepairPointers`.
pub fn own_repair_pointers(p: u64, major: c_ulong, minor: c_ulong) -> c_long {
    #[cfg(not(test))]
    // SAFETY: a live player
    return unsafe {
        crate::units::player_body::game::ee_units_player_body(
            p as usize as *mut c_void,
            crate::units::player_body::EE_UNITS_PLAYER_DO_REPAIR_POINTERS,
            major as u64,
            minor as i64,
            0,
            0.0,
        )
    } as c_long;
    #[cfg(test)]
    0
}

/// `EEPlayer::UnitsSwapped`: `n` (old, new) pairs, the data of `vector` (a `std::vector<EEPUnitSwap>`).
pub fn own_units_swapped(p: u64, swaps: *const c_void, n: usize, vector: u64) {
    #[cfg(not(test))]
    // SAFETY: a live player; the caller's pairs
    unsafe {
        crate::units::player_body::game::ee_units_player_units_swapped(
            p as usize as *mut c_void,
            swaps as *const [*mut c_void; 2],
            n,
            vector as usize as *mut c_void,
        )
    };
}

// ---------------------------------------------------------------------------------------------------------------
// The overridden calls: a match on the kind

/// `AddResource(index, amount)`.
///
/// # Safety
/// `player` is a live player.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_add_resource(player: *mut c_void, index: c_long, amount: c_long) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_add_resource(p, index, amount) },
        _ => own_add_resource(p, index, amount),
    }
}

/// `TakeResource(index, amount)`.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_take_resource(player: *mut c_void, index: c_long, amount: c_long) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_take_resource(p, index, amount) },
        _ => own_take_resource(p, index, amount),
    }
}

/// `DetachUnitFromAI(unit)`: the unit marked detached (a computer player's also sets its AI state).
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `unit` is a live complex unit.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_detach_unit(player: *mut c_void, unit: *mut c_void) {
    match kind_of(player as u64) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_detach_unit(unit as u64) },
        // SAFETY: a live complex unit's record
        _ => unsafe {
            let c = (unit as usize + crate::world::heads::COMPLEX_UNIT_FIELDS)
                as *mut crate::world::unit_fields::EeUnitsComplexUnitFields;
            if !(*c).mIsDetachedFromAI {
                (*c).mIsDetachedFromAI = true;
            }
        },
    }
}

/// `CanProduce(technology, unit class, count, check the cost, wonder mode, reason)` (`reason`: null or a
/// `UWideString`).
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_can_produce(
    player: *mut c_void,
    tech: c_long,
    class: c_long,
    count: c_long,
    check_cost: bool,
    wonder_mode: c_long,
    reason: *mut c_void,
) -> bool {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe {
            cp::ee_cp_pl_can_produce(p, tech, class, count, check_cost, wonder_mode, reason as u64)
        },
        _ => own_can_produce(p, tech, class, count, check_cost, wonder_mode, reason as u64),
    }
}

/// `UnitPlaced(unit)`.
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `unit` is a live complex unit.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_unit_placed(player: *mut c_void, unit: *mut c_void) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_unit_placed(p, unit as u64) },
        _ => own_unit(p, 1, unit as u64, false),
    }
}

/// `UnitTaken(unit, swapped)`.
///
/// # Safety
/// As [`ee_units_player_unit_placed`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_unit_taken(player: *mut c_void, unit: *mut c_void, swapped: bool) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_unit_taken(p, unit as u64, swapped) },
        _ => own_unit(p, 2, unit as u64, swapped),
    }
}

/// `UnitCompleted(unit)`.
///
/// # Safety
/// As [`ee_units_player_unit_placed`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_unit_completed(player: *mut c_void, unit: *mut c_void) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_unit_completed(p, unit as u64) },
        _ => own_unit(p, 3, unit as u64, false),
    }
}

/// `DamageTaken(attacker, amount, unit)`.
///
/// # Safety
/// As [`ee_units_player_unit_placed`] (`unit` a live unit).
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_damage_taken(
    player: *mut c_void,
    attacker: c_long,
    amount: c_long,
    unit: *mut c_void,
) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_damage_taken(p, attacker, amount, unit as u64) },
        _ => own_damage_taken(p, attacker, amount),
    }
}

/// `EpochMediaLoaded(epoch)` (`loaded`) and `EpochMediaUnloaded(epoch)`: a computer player's only.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_epoch_media(player: *mut c_void, epoch: c_long, loaded: bool) {
    let p = player as u64;
    if is_computer(p) {
        // SAFETY: the caller's contract
        unsafe { cp::ee_cp_pl_epoch_media(p, epoch, loaded) };
    }
}

/// `EpochReached(epoch)`: a computer player's only.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_epoch_reached(player: *mut c_void, epoch: c_long) {
    let p = player as u64;
    if is_computer(p) {
        // SAFETY: the caller's contract
        unsafe { cp::ee_cp_pl_epoch_reached(p, epoch) };
    }
}

/// `FlareReceived(from, tile)`: a computer player's only.
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `from` is null or a live player.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_flare_received(player: *mut c_void, from: *mut c_void, x: c_long, y: c_long) {
    let p = player as u64;
    if is_computer(p) {
        // SAFETY: the caller's contract
        unsafe { cp::ee_cp_pl_flare(p, from as u64, x, y) };
    }
}

/// `UnitStranded(unit)`: a computer player's only.
///
/// # Safety
/// As [`ee_units_player_unit_placed`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_unit_stranded(player: *mut c_void, unit: *mut c_void) {
    let p = player as u64;
    if is_computer(p) {
        // SAFETY: the caller's contract
        unsafe { cp::ee_cp_pl_unit_stranded(p, unit as u64) };
    }
}

/// `UnitsSwapped(swaps)`: `n` (old, new) pairs (`EEPUnitSwap`s), the data of `vector` (a `std::vector<EEPUnitSwap>`).
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `swaps` holds `n` pairs.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_units_swapped_kind(
    player: *mut c_void,
    swaps: *const c_void,
    n: usize,
    vector: *mut c_void,
) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe {
            cp::ee_cp_pl_units_swapped(p, swaps as *const cp::EeCpUnitSwap, n, vector as u64)
        },
        _ => own_units_swapped(p, swaps, n, vector as u64),
    }
}

/// `PayImprovement(class, improvement)`.
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `class` is null or a live unit class.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_pay_improvement(player: *mut c_void, class: *mut c_void, improvement: c_long) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_pay_improvement(p, class as u64, improvement) },
        _ => own_pay_improvement(p, class as u64, improvement),
    }
}

/// `Pay(technology, unit type, fraction)`.
///
/// # Safety
/// As [`ee_units_player_add_resource`]; `tech` is a live technology.
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_pay(player: *mut c_void, tech: *mut c_void, unit_type: c_long, fraction: f32) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_pay(p, tech as u64, unit_type, fraction) },
        _ => own_pay(p, tech as u64, unit_type, fraction),
    }
}

/// `RefreshTownGroups()`: a computer player's does nothing.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_refresh_town_groups(player: *mut c_void) {
    if !is_computer(player as u64) {
        #[cfg(not(test))]
        // SAFETY: the caller's contract
        unsafe {
            crate::units::player_rest::game::ee_units_player_rest(
                player,
                crate::units::player_rest::EE_UNITS_PLAYER_REST_REFRESH_TOWN_GROUPS,
                0,
                0,
                0,
            )
        };
    }
}

/// `UnitGoalDone(unit)`.
///
/// # Safety
/// As [`ee_units_player_unit_placed`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_unit_goal_done(player: *mut c_void, unit: *mut c_void) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_unit_goal_done(p, unit as u64) },
        #[cfg(not(test))]
        // SAFETY: the caller's contract
        _ => unsafe {
            crate::units::player_rest::game::ee_units_player_rest(
                player,
                crate::units::player_rest::EE_UNITS_PLAYER_REST_UNIT_GOAL_DONE,
                unit as u64,
                0,
                0,
            );
        },
        #[cfg(test)]
        _ => {}
    }
}

/// `AvoidsEnemies(unit)`: a computer player's only (else false).
///
/// # Safety
/// As [`ee_units_player_unit_placed`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_avoids_enemies(player: *mut c_void, unit: *mut c_void) -> bool {
    let p = player as u64;
    // SAFETY: the caller's contract
    is_computer(p) && unsafe { cp::ee_cp_pl_avoids_enemies(p, unit as u64) }
}

/// `Clear()`.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_clear(player: *mut c_void) {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_clear(p) },
        _ => own_clear(p),
    }
}

/// `RepairPointers(major, minor)`.
///
/// # Safety
/// As [`ee_units_player_add_resource`].
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_player_repair_pointers(
    player: *mut c_void,
    major: c_ulong,
    minor: c_ulong,
) -> c_long {
    let p = player as u64;
    match kind_of(p) {
        // SAFETY: the caller's contract
        EeUnitsPlayerKindTag::Computer => unsafe { cp::ee_cp_pl_repair_pointers(p, major, minor) },
        _ => own_repair_pointers(p, major, minor),
    }
}

//! A player's unit class upgrades (`EEPlayer::mUnitClassUpgrades`, one `EEUnitClassUpgrade*` per unit class): its
//! size and elements, and the upgrade of a unit class, for the player hosts' reads (EEPlayer.cpp's body, host and
//! save statements), answered here before the C++ is asked (player/tech lane, round 4). Round 6: the array is Rust's
//! (`EeUnitsPlayerObjects::mUnitClassUpgrades`, `mUnitClassUpgradeCount`; was a `std::vector`), resized and freed
//! here; the upgrades' `new`/`delete` stay C++ (the upgrade is a C++ class).

use crate::units::player::EeUnitsPlayerIo;
use crate::units::player_save::EeUnitsPlayerSaveIo;

use crate::units::player_objects::objects_of;
use crate::world::unit_fields::EeCxxUnitClassUpgrade;

/// The array's start and length (empty without a player).
fn bounds(player: u64) -> (*mut *mut EeCxxUnitClassUpgrade, usize) {
    if player == 0 {
        return (std::ptr::null_mut(), 0);
    }
    let o = objects_of(player);
    // SAFETY: a live player's record
    unsafe { ((*o).mUnitClassUpgrades, (*o).mUnitClassUpgradeCount) }
}

/// The number of slots (the vector's `size()`).
pub fn slots(player: u64) -> usize {
    bounds(player).1
}

/// `mUnitClassUpgrades[i]` (0 when there is no player, no array, or `i` is past the array: the C++ read past its
/// vector, which the hosts' upgrades cannot survive).
pub fn at(player: u64, i: usize) -> u64 {
    let (begin, len) = bounds(player);
    if begin.is_null() || i >= len {
        return 0;
    }
    // SAFETY: element i of the array of len
    unsafe { *begin.add(i) as u64 }
}

/// `mUnitClassUpgrades.resize(n)`: the first entries kept, the new ones null (`Reset`).
pub fn resize(player: u64, n: usize) {
    let (begin, len) = bounds(player);
    let mut v: Vec<*mut EeCxxUnitClassUpgrade> = vec![std::ptr::null_mut(); n];
    for (i, slot) in v.iter_mut().enumerate().take(len.min(n)) {
        // SAFETY: element i of the old array
        *slot = unsafe { *begin.add(i) };
    }
    clear(player);
    let o = objects_of(player);
    let array = Box::into_raw(v.into_boxed_slice());
    // SAFETY: the live player's record; the array its own from here (freed by `clear`)
    unsafe {
        (*o).mUnitClassUpgrades = array.cast();
        (*o).mUnitClassUpgradeCount = n;
    }
}

/// `mUnitClassUpgrades.clear()` (the upgrades themselves deleted before by the C++): the array freed.
pub fn clear(player: u64) {
    let (begin, len) = bounds(player);
    if begin.is_null() {
        return;
    }
    // SAFETY: the array `resize` made (a boxed slice of `len`), not used after
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(begin, len)) });
    let o = objects_of(player);
    // SAFETY: the live player's record
    unsafe {
        (*o).mUnitClassUpgrades = std::ptr::null_mut();
        (*o).mUnitClassUpgradeCount = 0;
    }
}

/// The player's upgrade of unit class `class` (`GetUpgrade`; 0 past the vector or for none): EETechTree.cpp's
/// `TkUpgrade`.
pub fn upgrade(player: u64, class: i64) -> u64 {
    usize::try_from(class).ok().filter(|&c| c < slots(player)).map_or(0, |c| at(player, c))
}

/// `EEUnitClassCount()`: `gUnitClassTable`'s size.
fn class_count() -> usize {
    let Some(l) = crate::world::layout::get() else { return 0 };
    let t = l.unit_class_table as usize;
    if t == 0 {
        return 0;
    }
    // SAFETY: the registered vector's begin and end
    let (b, e) = unsafe { (*(t as *const usize), *((t + std::mem::size_of::<usize>()) as *const usize)) };
    (e - b) / std::mem::size_of::<usize>()
}

/// The body host's statement `op` of player `p` (EEPlayer.cpp `ee_units_player_body_host`).
pub fn body(op: i32, p: u64, b: i64) -> Option<i64> {
    crate::world::layout::get()?;
    use crate::units::player_body::{
        EE_UNITS_PLAYER_BODY_CLASS_STATS, EE_UNITS_PLAYER_BODY_UPGRADES_CLEAR, EE_UNITS_PLAYER_BODY_UPGRADES_RESIZE,
    };
    use crate::units::player_rest::{EE_UNITS_PLAYER_BODY_UPGRADE_AT, EE_UNITS_PLAYER_BODY_UPGRADE_SLOTS};
    Some(match op {
        EE_UNITS_PLAYER_BODY_UPGRADE_SLOTS => slots(p) as i64,
        EE_UNITS_PLAYER_BODY_UPGRADE_AT => at(p, b as usize) as i64,
        EE_UNITS_PLAYER_BODY_UPGRADES_RESIZE => {
            resize(p, b as usize);
            0
        }
        EE_UNITS_PLAYER_BODY_UPGRADES_CLEAR => {
            clear(p);
            0
        }
        // the class's upgrade, none past the classes (EEPlayer.cpp's EEPlayerClassStats)
        EE_UNITS_PLAYER_BODY_CLASS_STATS => {
            let class = b as std::os::raw::c_ulong as usize;
            if class < class_count() {
                at(p, class) as i64
            } else {
                0
            }
        }
        _ => return None,
    })
}

/// The player host's statement `op` (EEPlayer.cpp `EEPlayerHost`).
pub fn player(op: i32, p: u64, io: &EeUnitsPlayerIo) -> Option<i64> {
    crate::world::layout::get()?;
    use crate::units::player_split::{EE_UNITS_PLAYER_X_UPGRADE_AT, EE_UNITS_PLAYER_X_UPGRADE_SLOTS};
    Some(match op {
        EE_UNITS_PLAYER_X_UPGRADE_SLOTS => slots(p) as i64,
        EE_UNITS_PLAYER_X_UPGRADE_AT => at(p, io.i[0] as usize) as i64,
        _ => return None,
    })
}

/// The save host's statement `op` (EEPlayer.cpp `EEPlayerSaveOperation`; `index` its index).
pub fn save(op: i32, p: u64, index: u32, io: &mut EeUnitsPlayerSaveIo) -> Option<i32> {
    crate::world::layout::get()?;
    use crate::units::player_save::{EE_UNITS_PLAYER_SAVE_UPGRADE_PRESENT, EE_UNITS_PLAYER_SAVE_UPGRADE_SLOTS};
    use crate::units::player_save_split::EE_UNITS_PLAYER_SAVE_X_UPGRADE_PRESENT;
    if p == 0 {
        return None;
    }
    Some(match op {
        EE_UNITS_PLAYER_SAVE_UPGRADE_SLOTS => {
            io.i = slots(p) as i64;
            0
        }
        EE_UNITS_PLAYER_SAVE_UPGRADE_PRESENT => i32::from(at(p, index as usize) != 0),
        EE_UNITS_PLAYER_SAVE_X_UPGRADE_PRESENT => {
            let i = io.i as u32 as usize;
            i32::from(i < class_count() && at(p, i) != 0)
        }
        _ => return None,
    })
}

/// The pointer member at `object + offset`.
fn ptr_at(object: usize, offset: u64) -> usize {
    // SAFETY: a live object's pointer member (the C++ statement dereferenced it)
    unsafe { *((object + offset as usize) as *const usize) }
}

/// Unit `u`'s player's upgrade of its class (`u->GetPlayer()->mUnitClassUpgrades[u->GetUnitClass()->mUnitType]`).
fn unit_upgrade(u: usize) -> Option<u64> {
    let l = crate::world::layout::get()?;
    let class = ptr_at(u, l.unit_class) + l.unit_class_fields as usize;
    // SAFETY: the unit's live class's record
    let ty = unsafe { (*(class as *const crate::world::unit_class_fields::EeUnitsUnitClassFields)).mUnitType };
    Some(at(ptr_at(u, l.unit_player()) as u64, ty as usize))
}

/// The unit host's statement `op` on unit `unit` (`a` the other unit) (EEUnit.cpp `ee_units_eum_host`): the
/// upgrade's maximum hit points, the unit's stats set to its upgrade.
pub fn eum(op: i32, unit: u64, a: u64) -> Option<i64> {
    use crate::units::eu_more::{EE_UNITS_EUM_SET_STATS, EE_UNITS_EUM_UPGRADE_MAX_HIT_POINTS};
    match op {
        EE_UNITS_EUM_UPGRADE_MAX_HIT_POINTS => {
            let upgrade = unit_upgrade(a as usize)?;
            let at = upgrade as usize + crate::world::layout::get()?.stats_fields as usize;
            // SAFETY: the player's live upgrade's record (the C++ statement dereferenced it)
            Some(unsafe { (*(at as *const crate::world::stats_fields::EeUnitsUnitClassUpgradeFields)).mMaxHitPoints }
                as i64)
        }
        EE_UNITS_EUM_SET_STATS => {
            let upgrade = unit_upgrade(unit as usize)?;
            let at = unit as usize + crate::world::layout::get()?.unit_stats as usize;
            // SAFETY: the live unit's mStats
            unsafe { *(at as *mut usize) = upgrade as usize };
            Some(0)
        }
        _ => None,
    }
}

/// The shots' host statement `op` on complex unit `unit` (EEUnitClassShots.cpp `ee_units_ucs_host`): f0 = its
/// player's upgrade of its launcher class's `mLaunchSpeed`.
pub fn ucs(op: i32, unit: u64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::ucs_shots::{EE_UNITS_UCS_LAUNCH_SPEED, EE_UNITS_UCS_UPGRADE_LAUNCH_SPEED};
    if op != EE_UNITS_UCS_LAUNCH_SPEED && op != EE_UNITS_UCS_UPGRADE_LAUNCH_SPEED {
        return None;
    }
    let l = crate::world::layout::get()?;
    let u = unit as usize;
    let class = ptr_at(u, l.complex_launcher_class) + l.unit_class_fields as usize;
    // SAFETY: the unit's live launcher class's record (the C++ statement dereferenced it)
    let ty = unsafe { (*(class as *const crate::world::unit_class_fields::EeUnitsUnitClassFields)).mUnitType };
    let upgrade = at(ptr_at(u, l.unit_player()) as u64, ty as usize) as usize + l.stats_fields as usize;
    // SAFETY: the player's live upgrade's record (as above)
    f[0] = unsafe { (*(upgrade as *const crate::world::stats_fields::EeUnitsUnitClassUpgradeFields)).mLaunchSpeed };
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scenario's world may have no player at slot 0 (scenario owners start at 1); its upgrades are none, not a
    /// null dereference.
    #[test]
    fn no_player_has_no_upgrades() {
        assert_eq!(slots(0), 0);
        assert_eq!(at(0, 32), 0);
        assert_eq!(upgrade(0, 32), 0);
    }
}

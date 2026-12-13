//! A player's unit class upgrades (`EEPlayer::mUnitClassUpgrades`, one `EEUnitClassUpgrade*` per unit class): its
//! size and elements, and the upgrade of a unit class, for the player hosts' reads (EEPlayer.cpp's body, host and
//! save statements), answered here before the C++ is asked (player/tech lane, round 4). Round 6: the array is Rust's
//! (`EeUnitsPlayerObjects::mUnitClassUpgrades`, `mUnitClassUpgradeCount`; was a `std::vector`), resized and freed
//! here; the upgrades' `new`/`delete` stay C++ (the upgrade is a C++ class).

use crate::units::player::EeUnitsPlayerIo;
use crate::units::player_save::EeUnitsPlayerSaveIo;

/// The number of slots (the vector's `size()`).
pub fn slots(player: u64) -> usize {
    crate::units::player::with_player(player, |p| p.objects.upgrades.len()).unwrap_or(0)
}

/// `mUnitClassUpgrades[i]`, or zero for a missing slot.
pub fn at(player: u64, i: usize) -> u64 {
    crate::units::player::with_player(player, |p| p.objects.upgrades.get(i).copied().unwrap_or(0)).unwrap_or(0)
}

/// `mUnitClassUpgrades.resize(n)`: the first entries kept, the new ones null (`Reset`).
pub fn resize(player: u64, n: usize) {
    crate::units::player::with_player_mut(player, |p| p.objects.upgrades.resize(n, 0));
}

/// `mUnitClassUpgrades.clear()` (the upgrades themselves deleted before).
pub fn clear(player: u64) {
    crate::units::player::with_player_mut(player, |p| p.objects.upgrades.clear());
}

/// The player's upgrade of unit class `class` (`GetUpgrade`; 0 past the vector or for none): EETechTree.cpp's
/// `TkUpgrade`.
pub fn upgrade(player: u64, class: i64) -> u64 {
    usize::try_from(class).map_or(0, |c| at(player, c))
}

/// `EEUnitClassCount()`: number of slots in `World`'s unit-class table.
fn class_count() -> usize {
    crate::world::unit_class::class_table_len()
}

/// The body host's statement `op` of player `p` (EEPlayer.cpp `ee_units_player_body_host`).
pub fn body(op: i32, p: u64, b: i64) -> Option<i64> {
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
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
            let class = b as u32 as usize;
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
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    use crate::units::player_split::{EE_UNITS_PLAYER_X_UPGRADE_AT, EE_UNITS_PLAYER_X_UPGRADE_SLOTS};
    Some(match op {
        EE_UNITS_PLAYER_X_UPGRADE_SLOTS => slots(p) as i64,
        EE_UNITS_PLAYER_X_UPGRADE_AT => at(p, io.i[0] as usize) as i64,
        _ => return None,
    })
}

/// The save host's statement `op` (EEPlayer.cpp `EEPlayerSaveOperation`; `index` its index).
pub fn save(op: i32, p: u64, index: u32, io: &mut EeUnitsPlayerSaveIo) -> Option<i32> {
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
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

/// Resolve a unit, class and player together. The reload's explicit player
/// can be staged alongside a different player occupying its numbered slot.
fn class_upgrade_in(world: &crate::World, unit: u64, player: u64, launcher: bool) -> Option<u64> {
    let u = crate::units::rec::unit_in(world, unit)?;
    let class = if launcher { u.complex.mLauncherClass } else { u.unit.mUnitClass }?;
    let ty = world.class(class)?.fields.mUnitType as usize;
    let owner = if player == 0 { crate::units::rec::player_handle_in(world, u.rts.mPlayer) } else { player };
    Some(world.player_by_handle(owner).and_then(|p| p.objects.upgrades.get(ty)).copied().unwrap_or(0))
}

fn unit_upgrade(unit: u64, launcher: bool) -> Option<u64> {
    crate::world::game_hooks::with_world(|world| class_upgrade_in(world, unit, 0, launcher))
}

/// The unit host's statement `op` on unit `unit` (EEUnit.cpp `ee_units_eum_host`): the upgrade's maximum hit points
/// (`a` the other unit), the unit's stats set to its player's upgrade (`a` the player `Init` just gave it).
pub fn eum(op: i32, unit: u64, a: u64) -> Option<i64> {
    use crate::units::eu_more::{EE_UNITS_EUM_SET_STATS, EE_UNITS_EUM_UPGRADE_MAX_HIT_POINTS};
    match op {
        EE_UNITS_EUM_UPGRADE_MAX_HIT_POINTS => {
            let upgrade = unit_upgrade(a, false)?;
            crate::units::rec::with_stats(upgrade, |s| s.upgrade().fields.mMaxHitPoints as i64)
        }
        EE_UNITS_EUM_SET_STATS => {
            // the upgrade of the player object `Init` was given (the original's `mPlayer`, a pointer), not of the
            // unit's player id: while a reload loads its game state (`ReloadSavedGame`: the save loaded, then the
            // old world cleared), the id's world slot still holds the old world's player, whose upgrades the clear
            // frees (the scenario editor's Return to Editor read a freed upgrade's model)
            crate::world::game_hooks::with_world_mut(|world| {
                let upgrade = class_upgrade_in(world, unit, a, false)?;
                crate::units::rec::unit_mut_in(world, unit)?.unit.mStats = crate::ids::StatsHandle::from_u64(upgrade);
                Some(0)
            })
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
    let upgrade = unit_upgrade(unit, true)?;
    f[0] = crate::units::rec::with_stats(upgrade, |s| s.upgrade().fields.mLaunchSpeed)?;
    Some(0)
}

#[cfg(test)]
#[path = "player_upgrades_tests.rs"]
mod tests;

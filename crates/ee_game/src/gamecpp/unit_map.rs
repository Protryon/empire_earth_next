//! Calamity manager and weather operations for the unit hosts.

use super::P;
use std::ffi::c_void;

// ---- the world's managers the unit hosts asked (sim round 1): the calamity manager, the weather

/// `USingleton<EECalamityManager>::GetInstance()`'s `IsCalamityActive(class_enum)` (false before the manager exists:
/// a new manager has no calamity).
pub fn ee_units_g_calamity_active(class_enum: i32) -> bool {
    let m = super::calamity_objects::calamity_manager();
    m != 0 && super::calamity_objects::calamity_is_active(m, class_enum)
}

/// The manager's class of the enum (`ee_gamecpp_calamity_class_of`; NULL before the manager exists: a new manager has
/// no class).
pub fn ee_units_g_calamity_class(class_enum: u32) -> *mut c_void {
    let m = super::calamity_objects::calamity_manager();
    if m == 0 {
        return std::ptr::null_mut();
    }
    super::calamity_objects::ee_gamecpp_calamity_class_of(m as *mut c_void, class_enum)
}

/// The manager's class's `LoadMedia` (`load`) or `UnloadMedia` for the player (`ee_gamecpp_calamity_class_media`).
pub fn ee_units_g_calamity_media(player: *mut c_void, class_enum: u32, load: bool) {
    let m = super::calamity_objects::calamity_manager();
    if m != 0 {
        super::calamity_objects::calamity_class_media(m, player as P, class_enum, load);
    }
}

/// `EECalamityManager::GetInstance()->CreateCalamity(...)`.
#[allow(clippy::too_many_arguments)]
pub fn ee_units_g_calamity_create(
    kind: i32,
    class_enum: u32,
    caster_id: u32,
    target_id: u32,
    x: i32,
    y: i32,
    player: u32,
) -> bool {
    let m = super::calamity_objects::calamity_manager();
    m != 0
        && super::calamity_objects::ee_gamecpp_calamity_create(
            m as *mut c_void,
            kind,
            class_enum,
            caster_id,
            target_id,
            x,
            y,
            player,
        )
}

/// `gWorld.mEnvironmentManager`'s `IsInStorm(tile (x, y), false, true)`.
pub fn ee_units_g_in_storm(x: i32, y: i32) -> bool {
    let tile: [i32; 2] = [x, y];
    super::weather::ee_gamecpp_env_is_in_storm(
        super::records::g_fields().mEnvironmentManager as *mut c_void,
        tile.as_ptr().cast(),
        false,
        true,
    )
}

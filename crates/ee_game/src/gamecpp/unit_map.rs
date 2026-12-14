//! Calamity manager operations for the unit hosts.

use super::P;
use std::ffi::c_void;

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

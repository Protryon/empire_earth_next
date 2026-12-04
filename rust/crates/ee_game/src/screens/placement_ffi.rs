//! The wall and gate placements' start and end (`EEUIBuildWall::Initialize` 0x256456, `Terminate` 0x2564a2;
//! `EEUIBuildGate::ClearGhostUnits` 0x2561c9, `Initialize` 0x2561ff, `Terminate` 0x256245) over their records
//! (`EeScreensBuildWallFields`, `EeScreensBuildGateFields`: the members from `mState` / `mUnitClass` on) and the
//! world's one-statement shims (EEUIBuildWall.cpp, EEUIBuildGate.cpp).
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;

use crate::screens::hud_ctl::EeScreensPoint;
use crate::screens::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields};

/// cbindgen:ignore
mod sys {
    use core::ffi::c_void;

    extern "C" {
        pub fn ee_screenscpp_pl_wall_load_media(player: i32, technology: i32);
        pub fn ee_screenscpp_pl_wall_unload_media(player: i32, technology: i32);
        pub fn ee_screenscpp_pl_gate_load_media(player: i32, unit_class: *mut c_void);
        pub fn ee_screenscpp_pl_gate_unload_media(player: i32, unit_class: *mut c_void);
    }
}

/// Calls `gUIManager->GetScenarioEditorForm()->UnitCall(what, 0, arg)`.
#[cfg(not(test))]
fn se_unit_call(what: u32, arg: *mut c_void) {
    use crate::screens::editor_form::EE_SCREENS_SEFM_GROUP;
    use crate::screens::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS;
    let editor = crate::screens::editor_form_ffi::editor_rust() as usize;
    let group =
        crate::screens::editor_calls::sefm_get(editor, EE_SCREENS_SEFM_GROUP + EE_SCREENS_SE_EDITOR_TAB_UNITS as u32);
    // SAFETY: the editor form's live unit tab group and unit tab
    unsafe {
        let tab = crate::screens::editor_groups_ffi::ee_screens_segr_tab(group as *const _);
        crate::screens::editor_unit_ffi::ee_screens_seun_call(tab.cast(), what, 0, 0.0, 0.0, arg);
    }
}

#[cfg(test)]
fn se_unit_call(_what: u32, _arg: *mut c_void) {}

/// `EEUIBuildWall()` (`editor`: `EESEUIBuildWall()`).
#[no_mangle]
pub extern "C" fn ee_screens_wall_new(editor: bool) -> EeScreensBuildWallFields {
    EeScreensBuildWallFields::new(editor)
}

/// `EEUIBuildGate()` (`editor`: `EESEUIBuildGate()`).
#[no_mangle]
pub extern "C" fn ee_screens_gate_new(editor: bool) -> EeScreensBuildGateFields {
    EeScreensBuildGateFields::new(editor)
}

/// `EEUIBuildWall::Cancel` (the main game form leaves the mode) or `EESEUIBuildWall::Cancel` (the unit tab's).
#[no_mangle]
pub unsafe extern "C" fn ee_screens_wall_cancel(wall: *mut EeScreensBuildWallFields) {
    // SAFETY: the placement's live record
    unsafe {
        if (*wall).editor {
            se_unit_call(crate::screens::editor_unit_ffi::EE_SCREENS_SEUN_CANCEL_WALL, wall.cast());
        } else {
            crate::screens::ui14a_direct::pl_main_cancel();
        }
    }
}

/// `EEUIBuildWall::Build` (the main game form's build action builds the wall from the start to the end) or
/// `EESEUIBuildWall::Build` (the unit tab places it).
#[no_mangle]
pub unsafe extern "C" fn ee_screens_wall_build(wall: *mut EeScreensBuildWallFields) {
    // SAFETY: the placement's live record
    unsafe {
        let w = &*wall;
        if w.editor {
            se_unit_call(crate::screens::editor_unit_ffi::EE_SCREENS_SEUN_PLACE_WALL, core::ptr::null_mut());
        } else {
            crate::screens::ui14a_direct::pl_main_build_wall(w.start.x, w.start.y, w.end.x, w.end.y);
        }
    }
}

/// `EEUIBuildGate::Cancel` or `EESEUIBuildGate::Cancel`.
#[no_mangle]
pub unsafe extern "C" fn ee_screens_gate_cancel(gate: *mut EeScreensBuildGateFields) {
    // SAFETY: the placement's live record
    unsafe {
        if (*gate).editor {
            se_unit_call(crate::screens::editor_unit_ffi::EE_SCREENS_SEUN_CANCEL_GATE, gate.cast());
        } else {
            crate::screens::ui14a_direct::pl_main_cancel();
        }
    }
}

/// `EEUIBuildGate::Build(location, direction)` (the main game form's build action) or `EESEUIBuildGate::Build`.
#[no_mangle]
pub unsafe extern "C" fn ee_screens_gate_build(gate: *mut EeScreensBuildGateFields, x: f32, y: f32, direction: i32) {
    // SAFETY: the placement's live record
    unsafe {
        if (*gate).editor {
            se_unit_call(crate::screens::editor_unit_ffi::EE_SCREENS_SEUN_PLACE_GATE, core::ptr::null_mut());
        } else {
            crate::screens::ui14a_direct::pl_main_build_gate(x, y, direction);
        }
    }
}

/// No point yet (-99, -99).
const NO_POINT: EeScreensPoint = EeScreensPoint { x: -99.0, y: -99.0 };

/// `EEUIBuildWall::Initialize`: starts wall placement for a player: no points yet, the wall class's media loaded.
pub unsafe extern "C" fn ee_screens_wall_initialize(wall: *mut EeScreensBuildWallFields, player: i32) {
    // SAFETY: the placement's live record
    unsafe {
        let w = &mut *wall;
        w.start = NO_POINT;
        w.end = NO_POINT;
        w.state = 0;
        sys::ee_screenscpp_pl_wall_load_media(player, w.technology);
        (*wall).player = player;
    }
}

/// `EEUIBuildWall::Terminate`: ends wall placement: unlocks the cursor and unloads the wall class's media.
pub unsafe extern "C" fn ee_screens_wall_terminate(wall: *mut EeScreensBuildWallFields) {
    // SAFETY: the placement's live record
    unsafe {
        crate::screens::ui14a_direct::pl_unlock_cursor();
        sys::ee_screenscpp_pl_wall_unload_media((*wall).player, (*wall).technology);
    }
}

/// `EEUIBuildGate::ClearGhostUnits`: restores the player's wall colours and removes the gate ghost.
pub unsafe extern "C" fn ee_screens_gate_clear_ghosts(gate: *mut EeScreensBuildGateFields) {
    // SAFETY: the placement's live record
    unsafe {
        crate::screens::ui14a_direct::pl_gate_unhighlight((*gate).player, (*gate).wall_type);
        crate::screens::es_direct::ghosts_lock_enter();
        crate::screens::cpp_direct::world_clear_ghosts();
        crate::screens::es_direct::ghosts_lock_leave();
    }
}

/// `EEUIBuildGate::Initialize`: starts gate placement for a player: highlights the walls a gate can go on and loads
/// the gate's media.
pub unsafe extern "C" fn ee_screens_gate_initialize(gate: *mut EeScreensBuildGateFields, player: i32) {
    // SAFETY: the placement's live record
    unsafe {
        crate::screens::ui14a_direct::pl_gate_highlight(player, (*gate).wall_type);
        let g = &mut *gate;
        g.tile_x = -99;
        g.tile_y = -99;
        g.direction = 2;
        g.player = player;
        sys::ee_screenscpp_pl_gate_load_media(player, g.unit_class);
    }
}

/// `EEUIBuildGate::Terminate`: ends gate placement: removes highlights and ghosts, unlocks the cursor and unloads the
/// gate's media.
pub unsafe extern "C" fn ee_screens_gate_terminate(gate: *mut EeScreensBuildGateFields) {
    // SAFETY: the placement's live record
    unsafe {
        ee_screens_gate_clear_ghosts(gate);
        crate::screens::ui14a_direct::pl_unlock_cursor();
        sys::ee_screenscpp_pl_gate_unload_media((*gate).player, (*gate).unit_class);
    }
}

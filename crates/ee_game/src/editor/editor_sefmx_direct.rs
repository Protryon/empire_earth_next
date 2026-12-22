//! The unit tab's and the shared maker's statements on their Rust owners.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_form::FormCommand;
use crate::gamecpp::globals::set;
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

/// The unit tab's host ops and statements answered in Rust (were `ee_screenscpp_seunx` cases: `EE_SCREENS_SEUN_OP_*`
/// with p0 the tab's control, `EE_SCREENS_SEUNX_*` with p0 the made object's out slot, p1 the object, p2 a second
/// one); None for the C++ host's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn seunx(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    op: u32,
    p: [usize; 3],
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    out: &mut usize,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    use crate::editor::editor_seunx::*;
    use crate::editor::editor_unit::*;
    let mut slot = |v: usize| *out = v;
    match op {
        // ---- the host ops
        EE_SCREENS_SEUN_OP_REDRAW => {
            crate::frame::request_redraw();
        }
        EE_SCREENS_SEUN_OP_CLEAR_SELECTION => {
            crate::editor::editor_calls::run_form_command(FormCommand::ClearSelection, sim_world);
        }
        EE_SCREENS_SEUN_OP_SELECTED_COUNT => {
            return Some(crate::editor::editor_calls::sefm_selected_count() as i32);
        }
        EE_SCREENS_SEUN_OP_IN_VIEW => return Some(Ffi.view_contains(f[0], f[1]) as i32),
        // ---- the statements
        EE_SCREENS_SEUNX_RELEASE_ACTION => Ffi.action_dereference(p[1], sim_world),
        EE_SCREENS_SEUNX_CLEAR_GHOSTS => crate::gamecpp::world::clear_ghosts(owner, sim_world),
        EE_SCREENS_SEUNX_GAME_VIEW => crate::ui_host::cpp_direct::set_game_view(f[0], f[1], f[2], f[3]),
        EE_SCREENS_SEUNX_CLEAR_B529066 => set!(gB529066, false),
        EE_SCREENS_SEUNX_CLEAR_FOLLOWING => session.camera.set_following(false),
        EE_SCREENS_SEUNX_CLEAR_B529068 => set!(gB529068, false),
        EE_SCREENS_SEUNX_MINIMAP => return Some(sim_world.shared.minimap.installed() as i32),
        EE_SCREENS_SEUNX_MINIMAP_REFRESH => crate::gamecpp::minimap::refresh_view(sim_world),
        EE_SCREENS_SEUNX_REDRAW_ALL => {
            crate::frame::request_redraw();
        }
        EE_SCREENS_SEUNX_TYPE_AT => {
            let classes = crate::editor::editor_form_ffi::unit_classes(p[1]);
            return Some(classes.ids.get(i[0] as usize).copied().unwrap_or(-1));
        }
        EE_SCREENS_SEUNX_L_PRESSED => return Some(Ffi.mouse_left_just_pressed() as i32),
        EE_SCREENS_SEUNX_L_RELEASED => return Some(Ffi.mouse_left_just_unpressed() as i32),
        EE_SCREENS_SEUNX_L_DOWN => return Some(Ffi.mouse_left_down() as i32),
        EE_SCREENS_SEUNX_R_DOWN => return Some(Ffi.mouse_right_down() as i32),
        EE_SCREENS_SEUNX_R_PRESSED => return Some(Ffi.mouse_right_just_pressed() as i32),
        EE_SCREENS_SEUNX_R_RELEASED => return Some(Ffi.mouse_right_just_unpressed() as i32),
        EE_SCREENS_SEUNX_GET_UNIT => slot(Ffi.world_unit(i[0] as u32 as u64, sim_world)),
        EE_SCREENS_SEUNX_PLAYER => {
            slot(crate::gamecpp::records::player_at(&sim_world.shared, i[0] as u32 as usize) as usize)
        }
        _ => return crate::editor::editor_seunx_direct::seunx(owner, session, op, p, i, f, out, sim_world),
    }
    Some(0)
}

/// The shared maker's statements answered in Rust (were `ee_screenscpp_sepx` cases: p0 the control or the action, p1
/// a label, a control or an event; a made object's handle into i0 and i1); None for the C++ host's.
pub(crate) fn sepx(op: u32, p: [usize; 3], sim_world: &mut ee_sim::World) -> Option<i32> {
    use crate::editor::editor_sepl::*;
    match op {
        EE_SCREENS_SEPX_POST_ACTION => crate::commands::runtime::post(p[0]),
        EE_SCREENS_SEPX_ACTION_RELEASE => Ffi.action_dereference(p[0], sim_world),
        EE_SCREENS_SEPX_MINIMAP => return Some(sim_world.shared.minimap.installed() as i32),
        EE_SCREENS_SEPX_MINIMAP_REDRAW => crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(sim_world),
        _ => return None,
    }
    Some(0)
}

//! The UI thread's calls (`User Interface Thread/EEUserInterface.cpp`) in Rust (UI lane round 7): the members
//! `ChangeRasterizer`, `ResizeGameScreen`, `PauseGraphics` and
//! `UpdateInterface` (their C++ bodies forward here), and the multi-statement cases of the UI object's hosts
//! (`ee_screenscpp_ui_game`, `ee_screenscpp_ui_message`), over the
//! one-statement shims of [`Cpp`] (`game_cpp.rs`). The hosts' adapters ask these before the C++ host.

use crate::ui_host::game_cpp::Cpp;
use crate::ui_runtime::ui_thread::{
    EE_SCREENS_UI_OP_DIALOG_LOG, EE_SCREENS_UI_OP_HOST_GONE, EE_SCREENS_UI_OP_LOCK, EE_SCREENS_UI_OP_QUICK_LOAD,
    EE_SCREENS_UI_OP_UNLOCK,
};

/// `EEUserInterface::PauseGraphics`: the graphics thread paused, waited for.
pub(crate) fn pause_graphics<C: Cpp + ?Sized>(c: &mut C) {
    c.gfx_post_pause();
    while !c.gfx_paused() {
        c.sleep(1);
    }
}

/// The first frame invalidated before the graphics resume.
pub(crate) fn start_graphics<C: Cpp + ?Sized>(c: &mut C) {
    c.request_redraw();
    c.gfx_post_resume();
}

/// The FPU's 53 bits of precision and its rounding to nearest, put back when something changed them.
pub(crate) fn restore_fpu<C: Cpp + ?Sized>(c: &mut C) {
    if !c.fpu_precision_is_53() {
        c.fpu_set_precision_53();
    }
    if c.fpu_rounding_mode() != 0 {
        c.fpu_round_to_nearest();
    }
}

/// `EEUserInterface::ResizeGameScreen`: the game screen resized (unless the size is unchanged and not forced), the
/// forms laid out again and the mini map redrawn.
pub(crate) fn resize_game_screen<C: Cpp + ?Sized>(
    c: &mut C,
    width: u32,
    height: u32,
    force: bool,
    flag: bool,
    sim_world: &mut ee_sim::World,
) {
    if width == c.game_window_width() && height == c.game_window_height() && !force {
        return;
    }
    c.change_game_screen(width, height, flag, sim_world);
    c.manager_relayout_all();
    if !c.mini_map(sim_world) {
        return;
    }
    c.world_write_lock();
    c.mini_map_redraw_all(sim_world);
    c.world_write_unlock();
}

/// `EEUserInterface::ChangeRasterizer`: the screens released, the old rasterizer deactivated, the new one set and
/// the game screen at the menus' size.
pub(crate) fn change_rasterizer<C: Cpp + ?Sized>(
    c: &mut C,
    owner: &crate::sim_world::WorldCell,
    rasterizer: i32,
    screen: i32,
    sim_world: &mut ee_sim::World,
) {
    c.game_window_client_origin(sim_world);
    let mut i = 0;
    while i < c.rasterizer_screen_count() {
        c.rasterizer_release_screen(owner, i, sim_world);
        i += 1;
    }
    c.delete_effect_batch_buffers();
    let r = c.rasterizer_deactivate(owner);
    c.verify_rasterizer_deactivated(r);
    c.rasterizer_select(rasterizer);
    c.gfx_post_set_rasterizer(screen);
    let (w, h) = (c.menu_width(), c.menu_height());
    resize_game_screen(c, w, h, true, false, sim_world);
}

/// `EEUserInterface::UpdateInterface`: the keyboard and mouse input, the UI under the world's read lock, then the
/// queued actions.
pub(crate) fn update_interface<C: Cpp + ?Sized>(
    c: &mut C,
    process: impl FnOnce(&mut C, &mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    c.keyboard_refresh();
    c.mouse_input_lock_enter();
    c.mouse_refresh();
    c.mouse_update();
    c.mouse_input_lock_leave();
    c.world_read_lock();
    if !c.lobby_shown() {
        c.manager_update_ui(sim_world);
    }
    c.world_read_unlock();
    process(c, sim_world);
}

/// A new client for the communications (its threads started).
pub(crate) fn new_client<C: Cpp + ?Sized>(c: &mut C, world_cell: &'static crate::sim_world::WorldCell) {
    c.new_client(world_cell);
    c.client_start_threads();
}

/// `ee_screenscpp_ui_message`'s case `op`, `None` for one that is not here.
pub(crate) fn ui_message<C: Cpp + ?Sized>(
    c: &mut C,
    op: u32,
    a: i64,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> Option<i64> {
    Some(match op {
        // (the copy lock, 0, is hud_views.rs')
        EE_SCREENS_UI_OP_LOCK => {
            if a == 1 {
                c.world_read_lock();
            } else {
                c.world_write_lock();
            }
            0
        }
        EE_SCREENS_UI_OP_UNLOCK => {
            if a == 1 {
                c.world_read_unlock();
            } else {
                c.world_write_unlock();
            }
            0
        }
        EE_SCREENS_UI_OP_QUICK_LOAD => {
            // The editor owns the shared quick-save file. Loading reads from
            // disk and must not change the flags of an already queued save.
            let load = c.new_editor_quick_load();
            c.post_action(load, sim_world);
            c.action_dereference(load, sim_world);
            c.action_dereference(a as usize, sim_world);
            0
        }
        EE_SCREENS_UI_OP_DIALOG_LOG => {
            c.chat_log_dialog(a as usize);
            0
        }
        EE_SCREENS_UI_OP_HOST_GONE => {
            c.set_quit_flag();
            let action = c.boot_client_host_gone_new();
            c.post_action(action, sim_world);
            c.action_dereference(action, sim_world);
            c.client_disconnect();
            if c.communications() != 0 {
                c.delete_communications();
            }
            new_client(c, world_cell);
            0
        }
        _ => return None,
    })
}

/// Pair both acquisitions even when a host call unwinds. The UI thread can
/// already own the world through a parent command, so use the paired host
/// operations that handle nested writes.
pub(crate) fn with_action_batch<C: Cpp + ?Sized>(c: &mut C, run: impl FnOnce()) {
    struct Batch<'a, C: Cpp + ?Sized> {
        host: &'a mut C,
        world_locked: bool,
    }
    impl<C: Cpp + ?Sized> Drop for Batch<'_, C> {
        fn drop(&mut self) {
            if self.world_locked {
                self.host.world_write_unlock();
            }
            self.host.manager_unlock_for_copy();
        }
    }

    c.manager_lock_for_copy();
    let mut batch = Batch { host: c, world_locked: false };
    batch.host.world_write_lock();
    batch.world_locked = true;
    run();
}

#[cfg(test)]
#[path = "ui_calls_tests.rs"]
mod tests;

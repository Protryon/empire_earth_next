//! The UI thread's calls (`User Interface Thread/EEUserInterface.cpp`) in Rust (UI lane round 7): the members
//! `ChangeRasterizer`, `ResizeGameScreen`, `PauseGraphics` and
//! `UpdateInterface`, and what the UI object's hosts share, over the one-statement shims of [`Cpp`] (`game_cpp.rs`).

use crate::sim_world::ReleasedWorld;
use crate::ui_host::game_cpp::Cpp;

/// `EEUserInterface::PauseGraphics`: the graphics thread paused, waited for.
pub(crate) fn pause_graphics<C: Cpp + ?Sized>(c: &mut C, owner: &crate::sim_world::WorldCell) {
    c.gfx_post_pause(owner);
    c.gfx_wait_paused(true, owner);
}

pub(crate) fn start_graphics<C: Cpp + ?Sized>(c: &mut C, owner: &crate::sim_world::WorldCell) {
    c.gfx_post_resume(owner);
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
    c.mini_map_redraw_all(sim_world);
}

/// `EEUserInterface::ChangeRasterizer`: the display opened again with the game screen at the menus' size.
pub(crate) fn change_rasterizer<C: Cpp + ?Sized>(c: &mut C, sim_world: &mut ee_sim::World) {
    let (w, h) = (c.menu_width(), c.menu_height());
    resize_game_screen(c, w, h, true, false, sim_world);
}

/// `EEUserInterface::UpdateInterface`: the keyboard and mouse input, the UI, then the queued actions.
pub(crate) fn update_interface<C: Cpp + ?Sized>(
    c: &mut C,
    process: impl FnOnce(&mut C, &mut ReleasedWorld<'_>),
    owner: &crate::sim_world::WorldCell,
    world: &mut ReleasedWorld<'_>,
) {
    world.command(|sim_world| {
        c.keyboard_refresh();
        c.mouse_refresh_and_update(owner);
        if !c.lobby_shown() {
            c.manager_update_ui(sim_world);
        }
    });
    process(c, world);
    #[cfg(not(test))]
    crate::editor::editor_form_ffi::publish_view();
}

/// A new client for the communications (its threads started).
pub(crate) fn new_client<C: Cpp + ?Sized>(c: &mut C, world_cell: &'static crate::sim_world::WorldCell) {
    c.new_client(world_cell);
    c.client_start_threads();
}

#[cfg(test)]
#[path = "ui_calls_tests.rs"]
mod tests;

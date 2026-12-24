//! The screens' calls to the graphics thread: the render objects' list, the UI's render object, the posts (fade in,
//! screenshot, pause, resume).

use crate::rts::render_objects as ro;

/// Whether the graphics object lives.
pub(crate) fn has_graphics(owner: &crate::sim_world::WorldCell) -> bool {
    owner.graphics_thread.exists()
}

/// `gGraphics->PostClearRenderObjects()`.
pub(crate) fn clear_render_objects(owner: &crate::sim_world::WorldCell) {
    ro::post_clear(&owner.graphics_thread);
}

/// `gGraphics->PostPushRenderObject(gU56534C)` (the UI's render object).
pub(crate) fn push_ui_render_object(owner: &crate::sim_world::WorldCell) {
    ro::post_push(&owner.graphics_thread, ro::RenderObject::UserInterface);
}

/// `EEPostGraphicsAll()`: the game's render objects posted, the UI's last.
pub(crate) fn post_graphics_all(owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::render_object::post_render_objects(&owner.graphics_thread, true);
}

/// `gGraphics->PostFadeIn(value)`.
pub(crate) fn fade_in(value: u32, owner: &crate::sim_world::WorldCell) {
    ro::post_fade_in(&owner.graphics_thread, value);
}

/// `gGraphics->PostPause()` (its result ignored).
pub(crate) fn post_pause(owner: &crate::sim_world::WorldCell) {
    uim_post_pause(owner);
}

/// `gGraphics->PostPause() == kErrorOK`.
pub(crate) fn uim_post_pause(owner: &crate::sim_world::WorldCell) -> bool {
    owner.graphics_thread.request_pause(true)
}

/// `gGraphics->PostResume()`.
pub(crate) fn post_resume(owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.request_pause(false);
}

pub(crate) fn wait_paused(paused: bool, owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.wait_paused(paused);
}

pub(crate) fn wait_for_queue(owner: &crate::sim_world::WorldCell) {
    owner.graphics_thread.wait_for_queue();
}

/// The UI holds the world writer. Finish teardown here after drawing stops
/// so the graphics queue never waits for the caller's own lock.
pub fn release_scene(sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::render_object::release_scene(owner, sim_world);
}

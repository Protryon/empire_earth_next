//! The screens' graphics thread calls answered in Rust (LLE/UI round 8; were `ee_screenscpp_*` shims of
//! EEUserInterface.cpp on `gGraphics` and the render objects): the render objects' list, the UI's render object, the
//! posts (fade in, screenshot, pause, resume).

use crate::rts::render_objects as ro;

/// The graphics object's key (0: none).
pub fn graphics() -> usize {
    crate::rts::graphics::GraphicsId::current().map_or(0, crate::rts::graphics::GraphicsId::raw)
}

/// `gGraphics->PostClearRenderObjects()`.
pub fn clear_render_objects() {
    ro::post_clear();
}

/// `gGraphics->PostPushRenderObject(gU56534C)` (the UI's render object).
pub fn push_ui_render_object() {
    ro::post_push(ro::RenderObject::UserInterface);
}

/// `EEPostGraphicsAll()`: the game's render objects posted, the UI's last.
pub fn post_graphics_all() {
    crate::gamecpp::render_object::post_render_objects(true);
}

/// `gGraphics->PostFadeIn(value)`.
pub fn fade_in(value: u32) {
    ro::post_fade_in(value);
}

/// `gGraphics->PostScreenShot(capture)` (message 0x505).
pub fn capture_post(capture: usize) {
    let Some(request) = crate::gamecpp::render_to::ScreenCapture::get(capture) else { return };
    let graphics = crate::rts::graphics::GraphicsId::current();
    if !graphics.is_some_and(|g| crate::rts::graphics::post_direct(g, 0x505, (capture, 0)).is_ok()) {
        request.complete(capture);
    }
}

/// `gGraphics->PostPause()` (its result ignored).
pub fn post_pause() {
    uim_post_pause();
}

/// `gGraphics->PostPause() == kErrorOK`.
pub fn uim_post_pause() -> bool {
    crate::rts::graphics::request_pause(true).is_ok()
}

/// `gGraphics->PostResume()`.
pub fn post_resume() {
    let _ = crate::rts::graphics::request_pause(false);
}

/// `gGraphics->PostSetRasterizer(gRasterizer, screen)` (message 0x407).
pub fn post_set_rasterizer(screen: i32) {
    let Some(graphics) = crate::rts::graphics::GraphicsId::current() else { return };
    let _ = crate::rts::graphics::post_direct(
        graphics,
        0x407,
        (
            crate::gamecpp::rast::current().map_or(0, ee_render::ge::rastobj::RasterizerId::address),
            screen as u32 as usize,
        ),
    );
}

/// The UI holds the world writer. Finish teardown here after drawing stops
/// so the graphics queue never waits for the caller's own lock.
pub fn release_scene(sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::render_object::release_scene(owner, sim_world);
}

/// `EEGraphics::PostMessage50AAndWait` on gGraphics.
pub fn wait_50a() {
    crate::gamecpp::render_to::post_queue_barrier_and_wait(crate::rts::graphics::GraphicsId::current());
}

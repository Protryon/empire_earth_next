//! What the graphics thread and the mouse ask of the renderer, the input system and the window (rts graphics.rs
//! `GraphicsCpp`): the scene's start, the frame shown and the mouse.

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// The scene begins; false when there is no frame to draw into.
pub fn begin_scene(g: &mut ee_render::renderer::system::System) -> bool {
    g.begin_scene()
}
/// The 3D world from here to [`finish_world`]: drawn at the render resolution.
pub fn begin_world(g: &mut ee_render::renderer::system::System) {
    g.begin_world();
}
/// The 3D world is drawn: what follows goes over it.
pub fn finish_world(g: &mut ee_render::renderer::system::System) {
    g.finish_world();
}
/// The frame shown in the window.
pub fn show_frame(g: &mut ee_render::renderer::system::System) {
    g.show();
}
/// The alpha reference 0 before the render objects' scenes: the 3D scene's.
pub fn reset_alpha_reference(g: &mut ee_render::renderer::system::System) {
    crate::gamecpp::rast::scene_in(g, |s| s.alpha_ref = 0.0);
}

// ---- the mouse

/// Made once with the game's objects, and never replaced.
static MOUSE: std::sync::OnceLock<super::mouse::EeRtsMouseFields> = std::sync::OnceLock::new();

pub(crate) fn mouse_new() {
    MOUSE.get_or_init(|| super::mouse::initial_fields(ee_base::plat_winit::primary_display_size().unwrap_or_default()));
}
pub(crate) fn mouse_signals() -> Option<std::sync::Arc<ee_render::gfx::input_views::MouseSignals>> {
    MOUSE.get().map(|mouse| mouse.signals.clone())
}
/// `gISMouse->Refresh()` and `gMouse->Update()`: the device's motion, buttons and wheel read, and the pointer moved.
pub fn mouse_refresh_and_update() {
    mouse_update(|device| device.refresh());
}
/// `gISMouse->RefreshXY()` and `gMouse->Update()`: only the device's motion read, for the frame drawn next.
pub fn mouse_follow() {
    mouse_update(|device| device.refresh_xy());
}
fn mouse_update(read: impl FnOnce(ee_base::input::system::SystemMouse)) {
    let read = || {
        if let Some(device) = ee_base::input::system::mouse() {
            read(device);
        }
    };
    match MOUSE.get() {
        Some(mouse) => super::mouse::update_live(mouse, read),
        None => read(),
    }
}

/// `SIM_MODE`.
pub fn sim_mode() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get()
}

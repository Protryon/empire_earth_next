//! What the graphics thread and the mouse ask of the renderer, the input system and the window (rts graphics.rs
//! `GraphicsCpp`): the scene's start, the frame shown and the mouse.

// ---- the graphics thread's (rts graphics.rs GraphicsCpp)

/// The scene begins; false when there is no frame to draw into.
pub fn begin_scene(g: &mut ee_render::renderer::system::System) -> bool {
    g.begin_scene()
}
/// The frame shown in the window.
pub fn show_frame(g: &mut ee_render::renderer::system::System) {
    g.show();
}

/// `SIM_MODE`.
pub fn sim_mode() -> bool {
    ee_base::plat_core::sim::SIM_MODE.get()
}

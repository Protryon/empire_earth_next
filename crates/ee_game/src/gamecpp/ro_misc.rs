//! Clear the game viewport's depth buffer before drawing effects.

/// EEROEffects::SceneStarting: the main viewport's view rectangle's z buffer cleared to 1.
pub fn effects_scene_starting(g: &mut ee_render::renderer::system::System) {
    let rect = super::rast::frame_viewport(g).view_rectangle;
    g.clear_depth(&rect, 1.0);
}

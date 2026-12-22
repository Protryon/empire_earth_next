//! Clear the game viewport's depth buffer before drawing effects.

use super::rast::rast;

/// EEROEffects::SceneStarting: the main viewport's view rectangle's z buffer cleared to 1.
pub fn ee_gamecpp_ov_effects_scene_starting(g: &mut ee_render::renderer::system::System) {
    let rect = super::rast::frame_viewport(g).view_rectangle;
    rast().clear_z_on(&mut g.gx(), 1.0, &rect);
}

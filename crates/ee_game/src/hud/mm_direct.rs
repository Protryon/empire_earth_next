//! Minimap geometry and access to the live terrain, world and camera state.

#[cfg(not(test))]
pub(crate) use round13::*;

#[cfg(not(test))]
mod round13 {
    /// The view of the camera as it is now, over the snapshot's map.
    pub(crate) fn camera_lines(
        map: &crate::rts::minimap::Snapshot,
        camera: &ee_render::camera::GameCamera,
        window: (u32, u32),
        rect: (f32, f32),
    ) -> [[f32; 4]; 4] {
        let (viewport, orthographic) = camera.projection();
        let view = ee_render::view::minimap::view_trapezoid(&viewport, orthographic, &map.map_to_pixel);
        crate::hud::mini_map::camera_outline(view.corners.map(|p| [p.x, p.y]), window.0, window.1, rect.0, rect.1)
    }
}

//! Minimap geometry and access to the live terrain, world and camera state.
use ee_base::math::types::GeRectangle;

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
        let view = ee_render::gfx::minimap::view_trapezoid(&viewport, orthographic, &map.map_to_pixel);
        crate::hud::mini_map::camera_outline(view.corners.map(|p| [p.x, p.y]), window.0, window.1, rect.0, rect.1)
    }
}

/// The mini map's bounds (`EEUIMiniMap::sBounds` of old: the last update's, read by the next).
static BOUNDS: std::sync::Mutex<GeRectangle> =
    std::sync::Mutex::new(GeRectangle { bottom: 0.0, left: 0.0, right: 0.0, top: 0.0 });
/// `EEUIMiniMap::sBounds` edge (0=left, 1=top, 2=right, 3=bottom).
pub(crate) fn mm_bounds_edge(edge: u32) -> f32 {
    let b = *BOUNDS.lock().unwrap_or_else(|e| e.into_inner());
    match edge {
        0 => b.left,
        1 => b.top,
        2 => b.right,
        _ => b.bottom,
    }
}
pub(crate) fn mm_set_bounds(left: f32, top: f32, right: f32, bottom: f32) {
    *BOUNDS.lock().unwrap_or_else(|e| e.into_inner()) = GeRectangle { left, top, right, bottom };
}

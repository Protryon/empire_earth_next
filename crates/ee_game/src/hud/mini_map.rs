//! Minimap projection, bounds, camera outline and pointer actions.

use ee_base::math::types::{GeRectangle, GeTransformation};
use ee_render::view::minimap::MapExtent;

/// `GETransformation::Apply(GE2DPoint)` over the matrix's six 2D entries (m00, m01, m03, m10, m11, m13).
pub(crate) fn apply(m: &[f32; 6], p: [f32; 2]) -> [f32; 2] {
    [p[1] * m[1] + p[0] * m[0] + m[2], p[0] * m[3] + p[1] * m[4] + m[5]]
}

fn edges([c0, c1, c2, c3]: [[f32; 2]; 4]) -> [[[f32; 2]; 2]; 4] {
    [[c0, c2], [c2, c3], [c3, c1], [c1, c0]]
}

pub(crate) fn signal_point(
    map_to_pixel: &GeTransformation,
    flare: Option<[f32; 2]>,
    free_camera: bool,
) -> Option<[f32; 2]> {
    let tile = flare.filter(|_| !free_camera)?;
    Some(apply(&entries(map_to_pixel), tile))
}

/// Convert logical minimap pixels into fractions of the current game or editor widget.
pub(crate) fn fractional_scale(window_w: u32, window_h: u32, rect_w: f32, rect_h: f32) -> [f32; 2] {
    let (sx, sy) = ee_render::view::minimap::map_scale(window_w, window_h, rect_w, rect_h);
    let inv_w = if rect_w > 0.0 { sx / rect_w } else { 1.0 / 128.0 };
    let inv_h = if rect_h > 0.0 { sy / rect_h } else { 1.0 / 128.0 };
    [inv_w, inv_h]
}

/// The four camera edges in normalized iced minimap coordinates.
pub(crate) fn camera_outline(
    corners: [[f32; 2]; 4],
    window_w: u32,
    window_h: u32,
    rect_w: f32,
    rect_h: f32,
) -> [[f32; 4]; 4] {
    let [inv_w, inv_h] = fractional_scale(window_w, window_h, rect_w, rect_h);
    edges(corners.map(|[x, y]| [x * inv_w, y * inv_h])).map(|[[x0, y0], [x1, y1]]| [x0, y0, x1, y1])
}

/// The six entries of a transformation that [`apply`] uses.
pub(crate) fn entries(matrix: &GeTransformation) -> [f32; 6] {
    [(0, 0), (0, 1), (0, 3), (1, 0), (1, 1), (1, 3)].map(|(row, column)| matrix.m[row][column])
}

/// The map's edges in mini-map units: its corner tiles' centres.
pub(crate) fn bounds(map: MapExtent, map_to_pixel: &GeTransformation) -> GeRectangle {
    let (w, h, s) = (map.width as f32, map.height as f32, map.size as f32);
    let m = &entries(map_to_pixel);
    GeRectangle {
        left: apply(m, [0.5, h - 1.0 + 0.5])[0],
        top: apply(m, [0.5, h + 0.5])[1],
        right: apply(m, [s - 1.0 + 0.5, w + 0.5])[0],
        bottom: apply(m, [s - 1.0 + 0.5, w - 1.0 + 0.5])[1],
    }
}

/// Flare targeting takes a point in mini-map units (`local`) and truncates the resulting tile coordinates toward zero.
pub(crate) fn flare_tile(matrix: &[f32; 6], local: [f32; 2]) -> (i64, i64) {
    let world = apply(matrix, local);
    (world[0] as i32 as i64, world[1] as i32 as i64)
}

#[cfg(test)]
mod tests;

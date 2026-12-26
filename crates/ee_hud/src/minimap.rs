//! Pure 2D projection used by the game and its Iced minimap.

/// GETransformation::Apply over the six entries m00, m01, m03, m10, m11, m13.
pub fn apply(m: &[f32; 6], p: [f32; 2]) -> [f32; 2] {
    [p[1] * m[1] + p[0] * m[0] + m[2], p[0] * m[3] + p[1] * m[4] + m[5]]
}

/// Corners in top left, top right, bottom left, bottom right order.
pub fn outline(corners: [[f32; 2]; 4], [sx, sy]: [f32; 2]) -> [[f32; 4]; 4] {
    let [a, b, c, d] = corners.map(|[x, y]| [x * sx, y * sy]);
    [[a, c], [c, d], [d, b], [b, a]].map(|[[x0, y0], [x1, y1]]| [x0, y0, x1, y1])
}

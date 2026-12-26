//! Ground shadows use a textured square at a fixed height above the terrain.
pub const SHADOW_HEIGHT: f32 = 0.01;
pub const SHADOW_FADE: f32 = 0.1;

/// Position (x,y) and texture coordinates (u,v) of the original StaticShadow quad.
pub const CORNERS: [(f32, f32, f32, f32); 4] =
    [(-0.5, 0.5, 0.0, 0.0), (0.5, 0.5, 1.0, 0.0), (-0.5, -0.5, 0.0, 1.0), (0.5, -0.5, 1.0, 1.0)];
pub const TRIANGLES: [[u32; 3]; 2] = [[0, 3, 1], [0, 2, 3]];

/// A unit's ground-shadow scale after height fade, or `None` when the unit casts
/// no shadow (`shadow_scale <= 0` or `height >= 10`).
pub fn unit_shadow_scale(scale: f32, class_scale: f32, shadow_scale: f32, z: f32, ground_z: f32) -> Option<f32> {
    if shadow_scale <= 0.0 || shadow_scale.is_nan() {
        return None;
    }
    let mut fade = 1.0 - (z - ground_z) * SHADOW_FADE;
    if 1.0 < fade {
        fade = 1.0;
    }
    (fade > 0.0).then(|| (scale / class_scale * shadow_scale) * fade)
}

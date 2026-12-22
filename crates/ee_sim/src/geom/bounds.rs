//! Shared frame bounds for procedural collision and drawing geometry.
use ee_base::math::types::{Ge3DPoint, GeBoundingBox};
use ee_base::math::um::sqrt;

/// `ComputeBoundingBoxes` for one frame: from the first point, each axis takes a smaller value as its minimum,
/// else a larger one as its maximum; then `Define`.
pub fn frame_box(points: &[Ge3DPoint]) -> GeBoundingBox {
    let first = points.first().copied().unwrap_or_default();
    let (mut min, mut max) = (first, first);
    for p in points {
        if p.x < min.x {
            min.x = p.x;
        } else if p.x > max.x {
            max.x = p.x;
        }
        if p.y < min.y {
            min.y = p.y;
        } else if p.y > max.y {
            max.y = p.y;
        }
        if p.z < min.z {
            min.z = p.z;
        } else if p.z > max.z {
            max.z = p.z;
        }
    }
    GeBoundingBox::new(min, max)
}

/// `ComputeBoundingVolumes`' centre: the mean of every frame's two corners (`1 / (frames * 2)` times the sums).
pub fn center(boxes: &[GeBoundingBox]) -> Ge3DPoint {
    let scale = 1.0f32 / (boxes.len() as u32 as f32 * 2.0);
    let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
    for b in boxes {
        let (min, max) = (b.bottom_left_front, b.top_right_back);
        x += min.x + max.x;
        y += min.y + max.y;
        z += min.z + max.z;
    }
    Ge3DPoint { x: scale * x, y: scale * y, z: scale * z }
}

/// `ComputeBoundingVolumes`' radius of one frame: the root of the largest squared distance from the centre.
pub fn radius(center: Ge3DPoint, points: &[Ge3DPoint]) -> f32 {
    let mut largest = 0.0f32;
    for &p in points {
        let d = center.distance_to_squared(p);
        if d > largest {
            largest = d;
        }
    }
    sqrt(largest)
}

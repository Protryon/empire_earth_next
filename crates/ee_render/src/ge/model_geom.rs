//! Built-model rendering geometry. The simulation supplies shared bounds calculations.

use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
pub use ee_sim::geom::bounds::{center, frame_box, radius};
/// `ComputeModelNormals` for one frame: each LOD 0 triangle's (p3 - p1) x (p2 - p1), unnormalized, summed into its
/// three corners, then every sum normalized. An index past the points reads a zero point and adds nowhere (the
/// C++ read and wrote past its arrays).
pub fn vertex_normals(points: &[Ge3DPoint], indices: &[u32]) -> Vec<GeVector> {
    let mut sums = vec![GeVector::default(); points.len()];
    let at = |i: u32| points.get(i as usize).copied().unwrap_or_default();
    for t in indices.as_chunks::<3>().0 {
        let (p1, p2, p3) = (at(t[0]), at(t[1]), at(t[2]));
        let e1 = GeVector { x: p2.x - p1.x, y: p2.y - p1.y, z: p2.z - p1.z };
        let e2 = GeVector { x: p3.x - p1.x, y: p3.y - p1.y, z: p3.z - p1.z };
        let n = e2.cross(e1);
        for &i in t {
            if let Some(s) = sums.get_mut(i as usize) {
                s.x += n.x;
                s.y += n.y;
                s.z += n.z;
            }
        }
    }
    for s in sums.iter_mut() {
        s.normalize();
    }
    sums
}

/// `PrepareTransforms`' graphics transform: post x (the 3x3 of internal x pre scaled, its translation kept).
pub fn graphics_transform(
    internal: &GeTransformation,
    pre: &GeTransformation,
    post: &GeTransformation,
    scale: f32,
) -> GeTransformation {
    let t = internal.compose(pre);
    let mut scaled = GeTransformation::default();
    for r in 0..3 {
        for c in 0..3 {
            scaled.m[r][c] = t.m[r][c] * scale;
        }
        scaled.m[r][3] = t.m[r][3];
    }
    scaled.m[3] = [0.0, 0.0, 0.0, 1.0];
    post.compose(&scaled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::math::types::GeBoundingBox;

    fn p(x: f32, y: f32, z: f32) -> Ge3DPoint {
        Ge3DPoint::new(x, y, z)
    }

    #[test]
    fn a_box_takes_the_minimum_before_the_maximum() {
        // the else: a point below the first point's x never raises the maximum
        let b = frame_box(&[p(1.0, 1.0, 1.0), p(0.0, 2.0, -1.0), p(3.0, 0.0, 5.0)]);
        assert_eq!(b.bottom_left_front, p(0.0, 0.0, -1.0));
        assert_eq!(b.top_right_back, p(3.0, 2.0, 5.0));
        assert_eq!((b.width, b.height, b.depth), (3.0, 6.0, 2.0));
    }

    #[test]
    fn centre_and_radius() {
        let boxes = [
            GeBoundingBox::new(p(0.0, 0.0, 0.0), p(2.0, 2.0, 2.0)),
            GeBoundingBox::new(p(2.0, 2.0, 2.0), p(4.0, 4.0, 4.0)),
        ];
        let c = center(&boxes);
        assert_eq!(c, p(2.0, 2.0, 2.0));
        assert_eq!(radius(c, &[p(2.0, 2.0, 2.0), p(2.0, 5.0, 6.0)]), 5.0);
        assert_eq!(radius(c, &[]), 0.0);
    }

    #[test]
    fn normals_point_from_the_winding() {
        let n = vertex_normals(&[p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0), p(9.0, 9.0, 9.0)], &[0, 1, 2]);
        // (p3 - p1) x (p2 - p1) = y x x = -z; the unused vertex stays zero
        assert_eq!(n[0], GeVector::new(0.0, 0.0, -1.0));
        assert_eq!(n[3], GeVector::default());
        // an index past the end adds nowhere
        let n = vertex_normals(&[p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0)], &[0, 1, 7]);
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn the_graphics_transform_scales_the_rotation_only() {
        let mut internal = GeTransformation::IDENTITY;
        internal.m[0][3] = 5.0;
        let t = graphics_transform(&internal, &GeTransformation::IDENTITY, &GeTransformation::IDENTITY, 2.0);
        assert_eq!(t.m[0], [2.0, 0.0, 0.0, 5.0]);
        assert_eq!(t.m[3], [0.0, 0.0, 0.0, 1.0]);
    }
}

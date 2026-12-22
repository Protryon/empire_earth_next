//! Shared physical model visibility tests for rendering, picking and sound updates.

use crate::geom::viewport::GeViewport;
use crate::world::unit::ModelVolumes;
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation, GeVector};

/// Resolve a frame from the same immutable model data in both consumers.
pub fn frame_visible(
    location: &GeTransformation,
    scale: f32,
    info: &crate::geom::model_info::ModelInfo,
    frame: u32,
    viewport: &GeViewport,
    orthographic: bool,
) -> bool {
    let frame = &info.frames[frame as usize];
    model_visible(location, scale, &frame.internal, info.center, frame.radius, &frame.bbox, viewport, orthographic)
}

/// `GEPhysicalModel::Intersects(viewport, orthographic)`: whether a model placed at `location` with `scale`, at a
/// frame with `internal` transform, `center`, bounding `radius` and `bbox`, can be visible in the viewport: its
/// bounding sphere against the four side planes and the clip distances, or (orthographic) its box against the
/// orthographic rectangle.
#[allow(clippy::too_many_arguments)]
pub fn model_visible(
    location: &GeTransformation,
    scale: f32,
    internal: &GeTransformation,
    center: Ge3DPoint,
    radius: f32,
    bbox: &GeBoundingBox,
    viewport: &GeViewport,
    orthographic: bool,
) -> bool {
    let mut transform = location.compose(internal);
    if scale != 1.0 {
        transform.scale(scale, scale, scale);
        for i in 0..3 {
            transform.m[i][3] = location.m[i][3];
        }
    }
    if !orthographic {
        let point = transform.apply_point(center);
        let camera_point = viewport.camera_inverse.apply_point(point);
        let radius = radius * scale;
        let scaled = |n: GeVector| GeVector::new(n.x * radius, n.y * radius, n.z * radius);
        let left = scaled(viewport.left_plane.normal);
        let right = scaled(viewport.right_plane.normal);
        let top = scaled(viewport.top_plane.normal);
        let bottom = scaled(viewport.bottom_plane.normal);
        if camera_point.y + radius < viewport.front_clipping_distance
            || camera_point.y - radius > viewport.rear_clipping_distance
        {
            return false;
        }
        let offset = |v: GeVector| Ge3DPoint::new(camera_point.x + v.x, camera_point.y + v.y, camera_point.z + v.z);
        viewport.left_plane.is_point_on_or_above(offset(left))
            && viewport.right_plane.is_point_on_or_above(offset(right))
            && viewport.top_plane.is_point_on_or_above(offset(top))
            && viewport.bottom_plane.is_point_on_or_above(offset(bottom))
    } else {
        let camera_transform = viewport.camera_inverse.compose(&transform);
        let b = bbox.transform(&camera_transform);
        let scale = -viewport.y_clipping_plane;
        let r = &viewport.orthographic_rectangle;
        !(b.top_right_back.y < viewport.front_clipping_distance
            || b.bottom_left_front.y > viewport.rear_clipping_distance
            || b.top_right_back.x < r.left
            || r.right < b.bottom_left_front.x
            || b.top_right_back.z < r.bottom * scale
            || b.bottom_left_front.z > r.top * scale)
    }
}

/// [`model_visible`] of a built model a unit's physical model keeps as its bounding volumes (the farm's ground): its
/// internal transform is the identity.
pub fn volumes_visible(
    location: &GeTransformation,
    scale: f32,
    volumes: &ModelVolumes,
    viewport: &GeViewport,
    orthographic: bool,
) -> bool {
    let internal = GeTransformation::IDENTITY;
    model_visible(location, scale, &internal, volumes.center, volumes.radius, &volumes.bbox, viewport, orthographic)
}

// ---- `GetPixelSize`: the picker's size of a placed model in pixels

/// `GEViewport::NormalizePerspectiveCameraPoint`'s x and w.
fn perspective_x(v: &GeViewport, p: Ge3DPoint) -> (f32, f32) {
    (p.x * v.perspective_scale, p.y)
}

/// `GEViewport::NormalizeOrthographicCameraPoint`'s x.
fn orthographic_x(v: &GeViewport, p: Ge3DPoint) -> f32 {
    p.x * v.orthographic_scale
}

/// A placed model's transformation: its location times its frame's internal transform, scaled about its location.
fn placed_transformation(location: &GeTransformation, internal: &GeTransformation, scale: f32) -> GeTransformation {
    let mut t = location.compose(internal);
    if scale != 1.0 {
        t.scale(scale, scale, scale);
        t.m[0][3] = location.m[0][3];
        t.m[1][3] = location.m[1][3];
        t.m[2][3] = location.m[2][3];
    }
    t
}

/// `GetPixelSize(placed model, viewport, orthographic)` of a loaded model: its location times its frame's internal
/// transform, scaled about its location, its record's centre through that and the camera, and its frame's radius.
pub fn placed_pixel_size(
    location: &GeTransformation,
    scale: f32,
    frame: usize,
    model: &crate::geom::model_info::ModelInfo,
    v: &GeViewport,
    orthographic: bool,
) -> f32 {
    let internal = model.internal(frame).unwrap_or(GeTransformation::IDENTITY);
    let t = placed_transformation(location, &internal, scale);
    let camera = v.camera_inverse.apply_point(t.apply_point(model.center));
    let radius = model.radius(frame).unwrap_or_default() * scale;
    pixel_width(v, camera, radius, orthographic)
}

/// `GetPixelSize(placed model, viewport, orthographic)` of a built model a unit's physical model keeps as its
/// bounding volumes (the farm's ground; its internal transform the identity).
pub fn volumes_pixel_size(
    location: &GeTransformation,
    scale: f32,
    volumes: &ModelVolumes,
    v: &GeViewport,
    orthographic: bool,
) -> f32 {
    let t = placed_transformation(location, &GeTransformation::IDENTITY, scale);
    let camera = v.camera_inverse.apply_point(t.apply_point(volumes.center));
    pixel_width(v, camera, volumes.radius * scale, orthographic)
}

/// The width in pixels of a sphere of `radius` around the camera point `camera` (the end of both `GetPixelSize`s).
pub(crate) fn pixel_width(v: &GeViewport, mut camera: Ge3DPoint, radius: f32, orthographic: bool) -> f32 {
    let x = camera.x;
    camera.x = x - radius;
    let mut width;
    if !orthographic {
        let (px, w) = perspective_x(v, camera);
        let left = if w != 0.0 { px / w } else { 0.0 };
        camera.x = x + radius;
        let (px, w) = perspective_x(v, camera);
        width = if w != 0.0 { px / w - left } else { 0.0 };
    } else {
        let left = orthographic_x(v, camera);
        camera.x = x + radius;
        width = orthographic_x(v, camera) - left;
    }
    if width >= 0.0 {
        width *= v.half_width;
    } else {
        width = v.half_width * 2.0;
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::math::types::GeRectangle;

    fn viewport() -> GeViewport {
        GeViewport::new(
            GeRectangle { bottom: 768.0, left: 0.0, right: 1024.0, top: 0.0 },
            GeRectangle { bottom: 300.0, left: -400.0, right: 400.0, top: -300.0 },
            GeTransformation::IDENTITY,
            1.0,
            100.0,
            1.0,
        )
    }

    #[test]
    fn a_model_is_visible_inside_the_frustum_and_not_behind_the_camera() {
        let v = viewport();
        let b = GeBoundingBox::new(Ge3DPoint::new(-1.0, -1.0, -1.0), Ge3DPoint::new(1.0, 1.0, 1.0));
        let mut at = GeTransformation::IDENTITY;
        at.m[1][3] = 20.0;
        let id = GeTransformation::IDENTITY;
        assert!(model_visible(&at, 1.0, &id, Ge3DPoint::default(), 1.0, &b, &v, false));
        assert!(model_visible(&at, 2.0, &id, Ge3DPoint::default(), 1.0, &b, &v, true));
        at.m[1][3] = -20.0;
        assert!(!model_visible(&at, 1.0, &id, Ge3DPoint::default(), 1.0, &b, &v, false));
        assert!(!model_visible(&at, 1.0, &id, Ge3DPoint::default(), 1.0, &b, &v, true));
        // far to the side, perspective: outside the left plane; a huge radius reaches back in
        at.m[1][3] = 20.0;
        at.m[0][3] = -200.0;
        assert!(!model_visible(&at, 1.0, &id, Ge3DPoint::default(), 1.0, &b, &v, false));
        assert!(model_visible(&at, 1.0, &id, Ge3DPoint::default(), 300.0, &b, &v, false));
    }

    #[test]
    fn the_pixel_size_of_a_sphere_scales_by_the_half_width_and_a_negative_width_is_the_whole_view() {
        let v =
            GeViewport { perspective_scale: 2.0, orthographic_scale: 0.5, half_width: 100.0, ..GeViewport::default() };
        let camera = Ge3DPoint { x: 0.0, y: 10.0, z: 0.0 };
        // perspective: (x+r)*2/10 - (x-r)*2/10 = 0.4 r
        assert_eq!(pixel_width(&v, camera, 5.0, false), 0.4 * 5.0 * 100.0);
        // a camera point at y 0 has no width
        assert_eq!(pixel_width(&v, Ge3DPoint { y: 0.0, ..camera }, 5.0, false), 0.0);
        // orthographic: 2r * 0.5
        assert_eq!(pixel_width(&v, camera, 5.0, true), 5.0 * 100.0);
        // a negative radius gives a negative width: the whole view
        assert_eq!(pixel_width(&v, camera, -5.0, true), 200.0);
    }
}

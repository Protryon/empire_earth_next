//! Screen projection, picking and rendering for the command gesture.

use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint, GeVector};
use ee_render::camera::GameCamera;
use ee_render::gestate::{CompareFunction, ZBufferMode};
use ee_render::renderer::models::ModelState;
use ee_render::renderer::scene_state::SceneState;
use ee_sim::geom::viewport::GeViewport;

/// What the facing arrow is drawn in: the scene's states, with the depth tested against `viewport`'s range (the
/// camera's frame at depth 0..0) but not written, and no lighting.
pub(crate) fn arrow_state(scene: &SceneState, viewport: &GeViewport) -> ModelState {
    let mut scene = scene.clone();
    scene.lighting = false;
    (scene.z_buffer, scene.z_compare) = (ZBufferMode::TestOnly, CompareFunction::Less);
    scene.depth_range = (viewport.near_depth, viewport.far_depth);
    scene.model_state()
}

/// The arrow's model scale at the camera's `zoom`.
pub(crate) fn arrow_scale(camera: &GameCamera) -> f32 {
    camera.zoom() + 0.5
}

/// Intersect a single frame's pick ray with the plane at the original press height.
pub(crate) fn ground(view: &GeViewport, at: Ge2DPoint, height: f32, ortho: bool) -> Option<Ge3DPoint> {
    let scale = 1.0f32 / view.half_width;
    let x = (at.x - view.x_center) * scale;
    let y = -((at.y - view.y_center) * scale);
    let near = Ge3DPoint { x, y, z: 0. };
    let far = Ge3DPoint { x, y, z: 1. };
    let (a, b) = if ortho {
        (view.denormalize_orthographic_point(near), view.denormalize_orthographic_point(far))
    } else {
        (
            view.denormalize_perspective_point(near, view.front_clipping_distance),
            view.denormalize_perspective_point(far, view.rear_clipping_distance),
        )
    };
    let ray = Ge3DLine { start: a, direction: GeVector { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z } };
    ray.solve_for_z_point(height).map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_render::renderer::models::Depth;

    #[test]
    fn the_arrow_is_unlit_and_tests_the_depth_at_its_own_range() {
        let mut scene = SceneState::default();
        (scene.fog_on, scene.z_buffer) = (true, ZBufferMode::WriteOnly);
        (scene.lighting, scene.z_compare, scene.depth_range) = (true, CompareFunction::Always, (0.25, 0.75));
        let viewport = GeViewport { near_depth: 0.0, far_depth: 0.0, ..Default::default() };
        let state = arrow_state(&scene, &viewport);
        assert_eq!(state.lighting, None);
        assert_eq!(state.depth, Depth { test: Some(CompareFunction::Less), write: false, range: (0.0, 0.0) });
        assert_eq!(
            (state.fog, state.blend),
            (scene.model_state().fog, scene.model_state().blend),
            "the rest is the scene's"
        );
        let camera = GameCamera::default();
        camera.set_zoom(2.);
        assert_eq!(arrow_scale(&camera), 2.5);
    }

    #[test]
    fn both_projections_use_the_same_frame_and_press_plane() {
        let mut v = GeViewport { half_width: 2., x_center: 10., y_center: 20., ..GeViewport::default() };
        let at = Ge2DPoint { x: 14., y: 16. };
        assert_eq!(ground(&v, at, 5., true), Some(Ge3DPoint { x: 2., y: 2., z: 5. }));
        assert_eq!(ground(&v, at, 5., false), Some(Ge3DPoint { x: 11., y: 11., z: 5. }));
        v.orthographic_denormalization.m[2][2] = 0.;
        assert_eq!(ground(&v, at, 5., true), None);
    }
}

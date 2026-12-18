//! Screen projection, picking and rendering for the command gesture.

#[cfg(test)]
use crate::screens::command_units::*;
use crate::screens::game_cpp::Cpp;
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPoint, GeVector};
use ee_render::gestate::{CompareFunction, ZBufferMode};
use ee_render::renderer::scene_state::SceneState;
use ee_sim::{geom::viewport::GeViewport, world::camera_targets::CameraTargets};

/// The 3D scene's states the facing arrow changes, kept to be put back after its draw: the ambient colour and
/// intensity, the lighting, the depth test and compare, and the viewport.
pub(crate) struct ArrowScene {
    ambient_color: [f32; 3],
    ambient_intensity: f32,
    lighting: u32,
    z_buffer: ZBufferMode,
    z_compare: CompareFunction,
    view_rectangle: ee_base::math::types::GeRectangle,
    depth_range: (f32, f32),
}

impl ArrowScene {
    /// `scene` saved, then set for the arrow: `viewport` (the camera's frame at depth 0..0), the depth tested but not
    /// written with a less-than compare, a white ambient light of full intensity and no lighting.
    pub(crate) fn enter(scene: &mut SceneState, viewport: &GeViewport) -> ArrowScene {
        let saved = ArrowScene {
            ambient_color: scene.ambient_color(),
            ambient_intensity: scene.ambient_intensity(),
            lighting: scene.lighting,
            z_buffer: scene.z_buffer,
            z_compare: scene.z_compare,
            view_rectangle: scene.view_rectangle,
            depth_range: scene.depth_range,
        };
        scene.set_viewport(viewport.view_rectangle, viewport.near_depth, viewport.far_depth);
        scene.z_buffer = ZBufferMode::TestOnly;
        scene.z_compare = CompareFunction::Less;
        scene.set_ambient_color([1.0; 3]);
        scene.set_ambient_intensity(1.0);
        scene.lighting = 0;
        saved
    }

    /// The states [`ArrowScene::enter`] saved, put back.
    pub(crate) fn leave(self, scene: &mut SceneState) {
        scene.set_viewport(self.view_rectangle, self.depth_range.0, self.depth_range.1);
        scene.z_buffer = self.z_buffer;
        scene.z_compare = self.z_compare;
        scene.set_ambient_color(self.ambient_color);
        scene.set_ambient_intensity(self.ambient_intensity);
        scene.lighting = self.lighting;
    }
}

/// The arrow's model scale at the camera's `zoom`.
pub(crate) fn arrow_scale(camera: &CameraTargets) -> f32 {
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

pub(crate) fn point_at(c: &mut impl Cpp, f: &mut [f32], sim_world: &ee_sim::World) -> bool {
    c.cu_point_set(f[2], f[3], f[4]);
    let hit = c.cu_point_at(f[0], f[1], sim_world);
    f[2] = c.cu_target_x();
    f[3] = c.cu_target_y();
    f[4] = c.cu_target_z();

    hit
}

#[cfg(test)]
/// The command control's op `op` on `ctl` (its `EEUIRustControl*`) with the op's floats `f`; `None` for another
/// host's.
fn op(
    c: &mut crate::screens::game_cpp::Fake,
    ctl: usize,
    op: u32,
    a: i64,
    b: i64,
    f: &mut [f32],
    sim_world: &ee_sim::World,
) -> Option<i64> {
    match op {
        EE_SCREENS_CU_POINT_AT => return Some(point_at(c, f, sim_world) as i64),
        EE_SCREENS_CU_GROUP_CENTER => {
            c.cu_bounds_reset();
            c.cu_group_bounds();
            c.cu_bounds_center();
            f[0] = c.cu_center_x();
            f[1] = c.cu_center_y();
        }
        EE_SCREENS_CU_EXECUTE => c.cu_execute(
            ctl,
            f[0],
            f[1],
            b & EE_SCREENS_CU_EXECUTE_HIT != 0,
            a as u32 as u64,
            b & EE_SCREENS_CU_EXECUTE_FACING != 0,
            f[2],
            b & EE_SCREENS_CU_EXECUTE_DRAGGED != 0,
        ),
        _ => return None,
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;

    #[test]
    fn the_arrow_scene_is_set_and_put_back() {
        let mut scene = SceneState::default();
        scene.set_ambient_color([0.25, 0.5, 0.75]);
        scene.set_ambient_intensity(0.5);
        (scene.lighting, scene.z_buffer, scene.z_compare) = (3, ZBufferMode::WriteOnly, CompareFunction::Always);
        scene.set_viewport(ee_base::math::types::GeRectangle::new(1., 2., 3., 4.), 0.25, 0.75);
        let before = scene.clone();
        let camera = CameraTargets::default();
        camera.set_zoom(2.);
        let viewport = camera.frame.set_depth_range(0., 0.);
        let saved = ArrowScene::enter(&mut scene, &viewport);
        assert_eq!(scene.depth_range, (0., 0.));
        assert_eq!(
            (scene.lighting, scene.z_buffer, scene.z_compare),
            (0, ZBufferMode::TestOnly, CompareFunction::Less)
        );
        assert_eq!((scene.ambient_color(), scene.ambient_intensity()), ([1.0; 3], 1.0));
        assert_eq!(arrow_scale(&camera), 2.5);
        saved.leave(&mut scene);
        assert_eq!(scene, before);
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

    #[test]
    fn the_click_unpacks_its_flags() {
        let world = ee_sim::World::new();
        let mut fake = Fake::default();
        let mut f = [1.0, 2.0, 3.0];
        let flags = EE_SCREENS_CU_EXECUTE_HIT | EE_SCREENS_CU_EXECUTE_DRAGGED;
        op(&mut fake, 9, EE_SCREENS_CU_EXECUTE, 4, flags, &mut f, &world);
        assert_eq!(fake.calls(), "cu_execute(9, 1.0, 2.0, true, 4, false, 3.0, true)");
        assert_eq!(op(&mut fake, 9, EE_SCREENS_CU_ROTATE, 0, 0, &mut f, &world), None);
    }
}

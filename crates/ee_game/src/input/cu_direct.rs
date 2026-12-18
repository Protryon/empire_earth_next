//! Right-drag projection, target picking and facing arrow rendering.
// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use core::ffi::c_void;
use std::sync::Mutex;

use crate::input::command_units_ops;
use crate::ui_host::{game_cpp::Ffi, obj_direct};
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle, GeTransformation};
use ee_render::gfx::raster::{EeGfxModel, EeGfxTexture};
use ee_render::renderer::system::System;
use ee_render::renderer::textures::AnimatedTextureId;
use ee_sim::world::camera_targets::{CameraTargets, FrameViewport};

/// The values the arrow's draw and the point computations keep between calls (the C++ scratch slots).
struct State {
    target: Ge3DPoint,
    bounds: GeRectangle,
    center: Ge2DPoint,
}

const ZERO: Ge3DPoint = Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };

static STATE: Mutex<State> = Mutex::new(State {
    target: ZERO,
    bounds: GeRectangle { bottom: 0.0, left: 0.0, right: 0.0, top: 0.0 },
    center: Ge2DPoint { x: 0.0, y: 0.0 },
});

fn state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

// ---- the facing arrow's draw

/// The arrow model drawn now at `transform` and `scale`, with `texture` (`Pass::Models`).
fn draw_model(g: &mut System, m: EeGfxModel, transform: GeTransformation, scale: f32, texture: EeGfxTexture) {
    let draw = ee_render::renderer::model_store::ModelDrawState {
        world_transform: Some(transform.m),
        scale,
        ..Default::default()
    };
    crate::gamecpp::ro_models::held::draw_model_with_state(g, m, draw, texture, 1.0, cu_ortho());
}

// ---- the ground point under the mouse

/// `gOrthographicView`.
fn cu_ortho() -> bool {
    crate::gamecpp::records::with_settings(|s| s.mB5D6)
}
pub(crate) fn cu_target_x() -> f32 {
    state(|s| s.target.x)
}
pub(crate) fn cu_target_y() -> f32 {
    state(|s| s.target.y)
}
pub(crate) fn cu_target_z() -> f32 {
    state(|s| s.target.z)
}
pub(crate) fn cu_point_set(x: f32, y: f32, z: f32) {
    state(|s| s.target = Ge3DPoint { x, y, z })
}
/// `EEPointUnitOrTile(GE2DPoint(x, y), tile, target, true)`.
pub(crate) fn cu_point_at(x: f32, y: f32, sim_world: &ee_sim::World) -> bool {
    let screen = Ge2DPoint { x, y };
    let mut tile: *mut c_void = core::ptr::null_mut();
    let mut target = state(|s| s.target);
    let hit = crate::gamecpp::utilities::point_unit_or_tile(&screen, &mut tile, &mut target, true, sim_world);
    state(|s| s.target = target);
    hit
}

// ---- the selected group's centre

pub(crate) fn cu_bounds_reset() {
    state(|s| s.bounds = GeRectangle { bottom: 0.0, left: 0.0, right: 0.0, top: 0.0 })
}
/// The selected units' bounds for the current player.
pub(crate) fn cu_group_bounds(sim_world: &ee_sim::World) {
    let mut out = [0f32; 4];
    state(|s| out = [s.bounds.bottom, s.bounds.left, s.bounds.right, s.bounds.top]);
    ({
        let world = &*sim_world;
        let player =
            ee_sim::world::WorldView::from_world(world).and_then(|w| w.current_player()).map_or(0, |p| p.handle());
        ee_sim::units::group_obj::selected_bounds(world, player, &mut out);
    });
    state(|s| s.bounds = GeRectangle { bottom: out[0], left: out[1], right: out[2], top: out[3] })
}
pub(crate) fn cu_bounds_center() {
    state(|s| {
        let b = s.bounds;
        s.center = Ge2DPoint { x: (b.right - b.left) * 0.5 + b.left, y: (b.bottom - b.top) * 0.5 + b.top };
    })
}
pub(crate) fn cu_center_x() -> f32 {
    state(|s| s.center.x)
}
pub(crate) fn cu_center_y() -> f32 {
    state(|s| s.center.y)
}

// ---- the click and the arrow model

pub(crate) fn execute_fields(
    owner: &'static crate::sim_world::WorldCell,
    fields: &mut crate::commands::game_actions::EeScreensGaFields,
    point: Option<Ge2DPoint>,
    modifiers: u32,
    angle: Option<f32>,
    dragged: bool,
    sim_world: &mut ee_sim::World,
) {
    let hit = point.is_some();
    let Ge2DPoint { x, y } = point.unwrap_or_default();
    let facing = angle.is_some();
    let angle = angle.unwrap_or_default();
    crate::commands::game_actions_ffi::click_execute(
        owner, fields, x, y, hit, modifiers, facing, angle, dragged, sim_world,
    )
}

/// The form owns one reference to the arrow resources. A render snapshot
/// can finish drawing after the UI thread has closed the form.
pub(crate) struct Arrow {
    graphics: std::sync::Arc<ee_render::renderer::system::Graphics>,
    camera: std::sync::Arc<CameraTargets>,
    model: EeGfxModel,
    texture: Option<AnimatedTextureId>,
}

impl std::fmt::Debug for Arrow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Arrow").field("model", &self.model).field("texture", &self.texture).finish_non_exhaustive()
    }
}

impl PartialEq for Arrow {
    fn eq(&self, other: &Self) -> bool {
        self.model == other.model
            && self.texture == other.texture
            && std::sync::Arc::ptr_eq(&self.camera, &other.camera)
    }
}

impl Arrow {
    pub fn new(
        graphics: std::sync::Arc<ee_render::renderer::system::Graphics>,
        camera: std::sync::Arc<CameraTargets>,
    ) -> Self {
        let model = crate::ui_host::ui15a_direct::arrow_mesh_model(&graphics);
        obj_direct::reference_arrow(&graphics, model);
        let texture = AnimatedTextureId::from_raw(obj_direct::cu_load_texture(&graphics.media().textures));
        Self { graphics, camera, model, texture }
    }

    pub fn project(&self, at: Ge2DPoint, height: f32) -> Ge3DPoint {
        ground(&self.camera.frame, at, height)
    }

    /// The arrow drawn facing `angle` at `at`, over the world: the scene's states set for it, then put back.
    pub fn draw(&self, g: &mut System, angle: f32, at: Ge3DPoint) {
        let viewport = self.camera.frame.set_depth_range(0., 0.);
        let saved = command_units_ops::ArrowScene::enter(g.renderer().scene_state_mut(), &viewport);
        let mut transform = GeTransformation::IDENTITY;
        transform.set_orientation(ee_base::math::transform::RotationOrder::Ypr, angle, 0.0, 0.0);
        (transform.m[0][3], transform.m[1][3], transform.m[2][3]) = (at.x, at.y, at.z);
        let scale = command_units_ops::arrow_scale(&self.camera);
        draw_model(g, self.model, transform, scale, EeGfxTexture::loaded(self.texture));
        self.camera.frame.set_depth_range(0., 1.);
        saved.leave(g.renderer().scene_state_mut());
    }
}

impl Drop for Arrow {
    fn drop(&mut self) {
        obj_direct::release_arrow(&self.graphics, self.model);
        if let Some(texture) = self.texture.take() {
            crate::gamecpp::ro_models::release_loaded(&self.graphics.media().textures, texture);
        }
    }
}

pub(crate) fn point_at(at: Ge2DPoint, sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
    let mut f = [at.x, at.y, 0., 0., 0.];
    let hit = command_units_ops::point_at(&mut Ffi, &mut f, sim_world);
    hit.then_some(Ge3DPoint { x: f[2], y: f[3], z: f[4] })
}

pub(crate) fn ground(frame: &FrameViewport, at: Ge2DPoint, height: f32) -> Ge3DPoint {
    let point = command_units_ops::ground(&frame.snapshot(), at, height, cu_ortho());
    // SolveForZ leaves the previous pick intact when the ray runs parallel to the plane.
    state(|s| {
        if let Some(p) = point {
            s.target = p;
        }
        s.target
    })
}

//! Right-drag projection, target picking and facing arrow rendering.
// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::input::command_units_ops;
use crate::ui_host::obj_direct;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_render::camera::{FrameViewport, GameCamera};
use ee_render::gfx::raster::{EeGfxModel, EeGfxTexture};
use ee_render::renderer::system::System;
use ee_render::renderer::textures::AnimatedTextureId;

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
/// The unit or tile (water too) under the screen point: its map point, `None` on a miss.
pub(crate) fn point_at(at: Ge2DPoint, sim_world: &ee_sim::World) -> Option<Ge3DPoint> {
    let pick = crate::gamecpp::utilities::point_unit_or_tile(at, true, sim_world);
    pick.hit.then_some(pick.position)
}

/// The centre of the current player's selected units.
pub(crate) fn selection_center(sim_world: &ee_sim::World) -> Ge2DPoint {
    let player =
        ee_sim::world::WorldView::from_world(sim_world).and_then(|w| w.current_player()).map_or(0, |p| p.handle());
    let mut bounds = [0f32; 4];
    ee_sim::units::group_obj::selected_bounds(sim_world, player, &mut bounds);
    let [bottom, left, right, top] = bounds;
    Ge2DPoint { x: (right - left) * 0.5 + left, y: (bottom - top) * 0.5 + top }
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
    camera: std::sync::Arc<GameCamera>,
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
        camera: std::sync::Arc<GameCamera>,
    ) -> Self {
        let model = crate::ui_host::ui15a_direct::arrow_mesh_model(&graphics);
        obj_direct::reference_arrow(&graphics, model);
        let texture = AnimatedTextureId::from_raw(obj_direct::cu_load_texture(&graphics.media().textures));
        Self { graphics, camera, model, texture }
    }

    pub fn project(&self, at: Ge2DPoint, height: f32) -> Option<Ge3DPoint> {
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

/// The point under `at` on the plane at `height`; `None` when the ray runs parallel to it.
pub(crate) fn ground(frame: &FrameViewport, at: Ge2DPoint, height: f32) -> Option<Ge3DPoint> {
    command_units_ops::ground(&frame.snapshot(), at, height, cu_ortho())
}

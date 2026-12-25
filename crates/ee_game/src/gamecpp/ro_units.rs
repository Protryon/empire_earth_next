//! The units' render object's own bodies (was EEROUnits.cpp): the media's load and release (the bar rhombi, the line
//! batch, then ee_gfx ro_units.rs' textures and models), the frame's draws over the render lists' view (the models
//! and rings, then the labels), and the opacity host. Each C++ call or member is
//! a case of EEROUnits.cpp's `EERoUnitsOp`; the passes themselves are ee_gfx's (ro_units.rs).
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

use ee_base::math::types::Ge3DPoint;
use ee_render::frame::fill::OpacityHost;
use ee_render::frame::render_lists::FrameLists;
use ee_render::gfx::models::ModelDetail;
use ee_render::gfx::ro_units::{self, EeGfxUnitsScene};
use ee_render::renderer::system::System;
use ee_render::renderer::RecordTarget;
use ee_sim::ids::UnitId;

use super::ro_views::Snapshot;

// ---- the units' opacity (ee_gfx fill.rs OpacityHost; was EERenderObject.cpp's EEOpacity*)

/// The opacity's model and terrain reads, in the world of `owner`.
struct Opacity<'a> {
    world: &'a ee_sim::World,
    owner: &'a crate::sim_world::WorldCell,
}

impl Opacity<'_> {
    /// `unit->GetModel()`.
    fn unit_graphic(&self, unit: UnitId, sim_world: &ee_sim::World) -> Option<ee_render::gfx::effect_reads::Gobj> {
        let unit = sim_world.units().get(unit).expect("a unit").key();
        let object = ee_sim::units::uu_body::unit_graphic(sim_world, unit);
        ee_render::gfx::effect_reads::Gobj::of(self.owner.shared().graphics.active(), object)
    }
}

impl OpacityHost for Opacity<'_> {
    fn model_center(&mut self, unit: UnitId, index: u32, sim_world: &ee_sim::World) -> Ge3DPoint {
        self.unit_graphic(unit, sim_world).and_then(|g| Some(g.model_info(index as usize)?.center)).unwrap_or_default()
    }
    fn model_radius(&mut self, unit: UnitId, index: u32, frame: u32, sim_world: &ee_sim::World) -> f32 {
        self.unit_graphic(unit, sim_world)
            .and_then(|g| g.model_info(index as usize)?.radius(frame as usize))
            .unwrap_or_default()
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        crate::gamecpp::map::terrain_in(self.world).mesh_z(x, y)
    }
}

/// EERenderObject::GetUnitOpacity: a unit's opacity this frame (see-through modes, its own fade, buildings fading in
/// front of the near clipping plane) and whether it is drawn translucent.
pub(super) fn unit_opacity(
    owner: &crate::sim_world::WorldCell,
    camera: &ee_render::camera::GameCamera,
    unit: UnitId,
    stats_scale: f32,
    hidden_units: ee_render::frame::fill::HiddenUnits,
    sim_world: &ee_sim::World,
) -> ee_render::frame::fill::UnitOpacity {
    let (viewport, orthographic) = camera.projection();
    let cinematic = sim_world.world_record.in_cinematic;
    let facts = super::records::read_unit_in(
        super::records::UnitKey::Id(unit),
        |world, unit| Some(ee_render::frame::fill::EeGfxUnitOpacityFacts::of(world, unit, hidden_units, stats_scale)),
        sim_world,
    )
    .expect("a unit");
    ee_render::frame::fill::unit_opacity_from_facts(
        &facts,
        || camera.free(),
        cinematic,
        orthographic,
        &viewport,
        &mut Opacity { owner, world: sim_world },
        sim_world,
    )
}

/// The models' scene block begins (`on`) or ends.
fn scene_models(g: &mut System, on: bool) {
    if on {
        g.begin_block(RecordTarget::Models);
    } else {
        g.end_block(RecordTarget::Models);
    }
}

/// The effects among the units, batched per texture, in the held graphics system.
fn ru_units_effects(g: &mut System) {
    // the bars recorded before the effects go under them
    g.flush_world2d();
    super::effect_queues_draw_in(g, ee_render::gfx::effect_draw::EffectQueue::Units);
}

/// The frame's render lists drawn by ee_gfx (the models and rings, or the labels) with the scene's settings, in the
/// graphics system the caller holds (`g`).
pub fn render_units_draw(
    g: &mut System,
    lists: &FrameLists,
    frame: &Snapshot,
    window: &ee_render::window::GameWindow,
    labels: bool,
) {
    let (window_width, window_height) = window.client_size().unwrap_or_default();
    let camera = &g.renderer().media().camera.clone();
    let (grid_phase, camera_yaw) = {
        let scene = g.renderer().game_scene();
        (scene.clocks.grid_phase, scene.environment.env.camera_yaw)
    };
    let scene = EeGfxUnitsScene {
        viewport: &camera.frame,
        orthographic: camera.orthographic(),
        cinematic: frame.in_cinematic,
        collision_spheres: frame.collision_spheres,
        interpolate_frames: super::global_objects::with_settings(|p| p.animation_smoothing),
        model_detail: ModelDetail::from_setting(super::global_objects::with_settings(|p| p.model_detail)),
        free_camera: camera.free(),
        panel_active: frame.unit_panel,
        grid_phase,
        camera_yaw,
        window_width,
        window_height,
        lists,
        draw_effects: &ru_units_effects,
        models: scene_models,
    };
    if labels {
        g.drawn(|l| ro_units::draw_labels(l, &scene));
    } else {
        ro_units::draw_scene(g, &scene);
    }
}

/// EEROUnits::FrameDone: the unit labels (not in cinematics), in the graphics system the caller holds (`g`).
pub fn render_units_frame_done(
    g: &mut System,
    lists: &FrameLists,
    frame: &Snapshot,
    window: &ee_render::window::GameWindow,
) {
    if !frame.in_cinematic {
        render_units_draw(g, lists, frame, window, true);
    }
    g.flush_world2d();
}

/// EEROUnits::LoadMedia: ee_gfx's textures and models (the ring segments by the model detail).
pub fn render_units_load_media(l: &mut ee_render::gfx::draw_list::DrawList) {
    let detail = super::global_objects::with_settings(|p| p.model_detail);
    ro_units::load_media(l, ModelDetail::from_setting(detail));
}

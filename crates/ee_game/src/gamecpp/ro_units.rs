//! The units' render object's own bodies (was EEROUnits.cpp): the media's load and release (the bar rhombi, the line
//! batch, then ee_gfx ro_units.rs' textures and models), the frame's draws over the render lists' view (the models
//! and rings, then the labels), and the opacity host. Each C++ call or member is
//! a case of EEROUnits.cpp's `EERoUnitsOp`; the passes themselves are ee_gfx's (units_lists.rs, ro_units.rs).
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

use std::sync::atomic::{AtomicBool, Ordering};

use ee_base::math::types::Ge3DPoint;
use ee_render::gfx::fill::OpacityHost;
use ee_render::gfx::ro_units::{self, EeGfxUnitsScene};
use ee_render::renderer::system::System;
use ee_sim::ids::UnitId;

use super::ro_raster::raster_table as raster;
use super::P;

/// `gUnitPanelActive` (0x5297a0): the current player has a selection or a viewed unit (EEROUserInterface's
/// FrameStarting sets it; the units' scene and the UI's z-buffer clears read it).
pub static RU_UNIT_PANEL_ACTIVE: AtomicBool = AtomicBool::new(false);

// ---- the units' opacity (ee_gfx fill.rs OpacityHost; was EERenderObject.cpp's EEOpacity*)

/// The opacity's model and terrain reads, in the world of `owner`.
struct Opacity<'a> {
    world: &'a ee_sim::World,
    owner: &'a crate::sim_world::WorldCell,
}

impl Opacity<'_> {
    /// `unit->GetModel()->mModels[index]`.
    fn unit_model_part(
        &self,
        unit: UnitId,
        index: u32,
        sim_world: &ee_sim::World,
    ) -> Option<ee_sim::geom::model_handle::ModelHandle> {
        let handle =
            super::records::read_unit_in(super::records::UnitKey::Id(unit), |_, u| Some(u.as_handle()), sim_world)
                .expect("a unit");
        let object = crate::gamecpp::gameops_direct::unit_model_in(handle as P, sim_world);
        ee_render::gfx::effect_reads::Gobj::of(self.owner.shared().graphics.active(), object)
            .as_ref()
            .and_then(|g| g.model(index as usize))
    }
}

impl OpacityHost for Opacity<'_> {
    fn model_center(&mut self, unit: UnitId, index: u32, sim_world: &ee_sim::World) -> Ge3DPoint {
        ee_render::gfx::effect_reads::model_center(
            &self.owner.graphics().media().models,
            self.unit_model_part(unit, index, sim_world),
        )
    }
    fn model_radius(&mut self, unit: UnitId, index: u32, frame: u32, sim_world: &ee_sim::World) -> f32 {
        ee_render::gfx::effect_reads::model_radius(
            &self.owner.graphics().media().models,
            self.unit_model_part(unit, index, sim_world),
            frame as usize,
        )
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
    show_hidden: i32,
    sim_world: &ee_sim::World,
) -> ee_render::gfx::fill::UnitOpacity {
    let viewport = super::rast::game_viewport();
    let cinematic = crate::gamecpp::records::world_fields(&sim_world.shared).mInCinematic;
    let orthographic = super::global_objects::with_settings(|p| p.mB5D6);
    let facts = super::records::read_unit_in(
        super::records::UnitKey::Id(unit),
        |world, unit| Some(ee_render::gfx::fill::EeGfxUnitOpacityFacts::of(world, unit, show_hidden, stats_scale)),
        sim_world,
    )
    .expect("a unit");
    ee_render::gfx::fill::unit_opacity_from_facts(
        &facts,
        || camera.free(),
        cinematic,
        orthographic,
        &viewport,
        &mut Opacity { owner, world: sim_world },
        sim_world,
    )
}

/// The units' pass of the effects: queue 3 (`DrawPass5`), batched per texture, in the held graphics system.
fn ru_units_effects(g: &mut System) {
    // Flush any R3.7 unit/object bars recorded right before effects pass 5.
    #[cfg(not(test))]
    crate::rts::frame::flush_world2d(g);
    super::effect_queues_draw_in(g, super::EffectQueue::Units);
}

/// The frame's render lists drawn by ee_gfx (the models and rings, or the labels) with the scene's settings, in the
/// graphics system the caller holds (`g`).
pub fn ee_gamecpp_ru_draw(g: &mut System, session: &ee_sim::world::game_hooks::SharedWorld, labels: bool) {
    let camera = &g.renderer().media().camera.clone();
    let (grid_phase, camera_yaw) = {
        let scene = super::render_object::scene_of(g);
        (scene.grid_phase(), scene.environment(|e| e.env.camera_yaw))
    };
    let (cinematic, collision_spheres) = {
        let frame = super::ro_views::snapshot();
        (frame.in_cinematic, frame.collision_spheres)
    };
    let scene = EeGfxUnitsScene {
        viewport: &camera.frame,
        orthographic: super::orthographic(),
        cinematic,
        collision_spheres,
        interpolate_frames: super::global_objects::with_settings(|p| p.mAnimationSmoothing),
        model_detail: super::global_objects::with_settings(|p| p.mModelDetail),
        free_camera: camera.free(),
        panel_active: RU_UNIT_PANEL_ACTIVE.load(Ordering::Relaxed),
        grid_phase,
        camera_yaw,
        window_width: super::gfxops_direct::window_size(false),
        window_height: super::gfxops_direct::window_size(true),
        units: &[],
        objects: &[],
        units0: &[],
        units1: &[],
        selected_units: &[],
        objects0: &[],
        objects1: &[],
        selected_objects: &[],
        selected_unit: 0,
        selected_object: 0,
        ghosts: &[],
        debug_unit: 0,
        debug_text: &[],
        draw_effects: &ru_units_effects,
        models: super::ro_models::held::scene_models,
    };
    super::ro_lists::with_view(Some(session.graphics.active()), |frame| {
        super::gfxops_direct::draw_unit_lists(raster(), g, &frame, scene, labels)
    });
}

/// EEROUnits::FrameDone: the unit labels (not in cinematics), then the effects' pass 3, in the graphics system the
/// caller holds (`g`).
pub fn ee_gamecpp_ru_frame_done(g: &mut System, session: &ee_sim::world::game_hooks::SharedWorld) {
    if !super::ro_views::snapshot().in_cinematic {
        ee_gamecpp_ru_draw(g, session, true);
    }
    super::effect_queues_draw_in(g, super::EffectQueue::Labels);
    // Flush any R3.7 floating labels (unit labels + queue 3 EEE3DGoal text).
    #[cfg(not(test))]
    crate::rts::frame::flush_world2d(g);
}

/// EEROUnits::LoadMedia: ee_gfx's textures and models (the ring segments by the model detail).
pub fn ee_gamecpp_ru_load_media(l: &mut ee_render::gfx::draw_list::DrawList) {
    let detail = super::global_objects::with_settings(|p| p.mModelDetail);
    ro_units::load_media(l, detail);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_lists_view_reads_the_rust_pools() {
        // the pools are Rust's (ro_lists.rs): an unfilled frame has none used
        super::super::ro_lists::with_view(None, |f| {
            let lens = (f.units.len(), f.shadows.len(), f.ghosts.len(), f.lines.len(), f.picked_ids.len());
            assert_eq!(lens, (0, 0, 0, 0, 0));
        });
    }
}

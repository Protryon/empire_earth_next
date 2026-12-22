//! The Graphics Thread's direct Rust helpers (were EEGraphics.cpp's EEGraphicsOp, EECore9OpA,
//! EERoUnitsOp, EEPickOps and EECore9OpB cases): the render passes', the picker's and the effects'
//! calls on the window, the game's viewport and the unit lists. Under `#[cfg(test)]`, stubbed out since unit tests run without a live
//! renderer.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

#[cfg(test)]
mod stubs {
    use ee_base::math::types::GeRectangle;

    pub(crate) fn window_size(_: bool) -> u32 {
        0
    }
    pub(crate) fn visible_rect(_: bool) -> (u32, u32) {
        (0, 0)
    }
    pub(crate) fn glow_rows() -> u32 {
        0
    }
    pub(crate) fn show_all_backgrounds(_: bool, _: &mut ee_sim::World) {}
    pub(crate) fn brush_rectangle() -> GeRectangle {
        GeRectangle { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }
    }
    pub(crate) fn set_viewport_ortho_rect(_: &ee_render::camera::GameCamera, _: &GeRectangle) {}
    pub(crate) fn gobj_frame_count(
        _: &ee_sim::world::game_hooks::SharedWorld,
        _: ee_sim::world::unit_class_fields::GraphicObjectHandle,
        _: usize,
    ) -> u32 {
        0
    }
    pub(crate) fn draw_unit_lists(
        _: &ee_render::gfx::raster::EeGfxRaster,
        _: &mut ee_render::renderer::system::System,
        _: &ee_render::gfx::rfil::EeGfxRfilFrame<'_>,
        _: ee_render::gfx::ro_units::EeGfxUnitsScene<'_>,
        _: bool,
    ) {
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
mod imp {
    use super::super::rast;
    use ee_base::math::types::GeRectangle;
    use ee_render::gfx::effect_reads::Gobj;

    pub(crate) fn show_all_backgrounds(show: bool, sim_world: &mut ee_sim::World) {
        crate::hud::main_form_ffi::apply_update(
            crate::ui_runtime::ui_objects::main_game_word(),
            crate::hud::main_form::HudUpdate::BackgroundVisibility(show),
            sim_world,
        );
    }

    pub(crate) fn brush_rectangle() -> GeRectangle {
        let [left, top, right, bottom] = crate::editor::editor_form_ffi::editor_snapshot().brush.rect;
        GeRectangle { left, top, right, bottom }
    }

    pub(crate) fn set_viewport_ortho_rect(camera: &ee_render::camera::GameCamera, rect: &GeRectangle) {
        let vp = rast::update_game_viewport(|vp| {
            vp.set_orthographic_rectangle(rect);
            *vp
        });
        rast::publish_projection(camera, &vp);
    }

    pub(crate) fn window_size(height: bool) -> u32 {
        crate::gamecpp::published_window_size().map_or(0, |(w, h)| if height { h } else { w })
    }
    pub(crate) fn gobj_frame_count(
        session: &ee_sim::world::game_hooks::SharedWorld,
        gobj: ee_sim::world::unit_class_fields::GraphicObjectHandle,
        idx: usize,
    ) -> u32 {
        Gobj::of(&session.graphics, gobj)
            .and_then(|g| g.model(idx))
            .and_then(|id| session.models.info(id))
            .unwrap_or_else(ee_sim::geom::model_info::ModelInfo::constructed)
            .frame_count()
    }
    pub(crate) fn draw_unit_lists(
        raster: &ee_render::gfx::raster::EeGfxRaster,
        system: &mut ee_render::renderer::system::System,
        frame: &ee_render::gfx::rfil::EeGfxRfilFrame<'_>,
        scene: ee_render::gfx::ro_units::EeGfxUnitsScene<'_>,
        labels: bool,
    ) {
        ee_render::gfx::units_lists::draw_lists(raster, system, frame, scene, labels);
    }
}

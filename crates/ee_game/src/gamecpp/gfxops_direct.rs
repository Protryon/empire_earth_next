//! The Graphics Thread's direct Rust helpers (were EEGraphics.cpp's EEGraphicsOp, EECore9OpA,
//! EERoUnitsOp, EEPickOps and EECore9OpB cases): the render passes', the picker's and the effects'
//! calls on the GE objects (the window, the rasterizer's screens and surfaces, the texts, lines,
//! models and materials). Under `#[cfg(test)]`, stubbed out since unit tests run without a live
//! renderer.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

#[cfg(test)]
mod stubs {
    use core::ffi::CStr;

    use super::super::P;
    use ee_base::math::types::GeRectangle;

    pub(crate) fn light_set_attenuation(_: u8, _: f32) {}
    pub(crate) fn light_set_style(_: u32) {}
    pub(crate) fn light_set_color(_: [f32; 3]) {}
    pub(crate) fn light_set_intensity(_: f32) {}
    pub(crate) fn light_set_direction(_: [f32; 3]) {}
    pub(crate) fn rast_light(_: &mut ee_render::renderer::Renderer, _: bool) {}
    pub(crate) fn window_size(_: bool) -> u32 {
        0
    }
    pub(crate) fn surface_lock(
        _graphics: &ee_render::renderer::system::Graphics,
        _: ee_render::ge::cppobj::SurfaceShell,
        _: bool,
    ) {
    }
    pub(crate) fn visible_rect(_: bool) -> (u32, u32) {
        (0, 0)
    }
    pub(crate) fn glow_rows() -> u32 {
        0
    }
    pub(crate) fn show_all_backgrounds(_: bool) {}
    pub(crate) fn brush_rectangle() -> GeRectangle {
        GeRectangle { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }
    }
    pub(crate) fn set_viewport_ortho_rect(_: &ee_sim::world::camera_targets::CameraTargets, _: &GeRectangle) {}
    pub(crate) fn create_surface(
        _graphics: &ee_render::renderer::system::Graphics,
        _: Option<u32>,
        _: &mut ee_render::dx7::api::SurfaceDescription,
    ) -> (i32, Option<ee_render::ge::cppobj::HeldSurface>) {
        (0, None)
    }
    pub(crate) fn load_texture(
        _graphics: &ee_render::renderer::system::Graphics,
        _: Option<ee_render::ge::cppobj::SurfaceShell>,
        _: &CStr,
    ) -> Result<i32, i32> {
        Ok(0)
    }
    pub(crate) fn gobj_frame_count(_: &ee_sim::world::game_hooks::SharedWorld, _: P, _: usize) -> u32 {
        0
    }
    pub(crate) fn dx7_screen_info(
        _: super::super::rast::Rast,
    ) -> (Vec<u8>, bool, Vec<(u32, super::super::utilities::EeGamecppVideoMode)>) {
        (Vec::new(), false, Vec::new())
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
    use std::ffi::CStr;

    use super::super::global_objects as gobj;
    use super::super::{rast, P};
    use crate::rts::ge_direct as ge;
    use ee_base::math::types::GeRectangle;
    use ee_render::ge::light::EeGeLight;
    use ee_render::gfx::effect_reads::Gobj;

    fn rasterizer() -> Option<ee_render::ge::rastobj::RasterizerId> {
        crate::gamecpp::rast::current()
    }

    /// The scene's one light (made on first use) and its slot in the renderer's scene lights (`LIGHT_SLOTS`: none).
    static LIGHT: std::sync::Mutex<Option<(EeGeLight, u32)>> = std::sync::Mutex::new(None);

    fn with_light<R>(f: impl FnOnce(&mut EeGeLight, &mut u32) -> R) -> R {
        let mut guard = LIGHT.lock().unwrap_or_else(|e| e.into_inner());
        let (light, slot) = guard.get_or_insert_with(|| (EeGeLight::new(), 0));
        f(light, slot)
    }

    pub(crate) fn light_set_attenuation(which: u8, v: f32) {
        with_light(|l, _| match which {
            0 => l.attenuation0 = v,
            1 => l.attenuation1 = v,
            _ => l.attenuation2 = v,
        });
    }

    pub(crate) fn light_set_style(style: u32) {
        with_light(|l, _| l.style = style);
    }

    pub(crate) fn light_set_color(c: [f32; 3]) {
        with_light(|l, _| l.set_color(c));
    }

    pub(crate) fn light_set_intensity(v: f32) {
        with_light(|l, _| l.set_intensity(v));
    }

    pub(crate) fn light_set_direction(d: [f32; 3]) {
        with_light(|l, _| l.set_direction(d));
    }

    /// `AddLight(light)` (its slot kept) or `UpdateLight(slot, light)` on the renderer's scene lights.
    pub(crate) fn rast_light(r: &mut ee_render::renderer::Renderer, update: bool) {
        use ee_render::renderer::lights::LIGHT_SLOTS;
        with_light(|l, slot| {
            let light = l.scene_light();
            let lights = r.scene_lights_mut();
            if update {
                lights.update(*slot, light);
            } else {
                *slot = lights.add(light).unwrap_or(LIGHT_SLOTS as u32);
            }
        });
    }

    fn texture_manager() -> Option<ee_render::ge::cppobj::ManagerShell> {
        crate::gamecpp::texture_manager::current().map(|m| m.shell())
    }

    fn screen_index() -> u32 {
        gobj::with_settings(|p| p.mScreenID as u32)
    }

    pub(crate) fn show_all_backgrounds(show: bool) {
        use crate::screens::main_form as mf;
        let which = if show { mf::EE_SCREENS_MF_DO_SHOW_BACKGROUNDS } else { mf::EE_SCREENS_MF_DO_HIDE_BACKGROUNDS };
        crate::screens::main_form_ffi::member_of(crate::screens::ui_objects::main_game_form(), which, 0);
    }

    pub(crate) fn brush_rectangle() -> GeRectangle {
        let [left, top, right, bottom] = crate::screens::editor_form_ffi::editor_snapshot().brush.rect;
        GeRectangle { left, top, right, bottom }
    }

    pub(crate) fn set_viewport_ortho_rect(camera: &ee_sim::world::camera_targets::CameraTargets, rect: &GeRectangle) {
        let vp = rast::update_game_viewport(|vp| {
            vp.set_orthographic_rectangle(rect);
            *vp
        });
        rast::publish_projection(camera, &vp);
    }

    /// The status and the new surface (one reference, the caller's to give back).
    pub(crate) fn create_surface(
        graphics: &ee_render::renderer::system::Graphics,
        screen: Option<u32>,
        desc: &mut ee_render::dx7::api::SurfaceDescription,
    ) -> (i32, Option<ee_render::ge::cppobj::HeldSurface>) {
        graphics.with_gx(|gx| ge::raster_create_surface(gx, rasterizer(), screen.unwrap_or_else(screen_index), desc))
    }

    /// Keep lookup failures distinct from PNG decode status for the callers' verification sites.
    pub(crate) fn load_texture(
        graphics: &ee_render::renderer::system::Graphics,
        surface: Option<ee_render::ge::cppobj::SurfaceShell>,
        name: &CStr,
    ) -> Result<i32, i32> {
        let file = ge::find_in_manager(texture_manager(), name)?;
        Ok(graphics.with_gx(|gx| ge::surf_load_png(gx, surface, &file)))
    }

    pub(crate) fn window_size(height: bool) -> u32 {
        crate::gamecpp::game_window().map_or(0, |window| window.get().size(height))
    }
    /// The surface locked or unlocked, the graphics system lent for it (the loaders' palette and volcano reads).
    pub(crate) fn surface_lock(
        graphics: &ee_render::renderer::system::Graphics,
        surface: ee_render::ge::cppobj::SurfaceShell,
        lock: bool,
    ) {
        graphics.with_gx(|gx| ge::surface_lock(gx, surface, lock));
    }
    /// The visible window's tile dimensions (`dims`) or its bottom-left point.
    pub(crate) fn visible_rect(dims: bool) -> (u32, u32) {
        let world = crate::gamecpp::records::PublishedWorld::capture();
        let render = world.owner.expect("effect terrain owner").terrain_views.read(world.map);
        if dims {
            render.visible_tile_size()
        } else {
            render.visible_bottom_left()
        }
    }
    /// The visible tile row count.
    pub(crate) fn glow_rows() -> u32 {
        let world = crate::gamecpp::records::PublishedWorld::capture();
        world.owner.expect("effect terrain owner").terrain_views.read(world.map).visible_rows().len() as u32
    }
    pub(crate) fn gobj_frame_count(session: &ee_sim::world::game_hooks::SharedWorld, gobj: P, idx: usize) -> u32 {
        Gobj::of(&session.graphics, gobj)
            .and_then(|g| g.model(idx))
            .and_then(|id| session.models.info(id))
            .unwrap_or_else(ee_sim::geom::model_info::ModelInfo::constructed)
            .frame_count()
    }
    pub(crate) fn dx7_screen_info(
        rasterizer: rast::Rast,
    ) -> (Vec<u8>, bool, Vec<(u32, super::super::utilities::EeGamecppVideoMode)>) {
        rasterizer
            .with_display(|screen| {
                let name = screen.name.as_bytes().to_vec();
                let modes = (0..screen.mode_count()).map(|k| (k, screen.video_mode(k).into())).collect();
                (name, screen.device32, modes)
            })
            .unwrap_or_default()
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

//! The units' render object's own bodies (was EEROUnits.cpp): the media's load and release (the bar rhombi, the line
//! batch, then ee_gfx ro_units.rs' textures and models), the frame's draws over the render lists' view (the models
//! and rings, then the labels), and the raster table's label entry. Each C++ call or member is
//! a case of EEROUnits.cpp's `EERoUnitsOp`; the passes themselves are ee_gfx's (units_lists.rs, ro_units.rs).
//!
//! Only a game with a window runs these (the tour, gates.sh): EE-SIM draws nothing.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use ee_base::math::types::GeRectangle;
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::raster::EeGfxRaster;
use ee_render::gfx::rfil::EeGfxRfilFrame;
use ee_render::gfx::ro_units::{ee_gfx_ro_units_load, ee_gfx_ro_units_release, EeGfxUnitsScene};

/// `gUnitPanelActive` (0x5297a0): the current player has a selection or a viewed unit (EEROUserInterface's
/// FrameStarting sets it; the units' scene and the UI's z-buffer clears read it).
pub static RU_UNIT_PANEL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// The rasterizer as the Rust draws call it (`gEERustRaster`, EERenderObject.cpp).
pub fn raster() -> &'static EeGfxRaster {
    super::ro_raster::ee_gamecpp_ro_raster()
}

/// The render lists as ee_gfx reads them in place (ro_lists.rs' view, valid until the next fill).
pub fn lists_view() -> EeGfxRfilFrame {
    // SAFETY: a plain record of pointers and counts (C++'s `= {}`)
    let mut frame: EeGfxRfilFrame = unsafe { super::mem_zeroed() };
    super::ro_lists::view(&mut frame);
    frame
}

/// The raster table's `label`: a transparent centred text in the labels' font (`font` 0 the default, 1 Tahoma 12,
/// 2 Tahoma 16) and `color` at (`x`, `y`), drawn clipped by the targets ee_gfx gives for its height: the main game
/// form's `view` and `strip`, or the scenario editor's `view`.
#[allow(clippy::too_many_arguments)]
pub fn ee_gamecpp_ru_label(
    text: &[u8],
    x: f32,
    y: f32,
    color: EeGfxColor,
    font: u32,
    view: &GeRectangle,
    strip: &GeRectangle,
    bottom: f32,
) {
    let free_camera = crate::gamecpp::globals::get!(gFreeCamera);
    let est_height = match font {
        1 => 12.0,
        2 => 16.0,
        _ => 10.0,
    };
    let targets =
        ee_render::gfx::units::label_targets(y, if free_camera { 0.0 } else { est_height }, bottom, free_camera);
    let mut clips = Vec::with_capacity(2);
    if targets & 1 != 0 || targets & 4 != 0 {
        clips.push(*view);
    }
    if targets & 2 != 0 {
        clips.push(*strip);
    }
    super::ro_models::record_label(text, x, y, [color.red, color.green, color.blue], font as u8, &clips);
}

/// The units' pass of the effects: queue 3 (`DrawPass5`), batched per texture.
fn ru_units_effects(_: *mut c_void) {
    // Flush any R3.7 unit/object bars recorded right before effects pass 5.
    #[cfg(not(test))]
    crate::rts::frame::flush_world2d();
    // SAFETY: the graphics thread's frame
    super::effect_queues_draw(5);
}

/// The frame's render lists drawn by ee_gfx (the models and rings, or the labels) with the scene's settings.
pub fn ee_gamecpp_ru_draw(labels: bool) {
    let frame = lists_view();
    // SAFETY: the address of gU4E9330 (a float)
    let grid_phase = super::globals::get!(gU4E9330);
    let scene = EeGfxUnitsScene {
        context: std::ptr::null_mut(),
        viewport: super::rast::frame_viewport() as *const _,
        orthographic: super::orthographic(),
        cinematic: super::ro_views::snapshot().in_cinematic,
        collision_spheres: super::records::g_fields().mShowCollisionSpheres,
        interpolate_frames: super::global_objects::with_pref(|p| p.mAnimationSmoothing),
        model_detail: super::global_objects::with_pref(|p| p.mModelDetail),
        free_camera: crate::gamecpp::globals::get!(gFreeCamera),
        panel_active: RU_UNIT_PANEL_ACTIVE.load(Ordering::Relaxed),
        grid_phase,
        camera_yaw: super::render_object::camera_yaw(),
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
        draw_effects: ru_units_effects,
        models: super::ro_models::scene_models,
    };
    super::gfxops_direct::draw_unit_lists(raster(), &frame, scene, labels);
}

/// EEROUnits::FrameDone: the unit labels (not in cinematics), then the effects' pass 3.
pub fn ee_gamecpp_ru_frame_done() {
    if !super::ro_views::snapshot().in_cinematic {
        ee_gamecpp_ru_draw(true);
    }
    // SAFETY: the graphics thread's frame
    super::effect_queues_draw(3);
    // Flush any R3.7 floating labels (unit labels + queue 3 EEE3DGoal text).
    #[cfg(not(test))]
    crate::rts::frame::flush_world2d();
}

/// EEROUnits::LoadMedia: ee_gfx's textures and models (the ring segments by the model detail).
pub fn ee_gamecpp_ru_load_media() {
    // SAFETY: the raster table
    ee_gfx_ro_units_load(raster(), super::global_objects::with_pref(|p| p.mModelDetail));
}

/// EEROUnits::ReleaseMedia: ee_gfx's textures, ring and selection models.
pub fn ee_gamecpp_ru_release_media() {
    // SAFETY: the raster table
    ee_gfx_ro_units_release(raster());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_preserves_bar_updates_line_batches_and_text_boundaries() {
        use ee_render::gfx::raster::EeGfxScreenLine;
        use ee_render::renderer::world2d::BarSlot;

        let table = EeGfxRaster {
            bar_set: |slot, rect, colors| {
                assert_eq!(slot, BarSlot::Back);
                assert_eq!(rect, None);
                assert_eq!(colors, Some([EeGfxColor::default(); 4]));
            },
            bar_draw: |slot| assert_eq!(slot, BarSlot::Fill),
            screen_lines: |lines, start, end| {
                assert_eq!(lines.len(), 2);
                assert_eq!((start, end), (0.25, 0.75));
            },
            draw_text: |_, _, text, _| assert_eq!(text, b"goal"),
            label: |text, _, _, _, _, view, strip, _| {
                assert_eq!(text, b"unit");
                assert_eq!((view.top, strip.top), (0.0, 20.0));
            },
            ..*raster()
        };
        table.drawn(false, |list| {
            let color = EeGfxColor::default();
            list.bar_set(BarSlot::Back, None, Some(&[color; 4]));
            list.bar_draw(BarSlot::Fill);
            list.screen_lines(&[EeGfxScreenLine::default(); 2], 0.25, 0.75);
            list.draw_text(0.0, 0.0, "goal\0tail", color);
            let view = GeRectangle::default();
            let strip = GeRectangle { top: 20.0, ..view };
            list.label(b"unit\0tail", 0.0, 0.0, color, 0, &view, &strip, 0.0);
        });
    }

    #[test]
    fn the_lists_view_reads_the_rust_pools() {
        // the pools are Rust's (ro_lists.rs): an unfilled frame has none used, the pools in place
        let f = lists_view();
        assert_eq!((f.units_used, f.shadows_used, f.ghosts.count, f.lines.count, f.picked_ids.count), (0, 0, 0, 0, 0));
        assert!(!f.units.is_null() && !f.shadows.is_null());
    }
}

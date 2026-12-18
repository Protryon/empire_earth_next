//! Raster callbacks for draw list replay. The table connects the game viewport and lighting state
//! to the model, effect and world overlay recorders. The replay's callbacks get the graphics system the replay holds
//! and lock nothing (ro_models' `held` draws); the reads stay plain.

use ee_base::math::types::{GeRectangle, GeTransformation};
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::raster::{EeGfxLabel, EeGfxModel, EeGfxRaster};
use ee_render::renderer::system::System;

use super::ro_models::held;
use super::{rast, ro_models};

fn model_draw(g: &mut System, model: EeGfxModel, opacity: f32) {
    if !held::record(g, model, opacity) {
        held::draw_model(g, model, opacity, super::orthographic());
    }
}
fn camera() -> GeTransformation {
    super::ro_views::snapshot().camera
}
fn camera_yaw() -> f32 {
    super::ro_views::snapshot().camera_yaw
}
/// The main viewport as the frame set it and the orthographic view (what `GetScreenPoint` projects through).
fn frame_view(media: &ee_render::media::GameMedia) -> (ee_render::geval::viewport::GeViewport, bool) {
    (media.camera.frame.snapshot(), super::orthographic())
}
fn depth_range(g: &mut System, near: f32, far: f32) {
    let viewport = g.renderer().media().camera.frame.set_depth_range(near, far);
    rast::rast().set_viewport_in(g, &viewport);
    rast::scene_viewport(g.renderer(), &viewport);
}

/// Goal text uses Tahoma 10 and the scene viewport.
fn draw_text(g: &mut System, x: f32, y: f32, text: &[u8], color: EeGfxColor) {
    let rect = rast::scene_in(g, |s| s.view_rectangle);
    held::record_label(g, text, x, y, [color.red, color.green, color.blue], 3, &[rect]);
}

/// The raster table's `label`: a transparent centred text in the labels' font (`font` 0 the default, 1 Tahoma 12,
/// 2 Tahoma 16) and `color` at (`x`, `y`), drawn clipped by the targets ee_gfx gives for its height: the main game
/// form's `view` and `strip`, or the scenario editor's `view`.
fn label(g: &mut System, l: &EeGfxLabel<'_>) {
    let EeGfxLabel { text, x, y, color, font, view, strip, bottom } = *l;
    let free_camera = g.renderer().media().camera.free();
    let est_height = match font {
        1 => 12.0,
        2 => 16.0,
        _ => 10.0,
    };
    let rects = [*view, *strip];
    let clips = label_clips(&rects, y, est_height, bottom, free_camera);
    held::record_label(g, text, x, y, [color.red, color.green, color.blue], font as u8, clips);
}

/// A label crossing the boundary is drawn once in each clip, in view then strip order.
fn label_clips(rects: &[GeRectangle; 2], y: f32, height: f32, bottom: f32, free_camera: bool) -> &[GeRectangle] {
    match ee_render::gfx::units::label_targets(y, height, bottom, free_camera) {
        1 | 4 => &rects[..1],
        2 => &rects[1..],
        3 => rects,
        _ => &[],
    }
}

fn texture_32bit() -> bool {
    let screen = super::global_objects::with_settings(|p| p.mScreenID as u32);
    super::screen_supports_32(super::ColorTarget::Texture, screen)
}
fn camera_inverse(media: &ee_render::media::GameMedia) -> GeTransformation {
    media.camera.frame.snapshot().camera_inverse
}
fn camera_pitch() -> f32 {
    super::ro_views::snapshot().camera_pitch
}
fn can_modulate_alpha() -> bool {
    rast::rast().can_modulate_alpha()
}

/// The rasterizer as the Rust draws call it, on the current screen (was `gEERustRaster`).
static RASTER: EeGfxRaster = EeGfxRaster {
    lighting: super::render_object::apply_lighting_kind_in,
    model_draw,
    camera,
    depth_range,
    camera_yaw,
    frame_view,
    draw_text,
    load_texture: ro_models::load_texture,
    screen_line: held::record_effect_line,
    texture_32bit,
    bar_set: held::bar_set,
    bar_draw: held::bar_draw,
    screen_lines: held::record_placement_lines,
    label,
    camera_inverse,
    camera_pitch,
    batch_draw: held::record_batch,
    can_modulate_alpha,
    lighting_inputs: super::render_object::lighting_inputs,
};

/// The raster table (the C++ hands it to ee_gfx's plane models and ground shadows).
pub fn raster_table() -> &'static EeGfxRaster {
    &RASTER
}

/// Run a media operation outside a frame, keeping its builds and replay in the same renderer.
pub(crate) fn media<T>(
    graphics: &ee_render::renderer::system::Graphics,
    f: impl FnOnce(&mut ee_render::gfx::draw_list::DrawList) -> T,
) -> T {
    graphics.access(|g| RASTER.drawn_in(g, false, f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_clip_against_the_view_strip_or_both() {
        let view = GeRectangle::default();
        let strip = GeRectangle { top: 100.0, ..view };
        let rects = [view, strip];
        assert_eq!(label_clips(&rects, 87.0, 12.0, 100.0, false), &[view]);
        assert_eq!(label_clips(&rects, 88.0, 12.0, 100.0, false), &rects);
        assert_eq!(label_clips(&rects, 112.0, 12.0, 100.0, false), &rects);
        assert_eq!(label_clips(&rects, 113.0, 12.0, 100.0, false), &[strip]);
        assert_eq!(label_clips(&rects, 113.0, 12.0, 100.0, true), &[view]);
    }

    #[test]
    fn the_list_keeps_bar_updates_line_batches_and_texts_for_the_replay() {
        use ee_render::gfx::draw_list::DrawItem;
        use ee_render::gfx::raster::EeGfxScreenLine;
        use ee_render::renderer::world2d::BarSlot;

        // the replay itself needs the graphics system (not in the tests): the list it would replay
        let mut list = ee_render::gfx::draw_list::DrawList::unread(RASTER.resources());
        let color = EeGfxColor::default();
        list.bar_set(BarSlot::Back, None, Some(&[color; 4]));
        list.bar_draw(BarSlot::Fill);
        list.screen_lines(&[EeGfxScreenLine::default(); 2], 0.25, 0.75);
        list.draw_text(0.0, 0.0, "goal\0tail", color);
        let view = GeRectangle::default();
        let strip = GeRectangle { top: 20.0, ..view };
        list.label(b"unit\0tail", 0.0, 0.0, color, 0, &view, &strip, 0.0);
        let items = list.items();
        assert!(matches!(items[0], DrawItem::BarSet { slot: BarSlot::Back, rect: None, colors: Some(_) }));
        assert!(matches!(items[1], DrawItem::BarDraw(BarSlot::Fill)));
        assert!(matches!(&items[2], DrawItem::ScreenLines { lines, start_u, end_u }
            if lines.len() == 2 && (*start_u, *end_u) == (0.25, 0.75)));
        assert!(matches!(&items[3], DrawItem::Text { text, .. } if text == "goal\0tail"));
        assert!(matches!(&items[4], DrawItem::Label { text, view, strip, .. }
            if text == b"unit\0tail" && (view.top, strip.top) == (0.0, 20.0)));
    }

    #[test]
    fn the_table_is_one_static() {
        assert!(std::ptr::eq(raster_table(), &RASTER));
    }
}

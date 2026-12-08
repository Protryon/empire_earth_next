//! The frame through the new renderer (docs/progress/renderer-simplification-plan.md R2): each frame begins and
//! ends in the renderer, and every pass asks at its place whether the classic path still draws it. Under
//! `render.engine: wgpu` a ported pass is drawn by the renderer there, into the same targets (GX's back buffer and
//! z buffer), between GX's submissions; under `classic`, or for a pass not yet ported, the classic path draws as
//! before.

use ee_render::gx::ffi::{draw_into_frame, log_line, with_renderer};
use ee_render::renderer::Pass;

/// The graphics thread's frame begins.
pub fn begin() {
    with_renderer(|r| {
        let size = r.last_size();
        r.begin_frame(size);
    });
}

/// The frame ends: the renderer's stats line when one is due (`EE_RENDER_STATS`).
pub fn end() {
    if let Some(line) = with_renderer(|r| r.end_frame()) {
        log_line(&line);
    }
}

/// `pass` at its place in the frame: true when the classic path is to draw it; otherwise the new renderer drew it
/// now (or there was no scene to draw into yet) and the classic path draws nothing.
pub fn classic(pass: Pass) -> bool {
    if with_renderer(|r| r.classic(pass)) {
        with_renderer(|r| r.run_pass(pass, None));
        return true;
    }
    draw_into_frame(&mut |r, targets| {
        r.run_pass(pass, Some(targets));
    });
    false
}

/// The iced overlay through the renderer: `draw` gets the frame being built, after its passes and before the
/// pointer (GX's back buffer until R4); false when nothing was presented yet. `draw` must not call GX.
pub fn overlay(draw: &mut dyn FnMut(&ee_render::gx::gx::OverlayTarget<'_>)) -> bool {
    ee_render::gx::ffi::draw_overlay(draw)
}

/// Flushes any recorded in-world 2D draws (`Pass::World2d`) when the new renderer owns them.
pub fn flush_world2d() {
    if with_renderer(|r| r.classic(Pass::World2d)) {
        return;
    }
    let has_draws = with_renderer(|r| r.frame_mut().is_some_and(|f| !f.world2d.is_empty()));
    if !has_draws {
        return;
    }
    draw_into_frame(&mut |r, targets| {
        r.run_pass(Pass::World2d, Some(targets));
    });
}

/// Syncs the latest minimap pixels + camera trapezoid into the renderer's GPU minimap texture description (R3.8).
#[cfg(not(test))]
pub fn sync_minimap() {
    if with_renderer(|r| r.engine() != ee_render::renderer::Engine::Wgpu) {
        return;
    }
    let (w, h) = with_renderer(|r| r.last_size());
    if w == 0 || h == 0 {
        return;
    }
    if let Some((width, height, pixels, camera_lines)) = crate::screens::mm_direct::minimap_snapshot(w, h, 128.0, 128.0)
    {
        let mut desc = ee_render::renderer::minimap::MinimapDesc {
            width,
            height,
            pixels,
            camera_lines,
            show_camera_lines: true,
            revision: 0,
        };
        desc.revision = desc.content_hash();
        with_renderer(|r| r.update_minimap(desc));
    }
}

/// Draws the mouse pointer sprite (`Pass::Pointer`, R3.9) after the iced overlay when `render.engine == wgpu`.
/// Returns `true` when the classic save-under/draw/restore-under path should draw the pointer instead.
#[cfg(not(test))]
pub fn draw_pointer(mouse: usize) -> bool {
    if with_renderer(|r| r.classic(Pass::Pointer)) {
        with_renderer(|r| r.run_pass(Pass::Pointer, None));
        return true;
    }
    sync_minimap();
    let Some((position, ptr_idx, ov_idx, shift_mode)) = super::mouse::pointer_state(mouse) else {
        return false;
    };
    let Some(ptr_name) = super::mouse::pointer_file(ptr_idx) else {
        return false;
    };
    let ov_name = if shift_mode { super::mouse::pointer_file(ov_idx) } else { None };
    let load = ee_render::renderer::textures::TextureLoad::default();
    let key = ee_render::renderer::pointer::POINTER_COLOR_KEY;
    let desc = with_renderer(|r| {
        let textures = r.textures_mut();
        let texture = textures.named_keyed(ptr_name, key, load, || pointer_png(ptr_name))?;
        let overlay = ov_name.and_then(|n| textures.named_keyed(n, key, load, || pointer_png(n)));
        Some(ee_render::renderer::pointer::PointerDesc {
            position,
            size: ee_render::renderer::pointer::POINTER_LOGICAL_SIZE,
            texture,
            overlay,
        })
    });
    if let Some(pointer) = desc {
        with_renderer(|r| {
            if let Some(f) = r.frame_mut() {
                f.pointer = Some(pointer);
            }
        });
        draw_into_frame(&mut |r, targets| {
            r.run_pass(Pass::Pointer, Some(targets));
        });
    }
    false
}

#[cfg(not(test))]
fn pointer_png(name: &str) -> Option<ee_base::png::PngTexture> {
    let path = crate::gamecpp::globals::get!(gDataPath) as usize;
    let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let no_ext = stem.strip_suffix(".png").or_else(|| stem.strip_suffix(".PNG")).unwrap_or(stem);
    let name_no_ext = name.strip_suffix(".png").or_else(|| name.strip_suffix(".PNG")).unwrap_or(name);
    [name_no_ext, no_ext]
        .into_iter()
        .find_map(|n| ee_render::openformats::find::find_texture_in_path(path, n.as_bytes()).1)
}

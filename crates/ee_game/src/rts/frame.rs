//! Frame lifecycle on the wgpu renderer (docs/progress/renderer-simplification-plan.md R2–R4): each frame begins
//! and ends in the renderer, and every 3D, in-world 2D, and pointer pass draws into the frame's colour/depth targets
//! (shared with GX's old-UI 2D back buffer until `iced` Phase 3 retires the old UI).

use ee_render::renderer::system::{log_line, System};
use ee_render::renderer::Pass;

/// The graphics thread's frame begins. A map destroyed since the last frame has its dynamic/procedural CPU/GPU
/// meshes and model descriptions dropped first, so content-hashed procedural meshes do not accumulate across games
/// while persistent static (glTF/CEM) models stay cached.
pub fn begin(g: &mut System) {
    let models = g.renderer().media().models.clone();
    models.release_retired();
    let released = g.settings().take_map_released();
    let r = g.renderer();
    models.release_entries(r);
    if released {
        r.clear_dynamic_meshes();
    }
    let size = r.last_size();
    r.begin_frame(size);
}

/// The frame ends: the renderer's stats line when one is due (`EE_RENDER_STATS`).
pub fn end(g: &mut System) {
    let every = g.settings().stats_every();
    let r = g.renderer();
    r.set_stats_every(every);
    if let Some(line) = r.end_frame() {
        log_line(&line);
    }
}

/// The active map is destroyed: the graphics thread's next frame drops the dynamic meshes it made ([`begin`]).
pub fn release_map(owner: &crate::sim_world::WorldCell) {
    owner.graphics().settings().release_map();
}

/// Runs `pass` on the wgpu renderer into the current frame's targets.
pub fn run_pass(g: &mut System, pass: Pass) {
    g.draw_into_frame(&mut |r, targets| {
        r.run_pass(pass, Some(targets));
    });
}

/// The iced overlay through the renderer: `draw` gets the frame being built, after its passes and before the
/// pointer (GX's back buffer until R4); false when nothing was presented yet. `draw` must not call GX.
pub fn overlay(g: &mut System, draw: &mut dyn FnMut(&ee_render::gx::gx::OverlayTarget<'_>)) -> bool {
    g.draw_overlay(draw)
}

/// Flushes any recorded in-world 2D draws (`Pass::World2d`).
pub fn flush_world2d(g: &mut System) {
    if g.renderer().frame_mut().is_some_and(|f| !f.world2d.is_empty()) {
        run_pass(g, Pass::World2d);
    }
}

/// Returns `true` in non-test builds (kept for `iced_ui/bridge/hud.rs`; rendering always uses `wgpu`).
pub fn is_wgpu_engine() -> bool {
    #[cfg(not(test))]
    {
        true
    }
    #[cfg(test)]
    {
        false
    }
}

/// Syncs the latest minimap pixels + camera trapezoid into the renderer's GPU minimap texture description (R3.8).
#[cfg(not(test))]
fn sync_minimap(g: &mut System, rect_w_frac: f32, rect_h_frac: f32) {
    let (w, h) = g.renderer().last_size();
    if w == 0 || h == 0 {
        return;
    }
    let rect_w = if rect_w_frac > 0.0 { w as f32 * rect_w_frac } else { 128.0 };
    let rect_h = if rect_h_frac > 0.0 { h as f32 * rect_h_frac } else { 128.0 };
    let Some(manager) = crate::ui_runtime::ui_objects::manager() else { return };
    let snapshot =
        manager.session.minimap.visit(|map| crate::hud::mm_direct::minimap_snapshot(map, w, h, rect_w, rect_h));
    if let Some((width, height, pixels, camera_lines)) = snapshot {
        let mut desc = ee_render::renderer::minimap::MinimapDesc {
            width,
            height,
            pixels,
            camera_lines,
            show_camera_lines: true,
            revision: 0,
        };
        desc.revision = desc.content_hash();
        g.renderer().update_minimap(desc);
    }
}

/// Result of polling Renderer R3.8's persistent GPU minimap texture (`Renderer::minimap()`).
pub enum GpuMinimapView {
    /// Renderer has no minimap uploaded yet (or running in unit tests): keep the CPU minimap fallback.
    Inactive,
    /// Uploaded GPU minimap revision matches the caller's cached revision: reuse cached handle.
    Unchanged,
    /// Persistent GPU `wgpu::TextureView` ready for zero-readback binding in `iced_wgpu`.
    Updated { revision: u64, view: ee_iced::wgpu::TextureView, camera_lines: [[f32; 4]; 4], show_camera_lines: bool },
}

/// Polls Renderer R3.8's persistent GPU minimap texture (`Renderer::minimap()`).
/// Composites and uploads at most once per frame (only when dirty), returns a cloned `wgpu::TextureView` with
/// zero GPU readback, and returns [`GpuMinimapView::Inactive`] before the first minimap upload.
#[cfg(not(test))]
pub fn poll_gpu_minimap(g: &mut System, last_revision: u64, rect_w_frac: f32, rect_h_frac: f32) -> GpuMinimapView {
    sync_minimap(g, rect_w_frac, rect_h_frac);
    let mut out = GpuMinimapView::Inactive;
    g.draw_into_frame(&mut |r, targets| {
        if let Some(desc) = r.frame_mut().and_then(|f| f.minimap.take()) {
            r.upload_minimap(&desc, targets.device, targets.queue);
        }
        let mm = r.minimap();
        let rev = mm.revision();
        let (w, h) = mm.size();
        if w == 0 || h == 0 || rev == 0 {
            return;
        }
        if rev == last_revision {
            out = GpuMinimapView::Unchanged;
            return;
        }
        if let Some(view) = mm.view().cloned() {
            let (camera_lines, show_camera_lines) = mm.camera_lines();
            out = GpuMinimapView::Updated { revision: rev, view, camera_lines, show_camera_lines };
        }
    });
    out
}

#[cfg(test)]
pub fn poll_gpu_minimap(_: &mut System, _last_revision: u64, _rect_w_frac: f32, _rect_h_frac: f32) -> GpuMinimapView {
    GpuMinimapView::Inactive
}

/// The mouse pointer's state for [`draw_pointer`], read before the graphics system is held (the mouse's lock is
/// never taken inside it).
#[cfg(not(test))]
pub struct Pointer {
    position: [f32; 2],
    file: &'static str,
    overlay: Option<&'static str>,
}

/// The pointer of mouse `mouse` (None with no mouse or no pointer file).
#[cfg(not(test))]
pub fn pointer(mouse: usize) -> Option<Pointer> {
    if mouse == 0 {
        return None;
    }
    let (position, ptr_idx, ov_idx, shift_mode) = crate::rts::mouse::with(|m| m.pointer_state())?;
    let file = super::mouse::pointer_file(ptr_idx)?;
    let overlay = if shift_mode { super::mouse::pointer_file(ov_idx) } else { None };
    Some(Pointer { position, file, overlay })
}

/// Draws the mouse pointer sprite (`Pass::Pointer`, R3.9) after the iced overlay.
#[cfg(not(test))]
pub fn draw_pointer(g: &mut System, pointer: Option<Pointer>) {
    let Some(Pointer { position, file, overlay }) = pointer else { return };
    let load = ee_render::renderer::textures::TextureLoad::default();
    let key = ee_render::renderer::pointer::POINTER_COLOR_KEY;
    let r = g.renderer();
    let (texture, overlay) = {
        let mut textures = r.texture_library().textures();
        let Some(texture) = textures.named_keyed(file, key, load, || pointer_png(file)) else { return };
        (texture, overlay.and_then(|n| textures.named_keyed(n, key, load, || pointer_png(n))))
    };
    if let Some(f) = r.frame_mut() {
        f.pointer = Some(ee_render::renderer::pointer::PointerDesc {
            position,
            size: ee_render::renderer::pointer::POINTER_LOGICAL_SIZE,
            texture,
            overlay,
        });
    }
    run_pass(g, Pass::Pointer);
}

/// The pointer's picture: the texture pack's (`textures-4x\<name>`, drawn at the same 32 x 32 logical size, so only
/// sharper) while the pack is on, as `RTSMouse::LoadPointer` took it (docs/DATA_FORMATS.md "Texture packs"), else
/// the original.
#[cfg(not(test))]
fn pointer_png(name: &str) -> Option<ee_base::png::PngTexture> {
    let pack = crate::gamecpp::preferences::settings_texture_pack();
    if let Some(packed) = pack.enabled_pack_name(name.as_bytes()) {
        if let Some(texture) = std::str::from_utf8(&packed).ok().and_then(original_pointer_png) {
            return Some(texture);
        }
    }
    original_pointer_png(name)
}

#[cfg(not(test))]
fn original_pointer_png(name: &str) -> Option<ee_base::png::PngTexture> {
    let path = crate::gamecpp::startup::data_path();
    let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let no_ext = stem.strip_suffix(".png").or_else(|| stem.strip_suffix(".PNG")).unwrap_or(stem);
    let name_no_ext = name.strip_suffix(".png").or_else(|| name.strip_suffix(".PNG")).unwrap_or(name);
    [name_no_ext, no_ext]
        .into_iter()
        .find_map(|n| ee_render::openformats::find::find_texture_in_path(path.as_deref(), n.as_bytes()).ok())
}

//! The units' scene's models through the new renderer (render.engine wgpu, docs/progress/renderer-simplification-plan.md
//! R3.4). The classic scene (ee_render gfx ro_units.rs `render_scene`) keeps its order and its decisions: around its
//! models' block it asks [`scene_models`] to record (true) and to draw what it recorded (false). In between, each
//! model draw ([`record`]) walks the model's hierarchy as the classic draw would (`ModelSource` over the GE models),
//! takes the scene's state of the moment (GE's), and adds the pieces to the frame's description: meshes and textures
//! by key and name into the renderer's tables, never by address.

/// The ground shadows' block begins (true: record from now when the new renderer draws the ground shadows) or ends
/// (false: what was recorded is drawn now, `Pass::Shadows`, before the effects' ground queue).
pub fn scene_shadows(on: bool) {
    #[cfg(not(test))]
    live::scene_shadows(on);
    #[cfg(test)]
    let _ = on;
}

/// The units' scene's models' block begins (true: record from now when the new renderer draws the models) or ends
/// (false: what was recorded is drawn now, `Pass::Models`, between the classic draws before and after it).
pub fn scene_models(on: bool) {
    #[cfg(not(test))]
    live::scene_models(on);
    #[cfg(test)]
    let _ = on;
}

/// The effects' block begins (true: record quad batches and 3D effect models when the new renderer draws effects) or
/// ends (false: what was recorded is drawn now, `Pass::Effects`, in submission order).
pub fn scene_effects(on: bool) {
    #[cfg(not(test))]
    live::scene_effects(on);
    #[cfg(test)]
    let _ = on;
}

/// A flushed effect quad batch (`batch_draw`): recorded for the new renderer (true), or not (false: classic draws it).
pub fn record_batch(
    batch: ee_render::renderer::effects::EffectBatchKind,
    vertices: &[ee_render::geval::vertarr::Dx7StdColorVertex],
    texture: usize,
) -> bool {
    #[cfg(not(test))]
    return live::record_batch(batch, vertices, texture);
    #[cfg(test)]
    {
        let _ = (batch, vertices, texture);
        false
    }
}

/// A model draw of the units' scene (`model_draw(model, detail)`): recorded for the new renderer (true), or not
/// (false: the classic path draws it).
pub fn record(model: ee_render::gfx::raster::EeGfxModel, detail: f32) -> bool {
    #[cfg(not(test))]
    return live::record(model, detail);
    #[cfg(test)]
    {
        let _ = (model, detail);
        false
    }
}

/// Routes a standalone model draw (such as `cu_direct::cu_model_draw`) to `wgpu` first, falling back to classic DX7
/// only when `wgpu` did not handle it (`render.engine=classic`).
pub fn dispatch_model_draw<M: Copy>(model: M, try_wgpu: impl FnOnce(M) -> bool, fallback_classic: impl FnOnce(M)) {
    if !try_wgpu(model) {
        fallback_classic(model);
    }
}

/// Draws a single standalone model through `Pass::Models` when `render.engine == wgpu` (true), or returns false so
/// the classic path draws it. Used by `screens/cu_direct.rs::cu_model_draw` (the right-click command-target arrow).
pub fn draw_model(model: ee_render::gfx::raster::EeGfxModel, detail: f32, screen: u32, orthographic: bool) -> bool {
    #[cfg(not(test))]
    return live::draw_model(model, detail, screen, orthographic);
    #[cfg(test)]
    {
        let _ = (model, detail, screen, orthographic);
        false
    }
}

/// R3.7 in-world 2D bar slot update: recorded when `Pass::World2d` is on the new path (true), else classic.
pub fn bar_set(
    slot: ee_render::renderer::world2d::BarSlot,
    rect: Option<ee_base::math::types::GeRectangle>,
    colors: Option<[ee_render::gfx::effects::EeGfxColor; 4]>,
) -> bool {
    #[cfg(not(test))]
    return live::bar_set(slot, rect, colors);
    #[cfg(test)]
    {
        let _ = (slot, rect, colors);
        false
    }
}

/// R3.7 in-world 2D bar draw: recorded when `Pass::World2d` is on the new path (true), else classic.
pub fn bar_draw(slot: ee_render::renderer::world2d::BarSlot) -> bool {
    #[cfg(not(test))]
    return live::bar_draw(slot);
    #[cfg(test)]
    {
        let _ = slot;
        false
    }
}

/// R3.7 in-world 2D building placement lines: recorded and flushed when `Pass::World2d` is on the new path (true).
pub fn record_placement_lines(lines: &[ee_render::gfx::raster::EeGfxScreenLine], start_u: f32, end_u: f32) -> bool {
    #[cfg(not(test))]
    return live::record_placement_lines(lines, start_u, end_u);
    #[cfg(test)]
    {
        let _ = (lines, start_u, end_u);
        false
    }
}

/// R3.7 in-world 2D floating label (unit labels + queue 3 `EEE3DGoal` text): recorded when `Pass::World2d` is on the
/// new path (true).
pub fn record_label(
    text: &[u8],
    x: f32,
    y: f32,
    color: [f32; 3],
    font_kind: u8,
    clips: &[ee_base::math::types::GeRectangle],
) -> bool {
    #[cfg(not(test))]
    return live::record_label(text, x, y, color, font_kind, clips);
    #[cfg(test)]
    {
        let _ = (text, x, y, color, font_kind, clips);
        false
    }
}

/// R3.7 in-world 2D drag selection box (`EEUICSelectUnits`' 8 lines): recorded and flushed when `Pass::World2d` is
/// on the new path (true).
pub fn record_selection_box(segments: &[[f32; 4]; 8]) -> bool {
    #[cfg(not(test))]
    return live::record_selection_box(segments);
    #[cfg(test)]
    {
        let _ = segments;
        false
    }
}

#[cfg(not(test))]
mod live {
    use ee_render::dx7::draw_ffi::{ge_mesh_data, ge_mesh_key, ge_model_state, GeModels};
    use ee_render::gfx::raster::EeGfxModel;
    use ee_render::gx::ffi::with_renderer;
    use ee_render::renderer::models::{model_pieces, piece};
    use ee_render::renderer::terrain::{scene_matrices, TerrainSampler};
    use ee_render::renderer::{Pass, RecordTarget};

    use crate::gamecpp::{global_objects, rast, render_object, ro_views};

    fn current_sampler() -> TerrainSampler {
        TerrainSampler {
            lod_bias: 0.0,
            ..TerrainSampler::for_settings(
                global_objects::with_pref(|p| p.mTrilinearFilter),
                global_objects::with_pref(|p| p.mTextureFiltering) as u32,
            )
        }
    }

    pub(super) fn scene_shadows(on: bool) {
        if on {
            let viewport = *rast::frame_viewport_mut();
            let orthographic = render_object::orthographic();
            let sampler = current_sampler();
            with_renderer(|r| {
                r.set_recording(RecordTarget::Shadows);
                if r.recording() != RecordTarget::Shadows {
                    return;
                }
                let r_ = viewport.view_rectangle;
                let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
                if let (_, _, Some(f)) = r.models_parts() {
                    (f.shadows.draws.camera_inverse, f.shadows.draws.camera_to_clip) =
                        scene_matrices(&viewport, orthographic);
                    f.shadows.draws.viewport = pixels;
                    f.shadows.sampler = sampler;
                }
            });
        } else if with_renderer(|r| r.recording() == RecordTarget::Shadows) {
            with_renderer(|r| r.set_recording(RecordTarget::None));
            let _ = crate::rts::frame::classic(Pass::Shadows);
        }
    }

    pub(super) fn scene_models(on: bool) {
        if on {
            let viewport = *rast::frame_viewport_mut();
            let orthographic = render_object::orthographic();
            let sampler = current_sampler();
            with_renderer(|r| {
                r.set_recording(RecordTarget::Models);
                if r.recording() != RecordTarget::Models {
                    return;
                }
                let r_ = viewport.view_rectangle;
                let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
                if let (_, _, Some(f)) = r.models_parts() {
                    (f.models.camera_inverse, f.models.camera_to_clip) = scene_matrices(&viewport, orthographic);
                    f.models.viewport = pixels;
                    f.model_sampler = sampler;
                }
            });
        } else if with_renderer(|r| r.recording() == RecordTarget::Models) {
            with_renderer(|r| r.set_recording(RecordTarget::None));
            // the recorded pieces drawn now (the classic path has nothing of its own to draw for them)
            let _ = crate::rts::frame::classic(Pass::Models);
        }
    }

    pub(super) fn scene_effects(on: bool) {
        if on {
            let viewport = *rast::frame_viewport_mut();
            let orthographic = render_object::orthographic();
            let sampler = current_sampler();
            with_renderer(|r| {
                r.set_recording(RecordTarget::Effects);
                if r.recording() != RecordTarget::Effects {
                    return;
                }
                let r_ = viewport.view_rectangle;
                let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
                if let (_, _, Some(f)) = r.models_parts() {
                    (f.effects.models.camera_inverse, f.effects.models.camera_to_clip) =
                        scene_matrices(&viewport, orthographic);
                    f.effects.models.viewport = pixels;
                    f.effects.sampler = sampler;
                }
            });
        } else if with_renderer(|r| r.recording() == RecordTarget::Effects) {
            with_renderer(|r| r.set_recording(RecordTarget::None));
            let _ = crate::rts::frame::classic(Pass::Effects);
        }
    }

    pub(super) fn record_batch(
        batch: ee_render::renderer::effects::EffectBatchKind,
        vertices: &[ee_render::geval::vertarr::Dx7StdColorVertex],
        texture: usize,
    ) -> bool {
        if with_renderer(|r| r.recording()) != RecordTarget::Effects {
            return false;
        }
        if vertices.len() < 4 {
            return true;
        }
        let (_, dx7) = rast::rasterizer_objects();
        let screen = rast::screen_index();
        // SAFETY: the live rasterizer, its screen, and optional live GETexture handle
        let (state, (lod_bias, address_mode, color_mode, alpha_mode)) = unsafe { ge_model_state(dx7, screen, texture) };
        let named = ro_views::te_texture_named(texture);
        let verts: Vec<ee_render::renderer::effects::EffectVertex> = vertices
            .iter()
            .map(|v| ee_render::renderer::effects::EffectVertex {
                position: [v.x, v.y, v.z],
                color: v.color,
                uv: [v.tu, v.tv],
            })
            .collect();
        with_renderer(|r| {
            let (_, textures, frame) = r.models_parts();
            let Some(frame) = frame else { return };
            let tex_id =
                named.as_ref().and_then(|(name, load)| textures.named(name, *load, || model_texture_png(name)));
            frame.effects.push_quad_batch(batch, &verts, tex_id, state, lod_bias, address_mode, color_mode, alpha_mode);
        });
        true
    }

    /// A model's texture as the classic loads it: `<name>.png` (and its frames) on the data path, as named or by its
    /// file name alone; logged once when not found (it is then drawn untextured).
    fn model_texture_png(name: &str) -> Option<ee_base::png::PngTexture> {
        let path = crate::gamecpp::globals::get!(gDataPath) as usize;
        let stem = name.rsplit(['\\', '/']).next().unwrap_or(name);
        let found = [name, stem]
            .into_iter()
            .find_map(|n| ee_render::openformats::find::find_texture_in_path(path, n.as_bytes()).1)
            .or_else(|| ro_views::sky_texture_png(name));
        if found.is_none() {
            ee_render::gx::ffi::log_line(&format!("renderer: model texture {name} not found (drawn untextured)"));
        }
        found
    }

    fn record_for(model: EeGfxModel, detail: f32, screen: u32, orthographic: bool, target: RecordTarget) -> bool {
        if model.is_null() || target == RecordTarget::None {
            return false;
        }
        let (_, dx7) = rast::rasterizer_objects();
        // the walk and the state read the GE objects outside the renderer
        // SAFETY: the live rasterizer, its screen and the scene's live model
        let (walked, state, keys) = unsafe {
            let mut source = GeModels::new(dx7, screen, orthographic);
            let walked = model_pieces(&mut source, model.cast(), detail);
            let (state, _) = ge_model_state(dx7, screen, 0);
            let keys: Vec<_> = walked.iter().map(|(path, w)| ge_mesh_key(w.model, path)).collect();
            (walked, state, keys)
        };
        if walked.is_empty() {
            return true;
        }
        let names: Vec<_> =
            walked.iter().map(|(_, w)| ro_views::te_texture_named(w.material.texture as usize)).collect();
        with_renderer(|r| {
            let (meshes, textures, frame) = r.models_parts();
            let Some(frame) = frame else { return };
            let dest = match target {
                RecordTarget::Shadows => &mut frame.shadows.draws,
                RecordTarget::Models => &mut frame.models,
                RecordTarget::Effects => &mut frame.effects.models,
                RecordTarget::None => return,
            };
            let start = dest.pieces.len();
            let state = dest.state(state);
            for (((_, w), key), named) in walked.iter().zip(keys).zip(&names) {
                // SAFETY: as above (read once, when the mesh is first seen)
                let mesh = meshes.id(key, || unsafe { ge_mesh_data(w.model) });
                let texture =
                    named.as_ref().and_then(|(name, load)| textures.named(name, *load, || model_texture_png(name)));
                let Some(entry) = meshes.get(mesh) else { continue };
                if let Some(p) = piece(w, mesh, entry, texture, state) {
                    dest.pieces.push(p);
                }
            }
            let end = dest.pieces.len();
            if target == RecordTarget::Effects {
                frame.effects.record_models(start, end);
            }
        });
        true
    }

    pub(super) fn record(model: EeGfxModel, detail: f32) -> bool {
        let target = with_renderer(|r| r.recording());
        if model.is_null() || target == RecordTarget::None {
            return false;
        }
        record_for(model, detail, rast::screen_index(), render_object::orthographic(), target)
    }

    pub(super) fn draw_model(model: EeGfxModel, detail: f32, screen: u32, orthographic: bool) -> bool {
        if with_renderer(|r| r.classic(Pass::Models)) {
            return false;
        }
        if model.is_null() {
            return true;
        }
        let viewport = *rast::frame_viewport_mut();
        let sampler = current_sampler();
        with_renderer(|r| {
            let r_ = viewport.view_rectangle;
            let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
            if let (_, _, Some(f)) = r.models_parts() {
                (f.models.camera_inverse, f.models.camera_to_clip) = scene_matrices(&viewport, orthographic);
                f.models.viewport = pixels;
                f.model_sampler = sampler;
            }
        });
        record_for(model, detail, screen, orthographic, RecordTarget::Models);
        if with_renderer(|r| r.frame_mut().is_some_and(|f| !f.models.pieces.is_empty())) {
            let _ = crate::rts::frame::classic(Pass::Models);
        }
        true
    }

    fn world2d_active() -> bool {
        !with_renderer(|r| r.classic(Pass::World2d))
    }

    pub(super) fn bar_set(
        slot: ee_render::renderer::world2d::BarSlot,
        rect: Option<ee_base::math::types::GeRectangle>,
        colors: Option<[ee_render::gfx::effects::EeGfxColor; 4]>,
    ) -> bool {
        if !world2d_active() {
            return false;
        }
        let rect =
            rect.map(|r| ee_render::renderer::frame::Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
        let colors = colors.map(|cs| cs.map(|c| ee_render::renderer::frame::Rgba::new(c.red, c.green, c.blue, 1.0)));
        with_renderer(|r| r.set_bar_slot(slot, rect, colors));
        true
    }

    pub(super) fn bar_draw(slot: ee_render::renderer::world2d::BarSlot) -> bool {
        if !world2d_active() {
            return false;
        }
        let r_ = rast::frame_viewport_mut().view_rectangle;
        let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
        with_renderer(|r| {
            if let Some(frame) = r.frame_mut() {
                frame.world2d.viewport = Some(pixels);
            }
            r.push_bar_slot(slot);
        });
        true
    }

    pub(super) fn record_placement_lines(
        lines: &[ee_render::gfx::raster::EeGfxScreenLine],
        start_u: f32,
        end_u: f32,
    ) -> bool {
        if !world2d_active() {
            return false;
        }
        let r_ = rast::frame_viewport_mut().view_rectangle;
        let pixels = ee_render::renderer::sky::viewport_pixels([r_.left, r_.top, r_.right, r_.bottom]);
        let load = ee_render::renderer::textures::TextureLoad { drop_levels: 0, mip_maps: false, opaque: true };
        with_renderer(|r| {
            let (_, textures, frame) = r.models_parts();
            let Some(frame) = frame else { return };
            frame.world2d.viewport = Some(pixels);
            let tex = textures.named("textures\\DottedLine", load, || model_texture_png("textures\\DottedLine"));
            for l in lines {
                let color = ee_render::renderer::frame::Rgba::new(l.color.red, l.color.green, l.color.blue, 1.0);
                frame.world2d.push_placement_line(
                    [l.start.x, l.start.y],
                    [l.end.x, l.end.y],
                    color,
                    start_u,
                    end_u,
                    tex,
                );
            }
        });
        crate::rts::frame::flush_world2d();
        true
    }

    pub(super) fn record_label(
        text: &[u8],
        x: f32,
        y: f32,
        color: [f32; 3],
        font_kind: u8,
        clips: &[ee_base::math::types::GeRectangle],
    ) -> bool {
        if !world2d_active() {
            return false;
        }
        let font_height = match font_kind {
            1 => 12,
            2 => 16,
            _ => 10,
        };
        let label_text = String::from_utf8_lossy(text).into_owned();
        if label_text.is_empty() {
            return true;
        }
        let clip_rects = clips
            .iter()
            .map(|r| ee_render::renderer::frame::Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
            .collect();
        let label = ee_render::renderer::world2d::World2dLabel {
            text: label_text,
            x,
            y,
            color: ee_render::renderer::frame::Rgba::new(color[0], color[1], color[2], 1.0),
            font_height,
            bold: false,
            shadow: true,
            align: ee_render::renderer::world2d::World2dAlign::Center,
            clips: clip_rects,
        };
        with_renderer(|r| {
            if let Some(f) = r.frame_mut() {
                f.world2d.push_label(label);
            }
        });
        true
    }

    pub(super) fn record_selection_box(segments: &[[f32; 4]; 8]) -> bool {
        if !world2d_active() {
            return false;
        }
        with_renderer(|r| {
            if let Some(f) = r.frame_mut() {
                f.world2d.push_selection_box(segments);
            }
        });
        crate::rts::frame::flush_world2d();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::dispatch_model_draw;

    #[test]
    fn cu_model_draw_routes_to_wgpu_without_classic_fallback() {
        let mut wgpu_seen = None;
        let mut classic_called = false;
        dispatch_model_draw(
            0x1234usize,
            |m| {
                wgpu_seen = Some(m);
                true
            },
            |_| classic_called = true,
        );
        assert_eq!(wgpu_seen, Some(0x1234));
        assert!(!classic_called);
    }

    #[test]
    fn cu_model_draw_falls_back_to_classic_when_wgpu_declines() {
        let mut classic_seen = None;
        dispatch_model_draw(0x5678usize, |_| false, |m| classic_seen = Some(m));
        assert_eq!(classic_seen, Some(0x5678));
    }
}

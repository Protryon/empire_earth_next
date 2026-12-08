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

    pub(super) fn record(model: EeGfxModel, detail: f32) -> bool {
        let target = with_renderer(|r| r.recording());
        if model.is_null() || target == RecordTarget::None {
            return false;
        }
        let (_, dx7) = rast::rasterizer_objects();
        let screen = rast::screen_index();
        let orthographic = render_object::orthographic();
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
}

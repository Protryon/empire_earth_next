//! The units' scene's models through the new renderer (render.engine wgpu, docs/progress/renderer-simplification-plan.md
//! R3.4). The classic scene (ee_render gfx ro_units.rs `render_scene`) keeps its order and its decisions: around its
//! models' block it asks [`scene_models`] to record (true) and to draw what it recorded (false). In between, each
//! model draw ([`record`]) walks the model's hierarchy as the classic draw would (`ModelSource` over the GE models),
//! takes the scene's state of the moment (GE's), and adds the pieces to the frame's description: meshes and textures
//! by key and name into the renderer's tables, never by address.

/// The units' scene's models' block begins (true: record from now when the new renderer draws the models) or ends
/// (false: what was recorded is drawn now, `Pass::Models`, between the classic draws before and after it).
pub fn scene_models(on: bool) {
    #[cfg(not(test))]
    live::scene_models(on);
    #[cfg(test)]
    let _ = on;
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
    use ee_render::renderer::Pass;

    use crate::gamecpp::{global_objects, rast, render_object, ro_views};

    pub(super) fn scene_models(on: bool) {
        if on {
            let viewport = *rast::frame_viewport_mut();
            let orthographic = render_object::orthographic();
            let sampler = TerrainSampler {
                lod_bias: 0.0,
                ..TerrainSampler::for_settings(
                    global_objects::with_pref(|p| p.mTrilinearFilter),
                    global_objects::with_pref(|p| p.mTextureFiltering) as u32,
                )
            };
            with_renderer(|r| {
                r.set_recording_models(true);
                if !r.recording_models() {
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
        } else if with_renderer(|r| r.recording_models()) {
            with_renderer(|r| r.set_recording_models(false));
            // the recorded pieces drawn now (the classic path has nothing of its own to draw for them)
            let _ = crate::rts::frame::classic(Pass::Models);
        }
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
        if model.is_null() || !with_renderer(|r| r.recording_models()) {
            return false;
        }
        let (_, dx7) = rast::rasterizer_objects();
        let screen = rast::screen_index();
        let orthographic = render_object::orthographic();
        // the walk and the state read the GE objects outside the renderer
        // SAFETY: the live rasterizer, its screen and the scene's live model
        let (walked, state) = unsafe {
            let mut source = GeModels::new(dx7, screen, orthographic);
            (model_pieces(&mut source, model.cast(), detail), ge_model_state(dx7, screen))
        };
        if walked.is_empty() {
            return true;
        }
        let keys: Vec<_> = walked
            .iter()
            // SAFETY: the walked models are the live hierarchy's
            .map(|(path, w)| unsafe { ge_mesh_key(w.model, path) })
            .collect();
        let names: Vec<_> =
            walked.iter().map(|(_, w)| ro_views::te_texture_named(w.material.texture as usize)).collect();
        with_renderer(|r| {
            let (meshes, textures, frame) = r.models_parts();
            let Some(frame) = frame else { return };
            let state = frame.models.state(state);
            for (((_, w), key), named) in walked.iter().zip(keys).zip(&names) {
                // SAFETY: as above (read once, when the mesh is first seen)
                let mesh = meshes.id(key, || unsafe { ge_mesh_data(w.model) });
                let texture =
                    named.as_ref().and_then(|(name, load)| textures.named(name, *load, || model_texture_png(name)));
                let Some(entry) = meshes.get(mesh) else { continue };
                if let Some(p) = piece(w, mesh, entry, texture, state) {
                    frame.models.pieces.push(p);
                }
            }
        });
        true
    }
}

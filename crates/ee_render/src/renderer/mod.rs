//! The wgpu renderer (docs/progress/renderer-simplification-plan.md R2â€“R4): draws all 3D passes (sky, terrain,
//! water, ground shadows, models, effects), in-world 2D, minimap GPU texture, and pointer sprite.
//!
//! - [`Renderer`] holds the current frame, pass GPU objects, model/mesh/texture tables, and stats. The
//!   graphics [`system`] owns it with the [`display`] (the device and the frame) and the presenter ([`present`]).
//! - [`frame::FrameDesc`] is what one frame draws, built on the CPU and tested with no device: typed lists, one per
//!   pass, no render states.
//! - [`targets::FrameTargets`] are the frame's colour and depth targets on the device; [`commands`] owns the
//!   frame's encoder and render pass, which every pass below records into.
//! - Each pass has its own pipelines and WGSL and the few states it needs ([`quad::QuadPass`] is the template):
//!   [`sky`], [`terrain`] / [`terrain_pass`] (including [`water`]), [`models`] / [`model_pass`] (including
//!   [`shadows`]), [`effects`] / [`effect_pass`], [`world2d`] / [`world2d_pass`], [`minimap`], and [`pointer`].
//! - [`textures`]: the passes' textures, decoded from the game's PNGs once, uploaded at first use, by name and id.
//! - [`ids`]: typed ids into the renderer's tables (textures, meshes, models), never addresses.
//! - [`capture`]: the read-back the capture hook and the pixel tests use. The iced overlay is drawn through the
//!   renderer (`system::draw_overlay`).

pub mod built_models;
pub mod capture;
pub mod commands;
pub mod display;
pub mod effect_pass;
pub mod effects;
pub mod filter;
pub mod frame;
pub mod gltf_mesh;
pub mod gpu;
pub mod ids;
pub mod lights;
pub mod log;
pub mod minimap;
pub mod model_geom;
#[cfg(test)]
mod model_geom_golden;
pub mod model_pass;
pub mod model_store;
pub mod models;
pub mod modes;
mod pipelines;
pub mod plan;
pub mod pointer;
pub mod present;
pub mod quad;
pub mod scene_state;
pub(crate) mod scene_target;
pub mod settings;
pub mod shadows;
pub mod sky;
pub mod stats;
pub mod system;
pub mod targets;
pub mod terrain;
pub mod terrain_corners;
pub mod terrain_pass;
pub mod terrain_state;
pub mod terrain_visible;
#[cfg(test)]
mod terrain_visible_golden;
pub mod terrain_volume;
pub mod terrain_water;
pub mod texture_blocks;
pub mod texture_files;
pub mod texture_pack_log;
pub mod textures;
pub mod upload;
pub mod vertex_color;
pub mod water;
pub mod world2d;
pub mod world2d_pass;

#[cfg(test)]
mod effect_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod sky_tests;
#[cfg(test)]
mod terrain_tests;
#[cfg(test)]
mod test_gpu;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod water_tests;
#[cfg(test)]
mod world2d_tests;

use std::collections::HashMap;
use std::sync::Arc;

use textures::AnimatedTextureId;

pub use frame::FrameDesc;
pub use plan::Pass;
pub use stats::FrameStats;
pub use targets::FrameTargets;

/// Which pass is currently recording classic `model_draw` / effect draws into `FrameDesc`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecordTarget {
    #[default]
    None,
    Shadows,
    Models,
    Effects,
}

/// The wgpu renderer: the frame being built, the passes' GPU objects, resource tables, and counters.
#[derive(Default)]
pub struct Renderer {
    frame: Option<FrameDesc>,
    current: FrameStats,
    total: FrameStats,
    /// `EE_RENDER_STATS`: a stats line every so many frames (0: none)
    stats_every: u64,
    quads: quad::QuadPass,
    sky: sky::SkyPass,
    terrain: terrain_pass::TerrainPass,
    /// the terrain's points as last uploaded (which chunks a frame uploads)
    points: terrain::PointCache,
    /// the corners of the terrain and the water as last made
    terrain_corners: terrain_corners::PlanCorners<terrain::TerrainPolygons>,
    water_corners: terrain_corners::PlanCorners<water::WaterPolygons>,
    /// the decoded texture of a terrain's, a water's or (true) a cliff's: what [`Renderer::ground_texture`] found
    ground_textures: HashMap<(AnimatedTextureId, bool), textures::TextureId>,
    /// the terrain's lights as the classic `Light` last gathered them (kept between frames, as its lit colours)
    terrain_lights: terrain::TerrainLights,
    /// the scene's light slots (`AddLight`, `UpdateLight`, `RemoveAllLights`)
    scene_lights: lights::SceneLights,
    /// the 3D scene's draw state (the render states, ambient, fog, depth range and water clock the 3D draws set)
    scene_state: scene_state::SceneState,
    /// what the 3D scene keeps between frames
    game_scene: crate::gfx::game_scene::GameScene,
    /// the effects' quads gathered for the next draw
    effect_batches: crate::gfx::effect_batch::Batches,
    /// the scene leaves the 3D world undrawn (the null 3D device between its key scenes: `EE_GX_NULL3D`, the
    /// harness's `--no-render`)
    world_skipped: bool,
    /// the water's ripple and clock as `TransformToCamera` last left them
    terrain_ripple: (terrain::Ripple, f32),
    /// whether the frame's terrain reached the device (else its chunks are uploaded again later)
    terrain_drawn: bool,
    /// The session's model cache and texture library, shared with its loaders.
    media: crate::media::GameMedia,
    /// the models' meshes (uploaded once), model descriptions, and their pass
    meshes: models::MeshTable,
    model_store: model_store::ModelStore,
    /// the models built in Rust (the procedural models: R4.5b step 3), drawn through `model_store`
    built: built_models::BuiltModels,
    /// the render objects' textures and built models (gfx ro_media.rs)
    ro_media: crate::gfx::ro_media::RoMedia,
    models: model_pass::ModelPass,
    /// the effects' quad-batch pass
    effects: effect_pass::EffectPass,
    /// the in-world 2D pass (R3.7: bars, placement lines, selection box, floating labels)
    world2d: world2d_pass::World2dPass,
    /// the two unit/object bar rhombus slots (0 = fill, 1 = back) kept across flushes
    bar_slots: [(frame::Rect, [frame::Rgba; 4]); 2],
    /// the persistent minimap GPU texture (R3.8)
    minimap: minimap::MinimapGpu,
    /// the pointer sprite pass (R3.9: drawn last, over the iced overlay)
    pointer: pointer::PointerPass,
    /// the room of the last draw list, for the next one
    pub(crate) draw_items: Vec<crate::gfx::draw_list::DrawItem>,
    /// which scene is currently recording draws for the new renderer (between its begin and flush)
    recording: RecordTarget,
    /// the frame's size in game pixels at the last pass (the next frame's until a pass says otherwise)
    last_size: (u32, u32),
}

/// What a model's draw is recorded with: the parts of the renderer besides the one that holds the draw state.
struct Recorder<'a> {
    frame: Option<&'a mut FrameDesc>,
    stats: &'a mut FrameStats,
    store: &'a model_store::ModelStore,
    meshes: &'a models::MeshTable,
    textures: &'a textures::TextureLibrary,
}

impl Recorder<'_> {
    /// [`Renderer::record_model_for`].
    fn record(
        &mut self,
        target: RecordTarget,
        model: model_store::ModelId,
        draw: &model_store::ModelDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: &models::ModelState,
    ) -> usize {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let dest = match target {
            RecordTarget::Shadows => &mut frame.shadows.draws,
            RecordTarget::Models => &mut frame.models,
            RecordTarget::Effects => &mut frame.effects.models,
            RecordTarget::None => return 0,
        };
        let start = dest.pieces.len();
        let count = self
            .store
            .record_model(model, draw, view, detail, state, self.meshes, &self.textures.animated(), dest)
            .unwrap_or(0);
        let end = dest.pieces.len();
        if count > 0 {
            if self.store.is_static(model) {
                self.stats.static_draws += 1;
            } else if self.store.is_dynamic(model) {
                self.stats.dynamic_draws += 1;
            }
        }
        if target == RecordTarget::Effects && end > start {
            frame.effects.record_models(start, end);
        }
        count
    }
}

impl Renderer {
    pub fn new() -> Renderer {
        Renderer::default()
    }

    /// Draw with the same models and textures the session loads.
    pub fn with_media(media: crate::media::GameMedia) -> Renderer {
        Renderer { media, ..Renderer::default() }
    }

    /// The session resources backing this renderer's raster tables.
    pub fn media(&self) -> &crate::media::GameMedia {
        &self.media
    }

    /// Drops dynamic/procedural model descriptions and their CPU/GPU meshes on map teardown while keeping persistent
    /// static (glTF/CEM) models and their preloaded meshes intact across games in the same session.
    pub fn clear_dynamic_meshes(&mut self) {
        self.model_store.clear_dynamic();
        self.draw_items = Vec::new();
        let keep = self.model_store.static_mesh_ids();
        self.meshes.retain_static(&keep);
        self.models.retain_meshes(&keep);
    }

    /// Returns `existing` when it is still a live dynamic entry and its hierarchy's [`models::MeshKey`]s match `keys`;
    /// otherwise invokes `build` with `&mut MeshTable` so missing meshes are extracted lazily and updates (or inserts)
    /// the dynamic [`gltf_mesh::LoadedModel`] in [`model_store::ModelStore`] without touching any static slot.
    pub fn sync_dynamic_model(
        &mut self,
        existing: Option<model_store::ModelId>,
        keys: &[models::MeshKey],
        build: impl FnOnce(&mut models::MeshTable) -> Option<gltf_mesh::LoadedModel>,
    ) -> Option<model_store::ModelId> {
        if let Some(id) = existing {
            if self.model_store.is_dynamic(id) && self.model_store.matches_keys(id, keys) {
                return Some(id);
            }
        }
        let loaded = build(&mut self.meshes)?;
        self.current.dynamic_rebuilds += 1;
        Some(self.model_store.update_dynamic(existing, loaded))
    }

    /// The models built in Rust.
    pub fn built_models_mut(&mut self) -> &mut built_models::BuiltModels {
        &mut self.built
    }

    /// The tables a draw list's model, material and texture operations act on (gfx's raster operations): the built
    /// models, the animated textures, the 3D scene's draw state and the model store, borrowed together.
    #[cfg_attr(test, allow(dead_code))] // the tests have their own tables (raster_direct::TestTables)
    pub(crate) fn raster_tables(&mut self) -> crate::gfx::raster_direct::RasterTables<'_> {
        for model in self.media.built_counts.apply(&mut self.built) {
            self.model_store.remove(model);
        }
        crate::gfx::raster_direct::RasterTables {
            built: &mut self.built,
            textures: &self.media.textures,
            scene: &mut self.scene_state,
            model_store: Some(&mut self.model_store),
            media: &mut self.ro_media,
            models: &self.media.models,
        }
    }

    /// A built model's draw recorded into `target` (as [`Renderer::record_model_for`]): its store entry made again
    /// when the model changed since its last draw. The pieces recorded (0 for a stale model).
    pub fn record_built_for(
        &mut self,
        target: RecordTarget,
        id: built_models::BuiltModelId,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        let current = self.built.current_entry(id).filter(|&model| self.model_store.is_dynamic(model));
        let model = match current {
            Some(model) => model,
            None => {
                let Some(loaded) = self.built.loaded(id, &mut self.meshes) else { return 0 };
                self.current.dynamic_rebuilds += 1;
                let model = self.model_store.update_dynamic(self.built.entry(id), loaded);
                self.built.set_entry(id, model);
                model
            }
        };
        let Some(draw) = self.built.draw_state(id) else { return 0 };
        let mut recorder = Recorder {
            frame: self.frame.as_mut(),
            stats: &mut self.current,
            store: &self.model_store,
            meshes: &self.meshes,
            textures: &self.media.textures,
        };
        recorder.record(target, model, draw, view, detail, &state)
    }

    /// A loaded model's draw recorded into `target` from its static entry, with its draw state as it stands; whether it
    /// has one (else the caller makes its entry first).
    pub fn record_static_for(
        &mut self,
        target: RecordTarget,
        model: ee_sim::geom::model_handle::ModelHandle,
        view: &model_store::ModelView,
        detail: f32,
        state: &models::ModelState,
    ) -> bool {
        let mut recorder = Recorder {
            frame: self.frame.as_mut(),
            stats: &mut self.current,
            store: &self.model_store,
            meshes: &self.meshes,
            textures: &self.media.textures,
        };
        let recorded = self.media.models.with_root(model, |draw, entries, _| {
            let id = entries.static_id.filter(|&id| recorder.store.is_static(id))?;
            Some(recorder.record(target, id, draw, view, detail, state))
        });
        recorded.flatten().is_some()
    }

    /// Loads a decoded [`ee_sim::geom::model_store::CemModel`] into [`models::MeshTable`] and registers its hierarchy in
    /// [`model_store::ModelStore`], returning its generational [`model_store::ModelId`].
    pub fn register_cem_model(
        &mut self,
        model: &ee_sim::geom::model_store::CemModel,
        shared: &[(u32, i32)],
    ) -> Option<model_store::ModelId> {
        let loaded = self.meshes.load_cem_model(model, shared)?;
        Some(self.model_store.insert(loaded))
    }

    /// Registers a static [`gltf_mesh::LoadedModel`] built lazily from an already-loaded model of the model cache (used when a
    /// static glTF model was preloaded before DirectDraw/device initialization).
    pub fn register_static_loaded(
        &mut self,
        build: impl FnOnce(&mut models::MeshTable) -> Option<gltf_mesh::LoadedModel>,
    ) -> Option<model_store::ModelId> {
        let loaded = build(&mut self.meshes)?;
        Some(self.model_store.insert(loaded))
    }

    /// Unregisters the [`gltf_mesh::LoadedModel`] identified by `id`.
    pub fn unregister_model(&mut self, id: model_store::ModelId) -> bool {
        self.model_store.remove(id).is_some()
    }

    /// Read-only access to the renderer-owned [`model_store::ModelStore`].
    pub fn model_store(&self) -> &model_store::ModelStore {
        &self.model_store
    }

    /// Walks `model` directly from [`model_store::ModelStore`] and records its pieces into the current frame's
    /// `Pass::Models` draw list.
    pub fn record_model(
        &mut self,
        model: model_store::ModelId,
        draw: &model_store::ModelDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        self.record_model_for(RecordTarget::Models, model, draw, view, detail, state)
    }

    /// Walks `model` directly from [`model_store::ModelStore`] and records its pieces into `target` (`Models`,
    /// `Shadows`, or `Effects`).
    pub fn record_model_for(
        &mut self,
        target: RecordTarget,
        model: model_store::ModelId,
        draw: &model_store::ModelDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        let mut recorder = Recorder {
            frame: self.frame.as_mut(),
            stats: &mut self.current,
            store: &self.model_store,
            meshes: &self.meshes,
            textures: &self.media.textures,
        };
        recorder.record(target, model, draw, view, detail, &state)
    }

    /// Preloads a decoded glTF model straight into [`models::MeshTable`].
    pub fn preload_cem_model(
        &mut self,
        model: &ee_sim::geom::model_store::CemModel,
        shared: &[(u32, i32)],
    ) -> Option<gltf_mesh::LoadedModel> {
        self.meshes.load_cem_model(model, shared)
    }

    /// Decodes raw `.glb` or `.gltf` bytes and loads the full hierarchy straight into [`models::MeshTable`].
    pub fn load_gltf(
        &mut self,
        input: &[u8],
        resolve: Option<&mut crate::openformats::Resolver>,
        shared: &[(u32, i32)],
    ) -> Result<gltf_mesh::LoadedModel, ee_base::png::Failure> {
        self.meshes.load_gltf(input, resolve, shared)
    }

    /// `EE_RENDER_STATS=<n>`: a stats line every n frames.
    pub fn set_stats_every(&mut self, frames: u64) {
        self.stats_every = frames;
    }

    /// Snapshot for the opt-in frame profiler. Counting live mesh bytes walks the mesh table.
    pub fn model_upload_stats(&self) -> model_pass::UploadStats {
        self.models.upload_stats()
    }

    /// What the last terrain drawn was made of (the opt-in frame profiler).
    pub fn terrain_draw_stats(&self) -> terrain_pass::DrawStats {
        self.terrain.draw_stats()
    }

    /// Makes the pipelines a match is known to use, for frames of `format`; how many were not made yet.
    pub(crate) fn prepare_pipelines(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> usize {
        self.sky.prepare_pipelines(device, format)
            + self.terrain.prepare_pipelines(device, format)
            + self.models.prepare_pipelines(device, format)
            + self.effects.prepare_pipelines(device, format)
            + self.world2d.prepare_pipelines(device, queue, format)
            + self.minimap.prepare_pipelines(device)
    }

    /// A frame begins: its description, empty, at `size` game pixels.
    pub fn begin_frame(&mut self, size: (u32, u32)) -> &mut FrameDesc {
        self.current = FrameStats { frames: 1, ..FrameStats::default() };
        self.terrain_drawn = false;
        self.models.begin_frame();
        self.frame.insert(FrameDesc::new(size))
    }

    /// The frame being built (None outside `begin_frame`..`end_frame`).
    pub fn frame_mut(&mut self) -> Option<&mut FrameDesc> {
        self.frame.as_mut()
    }

    /// Runs `pass` into `targets` when both `targets` and an active frame are present.
    pub fn run_pass(&mut self, pass: Pass, targets: Option<&FrameTargets<'_>>) -> bool {
        if self.skips(pass) {
            return true;
        }
        let Some(targets) = targets else { return false };
        self.last_size = targets.logical;
        let Some(frame) = self.frame.as_mut() else { return false };
        frame.size = targets.logical;
        let draws = self.draw_pass(pass, targets);
        self.current.new_passes += 1;
        self.current.draws += draws;
        true
    }

    /// Whether this scene draws the 3D world: false between the null 3D device's key scenes (`EE_GX_NULL3D`). The
    /// display skips its clears there too.
    pub fn set_world_drawn(&mut self, drawn: bool) {
        self.world_skipped = !drawn;
    }

    /// Whether `pass` is skipped this scene (a 3D world pass of an undrawn scene): its recorded draws are dropped.
    fn skips(&mut self, pass: Pass) -> bool {
        if !self.world_skipped || !pass.draws_world() {
            return false;
        }
        if let Some(frame) = self.frame.as_mut() {
            match pass {
                Pass::Shadows => drop(frame.shadows.take_draws()),
                Pass::Models => {
                    frame.models.pieces.clear();
                    frame.models.states.clear();
                }
                Pass::Effects => drop(frame.effects.take_draws()),
                _ => {}
            }
        }
        true
    }

    /// One ported pass drawn; its draw calls. R3 adds each pass's arm.
    fn draw_pass(&mut self, pass: Pass, targets: &FrameTargets<'_>) -> u64 {
        match pass {
            Pass::Shadows => return self.draw_shadows(targets),
            Pass::Models => return self.draw_models(targets),
            Pass::Effects => return self.draw_effects(targets),
            Pass::World2d => return self.draw_world2d(targets),
            Pass::Pointer => return self.draw_pointer(targets),
            _ => {}
        }
        let Some(frame) = self.frame.as_ref() else { return 0 };
        match pass {
            Pass::Sky => frame.sky.as_ref().map_or(0, |sky| self.sky.draw(sky, &self.media.textures, targets)),
            Pass::Terrain => {
                let Some(t) = frame.terrain.as_ref() else { return 0 };
                self.terrain_drawn = true;
                self.terrain.draw(t, &self.media.textures, targets)
            }
            Pass::Water => {
                frame.terrain.as_ref().map_or(0, |t| self.terrain.draw_water(t, &self.media.textures, targets))
            }
            _ => 0,
        }
    }

    /// The ground shadows recorded since the last flush drawn, and forgotten (the camera kept for the next).
    fn draw_shadows(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let sampler = frame.shadows.sampler;
        let draws = frame.shadows.take_draws();
        self.models.draw(&draws, sampler, &mut self.meshes, &self.media.textures, targets)
    }

    /// The effects recorded since the last flush drawn in [`effects::EffectDraws::draw_order`] (quad batches + 3D
    /// effect models in submission order, the additive glows last), and forgotten (the camera kept for the next).
    fn draw_effects(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        if frame.effects.is_empty() {
            return 0;
        }
        let draws = frame.effects.take_draws();
        let ops = draws.draw_order();
        let (mut quads, mut ranges) = (Vec::new(), Vec::new());
        for op in &ops {
            match op {
                effects::EffectOp::Quads(index) => quads.push(*index),
                effects::EffectOp::Models(range) => ranges.push(range.clone()),
            }
        }
        let textures = &self.media.textures;
        let models = self.models.prepare(&draws.models, &ranges, draws.sampler, &mut self.meshes, textures, targets);
        let batches = self.effects.prepare(&draws, &quads, textures, targets);
        if models.is_none() && batches.is_none() {
            return 0;
        }
        let mut calls = 0u64;
        targets.draw(|pass| {
            for op in &ops {
                calls += match op {
                    effects::EffectOp::Quads(index) => batches.as_ref().map_or(0, |b| b.draw(pass, *index)),
                    effects::EffectOp::Models(range) => models.as_ref().map_or(0, |m| m.draw(pass, range)),
                };
            }
        });
        calls
    }

    /// The models recorded since the last flush drawn, and forgotten (the camera kept for the next).
    fn draw_models(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let draws = std::mem::take(&mut frame.models);
        let sampler = frame.model_sampler;
        let calls = self.models.draw(&draws, sampler, &mut self.meshes, &self.media.textures, targets);
        if let Some(frame) = self.frame.as_mut() {
            // (the lists keep their room for the next models)
            let models::ModelDraws { mut pieces, mut states, .. } = draws;
            pieces.clear();
            states.clear();
            frame.models = models::ModelDraws { pieces, states, ..draws };
        }
        calls
    }

    /// The in-world 2D primitives recorded since the last flush drawn, and forgotten.
    fn draw_world2d(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        if frame.world2d.is_empty() {
            return 0;
        }
        let draws = std::mem::take(&mut frame.world2d);
        self.world2d.draw(&draws, &self.media.textures, targets)
    }

    /// The pointer sprite drawn last over the frame (also uploads any pending minimap update while we have the device).
    fn draw_pointer(&mut self, targets: &FrameTargets<'_>) -> u64 {
        if let Some(desc) = self.frame.as_mut().and_then(|frame| frame.minimap.take()) {
            self.upload_minimap(&desc, targets);
        }
        let Some(pointer) = self.frame.as_mut().and_then(|frame| frame.pointer.take()) else { return 0 };
        self.pointer.draw(&pointer, &self.media.textures, targets)
    }

    /// Updates the pending minimap description for GPU upload (R3.8).
    pub fn update_minimap(&mut self, desc: minimap::MinimapDesc) {
        if let Some(frame) = self.frame.as_mut() {
            frame.minimap = Some(desc);
        }
    }

    /// Uploads a [`minimap::MinimapDesc`] for the next submit (returns `true` if uploaded).
    pub fn upload_minimap(&mut self, desc: &minimap::MinimapDesc, targets: &FrameTargets<'_>) -> bool {
        self.minimap.upload(desc, targets.device, targets.queue, targets.commands)
    }

    /// Clean read/texture-view seam for the persistent GPU minimap texture (R3.8; ready for `hud.rs`'s
    /// `MinimapSource::GpuTexture`).
    pub fn minimap(&self) -> &minimap::MinimapGpu {
        &self.minimap
    }

    /// Updates one of the two in-world bar rhombus slots (`BarSlot::Fill` or `BarSlot::Back`), preserving whichever
    /// field is `None`.
    pub fn set_bar_slot(
        &mut self,
        slot: world2d::BarSlot,
        rect: Option<frame::Rect>,
        colors: Option<[frame::Rgba; 4]>,
    ) {
        let entry = &mut self.bar_slots[slot.index()];
        if let Some(r) = rect {
            entry.0 = r;
        }
        if let Some(c) = colors {
            entry.1 = c;
        }
    }

    /// Pushes `slot` (`BarSlot::Fill` or `BarSlot::Back`) into the current frame's `world2d` draw list.
    pub fn push_bar_slot(&mut self, slot: world2d::BarSlot) {
        let (rect, colors) = self.bar_slots[slot.index()];
        if let Some(frame) = self.frame.as_mut() {
            frame.world2d.push_bar_rhombus(rect, colors);
        }
    }

    /// Starts or stops recording scene draws into `target` (ignored when no frame is open).
    pub fn set_recording(&mut self, target: RecordTarget) {
        self.recording = if self.frame.is_some() { target } else { RecordTarget::None };
    }

    /// Which pass is currently recording draws for the wgpu renderer.
    pub fn recording(&self) -> RecordTarget {
        self.recording
    }

    /// The models' meshes.
    #[cfg(test)]
    pub(crate) fn meshes(&mut self) -> &mut models::MeshTable {
        &mut self.meshes
    }

    /// The terrain's lights (the classic `Light` gathered them now).
    pub fn set_terrain_lights(&mut self, lights: terrain::TerrainLights) {
        self.terrain_lights = lights;
    }

    /// The water's ripple and clock (`TransformToCamera` moved the terrain now).
    pub fn set_terrain_ripple(&mut self, ripple: (terrain::Ripple, f32)) {
        self.terrain_ripple = ripple;
    }

    /// The water's ripple and clock as last set.
    pub fn terrain_ripple(&self) -> (terrain::Ripple, f32) {
        self.terrain_ripple
    }

    /// The terrain's lights as last set.
    pub fn terrain_lights(&self) -> &terrain::TerrainLights {
        &self.terrain_lights
    }

    /// The scene's light slots.
    pub fn scene_lights(&self) -> &lights::SceneLights {
        &self.scene_lights
    }

    /// The scene's light slots, to add, update or remove lights.
    pub fn scene_lights_mut(&mut self) -> &mut lights::SceneLights {
        &mut self.scene_lights
    }

    /// What the 3D scene keeps between frames.
    pub fn game_scene(&self) -> &crate::gfx::game_scene::GameScene {
        &self.game_scene
    }

    pub fn game_scene_mut(&mut self) -> &mut crate::gfx::game_scene::GameScene {
        &mut self.game_scene
    }

    /// The 3D scene's draw state.
    pub fn scene_state(&self) -> &scene_state::SceneState {
        &self.scene_state
    }

    /// The 3D scene's draw state, to set.
    pub fn scene_state_mut(&mut self) -> &mut scene_state::SceneState {
        &mut self.scene_state
    }

    pub fn effect_batches_mut(&mut self) -> &mut crate::gfx::effect_batch::Batches {
        &mut self.effect_batches
    }

    /// The state a 3D draw recorded now is drawn in (the scene's draw state, lit by the scene's lights).
    pub fn model_state(&self) -> models::ModelState {
        self.scene_state.model_state(&self.scene_lights)
    }

    /// The terrain's lights from the scene's draw state and lights (`Light(mesh)`), none with no visible tile row.
    pub fn gather_terrain_lights(&self, visible_rows: usize) -> Option<terrain::TerrainLights> {
        self.scene_state.terrain_lights(&self.scene_lights, visible_rows)
    }

    /// The chunks of the map's points under `view` to upload this frame (new or changed since uploaded).
    pub fn terrain_chunks(
        &mut self,
        points: &impl terrain::TerrainPoints,
        view: terrain::PointRect,
    ) -> Vec<terrain::ChunkUpload> {
        if !self.terrain.holds(points.size()) {
            // the points texture is made again for this grid: every chunk goes up again
            self.points.clear();
        }
        self.points.refresh(points, &self.terrain_lights, view)
    }

    /// The corners of the plan's terrain polygons and their draws (the last frame's while nothing changed).
    pub fn terrain_corners(
        &mut self,
        plan: &Arc<terrain_visible::VisiblePlan>,
        order: &[(Option<textures::TextureId>, u32)],
        window: &terrain::WindowUpload,
    ) -> (Arc<Vec<terrain::TerrainCorner>>, Vec<terrain::MaterialDraw>) {
        self.terrain_corners.refresh(plan, order, window)
    }

    /// The plan's water over the frame's terrain, if it has one: [`water::water_draw`].
    pub fn place_water(
        &mut self,
        plan: &Arc<terrain_visible::VisiblePlan>,
        textures: &[Option<textures::TextureId>],
        color: [f32; 3],
    ) {
        if let Some(t) = self.frame.as_mut().and_then(|f| f.terrain.as_mut()) {
            t.water = water::water_draw(&mut self.water_corners, plan, textures, &t.window, color);
        }
    }

    /// The decoded texture the ground is drawn with where a map has `texture`, as a `cliff` (16-bit texels) or not:
    /// found by `find` (by its file's name) once. What an id was loaded from never changes, and a decoded texture found
    /// by name stays as long as the session.
    pub fn ground_texture(
        &mut self,
        texture: Option<AnimatedTextureId>,
        cliff: bool,
        find: impl FnOnce(&Renderer) -> Option<textures::TextureId>,
    ) -> Option<textures::TextureId> {
        let key = (texture?, cliff);
        if let Some(&found) = self.ground_textures.get(&key) {
            return Some(found);
        }
        let found = find(self)?;
        self.ground_textures.insert(key, found);
        Some(found)
    }

    /// The map is gone: what was kept of its ground is dropped.
    pub fn forget_ground(&mut self) {
        self.points.clear();
        self.terrain_corners = Default::default();
        self.water_corners = Default::default();
        self.ground_textures.clear();
        self.terrain.release();
    }

    /// The renderer's textures and the textures materials hold, shared with the game's loaders.
    pub fn texture_library(&self) -> &std::sync::Arc<textures::TextureLibrary> {
        &self.media.textures
    }

    /// Draws the frame's diagnostic quads now (tests; R3's 2D pass takes them over).
    pub fn draw_quads(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_ref() else { return 0 };
        let draws = self.quads.draw(frame, targets);
        self.current.draws += draws;
        draws
    }

    /// The frame's render passes and queue submits, for the stats line.
    pub fn count_gpu(&mut self, counts: commands::GpuCounts) {
        self.current.gpu = counts;
    }

    /// The frame ends: its counts added to the totals; a stats line when one is due.
    pub fn end_frame(&mut self) -> Option<String> {
        if let Some(t) = self.frame.as_ref().and_then(|f| f.terrain.as_ref()) {
            if !self.terrain_drawn {
                self.points.forget(&t.chunks);
            }
        }
        self.frame = None;
        self.recording = RecordTarget::None;
        self.total.add(&self.current);
        self.current = FrameStats::default();
        (self.stats_every > 0 && self.total.frames >= self.stats_every).then(|| {
            let line = self.total.line(Pass::PORTED);
            self.total = FrameStats::default();
            line
        })
    }

    /// The frame's size in game pixels at the last pass drawn.
    pub fn last_size(&self) -> (u32, u32) {
        self.last_size
    }

    /// The counts since the last stats line.
    pub fn totals(&self) -> FrameStats {
        self.total
    }
}

//! The new renderer (docs/progress/renderer-simplification-plan.md R2): one wgpu renderer in place of the Graphics
//! Engine -> DX7 -> GX stack, built beside it and switched by `render.engine: classic | wgpu` (config.yaml).
//!
//! - [`Renderer`] holds the engine, the frame's plan ([`plan`]: which pass is drawn by which path), the passes'
//!   GPU objects and the stats. It lives with GX's device (`gx::ffi::with_renderer`) until GX is deleted (R4).
//! - [`frame::FrameDesc`] is what one frame draws, built on the CPU and tested with no device: typed lists, one per
//!   pass, no render states.
//! - [`targets::FrameTargets`] are the frame's colour and depth targets on the device. Until R4 they are GX's back
//!   buffer and z buffer, handed over between GX's submissions, so a pass not yet ported keeps drawing through the
//!   classic path into the same targets and the game stays playable at every step.
//! - Each pass has its own pipelines and WGSL and the few states it needs ([`quad::QuadPass`] is the template).
//!   Ported (R3): [`sky`] (the dome or the star boxes, the clouds), [`terrain`] (the map's points in chunks, the fog
//!   of war as a texture, the visible plan's polygons; the pass in [`terrain_pass`]), [`water`] (the plan's water
//!   polygons over the terrain's window: the wave and the fog of war; drawn by the terrain pass's water draw).
//! - [`textures`]: the passes' textures, decoded from the game's PNGs once, uploaded at first use, by name and id.
//! - [`ids`]: typed ids into the renderer's tables (textures, meshes, chunks), never addresses.
//! - [`capture`]: the read-back the capture hook and the pixel tests use. The iced overlay is drawn through the
//!   renderer (`gx::ffi::draw_overlay` until R4).

pub mod capture;
pub mod effect_pass;
pub mod effects;
pub mod engine;
pub mod frame;
pub mod gltf_mesh;
pub mod ids;
pub mod minimap;
pub mod model_pass;
pub mod model_store;
pub mod models;
pub mod plan;
pub mod pointer;
pub mod quad;
pub mod shadows;
pub mod sky;
pub mod stats;
pub mod targets;
pub mod terrain;
pub mod terrain_pass;
pub mod textures;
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

pub use engine::Engine;
pub use frame::FrameDesc;
pub use plan::{FramePlan, Pass, Path};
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

/// The renderer: the engine, the frame being built, the passes' GPU objects, the counters.
#[derive(Default)]
pub struct Renderer {
    engine: Engine,
    plan: FramePlan,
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
    /// the terrain's lights as the classic `Light` last gathered them (kept between frames, as its lit colours)
    terrain_lights: terrain::TerrainLights,
    /// the water's ripple and clock as `TransformToCamera` last left them
    terrain_ripple: (terrain::Ripple, f32),
    /// whether the frame's terrain reached the device (else its chunks are uploaded again later)
    terrain_drawn: bool,
    textures: textures::Textures,
    /// the models' meshes (uploaded once), model descriptions, and their pass
    meshes: models::MeshTable,
    model_store: model_store::ModelStore,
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
    /// which scene is currently recording draws for the new renderer (between its begin and flush)
    recording: RecordTarget,
    /// the frame's size in game pixels at the last pass (the next frame's until a pass says otherwise)
    last_size: (u32, u32),
}

impl Default for FramePlan {
    fn default() -> Self {
        FramePlan::for_engine(Engine::Wgpu)
    }
}

impl Renderer {
    pub fn new(engine: Engine) -> Renderer {
        Renderer { engine, plan: FramePlan::for_engine(engine), ..Renderer::default() }
    }

    pub fn engine(&self) -> Engine {
        self.engine
    }

    /// Drops every cached CPU and GPU mesh and model description (called between games so old meshes do not accumulate).
    pub fn clear_meshes(&mut self) {
        self.meshes.clear();
        self.model_store.clear();
        self.models.clear_meshes();
    }

    /// Inserts a renderer-owned [`gltf_mesh::LoadedModel`] into [`model_store::ModelStore`].
    pub fn register_model(&mut self, model: gltf_mesh::LoadedModel) -> model_store::ModelId {
        self.model_store.insert(model)
    }

    /// Registers or replaces a static [`gltf_mesh::LoadedModel`] under an opaque external handle key.
    pub fn register_model_handle(&mut self, handle: u64, model: gltf_mesh::LoadedModel) -> model_store::ModelId {
        self.model_store.register_handle(handle, model)
    }

    /// Registers or replaces a dynamic/procedural [`gltf_mesh::LoadedModel`] under an opaque external handle key.
    pub fn register_dynamic_model_handle(
        &mut self,
        handle: u64,
        model: gltf_mesh::LoadedModel,
    ) -> model_store::ModelId {
        self.model_store.register_dynamic_handle(handle, model)
    }

    /// Returns the cached [`model_store::ModelId`] for `handle` when its hierarchy's [`models::MeshKey`]s still match
    /// `keys`; otherwise invokes `build` with `&mut MeshTable` so missing meshes are extracted lazily and the updated
    /// dynamic [`gltf_mesh::LoadedModel`] is registered under `handle`.
    pub fn sync_dynamic_model_handle(
        &mut self,
        handle: u64,
        keys: &[models::MeshKey],
        build: impl FnOnce(&mut models::MeshTable) -> Option<gltf_mesh::LoadedModel>,
    ) -> Option<model_store::ModelId> {
        if let Some(id) = self.model_store.id_matching_keys(handle, keys) {
            return Some(id);
        }
        let loaded = build(&mut self.meshes)?;
        Some(self.model_store.register_dynamic_handle(handle, loaded))
    }

    /// Loads a decoded [`crate::ge::model_store::CemModel`] into [`models::MeshTable`] and registers its hierarchy in
    /// [`model_store::ModelStore`] under `handle`.
    pub fn register_cem_model(
        &mut self,
        handle: u64,
        model: &crate::ge::model_store::CemModel,
        shared: &[(u32, i32)],
    ) -> Option<model_store::ModelId> {
        let loaded = self.meshes.load_cem_model(model, shared)?;
        Some(self.model_store.register_handle(handle, loaded))
    }

    /// Unregisters the [`gltf_mesh::LoadedModel`] associated with `handle`.
    pub fn unregister_model_handle(&mut self, handle: u64) -> bool {
        self.model_store.unregister_handle(handle)
    }

    /// Looks up the [`model_store::ModelId`] registered for `handle`.
    pub fn model_by_handle(&self, handle: u64) -> Option<model_store::ModelId> {
        self.model_store.id_by_handle(handle)
    }

    /// Read-only access to the renderer-owned [`model_store::ModelStore`].
    pub fn model_store(&self) -> &model_store::ModelStore {
        &self.model_store
    }

    /// Mutable access to the renderer-owned [`model_store::ModelStore`].
    pub fn model_store_mut(&mut self) -> &mut model_store::ModelStore {
        &mut self.model_store
    }

    /// Walks `model` directly from [`model_store::ModelStore`] and records its pieces into the current frame's
    /// `Pass::Models` draw list.
    pub fn record_model(
        &mut self,
        model: model_store::ModelId,
        draw: &model_store::NodeDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        self.record_model_for(RecordTarget::Models, model, draw, view, detail, state)
    }

    /// Walks `model` directly from [`model_store::ModelStore`] and records its pieces into the current frame's
    /// `Pass::Shadows` draw list.
    pub fn record_shadow(
        &mut self,
        model: model_store::ModelId,
        draw: &model_store::NodeDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        self.record_model_for(RecordTarget::Shadows, model, draw, view, detail, state)
    }

    /// Walks `model` directly from [`model_store::ModelStore`] and records its pieces into `target` (`Models`,
    /// `Shadows`, or `Effects`).
    pub fn record_model_for(
        &mut self,
        target: RecordTarget,
        model: model_store::ModelId,
        draw: &model_store::NodeDrawState,
        view: &model_store::ModelView,
        detail: f32,
        state: models::ModelState,
    ) -> usize {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let dest = match target {
            RecordTarget::Shadows => &mut frame.shadows.draws,
            RecordTarget::Models => &mut frame.models,
            RecordTarget::Effects => &mut frame.effects.models,
            RecordTarget::None => return 0,
        };
        let start = dest.pieces.len();
        let count = self.model_store.record_model(model, draw, view, detail, state, &self.meshes, dest).unwrap_or(0);
        let end = dest.pieces.len();
        if target == RecordTarget::Effects && end > start {
            frame.effects.record_models(start, end);
        }
        count
    }

    /// Loads a decoded glTF [`crate::ge::model_store::CemModel`] hierarchy straight into [`models::MeshTable`].
    pub fn load_cem_model(
        &mut self,
        model: &crate::ge::model_store::CemModel,
        shared: &[(u32, i32)],
    ) -> Option<gltf_mesh::LoadedModel> {
        self.meshes.load_cem_model(model, shared)
    }

    /// Preloads a decoded glTF model straight into [`models::MeshTable`].
    pub fn preload_cem_model(
        &mut self,
        model: &crate::ge::model_store::CemModel,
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

    /// The engine switched (the settings read): the plan follows it from the next frame.
    pub fn set_engine(&mut self, engine: Engine) {
        self.engine = engine;
        self.plan = FramePlan::for_engine(engine);
    }

    pub fn plan(&self) -> &FramePlan {
        &self.plan
    }

    /// Whether the classic path draws `pass` this frame (the classic render objects ask before drawing).
    pub fn classic(&self, pass: Pass) -> bool {
        self.plan.classic(pass)
    }

    /// `EE_RENDER_STATS=<n>`: a stats line every n frames.
    pub fn set_stats_every(&mut self, frames: u64) {
        self.stats_every = frames;
    }

    /// A frame begins: its description, empty, at `size` game pixels.
    pub fn begin_frame(&mut self, size: (u32, u32)) -> &mut FrameDesc {
        self.current = FrameStats { frames: 1, ..FrameStats::default() };
        self.terrain_drawn = false;
        self.frame.insert(FrameDesc::new(size, self.plan.clone()))
    }

    /// The frame being built (None outside `begin_frame`..`end_frame`).
    pub fn frame_mut(&mut self) -> Option<&mut FrameDesc> {
        self.frame.as_mut()
    }

    /// `pass` at its place in the frame: drawn into `targets` when the new renderer draws it (true), else counted
    /// as the classic path's (false: the caller draws it the old way).
    pub fn run_pass(&mut self, pass: Pass, targets: Option<&FrameTargets<'_>>) -> bool {
        if self.plan.classic(pass) {
            self.current.classic_passes += 1;
            return false;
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
            Pass::Sky => frame.sky.as_ref().map_or(0, |sky| self.sky.draw(sky, &mut self.textures, targets)),
            Pass::Terrain => {
                let Some(t) = frame.terrain.as_ref() else { return 0 };
                self.terrain_drawn = true;
                self.terrain.draw(t, &mut self.textures, targets)
            }
            Pass::Water => {
                frame.terrain.as_ref().map_or(0, |t| self.terrain.draw_water(t, &mut self.textures, targets))
            }
            _ => 0,
        }
    }

    /// The ground shadows recorded since the last flush drawn, and forgotten (the camera kept for the next).
    fn draw_shadows(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let sampler = frame.shadows.sampler;
        let draws = frame.shadows.take_draws();
        self.models.draw(&draws, sampler, &mut self.meshes, &mut self.textures, targets)
    }

    /// The effects recorded since the last flush drawn in submission order (quad batches + 3D effect models), and
    /// forgotten (the camera kept for the next).
    fn draw_effects(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        if frame.effects.is_empty() {
            return 0;
        }
        let draws = frame.effects.take_draws();
        let mut calls = 0u64;
        let mut i = 0;
        while i < draws.ops.len() {
            match &draws.ops[i] {
                effects::EffectOp::Quads(_) => {
                    let mut batch_indices = Vec::new();
                    while let Some(effects::EffectOp::Quads(idx)) = draws.ops.get(i) {
                        batch_indices.push(*idx);
                        i += 1;
                    }
                    calls += self.effects.draw_batches(&draws, &batch_indices, &mut self.textures, targets);
                }
                effects::EffectOp::Models(range) => {
                    calls += self.models.draw_range(
                        &draws.models,
                        range.clone(),
                        draws.sampler,
                        &mut self.meshes,
                        &mut self.textures,
                        targets,
                    );
                    i += 1;
                }
            }
        }
        calls
    }

    /// The models recorded since the last flush drawn, and forgotten (the camera kept for the next).
    fn draw_models(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        let draws = std::mem::take(&mut frame.models);
        let sampler = frame.model_sampler;
        let calls = self.models.draw(&draws, sampler, &mut self.meshes, &mut self.textures, targets);
        if let Some(frame) = self.frame.as_mut() {
            frame.models = models::ModelDraws { pieces: Vec::new(), states: Vec::new(), ..draws };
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
        self.world2d.draw(&draws, &mut self.textures, targets)
    }

    /// The pointer sprite drawn last over the frame (also uploads any pending minimap update while we have the device).
    fn draw_pointer(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_mut() else { return 0 };
        if let Some(desc) = frame.minimap.take() {
            self.minimap.upload(&desc, targets.device, targets.queue);
        }
        let Some(pointer) = frame.pointer.take() else { return 0 };
        self.pointer.draw(&pointer, &mut self.textures, targets)
    }

    /// Updates the pending minimap description for GPU upload (R3.8).
    pub fn update_minimap(&mut self, desc: minimap::MinimapDesc) {
        if let Some(frame) = self.frame.as_mut() {
            frame.minimap = Some(desc);
        }
    }

    /// Uploads a [`minimap::MinimapDesc`] immediately on `device`/`queue` (returns `true` if uploaded).
    pub fn upload_minimap(&mut self, desc: &minimap::MinimapDesc, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        self.minimap.upload(desc, device, queue)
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

    /// Starts or stops recording classic draws into `target` (ignored when that pass is still classic or no frame is
    /// open).
    pub fn set_recording(&mut self, target: RecordTarget) {
        let pass = match target {
            RecordTarget::None => {
                self.recording = RecordTarget::None;
                return;
            }
            RecordTarget::Shadows => Pass::Shadows,
            RecordTarget::Models => Pass::Models,
            RecordTarget::Effects => Pass::Effects,
        };
        self.recording = if !self.plan.classic(pass) && self.frame.is_some() { target } else { RecordTarget::None };
    }

    /// Which pass is currently recording draws for the new renderer.
    pub fn recording(&self) -> RecordTarget {
        self.recording
    }

    /// The units' scene records its models from now (true) or stops (false; then `Pass::Models` draws them).
    pub fn set_recording_models(&mut self, on: bool) {
        self.set_recording(if on { RecordTarget::Models } else { RecordTarget::None });
    }

    /// Whether the units' scene's model draws are recorded for the new renderer (else drawn the classic way).
    pub fn recording_models(&self) -> bool {
        self.recording == RecordTarget::Models
    }

    /// The models' meshes and textures, and the frame being built (a recording adds its pieces with both).
    pub fn models_parts(&mut self) -> (&mut models::MeshTable, &mut textures::Textures, Option<&mut FrameDesc>) {
        (&mut self.meshes, &mut self.textures, self.frame.as_mut())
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

    /// The renderer's textures (loaded by name by the frame's builders).
    pub fn textures_mut(&mut self) -> &mut textures::Textures {
        &mut self.textures
    }

    /// Draws the frame's diagnostic quads now (tests; R3's 2D pass takes them over).
    pub fn draw_quads(&mut self, targets: &FrameTargets<'_>) -> u64 {
        let Some(frame) = self.frame.as_ref() else { return 0 };
        let draws = self.quads.draw(frame, targets);
        self.current.draws += draws;
        draws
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

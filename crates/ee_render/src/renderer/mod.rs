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
pub mod engine;
pub mod frame;
pub mod ids;
pub mod model_pass;
pub mod models;
pub mod plan;
pub mod quad;
pub mod sky;
pub mod stats;
pub mod targets;
pub mod terrain;
pub mod terrain_pass;
pub mod textures;
pub mod water;

#[cfg(test)]
mod model_tests;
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

pub use engine::Engine;
pub use frame::FrameDesc;
pub use plan::{FramePlan, Pass, Path};
pub use stats::FrameStats;
pub use targets::FrameTargets;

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
    /// the models' meshes (uploaded once) and their pass
    meshes: models::MeshTable,
    models: model_pass::ModelPass,
    /// the units' scene is recording its models for the new renderer (between its begin and flush)
    recording_models: bool,
    /// the frame's size in game pixels at the last pass (the next frame's until a pass says otherwise)
    last_size: (u32, u32),
}

impl Default for FramePlan {
    fn default() -> Self {
        FramePlan::for_engine(Engine::Classic)
    }
}

impl Renderer {
    pub fn new(engine: Engine) -> Renderer {
        Renderer { engine, plan: FramePlan::for_engine(engine), ..Renderer::default() }
    }

    pub fn engine(&self) -> Engine {
        self.engine
    }

    /// Drops every cached CPU and GPU mesh (called between games so old meshes do not accumulate).
    pub fn clear_meshes(&mut self) {
        self.meshes.clear();
        self.models.clear_meshes();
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
        if pass == Pass::Models {
            return self.draw_models(targets);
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

    /// The units' scene records its models from now (true) or stops (false; then `Pass::Models` draws them).
    pub fn set_recording_models(&mut self, on: bool) {
        self.recording_models = on && !self.plan.classic(Pass::Models) && self.frame.is_some();
    }

    /// Whether the units' scene's model draws are recorded for the new renderer (else drawn the classic way).
    pub fn recording_models(&self) -> bool {
        self.recording_models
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
        self.recording_models = false;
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

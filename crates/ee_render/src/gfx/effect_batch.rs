//! The effects' two quad batches and shared plane models (`src/Empire Earth/Graphics Thread/EEEffect.cpp`,
//! 0x10269c..0x103f64): the camera batch (0x4e8db8: `AddGlowSprite`'s additive, camera-facing quads) and the ground
//! batch (0x4e8da8: `AddGroundSprite`, `AddGroundQuad`, `AddBlendedSprite`, `AddGroundStrip`), each a texture, the
//! smallest alpha reference of its quads and a vertex count, drawn in one call per 0x800 vertices; `GetEffectFogFactor`;
//! the plane models (`CreateHorizontalPlaneModel` 0x10281f, `CreateStandingPlaneModel` 0x102b1c, their releases).
//! The batches' vertices are kept here as the renderer's effect vertices (R4.5b step 3: no GE vertex arrays): the
//! game's raster table stores a quad's four ([`store_quad`]) and hands a flushed batch's to the renderer
//! ([`with_vertices`]).
//!
//! Drawn only (the renderer's thread): nothing here is simulation state.

use crate::gestate::{BlendFactor, CullMode, ZBufferMode};
use std::sync::Mutex;

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::geval::vertarr::{pack_argb, unit_to_byte};
use crate::gfx::draw_list::{DrawList, GroundQuad, GroundStrip, Sprite, SpriteKind};
use crate::gfx::effects::{self, EeGfxEffectFog, EeGfxEffectQuad, EeGfxTexCoord};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::raster::System;
use crate::gfx::raster::{BuiltSlot, EeGfxModel, EeGfxRaster, EeGfxTexture};
use crate::renderer::built_models::ModelCounts;
use crate::renderer::effects::{EffectBatchKind, EffectVertex};
use crate::renderer::scene_state::SceneState;

/// A batch's vertices (0x200 quads: its polygon array holds two triangles a quad).
pub const EE_GFX_BATCH_VERTICES: u32 = 0x800;

/// `SetShadingColorSource(1)`.
const SHADING_VERTEX: u32 = 1;

/// One batch's state (the original's static: zero until the first `begin`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Batch {
    /// the batch's texture (the renderer's: the batches keep no reference)
    texture: EeGfxTexture,
    alpha_ref: f32,
    count: u32,
}

const EMPTY: Batch = Batch { texture: EeGfxTexture::NONE, alpha_ref: 0.0, count: 0 };

/// Both batches: their state and their vertices (the original's coloured vertex arrays, 0x800 vertices each).
struct Batches {
    state: [Batch; 2],
    vertices: [Vec<EffectVertex>; 2],
}

static BATCHES: Mutex<Batches> = Mutex::new(Batches { state: [EMPTY; 2], vertices: [Vec::new(), Vec::new()] });

fn batches() -> std::sync::MutexGuard<'static, Batches> {
    BATCHES.lock().unwrap_or_else(|e| e.into_inner())
}

fn get(kind: EffectBatchKind) -> Batch {
    batches().state[slot(kind)]
}

fn with(kind: EffectBatchKind, f: impl FnOnce(&mut Batch)) {
    f(&mut batches().state[slot(kind)])
}

/// A quad's four vertices as a batch's coloured vertex array stored them (`SetVertex(color, point, normal,
/// coordinate, opacity, index)`: the colour and that corner's opacity packed into one ARGB word, each times 255
/// rounded to even; the normal unused by the batches' prelit and white-lit draws).
pub fn quad_vertices(q: &EeGfxEffectQuad) -> [EffectVertex; 4] {
    let rgb = [q.color.red, q.color.green, q.color.blue].map(unit_to_byte);
    std::array::from_fn(|i| EffectVertex {
        position: [q.points[i].x, q.points[i].y, q.points[i].z],
        color: pack_argb(rgb, unit_to_byte(q.opacities[i])),
        uv: [q.coords[i].u, q.coords[i].v],
    })
}

/// A batch's place in [`Batches`]' arrays and its number in the original (`EE_GFX_BATCH_CAMERA` 0,
/// `EE_GFX_BATCH_GROUND` 1).
fn slot(kind: EffectBatchKind) -> usize {
    match kind {
        EffectBatchKind::CameraAdditive => 0,
        EffectBatchKind::GroundBlended => 1,
    }
}

/// The raster table's `batch_quad` in the game: `quad`'s four vertices into the batch from `index` on.
pub fn store_quad(kind: EffectBatchKind, quad: &EeGfxEffectQuad, index: u32) {
    let mut b = batches();
    let vertices = &mut b.vertices[slot(kind)];
    let at = index as usize;
    if vertices.len() < at + 4 {
        vertices.resize(at + 4, EffectVertex::default());
    }
    vertices[at..at + 4].copy_from_slice(&quad_vertices(quad));
}

/// `f` on the batch's first `count` vertices (fewer when it holds fewer), the batches unlocked meanwhile.
pub fn with_vertices<R>(kind: EffectBatchKind, count: u32, f: impl FnOnce(&[EffectVertex]) -> R) -> R {
    let vertices = std::mem::take(&mut batches().vertices[slot(kind)]);
    let result = f(&vertices[..(count as usize).min(vertices.len())]);
    batches().vertices[slot(kind)] = vertices;
    result
}

/// The batches' vertices freed (the original deleted its arrays with the graphics).
pub fn release_vertices() {
    batches().vertices = [Vec::new(), Vec::new()];
}

/// The batches in the original's order: the camera batch, the ground batch.
const BOTH: [EffectBatchKind; 2] = [EffectBatchKind::CameraAdditive, EffectBatchKind::GroundBlended];

/// `BeginEffectBatches` (0x102724): both batches empty with `texture`. (The original referenced the GE texture for
/// each batch and `EndEffectBatches` dropped both: the renderer's texture needs neither.)
pub fn begin(texture: EeGfxTexture) {
    for kind in BOTH {
        with(kind, |b| b.texture = texture);
    }
    for kind in BOTH {
        with(kind, |b| b.count = 0);
    }
    for kind in BOTH {
        with(kind, |b| b.alpha_ref = 1.0);
    }
}

/// Where the batch recorder's quads, draws and lighting set-ups go, and whose camera it reads.
enum Target<'a> {
    /// The renderer's: a quad stored in its batch's vertices ([`store_quad`]), a flushed batch handed to the raster
    /// table's `batch_draw`, the lighting set-ups and the camera the table's.
    Live { table: &'a EeGfxRaster, system: &'a mut System },
    /// The tests' log: a line for each state change, lighting set-up, quad and draw; the log's camera (yaw 0.25,
    /// pitch 0, the identity inverse) and its own scene state.
    #[cfg(test)]
    Log(&'a mut Vec<String>, Box<SceneState>),
}

/// The effect batches' recorder: a draw list's sprites, ground quads and strips turned into batch quads, a full or
/// ended batch drawn with its states, over the 3D scene's draw state (the renderer's, in the system the replay holds)
/// as replay left it.
pub struct BatchRecorder<'a> {
    target: Target<'a>,
}

impl<'a> BatchRecorder<'a> {
    /// The renderer's recorder over the raster table, in the graphics system the caller holds.
    pub fn new(table: &'a EeGfxRaster, system: &'a mut System) -> BatchRecorder<'a> {
        BatchRecorder { target: Target::Live { table, system } }
    }

    /// The tests' recorder: its lines into `lines`, over the scene state `scene`.
    #[cfg(test)]
    pub(crate) fn log(lines: &'a mut Vec<String>, scene: SceneState) -> BatchRecorder<'a> {
        BatchRecorder { target: Target::Log(lines, Box::new(scene)) }
    }

    /// `f` on the 3D scene's draw state: the renderer's, or the test log's own.
    fn scene<R>(&mut self, f: impl FnOnce(&mut SceneState) -> R) -> R {
        match &mut self.target {
            Target::Live { system, .. } => f(system.renderer().scene_state_mut()),
            #[cfg(test)]
            Target::Log(_, state) => f(state),
        }
    }

    /// A state change's log line (the tests'; nothing in the game).
    fn line(&mut self, line: impl FnOnce() -> String) {
        #[cfg(test)]
        if let Target::Log(lines, _) = &mut self.target {
            lines.push(line());
        }
        #[cfg(not(test))]
        let _ = line;
    }

    fn set_culling(&mut self, mode: CullMode) {
        self.scene(|s| s.culling = mode);
        self.line(|| format!("culling {}", mode as u32));
    }
    fn set_fog(&mut self, state: u32) {
        self.scene(|s| s.fog_state = state);
        self.line(|| format!("fog {state}"));
    }
    fn set_alpha_ref(&mut self, value: f32) {
        self.scene(|s| s.alpha_ref = value);
        self.line(|| format!("alpharef {value}"));
    }
    fn set_zbuffer(&mut self, mode: ZBufferMode) {
        self.scene(|s| s.z_buffer = mode);
        self.line(|| format!("zbuffer {}", mode as u32));
    }
    fn set_shading_source(&mut self, source: u32) {
        self.scene(|s| s.shading_color_source = source);
        self.line(|| format!("shading {source}"));
    }
    fn set_blending(&mut self, source: BlendFactor, destination: BlendFactor) {
        self.scene(|s| s.blending = (source, destination));
        self.line(|| format!("blend {} {}", source as u32, destination as u32));
    }
    fn lighting(&mut self, kind: EeGfxLighting) {
        match &mut self.target {
            Target::Live { table, system } => (table.lighting)(system, kind),
            #[cfg(test)]
            Target::Log(lines, _) => lines.push(format!("lighting {kind:?}")),
        }
    }
    /// The camera's yaw and pitch (the camera-facing sprites').
    fn yaw_pitch(&mut self) -> (f32, f32) {
        match &mut self.target {
            Target::Live { system, .. } => {
                let camera = system.renderer().scene_state().camera;
                (camera.yaw, camera.pitch)
            }
            #[cfg(test)]
            Target::Log(..) => (0.25, 0.0),
        }
    }
    fn camera_inverse(&mut self) -> GeTransformation {
        match &mut self.target {
            Target::Live { table, system } => (table.camera_inverse)(system.renderer().media()),
            #[cfg(test)]
            Target::Log(..) => GeTransformation::IDENTITY,
        }
    }
    /// `quad`'s four vertices into batch `kind` from `index` on.
    fn batch_quad(&mut self, kind: EffectBatchKind, quad: &EeGfxEffectQuad, index: u32) {
        match &mut self.target {
            Target::Live { .. } => store_quad(kind, quad, index),
            #[cfg(test)]
            Target::Log(lines, _) => lines.push(format!("batch quad {} {index}", slot(kind))),
        }
    }
    /// Batch `kind`'s first `count` vertices drawn in `texture`.
    fn batch_draw(&mut self, kind: EffectBatchKind, count: u32, texture: EeGfxTexture) {
        match &mut self.target {
            Target::Live { table, system } => {
                with_vertices(kind, count, |vertices| (table.batch_draw)(system, kind, vertices, texture));
            }
            #[cfg(test)]
            Target::Log(lines, _) => lines.push(format!("batch draw {} {count} {}", slot(kind), texture.log_value())),
        }
    }

    /// `FlushEffectBatch` (0x103db7, the camera batch: additive, no fog, no culling, z test only, white light) and
    /// `FlushEffectGroundBatch` (0x103ea6: alpha-blended, prelit), each then empty.
    pub fn flush(&mut self, kind: EffectBatchKind) {
        let b = get(kind);
        let culling = self.scene(|s| s.culling);
        self.set_culling(CullMode::None);
        let camera = kind == EffectBatchKind::CameraAdditive;
        let fog = if camera {
            let fog = self.scene(|s| s.fog_state);
            self.set_fog(0);
            fog
        } else {
            0
        };
        self.set_alpha_ref(b.alpha_ref);
        self.set_zbuffer(ZBufferMode::TestOnly);
        self.set_shading_source(SHADING_VERTEX);
        if camera {
            self.set_blending(BlendFactor::One, BlendFactor::One);
            self.lighting(EeGfxLighting::White);
        } else {
            self.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            self.lighting(EeGfxLighting::Prelit);
        }
        self.batch_draw(kind, b.count, b.texture);
        if camera {
            self.set_fog(fog);
        }
        self.set_culling(culling);
        with(kind, |b| {
            b.count = 0;
            b.alpha_ref = 1.0;
        });
    }

    /// `FlushEffectBatches` (0x103f64): what the ground batch and then the camera batch still hold.
    pub fn flush_all(&mut self) {
        for kind in [EffectBatchKind::GroundBlended, EffectBatchKind::CameraAdditive] {
            if get(kind).count != 0 {
                self.flush(kind);
            }
        }
    }

    /// One quad into a batch: drawn first when full, its alpha reference kept when smaller, its four vertices set.
    fn add(&mut self, kind: EffectBatchKind, alpha_ref: f32, quad: impl FnOnce(&mut Self) -> EeGfxEffectQuad) {
        let mut index = get(kind).count;
        if index == EE_GFX_BATCH_VERTICES {
            self.flush(kind);
            index = 0;
        }
        with(kind, |b| {
            if alpha_ref < b.alpha_ref {
                b.alpha_ref = alpha_ref;
            }
        });
        let quad = quad(self);
        self.batch_quad(kind, &quad, index);
        with(kind, |b| b.count += 4);
    }

    /// `GetEffectFogFactor` (0x1030c8) under the scene's fog state `fog`: its attributes read only when linear.
    fn fog_factor(&mut self, point: &Ge3DPoint, fog: u32) -> f32 {
        let mut state = EeGfxEffectFog { state: 0, start: 0.0, end: 0.0, scale: 0.0 };
        if fog == 1 {
            let a = self.scene(|s| s.fog);
            state = EeGfxEffectFog { state: 1, start: a.start, end: a.end, scale: a.scale };
        }
        let inverse: GeTransformation = self.camera_inverse();
        effects::fog_factor(*point, &state, &inverse)
    }

    /// `AddGlowSprite` (0x10317d), `AddGroundSprite` (0x1033f1) and `AddBlendedSprite` (0x10387b): a list's sprite by
    /// its kind.
    pub fn sprite(&mut self, s: &Sprite) {
        let p = s.position;
        let Sprite { color, rotation, size, alpha, brightness, alpha_ref, .. } = *s;
        match s.kind {
            SpriteKind::Glow => {
                let state = self.scene(|s| s.fog_state);
                let fog = self.fog_factor(&p, state);
                self.add(EffectBatchKind::CameraAdditive, alpha_ref, |x| {
                    let (yaw, pitch) = x.yaw_pitch();
                    effects::glow_sprite(p, color, rotation, size, alpha, brightness, fog, yaw, pitch)
                });
            }
            SpriteKind::Ground => self.add(EffectBatchKind::GroundBlended, alpha_ref, |_| {
                effects::ground_sprite(p, color, rotation, size, [alpha; 4], brightness)
            }),
            SpriteKind::Blended => self.add(EffectBatchKind::GroundBlended, alpha_ref, |x| {
                let (yaw, pitch) = x.yaw_pitch();
                effects::blended_sprite(p, color, rotation, size, alpha, brightness, yaw, pitch)
            }),
        }
    }

    /// `AddGroundQuad` (0x103634): a ground quad with an opacity a corner.
    pub fn ground_quad(&mut self, q: &GroundQuad) {
        let q = *q;
        self.add(EffectBatchKind::GroundBlended, q.alpha_ref, |_| {
            effects::ground_sprite(q.center, q.color, q.yaw, q.size, q.heights, q.brightness)
        });
    }

    /// `AddGroundStrip` (0x103ac8): an upright strip between two points.
    pub fn ground_strip(&mut self, s: &GroundStrip) {
        let s = *s;
        let origin = EeGfxTexCoord { u: s.offset.0, v: s.offset.1 };
        let extent = EeGfxTexCoord { u: s.size.0, v: s.size.1 };
        self.add(EffectBatchKind::GroundBlended, s.alpha_ref, |_| {
            effects::ground_strip(s.from, s.to, s.width, s.color, origin, extent, s.alpha, s.brightness)
        });
    }
}

/// The shared plane models: [0] on the ground facing up (0x4e8df4), [1] standing facing -y (0x4e8df8, the 2D
/// effects' quad), each referenced.
static PLANES: [BuiltSlot; 2] = [BuiltSlot::new(), BuiltSlot::new()];

/// A shared plane model (none before `create_planes`).
pub fn plane_model(standing: bool) -> EeGfxModel {
    PLANES[standing as usize].get()
}

/// `CreatePlaneModels` (0x1030ab): the horizontal plane, then the standing one, each replacing (dereferencing) the
/// last: a model of two polygons and four vertices made, referenced, its mesh stored, material 0 over all of it, its
/// bounding volumes.
pub fn create_planes(x: &mut DrawList) {
    for standing in [false, true] {
        let old = PLANES[standing as usize].take();
        if !old.is_null() {
            x.model_dereference(old);
        }
        let model =
            x.create_model(ModelCounts { polygons: 2, vertices: 4, sub_models: 0 }, "EEEffect::sHorizontalPlane", 1);
        x.model_reference(model);
        let (vertices, triangles) = effects::plane_arrays(standing);
        x.store_mesh(model, &vertices, &triangles);
        x.material_ranges(model, 2, 4);
        x.model_bounds(model);
        PLANES[standing as usize].set(model);
    }
}

/// `ReleasePlaneModels` (0x104275): the horizontal plane, then the standing one, dereferenced.
pub fn release_planes(x: &mut DrawList) {
    for standing in [false, true] {
        let old = PLANES[standing as usize].take();
        if !old.is_null() {
            x.model_dereference(old);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effects::EeGfxColor;
    use crate::gfx::raster::{log_id, LogRaster};

    /// The batches and planes are the process's: one test at a time.
    static LOCK: Mutex<()> = Mutex::new(());

    const WHITE: EeGfxColor = EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 };

    /// The scene state as the log's answers (`x`'s fog, culling and fog attributes).
    fn scene_of(x: &LogRaster) -> SceneState {
        x.scene_reads().state
    }

    fn sprite(kind: SpriteKind, position: Ge3DPoint, alpha_ref: f32) -> Sprite {
        Sprite { kind, position, color: WHITE, rotation: 0.0, size: 1.0, alpha: 1.0, brightness: 1.0, alpha_ref }
    }

    #[test]
    fn a_full_batch_is_drawn_before_its_next_quad() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut calls = Vec::new();
        let mut x = BatchRecorder::log(&mut calls, scene_of(&LogRaster::default()));
        begin(EeGfxTexture::for_test(7));
        let p = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
        for i in 0..0x200 {
            x.sprite(&sprite(SpriteKind::Ground, p, if i == 5 { 0.25 } else { 0.5 }));
        }
        assert_eq!(get(EffectBatchKind::GroundBlended).count, 0x800);
        x.sprite(&sprite(SpriteKind::Blended, p, 0.75));
        assert_eq!(
            get(EffectBatchKind::GroundBlended),
            Batch { texture: EeGfxTexture::for_test(7), alpha_ref: 0.75, count: 4 }
        );
        x.flush_all();
        let draw = calls.iter().position(|c| c.starts_with("batch draw")).unwrap();
        assert_eq!(draw, 0x200 + 6, "drawn only when full: after its 0x200 quads and the flush's states");
        assert_eq!(calls[draw], "batch draw 1 2048 7");
        assert_eq!(calls[draw - 5], "alpharef 0.25");
        assert_eq!(calls[draw + 1..draw + 3], ["culling 0", "batch quad 1 0"]);
        assert!(calls.iter().any(|c| c == "batch draw 1 4 7"), "the batch drawn in its texture");
    }

    #[test]
    fn the_camera_batch_draws_additive_without_fog() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut log = LogRaster { fog: 1, culling: CullMode::Ccw, ..LogRaster::default() };
        log.fog_attributes.start = 100.0;
        let mut calls = Vec::new();
        let mut x = BatchRecorder::log(&mut calls, scene_of(&log));
        begin(EeGfxTexture::NONE);
        x.sprite(&sprite(SpriteKind::Glow, Ge3DPoint::default(), 0.5));
        let mut calls = Vec::new();
        BatchRecorder::log(&mut calls, scene_of(&log)).flush_all();
        assert_eq!(
            calls,
            [
                "culling 0",
                "fog 0",
                "alpharef 0.5",
                "zbuffer 2",
                "shading 1",
                "blend 1 1",
                "lighting White",
                "batch draw 0 4 0",
                "fog 1",
                "culling 2"
            ]
        );
        assert_eq!(get(EffectBatchKind::CameraAdditive).count, 0);
    }

    #[test]
    fn the_glow_fades_in_linear_fog() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut log = LogRaster::default();
        log.fog_attributes.start = 10.0;
        log.fog_attributes.end = 20.0;
        log.fog_attributes.scale = 0.1;
        let mut calls = Vec::new();
        let mut x = BatchRecorder::log(&mut calls, scene_of(&log));
        let at = Ge3DPoint { x: 0.0, y: 15.0, z: 0.0 };
        assert_eq!(x.fog_factor(&at, 1), 0.5);
        assert_eq!(x.fog_factor(&at, 0), 1.0);
    }

    #[test]
    fn the_planes_replace_and_release_their_models() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut x = LogRaster::default();
        x.drawn(false, create_planes);
        let (ground, standing) = (plane_model(false), plane_model(true));
        assert_eq!((log_id(ground), log_id(standing)), (1, 2));
        assert_eq!(x.model(ground).points[0], Ge3DPoint { x: -0.5, y: 0.5, z: 0.0 });
        assert_eq!(x.model(standing).triangles[1], [2, 1, 3]);
        x.drawn(false, create_planes);
        x.drawn(false, release_planes);
        assert!(plane_model(false).is_null() && plane_model(true).is_null());
        let derefs: Vec<&String> = x.calls.iter().filter(|c| c.starts_with("dereference")).collect();
        assert_eq!(derefs, ["dereference 1", "dereference 2", "dereference 3", "dereference 4"]);
    }

    #[test]
    fn a_strip_and_a_quad_go_to_the_ground_batch() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut calls = Vec::new();
        let mut x = BatchRecorder::log(&mut calls, scene_of(&LogRaster::default()));
        begin(EeGfxTexture::NONE);
        let p = Ge3DPoint::default();
        x.ground_quad(&GroundQuad {
            center: p,
            color: WHITE,
            yaw: 0.0,
            size: 1.0,
            heights: [1.0; 4],
            brightness: 1.0,
            alpha_ref: 0.5,
        });
        x.ground_strip(&GroundStrip {
            from: p,
            to: p,
            width: 1.0,
            color: WHITE,
            offset: (0.0, 0.0),
            size: (1.0, 1.0),
            alpha: 1.0,
            brightness: 1.0,
            alpha_ref: 0.25,
        });
        assert_eq!(
            get(EffectBatchKind::GroundBlended),
            Batch { texture: EeGfxTexture::NONE, alpha_ref: 0.25, count: 8 }
        );
        x.flush_all();
        assert_eq!(calls[..2], ["batch quad 1 0", "batch quad 1 4"]);
    }

    /// The game's batches keep their quads' vertices as the GE coloured vertex array packed them, and hand a flush
    /// its first `count`.
    #[test]
    fn stored_quads_pack_as_the_coloured_vertex_array_did() {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let quad = EeGfxEffectQuad {
            color: EeGfxColor { red: 1.0, green: 0.5, blue: 0.25 },
            points: std::array::from_fn(|i| Ge3DPoint { x: i as f32, y: 1.0, z: 2.0 }),
            coords: std::array::from_fn(|i| EeGfxTexCoord { u: i as f32 * 0.5, v: 1.0 }),
            opacities: [1.0, 0.5, 0.0, 0.25],
            ..EeGfxEffectQuad::default()
        };
        let ours = quad_vertices(&quad);
        // the colour (255, 128, 64: 0.5 and 0.25 times 255 round to even) under each corner's opacity as alpha
        let colors: Vec<u32> = ours.iter().map(|v| v.color).collect();
        assert_eq!(colors, [0xffff_8040, 0x80ff_8040, 0x00ff_8040, 0x40ff_8040]);
        for (i, v) in ours.iter().enumerate() {
            assert_eq!((v.position, v.uv), ([i as f32, 1.0, 2.0], [i as f32 * 0.5, 1.0]));
        }
        assert_eq!(ours[1].color, 0x80ff_8040, "a corner's opacity is its alpha byte (0.5 * 255 rounds to even)");
        let ground = EffectBatchKind::GroundBlended;
        store_quad(ground, &quad, 0);
        store_quad(ground, &quad, 4);
        assert_eq!(with_vertices(ground, 4, |v| v.to_vec()), ours);
        assert_eq!(with_vertices(ground, 99, |v| v.len()), 8);
        assert_eq!(with_vertices(EffectBatchKind::CameraAdditive, 4, |v| v.len()), 0);
        release_vertices();
        assert_eq!(with_vertices(ground, 4, |v| v.len()), 0);
    }
}

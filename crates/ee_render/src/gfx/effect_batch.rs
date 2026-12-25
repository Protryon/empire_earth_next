//! The effects' two quad batches and shared plane models (`src/Empire Earth/Graphics Thread/EEEffect.cpp`,
//! 0x10269c..0x103f64): the camera batch (0x4e8db8: `AddGlowSprite`'s additive, camera-facing quads) and the ground
//! batch (0x4e8da8: `AddGroundSprite`, `AddGroundQuad`, `AddBlendedSprite`, `AddGroundStrip`), each a texture, the
//! smallest alpha reference of its quads and a vertex count, drawn in one call per 0x800 vertices; `GetEffectFogFactor`;
//! the plane models (`CreateHorizontalPlaneModel` 0x10281f, `CreateStandingPlaneModel` 0x102b1c, their releases).
//! The renderer owns the batches ([`Batches`]) and the scene the plane models.
//!
//! Drawn only (the renderer's thread): nothing here is simulation state.

use crate::gestate::{BlendFactor, CullMode, ZBufferMode};

use ee_base::math::types::Ge3DPoint;

use crate::gfx::draw_list::{DrawList, GroundQuad, GroundStrip, Sprite, SpriteKind};
use crate::gfx::effects::{self, EeGfxEffectFog, EeGfxEffectQuad, EeGfxTexCoord};
use crate::gfx::lighting::{EeGfxLighting, EeGfxLightingInputs};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::renderer::built_models::{BuiltCounts, EffectPlane, ModelCounts};
use crate::renderer::effects::{EffectBatchKind, EffectVertex};
use crate::renderer::scene_state::{SceneState, ShadingSource};
use crate::renderer::system::System;
use crate::renderer::vertex_color::{pack_argb, unit_to_byte};

/// A batch's vertices (0x200 quads: its polygon array holds two triangles a quad).
pub const EE_GFX_BATCH_VERTICES: u32 = 0x800;

/// One batch's state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Batch {
    /// the batch's texture (the renderer's: the batches keep no reference)
    texture: EeGfxTexture,
    alpha_ref: f32,
    count: u32,
}

const EMPTY: Batch = Batch { texture: EeGfxTexture::NONE, alpha_ref: 0.0, count: 0 };

/// Both batches: the states of the pass they are drawn in, what each holds and their vertices.
pub struct Batches {
    scene: SceneState,
    state: [Batch; 2],
    vertices: [Vec<EffectVertex>; 2],
}

impl Default for Batches {
    fn default() -> Self {
        Self { scene: SceneState::default(), state: [EMPTY; 2], vertices: Default::default() }
    }
}

impl Batches {
    /// `BeginEffectBatches` (0x102724): both batches empty with `texture`, in a pass of `scene`'s states. (The original referenced the GE texture for
    /// each batch and `EndEffectBatches` dropped both: the renderer's texture needs neither.)
    pub fn begin(&mut self, texture: EeGfxTexture, scene: SceneState) {
        self.scene = scene;
        self.state = [Batch { texture, alpha_ref: 1.0, count: 0 }; 2];
    }

    fn state(&mut self, kind: EffectBatchKind) -> &mut Batch {
        &mut self.state[slot(kind)]
    }

    /// `quad`'s four vertices into the batch from `index` on.
    fn store_quad(&mut self, kind: EffectBatchKind, quad: &EeGfxEffectQuad, index: u32) {
        let vertices = &mut self.vertices[slot(kind)];
        let at = index as usize;
        if vertices.len() < at + 4 {
            vertices.resize(at + 4, EffectVertex::default());
        }
        vertices[at..at + 4].copy_from_slice(&quad_vertices(quad));
    }

    /// The batches' vertices freed (the original deleted its arrays with the graphics).
    pub fn release_vertices(&mut self) {
        self.vertices = Default::default();
    }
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

/// The effect batches' recorder, in the graphics system the caller holds: a draw list's sprites, ground quads and strips
/// turned into batch quads, a full or ended batch drawn in its own states over its pass's.
pub struct BatchRecorder<'a> {
    system: &'a mut System,
}

impl<'a> BatchRecorder<'a> {
    pub fn new(system: &'a mut System) -> BatchRecorder<'a> {
        BatchRecorder { system }
    }

    fn state(&mut self, kind: EffectBatchKind) -> &mut Batch {
        self.system.renderer().effect_batches_mut().state(kind)
    }

    /// The camera's yaw and pitch (the camera-facing sprites').
    fn yaw_pitch(&mut self) -> (f32, f32) {
        let camera = self.system.renderer().scene_view().camera;
        (camera.yaw, camera.pitch)
    }

    /// `FlushEffectBatch` (0x103db7, the camera batch: additive, no fog, no culling, z test only, white light) and
    /// `FlushEffectGroundBatch` (0x103ea6: alpha-blended, prelit), each then empty.
    pub fn flush(&mut self, kind: EffectBatchKind) {
        let r = self.system.renderer();
        let batch = r.effect_batches_mut().state(kind);
        let b = *batch;
        (batch.count, batch.alpha_ref) = (0, 1.0);
        let inputs = EeGfxLightingInputs::of(r);
        let mut scene = r.effect_batches_mut().scene.clone();
        (scene.culling, scene.shading) = (CullMode::None, ShadingSource::Vertex);
        (scene.alpha_ref, scene.z_buffer) = (b.alpha_ref, ZBufferMode::TestOnly);
        match kind {
            EffectBatchKind::CameraAdditive => {
                scene.fog_on = false;
                scene.blending = (BlendFactor::One, BlendFactor::One);
                scene.set_lighting(EeGfxLighting::White, &inputs);
            }
            EffectBatchKind::GroundBlended => {
                scene.blending = (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
                scene.set_lighting(EeGfxLighting::Prelit, &inputs);
            }
        }
        // the draw needs the renderer too: it borrows the vertices out of it
        let vertices = std::mem::take(&mut r.effect_batches_mut().vertices[slot(kind)]);
        let drawn = &vertices[..(b.count as usize).min(vertices.len())];
        self.system.record_batch(kind, drawn, b.texture, scene.model_state());
        self.system.renderer().effect_batches_mut().vertices[slot(kind)] = vertices;
    }

    /// `FlushEffectBatches` (0x103f64): what the ground batch and then the camera batch still hold.
    pub fn flush_all(&mut self) {
        for kind in [EffectBatchKind::GroundBlended, EffectBatchKind::CameraAdditive] {
            if self.state(kind).count != 0 {
                self.flush(kind);
            }
        }
    }

    /// One quad into a batch: drawn first when full, its alpha reference kept when smaller, its four vertices set.
    fn add(&mut self, kind: EffectBatchKind, alpha_ref: f32, quad: impl FnOnce(&mut Self) -> EeGfxEffectQuad) {
        let mut index = self.state(kind).count;
        if index == EE_GFX_BATCH_VERTICES {
            self.flush(kind);
            index = 0;
        }
        let b = self.state(kind);
        if alpha_ref < b.alpha_ref {
            b.alpha_ref = alpha_ref;
        }
        let quad = quad(self);
        self.system.renderer().effect_batches_mut().store_quad(kind, &quad, index);
        self.state(kind).count += 4;
    }

    /// `GetEffectFogFactor` (0x1030c8) with the pass's fog on (`fog`) or off.
    fn fog_factor(&mut self, point: &Ge3DPoint, fog: bool) -> f32 {
        let r = self.system.renderer();
        let a = r.effect_batches_mut().scene.fog;
        let fog = fog.then_some(EeGfxEffectFog { start: a.start, end: a.end, scale: a.scale });
        let inverse = r.media().camera.frame.snapshot().camera_inverse;
        effects::fog_factor(*point, fog.as_ref(), &inverse)
    }

    /// `AddGlowSprite` (0x10317d), `AddGroundSprite` (0x1033f1) and `AddBlendedSprite` (0x10387b): a list's sprite by
    /// its kind.
    pub fn sprite(&mut self, s: &Sprite) {
        let p = s.position;
        let Sprite { color, rotation, size, alpha, brightness, alpha_ref, .. } = *s;
        match s.kind {
            SpriteKind::Glow => {
                let fog_on = self.system.renderer().effect_batches_mut().scene.fog_on;
                let fog = self.fog_factor(&p, fog_on);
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

/// `CreatePlaneModels` (0x1030ab): the horizontal plane, then the standing one, each replacing (dereferencing) the
/// last: a model of two polygons and four vertices made, referenced, its mesh stored, material 0 over all of it, its
/// bounding volumes.
pub fn create_planes(x: &mut DrawList, shared: &BuiltCounts) {
    for plane in EffectPlane::ALL {
        if let Some(old) = shared.set_effect_plane(plane, None) {
            x.model_dereference(EeGfxModel::Built(old));
        }
        let model = x.create_model(ModelCounts { polygons: 2, vertices: 4 }, "EEEffect::sHorizontalPlane", 1);
        x.model_reference(model);
        let (vertices, triangles) = effects::plane_arrays(plane == EffectPlane::Standing);
        x.store_mesh(model, &vertices, &triangles);
        x.material_ranges(model, 2, 4);
        x.model_bounds(model);
        let EeGfxModel::Built(id) = model else { unreachable!("a list builds its models") };
        shared.set_effect_plane(plane, Some(id));
    }
}

/// `ReleasePlaneModels` (0x104275): the horizontal plane, then the standing one, dereferenced.
pub fn release_planes(x: &mut DrawList, shared: &BuiltCounts) {
    for plane in EffectPlane::ALL {
        if let Some(old) = shared.set_effect_plane(plane, None) {
            x.model_dereference(EeGfxModel::Built(old));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effects::EeGfxColor;
    use crate::gfx::raster::{log_id, LogRaster};
    use crate::media::GameMedia;
    use crate::renderer::effects::EffectQuadBatch;
    use crate::renderer::models::{Blend, ModelState};
    use crate::renderer::system::Graphics;
    use crate::renderer::RecordTarget;

    const WHITE: EeGfxColor = EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 };

    /// `f` on the recorder of a system with a frame begun, in the effects' block, with an empty batch in `texture`.
    fn recording(texture: EeGfxTexture, scene: SceneState, f: impl FnOnce(&mut BatchRecorder)) {
        Graphics::new(GameMedia::default()).access(|system| {
            let r = system.renderer();
            r.begin_frame((64, 64));
            r.effect_batches_mut().begin(texture, scene);
            system.begin_block(RecordTarget::Effects);
            f(&mut BatchRecorder::new(system));
        });
    }

    /// The batches drawn so far: each one's kind and quads, and what it was drawn in.
    fn drawn(x: &mut BatchRecorder) -> Vec<(EffectBatchKind, u32, ModelState)> {
        let effects = &x.system.renderer().frame_mut().expect("a frame").effects;
        let state = |b: &EffectQuadBatch| effects.models.states[b.state as usize].clone();
        effects.batches.iter().map(|b| (b.kind, b.quad_count, state(b))).collect()
    }

    fn sprite(kind: SpriteKind, position: Ge3DPoint, alpha_ref: f32) -> Sprite {
        Sprite { kind, position, color: WHITE, rotation: 0.0, size: 1.0, alpha: 1.0, brightness: 1.0, alpha_ref }
    }

    #[test]
    fn a_full_batch_is_drawn_before_its_next_quad() {
        let scene = SceneState { alpha_testing: true, ..SceneState::default() };
        recording(EeGfxTexture::for_test(7), scene, |x| {
            let p = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
            for i in 0..0x200 {
                x.sprite(&sprite(SpriteKind::Ground, p, if i == 5 { 0.25 } else { 0.5 }));
            }
            let ground = EffectBatchKind::GroundBlended;
            assert_eq!((x.state(ground).count, drawn(x).len()), (0x800, 0), "full, not drawn yet");
            x.sprite(&sprite(SpriteKind::Blended, p, 0.75));
            let left = Batch { texture: EeGfxTexture::for_test(7), alpha_ref: 0.75, count: 4 };
            assert_eq!(*x.state(ground), left);
            x.flush_all();
            let empty = Batch { texture: EeGfxTexture::for_test(7), alpha_ref: 1.0, count: 0 };
            assert_eq!(*x.state(ground), empty);
            let drawn: Vec<_> =
                drawn(x).into_iter().map(|(kind, quads, s)| (kind, quads, s.alpha_test.map(|t| t.1))).collect();
            assert_eq!(drawn, [(ground, 0x200, Some(63.0)), (ground, 1, Some(191.0))], "at its smallest reference");
        });
    }

    #[test]
    fn a_batch_is_drawn_in_its_own_states_over_the_pass_s() {
        let mut scene = SceneState::default();
        (scene.fog_on, scene.culling, scene.z_buffer) = (true, CullMode::Ccw, ZBufferMode::TestAndWrite);
        scene.light.on = true;
        recording(EeGfxTexture::NONE, scene, |x| {
            let mut p = Ge3DPoint::default();
            x.sprite(&sprite(SpriteKind::Glow, p, 0.5));
            p.x = 1.0;
            x.sprite(&sprite(SpriteKind::Ground, p, 0.5));
            x.flush_all();
            let [(ground, 1, blended), (camera, 1, glow)] = &drawn(x)[..] else { panic!("{:?}", drawn(x)) };
            assert_eq!((*ground, *camera), (EffectBatchKind::GroundBlended, EffectBatchKind::CameraAdditive));
            assert_eq!((&blended.blend, &glow.blend), (&Blend::Alpha, &Blend::Add));
            assert!(blended.fog.is_some() && glow.fog.is_none());
            for state in [blended, glow] {
                assert!(state.vertex_color && !state.depth.write && state.culling == CullMode::None);
                assert_eq!(state.lighting.as_ref().map(|l| l.lights.len()), Some(0), "lit without the sun");
            }
        });
    }

    #[test]
    fn the_glow_fades_in_linear_fog() {
        let mut scene = SceneState::default();
        scene.set_fog_range(10.0, 20.0);
        recording(EeGfxTexture::NONE, scene, |x| {
            let r = x.system.renderer();
            let mut viewport = r.media().camera.frame.snapshot();
            viewport.camera_inverse = ee_base::math::types::GeTransformation::IDENTITY;
            r.media().camera.frame.publish(viewport);
            let at = Ge3DPoint { x: 0.0, y: 15.0, z: 0.0 };
            assert_eq!(x.fog_factor(&at, true), 0.5);
            assert_eq!(x.fog_factor(&at, false), 1.0);
        });
    }

    #[test]
    fn the_planes_replace_and_release_their_models() {
        let mut x = LogRaster::default();
        let shared = BuiltCounts::default();
        let plane = |plane| EeGfxModel::built(shared.effect_plane(plane));
        x.drawn(false, |l| create_planes(l, &shared));
        let (ground, standing) = (plane(EffectPlane::Ground), plane(EffectPlane::Standing));
        assert_eq!((log_id(ground), log_id(standing)), (1, 2));
        assert_eq!(x.model(ground).points[0], Ge3DPoint { x: -0.5, y: 0.5, z: 0.0 });
        assert_eq!(x.model(standing).triangles[1], [2, 1, 3]);
        x.drawn(false, |l| create_planes(l, &shared));
        x.drawn(false, |l| release_planes(l, &shared));
        assert_eq!(EffectPlane::ALL.map(|plane| shared.effect_plane(plane)), [None, None]);
        let derefs: Vec<&String> = x.calls.iter().filter(|c| c.starts_with("dereference")).collect();
        assert_eq!(derefs, ["dereference 1", "dereference 2", "dereference 3", "dereference 4"]);
    }

    #[test]
    fn a_strip_and_a_quad_go_to_the_ground_batch() {
        recording(EeGfxTexture::NONE, SceneState::default(), |x| {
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
            let ground = EffectBatchKind::GroundBlended;
            assert_eq!(*x.state(ground), Batch { texture: EeGfxTexture::NONE, alpha_ref: 0.25, count: 8 });
            x.flush_all();
            assert_eq!(drawn(x).iter().map(|d| (d.0, d.1)).collect::<Vec<_>>(), [(ground, 2)]);
        });
    }

    /// The game's batches keep their quads' vertices as the GE coloured vertex array packed them, and hand a flush
    /// its first `count`.
    #[test]
    fn stored_quads_pack_as_the_coloured_vertex_array_did() {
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
        let mut batches = Batches::default();
        batches.store_quad(ground, &quad, 0);
        batches.store_quad(ground, &quad, 4);
        assert_eq!(batches.vertices[slot(ground)], [ours, ours].concat());
        assert!(batches.vertices[slot(EffectBatchKind::CameraAdditive)].is_empty());
        batches.release_vertices();
        assert!(batches.vertices[slot(ground)].is_empty());
    }
}

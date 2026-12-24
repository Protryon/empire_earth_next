//! What each effect's draw is drawn in: the scene's states that a kind sets itself, and those it takes as its pass has
//! them. Every kind draws each of its passes twice, from two scenes that differ in every state: a state that differs at
//! the draw was taken from the pass.

use super::*;
use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use crate::gfx::draw_list::{DrawItem, FogAnswer, SceneReads, ScreenAnswer};
use crate::gfx::effect_kinds::{KINDS_2D, KINDS_3D};
use crate::gfx::gobj_media::LoadedGraphic;
use crate::gfx::lighting::EeGfxLightingInputs;
use crate::gfx::raster::LogRaster;
use crate::renderer::models::ModelState;
use crate::renderer::scene_state::{SceneState, ShadingSource};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use ee_sim::geom::model_handle::ModelHandle;

const PASSES: [EeGfxEffect3DOp; 5] = [
    EeGfxEffect3DOp::DrawPass2,
    EeGfxEffect3DOp::DrawPass3,
    EeGfxEffect3DOp::DrawPass4,
    EeGfxEffect3DOp::DrawPass5,
    EeGfxEffect3DOp::DrawPass6,
];

/// Two scenes that share no state's value.
fn scenes() -> [SceneState; 2] {
    let [mut a, mut b] = [SceneState::default(), SceneState::default()];
    set_every_state(&mut a, false);
    set_every_state(&mut b, true);
    [a, b]
}

fn set_every_state(s: &mut SceneState, second: bool) {
    fn pick<T>(second: bool, a: T, b: T) -> T {
        if second {
            b
        } else {
            a
        }
    }
    (s.lighting, s.fog_on, s.alpha_testing) = (second, !second, true);
    s.blending = pick(
        second,
        (BlendFactor::InvDestAlpha, BlendFactor::DestColor),
        (BlendFactor::DestColor, BlendFactor::InvDestAlpha),
    );
    s.z_buffer = pick(second, ZBufferMode::TestOnly, ZBufferMode::WriteOnly);
    s.z_compare = pick(second, CompareFunction::Never, CompareFunction::NotEqual);
    s.alpha_compare = pick(second, CompareFunction::Never, CompareFunction::Equal);
    s.alpha_ref = pick(second, 0.875, 0.625);
    s.shading = pick(second, ShadingSource::Material, ShadingSource::Vertex);
    s.culling = pick(second, CullMode::Ccw, CullMode::None);
    (s.specular, s.color_keying) = (second, second);
    s.depth_range = pick(second, (0.5, 0.75), (0.25, 0.875));
}

/// The states of `a` and `b` that differ, by name.
fn taken(a: &ModelState, b: &ModelState) -> Vec<&'static str> {
    let test = |s: &ModelState| (s.alpha_test.map(|t| t.0), s.alpha_test.map(|t| t.1));
    [
        ("lighting", a.lighting != b.lighting),
        ("vertex color", a.vertex_color != b.vertex_color),
        ("fog", a.fog != b.fog),
        ("blend", a.blend != b.blend),
        ("depth test", a.depth.test != b.depth.test),
        ("depth write", a.depth.write != b.depth.write),
        ("depth range", a.depth.range != b.depth.range),
        ("alpha test", test(a).0 != test(b).0),
        ("alpha ref", test(a).1 != test(b).1),
        ("culling", a.culling != b.culling),
        ("color key", a.color_key != b.color_key),
        ("specular", a.specular != b.specular),
    ]
    .into_iter()
    .filter_map(|(name, differs)| differs.then_some(name))
    .collect()
}

/// A graphic object with one model for all its uses.
fn object() -> Gobj {
    let model = Some(ModelHandle::new(3, std::num::NonZeroU32::MIN));
    let loaded = LoadedGraphic { mModel: model, mModels: [model; EE_DATA_GRAPHIC_STATES], ..Default::default() };
    let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = crate::gfx::effect_reads::tests::push_loaded(&mut table, Default::default(), loaded);
    Gobj::of(&table, GraphicObjectHandle::from_raw(handle)).expect("the pushed object")
}

/// An effect of `kind` as the queue holds it: two parts, a model for each it can draw (a texture none is drawn all the
/// same).
fn queued(kind: EffectKind) -> QueuedEffect {
    let built = EeGfxModel::test_loaded(4);
    let mut record = EeGfxEffectRecord::new(kind);
    match &mut record.own {
        EffectState::Quake(own) => own.model = built,
        EffectState::Volcano(own) => own.model = built,
        _ => {}
    }
    QueuedEffect {
        effect: EffectId::pack(0, 0),
        is_2d: kind.is_2d(),
        graphic_object: Some(object()),
        unit_model: Some(object()),
        plane_model: built,
        record,
        facts: EeGfxGraphicFacts {
            size: 1.5,
            start_size: 0.5,
            param1: 4.0,
            param2: 8.0,
            param3: 2.0,
            param4: 1.0,
            duration: 1000,
            has_object: true,
            has_effect: true,
            alpha: 1.0,
            alpha_ref: 0.25,
            tick_seconds: 0.125,
            tick_time: 125.0,
            unit_hit_points: 50,
            has_unit: true,
            ..Default::default()
        },
        parts: vec![Default::default(); 2],
        marching_grounds: vec![EeGfx2DPoint::default(); 4],
    }
}

/// The states that the draws of `effect`'s pass `op` take over `scene`: a model's all, a line's its alpha test.
fn draws(effect: &QueuedEffect, op: EeGfxEffect3DOp, scene: SceneState) -> Vec<ModelState> {
    let reads = SceneReads {
        state: scene,
        camera: Default::default(),
        camera_inverse: GeTransformation::IDENTITY,
        standing_plane: EeGfxModel::test_loaded(4),
        lighting: EeGfxLightingInputs { light_fade: 1.0, unit_lighting: true, ..Default::default() },
        fog: FogAnswer::Fixed(1.0),
        screen: ScreenAnswer::Scaled(10.0),
    };
    let mut list = DrawList::new(LogRaster::default().resources(), reads);
    let mut record = effect.record.clone();
    let mut host = DrawQueuedHost { queued: effect, game: &super::tests::LoggedGame, ground_cursor: 0 };
    let _ = if effect.is_2d {
        effect_2d::effect2d(op, &mut record, &effect.facts, &mut host, &mut list)
    } else {
        effect_rising::effect3d(op, &mut record, &effect.facts, &mut host, &mut list)
    };
    list.items()
        .iter()
        .filter_map(|item| match item {
            DrawItem::Posed(draw) => Some(draw.state.clone()),
            DrawItem::ScreenLine { alpha_test, .. } => {
                Some(ModelState { alpha_test: *alpha_test, ..ModelState::default() })
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_states_that_each_kind_takes_from_its_pass() {
    let mut lines = Vec::new();
    for &kind in KINDS_2D.iter().chain(&KINDS_3D) {
        let effect = queued(kind);
        for (pass, op) in (2..).zip(PASSES) {
            let [a, b] = scenes().map(|scene| draws(&effect, op, scene));
            assert_eq!(a.len(), b.len(), "{kind} pass {pass}");
            lines.extend(a.iter().zip(&b).map(|(a, b)| format!("{kind} pass {pass}: {}", taken(a, b).join(", "))));
        }
    }
    lines.dedup();
    assert_eq!(lines, TAKEN);
}

/// The kind, its pass and what its draws take from the pass's scene. (The sprites, quads and strips of the effect batches are
/// drawn in the batch's own states: `gfx::effect_batch`.)
const TAKEN: &[&str] = &[
    "0x3 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x4 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x5 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x6 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x7 pass 6: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x8 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x9 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0xa pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x12 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x2f pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x30 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x31 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x2 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x18 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x1a pass 2: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x1b pass 6: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x20 pass 4: fog, depth test, alpha test, culling, color key, specular",
    "0x21 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x23 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x24 pass 6: fog, depth test, depth range, alpha test, color key, specular",
    "0x25 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x26 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x26 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x27 pass 5: depth test, depth range, alpha test, culling, color key, specular",
    "0x28 pass 6: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x28 pass 6: alpha test, culling, color key, specular",
    "0x2d pass 4: alpha test",
    "0x39 pass 6: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x3c pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x3f pass 4: depth test, depth range, culling, color key, specular",
    "0x40 pass 6: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x42 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x43 pass 6: depth test, depth range, alpha test, culling, color key, specular",
    "0x44 pass 4: depth test, depth range, culling, color key, specular",
    "0x45 pass 5: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x46 pass 6: alpha test, culling, color key, specular",
];

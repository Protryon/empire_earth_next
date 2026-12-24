//! What each effect's draw is drawn in: the scene's states that a kind sets itself, and those it takes as its pass has
//! them. Every kind draws twice, from two scenes that differ in every state: a state that differs at
//! the draw was taken from the pass.

use super::*;
use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use crate::gfx::draw_list::{DrawItem, FogAnswer, SceneReads, ScreenAnswer};
use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::gobj_media::LoadedGraphic;
use crate::gfx::lighting::EeGfxLightingInputs;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_POINT};
use crate::gfx::raster::LogRaster;
use crate::media::GameMedia;
use crate::renderer::built_models::ModelCounts;
use crate::renderer::models::ModelState;
use crate::renderer::scene_state::{SceneState, ShadingSource};
use crate::renderer::system::Graphics;
use crate::renderer::RecordTarget;
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use ee_sim::geom::model_handle::ModelHandle;
use ee_sim::world::graphic_effects::GraphicKind;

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
    let loaded = LoadedGraphic { model, models: [model; EE_DATA_GRAPHIC_STATES], ..Default::default() };
    let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = crate::gfx::effect_reads::tests::push_loaded(&mut table, Default::default(), loaded);
    Gobj::of(&table, handle).expect("the pushed object")
}

/// An effect of `kind` as the queue holds it: two parts, a model for each it can draw (a texture none is drawn all the
/// same).
fn queued(kind: GraphicKind) -> QueuedEffect {
    let built = EeGfxModel::test_loaded(4);
    let mut record = EeGfxEffectRecord::new(kind);
    match &mut record.own {
        EffectState::Quake(own) => own.model = built,
        EffectState::Volcano(own) => own.model = built,
        _ => {}
    }
    QueuedEffect {
        effect: EffectId::pack(0, 0),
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
        marching_grounds: vec![EeGfx2DPoint { has: true, ..Default::default() }; 4],
    }
}

/// The states that `effect`'s draws take over `scene`: a model's all, a line's its alpha test.
fn draws(effect: &QueuedEffect, scene: SceneState) -> Vec<ModelState> {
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
    let pictures = QueuedPictures { queued: effect, game: &super::tests::LoggedGame };
    draw_effect(&effect.record, &effect.facts, &pictures, &mut list);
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
    for &kind in GraphicKind::FLAT.iter().chain(&GraphicKind::STANDING) {
        let effect = queued(kind);
        let queue = EffectQueue::of(kind);
        let [a, b] = scenes().map(|scene| draws(&effect, scene));
        assert_eq!(a.len(), b.len(), "{kind} {queue:?}");
        lines.extend(a.iter().zip(&b).map(|(a, b)| format!("{kind} {queue:?}: {}", taken(a, b).join(", "))));
    }
    lines.dedup();
    assert_eq!(lines, TAKEN);
}

/// The states of the models that the effects of `kinds`, queued together, are drawn in.
fn drawn_together(kinds: &[GraphicKind]) -> Vec<ModelState> {
    let effects = LiveEffects::new(Box::new(super::tests::LoggedGame));
    let media = GameMedia { effects: Arc::new(effects), ..GameMedia::default() };
    Graphics::new(media).access(|g| {
        g.renderer().begin_frame((128, 128));
        let built = g.renderer().built_models_mut();
        let id = built.create(ModelCounts { polygons: 1, vertices: 3 }, "plane", false);
        let corner = |x, z| EeGfxMeshVertex {
            set: EE_GFX_MESH_POINT,
            point: Ge3DPoint { x, y: 5.0, z },
            ..EeGfxMeshVertex::default()
        };
        let corners = [corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)];
        built.store_mesh(id, &corners, &[EeGfxMeshTriangle { set: 1, v: [0, 1, 2] }]);
        built.material_ranges(id, 1, 3);
        built.compute_bounds(id);
        for &kind in kinds {
            let effect = QueuedEffect { plane_model: EeGfxModel::Built(id), ..queued(kind) };
            let effects = &g.renderer().media().effects;
            effects.queues.lock()[EffectQueue::Water as usize].push(None, Arc::new(effect));
        }
        g.begin_block(RecordTarget::Effects);
        queues_draw(g, EffectQueue::Water);
        let draws = &g.renderer().frame_mut().expect("a frame").effects.models;
        draws.pieces.iter().map(|piece| draws.states[piece.state as usize].clone()).collect()
    })
}

#[test]
fn no_effect_is_drawn_in_what_the_one_before_it_left() {
    let (shockwave, blood) = (GraphicKind::SHOCKWAVE, GraphicKind::IMPACT_BLOOD);
    let [alone, first] = [blood, shockwave].map(|kind| drawn_together(&[kind]));
    assert_eq!((alone.len(), first.len()), (1, 1));
    assert!(alone[0].fog.is_some() && first[0].fog.is_none() && alone[0].blend != first[0].blend);
    assert_eq!(drawn_together(&[shockwave, blood]), [first, alone].concat());
}

/// The kind, its queue and what its draws take from the pass's scene. (The sprites, quads and strips of the effect
/// batches are drawn in the batch's own states: `gfx::effect_batch`.)
const TAKEN: &[&str] = &[
    "0x3 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x4 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x5 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x6 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x7 Water: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x8 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x9 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0xa Water: depth test, depth range, alpha test, culling, color key, specular",
    "0xf Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x10 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x12 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x2f Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x30 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x31 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x2 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x18 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x1a Ground: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x1b Water: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x20 Terrain: fog, depth test, alpha test, culling, color key, specular",
    "0x21 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x23 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x24 Water: fog, depth test, depth range, alpha test, color key, specular",
    "0x25 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x26 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x27 Units: depth test, depth range, alpha test, culling, color key, specular",
    "0x28 Water: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x28 Water: alpha test, culling, color key, specular",
    "0x2d Terrain: alpha test",
    "0x39 Water: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x3c Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x3f Terrain: depth test, depth range, culling, color key, specular",
    "0x40 Water: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x42 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x43 Water: depth test, depth range, alpha test, culling, color key, specular",
    "0x44 Terrain: depth test, depth range, culling, color key, specular",
    "0x45 Units: fog, depth test, depth range, alpha test, culling, color key, specular",
    "0x46 Water: alpha test, culling, color key, specular",
];

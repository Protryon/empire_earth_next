//! The recorders on a graphics system whose display is closed: a pass then draws nothing, so what a call recorded stays
//! in the frame.

use super::*;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_POINT};
use crate::media::GameMedia;
use crate::renderer::built_models::ModelCounts;
use crate::renderer::gltf_mesh::{LoadedModel, LoadedNode};
use crate::renderer::model_store::ModelStore;
use crate::renderer::models::{MeshData, MeshKey, MeshTable};
use crate::renderer::system::Graphics;
use crate::renderer::texture_files::TexturePack;
use crate::renderer::textures::{TextureLibrary, TextureSource};
use crate::renderer::FrameDesc;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_base::png::{PngFrame, PngTexture};
use std::sync::Arc;

const VIEW: GeRectangle = GeRectangle { left: 10.0, top: 20.0, right: 110.0, bottom: 70.0 };
const RED: EeGfxColor = EeGfxColor { red: 1.0, green: 0.0, blue: 0.0 };

/// One white pixel for the placement's dots, no other picture.
struct Dots;

impl TextureSource for Dots {
    fn pack(&self) -> TexturePack {
        TexturePack::default()
    }
    fn read(&self, _: &str) -> Option<PngTexture> {
        None
    }
    fn picture(&self, name: &str) -> Option<PngTexture> {
        let dot = PngFrame { width: 1, height: 1, channels: 4, pixels: vec![255; 4] };
        (name == DOTTED_LINE).then(|| PngTexture { width: dot.width, height: dot.height, frames: vec![dot] })
    }
}

/// `f` in a system with a frame begun and the view rectangle [`VIEW`].
fn in_a_frame(f: impl FnOnce(&mut System)) {
    let media = GameMedia { textures: Arc::new(TextureLibrary::new(Box::new(Dots))), ..GameMedia::default() };
    let mut viewport = media.camera.frame.snapshot();
    viewport.view_rectangle = VIEW;
    media.camera.frame.publish(viewport);
    Graphics::new(media).access(|g| {
        let settings = SceneSettings { view: view(), unit_lighting: true, zoom_lock: 1.0 };
        g.renderer().set_scene_settings(settings);
        g.renderer().begin_frame((128, 128));
        f(g);
    });
}

fn frame(g: &mut System) -> &mut FrameDesc {
    g.renderer().frame_mut().expect("a frame")
}

fn view() -> DrawView {
    DrawView::for_settings(false, true, 2)
}

/// A triangle built in Rust, between the camera's clipping distances.
fn triangle(g: &mut System) -> EeGfxModel {
    let built = g.renderer().built_models_mut();
    let id = built.create(ModelCounts { polygons: 1, vertices: 3 }, "triangle", false);
    let point = |x, z| EeGfxMeshVertex {
        set: EE_GFX_MESH_POINT,
        point: Ge3DPoint { x, y: 5.0, z },
        ..EeGfxMeshVertex::default()
    };
    built.store_mesh(
        id,
        &[point(0.0, 0.0), point(1.0, 0.0), point(0.0, 1.0)],
        &[EeGfxMeshTriangle { set: 1, v: [0, 1, 2] }],
    );
    built.material_ranges(id, 1, 3);
    built.compute_bounds(id);
    EeGfxModel::Built(id)
}

#[test]
fn the_view_keeps_each_texture_s_own_mip_bias() {
    let view = DrawView::for_settings(true, false, 0);
    assert_eq!(view, DrawView { orthographic: true, sampler: view.sampler });
    assert_eq!((view.sampler.mip_linear, view.sampler.anisotropy, view.sampler.lod_bias), (false, 1, 0.0));
    let view = DrawView::for_settings(false, false, 2);
    assert_eq!((view.sampler.mip_linear, view.sampler.anisotropy, view.sampler.lod_bias), (true, 8, 0.0));
}

#[test]
fn a_model_is_recorded_into_the_block_in_progress() {
    in_a_frame(|g| {
        let model = triangle(g);
        for target in [RecordTarget::Shadows, RecordTarget::Models, RecordTarget::Effects] {
            g.begin_block(target);
            assert_eq!(g.renderer().recording(), target);
            g.draw_model(model, 1.0, ModelState::default());
            let f = frame(g);
            let blocks = [
                (RecordTarget::Shadows, &f.shadows.draws, f.shadows.sampler),
                (RecordTarget::Models, &f.models, f.model_sampler),
                (RecordTarget::Effects, &f.effects.models, f.effects.sampler),
            ];
            for (block, draws, sampler) in blocks {
                assert_eq!(draws.pieces.len(), usize::from(block == target), "{block:?} in {target:?}");
                if block == target {
                    assert_eq!((draws.viewport, sampler), ([10, 20, 100, 50], view().sampler));
                }
            }
            // another block's end is not this one's
            let other = if target == RecordTarget::Models { RecordTarget::Effects } else { RecordTarget::Models };
            g.end_block(other);
            assert_eq!(g.renderer().recording(), target);
            g.end_block(target);
            assert_eq!(g.renderer().recording(), RecordTarget::None);
            g.renderer().begin_frame((128, 128));
        }
    });
}

#[test]
fn a_model_outside_a_block_is_one_of_the_models() {
    in_a_frame(|g| {
        let model = triangle(g);
        g.draw_model(EeGfxModel::None, 1.0, ModelState::default());
        assert!(frame(g).models.pieces.is_empty());
        g.draw_model(model, 1.0, ModelState::default());
        let f = frame(g);
        assert_eq!((f.models.pieces.len(), f.models.viewport), (1, [10, 20, 100, 50]));
        assert_eq!(f.model_sampler, view().sampler);
        assert!(f.shadows.draws.pieces.is_empty() && f.effects.models.pieces.is_empty());
    });
}

#[test]
fn a_model_s_own_state_gives_way_to_the_caller_s() {
    in_a_frame(|g| {
        let model = triangle(g);
        let draw = ModelDrawState { scale: 1.5, ..ModelDrawState::default() };
        g.draw_model_with_state(model, draw, EeGfxTexture::NONE, 1.0, ModelState::default());
        assert_eq!(frame(g).models.pieces.len(), 1);
        let EeGfxModel::Built(id) = model else { unreachable!() };
        let set = g.renderer().built_models_mut().draw_state(id).expect("the model");
        assert_eq!((set.scale, set.materials.len()), (1.5, 0), "without a texture its materials stay");
    });
}

#[test]
fn quads_are_recorded_in_the_effects_block_only() {
    in_a_frame(|g| {
        let quad = [EffectVertex::default(); 4];
        let batch = EffectBatchKind::GroundBlended;
        g.record_batch(batch, &quad, EeGfxTexture::NONE, ModelState::default());
        g.begin_block(RecordTarget::Models);
        g.record_batch(batch, &quad, EeGfxTexture::NONE, ModelState::default());
        g.end_block(RecordTarget::Models);
        assert!(frame(g).effects.batches.is_empty());
        g.begin_block(RecordTarget::Effects);
        g.record_batch(batch, &quad[..3], EeGfxTexture::NONE, ModelState::default());
        assert!(frame(g).effects.batches.is_empty(), "less than a quad");
        g.record_batch(batch, &quad, EeGfxTexture::NONE, ModelState::default());
        let f = frame(g);
        assert_eq!((f.effects.batches.len(), f.effects.quad_vertices.len()), (1, 4));
    });
}

#[test]
fn bars_lines_labels_and_the_selection_box_are_the_2d_over_the_world() {
    in_a_frame(|g| {
        g.set_bar(BarSlot::Fill, Some(VIEW), Some([RED; 4]));
        g.set_bar(BarSlot::Fill, None, None);
        assert!(frame(g).world2d.is_empty(), "set, not drawn");
        g.record_bar(BarSlot::Fill);
        let red = Rgba::new(1.0, 0.0, 0.0, 1.0);
        let w = &frame(g).world2d;
        assert_eq!(w.viewport, Some([10, 20, 100, 50]));
        assert_eq!((w.quads[0].rect, w.quads[0].colors), (Rect::new(10.0, 20.0, 100.0, 50.0), [red; 4]));

        let line =
            EeGfxScreenLine { color: RED, start: Ge2DPoint { x: 1.0, y: 2.0 }, end: Ge2DPoint { x: 3.0, y: 4.0 } };
        g.draw_placement_lines(&[line; 2], 0.25, 0.75);
        g.draw_selection_box(&[[1.0, 2.0, 3.0, 4.0]; 8]);
        g.draw_effect_line([5.0, 6.0], [7.0, 8.0], (1.0, 0.5), None);
        let lines = &frame(g).world2d.lines;
        assert_eq!(lines.len(), 2 + 8 + 1);
        assert_eq!((lines[0].start, lines[0].end, lines[0].start_color), ([1.0, 2.0], [3.0, 4.0], red));
        assert_eq!((lines[0].uv_start[0], lines[0].uv_end[0]), (0.25, 0.75));
        assert_eq!(lines[0].texture, lines[1].texture);
        assert!(lines[0].texture.is_some() && lines[2].texture.is_none(), "the placement's lines are dotted");
        assert_eq!((lines[10].start, lines[10].end, lines[10].blended), ([5.0, 6.0], [7.0, 8.0], true));

        g.record_label(b"", (1.0, 2.0), RED, LabelFont::Tahoma12, &[VIEW]);
        g.record_label(b"goal", (1.0, 2.0), RED, LabelFont::Tahoma12, &[VIEW, VIEW]);
        let labels = &frame(g).world2d.labels;
        assert_eq!(labels.len(), 1, "an empty text is no label");
        let l = &labels[0];
        assert_eq!((l.text.as_str(), l.x, l.y, l.color), ("goal", 1.0, 2.0, red));
        assert_eq!((l.font_height, l.align, l.clips.len()), (12, World2dAlign::Center, 2));
    });
}

#[test]
fn labels_clip_against_the_view_strip_or_both() {
    let view = GeRectangle::default();
    let strip = GeRectangle { top: 100.0, ..view };
    let rects = [view, strip];
    assert_eq!(label_clips(&rects, 87.0, 12.0, 100.0, false), &[view]);
    assert_eq!(label_clips(&rects, 88.0, 12.0, 100.0, false), &rects);
    assert_eq!(label_clips(&rects, 112.0, 12.0, 100.0, false), &rects);
    assert_eq!(label_clips(&rects, 113.0, 12.0, 100.0, false), &[strip]);
    assert_eq!(label_clips(&rects, 113.0, 12.0, 100.0, true), &[view]);
}

#[test]
fn a_scene_text_is_clipped_to_the_scene_s_view_and_the_depth_range_is_the_frame_s() {
    in_a_frame(|g| {
        let viewport = g.renderer().media().camera.frame.snapshot();
        g.set_scene_viewport(&viewport);
        g.record_scene_text(b"goal", (1.0, 2.0), RED);
        let l = &frame(g).world2d.labels[0];
        assert_eq!((l.font_height, l.clips.as_slice()), (10, &[rect(&VIEW)][..]));
        g.set_depth_range(0.25, 0.5);
        let frame = g.renderer().media().camera.frame.snapshot();
        assert_eq!((frame.near_depth, frame.far_depth, frame.view_rectangle), (0.25, 0.5, VIEW));
    });
}

#[test]
fn the_scene_s_fog_is_the_settings_and_the_frame_s_viewport_s() {
    in_a_frame(|g| {
        let rear = g.renderer().media().camera.frame.snapshot().rear_clipping_distance;
        let fog = g.renderer().scene_fog().expect("a fog in perspective");
        assert_eq!((fog.0, fog.1), (rear - 8.0, rear), "a band of 4 and 4 a zoom lock");
        let mut settings = g.renderer().scene_settings();
        settings.view.orthographic = true;
        g.renderer().set_scene_settings(settings);
        assert_eq!(g.renderer().scene_fog(), None);
    });
}

#[test]
fn without_a_frame_nothing_is_recorded() {
    Graphics::new(GameMedia::default()).access(|g| {
        let model = triangle(g);
        g.begin_block(RecordTarget::Effects);
        assert_eq!(g.renderer().recording(), RecordTarget::None);
        g.draw_model(model, 1.0, ModelState::default());
        g.record_batch(
            EffectBatchKind::CameraAdditive,
            &[EffectVertex::default(); 4],
            EeGfxTexture::NONE,
            ModelState::default(),
        );
        g.record_bar(BarSlot::Back);
        g.draw_placement_lines(&[], 0.0, 1.0);
        g.draw_effect_line([0.0; 2], [1.0; 2], (1.0, 1.0), None);
        g.record_label(b"goal", (0.0, 0.0), RED, LabelFont::Tahoma10, &[]);
        g.draw_selection_box(&[[0.0; 4]; 8]);
        g.end_block(RecordTarget::Effects);
        assert!(g.renderer().frame_mut().is_none());
    });
}

fn dummy_loaded(meshes: &mut MeshTable, name: &[u8]) -> LoadedModel {
    let key = MeshKey { name: name.to_vec(), ..MeshKey::default() };
    let mesh = meshes.id(key.clone(), MeshData::default);
    LoadedModel {
        root: LoadedNode {
            mesh,
            name: name.to_vec(),
            key,
            center: [0.0; 3],
            frame_radii: Vec::new(),
            frame_boxes: Vec::new(),
            internal_transforms: Vec::new(),
            lods: Vec::new(),
            materials: Vec::new(),
            frame_count: 1,
            vertex_count: 0,
            sub_models: Vec::new(),
        },
    }
}

#[test]
fn effects_target_routes_static_model_through_dynamic_slot_without_touching_static_id() {
    let mut meshes = MeshTable::default();
    let mut store = ModelStore::default();
    let static_id = store.insert(dummy_loaded(&mut meshes, b"volcano_crater"));
    let dyn_id = store.insert_dynamic(dummy_loaded(&mut meshes, b"volcano_crater_uv1"));

    let mut model = RenderEntries { static_id: Some(static_id), dynamic_id: None };

    // Models pass reuses the static ModelStore entry directly.
    let models_plan =
        plan_model_slot(RecordTarget::Models, model.static_id, store.is_static(static_id), true, model.dynamic_id);
    assert_eq!(models_plan, ModelSlotPlan::UseStatic(static_id));

    // Effects pass MUST NOT reuse static_id (reproduces half of 91019c9eb):
    // it plans SyncDynamic and writes only the dynamic entry, leaving the static one intact.
    let effects_plan =
        plan_model_slot(RecordTarget::Effects, model.static_id, store.is_static(static_id), true, model.dynamic_id);
    assert_eq!(effects_plan, ModelSlotPlan::SyncDynamic(None));
    model = apply_model_slot(model, effects_plan, Some(dyn_id));
    assert_eq!(model.static_id, Some(static_id), "Effects must never overwrite the static entry");
    assert_eq!(model.dynamic_id, Some(dyn_id), "Effects must populate the dynamic entry");

    // Subsequent Effects pass reuses existing_dyn rather than static_id.
    let effects_plan2 =
        plan_model_slot(RecordTarget::Effects, model.static_id, store.is_static(static_id), true, model.dynamic_id);
    assert_eq!(effects_plan2, ModelSlotPlan::SyncDynamic(Some(dyn_id)));

    // Unregistered static-loaded model: Models lazily registers static_id, Effects syncs dynamic_id.
    model = RenderEntries::default();
    let lazy_effects = plan_model_slot(RecordTarget::Effects, None, false, true, None);
    assert_eq!(lazy_effects, ModelSlotPlan::SyncDynamic(None));
    model = apply_model_slot(model, lazy_effects, Some(dyn_id));
    assert_eq!(model.static_id, None, "Effects must never lazily register into the static entry");
    assert_eq!(model.dynamic_id, Some(dyn_id));

    let lazy_models = plan_model_slot(RecordTarget::Models, None, false, true, model.dynamic_id);
    assert_eq!(lazy_models, ModelSlotPlan::RegisterStatic);
    model = apply_model_slot(model, lazy_models, Some(static_id));
    assert_eq!(model.static_id, Some(static_id));
    assert_eq!(model.dynamic_id, Some(dyn_id));
}

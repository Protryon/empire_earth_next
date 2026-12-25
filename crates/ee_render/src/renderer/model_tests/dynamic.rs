//! Models that change while the game runs: their sync, their draw state and their removal.

use super::*;

#[test]
fn dynamic_model_sync_reuses_cached_model_and_extracts_mesh_data_lazily() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::Renderer;

    let mut ren = Renderer::new();
    let key_a =
        MeshKey { name: b"sel_ring".to_vec(), path: vec![], vertices: 4, frames: 1, polygons: 2, content_hash: 0x1111 };
    let key_child = MeshKey {
        name: b"sel_ring_sub".to_vec(),
        path: vec![0],
        vertices: 4,
        frames: 1,
        polygons: 2,
        content_hash: 0x2222,
    };
    let key_b = MeshKey { content_hash: 0x3333, ..key_a.clone() };

    let mut build_calls = 0usize;
    let mut extract_calls = 0usize;

    let make_model = |meshes: &mut MeshTable, root_key: &MeshKey, sub_key: &MeshKey, extract_calls: &mut usize| {
        let root_mesh = meshes.id(root_key.clone(), || {
            *extract_calls += 1;
            square()
        });
        let sub_mesh = meshes.id(sub_key.clone(), || {
            *extract_calls += 1;
            square()
        });
        let node = |mesh, key: &MeshKey, sub_models| LoadedNode {
            mesh,
            key: key.clone(),
            name: key.name.clone(),
            center: [0.0; 3],
            frame_radii: vec![1.0],
            frame_boxes: vec![ModelBounds::UNIT],
            internal_transforms: vec![IDENTITY],
            lods: vec![0..6],
            materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..LoadedMaterial::default() }],
            frame_count: 1,
            vertex_count: 4,
            sub_models,
        };
        let child = node(sub_mesh, sub_key, vec![]);
        Some(LoadedModel { root: node(root_mesh, root_key, vec![child]) })
    };

    // Frame 1 (cache miss): builds LoadedModel once and extracts both meshes once.
    let keys_a = [key_a.clone(), key_child.clone()];
    let id1 = ren
        .sync_dynamic_model(None, &keys_a, |meshes| {
            build_calls += 1;
            make_model(meshes, &key_a, &key_child, &mut extract_calls)
        })
        .expect("initial sync");
    assert_eq!(build_calls, 1);
    assert_eq!(extract_calls, 2);

    // Frames 2..=5 (unchanged keys): hits cached ModelId with zero rebuilds and zero extractions.
    for _ in 0..4 {
        let id_hit = ren
            .sync_dynamic_model(Some(id1), &keys_a, |_| {
                build_calls += 1;
                panic!("builder must not run on repeated draw with unchanged MeshKeys");
            })
            .expect("cached sync");
        assert_eq!(id_hit, id1);
    }
    assert_eq!(build_calls, 1);
    assert_eq!(extract_calls, 2);

    // Frame 6 (root geometry mutated, child unchanged): rebuilds LoadedModel once, extracts ONLY the new root mesh.
    let keys_b = [key_b.clone(), key_child.clone()];
    let id2 = ren
        .sync_dynamic_model(Some(id1), &keys_b, |meshes| {
            build_calls += 1;
            make_model(meshes, &key_b, &key_child, &mut extract_calls)
        })
        .expect("mutated sync");
    assert_eq!(id2, id1, "dynamic sync reuses its ModelId slot in-place");
    assert_eq!(build_calls, 2);
    assert_eq!(extract_calls, 3, "only the mutated root mesh is extracted; child hits MeshTable");

    // Frame 7 (reverts back to keys_a): updates LoadedModel once, extracts ZERO meshes (both already in MeshTable).
    let id3 = ren
        .sync_dynamic_model(Some(id2), &keys_a, |meshes| {
            build_calls += 1;
            make_model(meshes, &key_a, &key_child, &mut extract_calls)
        })
        .expect("reverted sync");
    assert_eq!(id3, id1);
    assert_eq!(build_calls, 3);
    assert_eq!(extract_calls, 3, "reverting to previously seen keys must not re-extract vertex data");
}

#[test]
fn model_draw_state_propagates_animation_and_composes_sparse_overrides() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{
        compose_graphics_transform, MaterialDrawOverride, ModelDrawState, ModelStore, ModelView, NodeOverride,
    };
    use crate::renderer::model_geom;
    use ee_base::math::types::GeTransformation;

    // 1. compose_graphics_transform matches GEModel::PrepareTransforms bit-for-bit
    let mut internal = translate(2.0);
    internal[1][3] = 3.0;
    let mut pre = IDENTITY;
    pre[0][0] = 0.0;
    pre[0][1] = -1.0;
    pre[1][0] = 1.0;
    pre[1][1] = 0.0;
    let mut post = translate(10.0);
    post[1][3] = 25.0;
    let scale = 2.5f32;
    let got = compose_graphics_transform(&internal, Some(&pre), Some(&post), scale);
    let want = model_geom::graphics_transform(
        &GeTransformation { m: internal },
        &GeTransformation { m: pre },
        &GeTransformation { m: post },
        scale,
    )
    .m;
    assert_eq!(got, want, "compose_graphics_transform matches model_geom::graphics_transform bit-for-bit");

    // 2. Multi-frame hierarchy: frame, next_frame, fraction, opacity propagate down without per-node state;
    //    sparse NodeOverride applies turret pre_transform + player-color override only to child [0].
    let mut meshes = MeshTable::default();
    let multi_frame_mesh = |meshes: &mut MeshTable, name: &[u8]| {
        let mut data = square();
        let frame0 = data.vertices.clone();
        data.vertices.extend_from_slice(&frame0);
        data.vertices.extend_from_slice(&frame0);
        data.frame_count = 3;
        let key = MeshKey { name: name.to_vec(), vertices: 4, frames: 3, polygons: 2, ..MeshKey::default() };
        let id = meshes.id(key.clone(), || data);
        let lods = meshes.get(id).unwrap().lods.clone();
        (id, key, lods)
    };
    let (m_root, k_root, l_root) = multi_frame_mesh(&mut meshes, b"hull");
    let (m_turret, k_turret, l_turret) = multi_frame_mesh(&mut meshes, b"turret");
    let (m_wheel, k_wheel, l_wheel) = multi_frame_mesh(&mut meshes, b"wheel");

    let node = |mesh, key, lods, xfs: Vec<[[f32; 4]; 4]>, subs| LoadedNode {
        mesh,
        key,
        name: vec![],
        center: [0.0; 3],
        frame_radii: vec![2.0; 3],
        frame_boxes: vec![ModelBounds::UNIT; 3],
        internal_transforms: xfs,
        lods,
        materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], diffuse: [1.0, 1.0, 1.0], ..Default::default() }],
        frame_count: 3,
        vertex_count: 4,
        sub_models: subs,
    };

    let turret = node(m_turret, k_turret, l_turret, vec![translate(1.0), translate(4.0), translate(5.0)], vec![]);
    let wheel = node(m_wheel, k_wheel, l_wheel, vec![translate(2.0), translate(6.0), translate(7.0)], vec![]);
    let root = node(m_root, k_root, l_root, vec![IDENTITY, translate(0.5), IDENTITY], vec![turret, wheel]);

    let mut store = ModelStore::default();
    let id = store.insert(LoadedModel { root });
    let view = ModelView::default();
    let mut world = translate(10.0);
    world[1][3] = 40.0;

    let draw = ModelDrawState {
        world_transform: Some(world),
        scale: 2.0,
        opacity: 0.5,
        current_frame: 1,
        next_frame: 2,
        fraction: 0.25,
        materials: vec![],
        node_overrides: vec![NodeOverride {
            path: vec![0],
            pre_transform: Some(pre),
            materials: vec![MaterialDrawOverride { diffuse: Some([0.0, 0.2, 1.0]), ..Default::default() }],
            ..NodeOverride::default()
        }],
        ..ModelDrawState::default()
    };
    let mut draws = ModelDraws::default();
    assert_eq!(
        store.record_model(
            id,
            &draw,
            &view,
            1.0,
            ModelState::default(),
            &meshes,
            &AnimatedTextures::default(),
            &mut draws
        ),
        Some(3)
    );

    // All three nodes inherit current_frame=1, next_frame=2, fraction=0.25, opacity=0.5
    for p in &draws.pieces {
        assert_eq!((p.frame, p.next_frame, p.fraction), (1, 2, 0.25));
        assert_eq!(p.diffuse[3], 0.5);
    }
    // Root: world(10,40,0) * scale3x3(internal[1]=translate(0.5), 2.0) -> x = 10 + 0.5 = 10.5
    assert_eq!(draws.pieces[0].world[0][3], 10.5);
    // Turret [0]: parent(scale 2 at x=10.5) * (internal[1]=translate(4.0) * pre) -> x = 10.5 + 2*4 = 18.5, rotated, blue
    assert_eq!(draws.pieces[1].world[0][3], 18.5);
    assert_eq!(draws.pieces[1].world[0][1], -2.0, "turret pre rotation scaled by root scale 2.0");
    assert_eq!(draws.pieces[1].diffuse, [0.0, 0.2, 1.0, 0.5]);
    // Wheel [1]: untouched by sparse NodeOverride -> white, x = 10.5 + 2*6 = 22.5
    assert_eq!(draws.pieces[2].world[0][3], 22.5);
    assert_eq!(draws.pieces[2].diffuse, [1.0, 1.0, 1.0, 0.5]);
}

/// R4.5b step 1: a draw list's setters keep the original's semantics on [`ModelDrawState`]: values stay until
/// set again, the identity is stored as `None`, opacity/frames/fraction set on a node reach its sub-models (dropping
/// what was set below it before), and the beam's frame-0 internal transform override applies at frame 0 only.
#[test]
fn draw_state_setters_keep_the_originals_semantics_through_the_walk() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{ModelDrawState, ModelStore, ModelView};

    let mut d = ModelDrawState::default();
    d.set_post(&[], IDENTITY);
    d.set_pre(&[0], IDENTITY);
    d.set_scale(&[0], 1.0);
    assert_eq!((d.world_transform, d.node(&[0]).and_then(|o| o.pre_transform)), (None, None));
    assert_eq!(d.node(&[0]).and_then(|o| o.scale), None);
    d.set_post(&[0], translate(3.0));
    assert_eq!(d.post(&[0]), Some(translate(3.0)));
    assert_eq!(d.post(&[1]), None);

    // a sub-model's own opacity and frame, then the root's: the root's recursion drops them
    d.set_opacity(&[0, 0], 0.75);
    d.set_frame(&[0, 0], 2);
    d.set_opacity(&[0], 0.25);
    assert_eq!(d.node(&[0, 0]).and_then(|o| o.opacity), None, "a set on [0] reaches [0, 0]");
    assert_eq!(d.node(&[0, 0]).and_then(|o| o.current_frame), Some(2), "frames untouched by opacity");
    d.set_frame(&[], 1);
    assert_eq!(d.node(&[0, 0]).and_then(|o| o.current_frame), None, "the root's frame reaches every node");
    d.set_tween(&[], 2, 0.5);
    assert_eq!((d.current_frame, d.next_frame, d.fraction), (1, 2, 0.5));
    assert!(d.node(&[1]).is_none(), "a node nothing was set on has no override");

    // the walk: root -> [0] -> [0, 0], and [1] with the stretched internal transform
    let mut meshes = MeshTable::default();
    let mut mesh = |name: &[u8]| {
        let mut data = square();
        let frame0 = data.vertices.clone();
        data.vertices.extend_from_slice(&frame0);
        data.vertices.extend_from_slice(&frame0);
        data.frame_count = 3;
        let key = MeshKey { name: name.to_vec(), vertices: 4, frames: 3, polygons: 2, ..MeshKey::default() };
        let id = meshes.id(key.clone(), || data);
        let lods = meshes.get(id).unwrap().lods.clone();
        (id, key, lods)
    };
    let node = |(mesh, key, lods): (MeshId, MeshKey, Vec<std::ops::Range<u32>>), subs| LoadedNode {
        mesh,
        key,
        name: vec![],
        center: [0.0; 3],
        frame_radii: vec![2.0; 3],
        frame_boxes: vec![ModelBounds::UNIT; 3],
        internal_transforms: vec![translate(1.0); 3],
        lods,
        materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], diffuse: [1.0; 3], ..Default::default() }],
        frame_count: 3,
        vertex_count: 4,
        sub_models: subs,
    };
    let grandchild = node(mesh(b"c"), vec![]);
    let child = node(mesh(b"b"), vec![grandchild]);
    let beam = node(mesh(b"d"), vec![]);
    let root = node(mesh(b"a"), vec![child, beam]);
    let mut store = ModelStore::default();
    let id = store.insert(LoadedModel { root });
    let view = ModelView::default();
    let walk = |d: &ModelDrawState| {
        let mut draws = ModelDraws::default();
        store
            .record_model(id, d, &view, 1.0, ModelState::default(), &meshes, &AnimatedTextures::default(), &mut draws)
            .unwrap();
        draws.pieces
    };

    let mut d = ModelDrawState::default();
    d.set_opacity(&[0], 0.25);
    d.set_frame(&[0], 2);
    d.set_internal_frame0(&[1], translate(0.5));
    let pieces = walk(&d);
    let opacities: Vec<f32> = pieces.iter().map(|p| p.diffuse[3]).collect();
    let frames: Vec<u32> = pieces.iter().map(|p| p.frame).collect();
    assert_eq!(opacities, [1.0, 0.25, 0.25, 1.0], "[0, 0] takes [0]'s opacity, [1] the root's");
    assert_eq!(frames, [0, 2, 2, 0], "[0, 0] takes [0]'s frame");
    assert_eq!(pieces[3].world[0][3], 1.0 + 0.5, "frame 0 uses the stretched internal transform");

    d.set_frame(&[], 1);
    let pieces = walk(&d);
    assert_eq!(pieces.iter().map(|p| p.frame).collect::<Vec<_>>(), [1, 1, 1, 1]);
    assert_eq!(pieces[3].world[0][3], 1.0 + 1.0, "other frames keep the loaded internal transform");
    assert_eq!(walk(&ModelDrawState::default())[3].world[0][3], 1.0 + 1.0, "the next pose has no stretch");
}

/// R4.5b step 2: the player colour, the material colours, opacities and textures the draws set are kept per material
/// (the earlier materials made when a later one is set) and lie over the loaded ones in the walk.
#[test]
fn draw_state_materials_are_kept_per_material() {
    use super::super::model_store::{MaterialDrawOverride, ModelDrawState};

    let mut animated = AnimatedTextures::default();
    let fire = MaterialTexture::current(animated.insert(vec![None], TextureStage::default()));
    let mut d = ModelDrawState::default();
    d.set_material_color(&[], 2, [1.0, 0.0, 0.0]);
    d.set_material_opacity(&[], 0, 0.5);
    d.set_material_color(&[0, 1], 0, [0.0, 0.0, 1.0]);
    d.set_material_texture(&[0, 1], 1, Some(fire));
    d.set_material_texture(&[], 1, None);
    assert_eq!(d.materials.len(), 3);
    assert_eq!(d.materials[1], MaterialDrawOverride { texture: Some(None), ..MaterialDrawOverride::default() });
    let sub = &d.node(&[0, 1]).unwrap().materials;
    assert_eq!(sub[0].diffuse, Some([0.0, 0.0, 1.0]));
    assert_eq!(sub[1].texture, Some(Some(fire)));
}

#[test]
fn an_edit_of_a_node_s_vertices_keeps_the_points_it_does_not_name() {
    use super::super::model_store::{EditedVertices, ModelDrawState};

    let mut d = ModelDrawState::default();
    d.edit_vertices(&[0], None, vec![[0.0, 0.5]]);
    assert_eq!(d.vertex_edit(&[0]).unwrap().shown, EditedVertices { points: None, uvs: Some(vec![[0.0, 0.5]]) });
    let points = Some(vec![[1.0, 2.0, 3.0]]);
    d.edit_vertices(&[], points.clone(), vec![[4.0, 5.0]]);
    d.edit_vertices(&[], None, vec![[4.5, 5.0]]);
    assert_eq!(d.vertex_edit(&[]).unwrap().shown, EditedVertices { points, uvs: Some(vec![[4.5, 5.0]]) });
    assert_eq!(d.vertex_edits.len(), 2);
}

#[test]
fn clear_dynamic_meshes_retains_static_models_and_drops_dynamic() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{ModelDrawState, ModelView};
    use super::super::shadows::static_shadow_mesh;
    use super::super::Renderer;

    let mut ren = Renderer::new();
    let loaded = ren.load_gltf(&multi_material_hierarchy_gltf(), None, &[]).expect("load glTF");
    let static_id = ren.model_store.insert(loaded);
    assert!(ren.model_store().is_static(static_id));
    let (static_root_mesh, static_sub_mesh, static_root_key, static_sub_key) = {
        let loaded = ren.model_store().get(static_id).unwrap();
        (
            loaded.root.mesh,
            loaded.root.sub_models[0].mesh,
            loaded.root.key.clone(),
            loaded.root.sub_models[0].key.clone(),
        )
    };

    let dyn_key = MeshKey {
        name: b"sel_ring".to_vec(),
        vertices: 4,
        frames: 1,
        polygons: 2,
        content_hash: 0x1234,
        ..MeshKey::default()
    };
    ren.begin_frame((64, 64));
    let dyn_id = ren
        .sync_dynamic_model(None, std::slice::from_ref(&dyn_key), |meshes| {
            let mesh = meshes.id(dyn_key.clone(), static_shadow_mesh);
            let lods = meshes.get(mesh).unwrap().lods.clone();
            Some(LoadedModel {
                root: LoadedNode {
                    mesh,
                    key: dyn_key.clone(),
                    name: b"sel_ring".to_vec(),
                    center: [0.0; 3],
                    frame_radii: vec![2.0],
                    frame_boxes: vec![ModelBounds::UNIT],
                    internal_transforms: vec![super::super::gltf_mesh::IDENTITY_TRANSFORM],
                    lods,
                    materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..Default::default() }],
                    frame_count: 1,
                    vertex_count: 4,
                    sub_models: vec![],
                },
            })
        })
        .expect("dynamic model synced");
    assert!(ren.model_store().is_dynamic(dyn_id));
    let dyn_mesh = ren.model_store().get(dyn_id).unwrap().root.mesh;

    let mut world = super::super::gltf_mesh::IDENTITY_TRANSFORM;
    world[1][3] = 20.0;
    let draw = ModelDrawState { world_transform: Some(world), ..ModelDrawState::default() };
    let view = ModelView::default();
    assert!(ren.record_model(static_id, &draw, &view, 1.0, ModelState::default()) > 0);
    assert!(ren.record_model(dyn_id, &draw, &view, 1.0, ModelState::default()) > 0);
    ren.end_frame();
    let game1_stats = ren.totals();
    assert_eq!(game1_stats.static_draws, 1);
    assert_eq!(game1_stats.dynamic_draws, 1);
    assert_eq!(game1_stats.dynamic_rebuilds, 1);

    // Map teardown between games: dynamic models/meshes are dropped, persistent static models survive.
    ren.clear_dynamic_meshes();
    assert!(ren.model_store().is_static(static_id), "persistent static model must survive map teardown");
    assert!(!ren.model_store().is_dynamic(dyn_id), "dynamic model must be cleared on map teardown");
    assert!(ren.model_store().get(dyn_id).is_none());
    {
        let meshes = ren.meshes();
        assert!(meshes.get(static_root_mesh).is_some(), "static root mesh retained");
        assert!(meshes.get(static_sub_mesh).is_some(), "static sub-model mesh retained");
        assert!(meshes.contains_key(&static_root_key));
        assert!(meshes.contains_key(&static_sub_key));
        assert!(meshes.get(dyn_mesh).is_none(), "dynamic mesh dropped");
        assert!(!meshes.contains_key(&dyn_key));
    }

    // Second game in the same session draws the persistent static model with zero dynamic rebuilds.
    ren.set_stats_every(1);
    ren.begin_frame((64, 64));
    assert!(ren.record_model(static_id, &draw, &view, 1.0, ModelState::default()) > 0);
    let line = ren.end_frame().expect("stats line on frame 1");
    assert!(line.contains("2 static, 1 dynamic, 1 dynamic_rebuilds"), "unexpected stats line: {line}");
    // Reset stats by running one more clean Game 2 frame.
    ren.begin_frame((64, 64));
    assert!(ren.record_model(static_id, &draw, &view, 1.0, ModelState::default()) > 0);
    let line2 = ren.end_frame().expect("stats line on frame 2");
    assert!(line2.contains("1 static, 0 dynamic, 0 dynamic_rebuilds"), "unexpected stats line: {line2}");
}

#[test]
fn update_dynamic_never_overwrites_static_slot() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::shadows::static_shadow_mesh;
    use super::super::Renderer;

    let mut ren = Renderer::new();
    let loaded = ren.load_gltf(&multi_material_hierarchy_gltf(), None, &[]).expect("load glTF");
    let static_id = ren.model_store.insert(loaded);
    assert!(ren.model_store().is_static(static_id));
    let orig_root_mesh = ren.model_store().get(static_id).unwrap().root.mesh;
    let orig_sub_count = ren.model_store().get(static_id).unwrap().root.sub_models.len();

    // Passing a static ModelId to update_dynamic / sync_dynamic_model must leave the static slot intact
    // and allocate a distinct dynamic ModelId.
    let dyn_key = MeshKey {
        name: b"effect_uv_scroll".to_vec(),
        vertices: 4,
        frames: 1,
        polygons: 2,
        content_hash: 0xbeef,
        ..MeshKey::default()
    };
    let build_dyn = |meshes: &mut MeshTable| {
        let mesh = meshes.id(dyn_key.clone(), static_shadow_mesh);
        let lods = meshes.get(mesh).unwrap().lods.clone();
        Some(LoadedModel {
            root: LoadedNode {
                mesh,
                key: dyn_key.clone(),
                name: b"effect_uv_scroll".to_vec(),
                center: [0.0; 3],
                frame_radii: vec![2.0],
                frame_boxes: vec![ModelBounds::UNIT],
                internal_transforms: vec![super::super::gltf_mesh::IDENTITY_TRANSFORM],
                lods,
                materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..Default::default() }],
                frame_count: 1,
                vertex_count: 4,
                sub_models: vec![],
            },
        })
    };

    let dyn_id =
        ren.sync_dynamic_model(Some(static_id), std::slice::from_ref(&dyn_key), build_dyn).expect("dynamic synced");
    assert_ne!(dyn_id, static_id, "must allocate a distinct dynamic ModelId instead of mutating static slot");
    assert!(ren.model_store().is_static(static_id), "static entry must remain static");
    assert!(ren.model_store().is_dynamic(dyn_id), "returned entry must be dynamic");
    assert_eq!(ren.model_store().get(static_id).unwrap().root.mesh, orig_root_mesh);
    assert_eq!(ren.model_store().get(static_id).unwrap().root.sub_models.len(), orig_sub_count);

    // Direct ModelStore::update_dynamic(Some(static_id), ...) must also leave static_id untouched.
    let direct_dyn_id = {
        let mut meshes = MeshTable::default();
        let dyn_model = build_dyn(&mut meshes).unwrap();
        ren.model_store.update_dynamic(Some(static_id), dyn_model)
    };
    assert_ne!(direct_dyn_id, static_id);
    assert!(ren.model_store().is_static(static_id));
    assert!(ren.model_store().is_dynamic(direct_dyn_id));

    // clear_dynamic_meshes drops the dynamic entries while retaining the static entry and its meshes.
    ren.clear_dynamic_meshes();
    assert!(ren.model_store().is_static(static_id), "static entry survives clear_dynamic_meshes");
    assert!(ren.model_store().get(static_id).is_some());
    assert!(ren.model_store().get(dyn_id).is_none(), "dynamic entry dropped");
    assert!(ren.model_store().get(direct_dyn_id).is_none(), "direct dynamic entry dropped");
}

#[test]
fn lazy_static_registration_and_unregister_lifecycle() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::shadows::static_shadow_mesh;
    use super::super::Renderer;

    let mut ren = Renderer::new();
    let key = MeshKey {
        name: b"early_preloaded_unit".to_vec(),
        vertices: 4,
        frames: 1,
        polygons: 2,
        content_hash: 0x4242,
        ..MeshKey::default()
    };

    // Simulate lazy static registration on first draw after an early preload before DirectDraw existed.
    let id = ren
        .register_static_loaded(|meshes| {
            let mesh = meshes.id(key.clone(), static_shadow_mesh);
            let lods = meshes.get(mesh).unwrap().lods.clone();
            Some(LoadedModel {
                root: LoadedNode {
                    mesh,
                    key: key.clone(),
                    name: b"early_preloaded_unit".to_vec(),
                    center: [0.0; 3],
                    frame_radii: vec![2.0],
                    frame_boxes: vec![ModelBounds::UNIT],
                    internal_transforms: vec![super::super::gltf_mesh::IDENTITY_TRANSFORM],
                    lods,
                    materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..Default::default() }],
                    frame_count: 1,
                    vertex_count: 4,
                    sub_models: vec![],
                },
            })
        })
        .expect("lazy static registration succeeds");

    assert!(ren.model_store().is_static(id), "lazily registered model must be static");
    let mesh = ren.model_store().get(id).unwrap().root.mesh;

    // Static model survives map teardown (`clear_dynamic_meshes`).
    ren.clear_dynamic_meshes();
    assert!(ren.model_store().is_static(id));
    assert!(ren.meshes().get(mesh).is_some());

    // Unregistering removes the ModelStore slot cleanly; next clear_dynamic_meshes reclaims its mesh.
    assert!(ren.unregister_model(id));
    assert!(!ren.unregister_model(id), "second unregister is a no-op");
    assert!(ren.model_store().get(id).is_none());
    ren.clear_dynamic_meshes();
    assert!(ren.meshes().get(mesh).is_none(), "unregistered mesh reclaimed on next teardown");
}

#[test]
fn effects_draw_never_mutates_static_model_store_or_models_pass_pieces() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{MaterialDrawOverride, ModelDrawState, ModelView};
    use super::super::shadows::static_shadow_mesh;
    use super::super::textures::{Image, TextureLoad};
    use super::super::{RecordTarget, Renderer};

    let mut ren = Renderer::new();
    let loaded = ren.load_gltf(&multi_material_hierarchy_gltf(), None, &[]).expect("load glTF");
    let static_id = ren.model_store.insert(loaded);
    assert!(ren.model_store().is_static(static_id));

    let tex_static = Some(
        ren.texture_library()
            .textures()
            .insert(Image { width: 1, height: 1, rgba: vec![200, 180, 160, 255] }, TextureLoad::default()),
    );
    let tex_effect = Some(
        ren.texture_library()
            .textures()
            .insert(Image { width: 1, height: 1, rgba: vec![255, 64, 0, 255] }, TextureLoad::default()),
    );
    assert_ne!(tex_static, tex_effect);
    let held = |ren: &mut Renderer, tex| {
        Some(MaterialTexture::current(ren.texture_library().animated().insert(vec![tex], TextureStage::default())))
    };
    let (held_static, held_effect) = (held(&mut ren, tex_static), held(&mut ren, tex_effect));

    let snapshot_static = {
        let m = ren.model_store().get(static_id).unwrap();
        (m.root.mesh, m.root.sub_models.len(), m.root.materials.clone())
    };

    let mut world = super::super::gltf_mesh::IDENTITY_TRANSFORM;
    world[1][3] = 20.0;
    let view = ModelView::default();
    let baseline_draw = ModelDrawState {
        world_transform: Some(world),
        materials: vec![
            MaterialDrawOverride { diffuse: Some([0.8, 0.7, 0.6]), texture: Some(held_static), ..Default::default() },
            MaterialDrawOverride { diffuse: Some([0.4, 0.5, 0.6]), texture: Some(held_static), ..Default::default() },
        ],
        ..ModelDrawState::default()
    };

    // Frame 1: record the static model in RecordTarget::Models and capture its baseline pieces.
    ren.begin_frame((64, 64));
    assert!(
        ren.record_model_for(RecordTarget::Models, static_id, &baseline_draw, &view, 1.0, ModelState::default()) > 0
    );
    let baseline_pieces = ren.frame_mut().unwrap().models.pieces.clone();
    assert!(!baseline_pieces.is_empty());
    assert_eq!(baseline_pieces[0].texture, tex_static);
    assert_eq!(baseline_pieces[0].diffuse, [0.8, 0.7, 0.6, 1.0]);

    // Draw the same static model through RecordTarget::Effects with a dynamic mesh key and modified material overrides.
    let effect_key = MeshKey {
        name: b"volcano_effect_uv_scroll".to_vec(),
        vertices: 4,
        frames: 1,
        polygons: 2,
        content_hash: 0xcafe,
        ..MeshKey::default()
    };
    let effect_id = ren
        .sync_dynamic_model(Some(static_id), std::slice::from_ref(&effect_key), |meshes| {
            let mesh = meshes.id(effect_key.clone(), static_shadow_mesh);
            let lods = meshes.get(mesh).unwrap().lods.clone();
            Some(LoadedModel {
                root: LoadedNode {
                    mesh,
                    key: effect_key.clone(),
                    name: b"volcano_effect_uv_scroll".to_vec(),
                    center: [0.0; 3],
                    frame_radii: vec![2.0],
                    frame_boxes: vec![ModelBounds::UNIT],
                    internal_transforms: vec![super::super::gltf_mesh::IDENTITY_TRANSFORM],
                    lods,
                    materials: vec![LoadedMaterial {
                        lod_ranges: vec![(0, 2)],
                        diffuse: [1.0, 0.2, 0.0],
                        ..Default::default()
                    }],
                    frame_count: 1,
                    vertex_count: 4,
                    sub_models: vec![],
                },
            })
        })
        .expect("dynamic effect model synced");
    assert_ne!(effect_id, static_id);
    assert!(ren.model_store().is_dynamic(effect_id));

    let effect_draw = ModelDrawState {
        world_transform: Some(world),
        opacity: 0.5,
        materials: vec![MaterialDrawOverride {
            diffuse: Some([1.0, 0.1, 0.0]),
            texture: Some(held_effect),
            ..Default::default()
        }],
        ..ModelDrawState::default()
    };
    assert!(
        ren.record_model_for(RecordTarget::Effects, effect_id, &effect_draw, &view, 1.0, ModelState::default()) > 0
    );
    {
        let effect_pieces = &ren.frame_mut().unwrap().effects.models.pieces;
        assert_eq!(effect_pieces.len(), 1);
        assert_eq!(effect_pieces[0].texture, tex_effect);
        assert_eq!(effect_pieces[0].diffuse, [1.0, 0.1, 0.0, 0.5]);
    }
    ren.end_frame();

    // Verify static ModelStore entry was untouched by the Effects draw.
    assert!(ren.model_store().is_static(static_id));
    {
        let m = ren.model_store().get(static_id).unwrap();
        assert_eq!(m.root.mesh, snapshot_static.0);
        assert_eq!(m.root.sub_models.len(), snapshot_static.1);
        assert_eq!(m.root.materials, snapshot_static.2);
    }

    // Frame 2 (and after clear_dynamic_meshes): subsequent RecordTarget::Models pieces are identical to baseline.
    ren.clear_dynamic_meshes();
    ren.begin_frame((64, 64));
    assert!(
        ren.record_model_for(RecordTarget::Models, static_id, &baseline_draw, &view, 1.0, ModelState::default()) > 0
    );
    let after_pieces = ren.frame_mut().unwrap().models.pieces.clone();
    assert_eq!(after_pieces, baseline_pieces, "Effects draw must not alter subsequent Models-pass pieces");
    ren.end_frame();
}

/// Regression proof for the `two-games` static-draw-share invariant vs `0acc2ec91`:
/// - On `0acc2ec91`, `Renderer::clear_meshes()` called `self.model_store.clear()`, wiping persistent static
///   `ModelStore` entries between Game 1 and Game 2 so Game 2's `is_static(static_id)` dropped to `false` and
///   `static_draws` dropped to `0` (`SCENE assert_static_draws: expected static_draws > 0 in game 2`).
/// - With `clear_dynamic_meshes()`, Game 2 retains all persistent static entries with 0 steady-frame rebuilds.
#[test]
fn two_games_clear_dynamic_meshes_preserves_static_draw_share_unlike_0acc2ec91() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds, IDENTITY_TRANSFORM};
    use super::super::model_store::{ModelDrawState, ModelStore, ModelView};
    use super::super::shadows::static_shadow_mesh;
    use super::super::{RecordTarget, Renderer};

    let mut world = IDENTITY_TRANSFORM;
    world[1][3] = 20.0;
    let view = ModelView::default();
    let draw = ModelDrawState { world_transform: Some(world), ..ModelDrawState::default() };
    let make_loaded = |meshes: &mut MeshTable, name: &[u8], tag: u64| {
        let key = MeshKey {
            name: name.to_vec(),
            vertices: 4,
            frames: 1,
            polygons: 2,
            content_hash: tag,
            ..Default::default()
        };
        let mesh = meshes.id(key.clone(), static_shadow_mesh);
        let lods = meshes.get(mesh).unwrap().lods.clone();
        LoadedModel {
            root: LoadedNode {
                mesh,
                key,
                name: name.to_vec(),
                center: [0.0; 3],
                frame_radii: vec![1.0],
                frame_boxes: vec![ModelBounds::UNIT],
                internal_transforms: vec![IDENTITY_TRANSFORM],
                lods,
                materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..Default::default() }],
                frame_count: 1,
                vertex_count: 4,
                sub_models: vec![],
            },
        }
    };

    // 1. Current behavior (`clear_dynamic_meshes` between Game 1 and Game 2): static entry survives and draws.
    let mut ren = Renderer::new();
    let static_id =
        ren.register_static_loaded(|meshes| Some(make_loaded(meshes, b"town_center", 0xA1))).expect("register static");
    assert!(ren.model_store().is_static(static_id));

    ren.begin_frame((64, 64));
    let g1_pieces = ren.record_model_for(RecordTarget::Models, static_id, &draw, &view, 1.0, ModelState::default());
    assert!(g1_pieces > 0, "Game 1 static draw produces pieces");
    ren.end_frame();

    // Map teardown between Game 1 and Game 2.
    ren.clear_dynamic_meshes();
    assert!(ren.model_store().is_static(static_id), "Game 2 retains persistent static ModelId");
    ren.begin_frame((64, 64));
    let g2_pieces = ren.record_model_for(RecordTarget::Models, static_id, &draw, &view, 1.0, ModelState::default());
    assert_eq!(g2_pieces, g1_pieces, "Game 2 retains 100% of Game 1 static draw pieces");
    ren.end_frame();

    // 2. Contrast with `0acc2ec91`'s `ModelStore::clear()` (which reset the whole store): clearing the whole store
    //    invalidates `static_id`, so Game 2's static check returns `false` and `static_draws` drops to 0.
    let mut legacy_meshes = MeshTable::default();
    let mut legacy_store = ModelStore::default();
    let legacy_static = legacy_store.insert(make_loaded(&mut legacy_meshes, b"town_center", 0xA1));
    assert!(legacy_store.is_static(legacy_static));
    legacy_store = ModelStore::default();
    assert!(!legacy_store.is_static(legacy_static), "0acc2ec91 ModelStore::clear drops static entry between games");
    assert!(legacy_store.get(legacy_static).is_none());
}

//! The store of models: the walk over a hierarchy, the choice of a level, materials and shadows.

use super::*;

fn unit_quad_mesh(
    table: &mut MeshTable,
    name: &[u8],
    lods_tris: &[u32],
) -> (MeshId, MeshKey, Vec<std::ops::Range<u32>>) {
    let vertices = vec![
        ModelVertex { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], color: 0xffff_ffff, uv: [0.0, 0.0] },
        ModelVertex { position: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], color: 0xffff_ffff, uv: [1.0, 0.0] },
        ModelVertex { position: [1.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], color: 0xffff_ffff, uv: [1.0, 1.0] },
        ModelVertex { position: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], color: 0xffff_ffff, uv: [0.0, 1.0] },
    ];
    let mut indices = Vec::new();
    let mut lods = Vec::new();
    for &tris in lods_tris {
        let start = indices.len() as u32;
        for _ in 0..tris {
            indices.extend_from_slice(&[0, 1, 2]);
        }
        lods.push(start..indices.len() as u32);
    }
    let mut h = MeshHasher::default();
    for &b in name {
        h.write_u32(u32::from(b));
    }
    for &t in lods_tris {
        h.write_u32(t);
    }
    let key = MeshKey {
        name: name.to_vec(),
        path: vec![],
        vertices: 4,
        frames: 1,
        polygons: lods_tris.first().copied().unwrap_or(0),
        content_hash: h.finish(),
    };
    let data = MeshData { vertex_count: 4, frame_count: 1, vertices, indices, lods: lods.clone() };
    let id = table.id(key.clone(), || data);
    (id, key, lods)
}

#[test]
fn model_store_multi_node_hierarchy_walk_composes_transforms_and_culls_without_gemodel() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{ModelDrawState, ModelStore, ModelView};

    let mut meshes = MeshTable::default();
    let (m_root, k_root, l_root) = unit_quad_mesh(&mut meshes, b"root", &[4]);
    let (m_hidden, k_hidden, l_hidden) = unit_quad_mesh(&mut meshes, b"hidden", &[2]);
    let (m_grand, k_grand, l_grand) = unit_quad_mesh(&mut meshes, b"grand", &[3]);
    let (m_sib, k_sib, l_sib) = unit_quad_mesh(&mut meshes, b"sib", &[1]);

    let make_node = |mesh, key, lods, center, radius, tx, mats, subs| LoadedNode {
        mesh,
        key,
        name: vec![],
        center,
        frame_radii: vec![radius],
        frame_boxes: vec![ModelBounds::UNIT],
        internal_transforms: vec![translate(tx)],
        lods,
        materials: mats,
        frame_count: 1,
        vertex_count: 4,
        sub_models: subs,
    };

    // Root at y=50 (visible), child 0 shifted behind camera (y=-1000 -> invisible) with grandchild shifted back into view,
    // child 1 visible. Root has 2 materials (second has 0 polygons -> skipped).
    let mut behind = translate(1.0);
    behind[1][3] = -1000.0;
    let mut back_in = translate(3.0);
    back_in[1][3] = 1000.0;

    let grandchild = make_node(
        m_grand,
        k_grand,
        l_grand,
        [0.0, 0.0, 0.0],
        2.0,
        3.0,
        vec![LoadedMaterial { lod_ranges: vec![(0, 3)], diffuse: [0.2, 0.4, 0.8], ..LoadedMaterial::default() }],
        vec![],
    );
    let mut hidden_child = make_node(
        m_hidden,
        k_hidden,
        l_hidden,
        [0.0, 0.0, 0.0],
        1.0,
        1.0,
        vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..LoadedMaterial::default() }],
        vec![grandchild],
    );
    hidden_child.internal_transforms[0] = behind;
    hidden_child.sub_models[0].internal_transforms[0] = back_in;

    let sibling = make_node(
        m_sib,
        k_sib,
        l_sib,
        [0.0, 0.0, 0.0],
        2.0,
        2.0,
        vec![LoadedMaterial { lod_ranges: vec![(0, 1)], diffuse: [0.0, 1.0, 0.0], ..LoadedMaterial::default() }],
        vec![],
    );

    let mut root_xf = translate(10.0);
    root_xf[1][3] = 50.0;
    let mut root = make_node(
        m_root,
        k_root,
        l_root,
        [0.0, 0.0, 0.0],
        5.0,
        10.0,
        vec![
            LoadedMaterial { lod_ranges: vec![(0, 4)], diffuse: [1.0, 0.0, 0.0], ..LoadedMaterial::default() },
            LoadedMaterial { lod_ranges: vec![(0, 0)], ..LoadedMaterial::default() },
        ],
        vec![hidden_child, sibling],
    );
    root.internal_transforms[0] = root_xf;

    let mut store = ModelStore::default();
    let model_id = store.insert(LoadedModel { root });
    let view = ModelView::default();
    let mut dest = ModelDraws::default();

    // Walk using internal_transforms directly (world_transform: None) — zero GEModel!
    let emitted = store
        .record_model(
            model_id,
            &ModelDrawState::default(),
            &view,
            1.0,
            ModelState::default(),
            &meshes,
            &AnimatedTextures::default(),
            &mut dest,
        )
        .expect("model registered");
    assert_eq!(emitted, 3, "root mat0, grandchild (through invisible child 0), sibling");
    assert_eq!(dest.pieces[0].mesh, m_root);
    assert_eq!(dest.pieces[0].world[0][3], 10.0);
    assert_eq!(dest.pieces[0].diffuse, [1.0, 0.0, 0.0, 1.0]);

    assert_eq!(dest.pieces[1].mesh, m_grand);
    assert_eq!(dest.pieces[1].world[0][3], 14.0, "10 + 1 + 3 composed through invisible parent");
    assert_eq!(dest.pieces[1].world[1][3], 50.0, "50 - 1000 + 1000");
    assert_eq!(dest.pieces[1].diffuse, [0.2, 0.4, 0.8, 1.0]);

    assert_eq!(dest.pieces[2].mesh, m_sib);
    assert_eq!(dest.pieces[2].world[0][3], 12.0, "10 + 2");
    assert_eq!(dest.pieces[2].diffuse, [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn model_store_lod_selection_and_orthographic_culling() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{ModelDrawState, ModelStore, ModelView};

    let mut meshes = MeshTable::default();
    // 3 LODs on root (4, 2, 1 triangles) and 2 LODs on sub-model (3, 1 triangles)
    let (m_root, k_root, l_root) = unit_quad_mesh(&mut meshes, b"lod_root", &[4, 2, 1]);
    let (m_sub, k_sub, l_sub) = unit_quad_mesh(&mut meshes, b"lod_sub", &[3, 1]);

    let sub = LoadedNode {
        mesh: m_sub,
        key: k_sub,
        name: b"sub".to_vec(),
        center: [0.0; 3],
        frame_radii: vec![1.0],
        frame_boxes: vec![ModelBounds { min: [-1.0, -1.0, -1.0], max: [1.0, 1.0, 1.0] }],
        internal_transforms: vec![IDENTITY],
        lods: l_sub,
        materials: vec![LoadedMaterial { lod_ranges: vec![(0, 3), (0, 1)], ..LoadedMaterial::default() }],
        frame_count: 1,
        vertex_count: 4,
        sub_models: vec![],
    };
    let root = LoadedNode {
        mesh: m_root,
        key: k_root,
        name: b"root".to_vec(),
        center: [0.0; 3],
        frame_radii: vec![10.0],
        frame_boxes: vec![ModelBounds { min: [-1.0, -1.0, -1.0], max: [1.0, 1.0, 1.0] }],
        internal_transforms: vec![IDENTITY],
        lods: l_root.clone(),
        materials: vec![LoadedMaterial { lod_ranges: vec![(0, 4), (0, 2), (0, 1)], ..LoadedMaterial::default() }],
        frame_count: 1,
        vertex_count: 4,
        sub_models: vec![sub],
    };

    let mut store = ModelStore::default();
    let id = store.insert(LoadedModel { root });
    let view = ModelView::default();

    // Near camera (y=20 -> large pixel_size -> LOD 0: 4 tris = 12 indices)
    let mut near_xf = IDENTITY;
    near_xf[1][3] = 20.0;
    let mut draws = ModelDraws::default();
    let draw_near = ModelDrawState { world_transform: Some(near_xf), ..ModelDrawState::default() };
    store.record_model(
        id,
        &draw_near,
        &view,
        100.0,
        ModelState::default(),
        &meshes,
        &AnimatedTextures::default(),
        &mut draws,
    );
    assert_eq!(draws.pieces.len(), 2);
    assert_eq!(draws.pieces[0].indices, l_root[0].start..l_root[0].start + 12, "near root picks LOD 0");
    assert_eq!(draws.pieces[1].indices, 0..9, "sub-model always draws LOD 0");

    // Far camera (y=5000 -> tiny pixel_size -> coarsest LOD 2: 1 tri = 3 indices)
    let mut far_xf = IDENTITY;
    far_xf[1][3] = 5000.0;
    let mut far_draws = ModelDraws::default();
    let draw_far = ModelDrawState { world_transform: Some(far_xf), ..ModelDrawState::default() };
    store.record_model(
        id,
        &draw_far,
        &view,
        1000.0,
        ModelState::default(),
        &meshes,
        &AnimatedTextures::default(),
        &mut far_draws,
    );
    assert_eq!(far_draws.pieces.len(), 2);
    assert_eq!(far_draws.pieces[0].indices, l_root[2].start..l_root[2].start + 3, "far root picks LOD 2");
    assert_eq!(far_draws.pieces[1].indices, 0..9, "sub-model still draws LOD 0");

    // Orthographic culling: inside vs outside ortho_rect [-100..100]
    let ortho_view = ModelView { orthographic: true, ..ModelView::default() };
    let mut ortho_in = ModelDraws::default();
    store.record_model(
        id,
        &draw_near,
        &ortho_view,
        1.0,
        ModelState::default(),
        &meshes,
        &AnimatedTextures::default(),
        &mut ortho_in,
    );
    assert_eq!(ortho_in.pieces.len(), 2, "inside ortho rect is visible");

    let mut outside_xf = IDENTITY;
    outside_xf[0][3] = 500.0;
    outside_xf[1][3] = 20.0;
    let mut ortho_out = ModelDraws::default();
    let draw_out = ModelDrawState { world_transform: Some(outside_xf), ..ModelDrawState::default() };
    store.record_model(
        id,
        &draw_out,
        &ortho_view,
        1.0,
        ModelState::default(),
        &meshes,
        &AnimatedTextures::default(),
        &mut ortho_out,
    );
    assert_eq!(ortho_out.pieces.len(), 0, "outside ortho rect is culled");
}

#[test]
fn model_store_material_overrides_specular_and_handle_lifecycle() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{MaterialDrawOverride, ModelDrawState, ModelStore, ModelView};

    let mut meshes = MeshTable::default();
    let mut textures = Textures::default();
    let tex_default = textures.insert(
        super::super::textures::Image { width: 1, height: 1, rgba: vec![255, 255, 255, 255] },
        super::super::textures::TextureLoad::default(),
    );
    let tex_override = textures.insert(
        super::super::textures::Image { width: 1, height: 1, rgba: vec![0, 255, 0, 255] },
        super::super::textures::TextureLoad::default(),
    );

    let mut animated = AnimatedTextures::default();
    let stage = TextureStage {
        mip_map_bias: -1.0,
        address_mode: AddressMode::Clamp,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Texture,
    };
    let anim_default = MaterialTexture::current(animated.insert(vec![Some(tex_default)], stage));
    let mirror = TextureStage { address_mode: AddressMode::Mirror, ..TextureStage::default() };
    let anim_override = MaterialTexture::current(animated.insert(vec![Some(tex_override)], mirror));

    let (mesh, key, lods) = unit_quad_mesh(&mut meshes, b"mat_test", &[2]);
    let root = LoadedNode {
        mesh,
        key,
        name: b"mat_test".to_vec(),
        center: [0.0; 3],
        frame_radii: vec![2.0],
        frame_boxes: vec![ModelBounds::UNIT],
        internal_transforms: vec![{
            let mut m = IDENTITY;
            m[1][3] = 10.0;
            m
        }],
        lods,
        materials: vec![LoadedMaterial {
            lod_ranges: vec![(0, 2)],
            texture: Some(anim_default),
            diffuse: [0.8, 0.6, 0.4],
            opacity: 0.5,
            specular: [0.9, 0.9, 1.0],
            specular_power: 16.0,
            ..LoadedMaterial::default()
        }],
        frame_count: 1,
        vertex_count: 4,
        sub_models: vec![],
    };

    let mut store = ModelStore::default();
    let id = store.insert(LoadedModel { root: root.clone() });
    assert!(store.is_static(id));
    assert!(!store.is_dynamic(id));

    let view = ModelView::default();
    let mut draws = ModelDraws::default();
    let draw = ModelDrawState { opacity: 0.5, ..ModelDrawState::default() };
    store.record_model(id, &draw, &view, 1.0, ModelState::default(), &meshes, &animated, &mut draws);
    let p = &draws.pieces[0];
    assert_eq!(p.texture, Some(tex_default));
    assert_eq!(p.diffuse, [0.8, 0.6, 0.4, 0.25], "material opacity * model opacity");
    assert_eq!(p.specular, [0.9, 0.9, 1.0]);
    assert_eq!(p.specular_power, 16.0);
    assert_eq!(p.mip_map_bias, -1.0);
    assert_eq!(p.address_mode, AddressMode::Clamp);
    assert_eq!(p.color_mode, StageOp::Modulate);
    assert_eq!(p.alpha_mode, StageOp::Texture);

    // Runtime MaterialDrawOverride overrides selected fields while keeping others
    let mut ov_draws = ModelDraws::default();
    let ov_draw = ModelDrawState {
        materials: vec![MaterialDrawOverride {
            texture: Some(Some(anim_override)),
            diffuse: Some([0.1, 0.2, 0.3]),
            specular: Some([1.0, 0.5, 0.0]),
            specular_power: Some(32.0),
            ..MaterialDrawOverride::default()
        }],
        ..ModelDrawState::default()
    };
    store.record_model(id, &ov_draw, &view, 1.0, ModelState::default(), &meshes, &animated, &mut ov_draws);
    let q = &ov_draws.pieces[0];
    assert_eq!(q.texture, Some(tex_override));
    assert_eq!(q.mip_map_bias, 0.0, "the override texture's own stage");
    assert_eq!(q.diffuse, [0.1, 0.2, 0.3, 0.5]);
    assert_eq!(q.specular, [1.0, 0.5, 0.0]);
    assert_eq!(q.specular_power, 32.0);
    assert_eq!(q.address_mode, AddressMode::Mirror);

    // Dynamic entry is NOT static; remove and clear invalidate generational ModelIds without aliasing
    let dyn_id = store.insert_dynamic(LoadedModel { root: root.clone() });
    assert!(store.is_dynamic(dyn_id));
    assert!(!store.is_static(dyn_id));
    assert!(store.remove(id).is_some());
    assert!(!store.is_static(id));
    assert!(store.get(id).is_none());
    assert!(store.remove(id).is_none());

    // After clear_dynamic(), previously issued dynamic ModelIds stay stale even when slots are reused
    store.clear_dynamic();
    assert!(store.get(dyn_id).is_none());
    assert!(!store.is_dynamic(dyn_id));
    let fresh_id = store.insert(LoadedModel { root });
    assert_ne!(fresh_id, id);
    assert_ne!(fresh_id, dyn_id);
    assert!(store.is_static(fresh_id));
    assert!(store.get(dyn_id).is_none());
}

#[test]
fn model_store_record_model_and_shadow_render_on_gpu() {
    use super::super::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use super::super::model_store::{MaterialDrawOverride, ModelDrawState, ModelView, NodeOverride};
    use super::super::shadows::{shadow_state, static_shadow_mesh};
    use super::super::{Pass, RecordTarget, Renderer};

    let Some(gpu) = test_gpu::fallback() else { return };
    let size = 16;
    let (color, depth) = test_gpu::target(&gpu, (size, size));
    let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
    let targets = FrameTargets {
        device: &gpu.device,
        queue: &gpu.queue,
        color: &color_view,
        color_format: color.format(),
        depth: Some(&depth_view),
        physical: (size, size),
        logical: (size, size),
        commands: &FrameCommands::immediate(),
    };

    let mut ren = Renderer::new();
    // Register multi-material glTF hierarchy in Renderer's ModelStore
    let loaded = ren.load_gltf(&multi_material_hierarchy_gltf(), None, &[]).expect("load glTF");
    let model_id = ren.model_store.insert(loaded);

    // Register procedural shadow quad in Renderer's ModelStore
    let shadow_data = static_shadow_mesh();
    let shadow_key =
        MeshKey { name: b"shadow_quad".to_vec(), vertices: 4, frames: 1, polygons: 2, ..MeshKey::default() };
    let meshes = ren.meshes();
    let shadow_mesh = meshes.id(shadow_key.clone(), || shadow_data);
    let shadow_model = LoadedModel {
        root: LoadedNode {
            mesh: shadow_mesh,
            key: shadow_key,
            name: b"shadow_quad".to_vec(),
            center: [0.0; 3],
            frame_radii: vec![1.0],
            frame_boxes: vec![ModelBounds { min: [-0.5, -0.5, 0.0], max: [0.5, 0.5, 0.0] }],
            internal_transforms: vec![IDENTITY],
            lods: vec![0..6],
            materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..LoadedMaterial::default() }],
            frame_count: 1,
            vertex_count: 4,
            sub_models: vec![],
        },
    };
    let shadow_id = ren.model_store.insert(shadow_model);

    let clip = [[2.0, 0.0, 0.0, -1.0], [0.0, 2.0, 0.0, -1.0], [0.0, 0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0]];
    let view = ModelView {
        orthographic: true,
        front_clip: -10.0,
        rear_clip: 10.0,
        ortho_rect: [-10.0, 10.0, 10.0, -10.0],
        ..ModelView::default()
    };

    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    {
        let frame = ren.begin_frame((size, size));
        frame.shadows.draws.camera_inverse = IDENTITY;
        frame.shadows.draws.camera_to_clip = clip;
        frame.shadows.draws.viewport = [0, 0, size, size];
        frame.models.camera_inverse = IDENTITY;
        frame.models.camera_to_clip = clip;
        frame.models.viewport = [0, 0, size, size];
    }

    // Record shadow via Renderer::record_model_for (centered at (0.5, 0.5) -> covers [0..1, 0..1], grey ambient)
    let mut shadow_xf = IDENTITY;
    shadow_xf[0][3] = 0.5;
    shadow_xf[1][3] = 0.5;
    let shadow_draw = ModelDrawState {
        world_transform: Some(shadow_xf),
        materials: vec![MaterialDrawOverride {
            diffuse: Some([0.5, 0.5, 0.5]),
            opacity: Some(1.0),
            ..Default::default()
        }],
        ..ModelDrawState::default()
    };
    assert_eq!(
        ren.record_model_for(RecordTarget::Shadows, shadow_id, &shadow_draw, &view, 1.0, shadow_state(None, 1.0)),
        1
    );
    assert!(ren.run_pass(Pass::Shadows, Some(&targets)));

    let px_shadow = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("shadow read-back");
    assert_eq!(pixel(&px_shadow, size, 8, 8), [128, 128, 128, 255], "shadow quad rendered via ModelStore");

    // Record glTF hierarchy via Renderer::record_model: root mat0 red, root mat1 blue, child_part green
    let lit =
        ModelState { lighting: Some(Lighting { ambient: [1.0, 1.0, 1.0], lights: vec![] }), ..ModelState::default() };
    let model_draw = ModelDrawState {
        materials: vec![
            MaterialDrawOverride { diffuse: Some([1.0, 0.0, 0.0]), ..Default::default() },
            MaterialDrawOverride { diffuse: Some([0.0, 0.0, 1.0]), ..Default::default() },
        ],
        node_overrides: vec![NodeOverride {
            path: vec![0],
            materials: vec![MaterialDrawOverride { diffuse: Some([0.0, 1.0, 0.0]), ..Default::default() }],
            ..NodeOverride::default()
        }],
        ..ModelDrawState::default()
    };
    assert_eq!(ren.record_model(model_id, &model_draw, &view, 1.0, lit), 3);
    assert!(ren.run_pass(Pass::Models, Some(&targets)));
    ren.end_frame();

    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("model read-back");
    assert_eq!(pixel(&px, size, 3, 2), [0, 0, 255, 255], "root mat0 red on upper-left (BGRA)");
    assert_eq!(pixel(&px, size, 12, 2), [255, 0, 0, 255], "root mat1 blue on upper-right (BGRA)");
    assert_eq!(pixel(&px, size, 2, 14), [0, 255, 0, 255], "child_part green on lower-left (BGRA)");
}

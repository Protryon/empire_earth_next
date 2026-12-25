//! Models read from glTF: materials, frames, levels of detail, and their pixels.

use super::*;

fn gltf_base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (chunk.get(1).copied().unwrap_or(0) as u32) << 8
            | chunk.get(2).copied().unwrap_or(0) as u32;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        }
    }
    out
}

/// Builds a glTF 2.0 model with a root mesh (2 materials = 2 triangles, 2 frames via morph target) and a child
/// sub-model mesh. In glTF Y-up space, under the AXES Z-up->Y-up wrapper `[1,0,0,0, 0,0,-1,0, 0,1,0,0, 0,0,0,1]`,
/// vertex `(x, y, z)` in glTF becomes `(x, -z, y)` in GE Z-up space.
pub(super) fn multi_material_hierarchy_gltf() -> Vec<u8> {
    let mut bin = Vec::new();
    let push_f32 = |buf: &mut Vec<u8>, vals: &[f32]| {
        for &v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    };
    let push_u16 = |buf: &mut Vec<u8>, vals: &[u16]| {
        for &v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    };

    // Primitive 0 (left half quad: 2 triangles covering x in [0.0, 0.5], y in [0.0, 1.0], z = 0.0)
    let p0_pos_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 1.0, 0.0]);
    let p0_nrm_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let p0_uv_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
    // Morph target delta: shift +0.5 along X for frame 1
    let p0_morph_off = bin.len();
    push_f32(&mut bin, &[0.5, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 0.0, 0.0]);
    let p0_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2, 0, 2, 3]);

    // Primitive 1 (right half quad: x in [0.5, 1.0], y in [0.0, 1.0], z = 0.0)
    let p1_pos_off = bin.len();
    push_f32(&mut bin, &[0.5, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.5, 1.0, 0.0]);
    let p1_nrm_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let p1_uv_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
    // Morph target delta: 0 for primitive 1
    let p1_morph_off = bin.len();
    push_f32(&mut bin, &[0.0; 12]);
    let p1_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2, 0, 2, 3]);

    // Child sub-model triangle
    let c_pos_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    let c_nrm_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let c_uv_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let c_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2]);
    bin.extend_from_slice(&[0, 0]); // pad to 4-byte alignment

    let total_len = bin.len();
    let b64 = gltf_base64(&bin);
    format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"#,
            r#""nodes":["#,
            r#"{{"name":"axes","matrix":[1,0,0,0,0,0,-1,0,0,1,0,0,0,0,0,1],"children":[1]}},"#,
            r#"{{"name":"root.001","mesh":0,"children":[2]}},"#,
            r#"{{"name":"child_part","mesh":1}}"#,
            r#"],"#,
            r#""meshes":["#,
            r#"{{"primitives":["#,
            r#"{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":4,"material":0,"targets":[{{"POSITION":3}}]}},"#,
            r#"{{"attributes":{{"POSITION":5,"NORMAL":6,"TEXCOORD_0":7}},"indices":9,"material":1,"targets":[{{"POSITION":8}}]}}"#,
            r#"]}},"#,
            r#"{{"primitives":[{{"attributes":{{"POSITION":10,"NORMAL":11,"TEXCOORD_0":12}},"indices":13,"material":0}}]}}"#,
            r#"],"#,
            r#""materials":["#,
            r#"{{"name":"mat_a","pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}},"extras":{{"ee_textureIndex":3}}}},"#,
            r#"{{"name":"mat_b","pbrMetallicRoughness":{{"baseColorTexture":{{"index":1}}}},"extras":{{"ee_textureIndex":5}}}}"#,
            r#"],"#,
            r#""textures":[{{"source":0}},{{"source":1}}],"#,
            r#""images":[{{"uri":"tex_a.png"}},{{"uri":"tex_b.png"}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},"#,
            r#"{{"bufferView":3,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}},"#,
            r#"{{"bufferView":5,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":6,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":7,"componentType":5126,"count":4,"type":"VEC2"}},"#,
            r#"{{"bufferView":8,"componentType":5126,"count":4,"type":"VEC3"}},"#,
            r#"{{"bufferView":9,"componentType":5123,"count":6,"type":"SCALAR"}},"#,
            r#"{{"bufferView":10,"componentType":5126,"count":3,"type":"VEC3"}},"#,
            r#"{{"bufferView":11,"componentType":5126,"count":3,"type":"VEC3"}},"#,
            r#"{{"bufferView":12,"componentType":5126,"count":3,"type":"VEC2"}},"#,
            r#"{{"bufferView":13,"componentType":5123,"count":3,"type":"SCALAR"}}"#,
            r#"],"#,
            r#""bufferViews":["#,
            r#"{{"buffer":0,"byteOffset":{p0_pos_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p0_nrm_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p0_uv_off},"byteLength":32}},"#,
            r#"{{"buffer":0,"byteOffset":{p0_morph_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p0_idx_off},"byteLength":12}},"#,
            r#"{{"buffer":0,"byteOffset":{p1_pos_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p1_nrm_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p1_uv_off},"byteLength":32}},"#,
            r#"{{"buffer":0,"byteOffset":{p1_morph_off},"byteLength":48}},"#,
            r#"{{"buffer":0,"byteOffset":{p1_idx_off},"byteLength":12}},"#,
            r#"{{"buffer":0,"byteOffset":{c_pos_off},"byteLength":36}},"#,
            r#"{{"buffer":0,"byteOffset":{c_nrm_off},"byteLength":36}},"#,
            r#"{{"buffer":0,"byteOffset":{c_uv_off},"byteLength":24}},"#,
            r#"{{"buffer":0,"byteOffset":{c_idx_off},"byteLength":6}}"#,
            r#"],"#,
            r#""buffers":[{{"byteLength":{total_len},"uri":"data:application/octet-stream;base64,{b64}"}}]}}"#
        ),
        p0_pos_off = p0_pos_off,
        p0_nrm_off = p0_nrm_off,
        p0_uv_off = p0_uv_off,
        p0_morph_off = p0_morph_off,
        p0_idx_off = p0_idx_off,
        p1_pos_off = p1_pos_off,
        p1_nrm_off = p1_nrm_off,
        p1_uv_off = p1_uv_off,
        p1_morph_off = p1_morph_off,
        p1_idx_off = p1_idx_off,
        c_pos_off = c_pos_off,
        c_nrm_off = c_nrm_off,
        c_uv_off = c_uv_off,
        c_idx_off = c_idx_off,
        total_len = total_len,
        b64 = b64,
    )
    .into_bytes()
}

#[test]
fn gltf_loads_multi_material_morph_and_submodel_into_meshtable() {
    let bytes = multi_material_hierarchy_gltf();
    let mut table = MeshTable::default();
    let loaded = table.load_gltf(&bytes, None, &[]).expect("valid glTF loads straight into MeshTable");

    assert_eq!(loaded.mesh_count(), 2, "root + 1 sub-model");
    assert_eq!(table.len(), 2);
    assert_eq!(loaded.root.name, b"root");
    assert_eq!(loaded.root.key.path, Vec::<u32>::new());
    assert_eq!(loaded.root.frame_count, 2);
    assert_eq!(loaded.root.vertex_count, 8);
    assert_eq!(loaded.root.lods, vec![0..12]);
    assert!(table.contains_key(&loaded.root.key));

    // Materials: 2 primitives, 2 triangles each
    assert_eq!(loaded.root.materials.len(), 2);
    assert_eq!(loaded.root.materials[0].name, b"mat_a");
    assert_eq!(loaded.root.materials[0].texture_filename, b"tex_a");
    assert_eq!(loaded.root.materials[0].texture_index, 3);
    assert_eq!(loaded.root.materials[0].lod_ranges, vec![(0, 2)]);
    assert_eq!((loaded.root.materials[0].vertex_start, loaded.root.materials[0].vertex_count), (0, 4));

    assert_eq!(loaded.root.materials[1].name, b"mat_b");
    assert_eq!(loaded.root.materials[1].texture_filename, b"tex_b");
    assert_eq!(loaded.root.materials[1].texture_index, 5);
    assert_eq!(loaded.root.materials[1].lod_ranges, vec![(2, 2)]);
    assert_eq!((loaded.root.materials[1].vertex_start, loaded.root.materials[1].vertex_count), (4, 4));

    // Sub-model hierarchy
    let child = loaded.node_at(&[0]).expect("sub-model at [0]");
    assert_eq!(child.name, b"child_part");
    assert_eq!(child.key.path, vec![0]);
    assert_eq!(child.vertex_count, 3);
    assert!(loaded.node_at(&[1]).is_none());

    // Re-loading the same glTF reuses cached MeshIds without duplicating entries
    let again = table.load_gltf(&bytes, None, &[]).expect("second load hits cache");
    assert_eq!(again.root.mesh, loaded.root.mesh);
    assert_eq!(again.node_at(&[0]).unwrap().mesh, child.mesh);
    assert_eq!(table.len(), 2);

    // Inspect decoded MeshData: frame 0 vs frame 1 morph target
    let data = table.take_data(loaded.root.mesh).expect("root data present");
    assert_eq!(data.vertices.len(), 16, "8 vertices x 2 frames");
    assert_eq!(data.vertices[0].position, [0.0, 0.0, 0.0]);
    assert_eq!(data.vertices[0].color, 0xffff_ffff);
    assert_eq!(data.vertices[0].normal, [0.0, 0.0, 1.0]);
    assert_eq!(data.vertices[1].uv, [1.0, 0.0]);
    // Frame 1 vertex 0 shifted by +0.5 along X
    assert_eq!(data.vertices[8].position, [0.5, 0.0, 0.0]);
    // Material 1 vertices (4..8) have zero morph delta
    assert_eq!(data.vertices[4].position, [0.5, 0.0, 0.0]);
    assert_eq!(data.vertices[12].position, [0.5, 0.0, 0.0]);

    // Malformed glTF is refused cleanly
    assert!(table.load_gltf(b"not a gltf", None, &[]).is_err());
}

#[test]
fn gltf_shared_frames_lods_and_engine_preload_behavior() {
    use super::super::gltf_mesh::cem_to_mesh;
    use super::super::Renderer;
    use ee_base::math::types::{Ge3DPoint, GeVector};
    use ee_sim::geom::model_store::{CemFrame, CemMaterial, CemModel, CemPolygons, Counts};

    // Shared frame test: frame 0 aliases frame 1 (`shared = [(0, 1)]`)
    let bytes = multi_material_hierarchy_gltf();
    let mut table = MeshTable::default();
    let loaded = table.load_gltf(&bytes, None, &[(0, 1)]).expect("shared-frame glTF loads");
    let data = table.take_data(loaded.root.mesh).expect("data");
    // Frame 0 aliased to frame 1: both frame 0 and frame 1 have frame 1's morphed vertex 0 (x = 0.5)
    assert_eq!(data.vertices[0].position, [0.5, 0.0, 0.0]);
    assert_eq!(data.vertices[8].position, [0.5, 0.0, 0.0]);

    // Multi-LOD CemModel conversion
    let cem = CemModel {
        result: Ok(()),
        counts: Some(Counts { polygon: 2, vertex: 4, tag_point: 0, material: 1, frame: 1, sub_model: 0, lod: 2 }),
        name: b"lod_test".to_vec(),
        center: Ge3DPoint::new(0.5, 0.5, 0.0),
        lods: vec![
            CemPolygons { created: None, indices: vec![0, 1, 2, 0, 2, 3] },
            CemPolygons { created: Some(1), indices: vec![0, 1, 3] },
        ],
        materials: vec![CemMaterial {
            name: b"m0".to_vec(),
            texture_index: 1,
            lod_ranges: vec![(0, 2), (0, 1)],
            vertex_start: 0,
            vertex_count: 4,
            texture_filename: b"t0".to_vec(),
        }],
        tag_point_names: vec![],
        frames: vec![CemFrame {
            radius: 1.0,
            target: 0,
            points: vec![
                Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
                Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 },
                Ge3DPoint { x: 1.0, y: 1.0, z: 0.0 },
                Ge3DPoint { x: 0.0, y: 1.0, z: 0.0 },
            ],
            normals: vec![GeVector { x: 0.0, y: 0.0, z: 1.0 }; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            tag_points: vec![],
            transform: ee_base::math::types::GeTransformation::IDENTITY,
            bbox: [Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 }, Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 }],
        }],
        sub_models: vec![],
    };
    let (key, mesh_data) = cem_to_mesh(&cem, &[], &[]).expect("multi-LOD cem_to_mesh");
    assert_eq!(mesh_data.lods, vec![0..6, 6..9]);
    assert_eq!(mesh_data.indices, vec![0, 1, 2, 0, 2, 3, 0, 1, 3]);

    // Renderer::preload_cem_model preloads straight into MeshTable
    let mut wgpu_ren = Renderer::new();
    let preloaded = wgpu_ren.preload_cem_model(&cem, &[]).expect("Wgpu preloads straight into MeshTable");
    assert_eq!(preloaded.root.key, key);
    assert_eq!(preloaded.root.lods, vec![0..6, 6..9]);
    assert_eq!(preloaded.root.materials[0].lod_ranges, vec![(0, 2), (0, 1)]);
}

#[test]
fn gltf_loaded_directly_renders_on_gpu_with_frame_blending() {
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

    // Load glTF directly into MeshTable (no model cache meshes)
    let bytes = multi_material_hierarchy_gltf();
    let mut meshes = MeshTable::default();
    let textures = TextureLibrary::default();
    let mut pass = ModelPass::default();
    let loaded = meshes.load_gltf(&bytes, None, &[]).expect("direct glTF load");
    let root = &loaded.root;
    let mat0 = &root.materials[0];
    let mat1 = &root.materials[1];

    let mut d = ModelDraws {
        camera_inverse: IDENTITY,
        camera_to_clip: [[2.0, 0.0, 0.0, -1.0], [0.0, 2.0, 0.0, -1.0], [0.0, 0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0]],
        viewport: [0, 0, size, size],
        ..ModelDraws::default()
    };
    let lit = d.state(ModelState {
        lighting: Some(Lighting { ambient: [1.0, 1.0, 1.0], lights: vec![] }),
        ..ModelState::default()
    });
    let make_piece =
        |mat: &super::super::gltf_mesh::LoadedMaterial, rgb: [f32; 3], frame: u32, next_frame: u32, frac: f32| {
            let (poly_start, poly_len) = mat.lod_ranges[0];
            let start = root.lods[0].start + poly_start * 3;
            let end = start + poly_len * 3;
            ModelPiece {
                mesh: root.mesh,
                indices: start..end,
                vertex_start: mat.vertex_start,
                frame,
                next_frame,
                fraction: frac,
                world: IDENTITY,
                texture: None,
                diffuse: [rgb[0], rgb[1], rgb[2], 1.0],
                ambient: rgb,
                specular: [0.0; 3],
                specular_power: 0.0,
                state: lit,
                mip_map_bias: 0.0,
                address_mode: AddressMode::Wrap,
                color_mode: StageOp::Diffuse,
                alpha_mode: StageOp::Diffuse,
            }
        };
    let sampler = TerrainSampler::default();

    // 1. Multi-material frame 0: mat0 (red) on left half, mat1 (green) on right half
    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![make_piece(mat0, [1.0, 0.0, 0.0], 0, 0, 0.0), make_piece(mat1, [0.0, 1.0, 0.0], 0, 0, 0.0)];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("read-back");
    assert_eq!(pixel(&px, size, 3, 8), [0, 0, 255, 255], "mat0 red on left half (BGRA)");
    assert_eq!(pixel(&px, size, 12, 8), [0, 255, 0, 255], "mat1 green on right half (BGRA)");

    // 2. Frame 1 morph target on mat0 alone: shifts +0.5 along X -> right half red, left half black
    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![make_piece(mat0, [1.0, 0.0, 0.0], 1, 1, 0.0)];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("read-back");
    assert_eq!(pixel(&px, size, 3, 8), [0, 0, 0, 255], "left half clear at frame 1");
    assert_eq!(pixel(&px, size, 12, 8), [0, 0, 255, 255], "right half red at frame 1");

    // 3. GPU frame blending (frame 0 -> 1, fraction = 0.5): spans x in [0.25, 0.75] -> center red, edges black
    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![make_piece(mat0, [1.0, 0.0, 0.0], 0, 1, 0.5)];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("read-back");
    assert_eq!(pixel(&px, size, 1, 8), [0, 0, 0, 255], "far left clear at fraction 0.5");
    assert_eq!(pixel(&px, size, 8, 8), [0, 0, 255, 255], "center red at fraction 0.5");
    assert_eq!(pixel(&px, size, 14, 8), [0, 0, 0, 255], "far right clear at fraction 0.5");
}

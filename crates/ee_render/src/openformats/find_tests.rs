//! `find.rs`'s tests: the lookups over a recording host (a path of in-memory files) in the original's order, and the
//! retail glTF differential collision tests.

use super::*;
use ee_base::math::types::Ge3DPoint;
use ee_sim::geom::catalog::{ModelCatalog, ModelId};
use ee_sim::geom::graphic::ModelKey;
use std::cell::RefCell;
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct TestHost {
    files: BTreeMap<String, Vec<u8>>,
    log: RefCell<Vec<String>>,
}

impl TestHost {
    pub(crate) fn new(files: &[(&str, &[u8])]) -> Self {
        Self { files: files.iter().map(|(n, d)| ((*n).to_string(), d.to_vec())).collect(), ..Self::default() }
    }

    fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut())
    }
}

impl OpenFormatHost for TestHost {
    fn read(&self, name: &[u8]) -> Option<Vec<u8>> {
        let name = std::str::from_utf8(name).unwrap();
        let found = self.files.get(name).cloned();
        self.log.borrow_mut().push(format!("read {name} {}", found.is_some()));
        found
    }
}

/// A 1x1 RGB PNG (stored zlib block; the CRCs are not checked).
fn png(rgb: [u8; 3]) -> Vec<u8> {
    let mut p = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let chunk = |out: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]);
    };
    chunk(&mut p, b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
    let raw = [0u8, rgb[0], rgb[1], rgb[2]];
    let mut z = vec![0x78, 0x01, 1, 4, 0, 0xfb, 0xff];
    z.extend_from_slice(&raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    chunk(&mut p, b"IDAT", &z);
    chunk(&mut p, b"IEND", &[]);
    p
}

#[test]
fn a_texture_is_its_png_and_the_further_frames_up_to_the_first_missing_one() {
    let (a, b) = (png([1, 2, 3]), png([4, 5, 6]));
    let host = TestHost::new(&[("t\\x.png", &a), ("t\\x@1.png", &b), ("t\\x@3.png", &a)]);
    let t = find_texture(&host, b"t\\x").unwrap();
    assert_eq!(host.take_log(), ["read t\\x.png true", "read t\\x@1.png true", "read t\\x@2.png false"]);
    assert_eq!(t.frames.len(), 2);

    // an empty file ends the frames
    let host = TestHost::new(&[("t\\x.png", &a), ("t\\x@1.png", b""), ("t\\x@2.png", &b)]);
    assert_eq!(find_texture(&host, b"t\\x").unwrap().frames.len(), 1);

    let host = TestHost::new(&[]);
    assert_eq!(find_texture(&host, b"t\\missing").err(), Some(FindError::NotFound));
}

#[test]
fn a_frame_that_does_not_decode_is_reported_with_the_first_files_name() {
    let a = png([1, 2, 3]);
    let host = TestHost::new(&[("t\\x.png", &a), ("t\\x@1.png", b"not a png")]);
    let error = find_texture(&host, b"t\\x").err().unwrap();
    assert_eq!(error.message().unwrap(), b"t\\x.png: not a PNG file");
    assert!(matches!(error, FindError::Invalid { .. }));
    assert_eq!(FindError::NotFound.message(), None);
    // an empty file is refused by the decoder
    let host = TestHost::new(&[("t\\e.png", b"")]);
    assert!(matches!(find_texture(&host, b"t\\e"), Err(FindError::Invalid { .. })));
}

#[test]
fn a_pack_may_hold_compressed_files() {
    use crate::renderer::texture_blocks::{tests::texture, TextureFile};
    let (a, b) = (texture(8, 4, 255).to_dds(), texture(4, 4, 9).to_dds());
    let host = TestHost::new(&[("Textures-4x\\x.dds", &a), ("Textures-4x\\x@1.dds", &b)]);
    let TextureFile::Blocks(frames) = find_texture_file(&host, b"Textures-4x\\x").unwrap() else {
        panic!("not blocks")
    };
    assert_eq!(frames, [texture(8, 4, 255), texture(4, 4, 9)]);
    // whoever needs pixels
    let pixels = find_texture(&host, b"Textures-4x\\x").unwrap();
    assert_eq!((pixels.width, pixels.height, pixels.frames.len()), (8, 4, 2));
    assert_eq!(pixels.frames[1].pixels, [2, 0, 0, 9].repeat(16));

    // a PNG goes first; only a pack has compressed files; a broken one is told by name
    let red = png([255, 0, 0]);
    let host = TestHost::new(&[
        ("textures-4x\\x.png", &red),
        ("textures-4x\\x.dds", &a),
        ("textures\\y.dds", &a),
        ("textures-4x\\z.dds", b"DDS "),
    ]);
    assert!(matches!(find_texture_file(&host, b"textures-4x\\x"), Ok(TextureFile::Png(_))));
    assert_eq!(find_texture(&host, b"textures\\y").err(), Some(FindError::NotFound));
    let error = find_texture(&host, b"textures-4x\\z").err().unwrap();
    assert!(error.message().unwrap().starts_with(b"textures-4x\\z.dds: "));
}

#[test]
fn a_model_is_glb_first_then_gltf_with_its_buffers_beside_it() {
    let doc = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":3,"uri":"sub/a.bin"}]}"#;
    let host = TestHost::new(&[("models\\m.gltf", doc), ("models\\sub\\a.bin", &[1, 2, 3])]);
    // no node with a mesh: the lookup's order and the buffer's name are under test
    let error = find_model(&host, b"models\\m", &[(1, -1)]).err().unwrap();
    assert_eq!(error.message().unwrap(), b"models\\m.gltf: no node with a mesh");
    let log = host.take_log();
    assert_eq!(log[0], "read models\\m.glb false");
    assert_eq!(log[1], "read models\\m.gltf true");
    assert!(log.contains(&"read models\\sub\\a.bin true".to_string()));

    let host = TestHost::new(&[("models\\m.glb", b"glTF bad")]);
    assert!(matches!(find_model(&host, b"models\\m", &[]), Err(FindError::Invalid { .. })));
    assert!(!host.take_log().iter().any(|l| l.contains(".gltf")));

    let host = TestHost::new(&[]);
    assert_eq!(find_model(&host, b"models\\none", &[]).err(), Some(FindError::NotFound));
    assert_eq!(host.take_log(), ["read models\\none.glb false", "read models\\none.gltf false"]);
}

#[test]
fn the_directory_is_the_names_part_up_to_its_last_separator() {
    assert_eq!(directory_of(b"models\\a\\b"), b"models\\a\\");
    assert_eq!(directory_of(b"models/b"), b"models/");
    assert_eq!(directory_of(b"b"), b"");
}

#[test]
fn cem_to_collision_model_preserves_lods_shared_frames_and_walks() {
    use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
    use ee_sim::geom::model_store::{CemFrame, CemMaterial, CemPolygons, Counts};
    use ee_sim::geom::physical_walk::{line_walk, Models, TriangleKey};

    let cem = CemModel {
        result: Ok(()),
        counts: Some(Counts { polygon: 2, vertex: 4, tag_point: 0, material: 1, frame: 2, sub_model: 0, lod: 2 }),
        name: b"quad".to_vec(),
        center: Ge3DPoint::new(0.0, 0.0, 0.0),
        lods: vec![
            CemPolygons { created: None, indices: vec![0, 1, 2, 0, 2, 3] },
            CemPolygons { created: Some(1), indices: vec![0, 1, 2] },
        ],
        materials: vec![CemMaterial {
            name: b"m0".to_vec(),
            // texture=0, lod0=(0,2), lod1=(0,1), vertex_start=0, vertex_len=4
            texture_index: 0,
            lod_ranges: vec![(0, 2), (0, 1)],
            vertex_start: 0,
            vertex_count: 4,
            texture_filename: vec![],
        }],
        tag_point_names: vec![],
        frames: vec![
            CemFrame {
                radius: 2.0,
                target: 0,
                points: vec![
                    Ge3DPoint::new(-1.0, -1.0, 0.0),
                    Ge3DPoint::new(1.0, -1.0, 0.0),
                    Ge3DPoint::new(1.0, 1.0, 0.0),
                    Ge3DPoint::new(-1.0, 1.0, 0.0),
                ],
                normals: vec![],
                uvs: vec![],
                tag_points: vec![],
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(-1.0, -1.0, -1.0), Ge3DPoint::new(1.0, 1.0, 1.0)],
            },
            // Frame 1 shares vertex array with frame 0 via offset -1, shifted +4 along X.
            CemFrame {
                radius: 2.0,
                target: 0,
                points: vec![],
                normals: vec![],
                uvs: vec![],
                tag_points: vec![],
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 4.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(-1.0, -1.0, -1.0), Ge3DPoint::new(1.0, 1.0, 1.0)],
            },
        ],
        sub_models: vec![],
    };

    let cm = cem_to_collision_model(&cem, &[(1, -1)], false).expect("valid collision model");
    let store = ModelCatalog::of_nodes(vec![(None, cm)]);
    let id = ModelId::from_raw(1);

    assert_eq!(store.lod_count(id), 2);
    assert_eq!(store.polygon_count(id, 0), 2);
    assert_eq!(store.polygon_count(id, 1), 1);
    assert_eq!(store.bbox(id, 0).width, 2.0);
    assert_eq!(
        store.triangle(id, TriangleKey { frame: 1, lod: 1, polygon: 0, vertex_start: 0 }),
        [Ge3DPoint::new(-1.0, -1.0, 0.0), Ge3DPoint::new(1.0, -1.0, 0.0), Ge3DPoint::new(1.0, 1.0, 0.0)]
    );

    let ray = Ge3DLine { start: Ge3DPoint::new(4.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
    let mut dist = 0.0f32;
    assert!(line_walk(&store, 1.0, &GeTransformation::IDENTITY, id, 1, &ray, 2, &mut dist, true));
    assert!((dist - 0.5).abs() < 1e-5);
}

// ---- Differential collision tests on real decoded glTF models (Item 5) ----

/// Minimal base64 encoder for embedding a binary buffer in a self-contained glTF test asset.
fn test_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Self-contained glTF 2.0 asset with a 2-material, 2-LOD, 2-frame root node and a translated child sub-model.
pub(crate) fn multi_node_multi_lod_gltf() -> Vec<u8> {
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

    // Primitive 0 (left half quad: x in [0.0, 0.5], y in [0.0, 1.0], z = 0.0)
    let p0_pos_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, 1.0, 0.0]);
    let p0_nrm_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let p0_uv_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]);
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
    let p1_morph_off = bin.len();
    push_f32(&mut bin, &[0.0; 12]);
    let p1_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2, 0, 2, 3]);

    // LOD 1 indices for root: 1 triangle per material (6 indices total)
    let lod1_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2, 0, 1, 2]);

    // Child sub-model triangle (offset in z = 0.5)
    let c_pos_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 0.5, 1.0, 0.0, 0.5, 0.0, 1.0, 0.5]);
    let c_nrm_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let c_uv_off = bin.len();
    push_f32(&mut bin, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    let c_idx_off = bin.len();
    push_u16(&mut bin, &[0, 1, 2]);
    bin.extend_from_slice(&[0, 0]);

    let total_len = bin.len();
    let b64 = test_base64(&bin);
    format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"#,
            r#""nodes":["#,
            r#"{{"name":"axes","matrix":[1,0,0,0,0,0,-1,0,0,1,0,0,0,0,0,1],"children":[1]}},"#,
            r#"{{"name":"root.001","mesh":0,"children":[2],"extensions":{{"EE_model":{{"lods":[{{"ranges":[[0,1],[1,1]],"indices":10}}]}}}}}},"#,
            r#"{{"name":"child_part","mesh":1,"translation":[2.0,0.0,0.0]}}"#,
            r#"],"#,
            r#""meshes":["#,
            r#"{{"primitives":["#,
            r#"{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":4,"material":0,"targets":[{{"POSITION":3}}]}},"#,
            r#"{{"attributes":{{"POSITION":5,"NORMAL":6,"TEXCOORD_0":7}},"indices":9,"material":1,"targets":[{{"POSITION":8}}]}}"#,
            r#"]}},"#,
            r#"{{"primitives":[{{"attributes":{{"POSITION":11,"NORMAL":12,"TEXCOORD_0":13}},"indices":14,"material":0}}]}}"#,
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
            r#"{{"bufferView":10,"componentType":5123,"count":6,"type":"SCALAR"}},"#,
            r#"{{"bufferView":11,"componentType":5126,"count":3,"type":"VEC3"}},"#,
            r#"{{"bufferView":12,"componentType":5126,"count":3,"type":"VEC3"}},"#,
            r#"{{"bufferView":13,"componentType":5126,"count":3,"type":"VEC2"}},"#,
            r#"{{"bufferView":14,"componentType":5123,"count":3,"type":"SCALAR"}}"#,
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
            r#"{{"buffer":0,"byteOffset":{lod1_idx_off},"byteLength":12}},"#,
            r#"{{"buffer":0,"byteOffset":{c_pos_off},"byteLength":36}},"#,
            r#"{{"buffer":0,"byteOffset":{c_nrm_off},"byteLength":36}},"#,
            r#"{{"buffer":0,"byteOffset":{c_uv_off},"byteLength":24}},"#,
            r#"{{"buffer":0,"byteOffset":{c_idx_off},"byteLength":6}}"#,
            r#"],"#,
            r#""buffers":[{{"byteLength":{total_len},"uri":"data:application/octet-stream;base64,{b64}"}}]"#,
            r#"}}"#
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
        lod1_idx_off = lod1_idx_off,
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
fn turret_scan_uses_the_shared_model_once_with_glb_priority_and_escaped_names() {
    let json = String::from_utf8(multi_node_multi_lod_gltf()).unwrap().replace("child_part", r"t\u0075rret_arm");
    let mut padded = json.as_bytes().to_vec();
    padded.resize(padded.len().next_multiple_of(4), b' ');
    let mut glb = b"glTF".to_vec();
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(20 + padded.len() as u32).to_le_bytes());
    glb.extend_from_slice(&(padded.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&padded);

    let host = TestHost::new(&[("gun.glb", &glb), ("gun.gltf", b"unused"), ("other.gltf", json.as_bytes())]);
    let model = find_model(&host, b"gun", &[(1, -1)]).unwrap();
    let expected = GraphicGeometry::from_model(&ModelInfo::from_cem(&model, &[(1, -1)]));
    assert_eq!(expected.layout.mounts().len(), 1);
    assert_eq!(host.take_log(), ["read gun.glb true"]);
    let mut layouts = GraphicDefinitions::new(host);
    for name in [b"gun".as_slice(), b"other", b"gun"] {
        assert_eq!(
            layouts.geometry(name, [b"".as_slice(); EE_DATA_GRAPHIC_STATES]).layout.mounts(),
            expected.layout.mounts()
        );
    }
    assert_eq!(layouts.host.take_log(), ["read gun.glb true", "read other.glb false", "read other.gltf true"]);
}

#[test]
fn model_geometry_matches_imported_radii_and_part_zero_selection() {
    let base = String::from_utf8(multi_node_multi_lod_gltf()).unwrap();
    let named = base.replace(r#""lods":"#, r#""radii":[4.2500001,9.0],"lods":"#);
    let invalid = named.replace("[4.2500001,9.0]", "[488.0]");
    let host = TestHost::new(&[
        ("base.gltf", base.as_bytes()),
        ("named.gltf", named.as_bytes()),
        ("badcount.gltf", invalid.as_bytes()),
    ]);
    let mut definitions = GraphicDefinitions::new(host);
    let expected = |source: &str| {
        let model = gltf_to_model(source.as_bytes(), None, SharedFrames(&[])).unwrap();
        ModelInfo::from_cem(&model, &[]).radius(0)
    };
    let radius = expected(&base);
    let declared = expected(&named);
    assert!(radius.is_some());
    assert_eq!(declared, Some(4.25));
    assert_ne!(radius, declared);
    assert_eq!(definitions.geometry(b"base", [b"".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, radius);
    assert_eq!(definitions.geometry(b"base", [b"named".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, declared);
    assert_eq!(definitions.geometry(b"named", [b"badcount".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, radius);
    assert_eq!(definitions.geometry(b"", [b"named".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, declared);
    assert_eq!(definitions.geometry(b"base", [b"missing".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, None);
    assert_eq!(definitions.geometry(b"", [b"".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, None);
}

#[test]
fn declared_radius_uses_scene_root_when_external_geometry_is_incomplete() {
    let model = br#"{
        "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[1]}],
        "nodes":[
            {"mesh":0,"extensions":{"EE_model":{"radii":[99]}}},
            {"children":[2]},
            {"mesh":0,"extensions":{"EE_model":{"radii":[6.5]}}}
        ],
        "meshes":[{"primitives":[{"attributes":{}}]}],
        "buffers":[{"byteLength":3,"uri":"a.bin"}]
    }"#;
    let host = TestHost::new(&[("m.gltf", model), ("a.bin", b"abc")]);
    let mut definitions = GraphicDefinitions::new(host);
    assert_eq!(definitions.geometry(b"m", [b"".as_slice(); EE_DATA_GRAPHIC_STATES]).initial_radius, Some(6.5));
    assert_eq!(definitions.host.take_log(), ["read m.glb false", "read m.gltf true", "read a.bin true"]);
}

#[test]
fn weapon_counts_follow_the_mesh_tree_and_animation_overrides() {
    let base = String::from_utf8(multi_node_multi_lod_gltf())
        .unwrap()
        .replace(r#""lods":"#, r#""radii":[2,5],"lods":"#)
        .replace(r#""children":[2]"#, r#""children":[2,3,4]"#);
    let root = base.replace(
        r#"{"name":"child_part","mesh":1,"translation":[2.0,0.0,0.0]}"#,
        r#"
            {"name":"turret_main","mesh":1,"translation":[2,0,0],"children":[5,6]},
            {"name":"weapon_mountA","children":[7]},
            {"name":"Weapon_mountB"},
            {"name":"weapon_mountA","translation":[3,0,1]},
            {"name":"weap\u006fn_mountC"},
            {"name":"weapon_mount_hidden"},
            {"name":"weapon_mount_detached"}"#,
    );
    let other = root.replace("weapon_mountA", "ordinary");
    let host = TestHost::new(&[("m.gltf", root.as_bytes()), ("n.gltf", other.as_bytes())]);
    let mut definitions = GraphicDefinitions::new(host);
    let mut names = [b"".as_slice(); EE_DATA_GRAPHIC_STATES];
    names[2] = b"n";
    names[3] = b"missing";
    names[4] = b"n";
    let graphic = definitions.geometry(b"m", names);
    assert_eq!(graphic.initial_radius, Some(2.));
    let expected = find_model(&TestHost::new(&[("m.gltf", root.as_bytes())]), b"m", &[]).unwrap();
    let info = ModelInfo::from_cem(&expected, &[]);
    for frame in [0, 1, 2, u32::MAX] {
        assert_eq!(
            graphic.targets.box_top(0, frame),
            info.bounding_box(frame as usize).unwrap_or_default().top_right_back
        );
        assert_eq!(graphic.targets.box_top(3, frame), Ge3DPoint::default());
    }
    assert_eq!(graphic.weapons[0].chain(1, 0).unwrap().offset(), Ge3DPoint::new(5., 0., 1.));
    assert_eq!(graphic.weapons[0].turret_for(1), Some(0));
    assert_eq!(graphic.weapons[2].turret_for(0), None);
    assert_eq!(graphic.weapons[2].chain(0, 0).unwrap().offset(), Ge3DPoint::new(2., 0., 0.));
    assert_eq!(&graphic.weapon_counts[..6], &[Some(3), Some(3), Some(1), None, Some(1), Some(3)]);
    assert_eq!(
        definitions.host.take_log(),
        [
            "read m.glb false",
            "read m.gltf true",
            "read n.glb false",
            "read n.gltf true",
            "read missing.glb false",
            "read missing.gltf false"
        ]
    );
}

#[test]
fn turret_scan_skips_non_mesh_names_and_defers_media_errors() {
    let tags =
        br#"{"asset":{"version":"2.0"},"nodes":[{"name":"turret_tag"}],"buffers":[{"byteLength":3,"uri":"a.bin"}]}"#;
    let mesh=br#"{"asset":{"version":"2.0"},"nodes":[{"name":"turret_main","mesh":0}],"meshes":[{"primitives":[]}],"buffers":[{"byteLength":3,"uri":"sub/a.bin"}]}"#;
    let host = TestHost::new(&[("tags.gltf", tags), ("bad.glb", b"glTF"), ("bad.gltf", mesh), ("m/gun.gltf", mesh)]);
    let mut layouts = GraphicDefinitions::new(host);
    for _ in 0..2 {
        for name in ["", "none", "tags", "bad", "m/gun"] {
            assert!(layouts
                .geometry(name.as_bytes(), [b"".as_slice(); EE_DATA_GRAPHIC_STATES])
                .layout
                .mounts()
                .is_empty());
        }
    }
    assert_eq!(
        layouts.host.take_log(),
        [
            "read none.glb false",
            "read none.gltf false",
            "read tags.glb false",
            "read tags.gltf true",
            "read bad.glb true",
            "read m/gun.glb false",
            "read m/gun.gltf true",
            "read m/sub\\a.bin false",
        ]
    );
    assert!(matches!(find_model(&layouts.host, b"bad", &[]), Err(FindError::Invalid { .. })));
}

/// Opt in with EE_DATA_ROOT and --nocapture. Compare first decode with cache
/// reuse without relying on machine-specific timing thresholds.
#[test]
fn installed_weapon_geometry_retail_timing() {
    let Some(root) = std::env::var_os("EE_DATA_ROOT") else { return };
    let root = std::path::PathBuf::from(root).join("Data/Models");
    struct Folder(std::path::PathBuf);
    impl OpenFormatHost for Folder {
        fn read(&self, name: &[u8]) -> Option<Vec<u8>> {
            std::fs::read(self.0.join(std::str::from_utf8(name).ok()?.replace('\\', "/"))).ok()
        }
    }
    let names: std::collections::BTreeSet<_> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            matches!(path.extension()?.to_str()?, "gltf" | "glb")
                .then(|| path.file_stem().unwrap().as_encoded_bytes().to_vec())
        })
        .collect();
    let mut definitions = GraphicDefinitions::new(Folder(root));
    let mut totals = Vec::new();
    for pass in 1..=2 {
        let start = std::time::Instant::now();
        let mut mounts = 0;
        let mut bounded = 0;
        for name in &names {
            let model = definitions.model(name, &[]);
            mounts += model.weapons[0].len();
            bounded += usize::from(model.targets.box_top(0, 0) != Ge3DPoint::default());
        }
        eprintln!(
            "geometry pass {pass}, {} files, {mounts} mounts, {bounded} nonzero bounds, {:?}",
            names.len(),
            start.elapsed()
        );
        totals.push((mounts, bounded));
    }
    assert!(totals[0].0 > 0 && totals[0].1 > 0);
    assert_eq!(totals[0], totals[1]);
}

/// Reference `Models` implementation reading directly from decoded `CemModel` arrays (matching the model cache's store
/// vertex, polygon, transform, bounding-box, and LOD storage) for differential testing against the catalog.
struct CemReferenceModels {
    nodes: Vec<(CemModel, bool, Vec<usize>)>,
}

impl CemReferenceModels {
    fn insert_tree(&mut self, model: &CemModel, has_parent: bool) -> usize {
        let mut sub_indices = Vec::with_capacity(model.sub_models.len());
        for sub in &model.sub_models {
            sub_indices.push(self.insert_tree(sub, true));
        }
        let idx = self.nodes.len();
        self.nodes.push((model.clone(), has_parent, sub_indices));
        idx
    }

    fn node(&self, h: usize) -> Option<&(CemModel, bool, Vec<usize>)> {
        h.checked_sub(1).and_then(|i| self.nodes.get(i))
    }
}

impl ee_sim::geom::physical_walk::Models for CemReferenceModels {
    type M = usize;

    fn is_null(&self, h: usize) -> bool {
        self.node(h).is_none()
    }

    fn has_parent(&self, h: usize) -> bool {
        self.node(h).is_some_and(|n| n.1)
    }

    fn center(&self, h: usize) -> ee_base::math::types::Ge3DPoint {
        self.node(h).map(|(m, _, _)| m.center).unwrap_or_default()
    }

    fn radius(&self, h: usize, frame: u32) -> f32 {
        self.node(h).and_then(|(m, _, _)| m.frames.get(frame as usize)).map_or(0.0, |f| f.radius)
    }

    fn bbox(&self, h: usize, frame: u32) -> ee_base::math::types::GeBoundingBox {
        let unit = || ee_base::math::types::GeBoundingBox {
            bottom_left_front: ee_base::math::types::Ge3DPoint::default(),
            top_right_back: ee_base::math::types::Ge3DPoint::new(1.0, 1.0, 1.0),
            width: 1.0,
            height: 1.0,
            depth: 1.0,
        };
        self.node(h).and_then(|(m, _, _)| m.frames.get(frame as usize)).map_or_else(unit, |f| f.bounding_box())
    }

    fn internal_transform(&self, h: usize, frame: u32) -> ee_base::math::types::GeTransformation {
        self.node(h)
            .and_then(|(m, _, _)| m.frames.get(frame as usize))
            .map_or(ee_base::math::types::GeTransformation::IDENTITY, |f| f.transform)
    }

    fn lod_count(&self, h: usize) -> u32 {
        self.node(h).and_then(|(m, _, _)| m.counts.as_ref()).map_or(0, |c| c.lod as u32)
    }

    fn polygon_count(&self, h: usize, lod: u32) -> u32 {
        let Some((m, _, _)) = self.node(h) else { return 0 };
        let Some(counts) = m.counts.as_ref() else { return 0 };
        let Some(l) = m.lods.get(lod as usize) else { return 0 };
        l.created.unwrap_or(counts.polygon) as u32
    }

    fn material_count(&self, h: usize) -> u32 {
        self.node(h).map_or(0, |(m, _, _)| m.materials.len() as u32)
    }

    fn material(&self, h: usize, index: u32, lod: u32) -> ee_sim::geom::physical_walk::GePhysicalMaterial {
        let Some((m, _, _)) = self.node(h) else {
            return ee_sim::geom::physical_walk::GePhysicalMaterial {
                polygon_start: 0,
                polygon_length: 0,
                vertex_start: 0,
            };
        };
        let Some(mat) = m.materials.get(index as usize) else {
            return ee_sim::geom::physical_walk::GePhysicalMaterial {
                polygon_start: 0,
                polygon_length: 0,
                vertex_start: 0,
            };
        };
        let (polygon_start, polygon_length) = mat.lod_ranges.get(lod as usize).copied().unwrap_or((0, 0));
        ee_sim::geom::physical_walk::GePhysicalMaterial {
            polygon_start,
            polygon_length,
            vertex_start: mat.vertex_start,
        }
    }

    fn triangle(
        &self,
        h: usize,
        key: ee_sim::geom::physical_walk::TriangleKey,
    ) -> [ee_base::math::types::Ge3DPoint; 3] {
        let zero = [ee_base::math::types::Ge3DPoint::default(); 3];
        let Some((m, _, _)) = self.node(h) else { return zero };
        let Some(lod) = m.lods.get(key.lod as usize) else { return zero };
        let base = (key.polygon as usize) * 3;
        if base + 2 >= lod.indices.len() {
            return zero;
        }
        let Some(frame) = m.frames.get(key.frame as usize) else { return zero };
        let mut out = zero;
        for (k, pt) in out.iter_mut().enumerate() {
            let vi = (key.vertex_start as usize) + (lod.indices[base + k] as usize);
            *pt = frame.points.get(vi).copied().unwrap_or_default();
        }
        out
    }

    fn sub_model_count(&self, h: usize) -> u32 {
        self.node(h).map_or(0, |(_, _, subs)| subs.len() as u32)
    }

    fn sub_model(&self, h: usize, index: u32) -> usize {
        self.node(h).and_then(|(_, _, subs)| subs.get(index as usize)).map_or(0, |&i| i + 1)
    }

    fn retry_line(
        &self,
        location: &ee_base::math::types::GeTransformation,
        model: usize,
        frame: u32,
        scale: f32,
        line: &ee_base::math::types::Ge3DLine,
        lod: u32,
    ) -> bool {
        let mut dist = 0.0f32;
        ee_sim::geom::physical_walk::line_walk(self, scale, location, model, frame, line, lod, &mut dist, false)
    }
}

/// A catalog of one graphic, whose shared model is `model`.
fn catalog_of(model: &CemModel) -> ModelCatalog {
    let mut fields = ee_data::tables::graphic_object_default();
    fields.media_index = 1;
    let mut catalog = ee_sim::geom::catalog::CatalogBuilder::default();
    let tree = ee_sim::geom::model_tree::ModelTree::from_cem(model, &[]);
    catalog.add_model(ModelKey::unshared(b"model"), tree);
    catalog.add_row(0, b"model", Default::default(), &fields);
    catalog.finish()
}

fn verify_differential_against<R: ee_sim::geom::physical_walk::Models>(
    store: &ModelCatalog,
    cid: Option<ModelId>,
    reference: &R,
    rid: R::M,
    node_frames: impl Fn(&R, R::M) -> u32,
    label: &str,
) -> (usize, usize)
where
    R::M: Copy,
{
    use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
    use ee_sim::geom::physical_walk::{line_walk, scaled_walk, Models, Placed, TriangleKey};

    // 1. Structural parity across every node, frame, LOD, material, and triangle.
    let mut stack = vec![(cid, rid)];
    while let Some((c, r)) = stack.pop() {
        assert_eq!(store.has_parent(c), reference.has_parent(r), "{label}: has_parent");
        assert_eq!(store.center(c), reference.center(r), "{label}: center");
        assert_eq!(store.lod_count(c), reference.lod_count(r), "{label}: lod_count");
        assert_eq!(store.material_count(c), reference.material_count(r), "{label}: material_count");
        assert_eq!(store.sub_model_count(c), reference.sub_model_count(r), "{label}: sub_model_count");

        let n_frames = node_frames(reference, r).max(1);
        for f in 0..n_frames.min(4) {
            assert_eq!(store.radius(c, f).to_bits(), reference.radius(r, f).to_bits(), "{label}: radius f={f}");
            assert_eq!(store.bbox(c, f), reference.bbox(r, f), "{label}: bbox f={f}");
            assert_eq!(store.internal_transform(c, f), reference.internal_transform(r, f), "{label}: xf f={f}");
        }
        for lod in 0..store.lod_count(c) {
            assert_eq!(store.polygon_count(c, lod), reference.polygon_count(r, lod), "{label}: poly_count lod={lod}");
            for mi in 0..store.material_count(c) {
                let cm = store.material(c, mi, lod);
                let rm = reference.material(r, mi, lod);
                assert_eq!(cm, rm, "{label}: material mi={mi} lod={lod}");
                for p in 0..cm.polygon_length.min(16) {
                    let key =
                        TriangleKey { frame: 0, lod, polygon: cm.polygon_start + p, vertex_start: cm.vertex_start };
                    assert_eq!(store.triangle(c, key), reference.triangle(r, key), "{label}: tri {key:?}");
                }
            }
        }
        for s in 0..store.sub_model_count(c) {
            stack.push((store.sub_model(c, s), reference.sub_model(r, s)));
        }
    }

    // 2. Differential `line_walk` over a deterministic grid of rays around the model's bounding box.
    let bb = store.bbox(cid, 0);
    let cx = 0.5 * (bb.bottom_left_front.x + bb.top_right_back.x);
    let cy = 0.5 * (bb.bottom_left_front.y + bb.top_right_back.y);
    let cz = 0.5 * (bb.bottom_left_front.z + bb.top_right_back.z);
    let span = bb.width.max(bb.height).max(bb.depth).max(1.0);
    let frames = node_frames(reference, rid).clamp(1, 3);
    let mut line_hits = 0usize;

    for frame in 0..frames {
        for &scale in &[0.75f32, 1.0, 1.5] {
            for ix in -2..=3 {
                for iy in -1..=2 {
                    let rx = cx + (ix as f32) * 0.45 * span;
                    let ry = cy + (iy as f32) * 0.45 * span;
                    let ray = Ge3DLine {
                        start: Ge3DPoint::new(rx, ry, cz + 3.0 * span),
                        direction: GeVector::new(0.0, 0.0, -6.0 * span),
                    };
                    for &want_dist in &[true, false] {
                        let (mut dc, mut dr) = (0.0f32, 0.0f32);
                        let hc = line_walk(
                            store,
                            scale,
                            &GeTransformation::IDENTITY,
                            cid,
                            frame,
                            &ray,
                            2,
                            &mut dc,
                            want_dist,
                        );
                        let hr = line_walk(
                            reference,
                            scale,
                            &GeTransformation::IDENTITY,
                            rid,
                            frame,
                            &ray,
                            2,
                            &mut dr,
                            want_dist,
                        );
                        assert_eq!(hc, hr, "{label}: line_walk hit mismatch f={frame} scale={scale} ix={ix} iy={iy}");
                        if want_dist && hc {
                            assert_eq!(
                                dc.to_bits(),
                                dr.to_bits(),
                                "{label}: line_walk dist mismatch f={frame} scale={scale} dc={dc} dr={dr}"
                            );
                        }
                        if hc {
                            line_hits += 1;
                        }
                    }
                }
            }
        }
    }

    // 3. Differential `scaled_walk` (model-vs-model) across overlapping, offset, and separated placements.
    let mut scaled_hits = 0usize;
    let offsets = [0.0f32, 0.25 * span, 0.75 * span, 2.0 * span, 6.0 * span];
    let zero_line = Ge3DLine::default();
    for &dx in &offsets {
        for &dy in &[0.0f32, 0.25 * span, 2.0 * span] {
            let mut xf_b = GeTransformation::IDENTITY;
            xf_b.m[0][3] = dx;
            xf_b.m[1][3] = dy;
            let pa_c = Placed { scale: 1.0, location: GeTransformation::IDENTITY, model: cid, frame: 0 };
            let pa_r = Placed { scale: 1.0, location: GeTransformation::IDENTITY, model: rid, frame: 0 };
            let hc = scaled_walk(store, &pa_c, &xf_b, cid, 0, &zero_line, false, 2, 1.0, 1.0, 1.0);
            let hr = scaled_walk(reference, &pa_r, &xf_b, rid, 0, &zero_line, false, 2, 1.0, 1.0, 1.0);
            assert_eq!(hc, hr, "{label}: scaled_walk mismatch dx={dx} dy={dy}");
            if hc {
                scaled_hits += 1;
            }
        }
    }
    (line_hits, scaled_hits)
}

fn verify_differential_collision(model: &CemModel, label: &str) -> (usize, usize) {
    let store = catalog_of(model);
    let cid = store.row(0).unwrap().shared;

    let mut reference = CemReferenceModels { nodes: Vec::new() };
    let rid = reference.insert_tree(model, false) + 1;

    verify_differential_against(
        &store,
        cid,
        &reference,
        rid,
        |r, h| r.node(h).and_then(|(m, _, _)| m.counts.as_ref()).map_or(1, |c| c.frame as u32),
        label,
    )
}

/// Reference `Models` implementation reading the model cache's stored model (its meshes and sub-models, and its
/// record's materials, bounding boxes, radii and internal transforms) to verify the catalog's triangles against what
/// the load stored.
struct CacheReferenceModels<'a>(&'a crate::model_cache::ModelCache);

type CacheModel = Option<ee_sim::geom::model_handle::ModelHandle>;

impl CacheReferenceModels<'_> {
    fn info(&self, h: CacheModel) -> std::sync::Arc<crate::openformats::model_info::ModelInfo> {
        h.and_then(|h| self.0.info(h)).unwrap_or_else(crate::openformats::model_info::ModelInfo::constructed)
    }
}

impl ee_sim::geom::physical_walk::Models for CacheReferenceModels<'_> {
    type M = CacheModel;

    fn is_null(&self, h: CacheModel) -> bool {
        h.is_none()
    }

    fn has_parent(&self, h: CacheModel) -> bool {
        h.and_then(|h| self.0.parent(h)).is_some()
    }

    fn center(&self, h: CacheModel) -> ee_base::math::types::Ge3DPoint {
        self.info(h).center
    }

    fn radius(&self, h: CacheModel, frame: u32) -> f32 {
        self.info(h).radius(frame as usize).unwrap_or(0.0)
    }

    fn bbox(&self, h: CacheModel, frame: u32) -> ee_base::math::types::GeBoundingBox {
        let unit = || ee_base::math::types::GeBoundingBox {
            bottom_left_front: ee_base::math::types::Ge3DPoint::default(),
            top_right_back: ee_base::math::types::Ge3DPoint::new(1.0, 1.0, 1.0),
            width: 1.0,
            height: 1.0,
            depth: 1.0,
        };
        if h.is_none() {
            return unit();
        }
        self.info(h).bounding_box(frame as usize).unwrap_or_else(unit)
    }

    fn internal_transform(&self, h: CacheModel, frame: u32) -> ee_base::math::types::GeTransformation {
        self.info(h).internal(frame as usize).unwrap_or(ee_base::math::types::GeTransformation::IDENTITY)
    }

    fn lod_count(&self, h: CacheModel) -> u32 {
        h.and_then(|h| self.0.mesh(h)).map_or(0, |m| m.lod_count())
    }

    fn polygon_count(&self, h: CacheModel, lod: u32) -> u32 {
        h.and_then(|h| self.0.mesh(h)).and_then(|m| m.lod_indices(lod).map(|i| (i.len() / 3) as u32)).unwrap_or(0)
    }

    fn material_count(&self, h: CacheModel) -> u32 {
        if h.is_none() {
            return 0;
        }
        self.info(h).materials.len() as u32
    }

    fn material(&self, h: CacheModel, index: u32, lod: u32) -> ee_sim::geom::physical_walk::GePhysicalMaterial {
        let empty =
            ee_sim::geom::physical_walk::GePhysicalMaterial { polygon_start: 0, polygon_length: 0, vertex_start: 0 };
        if h.is_none() {
            return empty;
        }
        let info = self.info(h);
        let Some(m) = info.materials.get(index as usize) else { return empty };
        let (polygon_start, polygon_length) = m.lod_ranges.get(lod as usize).copied().unwrap_or_default();
        ee_sim::geom::physical_walk::GePhysicalMaterial { polygon_start, polygon_length, vertex_start: m.vertex_start }
    }

    fn triangle(
        &self,
        h: CacheModel,
        key: ee_sim::geom::physical_walk::TriangleKey,
    ) -> [ee_base::math::types::Ge3DPoint; 3] {
        let zero = [ee_base::math::types::Ge3DPoint::default(); 3];
        let Some(mesh) = h.and_then(|h| self.0.mesh(h)) else { return zero };
        let Some(indices) = mesh.lod_indices(key.lod) else { return zero };
        let base = (key.polygon as usize) * 3;
        if base + 2 >= indices.len() {
            return zero;
        }
        let mut out = zero;
        for (k, pt) in out.iter_mut().enumerate() {
            let vi = (key.vertex_start as usize) + (indices[base + k] as usize);
            let Some([x, y, z]) = mesh.point(key.frame as usize, vi) else { return zero };
            *pt = ee_base::math::types::Ge3DPoint::new(x, y, z);
        }
        out
    }

    fn sub_model_count(&self, h: CacheModel) -> u32 {
        h.map_or(0, |h| self.0.sub_models(h).len() as u32)
    }

    fn sub_model(&self, h: CacheModel, index: u32) -> CacheModel {
        h.and_then(|h| self.0.sub_model(h, index))
    }

    fn retry_line(
        &self,
        location: &ee_base::math::types::GeTransformation,
        model: CacheModel,
        frame: u32,
        scale: f32,
        line: &ee_base::math::types::Ge3DLine,
        lod: u32,
    ) -> bool {
        let mut dist = 0.0f32;
        ee_sim::geom::physical_walk::line_walk(self, scale, location, model, frame, line, lod, &mut dist, false)
    }
}

/// The catalog's model against the meshes the model cache stores of the same file.
fn verify_store_loaded_differential_collision(model: &CemModel, label: &str) -> (usize, usize) {
    let cache = crate::model_cache::ModelCache::new();
    let root = cache.store(&ModelKey::unshared(&model.name), model).expect("stored");
    let catalog = catalog_of(model);
    let reference = CacheReferenceModels(&cache);
    let hits = verify_differential_against(
        &catalog,
        catalog.row(0).unwrap().shared,
        &reference,
        Some(root),
        |r, h| r.info(h).frame_count(),
        label,
    );
    assert_eq!(cache.remove(root), Ok(()));
    hits
}

#[test]
fn gltf_differential_collision_multi_node_multi_lod_multi_material() {
    let bytes = multi_node_multi_lod_gltf();
    let cem = crate::openformats::gltf_to_model(&bytes, None, ee_sim::geom::model_store::SharedFrames(&[]))
        .expect("decode multi-node multi-LOD glTF");
    let counts = cem.counts.as_ref().expect("root counts");
    assert_eq!(counts.lod, 2, "expected 2 LODs from EE_model.lods");
    assert_eq!(counts.material, 2, "expected 2 materials on root");
    assert_eq!(counts.frame, 2, "expected 2 frames from morph target");
    assert_eq!(cem.sub_models.len(), 1, "expected 1 child sub-model");

    let (line_hits, scaled_hits) = verify_differential_collision(&cem, "embedded_multi_node_lod");
    assert!(line_hits > 0, "expected real line_walk hits on embedded glTF");
    assert!(scaled_hits > 0, "expected real scaled_walk hits on embedded glTF");

    let (ge_line_hits, ge_scaled_hits) =
        verify_store_loaded_differential_collision(&cem, "embedded_multi_node_lod_store_loaded");
    assert_eq!((ge_line_hits, ge_scaled_hits), (line_hits, scaled_hits));
}

/// Differential collision verification on real decoded retail glTF models:
/// 1. `gltf_to_model` -> `cem_to_collision_model` -> `ModelCatalog` vs `CemReferenceModels`
/// 2. the catalog vs the cache's stored meshes
///
/// Emits `RETAIL_GLTF_DIFF: PASS (3 models)` or `RETAIL_GLTF_DIFF: SKIP (no data root)`.
#[test]
fn gltf_differential_collision_retail_models_when_data_root_present() {
    use std::path::PathBuf;

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let candidates = [
        std::env::var_os("EE_DATA_ROOT").map(PathBuf::from),
        Some(repo_root.join("build/data-root")),
        Some(repo_root.join("build/open_data/tree")),
    ];
    let Some(models_dir) = candidates.into_iter().flatten().map(|root| root.join("Data/Models")).find(|d| d.is_dir())
    else {
        eprintln!("RETAIL_GLTF_DIFF: SKIP (no data root)");
        return;
    };

    let sample_names = ["air_a10_10.gltf", "air_apache_10.gltf", "bld_capitol_15.gltf"];
    let mut tested = 0usize;
    for name in sample_names {
        let path = models_dir.join(name);
        assert!(path.is_file(), "expected retail sample model {name} at {path:?}");
        let bytes = std::fs::read(&path).expect("read retail glTF");
        let dir = path.parent().unwrap().to_path_buf();
        let mut resolve = |uri: &[u8]| std::str::from_utf8(uri).ok().and_then(|s| std::fs::read(dir.join(s)).ok());
        let cem =
            crate::openformats::gltf_to_model(&bytes, Some(&mut resolve), ee_sim::geom::model_store::SharedFrames(&[]))
                .unwrap_or_else(|e| panic!("decode retail {name}: {e:?}"));
        let (line_hits, scaled_hits) = verify_differential_collision(&cem, name);
        assert!(line_hits > 0, "expected line_walk hits on retail model {name}");
        assert!(scaled_hits > 0, "expected scaled_walk hits on retail model {name}");
        let (ge_line_hits, ge_scaled_hits) =
            verify_store_loaded_differential_collision(&cem, &format!("{name}[store_loaded]"));
        assert_eq!((ge_line_hits, ge_scaled_hits), (line_hits, scaled_hits));
        tested += 1;
    }
    assert_eq!(tested, sample_names.len(), "all retail sample models must be verified");
    eprintln!("RETAIL_GLTF_DIFF: PASS ({tested} models)");
}

/// An RGBA PNG of any size (one stored deflate block).
fn rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut ihdr = width.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let mut raw = Vec::new();
    for row in rgba.chunks(width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01, 1];
    z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(&raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &c in &raw {
        a = (a + u32::from(c)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn a_data_picture_lands_in_the_top_left_corner_and_a_larger_one_is_refused() {
    let host = |data: Vec<u8>| TestHost::new(&[("textures\\p.png", &data)]);
    let two = host(rgba_png(2, 1, &[10, 20, 30, 40, 50, 60, 70, 80]));
    assert_eq!(find_data_picture(&two, b"textures\\p.png", 3), Ok(vec![0x280a_141e, 0x5032_3c46, 0, 0, 0, 0, 0, 0, 0]));
    assert!(matches!(find_data_picture(&two, b"textures\\p.png", 1), Err(FindError::Invalid { .. })));
    assert_eq!(find_data_picture(&two, b"textures\\q.png", 3), Err(FindError::NotFound));
    let broken = host(b"not a png".to_vec());
    assert!(matches!(find_data_picture(&broken, b"textures\\p.png", 3), Err(FindError::Invalid { .. })));
}

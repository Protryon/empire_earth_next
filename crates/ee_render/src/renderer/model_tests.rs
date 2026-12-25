//! The models pass: its description with no device (the hierarchy walk, the level of detail, the mesh table, the
//! pieces, the state and piece words, the instanced runs) and its pixels on the fallback adapter.
// a mesh's level-of-detail ranges are a Vec of ranges (one range is a one-level mesh); the fake source's table rows
#![allow(clippy::single_range_in_vec_init, clippy::type_complexity)]

#[path = "model_tests/dynamic.rs"]
mod dynamic;
#[path = "model_tests/gltf.rs"]
mod gltf;
#[path = "model_tests/store.rs"]
mod store;

use super::capture;
use super::commands::FrameCommands;
use super::model_pass::{blend_factors, cull_face, ModelPass};
use super::models::*;
use super::sky_tests::{clear_depth, pixel};
use super::targets::FrameTargets;
use super::terrain::{DirectionalLight, Fog, TerrainSampler};
use super::test_gpu;
use super::textures::{AnimatedTextures, MaterialTexture, TextureLibrary, TextureStage, Textures};
use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};

use gltf::multi_material_hierarchy_gltf;

const IDENTITY: [[f32; 4]; 4] =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn translate(x: f32) -> [[f32; 4]; 4] {
    let mut t = IDENTITY;
    t[0][3] = x;
    t
}

/// A fake hierarchy: model i's facts, its materials (per LOD the same), its sub-models, whether it is visible.
struct Fake {
    models: Vec<(ModelFacts, Vec<MaterialFacts<u32>>, Vec<usize>, bool)>,
    pixel_size: f32,
}

impl ModelSource for Fake {
    type Model = usize;
    type Texture = u32;
    fn facts(&mut self, model: usize) -> ModelFacts {
        self.models[model].0
    }
    fn visible(&mut self, model: usize, _: f32, _: &[[f32; 4]; 4]) -> bool {
        self.models[model].3
    }
    fn pixel_size(&mut self, _: usize, _: &[[f32; 4]; 4], _: f32) -> f32 {
        self.pixel_size
    }
    fn view_width(&mut self) -> f32 {
        800.0
    }
    fn material(&mut self, model: usize, index: u32, _: u32) -> MaterialFacts<u32> {
        self.models[model].1[index as usize]
    }
    fn sub_model(&mut self, model: usize, index: u32) -> usize {
        self.models[model].2[index as usize]
    }
}

fn facts(materials: u32, subs: u32, transform: [[f32; 4]; 4]) -> ModelFacts {
    ModelFacts {
        material_count: materials,
        lod_count: 3,
        sub_model_count: subs,
        frame_count: 4,
        scale: 1.0,
        opacity: 1.0,
        transform,
        ..ModelFacts::default()
    }
}

fn material(texture: u32, polygons: u32) -> MaterialFacts<u32> {
    MaterialFacts { texture, polygon_length: polygons, opacity: 1.0, color: [1.0; 3], ..MaterialFacts::default() }
}

#[test]
fn the_level_of_detail_follows_the_size_on_the_screen() {
    // the size's share (times 800 over the view's width, over the detail): 1 or more the finest, 0 the coarsest
    assert_eq!(level_of_detail(1.0, 800.0, 1.0, 3), 0);
    assert_eq!(level_of_detail(40.0, 800.0, 1.0, 3), 0, "past 1: the finest");
    assert_eq!(level_of_detail(0.0, 800.0, 1.0, 3), 2, "3 is past the last");
    assert_eq!(level_of_detail(0.5, 800.0, 1.0, 3), 2, "(1 - 0.5) x 3 = 1.5: ties to even, 2");
    assert_eq!(level_of_detail(0.75, 800.0, 1.0, 3), 1, "0.75 rounds to 1");
    assert_eq!(level_of_detail(0.5, 800.0, 0.5, 3), 0, "the detail halves the size needed");
    assert_eq!(level_of_detail(0.5, 1600.0, 1.0, 2), 1, "the view's width: 800 pixels the reference");
}

#[test]
fn the_walk_composes_transforms_and_skips_the_invisible_and_the_empty() {
    let mut fake = Fake {
        models: vec![
            // the root: two materials (one empty), two sub-models
            (facts(2, 2, translate(10.0)), vec![material(7, 4), material(8, 0)], vec![1, 2], true),
            // an invisible sub-model whose own sub-model is visible
            (facts(1, 1, translate(1.0)), vec![material(9, 2)], vec![3], false),
            (facts(1, 0, translate(2.0)), vec![material(10, 1)], vec![], true),
            (facts(1, 0, translate(3.0)), vec![material(11, 5)], vec![], true),
        ],
        pixel_size: 800.0,
    };
    let walked = model_pieces(&mut fake, 0, 1.0);
    let found: Vec<_> =
        walked.iter().map(|(path, w)| (path.clone(), w.model, w.material.texture, w.world[0][3])).collect();
    assert_eq!(
        found,
        vec![(vec![], 0, 7, 10.0), (vec![0, 0], 3, 11, 14.0), (vec![1], 2, 10, 12.0)],
        "the root's material, then depth first: the invisible sub-model's own sub-model at 10 + 1 + 3"
    );
    assert_eq!(walked[0].1.lod, 0, "the root's level from its size");
    assert_eq!(walked[1].1.lod, 0, "sub-models draw their first level");
}

#[test]
fn a_mesh_is_read_once_and_found_again_by_its_key() {
    let mut table = MeshTable::default();
    let key = MeshKey { name: b"tree".to_vec(), path: vec![], vertices: 3, frames: 1, polygons: 1, content_hash: 1 };
    let loads = std::cell::Cell::new(0);
    let load = || {
        loads.set(loads.get() + 1);
        MeshData { vertex_count: 3, frame_count: 1, indices: vec![0, 1, 2], lods: vec![0..3], ..MeshData::default() }
    };
    let a = table.id(key.clone(), load);
    let b = table.id(key.clone(), load);
    assert_eq!((a, loads.get()), (b, 1));
    let other = table.id(MeshKey { path: vec![0], ..key.clone() }, load);
    assert_ne!(a, other, "a sub-model is its own mesh");
    let same_counts_diff_content = table.id(MeshKey { content_hash: 2, ..key }, load);
    assert_ne!(a, same_counts_diff_content, "distinct geometry with same name and counts must not collide");
    assert_eq!(loads.get(), 3);
    assert!(table.take_data(a).is_some());
    assert!(table.take_data(a).is_none(), "taken once, by the upload");
    assert_eq!(table.get(a).map(|e| e.lods.clone()), Some(vec![0..3]), "the ranges stay");
    table.clear();
    assert!(table.is_empty() && table.get(a).is_none(), "clearing drops all meshes");
}

#[test]
fn stage_ops_and_color_key_encode_cleanly() {
    assert_eq!([StageOp::Modulate, StageOp::Diffuse, StageOp::Texture].map(StageOp::bits), [0, 1, 2]);
    let keyed = ModelState { vertex_color: true, color_key: true, ..ModelState::default() };
    assert_eq!(state_words(&keyed)[12], 0b11, "bit 0 vertex_color, bit 1 color_key");
    let mut d = ModelDraws::default();
    let s = d.state(ModelState::default());
    let mesh = MeshTable::default().id(MeshKey::default(), MeshData::default);
    let base = ModelPiece {
        mesh,
        indices: 0..3,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: IDENTITY,
        texture: None,
        diffuse: [1.0; 4],
        ambient: [1.0; 3],
        specular: [0.0; 3],
        specular_power: 0.0,
        state: s,
        mip_map_bias: -1.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Texture,
        alpha_mode: StageOp::Diffuse,
    };
    let w = piece_words(&base);
    assert_eq!(f32::from_bits(w[30]), -1.0);
    assert_eq!(w[31] & 3, StageOp::Texture.bits());
    assert_eq!((w[31] >> 2) & 3, StageOp::Diffuse.bits());
    d.pieces = vec![base.clone(), ModelPiece { address_mode: AddressMode::Clamp, ..base }];
    assert_eq!(instance_runs(&d), vec![0..1, 1..2], "different address modes split instanced runs");
}

#[test]
fn a_piece_is_the_material_s_range_in_its_level_with_its_frames_and_colours() {
    let mut table = MeshTable::default();
    let mesh = table.id(MeshKey::default(), || MeshData {
        vertex_count: 4,
        frame_count: 3,
        indices: vec![0; 30],
        lods: vec![0..18, 18..30],
        ..MeshData::default()
    });
    let entry = table.get(mesh).unwrap();
    let walked = WalkedPiece {
        model: 0usize,
        depth: 0,
        lod: 1,
        material: MaterialFacts {
            texture: 0u32,
            polygon_start: 1,
            polygon_length: 2,
            vertex_start: 2,
            opacity: 0.5,
            color: [1.0, 0.5, 0.25],
            ..MaterialFacts::default()
        },
        facts: ModelFacts { current_frame: 1, next_frame: 2, fraction: 0.25, opacity: 0.5, ..ModelFacts::default() },
        world: translate(5.0),
    };
    let p = piece(&walked, mesh, entry, None, 3).expect("a piece");
    assert_eq!(p.indices, 21..27, "LOD 1 from 18, polygon 1 of it, two polygons");
    assert_eq!((p.vertex_start, p.frame, p.next_frame, p.fraction), (2, 1, 2, 0.25));
    assert_eq!(p.diffuse, [1.0, 0.5, 0.25, 0.25], "the material's opacity times the model's");
    assert_eq!((p.ambient, p.state), ([1.0, 0.5, 0.25], 3));
    let still = WalkedPiece { facts: ModelFacts { fraction: 0.0, ..walked.facts }, ..walked };
    let p = piece(&still, mesh, entry, None, 0).unwrap();
    assert_eq!((p.next_frame, p.fraction), (1, 0.0), "no fraction: the frame alone");
    let past = WalkedPiece { material: MaterialFacts { polygon_length: 9, ..walked.material }, ..walked };
    assert_eq!(piece(&past, mesh, entry, None, 0), None, "past the level's indices");
}

#[test]
fn states_and_pieces_cross_to_the_gpu_as_words() {
    let state = ModelState {
        lighting: Some(Lighting {
            ambient: [0.25, 0.5, 0.75],
            lights: vec![ModelLight { diffuse: [1.0, 0.5, 0.0], specular: [0.2, 0.4, 0.6], to_light: [0.0, 0.0, 1.0] }],
        }),
        vertex_color: true,
        specular: true,
        fog: Some(Fog { start: 10.0, end: 20.0, color: [255, 0, 51] }),
        alpha_test: Some((CompareFunction::Greater, 12.0)),
        ..ModelState::default()
    };
    let w = state_words(&state);
    let f = f32::from_bits;
    assert_eq!([f(w[0]), f(w[1]), f(w[2]), f(w[3])], [0.25, 0.5, 0.75, 1.0], "the ambient, lit");
    assert_eq!([f(w[4]), f(w[5]), f(w[6])], [10.0, 20.0, 1.0]);
    assert_eq!([f(w[8]), f(w[9]), f(w[10])], [1.0, 0.0, 0.2]);
    assert_eq!((w[12], w[13], w[14], f(w[15])), (0b101, 1, 5, 12.0));
    assert_eq!(
        [f(w[16]), f(w[17]), f(w[18]), f(w[20]), f(w[21]), f(w[22]), f(w[24]), f(w[25]), f(w[26])],
        [1.0, 0.5, 0.0, 0.2, 0.4, 0.6, 0.0, 0.0, 1.0]
    );
    assert_eq!(state_words(&ModelState::default())[3], 0, "unlit");
    assert_eq!(
        state_words(&ModelState { specular: true, ..ModelState::default() })[12] & 4,
        0,
        "specular bit off when unlit"
    );
    let p = ModelPiece {
        mesh: MeshTable::default().id(MeshKey::default(), MeshData::default),
        indices: 0..3,
        vertex_start: 0,
        frame: 0,
        next_frame: 1,
        fraction: 0.5,
        world: translate(7.0),
        texture: None,
        diffuse: [1.0, 0.0, 0.0, 0.5],
        ambient: [0.0, 1.0, 0.0],
        specular: [0.25, 0.5, 0.75],
        specular_power: 16.0,
        state: 4,
        mip_map_bias: -1.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    };
    let w = piece_words(&p);
    assert_eq!(f(w[12]), 7.0, "the translation column");
    assert_eq!(
        (f(w[19]), f(w[21]), f(w[24]), f(w[27]), f(w[28]), w[29], f(w[30])),
        (0.5, 1.0, 0.25, 16.0, 0.5, 4, -1.0)
    );
}

#[test]
fn like_pieces_in_a_row_are_one_instanced_draw() {
    let mut table = MeshTable::default();
    let a = table.id(MeshKey { name: b"a".to_vec(), ..MeshKey::default() }, MeshData::default);
    let b = table.id(MeshKey { name: b"b".to_vec(), ..MeshKey::default() }, MeshData::default);
    let mut d = ModelDraws::default();
    let opaque = d.state(ModelState::default());
    let added = d.state(ModelState { blend: Blend::Add, ..ModelState::default() });
    assert_eq!((opaque, added), (0, 1));
    assert_eq!(d.state(ModelState { blend: Blend::Add, ..ModelState::default() }), 1, "the same state again");
    let base = ModelPiece {
        mesh: a,
        indices: 0..3,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: IDENTITY,
        texture: None,
        diffuse: [1.0; 4],
        ambient: [1.0; 3],
        specular: [0.0; 3],
        specular_power: 0.0,
        state: opaque,
        mip_map_bias: 0.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    };
    d.pieces = vec![
        base.clone(),
        ModelPiece { world: translate(1.0), fraction: 0.5, ..base.clone() },
        ModelPiece { mesh: b, ..base.clone() },
        ModelPiece { mesh: b, frame: 1, ..base.clone() },
        ModelPiece { mesh: b, frame: 1, state: added, ..base.clone() },
        base.clone(),
    ];
    assert_eq!(instance_runs(&d), vec![0..2, 2..3, 3..4, 4..5, 5..6], "the order is kept: a returns as its own run");
}

fn plain_piece(mesh: MeshId, state: u32) -> ModelPiece {
    ModelPiece {
        mesh,
        indices: 0..6,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: IDENTITY,
        texture: None,
        diffuse: [1.0; 4],
        ambient: [1.0; 3],
        specular: [0.0; 3],
        specular_power: 0.0,
        state,
        mip_map_bias: 0.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    }
}

#[test]
fn a_piece_is_opaque_only_when_its_alpha_is_one_and_nothing_discards_it() {
    let mut textures = crate::renderer::textures::Textures::default();
    let image = crate::renderer::textures::Image { width: 1, height: 1, rgba: vec![255; 4] };
    let texture = Some(textures.insert(image, Default::default()));
    let mesh = MeshTable::default().id(MeshKey::default(), MeshData::default);
    let piece = ModelPiece { texture, ..plain_piece(mesh, 0) };
    let lit = ModelState { lighting: Some(Lighting::default()), ..ModelState::default() };
    let media = |colors, texture| OpaqueMedia { colors, texture };
    let all = media(true, true);
    assert!(piece.replaces(&lit, all));
    // the material's alpha: read when lit from the material only
    assert!(piece.replaces(&lit, media(false, true)), "the vertex colours are not read");
    let faded = ModelPiece { diffuse: [1.0, 1.0, 1.0, 0.996], ..piece.clone() };
    assert!(!faded.replaces(&lit, all));
    let by_vertex = ModelState { vertex_color: true, ..lit.clone() };
    for state in [&by_vertex, &ModelState::default()] {
        assert!(faded.replaces(state, all), "the vertex colour's alpha");
        assert!(!faded.replaces(state, media(false, true)));
    }
    // the texture's alpha, unless the stage takes the colour's
    assert!(!piece.replaces(&lit, media(true, false)));
    let diffuse = ModelPiece { alpha_mode: StageOp::Diffuse, ..piece.clone() };
    assert!(diffuse.replaces(&lit, media(true, false)));
    let keyed = ModelState { color_key: true, ..lit.clone() };
    assert!(!diffuse.replaces(&keyed, media(true, false)), "the colour key discards by the texel's alpha");
    assert!(diffuse.replaces(&keyed, all));
    let textured = ModelPiece { alpha_mode: StageOp::Texture, ..faded };
    assert!(textured.replaces(&lit, all), "the colour's alpha is not read");
    // the alpha test at 255
    let tested = |compare, reference| ModelState { alpha_test: Some((compare, reference)), ..lit.clone() };
    assert!(piece.replaces(&tested(CompareFunction::Greater, 254.0), all));
    assert!(piece.replaces(&tested(CompareFunction::GreaterEqual, 255.0), all));
    assert!(!piece.replaces(&tested(CompareFunction::Greater, 255.0), all));
    assert!(!piece.replaces(&tested(CompareFunction::Less, 128.0), all));
    assert!(!piece.replaces(&tested(CompareFunction::Never, 0.0), all));
    // the blending
    let blended = |blend| ModelState { blend, ..lit.clone() };
    assert!(piece.replaces(&blended(Blend::Other(BlendFactor::One, BlendFactor::Zero)), all));
    assert!(!piece.replaces(&blended(Blend::Add), all));
    assert!(!piece.replaces(&blended(Blend::Other(BlendFactor::SrcAlpha, BlendFactor::One)), all));
    assert!(!piece.replaces(&blended(Blend::Other(BlendFactor::DestColor, BlendFactor::Zero)), all));
}

#[test]
fn a_run_is_split_for_opacity_only_where_it_matters() {
    let mesh = MeshTable::default().id(MeshKey::default(), MeshData::default);
    let states = [ModelState { lighting: Some(Lighting::default()), ..ModelState::default() }];
    let solid = plain_piece(mesh, 0);
    let faded = ModelPiece { diffuse: [1.0, 1.0, 1.0, 0.5], ..solid.clone() };
    let pieces = [solid.clone(), solid.clone(), faded.clone(), faded, solid];
    let runs = |texture| {
        let asked = std::cell::Cell::new(0);
        let runs = runs_for(&pieces, &states, |_| {
            asked.set(asked.get() + 1);
            OpaqueMedia { colors: true, texture }
        });
        assert_eq!(asked.get(), runs.len(), "asked once a run");
        runs.into_iter().map(|r| (r.pieces, r.opaque)).collect::<Vec<_>>()
    };
    assert_eq!(runs(true), vec![(0..2, true), (2..4, false), (4..5, true)]);
    assert_eq!(runs(false), vec![(0..5, false)], "a texture with holes: one run whatever the opacity");
}

/// The same scene through the opaque pipeline and through the blending one, bit for bit: the vertex colours' alpha is
/// made to look unsure by a vertex no triangle uses.
#[test]
fn device_opaque_runs_draw_the_blended_picture() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let size = 64;
    let (color, depth) = test_gpu::target(&gpu, (size, size));
    let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
    let commands = FrameCommands::immediate();
    let targets = FrameTargets {
        device: &gpu.device,
        queue: &gpu.queue,
        color: &color_view,
        color_format: color.format(),
        depth: Some(&depth_view),
        physical: (size, size),
        logical: (size, size),
        commands: &commands,
    };
    let textures = TextureLibrary::default();
    let texel = |i: u32| [(i * 37) as u8, (i * 101 + 13) as u8, (i * 59 + 7) as u8, 255];
    let image = crate::renderer::textures::Image { width: 16, height: 16, rgba: (0..256).flat_map(texel).collect() };
    let load = crate::renderer::textures::TextureLoad { mip_maps: true, ..Default::default() };
    let texture = Some(textures.textures().insert(image, load));
    let mesh_data = |stray: bool| {
        let mut mesh = square();
        for (i, v) in mesh.vertices.iter_mut().enumerate() {
            v.color = 0xff00_0000 | (i as u32 * 0x23_4567);
            v.position[2] = v.position[0] * 0.3;
            v.normal = [0.3, i as f32 * 0.1, 0.8];
        }
        if stray {
            // (each frame gets a fifth vertex)
            let transparent = ModelVertex { color: 0x00ff_ffff, ..ModelVertex::default() };
            mesh.vertices.insert(8, transparent);
            mesh.vertices.insert(4, transparent);
            mesh.vertex_count = 5;
        }
        mesh
    };
    let state = |vertex_color, color_key, alpha_test, blend| ModelState {
        lighting: Some(Lighting {
            ambient: [0.31, 0.27, 0.22],
            lights: vec![ModelLight { diffuse: [0.7, 0.6, 0.5], specular: [0.4; 3], to_light: [0.2, 0.3, 0.9] }],
        }),
        vertex_color,
        color_key,
        alpha_test,
        blend,
        specular: true,
        fog: Some(Fog { start: -0.4, end: 1.7, color: [90, 120, 33] }),
        ..ModelState::default()
    };
    let draw = |stray: bool| {
        let mut meshes = MeshTable::default();
        let mesh = meshes.id(MeshKey::default(), || mesh_data(stray));
        let mut pass = ModelPass::default();
        let mut d = ModelDraws {
            camera_inverse: [[0.9, 0.1, 0.0, 0.0], [-0.1, 0.9, 0.0, 0.0], IDENTITY[2], IDENTITY[3]],
            camera_to_clip: [[1.7, 0.0, 0.0, -0.8], [0.0, 1.7, 0.0, -0.8], [0.0, 0.0, 0.4, 0.3], [0.0, 0.2, 0.1, 1.0]],
            viewport: [0, 0, size, size],
            ..ModelDraws::default()
        };
        let test = Some((CompareFunction::GreaterEqual, 40.0));
        let solid = d.state(state(true, true, test, Blend::Alpha));
        let replacing = d.state(state(true, false, None, Blend::Other(BlendFactor::One, BlendFactor::Zero)));
        let glass = d.state(state(false, false, test, Blend::Alpha));
        let piece = ModelPiece { texture, specular: [0.3, 0.2, 0.6], specular_power: 3.0, ..plain_piece(mesh, solid) };
        let turned = [[0.7, -0.5, 0.0, 0.3], [0.5, 0.7, 0.0, 0.1], [0.1, 0.0, 1.0, -0.05], IDENTITY[3]];
        d.pieces = vec![
            piece.clone(),
            // over it at the same depths: the later one wins, blended or not
            ModelPiece { state: glass, diffuse: [0.2, 0.9, 0.4, 0.4], ..piece.clone() },
            ModelPiece { state: replacing, world: turned, mip_map_bias: 1.3, ..piece.clone() },
            ModelPiece { state: replacing, world: turned, color_mode: StageOp::Diffuse, texture: None, ..piece },
        ];
        test_gpu::fill(&gpu, &color, [200, 10, 70, 255]);
        clear_depth(&gpu, &depth_view, 1.0);
        let sampler = TerrainSampler { mip_linear: true, anisotropy: 8, lod_bias: 0.0 };
        // (blended, the first two are one run)
        let runs = if stray { 3 } else { 4 };
        assert_eq!(pass.draw(&d, sampler, &mut meshes, &textures, &targets), runs);
        assert_eq!(pass.upload_stats().opaque_draws, if stray { 0 } else { 3 });
        capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back")
    };
    let (blended, opaque) = (draw(true), draw(false));
    assert!(blended.as_chunks::<4>().0.iter().filter(|&&p| p != [200, 10, 70, 255]).count() > 1000, "a picture");
    assert!(blended == opaque, "{} bytes differ", blended.iter().zip(&opaque).filter(|(a, b)| a != b).count());
}

#[test]
fn the_depth_and_the_blending_are_the_classic_s() {
    let d = Depth::new(ZBufferMode::TestAndWrite, CompareFunction::LessEqual, (0.0, 1.0));
    assert_eq!((d.test, d.write), (Some(CompareFunction::LessEqual), true), "test and write");
    let d = Depth::new(ZBufferMode::TestOnly, CompareFunction::Less, (0.0, 0.0));
    assert_eq!(
        (d.test, d.write, d.range),
        (Some(CompareFunction::Less), false, (0.0, 0.0)),
        "the rings: test only, in front"
    );
    assert_eq!(Depth::new(ZBufferMode::Disabled, CompareFunction::LessEqual, (0.0, 1.0)).test, None, "off");
    assert_eq!(blend_factors(Blend::Add), (wgpu::BlendFactor::One, wgpu::BlendFactor::One));
    assert_eq!(
        blend_factors(Blend::Other(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha)),
        blend_factors(Blend::Alpha)
    );
    assert_eq!(cull_face(CullMode::Cw), Some(wgpu::Face::Back), "clockwise culling: the back faces");
    assert_eq!(cull_face(CullMode::None), None);
}

/// A unit square's two triangles in two frames: the second one 0.5 to the right.
fn square() -> MeshData {
    let corner = |x: f32, y: f32, dx: f32| ModelVertex {
        position: [x + dx, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        color: 0xffff_ffff,
        uv: [x, y],
    };
    let frame = |dx| vec![corner(0.0, 0.0, dx), corner(1.0, 0.0, dx), corner(0.0, 1.0, dx), corner(1.0, 1.0, dx)];
    MeshData {
        vertex_count: 4,
        frame_count: 2,
        vertices: [frame(0.0), frame(0.5)].concat(),
        indices: vec![0, 1, 2, 1, 3, 2],
        lods: vec![0..6],
    }
}

#[test]
fn the_models_pass_draws_lit_blended_frames_with_the_scene_s_states() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let size = 8;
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
    let mut meshes = MeshTable::default();
    let mesh = meshes.id(MeshKey::default(), square);
    let textures = TextureLibrary::default();
    let mut pass = ModelPass::default();
    // the camera: world x, y over the target's -1..1 as 0..1, depth 0.5
    let mut d = ModelDraws {
        camera_inverse: IDENTITY,
        camera_to_clip: [[2.0, 0.0, 0.0, -1.0], [0.0, 2.0, 0.0, -1.0], [0.0, 0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0]],
        viewport: [0, 0, size, size],
        ..ModelDraws::default()
    };
    // lit: a quarter ambient plus a half light straight on, a red-orange material
    let lit = d.state(ModelState {
        lighting: Some(Lighting {
            ambient: [0.25; 3],
            lights: vec![DirectionalLight { diffuse: [0.5; 3], to_light: [0.0, 0.0, 1.0] }.into()],
        }),
        ..ModelState::default()
    });
    let piece = ModelPiece {
        mesh,
        indices: 0..6,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: IDENTITY,
        texture: None,
        diffuse: [1.0, 0.5, 0.0, 1.0],
        ambient: [1.0, 0.5, 0.0],
        specular: [0.0; 3],
        specular_power: 0.0,
        state: lit,
        mip_map_bias: 0.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    };
    d.pieces = vec![piece.clone()];
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]); // blue (BGRA)
    clear_depth(&gpu, &depth_view, 1.0);
    let sampler = TerrainSampler::default();
    assert_eq!(pass.draw(&d, sampler, &mut meshes, &textures, &targets), 1);
    assert!(pass.holds(mesh) && meshes.take_data(mesh).is_none(), "uploaded once");
    assert_eq!(pass.upload_stats().gpu_buffer_creations, 3);
    pass.begin_frame();
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    // (0.25 + 0.5) x (1, 0.5, 0) = (0.75, 0.375, 0): (191, 96, 0)
    let p = pixel(&pixels, size, 2, 4);
    let near = |a: u8, b: i32| (i32::from(a) - b).abs() <= 1;
    assert!(near(p[2], 191) && near(p[1], 96) && p[0] == 0, "{p:?}");

    // half way to frame 1 (0.25 right): the left quarter shows the blue below; the depth written hides a later piece
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![ModelPiece { next_frame: 1, fraction: 0.5, ..piece.clone() }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 0, 4), [255, 0, 0, 255], "blended to the right: the left column uncovered");
    assert!(near(pixel(&pixels, size, 7, 4)[2], 191), "covered");
    assert_eq!(pass.upload_stats().gpu_buffer_creations, 0, "same capacity");

    // unlit and added: the vertex colour (white) alone, added over what is there; no depth write
    let added = d.state(ModelState {
        blend: Blend::Add,
        depth: Depth { test: Some(CompareFunction::LessEqual), write: false, range: (0.0, 1.0) },
        ..ModelState::default()
    });
    test_gpu::fill(&gpu, &color, [0, 0, 64, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![ModelPiece { state: added, diffuse: [0.0; 4], ..piece.clone() }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 4, 4), [255, 255, 255, 255], "white added: saturated; the material ignored");

    // the alpha test: alpha 0.25 (64) against greater than 128 discards
    let tested = d.state(ModelState {
        lighting: Some(Lighting::default()),
        alpha_test: Some((CompareFunction::Greater, 128.0)),
        ..ModelState::default()
    });
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![ModelPiece { state: tested, diffuse: [1.0, 1.0, 1.0, 0.25], ..piece.clone() }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 4, 4), [255, 0, 0, 255], "discarded");

    // the depth range 0..0 (the rings' and bars'): in front of a nearer depth, drawn without writing
    let front = d.state(ModelState {
        depth: Depth { test: Some(CompareFunction::Less), write: false, range: (0.0, 0.0) },
        ..ModelState::default()
    });
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 0.1);
    d.pieces = vec![ModelPiece { state: front, ..piece.clone() }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 4, 4), [255, 255, 255, 255], "drawn in front");

    // two like pieces: one instanced draw
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    let half = |x: f32| ModelPiece {
        world: [[0.5, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], IDENTITY[2], IDENTITY[3]],
        ..piece.clone()
    };
    d.pieces = vec![half(0.0), half(0.5)];
    assert_eq!(pass.draw(&d, sampler, &mut meshes, &textures, &targets), 1, "one draw call");
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert!(near(pixel(&pixels, size, 1, 4)[2], 191) && near(pixel(&pixels, size, 6, 4)[2], 191));

    // A later partial flush uses the second piece as local instance zero.
    pass.begin_frame();
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    assert_eq!(pass.draw_range(&d, 1..2, sampler, &mut meshes, &textures, &targets), 1);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 1, 4), [255, 0, 0, 255]);
    assert!(near(pixel(&pixels, size, 6, 4)[2], 191));
    assert_eq!(pass.upload_stats().gpu_buffer_creations, 0, "shorter flush");

    pass.retain_meshes(&[mesh].into_iter().collect());
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    assert_eq!(pass.upload_stats().gpu_buffer_creations, 3, "new map");

    // colour key: a textured piece with alpha == 0 discards even when alpha testing is off
    let tex_zero_alpha = textures.textures().insert(
        super::textures::Image { width: 1, height: 1, rgba: vec![255, 255, 255, 0] },
        super::textures::TextureLoad::default(),
    );
    let keyed = d.state(ModelState {
        color_key: true,
        blend: Blend::Other(BlendFactor::One, BlendFactor::Zero), // One, Zero: without discard this would overwrite blue with white
        ..ModelState::default()
    });
    test_gpu::fill(&gpu, &color, [255, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![ModelPiece { state: keyed, texture: Some(tex_zero_alpha), ..piece.clone() }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let pixels = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back");
    assert_eq!(pixel(&pixels, size, 4, 4), [255, 0, 0, 255], "colour-keyed texel discarded");

    // clear_meshes drops GPU meshes cleanly
    pass.clear_meshes();
    assert!(!pass.holds(mesh), "cleared from GPU");
}

#[test]
fn specular_highlight_matches_classic_blinn_phong_arithmetic() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let size = 8;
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
    let mut meshes = MeshTable::default();
    let textures = TextureLibrary::default();
    let mut pass = ModelPass::default();
    // Normal pointing straight towards GE camera viewer (0, -1, 0), so N = (0, -1, 0), L = (0, -1, 0),
    // H = normalize(L + V) = (0, -1, 0), dot(N, H) = 1.0 -> full specular highlight.
    // Also test angled normal N = (0, -0.70710678, 0.70710678) with L = (0, 0, 1):
    // H = normalize((0, 0, 1) + (0, -1, 0)) = (0, -0.70710678, 0.70710678) == N -> dot(N, H) = 1.0,
    // while dot(N, L) = 0.70710678 (> 0). With power = 2.0 and angled N2 = (0, -1, 0), dot(N2, H) = 0.70710678 -> pow^2 = 0.5!
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let make_quad = |normal: [f32; 3]| {
        let v = |x, y| ModelVertex { position: [x, y, 0.0], normal, color: 0xffff_ffff, uv: [0.0, 0.0] };
        MeshData {
            vertex_count: 4,
            frame_count: 1,
            vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
            lods: vec![0..6],
        }
    };
    let mesh_peak = meshes.id(
        MeshKey {
            name: b"spec_peak".to_vec(),
            vertices: 4,
            frames: 1,
            polygons: 2,
            content_hash: 1,
            ..Default::default()
        },
        || make_quad([0.0, -s, s]),
    );
    let mut d = ModelDraws {
        camera_inverse: IDENTITY,
        camera_to_clip: [[2.0, 0.0, 0.0, -1.0], [0.0, 2.0, 0.0, -1.0], [0.0, 0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0]],
        viewport: [0, 0, size, size],
        ..ModelDraws::default()
    };
    // Light from (0, 0, 1) with diffuse = 0 and specular = (0.0, 1.0, 0.5); ambient = (0.2, 0.0, 0.0)
    // Material diffuse = ambient = (1.0, 0.0, 0.0), specular = (0.0, 0.5, 1.0), power = 4.0
    // At N = (0, -s, s) == H: ndl = s > 0, ndh = 1.0 -> spec = (0.0, 0.5, 0.5), base = (0.2, 0.0, 0.0)
    // Result RGB = (0.2, 0.5, 0.5) -> BGRA ~ (128, 128, 51, 255)
    let spec_on = d.state(ModelState {
        lighting: Some(Lighting {
            ambient: [0.2, 0.0, 0.0],
            lights: vec![ModelLight { diffuse: [0.0; 3], specular: [0.0, 1.0, 0.5], to_light: [0.0, 0.0, 1.0] }],
        }),
        specular: true,
        ..ModelState::default()
    });
    let spec_off = d.state(ModelState {
        lighting: Some(Lighting {
            ambient: [0.2, 0.0, 0.0],
            lights: vec![ModelLight { diffuse: [0.0; 3], specular: [0.0, 1.0, 0.5], to_light: [0.0, 0.0, 1.0] }],
        }),
        specular: false,
        ..ModelState::default()
    });
    let piece = ModelPiece {
        mesh: mesh_peak,
        indices: 0..6,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: IDENTITY,
        texture: None,
        diffuse: [1.0, 0.0, 0.0, 1.0],
        ambient: [1.0, 0.0, 0.0],
        specular: [0.0, 0.5, 1.0],
        specular_power: 4.0,
        state: spec_on,
        mip_map_bias: 0.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    };
    let sampler = TerrainSampler::default();
    let near = |a: u8, b: i32| (i32::from(a) - b).abs() <= 2;

    // Specular ON: RGB = (0.2, 0.5, 0.5) -> BGRA = (128, 128, 51, 255)
    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![piece.clone()];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("read-back");
    let p = pixel(&px, size, 4, 4);
    assert!(near(p[2], 51) && near(p[1], 128) && near(p[0], 128), "specular ON expected ~(128,128,51), got {p:?}");

    // Specular OFF: RGB = (0.2, 0.0, 0.0) -> BGRA = (0, 0, 51, 255)
    test_gpu::fill(&gpu, &color, [0, 0, 0, 255]);
    clear_depth(&gpu, &depth_view, 1.0);
    d.pieces = vec![ModelPiece { state: spec_off, ..piece }];
    pass.draw(&d, sampler, &mut meshes, &textures, &targets);
    let px = capture::read_texture(&gpu.device, &gpu.queue, &color).expect("read-back");
    let p = pixel(&px, size, 4, 4);
    assert!(near(p[2], 51) && p[1] == 0 && p[0] == 0, "specular OFF expected ~(0,0,51), got {p:?}");
}

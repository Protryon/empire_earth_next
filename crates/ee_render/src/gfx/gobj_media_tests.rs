use super::*;

fn part(frame_count: u32, shares: bool, start: u32, last: u32, model: Option<&[u8]>) -> GraphicFramePart<'_> {
    GraphicFramePart { frame_count, shares, start, last, model }
}

#[test]
fn frame_maps_keep_the_first_value_in_frame_order() {
    let none = part(0, false, 0, 0, None);
    let mut parts = vec![none; PARTS];
    // two parts on one model: their entries share a map, the first insert of a frame wins
    parts[0] = part(6, true, 0, 5, Some(b"a"));
    parts[1] = part(5, true, 4, 8, Some(b"a"));
    // a part on the shared model (no name), one on another model, one too short, one not sharing
    parts[2] = part(5, true, 10, 14, None);
    parts[3] = part(5, true, 0, 4, Some(b"b"));
    parts[4] = part(4, true, 0, 3, Some(b"c"));
    parts[5] = part(9, false, 0, 8, Some(b"d"));
    let (frames, slots) = frame_maps(&parts);
    assert_eq!(frames.len(), PARTS + 1);
    assert_eq!(&slots[..6], &[0, 0, 14, 1, -1, -1]);
    let entries = |slot: usize| frames[slot].clone();
    // part 0: an even count, frames 1 and 3 -1, the last odd frame (5) gives its previous one (4) 1; part 1 (an odd
    // count from 4): 5 and 7 -1
    assert_eq!(entries(0), vec![(1, -1), (3, -1), (4, 1), (5, -1), (7, -1)]);
    assert_eq!(entries(1), vec![(1, -1), (3, -1)]);
    assert_eq!(entries(14), vec![(11, -1), (13, -1)]);
    assert!(frames[2].is_empty());
}

#[test]
fn mip_levels_are_the_sum_below_the_maximum() {
    assert_eq!(mip_levels_to_drop(1, 1, 3), 2);
    assert_eq!(mip_levels_to_drop(2, 1, 3), 3);
    assert_eq!(mip_levels_to_drop(5, 0, 3), 3);
    // a negative record value wraps as the C++'s unsigned sum
    assert_eq!(mip_levels_to_drop(-1, 0, 3), 3);
    assert_eq!(mip_levels_to_drop(-1, 1, 3), 0);
}

struct Models;

fn translation(x: f32, y: f32, z: f32) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
    t
}

/// A fake model's handle (its number the index).
fn h(n: u32) -> ModelHandle {
    ModelHandle::new(n, std::num::NonZeroU32::MIN)
}

impl PartModels<ModelHandle> for Models {
    fn name(&self, model: ModelHandle) -> Vec<u8> {
        match model.index() {
            1 => b"body".to_vec(),
            2 => b"turret_a".to_vec(),
            3 => b"orbital_cw_90_ring".to_vec(),
            4 => b"wheel_front".to_vec(),
            _ => b"turret_b".to_vec(),
        }
    }
    fn internal0(&self, model: ModelHandle) -> GeTransformation {
        translation(model.index() as f32, 0.0, 1.0)
    }
    fn sub_models(&self, model: ModelHandle) -> Vec<ModelHandle> {
        match model.index() {
            1 => vec![h(2), h(3), h(4)],
            2 => vec![h(5)],
            _ => vec![],
        }
    }
}

#[derive(Default)]
struct Found(Vec<String>);

impl PartSink for Found {
    fn turret(&mut self, position: Ge3DPoint, at: &GeTransformation, model: ModelHandle) {
        assert_eq!((at.x(), at.y(), at.z()), (position.x, position.y, position.z));
        self.0.push(format!("turret {} at {} {} {}", model.index(), position.x, position.y, position.z));
    }
    fn orbital(&mut self, model: ModelHandle, _: &crate::openformats::model_info::ModelInfo) {
        self.0.push(format!("orbital {}", model.index()));
    }
    fn maybe_wheel(&mut self, model: ModelHandle, _: &crate::openformats::model_info::ModelInfo) {
        self.0.push(format!("other {}", model.index()));
    }
}

#[test]
fn the_part_scan_walks_depth_first_under_the_combined_transformations() {
    let mut found = Found::default();
    collect_parts(
        &Models,
        |_| crate::openformats::model_info::ModelInfo::constructed(),
        &mut found,
        h(1),
        &translation(10.0, 0.0, 0.0),
    );
    assert_eq!(
        found.0,
        vec![
            "other 1".to_string(),
            "turret 2 at 13 0 2".to_string(),
            "turret 5 at 18 0 3".to_string(),
            "orbital 3".to_string(),
            "other 4".to_string(),
        ]
    );
}

#[test]
fn graphic_media_unload_releases_shared_texture_once() {
    use std::sync::Mutex;
    static SOUNDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    static TEXTURES: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let host = EeGfxGobjHost {
        textures: &Default::default(),
        sound_load: |s| SOUNDS.lock().unwrap().push(s as i32),
        sound_unload: |s| SOUNDS.lock().unwrap().push(-(s as i32)),
        load_texture: |_, name, _| {
            AnimatedTextureId::from_raw(match name {
                "shared" => 1,
                "shadow" => 2,
                "own" => 3,
                _ => panic!("unexpected texture {name}"),
            })
        },
        release_texture: |_, id| TEXTURES.lock().unwrap().push(id.to_raw()),
    };
    let load = EeGfxGobjLoad {
        data_path: None,
        pixel_depth: 32,
        mip_levels_to_drop: 0,
        trilinear: false,
        host: &host,
        models: &crate::model_cache::ModelCache::new(),
    };
    let mut row = GraphicDefinition::default();
    row.sounds[0][0] = 5;
    row.sounds[1][0] = 7;
    row.sounds[0][3] = 6;
    row.names[1] = b"shared".as_slice().into();
    row.names[31] = b"shadow".as_slice().into();
    row.names[2 + 2 * 3] = b"own".as_slice().into();
    let mut obj = LoadedGraphic::default();
    assert_eq!(obj.load(&row, &load), 0);
    assert_eq!(obj.mTextures[3].unwrap().to_raw(), 3);
    assert_eq!(obj.mTextures[4].unwrap().to_raw(), 1);
    obj.unload(&row, &host, load.models);
    assert!(obj.mTextures.iter().all(Option::is_none));
    assert_eq!(*TEXTURES.lock().unwrap(), [3, 1, 2]);
    assert_eq!(*SOUNDS.lock().unwrap(), [5, 7, 6, -5, -7, -6]);
}

#[test]
fn the_player_colour_goes_to_the_materials_named_for_it_in_every_node() {
    use ee_sim::geom::model_store::{CemMaterial, CemModel, Counts};
    let node = |name: &str, materials: &[&str], sub_models: Vec<CemModel>| CemModel {
        name: name.into(),
        counts: Some(Counts { frame: 1, material: materials.len(), sub_model: sub_models.len(), ..Default::default() }),
        materials: materials.iter().map(|&name| CemMaterial { name: name.into(), ..Default::default() }).collect(),
        frames: vec![Default::default()],
        sub_models,
        ..Default::default()
    };
    let models = ModelCache::new();
    let turret = node("turret_a", &["player color"], vec![]);
    let body = node("body", &["body", "player color", "player color"], vec![turret]);
    let root = models.store(&ModelKey::unshared(b"body"), &body).unwrap();
    let mut found = Vec::new();
    player_materials(&models, root, &mut found);
    let sub = models.sub_models(root)[0].unwrap();
    let materials: Vec<_> = found.iter().map(|m| (m.model, m.material)).collect();
    assert_eq!(materials, [(root, 1), (root, 2), (sub, 0)]);
}

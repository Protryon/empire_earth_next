use super::*;
use crate::model_cache::tests::hierarchy;
use crate::renderer::textures::AnimatedTextureId;
use crate::scene::gobj_media::{LoadedGraphic, PlayerMaterial};
use ee_sim::geom::graphic::ModelKey;

fn texture(n: u64) -> MaterialTexture {
    MaterialTexture::current(AnimatedTextureId::from_raw(n).unwrap())
}

fn frame(n: u64, frame: u32) -> MaterialTexture {
    MaterialTexture { frame: Some(frame), ..texture(n) }
}

/// A root of three materials (the textures' frames 0, 1 and 5) with a child (frames 1 and 5) and a grandchild.
fn stored() -> (ModelCache, ModelHandle) {
    let mut model = hierarchy();
    let materials = |model: &mut ee_sim::geom::model_store::CemModel, frames: &[u32]| {
        let one = model.materials[0].clone();
        model.materials = frames
            .iter()
            .map(|&texture_index| ee_sim::geom::model_store::CemMaterial { texture_index, ..one.clone() })
            .collect();
        if let Some(c) = &mut model.counts {
            c.material = frames.len();
        }
    };
    materials(&mut model, &[0, 1, 5]);
    materials(&mut model.sub_models[0], &[1, 5]);
    model.sub_models[0].frames[0].transform.m[0][3] = 8.0;
    let cache = ModelCache::new();
    let root = cache.store(&ModelKey::unshared(b"root"), &model).expect("stored");
    (cache, root)
}

fn textures(draw: &ModelDrawState, path: &[u32]) -> Vec<Option<Option<MaterialTexture>>> {
    let materials = if path.is_empty() { Some(&draw.materials) } else { draw.node(path).map(|o| &o.materials) };
    materials.map(|m| m.iter().map(|m| m.texture).collect()).unwrap_or_default()
}

#[test]
fn a_texture_goes_on_every_material_and_its_frames_on_those_that_name_one() {
    let (cache, root) = stored();
    let mut pose = Pose::of(&cache, root);
    pose.texture(Some(texture(7)));
    let all = Some(Some(texture(7)));
    assert_eq!(textures(&pose.draw, &[]), [all; 3]);
    assert_eq!(textures(&pose.draw, &[0]), [all; 2]);
    assert_eq!(textures(&pose.draw, &[0, 0]), [all]);
    // two frames: the root's frame 5 is past them (the first), the child's keeps the whole texture
    pose.texture_frames(texture(7), 2);
    assert_eq!(textures(&pose.draw, &[]), [all, Some(Some(frame(7, 1))), all]);
    assert_eq!(textures(&pose.draw, &[0]), [Some(Some(frame(7, 1))), all]);
    assert_eq!(textures(&pose.draw, &[0, 0]), [all]);
    // a texture without frames leaves the materials after the first untextured
    pose.texture_frames(texture(7), 0);
    assert_eq!(textures(&pose.draw, &[]), [all, Some(None), Some(None)]);
}

#[test]
fn parts_are_turned_and_coloured_in_their_own_model_only() {
    let (cache, root) = stored();
    let other = cache.store(&ModelKey::unshared(b"other"), &hierarchy()).expect("stored");
    let part = |of| cache.sub_model(of, 0).unwrap();
    let mut turn = GeTransformation::IDENTITY;
    turn.m[0][3] = 2.0;
    let mut pose = Pose::of(&cache, root);
    pose.turn(part(root), &turn);
    pose.turn(part(other), &turn);
    let mut loaded = LoadedGraphic::default();
    loaded.colors[3] = [(root, 1), (part(root), 0), (part(other), 0)]
        .map(|(model, material)| PlayerMaterial { model, material })
        .to_vec();
    loaded.set_color(&mut pose, 3, [1.0, 0.5, 0.0]);
    loaded.set_color(&mut pose, 2, [0.0; 3]);
    let color = Some([1.0, 0.5, 0.0]);
    let drawn = pose.drawn(0.5, ModelState::default());
    assert_eq!((drawn.model, drawn.detail), (DrawnModel::Loaded(root), 0.5));
    assert_eq!(drawn.pose.materials.iter().map(|m| m.diffuse).collect::<Vec<_>>(), [None, color]);
    let [child] = &drawn.pose.node_overrides[..] else { panic!("{:?}", drawn.pose.node_overrides) };
    assert_eq!((&child.path[..], child.pre_transform, child.materials[0].diffuse), (&[0][..], Some(turn.m), color));
}

#[test]
fn a_gates_side_slides_by_its_place_in_the_model() {
    let (cache, root) = stored();
    let mut pose = Pose::of(&cache, root);
    let t = pose.slide(0.25);
    assert_eq!((t.x(), t.y(), t.z()), (-2.0, 0.0, 0.0));
    assert_eq!(pose.draw.post(&[0]), Some(t.m));
    // the innermost node has no sub-model to move
    let leaf = cache.sub_model(cache.sub_model(root, 0).unwrap(), 0).unwrap();
    let mut pose = Pose::of(&cache, leaf);
    assert_eq!(pose.slide(0.25), GeTransformation::IDENTITY);
    assert_eq!(pose.draw, ModelDrawState::default());
}

/// What one unit is drawn with does not reach the next unit of the same model.
#[test]
fn a_draw_shows_nothing_of_the_draw_before_it() {
    let (cache, root) = stored();
    let mut turned = Pose::of(&cache, root);
    turned.slide(1.0);
    turned.color(root, 0, [1.0; 3]);
    turned.frames(3, 4, 0.5);
    cache.set_draw(root, turned.drawn(1.0, ModelState::default()).pose);
    let mut plain = Pose::of(&cache, root);
    plain.place(&GeTransformation::IDENTITY, 2.0);
    cache.set_draw(root, plain.drawn(1.0, ModelState::default()).pose);
    let view = cache.draw_view(root, false).unwrap();
    assert_eq!(view.draw, ModelDrawState { scale: 2.0, ..ModelDrawState::default() });
}

/// A scroll and a stretch of a node, from the vertices as its pose shows them.
#[test]
fn a_part_s_texture_is_scrolled_and_its_vertices_stretched_in_the_pose() {
    let (cache, root) = stored();
    let child = cache.sub_model(root, 0).unwrap();
    let mut pose = ModelDrawState::default();
    let mut part = PosedPart { models: &cache, model: DrawnModel::Loaded(child), path: &[0], pose: &mut pose };
    let (points, uvs) = part.vertices().expect("a loaded model's");
    assert!(!uvs.is_empty());
    part.scroll([0.5, 0.0]);
    part.scroll([0.0, 0.25]);
    let moved: Vec<_> = uvs.iter().map(|uv| [uv[0] + 0.5, uv[1] + 0.25]).collect();
    assert_eq!(part.vertices(), Some((points, moved)));
    part.stretch(4.0, 1.0, 0.0);
    assert!(pose.vertex_edit(&[0]).unwrap().shown.points.is_some());
    assert!(pose.node(&[0, 0]).and_then(|o| o.internal_frame0).is_some(), "the sub-model moves along");
    // a model built in Rust has no part to edit
    let mut pose = ModelDrawState::default();
    PosedPart { models: &cache, model: DrawnModel::None, path: &[], pose: &mut pose }.scroll([1.0; 2]);
    assert_eq!(pose, ModelDrawState::default());
}

use super::*;

#[test]
fn a_built_scroll_moves_one_coordinate_and_its_restore_puts_it_back() {
    let mut tables = TestTables::default();
    let mut t = tables.tables();
    let id = t.with_built(|b| b.create(ModelCounts { polygons: 1, vertices: 3 }, "scroll", false));
    let m = EeGfxModel::Built(id);
    let uvs = |b: &mut BuiltModels| b.view(id).unwrap().uvs;
    t.scroll_v(m, 0.5);
    assert_eq!(t.with_built(uvs), vec![[0.0, 0.5]; 3]);
    // a shift keeps nothing
    t.scroll(m, TexAxis::U, 1.0, false);
    assert_eq!(t.with_built(uvs), vec![[1.0, 0.5]; 3]);
    t.restore_v(m);
    assert_eq!(t.with_built(uvs), vec![[1.0, 0.0]; 3]);
    t.dereference_built(id);
}

/// A unit's texture and frames are put on its model only when it does not have them; what the draws show is the same as
/// with every material set each time.
#[test]
fn a_model_that_has_a_texture_s_frames_gets_them_again_only_after_another_texture() {
    use crate::renderer::textures::TextureStage;
    use ee_sim::geom::graphic::ModelKey;

    let mut tables = TestTables::default();
    let mut animated = tables.textures.animated();
    let mut texture = |frames| {
        EeGfxTexture::new(Some(MaterialTexture::current(animated.insert(
            vec![None; frames],
            0,
            TextureStage::default(),
        ))))
    };
    let (three, one, other) = (texture(3), texture(1), texture(3));
    drop(animated);
    let mut cem = crate::model_cache::tests::tank();
    cem.materials[1].texture_index = 2;
    cem.sub_models[0].materials[0].texture_index = 1;
    let root = tables.models.store(&ModelKey::unshared(b"skipping"), &cem).unwrap();
    let plain = tables.models.store(&ModelKey::unshared(b"plain"), &cem).unwrap();
    let mut t = tables.tables();
    let materials = |t: &RasterTables<'_>, h| {
        t.models.with_root_draw(h, |d, _| (d.materials.clone(), d.node(&[0]).map(|n| n.materials.clone()))).unwrap()
    };
    let framed = |t: &RasterTables<'_>| t.models.with_root_draw(root, |d, _| d.framed).unwrap();
    let steps: [&[ModelOp]; 9] = [
        &[ModelOp::OwnTexture(three), ModelOp::FrameTextures(three)],
        &[ModelOp::OwnTexture(three), ModelOp::FrameTextures(three)],
        &[ModelOp::OwnTexture(other), ModelOp::FrameTextures(other)],
        &[ModelOp::Texture(one)],
        &[ModelOp::OwnTexture(other), ModelOp::FrameTextures(other)],
        &[ModelOp::OwnTexture(other)],
        &[ModelOp::OwnTexture(other), ModelOp::FrameTextures(other)],
        &[ModelOp::OwnTexture(one), ModelOp::FrameTextures(three)],
        &[ModelOp::OwnTexture(EeGfxTexture::new(None)), ModelOp::FrameTextures(EeGfxTexture::new(None))],
    ];
    for (i, step) in steps.into_iter().enumerate() {
        let item = |h, &op: &ModelOp| DrawItem::Model(EeGfxModel::Loaded(h), op);
        let items: Vec<_> = step.iter().map(|op| item(root, op)).collect();
        assert_eq!(t.set_models(&items), items.len());
        for op in step {
            // one by one: nothing is known of the texture before
            t.models.with_root_draw(plain, |d, _| d.framed = None);
            assert_eq!(t.set_models(&[item(plain, op)]), 1);
        }
        assert_eq!(materials(&t, root), materials(&t, plain), "step {i}");
        let known = [Some(three), Some(three), Some(other), None, Some(other), None, Some(other), None, None][i];
        assert_eq!(framed(&t), known.map(|t| t.material().unwrap().texture), "step {i}");
    }
    // a run ends before what is no setter
    let model = EeGfxModel::Loaded(root);
    let items = [
        DrawItem::Model(model, ModelOp::Scale(2.0)),
        DrawItem::Model(EeGfxModel::None, ModelOp::Scale(2.0)),
        DrawItem::Model(model, ModelOp::Draw { opacity: 1.0 }),
        DrawItem::Model(model, ModelOp::Scale(3.0)),
    ];
    assert_eq!(t.set_models(&items), 2);
    assert_eq!(t.models.with_root_draw(root, |d, _| d.scale), Some(2.0));
}

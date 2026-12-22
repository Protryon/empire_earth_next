use ee_base::math::types::Ge3DPoint;
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use ee_sim::{
    geom::{
        catalog::{CatalogBuilder, ModelId},
        graphic::{row_models, ModelKey},
        graphic_store::{GraphicAllocation, GraphicTable},
        model_store::{CemFrame, CemModel, Counts},
        model_tree::ModelTree,
    },
    ids::{PlayerId, SavedUnitId, UnitId},
    units::{kinds::EE_OBJECT_UNIT, player_objects::UnitPtrHandle, tick_driver::offline::UnitArchive},
    world::{Player, Unit},
    World,
};

fn seat() -> PlayerId {
    PlayerId::new(2).unwrap()
}

/// A world with one graphic, whose animations 3 and 4 share one model. `shift`: another graphic's model comes first in
/// the catalog.
fn setup(x: f32, shift: bool) -> (World, ModelId) {
    let mut world = World::new();
    let mesh = CemModel {
        counts: Some(Counts { vertex: 1, frame: 1, ..Default::default() }),
        frames: vec![CemFrame { points: vec![Ge3DPoint::new(x, 2., 3.)], ..Default::default() }],
        ..Default::default()
    };
    let mut graphic =
        GraphicAllocation { record: Default::default(), names: Box::default(), parts: Default::default() };
    graphic.record.fields.mMediaIndex = 4;
    let mut parts = [b"".as_slice(); EE_DATA_GRAPHIC_STATES];
    (parts[3], parts[4]) = (b"walk", b"walk");
    let mut models = CatalogBuilder::default();
    let key = row_models(b"", parts, &graphic.record.fields).1[3].clone().unwrap();
    models.add_model(key, ModelTree::from_cem(&mesh, &[]));
    if shift {
        models.add_model(ModelKey::unshared(b"another"), ModelTree::from_cem(&mesh, &[]));
    }
    models.add_row(0, b"", parts, &graphic.record.fields);
    let mut table = GraphicTable::default();
    let handle = table.push(graphic);
    table.install_models(models.finish().into());
    drop(world.shared.graphics.replace(table, |_| {}));
    let root = world.shared.graphics.model(handle as u64, 3).unwrap();
    let mut data = (**world.data()).clone();
    data.media = vec![handle];
    world.install_data(data.into());
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    world.set_player(seat(), player);
    (world, root)
}

fn populate(world: &mut World, model: Option<ModelId>) -> UnitId {
    let mut unit = Box::new(Unit::new(false));
    unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    let id = SavedUnitId::from_parts(seat(), 1);
    unit.rts.mUnitID = id.raw();
    unit.rts.mPlayer = Some(seat());
    unit.physical_model.model = model;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().register_saved_id(id, key);
    let player = world.player_mut(seat()).unwrap();
    player.buckets[1].first = handle as usize;
    player.buckets[1].count = 1;
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    player.objects.mLastUnit = UnitPtrHandle::from_raw(handle as usize);
    player.rts.mUnitCount = 1;
    key
}

fn archive() -> Vec<u8> {
    let (mut world, root) = setup(1., false);
    populate(&mut world, Some(root));
    UnitArchive::capture(&world).unwrap().encode().unwrap()
}

#[test]
fn physical_models_rebind_to_matching_local_graphics() {
    let bytes = archive();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut world, root) = setup(1., true);
    assert_ne!(root, setup(1., false).1);
    archive.install(&mut world).unwrap();
    let id = SavedUnitId::from_parts(seat(), 1);
    let unit = world.units().get(world.units().id_by_saved(id).unwrap()).unwrap();
    assert_eq!(unit.physical_model.model, Some(root));
    assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
    archive.restore(&mut world).unwrap();

    let (mut empty, _) = setup(1., false);
    populate(&mut empty, None);
    let cleared = UnitArchive::capture(&empty).unwrap();
    cleared.restore(&mut world).unwrap();
    assert_eq!(UnitArchive::capture(&world).unwrap(), cleared);
    archive.restore(&mut world).unwrap();
}

#[test]
fn physical_models_reject_geometry_changes_before_publication() {
    let archive = UnitArchive::decode(&archive()).unwrap();
    let (mut world, _) = setup(9., false);
    assert!(archive.install(&mut world).is_err());
    assert_eq!(world.player(seat()).unwrap().rts.mUnitCount, 0);
    let key = populate(&mut world, None);
    world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 77;
    assert!(archive.restore(&mut world).is_err());
    assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 77);
}

#[test]
fn physical_models_reject_generated_and_unbound_placements() {
    let (mut world, root) = setup(1., false);
    let key = populate(&mut world, None);
    world.units_mut().get_mut(key).unwrap().physical_model.built = Some(ee_sim::world::unit::BuiltModel {
        volumes: ee_sim::world::unit::ModelVolumes { center: Default::default(), radius: 1., bbox: Default::default() },
        mesh: Default::default(),
    });
    assert!(UnitArchive::capture(&world).is_err());
    let placement = &mut world.units_mut().get_mut(key).unwrap().physical_model;
    placement.built = None;
    placement.model = Some(root);
    assert!(UnitArchive::capture(&world).is_ok());
    let mut data = (**world.data()).clone();
    data.media.clear();
    world.install_data(data.into());
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn physical_models_reject_invalid_sparse_records_and_aliases() {
    let bytes = archive();
    let tail = bytes.len() - 21;
    for (offset, value) in [(0, 0), (0, 2), (4, u32::MAX), (8, u32::MAX)] {
        let mut bad = bytes.clone();
        bad[tail + offset..tail + offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(UnitArchive::decode(&bad).is_err());
    }
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut bad = bytes;
    bad[tail + 12] = u8::MAX;
    assert!(UnitArchive::decode(&bad).is_err());
    bad[tail + 12] = 5; // Same local root as slot 4, but not its canonical slot.
    let (mut world, _) = setup(1., false);
    assert!(UnitArchive::decode(&bad).unwrap().install(&mut world).is_err());
}

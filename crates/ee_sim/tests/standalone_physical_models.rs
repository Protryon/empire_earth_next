use ee_base::math::types::Ge3DPoint;
use ee_sim::{
    geom::{
        graphic_store::{GraphicAllocation, GraphicTable},
        model_handle::ModelHandle,
        model_library::{ModelLibrary, ModelTree},
        model_store::{CemFrame, CemModel, Counts},
    },
    ids::{PlayerId, SavedUnitId, UnitId},
    units::{kinds::EE_OBJECT_UNIT, player_objects::UnitPtrHandle, tick_driver::offline::UnitArchive},
    world::{Player, Unit},
    World,
};

fn seat() -> PlayerId {
    PlayerId::new(2).unwrap()
}

fn setup(x: f32, shift: bool) -> (World, ModelLibrary, ModelHandle) {
    let library = ModelLibrary::new();
    let mut world = World::with_models(library.reader());
    let mesh = CemModel {
        counts: Some(Counts { vertex: 1, frame: 1, ..Default::default() }),
        frames: vec![CemFrame { points: vec![Ge3DPoint::new(x, 2., 3.)], ..Default::default() }],
        ..Default::default()
    };
    let tree = ModelTree::from_cem(&mesh, &[]);
    if shift {
        tree.install(&mut world);
    }
    let root = tree.install(&mut world);
    let mut graphic =
        GraphicAllocation { record: Default::default(), names: Box::default(), parts: Default::default() };
    graphic.record.fields.mMediaIndex = 4;
    graphic.record.mModels[3] = Some(root);
    graphic.record.mModels[4] = Some(root);
    let mut table = GraphicTable::default();
    let handle = table.push(graphic, world.collision());
    drop(world.shared.graphics.replace(table, |_| {}));
    let mut data = (**world.data()).clone();
    data.media = vec![handle];
    world.install_data(data.into());
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    world.set_player(seat(), player);
    (world, library, root)
}

fn populate(world: &mut World, model: Option<ModelHandle>) -> UnitId {
    let mut unit = Box::new(Unit::new(false));
    unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    let id = SavedUnitId::from_parts(seat(), 1);
    unit.rts.mUnitID = id.raw();
    unit.rts.mPlayer = Some(seat());
    unit.physical_model.model = model;
    if let Some(root) = model {
        unit.physical_model.collision_model = world.shared.models.reference(root);
    }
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
    let (mut world, _, root) = setup(1., false);
    populate(&mut world, Some(root));
    UnitArchive::capture(&world).unwrap().encode().unwrap()
}

#[test]
fn physical_models_rebind_to_matching_local_graphics() {
    let bytes = archive();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut world, library, root) = setup(1., true);
    archive.install(&mut world).unwrap();
    let id = SavedUnitId::from_parts(seat(), 1);
    let unit = world.units().get(world.units().id_by_saved(id).unwrap()).unwrap();
    assert_eq!(unit.physical_model.model, Some(root));
    assert_eq!(unit.physical_model.collision_model, world.shared.models.collision_id(root));
    assert!(!unit.physical_model.collision_model.is_null());
    assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
    archive.restore(&mut world).unwrap();
    assert_eq!(library.read().get(root).unwrap().references, 2);

    let (mut empty, _, _) = setup(1., false);
    populate(&mut empty, None);
    let cleared = UnitArchive::capture(&empty).unwrap();
    cleared.restore(&mut world).unwrap();
    assert_eq!(library.read().get(root).unwrap().references, 1);
    assert_eq!(UnitArchive::capture(&world).unwrap(), cleared);
    archive.restore(&mut world).unwrap();
    assert_eq!(library.read().get(root).unwrap().references, 2);
}

#[test]
fn physical_models_reject_geometry_changes_before_publication() {
    let archive = UnitArchive::decode(&archive()).unwrap();
    let (mut world, library, root) = setup(9., false);
    assert!(archive.install(&mut world).is_err());
    assert_eq!(world.player(seat()).unwrap().rts.mUnitCount, 0);
    let key = populate(&mut world, None);
    world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 77;
    assert!(archive.restore(&mut world).is_err());
    assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 77);
    assert_eq!(library.read().get(root).unwrap().references, 1);
    world.units_mut().get_mut(key).unwrap().physical_model.model = Some(root);
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn physical_models_reject_generated_and_unbound_placements() {
    let (mut world, _, root) = setup(1., false);
    let key = populate(&mut world, None);
    let collision = world.shared.models.collision_id(root);
    world.units_mut().get_mut(key).unwrap().physical_model.built = Some(ee_sim::world::unit::BuiltModel {
        volumes: ee_sim::world::unit::ModelVolumes { center: Default::default(), radius: 1., bbox: Default::default() },
        mesh: Default::default(),
    });
    assert!(UnitArchive::capture(&world).is_err());
    let placement = &mut world.units_mut().get_mut(key).unwrap().physical_model;
    placement.built = None;
    placement.collision_model = collision;
    assert!(UnitArchive::capture(&world).is_err());
    world.units_mut().get_mut(key).unwrap().physical_model.model = Some(root);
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
    let (mut world, _, _) = setup(1., false);
    assert!(UnitArchive::decode(&bad).unwrap().install(&mut world).is_err());
}

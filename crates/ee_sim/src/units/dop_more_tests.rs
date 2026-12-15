use super::*;
use crate::units::obj_fields::with_doppelganger;
fn configure(dop: u64, edit: impl FnOnce(&mut crate::units::obj_fields::DoppelgangerObj)) {
    crate::world::game_hooks::with_world_mut(|w| edit(w.doppelganger_mut(doppelganger_id(dop).unwrap()).unwrap()));
}
fn view() -> u64 {
    crate::world::game_hooks::with_world_mut(|w| w.register_doppelganger(Default::default()).to_raw())
}
#[test]
fn saved_links_are_unsigned_unit_and_signed_player_before_airport_placement() {
    use crate::units::{player_objects::HumanPlayerHandle, player_objects::UnitPtrHandle};
    let mut world = crate::World::new();
    let mut object = crate::units::obj_fields::DoppelgangerObj::default();
    object.base.mUnit = UnitPtrHandle::from_raw(u32::MAX as usize);
    object.base.mPlayer = HumanPlayerHandle::from_raw(u32::MAX as usize);
    object.base.mIsComplex = true;
    let id = world.register_doppelganger(object);
    let saved = TakeImage.apply(&mut world, id.to_raw());
    assert_eq!((saved.unit, saved.player, saved.model), (u32::MAX, -1, Some(0)));
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeAirport as u32;
    let kind = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(kind, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(kind);
    let (_, handle) = world.units_mut().insert(unit, false);
    world.doppelganger_mut(id).unwrap().base.mUnit = UnitPtrHandle::from_raw(handle as usize);
    let model = GraphicObjectHandle::from_raw(12);
    assert_eq!(PlaceModel { model, last: 4 }.apply(&mut world, id.to_raw()), Some((true, 0, 0)));
}
#[test]
fn clear_unloads_before_reset_and_preserves_the_transform() {
    let dop = view();
    configure(dop, |d| {
        d.complex.mModel = GraphicObjectHandle::from_raw(40);
        d.complex.mTransformation.m[1][3] = 5.;
        d.complex.mIsFoundation = true;
        d.complex.mFrame = 77;
    });
    let mut called = false;
    release_model(dop, GraphicObjectHandle::from_raw(40), |model| {
        assert_eq!(model.raw(), 40);
        assert_eq!(with_doppelganger(dop, |d| d.object.complex.mFrame), Some(77));
        called = true;
    });
    assert!(called);
    let record = with_doppelganger(dop, |d| d.object.complex).unwrap();
    assert_eq!((record.mTileX, record.mTileY, record.mFrame), (-10000, -10000, 0));
    assert_eq!(record.mTransformation.m[1][3], 5.);
    assert!(record.mModel.is_null() && !record.mIsFoundation);
    release_model(dop, record.mModel, |_| panic!("already cleared"));
}
#[test]
fn simple_images_do_not_consume_a_model_index() {
    let dop = view();
    configure(dop, |d| {
        d.base.mIsComplex = false;
        d.complex.mModel = GraphicObjectHandle::from_raw(33);
    });
    assert_eq!(TakeImage.commit(dop).model, None);
    assert_eq!(with_doppelganger(dop, |d| d.object.complex.mModel.raw()), Some(33));
}

#[test]
fn only_a_repaired_and_loaded_model_is_placed() {
    let dop = view();
    for (repair, load) in [(false, true), (true, false), (true, true)] {
        configure(dop, |d| {
            d.base.mIsComplex = true;
            d.complex.mModel = GraphicObjectHandle::from_raw(33);
            d.complex.mTileY = 5;
            d.complex.mFrame = 24;
        });
        let placed = restore_model(
            dop,
            TakeImage.commit(dop).model.unwrap(),
            || {
                assert_eq!(with_doppelganger(dop, |d| d.object.complex.mModel.is_null()), Some(true));
                repair
            },
            |id| {
                assert!(repair);
                assert_eq!(id, 33);
                load.then(|| GraphicObjectHandle::from_raw(40))
            },
            |model| {
                assert_eq!(model.raw(), 40);
                12
            },
        );
        assert_eq!(placed, (repair && load).then_some((false, 0, 5)));
        let r = with_doppelganger(dop, |d| d.object.complex).unwrap();
        assert_eq!((r.mFrame, r.mModel.raw()), if repair && load { (11, 40) } else { (24, 0) });
    }
}
#[test]
fn legacy_foundations_exclude_farms_and_built_units() {
    let mut unit = crate::world::Unit::new(true);
    unit.unit.mHitPoints = 1;
    unit.complex.mIsBuilt = false;
    assert!(old_foundation(&mut unit, true, 0));
    assert!(!old_foundation(&mut unit, true, crate::unit_ids::EEUnitTypeID::kUnitTypeFarm as u32));
    assert!(!old_foundation(&mut unit, false, 0));
    unit.complex.mIsBuilt = true;
    assert!(!old_foundation(&mut unit, true, 0));
}

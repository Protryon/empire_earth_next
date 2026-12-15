use super::*;
use crate::units::obj_fields::with_doppelganger;
fn view() -> u64 {
    crate::world::game_hooks::with_world_mut(|w| w.register_doppelganger(Default::default()).to_raw())
}
#[test]
fn clear_unloads_before_reset_and_preserves_the_transform() {
    let dop = view();
    with_doppelganger_mut(dop, |d| {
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
    with_doppelganger_mut(dop, |d| {
        d.base.mIsComplex = false;
        d.complex.mModel = GraphicObjectHandle::from_raw(33);
    });
    assert_eq!(take_saved_model(dop), None);
    assert_eq!(with_doppelganger(dop, |d| d.object.complex.mModel.raw()), Some(33));
}

#[test]
fn only_a_repaired_and_loaded_model_is_placed() {
    let dop = view();
    for (repair, load) in [(false, true), (true, false), (true, true)] {
        with_doppelganger_mut(dop, |d| {
            d.base.mIsComplex = true;
            d.complex.mModel = GraphicObjectHandle::from_raw(33);
            d.complex.mTileY = 5;
            d.complex.mFrame = 24;
        });
        let placed = restore_model(
            dop,
            take_saved_model(dop).unwrap(),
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
        assert_eq!(placed, (repair && load).then_some((0, 0, 5)));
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

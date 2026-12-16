use super::*;
use crate::world::game_hooks::{GameWorld, WorldAccess};
use std::panic::Location;
use std::sync::Mutex;

struct LocalOwner(Mutex<WorldAccess>);
impl GameWorld for LocalOwner {
    fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        self.0.try_lock().expect("non-reentrant read").read(caller, f);
    }
    fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        self.0.try_lock().expect("non-reentrant write").write(caller, f);
    }
}

fn image(owner: &dyn GameWorld, dop: u64) -> crate::units::obj_fields::DoppelgangerObj {
    owner.inspect(|w| *w.doppelganger(doppelganger_id(dop).unwrap()).unwrap())
}
fn configure(owner: &dyn GameWorld, dop: u64, edit: impl FnOnce(&mut crate::units::obj_fields::DoppelgangerObj)) {
    owner.update(|w| edit(w.doppelganger_mut(doppelganger_id(dop).unwrap()).unwrap()));
}
fn view(owner: &dyn GameWorld) -> u64 {
    owner.update(|w| w.register_doppelganger(Default::default()).to_raw())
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
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    configure(&owner, dop, |d| {
        d.complex.mModel = GraphicObjectHandle::from_raw(40);
        d.complex.mTransformation.m[1][3] = 5.;
        d.complex.mIsFoundation = true;
        d.complex.mFrame = 77;
    });
    let mut called = false;
    release_model_in(&owner, dop, GraphicObjectHandle::from_raw(40), |model| {
        assert_eq!(model.raw(), 40);
        assert_eq!(image(&owner, dop).complex.mFrame, 77);
        called = true;
    });
    assert!(called);
    let record = image(&owner, dop).complex;
    assert_eq!((record.mTileX, record.mTileY, record.mFrame), (-10000, -10000, 0));
    assert_eq!(record.mTransformation.m[1][3], 5.);
    assert!(record.mModel.is_null() && !record.mIsFoundation);
    release_model_in(&owner, dop, record.mModel, |_| panic!("already cleared"));
}
#[test]
fn second_clear_uses_the_link_installed_by_the_unload() {
    use crate::units::player_objects::UnitPtrHandle;
    let cell = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let owner: &dyn GameWorld = &cell;
    let dop = view(owner);
    let unit = owner.update(|world| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false).1);
    configure(owner, dop, |image| {
        image.base.mIsComplex = true;
        image.complex.mModel = GraphicObjectHandle::from_raw(73);
    });
    let (media, complex) = release_model_in(owner, dop, GraphicObjectHandle::from_raw(73), |_| {
        configure(owner, dop, |image| image.base.mUnit = UnitPtrHandle::from_raw(unit as usize));
    });
    assert!(complex);
    assert_eq!(media.unit, unit);
    assert!(image(owner, dop).complex.mModel.is_null());
}

#[test]
fn simple_images_do_not_consume_a_model_index() {
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    configure(&owner, dop, |d| {
        d.base.mIsComplex = false;
        d.complex.mModel = GraphicObjectHandle::from_raw(33);
    });
    assert_eq!(TakeImage.commit_in(&owner, dop).model, None);
    assert_eq!(image(&owner, dop).complex.mModel.raw(), 33);
}

#[test]
fn only_a_loaded_model_is_placed_and_clamped_to_its_last_frame() {
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    for frames in [None, Some(12), Some(0)] {
        configure(&owner, dop, |d| {
            d.base.mIsComplex = true;
            d.complex.mModel = GraphicObjectHandle::from_raw(33);
            d.complex.mTileY = 5;
            d.complex.mFrame = 24;
        });
        assert_eq!(TakeImage.commit_in(&owner, dop).model, Some(33));
        assert!(image(&owner, dop).complex.mModel.is_null());
        let repair = ModelRepair { dop, model: GraphicObjectHandle::from_raw(40) };
        assert_eq!(repair.handle(), 40);
        assert_eq!(repair.place(&owner, frames), frames.map(|_| (false, 0, 5)));
        let r = image(&owner, dop).complex;
        let expected = match frames {
            None => (24, 0),
            Some(0) => (24, 40),
            _ => (11, 40),
        };
        assert_eq!((r.mFrame, r.mModel.raw()), expected);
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

#[test]
fn commit_in_isolates_record_updates_across_two_independent_worlds() {
    use crate::units::dop_records::FoundationMedia;
    let make_owner = |unit_type: u32, model_raw: usize, frame: u32| {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(3);
        let mut cls = crate::world::UnitClass::new();
        cls.fields.mCategory = 2;
        cls.fields.mUnitType = unit_type;
        w.unit_classes_mut().insert(cid, cls);

        let mut u = Box::new(crate::world::Unit::new(true));
        u.unit.mUnitClass = Some(cid);
        u.unit.mHitPoints = 1;
        u.complex.mIsBuilt = false;
        let (uid, uhandle) = w.units_mut().insert(u, false);

        let mut obj = crate::units::obj_fields::DoppelgangerObj::default();
        obj.base.mIsComplex = true;
        obj.complex.mModel = GraphicObjectHandle::from_raw(model_raw);
        obj.complex.mFrame = frame;
        obj.complex.mTileX = 4;
        obj.complex.mTileY = 7;
        let did = w.register_doppelganger(obj);
        (LocalOwner(Mutex::new(WorldAccess::new(w))), uid, uhandle, did)
    };

    let (owner_a, uid_a, uhandle_a, did_a) = make_owner(43, 101, 25);
    let (owner_b, uid_b, uhandle_b, did_b) = make_owner(77, 202, 5);
    assert_eq!(uid_a, uid_b);
    assert_eq!(did_a, did_b);
    let dop_raw = did_a.to_raw();

    // FinishFractions in world A marks only world A's unit as foundation and reports its class kind.
    let media_a = (RecordEdit::FinishFractions { legacy: true }).commit_in(&owner_a, uhandle_a);
    assert_eq!(media_a, Some(FoundationMedia { player: 0, kind: 43 }));
    assert!((&owner_a as &dyn GameWorld).inspect(|w| w.units().get(uid_a).unwrap().complex.mIsFoundation));
    assert!(!(&owner_b as &dyn GameWorld).inspect(|w| w.units().get(uid_b).unwrap().complex.mIsFoundation));
    let media_b = (RecordEdit::FinishFractions { legacy: true }).commit_in(&owner_b, uhandle_b);
    assert_eq!(media_b, Some(FoundationMedia { player: 0, kind: 77 }));
    assert!((&owner_b as &dyn GameWorld).inspect(|w| w.units().get(uid_b).unwrap().complex.mIsFoundation));

    // TakeImage + ModelRepair in world A leaves world B's identically numbered doppelganger untouched.
    let taken_a = TakeImage.commit_in(&owner_a, dop_raw);
    assert_eq!(taken_a.model, Some(101));
    assert_eq!((&owner_b as &dyn GameWorld).inspect(|w| w.doppelganger(did_b).unwrap().complex.mModel.raw()), 202);

    let placed_a = ModelRepair { dop: dop_raw, model: GraphicObjectHandle::from_raw(555) }.place(&owner_a, Some(10));
    assert_eq!(placed_a, Some((false, 4, 7)));
    assert_eq!(
        (&owner_a as &dyn GameWorld).inspect(|w| {
            let c = &w.doppelganger(did_a).unwrap().complex;
            (c.mModel.raw(), c.mFrame)
        }),
        (555, 9)
    );
    assert_eq!(
        (&owner_b as &dyn GameWorld).inspect(|w| {
            let c = &w.doppelganger(did_b).unwrap().complex;
            (c.mModel.raw(), c.mFrame)
        }),
        (202, 5)
    );

    // release_model_in in world A resets only world A's doppelganger.
    let mut unloaded = 0;
    release_model_in(&owner_a, dop_raw, GraphicObjectHandle::from_raw(555), |m| unloaded = m.raw());
    assert_eq!(unloaded, 555);
    assert!((&owner_a as &dyn GameWorld).inspect(|w| w.doppelganger(did_a).unwrap().complex.mModel.is_null()));
    assert_eq!((&owner_b as &dyn GameWorld).inspect(|w| w.doppelganger(did_b).unwrap().complex.mModel.raw()), 202);
}

#[test]
fn restore_links_retains_the_saved_source_and_publishes_the_simple_tile_before_media() {
    use crate::units::dm_body::Records;
    use crate::units::dm_dop::Links;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.reserve_tiles(1);
    let (index, tile) = map.take_next_tile(0.0).unwrap();
    world.install_map(map);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    let viewer = player.as_handle();
    let mut header = FakeWorld::default();
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = std::ptr::from_mut(player.as_mut()).cast();
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mUnitID = 0x0100_0001;
    let (key, unit) = world.units_mut().insert(source, true);
    player.buckets[1].first = unit as usize;
    player.buckets[1].count = 1;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let target = world.register_doppelganger(Default::default());
    Links { unit: Some(0x0100_0001), player: Some(1), tile: Some(tile) }.apply(&mut world, target.to_raw());
    let count = world.units().holders(key).unwrap();
    let (model, restored) = RestoreImage.apply(&mut world, target.to_raw());
    assert_eq!(model, None);
    assert!(restored.linked && !restored.complex);
    assert_eq!(restored.media.unit, unit);
    assert_eq!(world.image(target.to_raw()).player, viewer);
    assert_eq!(world.units().holders(key), Some(count + 1));
    assert_eq!(world.map().unwrap().tile_by_array_index(index as usize).unwrap().doppelgangers(), &[target]);
}

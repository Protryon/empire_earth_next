use super::*;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitCategory;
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

fn image(owner: &dyn GameWorld, dop: DoppelgangerId) -> crate::units::obj_fields::DoppelgangerObj {
    owner.inspect(|w| *w.doppelganger(dop).unwrap())
}
fn configure(
    owner: &dyn GameWorld,
    dop: DoppelgangerId,
    edit: impl FnOnce(&mut crate::units::obj_fields::DoppelgangerObj),
) {
    owner.update(|w| edit(w.doppelganger_mut(dop).unwrap()));
}
fn view(owner: &dyn GameWorld) -> DoppelgangerId {
    owner.update(|w| w.register_doppelganger(Default::default()))
}
#[test]
fn saved_links_are_unsigned_unit_and_signed_player_before_airport_placement() {
    let mut world = crate::World::new();
    let mut object = crate::units::obj_fields::DoppelgangerObj::default();
    object.base.mUnit = ImageLink::Saved(u32::MAX);
    object.base.mPlayer = ImageLink::Saved(u32::MAX);
    object.base.mIsComplex = true;
    let id = world.register_doppelganger(object);
    let saved = TakeImage.apply(&mut world, id);
    assert_eq!((saved.unit, saved.player, saved.model), (u32::MAX, -1, Some(0)));
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeAirport as u32;
    class.fields.mTileSize = 1;
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 4;
    map.reserve_tiles(4);
    map.reset_grid(16);
    for y in 0..4 {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, y, Some(index));
    }
    world.install_map(map);
    let kind = crate::ids::ClassId::new(3);
    world.unit_classes_mut().insert(kind, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.mUnitClass = Some(kind);
    let (_, handle) = world.units_mut().insert_unit(unit, false);
    world.doppelganger_mut(id).unwrap().base.mUnit = ImageLink::Live(handle);
    let model = GraphicObjectHandle::fixture(12);
    assert_eq!(PlaceModel { model: ImageLink::Live(model), last: 4 }.apply(&mut world, id), Some((true, 0, 0)));
    for y in 0..4 {
        assert_eq!(world.map().unwrap().tile(0, y).unwrap().doppelgangers(), &[id]);
    }
}
#[test]
fn simple_images_do_not_consume_a_model_index() {
    let sim_world = &mut crate::World::new();
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    configure(&owner, dop, |d| {
        d.base.mIsComplex = false;
        d.complex.mModel = ImageLink::Saved(33);
    });
    assert_eq!(TakeImage.commit_in(&owner, dop, sim_world).model, None);
    assert_eq!(image(&owner, dop).complex.mModel, ImageLink::Saved(33));
}

#[test]
fn only_a_loaded_model_is_placed_and_clamped_to_its_last_frame() {
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    for frames in [None, Some(12), Some(0)] {
        configure(&owner, dop, |d| {
            d.base.mIsComplex = true;
            d.complex.mModel = ImageLink::Saved(33);
            d.complex.mTileY = 5;
            d.complex.mFrame = 24;
        });
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| TakeImage.commit_in(&owner, dop, sim_world))
                .model,
            Some(33)
        );
        assert!(image(&owner, dop).complex.mModel == ImageLink::None);
        let repair = ModelRepair { dop, model: GraphicObjectHandle::fixture(40) };
        assert_eq!(repair.handle(), GraphicObjectHandle::fixture(40));
        assert_eq!(
            (&owner as &dyn GameWorld).update(|world| repair.place(world, frames)),
            frames.map(|_| (false, 0, 5))
        );
        let r = image(&owner, dop).complex;
        let expected = match frames {
            None => (24, None),
            Some(0) => (24, GraphicObjectHandle::from_raw(40)),
            _ => (11, GraphicObjectHandle::from_raw(40)),
        };
        assert_eq!((r.mFrame, r.mModel.live()), expected);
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
    let make_owner = |unit_type: u32, model_raw: u32, frame: u32| {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(3);
        let mut cls = crate::world::UnitClass::new();
        cls.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding;
        cls.fields.mUnitType = unit_type;
        w.unit_classes_mut().insert(cid, cls);

        let mut u = Box::new(crate::world::Unit::new(true));
        u.unit.mUnitClass = Some(cid);
        u.unit.mHitPoints = 1;
        u.complex.mIsBuilt = false;
        let (uid, uhandle) = w.units_mut().insert(u, false);

        let mut obj = crate::units::obj_fields::DoppelgangerObj::default();
        obj.base.mIsComplex = true;
        obj.complex.mModel = ImageLink::Saved(model_raw);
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
    let dop_raw = did_a;

    // FinishFractions in world A marks only world A's unit as foundation.
    (&owner_a as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        (RecordEdit::FinishFractions { legacy: true }).commit_in(
            &owner_a,
            UnitHandle::from_u64(uhandle_a).unwrap(),
            sim_world,
        )
    });
    assert!((&owner_a as &dyn GameWorld).inspect(|w| w.units().get(uid_a).unwrap().complex.mIsFoundation));
    assert!(!(&owner_b as &dyn GameWorld).inspect(|w| w.units().get(uid_b).unwrap().complex.mIsFoundation));
    (&owner_b as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        (RecordEdit::FinishFractions { legacy: true }).commit_in(
            &owner_b,
            UnitHandle::from_u64(uhandle_b).unwrap(),
            sim_world,
        )
    });
    assert!((&owner_b as &dyn GameWorld).inspect(|w| w.units().get(uid_b).unwrap().complex.mIsFoundation));

    // TakeImage + ModelRepair in world A leaves world B's identically numbered doppelganger untouched.
    let taken_a = (&owner_a as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| TakeImage.commit_in(&owner_a, dop_raw, sim_world));
    assert_eq!(taken_a.model, Some(101));
    assert_eq!(
        (&owner_b as &dyn GameWorld).inspect(|w| w.doppelganger(did_b).unwrap().complex.mModel),
        ImageLink::Saved(202)
    );

    let placed_a = (&owner_a as &dyn GameWorld)
        .update(|world| ModelRepair { dop: dop_raw, model: GraphicObjectHandle::fixture(555) }.place(world, Some(10)));
    assert_eq!(placed_a, Some((false, 4, 7)));
    assert_eq!(
        (&owner_a as &dyn GameWorld).inspect(|w| {
            let c = &w.doppelganger(did_a).unwrap().complex;
            (c.mModel, c.mFrame)
        }),
        (ImageLink::Live(GraphicObjectHandle::fixture(555)), 9)
    );
    assert_eq!(
        (&owner_b as &dyn GameWorld).inspect(|w| {
            let c = &w.doppelganger(did_b).unwrap().complex;
            (c.mModel, c.mFrame)
        }),
        (ImageLink::Saved(202), 5)
    );

    // Retiring the image in world A must not touch the same slot in world B.
    use crate::units::dm_body::{free, game::Game};
    (&owner_a as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| free(&mut Game::for_owner(&owner_a), dop_raw, sim_world));
    assert!((&owner_a as &dyn GameWorld).inspect(|w| w.doppelganger(did_a).is_none()));
    assert_eq!(
        (&owner_b as &dyn GameWorld).inspect(|w| w.doppelganger(did_b).unwrap().complex.mModel),
        ImageLink::Saved(202)
    );
}

#[test]
fn restore_links_retains_the_saved_source_and_publishes_the_simple_tile_before_media() {
    use crate::units::dm_body::Records;
    use crate::units::dm_dop::Links;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    world.name_map(&mut map);
    map.reserve_tiles(1);
    let (index, tile) = map.take_next_tile(0.0).unwrap();
    world.install_map(map);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 1;
    let viewer = world.name_player(&mut player);
    let mut header = FakeWorld::default();
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = Some(world.name_player(&mut player));
    let mut source = Box::new(crate::world::Unit::new(true));
    source.rts.mUnitID = 0x0100_0001;
    let (key, unit) = world.units_mut().insert(source, true);
    player.buckets[1].first = crate::ids::UnitHandle::from_u64(unit);
    player.buckets[1].count = 1;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let target = world.register_doppelganger(Default::default());
    Links { unit: Some(ImageLink::Saved(0x0100_0001)), player: Some(ImageLink::Saved(1)), tile: Some(tile) }
        .apply(&mut world, target);
    let count = world.units().holders(key).unwrap();
    world.restorables.push(Restorable::Doppelganger(target));
    let mut repairs = RepairWalk::default();
    let Some(Restorable::Doppelganger(repair)) = repairs.advance(&mut world) else {
        panic!("saved image");
    };
    let (model, restored) = repair.bound.expect("image bound");
    assert_eq!(model, None);
    assert!(restored.linked && !restored.complex);
    assert_eq!(world.image(target).player, Some(viewer));
    assert_eq!(world.units().holders(key), Some(count + 1));
    assert_eq!(world.map().unwrap().tile_by_array_index(index as usize).unwrap().doppelgangers(), &[target]);
}

#[test]
fn model_completion_places_the_last_image_and_observes_new_registrations() {
    let mut world = crate::World::new();
    let id = world.register_doppelganger(Default::default());
    let mut repairs = RepairWalk::default();
    world.restorables.push(Restorable::Environment(crate::ids::EnvironmentHandle::fixture(7)));
    assert!(matches!(
        repairs.advance(&mut world),
        Some(Restorable::Environment(manager)) if manager == crate::ids::EnvironmentHandle::fixture(7)
    ));
    let model = GraphicObjectHandle::fixture(77);
    let repair = || ModelRepair { dop: id, model };
    world.doppelganger_mut(id).unwrap().complex.mFrame = 25;
    repairs.model_loaded(repair(), Some(12));
    world.restorables.push(Restorable::Calamities(crate::ids::CalamityHelperHandle::fixture(9)));
    assert!(matches!(
        repairs.advance(&mut world),
        Some(Restorable::Calamities(helper)) if helper == crate::ids::CalamityHelperHandle::fixture(9)
    ));
    let image = world.doppelganger(id).unwrap();
    assert_eq!((image.complex.mModel, image.complex.mFrame), (ImageLink::Live(model), 11));

    repairs.model_loaded(repair(), Some(5));
    assert!(repairs.advance(&mut world).is_none());
    assert_eq!(world.doppelganger(id).unwrap().complex.mFrame, 4);
}

#[test]
fn failed_model_disposes_before_the_next_registration_is_bound() {
    let owner = LocalOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let dop = view(&owner);
    let session = &owner as &dyn GameWorld;
    let mut repairs = RepairWalk::default();
    repairs.model_loaded(ModelRepair { dop, model: GraphicObjectHandle::fixture(99) }, None);
    let Some(Restorable::Doppelganger(discard)) = session.update(|world| {
        world.restorables.push(Restorable::Environment(crate::ids::EnvironmentHandle::fixture(3)));
        repairs.advance(world)
    }) else {
        panic!("missing disposal");
    };
    assert!(session.update(|sim_world| discard.deliver(session, sim_world)).is_none());
    session.update(|world| {
        assert!(world.doppelganger(dop).is_none());
        world.restorables.unregister(Restorable::Environment(crate::ids::EnvironmentHandle::fixture(3)));
        world.restorables.push(Restorable::Effects(5));
        assert!(matches!(repairs.advance(world), Some(Restorable::Effects(5))));
        assert!(repairs.advance(world).is_none());
    });
}

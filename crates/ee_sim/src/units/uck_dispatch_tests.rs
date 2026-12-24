use super::*;
use crate::ids::UnitHandle;

#[test]
fn projection_preserves_ship_height_and_uses_the_seabed_only_when_needed() {
    let mut p = [1., 2., -3.];
    project_ground(EEUnitCategory::kUnitCategoryNaval, 0, 0., &mut p, |_, _| unreachable!());
    assert_eq!(p[2], 0.);
    project_ground(EEUnitCategory::kUnitCategorySpaceBuilding, 0, 9., &mut p, |_, _| unreachable!());
    assert_eq!(p[2], 9.);
    project_ground(EEUnitCategory::kUnitCategorySubmergedNaval, 0, 0., &mut p, |_, _| 10.);
    assert_eq!(p[2], 10.);
    project_ground(EEUnitCategory::kUnitCategorySubmergedNaval, 0, 0., &mut p, |_, _| 8.);
    assert_eq!(p[2], 10.);
}

#[test]
fn creation_and_sound_match_each_category() {
    use Creation::*;
    let creation_rows = [Base, Mining, Naval, Space, Building, Submerged];
    let sound_rows = [
        SoundKind::Base,
        SoundKind::Air,
        SoundKind::HelicopterPriest,
        SoundKind::Moving,
        SoundKind::LandPriest,
        SoundKind::Moving,
        SoundKind::Air,
    ];
    let mut table = crate::world::UnitClassTable::new();
    let handle = table.alloc_pending();
    let class = table.by_handle_mut(handle).unwrap();
    for category in 0..35 {
        let own = EEUnitCategory::from_id(category as u32).unwrap();
        let kinds = class_kinds_of(own);
        class.fields.mCategory = own;
        assert_eq!(creation_for_class(class), (handle, creation(kinds)));
        assert_eq!(
            creation(kinds),
            creation_rows[[
                0, 0, 4, 0, 2, 0, 0, 0, 0, 0, 5, 0, 0, 0, 2, 0, 0, 0, 2, 4, 0, 2, 2, 0, 1, 4, 0, 5, 0, 0, 4, 0, 3, 0, 0
            ][category] as usize]
        );
        assert_eq!(
            sound_kind(kinds),
            sound_rows[[
                0, 0, 0, 6, 0, 0, 0, 3, 0, 0, 0, 0, 0, 4, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 0, 3, 0, 5, 6
            ][category] as usize]
        );
    }
}

#[test]
fn creation_matches_all_categories() {
    let bodies = [
        Initializer::Base,
        Initializer::AirAnimal,
        Initializer::Fortress,
        Initializer::Gate,
        Initializer::Helicopter,
        Initializer::HelicopterTransport,
        Initializer::SpaceBuilding,
        Initializer::SpaceTransport,
        Initializer::Building,
        Initializer::Land,
        Initializer::Landable,
        Initializer::Missile,
        Initializer::Naval,
        Initializer::Projectile,
        Initializer::Transport,
    ];
    for cat in 0..35 {
        let kinds = class_kinds_of(EEUnitCategory::from_id(cat as u32).unwrap());
        let expected = [
            0, 0, 8, 10, 12, 9, 0, 4, 9, 13, 0, 13, 11, 0, 0, 9, 14, 5, 14, 8, 11, 6, 0, 9, 8, 3, 4, 0, 1, 2, 8, 4, 6,
            7, 10,
        ][cat] as usize;
        assert_eq!(initializer(kinds), bodies[expected], "category {cat}");
    }
}

#[test]
fn tile_membership_and_priest_media_follow_all_class_categories() {
    use TilePlacement::*;
    for category in 0..35 {
        let kinds = class_kinds_of(EEUnitCategory::from_id(category as u32).unwrap());
        let added = [Base, Footprint, OwnTile, Ambient, Resource, Submerged];
        let removed = [Base, Footprint, OwnTile, Ambient];
        assert_eq!(
            tile_placement(kinds, true),
            added[[
                3, 4, 1, 2, 2, 0, 0, 2, 0, 0, 5, 0, 0, 0, 0, 0, 0, 2, 2, 1, 0, 1, 0, 0, 1, 1, 2, 5, 2, 1, 1, 2, 1, 2, 2
            ][category] as usize]
        );
        assert_eq!(
            tile_placement(kinds, false),
            removed[[
                3, 3, 1, 2, 2, 0, 0, 2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 2, 2, 1, 0, 1, 0, 0, 1, 1, 2, 2, 2, 1, 1, 2, 1, 2, 2
            ][category] as usize]
        );
        assert_eq!(priest_media(kinds), matches!(category, 13 | 14 | 26 | 30));
    }
}

#[test]
fn creation_preserves_missing_slot_and_stale_handle_fallbacks() {
    use crate::units::rec::ClassRef;
    let mut world = crate::World::new();
    let slot = crate::ids::ClassId::new(4);
    let tile = Some([3, 5]);
    assert_eq!(creation_at(&world, ClassRef::Slot(slot), tile), None);
    assert_eq!(creation_at(&world, ClassRef::Slot(slot), None), Some((None, Creation::Base, 0.)));
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategorySubmergedNaval;
    let old = world.unit_classes_mut().insert(slot, class);
    assert_eq!(creation_at(&world, slot.into(), tile), Some((Some(old), Creation::Submerged, 0.)));
    let mut replacement = crate::world::UnitClass::new();
    replacement.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding;
    let new = world.unit_classes_mut().insert(slot, replacement);
    assert_eq!(creation_at(&world, slot.into(), tile), Some((Some(new), Creation::Building, 0.)));
    assert_eq!(creation_at(&world, old.into(), tile), Some((Some(old), Creation::Base, 0.)));
}

#[test]
fn cargo_adjustment_uses_current_fortress_owner_and_passenger_class() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let slot = PlayerId::new(2).unwrap();
    let mut owner = Box::new(Player::new());
    owner.saved.mPopulationCount = 12;
    world.set_player(slot, owner);
    let mut fortress = UnitClass::new();
    fortress.fields.mCategory = EEUnitCategory::kUnitCategoryFortress;
    world.unit_classes_mut().insert(ClassId::new(1), fortress);
    let mut passenger = UnitClass::new();
    passenger.fields.mWeight = 3;
    world.unit_classes_mut().insert(ClassId::new(2), passenger);
    let mut carrier = Box::new(Unit::new(true));
    carrier.rts.mPlayer = Some(slot);
    carrier.unit.mUnitClass = Some(ClassId::new(1));
    let (id, carrier) = world.units_mut().insert(carrier, true);
    let mut cargo = Box::new(Unit::new(true));
    cargo.unit.mUnitClass = Some(ClassId::new(2));
    let (_, cargo) = world.units_mut().insert(cargo, true);
    assert_eq!(
        adjust_population(&mut world, UnitHandle::from_u64(carrier), UnitHandle::from_u64(cargo), false),
        Some(())
    );
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 9);
    assert_eq!(
        adjust_population(&mut world, UnitHandle::from_u64(carrier), UnitHandle::from_u64(cargo), true),
        Some(())
    );
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(ClassId::new(2));
    assert_eq!(adjust_population(&mut world, UnitHandle::from_u64(carrier), UnitHandle::from_u64(cargo), true), None);
    assert_eq!(world.player(slot).unwrap().saved.mPopulationCount, 12);
}

#[test]
fn ambient_footprint_pauses_with_the_next_tile_pending_only_on_final_release() {
    use crate::units::unit_queries::UnitQueries;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for x in 0..2 {
        for y in 0..2 {
            let (slot, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, y, Some(slot));
        }
    }
    world.install_map(map);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryAmbient;
    class.fields.mTileSize = 3;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.mTileX = 0;
    u.rts.mTileY = 0;
    let (id, unit) = world.units_mut().insert(u, true);
    let actor = UnitQueries { unit: UnitHandle::from_u64(unit), class: Some(class) };
    add_to_tiles(&mut world, actor);
    assert_eq!(world.units().holders(id), Some(5));
    assert_eq!(world.units_mut().release_holder(id), Some(4));
    let TileWork::Release { last, mut remaining, .. } = begin_tiles(&mut world, actor, false, &mut None) else {
        panic!("expected teardown")
    };
    assert_eq!(last.unit, UnitHandle::from_u64(unit));
    assert_eq!(world.units().holders(id), Some(1));
    assert_eq!(remaining.next(), Some([1, 2]));
    for x in 0..2 {
        for y in 0..2 {
            assert!(world.map().unwrap().tile(x, y).unwrap().units().is_empty());
        }
    }
    let mut resource = crate::world::UnitClass::new();
    resource.fields.mCategory = EEUnitCategory::kUnitCategoryResource;
    resource.fields.mTileSize = 2;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), resource);
    world.units_mut().get_mut(id).unwrap().rts.mIsQueuedForDelete = true;
    assert!(matches!(
        begin_tiles(&mut world, UnitQueries { unit: UnitHandle::from_u64(unit), class: Some(class) }, true, &mut None),
        TileWork::Done
    ));
    assert_eq!(world.units().holders(id), Some(1));
}

#[test]
fn a_building_uses_its_own_class_size_and_keeps_its_initial_map_through_release() {
    use crate::units::unit_queries::UnitQueries;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(slot));
    world.install_map(map);
    let id = crate::ids::ClassId::new(2);
    let mut building = crate::world::UnitClass::new();
    building.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding;
    building.fields.mTileSize = 2;
    let class = world.unit_classes_mut().insert(id, building);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mTileX = 0;
    u.rts.mTileY = 0;
    u.unit.mUnitClass = Some(id);
    let (key, unit) = world.units_mut().insert(u, true);
    let actor = UnitQueries { unit: UnitHandle::from_u64(unit), class: Some(class) };
    let mut capture = None;
    assert!(matches!(begin_tiles(&mut world, actor, true, &mut capture), TileWork::Done));
    let note = capture.take().unwrap();
    assert_eq!((note.at, note.size), ([0, 0], Some(2)));
    note.footprint(&world).end(&world);
    assert_eq!(world.units_mut().release_holder(key), Some(1));
    let TileWork::Release { fixed_map, mut remaining, .. } = begin_tiles(&mut world, actor, false, &mut capture) else {
        panic!("expected final release")
    };
    assert_eq!(fixed_map, Some(crate::units::rec::MapSource::Published.select(&world).and_then(|m| m.key())));
    assert_eq!(remaining.next(), Some([0, 1]));
    capture.unwrap().footprint(&world).end(&world);
}

#[test]
fn a_destroyed_airport_frees_its_ground_unless_the_published_map_is_no_longer_active() {
    use crate::units::unit_queries::UnitQueries;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, WorldView};
    fn ground() -> Box<Map> {
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 4;
        map.reserve_tiles(16);
        map.reset_grid(16);
        for (x, y) in (0..4).flat_map(|x| (0..4).map(move |y| (x, y))) {
            let (slot, _) = map.take_next_tile(1.).unwrap();
            map.set_grid_slot(x, y, Some(slot));
        }
        map
    }
    fn occupied(map: &Map, unit: Option<UnitHandle>) -> usize {
        let tiles = (0..4).flat_map(|x| (0..4).map(move |y| (x, y)));
        tiles.filter(|&(x, y)| map.tile(x, y).unwrap().units().iter().any(|&u| Some(u) == unit)).count()
    }
    let mut world = crate::World::new();
    let published = world.install_map(ground());
    let mut header = Box::new(FakeWorld::default());
    header.rts.mMap = Some(published);
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let id = crate::ids::ClassId::new(2);
    let mut airport = crate::world::UnitClass::new();
    airport.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding;
    airport.fields.mUnitType = ee_data::known::unit::B_AIRPORT as u32;
    airport.fields.mTileSize = 3;
    let class = world.unit_classes_mut().insert(id, airport);
    let build = |world: &mut crate::World| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.unit.mUnitClass = Some(id);
        let (key, unit) = world.units_mut().insert(u, true);
        let actor = UnitQueries { unit: UnitHandle::from_u64(unit), class: Some(class) };
        add_to_tiles(world, actor);
        assert_eq!((occupied(world.map().unwrap(), actor.unit), world.units().holders(key)), (9, Some(10)));
        (key, actor)
    };

    let (key, actor) = build(&mut world);
    assert_eq!(world.units_mut().release_holder(key), Some(9));
    let mut capture = None;
    let TileWork::Release { last, mut remaining, .. } = begin_tiles(&mut world, actor, false, &mut capture) else {
        panic!("expected final release")
    };
    capture.unwrap().end(&world);
    assert_eq!((last.unit, remaining.next()), (actor.unit, None));
    assert_eq!(occupied(world.map().unwrap(), actor.unit), 0);

    // The next one gets the whole of the freed ground.
    let (key, actor) = build(&mut world);
    world.install_map(ground());
    let mut capture = None;
    assert!(matches!(begin_tiles(&mut world, actor, false, &mut capture), TileWork::Done));
    capture.unwrap().end(&world);
    assert_eq!(occupied(world.map_by_handle(published).unwrap(), actor.unit), 9);
    assert_eq!(world.units().holders(key), Some(10));
}

#[test]
fn region_removal_follows_the_live_placement_after_tile_release() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert_eq!(remaining_region(&world, UnitHandle::from_u64(unit)), None);
    world.units_mut().get_mut(key).unwrap().rts.mTileNode = Some(key);
    assert_eq!(remaining_region(&world, UnitHandle::from_u64(unit)), Some(None));
    let class = crate::ids::ClassId::new(1);
    let handle = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    world.units_mut().get_mut(key).unwrap().unit.mUnitClass = Some(class);
    assert_eq!(remaining_region(&world, UnitHandle::from_u64(unit)), Some(Some(handle)));
    world.units_mut().remove(key);
    assert_eq!(remaining_region(&world, UnitHandle::from_u64(unit)), None);
}

#[test]
fn an_open_gate_excludes_the_head_but_keeps_the_side_targetable() {
    let mut world = crate::World::new();
    let mut gate = crate::world::UnitClass::new();
    gate.fields.mCategory = EEUnitCategory::kUnitCategoryGate;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), gate);
    let (head, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (tail, last) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(head).unwrap();
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mComplexUnit = Some(head);
    unit.complex.mNextPart = Some(tail);
    let unit = world.units_mut().get_mut(tail).unwrap();
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mComplexUnit = Some(tail);
    unit.complex.mPreviousPart = Some(head);
    assert!(part_left_out_in(&world, Some(class), UnitHandle::from_u64(first)));
    assert!(!part_left_out_in(&world, Some(class), UnitHandle::from_u64(last)));
    assert!(!part_left_out_in(&world, None, UnitHandle::from_u64(first)));
}

#[test]
fn wall_placement_uses_the_player_gameplay_id_and_missing_player_fallback() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 7;
    let handle = world.name_player(&mut player);
    world.set_player(crate::ids::PlayerId::new(2).unwrap(), player);
    assert_eq!(CreationPlayer::Handle(Some(handle)).resolve(&world, None), Some(7));
    assert_eq!(CreationPlayer::Handle(None).resolve(&world, None), Some(0));
    assert_eq!(CreationPlayer::Producer.resolve(&world, None), None);
    assert_eq!(CreationPlayer::Explicit(-1).resolve(&world, None), Some(-1));
}

#[test]
fn unit_sound_snapshots_tile_or_model_and_defers_priest_visibility() {
    let mut w = crate::World::new();
    let mut part = Box::new(crate::world::Unit::new(false));
    part.rts.mTileX = 4;
    part.rts.mTileY = 5;
    let (id, unit) = w.units_mut().insert(part, false);
    let simple = SpatialSound::read(&w, UnitHandle::from_u64(unit), DispatchClass::Own);
    assert_eq!(simple.point, [4., 5., 0.]);
    assert!(simple.motion.is_none());
    assert!(simple.visibility.is_none());

    let mut model = Box::new(crate::world::Unit::new(true));
    model.physical_model.location.m[0][3] = 4.25;
    model.physical_model.location.m[1][3] = 5.75;
    model.physical_model.location.m[2][3] = 8.;
    model.complex.mVelocity = 3.;
    let (linked, handle) = w.units_mut().insert(model, true);
    w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(linked);
    assert!(SpatialSound::for_kind(&w, UnitHandle::from_u64(unit), SoundKind::HelicopterPriest).visibility.is_none());
    assert_eq!(
        SpatialSound::for_kind(&w, UnitHandle::from_u64(unit), SoundKind::LandPriest).visibility,
        Some(UnitHandle::from_u64(handle))
    );
    w.units_mut().get_mut(id).unwrap().rts.mTileNode = Some(crate::ids::UnitId::from_parts(1, u32::MAX));
    let priest = SpatialSound::for_kind(&w, UnitHandle::from_u64(unit), SoundKind::HelicopterPriest);
    let air = SpatialSound::for_kind(&w, UnitHandle::from_u64(unit), SoundKind::Air);
    w.units_mut().remove(linked);
    assert_eq!(priest.point, [4.25, 5.75, 8.]);
    assert_eq!(priest.visibility, Some(UnitHandle::from_u64(handle)));
    // No listener is published. Noted moving samples skip Doppler, while
    // air uses the origin without emitting a utility record.
    assert!(priest.motion.is_none());
    let motion = air.motion.as_ref().unwrap();
    assert_eq!(motion.camera, [0.; 3]);
    assert_eq!(motion.velocity, 3.);
    assert!(motion.noted_id.is_none());
    let session = std::sync::Arc::downgrade(&w.shared);
    drop(w);
    assert!(session.upgrade().is_none());
    assert_eq!(air.render(&Default::default(), crate::ids::SoundObjectHandle::fixture(1)), [0., 0., 1.]);
}

#[test]
fn a_disaster_centres_the_footprint_at_the_requested_height() {
    let at = ee_base::math::types::Ge3DPoint::new(14.5, 23.25, 2.25);
    let t = centered_placement(at, 3);
    assert_eq!([t.x(), t.y(), t.z()], [13., 21.75, 2.25]);
}

#[test]
fn gaia_placement_requires_the_player_and_uses_its_gameplay_id() {
    let mut world = crate::World::new();
    assert_eq!(CreationPlayer::Gaia.resolve(&world, None), None);
    let mut gaia = Box::new(crate::world::Player::new());
    gaia.rts.mPlayerID = 23;
    world.set_player(crate::ids::PlayerId::from_index(0).unwrap(), gaia);
    assert_eq!(CreationPlayer::Gaia.resolve(&world, None), Some(23));
}

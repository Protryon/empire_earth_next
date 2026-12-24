use super::*;
use crate::game_ids::EECalamityEnum as Calamity;
use crate::ids::CalamityClassHandle;

#[test]
fn priest_update_uses_the_live_foundation_and_freezes_the_original_frame() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    world.units_mut().name(&mut unit);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryBuildingPriest;
    let handle = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let class = world.unit_classes().by_handle(handle).unwrap();
    unit.rts.mUnitID = 83;
    for (foundation, hp, physics, expected) in [
        (true, 1, 1, Update::None),
        (true, 1, 2, Update::Priest),
        (true, 0, 0, Update::Priest),
        (false, 1, 0, Update::Priest),
    ] {
        unit.physical_model.frame = 0xffff_fffb;
        unit.unit.mHitPoints = hp;
        unit.complex.mIsFoundation = foundation;
        unit.complex.mCurrentPhysicsAction = physics;
        let step = ClassUpdate::read(&world, &unit, class);
        unit.physical_model.frame = 1;
        assert_eq!(step.update, expected);
        assert!(step.shot.is_none());
        assert_eq!(step.class, class.as_handle());
        assert_eq!(
            (step.target.unit.handle, step.target.id, step.target.frame),
            (crate::ids::UnitHandle::from_u64(unit.as_handle()), 83, 0xffff_fffb)
        );
    }
}

#[test]
fn building_update_reads_its_own_calamities_after_dispatch() {
    let mut world = crate::World::new();
    let mut other = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    world.units_mut().name(&mut unit);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryBuilding;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let step = ClassUpdate::read(&world, &unit, world.unit_classes().by_handle(class).unwrap());
    assert_eq!(step.update, Update::Sequence(UpdateSequence::Building));
    use crate::tech::calamity_class::ClassSnapshot;
    use crate::world::heads::CalamityHead;
    let activate = |world: &mut crate::World| {
        let class = ClassSnapshot {
            handle: Some(CalamityClassHandle::fixture(1)),
            kind: Some(Calamity::kCalamityCloaking),
            ..Default::default()
        };
        let mut head = Box::new(CalamityHead::empty());
        head.links.mClass = class.handle;
        world.active_casts.activate_order(head, &class);
    };
    activate(&mut other);
    assert!(!world.active_casts.is_active(Calamity::kCalamityCloaking));
    activate(&mut world);
    assert!(world.active_casts.is_active(Calamity::kCalamityCloaking));
    world.active_casts.remove_active(0);
    assert!(!world.active_casts.is_active(Calamity::kCalamityCloaking));
    assert!(other.active_casts.is_active(Calamity::kCalamityCloaking));
}

#[test]
fn class_effects_keep_derived_class_exceptions() {
    use Effect::*;
    let effects = [
        None, None, Dock, Catalina, Naval, Land, Naval, None, Land, Projectile, None, Projectile, Trail, Naval, Naval,
        Land, Naval, None, Naval, Dock, Naval, Naval, Naval, Land, Dock, Dock, None, Naval, None, None, Dock, None,
        None, Naval, None,
    ];
    for (category, effect) in effects.into_iter().enumerate() {
        let kinds = class_kinds_of(EEUnitCategory::from_id(category as u32).unwrap());
        assert_eq!(effect_for(kinds), effect);
    }
}

#[test]
fn arrival_and_room_use_the_most_specific_transport() {
    let arrival_for = |k| arrival_for(k, |animal| animal, || unreachable!());
    assert_eq!(arrival_for(class_kinds_of(EEUnitCategory::kUnitCategoryAirAnimal)), Arrival::Decided(true));
    assert_eq!(arrival_for(class_kinds_of(EEUnitCategory::kUnitCategoryAirplane)), Arrival::Decided(false));
    assert_eq!(arrival_for(class_kinds_of(EEUnitCategory::kUnitCategoryNavalTransport)), Arrival::Transport);
    assert_eq!(arrival_for(ClassKinds::NAVAL), Arrival::Naval);
    use crate::{
        ids::ClassId,
        units::unit_queries::UnitQueries,
        world::{Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let mut product = UnitClass::new();
    product.fields.mWeight = 2;
    let key = ClassId::new(1);
    world.unit_classes_mut().insert(key, product);
    let mut cargo = Box::new(Unit::new(true));
    cargo.unit.mUnitClass = Some(key);
    let (_, cargo) = world.units_mut().insert(cargo, true);
    let read = |world: &mut crate::World, category: EEUnitCategory| {
        let mut c = UnitClass::new();
        c.fields.mCategory = category;
        let class = world.unit_classes_mut().insert(ClassId::new(category as u16), c);
        Room::read(world, UnitQueries { unit: None, class: Some(class) }, crate::ids::UnitHandle::from_u64(cargo))
    };
    assert!(read(&mut world, EEUnitCategory::kUnitCategoryLandTransport).fits(
        &mut world,
        |_, _| unreachable!(),
        |_, _| unreachable!()
    ));
    let fortress = read(&mut world, EEUnitCategory::kUnitCategoryFortress);
    let queried = std::cell::Cell::new(false);
    assert!(fortress.fits(
        &mut world,
        |_, p| {
            assert_eq!(p, None);
            queried.set(true);
            48
        },
        |_, p| {
            assert_eq!(p, None);
            assert!(queried.get());
            50
        }
    ));
    assert!(!fortress.fits(&mut world, |_, _| 49, |_, _| 50));
    assert!(!read(&mut world, EEUnitCategory::kUnitCategoryAirplane).fits(
        &mut world,
        |_, _| unreachable!(),
        |_, _| unreachable!()
    ));
}

#[test]
fn action_and_update_match_original_class_priorities() {
    let actions = [
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::Building),
        Action::Sequence(ActionSequence::Airplane),
        Action::Sequence(ActionSequence::Naval),
        Action::Sequence(ActionSequence::Land),
        Action::Sequence(ActionSequence::Citizen),
        Action::Sequence(ActionSequence::Helicopter),
        Action::Sequence(ActionSequence::Land),
        Action::Projectile,
        Action::Sequence(ActionSequence::SubmergedNaval),
        Action::Projectile,
        Action::Missile,
        Action::Sequence(ActionSequence::BasicPriest),
        Action::Sequence(ActionSequence::BasicPriest),
        Action::Sequence(ActionSequence::Land),
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::HelicopterTransport),
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::Building),
        Action::Missile,
        Action::Sequence(ActionSequence::Building),
        Action::Sequence(ActionSequence::Citizen),
        Action::Sequence(ActionSequence::Land),
        Action::Sequence(ActionSequence::MiningBuilding),
        Action::Sequence(ActionSequence::Gate),
        Action::Sequence(ActionSequence::HelicopterPriest),
        Action::Sequence(ActionSequence::SubmergedNaval),
        Action::Sequence(ActionSequence::AirAnimal),
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::BuildingPriest),
        Action::Sequence(ActionSequence::Spaceship),
        Action::Sequence(ActionSequence::Building),
        Action::Sequence(ActionSequence::Base),
        Action::Sequence(ActionSequence::PlanetSpaceship),
    ];
    let updates = [
        Update::Sequence(UpdateSequence::Ambient),
        Update::None,
        Update::Sequence(UpdateSequence::Building),
        Update::Sequence(UpdateSequence::Landable),
        Update::Sequence(UpdateSequence::Naval),
        Update::Sequence(UpdateSequence::Land),
        Update::Sequence(UpdateSequence::LandCitizen),
        Update::Sequence(UpdateSequence::Helicopter),
        Update::Sequence(UpdateSequence::Land),
        Update::Projectile,
        Update::Sequence(UpdateSequence::SubmergedNaval),
        Update::Bomb,
        Update::Missile,
        Update::Sequence(UpdateSequence::BasicPriest),
        Update::Sequence(UpdateSequence::BasicPriest),
        Update::Sequence(UpdateSequence::Land),
        Update::Sequence(UpdateSequence::LandTransport),
        Update::Sequence(UpdateSequence::HelicopterTransport),
        Update::Sequence(UpdateSequence::Transport),
        Update::Sequence(UpdateSequence::Building),
        Update::Torpedo,
        Update::Sequence(UpdateSequence::NavalBuilding),
        Update::Sequence(UpdateSequence::NavalCitizen),
        Update::Sequence(UpdateSequence::Land),
        Update::Sequence(UpdateSequence::MiningBuilding),
        Update::Sequence(UpdateSequence::Gate),
        Update::Sequence(UpdateSequence::BasicPriest),
        Update::Sequence(UpdateSequence::SubmergedNaval),
        Update::Sequence(UpdateSequence::AirAnimal),
        Update::Sequence(UpdateSequence::Fortress),
        Update::Priest,
        Update::Sequence(UpdateSequence::Spaceship),
        Update::Sequence(UpdateSequence::SpaceBuilding),
        Update::Sequence(UpdateSequence::Transport),
        Update::Sequence(UpdateSequence::Landable),
    ];
    for i in 0..256 {
        let k = EEUnitCategory::from_id(i as u32).map_or(ClassKinds::NONE, class_kinds_of);
        assert_eq!(&action_for(k), actions.get(i).unwrap_or(&Action::Sequence(ActionSequence::Base)));
        assert_eq!(&update_for(k), updates.get(i).unwrap_or(&Update::None));
    }
}

#[test]
fn unclassified_units_use_the_base_action_without_a_frame_update() {
    assert_eq!(action_for(ClassKinds::NONE), Action::Sequence(ActionSequence::Base));
    assert_eq!(update_for(ClassKinds::NONE), Update::None);
}

#[test]
fn water_arrival_preserves_submerged_radius_priority_and_unordered_comparisons() {
    let world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.mTileX = 2;
    u.rts.mTileY = 3;
    u.complex.mCollisionRadius = 0.01;
    let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
    path.add([2.5, 3.5, 0.], [0.; 3]);
    path.add([4., 4., 0.], [0.; 3]);
    u.waypoints = Some(Box::new(path));
    assert!(water_arrival(&world, &u, Arrival::Naval, 0.025));
    assert!(!water_arrival(&world, &u, Arrival::Submerged, 0.025));
    assert!(water_arrival(&world, &u, Arrival::OffshoreBuilding, 1.));
    u.complex.mCollisionRadius = f32::NAN;
    assert!(water_arrival(&world, &u, Arrival::Submerged, 1.));
    u.rts.mTileX = 0;
    assert!(!water_arrival(&world, &u, Arrival::Submerged, 1.));
    u.complex.mCollisionState = 8;
    assert!(water_arrival(&world, &u, Arrival::Submerged, 1.));
}

#[test]
fn shot_selection_respects_explicit_dispatch_and_current_class() {
    use crate::units::unit_queries::UnitQueries;
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryProjectile;
    let class = world.unit_classes_mut().insert(class_id, class);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.unit.mUnitClass = Some(class_id);
    let (_, unit) = world.units_mut().insert(actor, false);
    let explicit_base = ActionChange::read(UnitQueries { unit, class: None }.resolve(&world));
    let current = ActionChange::for_unit(&world, unit);
    assert_eq!((explicit_base.class, explicit_base.action), (None, action_for(ClassKinds::NONE)));
    assert_eq!((current.class, current.action), (Some(class), Action::Projectile));
    let update = ClassUpdate::for_unit(&mut world, unit).unwrap();
    assert!(update.shot.is_some());
}

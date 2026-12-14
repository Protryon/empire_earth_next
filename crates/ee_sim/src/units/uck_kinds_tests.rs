use super::*;

#[test]
fn priest_update_uses_the_live_foundation_and_freezes_the_original_frame() {
    let mut unit = Box::new(crate::world::Unit::new(true));
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = 0x1e;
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
        let step = ClassUpdate::read(&unit, &class);
        unit.physical_model.frame = 1;
        assert_eq!(step.update, expected);
        assert_eq!(step.class, class.as_handle());
        assert_eq!((step.target.unit, step.target.id, step.target.frame), (unit.as_handle(), 83, 0xffff_fffb));
    }
}

#[test]
fn class_effects_keep_derived_class_exceptions() {
    use Effect::*;
    let effects = [
        None, None, Dock, Catalina, Naval, Land, Naval, None, Land, Projectile, None, Projectile, Trail, Naval, Naval,
        Land, Naval, None, Naval, Dock, Naval, Naval, Naval, Land, Dock, Dock, None, Naval, None, None, Dock, None,
        None, Naval, None,
    ];
    for (category, &kinds) in EE_UNIT_CLASS_KINDS.iter().enumerate() {
        assert_eq!(effect_for(kinds), effects.get(category).copied().unwrap_or(Effect::None));
    }
}

#[test]
fn arrival_and_room_use_the_most_specific_transport() {
    assert_eq!(arrival_for(class_kinds_of(0x1c)), Arrival::Landing(true));
    assert_eq!(arrival_for(class_kinds_of(3)), Arrival::Landing(false));
    assert_eq!(arrival_for(class_kinds_of(0x12)), Arrival::Transport);
    assert_eq!(arrival_for(EE_CLASS_KIND_NAVAL), Arrival::Naval);
    assert!(room_for(EE_CLASS_KIND_LAND_TRANSPORT, || unreachable!()));
    assert!(!room_for(class_kinds_of(0x1d), || false));
    assert!(room_for(class_kinds_of(0x1d), || true));
    assert!(!room_for(EE_CLASS_KIND_LAND, || unreachable!()));
}

#[test]
fn action_and_update_match_original_class_priorities() {
    let actions = [
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_AIRPLANE),
        Action::Sequence(EE_UNITS_ACTION_NAVAL),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_CITIZEN),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Projectile,
        Action::Sequence(EE_UNITS_ACTION_SUBMERGED_NAVAL),
        Action::Projectile,
        Action::Missile,
        Action::Sequence(EE_UNITS_ACTION_BASIC_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_BASIC_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_TRANSPORT),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Missile,
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_CITIZEN),
        Action::Sequence(EE_UNITS_ACTION_LAND),
        Action::Sequence(EE_UNITS_ACTION_MINING_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_GATE),
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_SUBMERGED_NAVAL),
        Action::Sequence(EE_UNITS_ACTION_AIR_ANIMAL),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_BUILDING_PRIEST),
        Action::Sequence(EE_UNITS_ACTION_SPACESHIP),
        Action::Sequence(EE_UNITS_ACTION_BUILDING),
        Action::Sequence(EE_UNITS_ACTION_BASE),
        Action::Sequence(EE_UNITS_ACTION_PLANET_SPACESHIP),
    ];
    let updates = [
        Update::Sequence(EE_UNITS_UPDATE_AMBIENT),
        Update::None,
        Update::Sequence(EE_UNITS_UPDATE_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_LANDABLE),
        Update::Sequence(EE_UNITS_UPDATE_NAVAL),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_LAND_CITIZEN),
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Projectile,
        Update::Sequence(EE_UNITS_UPDATE_SUBMERGED_NAVAL),
        Update::Bomb,
        Update::Missile,
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_LAND_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_BUILDING),
        Update::Torpedo,
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_CITIZEN),
        Update::Sequence(EE_UNITS_UPDATE_LAND),
        Update::Sequence(EE_UNITS_UPDATE_MINING_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_GATE),
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST),
        Update::Sequence(EE_UNITS_UPDATE_SUBMERGED_NAVAL),
        Update::Sequence(EE_UNITS_UPDATE_AIR_ANIMAL),
        Update::Sequence(EE_UNITS_UPDATE_FORTRESS),
        Update::Priest,
        Update::Sequence(EE_UNITS_UPDATE_SPACESHIP),
        Update::Sequence(EE_UNITS_UPDATE_SPACE_BUILDING),
        Update::Sequence(EE_UNITS_UPDATE_TRANSPORT),
        Update::Sequence(EE_UNITS_UPDATE_LANDABLE),
    ];
    for (i, &k) in EE_UNIT_CLASS_KINDS.iter().enumerate() {
        assert_eq!(&action_for(k), actions.get(i).unwrap_or(&Action::Sequence(EE_UNITS_ACTION_BASE)));
        assert_eq!(&update_for(k), updates.get(i).unwrap_or(&Update::None));
    }
}

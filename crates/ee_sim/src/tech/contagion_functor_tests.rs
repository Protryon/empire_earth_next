use super::*;
use crate::tech::calamity_class::EE_CALAMITY_FUNCTOR_NONE;
use crate::world::graphic_effects::GraphicEffectId;

fn class() -> EeCalamityClassFields {
    EeCalamityClassFields {
        mUnitSet: 12,
        mIsBlockedByImmunity: true,
        mFunctorFlag: true,
        mDamage: 7,
        mDamageFactor: 3,
        mBurn: 25,
        mSpreadTime: 1500,
        mRadius: 2.5,
        mChance: 0.25,
        ..EeCalamityClassFields::default()
    }
}

#[test]
fn each_kind_keeps_what_its_constructor_stored() {
    let c = class();
    let fire = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_FIRE);
    assert_eq!((fire.mBurn, fire.mDamage, fire.mSpreadTime, fire.mRadius, fire.mChance), (25, 7, 1500, 2.5, 0.25));
    assert_eq!((fire.mUnitSet, fire.mMode, fire.mUpdates, fire.mFlag), (12, 2, 0, false));
    let plague = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_PLAGUE);
    assert_eq!((plague.mBurn, plague.mDamage, plague.mSpreadTime, plague.mRadius), (0, 7, 1500, 2.5));
    let leprosy = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_LEPROSY);
    assert_eq!((leprosy.mDamage, leprosy.mSpreadTime, leprosy.mRadius, leprosy.mChance), (7, 1500, 0.0, 0.0));
    let area = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_AREA);
    assert_eq!((area.mDamage, area.mSpreadTime, area.mFlag), (3, 1500, false));
    // the mind control and the extra damage pass no damage and no update time to their area effect base
    let extra = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE);
    assert_eq!((extra.mDamage, extra.mSpreadTime, extra.mFlag, extra.mUnitSet), (0, 0, true, 12));
    let mind = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_MIND_CONTROL);
    assert_eq!((mind.mDamage, mind.mSpreadTime, mind.mFlag), (0, 0, false));
    let open = EeContagionFunctorFields::new(
        &EeCalamityClassFields { mIsBlockedByImmunity: false, ..c },
        EE_CALAMITY_FUNCTOR_AREA,
    );
    assert_eq!(open.mMode, 3);
}

#[test]
fn the_getters_are_each_kinds_override_or_the_bases_default() {
    let c = class();
    let fire = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_FIRE).params(false);
    assert_eq!(
        fire,
        EeContagionParams { spread_time: 1500, chance: 0.25, radius: 2.5, flags: EE_CONTAGION_ALLIES_ONLY }
    );
    // the plague tries every second and infects enemies too
    let plague = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_PLAGUE).params(true);
    assert_eq!(
        plague,
        EeContagionParams { spread_time: 1000, chance: 0.25, radius: 2.5, flags: EE_CONTAGION_BLOCKED_BY_IMMUNITY }
    );
    for kind in [
        EE_CALAMITY_FUNCTOR_LEPROSY,
        EE_CALAMITY_FUNCTOR_AREA,
        EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE,
        EE_CALAMITY_FUNCTOR_MIND_CONTROL,
    ] {
        let p = EeContagionFunctorFields::new(&c, kind).params(false);
        assert_eq!(
            p,
            EeContagionParams {
                spread_time: 0,
                chance: 0.0,
                radius: 0.0,
                flags: EE_CONTAGION_SKIPS_SPREAD | EE_CONTAGION_ALLIES_ONLY
            },
            "kind {kind}"
        );
    }
    assert_eq!(
        EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_NONE).params(false).flags,
        EE_CONTAGION_ALLIES_ONLY
    );
}

#[test]
fn the_discrete_time_converts_as_the_members_type() {
    let mut f = EeContagionFunctorFields::new(&class(), EE_CALAMITY_FUNCTOR_AREA);
    assert_eq!(f.discrete_time(), 1500.0);
    f.mSpreadTime = (-2i32) as u32;
    assert_eq!(f.discrete_time(), -2.0);
    f.mKind = EE_CALAMITY_FUNCTOR_FIRE;
    assert_eq!(f.discrete_time(), 4_294_967_294u32 as f32);
}

fn hit(damage: i32) -> EeContagionFunctorHit {
    EeContagionFunctorHit { hits: true, damage }
}

#[test]
fn apply_damages_by_kind_only_after_a_discrete_update() {
    let c = class();
    let mut fire = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_FIRE);
    assert_eq!(fire.apply_damage(100, 1.0), EeContagionFunctorHit::default());
    fire.mUpdates = 3;
    assert_eq!(fire.apply_damage(100, 1.0), hit(21));
    // the fire and the plague hit even for nothing
    fire.mDamage = 0;
    assert_eq!(fire.apply_damage(100, 1.0), hit(0));
    let mut plague = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_PLAGUE);
    plague.mUpdates = 2;
    assert_eq!(plague.apply_damage(1, 1.0), hit(14));
    let mut leprosy = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_LEPROSY);
    leprosy.mUpdates = 2;
    assert_eq!(leprosy.apply_damage(100, 1.0), hit(14));
    assert_eq!(leprosy.apply_damage(10, 1.0), hit(9));
    assert_eq!(leprosy.apply_damage(2, 1.0), EeContagionFunctorHit::default());
    let mut area = EeContagionFunctorFields::new(&c, EE_CALAMITY_FUNCTOR_AREA);
    area.mUpdates = 2;
    assert_eq!(area.apply_damage(100, 1.5), hit(9));
    assert_eq!(area.apply_damage(100, 0.1), EeContagionFunctorHit::default());
    for kind in [EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE, EE_CALAMITY_FUNCTOR_MIND_CONTROL] {
        let mut f = EeContagionFunctorFields::new(&c, kind);
        f.mUpdates = 5;
        assert_eq!(f.apply_damage(100, 1.0), EeContagionFunctorHit::default());
    }
}

#[test]
fn functor_periods_carry_the_remainder_into_the_next_update() {
    let class = class();
    let mut fire =
        ContagionFunctor::from_fields(&class, EeContagionFunctorFields::new(&class, EE_CALAMITY_FUNCTOR_FIRE));
    let mut calamity =
        crate::tech::calamity_record::EeCalamityFields { mTimeElapsedSinceLastUpdate: 500., ..Default::default() };
    fire.update(2700., &mut calamity);
    assert_eq!(calamity.mDiscreteUpdateTime, 1500.);
    assert_eq!((fire.fields.mUpdates, calamity.mTimeElapsedSinceLastUpdate), (2, 200.));
    fire.update(1300., &mut calamity);
    assert_eq!((fire.fields.mUpdates, calamity.mTimeElapsedSinceLastUpdate), (1, 0.));
}

#[test]
fn borrowed_infection_preserves_effect_order_and_defers_flag_changes() {
    use crate::world::outputs::Output;
    let mut world = World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.links.mPlagueEffect = GraphicEffectId::from_handle(71);
    class.links.mBattleCryEffect = GraphicEffectId::from_handle(72);
    world.unit_classes_mut().insert(class_id, class);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.mUnitClass = Some(class_id);
    u.complex.mIsDeletable = true;
    let (id, unit) = world.units_mut().insert_unit(u, false);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let victim = Victim::read(&world, unit.raw_u64()).unwrap();
    let mut functor = ContagionFunctor::default();
    functor.fields.mKind = EE_CALAMITY_FUNCTOR_PLAGUE;
    assert_eq!(functor.infect_in(&mut world, victim, unit, Cast::default()), AfterEffect::Plague);
    assert!(world.units().get(id).unwrap().complex.mIsDeletable);
    functor.fields.mKind = EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE;
    let cast = Cast { caster: Some(unit), ..Default::default() };
    assert_eq!(functor.infect_in(&mut world, victim, unit, cast), AfterEffect::Done);
    assert_eq!(functor.infect_in(&mut world, victim, unit, Cast::default()), AfterEffect::Morale);
    let effect =
        |graphic| Output::Effect { request: unit_effect(unit, GraphicEffectId::from_handle(graphic)), reserved: None };
    assert_eq!(world.take_outputs().unwrap(), [effect(71), effect(72)]);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Plague), None);
    assert!(!world.units().get(id).unwrap().complex.mIsDeletable);
    let before = world.units().get(id).unwrap().complex.mNegativeMorale;
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Morale), None);
    assert_eq!(world.units().get(id).unwrap().complex.mNegativeMorale, before.wrapping_add(1));
    assert_eq!(
        victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::MindControl),
        Some(FollowUp::Halt { cx: unit, change: Some((Some(unit), 0)) })
    );
}

#[test]
fn fire_reads_live_health_and_skips_a_second_ignition() {
    let mut world = World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 80;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.mStats = Some(world.register_upgrade(stats));
    u.complex.mIsDeletable = true;
    let (id, unit) = world.units_mut().insert_unit(u, false);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let victim = Victim::read(&world, unit.raw_u64()).unwrap();
    let fields = EeContagionFunctorFields { mKind: EE_CALAMITY_FUNCTOR_FIRE, mBurn: 25, ..Default::default() };
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    world.shared.graphic_effects.replace(vec![Some(crate::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 0x3e, ..Default::default() },
        object: None,
        linked: [0; 3],
    })]);
    let graphic = world.shared.graphic_effects.id(0);
    let fire = ContagionFunctor { fields, effects: [graphic, None, None] };
    let after = fire.infect_in(&mut world, victim, unit, Cast::default());
    assert_eq!(after, AfterEffect::Fire { damage: 20, reserved: Some(EffectHandle(1)) });
    let cx = &world.units().get(id).unwrap().complex;
    assert!(!cx.mIsDeletable);
    assert_eq!(cx.mFireEffect.mValue, 0);
    assert_eq!(
        world.take_outputs().unwrap(),
        [crate::world::outputs::Output::Effect {
            request: unit_effect(unit, graphic),
            reserved: Some(EffectHandle(1))
        }]
    );
    assert_eq!(
        victim.finish_in(UnitStep::retained(&mut world, victim.key), after),
        Some(FollowUp::Hit { unit, damage: 20 })
    );
    assert_eq!(world.units().get(id).unwrap().complex.mFireEffect.mValue, 1);
    assert_eq!(
        fire.infect_in(&mut world, victim, unit, Cast::default()),
        AfterEffect::Fire { damage: 20, reserved: None }
    );
    assert!(world.take_outputs().is_none());
}

#[test]
fn area_tick_uses_live_attack_and_drops_damage_if_the_victim_is_removed_during_delivery() {
    let mut world = World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.mAttack = 1.5;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.mStats = Some(world.register_upgrade(stats));
    let (id, unit) = world.units_mut().insert_unit(u, false);
    let fields =
        EeContagionFunctorFields { mKind: EE_CALAMITY_FUNCTOR_AREA, mUpdates: 2, mDamage: 3, ..Default::default() };
    let area = ContagionFunctor { fields, effects: [None, None, GraphicEffectId::from_handle(83)] };
    let victim = Victim::read(&world, unit.raw_u64()).unwrap();
    let Tick { victim, after } = area.tick_in(&mut world, unit, victim).unwrap();
    assert_eq!(after, AfterEffect::TickDamage(9));
    assert_eq!(
        world.take_outputs().unwrap(),
        [crate::world::outputs::Output::Effect {
            request: unit_effect(unit, GraphicEffectId::from_handle(83)),
            reserved: None
        }]
    );
    world.units_mut().remove(id);
    world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), after), None);
}

#[test]
fn plague_rechecks_the_flag_after_damage_even_when_no_discrete_update_fired() {
    let mut world = World::new();
    let (id, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    let u = world.units_mut().get_mut(id).unwrap();
    u.unit.mComplexUnit = Some(id);
    u.complex.mIsDeletable = true;
    let mut plague = ContagionFunctor::default();
    plague.fields.mKind = EE_CALAMITY_FUNCTOR_PLAGUE;
    let victim = Victim::read(&world, unit.raw_u64()).unwrap();
    let Tick { victim, after } = plague.tick_in(&mut world, unit, victim).unwrap();
    assert_eq!(after, AfterEffect::Done);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Plague), None);
    assert!(!world.units().get(id).unwrap().complex.mIsDeletable);
}

#[test]
fn silent_plague_finishes_in_place_but_visible_hits_wait_for_delivery() {
    let mut world = World::new();
    let (key, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    let row = world.units_mut().get_mut(key).unwrap();
    row.unit.mComplexUnit = Some(key);
    row.complex.mIsDeletable = true;
    let mut plague = ContagionFunctor::default();
    plague.fields.mKind = EE_CALAMITY_FUNCTOR_PLAGUE;
    assert!(plague.apply_step(UnitStep::for_tick(&mut world, unit)).is_none());
    assert!(!world.units().get(key).unwrap().complex.mIsDeletable);

    plague.fields.mUpdates = 1;
    plague.fields.mDamage = 7;
    let pending = plague.apply_step(UnitStep::for_tick(&mut world, unit)).unwrap();
    assert_eq!(pending.victim.key, key);
    assert!(matches!(pending.pause,Pause::Command(FollowUp::Hit {unit: target, damage:7}) if target == unit));

    world.emit_effect(unit_effect(unit, GraphicEffectId::from_handle(83)));
    let pending = plague.apply_step(UnitStep::for_tick(&mut world, unit)).unwrap();
    assert!(matches!(pending.pause, Pause::Delivery(AfterEffect::TickDamage(7))));
}

use super::*;
use crate::world::graphic_effects::GraphicEffectId;

fn class() -> EeCalamityClassFields {
    EeCalamityClassFields {
        unit_set: 12,
        is_blocked_by_immunity: true,
        functor_flag: true,
        damage: 7,
        damage_factor: 3,
        burn: 25,
        spread_time: 1500,
        radius: 2.5,
        chance: 0.25,
        ..EeCalamityClassFields::default()
    }
}

#[test]
fn each_kind_keeps_what_its_constructor_stored() {
    let c = class();
    let fire = EeContagionFunctorFields::new(&c, FunctorKind::Fire);
    assert_eq!((fire.burn, fire.damage, fire.spread_time, fire.radius, fire.chance), (25, 7, 1500, 2.5, 0.25));
    assert_eq!((fire.unit_set, fire.mode, fire.updates, fire.flag), (12, 2, 0, false));
    let plague = EeContagionFunctorFields::new(&c, FunctorKind::Plague);
    assert_eq!((plague.burn, plague.damage, plague.spread_time, plague.radius), (0, 7, 1500, 2.5));
    let leprosy = EeContagionFunctorFields::new(&c, FunctorKind::Leprosy);
    assert_eq!((leprosy.damage, leprosy.spread_time, leprosy.radius, leprosy.chance), (7, 1500, 0.0, 0.0));
    let area = EeContagionFunctorFields::new(&c, FunctorKind::AreaEffect);
    assert_eq!((area.damage, area.spread_time, area.flag), (3, 1500, false));
    // the mind control and the extra damage pass no damage and no update time to their area effect base
    let extra = EeContagionFunctorFields::new(&c, FunctorKind::ExtraDamage);
    assert_eq!((extra.damage, extra.spread_time, extra.flag, extra.unit_set), (0, 0, true, 12));
    let mind = EeContagionFunctorFields::new(&c, FunctorKind::MindControl);
    assert_eq!((mind.damage, mind.spread_time, mind.flag), (0, 0, false));
    let open = EeContagionFunctorFields::new(
        &EeCalamityClassFields { is_blocked_by_immunity: false, ..c },
        FunctorKind::AreaEffect,
    );
    assert_eq!(open.mode, 3);
}

#[test]
fn the_getters_are_each_kinds_override_or_the_bases_default() {
    let c = class();
    let fire = EeContagionFunctorFields::new(&c, FunctorKind::Fire).params(false);
    assert_eq!(
        fire,
        EeContagionParams {
            spread_time: 1500,
            chance: 0.25,
            radius: 2.5,
            skips_spread: false,
            allies_only: true,
            blocked_by_immunity: false
        }
    );
    // the plague tries every second and infects enemies too
    let plague = EeContagionFunctorFields::new(&c, FunctorKind::Plague).params(true);
    assert_eq!(
        plague,
        EeContagionParams {
            spread_time: 1000,
            chance: 0.25,
            radius: 2.5,
            skips_spread: false,
            allies_only: false,
            blocked_by_immunity: true
        }
    );
    for kind in [FunctorKind::Leprosy, FunctorKind::AreaEffect, FunctorKind::ExtraDamage, FunctorKind::MindControl] {
        let p = EeContagionFunctorFields::new(&c, kind).params(false);
        assert_eq!(
            p,
            EeContagionParams {
                spread_time: 0,
                chance: 0.0,
                radius: 0.0,
                skips_spread: true,
                allies_only: true,
                blocked_by_immunity: false
            },
            "kind {kind:?}"
        );
    }
}

#[test]
fn the_discrete_time_converts_as_the_members_type() {
    let mut f = EeContagionFunctorFields::new(&class(), FunctorKind::AreaEffect);
    assert_eq!(f.discrete_time(), 1500.0);
    f.spread_time = (-2i32) as u32;
    assert_eq!(f.discrete_time(), -2.0);
    f.kind = FunctorKind::Fire;
    assert_eq!(f.discrete_time(), 4_294_967_294u32 as f32);
}

fn hit(damage: i32) -> EeContagionFunctorHit {
    EeContagionFunctorHit { hits: true, damage }
}

#[test]
fn apply_damages_by_kind_only_after_a_discrete_update() {
    let c = class();
    let mut fire = EeContagionFunctorFields::new(&c, FunctorKind::Fire);
    assert_eq!(fire.apply_damage(100, 1.0), EeContagionFunctorHit::default());
    fire.updates = 3;
    assert_eq!(fire.apply_damage(100, 1.0), hit(21));
    // the fire and the plague hit even for nothing
    fire.damage = 0;
    assert_eq!(fire.apply_damage(100, 1.0), hit(0));
    let mut plague = EeContagionFunctorFields::new(&c, FunctorKind::Plague);
    plague.updates = 2;
    assert_eq!(plague.apply_damage(1, 1.0), hit(14));
    let mut leprosy = EeContagionFunctorFields::new(&c, FunctorKind::Leprosy);
    leprosy.updates = 2;
    assert_eq!(leprosy.apply_damage(100, 1.0), hit(14));
    assert_eq!(leprosy.apply_damage(10, 1.0), hit(9));
    assert_eq!(leprosy.apply_damage(2, 1.0), EeContagionFunctorHit::default());
    let mut area = EeContagionFunctorFields::new(&c, FunctorKind::AreaEffect);
    area.updates = 2;
    assert_eq!(area.apply_damage(100, 1.5), hit(9));
    assert_eq!(area.apply_damage(100, 0.1), EeContagionFunctorHit::default());
    for kind in [FunctorKind::ExtraDamage, FunctorKind::MindControl] {
        let mut f = EeContagionFunctorFields::new(&c, kind);
        f.updates = 5;
        assert_eq!(f.apply_damage(100, 1.0), EeContagionFunctorHit::default());
    }
}

#[test]
fn functor_periods_carry_the_remainder_into_the_next_update() {
    let class = class();
    let mut fire = ContagionFunctor::from_fields(&class, EeContagionFunctorFields::new(&class, FunctorKind::Fire));
    let mut calamity =
        crate::tech::calamity_record::EeCalamityFields { time_elapsed_since_last_update: 500., ..Default::default() };
    fire.update(2700., &mut calamity);
    assert_eq!(calamity.discrete_update_time, 1500.);
    assert_eq!((fire.fields.updates, calamity.time_elapsed_since_last_update), (2, 200.));
    fire.update(1300., &mut calamity);
    assert_eq!((fire.fields.updates, calamity.time_elapsed_since_last_update), (1, 0.));
}

#[test]
fn borrowed_infection_preserves_effect_order_and_defers_flag_changes() {
    use crate::world::outputs::Output;
    let mut world = World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.links.plague_effect = GraphicEffectId::from_handle(71);
    class.links.battle_cry_effect = GraphicEffectId::from_handle(72);
    world.unit_classes_mut().insert(class_id, class);
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.unit_class = Some(class_id);
    u.complex.is_deletable = true;
    let (id, unit) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let victim = Victim::read(&world, unit).unwrap();
    let mut functor = ContagionFunctor::default();
    functor.fields.kind = FunctorKind::Plague;
    assert_eq!(functor.infect_in(&mut world, victim, unit, Cast::default()), AfterEffect::Plague);
    assert!(world.units().get(id).unwrap().complex.is_deletable);
    functor.fields.kind = FunctorKind::ExtraDamage;
    let cast = Cast { caster: Some(unit), ..Default::default() };
    assert_eq!(functor.infect_in(&mut world, victim, unit, cast), AfterEffect::Done);
    assert_eq!(functor.infect_in(&mut world, victim, unit, Cast::default()), AfterEffect::Morale);
    let effect =
        |graphic| Output::Effect { request: unit_effect(unit, GraphicEffectId::from_handle(graphic)), reserved: None };
    assert_eq!(world.take_outputs().unwrap(), [effect(71), effect(72)]);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Plague), None);
    assert!(!world.units().get(id).unwrap().complex.is_deletable);
    let before = world.units().get(id).unwrap().complex.negative_morale;
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Morale), None);
    assert_eq!(world.units().get(id).unwrap().complex.negative_morale, before.wrapping_add(1));
    assert_eq!(
        victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::MindControl),
        Some(FollowUp::Halt { cx: unit, change: Some((Some(unit), 0)) })
    );
}

#[test]
fn fire_reads_live_health_and_skips_a_second_ignition() {
    let mut world = World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 80;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.stats = Some(world.register_upgrade(stats));
    u.complex.is_deletable = true;
    let (id, unit) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let victim = Victim::read(&world, unit).unwrap();
    let fields = EeContagionFunctorFields { kind: FunctorKind::Fire, burn: 25, ..Default::default() };
    world.units_mut().get_mut(id).unwrap().rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    world.shared.graphic_effects.replace(vec![Some(crate::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { kind: 0x3e, ..Default::default() },
        object: None,
        linked: [0; 3],
    })]);
    let graphic = world.shared.graphic_effects.id(0);
    let fire = ContagionFunctor { fields, effects: [graphic, None, None] };
    let after = fire.infect_in(&mut world, victim, unit, Cast::default());
    assert_eq!(after, AfterEffect::Fire { damage: 20, reserved: Some(EffectHandle(1)) });
    let cx = &world.units().get(id).unwrap().complex;
    assert!(!cx.is_deletable);
    assert_eq!(cx.fire_effect.value, 0);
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
    assert_eq!(world.units().get(id).unwrap().complex.fire_effect.value, 1);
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
    stats.fields.attack = 1.5;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.stats = Some(world.register_upgrade(stats));
    let (id, unit) = world.units_mut().insert(u, false);
    let fields =
        EeContagionFunctorFields { kind: FunctorKind::AreaEffect, updates: 2, damage: 3, ..Default::default() };
    let area = ContagionFunctor { fields, effects: [None, None, GraphicEffectId::from_handle(83)] };
    let victim = Victim::read(&world, unit).unwrap();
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
    world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), after), None);
}

#[test]
fn plague_rechecks_the_flag_after_damage_even_when_no_discrete_update_fired() {
    let mut world = World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let u = world.units_mut().get_mut(id).unwrap();
    u.unit.complex_unit = Some(id);
    u.complex.is_deletable = true;
    let mut plague = ContagionFunctor::default();
    plague.fields.kind = FunctorKind::Plague;
    let victim = Victim::read(&world, unit).unwrap();
    let Tick { victim, after } = plague.tick_in(&mut world, unit, victim).unwrap();
    assert_eq!(after, AfterEffect::Done);
    assert_eq!(victim.finish_in(UnitStep::retained(&mut world, victim.key), AfterEffect::Plague), None);
    assert!(!world.units().get(id).unwrap().complex.is_deletable);
}

#[test]
fn silent_plague_finishes_in_place_but_visible_hits_wait_for_delivery() {
    let mut world = World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let row = world.units_mut().get_mut(key).unwrap();
    row.unit.complex_unit = Some(key);
    row.complex.is_deletable = true;
    let mut plague = ContagionFunctor::default();
    plague.fields.kind = FunctorKind::Plague;
    assert!(plague.apply_step(UnitStep::for_tick(&mut world, unit)).is_none());
    assert!(!world.units().get(key).unwrap().complex.is_deletable);

    plague.fields.updates = 1;
    plague.fields.damage = 7;
    let pending = plague.apply_step(UnitStep::for_tick(&mut world, unit)).unwrap();
    assert_eq!(pending.victim.key, key);
    assert!(matches!(pending.pause,Pause::Command(FollowUp::Hit {unit: target, damage:7}) if target == unit));

    world.emit_effect(unit_effect(unit, GraphicEffectId::from_handle(83)));
    let pending = plague.apply_step(UnitStep::for_tick(&mut world, unit)).unwrap();
    assert!(matches!(pending.pause, Pause::Delivery(AfterEffect::TickDamage(7))));
}

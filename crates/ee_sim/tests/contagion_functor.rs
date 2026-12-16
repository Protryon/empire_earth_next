//! Exercise the production contagion steps with independent owners and no renderer.
use ee_sim::ids::ClassId;
use ee_sim::tech::calamity_class::{
    EE_CALAMITY_FUNCTOR_AREA, EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE, EE_CALAMITY_FUNCTOR_FIRE, EE_CALAMITY_FUNCTOR_PLAGUE,
};
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::world::effects::{EffectHandle, EffectPlace, EffectRequest};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::outputs::Output;
use ee_sim::world::{Map, Unit, UnitClass};
use ee_sim::World;

fn functor(kind: u32) -> ContagionFunctor {
    ContagionFunctor {
        fields: EeContagionFunctorFields { mKind: kind, mDamage: 10, ..Default::default() },
        effects: [11, 22, 33],
    }
}

fn setup() -> (WorldStore, u64) {
    let mut world = World::new();
    let class_id = ClassId::new(3);
    let mut class = UnitClass::new();
    class.fields.mIsDeletable = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut victim = Box::new(Unit::new(true));
    victim.unit.mUnitClass = Some(class_id);
    victim.unit.mHitPoints = 100;
    victim.complex.mIsDeletable = true;
    victim.complex.mNegativeMorale = 0;
    let (key, handle) = world.units_mut().insert(victim, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    (WorldStore::new(world), handle)
}

#[test]
fn plague_and_morale_steps_stay_with_their_own_arena() {
    let (first, unit) = setup();
    let (second, other) = setup();
    let flags = |world: &World, handle| {
        let cx = &world.units().get_by_handle(handle).unwrap().complex;
        (cx.mIsDeletable, cx.mNegativeMorale)
    };
    let plague = functor(EE_CALAMITY_FUNCTOR_PLAGUE);
    let morale = functor(EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE);
    plague.infect(&first, unit, Cast::default());
    morale.infect(&first, unit, Cast::default());
    assert_eq!(first.inspect(|w| flags(w, unit)), (false, 1));
    assert_eq!(second.inspect(|w| flags(w, other)), (true, 0));
    plague.cure(&first, unit);
    morale.cure(&first, unit);
    assert_eq!(first.inspect(|w| flags(w, unit)), (true, 0));
    plague.apply(&first, unit, Cast::default());
    assert_eq!(first.inspect(|w| flags(w, unit)), (false, 0));
}

#[test]
fn transported_fire_preserves_health_and_finishes_one_effect() {
    let (owner, unit) = setup();
    owner.update(|w| {
        let (carrier, _) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let cx = &mut w.units_mut().get_by_handle_mut(unit).unwrap().complex;
        cx.mPreviousPart = Some(carrier);
        cx.mFireEffect.mValue = 23;
    });
    let mut fire = functor(EE_CALAMITY_FUNCTOR_FIRE);
    fire.fields.mUpdates = 1;
    fire.infect(&owner, unit, Cast::default());
    fire.apply(&owner, unit, Cast::default());
    owner.inspect(|w| {
        let victim = w.units().get_by_handle(unit).unwrap();
        assert_eq!(victim.unit.mHitPoints, 100);
        assert!(!victim.complex.mIsDeletable);
    });
    fire.cure(&owner, unit);
    fire.cure(&owner, unit);
    assert_eq!(owner.update(World::take_outputs).unwrap(), [Output::FinishFire(EffectHandle(23))]);
    owner.inspect(|w| {
        let cx = &w.units().get_by_handle(unit).unwrap().complex;
        assert_eq!(cx.mFireEffect.mValue, 0);
        assert!(cx.mIsDeletable);
    });
}

#[test]
fn area_effect_uses_water_level_and_the_cast_target() {
    let (owner, unit) = setup();
    owner.update(|w| {
        let mut map = Box::new(Map::new(1.0));
        map.rts.mSize = 1;
        map.rts.mU19561C = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        map.tile_mut(0, 0).unwrap().set_terrain_type(10);
        w.install_map(map);
    });
    let mut cast = Cast::default();
    cast.target.x = 0.25;
    cast.target.y = 0.75;
    cast.target.z = 17.;
    functor(EE_CALAMITY_FUNCTOR_AREA).infect(&owner, unit, cast);
    cast.target.z = 0.;
    assert_eq!(
        owner.update(World::take_outputs).unwrap(),
        [Output::Effect {
            request: EffectRequest {
                graphic_effect: 22,
                place: EffectPlace::UnitToPoint { unit, at: cast.target, goal_index: 0 },
            },
            reply: None,
        }]
    );
}

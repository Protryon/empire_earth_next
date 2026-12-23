//! Exercise the production contagion steps with independent owners and no renderer.
use ee_sim::ids::{ClassId, UnitHandle};
use ee_sim::tech::calamity_class::{
    EE_CALAMITY_FUNCTOR_AREA, EE_CALAMITY_FUNCTOR_EXTRA_DAMAGE, EE_CALAMITY_FUNCTOR_FIRE, EE_CALAMITY_FUNCTOR_PLAGUE,
};
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::world::effects::{EffectHandle, EffectPlace, EffectRequest};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::graphic_effects::GraphicEffectId;
use ee_sim::world::outputs::Output;
use ee_sim::world::{Map, Unit, UnitClass};
use ee_sim::World;

fn functor(kind: u32) -> ContagionFunctor {
    ContagionFunctor {
        fields: EeContagionFunctorFields { mKind: kind, mDamage: 10, ..Default::default() },
        effects: [11, 22, 33].map(GraphicEffectId::from_handle),
    }
}

fn setup() -> (WorldStore, UnitHandle) {
    let mut world = World::new();
    let class_id = ClassId::new(3);
    let mut class = UnitClass::new();
    class.fields.mIsDeletable = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut victim = Box::new(Unit::new(true));
    victim.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    victim.unit.mUnitClass = Some(class_id);
    victim.unit.mHitPoints = 100;
    victim.complex.mIsDeletable = true;
    victim.complex.mNegativeMorale = 0;
    let (key, handle) = world.units_mut().insert(victim, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    (WorldStore::new(world), UnitHandle::from_u64(handle).expect("just inserted"))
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
    first.update(|sim_world| plague.infect(&first, unit, Cast::default(), sim_world));
    first.update(|sim_world| morale.infect(&first, unit, Cast::default(), sim_world));
    assert_eq!(first.inspect(|w| flags(w, unit)), (false, 1));
    assert_eq!(second.inspect(|w| flags(w, other)), (true, 0));
    first.update(|sim_world| plague.cure(&first, unit, sim_world));
    first.update(|sim_world| morale.cure(&first, unit, sim_world));
    assert_eq!(first.inspect(|w| flags(w, unit)), (true, 0));
    first.update(|sim_world| plague.apply(&first, unit, Cast::default(), sim_world));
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
    owner.update(|sim_world| fire.infect(&owner, unit, Cast::default(), sim_world));
    owner.update(|sim_world| fire.apply(&owner, unit, Cast::default(), sim_world));
    owner.inspect(|w| {
        let victim = w.units().get_by_handle(unit).unwrap();
        assert_eq!(victim.unit.mHitPoints, 100);
        assert!(!victim.complex.mIsDeletable);
    });
    owner.update(|sim_world| fire.cure(&owner, unit, sim_world));
    owner.update(|sim_world| fire.cure(&owner, unit, sim_world));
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
    owner.update(|sim_world| functor(EE_CALAMITY_FUNCTOR_AREA).infect(&owner, unit, cast, sim_world));
    cast.target.z = 0.;
    assert_eq!(
        owner.update(World::take_outputs).unwrap(),
        [Output::Effect {
            request: EffectRequest {
                graphic_effect: GraphicEffectId::from_handle(22),
                place: EffectPlace::UnitToPoint { unit: Some(unit), at: cast.target, goal_index: 0 },
            },
            reserved: None,
        }]
    );
}

#[test]
fn carried_fire_reserves_and_finishes_the_same_handle_with_or_without_presentation() {
    use ee_sim::world::game_hooks::{Access, GameWorld, LocalHost};
    use std::sync::Mutex;

    struct Session {
        store: WorldStore,
        unit: UnitHandle,
        events: Mutex<Vec<EffectHandle>>,
    }
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, world: &mut ee_sim::World) {
            for output in batch {
                match output {
                    Output::Effect { request, reserved: Some(handle) } => {
                        assert_eq!(request.graphic_effect, self.store.shared().graphic_effects.id(0));
                        assert!(matches!(request.place, EffectPlace::Unit { unit, .. } if unit == Some(self.unit)));
                        assert_eq!(state_in(world, self.unit), (100, false, 0));
                        self.events.lock().unwrap().push(handle);
                        if handle == EffectHandle(1) {
                            // Presentation boards the victim and creates a nested effect before
                            // the simulation can bind the outer handle or decide on damage.
                            let owner: &dyn GameWorld = self;
                            {
                                let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
                                world.units_mut().get_by_handle_mut(self.unit).unwrap().complex.mPreviousPart =
                                    Some(carrier);
                            }
                            let nested = world.create_effect(request);
                            owner.flush_outputs_in(world);
                            assert_eq!(nested.handle, EffectHandle(2));
                            world.destroy_effect(nested.handle);
                            owner.flush_outputs_in(world);
                        }
                    }
                    Output::DestroyEffect(handle) | Output::FinishFire(handle) => {
                        self.events.lock().unwrap().push(handle)
                    }
                    _ => panic!("unexpected fire output"),
                }
            }
        }
    }
    fn fire_world(carried: bool) -> (WorldStore, UnitHandle) {
        let (store, unit) = setup();
        if carried {
            store.update(|world| {
                let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
                world.units_mut().get_by_handle_mut(unit).unwrap().complex.mPreviousPart = Some(carrier);
            });
        }
        store.shared().graphic_effects.replace(vec![Some(ee_sim::world::graphic_effects::EffectRow {
            fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 0x3e, ..Default::default() },
            object: None,
            linked: [0; 3],
        })]);
        (store, unit)
    }
    fn state(store: &WorldStore, unit: UnitHandle) -> (i32, bool, u32) {
        store.inspect(|world| state_in(world, unit))
    }
    fn state_in(world: &World, unit: UnitHandle) -> (i32, bool, u32) {
        let u = world.units().get_by_handle(unit).unwrap();
        (u.unit.mHitPoints, u.complex.mIsDeletable, u.complex.mFireEffect.mValue)
    }

    let (store, unit) = fire_world(false);
    let live = Session { store, unit, events: Mutex::default() };
    let (headless, other) = fire_world(true);
    let mut fire = functor(EE_CALAMITY_FUNCTOR_FIRE);
    fire.fields.mUpdates = 1;
    for (owner, handle) in [(&live as &dyn GameWorld, unit), (&headless, other)] {
        fire.effects[0] = support_session::inspect(owner, |world| world.shared.graphic_effects.id(0));
        support_session::update(owner, |world| fire.infect(owner, handle, Cast::default(), world));
        support_session::update(owner, |world| fire.apply(owner, handle, Cast::default(), world));
    }
    assert_eq!(state(&live.store, unit), (100, false, 1));
    assert_eq!(state(&headless, other), state(&live.store, unit));
    support_session::update(&headless, |world| fire.cure(&headless, other, world));
    support_session::update(&live, |world| fire.cure(&live, unit, world));
    assert_eq!(state(&live.store, unit), (100, true, 0));
    assert_eq!(state(&live.store, unit), state(&headless, other));
    assert_eq!(*live.events.lock().unwrap(), [EffectHandle(1), EffectHandle(2), EffectHandle(2), EffectHandle(1)]);
    let pending = headless.update(World::take_outputs).unwrap();
    assert!(matches!(
        pending.as_slice(),
        [Output::Effect { reserved: Some(EffectHandle(1)), .. }, Output::FinishFire(EffectHandle(1))]
    ));
}

#[path = "support/session.rs"]
mod support_session;

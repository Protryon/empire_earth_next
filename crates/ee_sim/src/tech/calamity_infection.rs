//! A live helper borrows one cast for the duration of its operation. The
//! stored game handles remain archive identities and are never dereferenced.

use super::calamity_record::{OrderObservation, UnitSpell};
use super::contagion_functor::ContagionFunctor;
use crate::ids::{CastHandle, ContagionFunctorHandle, UnitHandle};

use super::contagion_store::{self, ContagionRuntime, ContagionSession, ContagionSnapshot, InfectionSource};

/// Only the discrete update mutates the functor. Its tick count must not
/// leak into another cast of the same class or into a reentrant infection.
struct Infection<'a, 's> {
    flags: u32,
    functor: ContagionFunctor,
    #[cfg(not(test))]
    cast: super::contagion_functor::Cast,
    updating: Option<&'a mut UnitSpell<'s>>,
    #[cfg(test)]
    log: Vec<String>,
}

impl Infection<'_, '_> {
    fn read(step: &UnitSpell<'_>) -> Self {
        Self {
            flags: step.class.class_flags,
            functor: step.class.functor.expect("contagion class"),
            #[cfg(not(test))]
            cast: super::contagion_functor::Cast {
                caster: step.links.mCasterUnit,
                player: step.fields.mPlayerNumber,
                target: step.links.mTargetLocation,
            },
            updating: None,
            #[cfg(test)]
            log: Vec::new(),
        }
    }
}

impl ContagionRuntime for Infection<'_, '_> {
    #[cfg(test)]
    fn class_flags(&mut self, _: Option<CastHandle>) -> u32 {
        self.flags
    }

    fn functor(&self, _: Option<ContagionFunctorHandle>, _: &crate::World) -> ContagionFunctor {
        self.functor
    }

    #[cfg(not(test))]
    fn cast(&self, _: Option<CastHandle>, _: &crate::World) -> super::contagion_functor::Cast {
        self.cast
    }

    #[cfg(not(test))]
    fn update_timers(
        &mut self,
        _: Option<ContagionFunctorHandle>,
        _: Option<CastHandle>,
        elapsed: f32,
        _: &mut crate::World,
    ) {
        self.functor.update(elapsed, &mut self.updating.as_deref_mut().expect("helper update").fields);
    }

    fn timers_updated(&mut self, _elapsed: f32, sim_world: &mut crate::World) {
        let step = self.updating.as_deref_mut().expect("helper update");
        // The unit fixture records functor calls instead of applying them.
        #[cfg(test)]
        self.functor.update(_elapsed, &mut step.fields);
        step.commit(sim_world);
    }

    #[cfg(test)]
    fn log(&mut self) -> &mut Vec<String> {
        &mut self.log
    }
}

pub(super) fn install_empty(world: &mut crate::World, step: &UnitSpell<'_>) -> i32 {
    let source = InfectionSource { calamity: Some(step.handle), functor: step.class.functor_handle };
    world.contagions.install_empty(source, Infection::read(step).flags)
}

pub(super) fn create_in(
    world: &mut crate::World,
    step: &UnitSpell<'_>,
) -> (i32, Option<contagion_store::ActiveHelper>) {
    let source = InfectionSource { calamity: Some(step.handle), functor: step.class.functor_handle };
    contagion_store::create_in(world, source, Infection::read(step).flags, step.links.mTargetUnit)
}

#[cfg(test)]
pub(super) fn create(step: &UnitSpell<'_>, target: Option<UnitHandle>) -> i32 {
    let source = InfectionSource { calamity: Some(step.handle), functor: step.class.functor_handle };
    contagion_store::create(&mut ContagionSession::new(step.owner, Infection::read(step)), source, target)
}

pub(super) fn infect(
    step: &UnitSpell<'_>,
    active: &contagion_store::ActiveHelper,
    unit: UnitHandle,
    sim_world: &mut crate::World,
) {
    ContagionSession::new(step.owner, Infection::read(step)).infect(
        active.helper.functor,
        unit,
        active.helper.calamity,
        sim_world,
    );
}

#[cfg(test)]
pub(super) fn add_target(step: &UnitSpell<'_>, id: i32, target: UnitHandle) {
    contagion_store::add_target(&mut ContagionSession::new(step.owner, Infection::read(step)), id, target);
}

pub(super) fn destroy(step: &UnitSpell<'_>, id: i32, sim_world: &mut crate::World) {
    contagion_store::destroy(&mut ContagionSession::new(step.owner, Infection::read(step)), id, sim_world);
}

/// A nested helper sees the old slot until every observation has finished.
/// The caller restores the held list before advancing the cast age.
pub(super) fn update(
    step: &mut UnitSpell<'_>,
    id: i32,
    elapsed: f32,
    pending: Option<contagion_store::ActiveHelper>,
    sim_world: &mut crate::World,
) -> Option<contagion_store::ActiveHelper> {
    let owner = step.owner;
    let capture = step.capture;
    if capture {
        OrderObservation::HelperUpdate { id, present: pending.is_some() }.emit(owner, sim_world);
    }
    let mut active = pending?;

    if capture {
        OrderObservation::ContagionBegin { helper: ContagionSnapshot::from(&active.helper), elapsed }
            .emit(owner, sim_world);
    }
    let mut runtime = Infection::read(step);
    let params = runtime.functor.fields.params(step.class.cast.blocked_by_immunity);
    runtime.updating = Some(step);
    active.helper.update(&mut ContagionSession::new(owner, runtime), &params, elapsed, sim_world);
    if capture {
        OrderObservation::ContagionEnd(ContagionSnapshot::from(&active.helper)).emit(owner, sim_world);
    }
    Some(active)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::calamity_class::{ClassSnapshot, EE_CALAMITY_FUNCTOR_LEPROSY};
    use crate::tech::contagion_functor::EeContagionFunctorFields;
    use crate::world::{game_hooks::TestOwner, heads::CalamityHead, Unit};

    #[test]
    fn helper_owns_targets_once_and_keeps_cast_timers_independent() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &TestOwner::default();
        let (key, unit) = owner.update(|w| {
            let (key, unit) = w.units_mut().insert_unit(Box::new(Unit::new(true)), false);
            let u = w.units_mut().get_mut(key).unwrap();
            u.unit.mComplexUnit = Some(key);
            u.unit.mHitPoints = 12;
            (key, unit)
        });
        let class = ClassSnapshot {
            class_flags: 8,
            functor: Some(ContagionFunctor {
                fields: EeContagionFunctorFields {
                    mKind: EE_CALAMITY_FUNCTOR_LEPROSY,
                    mSpreadTime: 100,
                    ..Default::default()
                },
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut step = UnitSpell::fixture(owner, &class, CalamityHead::empty().links);
        step.handle = CastHandle::fixture(76);
        let id = create(&step, Some(unit));
        add_target(&step, id, unit);
        owner.inspect(|w| {
            let helper = w.contagions.helper(id).unwrap();
            assert_eq!(helper.calamity, Some(CastHandle::fixture(76)));
            assert_eq!(helper.units, [unit]);
            assert_eq!(w.units().holders(key), Some(2));
            assert_eq!(w.units().get(key).unwrap().complex.mCalamityFlags, 8);
        });
        let pending = owner.update(|world| world.contagions.begin_update(id));
        let active = owner.update(|sim_world| update(&mut step, id, 110., pending, sim_world)).unwrap();
        owner.update(|world| {
            assert!(world.contagions.helper(id).unwrap().units.is_empty());
            active.finish(&mut world.contagions);
            assert_eq!(world.contagions.helper(id).unwrap().units, [unit]);
        });
        assert_eq!((step.fields.mDiscreteUpdateTime, step.fields.mTimeElapsedSinceLastUpdate), (100., 10.));
        assert_eq!(class.functor.unwrap().fields.mUpdates, 0);
        owner.update(|sim_world| destroy(&step, id, sim_world));
        let pending = owner.update(|world| world.contagions.begin_update(id));
        assert!(owner.update(|sim_world| update(&mut step, id, 25., pending, sim_world)).is_none());
        assert_eq!(step.fields.mTimeElapsedSinceLastUpdate, 10.);
        owner.inspect(|w| {
            assert!(w.contagions.helper(id).is_none());
            assert_eq!(w.units().holders(key), Some(1));
            assert_eq!(w.units().get(key).unwrap().complex.mCalamityFlags, 0);
        });
    }
}

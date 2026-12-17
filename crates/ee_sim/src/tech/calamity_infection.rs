//! A live helper borrows one cast for the duration of its operation. The
//! stored game handles remain archive identities and are never dereferenced.

use super::calamity_record::{InfectionStep, OrderObservation};
use super::contagion_functor::ContagionFunctor;
use super::contagion_store::{self, ContagionRuntime, ContagionSession, ContagionSnapshot, InfectionSource};

/// Only the discrete update mutates the functor. Its tick count must not
/// leak into another cast of the same class or into a reentrant infection.
struct Infection<'a, 's> {
    flags: u32,
    functor: ContagionFunctor,
    #[cfg(not(test))]
    cast: super::contagion_functor::Cast,
    updating: Option<&'a mut InfectionStep<'s>>,
    #[cfg(test)]
    log: Vec<String>,
}

impl Infection<'_, '_> {
    fn read(step: &InfectionStep<'_>) -> Self {
        Self {
            flags: step.class.class_flags,
            functor: step.class.functor.expect("contagion class"),
            #[cfg(not(test))]
            cast: super::contagion_functor::Cast {
                caster: step.links.mCasterUnit as u64,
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
    fn class_flags(&mut self, _: u64) -> u32 {
        self.flags
    }

    fn functor(&self, _: u64) -> ContagionFunctor {
        self.functor
    }

    #[cfg(not(test))]
    fn cast(&self, _: u64) -> super::contagion_functor::Cast {
        self.cast
    }

    #[cfg(not(test))]
    fn timers(&mut self, _: u64, _: u64) -> (&mut ContagionFunctor, &mut super::calamity_record::EeCalamityFields) {
        (&mut self.functor, &mut self.updating.as_deref_mut().expect("helper update").fields)
    }

    fn timers_updated(&mut self, _elapsed: f32) {
        let step = self.updating.as_deref_mut().expect("helper update");
        // The unit fixture records functor calls instead of applying them.
        #[cfg(test)]
        self.functor.update(_elapsed, &mut step.fields);
        step.commit();
    }

    #[cfg(test)]
    fn log(&mut self) -> &mut Vec<String> {
        &mut self.log
    }
}

pub(super) fn install_empty(world: &mut crate::World, step: &InfectionStep<'_>) -> i32 {
    let source = InfectionSource { calamity: step.handle as u64, functor: step.class.functor_handle };
    world.contagions.install_empty(source, Infection::read(step).flags)
}

pub(super) fn create_in(
    world: &mut crate::World,
    step: &InfectionStep<'_>,
) -> (i32, Option<contagion_store::ActiveHelper>) {
    let source = InfectionSource { calamity: step.handle as u64, functor: step.class.functor_handle };
    contagion_store::create_in(world, source, Infection::read(step).flags, step.links.mTargetUnit as u64)
}

#[cfg(test)]
pub(super) fn create(step: &InfectionStep<'_>, target: u64) -> i32 {
    let source = InfectionSource { calamity: step.handle as u64, functor: step.class.functor_handle };
    contagion_store::create(&mut ContagionSession::new(step.owner, Infection::read(step)), source, target)
}

pub(super) fn infect(step: &InfectionStep<'_>, active: &contagion_store::ActiveHelper, unit: u64) {
    ContagionSession::new(step.owner, Infection::read(step)).infect(
        active.helper.functor,
        unit,
        active.helper.calamity,
    );
}

#[cfg(test)]
pub(super) fn add_target(step: &InfectionStep<'_>, id: i32, target: u64) {
    contagion_store::add_target(&mut ContagionSession::new(step.owner, Infection::read(step)), id, target);
}

pub(super) fn destroy(step: &InfectionStep<'_>, id: i32) {
    contagion_store::destroy(&mut ContagionSession::new(step.owner, Infection::read(step)), id);
}

pub(super) struct Update {
    active: contagion_store::ActiveHelper,
    random: std::sync::Arc<ee_base::random::RandomStream>,
}

pub(super) fn begin(world: &mut crate::World, id: i32) -> Option<Update> {
    Some(Update { active: world.contagions.begin_update(id)?, random: world.shared.random.clone() })
}

/// A nested helper sees the old slot until every observation has finished.
/// The caller restores the held list before advancing the cast age.
pub(super) fn update(
    step: &mut InfectionStep<'_>,
    id: i32,
    elapsed: f32,
    pending: Option<Update>,
) -> Option<contagion_store::ActiveHelper> {
    let owner = step.owner;
    let capture = step.capture;
    if capture {
        OrderObservation::HelperUpdate { id, present: pending.is_some() }.emit(owner);
    }
    let Update { mut active, random } = pending?;

    if capture {
        OrderObservation::ContagionBegin { helper: ContagionSnapshot::from(&active.helper), elapsed }.emit(owner);
    }
    let mut runtime = Infection::read(step);
    let params = runtime.functor.fields.params(step.class.cast.blocked_by_immunity);
    runtime.updating = Some(step);
    active.helper.update(&mut ContagionSession::new(owner, runtime), &params, elapsed, &random);
    if capture {
        OrderObservation::ContagionEnd(ContagionSnapshot::from(&active.helper)).emit(owner);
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
            let (key, unit) = w.units_mut().insert(Box::new(Unit::new(true)), false);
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
        let mut step = InfectionStep::fixture(owner, &class, CalamityHead::empty().links);
        step.handle = 76;
        let id = create(&step, unit);
        add_target(&step, id, unit);
        owner.inspect(|w| {
            let helper = w.contagions.helper(id).unwrap();
            assert_eq!(helper.calamity, 76);
            assert_eq!(helper.units, [unit]);
            assert_eq!(w.units().holders(key), Some(2));
            assert_eq!(w.units().get(key).unwrap().complex.mCalamityFlags, 8);
        });
        let pending = owner.update(|world| begin(world, id));
        let active = update(&mut step, id, 110., pending).unwrap();
        owner.update(|world| {
            assert!(world.contagions.helper(id).unwrap().units.is_empty());
            active.finish(&mut world.contagions);
            assert_eq!(world.contagions.helper(id).unwrap().units, [unit]);
        });
        assert_eq!((step.fields.mDiscreteUpdateTime, step.fields.mTimeElapsedSinceLastUpdate), (100., 10.));
        assert_eq!(class.functor.unwrap().fields.mUpdates, 0);
        destroy(&step, id);
        let pending = owner.update(|world| begin(world, id));
        assert!(update(&mut step, id, 25., pending).is_none());
        assert_eq!(step.fields.mTimeElapsedSinceLastUpdate, 10.);
        owner.inspect(|w| {
            assert!(w.contagions.helper(id).is_none());
            assert_eq!(w.units().holders(key), Some(1));
            assert_eq!(w.units().get(key).unwrap().complex.mCalamityFlags, 0);
        });
    }
}

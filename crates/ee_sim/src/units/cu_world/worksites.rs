//! The buildings that a worker is to build.

use super::*;

/// The production queue and the citizen's build targets are separate.
/// Only a production reset clears both.
#[derive(Clone, Copy)]
pub enum BuildQueueStep {
    Start,
    ResetProduction,
    RemoveFront,
}

impl crate::units::step::UnitStep<'_> {
    pub(in crate::units) fn build_queue(&mut self, step: BuildQueueStep) -> Option<Option<UnitHandle>> {
        let cx = &mut self.world.units_mut().get_mut(self.key?)?.complex;
        match step {
            BuildQueueStep::Start => {}
            BuildQueueStep::ResetProduction => cx.build_queue.clear(),
            BuildQueueStep::RemoveFront if cx.citizen_build_queue.is_empty() => {}
            BuildQueueStep::RemoveFront => {
                cx.citizen_build_queue.remove(0);
            }
        }
        let Some(&target) = cx.citizen_build_queue.first() else {
            cx.has_shift_queued_build = false;
            return None;
        };
        // Even a missing link still occupies a slot that must be removed.
        Some(target.and_then(|id| self.world.units().key_of(id)))
    }

    pub(in crate::units) fn drain_targets(mut self, mut action: BuildQueueStep) -> Option<FinalRelease> {
        while let Some(target) = self.build_queue(action) {
            if let Some(last) = FinalRelease::take(self.world, target) {
                return Some(last);
            }
            action = BuildQueueStep::RemoveFront;
        }
        None
    }
}

impl super::super::step::UnitStep<'_> {
    /// A pop unlinks first and preserves the shift flag. Release ordinary
    /// holders in place. A destructor can still mutate the remaining queue.
    fn pop_valid_target(mut self) -> (Option<UnitHandle>, Option<FinalRelease>) {
        while let Some((target, valid)) = self.pop_target() {
            let release = FinalRelease::take(self.world, target);
            if valid || release.is_some() {
                return (if valid { target } else { None }, release);
            }
        }
        (None, None)
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) enum TargetDrain {
    Clear(BuildQueueStep),
    Pop,
}

#[cfg(not(test))]
impl From<BuildQueueStep> for TargetDrain {
    fn from(action: BuildQueueStep) -> Self {
        Self::Clear(action)
    }
}

/// A clear retains the front through its destructor and returns the builder.
/// A pop releases the detached front and returns the first valid target.
#[cfg(not(test))]
pub(in crate::units) fn drain_build_targets(
    owner: &dyn crate::world::game_hooks::GameWorld,
    builder: super::super::step::StepUnit,
    action: impl Into<TargetDrain>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    BuildDrain { builder: Some(builder), action: action.into(), original: None }.run(owner, sim_world)
}

pub(super) struct BuildDrain {
    pub(super) builder: Option<super::super::step::StepUnit>,
    pub(super) action: TargetDrain,
    pub(super) original: Option<Option<UnitHandle>>,
}

impl UnitTransition for BuildDrain {
    type Output = Option<UnitHandle>;
    type Call = std::convert::Infallible;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::super::step::{StepUnit, UnitStep};
        let (key, (result, pending)) = {
            let step = UnitStep::resolve(world, self.builder.take().unwrap());

            let unit = *self.original.get_or_insert(step.handle);
            (
                step.key,
                match self.action {
                    TargetDrain::Pop => step.pop_valid_target(),
                    TargetDrain::Clear(phase) => (unit, step.drain_targets(phase)),
                },
            )
        };
        let Some(last) = pending else { return ControlFlow::Break(result) };
        match self.action {
            TargetDrain::Pop if result.is_some() => return ControlFlow::Continue(Pause::ReleaseLast(last, result)),
            TargetDrain::Pop => self.builder = Some(StepUnit::Handle(self.original.unwrap())),
            TargetDrain::Clear(_) => {
                self.builder = Some(StepUnit::Retained(key.expect("released target of a live builder")));
                self.action = TargetDrain::Clear(BuildQueueStep::RemoveFront);
            }
        }
        ControlFlow::Continue(Pause::Release(last))
    }
    fn deliver(
        &mut self,
        _: &dyn crate::world::game_hooks::GameWorld,
        never: Self::Call,
        _sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        match never {}
    }
}

#[cfg(test)]
pub(super) fn drain_build_targets<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    mut step: BuildQueueStep,
    sim_world: &mut crate::World,
) {
    while let Some(target) = h.build_queue(unit, step, sim_world) {
        h.citizen_front_dereference(unit, target, sim_world);
        step = BuildQueueStep::RemoveFront;
    }
}

pub fn clear_build_targets<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(test)]
    drain_build_targets(h, unit, BuildQueueStep::Start, sim_world);
    #[cfg(not(test))]
    drain_build_targets(h.world_owner(), super::super::step::StepUnit::Handle(unit), BuildQueueStep::Start, sim_world);
}

pub(in crate::units) fn clear_production<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    drain_build_targets(h, unit, BuildQueueStep::ResetProduction, sim_world);
    #[cfg(not(test))]
    drain_build_targets(
        h.world_owner(),
        super::super::step::StepUnit::Handle(unit),
        BuildQueueStep::ResetProduction,
        sim_world,
    );
}

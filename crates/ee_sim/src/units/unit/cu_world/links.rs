//! A unit's links to others, and their change.

use super::*;

/// Each graphic uses its own sentinel. Queue destruction while reading
/// the handle and deliver the event before clearing its field.
#[derive(Clone, Copy)]
pub(in crate::units) enum AttachedEffect {
    Heal,
    Fire,
    Conversion,
}

impl AttachedEffect {
    pub(super) fn handle(self, unit: &crate::world::Unit) -> Option<crate::world::effects::EffectHandle> {
        let c = &unit.complex;
        let (value, empty) = match self {
            Self::Heal => (c.heal_effect.value, u32::MAX),
            Self::Conversion => (c.conversion_effect.value, u32::MAX),
            Self::Fire => (c.fire_effect.value, 0),
        };
        (value != empty).then_some(crate::world::effects::EffectHandle(value))
    }

    pub(in crate::units) fn enqueue_release(self, world: &mut crate::World, unit: Option<UnitHandle>) -> bool {
        let Some(handle) = crate::units::rec::unit_in(world, unit).and_then(|u| self.handle(u)) else { return false };
        world.destroy_effect(handle);
        true
    }

    pub(in crate::units) fn clear_field(self) -> Field {
        match self {
            Self::Heal => Field::ClearHeal,
            Self::Conversion => Field::ClearConversion,
            Self::Fire => Field::ClearFire,
        }
    }

    #[cfg(test)]
    pub(in crate::units) fn release(
        self,
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use super::super::cu_records::Trace;
        let (query, destroy) = match self {
            Self::Heal => (Query::NoHealEffect, Trace::DestroyHealEffect),
            Self::Conversion => (Query::NoConversion, Trace::DestroyConversionEffect),
            Self::Fire => (Query::FireEffect, Trace::DestroyFireEffect),
        };
        let value = h.read_record(unit, query, sim_world);
        let active = match self {
            Self::Fire => value as u32 != 0,
            Self::Heal | Self::Conversion => value == 0,
        };
        if !active {
            return;
        }
        h.record(destroy, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        h.write_record(unit, Change::Field(self.clear_field()), sim_world);
    }
}

/// `ReleaseConversionEffect()`: the conversion graphic effect destroyed, if any.
pub fn release_conversion_effect<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    AttachedEffect::Conversion.release(h, unit, sim_world);
}

/// `SetHolder(other)`: the unit that holds this one, the references swapped.
pub fn set_holder<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::Holder, Link::Holder, sim_world);
}

pub(in crate::units) fn set_link<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    get: LinkedUnit,
    set: Link,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    replace_link(
        h.world_owner(),
        unit,
        |world, unit| Some(LinkChange { previous: get.get(world, unit), next: other, link: set }),
        sim_world,
    );
    #[cfg(test)]
    {
        let previous = h.read_record(unit, get, sim_world);
        LinkChange { previous, next: other, link: set }.apply(h, unit, sim_world);
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) struct LinkChange {
    pub previous: Option<UnitHandle>,
    pub next: Option<UnitHandle>,
    pub link: Link,
}

/// Only final releases yield to a destructor. A callback may retire either
/// end of the pending link and replace it at the very same address.
pub(in crate::units) struct PendingLink {
    pub(super) change: LinkChange,
    pub(super) owner: Option<crate::ids::UnitId>,
    pub(super) target: Option<crate::ids::UnitId>,
    pub(super) growth: bool,
}

impl PendingLink {
    /// Attack retargeting clears the count before releasing the blocker.
    /// Its destructor can inspect the old state and path, and may change
    /// either. Clear both only after the link transfer has finished.
    pub(in crate::units) fn reset_attack_path(
        world: &mut crate::World,
        unit: Option<UnitHandle>,
        resume: Option<Self>,
    ) -> Option<(Self, FinalRelease)> {
        use super::super::{eu_more::record::UnitEdit, step::UnitStep};
        if let Some(link) = resume {
            link.finish(UnitStep::for_tick(world, unit));
        } else {
            UnitEdit::ClearCollisionCount.apply_in(world, unit);
            let previous = LinkedUnit::Blocking.get(world, unit);
            let change = LinkChange { previous, next: None, link: Link::BlockingUnit };
            if let Some(pending) = Self::begin(UnitStep::for_tick(world, unit), change) {
                return Some(pending);
            }
        }
        UnitEdit::ClearCollisionState.apply_in(world, unit);
        UnitStep::for_tick(world, unit).drop_path();
        None
    }

    pub(in crate::units) fn projectile(
        step: super::super::step::UnitStep<'_>,
        next: Option<UnitHandle>,
    ) -> Option<(Self, FinalRelease)> {
        let previous = LinkedUnit::Owner.get(step.world, step.handle);
        Self::begin(step, LinkChange { previous, next, link: Link::Owner })
    }

    pub(in crate::units) fn begin(
        step: super::super::step::UnitStep<'_>,
        change: LinkChange,
    ) -> Option<(Self, FinalRelease)> {
        if change.unchanged() {
            return None;
        }
        let pending = Self {
            owner: Some(step.key?),
            target: step.world.units().id_of_handle(change.next),
            change,
            growth: false,
        };
        pending.release(step)
    }

    /// HoldUnit also retains the child and appends it to its parent's
    /// growth list, even when SetHolder itself has nothing to change.
    pub(in crate::units) fn hold(
        mut step: super::super::step::UnitStep<'_>,
        parent: Option<UnitHandle>,
    ) -> Option<(Self, FinalRelease)> {
        let owner = step.retain();
        let target = step.world.units().id_of_handle(parent);
        let change =
            LinkChange { previous: LinkedUnit::Holder.get(step.world, step.handle), next: parent, link: Link::Holder };
        Self { owner, target, change, growth: true }.release(step)
    }

    pub(super) fn release(self, step: super::super::step::UnitStep<'_>) -> Option<(Self, FinalRelease)> {
        if self.change.previous.is_some() && !self.change.unchanged() {
            if let Some(last) = FinalRelease::take(step.world, self.change.previous) {
                return Some((self, last));
            }
        }
        self.finish(step);
        None
    }

    pub(in crate::units) fn finish(self, mut step: super::super::step::UnitStep<'_>) {
        if step.key != self.owner {
            return;
        }
        // Ordinary assignments clear a lost target. Growth needs both
        // original endpoints for the reciprocal insertion.
        if self.growth && self.target != step.world.units().id_of_handle(self.change.next) {
            return;
        }
        if !self.change.unchanged() {
            let next = self.target.and_then(|id| step.world.units().key_of(id));
            let change = LinkChange { next, ..self.change };
            change.install(
                &mut step,
                |step, field, target| {
                    step.change(Change::Link(field, target));
                },
                |step, target| {
                    if let Some(id) = step.world.units().id_of_handle(target) {
                        step.world.units_mut().add_holder(id);
                    }
                },
            );
        }
        if self.growth {
            Change::Link(Link::HoldByGrowth, step.handle).apply(step.world, self.change.next);
        }
    }

    #[cfg(not(test))]
    pub(in crate::units) fn run(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl Into<super::super::step::StepUnit>,
        begin: impl FnOnce(super::super::step::UnitStep<'_>) -> Option<(Self, FinalRelease)>,
        sim_world: &mut crate::World,
    ) {
        LinkTransfer::Begin(unit.into(), begin).run(owner, sim_world)
    }
}

#[cfg(not(test))]
enum LinkTransfer<F> {
    Begin(super::super::step::StepUnit, F),
    Publish(Option<UnitHandle>, PendingLink),
    Done,
}

#[cfg(not(test))]
impl<F> UnitTransition for LinkTransfer<F>
where
    F: FnOnce(super::super::step::UnitStep<'_>) -> Option<(PendingLink, FinalRelease)>,
{
    type Output = ();
    type Call = std::convert::Infallible;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        use super::super::step::UnitStep;
        match std::mem::replace(self, Self::Done) {
            Self::Begin(source, begin) => {
                let step = UnitStep::resolve(world, source);

                let handle = step.handle;
                let Some((link, last)) = begin(step) else { return ControlFlow::Break(()) };
                *self = Self::Publish(handle, link);
                ControlFlow::Continue(Pause::Release(last))
            }
            Self::Publish(handle, link) => {
                link.finish(UnitStep::for_tick(world, handle));
                ControlFlow::Break(())
            }
            Self::Done => unreachable!(),
        }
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

/// Resolve the candidate and start the reference transfer in the same
/// borrow. No candidate leaves the old link intact.
#[cfg(not(test))]
pub(in crate::units) fn replace_link(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl Into<super::super::step::StepUnit>,
    read: impl FnOnce(&crate::World, Option<UnitHandle>) -> Option<LinkChange>,
    sim_world: &mut crate::World,
) {
    PendingLink::run(
        owner,
        unit,
        |step| {
            let change = read(step.world, step.handle)?;
            PendingLink::begin(step, change)
        },
        sim_world,
    );
}

impl LinkChange {
    fn unchanged(self) -> bool {
        self.previous == self.next && matches!(self.link, Link::Owner | Link::Holder)
    }

    /// Home bases retain before publication. Blocking units and resources
    /// explicitly clear the previous member before installing the next.
    fn install<T: ?Sized>(
        self,
        context: &mut T,
        mut write: impl FnMut(&mut T, Link, Option<UnitHandle>),
        mut retain: impl FnMut(&mut T, Option<UnitHandle>),
    ) {
        match self.link {
            Link::HomeBase | Link::LandAtHomeBase => {
                if self.next.is_some() {
                    retain(context, self.next);
                }
                write(context, self.link, self.next);
            }
            Link::BlockingUnit | Link::LastResource => {
                if self.previous.is_some() {
                    write(context, self.link, None);
                }
                if self.next.is_some() {
                    write(context, self.link, self.next);
                    retain(context, self.next);
                }
            }
            _ => {
                write(context, self.link, self.next);
                if self.next.is_some() || self.link != Link::Mine {
                    retain(context, self.next);
                }
            }
        }
    }

    #[cfg(test)]
    pub(super) fn apply<H: CuHost + ?Sized>(self, h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.unchanged() {
            return;
        }
        if self.previous.is_some() {
            h.dereference(unit, self.previous, sim_world);
        }
        self.install(
            &mut (h, sim_world),
            |(h, world), field, target| {
                h.write_record(unit, Change::Link(field, target), world);
            },
            |(h, world), target| h.reference_other(unit, target, world),
        );
    }
}

/// `SetBlockingUnit(other)`: the unit blocking this one (reference counted).
pub fn set_blocking_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::Blocking, Link::BlockingUnit, sim_world);
}

/// `SetLastResource(other)`: the last resource the unit gathered from (reference counted).
pub fn set_last_resource<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    set_link(h, unit, other, LinkedUnit::LastResource, Link::LastResource, sim_world);
}

/// `SetHomeBase(base)`: the unit's home base (reference counted).
pub fn set_home_base<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    base: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    return_to_base(h, unit, base, true, sim_world);
}

/// Reset flight time only after releasing the previous base and publishing
/// the new link. A final release can retire the aircraft before publication.
pub(crate) fn return_to_base<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    base: Option<UnitHandle>,
    keep: bool,
    sim_world: &mut crate::World,
) {
    let link = if keep { Link::HomeBase } else { Link::LandAtHomeBase };
    set_link(h, unit, base, LinkedUnit::HomeBase, link, sim_world);
}

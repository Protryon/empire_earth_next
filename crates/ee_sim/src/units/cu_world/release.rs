//! What holds a unit, and how it is let go.

use super::*;

#[cfg(test)]
pub fn release_held<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    let index = s.h.read_record(s.unit, Query::FindHeld(other), sim_world);
    if index < 0 {
        return false;
    }
    s.h.write_record(s.unit, Change::Field(Field::RemoveHeld(index as usize)), sim_world);
    s.h.dereference(s.unit, other, sim_world);
    true
}

/// Stop the reverse traversal only when a destructor can reenter gameplay.
/// A reciprocal release suspends before clearing the holder and rereading
/// the live slot. A target release resumes at the previous slot.
pub(in crate::units) struct HeldRelease {
    pub(in crate::units) owner: crate::ids::UnitId,
    pub(super) before: usize,
    pub(super) reciprocal: Option<crate::ids::UnitId>,
    pub(super) release: FinalRelease,
}

impl HeldRelease {
    pub(in crate::units) fn next(
        world: &mut crate::World,
        owner: crate::ids::UnitId,
        before: usize,
        reset: bool,
    ) -> Option<Self> {
        Self::advance(world, owner, before, None, reset)
    }

    pub(super) fn advance(
        world: &mut crate::World,
        owner: crate::ids::UnitId,
        mut before: usize,
        mut reciprocal: Option<crate::ids::UnitId>,
        reset: bool,
    ) -> Option<Self> {
        loop {
            let target = if let Some(held) = reciprocal.take() {
                if let Some(held) = world.units_mut().get_mut(held) {
                    held.complex.holder = None;
                }
                let link = world.units().get(owner)?.complex.held_units.get(before).copied().flatten();
                link.and_then(|id| world.units().key_of(id))
            } else {
                let holder = world.units().get(owner)?;
                let next =
                    holder.complex.held_units.iter().take(before).enumerate().rev().find_map(|(index, &link)| {
                        let id = link?;
                        Some((index, id, world.units().get(id)?))
                    });
                let Some((index, id, held)) = next else {
                    let cx = &mut world.units_mut().get_mut(owner)?.complex;
                    cx.held_units.clear();
                    if reset {
                        super::super::cu_life::reset_after_release(cx);
                    }
                    return None;
                };
                before = index;
                if held.complex.holder == Some(owner) {
                    reciprocal = Some(id);
                    let handle = holder.key();
                    if let Some(release) = FinalRelease::take(world, handle) {
                        return Some(Self { owner, before, reciprocal, release });
                    }
                    continue;
                }
                held.key()
            };
            if let Some(release) = FinalRelease::take(world, target) {
                return Some(Self { owner, before, reciprocal: None, release });
            }
        }
    }

    #[cfg(not(test))]
    pub(in crate::units) fn finish_reset(
        self,
        session: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) {
        let (owner, phase, release) = self.into_parts();
        release.finish(session, sim_world);
        UnitRelease::Holders(HolderCleanup::Reset, phase).run_release(
            &mut super::super::cu_body::game::Game::for_owner(session),
            super::super::step::StepUnit::Retained(owner),
            sim_world,
        );
    }

    fn into_parts(self) -> (crate::ids::UnitId, HolderPhase, FinalRelease) {
        (self.owner, HolderPhase::Children { before: self.before, reciprocal: self.reciprocal }, self.release)
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) enum HolderCleanup {
    Death,
    Invalidate,
    Reset,
}

pub(in crate::units) enum HolderPhase {
    Start,
    ReleaseParent(LinkDrain),
    Children { before: usize, reciprocal: Option<crate::ids::UnitId> },
}

impl HolderCleanup {
    /// Detach a child before releasing its parent. Both references can be
    /// final, so the reciprocal link must remain visible across destruction.
    /// A holder without a parent releases children in reverse order instead.
    pub(super) fn advance(
        self,
        mut step: super::super::step::UnitStep<'_>,
        mut phase: HolderPhase,
    ) -> std::ops::ControlFlow<bool, (crate::ids::UnitId, HolderPhase, FinalRelease)> {
        use std::ops::ControlFlow::{Break, Continue};
        let Some(key) = step.key else { return Break(false) };
        let unit = step.handle;
        if matches!(phase, HolderPhase::Start) {
            match self {
                Self::Death => {
                    step.change(Change::Field(Field::ClearGarrison));
                }
                Self::Invalidate => {
                    step.change(Change::Field(Field::ClearActiveGoal));
                    step.change(Change::Field(Field::ClearGoal));
                }
                Self::Reset => {}
            }
            let holder = LinkedUnit::Holder.get(step.world, unit);
            if holder.is_none() || matches!(self, Self::Reset) {
                phase = HolderPhase::Children { before: usize::MAX, reciprocal: None };
            } else {
                let (_, last) = super::super::step::UnitStep::for_tick(step.world, unit).detach_held(Some(holder));
                if let Some(last) = last {
                    return Continue((key, HolderPhase::ReleaseParent(LinkDrain::default()), last));
                }
                phase = HolderPhase::ReleaseParent(LinkDrain::default());
            }
        }
        if let HolderPhase::Children { before, reciprocal } = phase {
            if let Some(next) = HeldRelease::advance(step.world, key, before, reciprocal, matches!(self, Self::Reset)) {
                return Continue(next.into_parts());
            }
        } else if let HolderPhase::ReleaseParent(mut drain) = phase {
            if let Some(last) =
                drain.advance(super::super::step::UnitStep::retained(step.world, key), &[LinkSlot::Holder])
            {
                return Continue((key, HolderPhase::ReleaseParent(drain), last));
            }
        }
        if matches!(self, Self::Invalidate) {
            step.change(Change::Field(Field::ClearIgnored));
            return Break(Query::HasSound.get(step.world, unit) != 0);
        }
        Break(false)
    }
}

/// Invalidation clears the ordinary links, detached contacts and both
/// sides of the holder relationship in order. Resume detached contacts
/// even if the owner disappears. Once holder cleanup starts, only the
/// retained generation may receive subsequent writes. Death clears contacts
/// before killing passengers and leaves the garrison visible during kills.
pub(in crate::units) enum UnitRelease {
    Links(LinkDrain),
    Invalidate(LinkDrain),
    Death,
    Contacts(Option<ContactDrain>, HolderCleanup),
    Cargo { loss: super::super::cu_cargo::CargoLoss, dying: bool },
    Holders(HolderCleanup, HolderPhase),
}

pub(in crate::units) enum ReleasePause {
    Last(super::super::step::StepUnit, FinalRelease),
    Kill(Option<UnitHandle>),
    Commit,
}

impl UnitRelease {
    pub(in crate::units) fn advance(
        &mut self,
        mut step: super::super::step::UnitStep<'_>,
        slots: &[LinkSlot],
    ) -> std::ops::ControlFlow<bool, ReleasePause> {
        use super::super::cu_cargo::CargoLoss;
        use super::super::step::{StepUnit, UnitStep};
        use std::ops::ControlFlow::{Break, Continue};
        let unit = step.handle;
        loop {
            match self {
                Self::Links(links) => {
                    return match links.advance(step, slots) {
                        Some(last) => Continue(ReleasePause::Last(StepUnit::Handle(unit), last)),
                        None => Break(false),
                    }
                }
                Self::Invalidate(links) => {
                    if let Some(last) = links.advance(UnitStep::for_tick(step.world, unit), slots) {
                        return Continue(ReleasePause::Last(StepUnit::Handle(unit), last));
                    }
                    *self = Self::Contacts(step.detach_contacts(), HolderCleanup::Invalidate);
                }
                Self::Death => {
                    *self = Self::Contacts(step.detach_contacts(), HolderCleanup::Death);
                }
                Self::Contacts(contacts, kind) => {
                    if let Some(last) = contacts.as_mut().and_then(|batch| batch.advance(step.world, unit)) {
                        return Continue(ReleasePause::Last(StepUnit::Handle(unit), last));
                    }
                    if matches!(kind, HolderCleanup::Death) {
                        *self = Self::Cargo { loss: CargoLoss::Passengers { killed: None }, dying: true };
                        if step.world.has_outputs() {
                            return Continue(ReleasePause::Commit);
                        }
                    } else {
                        *self = Self::Holders(*kind, HolderPhase::Start);
                    }
                }
                Self::Cargo { loss, dying } => {
                    // Count the previous death and consult the live tail only
                    // after its kill callback. A surviving carrier keeps its
                    // garrison and held links, even if it just lost all cargo.
                    if let Some(cargo) = loss.advance(UnitStep::for_tick(step.world, unit)) {
                        *loss = CargoLoss::Passengers { killed: Some(cargo) };
                        return Continue(ReleasePause::Kill(cargo));
                    }
                    if !*dying {
                        return Break(false);
                    }
                    *self = Self::Holders(HolderCleanup::Death, HolderPhase::Start);
                    if step.world.has_outputs() {
                        return Continue(ReleasePause::Commit);
                    }
                }
                Self::Holders(kind, phase) => {
                    return match kind.advance(step, std::mem::replace(phase, HolderPhase::Start)) {
                        Break(sound) => Break(sound),
                        Continue((key, next, last)) => {
                            *phase = next;
                            Continue(ReleasePause::Last(StepUnit::Retained(key), last))
                        }
                    };
                }
            }
        }
    }
}

#[test]
fn invalidation_drains_contacts_before_removing_live_holder_links() {
    use super::super::step::{StepUnit, UnitStep};
    use crate::world::Unit;
    use std::ops::ControlFlow::{Break, Continue};
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (_, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (holder, parent) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().add_contact_head(peer);
    let mut plain = UnitRelease::Links(LinkDrain::default());
    assert!(matches!(plain.advance(UnitStep::for_tick(&mut world, unit), &[LinkSlot::Owner]), Break(false)));
    assert_eq!(world.units().get(key).unwrap().contacts(), &[peer]);
    let mut pass = UnitRelease::Invalidate(LinkDrain::default());
    let Continue(ReleasePause::Last(StepUnit::Handle(original), last)) =
        pass.advance(UnitStep::for_tick(&mut world, unit), &[])
    else {
        panic!("expected contact destruction");
    };
    assert_eq!((original, last.unit), (Some(unit), Some(peer)));
    assert!(world.units().get(key).unwrap().contacts().is_empty());
    // The contact destructor installs a holder. The resumed edit must
    // account for that link before clearing ignored units and sound.
    world.units_mut().get_mut(key).unwrap().complex.holder = Some(holder);
    world.units_mut().get_mut(holder).unwrap().complex.held_units.push(Some(key));
    world.units_mut().set_holders(key, 2);
    let Continue(ReleasePause::Last(StepUnit::Retained(original), last)) =
        pass.advance(UnitStep::for_tick(&mut world, unit), &[])
    else {
        panic!("expected parent destruction");
    };
    assert_eq!((original, last.unit), (key, Some(parent)));
    assert!(world.units().get(holder).unwrap().complex.held_units.is_empty());
    assert!(matches!(pass.advance(UnitStep::retained(&mut world, key), &[]), Break(false)));
    assert!(world.units().get(key).unwrap().complex.holder.is_none());
}

#[cfg(test)]
pub fn release_held_units<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    let mut i = s.h.read_record(s.unit, Query::HeldCount, sim_world) - 1;
    while i >= 0 {
        if s.h.read_record(s.unit, Query::HeldByUnit(i as usize), sim_world) != 0 {
            s.h.held_clear_holder(s.unit, i, sim_world);
        }
        s.h.held_dereference(s.unit, i, sim_world);
        i -= 1;
    }
    s.h.write_record(s.unit, Change::Field(Field::ClearHeld), sim_world);
}

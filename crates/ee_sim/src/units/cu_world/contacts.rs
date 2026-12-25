//! The units in contact with one.

use super::*;

/// A detached list still owns each peer reference. We can unlink its
/// first reciprocal contact immediately, but releasing either reference
/// may change every later peer, even recursively clearing a pending list.
pub(in crate::units) struct ContactDrain {
    pub(super) first: Option<UnitHandle>,
    pub(super) reciprocal: bool,
    pub(super) pending: std::vec::IntoIter<UnitHandle>,
}

impl ContactDrain {
    pub(super) fn begin(peers: Vec<UnitHandle>, unlink: impl FnOnce(UnitHandle) -> bool) -> Option<Self> {
        let mut pending = peers.into_iter();
        let first = pending.next()?;
        Some(Self { first: Some(first), reciprocal: unlink(first), pending })
    }
}

impl crate::units::step::UnitStep<'_> {
    // A handle can remain allocated after its player has removed it from
    // the ID bucket. Check membership immediately before detaching.
    pub(super) fn detach_loaded_contacts(&mut self, saved_id: u32) -> Option<ContactDrain> {
        if crate::units::uu_cases::world_unit_in(self.world, saved_id) != self.handle {
            return None;
        }
        self.detach_contacts()
    }

    pub(in crate::units) fn detach_contacts(&mut self) -> Option<ContactDrain> {
        let peers = self.world.units_mut().get_mut(self.key?)?.take_contacts();
        let unit = self.handle;
        ContactDrain::begin(peers, |peer| {
            let peer = self.world.units_mut().get_by_handle_mut(peer);
            peer.zip(unit).is_some_and(|(peer, unit)| peer.remove_contact(unit))
        })
    }
}

impl ContactDrain {
    /// Drop both references for a pair before touching the next peer.
    /// A final release may recursively clear or rebuild later contacts.
    pub(super) fn advance(&mut self, world: &mut crate::World, unit: Option<UnitHandle>) -> Option<FinalRelease> {
        loop {
            if self.reciprocal {
                self.reciprocal = false;
                if let Some(last) = FinalRelease::take(world, unit) {
                    return Some(last);
                }
            }
            let peer = std::mem::take(&mut self.first);
            if peer.is_some() {
                if let Some(last) = FinalRelease::take(world, peer) {
                    return Some(last);
                }
            }
            let next = self.pending.next()?;
            self.first = Some(next);
            self.reciprocal = unit
                .zip(world.units_mut().get_by_handle_mut(next))
                .is_some_and(|(unit, peer)| peer.remove_contact(unit));
        }
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(in crate::units) enum ContactChange {
    Clear,
    Load(u32),
    Move { to: Option<(i64, i64)>, update: bool },
    Place,
}

#[cfg(not(test))]
impl ContactChange {
    pub(in crate::units) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl Into<UnitRef>,
        drain: Option<ContactDrain>,
        sim_world: &mut crate::World,
    ) -> Option<(bool, i64)> {
        Contacts { change: self, unit: unit.into(), drain, movement: None }.run(owner, sim_world)
    }
}

#[cfg(not(test))]
pub(super) struct Contacts {
    pub(super) change: ContactChange,
    pub(super) unit: UnitRef,
    pub(super) drain: Option<ContactDrain>,
    pub(super) movement: Option<ContactMove>,
}

#[cfg(not(test))]
impl UnitTransition for Contacts {
    type Output = Option<(bool, i64)>;
    type Call = (super::super::eu_body::MoveOrigin, Option<(i64, i64)>);
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>> {
        let mut step = super::super::step::UnitStep::for_tick(world, self.unit);
        let unit = self.unit.handle;
        // A same-tile or position-only move needs no collision callback.
        // Keep the old tile across visibility and final-release callbacks.
        if let ContactChange::Move { to, update } = self.change {
            if self.movement.is_none() {
                let (change, origin) = ContactMove::start(&mut step, to, update);
                self.movement = Some(change);
                if let Some(origin) = origin {
                    return ControlFlow::Continue(Pause::Call((origin, to)));
                }
            }
        }
        if self.drain.is_none() {
            if let Some(change) = self.movement.filter(|change| !change.moved) {
                return ControlFlow::Break(change.after_contacts(step));
            }
            match self.change {
                ContactChange::Load(id) => {
                    self.drain = step.detach_loaded_contacts(id);
                }
                ContactChange::Place => return ControlFlow::Break(None),
                _ => self.drain = step.detach_contacts(),
            }
        }
        if let Some(last) = self.drain.as_mut().and_then(|batch| batch.advance(step.world, unit)) {
            return ControlFlow::Continue(Pause::Release(last));
        }
        let animation = match self.change {
            ContactChange::Move { .. } => self.movement.expect("started movement").after_contacts(step),
            ContactChange::Place => {
                super::super::cu_body::find_contacts_in(step.world, unit);
                None
            }
            _ => None,
        };
        ControlFlow::Break(animation)
    }
    fn deliver(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        (origin, to): Self::Call,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output> {
        super::super::eu_body::game::finish_move(owner, self.unit.handle, origin, to, sim_world);
        None
    }
}

/// `ClearContacts()`: the contact list emptied, this unit removed from each contact's list too.
pub fn clear_contacts<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    ContactChange::Clear.run(h.world_owner(), unit, None, sim_world);
    #[cfg(test)]
    let drain = ContactDrain::begin(h.take_contacts(unit), |peer| {
        unit.is_some_and(|unit| h.write_record(Some(peer), Change::Field(Field::RemoveContact(unit)), sim_world))
    });
    #[cfg(test)]
    release_contacts(h, unit, drain, sim_world);
}

#[cfg(not(test))]
pub(crate) fn clear_loaded_contacts(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    saved_id: u32,
    sim_world: &mut crate::World,
) {
    ContactChange::Load(saved_id).run(owner, unit, None, sim_world);
}

#[cfg(test)]
pub(in crate::units) fn release_contacts(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    drain: Option<ContactDrain>,
    sim_world: &mut crate::World,
) {
    let Some(ContactDrain { first, reciprocal, pending }) = drain else { return };
    if reciprocal {
        h.dereference(first, unit, sim_world);
    }
    h.dereference(unit, first, sim_world);
    for peer in pending {
        remove_contact_unit(h, Some(peer), unit, sim_world);
        h.dereference(unit, Some(peer), sim_world);
    }
}

/// `RemoveContactUnit(other)`: a unit removed from this unit's contact list.
#[cfg(test)]
fn remove_contact_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let s = &mut S { h, unit };
    let Some(peer) = other else { return };
    if s.h.write_record(s.unit, Change::Field(Field::RemoveContact(peer)), sim_world) {
        s.h.dereference(s.unit, other, sim_world);
    }
}

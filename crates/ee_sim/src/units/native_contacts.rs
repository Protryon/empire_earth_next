//! Restore references on fresh native units. No placement pass has made
//! provisional contacts, so a nonempty list is a staging-order error.
use super::NativeComplex;
use crate::{
    ids::{SavedUnitId, UnitId},
    units::{cu_cargo, ffi::UnitLookup, kinds::EE_OBJECT_COMPLEX_UNIT},
    World,
};

/// Contacts resolve only against the registered roster. Last attackers,
/// unlike collision peers, can be retained ghosts from the native save.
pub(super) fn repair_contacts(world: &mut World, unit: UnitId, saved: &NativeComplex) -> Result<(), &'static str> {
    let owner = world.units().get(unit).ok_or("missing native contact owner")?;
    if !owner.is_complex_alloc() || !owner.contacts().is_empty() || owner.complex.mLastAttacker.is_some() {
        return Err("native contacts require a fresh complex unit");
    }
    let handle = owner.as_handle();
    let ids = saved.live.contacts.as_deref().ok_or("missing native contact section")?;
    let mut contacts = Vec::with_capacity(ids.len());
    for &id in ids {
        let peer = world.units().get_by_saved(SavedUnitId::new(id)).ok_or("missing native contact")?;
        if !peer.is_complex_alloc()
            || peer.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT
            || peer.rts.mUnitID != id
            || UnitLookup::Live.resolve_in(world, id) as u64 != peer.as_handle()
        {
            return Err("invalid native contact");
        }
        contacts.push(peer.as_handle());
    }
    if saved.refs.last_attacker != u32::MAX {
        let attacker = super::native_target(world, SavedUnitId::new(saved.refs.last_attacker), true)?;
        let key = world.units().id_of_handle(attacker).ok_or("missing native last attacker")?;
        world.units_mut().get_mut(unit).expect("staged owner").complex.mLastAttacker = Some(key);
        world.units_mut().add_holder(key);
    }
    // Same reverse prepend and duplicate suppression as dop_file::restore_loaded_contacts.
    for peer in contacts.into_iter().rev() {
        cu_cargo::add_contact_in(
            world,
            crate::ids::UnitHandle::from_u64(handle),
            crate::ids::UnitHandle::from_u64(peer),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Unit;

    fn register(world: &mut World, id: u32) -> (UnitId, crate::ids::UnitHandle) {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = id;
        unit.rts.mIsValid = true;
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        let (key, handle) = world.units_mut().insert_unit(unit, false);
        world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        world.unit_ids.register(id, handle.raw());
        (key, handle)
    }

    fn record(attacker: u32, contacts: Vec<u32>) -> NativeComplex {
        let mut saved = NativeComplex {
            fields: Unit::new(true).complex,
            refs: Box::default(),
            waypoints: Box::default(),
            queues: vec![],
            location: ee_base::math::types::GeTransformation::IDENTITY,
            scale: 1.,
            frame: 0,
            launcher: 0,
            action: 0,
            path: None,
            live: Default::default(),
        };
        saved.refs.last_attacker = attacker;
        saved.live.contacts = Some(contacts);
        saved
    }

    #[test]
    fn saved_contacts_prepend_in_reverse_and_the_attacker_holds_a_separate_reference() {
        let mut world = World::new();
        let (unit, _) = register(&mut world, 1);
        let (a, first) = register(&mut world, 2);
        let (b, second) = register(&mut world, 3);
        let saved = record(2, vec![2, 3, 2]);
        repair_contacts(&mut world, unit, &saved).unwrap();
        assert!(repair_contacts(&mut world, unit, &saved).is_err());
        let owner = world.units().get(unit).unwrap();
        assert_eq!(owner.contacts(), [second, first]);
        assert_eq!(owner.complex.mLastAttacker, Some(a));
        assert_eq!(world.units().holders(a), Some(3));
        assert_eq!(world.units().holders(b), Some(2));
        assert!(world.units().get(a).unwrap().contacts().is_empty());
    }

    #[test]
    fn rejected_native_links_leave_no_partial_contacts_or_attacker_holders() {
        let mut world = World::new();
        let (unit, _) = register(&mut world, 1);
        let (peer, handle) = register(&mut world, 2);
        assert!(repair_contacts(&mut world, unit, &record(2, vec![2, 77])).is_err());
        assert!(repair_contacts(&mut world, unit, &record(77, vec![2])).is_err());
        assert!(world.unit_ids.unregister(2, handle.raw()));
        assert!(repair_contacts(&mut world, unit, &record(u32::MAX, vec![2])).is_err());
        assert_eq!(world.units().holders(peer), Some(1));
        assert!(world.units().get(unit).unwrap().contacts().is_empty());
        assert_eq!(world.units().get(unit).unwrap().complex.mLastAttacker, None);
        repair_contacts(&mut world, unit, &record(u32::MAX, vec![])).unwrap();
    }
}

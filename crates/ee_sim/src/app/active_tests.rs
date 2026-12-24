//! The active unit lists' tests over lists of their own.

use crate::ids::ClassId;
use std::cell::RefCell;

use super::active::{ActiveLists, Lists, StepList};
use crate::ids::UnitHandle;
use crate::units::order::UpdateOrder;

#[test]
fn restoring_a_list_and_set_membership_are_independent() {
    let (l, o) = (RefCell::new(ActiveLists::new()), RefCell::new(UpdateOrder::new()));
    let s = Lists::Local { lists: &l, order: &o };
    s.set_list(StepList::Activate, &[4, 5]);
    s.set_active(4, true);
    assert_eq!(s.list(StepList::Activate), vec![4, 5]);
    s.set_active(4, false);
    assert!(l.borrow().active.is_empty());
}

#[test]
fn pending_deactivation_holds_one_reference_until_the_unit_has_an_id() {
    let (l, o) = (RefCell::new(ActiveLists::new()), RefCell::new(UpdateOrder::new()));
    let s = Lists::Local { lists: &l, order: &o };
    assert!(l.borrow_mut().deactivate_unit(UnitHandle::fixture(10), u32::MAX));
    assert!(!l.borrow_mut().deactivate_unit(UnitHandle::fixture(10), u32::MAX));
    assert!(l.borrow_mut().deactivate_unit(UnitHandle::fixture(20), u32::MAX));
    assert!(!l.borrow_mut().deactivate_unit(UnitHandle::fixture(10), 4));
    assert!(s.list(StepList::Deactivate).is_empty());
    assert_eq!(s.take_unborn(), [10, 20].map(UnitHandle::fixture));
    assert!(s.deactivate(4));
    assert!(!l.borrow_mut().deactivate_unit(UnitHandle::fixture(10), 4));
    assert_eq!(s.list(StepList::Deactivate), [4]);
    assert!(s.take_unborn().is_empty());
}

#[test]
fn save_order_and_index_reads_distinguish_pending_lists_from_the_tick() {
    use super::active_ffi::{active_at_in, active_list_in, active_set_list_in};
    let mut world = crate::World::new();
    active_set_list_in(&mut world, StepList::Activate, &[13, 17]);
    active_set_list_in(&mut world, StepList::Deactivate, &[23, 19]);
    active_set_list_in(&mut world, StepList::Update, &[11, 7]);
    assert_eq!(
        StepList::SAVE_ORDER.map(|kind| active_list_in(&world, kind)),
        [vec![11, 7], vec![13, 17], vec![23, 19]]
    );
    assert_eq!(StepList::SAVE_ORDER.map(|kind| active_at_in(&world, kind, 1)), [7, 17, 19]);
    assert_eq!(active_at_in(&world, StepList::Update, 2), u32::MAX);
}

#[test]
fn activation_checks_the_class_and_retains_only_new_queue_entries() {
    let mut world = crate::World::new();
    let cid = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(0xdf);
    world.unit_classes_mut().insert(cid, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.unit_class = Some(cid);
    unit.rts.unit_id = 11;
    let (key, handle) = world.units_mut().insert(unit, false);
    let world = RefCell::new(&mut world);
    let lists = Lists::InWorld(&world);
    lists.queue_unit(handle, true);
    lists.queue_unit(handle, false);
    assert_eq!(world.borrow().units().holders(key), Some(1));
    world.borrow_mut().class_mut(cid).unwrap().fields.unit_type = ClassId::new(7);
    for _ in 0..2 {
        lists.queue_unit(handle, true);
        lists.queue_unit(handle, false);
    }
    assert_eq!(lists.list(StepList::Activate), [11]);
    assert_eq!(lists.list(StepList::Deactivate), [11]);
    assert_eq!(world.borrow().units().holders(key), Some(3));
}

#[test]
fn a_load_clears_the_old_games_lists_without_taking_a_loaded_units_holder() {
    use super::active_ffi::{active_set_list_in, queue_unit_in, set_active_in};
    use crate::units::ffi::set_clearing_in;
    let mut world = crate::World::new();
    let cid = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(7);
    world.unit_classes_mut().insert(cid, class);
    let [old, loaded, other] = [11, 11, 12].map(|id| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(cid);
        unit.rts.unit_id = id;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.unit_ids.register(id, Some(handle));
        (key, handle)
    });
    let holders = |world: &crate::World| [old, loaded, other].map(|(key, _)| world.units().holders(key).unwrap());
    // The old game steps one unit, which the update list and the set hold. The load queues its own two.
    for _ in 0..2 {
        world.units_mut().add_holder(old.0);
    }
    active_set_list_in(&mut world, StepList::Update, &[11]);
    set_active_in(&mut world, 11, true);
    for unit in [loaded, other] {
        queue_unit_in(&mut world, unit.1, true);
    }
    assert_eq!(holders(&world), [3, 2, 2]);
    let _ = set_clearing_in(&mut world, true);
    let last = super::active::ActiveReset::default().advance(&mut world);
    assert!(last.is_none(), "the roster still holds each of the units");
    let _ = set_clearing_in(&mut world, false);
    assert_eq!(holders(&world), [1, 1, 1]);
}

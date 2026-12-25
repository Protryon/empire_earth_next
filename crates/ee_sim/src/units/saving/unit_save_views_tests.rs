//! The save's view answers over real [`Unit`]s in a local [`crate::World`], against a recording host.
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::units::unit_save::stream::{Field::*, Tape};

use super::*;
use crate::ids::{UnitHandle, UnitId};
use crate::world::unit::Unit;
use crate::world::unit_class::UnitClass;
use crate::world::unit_class_upgrade::UnitClassUpgrade;

fn insert_unit(world: &mut crate::World, id: u32, kind: crate::units::kinds::ObjectKind) -> (UnitId, UnitHandle) {
    let mut u = Box::new(Unit::new(kind == crate::units::kinds::ObjectKind::ComplexUnit));
    u.rts.unit_id = id;
    u.rts.object_kind = kind;
    world.units_mut().insert(u, kind == crate::units::kinds::ObjectKind::ComplexUnit)
}

fn id_of(world: &crate::World, id: UnitId, key: SavedId) -> i64 {
    saved_id(world, &UnitView::from_world_id(world, id).unwrap(), key).unwrap()
}
const NONE_ID: i64 = u32::MAX as i64;

#[test]
fn ids_from_pointer_members() {
    let mut world = crate::World::new();
    let (u_id, _) = insert_unit(&mut world, 5, crate::units::kinds::ObjectKind::ComplexUnit);
    let (base_id, _) = insert_unit(&mut world, 9, crate::units::kinds::ObjectKind::ComplexUnit);
    let (transport_id, _) = insert_unit(&mut world, 11, crate::units::kinds::ObjectKind::ComplexUnit);
    let mut tclass = UnitClass::new();
    tclass.fields.transport_capacity = 4;
    let tclass_id = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(tclass_id, tclass);
    world.units_mut().get_mut(transport_id).unwrap().unit.unit_class = Some(tclass_id);
    let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    world.areas_mut().herd_fields_mut(herd).unwrap().id = 321;
    {
        let u = world.units_mut().get_mut(u_id).unwrap();
        u.complex.home_base = Some(base_id);
        u.complex.container = Some(transport_id);
        u.complex.herd = Some(herd);
        u.physical_model.frame = 6;
        u.complex.conversion_effect = crate::world::unit_fields::EeUnitsEffectHandle { value: 0xffff_ffff };
        u.complex.heal_effect = crate::world::unit_fields::EeUnitsEffectHandle { value: 3 };
    }
    // Verify safe UnitView::from_world_id resolves the arena unit directly.
    {
        let v = UnitView::from_world_id(&world, u_id).expect("unit view");
        assert_eq!(v.id(), 5);
    }
    assert_eq!(id_of(&world, u_id, SavedId::HomeBase), 9);
    assert_eq!(id_of(&world, u_id, SavedId::BlockingUnit), NONE_ID);
    world.units_mut().get_mut(u_id).unwrap().complex.blocking_unit = Some(transport_id);
    assert_eq!(id_of(&world, u_id, SavedId::BlockingUnit), 11);
    assert_eq!(id_of(&world, u_id, SavedId::Owner), NONE_ID);
    assert_eq!(id_of(&world, u_id, SavedId::Container), 11);
    world.class_mut(tclass_id).unwrap().fields.transport_capacity = 0;
    assert_eq!(id_of(&world, u_id, SavedId::Container), NONE_ID);
    assert_eq!(id_of(&world, u_id, SavedId::Herd), 321);
    world.areas_mut().remove_herd(herd);
    assert_eq!(id_of(&world, u_id, SavedId::Frame), 6);
    assert_eq!(id_of(&world, u_id, SavedId::Command), 0);
    assert_eq!(id_of(&world, u_id, SavedId::LauncherClass), 0);
    // `(long)` of the uint32_t value: -1 where long is 32 bits
    assert_eq!(id_of(&world, u_id, SavedId::ConversionEffect), 0xffff_ffffu32 as i32 as i64);
    assert_eq!(id_of(&world, u_id, SavedId::HealEffect), 3);
    // no behaviour set or out-of-range index returns 8; valid index 0..8 round-trips directly
    assert_eq!(id_of(&world, u_id, SavedId::Behavior), 8);
    world.units_mut().get_mut(u_id).unwrap().complex.behavior = Some(crate::ids::BehaviorId::new(3));
    assert_eq!(id_of(&world, u_id, SavedId::Behavior), 3);
    world.units_mut().get_mut(u_id).unwrap().complex.behavior = Some(crate::ids::BehaviorId::new(8));
    assert_eq!(id_of(&world, u_id, SavedId::Behavior), 8);
}

#[test]
fn queries_and_fallbacks() {
    let mut world = crate::World::new();
    let (u_id, u_handle) = insert_unit(&mut world, 5, crate::units::kinds::ObjectKind::ComplexUnit);
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.max_hit_points = 250;
    stats.fields.power = 12;
    let stats = world.register_upgrade(stats);
    {
        let u = world.units_mut().get_mut(u_id).unwrap();
        u.unit.stats = Some(stats);
        u.complex.collision_tile.x = 3;
        u.complex.collision_tile.y = -4;
        u.complex.initial_contact_location = ee_base::math::types::Ge3DPoint { x: 1.0, y: 2.0, z: 3.5 };
        u.physical_model.scale = 1.25;
    }
    let view = UnitView::from_world_handle(&world, u_handle).unwrap();
    assert_eq!(maximum(&world, &view, Maximum::HitPoints), Some(250));
    assert_eq!(maximum(&world, &view, Maximum::Power), Some(12));
    assert_eq!(view.collision_tile().1, -4);
    assert_eq!(view.contact_location()[2], 3.5);
    world.units_mut().get_mut(u_id).unwrap().unit.stats = None;
    let view = UnitView::from_world_handle(&world, u_handle).unwrap();
    assert_eq!(maximum(&world, &view, Maximum::Power), None);
    let (plain_id, _) = insert_unit(&mut world, 1, crate::units::kinds::ObjectKind::Unit);
    assert_eq!(saved_id(&world, &UnitView::from_world_id(&world, plain_id).unwrap(), SavedId::HomeBase), None);
}

#[test]
fn sections_write_with_the_original_overloads() {
    let mut world = crate::World::new();
    let (u_id, _) = insert_unit(&mut world, 5, crate::units::kinds::ObjectKind::ComplexUnit);
    let (a_id, a_h) = insert_unit(&mut world, 21, crate::units::kinds::ObjectKind::ComplexUnit);
    let (b_id, b_h) = insert_unit(&mut world, 22, crate::units::kinds::ObjectKind::ComplexUnit);
    {
        let u = world.units_mut().get_mut(u_id).unwrap();
        u.complex.held_units = vec![Some(a_id), Some(b_id)];
        u.complex.build_queue = vec![
            crate::world::unit_fields::EeUnitsProductionEntry { technology: TechnologyId::new(7), flag: 1 },
            crate::world::unit_fields::EeUnitsProductionEntry { technology: TechnologyId::new(8), flag: 0 },
        ];
        for contact in [b_h, a_h] {
            u.add_contact_head(contact);
        }
    }
    let view = UnitView::from_world_id(&world, u_id).unwrap();
    let write = |key| {
        let mut tape = Tape::default();
        assert_eq!(section(&world, &view, key).unwrap().write(&mut tape), Ok(()));
        tape.log
    };
    assert_eq!(write(Collection::HeldUnits), [I32(2), U32(21), U32(22)]);
    assert_eq!(write(Collection::BuildQueue), [I32(2), I32(7), U32(1), I32(8), U32(0)]);
    assert_eq!(write(Collection::Contacts), [U32(2), U32(21), U32(22)]);
    assert_eq!(write(Collection::UnitVariables), [I32(0)]);
    assert_eq!(write(Collection::BoundedPathTiles), [U32(0)]);
    assert_eq!(write(Collection::Cargo), [I32(0)]);
}

#[test]
fn a_failed_write_stops_the_loop() {
    let mut f = Tape { fail_at: Some(2), ..Default::default() };
    assert_eq!(Section::Longs(vec![1, 2, 3]).write(&mut f), Err(ee_base::fs::Error::Native));
    assert_eq!(f.log, [I32(3), I32(1)]);
}
#[test]
fn load_stores_in_place() {
    let mut world = crate::World::new();
    let (u_id, _) = insert_unit(&mut world, 5, crate::units::kinds::ObjectKind::ComplexUnit);
    let u = world.units_mut().get_mut(u_id).unwrap();
    use crate::units::unit_load::Link;
    for link in [Link::HomeBase, Link::Owner, Link::Mine] {
        link.save_id(u, u32::MAX);
    }
    // saved unit ids are stored in pending_load_refs until RepairPointers resolves them to Option<UnitId>
    let u = world.units().get(u_id).unwrap();
    let pending = u.pending_load_refs().expect("pending load refs");
    assert_eq!(pending.home_base, 0xffff_ffff);
    assert_eq!(pending.owner, 0xffff_ffff);
    assert_eq!(pending.mine, u32::MAX);
    assert!(u.complex.home_base.is_none() && u.complex.owner.is_none() && u.complex.mine.is_none());
}

#[test]
fn launcher_class_uses_the_same_world_for_load_and_save() {
    let mut world = crate::World::new();
    let (id, _) = insert_unit(&mut world, 8, crate::units::kinds::ObjectKind::ComplexUnit);
    let class = crate::ids::ClassId::new(3);
    let mut record = UnitClass::new();
    record.fields.unit_type = ClassId::new(37);
    world.unit_classes_mut().insert(class, record);
    for (index, expected) in [(3, 37), (0, 0), (3, 37), (u32::MAX, 0), (7, 0)] {
        crate::units::unit_load::restore_launcher_class(&mut world, id, index);
        assert_eq!(id_of(&world, id, SavedId::LauncherClass), expected);
    }
}

#[test]
fn release_uses_the_retained_generation_and_skips_absent_links() {
    let mut world = crate::World::new();
    let (unit, handle) = insert_unit(&mut world, 10, crate::units::kinds::ObjectKind::ComplexUnit);
    let (owner, owner_handle) = insert_unit(&mut world, 11, crate::units::kinds::ObjectKind::ComplexUnit);
    world.units_mut().get_mut(unit).unwrap().complex.owner = Some(owner);
    assert_eq!(RetainedLink::LastAttacker.retained_in(&world, handle), None);
    assert_eq!(RetainedLink::Owner.retained_in(&world, handle), Some(Some(owner_handle)));
    world.units_mut().remove(owner).unwrap();
    let (replacement, _) = insert_unit(&mut world, 11, crate::units::kinds::ObjectKind::ComplexUnit);
    assert_ne!(owner, replacement);
    assert_eq!(RetainedLink::Owner.retained_in(&world, handle), Some(None));
    assert!(world.units_mut().set_holders(replacement, 2));
    assert!(RetainedLink::Owner.apply(&mut world, handle).is_none());
    assert_eq!(world.units().get(unit).unwrap().complex.owner, None);
    assert_eq!(world.units().get(replacement).unwrap().reference_count, 2);
}

#[test]
fn only_last_holder_needs_the_retained_link_during_destruction() {
    let mut world = crate::World::new();
    let (unit, handle) = insert_unit(&mut world, 10, crate::units::kinds::ObjectKind::ComplexUnit);
    let (target, other) = insert_unit(&mut world, 11, crate::units::kinds::ObjectKind::Unit);
    assert!(world.units_mut().set_holders(target, 2));
    let cx = &mut world.units_mut().get_mut(unit).unwrap().complex;
    cx.last_attacker = Some(target);
    cx.owner = Some(target);
    assert!(RetainedLink::LastAttacker.apply(&mut world, handle).is_none());
    assert_eq!(world.units().get(unit).unwrap().complex.last_attacker, None);
    assert_eq!(world.units().get(target).unwrap().reference_count, 1);
    let last = RetainedLink::Owner.apply(&mut world, handle).unwrap();
    assert_eq!(last.unit, Some(other));
    assert_eq!(world.units().get(unit).unwrap().complex.owner, Some(target));
}

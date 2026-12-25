use super::*;
use crate::world::{Unit, UnitClassUpgrade};

#[test]
fn cargo_checks_the_passenger_then_classifies_the_carrier() {
    let mut reads = Vec::new();
    let kind = DeathSwap(Some(Some(UnitHandle::fixture(71)))).recorded(None, |key, unit, arg| {
        reads.push((key, unit, arg));
        if key == Trace::SwapKind {
            5
        } else {
            0
        }
    });
    assert_eq!(kind, Some(5));
    assert_eq!(
        reads,
        [(Trace::PeerLinked(LinkedUnit::PreviousPart), 71, 0), (Trace::ShuttingDown, 0, 0), (Trace::SwapKind, 0, 0),]
    );
    let mut unit_reads = Vec::new();
    assert_eq!(
        DeathSwap(None).recorded(None, |key, unit, arg| {
            unit_reads.push((key, unit, arg));
            1
        }),
        None
    );
    assert_eq!(unit_reads, [(Trace::Linked(LinkedUnit::PreviousPart), 0, 0)]);
}

#[test]
fn removing_a_contact_reports_only_the_first_release() {
    let mut world = World::new();
    let (_, source) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (_, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    Change::Field(Field::AddContact(peer)).apply(&mut world, Some(source));
    let remove = || Change::Field(Field::RemoveContact(peer));
    assert!(!remove().apply(&mut world, None));
    assert!(remove().apply(&mut world, Some(source)));
    assert!(!remove().apply(&mut world, Some(source)));
}

#[test]
fn a_contact_that_names_no_unit_changes_nothing() {
    let mut world = World::new();
    let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (peer_id, peer) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    crate::units::cu_cargo::add_contact_in(&mut world, Some(unit), Some(peer));
    let state = |world: &World| {
        let holders = [id, peer_id].map(|id| world.units().holders(id));
        (world.units().get(id).unwrap().contacts().to_vec(), holders)
    };
    let before = state(&world);
    assert_eq!(before.0, [peer]);
    crate::units::cu_cargo::add_contact_in(&mut world, Some(unit), None);
    assert_eq!(state(&world), before);
    assert!(!Change::Field(Field::RemoveContact(peer)).apply(&mut world, None));
    assert_eq!(state(&world), before);
}

#[test]
fn passenger_lookup_and_clearance_use_the_first_matching_unsigned_id() {
    let mut world = World::new();
    let mut passenger = Box::new(Unit::new(true));
    passenger.rts.unit_id = u32::MAX - 1;
    let (pid, plane) = world.units_mut().insert(passenger, true);
    let mut other = Box::new(Unit::new(true));
    other.rts.unit_id = u32::MAX - 1;
    let (other_id, other) = world.units_mut().insert(other, true);
    let mut airport = Box::new(Unit::new(true));
    airport.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    airport.complex.cargo = vec![None, Some(pid), Some(other_id)];
    airport.complex.exiting_unit_id = -2;
    let (id, carrier) = world.units_mut().insert(airport, true);
    assert_eq!(Query::PassengerIndex(0).get(&world, carrier), 0);
    assert_eq!(Query::PassengerIndex(-2).get(&world, carrier), -1);
    let saved = i64::from(u32::MAX - 1);
    assert_eq!(Query::PassengerIndex(saved).get(&world, carrier), 1);
    assert_eq!(LinkedUnit::Passenger(saved).get(&world, carrier), Some(plane));
    assert!(!Change::ReleaseExiting(Some(other)).apply(&mut world, Some(carrier)));
    assert_eq!(world.units().get(id).unwrap().complex.exiting_unit_id, -2);
    assert!(Change::ReleaseExiting(Some(plane)).apply(&mut world, Some(carrier)));
    assert_eq!(world.units().get(id).unwrap().complex.exiting_unit_id, -1);
}

#[test]
fn unload_credits_live_weight_and_checks_holders_before_release() {
    let mut w = World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = crate::world::UnitClass::new();
    item.fields.weight = 2;
    w.unit_classes_mut().insert(class, item);
    let mut cargo = Box::new(Unit::new(true));
    cargo.unit.unit_class = Some(class);
    let (pid, peer) = w.units_mut().insert(cargo, true);
    let mut transport = Box::new(Unit::new(true));
    transport.complex.cargo_room = 1;
    transport.complex.cargo = vec![Some(pid), None, Some(pid)];
    let (id, holder) = w.units_mut().insert(transport, true);
    let unload = |index| Change::UnloadCargo { cargo: Some(peer), index };
    w.units_mut().set_holders(pid, 2);
    assert!(unload(2).apply(&mut w, Some(holder)));
    let cx = &w.units().get(id).unwrap().complex;
    assert_eq!(cx.cargo, [Some(pid), None]);
    assert_eq!(cx.cargo_room, 3);
    w.units_mut().set_holders(pid, 1);
    w.units_mut().get_mut(id).unwrap().complex.cargo_room = i32::MAX;
    assert!(!unload(0).apply(&mut w, Some(holder)));
    let cx = &w.units().get(id).unwrap().complex;
    assert_eq!(cx.cargo, [None]);
    assert_eq!(cx.cargo_room, i32::MIN + 1);
}

#[test]
fn hidden_check_sees_new_coordinates_without_replacing_the_old_tile() {
    let mut w = World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = crate::world::UnitClass::new();
    item.fields.is_obstacle = true;
    item.fields.is_projectile = false;
    item.fields.domains = Domains::NONE;
    item.fields.max_velocity = 0.;
    w.unit_classes_mut().insert(class, item);
    let mut u = Box::new(Unit::new(true));
    u.unit.unit_class = Some(class);
    let old = crate::ids::TilePos::new(4, 5);
    u.rts.tile = Some(old);
    let (id, handle) = w.units_mut().insert(u, true);
    assert!(Change::MoveCoordinates(Some((9, 8))).apply(&mut w, Some(handle)));
    let u = w.units().get(id).unwrap();
    assert_eq!((u.rts.tile_xy, u.rts.tile), (Some([9, 8]), Some(old)));
    assert!(!Change::MoveCoordinates(None).apply(&mut w, Some(handle)));
}

#[test]
fn selection_follows_the_complex_member_and_the_live_group_generation() {
    let mut w = World::new();
    let pid = crate::ids::PlayerId::new(1).unwrap();
    let mut p = Box::new(Player::new());
    let (cid, member) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let group = w.groups_mut().alloc(Default::default());
    w.groups_mut().get_mut(group).unwrap().units.push(member);
    p.objects.selected_group = Some(group);
    w.set_player(pid, p);
    let mut source = Box::new(Unit::new(true));
    source.rts.player = Some(pid);
    source.unit.complex_unit = Some(cid);
    let (_, handle) = w.units_mut().insert(source, true);
    assert_eq!(Query::Selected.get(&w, handle), 1);
    w.groups_mut().remove(group);
    let replacement = w.groups_mut().alloc(Default::default());
    w.groups_mut().get_mut(replacement).unwrap().units.push(member);
    assert_eq!(Query::Selected.get(&w, handle), 0);
}

#[test]
fn holding_sorts_by_live_growth_including_self_and_missing_links() {
    let mut w = World::new();
    let (id, holder) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    let (pid, peer) = w.units_mut().insert(Box::new(Unit::new(true)), true);
    w.units_mut().get_mut(id).unwrap().complex.growth = 3.;
    w.units_mut().get_mut(pid).unwrap().complex.growth = 2.;
    for target in [Some(holder), None, Some(peer)] {
        Change::Link(Link::HoldByGrowth, target).apply(&mut w, Some(holder));
    }
    assert_eq!(w.units().get(id).unwrap().complex.held_units, [None, Some(pid), Some(id)]);
}

#[test]
fn initializing_a_unit_uses_the_selected_class_and_falls_back_to_its_own_class() {
    let mut world = World::new();
    let id = crate::ids::ClassId::new(1);
    let mut own = crate::world::UnitClass::new();
    own.fields.scale = 1.5;
    own.fields.is_deletable = true;
    world.unit_classes_mut().insert(id, own);
    let mut other = crate::world::UnitClass::new();
    other.fields.scale = 2.0;
    other.fields.transport_capacity = 6;
    other.fields.inner_collision_sphere = 2.25;
    other.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    other.fields.is_deletable = false;
    let selected = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), other);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(id);
    let (uid, source) = world.units_mut().insert(unit, true);
    Change::InitializeClass(Some(selected)).apply(&mut world, Some(source));
    let unit = world.units().get(uid).unwrap();
    assert_eq!(unit.physical_model.scale, 2.0);
    assert!(unit.complex.is_citizen);
    assert!(!unit.complex.is_deletable);
    assert_eq!((unit.complex.cargo_room, unit.complex.collision_radius), (6, 2.25));
    Change::InitializeClass(None).apply(&mut world, Some(source));
    let unit = world.units().get(uid).unwrap();
    assert_eq!(unit.physical_model.scale, 1.5);
    assert!(unit.complex.is_deletable);
}

#[test]
fn class_queries_resolve_explicit_handles_without_requiring_a_source_unit() {
    let mut world = World::new();
    let id = crate::ids::ClassId::new(2);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(u16::MAX);
    class.fields.weight = -7;
    let handle = world.unit_classes_mut().insert(id, class);
    assert_eq!(Query::LookupClass(Some(ClassId::new(2))).get(&world, None::<UnitHandle>) as u64, handle.raw_u64());
    assert_eq!(Query::LookupClass(None).get(&world, None::<UnitHandle>), 0);
    assert_eq!(Query::SelectedClass(Some(handle), ClassField::Weight).get(&world, None::<UnitHandle>), -7);
    assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, None::<UnitHandle>), 0);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(id);
    let (_, source) = world.units_mut().insert(unit, true);
    assert_eq!(Query::SelectedClass(None, ClassField::Weight).get(&world, source), -7);
    assert_eq!(Query::Class(ClassField::UnitType).get(&world, source), 0xffff);
}

#[test]
fn area_effect_replacement_installs_the_retained_handles() {
    let mut unit = Unit::new(true);
    let mut list = crate::tech::area_effect::EeAreaEffectList::default();
    list.items.push(crate::ids::AreaEffectHandle::fixture(1));
    Field::ReplaceAffecting(list.clone()).apply(&mut unit);
    assert_eq!(unit.complex.affecting_area_effects.items, list.items);
}

#[test]
fn stance_uses_the_correct_side_and_skips_unplaced_players() {
    let mut world = World::new();
    let mut add = |slot: u8| {
        let id = crate::ids::PlayerId::new(slot).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
        p.saved.enemies[2] = 7;
        world.set_player(id, p);
        let mut record = Box::new(Unit::new(true));
        record.rts.player = Some(id);
        let (_, unit) = world.units_mut().insert(record, true);
        (unit, world.player_key(id), id)
    };
    let (a, pa, _) = add(1);
    let (b, pb, second) = add(2);
    assert_eq!(Query::Stance(Some(b)).get(&world, a), 7);
    assert_eq!(Query::StanceToward(pb).get(&world, a), 7);
    assert!(!crate::units::uai_cond::OwnerState::read(&world, world.units().get_by_handle(a)).flags.human);
    assert_eq!(Query::EnemyState(pa).get(&world, b), 7);
    assert_eq!(Query::Hostile(Some(b)).get(&world, a), 1);
    assert_eq!(Query::Hostile(Some(a)).get(&world, b), 0);
    assert_eq!(Query::Hostile(Some(b)).get(&world, b), 0);
    assert_eq!(Query::Friend(pb).get(&world, b), 1);
    assert_eq!(Query::Friend(pb).get(&world, a), 0);
    world.take_player(second);
    assert_eq!(Query::Stance(Some(b)).get(&world, a), 0);
    assert_eq!(Query::Friend(pb).get(&world, a), 1);
    assert_eq!(Query::Friend(pa).get(&world, None::<UnitHandle>), 1);
}

#[test]
fn linked_model_reads_preserve_bits_and_missing_targets() {
    let mut world = World::new();
    let mut linked = Box::new(Unit::new(true));
    linked.physical_model.scale = -0.0;
    linked.physical_model.location.m[2][3] = -22.5;
    let (id, _) = world.units_mut().insert(linked, true);
    let mut record = Box::new(Unit::new(false));
    record.unit.complex_unit = Some(id);
    let (_, unit) = world.units_mut().insert(record, false);
    assert_eq!(FloatField::ComplexScale.resolve(&world, Some(unit)).to_bits(), (-0.0f32).to_bits());
    assert_eq!(Query::ComplexLocation(2).get(&world, unit), i64::from((-22.5f32).to_bits()));
    world.units_mut().remove(id);
    assert_eq!(FloatField::ComplexScale.resolve(&world, Some(unit)), 0.0);
    assert_eq!(Query::ComplexLocation(2).get(&world, unit), 0);
    assert_eq!(Query::BuildQueueIndex(Some(unit)).get(&world, None::<UnitHandle>), -1);
    assert_eq!(SlotPlayer(u16::MAX).resolve(&world, None), None);
}

#[test]
fn protection_reads_the_linked_complex_unit() {
    let mut world = World::new();
    let mut linked = Box::new(Unit::new(true));
    linked.complex.is_disabled = true;
    linked.complex.disabled_reason = Some(known::calamity::LOGIC_BOMB);
    let (id, _) = world.units_mut().insert(linked, true);
    let mut record = Box::new(Unit::new(false));
    record.unit.complex_unit = Some(id);
    let (_, unit) = world.units_mut().insert(record, false);
    assert_eq!(Query::ComplexDisabled.get(&world, unit), 1);
    assert_eq!(Query::ComplexProtected.get(&world, unit), 1);
    world.units_mut().get_mut(id).unwrap().complex.disabled_reason = None;
    assert_eq!(Query::ComplexProtected.get(&world, unit), 0);
}

#[test]
fn stop_reads_the_velocity_floor_from_the_supplied_world() {
    let mut world = World::new();
    let mut upgrade = UnitClassUpgrade::new(None);
    upgrade.fields.bc = 3.5;
    upgrade.fields.range = 9.25;
    upgrade.fields.line_of_sight = 13.;
    upgrade.fields.inverse_max_velocity = 0.25;
    upgrade.fields.conversion_resistance = 1.;
    let stats = world.register_upgrade(upgrade);
    let mut record = Box::new(Unit::new(true));
    record.unit.stats = Some(stats);
    record.complex.velocity = 8.0;
    let (id, unit) = world.units_mut().insert(record, true);
    assert_eq!(FloatField::Range.resolve(&world, Some(unit)), 9.25);
    assert_eq!(FloatField::LineOfSight.resolve(&world, Some(unit)), 13.);
    assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, Some(unit)), 0.25);
    assert_eq!(FloatField::ConversionResistance.resolve(&world, Some(unit)), 1.);
    Change::Stop.apply(&mut world, Some(unit));
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.velocity, cx.f21c), (0.0, 3.5));
    world.remove_upgrade(stats);
    Change::Stop.apply(&mut world, Some(unit));
    assert_eq!(world.units().get(id).unwrap().complex.f21c, 0.0);
    assert_eq!(FloatField::Range.resolve(&world, Some(unit)), 0.0);
    assert_eq!(FloatField::LineOfSight.resolve(&world, Some(unit)), 0.);
    assert_eq!(FloatField::InverseMaxVelocity.resolve(&world, Some(unit)), 0.);
    assert_eq!(FloatField::ConversionResistance.resolve(&world, Some(unit)), 0.);
}

#[test]
fn linked_parts_handle_self_links_and_retired_slots() {
    let mut world = World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (other_id, other) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    assert_eq!(Query::SamePlayer(Some(other)).get(&world, unit), 1);
    Change::Link(Link::PreviousPart, Some(unit)).apply(&mut world, Some(unit));
    Change::PreviousNext(true).apply(&mut world, Some(unit));
    assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), Some(unit));
    Change::Link(Link::PreviousPart, Some(other)).apply(&mut world, Some(unit));
    Change::PreviousNext(true).apply(&mut world, Some(unit));
    assert_eq!(LinkedUnit::NextPart.get(&world, other), Some(unit));
    world.units_mut().remove(other_id);
    assert_eq!(LinkedUnit::PreviousPart.get(&world, unit), None);
    assert_eq!(LinkedUnit::PreviousNext.get(&world, unit), None);
}

#[test]
fn queues_keep_signed_technology_and_normalize_flags() {
    let mut world = World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    Change::Field(Field::AppendProduction(production_entry(TechnologyId::new(22), 0))).apply(&mut world, Some(unit));
    Change::Field(Field::PrependProduction(production_entry(TechnologyId::new(-77), -1))).apply(&mut world, Some(unit));
    assert_eq!(Query::Technology(0).get(&world, unit), -77);
    assert_eq!(Query::FrontFlag.get(&world, unit), 1);
    assert_eq!(Query::BackTech.get(&world, unit), 22);
    Change::Field(Field::QueueTechnology(1, TechnologyId::new(33))).apply(&mut world, Some(unit));
    assert_eq!(Query::BackTech.get(&world, unit), 33);
    assert_eq!(Query::QueueSize.get(&world, unit), 2);
}

#[test]
fn consecutive_changes_stay_with_the_original_generation() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut step = UnitStep::new(&mut world, handle, false);
    step.change(Change::Field(Field::CargoRoom(7)));
    assert_eq!(step.world.units().get(id).unwrap().complex.cargo_room, 7);
    let unit = step.world.units_mut().remove(id).unwrap().unit;
    let (replacement, same_handle) = step.world.units_mut().insert(unit, true);
    assert_eq!(same_handle, handle);
    assert_ne!(replacement, id);
    step.change(Change::Field(Field::CargoRoom(11)));
    assert_eq!(step.world.units().get(replacement).unwrap().complex.cargo_room, 7);
}

#[test]
fn retained_generation_begins_model_teardown_only_on_the_final_release() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.num_orbitals = 1;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().add_holder(key).unwrap();
    assert!(FinalRelease::from_step(UnitStep::retained(&mut world, key)).is_none());
    assert_eq!(world.units().get(key).unwrap().complex.num_orbitals, 1);
    let last = FinalRelease::from_step(UnitStep::retained(&mut world, key)).unwrap();
    assert_eq!(last.unit, Some(handle));
    assert!(matches!(last.release, Release::Complex(model) if model.key==key));
    assert_eq!(world.units().get(key).unwrap().complex.num_orbitals, 0);
    assert_eq!(world.units().holders(key), Some(1));
}

#[test]
fn final_or_stale_release_never_projects_a_unit() {
    use crate::units::step::UnitStep;
    let mut world = World::new();
    let (id, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut step = UnitStep::new(&mut world, handle, false);
    assert_eq!(step.retain(), Some(id));
    assert_eq!(step.release(|u, item| (u.holders(id), item.key())), Some(Release::Retained((Some(1), Some(handle)))));
    assert_eq!(UnitStep::new(&mut world, handle, false).release(|_, _| panic!("final")), Some(Release::<()>::Simple));
    world.units_mut().remove(id);
    assert_eq!(UnitStep::new(&mut world, handle, false).release::<()>(|_, _| panic!("stale")), None);
}

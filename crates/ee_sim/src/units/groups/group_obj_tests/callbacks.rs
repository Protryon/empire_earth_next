//! Groups that change while the game is called back.

use super::*;

#[test]
fn member_addition_retains_the_unit_in_the_groups_world() {
    use crate::world::{group::Group, unit::Unit};
    let mut world = crate::World::new();
    let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let count = world.units().holders(id).unwrap();
    let group = world.groups_mut().alloc(Group { kind: GroupKind::Selected, ..Default::default() });
    let member = GroupUnit { unit_type: ClassId::new(17), kind_flags: UnitKinds::PRIEST, ..Default::default() };
    super::super::step::UnitStep::new(&mut world, handle, false).append_member(
        group,
        &member,
        Append::Selection { sort: true },
    );
    let selection = world.groups().get(group).unwrap();
    assert_eq!(selection.units, [handle]);
    assert_eq!(selection.kind_flags, UnitKinds::PRIEST);
    assert_eq!(selection.type_counts.get(&ClassId::new(17)), Some(&1));
    assert!(selection.needs_sort);
    assert_eq!(world.units().holders(id), Some(count + 1));
}

#[test]
fn unlinking_active_members_stops_at_the_last_group_reference() {
    use crate::world::{group::Group, unit::Unit};
    let mut world = crate::World::new();
    let group = world.groups_mut().alloc(Group { kind: GroupKind::Active, references: 2, ..Default::default() });
    let other = world.groups_mut().alloc(Group { kind: GroupKind::Saved, references: 1, ..Default::default() });
    let mut add_link = |link| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.complex.active_group = Some(link);
        world.units_mut().insert(unit, true)
    };
    let (first_id, first) = add_link(group);
    let (second_id, second) = add_link(other);
    world.groups_mut().get_mut(group).unwrap().units = [first, second].to_vec();
    let mut indices = 0..2;
    let g = group;
    let (pending, _clear) = unlink_active_in(&mut world, g, &mut indices).unwrap_err();
    assert_eq!(pending, second);
    assert_eq!(indices.len(), 0);
    assert_eq!(world.groups().get(group).unwrap().references, 1);
    assert_eq!(world.groups().get(other).unwrap().references, 0);
    assert_eq!(world.units().get(first_id).unwrap().complex.active_group, None);
    assert_eq!(world.units().get(second_id).unwrap().complex.active_group, Some(other));
    assert_eq!(units(&world, g), [first, second]);
}

#[test]
fn clearing_a_group_observes_members_appended_by_a_release_callback() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 1);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(9), 2);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
    w.append_on_release = Some((g, b));
    w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
    assert!(w.append_on_release.is_none());
    assert_eq!((w.refs(a), w.refs(b)), (0, 0));
    assert!(w.inspect(|world, _| units(world, g)).is_empty());
    assert!(w.inspect(|world, _| type_counts(world, g)).is_empty());
    assert_eq!(w.inspect(|world, _| kind_flags_of(world, g)), UnitKinds::NONE);
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn live_validation_resumes_at_removed_member() {
    use crate::world::{
        group::{Group, GroupKind},
        unit::Unit,
    };
    let mut world = crate::World::new();
    let mut live = Box::new(Unit::new(true));
    live.rts.is_valid = true;
    live.unit.hit_points = 40;
    let (_, a) = world.units_mut().insert(live, true);
    let (_, b) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let id =
        world.groups_mut().alloc(Group { kind: GroupKind::Active, units: [a, b, a].to_vec(), ..Default::default() });
    let idle = world.groups_mut().alloc(Group::default());
    let empty = world.groups_mut().alloc(Group { kind: GroupKind::Active, ..Default::default() });
    let mut validation = GroupValidation::single(id);
    assert!(matches!(
        validation.advance(&mut world),
        Some(GroupAction::Remove {group,unit}) if group==id && unit==b
    ));
    // A callback also invalidates an earlier member. Only this slot and
    // later slots should be rechecked.
    let gr = world.groups_mut().get_mut(id).unwrap();
    gr.units.remove(1);
    gr.units[0] = b;
    assert!(validation.advance(&mut world).is_none());
    let mut validation = GroupValidation::single(idle);
    assert!(validation.advance(&mut world).is_none());
    let mut validation = GroupValidation::single(empty);
    assert!(matches!(validation.advance(&mut world),Some(GroupAction::Finish{group,goal:None}) if group==empty));
    let group = world.groups_mut().get_mut(id).unwrap();
    group.kind = GroupKind::Selected;
    group.units[0] = a;
    assert_eq!(Validation::after_members(group), Some(Validation::ShowSelection));
    group.requests.insert(1, PathRequest::default());
    let mut validation = GroupValidation::single(id);
    assert!(matches!(validation.advance(&mut world),Some(GroupAction::Move(group)) if group==id));
    world.groups_mut().get_mut(id).unwrap().units.clear();
    assert!(validation.advance(&mut world).is_none());
}

#[test]
fn selection_outlines_clear_once_when_the_building_loses_its_template() {
    let mut w = World::default();
    let building = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let u = w.u(building);
    u.category = Some(EEUnitCategory::kUnitCategoryBuilding);
    u.built = true;
    u.ae_templates[0] = AreaEffectId::new(1);
    u.ae_scale = 1.0;
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, building, sim_world));
    w.current = Some(PLAYER);
    w.selected = Some(g);
    w.log.clear();
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert!(w.log[0].starts_with("outlines "));
    w.u(building).ae_templates[0] = AreaEffectId::default();
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert_eq!(&w.log[1..], ["clear outlines"]);
    // an event's effect may set a number that names no area effect
    w.u(building).ae_templates = [-1, 9, 0, 0].map(AreaEffectId::new);
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert_eq!(&w.log[1..], ["clear outlines"]);
    w.u(building).ae_templates[2] = AreaEffectId::new(3);
    w.arena.clone().edit(|sim_world| show_selection_areas(&mut w, g, sim_world));
    assert!(w.log[2].starts_with("outlines "));
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn delivering_a_route_can_cancel_a_later_route_before_it_is_followed() {
    let mut w = World::default();
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    let first = w.unit(UnitHandle::fixture(1), 1, ClassId::new(7), 0);
    let second = w.unit(UnitHandle::fixture(2), 2, ClassId::new(7), 0);
    w.arena.clone().edit(|sim_world| add(&mut w, g, first, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, second, sim_world));
    let a = w.store_path(10, true, vec![]);
    let b = w.store_path(20, true, vec![]);
    w.update_world(|world| {
        let group = world.groups_mut().get_mut(g).unwrap();
        group.requests.insert(10, PathRequest { path: Some(a), unit_ids: vec![1], ..Default::default() });
        group.requests.insert(20, PathRequest { path: Some(b), unit_ids: vec![2], ..Default::default() });
    });
    w.remove_on_delivery = Some((g, second));
    w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
    assert_eq!(w.group_paths, vec![(first.raw_u64(), vec![])]);
    assert!(w.log.contains(&format!("cancel {:#x}", b.to_raw())));
    assert_eq!((w.path_refs(a), w.path_refs(b)), (0, 0));
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn path_members_preserve_request_order_and_skip_missing_dead_disabled_and_departed_units() {
    let mut w = World::default();
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    for index in 1..=6 {
        let u =
            w.unit(UnitHandle::fixture(index), if index == 1 { 0x8000_0001 } else { index as u32 }, ClassId::new(7), 0);
        if index != 5 {
            w.arena.clone().edit(|sim_world| add(&mut w, g, u, sim_world));
        }
    }
    w.u(UnitHandle::fixture(2)).hit_points = 0;
    w.u(UnitHandle::fixture(3)).disabled = true;
    w.u(UnitHandle::fixture(4)).has_tile = false;
    let path = w.store_path(13, true, vec![]);
    let request = PathRequest {
        path: Some(path),
        unit_ids: vec![6, 2, 3, 4, 99, 5, 6, 0x8000_0001_u32 as i32],
        ..Default::default()
    };
    w.update_world(|world| {
        world.groups_mut().get_mut(g).unwrap().requests.insert(i64::MAX, request);
    });
    w.arena.clone().edit(|sim_world| move_along_found_paths(&mut w, g, sim_world));
    assert_eq!(w.path_refs(path), 0);
    assert_eq!(w.group_paths, vec![(6, vec![]), (6, vec![]), (1, vec![])]);
    w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
}

#[test]
fn keeping_members_resumes_at_the_removed_slot_and_releases_references() {
    let mut world = World::default();
    let group = world.arena.clone().edit(|sim_world| new(&mut world, GroupKind::Saved, Some(PLAYER), 4, sim_world));
    let units_to_add =
        [1, 2, 3, 4, 5].map(|id| world.unit(UnitHandle::fixture(0x100 + id as usize), id, ClassId::new(7), 1));
    for unit in units_to_add {
        world.arena.clone().edit(|sim_world| add(&mut world, group, unit, sim_world));
    }
    for id in [1, 3, 4] {
        world.keeps.insert(id, false);
    }
    world.arena.clone().edit(|sim_world| keep(&mut world, group, 1, sim_world));
    assert_eq!(world.inspect(|world, _| units(world, group)), [units_to_add[1], units_to_add[4]]);
    assert_eq!(units_to_add.map(|u| world.refs(u)), [0, 1, 0, 0, 1]);
    world.arena.clone().edit(|sim_world| dereference(&mut world, group, sim_world));
}

#[test]
fn save_repair_pauses_only_for_eligible_buildings_before_the_blink() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    for (number, kind) in [(0x10, 7), (0x20, 0x2a), (0x30, 9)] {
        let unit = w.unit(UnitHandle::fixture(number), number as u32, ClassId::new(kind), 0);
        w.u(unit).land_building = true;
        w.u(unit).built = number == 0x30;
    }
    w.body_answers.insert("next_unit", [0x10, 0x20, 0x30, 0].into());
    w.body_answers.insert("civ_points", [1].into());
    let mut repair = crate::units::player_body::begin_repair(PLAYER, crate::save_versions::SaveVersion::minor(254));
    assert!(matches!(w.repair_links(&mut repair, sim_world), crate::units::player_body::RepairCallback::Blink));
    let trace: Vec<_> = w
        .log
        .iter()
        .map(String::as_str)
        .filter(|s| {
            s.starts_with("repair borrow") || s.starts_with("body add_to_town") || s.starts_with("body civ_points")
        })
        .collect();
    assert_eq!(
        trace,
        [
            "repair borrow",
            "body add_to_town 0x20 0 0",
            "repair borrow",
            "body add_to_town 0x30 0 0",
            "repair borrow",
            "body civ_points 0x0 0 0"
        ]
    );
}

#[test]
fn selected_region_prefers_the_lowest_continent_on_a_tie() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let c = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(7), 0);
    w.u(a).tile.as_mut().unwrap().0 = 1;
    w.u(b).tile.as_mut().unwrap().0 = 2;
    w.u(c).tile.as_mut().unwrap().0 = 3;
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.update_world(|world| {
        world.groups_mut().get_mut(group).unwrap().units = vec![a, b];
        assert_eq!(continent_in(world, &w, group), 0);
        world.groups_mut().get_mut(group).unwrap().units.push(c);
        assert_eq!(continent_in(world, &w, group), 1);
        world.groups_mut().get_mut(group).unwrap().units.clear();
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn copied_selection_rechecks_each_source_and_only_retains_new_live_members() {
    use crate::units::kinds::ObjectKind;
    let mut world = crate::World::new();
    let source = unowned(&mut world, GroupKind::Saved, 0);
    let target = unowned(&mut world, GroupKind::Selected, 0);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.is_valid = true;
    unit.rts.tile_xy = Some([3, 4]);
    let (key, handle) = world.units_mut().insert(unit, true);
    let before = world.units().holders(key).unwrap();
    world.groups_mut().get_mut(source).unwrap().units.extend([handle, handle]);
    let source_at = |index| MemberSource::Copy { source, index };
    let Ok(add) = source_at(0).prepare(&world, &world, target) else { panic!("valid on-map member") };
    assert!(matches!(add.publish(&mut world, target), AddedMember::Selected { unit, .. } if unit == handle));
    assert!(matches!(source_at(1).prepare(&world, &world, target), Err(AddedMember::Done)));
    assert_eq!(world.units().holders(key), Some(before + 1));
    assert_eq!(units(&world, target), [handle]);
    let another = unowned(&mut world, GroupKind::Selected, 0);
    world.units_mut().get_mut(key).unwrap().rts.tile_xy = None;
    assert!(matches!(source_at(1).prepare(&world, &world, another), Err(AddedMember::Done)));
    assert_eq!(world.units().holders(key), Some(before + 1));
}

#[test]
fn removing_the_last_of_a_type_includes_members_added_by_the_release() {
    let mut w = World::default();
    let old = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 1);
    let added = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(9), 4);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, g, old, sim_world));
    w.append_on_release = Some((g, added));
    w.arena.clone().edit(|sim_world| remove_unit(&mut w, g, old, sim_world));
    w.inspect(|world, _| {
        assert_eq!(members(world, g), [added]);
        assert_eq!(type_counts(world, g), [(ClassId::new(9), 1)]);
        assert_eq!(kind_flags_of(world, g), UnitKinds::from_bits(4));
    });
    assert_eq!((w.refs(old), w.refs(added)), (0, 1));
}

#[test]
fn teardown_observes_members_added_by_an_earlier_goal_destructor() {
    let mut w = World::default();
    let member = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let first = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    let second = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.lists.insert((PLAYER, GroupList::Running), vec![first, second]);
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, first, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((second, member));
    w.arena.clone().edit(|sim_world| release_running(&mut w, PLAYER, sim_world));
    assert!(w.append_on_delete.is_none());
    assert_eq!(w.refs(member), 0);
    assert_eq!(w.u(member).active_group, None);
    assert!(!w.lists.contains_key(&(PLAYER, GroupList::Running)));
    w.inspect(|world, _| {
        assert!(world.groups().get(first).is_none());
        assert!(world.groups().get(second).is_none());
    });
}

#[test]
fn group_removal_resumes_the_live_roster_after_goal_deletion() {
    let mut w = World::default();
    let member = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let player = w.update_world(|world| world.register_unplaced_player(Box::new(crate::world::Player::new())));
    w.u(member).player = Some(player);
    let first = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(player), 0, sim_world));
    let second = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(player), 0, sim_world));
    w.arena.clone().edit(|sim_world| set_goal_raw(&w, first, Some(GoalId::fixture(0x77)), sim_world));
    w.append_on_delete = Some((second, member));
    let mut cleanup = w.update_world(|world| {
        world.player_by_handle_mut(player).unwrap().group_lists =
            Some(EeUnitsPlayerGroups { running: vec![first, second], ..Default::default() });
        GroupRemovals::begin(world, player).unwrap()
    });
    while w.update_world(|world| cleanup.advance(world, player)) {
        w.arena.clone().edit(|sim_world| cleanup.deliver(&mut w, sim_world));
    }
    w.inspect(|world, _| {
        assert!(world.groups().get(first).is_none());
        assert_eq!(world.player_groups(player, GroupList::Running), &[second]);
        assert!(world.player_groups(player, GroupList::Finished).is_empty());
        assert_eq!(units(world, second), [member]);
        assert_eq!(references(world, second), 2);
    });
}

#[test]
fn validation_refreshes_a_saved_button_once_after_rechecking_the_shifted_member() {
    use crate::ids::PlayerId;
    use crate::world::{Player, Unit};
    let mut world = crate::World::new();
    let slot = PlayerId::new(1).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    let player = world.player(slot).unwrap().handle();
    let group = new_in(&mut world, GroupKind::Saved, player, 7);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(slot);
    unit.rts.is_valid = true;
    unit.unit.hit_points = 10;
    let (id, member) = world.units_mut().insert(unit, true);
    world.groups_mut().get_mut(group).unwrap().units = [member, member].to_vec();
    assert!(GroupValidation::single(group).advance(&mut world).is_none());
    world.units_mut().get_mut(id).unwrap().rts.player = None;
    let mut validation = GroupValidation::single(group);
    for _ in 0..2 {
        assert!(matches!(validation.advance(&mut world), Some(GroupAction::Remove { unit, .. }) if unit == member));
        world.groups_mut().get_mut(group).unwrap().units.remove(0);
    }
    assert!(matches!(validation.advance(&mut world), Some(GroupAction::Button(7))));
    assert!(validation.advance(&mut world).is_none());
}

#[test]
fn repair_requeues_before_releasing_selection_and_copies_the_live_active_group() {
    use crate::world::{group::Group, unit::Unit};

    let mut world = crate::World::new();
    let (old_id, old) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let (kept_id, kept) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    world.units_mut().add_holder(kept_id).unwrap();
    let mut group = |units| world.groups_mut().alloc(Group { kind: GroupKind::Selected, units, ..Default::default() });
    let selected = group(vec![kept, old]);
    let active = group(vec![old]);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.selected_group = Some(selected);
    pl.objects.active_group = Some(active);
    // An unavailable class must be removed from the saved queue.
    pl.fields
        .queued
        .map
        .insert(crate::ids::ClassId::new(3), (7., vec![crate::game_ids::EEImprovementKind::kImprovementMissileArmor]));
    let player = world.register_unplaced_player(pl);

    let mut copy = super::super::player::PlayerEdit { world: &mut world, player }.repair_selection().unwrap();
    assert_eq!(copy.advance(&mut world).unwrap().unit, Some(old));
    assert!(world.player_by_handle(player).unwrap().fields.queued.map.is_empty());
    assert_eq!(world.units().holders(kept_id), Some(1));
    assert_eq!(world.groups().get(selected).unwrap().units, [kept, old]);

    // The last holder callback changes the source while the copy is suspended.
    world.groups_mut().get_mut(active).unwrap().units = vec![kept];
    world.units_mut().remove(old_id).unwrap();
    assert!(copy.advance(&mut world).is_none());
    assert_eq!(world.groups().get(selected).unwrap().units, [kept]);
    assert_eq!(world.units().holders(kept_id), Some(2));
}

#[test]
fn copying_a_group_reads_each_index_after_the_previous_button_notice() {
    let mut w = World::default();
    let source = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let target = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 4, sim_world));
    let first = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 1);
    let second = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(8), 2);
    w.arena.clone().edit(|sim_world| add(&mut w, source, first, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, source, second, sim_world));
    w.log.clear();
    w.reverse_on_notice = Some(source);
    w.arena.clone().edit(|sim_world| copy_units(&mut w, target, source, sim_world));
    assert_eq!(w.inspect(|world, _| units(world, target)), [first, first]);
    assert_eq!(w.log, ["post saved 4", "post saved 4"]);
    assert_eq!((w.refs(first), w.refs(second)), (3, 1));
}

#[test]
fn copying_freezes_the_source_count_before_target_release() {
    let mut w = World::default();
    let source = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 1, sim_world));
    let target = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 2, sim_world));
    let shared = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 1);
    let late = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(8), 2);
    w.arena.clone().edit(|sim_world| add(&mut w, source, shared, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, target, shared, sim_world));
    w.append_on_release = Some((source, late));
    w.arena.clone().edit(|sim_world| copy_units(&mut w, target, source, sim_world));
    w.inspect(|world, _| {
        assert_eq!(units(world, source), [shared, late]);
        assert_eq!(units(world, target), [shared]);
    });
    assert_eq!((w.refs(shared), w.refs(late)), (2, 1));
}

#[test]
fn fill_after_release_links_even_an_ineligible_member_without_appending() {
    let mut world = crate::World::new();
    let active = unowned(&mut world, GroupKind::Active, 0);
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let holders = world.units().holders(id);
    assert!(matches!(MemberSource::JoinAfterRelease(unit).publish_in(&mut world, active), AddedMember::Done));
    assert!(units(&world, active).is_empty());
    assert_eq!(world.units().holders(id), holders);
    assert_eq!(references(&world, active), 2);
    assert_eq!(world.units().get(id).unwrap().complex.active_group, Some(active));
}

#[test]
fn routing_group_narrows_at_an_area_boundary_without_stacking_on_the_leader() {
    // Each area is four tiles wide. The first two centers have room for
    // a two-tile offset but a four-tile offset would leave the area.
    let mut w = World { immediate: true, slot_spacing: Some(4.), ..Default::default() };
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let g = w.arena.clone().edit(|world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, world));
    w.arena.clone().edit(|world| {
        add(&mut w, g, a, world);
        add(&mut w, g, b, world);
        request_all_paths(&mut w, g, world);
    });
    assert_eq!(w.group_paths.len(), 2);
    assert_eq!(w.group_paths[0].1, [[3.5, 1.5, 0.], [7.5, 2.5, 0.]]);
    assert_eq!(w.group_paths[1].1, [[1.5, 1.5, 0.], [5.5, 2.5, 0.]]);
    w.arena.clone().edit(|world| dereference(&mut w, g, world));
}

#[test]
fn routing_group_does_not_squeeze_large_units_into_overlapping_slots() {
    let center = [1.5, 1.5, 0.];
    let mut slots = [[0.5, 1.5, 0.], [3.5, 1.5, 0.], [5.5, 1.5, 0.]];
    // At 75% the ships would be on distinct tiles but their hulls overlap.
    fit_group_slots(&TestLayout(3, 2.), &mut slots, center, |p| p[0] < 3.5 || p[0] == 4.5);
    assert_eq!(slots, [[0.5, 1.5, 0.], center, center]);
}

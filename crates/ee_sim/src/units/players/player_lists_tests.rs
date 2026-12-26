use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::obj_fields::ImageLink;
use crate::units::save_prim::Primitive;
use std::collections::{BTreeMap, VecDeque};

/// Reference counts by unit, the calls in order, the world's units by id (id = unit / 0x10).
#[derive(Default)]
struct Units {
    counts: BTreeMap<usize, i64>,
    calls: Vec<RefChange>,
    world: Vec<UnitHandle>,
}

impl ListReferences for Units {
    fn change(&mut self, change: RefChange) {
        self.calls.push(change);
        match change {
            RefChange::Retain(ListReference::Unit(value)) => *self.counts.entry(value.raw()).or_default() += 1,
            RefChange::Release(ListReference::Unit(value)) => *self.counts.entry(value.raw()).or_default() -= 1,
            _ => {}
        }
    }
}
impl UnitLookup for Units {
    fn unit_id(&mut self, unit: UnitHandle) -> u32 {
        (unit.raw() / 0x10) as u32
    }
    fn unit_by_id(&mut self, id: u32) -> Option<UnitHandle> {
        self.world.iter().copied().find(|u| u.raw() / 0x10 == id as usize)
    }
}

#[test]
fn replacing_a_wonder_releases_before_retaining_outside_the_list_borrow() {
    let mut lists = EeUnitsPlayerLists::default();
    let mut changes = Vec::new();
    let [old, new] = [7, 9].map(UnitHandle::fixture);
    assert!(lists.apply(&mut changes, HeldUnits::Wonders, ListOp::Add(old)));
    assert!(lists.apply(&mut changes, HeldUnits::Wonders, ListOp::Replace(old, new)));
    assert_eq!(
        changes,
        [
            RefChange::Retain(ListReference::Unit(old)),
            RefChange::Release(ListReference::Unit(old)),
            RefChange::Retain(ListReference::Unit(new))
        ]
    );
}

#[derive(Default)]
struct File {
    words: VecDeque<i64>,
    fail_read: Option<usize>,
    reads: usize,
}

impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        use Primitive::*;
        match field {
            WriteU32(_) | WriteI32(_) => {
                self.words.push_back(match field {
                    WriteU32(v) => i64::from(v),
                    WriteI32(v) => i64::from(v),
                    _ => unreachable!(),
                });
            }
            ReadU32(_) | ReadI32(_) => {
                self.reads += 1;
                if self.fail_read == Some(self.reads) {
                    return ee_base::fs::Error::check(3);
                }
                let Some(v) = self.words.pop_front() else { return ee_base::fs::Error::check(2) };
                match field {
                    ReadU32(out) => *out = v as u32,
                    ReadI32(out) => *out = v as i32,
                    _ => unreachable!(),
                }
            }
            _ => panic!("unexpected field {field:?}"),
        }
        Ok(())
    }
}
#[test]
fn the_unit_lists_add_once_with_a_reference_and_release_from_the_last() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    let [a, b, c] = [0x100, 0x200, 0x300].map(UnitHandle::fixture);
    assert!(l.apply(&mut h, HeldUnits::Stranded, ListOp::Add(a)));
    assert!(!l.apply(&mut h, HeldUnits::Stranded, ListOp::Add(a)));
    assert!(l.apply(&mut h, HeldUnits::Repatrol, ListOp::Add(b)));
    assert!(l.apply(&mut h, HeldUnits::Repatrol, ListOp::Add(c)));
    assert_eq!(h.counts[&0x100], 1);
    l.apply(&mut h, HeldUnits::Repatrol, ListOp::Clear);
    assert!(l.repatrol.is_empty());
    assert_eq!(&h.calls[h.calls.len() - 2..], &[c, b].map(|unit| RefChange::Release(ListReference::Unit(unit))));
    assert_eq!(l.units(HeldUnits::Stranded), &[a]);
    assert_eq!(h.counts[&0x100], 1);
}

#[test]
fn plain_lists_lose_only_the_first_match() {
    let mut ids = vec![0x50, 0x60, 0x50];
    assert!(remove_first(&mut ids, 0x50));
    assert_eq!(ids, [0x60, 0x50]);
    assert!(remove_first(&mut ids, 0x50));
    assert!(!remove_first(&mut ids, 0x50));
    assert_eq!(ids, [0x60]);
}

#[test]
fn the_off_map_records_find_the_last_remove_and_repair() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    l.off_map_add(&mut h, UnitHandle::fixture(0x110), [4, 5], 600);
    l.off_map_add(&mut h, UnitHandle::fixture(0x120), [6, 7], 700);
    l.off_map_add(&mut h, UnitHandle::fixture(0x110), [8, 9], 800);
    assert_eq!(h.counts[&0x110], 2);
    assert_eq!(l.off_map_find(UnitHandle::fixture(0x120)).unwrap().location, [6, 7]);
    let r = l.off_map_find(UnitHandle::fixture(0x110)).unwrap();
    assert_eq!((r.location, r.time), ([8, 9], 800));
    r.reason = 5;
    assert!(l.off_map_find(UnitHandle::fixture(0x130)).is_none());
    l.off_map_remove(&mut h, UnitHandle::fixture(0x110));
    assert_eq!(h.counts[&0x110], 1);
    assert_eq!(l.off_map.len(), 2);
    assert_eq!(l.off_map_find(UnitHandle::fixture(0x110)).unwrap().time, 600);
    // the repair: the ids back to units, the gone one dropped
    for r in l.off_map.iter_mut() {
        r.unit = ImageLink::Saved((r.unit.live().unwrap().raw_u64() / 0x10) as u32);
    }
    h.world = vec![UnitHandle::fixture(0x120)];
    l.off_map_repair(&mut h);
    assert_eq!(l.off_map.len(), 1);
    assert_eq!(l.off_map[0].unit, ImageLink::Live(UnitHandle::fixture(0x120)));
    assert_eq!(h.counts[&0x120], 2);
    l.off_map_clear(&mut h);
    assert!(l.off_map.is_empty());
    assert_eq!(h.counts[&0x120], 1);
}

#[test]
fn an_off_map_record_saves_and_loads_its_words() {
    let mut h = Units::default();
    let r = EeUnitsOffMapInfo {
        location: [12, -3],
        unit: ImageLink::Live(UnitHandle::fixture(0x450)),
        time: 99,
        reason: 4,
    };
    let mut f = File::default();
    assert_eq!(off_map_save(&r, &mut h, &mut f), Ok(()));
    assert_eq!(f.words, [0x45, 12, -3, 99, 4]);
    let none = EeUnitsOffMapInfo::default();
    let mut g = File::default();
    off_map_save(&none, &mut h, &mut g).unwrap();
    assert_eq!(g.words[0], u32::MAX as i64);
    let mut back = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut back, &mut f), Ok(()));
    assert_eq!((back.unit, back.location, back.time, back.reason), (ImageLink::Saved(0x45), [12, -3], 99, 4));
    // a failed read: the id kept, the error returned, the rest untouched
    let mut bad = File { words: [7, 1, 2, 3, 4].into(), fail_read: Some(2), reads: 0 };
    let mut part = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut part, &mut bad), Err(ee_base::fs::Error::NotFound));
    assert_eq!((part.unit, part.location), (ImageLink::Saved(7), [0, 0]));
}

#[test]
fn off_map_edits_follow_the_staged_owner_and_the_last_matching_entry() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut unit = Box::new(crate::world::unit::Unit::new(true));
    unit.rts.player = Some(slot);
    let (_, unit) = world.units_mut().insert(unit, false);
    let mut p = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    for time in [10, 11] {
        lists.off_map_add(&mut Vec::new(), unit, [7, 3], time);
    }
    p.lists = Some(lists);
    let handle = world.register_unplaced_player(p);
    assert_eq!(set_reason_in(&mut world, unit, -7), None);
    world.stage_player(slot, handle);
    assert_eq!(set_reason_in(&mut world, unit, -7), Some(()));
    let records = &world.player_by_handle(handle).unwrap().lists.as_deref().unwrap().off_map;
    assert_eq!((records[0].reason, records[1].reason), (0, -7));
    // No published player table: no saved IDs can be linked.
    repair_off_map(&mut world, handle).unwrap();
    assert!(world.player_by_handle(handle).unwrap().lists.as_deref().unwrap().off_map.is_empty());
}

#[test]
fn initial_chat_checks_staged_allies_and_ignores_stale_handles() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut world = crate::World::new();
    let mut ally = Box::<crate::world::Player>::default();
    ally.kind.kind = EeUnitsPlayerKindTag::Computer;
    let ally = world.register_unplaced_player(ally);
    let mut player = Box::<crate::world::Player>::default();
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap().allies.push(ally);
    let player = world.register_unplaced_player(player);
    assert!(!has_human_ally(&world, player));
    world.player_by_handle_mut(ally).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
    assert!(has_human_ally(&world, player));
    let _removed = world.take_player_by_addr(ally).unwrap();
    assert!(!has_human_ally(&world, player));
    assert!(!has_human_ally(&world, PlayerHandle::fixture(999)));
}

#[test]
fn scenario_towns_require_a_live_player_list_entry_and_town() {
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let vertex = crate::astar::continent_grid::TilePoint::new(27, -4);
    let (player, town) = owner.update(|world| {
        let mut p = Box::new(crate::world::Player::new());
        let owner_handle = world.name_player(&mut p);
        let town = world.towns_mut().alloc_town(owner_handle).1;
        let record = world.towns_mut().get_mut(town).unwrap();
        record.area.area.hull_center.x = 19;
        record.area.area.hull.push(vertex);
        record.town.town_id = 16;
        p.lists = Some(Box::default());
        p.lists.as_mut().unwrap().towns.extend([None, Some(town)]);
        let view = crate::world::PlayerView::from_player(&p);
        assert_eq!(view.towns(), &[None, Some(town)]);
        (world.register_unplaced_player(p), town)
    });
    let center_x = |index| owner.inspect(|w| town_area_in(w, player, index).map(|area| area.hull_center.x));
    assert_eq!(center_x(0), None);
    assert_eq!(center_x(1), Some(19));
    assert_eq!(center_x(2), None);
    assert_eq!(owner.inspect(|world| first_town_patrol(world, player)), None);
    let patrol = owner.update(|world| {
        let id = world.patrol_groups_mut().alloc(Default::default());
        world.towns_mut().get_mut(town).unwrap().town.patrol_group = Some(id);
        id
    });
    assert_eq!(owner.inspect(|world| first_town_patrol(world, player)), None);
    owner.update(|w| crate::units::patrol_group::set_group_points(w, patrol, &crate::ids::UnitHandle::known([9, 2])));
    assert_eq!(owner.inspect(|world| first_town_patrol(world, player)), Some(patrol));
    owner.update(|world| {
        world.patrol_groups_mut().remove(patrol).unwrap();
    });
    assert_eq!(owner.inspect(|world| first_town_patrol(world, player)), None);
    let snapshot = owner.inspect(|world| player_area_snapshot(world, player).towns);
    assert_eq!(snapshot.len(), 1);
    assert_eq!(snapshot[0].id, 16);
    owner.update(|world| {
        world.towns_mut().remove_town(town).unwrap();
    });
    assert_eq!(center_x(1), None);
    assert!(owner.inspect(|world| player_area_snapshot(world, player).towns).is_empty());
    assert_eq!(snapshot[0].hull, [vertex]);
    owner.update(|world| {
        world.take_player_by_addr(player).unwrap();
    });
    assert_eq!(center_x(1), None);
    assert_eq!(owner.inspect(|world| active_group(world, player)), None);
}

#[test]
fn area_snapshot_keeps_patrol_point_order_and_stale_groups() {
    let mut world = crate::World::new();
    let mut point = Box::new(crate::world::unit::Unit::new(false));
    point.rts.unit_id = 0xfe00_0005;
    point.rts.tile_xy = Some([-4, 19]);
    let point = world.units_mut().insert(point, false).1;
    let patrol =
        world.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test(vec![point, point]));
    let mut owner = Box::new(crate::world::Player::new());
    let mut lists = EeUnitsPlayerLists::default();
    lists.patrols.push(patrol);
    owner.lists = Some(Box::new(lists));
    let player = world.register_unplaced_player(owner);
    let snap = Areas.read(&world, Some(player));
    world.patrol_groups_mut().remove(patrol).unwrap();
    assert_eq!(snap.patrols.len(), 1);
    assert_eq!(snap.patrols[0].points, [(0xfe00_0005, -4, 19); 2]);
    let stale = Areas.read(&world, Some(player));
    assert_eq!(stale.patrols.len(), 1);
    assert!(stale.patrols[0].points.is_empty());
}

#[test]
fn list_edits_retain_additions_and_pause_replacements_for_the_outgoing_destructor() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let owner = world.name_player(&mut player);
    world.set_player(slot, player);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.player = Some(slot);
    let (a, old) = world.units_mut().insert(unit, false);
    let (b, new) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    register_site(&mut world, old);
    register_site(&mut world, old);
    assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit: old, location: [1, 2], time: 3 }).is_none());
    assert_eq!(set_reason_in(&mut world, old, -7), Some(()));
    assert_eq!(world.units().holders(a), Some(3));
    let mut changes = Vec::new();
    ListEdit::Units(owner, HeldUnits::Sites, ListOp::Replace(old, new)).apply(&mut world, &mut changes);
    assert_eq!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().sites, [new]);
    let mut changes = changes.into_iter();
    retain_prefix(&mut world, &mut changes);
    assert_eq!(world.units().holders(b), Some(1));
    assert_eq!(changes.next(), Some(RefChange::Release(ListReference::Unit(old))));
    world.units_mut().release_holder(a);
    retain_prefix(&mut world, &mut changes);
    assert_eq!(world.units().holders(b), Some(2));
}

#[test]
fn wonder_swap_releases_before_retaining_and_cannot_repeat() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    let owner = world.name_player(&mut player);
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    let [old, new] = [21, 22].map(UnitHandle::fixture);
    lists.wonders.push(old);
    player.lists = Some(lists);
    world.set_player(crate::ids::PlayerId::new(2).unwrap(), player);
    let mut changes = Vec::new();
    for _ in 0..2 {
        ListEdit::Swap(PlayerListSwap { player: owner, old, new }).apply(&mut world, &mut changes);
    }
    assert_eq!(changes, [RefChange::Release(ListReference::Unit(old)), RefChange::Retain(ListReference::Unit(new))]);
}

#[test]
fn stranded_restore_keeps_order_and_retains_only_new_members() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let owner = world.register_unplaced_player(player);
    let (a, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (b, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    append_stranded(&mut world, owner, vec![second]);
    append_stranded(&mut world, owner, vec![first, second, first]);
    let lists = world.player_by_handle(owner).unwrap().lists.as_ref().unwrap();
    assert_eq!(lists.stranded, [second, first]);
    assert_eq!(world.units().holders(a), Some(2));
    assert_eq!(world.units().holders(b), Some(2));
}

#[test]
fn replacement_copies_allies_and_advances_after_the_first_matching_erase() {
    let mut world = crate::World::new();
    let mut register = || {
        let mut player = Box::<crate::world::Player>::default();
        player.lists = Some(Box::default());
        world.register_unplaced_player(player)
    };
    let old = register();
    let new = register();
    let peer = register();
    let [far, near] = [42, 11].map(PlayerHandle::fixture);
    for (handle, entries) in [(old, vec![peer]), (new, vec![near]), (peer, vec![old, old, far])] {
        world.player_by_handle_mut(handle).unwrap().lists.as_mut().unwrap().allies = entries;
    }
    transfer_allies(&mut world, &[peer, old], old, new);
    let allies = |handle: PlayerHandle| with_player_lists_in(&world, handle, |lists| lists.allies.clone()).unwrap();
    assert_eq!(allies(old), [peer]);
    assert_eq!(allies(new), [near, peer]);
    assert_eq!(allies(peer), [old, far, new]);
}

#[test]
fn storm_draws_only_when_a_town_slot_exists() {
    let mut world = crate::World::new();
    let mut p = Box::<crate::world::Player>::default();
    p.lists = Some(Box::default());
    let player = world.register_unplaced_player(p);
    let slots = [8, 9].map(|town| Some(TownHandle::fixture(town)));
    let mut expected = ee_base::random::RandomStream::default();
    assert!(StormTowns::read(&world, player).is_none());
    assert_eq!(world.gameplay_seed(), expected.seed());
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().towns.extend(slots);
    let slot = expected.generate_int(0, 1) as usize;
    let towns = StormTowns::read(&world, player).unwrap();
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().towns.clear();
    assert_eq!(towns.draw(&mut world), slots[slot]);
    assert_eq!(world.gameplay_seed(), expected.seed());
}

#[test]
fn list_releases_continue_through_shared_units_and_stop_at_the_first_callback() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().add_holder(id);
    let drop = RefChange::Release(ListReference::Unit(unit));
    let route = PatrolGroupId::from_raw(1 << 32 | 9).unwrap();
    let mut changes = vec![drop, drop, RefChange::Release(ListReference::Patrol(route))].into_iter();
    let Some(ListRelease::Unit(release)) = advance_references(&mut world, &mut changes) else { panic!() };
    assert_eq!(release.unit, Some(unit));
    assert_eq!(world.units().holders(id), Some(1));
    assert!(matches!(advance_references(&mut world, &mut changes), Some(ListRelease::Patrol(id)) if id == route));
    assert!(advance_references(&mut world, &mut changes).is_none());
}

#[test]
fn area_deletion_keeps_its_original_bound_but_repair_observes_later_entries() {
    use super::super::player_body::ListWalk;
    let mut teardown = ListWalk::Forward { next: 0, limit: None };
    let mut repair = ListWalk::Live(0);
    assert_eq!(teardown.next(&[1]), Some(1));
    assert_eq!(repair.next(&[1]), Some(1));
    assert_eq!(teardown.next(&[1, 2]), None);
    assert_eq!(repair.next(&[1, 2]), Some(2));
    let mut reverse = ListWalk::Backward(None);
    assert_eq!(reverse.next(&[1, 2, 3]), Some(3));
    assert_eq!(reverse.next(&[4]), Some(4));
    assert_eq!(reverse.next(&[4]), None);
}

#[test]
fn loaded_wonders_release_in_order_and_leave_reentrant_additions_for_the_second_clear() {
    let mut world = crate::World::new();
    let mut p = Box::<crate::world::Player>::default();
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    let (key, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().add_holder(key);
    let (_, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    lists.wonders = vec![first, first, second];
    p.lists = Some(lists);
    let player = world.register_unplaced_player(p);
    let mut releases = WonderReleases::take(&mut world, player);
    assert_eq!(releases.pending.take().unwrap().unit, Some(first));
    let list = &mut world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().wonders;
    assert!(list.is_empty());
    let added = UnitHandle::fixture(55);
    list.push(added);
    releases.advance(&mut world);
    assert_eq!(releases.pending.take().unwrap().unit, Some(second));
    releases.advance(&mut world);
    assert!(releases.pending.is_none());
    assert_eq!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap().wonders, [added]);
}

#[test]
fn clearing_off_map_pauses_for_each_destructor_and_keeps_reentrant_additions() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let owner = world.register_unplaced_player(player);
    let [a, b, c] = [1, 2, 3].map(|x| {
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        if x != 3 {
            assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit, location: [x, 4], time: 5 }).is_none());
            world.units_mut().release_holder(id);
        }
        unit
    });
    let route = PatrolGroupId::from_raw(1 << 32 | 81).unwrap();
    let mut drain = ListDrain::new([ListEdit::OffMap(owner, OffMapOp::Clear), ListEdit::ClearPatrols(owner)]);
    assert!(matches!(drain.advance(&mut world), Some(ListRelease::Unit(r)) if r.unit == Some(a)));
    assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit: c, location: [1, 2], time: 3 }).is_none());
    world.player_by_handle_mut(owner).unwrap().lists.as_mut().unwrap().patrols.push(route);
    assert!(matches!(drain.advance(&mut world), Some(ListRelease::Unit(r)) if r.unit == Some(b)));
    assert!(!drain.done());
    assert_eq!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().patrols, [route]);
    assert!(matches!(drain.advance(&mut world), Some(ListRelease::Patrol(id)) if id == route));
    assert!(drain.done());
    let records = &world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().off_map;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].unit, ImageLink::Live(c));
}

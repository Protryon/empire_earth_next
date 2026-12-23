use super::*;
use crate::ids::PlayerHandle;
use crate::units::save_prim::Primitive;
use std::collections::{BTreeMap, VecDeque};

/// Reference counts by unit, the calls in order, the world's units by id (id = unit / 0x10).
#[derive(Default)]
struct Units {
    counts: BTreeMap<u64, i64>,
    calls: Vec<RefChange>,
    world: Vec<u64>,
}

impl ListReferences for Units {
    fn change(&mut self, change: RefChange) {
        self.calls.push(change);
        match change {
            RefChange::Retain(ListReference::Unit(value)) => *self.counts.entry(value).or_default() += 1,
            RefChange::Release(ListReference::Unit(value)) => *self.counts.entry(value).or_default() -= 1,
            _ => {}
        }
    }
}
impl UnitLookup for Units {
    fn unit_id(&mut self, value: u64) -> u32 {
        (value / 0x10) as u32
    }
    fn unit_by_id(&mut self, id: u32) -> u64 {
        self.world.iter().copied().find(|&u| u / 0x10 == u64::from(id)).unwrap_or(0)
    }
}

#[test]
fn replacing_a_patrol_releases_before_retaining_outside_the_list_borrow() {
    let mut lists = EeUnitsPlayerLists::default();
    let mut changes = Vec::new();
    lists.add(&mut changes, PlayerList::Patrols, 7);
    lists.apply(&mut changes, PlayerList::Patrols, ListOp::Replace(7, 9));
    assert_eq!(
        changes,
        [
            RefChange::Retain(ListReference::Patrol(7)),
            RefChange::Release(ListReference::Patrol(7)),
            RefChange::Retain(ListReference::Patrol(9))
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
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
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
                    return 3;
                }
                let Some(v) = self.words.pop_front() else { return 2 };
                match field {
                    ReadU32(out) => *out = v as u32,
                    ReadI32(out) => *out = v as i32,
                    _ => unreachable!(),
                }
            }
            _ => panic!("unexpected field {field:?}"),
        }
        0
    }
}
#[test]
fn the_unit_lists_add_once_with_a_reference_and_release_from_the_last() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    assert!(l.add(&mut h, PlayerList::Stranded, 0x100));
    assert!(!l.add(&mut h, PlayerList::Stranded, 0x100));
    assert!(l.add(&mut h, PlayerList::Repatrol, 0x200));
    assert!(l.add(&mut h, PlayerList::Repatrol, 0x300));
    assert_eq!(h.counts[&0x100], 1);
    l.clear(&mut h, PlayerList::Repatrol, true);
    assert!(l[PlayerList::Repatrol].is_empty());
    assert_eq!(
        &h.calls[h.calls.len() - 2..],
        &[RefChange::Release(ListReference::Unit(0x300)), RefChange::Release(ListReference::Unit(0x200))]
    );
    // the stranded list cleared without its references (KillStrandedUnits dereferences them itself)
    l.clear(&mut h, PlayerList::Stranded, false);
    assert_eq!(h.counts[&0x100], 1);
}

#[test]
fn the_id_and_media_lists_push_find_and_remove() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    assert!(l.add(&mut h, PlayerList::LoadedIds, 7));
    assert!(l.add(&mut h, PlayerList::LoadedIds, 7));
    assert_eq!(l[PlayerList::LoadedIds], vec![7, 7]);
    assert!(l.has(PlayerList::LoadedIds, 7) && !l.has(PlayerList::LoadedIds, 8));
    assert!(!l.add(&mut h, PlayerList::Media, 0));
    assert!(l.add(&mut h, PlayerList::Media, 0x50));
    assert!(l.add(&mut h, PlayerList::Media, 0x60));
    assert!(l.remove(PlayerList::Media, 0x50));
    assert!(!l.remove(PlayerList::Media, 0x50));
    assert_eq!(l[PlayerList::Media], vec![0x60]);
    // Only declared slots can be selected. An out-of-range entry still returns zero.
    assert_eq!(l.apply(&mut h, PlayerList::Media, ListOp::At(99)), 0);
    assert!(h.calls.is_empty());
}

#[test]
fn the_off_map_records_find_the_last_remove_and_repair() {
    let mut h = Units::default();
    let mut l = EeUnitsPlayerLists::default();
    l.off_map_add(&mut h, UnitHandle::fixture(0x110), 4, 5, 600);
    l.off_map_add(&mut h, UnitHandle::fixture(0x120), 6, 7, 700);
    l.off_map_add(&mut h, UnitHandle::fixture(0x110), 8, 9, 800);
    assert_eq!(h.counts[&0x110], 2);
    let r = l.off_map_find(UnitHandle::fixture(0x110)).unwrap();
    assert_eq!((r.mLocation, r.mTime), ([8, 9], 800));
    r.mReason = 5;
    assert!(l.off_map_find(UnitHandle::fixture(0x130)).is_none());
    l.off_map_remove(&mut h, UnitHandle::fixture(0x110));
    assert_eq!(h.counts[&0x110], 1);
    assert_eq!(l.off_map.len(), 2);
    assert_eq!(l.off_map_find(UnitHandle::fixture(0x110)).unwrap().mTime, 600);
    // the repair: the ids back to units, the gone one dropped
    for r in l.off_map.iter_mut() {
        r.mUnit = RtsUnitHandle::from_raw((r.mUnit.raw() as u64 / 0x10) as usize);
    }
    h.world = vec![0x120];
    l.off_map_repair(&mut h);
    assert_eq!(l.off_map.len(), 1);
    assert_eq!(l.off_map[0].mUnit.raw() as u64, 0x120);
    assert_eq!(h.counts[&0x120], 2);
    l.off_map_clear(&mut h);
    assert!(l.off_map.is_empty());
    assert_eq!(h.counts[&0x120], 1);
}

#[test]
fn an_off_map_record_saves_and_loads_its_words() {
    let mut h = Units::default();
    let r = EeUnitsOffMapInfo { mLocation: [12, -3], mUnit: RtsUnitHandle::from_raw(0x450), mTime: 99, mReason: 4 };
    let mut f = File::default();
    assert_eq!(off_map_save(&r, &mut h, &mut f), 0);
    assert_eq!(f.words, [0x45, 12, -3, 99, 4]);
    let none = EeUnitsOffMapInfo::default();
    let mut g = File::default();
    off_map_save(&none, &mut h, &mut g);
    assert_eq!(g.words[0], u32::MAX as i64);
    let mut back = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut back, &mut f), 0);
    assert_eq!((back.mUnit.raw() as u64, back.mLocation, back.mTime, back.mReason), (0x45, [12, -3], 99, 4));
    // a failed read: the id kept, the error returned, the rest untouched
    let mut bad = File { words: [7, 1, 2, 3, 4].into(), fail_read: Some(2), reads: 0 };
    let mut part = EeUnitsOffMapInfo::default();
    assert_eq!(off_map_load(&mut part, &mut bad), 3);
    assert_eq!((part.mUnit.raw() as u64, part.mLocation), (7, [0, 0]));
}

#[test]
fn off_map_edits_follow_the_staged_owner_and_the_last_matching_entry() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut unit = Box::new(crate::world::unit::Unit::new(true));
    unit.rts.mPlayer = Some(slot);
    let (_, unit) = world.units_mut().insert(unit, false);
    let mut p = Box::new(crate::world::Player::new());
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    for time in [10, 11] {
        lists.off_map_add(&mut Vec::new(), unit, 7, 3, time);
    }
    p.lists = Some(lists);
    let handle = world.register_unplaced_player(p);
    assert_eq!(set_reason_in(&mut world, unit, -7), None);
    world.stage_player(slot, handle.raw());
    assert_eq!(set_reason_in(&mut world, unit, -7), Some(()));
    let records = &world.player_by_handle(handle).unwrap().lists.as_deref().unwrap().off_map;
    assert_eq!((records[0].mReason, records[1].mReason), (0, -7));
    // No published player table: no saved IDs can be linked.
    repair_off_map(&mut world, handle).unwrap();
    assert!(world.player_by_handle(handle).unwrap().lists.as_deref().unwrap().off_map.is_empty());
}

#[test]
fn initial_chat_checks_staged_allies_and_ignores_stale_handles() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut world = crate::World::new();
    let mut ally = Box::<crate::world::Player>::default();
    ally.kind.mKind = EeUnitsPlayerKindTag::Computer;
    let ally = world.register_unplaced_player(ally);
    let mut player = Box::<crate::world::Player>::default();
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap()[PlayerList::Allies].extend([0, ally.raw_u64()]);
    let player = world.register_unplaced_player(player);
    assert!(!has_human_ally(&world, player));
    world.player_by_handle_mut(ally).unwrap().kind.mKind = EeUnitsPlayerKindTag::Human;
    assert!(has_human_ally(&world, player));
    let _removed = world.take_player_by_addr(ally.raw()).unwrap();
    assert!(!has_human_ally(&world, player));
    assert!(!has_human_ally(&world, PlayerHandle::fixture(999)));
}

#[test]
fn scenario_towns_require_a_live_player_list_entry_and_town() {
    let owner: &dyn crate::world::game_hooks::GameWorld =
        &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let vertex = crate::astar::hull::EeHullPoint::new(27, -4);
    let (player, town) = owner.update(|world| {
        let mut p = Box::new(crate::world::Player::new());
        let owner_handle = world.name_player(&mut p);
        let town = world.towns_mut().alloc_town(owner_handle).1;
        let record = world.towns_mut().get_mut(town).unwrap();
        record.area.area.hull_center.x = 19;
        record.area.area.hull.push(vertex);
        record.town.mTownID = 16;
        p.lists = Some(Box::default());
        p.lists.as_mut().unwrap()[PlayerList::Towns].extend([0, town.raw_u64()]);
        let view = crate::world::PlayerView::from_player(&p);
        assert_eq!(view.list(PlayerList::Towns), &[0, town.raw_u64()]);
        (world.register_unplaced_player(p), town)
    });
    let center_x = |index| owner.inspect(|w| town_area_in(w, player, index).map(|area| area.hull_center.x));
    assert_eq!(center_x(0), None);
    assert_eq!(center_x(1), Some(19));
    assert_eq!(center_x(2), None);
    assert_eq!(owner.inspect(|world| first_town_patrol(world, player)), None);
    let patrol = owner.update(|world| {
        let id = world.patrol_groups_mut().alloc(Default::default());
        world.towns_mut().get_mut(town).unwrap().town.mPatrolGroup = Some(id);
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
        world.take_player_by_addr(player.raw()).unwrap();
    });
    assert_eq!(center_x(1), None);
    assert_eq!(owner.inspect(|world| active_group(world, player)), None);
}

#[test]
fn area_snapshot_keeps_patrol_point_order_and_stale_groups() {
    let mut world = crate::World::new();
    let mut point = Box::new(crate::world::unit::Unit::new(false));
    point.rts.mUnitID = 0xfe00_0005;
    point.rts.mTileX = -4;
    point.rts.mTileY = 19;
    let point = crate::ids::UnitHandle::from_u64(world.units_mut().insert(point, false).1).unwrap();
    let patrol =
        world.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test(vec![point, point]));
    let mut owner = Box::new(crate::world::Player::new());
    let mut lists = EeUnitsPlayerLists::default();
    lists[PlayerList::Patrols].extend([0, patrol.to_raw()]);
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
    unit.rts.mPlayer = Some(slot);
    let (a, old) = world.units_mut().insert(unit, false);
    let (b, new) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    register_site(&mut world, old);
    register_site(&mut world, old);
    assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit: old, x: 1, y: 2, time: 3 }).is_none());
    assert_eq!(set_reason_in(&mut world, old, -7), Some(()));
    assert_eq!(world.units().holders(a), Some(3));
    let mut changes = Vec::new();
    let edit = ListEdit::Entry(owner.into(), PlayerList::Sites, ListOp::Replace(old, new));
    assert_eq!(edit.apply(&mut world, &mut changes), 1);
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
    lists[PlayerList::Wonders].push(21);
    player.lists = Some(lists);
    world.set_player(crate::ids::PlayerId::new(2).unwrap(), player);
    let mut changes = Vec::new();
    for _ in 0..2 {
        let [old, new] = [21, 22].map(crate::ids::UnitHandle::fixture);
        ListEdit::Swap(PlayerListSwap { player: owner, old, new }).apply(&mut world, &mut changes);
    }
    assert_eq!(changes, [RefChange::Release(ListReference::Unit(21)), RefChange::Retain(ListReference::Unit(22))]);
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
    assert_eq!(lists[PlayerList::Stranded], [second, first]);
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
    for (handle, entries) in
        [(old, vec![peer.raw_u64()]), (new, vec![11]), (peer, vec![old.raw_u64(), old.raw_u64(), 42])]
    {
        world.player_by_handle_mut(handle).unwrap().lists.as_mut().unwrap()[PlayerList::Allies] = entries;
    }
    transfer_allies(&mut world, &[peer, old], old, new);
    let allies = |handle: u64| with_player_lists_in(&world, handle, |lists| lists[PlayerList::Allies].clone()).unwrap();
    assert_eq!(allies(old.raw_u64()), [peer.raw_u64()]);
    assert_eq!(allies(new.raw_u64()), [11, peer.raw_u64()]);
    assert_eq!(allies(peer.raw_u64()), [old.raw_u64(), 42, new.raw_u64()]);
}

#[test]
fn storm_draws_only_when_a_town_slot_exists() {
    let mut world = crate::World::new();
    let mut p = Box::<crate::world::Player>::default();
    p.lists = Some(Box::default());
    let player = world.register_unplaced_player(p);
    let mut expected = ee_base::random::RandomStream::default();
    assert!(StormTowns::read(&world, player).is_none());
    assert_eq!(world.gameplay_seed(), expected.seed());
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Towns].extend([8, 9]);
    let slot = expected.generate_int(0, 1) as usize;
    let towns = StormTowns::read(&world, player).unwrap();
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Towns].clear();
    assert_eq!(towns.draw(&mut world), [8, 9][slot]);
    assert_eq!(world.gameplay_seed(), expected.seed());
}

#[test]
fn list_releases_continue_through_shared_units_and_stop_at_the_first_callback() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().add_holder(id);
    let drop = RefChange::Release(ListReference::Unit(unit));
    let route = PatrolGroupId::from_raw(1 << 32 | 9).unwrap();
    let mut changes = vec![drop, drop, RefChange::Release(ListReference::Patrol(route.to_raw()))].into_iter();
    let Some(ListRelease::Unit(release)) = advance_references(&mut world, &mut changes) else { panic!() };
    assert_eq!(release.unit, crate::ids::UnitHandle::from_u64(unit));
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
    assert_eq!(reverse.next(&[4]), Some(0));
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
    lists[PlayerList::Wonders] = vec![0, first, first, second];
    p.lists = Some(lists);
    let player = world.register_unplaced_player(p);
    let mut releases = WonderReleases::take(&mut world, player);
    assert_eq!(releases.pending.take().unwrap().unit, crate::ids::UnitHandle::from_u64(first));
    let list = &mut world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Wonders];
    assert!(list.is_empty());
    list.push(55);
    releases.advance(&mut world);
    assert_eq!(releases.pending.take().unwrap().unit, crate::ids::UnitHandle::from_u64(second));
    releases.advance(&mut world);
    assert!(releases.pending.is_none());
    assert_eq!(world.player_by_handle(player).unwrap().lists.as_ref().unwrap()[PlayerList::Wonders], [55]);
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
            assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit, x, y: 4, time: 5 }).is_none());
            world.units_mut().release_holder(id);
        }
        unit
    });
    let route = PatrolGroupId::from_raw(1 << 32 | 81).unwrap();
    let mut drain = ListDrain::new([
        ListEdit::OffMap(owner, OffMapOp::Clear),
        ListEdit::Entry(owner.into(), PlayerList::Patrols, ListOp::Clear(true)),
    ]);
    assert!(
        matches!(drain.advance(&mut world), Some(ListRelease::Unit(r)) if r.unit == crate::ids::UnitHandle::from_u64(a))
    );
    assert!(move_off_map(&mut world, owner, OffMapOp::Add { unit: c, x: 1, y: 2, time: 3 }).is_none());
    world.player_by_handle_mut(owner).unwrap().lists.as_mut().unwrap()[PlayerList::Patrols].push(route.to_raw());
    assert!(
        matches!(drain.advance(&mut world), Some(ListRelease::Unit(r)) if r.unit == crate::ids::UnitHandle::from_u64(b))
    );
    assert!(!drain.done());
    assert_eq!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap()[PlayerList::Patrols], [route.to_raw()]);
    assert!(matches!(drain.advance(&mut world), Some(ListRelease::Patrol(id)) if id == route));
    assert!(drain.done());
    assert_eq!(drain.result, 0);
    let records = &world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().off_map;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].mUnit.raw() as u64, c);
}

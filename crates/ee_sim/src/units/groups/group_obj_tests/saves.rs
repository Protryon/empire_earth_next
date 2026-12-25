//! The groups through a saved game.

use super::*;

/// A saved game's file of plain values.
#[derive(Default)]
struct File {
    values: VecDeque<(i32, i64, f32)>,
    paths: Vec<RequestRecord>,
    loaded: VecDeque<RequestRecord>,
}

impl SaveIo for File {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        use Primitive::*;
        match field {
            WriteU32(v) => self.values.push_back((0, i64::from(v), 0.0)),
            WriteI32(v) => self.values.push_back((1, i64::from(v), 0.0)),
            WriteF32(v) => self.values.push_back((2, 0, v)),
            WriteBool(v) => self.values.push_back((3, i64::from(v), 0.0)),
            read => {
                let Some((kind, i, f)) = self.values.pop_front() else { return ee_base::fs::Error::check(2) };
                match (kind, read) {
                    (0, ReadU32(out)) => *out = i as u32,
                    (1, ReadI32(out)) => *out = i as i32,
                    (2, ReadF32(out)) => *out = f,
                    (3, ReadBool(out)) => *out = i as u8 != 0,
                    (k, r) => panic!("unexpected group field {r:?} for stored type {k}"),
                }
            }
        }
        Ok(())
    }
}

impl SavedPaths for File {
    fn save_path(&mut self, path: &RequestRecord) {
        self.paths.push(path.clone());
    }
    fn load_path(&mut self) -> Result<RequestRecord, i32> {
        self.loaded.pop_front().ok_or(-92)
    }
}

#[test]
fn short_group_read_preserves_the_failed_id_slot_without_consuming_a_selection_index() {
    let mut w = World::default();
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, group, HotKeyLink::Slot(7), sim_world));
    let mut file = File::default();
    for word in [8, 2, 55] {
        file.write_ulong(word).unwrap();
    }
    assert_eq!(w.update_world(|world| load(world, group, &mut file)), Err(ee_base::fs::Error::AlreadyExists));
    w.inspect(|world, _| {
        assert!(units(world, group).is_empty());
        assert_eq!(world.groups().get(group).unwrap().saved_units, [55, 0]);
        assert_eq!(saved_group_of(world, group), HotKeyLink::Slot(7));
    });
    w.update_world(|world| world.groups_mut().get_mut(group).unwrap().units.clear());
    w.arena.clone().edit(|sim_world| dereference(&mut w, group, sim_world));
}

#[test]
fn short_active_group_reads_keep_the_member_or_destination_in_progress() {
    let mut file = File::default();
    file.write_ulong(1).unwrap();
    file.write_long(77).unwrap();
    let mut group = SavedGroup::default();
    assert_eq!(load_active(&mut file, &mut group), Err(ee_base::fs::Error::AlreadyExists));
    assert_eq!(group.units, [(77, false)]);

    let mut file = File::default();
    for word in [0, 8, 0] {
        file.write_ulong(word).unwrap();
    }
    file.write_long(0).unwrap();
    file.write_long(0).unwrap();
    file.write_ulong(1).unwrap();
    file.write_ulong(41).unwrap();
    file.write_float(3.25).unwrap();
    let mut group = SavedGroup::default();
    assert_eq!(load_active(&mut file, &mut group), Err(ee_base::fs::Error::AlreadyExists));
    assert_eq!(group.destinations, [(41, [3.25, 0., 0.])]);
}

#[test]
fn a_selection_saves_and_repairs_as_the_original() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 11, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 12, ClassId::new(7), 0);
    let hot = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 1, sim_world));
    let hot2 = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 2, sim_world));
    w.hot_keys = vec![Some(hot), Some(hot2)];
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let mut f = File::default();
    {
        w.arena.clone().edit(|sim_world| add(&mut w, g, a, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, g, b, sim_world));
        w.arena.clone().edit(|sim_world| set_saved_group_in(&w, g, HotKeyLink::Group(hot2), sim_world));
        w.inspect(|world, records| save(world, records, g, &mut f)).unwrap();
        let v: Vec<i64> = f.values.iter().map(|x| x.1).collect();
        // the formation kind 0, two ids, the saved group's slot
        assert_eq!(v, vec![0, 2, 11, 12, 1]);
        let l = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
        w.update_world(|world| load(world, l, &mut f)).unwrap();
        assert_eq!(
            w.inspect(|world, _| world.groups().get(l).unwrap().saved_units.clone()),
            [11, 12],
            "ids until RepairPointers"
        );
        assert_eq!(w.inspect(|world, _| saved_group_of(world, l)), HotKeyLink::Slot(1));
        w.selections[0] = Some(l);
        w.arena.clone().edit(|sim_world| repair_pointers(&mut w, GroupSource::Active(PLAYER), sim_world));
        assert_eq!(w.inspect(|world, _| units(world, l)), [a, b]);
        // the adds forgot the saved group (AddIfAbsent): the repair reads index 0, as the original did
        assert_eq!(w.inspect(|world, _| saved_group_of(world, l)), HotKeyLink::Group(hot));
        // none saved: -1; an empty selection keeps it
        let e = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
        let mut f2 = File::default();
        w.inspect(|world, records| save(world, records, e, &mut f2)).unwrap();
        assert_eq!(f2.values.back().unwrap().1, u32::MAX as i64);
        let e2 = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
        w.update_world(|world| load(world, e2, &mut f2)).unwrap();
        w.arena.clone().edit(|sim_world| repair_pointers(&mut w, GroupSource::Known(e2), sim_world));
        assert_eq!(w.inspect(|world, _| saved_group_of(world, e2)), HotKeyLink::None);
        for x in [g, l, e, e2, hot, hot2] {
            w.arena.clone().edit(|sim_world| dereference(&mut w, x, sim_world));
        }
    }
    assert_eq!((w.refs(a), w.refs(b)), (0, 0));
}

#[test]
fn copied_and_filled_groups_keep_the_source_formation_alive() {
    let mut w = World::default();
    let source = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 0, sim_world));
    let copied = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 1, sim_world));
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    w.update_world(|world| {
        crate::formations::units::replace_group_in(
            world,
            source,
            crate::formations::units::FormationSource::New(FormationKind::InwardCircle),
        )
    });
    w.arena.clone().edit(|sim_world| copy_units(&mut w, copied, source, sim_world));
    w.arena.clone().edit(|sim_world| fill(&mut w, active, copied, 1, 1, sim_world));
    w.arena.clone().edit(|sim_world| dereference(&mut w, source, sim_world));
    assert_eq!(w.inspect(|world, _| marker_formation(world, copied)), FormationKind::InwardCircle);
    w.arena.clone().edit(|sim_world| dereference(&mut w, copied, sim_world));
    assert_eq!(w.inspect(|world, _| marker_formation(world, active)), FormationKind::InwardCircle);
    w.arena.clone().edit(|sim_world| dereference(&mut w, active, sim_world));
}

// The receiving session has different handles and a live player bucket for each saved ID.
fn restore_roster(w: &World) -> (crate::world::view_tests::FakeWorld, PlayerHandle, [UnitHandle; 2]) {
    w.update_world(|world| {
        let mut player = Box::new(crate::world::Player::new());
        player.group_lists = Some(Default::default());
        let handles = [1u32, 2].map(|id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.unit_id = id;
            unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            let (slot, handle) = world.units_mut().insert(unit, true);
            world.units_mut().get_mut(slot).unwrap().unit.complex_unit = Some(slot);
            player.buckets[id as usize].first = Some(handle);
            player.buckets[id as usize].count = 1;
            handle
        });
        let player = world.register_unplaced_player(player);
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 2;
        header.rts.players[0] = Some(player);
        (header, player, handles)
    })
}

fn publish_roster(w: &World, header: &crate::world::view_tests::FakeWorld) {
    w.update_world(|world| {
        crate::world::game_hooks::GameSession::publish(
            world,
            crate::world::WorldView::fixture(header).fixture_records(),
        )
    });
}

#[test]
fn a_saved_group_without_a_formation_releases_the_default() {
    let mut w = World::default();
    let (header, player, _) = restore_roster(&w);
    publish_roster(&w, &header);
    let mut restore = GroupRestore::new(vec![vec![SavedGroup::default()]]);
    let restored = w.update_world(|world| {
        assert!(restore.advance(world).is_none());
        let restored = world.player_groups(player, GroupList::Running)[0];
        assert_eq!(formation_of_in(world, restored), None);
        restored
    });
    w.arena.clone().edit(|sim_world| dereference(&mut w, restored, sim_world));
}

#[test]
fn group_restore_resumes_after_last_reference_and_waits_before_publishing() {
    let mut w = World::default();
    let (mut header, player, [unit, second]) = restore_roster(&w);
    publish_roster(&w, &header);
    let old = w.update_world(|world| {
        let old = new_active_group(world, Some(player));
        world.units_mut().get_by_handle_mut(unit).unwrap().complex.active_group = Some(old);
        old
    });
    let mut saved = SavedGroup { units: vec![(1, true), (2, true)], ..Default::default() };
    for (key, done) in [(10, true), (11, false), (12, true), (13, false)] {
        let request = RequestRecord {
            r: EePathRequestRecord { id: key + 100, done, ..Default::default() },
            ..Default::default()
        };
        saved.requests.push(SavedRequest { key, request, ..Default::default() });
    }
    let gone = SavedGroup { requests: vec![SavedRequest::default()], ..Default::default() };
    let mut restore = GroupRestore::new(vec![vec![saved], vec![SavedGroup::default()], vec![gone]]);
    let Some(RestorePause::Destroy(clear)) = w.update_world(|world| restore.advance(world)) else {
        panic!("last old reference")
    };
    w.arena.clone().edit(|sim_world| destroy(&mut w, clear, sim_world));
    // Player slots stay frozen, but the second member must be looked up again.
    header.rts.players[1] = Some(player);
    publish_roster(&w, &header);
    w.update_world(|world| {
        assert!(world.groups().get(old).is_none());
        world.player_by_handle_mut(player).unwrap().buckets[2].count = 0;
        assert!(world.units().get_by_handle(second).is_some());
        // The first pending owner needs no pause. The second one must
        // displace an earlier waiter before publishing this group.
        request::register(world, 113, request::Attach::Observe(Box::new(|_, _, _| {})));
        let Some(RestorePause::Observe(_, None)) = restore.advance(world) else {
            panic!("expected the previous owner of 113")
        };
        let mut waiting = request::begin_resolve(world);
        let Some(request::Attach::Group { group, key: 11 }) = waiting.remove(&111) else {
            panic!("first owner was not registered")
        };
        assert!(waiting.is_empty(), "displaced owner must see 113 absent");
        assert_eq!(requests(world, group).len(), 4);
        assert_eq!(units(world, group), UnitHandle::known([unit.raw_u64()]));
        assert_eq!(world.snapshot(unit).active_group, Some(group));
        assert!(world.player_groups(player, GroupList::Running).is_empty());
        request::register(world, 113, request::Attach::Group { group: GroupId::from_parts(902, 1), key: 8 });
        assert!(restore.advance(world).is_none());
        assert!(matches!(request::begin_resolve(world).remove(&113),
            Some(request::Attach::Group { group: owner, key: 13 }) if owner == group));
        assert_eq!(world.player_groups(player, GroupList::Running).len(), 1);
        assert_eq!(world.player_groups(player, GroupList::Pending).len(), 1);
        assert_eq!(world.path_requests.len(), 4, "missing players never allocate paths");
    });
}

#[test]
fn active_group_writer_freezes_only_the_group_currently_being_written() {
    struct Writer {
        groups: [GroupId; 2],
        file: File,
    }
    impl SaveIo for Writer {
        fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
            self.file.transfer(field)
        }
    }
    impl SavedPaths for Writer {
        fn before_group(&mut self, world: &mut crate::World) {
            if self.file.values.len() == 2 {
                for group in self.groups {
                    world.groups_mut().get_mut(group).unwrap().fields.action = EEUnitActionID::kActionFly;
                }
            }
        }
        fn save_path(&mut self, path: &RequestRecord) {
            self.file.save_path(path);
        }
        fn load_path(&mut self) -> Result<RequestRecord, i32> {
            self.file.load_path()
        }
    }
    let mut w = World::default();
    let groups = [0, 1]
        .map(|index| w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), index, sim_world)));
    w.lists.insert((PLAYER, GroupList::Running), groups.to_vec());
    w.update_world(|world| world.groups_mut().get_mut(groups[0]).unwrap().fields.action = EEUnitActionID::kActionIdle);
    let mut writer = Writer { groups, file: File::default() };
    w.arena.clone().edit(|sim_world| save_all(&mut w, &mut writer, sim_world));
    let lists = load_all(&mut writer.file).unwrap();
    assert_eq!((lists[0][0].action, lists[0][1].action), (EEUnitActionID::kActionIdle, EEUnitActionID::kActionFly));
}

#[test]
fn active_groups_save_load_and_restore() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0b1);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(9), 0b10);
    let g = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add_member(&mut w, g, a, false, sim_world));
        let member = w.snapshot(b);
        w.arena.clone().edit(|sim_world| w.reference_unit(b, sim_world));
        w.update_world(|world| {
            super::super::step::UnitStep::for_tick(world, b).append_member(g, &member, Append::Plain)
        });
        use super::super::player::PlayerMutation;
        w.update_world(|world| {
            GroupOrder { group: g, action: Some(EEUnitActionID::kActionIdle), queued: Some(true), ..GroupOrder::new(g) }
                .apply_in(world)
        });
        let id = w.snapshot(b).id;
        w.update_world(|world| tell_group(world, g, id, [4.0, 5.0, 6.0]));
        w.update_world(|world| {
            world.groups_mut().get_mut(g).unwrap().fields.speed = 2.5;
            let id = formation_of_in(world, g);
            let f = crate::formations::units::formation_fields_mut_in(world, id);
            f.heading = 1.5;
            f.b5c = false;
            f.orientation = [[0.5; 4]; 4];
        });
        w.arena.clone().edit(|sim_world| set_goal_raw(&w, g, Some(GoalId::fixture(0x77)), sim_world));
        w.arena.clone().edit(|sim_world| request_all_paths(&mut w, g, sim_world));
        // Stale entries and non-active groups must not enter the stream.
        let stale = w.update_world(|world| detached(world, &[]));
        w.update_world(|world| free_detached(world, stale));
        let saved = w.update_world(|world| detached(world, &[]));
        w.lists.insert((PLAYER, GroupList::Running), vec![stale, g]);
        w.lists.insert((PLAYER, GroupList::Pending), vec![saved]);
        let mut f = File::default();
        w.arena.clone().edit(|sim_world| save_all(&mut w, &mut f, sim_world));
        w.update_world(|world| free_detached(world, saved));
        let path = w.inspect(|world, _| requests(world, g))[0].1.path.unwrap();
        assert_eq!(f.paths, vec![w.inspect(|world, _| request::get_in(world, path).unwrap().record())]);
        let mut record = f.paths[0].clone();
        record.r.id = 99;
        f.loaded.push_back(record.clone());
        let before_load = w.inspect(|world, _| world.path_requests.len());
        let lists = load_all(&mut f).expect("loaded");
        assert_eq!(w.inspect(|world, _| world.path_requests.len()), before_load);
        assert!(f.values.is_empty(), "every value read back");
        assert_eq!(lists.len(), 4, "two players' running and pending lists");
        assert_eq!(lists[0].len(), 1);
        assert!(lists[1..].iter().all(Vec::is_empty));
        let s = &lists[0][0];
        assert_eq!(s.units, vec![(1, true), (2, false)]);
        assert_eq!(s.type_counts, vec![(ClassId::new(7), 1), (ClassId::new(9), 1)]);
        assert_eq!((s.kind_flags.bits(), s.action), (0b11, EEUnitActionID::kActionIdle));
        assert_eq!(s.destinations, vec![(2, [4.0, 5.0, 6.0])]);
        assert_eq!(s.values[0], 2.5);
        assert_eq!(s.flags, [false, true, false, false]);
        assert_eq!(s.requests[0].unit_ids, vec![1, 2]);
        let saved = s.formation.unwrap();
        assert_eq!(saved.heading, 1.5);
        let (header, player, [first, second]) = restore_roster(&w);
        publish_roster(&w, &header);
        let mut restore = GroupRestore::new(lists);
        let Some(request::Attach::Group { group, key: 41 }) = w.update_world(|world| {
            assert!(restore.advance(world).is_none());
            request::begin_resolve(world).remove(&99)
        }) else {
            panic!("request 99 must wait")
        };
        let r = group;
        w.update_world(|world| {
            assert!(restore.advance(world).is_none());
            assert_eq!(world.player_groups(player, GroupList::Running), [group]);
            assert_eq!(units(world, r), UnitHandle::known([first.raw_u64(), second.raw_u64()]));
            assert_eq!(world.snapshot(first).active_group, Some(group));
            assert_eq!(world.snapshot(second).active_group, None);
        });
        assert_eq!(w.inspect(|world, _| type_counts(world, r)), vec![(ClassId::new(7), 1), (ClassId::new(9), 1)]);
        w.inspect(|world, _| {
            let id = formation_of_in(world, r);
            assert_ne!(id, formation_of_in(world, g));
            let f = crate::formations::units::formation_fields_in(world, id);
            assert_eq!(f.orientation.as_flattened(), &saved.orientation);
            assert_eq!(f.heading, saved.heading);
            assert_eq!(f.center, saved.center);
            assert_eq!(f.b5c, saved.b5c);
        });
        assert_eq!(w.inspect(|world, _| active_group_fields(world, r)).action, EEUnitActionID::kActionIdle);
        assert!(w.inspect(|world, _| active_group_fields(world, r)).is_queued);
        assert_eq!(w.inspect(|world, _| destinations(world, r)), vec![(2, [4.0, 5.0, 6.0])]);
        let loaded = w.inspect(|world, _| requests(world, r))[0].1.path.unwrap();
        assert_ne!(loaded, path);
        assert_eq!(w.inspect(|world, _| request::get_in(world, loaded).unwrap().record()), record);
        assert_eq!(w.path_refs(loaded), 1, "the group request's reference");
        // the search resolved: the rebuilt request replaces the loaded one; the wait's group reference released
        let rebuilt = w.store_path(99, false, vec![]);
        let before = w.inspect(|world, _| references(world, r));
        assert!(w.update_world(|world| path_resolved(world, r, 41, Some(rebuilt))).is_none());
        assert_eq!(w.inspect(|world, _| requests(world, r))[0].1.path, Some(rebuilt));
        assert_eq!(w.path_refs(loaded), 0);
        assert_eq!(w.inspect(|world, _| references(world, r)), before - 1);
    }
}

pub(super) fn drain_validation(w: &mut World, mut validation: GroupValidation, sim_world: &mut crate::World) {
    while let Some(action) = validation.advance(sim_world) {
        action.deliver(w, sim_world);
    }
}

#[test]
fn the_players_groups_finish_release_and_validate() {
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let busy = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Active, Some(PLAYER), 0, sim_world));
    {
        w.arena.clone().edit(|sim_world| add_member(&mut w, busy, a, false, sim_world));
        w.lists.insert((PLAYER, GroupList::Running), vec![busy]);
        // validation: a dead unit leaves the running group, which finishes
        w.selections = [
            Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world))),
            Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world))),
        ];
        w.hot_keys = (0..20)
            .map(|i| {
                Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), i + 1, sim_world)))
            })
            .collect();
        w.u(a).hit_points = 0;
        let validation = GroupValidation::begin(&w, PLAYER);
        w.arena.clone().edit(|sim_world| drain_validation(&mut w, validation, sim_world));
        assert_eq!(w.slot_reads.get(), 1);
        assert_eq!(w.inspect(|world, _| len(world, busy)), 0);
        assert_eq!(w.lists[&(PLAYER, GroupList::Finished)], vec![busy]);
        w.arena.clone().edit(|sim_world| clear_selections(&mut w, PLAYER, sim_world));
        w.arena.clone().edit(|sim_world| release_running(&mut w, PLAYER, sim_world));
        assert!(!w.lists.contains_key(&(PLAYER, GroupList::Running)));
        w.arena.clone().edit(|sim_world| release_others(&mut w, PLAYER, sim_world));
        assert_eq!(w.slot_reads.get(), 2);
    }
    assert_eq!(w.refs(a), 0);
    assert!(w.inspect(|world, _| world.formations.is_empty()), "every group released its formation");
}

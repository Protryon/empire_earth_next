//! The searches through a saved game.

use super::*;

/// The dump's lines.
#[test]
fn dump_lines() {
    let mut host = Fake::new(3, 2);
    let mut m = PathManager::default();
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        m.request_unit_path(&mut host, unit(7), (1, 2), (5, 6), false, -1, false, None, false, sim_world)
    });
    m.pending.push(Pending { unit: SavedUnitId::new(9), tile: (3, 4) });
    let mut world = crate::World::new();
    let mut live = Box::new(crate::world::Unit::new(true));
    live.rts.unit_id = 7;
    let (_, handle) = world.units_mut().insert(live, false);
    world.unit_ids.register(7, handle);
    let mut search = crate::astar::path_search::PathSearch::new(false, MachineType::LAND, None);
    search.m.steps = 2;
    search.m.found = true;
    let n = m.paths[0];
    m.node_mut(n).path_machine = Some(world.tile_searches.insert(search));
    install(&mut world);
    let cell = TestOwner(Mutex::new(world));
    (&cell as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| with_manager(&cell, |manager, _, _sim_world| *manager = m, sim_world))
        .unwrap();
    let owner: &dyn GameWorld = &cell;
    let (detail, s) = owner.update(|world| (dump_out_of_synch(world), dump_sim(world)));
    let detail = detail.into_text();
    assert!(detail.contains("Path for Unit: 7 to (5,6) has been queued 1 time."));
    assert_eq!(
        s,
        "PATHS 1: u7@5,6/p1/s2/f1\nAUTOPATHS 0:\nPENDING 1: u9@3,4\nPATHMANAGER history=1 regions=0 prunehistory=0 \
         pruneregions=0 nextrequest=0 nextregion=0 updating=0\nBOUNDED 0 bytes=0 hash=811c9dc5\n"
    );
}

#[test]
fn search_snapshot_keeps_queue_order_and_reserves_only_until_output_returns() {
    struct Output<'a> {
        owner: &'a dyn GameWorld,
        items: Vec<Item>,
    }
    impl FileOut for Output<'_> {
        fn put(&mut self, item: Item) {
            if self.items.is_empty() {
                assert!(self.owner.update(|world| SavedPart::Running.capture(world)).is_none());
            }
            self.items.push(item);
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let snapshot = owner.update(|world| {
        for id in [17, 3, 6] {
            let mut row = Box::new(crate::world::Unit::new(true));
            row.rts.unit_id = id;
            let (_, unit) = world.units_mut().insert(row, false);
            world.unit_ids.register(id, unit);
            let machine = crate::astar::path_search::PathSearch::new(
                id == 3,
                if id == 3 { MachineType::BOUNDED } else { MachineType::LAND },
                None,
            );
            let path = world.tile_searches.insert(machine);
            let m = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
            let n = m.take_node();
            m.node_mut(n).unit = id;
            m.node_mut(n).path_machine = Some(path);
            m.paths.push_back(n);
        }
        SavedPart::Searches.capture(world).unwrap()
    });
    let mut output = Output { owner, items: Vec::new() };
    snapshot.write(&mut output);
    let mut items = VecDeque::from(output.items);
    let LoadedPaths::Searches(rows) = LoadedPaths::decode(SavedPart::Searches, &mut items).unwrap() else {
        unreachable!()
    };
    assert_eq!(rows.iter().map(|r| r.unit).collect::<Vec<_>>(), [17, 6]);
    assert!(items.is_empty());
    assert!(owner.update(|world| SavedPart::Running.capture(world)).is_some());
}

/// The saved layouts: the typed values in the C++ writers' order, read back.
#[test]
fn saved_layouts() {
    let mut s = SavedSearch { unit: 12, tile: [3, 4], node: [1, 0, 0, 0, 0, 0], ..SavedSearch::default() };
    s.m.fields = [1, 2, 3, 4, 5, 6, 7, 8];
    s.m.offset = [0.5, 0.25];
    s.m.continent = 3;
    s.m.flags[2] = true;
    s.lists.blocked = vec![[1, 1], [2, 2]];
    s.lists.storage = vec![9, 8, 7];
    let mut w: Vec<Item> = Vec::new();
    s.write(&mut w);
    // unit, tile 2, node 6, machine tile 2, fields 8, 2 flags, goal 6, 6 flags, blocked 1 + 4, unit tiles 1,
    // bounds 12, destination 2, l64, offsets 2, continent, 2 flags, length, bytes
    assert_eq!(w.len(), 1 + 2 + 6 + 2 + 8 + 2 + 6 + 6 + 5 + 1 + 12 + 2 + 1 + 2 + 1 + 2 + 1 + 1);
    assert_eq!(w[0], Item::U32(12));
    assert_eq!(w[w.len() - 6], Item::F32(0.25));
    assert_eq!(w[w.len() - 5], Item::U16(3));
    assert_eq!(w[w.len() - 1], Item::Bytes(vec![9, 8, 7]));
    let mut r: VecDeque<Item> = w.into_iter().collect();
    assert_eq!(SavedSearch::read(&mut r).unwrap(), s);
    assert!(r.is_empty());

    let mut g = SavedGraph { unit: -1, node: [0, 5, 6, 0, 0, 0, 0, 2, 0], ..SavedGraph::default() };
    g.request = Some(RequestRecord {
        r: EePathRequestRecord { id: 4, done: true, flags: [true; 17], ..Default::default() },
        path: vec![[1, 2]],
    });
    g.g.modifier = 1;
    g.g.weights[3] = 2.5;
    let mut w: Vec<Item> = Vec::new();
    g.write(&mut w);
    let mut r: VecDeque<Item> = w.clone().into_iter().collect();
    assert_eq!(SavedGraph::read(&mut r).unwrap(), g);
    // a storm modifier carries no influence values
    g.g.modifier = EE_PATH_MODIFIER_STORM_RAIN;
    let mut w2: Vec<Item> = Vec::new();
    g.write(&mut w2);
    assert_eq!(w.len() - w2.len(), 15 + 2 + 2 + 3);
    // empty storage: only its length
    assert_eq!(w2.last(), Some(&Item::U32(0)));

    let mut rs =
        RunningState { lcc: 3, next_request_id: 7, next_region_time: 9, updating_regions: true, ..Default::default() };
    rs.record.add_history(crate::astar::pm_record::RequestStamp::from_record(1, 4), (2, 3));
    let mut w: Vec<Item> = Vec::new();
    rs.write(&mut w);
    let mut r: VecDeque<Item> = w.into_iter().collect();
    assert_eq!(RunningState::read(&mut r).unwrap(), rs);
    // a short record is the file's end
    let mut r: VecDeque<Item> = vec![Item::U32(1), Item::U32(2)].into_iter().collect();
    assert_eq!(RunningState::read(&mut r), Err(EE_PATH_ERROR_BEYOND_END));
}

/// A loaded game: the searches' units ask no path again, the searches go back at the queues' front.
#[test]
fn loaded_searches_go_first() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(5, 1);
    let mut m = PathManager::default();
    m.request_unit_path(&mut host, unit(1), (0, 0), (1, 1), false, -1, false, None, false, sim_world);
    let s = SavedSearch { unit: 2, tile: [7, 7], ..SavedSearch::default() };
    let mut w: Vec<Item> = vec![Item::U32(1)];
    s.write(&mut w);
    m.pending.push(Pending { unit: SavedUnitId::new(2), tile: (7, 7) });
    m.pending.push(Pending { unit: SavedUnitId::new(3), tile: (1, 1) });
    let mut r: VecDeque<Item> = w.into_iter().collect();
    let mut queue = crate::world::game_hooks::LoadQueue::default();
    LoadedPaths::decode(SavedPart::Searches, &mut r).unwrap().stage(&mut m, &mut queue);
    assert!(!queue.is_empty());
    assert_eq!(m.pending, [Pending { unit: SavedUnitId::new(3), tile: (1, 1) }]);
    // the fake's map is there and its machines load: the loaded search goes first
    m.restore_searches(&mut host, sim_world);
    assert_eq!(m.paths.len(), 2);
    assert_eq!(m.node(m.paths[0]).unit, 2);
    assert_eq!(m.node(m.paths[0]).tile, (7, 7));
}

#[test]
fn restored_graphs_transfer_only_live_requests_and_retry_unmatched_owners_in_order() {
    let mut host = Fake::new(3, 1);
    host.load_graph_ok = true;
    let owner = host.owner.clone();
    let mut manager = PathManager::default();
    let got = Arc::new(Mutex::new(Vec::<(i64, Option<PathRequestId>)>::new()));
    for id in [7, 3, 1] {
        let got = got.clone();
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            request::await_request(
                owner.as_ref(),
                id,
                Box::new(move |_owner, h, _sim_world| {
                    if let Some(h) = h {
                        assert_eq!(request::get_in(_sim_world, h).map(|r| r.references()), Some(2));
                    }
                    got.lock().unwrap().push((id, h));
                }),
                sim_world,
            )
        });
    }
    // Two valid searches share the same saved ID. Only the first
    // transfers a reference to the waiting group. The other retains
    // just the node's reference until the pool is reset.
    let mut file = vec![Item::U32(3)];
    for (id, count) in [(3, 9), (7, 10), (7, 10)] {
        let mut search = SavedGraph {
            unit: -1,
            request: Some(RequestRecord { r: EePathRequestRecord { id, ..Default::default() }, ..Default::default() }),
            ..Default::default()
        };
        search.g.goal[14..].fill(-1);
        search.g.machine[7] = count;
        search.write(&mut file);
    }
    let mut queue = crate::world::game_hooks::LoadQueue::default();
    LoadedPaths::decode(SavedPart::GraphSearches, &mut VecDeque::from(file.clone()))
        .unwrap()
        .stage(&mut manager, &mut queue);
    assert!(!queue.is_empty());
    let staged = manager.loaded_graphs.clone();
    file.pop();
    assert!(LoadedPaths::decode(SavedPart::GraphSearches, &mut VecDeque::from(file)).is_err());
    assert_eq!(manager.loaded_graphs, staged);
    let batch = host.session().update(|world| GraphRestore::take(world, &mut manager));
    assert!(manager.loaded_graphs.is_empty());
    let [stale, live, unmatched] = [0, 1, 2].map(|i| batch.searches[i].1.unwrap());
    assert_eq!(request::references(owner.as_ref(), stale), Some(1));
    assert_eq!(request::references(owner.as_ref(), live), Some(1));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| manager.resolve_graphs(&mut host, batch, sim_world));
    assert_eq!(*got.lock().unwrap(), vec![(7, Some(live)), (1, None), (3, None)]);
    assert_eq!(request::references(owner.as_ref(), stale), None);
    let requests: Vec<_> = manager.auto_paths.iter().map(|&id| manager.node(id).request).collect();
    assert_eq!(requests, [Some(live), Some(unmatched)]);
    assert_eq!(request::references(owner.as_ref(), unmatched), Some(1));
    (host.owner.clone().as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| manager.reset(&mut host, sim_world));
    assert_eq!(request::references(owner.as_ref(), unmatched), None);
    assert_eq!(request::references(owner.as_ref(), live), Some(1));
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| request::dereference(owner.as_ref(), live, sim_world));
}

#[test]
fn unmatched_groups_share_an_edit_and_yield_only_for_a_final_release() {
    use crate::units::group_obj::PathRequest;
    use crate::world::group::Group;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe(Arc<TestOwner>, AtomicUsize);
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.write(caller, edit);
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let probe = Probe(cell.clone(), AtomicUsize::new(0));
    let [first, second, last] = owner.update(|world| {
        [2, 2, 1].map(|references| {
            let path = request::from_record_in(world, RequestRecord::default());
            world.groups_mut().alloc(Group {
                references,
                requests: [(7, PathRequest { path: Some(path), ..Default::default() })].into(),
                ..Default::default()
            })
        })
    });
    let attach = |id: crate::ids::GroupId| request::Attach::Group { group: id, key: 7 };
    (&probe as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                &probe,
                |manager, host, sim_world| {
                    probe.1.store(0, Ordering::Relaxed);
                    manager.attach_paths(host, [attach(first), attach(second)].into_iter(), None, sim_world);
                    assert_eq!(probe.1.load(Ordering::Relaxed), 0);
                    {
                        let world = &*sim_world;
                        for id in [first, second] {
                            let g = world.groups().get(id).unwrap();
                            assert_eq!(g.references, 1);
                            assert!(g.requests.is_empty());
                        }
                        assert_eq!(world.path_requests.len(), 1);
                    }
                    manager.attach_paths(host, std::iter::once(attach(last)), None, sim_world);
                    {
                        let world = &*sim_world;
                        assert!(world.groups().get(last).is_none());
                        assert_eq!(world.path_requests.len(), 0);
                    }
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn graph_restore_leaves_waiters_in_place_until_a_manager_is_available() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let called = Arc::new(Mutex::new(false));
    let observed = called.clone();
    owner.update(|sim_world| {
        request::await_request(
            owner,
            7,
            Box::new(move |owner, h, sim_world| {
                assert_eq!(h, None);
                assert!(with_manager(owner, |_, _, _sim_world| (), sim_world).is_some());
                *observed.lock().unwrap() = true;
            }),
            sim_world,
        )
    });
    assert!(owner.update(prepare_graph_restore).is_none());
    owner.update(install);
    owner
        .update(|sim_world| {
            with_manager(owner, |_, _, sim_world| assert!(prepare_graph_restore(sim_world).is_none()), sim_world)
        })
        .unwrap();
    let next = owner.update(prepare_graph_restore).unwrap();
    assert!(!*called.lock().unwrap());
    owner.update(|sim_world| next.resolve(owner, sim_world));
    assert!(*called.lock().unwrap());
    assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
}

#[test]
fn loaded_owner_can_enqueue_while_the_graph_queue_resolves() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::RestoreRecord;
    let a = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let b = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let owner: &dyn GameWorld = &a;
    let other: &dyn GameWorld = &b;
    for session in [owner, other] {
        session.update(install);
    }
    let handle = other.update(|w| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = 42;
        w.units_mut().insert(unit, false).1
    });
    other.update(|sim_world| restore_pending(other, Some(handle), (8, 9), sim_world));
    let run_fixups = |_sim_world: &mut crate::World| {
        for record in crate::world::game_hooks::LoadQueue::records_for(owner) {
            assert!(matches!(record, RestoreRecord::Dump(name) if name == "before resolution"));
            owner.update(|sim_world| {
                call(owner, PathCall::AddPending(Pending { unit: SavedUnitId::new(3), tile: (1, 2) }), sim_world)
            });
        }
    };
    owner.update(|world| {
        world.fixups.queue_graphs();
        world.fixups.restore(RestoreRecord::Dump("before resolution".into()));
    });
    owner.update(|sim_world| {
        crate::astar::request::await_request(
            owner,
            27,
            Box::new(|owner, handle, sim_world| {
                assert_eq!(handle, None);
                let before = with_manager(owner, |m, _, _sim_world| m.pending.len(), sim_world);
                assert_eq!(before, Some(1));
                call(owner, PathCall::AddPending(Pending { unit: SavedUnitId::new(4), tile: (5, 6) }), sim_world);
                request::await_request(
                    owner,
                    28,
                    Box::new(|owner, handle, sim_world| {
                        assert_eq!(handle, None);
                        call(
                            owner,
                            PathCall::AddPending(Pending { unit: SavedUnitId::new(5), tile: (7, 8) }),
                            sim_world,
                        );
                    }),
                    sim_world,
                );
            }),
            sim_world,
        )
    });
    assert_eq!(owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.pending.len(), sim_world)), Some(0));
    run_fixups(sim_world);
    let pending =
        owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.pending.clone(), sim_world)).unwrap();
    assert_eq!(
        pending,
        [Pending { unit: SavedUnitId::new(3), tile: (1, 2) }, Pending { unit: SavedUnitId::new(4), tile: (5, 6) }]
    );
    // Both the graph reader and its owner scheduled the first resolution.
    // The request registered from inside it must wait for the next tick.
    run_fixups(sim_world);
    assert_eq!(
        owner.update(|sim_world| with_manager(owner, |m, _, _sim_world| m.pending.last().copied(), sim_world)),
        Some(Some(Pending { unit: SavedUnitId::new(5), tile: (7, 8) }))
    );
    assert_eq!(
        other.update(|sim_world| with_manager(other, |m, _, _| m.pending.clone(), sim_world)),
        Some(vec![Pending { unit: SavedUnitId::new(42), tile: (8, 9) }])
    );
}

#[test]
fn callback_preparation_never_transfers_stale_queues_or_loses_them_on_unwind() {
    let mut world = crate::World::new();
    install(&mut world);
    let running = world.path_manager.as_mut().unwrap().reserve().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        running.advance::<(), ()>(&mut world, |_, m| {
            m.lcc = 31;
            panic!("opening edit");
        })
    }));
    assert!(result.is_err());
    assert_eq!(running.edit(&mut world, |_, m| m.lcc), Some(31));
    let stale = running.advance(&mut world, |world, _| {
        world.path_manager = None;
        install(world);
        ControlFlow::Continue::<(), _>(())
    });
    assert!(stale.is_none());
    assert_eq!(world.path_manager.as_ref().unwrap().queues().unwrap().lcc, 0);
}

#[test]
fn empty_queues_skip_detachment_and_missing_unit_diagnostics() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let owner = install_for_test();
    let probe = CountQueueEdits(owner.clone(), AtomicUsize::new(0));
    for command in [
        PathCall::FreePaths,
        PathCall::RequestPendingPaths,
        PathCall::CompletePath { unit: Some(UnitHandle::fixture(77)) },
        PathCall::CancelPaths { unit: Some(UnitHandle::fixture(77)), auto_paths: true },
    ] {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(&probe, command, sim_world)),
            PathReply::Done
        );
        assert_eq!(probe.1.swap(0, Ordering::Relaxed), 1);
    }
    assert!(!owner.0.lock().unwrap().reported_missing_path_unit);
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let recording = owner.0.lock().unwrap().shared.recording.clone();
    let bytes = recorded_on("empty pending paths", recording, |_| {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
                &probe,
                PathCall::RequestPendingPaths,
                sim_world
            )),
            PathReply::Done
        );
        assert_eq!(probe.1.load(Ordering::Relaxed), 1);
    });
    let payload: Vec<_> = [10u32, 0, 0x2d2d_2d2d, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(bytes, record_bytes(u32::from_le_bytes(*b"PMRQ"), &payload));
}

#[test]
fn loaded_graphs_skip_unnamed_walkers_and_remove_every_covered_request() {
    let mut manager = PathManager::default();
    let mut queue = crate::world::game_hooks::LoadQueue::default();
    let first = Pending { unit: SavedUnitId::new(0), tile: (-3, 0) };
    let covered = Pending { unit: SavedUnitId::new(0x8000_0001), tile: (7, 8) };
    let last = Pending { unit: SavedUnitId::new(u32::MAX), tile: (4, i32::MAX) };
    manager.pending.extend([covered, first, Pending { tile: (9, 2), ..covered }, last]);
    let graph = |unit| SavedGraph { unit, ..SavedGraph::default() };
    LoadedPaths::Graphs(vec![graph(-1), graph(covered.unit.raw() as i32)]).stage(&mut manager, &mut queue);
    assert_eq!(manager.pending, [first, last]);
    LoadedPaths::Searches(vec![SavedSearch { unit: u32::MAX, ..SavedSearch::default() }])
        .stage(&mut manager, &mut queue);
    assert_eq!(manager.pending, [first]);
}

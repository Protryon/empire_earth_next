//! The calls from the units.

use super::*;

#[test]
fn graph_binding_and_pool_retirement_share_each_uninterrupted_edit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        owner: Arc<TestOwner>,
        writes: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.owner.write(caller, edit);
        }
    }

    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, unit) = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        let (key, handle) = world.units_mut().insert(u, false);
        world.unit_ids.register(17, handle);
        (key, handle)
    });
    let request = request::new(owner, 1, 1, [0, 0], [1, 1], &[false; 17]);
    let probe = Probe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    owner
        .update(|sim_world| {
            with_manager(
                &probe,
                |manager, host, sim_world| {
                    probe.writes.store(0, Ordering::Relaxed);
                    let n = manager.new_node(host, Some(request), Some(unit), sim_world);
                    assert_eq!(manager.node(n).unit, 17);
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(2));
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(2));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.release_node(host, n, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    // Graph goal and queue node both hold the walker. Neither
                    // destructor nor publication is necessary while its owner remains.
                    use crate::astar::{graph_search::GraphMachines, path_search::TileMachines};
                    let graph = host.new_graph(MachineType::LAND, 5, sim_world);
                    host.start_graph(
                        graph,
                        GraphStart {
                            target: GraphTarget { unit: Some(unit), request: None },
                            modifier: None,
                            tiles: [(1, 2), (4, 5)],
                            player: crate::ids::PlayerId::new(1).unwrap().into(),
                            unlimited: false,
                        },
                        16,
                        sim_world,
                    );
                    let graph_node = manager.new_node(host, Some(request), Some(unit), sim_world);
                    manager.node_mut(graph_node).graph_machine = Some(graph);
                    manager.auto_paths.push_back(graph_node);
                    assert_eq!(sim_world.units().holders(key), Some(3));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.dequeue(host, Queue::Graph, 0, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(manager.spare_graphs.back(), Some(&graph));
                    assert_eq!(manager.free.last(), Some(&graph_node));
                    assert_eq!(sim_world.graph_searches.get(graph).unwrap().goal().unit, None);

                    let tile = host
                        .new_tile(TileSpec { map: Some(MapHandle::fixture(0x77)), kind: MachineType::LAND }, sim_world);
                    let tile_node = manager.new_node(host, Some(request), Some(unit), sim_world);
                    manager.node_mut(tile_node).path_machine = Some(tile);
                    manager.paths.push_back(tile_node);
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.dequeue(host, Queue::Tile, 0, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(manager.spare_paths.back(), Some(&tile));
                    assert_eq!(manager.free.last(), Some(&tile_node));

                    for walker in [Some(unit), None, Some(unit)] {
                        manager.new_node(host, Some(request), walker, sim_world);
                    }
                    assert_eq!(sim_world.units().holders(key), Some(3));
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(4));
                    probe.writes.store(0, Ordering::Relaxed);
                    manager.free_nodes(host, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                    assert_eq!(sim_world.units().holders(key), Some(1));
                    assert_eq!(request::get_in(sim_world, request).map(|r| r.references()), Some(1));
                },
                sim_world,
            )
        })
        .unwrap();
    owner.update(|sim_world| request::dereference(owner, request, sim_world));
}

#[test]
fn waypoint_probes_distinguish_pending_tile_and_automatic_paths() {
    use crate::units::step::UnitStep;
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let unit = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        world.units_mut().insert(u, false).1
    });
    let read = |world: &mut crate::World| {
        let mut step = UnitStep::for_tick(world, unit);
        [WaypointProbe::Empty, WaypointProbe::Advance, WaypointProbe::Last].map(|probe| probe.check(&mut step))
    };
    assert_eq!(owner.update(read), [Some(false), Some(true), Some(true)]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |manager, host, sim_world| {
                    assert_eq!(read(sim_world), [None; 3]);
                    let graph = manager.new_node(host, None, None, sim_world);
                    manager.node_mut(graph).unit = 17;
                    manager.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.update(read), [Some(true), Some(false), Some(true)]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |manager, host, sim_world| {
                    let tile = manager.new_node(host, None, None, sim_world);
                    manager.node_mut(tile).unit = 17;
                    manager.paths.push_back(tile);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.update(read), [Some(false); 3]);
}

#[test]
fn synchronous_replies_leave_the_installed_queues_in_place() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    for (operation, expected) in [
        (PathCall::HasAutoPath { unit: None }, PathReply::Flag(false)),
        (PathCall::IsPathDone { unit: None }, PathReply::Flag(true)),
        (PathCall::PathGoal { unit: None }, PathReply::Goal(None)),
        (PathCall::SetRegionUpdates { on: true, now: true }, PathReply::Done),
        (PathCall::AddPending(Pending { unit: SavedUnitId::new(17), tile: (6, 2) }), PathReply::Done),
    ] {
        let result = owner.update(|sim_world| run_call(owner, |_| Some((operation, ())), sim_world)).unwrap();
        assert_eq!(result.reply, expected);
        assert!(result.running.is_none());
        assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
    }
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, _, sim_world| {
                    assert_eq!(m.pending, [Pending { unit: SavedUnitId::new(17), tile: (6, 2) }]);
                    assert!(m.updating_regions);
                    assert_eq!(m.next_region_time, 1);
                    call_then::<(), _>(
                        owner,
                        |_| panic!("busy manager should skip inputs"),
                        |_, reply| assert!(reply.is_none()),
                        sim_world,
                    );
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn initial_idle_cancellation_keeps_the_capture_and_reserves_the_warning_for_stale_handles() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (id, unit) = owner.update(|world| {
        let mut new = Box::new(crate::world::Unit::new(true));
        new.rts.unit_id = crate::units::store::EE_UNIT_ID_UNLISTED;
        world.units_mut().insert(new, false)
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let tile = m.new_node(host, None, None, sim_world);
                    m.node_mut(tile).unit = 17;
                    m.node_mut(tile).path_machine = Some(TileSearchId::fixture(90));
                    m.paths.push_back(tile);
                    let graph = m.new_node(host, None, None, sim_world);
                    m.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    let cancel = PathCall::CancelPaths { unit: Some(unit), auto_paths: true };
    let quiet = owner.update(|sim_world| run_call(owner, |_| Some((cancel, ())), sim_world)).unwrap();
    assert_eq!(quiet.reply, PathReply::Done);
    assert!(quiet.running.is_none());
    let recording = owner.inspect(|w| w.shared.recording.clone());
    let bytes = recorded_on("initial idle", recording, |_| {
        assert_eq!(owner.update(|sim_world| call(owner, cancel, sim_world)), PathReply::Done);
    });
    // PMRQ preserves the cancellation, both queues and zero removed entries.
    let mut words = vec![7, u32::MAX, 1, 0x2d2d_2d2d, 2];
    words.extend([0, 17, 0, 0, 0, u32::MAX, 0, 0, 0, 0, 0, 0]); // tile
    words.extend([1, u32::MAX, 0, 0, 0, u32::MAX, 0, 0, 0, 0, 0, 0]); // graph
    words.push(0);
    let payload = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(bytes, record_bytes(0x5152_4d50, &payload));
    owner.update(|world| {
        assert!(!world.reported_missing_path_unit);
        world.units_mut().remove(id);
    });
    assert_eq!(owner.update(|sim_world| call(owner, cancel, sim_world)), PathReply::Done);
    assert!(owner.inspect(|world| world.reported_missing_path_unit));
}

#[test]
fn wall_rebuild_scheduling_only_waits_for_observable_boundaries() {
    use crate::app::capture::tests::recorded_on;
    use crate::astar::{
        cm_capture::{Kind, Query},
        cm_unit::schedule_wall,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    let clock = |world: &crate::World| {
        let manager = world.path_manager.as_ref().unwrap().queues().unwrap();
        manager.updating_regions.then_some(manager.next_region_time)
    };
    let prepare = |world: &mut crate::World| Some((Query::in_world(world, Kind::UpdateWallUnit), Some(true)));
    let cell = install_for_test();
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| schedule_wall(&probe, prepare, sim_world));
    assert_eq!(clock(&cell.0.lock().unwrap()), Some(1));
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);

    let recording = cell.0.lock().unwrap().shared.recording.clone();
    let bytes = recorded_on("wall update", recording, |_| {
        (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| schedule_wall(&probe, prepare, sim_world))
    });
    assert_eq!(&bytes[..4], b"PMRQ");
    let next = 8 + u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(&bytes[next..next + 4], b"CNTQ");
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
}

#[test]
fn quiet_answer_uses_the_opening_edit_but_pending_delivery_precedes_the_consumer() {
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        edits: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            self.edits.fetch_add(1, Ordering::Relaxed);
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, _: Vec<crate::world::outputs::Output>, world: &mut crate::World) {
            let manager = world.path_manager.as_mut().unwrap().queues_mut().unwrap();
            assert!(!manager.updating_regions, "wall clock scheduled before output");
            manager.lcc = 17;
        }
    }
    let probe = Probe { store: WorldStore::default(), edits: AtomicUsize::new(0) };
    probe.store.update(install);
    let query = || {
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            call_then(
                &probe,
                |world| (PathCall::PathGoal { unit: None }, world.path_manager.as_ref().unwrap().queues().unwrap().lcc),
                |world, reply| {
                    let (PathReply::Goal(None), before) = reply.unwrap() else { panic!("unexpected path") };
                    (before, world.path_manager.as_ref().unwrap().queues().unwrap().lcc)
                },
                sim_world,
            )
        })
    };
    let original = probe.store.inspect(|world| world.path_manager.as_ref().unwrap().queues().unwrap().lcc);
    assert_eq!(query(), (original, original));
    assert_eq!(probe.edits.swap(0, Ordering::Relaxed), 1);
    probe.store.update(|world| world.request_replant(7));
    assert_eq!(query(), (original, 17));
    assert_eq!(probe.edits.load(Ordering::Relaxed), 2);

    use crate::astar::{
        cm_capture::{Kind, Query},
        cm_unit::schedule_wall,
    };
    probe.store.update(|world| world.request_replant(7));
    (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        schedule_wall(&probe, |world| Some((Query::in_world(world, Kind::UpdateWallUnit), Some(true))), sim_world)
    });
    assert!(probe.store.inspect(|world| world.path_manager.as_ref().unwrap().queues().unwrap().updating_regions));
}

struct QueueProbe {
    owner: Arc<TestOwner>,
    writes: std::sync::atomic::AtomicUsize,
}

impl GameWorld for QueueProbe {
    fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        self.writes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.owner.write(caller, edit);
    }
}

#[test]
fn detour_selects_terrain_in_the_machine_edit_and_refreshes_extent_with_the_walker() {
    use crate::astar::{path_search::Bounded, pm_host::PathUnits};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let mut host = test_services(owner);
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    // This owner rejects separate read calls.
    let mut bounded = PathServices { owner: &probe, recording: host.recording.clone() };
    assert_eq!((&probe as &dyn GameWorld).update(|sim_world| bounded.prepare_detour(sim_world)), map);
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
    assert_eq!(owner.update(|sim_world| host.path_position(UnitHandle::fixture(1), None, sim_world)).extent, 8);
    owner.update(|world| movement_grid(world, 4));
    assert_eq!(owner.update(|sim_world| host.path_position(UnitHandle::fixture(1), None, sim_world)).extent, 4);
}

#[test]
fn unbound_results_reset_the_machine_in_the_result_edit() {
    use crate::astar::path_search::{Bounded, BoundedBudget};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let mut host = test_services(owner);
    let machine = owner.update(|sim_world| host.prepare_bounded(map, sim_world)).unwrap();
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    let mut bounded = PathServices { owner: &probe, recording: host.recording.clone() };
    for kind in 0..3 {
        owner.update(|sim_world| host.bounded_window(map, [(1, 1), (2, 3)], BoundedBudget::Short(10), sim_world));
        probe.writes.store(0, Ordering::Relaxed);
        match kind {
            0 => assert_eq!(
                (&probe as &dyn GameWorld).update(|sim_world| bounded.short_result(machine, None, sim_world)).1,
                (2, 3)
            ),
            1 => assert!((&probe as &dyn GameWorld)
                .update(|sim_world| bounded.bounded_path(true, sim_world))
                .0
                .is_empty()),
            _ => assert_eq!(
                (&probe as &dyn GameWorld).update(|sim_world| bounded.finish_bounded(machine, sim_world)).1,
                (2, 3)
            ),
        }
        assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
        assert_eq!(owner.inspect(|world| crate::astar::path_search::tile_info_in(world, machine, false).max_revs), -1);
    }
}

#[test]
fn deferred_node_resolution_shares_graph_delivery_cancellation_and_release_edits() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, handle) = owner.update(|world| {
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        let (key, handle) = world.units_mut().insert(row, false);
        assert_eq!(world.units_mut().add_holder(key), Some(2));
        world.unit_ids.register(7, handle);
        assert!(world.unit_ids.unregister(7, handle));
        (key, handle)
    });
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    owner
        .update(|sim_world| {
            with_manager(
                &probe,
                |m, host, sim_world| {
                    let n = m.take_node();
                    m.node_mut(n).unit = 7;
                    probe.writes.store(0, Ordering::Relaxed);
                    // Even an absent graph must return the retained walker for resumption.
                    let (end, unit) = m.finish_graph(
                        host,
                        GraphSearchId::fixture(90),
                        GraphTarget { unit: None, request: None },
                        7,
                        sim_world,
                    );
                    assert!(matches!(end, MachineEnd::Release));
                    assert_eq!(unit, Some(handle));
                    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 0);

                    // The retained registry slot can differ from the current unit ID.
                    // Pin the active graph so cancellation does not retire its machine.
                    let graph = m.take_node();
                    m.node_mut(graph).unit = 17;
                    m.auto_paths.push_back(graph);
                    m.active.push((m.pool, graph));
                    m.cancel_node_auto_path(host, n, sim_world);
                    assert!(m.auto_paths.is_empty());
                    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 0);
                    m.active.pop();
                    m.node_mut(graph).unit = EE_PATH_NO_UNIT;
                    m.release_unit(host, n, sim_world);
                    assert_eq!(probe.writes.load(Ordering::Relaxed), 0);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(owner.inspect(|world| world.units().holders(key)), Some(1));
}

#[test]
fn empty_waypoint_refresh_and_collision_reset_share_the_queue_edit() {
    use crate::units::{cls_condition::WaypointCheck, waypoints::waypoint_step};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (key, unit) = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        u.complex.collision_state = 2;
        u.waypoints = Some(Box::default());
        world.units_mut().insert(u, false)
    });
    let probe = QueueProbe { owner: cell.clone(), writes: AtomicUsize::new(0) };
    assert!((&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| waypoint_step(
        &probe,
        unit,
        WaypointCheck::Empty,
        sim_world
    )));
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
    assert_eq!(owner.inspect(|world| world.units().get(key).unwrap().complex.collision_state), 0);

    // A busy manager supplies no answer. The original pending check
    // still needs to finish against the unit that survived the call.
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |_, _, sim_world| {
                    assert!(!waypoint_step(&probe, unit, WaypointCheck::Next, sim_world));
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn captured_queue_queries_finish_with_their_opening_world_borrow() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let unit = owner.update(|world| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 17;
        world.shared.recording.attach(std::io::sink(), &[]).unwrap();
        world.units_mut().insert(u, false).1
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, None, None, sim_world);
                    m.node_mut(n).unit = 17;
                    m.node_mut(n).tile = (9, 4);
                    m.paths.push_back(n);
                    let graph = m.new_node(host, None, None, sim_world);
                    m.auto_paths.push_back(graph);
                },
                sim_world,
            )
        })
        .unwrap();
    let probe = QueueProbe { owner: cell, writes: AtomicUsize::new(0) };
    for (call_kind, reply) in [
        (PathCall::PathGoal { unit: Some(unit) }, PathReply::Goal(Some((9, 4)))),
        (PathCall::IsPathDone { unit: Some(unit) }, PathReply::Flag(false)),
        (PathCall::HasAutoPath { unit: None }, PathReply::Flag(true)),
        (PathCall::HasAutoPath { unit: Some(unit) }, PathReply::Flag(false)),
        (PathCall::SetRegionUpdates { on: true, now: true }, PathReply::Done),
        (PathCall::AddPending(Pending { unit: SavedUnitId::new(17), tile: (6, 2) }), PathReply::Done),
    ] {
        assert_eq!(
            (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(&probe, call_kind, sim_world)),
            reply
        );
        assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
    }
    assert!(!probe.owner.0.lock().unwrap().reported_missing_path_unit);

    // Unit 17 has no player bucket. Discard its stale entry in the opening edit.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
            &probe,
            PathCall::RequestPendingPaths,
            sim_world
        )),
        PathReply::Done
    );
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);

    // With no saved walker left, both PMRQ snapshots fit in the opening edit.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| call(
            &probe,
            PathCall::RequestPendingPaths,
            sim_world
        )),
        PathReply::Done
    );
    assert_eq!(probe.writes.swap(0, Ordering::Relaxed), 1);
    // The arbitrary fixture callback still detaches and restores the manager.
    assert_eq!(
        (&probe as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| with_manager(
            &probe,
            |m, _, _sim_world| m.paths.len(),
            sim_world
        )),
        Some(1)
    );
    assert_eq!(probe.writes.load(Ordering::Relaxed), 1);
}

#[test]
fn stale_capture_does_not_release_a_reused_request_in_a_new_session() {
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    let request = request::new(owner, 4, 1, [1, 2], [2, 1], &[false; 17]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, Some(request), None, sim_world);
                    m.auto_paths.push_back(n);
                },
                sim_world,
            )
        })
        .unwrap();
    owner.inspect(|w| w.shared.recording.clone()).attach(std::io::sink(), &[]).unwrap();
    let result =
        owner.update(|sim_world| run_call(owner, |_| Some((PathCall::PathGoal { unit: None }, ())), sim_world));
    assert!(result.is_some());
    assert_eq!(request::references(owner, request), Some(3));
    owner.update(|world| {
        *world = crate::World::new();
        install(world);
    });
    let replacement = request::new(owner, 5, 1, [1, 2], [2, 1], &[false; 17]);
    assert_eq!(replacement, request);
    owner.update(|sim_world| retire_call(owner, result, |_, reply| assert!(reply.is_none()), sim_world));
    assert_eq!(request::references(owner, replacement), Some(1));
}

#[test]
fn opening_snapshot_retains_the_queue_until_the_writer_returns() {
    struct Probe {
        cell: Weak<TestOwner>,
        request: PathRequestId,
        counts: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::app::capture::WorldWriter for Probe {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            let _cell = self.cell.upgrade().unwrap();

            assert!(world.path_manager.as_ref().unwrap().queues().is_none());
            let refs = request::get_in(world, self.request).unwrap().references();
            self.counts.lock().unwrap().push(refs);
            Ok(bytes.len())
        }
    }
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let handle = request::new(owner, 4, 1, [1, 2], [2, 1], &[false; 17]);
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let n = m.new_node(host, Some(handle), None, sim_world);
                    m.auto_paths.push_back(n);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(request::references(owner, handle), Some(2));
    let counts = Arc::new(Mutex::new(Vec::new()));
    let recording = owner.inspect(|w| w.shared.recording.clone());
    recording.attach_in(Probe { cell: Arc::downgrade(&cell), request: handle, counts: counts.clone() }, &[]).unwrap();
    let (reply, before) = owner.update(|sim_world| {
        call_then(
            owner,
            |world| (PathCall::PathGoal { unit: None }, request::get_in(world, handle).unwrap().references()),
            |world, result| {
                assert_eq!(request::get_in(world, handle).unwrap().references(), 2);
                assert!(world.path_manager.as_ref().unwrap().queues().is_some());
                result.unwrap()
            },
            sim_world,
        )
    });
    assert!(matches!(reply, PathReply::Goal(None)));
    assert_eq!(before, 2);
    assert_eq!(*counts.lock().unwrap(), [3]);
    assert_eq!(request::references(owner, handle), Some(2));
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    m.auto_paths.clear();
                    m.free_nodes(host, sim_world);
                },
                sim_world,
            )
        })
        .unwrap();
    owner.update(|sim_world| request::dereference(owner, handle, sim_world));
    assert_eq!(request::references(owner, handle), None);
}

#[test]
fn order_edits_survive_absent_and_busy_queues() {
    let owner: &dyn GameWorld = &TestOwner::default();
    let goal = owner.update(|w| w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    let issue = |sim_world: &mut crate::World| {
        issue_order(
            owner,
            |w| {
                crate::units::goal_obj::goal_add_path_attempts_in(w, goal, 1);
                Some(PathCall::PathGoal { unit: None })
            },
            |w| assert!(w.goals().get(goal).unwrap().path_attempts > 0),
            sim_world,
        )
    };
    owner.update(|sim_world| issue(sim_world));
    owner.update(|w| {
        assert_eq!(w.goals().get(goal).unwrap().path_attempts, 1);
        install(w);
    });
    let queues = owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap();
    owner.update(|world| issue(world));
    assert!(owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap().queues.is_none());
    drop(queues);
    owner.update(|world| issue(world));
    assert_eq!(owner.inspect(|w| w.goals().get(goal).unwrap().path_attempts), 3);
}

#[test]
fn stationary_order_commits_edits_and_returns_the_queues_before_cleanup() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let goal = owner.update(|w| w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0));
    owner.update(|sim_world| {
        issue_order(
            owner,
            |world| {
                crate::units::goal_obj::goal_add_path_attempts_in(world, goal, 1);
                None
            },
            |world| {
                assert!(world.path_manager.as_ref().unwrap().queues().is_some());
                assert_eq!(world.goals().get(goal).unwrap().path_attempts, 1);
            },
            sim_world,
        )
    });
}

#[test]
fn bounded_searches_use_the_manager_session_recording() {
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let recording = owner.inspect(|world| world.shared.recording.clone());
    let unrelated = crate::World::new();
    let Prepared { host, queues } = owner.update(|sim_world| prepare_path(owner, |_, _, _| (), sim_world)).unwrap();
    assert!(std::sync::Arc::ptr_eq(&recording, &host.recording));
    assert!(!std::sync::Arc::ptr_eq(&unrelated.shared.recording, &host.recording));
    let (sample, busy) = owner.update(|sim_world| {
        prepare_path_with_input(
            owner,
            |world| world.shared.recording.clone(),
            |_, _, _, _| panic!("busy queues have no opening snapshot"),
            sim_world,
        )
    });
    assert!(Arc::ptr_eq(&sample, &host.recording));
    let busy = busy.unwrap();
    assert!(busy.queues.is_none());
    assert!(Arc::ptr_eq(&busy.host.recording, &host.recording));
    drop(queues);
    assert!(owner.update(|sim_world| with_manager(owner, |_, _, _sim_world| (), sim_world)).is_some());
}

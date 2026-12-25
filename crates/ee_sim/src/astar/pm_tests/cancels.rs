//! Searches cancelled and managers replaced while a search runs.

use super::*;

#[test]
fn unit_admission_charges_the_walker_only_after_pending_outputs() {
    let mut world = crate::World::new();
    let mut manager = PathManager::default();
    let mut walker = Box::new(crate::world::Unit::new(true));
    walker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    walker.rts.unit_id = 7;
    let (id, unit) = world.units_mut().insert(walker, false);
    let request = |from| PathCall::RequestUnitPath {
        unit: Some(unit),
        from,
        to: (3, 4),
        unlimited: false,
        revs: -1,
        graph: false,
        modifier: None,
        arg8: false,
    };
    assert!(manager.prepare_call(&mut world, request((-10000, 1))).is_none());
    world.request_replant(7);
    assert!(matches!(manager.prepare_call(&mut world, request((1, 2))), Some(CallPlan::Callbacks(_))));
    assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 0);
    assert!(world.take_outputs().is_some());
    let Some(CallPlan::Unit { input, pending_remaining: None, .. }) = manager.prepare_call(&mut world, request((1, 2)))
    else {
        panic!("expected a prepared walker")
    };
    assert_eq!((input.unit, input.from, input.raw_to), (Some(unit), (1, 2), (3, 4)));
    assert_eq!(world.units().get(id).unwrap().complex.num_path_requests, 1);
}

#[test]
fn nested_manager_calls_restore_the_queues_on_unwind() {
    let owner = install_for_test();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, host, sim_world| {
                    m.lcc = 7;
                    m.during_callback(
                        host,
                        |_, sim_world| {
                            with_manager(
                                owner.as_ref(),
                                |inner, _, _sim_world| {
                                    assert_eq!(inner.lcc, 7);
                                    inner.lcc = 13;
                                    panic!("host unwound");
                                },
                                sim_world,
                            );
                        },
                        sim_world,
                    );
                },
                sim_world,
            )
        });
    }));
    assert!(result.is_err());
    owner.0.clear_poison();
    assert_eq!(
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| with_manager(
            owner.as_ref(),
            |m, _, _sim_world| m.lcc,
            sim_world
        )),
        Some(13)
    );
}

#[test]
fn cancelling_the_running_search_leaves_the_next_unit_queued() {
    let owner = install_for_test();
    for graph in [false, true] {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |m, _, sim_world| {
                        let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
                        for id in [7, 8] {
                            m.request_unit_path(
                                &mut host,
                                unit(id),
                                (0, 0),
                                (3, 4),
                                true,
                                -1,
                                graph,
                                None,
                                false,
                                sim_world,
                            );
                        }
                        let before = m.queued();
                        assert_eq!(before.len(), 2);
                        let (run, release) = if graph {
                            (Event::GraphRun, Event::GraphRelease)
                        } else {
                            (Event::TileRun, Event::TileRelease)
                        };
                        host.cancel_on = Some((run, unit(7)));
                        host.update(m, sim_world);
                        assert!(host.cancel_on.is_none());
                        assert_eq!(m.queued(), [before[1]]);
                        assert_eq!(host.count(release), 1);
                        assert_eq!(host.refs[&handle(7)], 0);
                        assert_eq!(host.refs[&handle(8)], 1);
                        m.reset(&mut host, sim_world);
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn panicking_machine_unpins_the_node_before_the_next_pass() {
    let owner = install_for_test();
    let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
    let id = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    m.request_unit_path(&mut host, unit(7), (0, 0), (3, 4), true, -1, false, None, false, sim_world);
                    m.queued()[0].machine
                },
                sim_world,
            )
        })
        .flatten()
        .unwrap();
    // A missing machine makes the fake host panic in the detached run.
    let machine = host.machines.remove(&id).unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| with_manager(owner.as_ref(), |m, _, sim_world| host.update(m, sim_world), sim_world))
    }));
    assert!(result.is_err());
    owner.0.clear_poison();
    host.machines.insert(id, machine);
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    assert!(m.active.is_empty());
                    assert_eq!(m.queued()[0].passes, 1);
                    host.update(m, sim_world);
                    assert_eq!(m.queued()[0].passes, 2);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn reset_during_the_first_tile_run_does_not_queue_a_reused_node_twice() {
    for reinstall in [false, true] {
        let owner = install_for_test();
        let mut host = Fake { owner: owner.clone(), reset_on: Some((Event::TileRun, reinstall)), ..Fake::new(3, 1) };
        let result = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |manager, _, sim_world| {
                    manager.request_unit_path(
                        &mut host,
                        unit(7),
                        (0, 0),
                        (3, 4),
                        true,
                        -1,
                        false,
                        None,
                        false,
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(result.is_none(), reinstall);
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |manager, _, _sim_world| {
                        assert_eq!(manager.paths.len(), 1);
                        let replacement = manager.node(manager.paths[0]);
                        assert_eq!(replacement.tile, (5, 6));
                        assert!(!host.machines[&replacement.search(Queue::Tile).unwrap()].deleted);
                        assert_eq!(host.machines[&SearchId::Tile(TileSearchId::fixture(0x101))].deleted, !reinstall);
                        assert_eq!(host.refs[&handle(7)], 1);
                        assert!(manager.free.is_empty() && manager.spare_paths.is_empty());
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn reset_during_expansion_does_not_apply_or_release_the_replacement() {
    for trigger in [Event::TileRun, Event::GraphRun, Event::ApplyGraph, Event::TileRelease, Event::GraphRelease] {
        let owner = install_for_test();
        (owner.as_ref() as &dyn GameWorld)
            .update(|sim_world| {
                with_manager(
                    owner.as_ref(),
                    |m, _, sim_world| {
                        let mut host = Fake { owner: owner.clone(), ..Fake::new(2, 1) };
                        let graph = matches!(trigger, Event::GraphRun | Event::GraphRelease | Event::ApplyGraph);
                        m.request_unit_path(
                            &mut host,
                            unit(7),
                            (0, 0),
                            (3, 4),
                            true,
                            -1,
                            graph,
                            None,
                            false,
                            sim_world,
                        );
                        let old = m.queued()[0].machine.unwrap();
                        host.reset_on = Some((trigger, false));
                        host.update(m, sim_world);
                        assert!(host.reset_on.is_none(), "{trigger:?}");
                        assert!(m.active.is_empty());
                        assert_eq!(m.queued().len(), 1);
                        let new = m.queued()[0].machine.unwrap();
                        assert_ne!(new, old);
                        assert!(host.machines[&old].deleted);
                        assert!(!host.machines[&new].deleted);
                        assert_eq!(m.node(0).passes, 1);
                        assert_eq!(m.node(0).tile, (5, 6));
                        assert_eq!(host.refs[&handle(7)], 1);
                        assert!(m.free.is_empty() && m.spare_paths.is_empty() && m.spare_graphs.is_empty());
                        m.reset(&mut host, sim_world);
                        assert_eq!(host.refs[&handle(7)], 0);
                    },
                    sim_world,
                )
            })
            .unwrap();
    }
}

#[test]
fn reinstall_during_graph_run_abandons_old_handle_even_when_reused() {
    let owner = install_for_test();
    let mut host = Fake { owner: owner.clone(), ..Fake::new(2, 1) };
    let mut old = None;
    let result = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        with_manager(
            owner.as_ref(),
            |m, _, sim_world| {
                m.request_unit_path(&mut host, unit(7), (0, 0), (3, 4), true, -1, true, None, false, sim_world);
                old = m.queued()[0].machine;
                host.reset_on = Some((Event::GraphRun, true));
                host.update(m, sim_world);
                assert!(m.retired());
                assert!(m.active.is_empty());
            },
            sim_world,
        )
    });
    assert!(result.is_none());
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, _sim_world| {
                    assert!(!m.retired());
                    assert_eq!(m.queued()[0].machine, old);
                    assert_eq!(m.node(0).passes, 1);
                    assert_eq!(host.count(Event::ApplyGraph), 0);
                    assert_eq!(host.count(Event::GraphRelease), 0);
                    assert!(!host.machines[&old.unwrap()].deleted);
                    assert_eq!(host.refs[&handle(7)], 1);
                },
                sim_world,
            )
        })
        .unwrap();
}

#[test]
fn cancellation_during_release_does_not_free_a_machine_twice() {
    let owner = install_for_test();
    (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| {
            with_manager(
                owner.as_ref(),
                |m, _, sim_world| {
                    let mut host = Fake { owner: owner.clone(), ..Fake::new(3, 32) };
                    for id in [7, 8] {
                        m.request_unit_path(
                            &mut host,
                            unit(id),
                            (0, 0),
                            (3, 4),
                            true,
                            -1,
                            false,
                            None,
                            false,
                            sim_world,
                        );
                    }
                    let before = m.queued();
                    host.cancel_on = Some((Event::TileRelease, unit(7)));
                    m.cancel_paths(&mut host, unit(7), false, sim_world);
                    assert_eq!(host.count(Event::TileRelease), 1);
                    assert_eq!(m.queued(), [before[1]]);
                    assert_eq!(m.spare_paths.len(), 1);
                    assert_eq!(m.free.len(), 1);
                },
                sim_world,
            )
        })
        .unwrap();
}

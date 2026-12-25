//! The regions' updates.

use super::*;

/// The region updates: scheduled now or after the delay, rebuilt when due.
#[test]
fn region_updates() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 1);
    let mut m = PathManager::default();
    m.set_region_updates(PathClock { time: 500, ..Default::default() }, true, true);
    assert!(m.updating_regions);
    assert_eq!(m.next_region_time, 501);
    host.time = 501;
    host.update(&mut m, sim_world);
    // the fake's rebuild answers 0: not done, again in 0.1 s
    assert!(m.updating_regions);
    assert_eq!(m.next_region_time, 601);
}

#[test]
fn region_checks_reuse_opening_time_only_until_tile_callbacks_run() {
    let sim_world = &mut crate::World::new();
    let mut host = Fake::new(3, 32);
    let mut manager = PathManager::default();
    manager.set_region_updates(PathClock { time: 500, ..Default::default() }, true, true);
    host.time = 501;
    host.update_at(&mut manager, 500, sim_world);
    assert_eq!(manager.next_region_time, 501);

    manager.request_unit_path(&mut host, unit(7), (1, 2), (5, 6), true, -1, false, None, false, sim_world);
    assert!(!manager.paths.is_empty());
    host.update_at(&mut manager, 500, sim_world);
    assert_eq!(manager.next_region_time, 601);
}

#[test]
fn borrowed_pruning_preserves_loading_regions_and_skips_missing_units() {
    use crate::astar::pm_record::TileKey;
    let world = crate::World::new();
    let mut manager = PathManager::default();
    manager.record.regions.entry(17).or_default().insert(TileKey::new(1, 4), 8);
    manager.set_region_updates(PathClock { time: 50, ..Default::default() }, true, true);
    let loading = PathClock { time: 50, loading: true, ..Default::default() };
    assert!(Resume::Prune { history: false, regions: true }.read(&world, &mut manager, loading).is_none());
    assert_eq!(manager.record.regions.len(), 1);
    let prune = Resume::Prune { history: false, regions: true };
    assert!(prune.read(&world, &mut manager, PathClock::read(&world)).is_none());
    assert!(manager.record.regions.is_empty());
    let resumed = Resume::AfterStranded(vec![17].into_iter());
    let clock = PathClock { time: 51, ..Default::default() };
    assert!(matches!(resumed.read(&world, &mut manager, clock), Some(Work::Rebuild(51))));
}

#[test]
fn stranded_report_uses_the_controller_installed_after_cancellation() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut w = crate::World::new();
    let player = crate::ids::PlayerId::new(1).unwrap();
    let mut ai = Box::new(crate::world::Player::new_computer());
    ai.kind.kind = EeUnitsPlayerKindTag::Computer;
    ai.computer_mut().unwrap().fields.lists = Some(Box::default());
    w.set_player(player, ai);
    let mut obj = Box::new(crate::world::Unit::new(true));
    obj.rts.unit_id = 56;
    let (id, unit) = w.units_mut().insert(obj, false);
    install(&mut w);
    let running = w.path_manager.as_mut().unwrap().reserve().unwrap();
    let mut pending = None;
    let report = PathMutation::Schedule(PathBatch {
        report: Some(unit),
        schedule: PathSchedule {
            running: &running,
            work: &mut pending,
            scope: None,
            resume: Some(Resume::AfterStranded(vec![76].into_iter())),
        },
    });
    w.units_mut().get_mut(id).unwrap().rts.player = Some(player);
    assert!(report.advance(&mut w).is_none());
    assert_eq!(w.units().holders(id), Some(2));
    assert_eq!(w.player(player).unwrap().computer().unwrap().fields.lists().kill, [56]);
    assert!(pending.is_none());
}

#[test]
fn region_prune_reports_in_order_then_publishes_for_reentrant_repair() {
    use crate::astar::pm_record::TileKey;
    use crate::ids::{PlayerId, SavedUnitId};
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let fixture = install_for_test();
    let owner: &dyn GameWorld = fixture.as_ref();
    let player = PlayerId::new(1).unwrap();
    let ids = [17, 23].map(|n| SavedUnitId::from_parts(player, n).raw());
    let keys = owner.update(|world| {
        world.install_map(Box::new(crate::world::Map::new(1.)));
        let mut ai = Box::new(crate::world::Player::new_computer());
        ai.kind.kind = EeUnitsPlayerKindTag::Computer;
        ai.computer_mut().unwrap().fields.lists = Some(Box::default());
        let keys = ids.map(|id| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.player = Some(player);
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.rts.unit_id = id;
            let (key, handle) = world.units_mut().insert(u, false);
            let bucket = &mut ai.buckets[id as usize & 127];
            bucket.first = Some(handle);
            bucket.count = 1;
            key
        });
        world.set_player(player, ai);
        assert_eq!(crate::astar::pm_host::saved_unit(world, SavedUnitId::new(ids[0])), None);
        world.set_standalone_rate(2, 1.);
        keys
    });
    let mut tick = owner.update(|sim_world| PathUpdate::begin(owner, sim_world)).unwrap();

    // A queued machine can release or reassign this unit on cancellation.
    // The same scheduling logic must pause before notifying its controller.
    owner
        .update(|world| {
            tick.running.edit(world, |_, manager| {
                let path_machine = Some(TileSearchId::fixture(90));
                manager.nodes.push(Node { unit: ids[0], path_machine, ..Default::default() });
                manager.paths.push_back(0);
            })
        })
        .unwrap();
    let mut pending = None;
    let edit = PathMutation::Schedule(PathBatch {
        schedule: PathSchedule {
            running: &tick.running,
            work: &mut pending,
            scope: None,
            resume: Some(Resume::AfterStranded(vec![ids[0] as i32].into_iter())),
        },
        report: None,
    });
    owner.update(|world| {
        assert!(edit.advance(world).is_none());
        assert_eq!(world.units().holders(keys[0]), Some(1));
    });
    assert!(matches!(pending, Some(Work::Stranded { .. })));
    owner
        .update(|world| {
            tick.running.edit(world, |_, manager| {
                manager.paths.clear();
                manager.nodes.clear();
                manager.updating_regions = true;
                manager.next_region_time = 0;
                for id in ids {
                    manager.record.regions.entry(id as i32).or_default().insert(TileKey::new(1, 4), 8);
                }
            })
        })
        .unwrap();
    // A queue with no entries left after its search normally resumes here.
    // Both notices and the first repair must fit in this one World borrow.
    tick.work = Some(Work::Tiles(0, QueuePass::default()));
    let Some(batch) = owner.update(|sim_world| tick.run(sim_world)) else { panic!("pruning due") };
    let output = owner.update(|world| {
        let output = batch.advance(world).expect("repair started without another phase");
        assert_eq!(world.player(player).unwrap().computer().unwrap().fields.lists().kill, [ids[1], ids[0]]);
        for key in keys {
            assert_eq!(world.units().holders(key), Some(2));
        }
        output
    });
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |nested, _, _sim_world| {
                    assert!(nested.record.regions.is_empty());
                    assert!(nested.updating_regions);
                    nested.next_region_time = 88;
                },
                sim_world,
            )
        })
        .expect("published while the writer can reenter");
    let finish = output.commit().expect("finish after the final sector output");
    assert!(owner.update(|world| finish.advance(world)).is_none());
    assert!(owner.update(|sim_world| tick.run(sim_world)).is_none());
    drop(tick);
    assert_eq!(
        owner.update(|sim_world| with_manager(
            owner,
            |m, _, _sim_world| (m.next_region_time, m.updating_regions),
            sim_world
        )),
        Some((88, false))
    );
}

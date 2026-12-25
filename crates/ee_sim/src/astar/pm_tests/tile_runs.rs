//! The first run of a short search, with and without a capture.

use super::*;

pub(super) fn movement_grid(world: &mut crate::World, size: usize) -> Option<MapHandle> {
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = size as _;
    map.rts.u19561c = 8;
    map.reserve_tiles(size * size);
    map.reset_grid(size * size);
    for x in 0..size {
        for y in 0..size {
            let (id, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(id));
        }
    }
    Some(world.install_map(map))
}

#[test]
fn short_search_keeps_pmsp_before_asrn_and_abandons_a_replacement() {
    use crate::astar::path_search::{tile_info_in, PathSearch, ShortPath};
    use crate::astar::search_note::TAG_TILE_RUN;
    const PMSP: u32 = 0x5053_4d50;
    struct Writer {
        owner: Weak<TestOwner>,
        replace_at: Option<u32>,
        tags: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::app::capture::WorldWriter for Writer {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            let tag = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            self.tags.lock().unwrap().push(tag);
            let _owner = self.owner.upgrade().unwrap();

            assert!(world.path_manager.as_ref().unwrap().queues().is_some());
            assert_eq!(
                tile_info_in(world, TileSearchId::fixture(1), false).machine_type == MachineType::NO_WALKER,
                tag == TAG_TILE_RUN
            );
            if self.replace_at == Some(tag) {
                world.path_manager = None;
                install(world);
                world.tile_searches = Default::default();
                assert_eq!(
                    world.tile_searches.insert(PathSearch::new(true, MachineType::new(77), None)),
                    TileSearchId::fixture(1)
                );
            }
            Ok(bytes.len())
        }
    }
    let mut quiet = None;
    for (capture, replace_at) in [(false, None), (true, None), (true, Some(PMSP)), (true, Some(TAG_TILE_RUN))] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        // A prior map reset advances the pool epoch. The writer must
        // still return the same result unless it replaces this manager.
        owner
            .update(|sim_world| {
                with_manager(owner, |manager, host, sim_world| manager.reset(host, sim_world), sim_world)
            })
            .unwrap();
        let tags = Arc::new(Mutex::new(Vec::new()));
        if capture {
            let recording = owner.inspect(|world| world.shared.recording.clone());
            recording.attach_in(Writer { owner: Arc::downgrade(&cell), replace_at, tags: tags.clone() }, &[]).unwrap();
        }
        let request = ShortPath {
            unit: None,
            spec: TileSpec { map, kind: MachineType::LAND },
            tiles: [(1, 3), (6, 3)],
            queued: 0,
        };
        let result = owner
            .update(|sim_world| {
                with_manager(owner, |m, host, sim_world| m.launch_short(host, request, sim_world), sim_world)
            })
            .flatten();
        let info = owner.inspect(|world| tile_info_in(world, TileSearchId::fixture(1), true));
        if capture {
            let expected = if replace_at == Some(PMSP) { vec![PMSP] } else { vec![PMSP, TAG_TILE_RUN] };
            assert_eq!(*tags.lock().unwrap(), expected);
        }
        if replace_at.is_some() {
            assert_eq!(result, None);
            assert_eq!(info.machine_type, MachineType::new(77));
        } else if capture {
            assert_eq!(quiet, Some((result, info)));
        } else {
            assert!(result.is_some());
            quiet = Some((result, info));
        }
    }
}

#[test]
fn captured_short_search_in_a_reset_pool_continues_with_a_full_route() {
    use crate::astar::search_note::TAG_TILE_RUN;
    #[derive(Clone, Default)]
    struct Runs(Arc<Mutex<Vec<i32>>>);
    impl std::io::Write for Runs {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if u32::from_le_bytes(bytes[..4].try_into().unwrap()) == TAG_TILE_RUN {
                self.0.lock().unwrap().push(i32::from_le_bytes(bytes[8..12].try_into().unwrap()));
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let owner: &dyn GameWorld = &TestOwner::default();
    let (unit, recording) = owner.update(|world| {
        movement_grid(world, 32);
        world.set_standalone_rate(2, 1.);
        let mut terrain = crate::astar::cm::EeAStarCmRecord::new();
        terrain.width = 32;
        terrain.height = 32;
        terrain.continent_ids = Some(vec![1; 32 * 32].into());
        install_standalone(world, terrain);
        let class = crate::ids::ClassId::new(1);
        let mut land = crate::world::UnitClass::new();
        land.fields.terrain_types[0] = true;
        world.unit_classes_mut().insert(class, land);
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.rts.unit_id = 17;
        row.unit.unit_class = Some(class);
        let (_, unit) = world.units_mut().insert(row, false);
        world.unit_ids.register(17, unit);
        (unit, world.shared.recording.clone())
    });
    let runs = Runs::default();
    recording.attach(runs.clone(), &[]).unwrap();
    owner
        .update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    m.reset(host, sim_world);
                    assert_ne!(m.pool, 0);
                    // The short budget cannot span the route. Publishing its capture
                    // must not make this already-reset pool appear newly retired.
                    m.request_unit_path(host, Some(unit), (3, 6), (26, 29), false, -1, false, None, false, sim_world);
                },
                sim_world,
            )
        })
        .unwrap();
    assert_eq!(*runs.0.lock().unwrap(), [4, 1]);
}

#[test]
fn short_reset_drops_only_the_old_walker_and_preserves_a_nested_bounded_slot() {
    use crate::astar::path_search::{bounded_handle, tile_info_in, Bounded, ShortPath};
    use crate::astar::search_note::TAG_TILE_RUN;
    struct Reset {
        owner: Weak<TestOwner>,
        tag: u32,
    }
    impl crate::app::capture::WorldWriter for Reset {
        fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
            if self.tag == u32::from_le_bytes(bytes[..4].try_into().unwrap()) {
                let owner = self.owner.upgrade().unwrap();
                with_manager(
                    owner.as_ref(),
                    |m, host, sim_world| {
                        m.reset(host, sim_world);
                        assert_eq!(
                            host.prepare_bounded(Some(MapHandle::fixture(19)), sim_world),
                            Some(TileSearchId::fixture(2))
                        );
                    },
                    world,
                )
                .unwrap();
            }
            Ok(bytes.len())
        }
    }

    for tag in [0x5053_4d50, TAG_TILE_RUN] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let (map, id, unit, recording) = owner.update(|world| {
            let map = movement_map(world);
            let mut row = Box::new(crate::world::Unit::new(true));
            row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            let (id, unit) = world.units_mut().insert(row, false);
            (map, id, unit, world.shared.recording.clone())
        });
        recording.attach_in(Reset { owner: Arc::downgrade(&cell), tag }, &[]).unwrap();
        let request = ShortPath {
            unit: Some(unit),
            spec: TileSpec { map, kind: MachineType::LAND },
            tiles: [(1, 3), (6, 3)],
            queued: 0,
        };
        assert_eq!(
            owner.update(|sim_world| with_manager(
                owner,
                |m, host, sim_world| m.launch_short(host, request, sim_world),
                sim_world
            )),
            Some(None)
        );
        assert_eq!(bounded_handle(owner), Some(TileSearchId::fixture(2)));
        owner.inspect(|world| {
            assert_eq!(tile_info_in(world, TileSearchId::fixture(1), false).machine_type, MachineType::NO_WALKER);
            assert_eq!(tile_info_in(world, TileSearchId::fixture(2), false).machine_type, MachineType::BOUNDED);
            assert_eq!(world.units().holders(id), Some(1));
        });
    }
}

#[test]
fn quiet_short_search_releases_the_walker_and_the_implicit_node_after_delivery() {
    use crate::astar::path_search::{ShortPath, ShortStep};
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let (map, id, unit) = owner.update(|world| {
        let map = movement_map(world);
        let mut row = Box::new(crate::world::Unit::new(true));
        row.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        row.complex.is_path_done = false;
        let (id, unit) = world.units_mut().insert(row, false);
        (map, id, unit)
    });
    let request = ShortPath {
        unit: Some(unit),
        spec: TileSpec { map, kind: MachineType::LAND },
        tiles: [(1, 3), (6, 3)],
        queued: 0,
    };
    let step = owner.update(|world| request.start(world)).continue_value().unwrap();
    assert!(matches!(step, ShortStep::Deliver(_, _)));
    assert_eq!(owner.inspect(|world| world.units().holders(id)), Some(3));
    let mut services = test_services(owner);
    assert!(owner
        .update(|sim_world| super::super::super::pm_bounded::try_short_path(
            &mut services,
            request,
            step,
            None,
            sim_world
        ))
        .is_some());
    owner.inspect(|world| {
        assert_eq!(world.units().holders(id), Some(1));
        assert!(world.units().get(id).unwrap().complex.is_path_done);
    });
}

struct TileWriter {
    owner: Weak<TestOwner>,
    replace: bool,
}

impl crate::app::capture::WorldWriter for TileWriter {
    fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> std::io::Result<usize> {
        use crate::astar::path_search::{tile_info_in, PathSearch};
        use crate::astar::search_note::TAG_TILE_RUN;
        assert_eq!(u32::from_le_bytes(bytes[..4].try_into().unwrap()), TAG_TILE_RUN);
        let _owner = self.owner.upgrade().unwrap();

        assert!(world.path_manager.as_ref().unwrap().queues().is_some());
        assert_eq!(tile_info_in(world, TileSearchId::fixture(1), false).machine_type, MachineType::NO_WALKER);
        if self.replace {
            world.path_manager = None;
            install(world);
            world.tile_searches = Default::default();
            assert_eq!(
                world.tile_searches.insert(PathSearch::new(false, MachineType::new(77), None)),
                TileSearchId::fixture(1)
            );
        }
        Ok(bytes.len())
    }
}

#[test]
fn bounded_queries_select_the_map_once_and_run_outside_the_opening_edit() {
    let sim_world = &mut crate::World::new();
    let cell = install_for_test();
    let owner: &dyn GameWorld = cell.as_ref();
    let map = owner.update(movement_map);
    let tiles = [(1, 3), (6, 3)];
    let (input, result) = owner.update(|sim_world| {
        crate::astar::pm_capture::bounded(
            owner,
            crate::astar::pm_capture::EntryPoint::FindBoundedPath,
            None,
            tiles,
            |world| (map, world.map().unwrap().key()),
            |_, _| panic!("no capture installed"),
            |_, _, capture, _sim_world| {
                assert!(capture.is_none());
                assert_eq!(_sim_world.map().unwrap().key(), map);
            },
            sim_world,
        )
    });
    assert_eq!((input, result), (map, Some(())));

    // Still return the caller's data when the manager is missing. An
    // unowned map must never be resolved on this path.
    let result = crate::astar::pm_capture::bounded(
        &TestOwner::default(),
        crate::astar::pm_capture::EntryPoint::FindBoundedPath,
        None,
        tiles,
        |_| (map, 29),
        |_, _| unreachable!(),
        |_, _, _, _sim_world| unreachable!(),
        sim_world,
    );
    assert_eq!(result, (29, None::<()>));
}

#[test]
fn bounded_readers_skip_a_replacement_after_asrn() {
    use crate::astar::{path_search::tile_info_in, pm_bounded};
    for with_margin in [true, false] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        let recording = owner.inspect(|world| world.shared.recording.clone());
        recording.attach_in(TileWriter { owner: Arc::downgrade(&cell), replace: true }, &[]).unwrap();
        let mut host = test_services(owner);
        let search = crate::astar::pm_entry::WindowSearch {
            unit: None,
            from: (1, 3),
            to: (6, 3),
            window: Default::default(),
            kind: MachineType::LAND,
            revs: 6,
            modifier: None,
            visited: false,
        };
        let route = owner.inspect(|world| pm_bounded::BoundedRoute::read(world, map, [search.from, search.to]));
        if with_margin {
            let result = owner.update(|sim_world| {
                pm_bounded::find_bounded_path(&mut host, None, route, MachineType::LAND, 6, sim_world)
            });
            assert_eq!(result, (false, Vec::new()));
        } else {
            let (path, seen) = owner.update(|sim_world| pm_bounded::find_path(&mut host, route, search, sim_world));
            assert!(seen.is_empty());
            assert!(path.is_empty());
        }
        assert_eq!(
            owner.inspect(|world| tile_info_in(world, TileSearchId::fixture(1), false).machine_type),
            MachineType::new(77)
        );
    }
}

#[test]
fn first_tile_run_matches_capture_and_keeps_a_replacement_machine() {
    use crate::astar::path_search::{tile_info_in, TileMachines};
    let mut quiet = None;
    for (capture, replace) in [(false, false), (true, false), (true, true)] {
        let cell = install_for_test();
        let owner: &dyn GameWorld = cell.as_ref();
        let map = owner.update(movement_map);
        if capture {
            let recording = owner.inspect(|w| w.shared.recording.clone());
            recording.attach_in(TileWriter { owner: Arc::downgrade(&cell), replace }, &[]).unwrap();
        }
        let result = owner.update(|sim_world| {
            with_manager(
                owner,
                |m, host, sim_world| {
                    let machine = host.new_tile(TileSpec { map, kind: MachineType::LAND }, sim_world);
                    let args = TileStart { unit: None, tiles: [(1, 3), (6, 3)], limit: 1, max_revs: Some(-1) };
                    m.launch_tile(host, machine, args, sim_world)
                },
                sim_world,
            )
        });
        assert_eq!(result.is_none(), replace);
        let info = owner.inspect(|w| tile_info_in(w, TileSearchId::fixture(1), true));
        if replace {
            assert_eq!(info.machine_type, MachineType::new(77));
        } else if capture {
            assert_eq!(quiet, Some((result, info)));
        } else {
            quiet = Some((result, info));
        }
    }
}

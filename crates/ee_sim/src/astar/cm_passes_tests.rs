use super::*;

#[test]
fn live_grid_edits_borrow_the_current_pass_and_preserve_other_worlds() {
    use crate::astar::area_goals::AreaView;
    use crate::astar::world_view::{continent_checksum, install_manager};
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    install_manager(&mut a).checksum = 13;
    install_manager(&mut b).checksum = 19;
    let snapshot = a.continent_record.clone().unwrap();
    Grid::Live
        .edit(&mut a, |world, cm| {
            let record = cm.rec_mut();
            record.checksum = 31;
            record.width = 1;
            record.height = 1;
            record.tile_values = Some(vec![47].into());
            let mut view = EeAStarWorldView::default();
            assert_eq!(view.bind_grid(world, cm.rec()).tile_value(0, 0), 47);
        })
        .unwrap();
    assert_eq!(snapshot.checksum, 13);
    assert_eq!((continent_checksum(&a), continent_checksum(&b)), (31, 19));
    let held = Arc::downgrade(a.continent_record.as_ref().unwrap());
    a.clear();
    assert!(held.upgrade().is_none());
    assert_eq!((continent_checksum(&a), continent_checksum(&b)), (0, 19));
}

#[test]
fn failed_live_pass_returns_the_edited_grid_before_unwinding() {
    let mut world = crate::World::new();
    crate::astar::world_view::install_manager(&mut world);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Grid::Live.edit(&mut world, |_, cm| {
            cm.rec_mut().checksum = 43;
            panic!("stop the pass");
        })
    }));
    assert!(result.is_err());
    assert_eq!(crate::astar::world_view::continent_checksum(&world), 43);
}

#[test]
fn installed_herd_serial_survives_removal_and_reallocation() {
    let mut world = crate::World::new();
    world.set_standalone_rate(2, 1.);
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    world.install_map(map);
    let mut grid = EeAStarCmRecord::new();
    grid.width = 2;
    grid.height = 2;
    grid.last_serial = 17;
    let snapshot = crate::astar::pm::install_standalone(&mut world, grid);
    let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    register_player_area(&mut world, herd.into());
    assert_eq!(objects::restore_serial(&mut world, herd, None), Some(18));
    assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(18), Some(herd.into()));
    unregister_player_area(&mut world, herd.into());
    assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(18), None);

    let (_, next) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    register_player_area(&mut world, next.into());
    assert_eq!(crate::units::rec::order_terrain(&world).unwrap().tables().area(19), Some(next.into()));
    assert_eq!(snapshot.last_serial, 17);
    assert_eq!(snapshot.tables().area(18), None);
}

#[test]
fn kind_scan_releases_the_world_for_each_query_and_resumes_in_tile_order() {
    use crate::world::game_hooks::TestOwner;
    use std::sync::{Arc, Mutex, Weak};
    struct Probe {
        owner: Weak<TestOwner>,
        tiles: Arc<Mutex<Vec<(i32, i32)>>>,
    }
    impl std::io::Write for Probe {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let owner = self.owner.upgrade().unwrap();
            assert!(owner.0.try_lock().is_ok(), "CNTQ writer must be able to access the world");
            let word = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            assert_eq!(word(0) as u32, crate::astar::cm_capture::CNTQ);
            assert_eq!(word(8), crate::astar::cm_capture::Kind::PathAreaAt as i32);
            self.tiles.lock().unwrap().push((word(12), word(16)));
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.rts.u19561c = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for x in 0..2 {
        for y in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    let published = Some(world.install_map(map));
    let recording = world.shared.recording.clone();
    let owner = Arc::new(TestOwner(Mutex::new(world)));
    let tiles = Arc::new(Mutex::new(Vec::new()));
    recording.attach(Probe { owner: Arc::downgrade(&owner), tiles: tiles.clone() }, &[]).unwrap();
    let mut record = EeAStarCmRecord::new();
    record.width = 2;
    record.height = 2;
    record.tables_mut().recording = Some(recording.clone());
    let pass = Pass {
        recording,
        handle: published,
        published,
        size: 2,
        region: 0,
        keep_continent_ids: false,
        edges: Default::default(),
        step: 1.,
    };
    let mut scan = KindScan::new(&pass, PathRegion::LandMass);
    let mut cm = Cm(Arc::new(record));
    while let Some(capture) = RegionOwner(owner.as_ref()).0.update(|world| scan.advance(world, &mut cm, &pass)) {
        scan.commit(capture);
    }
    assert_eq!(*tiles.lock().unwrap(), [(1, 1), (1, 0), (0, 1), (0, 0)]);
}

#[test]
fn a_region_job_runs_all_four_classifications_before_numbering_and_cleanup() {
    let mut world = crate::World::new();
    let mut record = EeAStarCmRecord::new();
    record.clearing = true;
    record.checksum = 13;
    record.set_grid(EeAStarCmGrid::TileValues, Some(4));
    record.set_grid(EeAStarCmGrid::ContinentIds, Some(4));
    record.set_grid(EeAStarCmGrid::SubSectorIds, Some(4));
    record.next_water_body = -1;
    record.next_land_mass = -1;
    record.next_space_region = -1;
    record.next_surface_region = -1;
    let pass = Pass {
        recording: world.shared.recording.clone(),
        handle: None,
        published: None,
        size: 2,
        region: 0,
        keep_continent_ids: true,
        edges: Default::default(),
        step: 1.,
    };
    let scan = KindScan::new(&pass, PathRegion::WaterBody);
    let mut job = RegionJob { pass: Some(pass), scenario: Default::default(), stage: Stage::Kind(Box::new(scan)) };
    let mut cm = Cm(Arc::new(record));
    let event = job.advance_in(&mut world, &mut cm).unwrap();
    assert!(matches!(event, Output::Number(_)));
    assert_eq!(
        [cm.rec().next_water_body, cm.rec().next_land_mass, cm.rec().next_space_region, cm.rec().next_surface_region],
        [0; 4]
    );
    assert!(cm.rec().clearing);
    assert!(cm.rec().tile_values.is_some());
    let mut job = RegionOutput(job, event).commit();
    assert!(job.advance_in(&mut world, &mut cm).is_none());
    assert!(!cm.rec().clearing);
    assert_eq!(cm.rec().checksum, 0);
    assert!(cm.rec().tile_values.is_none());
    assert!(cm.rec().sub_sector_ids.is_none());
    assert!(cm.rec().continent_ids.is_some());
}

#[test]
fn final_repair_capture_can_queue_another_sector_before_the_completion_check() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use std::sync::{Arc, Mutex, Weak};
    struct Probe(Weak<TestOwner>);
    impl std::io::Write for Probe {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            assert_eq!(bytes, crate::app::capture::record_bytes(CNTR, &[11]));
            let fixture = self.0.upgrade().unwrap();
            let owner: &dyn GameWorld = fixture.as_ref();
            owner.update(|world| {
                Grid::Live
                    .edit(world, |_, cm| cm.rec_mut().tables_mut().add_sector_tile(2, EeHullPoint::new(3, 5)))
                    .unwrap();
            });
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut world = crate::World::new();
    super::super::world_view::install_manager(&mut world);
    let recording = world.shared.recording.clone();
    let fixture = Arc::new(TestOwner(Mutex::new(world)));
    let owner: &dyn GameWorld = fixture.as_ref();
    recording.attach(Probe(Arc::downgrade(&fixture)), &[]).unwrap();
    let output = RepairOutput(RepairResult::Record(recording, vec![11]));
    let std::ops::ControlFlow::Continue(repair) = output.commit() else { panic!("expected pending check") };
    let checked = owner.update(|world| repair.advance(world));
    assert!(matches!(checked.commit(), std::ops::ControlFlow::Break(false)));
}

#[test]
fn installed_sector_tracks_a_blocking_building_and_its_removal() {
    exercise_wall_repair(false, false);
    exercise_wall_repair(true, false);
}

#[test]
fn published_sector_tracks_a_blocking_building_and_its_removal() {
    exercise_wall_repair(false, true);
    exercise_wall_repair(true, true);
}

fn exercise_wall_repair(release_grids: bool, live: bool) {
    use crate::astar::{cm_unit::supports_blocking_buildings, world_view::search_terrain};
    use crate::ids::ClassId;
    use crate::world::{view_tests::FakeWorld, WorldView};
    use crate::world::{Map, Unit, UnitClass};
    use std::ops::ControlFlow;
    let mut header = Box::<FakeWorld>::default();
    let mut world = crate::World::new();
    world.set_standalone_rate(2, 1.);
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 2;
    map.rts.u19561c = 2;
    map.rts.l195608 = -1;
    map.rts.l19560c = 4;
    map.rts.l195610 = 3;
    map.reserve_tiles(4);
    map.reset_grid(4);
    let mut points = Vec::new();
    for x in 0..2 {
        for y in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
            points.push(TilePoint { x: x as i32, y: y as i32 });
        }
    }
    let handle = world.install_map(map);
    if live {
        header.rts.map = Some(handle);
        crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    }
    let mut continent = Box::<objects::EeAStarContinentObj>::default();
    continent.rec.id = 1;
    continent.rec.category = Some(ContinentCategory::Land);
    continent.rec.lists_mut().add_id(EeAStarContinentList::PathAreas, 1);
    let continent = objects::publish_in(&mut world, AreaPayload::Continent(continent));
    crate::astar::cm_host::area_create_in(&mut world, continent, &points);
    let mut land = Box::<objects::EeAStarPathAreaObj>::default();
    land.rec.id = 1;
    land.rec.kind = Some(TileKind::Land);
    land.rec.continent_id = 1;
    land.rec.add_sector_id(1);
    land.base.area.serial = 1;
    let land = objects::publish_in(&mut world, AreaPayload::PathArea(land));
    crate::astar::cm_host::area_create_in(&mut world, land, &points);
    let mut sector = Box::<objects::EeAStarSectorObj>::default();
    sector.rec.id = 1;
    sector.rec.add_neighbor(continent, true);
    sector.rec.bounds.bottom = 1;
    sector.rec.bounds.right = 1;
    sector.rec.add_path_area_id(1);
    let sector = objects::publish_in(&mut world, AreaPayload::Sector(sector));
    let mut grid = EeAStarCmRecord::new();
    grid.width = 2;
    grid.height = 2;
    grid.last_serial = 1;
    grid.next_path_area_id = 2;
    grid.init_sectors(2, 2);
    grid.tables_mut().add_area(1, land);
    grid.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(continent)];
    grid.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![None, Some(sector)];
    grid.tables_mut().tables[EeAStarCmTable::PathAreas as usize] = vec![None, Some(land)];
    grid.continent_ids = Some(vec![1; 4].into());
    grid.sub_sector_ids = Some(vec![0; 4].into());
    let snapshot = if live {
        crate::astar::pm::install(&mut world);
        grid.tables_mut().recording = Some(world.shared.recording.clone());
        world.continent_record.insert(Arc::new(grid)).clone()
    } else {
        let snapshot = crate::astar::pm::install_standalone(&mut world, grid);
        assert!(supports_blocking_buildings(&world));
        // The sparse lists are not usable until the first repair populates them.
        Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = None).unwrap();
        assert!(!supports_blocking_buildings(&world));
        Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = Some(vec![0; 4].into())).unwrap();
        snapshot
    };

    let mut class = UnitClass::new();
    class.fields.blocks_tile = true;
    class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
    world.unit_classes_mut().insert(ClassId::new(1), class);
    let mut building = Box::new(Unit::new(true));
    building.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    building.rts.unit_id = 42;
    building.unit.hit_points = 100;
    building.unit.unit_class = Some(ClassId::new(1));
    let (_, handle) = world.units_mut().insert(building, false);
    for expected in [TileKind::UnitObstacle, TileKind::Land].map(Some) {
        let tile = world.map_mut().unwrap().tile_mut(0, 0).unwrap();
        if expected == Some(TileKind::UnitObstacle) {
            tile.add_unit_raw(handle);
        } else {
            assert!(tile.remove_unit_raw(handle));
        }
        queue_wall_tiles(&mut world, &[EeHullPoint::new(0, 0)]);
        assert_eq!(search_terrain(&world).unwrap().tables().sector_tiles.len(), 1);
        let mut repair = Repair::default();
        loop {
            match repair.advance(&mut world).commit() {
                ControlFlow::Continue(next) => repair = next,
                ControlFlow::Break(done) => {
                    assert!(done);
                    break;
                }
            }
        }
        let grid = search_terrain(&world).unwrap();
        assert!(grid.tables().sector_tiles.is_empty());
        let at = TilePoint { x: 0, y: 0 };
        let sub = grid.sub_sector_at_in(&world, at);
        assert_eq!(world.areas().sub(sub).unwrap().kind, expected);
        let area = grid.area_at_in(&world, cm_queries::CmArea::PathArea, at);
        assert_eq!(world.areas().path_area(area).unwrap().rec.kind, expected);
        if release_grids && expected == Some(TileKind::UnitObstacle) {
            // The native final pass releases the direct grids. Remove the
            // building and relink its neighbors using only sector geometry.
            Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().sub_sector_ids = None).unwrap();
            if !live {
                assert!(supports_blocking_buildings(&world));
            }
            Cm::edit_terrain(&mut world, |_, cm| cm.rec_mut().continent_ids = None).unwrap();
        }
        if !live {
            assert!(supports_blocking_buildings(&world));
        }
    }
    assert!(snapshot.tables().sector_tiles.is_empty());
    assert_eq!(snapshot.last_sub_sector_id, 0);
}

#[test]
fn rebuild_takes_only_the_first_pending_sector_and_recycles_its_subs() {
    let mut world = crate::World::new();
    let mut record = EeAStarCmRecord::new();
    let mut sector = Box::<objects::EeAStarSectorObj>::default();
    sector.rec.id = 1;
    sector.rec.bounds.left = 3;
    sector.rec.bounds.top = 1;
    sector.rec.bounds.right = 7;
    sector.rec.bounds.bottom = 5;
    let first = objects::publish_in(&mut world, AreaPayload::Sector(sector));
    let mut second = Box::<objects::EeAStarSectorObj>::default();
    second.rec.id = 2;
    let other = objects::publish_in(&mut world, AreaPayload::Sector(second));
    record.tables_mut().tables[EeAStarCmTable::PathSectors as usize] = vec![None, Some(first), Some(other)];
    let mut sub = Box::<objects::EeAStarSubSectorObj>::default();
    sub.rec.id = 1;
    sub.rec.sector = Some(first);
    let old = objects::publish_in(&mut world, AreaPayload::SubSector(sub));
    record.last_sub_sector_id = 1;
    record.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize] = vec![None, Some(old)];
    record.tables_mut().add_sector_tile(2, EeHullPoint::new(8, 3));
    record.tables_mut().add_sector_tile(1, EeHullPoint::new(5, 2));
    record.tables_mut().add_sector_tile(1, EeHullPoint::new(6, 2));
    let pending = record.take_pending_sector(&mut world).unwrap();
    assert_eq!(pending.id, 1);
    assert_eq!(pending.bounds, AStarRect { left: 3, top: 1, right: 7, bottom: 5 });
    assert_eq!(pending.tile_bounds(), AStarRect { left: 0, top: 0, right: 7, bottom: 5 });
    assert!(world.areas().sub(old).is_none());
    assert_eq!(record.sub_sector_of_id(1), None);
    assert_eq!(record.new_sub_sector_id(), 1);
    assert_eq!(record.tables().sector_tiles.len(), 1);
    assert_eq!(record.take_pending_sector(&mut world).unwrap().id, 2);
    assert_eq!(record.take_pending_sector(&mut world), None);
}

#[test]
fn scenario_rectangle_replaces_counts_and_breaks_continent_ties_by_id() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(2);
    map.reset_grid(4);
    for y in 0..2 {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, y, Some(index));
    }
    world.install_map(map);
    let mut record = EeAStarCmRecord::new();
    record.width = 2;
    record.height = 2;
    record.continent_ids = Some(vec![2, 1, 2, 1].into_boxed_slice());
    let mut continents = vec![None];
    for (id, category) in [(1, Some(ContinentCategory::Land)), (2, Some(ContinentCategory::Water))] {
        let mut c = Box::<objects::EeAStarContinentObj>::default();
        c.rec.id = id;
        c.rec.category = category;
        continents.push(Some(objects::publish_in(&mut world, AreaPayload::Continent(c))));
    }
    record.tables_mut().tables[EeAStarCmTable::Continents as usize] = continents;
    let mut rect = Box::<objects::EeAStarRectObj>::default();
    rect.rec.rect.left = 0;
    rect.rec.rect.top = 0;
    rect.rec.rect.right = 1;
    rect.rec.rect.bottom = 1;
    rect.rec.num_space_tiles = 12;
    let handle = objects::publish_in(&mut world, AreaPayload::Rect(rect));
    assert_eq!(record.rect_update_continents_in(&mut world, handle), 1);
    let counts = objects::with_rect_in(&mut world, handle, |r| {
        (r.num_land_tiles, r.num_water_tiles, r.num_space_tiles, r.continent_id)
    });
    assert_eq!(counts, Some((1, 1, 0, 1)));
}

#[test]
fn a_fill_publishes_into_its_supplied_session() {
    struct Isolated;
    impl crate::world::game_hooks::GameWorld for Isolated {
        fn read(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&crate::World)) {
            panic!("publishing a completed fill only needs a single write");
        }
        fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            let mut world = crate::World::new();
            edit(&mut world);
            // The first area in this isolated world must have been the supplied hill.
            assert_eq!(world.areas().len(), 1);
        }
    }
    RegionOwner(&Isolated)
        .0
        .update(|sim_world| objects::publish(RegionOwner(&Isolated), AreaPayload::Hill(Default::default()), sim_world));
}

#[test]
fn subsector_center_breaks_distance_ties_in_sparse_column_order() {
    let mut tiles = crate::astar::ffi::SparsePoints::default();
    assert_eq!(center_point(&tiles), EeHullPoint::default());
    tiles.set.create(&[TilePoint { x: 2, y: 1 }, TilePoint { x: 4, y: 1 }]);
    assert_eq!(center_point(&tiles), EeHullPoint::new(4, 1));
}

#[test]
fn publishing_geometry_advances_only_its_own_region_counter() {
    let world = crate::World::new();
    let recording = world.shared.recording.clone();
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let pass = Pass {
        recording,
        handle: None,
        published: None,
        size: 2,
        region: 0,
        keep_continent_ids: false,
        edges: Default::default(),
        step: 1.,
    };
    let mut scan = RegionScan::new(&pass);
    let pf = scan.paths.as_mut().unwrap();
    pf.fill.state().next_id = 3;
    pf.fill.state().path_area.next_forest_id = 7;
    pf.fill.state().path_area.kind = Some(TileKind::Forest);
    pf.fill.state().path_area.continent_id = 2;
    let mut area = Box::<objects::EeAStarPathAreaObj>::default();
    area.rec.id = 3;
    area.rec.continent_id = 2;
    area.rec.kind = Some(TileKind::Forest);
    scan.pending = Some(PathGeometry::Path(area));
    let mut cm = Cm(Arc::new(EeAStarCmRecord::new()));
    let step = RegionOwner(&owner).0.update(|world| scan.advance(world, &mut cm, &pass));
    let std::ops::ControlFlow::Continue(RegionCapture::Forest) = step else {
        panic!("forest hull must see the path");
    };
    let pf = scan.paths.as_ref().unwrap();
    RegionOwner(&owner).0.inspect(|world| {
        assert!(world.areas().path_area(pf.path_areas[&3].0).is_some());
        assert!(pf.forests.is_empty());
        assert_eq!(pf.fill.state_ref().next_id, 4);
        assert_eq!(pf.fill.state_ref().path_area.next_forest_id, 7);
    });
    scan.capture(&pass, RegionCapture::Forest);
    let pf = scan.paths.as_mut().unwrap();
    RegionOwner(&owner).0.update(|world| {
        assert!(!pf.publish(world, scan.pending.take().unwrap()));
        assert_eq!(pf.fill.state_ref().next_id, 4);
        assert_eq!(pf.fill.state_ref().path_area.next_forest_id, 8);
        let (a, c) = pf.path_areas[&3];
        let (f, d) = pf.forests[&7];
        assert_eq!((c, d), (2, 2));
        assert_eq!(world.areas().path_area(a).unwrap().rec.id, 3);
        assert!(matches!(world.areas().payload(f),Some(AreaPayload::Forest(record)) if record.rec.id==7));
    });
}

#[test]
fn filled_areas_keep_id_order_for_serials_and_continent_lists() {
    let mut record = EeAStarCmRecord::new();
    record.last_serial = 20;
    let mut cm = Cm(Arc::new(record));
    let owner = crate::world::game_hooks::TestOwner::default();
    let session = RegionOwner(&owner);
    let land =
        session.0.update(|sim_world| objects::publish(session, AreaPayload::Continent(Default::default()), sim_world));
    let second =
        session.0.update(|sim_world| objects::publish(session, AreaPayload::Hill(Default::default()), sim_world));
    let first =
        session.0.update(|sim_world| objects::publish(session, AreaPayload::Hill(Default::default()), sim_world));
    cm.resize(EeAStarCmTable::Continents, 2);
    cm.set(EeAStarCmTable::Continents, 1, Some(land));
    cm.resize(EeAStarCmTable::Hills, 4);
    session.0.update(|w| {
        cm.register_areas(
            w.areas_mut(),
            BTreeMap::from([(3, (second, 1)), (1, (first, 1))]),
            EeAStarCmTable::Hills,
            EeAStarContinentList::Hills,
        )
    });
    assert_eq!(cm.rec().table(EeAStarCmTable::Hills), &[None, Some(first), None, Some(second)]);
    for (serial, handle) in [(21, first), (22, second)] {
        assert_eq!(cm.rec().tables().area(serial), Some(handle.into()));
        assert_eq!(session.0.inspect(|w| objects::inspect_area_in(w, handle, |a, _| a.serial)), Some(serial));
    }
    let ids = session.0.inspect(|w| {
        objects::inspect_continent_in(w, land, |c| c.lists().unwrap().ids(EeAStarContinentList::Hills).to_vec())
    });
    assert_eq!(ids, Some(vec![1, 3]));
    for handle in [first, second, land] {
        session.0.update(|w| assert!(w.areas_mut().free_by_handle(handle)));
    }
}

#[test]
fn terrain_scan_resumes_from_the_existing_row_and_refreshes_the_next() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.rts.u19561c = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for x in 0..2 {
        for y in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    let published = Some(world.install_map(map));
    let recording = world.shared.recording.clone();
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    let pass = Pass {
        recording,
        handle: published,
        published,
        size: 2,
        region: 0,
        keep_continent_ids: false,
        edges: Default::default(),
        step: 1.,
    };
    let mut rows = TerrainRows::new(pass.bounds());
    let next = |rows: &mut TerrainRows, bounds| {
        RegionOwner(&owner).0.inspect(|world| {
            rows.next(world, &pass, bounds).map(|(point, tile)| ((point.x, point.y), tile.unwrap().height))
        })
    };
    assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 1), 0.)));
    // A capture can edit either the current row or one we haven't read yet.
    RegionOwner(&owner).0.update(|world| {
        let map = world.map_by_handle_mut(published).unwrap();
        map.tile_mut(1, 0).unwrap().set_height(1.);
        map.tile_mut(0, 1).unwrap().set_height(2.);
    });
    assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 0), 0.)));
    let clipped = AStarRect { top: 1, ..pass.bounds() };
    assert_eq!(next(&mut rows, clipped), Some(((0, 1), 2.)));
    assert_eq!(next(&mut rows, clipped), None);

    let mut rows = TerrainRows::new(pass.bounds());
    assert_eq!(next(&mut rows, pass.bounds()), Some(((1, 1), 0.)));
    // A changed left edge only applies after finishing the current row.
    let shifted = AStarRect { left: 2, ..pass.bounds() };
    assert_eq!(next(&mut rows, shifted), Some(((1, 0), 1.)));
    assert_eq!(next(&mut rows, shifted), None);
}

#[test]
fn a_fill_reads_the_published_map_row_even_when_a_new_map_is_staged() {
    let mut owner = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.rts.u19561c = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    let (index, _) = map.take_next_tile(-0.5).unwrap();
    map.set_grid_slot(0, 1, Some(index));
    map.tile_mut(0, 1).unwrap().set_terrain_type(TerrainType::new(3));
    let published = Some(owner.install_map(map));
    let handle = Some(owner.install_map(Box::new(crate::world::Map::new(1.))));
    let recording = owner.shared.recording.clone();
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(owner));
    let pass = Pass {
        recording,
        handle,
        published,
        size: 2,
        region: 0,
        keep_continent_ids: false,
        edges: Default::default(),
        step: 1.,
    };
    RegionOwner(&owner).0.update(|w| {
        let mut row = Vec::new();
        pass.row_in(w, 0, &mut row);
        assert!(row[0].is_none());
        let cell = row[1].unwrap();
        assert_eq!((cell.kind, cell.height), (TerrainType::new(3), -0.5));
        assert!(pass.tile_in(w, 0, 1).is_some());
        w.map_by_handle_mut(published).unwrap().tile_mut(0, 1).unwrap().set_height(1.);
        pass.row_in(w, 0, &mut row);
        assert_eq!(row[1].unwrap().height, 1.);
        w.remove_map(published).unwrap();
        pass.row_in(w, 0, &mut row);
        assert!(row.iter().all(Option::is_none));
        assert!(pass.tile_in(w, 0, 1).is_none());
    });
}

#[test]
fn choke_facts_use_the_continent_and_the_forest_registered_for_its_id() {
    let mut world = crate::World::new();
    let mut manager = EeAStarCmRecord::new();
    let areas = world.areas_mut();
    let (_, land) = areas.alloc(EeAStarCmTable::Continents);
    let Some(AreaPayload::Continent(c)) = areas.payload_mut(land) else { panic!() };
    c.rec.category = Some(ContinentCategory::Land);
    c.base.area.serial = 27;
    let (_, source) = areas.alloc(EeAStarCmTable::Forests);
    let Some(AreaPayload::Forest(f)) = areas.payload_mut(source) else { panic!() };
    f.rec.id = 1;
    let (_, mapped) = areas.alloc(EeAStarCmTable::Forests);
    let Some(AreaPayload::Forest(f)) = areas.payload_mut(mapped) else { panic!() };
    f.base.area.serial = 42;
    f.base.tiles.set.create(&[TilePoint { x: 1, y: 2 }]);
    manager.tables_mut().tables[EeAStarCmTable::Forests as usize] = vec![None, Some(mapped)];
    assert!(!choke_tile_info(&world, None, Some(land)).tile);
    let tile = crate::world::map::Tile::default();
    let mut info = choke_tile_info(&world, Some(TileView::from_tile(&tile)), Some(land));
    assert_eq!(
        (info.tile, info.category, info.continent_serial, info.resource),
        (true, Some(ContinentCategory::Land), 27, false)
    );
    choke_forest(world.areas(), &manager, None, &mut info);
    assert!(!info.forest);
    choke_forest(world.areas(), &manager, Some(source), &mut info);
    assert_eq!((info.forest, info.forest_serial, info.forest_tiles), (true, 42, 1));
}

#[test]
fn chain_projection_keeps_table_order_and_rejects_a_recycled_continent() {
    let mut areas = objects::AreaTable::new();
    let (first_id, first) = areas.alloc(EeAStarCmTable::Continents);
    let (_, second) = areas.alloc(EeAStarCmTable::Continents);
    let (_, last) = areas.alloc(EeAStarCmTable::Continents);
    for (id, handle, links) in [(1, first, vec![Some(second)]), (2, second, vec![Some(first)]), (3, last, vec![])] {
        let Some(AreaPayload::Continent(c)) = areas.payload_mut(handle) else { panic!() };
        c.rec.category = Some(ContinentCategory::Land);
        c.rec.id = id;
        *c.rec.lists_mut().neighbors_mut() = links;
    }
    let mut graph = ContinentChains::read(&areas, vec![None, Some(first), Some(second), Some(last)], [0; 7]);
    for kind in 1..=6 {
        flood::number_chains(kind, &mut graph, &mut Default::default());
    }
    assert_eq!(graph.next_ids, [0, 2, 2, 2, 2, 2, 2]);
    assert!(areas.free(first_id));
    let (replacement_id, replacement) = areas.alloc(EeAStarCmTable::Continents);
    assert_ne!(replacement_id, first_id);
    graph.publish(&mut areas);
    for (handle, count) in [(second, 2), (last, 1), (replacement, 0)] {
        let Some(AreaPayload::Continent(c)) = areas.payload(handle) else { panic!() };
        assert_eq!(c.rec.counts[1..], [count; 6]);
    }
}

#[test]
fn the_sector_tiles_are_sorted_and_unique_before_they_are_queued() {
    let mut v = vec![EeHullPoint::new(2, 1), EeHullPoint::new(1, 1), EeHullPoint::new(2, 1), EeHullPoint::new(0, 0)];
    v.sort_by(crate::astar::cm::point_cmp);
    v.dedup();
    // lower y first, then the larger x (U2DPoint's operator<)
    assert_eq!(v, vec![EeHullPoint::new(0, 0), EeHullPoint::new(2, 1), EeHullPoint::new(1, 1)]);
}

#[test]
fn a_map_edge_test_reads_the_three_lines() {
    assert_eq!(CNTB.to_le_bytes(), *b"CNTB");
    assert_eq!(CNTR.to_le_bytes(), *b"CNTR");
}

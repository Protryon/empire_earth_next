//! Paid research survives rebuilding both the seat and the producing unit.
use ee_sim::game_ids::TerrainType;
use ee_sim::ids::TechnologyId;
use ee_sim::ids::UnitHandle;
use ee_sim::unit_ids::Domains;
use ee_sim::units::player_stats::Statistic;
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, TechNodeId},
    unit_ids::EEUnitCategory,
    units::{
        cu_body::{game::Game, start_production},
        cu_cargo::{queue_research, remove_research},
        kinds::ObjectKind,
        tick_driver::offline::{Roster, Seat, UnitArchive},
    },
    world::{game_hooks::WorldStore, Unit, UnitClass},
    World,
};
use std::rc::Rc;

fn definitions(roster: &Roster) -> (World, [TechNodeId; 3]) {
    let mut world = World::new();
    roster.install(&mut world).unwrap();
    let class = ClassId::new(52);
    let mut data = UnitClass::new();
    data.fields.unit_type = ClassId::new(52);
    // Registering the completed producer must not research epoch zero
    // before the first paid order starts.
    data.fields.technology = None;
    data.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    data.fields.is_complex = 1;
    data.fields.is_land_building_class = true;
    world.unit_classes_mut().insert(class, data);
    let tree = world.tech_mut().new_tree();
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let nodes = [(1130, 7), (1131, 5), (1132, 3)].map(|(technology, price)| {
        let node = world.tech_mut().prepare_node(epoch);
        let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
        fields.id = TechnologyId::new(technology);
        fields.unit_class = None;
        fields.build_time = 1200;
        fields.costs[3] = price;
        world.tech_mut().node_data_mut(node).unwrap().classes.classes.push(ClassId::new(52));
        world.tech_mut().fields_mut(node).is_available = true;
        world.tech_mut().fields_mut(node).is_allowed = true;
        world.tech_mut().index_database_node(epoch, 0, node);
        node
    });
    world.tech_mut().finish_database(tree, 1);
    world.tech_mut().tree_fields_mut(tree).player_index = 1;
    world.player_mut(PlayerId::new(1).unwrap()).unwrap().objects.technologies = Some(tree);
    (world, nodes)
}

#[test]
fn paid_research_resumes_in_order_and_refunds_each_reservation_once() {
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let (mut source, nodes) = definitions(&Roster { seats: vec![Seat::human(slot)], teams: vec![] });
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.player = Some(slot);
    unit.rts.unit_id = id.raw();
    unit.rts.is_valid = true;
    unit.unit.unit_class = Some(ClassId::new(52));
    unit.unit.hit_points = 40;
    unit.complex.is_built = true;
    unit.complex.is_commandable = true;
    unit.complex.is_detached_from_ai = true;
    unit.complex.ai_state = 290008;
    unit.complex.is_animation_paused = true;
    unit.complex.current_research = None;
    let (key, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    source.units_mut().register_saved_id(id, key);
    let owner = source.player_mut(slot).unwrap();
    owner.saved.resource_caps[3] = 20;
    owner.rts.unit_count = 1;
    owner.rts.next_unique_id = 8;
    owner.objects.first_unit = Some(handle);
    owner.objects.last_unit = owner.objects.first_unit;
    owner.buckets[7].first = Some(handle);
    owner.buckets[7].count = 1;
    let store = WorldStore::new(source);
    let mut host = Game::for_owner(&store);
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1131), false, sim_world));
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1132), true, sim_world));
    let (stock, bytes) = store.update(|world| {
        let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
        assert_eq!(cx.current_research, Some(TechnologyId::new(1130)));
        cx.production_time = 613;
        assert_eq!(cx.build_queue.len(), 2);
        cx.build_queue[0].flag = 1;
        assert_eq!(world.player(slot).unwrap().saved.resource_caps[3], 5);
        assert!(nodes.iter().all(|&n| !world.tech().fields(n).is_allowed));
        (Roster::capture(world).unwrap().encode().unwrap(), UnitArchive::capture(world).unwrap().encode().unwrap())
    });
    store.update(|world| {
        let queue = &mut world.units_mut().get_mut(key).unwrap().complex.build_queue;
        queue.push(queue[0]);
        assert_eq!(UnitArchive::capture(world), Err("duplicate exclusive research"));
    });
    let roster = Roster::decode(&stock).unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut dest, nodes) = definitions(&roster);
    dest.player_mut(slot).unwrap().saved.resource_caps[3] = 20;
    assert_eq!(archive.install(&mut dest), Err("production ledger mismatch"));
    dest.player_mut(slot).unwrap().saved.resource_caps[3] = 5;
    dest.tech_mut().node_data_mut(nodes[1]).unwrap().fields.costs[3] += 1;
    assert_eq!(archive.install(&mut dest), Err("production definition mismatch"));
    assert!(dest.units().id_by_saved(id).is_none());
    assert!(nodes.iter().all(|&n| dest.tech().fields(n).is_allowed));
    dest.tech_mut().node_data_mut(nodes[1]).unwrap().fields.costs[3] -= 1;
    archive.install(&mut dest).unwrap();
    let key = dest.units().id_by_saved(id).unwrap();
    dest.units_mut().get_mut(key).unwrap().complex.production_time = 17;
    archive.restore(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    let cx = &dest.units().get(key).unwrap().complex;
    assert_eq!(cx.production_time, 613);
    assert!(cx.is_detached_from_ai);
    assert_eq!(cx.ai_state, 290008);
    assert!(cx.is_animation_paused);
    assert_eq!(cx.current_research, Some(TechnologyId::new(1130)));
    assert_eq!(cx.build_queue[0].technology, TechnologyId::new(1132));
    assert_eq!(cx.build_queue[0].flag, 1);
    assert_eq!(cx.build_queue[1].technology, TechnologyId::new(1131));
    assert!(nodes.iter().all(|&n| !dest.tech().fields(n).is_allowed));
    let handle = dest.units().key_of(key).unwrap();
    let restored = WorldStore::new(dest);
    let mut host = Game::for_owner(&restored);
    for (tech, balance) in [(1131, 10), (1130, 17), (1132, 20), (1132, 20)] {
        restored.update(|sim_world| remove_research(&mut host, Some(handle), TechnologyId::new(tech), 0, sim_world));
        restored.inspect(|world| assert_eq!(world.player(slot).unwrap().saved.resource_caps[3], balance));
    }
    restored.inspect(|world| {
        let cx = &world.units().get(key).unwrap().complex;
        assert_eq!(cx.current_research, None);
        assert_eq!(cx.production_time, 0);
        assert!(cx.build_queue.is_empty());
        assert!(nodes.iter().all(|&n| world.tech().fields(n).is_allowed));
    });
}

fn training_ground(world: &mut World) {
    use ee_sim::{
        astar::{
            cm::{EeAStarCmRecord, EeAStarCmTable},
            pm,
        },
        units::player_econ::PopulationRules,
        world::{Map, UnitClassUpgrade},
    };
    let slot = PlayerId::new(1).unwrap();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 16;
    map.terrain.create_flat_mesh(8, 8);
    map.reserve_tiles(256);
    map.reset_grid(256);
    for y in 0..16 {
        for x in 0..16 {
            let (tile, _) = map.take_next_tile(2.).unwrap();
            map.set_grid_slot(x, y, Some(tile));
            map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(TerrainType::LAND);
        }
    }
    world.install_map(map);
    let mut grid = EeAStarCmRecord::new();
    grid.width = 16;
    grid.height = 16;
    grid.continent_ids = Some(vec![1; 256].into());
    let continent = world.areas_mut().alloc(EeAStarCmTable::Continents).1;
    grid.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(continent)];
    pm::install_standalone(world, grid);
    world.population_rules =
        Some(PopulationRules { player_limit: 30, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 1 });
    world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap().fields.tile_size = 2;
    let mut class = UnitClass::new();
    let f = &mut class.fields;
    f.unit_type = ClassId::new(31);
    f.category = EEUnitCategory::kUnitCategoryLand;
    f.tile_size = 1;
    f.is_complex = 1;
    f.hit_points = 70;
    f.domains = Domains::LAND;
    f.terrain_types[0] = true;
    f.inner_collision_sphere = 0.25;
    f.is_deletable = true;
    f.technology = Some(TechnologyId::new(1130));
    world.unit_classes_mut().insert(ClassId::new(31), class);
    for (id, hp) in [(31, 70), (52, 100)] {
        let mut upgrade = UnitClassUpgrade::new(Some(ClassId::new(id)));
        upgrade.fields.max_hit_points = hp;
        upgrade.fields.cost_scale = 1.;
        upgrade.fields.build_time_scale = 1.;
        upgrade.fields.scale = 1.;
        upgrade.fields.terrain_mask = 1;
        let handle = world.register_upgrade(upgrade);
        let owner = world.player_mut(slot).unwrap();
        owner.objects.upgrades.resize(53, None);
        owner.objects.upgrades[id as usize] = Some(handle);
    }
    let tree = world.player(slot).unwrap().objects.technologies.unwrap();
    let node = world.tech().tree_get(tree, TechnologyId::new(1130)).unwrap();
    let data = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
    data.unit_class = Some(ClassId::new(31));
    data.makes_unit = true;
    data.build_time = 1;
    let research = world.tech().tree_get(tree, TechnologyId::new(1131)).unwrap();
    world.tech_mut().node_data_mut(research).unwrap().fields.build_time = 1;
    world.player_mut(slot).unwrap().lists = Some(Box::default());
}

#[test]
fn trained_unit_placement_requires_the_installed_continent_and_usable_terrain() {
    use ee_sim::units::{uc_produce::FindPlacement, uu_ffi::find_placement_of_in};
    let slot = PlayerId::new(1).unwrap();
    let (mut world, _) = definitions(&Roster { seats: vec![Seat::human(slot)], teams: vec![] });
    training_ground(&mut world);
    let class = world.unit_classes().handle_at(31);
    let store = WorldStore::new(world);
    let request = FindPlacement {
        point: [0.; 3],
        unit: None,
        class,
        footprint: ee_sim::units::uu_tiles::TileSquare::new([7, 6], 2),
        rings: 1,
        corners: false,
        include_center: false,
        face_point: false,
        linked: false,
        target: None,
    };
    let mut matrix = [[0.; 4]; 4];
    assert!(!store.inspect(|sim_world| find_placement_of_in(&store, &request, &mut matrix, sim_world)));
    store.update(|world| world.set_standalone_rate(10, 1.));
    assert!(store.inspect(|sim_world| find_placement_of_in(&store, &request, &mut matrix, sim_world)));
    let [x, y] = [matrix[0][3] as i32, matrix[1][3] as i32];
    assert!((6..=9).contains(&x) && (5..=8).contains(&y));
    store.update(|world| world.unit_classes_mut().get_mut(ClassId::new(31)).unwrap().fields.terrain_types[0] = false);
    assert!(!store.inspect(|sim_world| find_placement_of_in(&store, &request, &mut matrix, sim_world)));
}

fn training_session() -> (std::rc::Rc<WorldStore>, UnitHandle) {
    use ee_sim::units::player::{refs_of, with_ref};
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let (mut source, _) = definitions(&Roster { seats: vec![Seat::human(slot)], teams: vec![] });
    training_ground(&mut source);
    let player = source.player_key(slot);
    let owner = source.player_mut(slot).unwrap();
    owner.saved.resource_caps[3] = 20;
    owner.rts.next_unique_id = 8;
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.player = Some(slot);
    unit.rts.unit_id = id.raw();
    unit.rts.is_valid = true;
    unit.rts.tile_xy = Some([7, 6]);
    unit.unit.unit_class = Some(ClassId::new(52));
    unit.unit.stats = owner.objects.upgrades[52];
    unit.unit.hit_points = 100;
    unit.complex.is_built = true;
    unit.complex.is_commandable = true;
    unit.complex.current_research = None;
    let (key, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    source.set_standalone_rate(10, 1.);
    let store = Rc::new(WorldStore::new(source));
    with_ref(&refs_of(store.as_ref(), player).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store.as_ref(), handle, true, sim_world))
    });
    store.update(|w| assert_eq!(w.units_mut().release_holder(key), Some(2)));
    (store, handle)
}

fn production_step(session: &std::rc::Rc<WorldStore>) {
    use ee_sim::units::tick_driver::offline::{advance, Inputs};
    session.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            ticks_to_process: 1,
            ..world.saved_physics()
        })
    });
    assert!(advance(session, Inputs::default()).unwrap().is_some());
}

#[test]
fn research_completion_starts_the_following_paid_order_on_the_same_tick() {
    let (store, handle) = training_session();
    let mut host = Game::for_owner(store.as_ref());
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1131), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    production_step(&store);
    store.inspect(|world| {
        let slot = PlayerId::new(1).unwrap();
        let seat = world.player(slot).unwrap();
        let node = world.tech().tree_get(seat.objects.technologies.unwrap(), TechnologyId::new(1131)).unwrap();
        assert!(world.tech().fields(node).is_researched);
        assert_eq!(seat.saved.resource_caps[3], 8);
        let cx = &world.units().get_by_handle(handle).unwrap().complex;
        assert_eq!(cx.current_research, Some(TechnologyId::new(1130)));
        assert_eq!(cx.production_time, 1);
        assert!(cx.build_queue.is_empty());
        assert_eq!(seat.rts.next_unique_id, 8);
    });
}

#[test]
fn paid_research_ticks_across_restore_and_unlocks_the_next_epoch_once() {
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let configure = |world: &mut World| {
        let tree = world.player(slot).unwrap().objects.technologies.unwrap();
        let tech = world.tech_mut();
        let next = tech.prepare_epoch(tree, 1);
        tech.node_data_mut(next).unwrap().fields.id = TechnologyId::new(1);
        tech.fields_mut(next).required_sol = 2;
        tech.fields_mut(next).is_counting_sol = true;
        tech.finish_database(tree, 2);
        for (technology, duration) in [(1132, 350), (1131, 230)] {
            let node = tech.tree_get(tree, TechnologyId::new(technology)).unwrap();
            let data = &mut tech.node_data_mut(node).unwrap().fields;
            data.build_time = duration;
            data.counts_toward_epoch = true;
        }
        tree
    };
    let (source, handle) = training_session();
    source.update(configure);
    let mut host = Game::for_owner(source.as_ref());
    source.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1132), false, sim_world));
    source.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    source.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1131), false, sim_world));
    production_step(&source);
    let (seats, units, clock) = source.inspect(|world| {
        let cx = &world.units().get_by_saved(id).unwrap().complex;
        assert_eq!((cx.current_research, cx.production_time), (Some(TechnologyId::new(1132)), 250));
        assert_eq!(cx.build_queue[0].technology, TechnologyId::new(1131));
        (
            Roster::capture(world).unwrap().encode().unwrap(),
            UnitArchive::capture(world).unwrap().encode().unwrap(),
            world.checkpoint_clock().unwrap(),
        )
    });
    let (mut dest, nodes) = definitions(&Roster::decode(&seats).unwrap());
    training_ground(&mut dest);
    let tree = configure(&mut dest);
    let archive = UnitArchive::decode(&units).unwrap();
    dest.tech_mut().tree_fields_mut(tree).player_index = 2;
    assert_eq!(archive.install(&mut dest), Err("production owner mismatch"));
    assert!(dest.units().id_by_saved(id).is_none());
    assert!(nodes.iter().all(|&n| dest.tech().fields(n).is_allowed));
    dest.tech_mut().tree_fields_mut(tree).player_index = 1;
    archive.install(&mut dest).unwrap();
    dest.restore_clock(&clock).unwrap();
    let restored = Rc::new(WorldStore::new(dest));

    // The tick finishing the first technology starts the next one, but
    // cannot spend that tick's time a second time on the new order.
    for (current, remaining, done) in [
        (Some(1132), 150, 0),
        (Some(1132), 50, 0),
        (Some(1131), 230, 1),
        (Some(1131), 130, 1),
        (Some(1131), 30, 1),
        (None, 0, 2),
        (None, 0, 2),
    ] {
        let clocks = [&source, &restored].map(|session| {
            production_step(session);
            session.inspect(|world| {
                let building = &world.units().get_by_saved(id).unwrap().complex;
                assert_eq!(
                    (building.current_research, building.production_time),
                    (current.map(TechnologyId::new), remaining)
                );
                assert_eq!(building.build_queue.len(), usize::from(done == 0));
                let seat = world.player(slot).unwrap();
                assert_eq!(seat.saved.resource_caps[3], 12);
                assert_eq!(seat.stats_store.last(Statistic::Research), done as u32);
                let tech = world.tech();
                let tree = seat.objects.technologies.unwrap();
                let researched = [1132, 1131]
                    .map(|id| tech.fields(tech.tree_get(tree, TechnologyId::new(id)).unwrap()).is_researched);
                assert_eq!(researched, [done >= 1, done == 2]);
                let next = tech.fields(tech.tree_fields(tree).epoch(1).unwrap());
                assert_eq!((next.current_sol, next.is_available), (done, done == 2));
                world.checkpoint_clock().unwrap()
            })
        });
        assert_eq!(clocks[0], clocks[1]);
    }
}

#[test]
fn an_installed_training_order_spawns_after_restore_without_another_charge() {
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let trained = SavedUnitId::from_parts(slot, 8);
    let (store, handle) = training_session();
    let mut host = Game::for_owner(store.as_ref());
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    let (stock, bytes) = store.inspect(|world| {
        let cx = &world.units().get_by_handle(handle).unwrap().complex;
        assert_eq!(cx.current_research, Some(TechnologyId::new(1130)));
        assert_eq!(cx.production_time, 1);
        assert_eq!(world.player(slot).unwrap().saved.resource_caps[3], 13);
        (Roster::capture(world).unwrap(), UnitArchive::capture(world).unwrap().encode().unwrap())
    });
    let (mut dest, _) = definitions(&stock);
    training_ground(&mut dest);
    UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
    dest.set_standalone_rate(10, 1.);
    let restored = Rc::new(WorldStore::new(dest));
    let points = [store, restored].map(|session| {
        production_step(&session);
        session.inspect(|world| {
            let building = &world.units().get_by_saved(id).unwrap().complex;
            assert_eq!(building.production_time, 0);
            assert_eq!(building.current_research, None);
            let seat = world.player(slot).unwrap();
            assert_eq!(seat.saved.resource_caps[3], 13);
            assert_eq!(seat.rts.next_unique_id, 9);
            let child = world.units().get_by_saved(trained).unwrap();
            assert_eq!(child.rts.player, Some(slot));
            assert_eq!(child.unit.unit_class, Some(ClassId::new(31)));
            assert_eq!(child.unit.hit_points, 70);
            let pos = child.rts.tile.unwrap();
            assert!(world.map().unwrap().tile_at_pos(pos).unwrap().unit_snapshot().contains(&child.key().unwrap()));
            (pos, world.gameplay_seed())
        })
    });
    assert_eq!(points[0], points[1]);
}

#[test]
fn no_legal_spawn_tile_preserves_the_paid_order_until_its_retry() {
    let (store, handle) = training_session();
    store.update(|world| world.set_standalone_rate(1, 1.));
    let slot = PlayerId::new(1).unwrap();
    let mut host = Game::for_owner(store.as_ref());
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    let block_exits = |world: &mut World| {
        let map = world.map_mut().unwrap();
        for y in 5..=8 {
            for x in 6..=9 {
                map.tile_mut(x, y).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
            }
        }
    };
    store.update(block_exits);
    production_step(&store);
    let bytes = store.inspect(|world| {
        let cx = &world.units().get_by_handle(handle).unwrap().complex;
        assert_eq!(cx.current_research, Some(TechnologyId::new(1130)));
        assert_eq!(cx.production_time, 5000);
        let seat = world.player(slot).unwrap();
        assert_eq!(seat.saved.resource_caps[3], 13);
        assert_eq!(seat.rts.next_unique_id, 8);
        UnitArchive::capture(world).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    store.update(|world| {
        archive.restore(world).unwrap();
        // Opening a tile must not bypass the five-second production retry.
        world.map_mut().unwrap().tile_mut(7, 5).unwrap().set_terrain_type(TerrainType::LAND);
    });
    let producer = SavedUnitId::from_parts(slot, 7);
    let waiting = |world: &World, remaining| {
        let building = &world.units().get_by_saved(producer).unwrap().complex;
        assert_eq!((building.current_research, building.production_time), (Some(TechnologyId::new(1130)), remaining));
        let seat = world.player(slot).unwrap();
        assert_eq!(seat.rts.next_unique_id, 8);
        assert_eq!(seat.saved.resource_caps[3], 13);
    };
    for remaining in [4000, 3000] {
        production_step(&store);
        store.inspect(|world| waiting(world, remaining));
    }
    // A fresh session with the tile already open must honor only the
    // remaining delay, without charging again or resetting the timer.
    let (stock, units, clock) = store.inspect(|world| {
        (
            Roster::capture(world).unwrap(),
            UnitArchive::capture(world).unwrap().encode().unwrap(),
            world.checkpoint_clock().unwrap(),
        )
    });
    let (mut world, _) = definitions(&stock);
    training_ground(&mut world);
    block_exits(&mut world);
    world.map_mut().unwrap().tile_mut(7, 5).unwrap().set_terrain_type(TerrainType::LAND);
    UnitArchive::decode(&units).unwrap().install(&mut world).unwrap();
    world.restore_clock(&clock).unwrap();
    waiting(&world, 3000);
    let restored = std::rc::Rc::new(WorldStore::new(world));
    let results = [store, restored].map(|session| {
        for remaining in [2000, 1000] {
            production_step(&session);
            session.inspect(|world| waiting(world, remaining));
        }
        production_step(&session);
        session.inspect(|world| {
            let child = world.units().get_by_saved(SavedUnitId::from_parts(slot, 8)).unwrap();
            assert_eq!(child.rts.tile_xy, Some([7, 5]));
            let seat = world.player(slot).unwrap();
            assert_eq!(seat.saved.resource_caps[3], 13);
            assert_eq!(seat.rts.next_unique_id, 9);
            world.checkpoint_clock().unwrap()
        })
    });
    assert_eq!(results[0], results[1]);
}

#[test]
fn trained_unit_and_following_paid_order_survive_a_fresh_restart() {
    let slot = PlayerId::new(1).unwrap();
    let producer = SavedUnitId::from_parts(slot, 7);
    let configure = |world: &mut World| {
        let tree = world.player(slot).unwrap().objects.technologies.unwrap();
        let node = world.tech().tree_get(tree, TechnologyId::new(1130)).unwrap();
        // Both installations know how to train this class. Creating a
        // unit must not be the operation that unlocks its technology.
        world.tech_mut().fields_mut(node).is_researched = true;
        world.tech_mut().node_data_mut(node).unwrap().fields.build_time = 200;
    };
    let (live, handle) = training_session();
    live.update(configure);
    let mut host = Game::for_owner(live.as_ref());
    live.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    live.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    live.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    production_step(&live);
    production_step(&live);
    let snapshot = |world: &World| {
        (
            Roster::capture(world).unwrap().encode().unwrap(),
            UnitArchive::capture(world).unwrap().encode().unwrap(),
            world.checkpoint_clock().unwrap(),
        )
    };
    let check = |world: &World, remaining, next| {
        let seat = world.player(slot).unwrap();
        assert_eq!(seat.saved.resource_caps[3], 6);
        assert_eq!(seat.rts.next_unique_id, next);
        let cx = &world.units().get_by_saved(producer).unwrap().complex;
        assert_eq!(cx.production_time, remaining);
        assert_eq!(cx.current_research, (remaining != 0).then_some(TechnologyId::new(1130)));
        assert!(cx.build_queue.is_empty());
        for number in 8..next {
            let child = world.units().get_by_saved(SavedUnitId::from_parts(slot, number)).unwrap();
            assert_eq!(child.rts.player, Some(slot));
            assert_eq!(child.unit.unit_class, Some(ClassId::new(31)));
            assert_eq!(child.unit.hit_points, 70);
            let tile = world.map().unwrap().tile_at_pos(child.rts.tile.unwrap()).unwrap();
            assert_eq!(tile.unit_snapshot().iter().filter(|&&h| h == child.key().unwrap()).count(), 1);
        }
    };
    live.inspect(|w| check(w, 200, 9));
    let (roster, units, clock) = live.inspect(snapshot);
    let (mut world, _) = definitions(&Roster::decode(&roster).unwrap());
    training_ground(&mut world);
    configure(&mut world);
    UnitArchive::decode(&units).unwrap().install(&mut world).unwrap();
    world.restore_clock(&clock).unwrap();
    assert_eq!(snapshot(&world), (roster, units, clock));
    let restored = Rc::new(WorldStore::new(world));
    for (remaining, next) in [(100, 9), (0, 10), (0, 10)] {
        for session in [&live, &restored] {
            production_step(session);
            session.inspect(|w| check(w, remaining, next));
        }
        assert_eq!(live.inspect(snapshot), restored.inspect(snapshot));
    }
}

#[test]
fn paid_epoch_research_requires_the_same_tree_progress_before_install() {
    let slot = PlayerId::new(1).unwrap();
    let id = SavedUnitId::from_parts(slot, 7);
    let configure = |world: &mut World| {
        let tree = world.player(slot).unwrap().objects.technologies.unwrap();
        let tech = world.tech_mut();
        let epoch = tech.prepare_epoch(tree, 1);
        let data = &mut tech.node_data_mut(epoch).unwrap().fields;
        data.id = TechnologyId::new(1);
        data.unit_class = None;
        data.build_time = 500;
        data.costs[3] = 2;
        tech.node_data_mut(epoch).unwrap().classes.classes.push(ClassId::new(52));
        let fields = tech.fields_mut(epoch);
        fields.required_sol = 4;
        fields.current_sol = 4;
        fields.is_available = true;
        fields.is_allowed = true;
        tech.finish_database(tree, 2);
        epoch
    };
    let (store, handle) = training_session();
    store.update(configure);
    let mut host = Game::for_owner(store.as_ref());
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    let (roster, bytes) = store.inspect(|world| {
        assert_eq!(world.units().get_by_saved(id).unwrap().complex.current_research, Some(TechnologyId::new(1)));
        (Roster::capture(world).unwrap(), UnitArchive::capture(world).unwrap().encode().unwrap())
    });
    let (mut dest, _) = definitions(&roster);
    training_ground(&mut dest);
    let epoch = configure(&mut dest);
    let archive = UnitArchive::decode(&bytes).unwrap();
    dest.tech_mut().fields_mut(epoch).current_sol = 3;
    assert_eq!(archive.install(&mut dest), Err("production definition mismatch"));
    assert!(dest.units().get_by_saved(id).is_none());
    assert!(dest.tech().fields(epoch).is_allowed);
    dest.tech_mut().fields_mut(epoch).current_sol = 4;
    archive.install(&mut dest).unwrap();
    assert!(!dest.tech().fields(epoch).is_allowed);
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
}

#[test]
fn citizen_construction_keeps_the_paid_product_but_cannot_queue_research() {
    let (store, handle) = training_session();
    let mut host = Game::for_owner(store.as_ref());
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1130), false, sim_world));
    store.update(|sim_world| start_production(&mut host, Some(handle), sim_world));
    let citizen = |world: &mut World| {
        let class = world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap();
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        class.fields.is_land_building_class = false;
    };
    let (roster, bytes) = store.update(|world| {
        citizen(world);
        (Roster::capture(world).unwrap(), UnitArchive::capture(world).unwrap().encode().unwrap())
    });
    let (mut dest, _) = definitions(&roster);
    training_ground(&mut dest);
    citizen(&mut dest);
    UnitArchive::decode(&bytes).unwrap().install(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
    store.update(|sim_world| queue_research(&mut host, Some(handle), TechnologyId::new(1131), false, sim_world));
    store.inspect(|world| assert!(UnitArchive::capture(world).is_err()));
}

#[test]
fn an_existing_site_retains_the_current_permission_without_opening_new_orders() {
    let (store, handle) = training_session();
    let mut host = Game::for_owner(store.as_ref());
    let tech = TechnologyId::new(1130);
    store.update(|w| queue_research(&mut host, Some(handle), tech, false, w));
    store.update(|w| start_production(&mut host, Some(handle), w));
    let site = |world: &mut World| {
        let class = world.unit_classes_mut().get_mut(ClassId::new(52)).unwrap();
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        class.fields.is_land_building_class = false;
        world.class_mut(ClassId::new(31)).unwrap().fields.category = EEUnitCategory::kUnitCategoryBuilding;
        let tree = world.player(PlayerId::new(1).unwrap()).unwrap().objects.technologies.unwrap();
        world.tech().tree_get(tree, tech).unwrap()
    };
    let (roster, open, closed) = store.update(|world| {
        let node = site(world);
        let open = UnitArchive::capture(world).unwrap().encode().unwrap();
        world.tech_mut().fields_mut(node).is_allowed = false;
        let closed = UnitArchive::capture(world).unwrap().encode().unwrap();
        assert_ne!(open, closed);
        let roster = Roster::capture(world).unwrap();
        world.class_mut(ClassId::new(31)).unwrap().fields.category = EEUnitCategory::kUnitCategoryLand;
        assert!(UnitArchive::capture(world).is_err());
        (roster, open, closed)
    });
    let (mut dest, _) = definitions(&roster);
    training_ground(&mut dest);
    let node = site(&mut dest);
    let saved = UnitArchive::decode(&closed).unwrap();
    assert!(saved.install(&mut dest).is_err());
    assert!(dest.units().is_empty());
    dest.tech_mut().fields_mut(node).is_allowed = false;
    assert!(UnitArchive::decode(&open).unwrap().install(&mut dest).is_err());
    assert!(dest.units().is_empty());
    saved.install(&mut dest).unwrap();
    saved.restore(&mut dest).unwrap();
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), closed);
    assert!(!dest.tech().fields(node).is_allowed);
}

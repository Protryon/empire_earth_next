//! Placement and displacement on an installed map without a published game.
use ee_sim::game_ids::TerrainType;
use ee_sim::unit_ids::Domains;
use ee_sim::{
    ids::ClassId,
    units::uu_reads::VolcanoSite,
    world::{Map, Unit, UnitClass},
    World,
};

#[test]
fn volcano_clears_to_the_first_traversable_empty_tile_and_rechecks_occupancy() {
    let mut world = World::new();
    let class = ClassId::new(1);
    let mut row = UnitClass::new();
    row.fields.category = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand;
    row.fields.domains = Domains::LAND;
    row.fields.tile_size = 1;
    row.fields.terrain_types[0] = true;
    row.fields.terrain_types[1] = false;
    world.unit_classes_mut().insert(class, row);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(class);
    unit.unit.hit_points = 1;
    unit.physical_model.location.m[2][3] = 9.;
    let (key, actor) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);

    let mut map = Box::new(Map::new(1.));
    map.rts.size = 8;
    map.reserve_tiles(3);
    map.reset_grid(64);
    map.terrain.create_flat_mesh(4, 4);
    for x in 2..=4 {
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, 3, Some(slot));
    }
    map.tile_mut(3, 3).unwrap().add_unit_raw(actor);
    map.tile_mut(2, 3).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    for x in 4..=5 {
        for y in 3..=4 {
            map.terrain.set_z(x, y, 4.);
        }
    }
    world.install_map(map);
    let site = VolcanoSite::new([3, 3], 1);
    let mut ring = Vec::new();
    assert!(site.displacement(&mut world, Some(actor), &mut ring).is_none());

    world.set_standalone_rate(2, 1.);
    let mut parts = Vec::new();
    site.collect_units(&world, &mut parts);
    assert_eq!(parts, [actor]);
    let escape = site.displacement(&mut world, Some(parts[0]), &mut ring).unwrap();
    assert_eq!(escape.unit, Some(actor));
    assert!(escape.reset_path);
    assert_eq!(escape.point, [4.5, 3.5, 4.]);

    world.map_mut().unwrap().tile_mut(4, 3).unwrap().add_unit_raw(actor);
    assert!(site.displacement(&mut world, Some(actor), &mut ring).is_none());
}

mod airport {
    use super::*;
    use ee_data::known::unit::{B_AIRPORT, B_AIRPORT_RUNWAY, CITIZEN};
    use ee_sim::{
        ids::{GoalId, PlayerId, SavedUnitId, TilePos, UnitHandle},
        unit_ids::{
            EEUnitCategory,
            EEUnitTriggerID::{self, kTriggerBuildSiteClear, kTriggerRepairSiteInRange},
        },
        units::{
            goal_calls, goal_obj,
            kinds::ObjectKind,
            rust_goal::{GoalAction, GoalArgs},
        },
        world::{game_hooks::WorldStore, Group, GroupKind, Player, UnitClassUpgrade},
    };

    #[test]
    fn planned_airport_checks_the_outer_lane_in_each_direction() {
        use ee_data::known::unit::B_TANK_FACTORY;
        use ee_sim::units::uu_ffi::can_build_at;

        let store = WorldStore::default();
        store.update(|world| {
            let slot = PlayerId::new(1).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.player_id = slot;
            world.set_player(slot, player);
            let owner = world.player(slot).unwrap().handle();
            let mut map = Box::new(Map::new(1.));
            map.rts.size = 32;
            map.terrain.create_flat_mesh(16, 16);
            map.reserve_tiles(32 * 32);
            map.reset_grid(32 * 32);
            for y in 0..32 {
                for x in 0..32 {
                    let (i, _) = map.take_next_tile(0.).unwrap();
                    map.set_grid_slot(x, y, Some(i));
                }
            }
            world.install_map(map);
            for class in [B_AIRPORT, B_TANK_FACTORY] {
                let mut row = UnitClass::new();
                row.fields.unit_type = class;
                row.fields.is_complex = 1;
                row.fields.domains = Domains::LAND;
                row.fields.terrain_types[TerrainType::LAND.index()] = true;
                row.fields.category = EEUnitCategory::kUnitCategoryBuilding;
                row.fields.tile_size = 2;
                world.unit_classes_mut().insert(class, row);
            }
            let sites = [([16, 8], [17, 15]), ([16, 24], [17, 18]), ([8, 16], [15, 17]), ([24, 16], [18, 17])];
            let accepts = |world: &World, tile| can_build_at(&store, Some(owner), B_AIRPORT, tile, true, world);
            for (site, [x, y]) in sites {
                assert!(accepts(world, site), "{site:?} on clear land");
                world.map_mut().unwrap().tile_mut(x, y).unwrap().set_terrain_type(TerrainType::CLIFF);
                assert!(!accepts(world, site), "{site:?} with a cliff under the last runway piece");
                world.map_mut().unwrap().tile_mut(x, y).unwrap().set_terrain_type(TerrainType::LAND);
            }
            let mut factory = Box::new(Unit::new(true));
            factory.rts.object_kind = ObjectKind::ComplexUnit;
            factory.rts.is_valid = true;
            factory.rts.player = Some(slot);
            factory.rts.tile_xy = Some([18, 17]);
            factory.rts.tile = Some(TilePos::new(18, 17));
            factory.unit.unit_class = Some(B_TANK_FACTORY);
            factory.unit.hit_points = 3500;
            let (id, handle) = world.units_mut().insert(factory, true);
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
            for x in 18..20 {
                for y in 17..19 {
                    world.map_mut().unwrap().tile_mut(x, y).unwrap().add_unit_raw(handle);
                }
            }
            assert!(!accepts(world, [24, 16]), "runway overlaps a friendly factory");
            assert!(accepts(world, [24, 15]), "runway ends beside the same factory");
            assert!(!accepts(world, [0, 0]), "outside the playable diamond");
        });
    }

    // The terminal at (104,56) faces west. The three linked runway
    // sections extend to x=98. Only the specified perimeter tiles are free.
    fn site<const N: usize>(open: &[[i32; 2]]) -> (WorldStore, [(GoalId, UnitHandle); N]) {
        let store = WorldStore::default();
        let workers = store.update(|world| {
            let slot = PlayerId::new(1).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.player_id = slot;
            world.set_player(slot, player);
            let player = world.player(slot).unwrap().handle();
            let mut map = Box::new(Map::new(1.));
            map.rts.size = 128;
            map.reserve_tiles(40);
            map.reset_grid(128 * 128);
            for x in 97..=106 {
                for y in 55..=58 {
                    let (index, _) = map.take_next_tile(0.).unwrap();
                    map.set_grid_slot(x, y, Some(index));
                    if !open.contains(&[x as i32, y as i32]) && (x == 97 || x == 106 || y == 55 || y == 58) {
                        map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(TerrainType::CLIFF);
                    }
                }
            }
            world.install_map(map);
            world.set_standalone_rate(2, 1.);
            for class in [B_AIRPORT, B_AIRPORT_RUNWAY, CITIZEN] {
                let worker = class == CITIZEN;
                let mut row = UnitClass::new();
                row.fields.unit_type = class;
                row.fields.is_complex = 1;
                row.fields.domains = Domains::LAND;
                row.fields.terrain_types[TerrainType::LAND.index()] = true;
                row.fields.category = if worker {
                    EEUnitCategory::kUnitCategoryLandCitizen
                } else {
                    EEUnitCategory::kUnitCategoryBuilding
                };
                row.fields.tile_size = if worker { 1 } else { 2 };
                row.fields.inner_collision_sphere = if worker { 0.3 } else { 2. };
                row.fields.is_collidable = class != B_AIRPORT_RUNWAY;
                world.unit_classes_mut().insert(class, row);
            }
            let mut previous = None;
            let mut airport = None;
            for (class, x) in
                [(B_AIRPORT, 104), (B_AIRPORT_RUNWAY, 102), (B_AIRPORT_RUNWAY, 100), (B_AIRPORT_RUNWAY, 98)]
            {
                let mut part = Box::new(Unit::new(true));
                part.rts.object_kind = ObjectKind::ComplexUnit;
                part.rts.is_valid = true;
                part.rts.player = Some(slot);
                part.rts.tile_xy = Some([x, 56]);
                part.rts.tile = Some(TilePos::new(x as u16, 56));
                part.unit.unit_class = Some(class);
                part.unit.hit_points = 1;
                part.complex.is_foundation = true;
                part.complex.previous_part = previous;
                part.physical_model.location.m[0][3] = x as f32 + 1.;
                part.physical_model.location.m[1][3] = 57.;
                let (id, handle) = world.units_mut().insert(part, true);
                let part = world.units_mut().get_mut(id).unwrap();
                part.unit.complex_unit = Some(id);
                part.rts.tile_node = Some(id);
                if let Some(prev) = previous {
                    world.units_mut().get_mut(prev).unwrap().complex.next_part = Some(id);
                } else {
                    airport = Some(handle);
                }
                previous = Some(id);
                for tx in x..x + 2 {
                    for ty in 56..58 {
                        world.map_mut().unwrap().tile_mut(tx.into(), ty).unwrap().add_unit_raw(handle);
                    }
                }
            }
            let group = world.groups_mut().alloc(Group {
                kind: GroupKind::Active,
                player: Some(player),
                references: 1,
                ..Default::default()
            });
            let mut stats = UnitClassUpgrade::new(Some(CITIZEN));
            stats.fields.max_velocity = 0.5;
            stats.fields.terrain_mask = TerrainType::LAND.bit();
            let stats = world.register_upgrade(stats);
            std::array::from_fn(|i| {
                let mut worker = Box::new(Unit::new(true));
                worker.rts.object_kind = ObjectKind::ComplexUnit;
                worker.rts.is_valid = true;
                worker.rts.player = Some(slot);
                let saved = SavedUnitId::from_parts(slot, i as u32 + 1);
                worker.rts.unit_id = saved.raw();
                worker.unit.unit_class = Some(CITIZEN);
                worker.unit.stats = Some(stats);
                worker.unit.hit_points = 65;
                worker.complex.active_group = Some(group);
                let (id, worker) = world.units_mut().insert(worker, true);
                world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
                world.units_mut().register_saved_id(saved, id);
                world.groups_mut().get_mut(group).unwrap().units.push(worker);
                stand(world, worker, [104.5 - (i % 5) as f32, 56.5 + (i / 5) as f32, 0.]);
                let goal = goal_calls::build_in(&store, true, Some(player), airport, world);
                (goal, worker)
            })
        });
        (store, workers)
    }

    fn stand(world: &mut World, worker: UnitHandle, [x, y, _]: [f32; 3]) {
        let u = world.units_mut().get_by_handle_mut(worker).unwrap();
        let old = u.rts.tile_xy.replace([x as i32, y as i32]);
        u.rts.tile = Some(TilePos::new(x as u16, y as u16));
        u.physical_model.location.m[0][3] = x;
        u.physical_model.location.m[1][3] = y;
        let map = world.map_mut().unwrap();
        if let Some([tx, ty]) = old {
            assert!(map.tile_mut(tx.into(), ty.into()).unwrap().remove_unit_raw(worker));
        }
        map.tile_mut(x as i64, y as i64).unwrap().add_unit_raw(worker);
    }

    fn check(
        store: &WorldStore,
        world: &mut World,
        (goal, worker): (GoalId, UnitHandle),
        event: EEUnitTriggerID,
    ) -> bool {
        let args = GoalArgs::Event(Some(worker), event);
        goal_obj::invoke_in(store, goal, GoalAction::Evaluate, args, world) != 0
    }

    #[test]
    fn a_builder_inside_the_terminal_cannot_wait_for_the_site_to_clear() {
        let (store, [builder]) = site(&[[106, 56]]);
        store.update(|world| {
            assert!(!check(&store, world, builder, kTriggerBuildSiteClear));
            assert!(!check(&store, world, builder, kTriggerRepairSiteInRange));
            stand(world, builder.1, [106.15, 56.5, 0.]);
            assert!(check(&store, world, builder, kTriggerRepairSiteInRange));
            assert!(check(&store, world, builder, kTriggerBuildSiteClear));
        });
    }

    #[test]
    fn a_builder_can_use_openings_beyond_a_crowded_runway_section() {
        for open in [[106, 56], [97, 57], [98, 55]] {
            let (store, [(goal, worker)]) = site(&[open]);
            store.update(|world| {
                let mut at = [0.; 3];
                goal_calls::goal_point_in(&store, GoalAction::Destination, goal, Some(worker), &mut at, false, world);
                assert_eq!([at[0] as i32, at[1] as i32], open);
                stand(world, worker, at);
                assert!(check(&store, world, (goal, worker), kTriggerRepairSiteInRange), "work from {at:?}");
            });
        }
    }

    #[test]
    fn nine_builders_reserve_distinct_work_spots_and_clear_the_runway() {
        let open = [[105, 55], [104, 55], [103, 55], [102, 55], [101, 55], [100, 55], [99, 55], [98, 55]];
        let (store, builders) = site::<9>(&open);
        store.update(|world| {
            let mut spots = Vec::new();
            for (goal, worker) in builders {
                assert!(!check(&store, world, (goal, worker), kTriggerRepairSiteInRange));
                let mut at = [0.; 3];
                goal_calls::goal_point_in(&store, GoalAction::Destination, goal, Some(worker), &mut at, false, world);
                assert!(open.contains(&[at[0] as i32, at[1] as i32]));
                assert!(!spots.contains(&at));
                spots.push(at);
            }
            for (builder, at) in builders.into_iter().zip(spots) {
                stand(world, builder.1, at);
                assert!(check(&store, world, builder, kTriggerRepairSiteInRange), "work from {at:?}");
            }
            assert!(check(&store, world, builders[0], kTriggerBuildSiteClear));
        });
    }
}

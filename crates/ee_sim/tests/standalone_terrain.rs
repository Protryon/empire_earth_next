//! Generated terrain is restored before the weather manager and its routes.
#[path = "../examples/support/climate.rs"]
mod climate;

use climate::{Climate, MANAGER};
use ee_sim::game_ids::TerrainType;
use ee_sim::rmap::kinds::MapCharacteristics;
use ee_sim::{
    app::storm::{StormKind, StormRoute, StormSchedule},
    ids::PlayerId,
    units::tick_driver::{
        offline::{self, TerrainArchive},
        WeatherManager,
    },
    world::game_hooks::WorldStore,
    World,
};
use std::rc::Rc;

fn tick(store: &Rc<WorldStore>, climate: &mut Climate) -> Vec<u32> {
    let outcome = offline::advance(store, offline::Inputs { weather: Some(climate.manager()), ..Default::default() })
        .unwrap()
        .unwrap();
    climate.advance(&outcome);
    let mut words = Vec::new();
    climate.observe(store, |word| words.push(word));
    words
}

#[test]
fn constructed_weather_resumes_without_rebuilding_map_or_graph() {
    let source = Rc::new(WorldStore::new(World::new()));
    source.update(|world| world.restore_gameplay_seed(27));
    source.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            ticks_to_process: 10,
            ..world.saved_physics()
        })
    });
    let mut weather = Climate::install(&source, None).unwrap();
    let terrain = source.inspect(TerrainArchive::save).unwrap();
    let storms = weather.save(&source).unwrap();

    let target = Rc::new(WorldStore::new(World::new()));
    target.update(|world| {
        world.set_standalone_rate(1, 1.);
        world.install_legacy_physics(source.inspect(|world| world.saved_physics()));
    });
    target.update(|world| world.restore_gameplay_seed(source.inspect(|world| world.gameplay_seed())));
    let archive = TerrainArchive::decode(&terrain).unwrap();
    target.update(|world| archive.install(world)).unwrap();
    assert_eq!(target.inspect(TerrainArchive::save).unwrap(), terrain);
    let schedule = target.update(|sim_world| {
        StormSchedule::restore_checkpoint(&target, MANAGER, StormSchedule::default().max_storms, &storms, sim_world)
            .unwrap()
    });
    let mut restored = Climate { manager: WeatherManager::Installed { manager: MANAGER, schedule } };
    assert_eq!(restored.save(&target).unwrap(), storms);
    for _ in 0..10 {
        assert_eq!(tick(&source, &mut weather), tick(&target, &mut restored));
        assert_eq!(source.inspect(|world| world.gameplay_seed()), target.inspect(|world| world.gameplay_seed()));
    }
}

fn generated() -> WorldStore {
    generated_in(World::new())
}

fn generated_in(mut world: World) -> WorldStore {
    climate::install_map(&mut world);
    let map = world.map_mut().unwrap();
    map.fields.map_characteristics = MapCharacteristics::from_bits(33);
    map.fields.checksum_cursor = 8;
    map.set_player_count(3);
    for y in 0..12 {
        for x in 0..12 {
            let tile = map.tile_mut(x, y).unwrap();
            tile.set_height((x - y) as f32 * 0.25);
            tile.set_ai_value((x - 3 * y) as i8);
            tile.set_terrain_type(TerrainType::new(((x + 2 * y) % 5) as i32));
            tile.set_visibility_word(0, x as u32 | ((y as u32) << 16));
            tile.set_visibility_word(1, (x + y) as u32);
        }
    }
    map.terrain.create_flat_mesh(6, 6);
    map.terrain.set_z(6, 6, 2.75);
    map.terrain.set_texture_set(6, 6, 123);
    map.terrain.set_water_info(6, 6, 3);
    let store = WorldStore::new(world);
    climate::install_terrain(&store);
    store
}

#[test]
fn terrain_mesh_visibility_and_column_major_ai_data_survive_fresh_handles() {
    let source = generated();
    let bytes = source.inspect(TerrainArchive::save).unwrap();
    let mut world = World::new();
    // Otherwise both worlds number their tiles alike.
    world.skip_handles(9);
    let terrain = TerrainArchive::decode(&bytes).unwrap().install(&mut world).unwrap();
    let map = world.map().unwrap();
    assert_eq!((map.fields.map_characteristics.bits(), map.fields.checksum_cursor), (33, 8));
    assert_eq!(map.terrain.z(6, 6), 2.75);
    assert_eq!(map.terrain.tile(6, 6).texture_set_id, 123);
    assert_eq!(map.terrain.tile(6, 6).water_info, 3);
    source.inspect(|world| {
        let from = world.map().unwrap();
        for i in 0..144 {
            let a = from.tile_by_grid_index(i).unwrap();
            let b = map.tile_by_grid_index(i).unwrap();
            assert_ne!(a.key(), b.key());
            assert_eq!((a.height(), a.ai_value(), a.terrain_type()), (b.height(), b.ai_value(), b.terrain_type()));
            assert_eq!(a.visibility_words(), b.visibility_words());
        }
    });
    assert_eq!(TerrainArchive::save(&world).unwrap(), bytes);
    let target = WorldStore::new(world);
    for kind in [StormKind::Rain, StormKind::Snow] {
        let route = target.update(|sim_world| {
            StormRoute::choose_standalone(&target, kind.into(), PlayerId::new(1).unwrap(), &terrain, sim_world)
        });
        assert_eq!(route, StormRoute { start: [2, 6], goal: [10, 6] });
    }
}

#[test]
fn incomplete_or_occupied_terrain_never_replaces_a_destination() {
    let source = generated();
    let original = source.inspect(TerrainArchive::save).unwrap();
    let mut target = World::new();
    let mut damaged = original.clone();
    damaged.pop();
    assert!(TerrainArchive::decode(&damaged).is_err());
    let start = original.windows(4).position(|chunk| chunk == b"CMRG").unwrap();
    damaged = original.clone();
    damaged[start] ^= 1;
    assert!(TerrainArchive::decode(&damaged).unwrap().install(&mut target).is_err());
    assert!(target.map().is_none() && target.areas().is_empty());
    TerrainArchive::decode(&original).unwrap().install(&mut target).unwrap();
    assert!(TerrainArchive::decode(&original).unwrap().install(&mut target).is_err());
    assert_eq!(TerrainArchive::save(&target).unwrap(), original);
    target.map_mut().unwrap().tile_mut(0, 0).unwrap().add_unit_raw(ee_sim::ids::UnitHandle::from_u64(1).unwrap());
    assert!(TerrainArchive::save(&target).is_err());
    target.map_mut().unwrap().tile_mut(0, 0).unwrap().take_units();
}

fn add_seat(world: &mut World) -> PlayerId {
    let slot = PlayerId::new(2).unwrap();
    let mut seat = Box::new(ee_sim::world::Player::new());
    seat.rts.player_id = PlayerId::new(2).unwrap();
    world.set_player(slot, seat);
    slot
}

fn place_unit(world: &mut World, size: u32) -> ee_sim::ids::UnitId {
    use ee_sim::{
        ids::{SavedUnitId, TilePos},
        units::{kinds::ObjectKind, placement::link_in},
        world::Unit,
    };
    let slot = add_seat(world);
    let mut unit = Box::new(Unit::new(false));
    unit.rts.object_kind = ObjectKind::Unit;
    unit.rts.unit_id = SavedUnitId::from_parts(slot, 1).raw();
    unit.rts.player = Some(slot);
    unit.rts.is_valid = true;
    unit.rts.tile = Some(TilePos::new(11, 2));
    unit.rts.tile_xy = Some([11, 2]);
    let (key, handle) = world.units_mut().insert(unit, false);
    let u = world.units_mut().get_mut(key).unwrap();
    u.rts.tile_node = Some(key);
    u.tile_node = Some(Default::default());
    link_in(world, handle, ee_sim::world::unit::Before::Head);
    world.units_mut().add_holder(key);
    let seat = world.player_mut(slot).unwrap();
    seat.objects.first_unit = Some(handle);
    seat.objects.last_unit = seat.objects.first_unit;
    seat.rts.unit_count = 1;
    seat.buckets[1].first = Some(handle);
    seat.buckets[1].count = 1;
    let map = world.map_mut().unwrap();
    map.tile_mut(11, 2).unwrap().add_unit_raw(handle);
    if size != 0 {
        map.init_unit_regions(12u32.div_ceil(size), size as i32);
        // Ordinary units contribute the no-complex-unit sentinel.
        map.unit_regions_mut().unwrap().add(11 / size, 2 / size, None);
    }
    key
}

#[test]
fn occupied_maps_require_the_matching_full_archive_and_rebuild_empty_grids_first() {
    use offline::UnitArchive;
    for size in [0, 4, 5] {
        let source = generated();
        let empty = source.inspect(TerrainArchive::save).unwrap();
        let key = source.update(|w| place_unit(w, size));
        let units = source.inspect(UnitArchive::capture).unwrap();
        let bytes = source.inspect(|world| {
            assert!(TerrainArchive::save(world).is_err());
            let seat = UnitArchive::capture_player(world, PlayerId::new(2).unwrap()).unwrap();
            assert!(TerrainArchive::save_with_units(world, &seat).is_err());
            let bytes = TerrainArchive::save_with_units(world, &units).unwrap();
            assert!(TerrainArchive::decode_with_units(&bytes, &seat).is_err());
            bytes
        });
        source.update(|world| world.units_mut().get_mut(key).unwrap().unit.hit_points += 1);
        assert!(source.inspect(|world| TerrainArchive::save_with_units(world, &units)).is_err());

        let saved = UnitArchive::decode(&units.encode().unwrap()).unwrap();
        assert!(TerrainArchive::decode_with_units(&empty, &saved).is_err());
        assert!(TerrainArchive::decode(&bytes).is_err());
        let mut wrong = bytes.clone();
        wrong[5..9].copy_from_slice(&3i32.to_le_bytes());
        assert!(TerrainArchive::decode_with_units(&wrong, &saved).is_err());

        let mut target = World::new();
        add_seat(&mut target);
        TerrainArchive::decode_with_units(&bytes, &saved).unwrap().install(&mut target).unwrap();
        let map = target.map().unwrap();
        assert!(map.tile(11, 2).unwrap().is_units_empty());
        if size == 0 {
            assert!(map.unit_regions_ref().is_none());
        } else {
            let table = map.unit_regions_ref().unwrap();
            assert_eq!(table.size(), size as i32);
            assert_eq!(table.count(), 12usize.div_ceil(size as usize).pow(2));
            assert!(table.region(11 / size, 2 / size).unwrap().is_empty());
        }
        saved.install(&mut target).unwrap();
        let handle = target.units().first_placed().unwrap().key().unwrap();
        let map = target.map().unwrap();
        assert_eq!(map.tile(11, 2).unwrap().units(), vec![handle]);
        if let Some(table) = map.unit_regions_ref() {
            assert_eq!(table.region(11 / size, 2 / size).unwrap().as_slice(), &[None]);
        }
        assert_eq!(TerrainArchive::save_with_units(&target, &saved).unwrap(), bytes);
    }
}

#[test]
fn empty_combat_regions_survive_terrain_only_but_orphan_entries_are_rejected() {
    let source = generated();
    source.update(|world| world.map_mut().unwrap().init_unit_regions(3, 5));
    let bytes = source.inspect(TerrainArchive::save).unwrap();
    let mut target = World::new();
    TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    let grid = target.map().unwrap().unit_regions_ref().unwrap();
    assert_eq!((grid.count(), grid.size()), (9, 5));
    target.map_mut().unwrap().unit_regions_mut().unwrap().add(1, 1, None);
    assert!(TerrainArchive::save(&target).is_err());
    target.map_mut().unwrap().init_unit_regions(2, 5);
    assert!(TerrainArchive::save(&target).is_err());
}

#[test]
fn malformed_sub_sector_links_leave_the_destination_reusable() {
    let original = generated().inspect(TerrainArchive::save).unwrap();
    let start = original.windows(4).position(|b| b == b"CMRG").unwrap();
    // First weather node has one neighbor (#2), zero links, location
    // (2,6), no native geometry or area IDs, ID 1 and kind 1.
    let fields: Vec<_> = [1i32, 2, 0, 2, 6, 0, 0, 0, 1, 1].into_iter().flat_map(i32::to_le_bytes).collect();
    let at = start + original[start..].windows(fields.len()).position(|row| row == fields).unwrap();
    let mut wrong_parent = original.clone();
    // Before its neighbor list are the sector index and an empty sparse set.
    wrong_parent[at - 16..at - 12].copy_from_slice(&2i32.to_le_bytes());

    let mut bad_corner = original.clone();
    bad_corner[at + 8..at + 12].copy_from_slice(&1u32.to_le_bytes());
    // Reference an unknown sub-sector in a corner of a valid link to #2.
    bad_corner.splice(at + 12..at + 12, [2u32, u32::MAX, 0].into_iter().flat_map(u32::to_le_bytes));
    let len = (bad_corner.len() - start) as u32;
    bad_corner[start - 4..start].copy_from_slice(&len.to_le_bytes());

    let mut target = World::new();
    for bytes in [wrong_parent, bad_corner] {
        assert!(TerrainArchive::decode(&bytes).unwrap().install(&mut target).is_err());
        assert!(target.map().is_none() && target.areas().is_empty());
    }
    TerrainArchive::decode(&original).unwrap().install(&mut target).unwrap();
    assert_eq!(TerrainArchive::save(&target).unwrap(), original);
}

#[test]
fn sight_references_continue_across_mesh_restore_with_or_without_regions() {
    for spatial in [false, true] {
        let source = generated();
        source.update(|world| {
            let map = world.map_mut().unwrap();
            if spatial {
                map.init_unit_regions(3, 5);
            }
            map.terrain.reference_tile(6, 6);
            map.terrain.set_tile_reference_count(5, 6, u16::MAX);
        });
        let bytes = source.inspect(TerrainArchive::save).unwrap();
        assert!(bytes.starts_with(b"EETM\x03"));
        assert!(TerrainArchive::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(TerrainArchive::decode(&extra).is_err());
        let mut restored = World::new();
        TerrainArchive::decode(&bytes).unwrap().install(&mut restored).unwrap();
        assert_eq!(TerrainArchive::save(&restored).unwrap(), bytes);
        let advance = |world: &mut World| {
            let field = &mut world.map_mut().unwrap().terrain;
            field.dereference_tile(6, 6);
            field.reference_tile(5, 6);
            assert_eq!(field.tile(6, 6).reference_count, 1);
            assert_eq!(field.tile(5, 6).reference_count, 0);
            field.dereference_tile(6, 6);
        };
        source.update(advance);
        advance(&mut restored);
        let cleared = TerrainArchive::save(&restored).unwrap();
        assert_eq!(cleared, source.inspect(TerrainArchive::save).unwrap());
        assert_eq!(cleared[4], if spatial { 2 } else { 1 });
    }
}

fn diamond() -> WorldStore {
    let mut world = World::new();
    let mut map = Box::new(ee_sim::world::Map::new(1.));
    // Non-square mesh, so transposing the tile grid changes its corners.
    map.configure_dimensions(ee_sim::world::map::GridHeader { width: 7, height: 5, players: 3 });
    map.rts.b195620 = true;
    map.terrain.create_flat_mesh(7, 5);
    map.reserve_tiles(144);
    map.reset_grid(144);
    for y in 0..12 {
        for x in 0..12 {
            if map.terrain.is_valid_tile(x, y) {
                let (index, _) = map.take_next_tile(x as f32 - y as f32).unwrap();
                map.set_grid_slot(x as usize, y as usize, Some(index));
                let tile = map.tile_by_array_index_mut(index as usize).unwrap();
                tile.set_terrain_type(TerrainType::new(index as i32));
                tile.set_ai_value((3 * x + y) as i8);
                tile.set_visibility_word(1, index + 1);
            }
        }
    }
    map.fields.checksum_cursor = 97;
    map.tile_by_array_index_mut(143).unwrap().set_visibility_word(0, 19);
    world.install_map(map);
    let source = WorldStore::new(world);
    climate::install_terrain(&source);
    source
}

#[test]
fn native_diamond_restores_reserved_array_grid_positions_and_column_major_ai() {
    let source = diamond();
    for sight in [false, true] {
        if sight {
            source.update(|w| {
                let map = w.map_mut().unwrap();
                map.terrain.reference_tile(6, 6);
                map.init_unit_regions(3, 5);
            });
        }
        let bytes = source.inspect(TerrainArchive::save).unwrap();
        assert!(bytes.starts_with(b"EETM\x04"));
        let mut restored = World::new();
        TerrainArchive::decode(&bytes).unwrap().install(&mut restored).unwrap();
        let map = restored.map().unwrap();
        source.inspect(|w| {
            let old = w.map().unwrap();
            assert_eq!(map.fields, old.fields);
            assert_eq!(map.grid_len(), 144);
            assert_eq!(map.tile_array_len(), 144);
            assert_eq!(map.fields.next_tile, 82);
            for i in 0..144 {
                match (old.tile_by_grid_index(i), map.tile_by_grid_index(i)) {
                    (None, None) => continue,
                    (Some(a), Some(b)) => {
                        assert_eq!(old.array_index_of_handle(a.key()), map.array_index_of_handle(b.key()));
                        assert_eq!(a.ai_value(), b.ai_value());
                        assert_eq!(a.terrain_type(), b.terrain_type());
                        assert_eq!(a.visibility_words(), b.visibility_words());
                        assert_eq!(a.height(), b.height());
                    }
                    _ => panic!("diamond slot {i} changed"),
                }
            }
        });
        assert_eq!(TerrainArchive::save(&restored).unwrap(), bytes);
        assert_eq!(restored.map_mut().unwrap().take_next_tile(1.).unwrap().0, 82);
    }
}

#[test]
fn diamond_rejects_holes_corner_aliases_and_noncanonical_array_order() {
    for (x, index) in [(4, None), (0, Some(0)), (4, Some(1))] {
        let source = diamond();
        source.update(|w| w.map_mut().unwrap().set_grid_slot(x, 0, index));
        assert!(source.inspect(TerrainArchive::save).is_err());
    }
    let mut bytes = diamond().inspect(TerrainArchive::save).unwrap();
    bytes[9] = 4;
    assert!(TerrainArchive::decode(&bytes).is_err());
    bytes[9] = 0;
    // The mesh shape must agree with the RTS map's height and width.
    bytes[10 + 28..10 + 32].copy_from_slice(&6i32.to_le_bytes());
    assert!(TerrainArchive::decode(&bytes).is_err());
}

#[test]
fn sparse_images_preserve_order_aliases_and_one_hold_per_distinct_image() {
    use ee_sim::units::{
        obj_fields::{DoppelgangerObj, EeUnitsDopFields, ImageLink},
        tick_driver::offline::UnitArchive,
    };
    let source = generated();
    let (old, bytes, unit_bytes) = source.update(|world| {
        let key = place_unit(world, 4);
        let unit = world.units().key_of(key);
        let viewer = world.player(PlayerId::new(2).unwrap()).unwrap().handle();
        let base = EeUnitsDopFields {
            unit: ImageLink::to(unit),
            player: ImageLink::Live(viewer),
            tile: Some(9),
            is_complex: true,
        };
        let mut complex = DoppelgangerObj { base, ..Default::default() };
        complex.complex.frame = 42;
        complex.complex.is_foundation = true;
        complex.complex.tile_x = 9;
        complex.complex.packed_hit_points = i32::MIN | 37;
        complex.complex.scale = 1.25;
        complex.complex.transformation = ee_base::math::types::GeTransformation::IDENTITY;
        let first = world.register_doppelganger(complex);
        let second = world.register_doppelganger(DoppelgangerObj {
            base: EeUnitsDopFields { tile: None, is_complex: false, ..base },
            ..Default::default()
        });
        for (index, images) in [(2, vec![first, second]), (9, vec![second, first]), (143, vec![first])] {
            let tile = world.map_mut().unwrap().tile_by_array_index_mut(index).unwrap();
            for image in images {
                tile.add_doppelganger(image);
            }
        }
        world.units_mut().add_holder(key);
        assert!(TerrainArchive::capture_with_units(world).is_err());
        world.units_mut().add_holder(key);
        let (bytes, units) = TerrainArchive::capture_with_units(world).unwrap();
        assert_eq!(&bytes[..5], b"EETM\x05");
        assert!(TerrainArchive::decode(&bytes).is_err());
        (first, bytes, units.encode().unwrap())
    });
    let units = UnitArchive::decode(&unit_bytes).unwrap();
    let mut target = World::new();
    let slot = add_seat(&mut target);
    let dummy = target.register_doppelganger(Default::default());
    target.remove_doppelganger(dummy).unwrap();
    let decode = || TerrainArchive::decode_with_units(&bytes, &units).unwrap();
    assert!(decode().install(&mut target).is_err());
    assert!(target.map().is_none());
    decode().install_with_units(&mut target, &units).unwrap();
    let map = target.map().unwrap();
    let list = |index| map.tile_by_array_index(index).unwrap().doppelgangers();
    let [first, second] = list(2) else { panic!("expected two images") };
    assert_ne!(old, *first);
    assert_ne!(first, second);
    assert_eq!(list(9), &[*second, *first]);
    assert!(list(10).is_empty());
    assert_eq!(list(143), &[*first]);
    let restored = target.doppelganger(*first).unwrap();
    let unit = target.units().first_placed().unwrap();
    assert_eq!(restored.base.unit.live(), unit.key());
    assert_eq!(restored.base.player, ImageLink::Live(target.player(slot).unwrap().handle()));
    assert_eq!(restored.base.tile, Some(9));
    assert_eq!(restored.complex.frame, 42);
    assert!(restored.complex.is_foundation);
    assert_eq!(restored.hit_points(), 37);
    assert_eq!(target.doppelganger(*second).unwrap().base.tile, None);
    assert_eq!(unit.reference_count, 4);
    assert_eq!(TerrainArchive::save_with_units(&target, &units).unwrap(), bytes);
    let mut invalid = bytes.clone();
    let last = invalid.len() - 4;
    invalid[last..].copy_from_slice(&99u32.to_le_bytes());
    assert!(TerrainArchive::decode_with_units(&invalid, &units).is_err());
    assert!(TerrainArchive::decode_with_units(&bytes[..last], &units).is_err());

    // This fixture has no source class. Deriving a footprint from the
    // source would leave all five aliases pointing at retired generations.
    let (first, second) = (*first, *second);
    target.set_standalone_rate(4, 1.);
    let store = WorldStore::new(target);
    use ee_sim::units::dm_body::{game::Game, ImageSweep};
    let sweep = store.inspect(|w| ImageSweep::prepare(w, w.player_key(slot)));
    store.update(|sim_world| sweep.apply(&mut Game::for_owner(&store), sim_world));
    store.inspect(|w| {
        assert!(w.doppelganger(first).is_none() && w.doppelganger(second).is_none());
        for index in [2, 9, 143] {
            assert!(w.map().unwrap().tile_by_array_index(index).unwrap().doppelgangers().is_empty());
        }
        assert_eq!(w.units().first_placed().unwrap().reference_count, 2);
        let empty = TerrainArchive::save_with_units(w, &units).unwrap();
        assert_ne!(&empty[..5], b"EETM\x05");
    });
}

#[test]
fn a_terrain_image_can_be_the_last_holder_of_a_depleted_tree() {
    use ee_sim::{
        game_ids::ResourceType,
        ids::{ClassId, SavedUnitId, TilePos},
        unit_ids::EEUnitCategory,
        units::{
            ffi::UnitLookup,
            kinds::ObjectKind,
            obj_fields::{DoppelgangerObj, EeUnitsDopFields, ImageLink},
            tick_driver::offline::UnitArchive,
        },
        world::{Unit, UnitClass},
    };
    const TREE: ClassId = ClassId::new(339);
    fn install_tree_class(world: &mut World) {
        let mut class = UnitClass::new();
        class.fields.unit_type = TREE;
        class.fields.category = EEUnitCategory::kUnitCategoryResource;
        world.unit_classes_mut().insert(TREE, class);
    }
    let seat = PlayerId::new(2).unwrap();
    let tree = SavedUnitId::from_parts(seat, 53);
    let (grid, rows) = generated().update(|world| {
        place_unit(world, 4);
        install_tree_class(world);
        let mut unit = Box::new(Unit::new(false));
        unit.rts.object_kind = ObjectKind::Unit;
        unit.rts.unit_id = tree.raw();
        unit.rts.player = Some(seat);
        unit.rts.tile_xy = Some([2, 1]);
        unit.unit.unit_class = Some(TREE);
        unit.unit.resource_type = ResourceType::WOOD;
        let (key, handle) = world.units_mut().insert(unit, false);
        let viewer = world.player(seat).unwrap().handle();
        let image = world.register_doppelganger(DoppelgangerObj {
            base: EeUnitsDopFields {
                tile: Some(9),
                unit: ImageLink::Live(handle),
                player: ImageLink::Live(viewer),
                is_complex: false,
            },
            ..Default::default()
        });
        world.map_mut().unwrap().tile_by_array_index_mut(9).unwrap().add_doppelganger(image);
        world.units_mut().add_holder(key);
        let (grid, units) = TerrainArchive::capture_with_units(world).unwrap();
        // Only a load publishes a lookup-only ID. Mark the detached tree
        // retired, so only the image can keep it alive on installation.
        let mut rows = b"EEUX".to_vec();
        rows.extend(units.encode().unwrap());
        rows.extend(1u32.to_le_bytes());
        rows.extend(tree.raw().to_le_bytes());
        (grid, rows)
    });
    assert_eq!(UnitArchive::decode(&rows).err(), Some("unretained ghost"));
    let (terrain, units) = TerrainArchive::decode_pair(&grid, &rows).unwrap();
    let mut target = World::new();
    add_seat(&mut target);
    install_tree_class(&mut target);
    assert_eq!(units.install(&mut target), Err("unretained ghost"));
    assert!(target.units().is_empty());
    terrain.install_with_units(&mut target, &units).unwrap();
    let handle = UnitLookup::Live.resolve_in(&target, tree.raw()).unwrap();
    let source = target.units().get_by_handle(handle).unwrap();
    assert_eq!(source.rts.tile, Some(TilePos::new(2, 1)));
    assert!(source.rts.is_queued_for_delete && !source.rts.is_valid);
    assert_eq!(source.reference_count, 1);
    let images = target.map().unwrap().tile_by_array_index(9).unwrap().doppelgangers();
    assert_eq!(images.len(), 1);
    assert_eq!(target.doppelganger(images[0]).unwrap().base.unit.live(), Some(handle));
    let (saved, restored) = TerrainArchive::capture_with_units(&target).unwrap();
    assert_eq!(saved, grid);
    assert_eq!(restored.encode().unwrap(), rows);

    // A valid image of a different unit cannot retain this tree.
    let mut wrong = grid;
    let offset = wrong.len() - 8;
    assert_eq!(&wrong[offset..offset + 4], &tree.raw().to_le_bytes());
    wrong[offset..offset + 4].copy_from_slice(&SavedUnitId::from_parts(seat, 1).raw().to_le_bytes());
    assert_eq!(TerrainArchive::decode_pair(&wrong, &rows).err(), Some("unretained ghost"));
}

#[test]
fn terrain_images_rebind_observed_graphics_by_slot_and_media_id() {
    use ee_sim::{
        geom::graphic_store::GraphicDefinition,
        ids::GraphicObjectHandle,
        units::obj_fields::{DoppelgangerObj, EeUnitsDopFields, ImageLink},
    };

    fn graphic(world: &mut World, media: i32) -> GraphicObjectHandle {
        let mut row = GraphicDefinition::default();
        row.fields.media_index = media;
        let mut table = world.shared.graphics.next_table();
        let handle = table.push(row).unwrap();
        world.install_graphics(table);
        let mut data = (**world.data()).clone();
        data.media = vec![0, handle.raw()];
        world.install_data(data.into());
        handle
    }

    let mut world = World::new();
    let observed = graphic(&mut world, 401);
    let source = generated_in(world);
    let (old, bytes, units) = source.update(|world| {
        let key = place_unit(world, 4);
        let mut image = DoppelgangerObj {
            base: EeUnitsDopFields {
                unit: ImageLink::to(world.units().key_of(key)),
                player: ImageLink::Live(world.player(PlayerId::new(2).unwrap()).unwrap().handle()),
                tile: Some(9),
                is_complex: true,
            },
            ..Default::default()
        };
        image.complex.model = ImageLink::to(GraphicObjectHandle::from_raw(77));
        image.complex.frame = 21;
        let id = world.register_doppelganger(image);
        world.map_mut().unwrap().tile_by_array_index_mut(9).unwrap().add_doppelganger(id);
        world.units_mut().add_holder(key);
        assert!(TerrainArchive::capture_with_units(world).is_err());
        world.doppelganger_mut(id).unwrap().complex.model = ImageLink::Live(observed);
        let (bytes, units) = TerrainArchive::capture_with_units(world).unwrap();
        (observed, bytes, units)
    });
    assert_eq!(&bytes[..5], b"EETM\x06");
    let decode = || TerrainArchive::decode_with_units(&bytes, &units).unwrap();
    let mut target = World::new();
    add_seat(&mut target);
    assert!(decode().install_with_units(&mut target, &units).is_err());
    assert!(target.map().is_none());
    graphic(&mut target, 402);
    assert!(decode().install_with_units(&mut target, &units).is_err());
    assert!(target.map().is_none());
    let local = graphic(&mut target, 401);
    assert_ne!(old, local);
    decode().install_with_units(&mut target, &units).unwrap();
    let id = target.map().unwrap().tile_by_array_index(9).unwrap().doppelgangers()[0];
    let appearance = &target.doppelganger(id).unwrap().complex;
    assert_eq!(appearance.model, ImageLink::Live(local));
    assert_eq!(appearance.frame, 21);
    assert_eq!(TerrainArchive::save_with_units(&target, &units).unwrap(), bytes);
    assert!(TerrainArchive::decode_with_units(&bytes[..bytes.len() - 1], &units).is_err());
    let mut legacy = bytes;
    legacy[4] = 5;
    assert!(TerrainArchive::decode_with_units(&legacy, &units).is_err());
}

#[test]
fn free_camera_placement_uses_editor_rules_but_still_requires_all_four_neighbours() {
    use ee_sim::units::uu_ffi::can_place_at;
    let source = diamond();
    source.update(|w| {
        w.set_standalone_rate(1, 1.);
        w.map_mut().unwrap().tile_mut(6, 6).unwrap().set_terrain_type(TerrainType::LAND);
        let camera = ee_data::known::unit::X_CAMERA_OBJECT;
        let at = [6.5, 6.5, 0.];
        assert!(can_place_at(w, true, None, camera, at, [6, 6]));
        assert!(!can_place_at(w, false, None, camera, at, [6, 6]));
        assert!(!can_place_at(w, true, None, camera, at, [-1, 6]));
    });
}

#[test]
fn the_recorded_ground_line_distinguishes_no_tile_from_a_tile_without_a_wall() {
    use ee_sim::units::{
        uu_ffi::line_blocked_in,
        uu_line::{LineResult, WallProbe},
    };
    let source = diamond();
    source.update(|w| {
        w.set_standalone_rate(1, 1.);
        assert_eq!(line_blocked_in(w, [-1, 6], [6, 6]), LineResult::default());
        let adjacent = line_blocked_in(w, [7, 6], [6, 6]);
        assert_eq!(adjacent.wall, WallProbe::Unchecked);
        assert_eq!(adjacent.last, [7, 6]);
        let across = line_blocked_in(w, [7, 6], [5, 6]);
        assert_eq!(across.wall, WallProbe::Checked(None));
        assert_eq!(across.last, [6, 6]);
    });
}

#[test]
fn a_restored_diamond_has_the_same_editor_sites_and_line_answers() {
    use ee_sim::units::uu_ffi::{can_place_at, line_blocked_in};
    let source = diamond();
    let survey = |w: &mut World| {
        w.set_standalone_rate(1, 1.);
        let camera = ee_data::known::unit::X_CAMERA_OBJECT;
        let mut results = Vec::new();
        for y in 0..12 {
            for x in 0..12 {
                let site = can_place_at(w, true, None, camera, [x as f32 + 0.5, y as f32 + 0.5, 0.0], [x, y]);
                results.push((site, line_blocked_in(w, [6, 6], [x, y])));
            }
        }
        results
    };
    let expected = source.update(survey);
    let bytes = source.inspect(TerrainArchive::save).unwrap();
    let mut restored = World::new();
    TerrainArchive::decode(&bytes).unwrap().install(&mut restored).unwrap();
    assert!(expected.iter().any(|(allowed, _)| *allowed));
    assert!(expected.iter().any(|(allowed, _)| !*allowed));
    assert_eq!(survey(&mut restored), expected);
}

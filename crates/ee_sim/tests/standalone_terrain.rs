//! Generated terrain is restored before the weather manager and its routes.
#[path = "../examples/support/climate.rs"]
mod climate;

use climate::{Climate, MANAGER};
use ee_sim::{
    app::storm::{StormRoute, StormSchedule, STORM_RAIN, STORM_SNOW},
    ids::PlayerId,
    units::tick_driver::{
        offline::{self, TerrainArchive},
        WeatherManager,
    },
    world::{effect_store::EffectStore, game_hooks::WorldStore},
    World,
};
use std::sync::Arc;

fn tick(store: &Arc<WorldStore>, climate: &mut Climate) -> Vec<u32> {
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
    let source = Arc::new(WorldStore::new(World::new()));
    let mut effects = EffectStore::new();
    effects.activate(&source.shared().effect_handles);
    source.shared().random.set_seed(27);
    source.shared().clock.update(|c| c.mTicksToProcess = 10);
    let mut weather = Climate::install(&source, None).unwrap();
    let terrain = source.inspect(TerrainArchive::save).unwrap();
    let storms = weather.save(&source).unwrap();

    let target = Arc::new(WorldStore::new(World::new()));
    let mut restored_effects = EffectStore::new();
    restored_effects.set_last_handle(effects.last_handle());
    restored_effects.activate(&target.shared().effect_handles);
    target.shared().clock.set_standalone_rate(1, 1.);
    target.shared().clock.update(|c| *c = source.shared().clock.saved());
    target.shared().random.set_seed(source.shared().random.seed());
    let archive = TerrainArchive::decode(&terrain).unwrap();
    target.update(|world| archive.install(world)).unwrap();
    assert_eq!(target.inspect(TerrainArchive::save).unwrap(), terrain);
    let schedule =
        StormSchedule::restore_checkpoint(&target, MANAGER, StormSchedule::default().max_storms, &storms).unwrap();
    let mut restored = Climate { manager: WeatherManager::Installed { manager: MANAGER, schedule } };
    assert_eq!(restored.save(&target).unwrap(), storms);
    for _ in 0..10 {
        assert_eq!(tick(&source, &mut weather), tick(&target, &mut restored));
        assert_eq!(source.shared().random.seed(), target.shared().random.seed());
    }
}

fn generated() -> WorldStore {
    let mut world = World::new();
    climate::install_map(&mut world);
    let map = world.map_mut().unwrap();
    map.fields.mMapCharacteristics = 33;
    map.fields.mChecksumCursor = 8;
    map.set_player_count(3);
    for y in 0..12 {
        for x in 0..12 {
            let tile = map.tile_mut(x, y).unwrap();
            tile.set_height((x - y) as f32 * 0.25);
            tile.set_ai_value((x - 3 * y) as i8);
            tile.set_terrain_type(((x + 2 * y) % 5) as i32);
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
    let terrain = TerrainArchive::decode(&bytes).unwrap().install(&mut world).unwrap();
    let map = world.map().unwrap();
    assert_eq!((map.fields.mMapCharacteristics, map.fields.mChecksumCursor), (33, 8));
    assert_eq!(map.terrain.z(6, 6), 2.75);
    assert_eq!(map.terrain.tile(6, 6).texture_set_id, 123);
    assert_eq!(map.terrain.tile(6, 6).water_info, 3);
    source.inspect(|world| {
        let from = world.map().unwrap();
        for i in 0..144 {
            let a = from.tile_by_grid_index(i).unwrap();
            let b = map.tile_by_grid_index(i).unwrap();
            assert_ne!(a.as_handle(), b.as_handle());
            assert_eq!((a.height(), a.ai_value(), a.terrain_type()), (b.height(), b.ai_value(), b.terrain_type()));
            assert_eq!(a.visibility_words(), b.visibility_words());
        }
    });
    assert_eq!(TerrainArchive::save(&world).unwrap(), bytes);
    let target = WorldStore::new(world);
    for kind in [STORM_RAIN, STORM_SNOW] {
        let route = StormRoute::choose_standalone(
            &target,
            kind.into(),
            &target.shared().random,
            PlayerId::new(1).unwrap(),
            &terrain,
        );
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
    target.map_mut().unwrap().tile_mut(0, 0).unwrap().add_unit_raw(1);
    assert!(TerrainArchive::save(&target).is_err());
    target.map_mut().unwrap().tile_mut(0, 0).unwrap().take_units();
}

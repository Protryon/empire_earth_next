//! Set EE_SIM_TERRAIN_SAVE to one or more current EE-SIM oracle saves
//! separated by the platform path separator (as in PATH).
//! This isolates the native mesh and graph from a running match. The graph
//! request uses all saved terrain kinds. Texture rules, building images,
//! units and towns require a loaded game catalog and are outside this fixture.
use ee_base::fs::{field_io::FileFieldIo, Chunk, FsFile, MemoryBuffer};
use ee_sim::{
    app::storm::StormSchedule,
    astar::{
        cm::EeAStarCmRecord,
        cm_file, pm,
        request::{take_completed, EePathAsgFlags},
    },
    units::{map_save::diamond_rows, tick_driver::offline::TerrainArchive, world_save},
    world::{game_hooks::WorldStore, Map},
    World,
};

#[path = "support/advance_paths.rs"]
mod advance_paths;

fn buffer(bytes: &[u8]) -> MemoryBuffer {
    MemoryBuffer::over(bytes.into(), 1024, true)
}

// In current native saves TileTypes is the last variable-length world
// section. Work back from the six fixed trailer bytes so an unrelated
// unit or technology record cannot be mistaken for a run.
fn terrain_types(world: &[u8], side: u32) -> Vec<i32> {
    let cells = (side * side) as usize;
    let mut types = Vec::with_capacity(cells);
    let mut end = world.len() - 6;
    while types.len() < cells {
        let run = u32::from_le_bytes(world[end - 8..end - 4].try_into().unwrap()) as usize;
        let kind = i32::from_le_bytes(world[end - 4..end].try_into().unwrap());
        assert!((1..=cells - types.len()).contains(&run));
        types.resize(types.len() + run, kind);
        end -= 8;
    }
    assert_eq!(world[end - 4..end], side.to_le_bytes());
    types.reverse();
    types
}

struct Native {
    map: Box<MemoryBuffer>,
    regions: Vec<u8>,
    types: Vec<i32>,
    speed: f32,
    physics: Vec<u8>,
    weather: Vec<u8>,
}

fn world_speed(world: &[u8]) -> f32 {
    let mut input = buffer(world);
    for _ in 0..input.read_u32().unwrap() {
        for _ in 0..input.read_u32().unwrap() {
            input.read_u32().unwrap();
        }
    }
    // Wonders, time of day, spare byte, zoom, population cap.
    input.read_value(&mut [0; 17]).unwrap();
    input.read_f32().unwrap()
}

fn chunks(save: &[u8]) -> Native {
    // Current port saves start with a variable-length header, followed
    // by a checksum chunk (0.25x or later). Same marker as savefile.py.
    assert_eq!(u32::from_le_bytes(save[..4].try_into().unwrap()) as usize, save.len() - 4);
    let start = save
        .windows(12)
        .position(|b| {
            b[..4] == [0; 4]
                && (250..300).contains(&u32::from_le_bytes(b[4..8].try_into().unwrap()))
                && b[8..] == 1u32.to_le_bytes()
        })
        .unwrap();
    let mut file = buffer(&save[start..]);
    let mut map = None;
    let mut terrain = None;
    let mut physics = None;
    loop {
        let mut chunk = Chunk::new();
        chunk.load_from_file(&mut file).unwrap();
        match chunk.tag {
            4 => map = chunk.data,
            7 => {
                let world = chunk.payload().unwrap().contents();
                let at = world.windows(4).position(|tag| tag == b"CMRG").expect("saved native path regions");
                let regions = cm_file::load(&mut buffer(&world[at - 4..])).unwrap();
                let side = u32::from_le_bytes(regions[8..12].try_into().unwrap());
                terrain = Some((regions, terrain_types(world, side), world_speed(world)));
            }
            8 => physics = Some(chunk.payload().unwrap().contents().to_vec()),
            12 => {
                let (regions, types, speed) = terrain.unwrap();
                return Native {
                    map: map.unwrap(),
                    regions,
                    types,
                    speed,
                    physics: physics.unwrap(),
                    weather: chunk.payload().unwrap().contents().to_vec(),
                };
            }
            _ => {}
        }
    }
}

fn terrain(file: &mut MemoryBuffer) -> Box<Map> {
    file.set_open(true);
    let width = file.read_i32().unwrap();
    let height = file.read_i32().unwrap();
    let players = file.read_u32().unwrap();
    let mut map = Box::new(Map::new(1.));
    map.configure_dimensions(width, height, players);
    map.rts.mB195620 = true;
    let side = width + height;
    let len = (side * side) as usize;
    map.reserve_tiles(len);
    map.reset_grid(len);
    for (y, (left, right)) in diamond_rows(side, height).into_iter().enumerate() {
        for x in left..=right {
            let (index, _) = map.take_next_tile(file.read_f32().unwrap()).unwrap();
            map.set_grid_slot(x as usize, y, Some(index));
            for word in map.tile_by_array_index_mut(index as usize).unwrap().visibility_words_mut() {
                *word = file.read_u32().unwrap();
            }
            // EETile saves a list of unit/viewer pairs, with a transform,
            // seven model fields and a foundation flag for complex images.
            for _ in 0..file.read_u32().unwrap() {
                let complex = file.read_bool().unwrap();
                file.read_u32().unwrap();
                file.read_u32().unwrap();
                if complex {
                    ee_data::value_codecs::transform_load(file).unwrap();
                    file.read_value(&mut [0; 7 * 4 + 1]).unwrap();
                }
            }
        }
    }
    map.terrain.load(&mut FileFieldIo(&mut *file), &[1; 256]).unwrap();
    map.fields.mU195650 = file.read_u32().unwrap();
    map.fields.mMapCharacteristics = file.read_u32().unwrap();
    map.fields.mU19565C = file.read_u32().unwrap();
    assert_eq!(file.position() as usize, file.contents().len());
    map
}

#[test]
fn native_diamond_path_resumes_from_a_saved_match() {
    let Some(paths) = std::env::var_os("EE_SIM_TERRAIN_SAVE") else { return };
    for path in std::env::split_paths(&paths) {
        eprintln!("Checking native mesh and route from {}", path.display());
        replay(&std::fs::read(path).unwrap());
    }
}

fn replay(bytes: &[u8]) {
    let Native { mut map, regions, types, speed, physics, weather } = chunks(bytes);
    let mut source = World::new();
    let handle = source.install_map(terrain(&mut map));
    world_save::restore_terrain(&mut source, handle, &types);
    let (_, runs) = world_save::terrain_runs(&source, handle);
    assert!(runs.into_iter().flat_map(|(count, kind)| std::iter::repeat_n(kind, count as usize)).eq(types));
    let mut record = EeAStarCmRecord::new();
    let loaded = record.restore_loaded_in(&mut source, &regions).unwrap();
    record.finish_region_restore(loaded);
    let side = record.width as i32;
    let repairs = record.tables().sector_tiles.len();
    eprintln!("Native sectors awaiting repair: {repairs}");
    pm::install_standalone(&mut source, record);
    let bytes = TerrainArchive::save(&source).unwrap();
    let mut target = World::new();
    TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    // Chunk 2 contains the initial match seed. The stream at save time
    // comes from the physics chunk, alongside the current tick and debt.
    let counters = source.restore_native_clock(&physics, speed).unwrap();
    assert_eq!(counters[7], source.shared.clock.saved().mCurrentTick);
    assert_eq!(source.shared.random.seed(), u32::from_le_bytes(physics[..4].try_into().unwrap()));
    let clock = source.checkpoint_clock().unwrap();
    target.restore_clock(&clock).unwrap();
    assert_eq!(target.checkpoint_clock().unwrap(), clock);
    // Ask for a route across the diamond. A graph search normally stops
    // after 15 expansions, before reaching this opposite coast.
    let source = WorldStore::new(source);
    let target = WorldStore::new(target);
    // These oracle saves use the normal cap, with no active weather effects.
    let mut schedule = StormSchedule::restore_native(&source, 1, true, 3, &weather, &[]).unwrap();
    if repairs != 0 {
        // The native path manager is outside this fixture. Arm its queued
        // batches for one millisecond after the restored simulation clock.
        pm::call(&source, pm::PathCall::SetRegionUpdates { on: true, now: true });
    }
    let request = issue(&source, (0, side / 2), (side - 1, side / 2), true);
    assert!(source.update(|w| take_completed(w, request)).is_none(), "expected a pending coast-to-coast search");
    let pending = schedule.checkpoint_with_routes(&source, 1, &[(9, request)]).unwrap();
    let (mut restored, requests) =
        StormSchedule::restore_checkpoint_with_requests(&target, 2, schedule.max_storms, &pending).unwrap();
    assert_eq!(restored.checkpoint_with_routes(&target, 2, &[(9, requests[&9])]).unwrap(), pending);
    for _ in 0..32 {
        for store in [&source, &target] {
            let mut tick = pm::PathUpdate::begin(store).unwrap();
            assert!(tick.run().is_none());
        }
        let live = source.update(|w| take_completed(w, request));
        let replayed = target.update(|w| take_completed(w, requests[&9]));
        assert_eq!(live, replayed);
        if let Some(path) = live {
            assert!(path.len() > 1);
            resume_repairs(&source, &target, repairs);
            let now = source.shared().clock.saved().mGameTime as u32;
            let before = source.shared().random.seed();
            for (store, manager, sweep) in [(&source, 1, &mut schedule), (&target, 2, &mut restored)] {
                assert!(ee_sim::world::environment::Storms::advance_storms(
                    store,
                    manager,
                    now,
                    &store.shared().recording,
                    sweep
                )
                .is_empty());
            }
            assert_eq!(schedule, restored);
            assert_ne!(source.shared().random.seed(), before);
            assert_eq!(source.shared().random.seed(), target.shared().random.seed());
            assert_eq!(schedule.next_step, now + ee_base::math::um::lrintf(speed * schedule.interval as f32) as u32);
            return;
        }
    }
    panic!("native graph did not finish");
}

fn resume_repairs(source: &WorldStore, target: &WorldStore, repairs: usize) {
    let start = source.shared().clock.saved().mGameTime;
    for round in 0..repairs {
        let time = start + round as i32 * 100;
        for now in [time, time + 1] {
            for store in [source, target] {
                advance_paths::at(store, now);
            }
            let remaining = repairs - round - usize::from(now > time);
            let graph = source.inspect(TerrainArchive::save).unwrap();
            assert!(graph == target.inspect(TerrainArchive::save).unwrap(), "sector graph at {now}ms");
            let land = source.inspect(pm::land::checkpoint).unwrap();
            assert_eq!(land, target.inspect(pm::land::checkpoint).unwrap());
            assert_eq!(land.starts_with(b"LR02"), remaining > 0);
            let mut replay = World::new();
            replay.shared.clock.set_standalone_rate(1, 1.);
            let record = TerrainArchive::decode(&graph).unwrap().install(&mut replay).unwrap();
            assert_eq!(record.tables().sector_tiles.len(), remaining);
            pm::land::restore(&mut replay, &land).unwrap();
        }
    }
}

fn issue(store: &WorldStore, from: (i32, i32), to: (i32, i32), permit_gates: bool) -> u64 {
    let mut flags = [true; 17];
    flags[14] = permit_gates;
    pm::call(
        store,
        pm::PathCall::RequestPath {
            from,
            to,
            player: 1,
            flags: EePathAsgFlags { player: 1, flags },
            kind: 1,
            revs: 2000,
            modifier: None,
            unlimited: false,
        },
    )
    .request()
}

#[test]
fn a_gate_requires_a_static_pass_mask_while_the_search_is_pending() {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::astar::continent_grid::TilePoint;
    // A 36-node chain outlives the first 15 expansions, so the request
    // must resume and cannot be serialized as an already finished path.
    for permit in [false, true] {
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 6;
        map.reserve_tiles(36);
        map.reset_grid(36);
        for i in 0..36 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(i % 6, i / 6, Some(index));
        }
        let mut world = World::new();
        world.install_map(map);
        let links: Vec<_> = (2u16..=37).map(|id| [id]).collect();
        let nodes: Vec<_> = links
            .iter()
            .enumerate()
            .map(|(i, next)| {
                let point = [(i / 6) as i32, (i % 6) as i32];
                StormSector {
                    center: point,
                    location: point,
                    kind: if i == 26 { 14 } else { 1 },
                    neighbors: if i == 35 { &[] } else { next },
                }
            })
            .collect();
        StormTerrain {
            continents: &[StormContinent { category: 1, tiles: &[TilePoint { x: 5, y: 5 }] }],
            sectors: &nodes,
            grid: &(1..=36).collect::<Vec<_>>(),
        }
        .install(&mut world)
        .unwrap();
        world.shared.clock.set_standalone_rate(1, 1.);
        world.storms.install_manager(1);
        let store = WorldStore::new(world);
        let request = issue(&store, (0, 0), (5, 5), permit);
        assert!(store.update(|w| take_completed(w, request)).is_none());
        assert_eq!(StormSchedule::default().checkpoint_with_requests(&store, 1, &[(8, request)]).is_ok(), permit);
    }
}

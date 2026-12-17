//! Run with EE_SIM_TERRAIN_SAVE pointing at a current EE-SIM oracle save.
//! This isolates the native mesh and graph from a running match. The graph
//! request uses all terrain kinds. Texture-to-movement rules, building images,
//! units and towns require a loaded game catalog and are outside this fixture.
use ee_base::fs::{field_io::FileFieldIo, Chunk, FsFile, MemoryBuffer};
use ee_sim::{
    app::storm::StormSchedule,
    astar::{
        cm::EeAStarCmRecord,
        cm_file, pm,
        request::{take_completed, EePathAsgFlags},
    },
    units::{map_save::diamond_rows, tick_driver::offline::TerrainArchive},
    world::{game_hooks::WorldStore, Map},
    World,
};

fn buffer(bytes: &[u8]) -> MemoryBuffer {
    MemoryBuffer::over(bytes.into(), 1024, true)
}

fn chunks(save: &[u8]) -> (Box<MemoryBuffer>, Vec<u8>) {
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
    loop {
        let mut chunk = Chunk::new();
        chunk.load_from_file(&mut file).unwrap();
        match chunk.tag {
            4 => map = chunk.data,
            7 => {
                let world = chunk.payload().unwrap().contents();
                let at = world.windows(4).position(|tag| tag == b"CMRG").expect("saved native path regions");
                let regions = cm_file::load(&mut buffer(&world[at - 4..])).unwrap();
                return (map.unwrap(), regions);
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
    let Some(path) = std::env::var_os("EE_SIM_TERRAIN_SAVE") else { return };
    let (mut map, regions) = chunks(&std::fs::read(path).unwrap());
    let mut source = World::new();
    source.install_map(terrain(&mut map));
    let mut record = EeAStarCmRecord::new();
    let loaded = record.restore_loaded_in(&mut source, &regions).unwrap();
    record.finish_region_restore(loaded);
    let side = record.width as i32;
    pm::install_standalone(&mut source, record);
    let bytes = TerrainArchive::save(&source).unwrap();
    let mut target = World::new();
    TerrainArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    assert_eq!(TerrainArchive::save(&target).unwrap(), bytes);
    // Ask for a route across the diamond. A graph search normally stops
    // after 15 expansions, before reaching this opposite coast.
    let source = WorldStore::new(source);
    let target = WorldStore::new(target);
    for store in [&source, &target] {
        store.shared().clock.set_standalone_rate(1, 1.);
    }
    source.update(|world| world.storms.install_manager(1));
    let request = pm::call(
        &source,
        pm::PathCall::RequestPath {
            from: (0, side / 2),
            to: (side - 1, side / 2),
            player: 1,
            flags: EePathAsgFlags { player: 1, flags: [true; 17] },
            kind: 1,
            revs: 2000,
            modifier: None,
            unlimited: false,
        },
    )
    .request();
    assert!(source.update(|w| take_completed(w, request)).is_none(), "expected a pending coast-to-coast search");
    let schedule = StormSchedule::default();
    let pending = schedule.checkpoint_with_requests(&source, 1, &[(9, request)]).unwrap();
    let (restored, requests) =
        StormSchedule::restore_checkpoint_with_requests(&target, 2, schedule.max_storms, &pending).unwrap();
    assert_eq!(restored.checkpoint_with_requests(&target, 2, &[(9, requests[&9])]).unwrap(), pending);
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
            return;
        }
    }
    panic!("native graph did not finish");
}

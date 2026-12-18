//! The map and media records used by a single random map attempt.
use super::db_media::{self, EeGameCliff};
use super::map_more as mx;
use super::records as rec;
use ee_base::fs::spec::TempSpec;
use ee_base::ustring::startup_path;
use ee_base::ustring::UString;
use ee_sim::rmap::game::EeRmapGameTerrainInfo;
use ee_sim::rmap::generator::Step;
use ee_sim::rmap::object::{sort_generators, Generator, GeneratorCatalog, MapGame, RandomMap, World};
use ee_sim::rmap::rmv::{script_generator, script_name};

struct RmapWorld<'a> {
    owner: &'a crate::sim_world::WorldCell,
    map: usize,
    directory: Vec<u8>,
    // Each attempt and every nested include sees the same first result, including a missing file.
    inputs: std::cell::RefCell<std::collections::BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
}

fn startup(directory: bool) -> UString {
    startup_path(directory)
}

/// `EERandomMap::CreateRandomMap` for `options`, `players`, `local_index`, `generator`, `seed`, `map`.
pub(crate) fn create_random_map(
    owner: &crate::sim_world::WorldCell,
    start_epoch: i32,
    players: &[usize],
    local_index: u32,
    generator: Option<&ee_sim::rmap::object::Generator>,
    (seed, map): (u32, usize),
    out_location: &mut [f32; 3],
    sim_world: &mut ee_sim::World,
) -> i32 {
    let mut directory = startup(false).bytes().to_vec();
    directory.extend_from_slice(startup(true).bytes());
    directory.extend_from_slice(b"Data\\Random Map Scripts\\");
    let Some(generator) = generator else {
        ee_base::error::verify("EERandomMap.cpp", 1340, "a[0] != 0");
        return 7;
    };
    let Some(script) = generator.default_script() else { return 7 };
    let game = RmapWorld { owner, map, directory, inputs: Default::default() };
    let world = World { owner, game: &game, players, map };
    let mut attempts = 0;
    let mut seed = seed;
    loop {
        let mut generator = Box::<RandomMap>::default();
        let finish = game.start_profile("EERandomMap::CreateRandomMap processing");
        generator.terrain_names = game.terrain_names();
        let grid = {
            let w = &mut *sim_world;
            generator.bind(w, map as u64)
        };
        let size = game
            .script_size(grid.height())
            .expect("Verification failure (no map size of the rules holds the map: EERandomMap.cpp 1735)");
        generator.initialize_values(&grid, seed, players.len(), start_epoch, size);
        generator.cliff_names = game.cliff_names();
        let options = if script == b"Age of AI" { game.read_input(b"AgeOfAI Options.txt") } else { None };
        let count = generator.set_up(&game, script, grid, options.as_deref());
        game.debug_out(&format!("EERandomMap::CreateValidMap {count} valid tiles found\n"));
        generator.create_teams(world, sim_world);
        let complete = game.generate(world, &mut generator, sim_world);
        let start = generator.start_point(map as u64, local_index, complete);
        let location = {
            let w = &mut *sim_world;
            start.publish(w)
        };
        finish();
        attempts += 1;
        match generator.retry_seed(world, attempts, sim_world) {
            Some(next) => seed = next,
            None => {
                game.debug_out(&format!("!Playable random map created after {attempts} attempts.\n"));
                *out_location = location;
                return 0;
            }
        }
    }
}

impl RmapWorld<'_> {
    fn generate(&self, world: World<'_>, map: &mut RandomMap, sim_world: &mut ee_sim::World) -> bool {
        use crate::ui_runtime::ui_objects::ui_set_load_progress as progress;
        let carbon = map.begin_terrain();
        crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mUsingCarbon = carbon);
        map.run_step(Step::PlayerPositions);
        progress(0.1);
        map.run_step(Step::NeutralPositions);
        progress(0.14);
        map.run_step(Step::PlayerLandWater);
        progress(0.18);
        progress(0.22);
        map.shape_water(world, sim_world);
        map.run_step(Step::FlatMap);
        progress(0.26);
        map.run_step(Step::HeightMap);
        progress(0.3);
        map.run_step(Step::Shallows);
        progress(0.34);
        if map.sc.filter_height_map {
            map.run_step(Step::FilterHeightMap);
        }
        progress(0.38);
        map.smooth(world, sim_world);
        self.set_cliff_texture(map.sc.cliff_texture as i32);
        let mut scan = map.heights(self.map as u64);
        while let Some((tile, texture)) = {
            let w = &mut *sim_world;
            scan.advance(w)
        } {
            self.paint_terrain(tile, texture);
        }
        if !map.players_connected(world, sim_world) {
            return false;
        }
        let finish = self.start_profile("EERandomMap::PaintTiles Processing");
        map.paint(world, sim_world);
        finish();
        self.update_cliffs();
        map.resources(world, sim_world);
        progress(0.4 + 0.02);
        map.run_step(Step::Trees);
        progress(0.46);
        map.place(world, sim_world);
        true
    }

    fn read_input(&self, name: &[u8]) -> Option<Vec<u8>> {
        self.inputs
            .borrow_mut()
            .entry(name.to_vec())
            .or_insert_with(|| {
                let mut path = self.directory.clone();
                path.extend_from_slice(name);
                ee_base::plat_sys::game_file::read_text(&path).ok()
            })
            .clone()
    }
}

impl RmapWorld<'_> {
    fn start_profile(&self, label: &'static str) -> impl FnOnce() {
        let start = ee_base::time::current_time();
        move || {
            let elapsed = ee_base::time::current_time().wrapping_sub(start) as f32 * 0.001;
            ee_base::error::debug_out_str(&format!("{label} completed in {:6.2} s\n", elapsed as f64));
        }
    }
    fn debug_out(&self, line: &str) {
        ee_base::error::debug_out_str(line);
    }
    fn set_cliff_texture(&self, texture: i32) {
        mx::ee_gamecpp_mx_set_cliff_texture(self.owner, std::ptr::with_exposed_provenance_mut(self.map), texture);
    }
    fn update_cliffs(&self) {
        let size = super::map::rts(self.map).mSize;
        mx::ee_gamecpp_mx_update_cliffs(self.owner, std::ptr::with_exposed_provenance_mut(self.map), 0, size, 0, size);
    }
}

impl MapGame for RmapWorld<'_> {
    fn paint_terrain(&self, tile: [i32; 2], texture: i32) {
        mx::ee_gamecpp_mx_paint(self.owner, std::ptr::with_exposed_provenance_mut(self.map), tile[0], tile[1], texture);
    }
    fn terrain(&self, texture: i32) -> Option<EeRmapGameTerrainInfo> {
        let p = db_media::terrain_get(texture)?;
        Some(EeRmapGameTerrainInfo {
            unit_count: db_media::with_terrain(p, |t| t.members.mUnitClasses.len() as u32),
            ambient_chance: db_media::terrain_ambient_chance(texture),
        })
    }
    fn terrain_unit_class(&self, texture: i32, index: u32) -> i32 {
        db_media::with_terrain(db_media::terrain_get(texture).expect("a loaded terrain"), |t| {
            t.members.mUnitClasses[index as usize]
        })
    }
    fn max_starting_citizens(&self, player: usize, sim_world: &ee_sim::World) -> i32 {
        if player == 0 {
            0
        } else {
            super::records::with_player(player, |p| p.fields.mMaxStartingCitizens, sim_world)
        }
    }
    fn enemies(&self, player: usize, other: usize, sim_world: &ee_sim::World) -> bool {
        let id = if other == 0 { 0 } else { super::records::player_rts(other, sim_world).mPlayerID };
        player != 0
            && super::records::player_saved(player, sim_world).mEnemies.get(id as usize).copied().unwrap_or(0) != 0
    }
    fn script(&self, name: &[u8]) -> Option<Vec<u8>> {
        self.read_input(&[name, b".rmv"].concat())
    }
}

impl RmapWorld<'_> {
    fn script_size(&self, height: u32) -> Option<i32> {
        ee_data::ffi::game_rules()
            .game_options
            .map_sizes
            .iter()
            .filter(|size| size.tiles as u32 >= height)
            .min_by_key(|size| size.tiles as i32)
            .map(|size| size.script_size as i32)
    }
    fn terrain_names(&self) -> Vec<(Vec<u8>, i32)> {
        (0..db_media::terrains_len())
            .filter_map(|i| {
                let p = db_media::terrain_get(i as i32)?;
                let name = db_media::with_terrain(p, |t| {
                    let name = &t.members.mName;
                    name.is_allocated().then(|| name.text_bytes().to_vec())
                })?;
                Some((script_name(&name)?, i as i32))
            })
            .collect()
    }
    fn cliff_names(&self) -> Vec<(Vec<u8>, i32)> {
        (0..db_media::cliff_count())
            .filter_map(|i| {
                let p = db_media::cliff_get(i);
                if p == 0 {
                    return None;
                }
                let name = &rec::at_head_mut::<EeGameCliff>(p, 0).members.mName;
                Some((script_name(Some(name).filter(|s| s.is_allocated())?.text_bytes())?, i as i32))
            })
            .collect()
    }
}

/// Keep the file search and localized strings local to the UI's catalog build.
pub(super) fn discover_generators() -> GeneratorCatalog {
    ee_base::error::debug_out_str("EERandomMap::Initialize: Default random map generator detected.\n");
    let mut list = Vec::new();
    {
        let mut directory = TempSpec::startup();
        let mut file = TempSpec::startup();
        let (vol, dir) = (startup(false), startup(true));
        directory.0.volume.assign(&vol);
        let mut d = dir.bytes().to_vec();
        d.extend_from_slice(b"Data\\Random Map Scripts\\");
        directory.0.directory.assign_bytes(&d);
        let mut status = directory.0.first_file(c"*.rmv", &mut file.0, &vol, &dir);
        while status == Ok(()) {
            let mut path = file.0.volume.bytes().to_vec();
            path.extend_from_slice(file.0.directory.bytes());
            path.extend_from_slice(file.0.file.bytes());
            let script = ee_base::plat_sys::game_file::read_text(&path).ok();
            if let Some(g) = script.and_then(|text| script_generator(file.0.file.bytes(), &text)) {
                let module = g.module.split(|&c| c == 0).next().unwrap_or_default();
                if module == b"Default" {
                    let display = g.string_id.and_then(|id| {
                        let w = super::wstr::WStr::new();
                        (super::wstr::resource(w.0, id as u32 as i64) == 0).then(|| super::wstr::bytes(w.0))
                    });
                    list.push(Generator::new(&g.name, display.as_deref().unwrap_or(&g.name), module));
                }
            }
            status = directory.0.next_file(&mut file.0);
        }
    }
    if list.is_empty() {
        ee_base::error::verify("EERandomMap.cpp", 1652, "a[0] != 0");
    }
    sort_generators(&mut list);
    // Append the built-in generator after sorting to preserve saved stock indices.
    list.push(Generator::new(b"Age of AI", b"Age of AI", b"Default"));
    list.into()
}

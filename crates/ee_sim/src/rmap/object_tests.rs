use super::*;

#[test]
fn point_placement_and_explicit_tiles_preserve_their_distinct_conversions() {
    assert_eq!(Site::Point(1.9, 0.5).coordinates(), ([1.9, 0.5, 0.0], [1, 0]));
    assert_eq!(Site::Point(-0.6, 3.0).coordinates(), ([-0.6, 3.0, 0.0], [-1, 3]));
    assert_eq!(Site::Tile([-1, 3]).coordinates(), ([u32::MAX as f32, 3.5, 0.0], [-1, 3]));
}

struct TestGame {
    hostile: bool,
}
impl MapGame for TestGame {
    fn paint_terrain(&self, _tile: [i32; 2], _texture: i32, _sim_world: &mut crate::World) {
        unreachable!()
    }
    fn terrain(&self, _texture: i32) -> Option<EeRmapGameTerrainInfo> {
        unreachable!()
    }
    fn terrain_unit_class(&self, _texture: i32, _index: u32) -> ClassId {
        unreachable!()
    }
    fn max_starting_citizens(&self, _player: Option<PlayerHandle>, _sim_world: &crate::World) -> i32 {
        unreachable!()
    }
    fn enemies(&self, player: Option<PlayerHandle>, other: Option<PlayerHandle>, _sim_world: &crate::World) -> bool {
        assert_eq!([player, other], [41, 52].map(PlayerHandle::from_raw));
        self.hostile
    }
    fn script(&self, _: &[u8]) -> Option<Vec<u8>> {
        unreachable!()
    }
}

#[test]
fn map_attempts_use_their_own_diplomacy_for_identical_player_handles() {
    let sim_world = &mut crate::World::new();
    let allied = World {
        owner: &crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new())),
        game: &TestGame { hostile: false },
        players: &[0, 41, 52].map(PlayerHandle::from_raw),
        map: None,
    };
    let hostile = World { game: &TestGame { hostile: true }, ..allied };
    let mut map = RandomMap::default();
    for (world, expected) in [(allied, 1), (hostile, 2), (allied, 1)] {
        map.create_teams(world, sim_world);
        assert_eq!(map.teams.len(), expected);
        assert_eq!(
            map.teams.iter().flat_map(|t| t.players.iter().copied()).collect::<Vec<_>>(),
            [1, 2].map(|player| PlayerId::new(player).unwrap())
        );
    }
}

#[test]
fn script_grid_uses_the_bound_mesh_even_when_the_grid_clips_a_row() {
    let mut map = crate::world::Map::new(1.0);
    map.terrain.create_flat_mesh(8, 4);
    let layout = GridLayout::capture(&map);
    for n in [0, 3, 8, 17] {
        let (points, count) = layout.valid_points(n);
        let mut expected = 0;
        for x in 0..n {
            for y in 0..n {
                let valid = u8::from(map.terrain.is_valid_point(x, y));
                assert_eq!(points.get(x, y), valid);
                expected += u32::from(valid);
            }
        }
        assert_eq!(count, expected);
    }
    assert_eq!(GridLayout::default().valid_points(3), (Grid::new(3, 0), 0));
}

#[test]
fn editor_generation_reads_its_installed_map_but_edits_only_the_active_map() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let mut arena = crate::World::new();
    arena.unit_classes_mut().insert(crate::ids::ClassId::new(0), crate::world::UnitClass::new());
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.rts.l195610 = 7;
    map.rts.l195614 = 8;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (i, _) = map.take_next_tile(1.0).unwrap();
    map.set_grid_slot(1, 1, Some(i));
    let installed = Some(arena.install_map(map));
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(arena));
    let mut host = PassHost {
        world: World { owner, game: &TestGame { hostile: false }, players: &[], map: installed },
        classes: &[],
        water_points: &mut Vec::new(),
    };
    let other = owner.update(|w| w.install_map(Box::new(crate::world::Map::new(1.0))));
    let mut generator = RandomMap::default();
    generator.terrain_names.push((b"Space".to_vec(), 17));
    let layout = owner.update(|w| generator.bind(w, installed));
    assert_eq!(layout.height(), 7);
    let settings = ScriptSettings { seed: 71, slots: 4, start_epoch: 2, script_size: 5 };
    generator.initialize_values(&layout, settings);
    assert_eq!((generator.sc.seed, generator.random.0.seed, generator.random_integers.0.seed), (71, 71, 71));
    assert_eq!((generator.sc.maximum_x, generator.sc.maximum_y), (16, 14));
    assert_eq!((generator.sc.player_count, generator.sc.start_epoch, generator.sc.map_size), (3, 2, 5));
    let grid = layout.dimensions;
    let start =
        |position, characteristics| owner.update(|w| StartPoint { installed, position, characteristics }.publish(w));
    let set_height = || owner.update(|w| Surface::installed(w, installed).map(|mut s| s.set_tile_height(1, 1, 7.5)));
    assert_eq!((grid.l195610, grid.l195614, grid.size), (7, 8, 2));
    assert_eq!(generator.space_terrain, 17);
    assert_eq!(generator.classes.len(), 1);
    set_height().unwrap();
    assert_eq!(owner.update(|sim_world| host.tile(1, 1, sim_world)).unwrap().height, 1.0);
    assert_eq!(start(None, Some(MapCharacteristics::from_bits(17))), [1.5, 1.5, 1.0]);
    assert_eq!(start(None, None), [1.5, 1.5, 1.0]);
    let removed = owner.update(|w| w.remove_map(other)).unwrap();
    assert_eq!(removed.fields.map_characteristics.bits(), 17);
    set_height().unwrap();
    assert_eq!(owner.update(|sim_world| host.tile(1, 1, sim_world)).unwrap().height, 7.5);
    assert!(owner.update(|sim_world| host.tile(u32::MAX, 0, sim_world)).is_none());
    owner.update(|w| w.remove_map(installed)).unwrap();
    assert!(owner.update(|sim_world| host.tile(0, 0, sim_world)).is_none());
    assert!(owner.update(|sim_world| host.terrain_pass(|grid| grid.tile(0, 0, sim_world), sim_world)).is_none());
    assert!(set_height().is_none());
    assert_eq!(start(Some([2., 3.]), None), [2.5, 3.5, 0.]);
    assert_eq!(start(None, None), [0.5, 0.5, 0.]);
}

#[test]
fn a_step_keeps_what_the_adapter_copied_back() {
    let mut m = RandomMap::default();
    m.sc.grid_size = 64;
    m.sc.num_team_players = 3;
    m.random.0.seed = 7;
    m.random_integers.0.seed = 9;
    m.water_points = vec![Point::new(1.0, 2.0)];
    m.tree_types = vec![4];
    let s = m.settings();
    assert_eq!((s.grid_size, s.num_team_players, s.random_seed, s.random_integers_seed), (64, 3, 7, 9));
    // a step of no players changes nothing it does not own; the lists it does not return stay
    m.run_step(Step::Shallows);
    assert_eq!(m.water_points, vec![Point::new(1.0, 2.0)]);
    assert_eq!(m.tree_types, vec![4]);
}

#[test]
fn wall_planning_filters_edges_and_rechecks_occupancy_after_completion() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.terrain.create_flat_mesh(2, 2);
    map.rts.size = 4;
    map.rts.l195608 = 1;
    map.rts.l19560c = 8;
    map.rts.l195610 = 7;
    map.reserve_tiles(4);
    map.reset_grid(16);
    for x in 0..4 {
        let (i, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(x, 1, Some(i));
    }
    map.tile_mut(3, 1).unwrap().set_terrain_type(TerrainType::CLIFF);
    let handle = world.install_map(map);
    let mut line = WallLine { tiles: vec![[0, 1], [1, 1], [2, 1], [3, 1], [4, 1]], ..Default::default() };
    let class = crate::ids::ClassId::new(1);
    let original = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (tile, corner, profile) = line.next_piece(&world, world.map_by_handle(handle).unwrap(), None, class).unwrap();
    assert_eq!((tile, corner, profile.handle), ([1, 1], 0, Some(original)));
    assert_eq!(line.tiles, [[1, 1], [2, 1]]);
    world.map_mut().unwrap().tile_mut(2, 1).unwrap().add_unit_raw(crate::ids::UnitHandle::fixture(913));
    assert!(line.next_piece(&world, world.map().unwrap(), None, class).is_none());
    assert!(line.existing.is_empty());
}

/// `EERandomMap::PlaceWall` skips deep and shallow water, whatever their numbers, and builds on every dry terrain.
#[test]
fn walls_stand_on_dry_land_only() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.terrain.create_flat_mesh(4, 4);
    map.rts.size = 8;
    map.rts.l195608 = 1;
    map.rts.l19560c = 16;
    map.rts.l195610 = 15;
    map.reserve_tiles(6);
    map.reset_grid(64);
    // the types 2 and 3 are plain land types of the terrain table
    let row = [
        TerrainType::SHALLOW_WATER,
        TerrainType::ROCK,
        TerrainType::DEEP_WATER,
        TerrainType::new(3),
        TerrainType::SNOW,
        TerrainType::SPACE,
    ];
    for (x, terrain) in (1..).zip(row) {
        let (i, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(x, 3, Some(i));
        map.tile_mut(x as i64, 3).unwrap().set_terrain_type(terrain);
    }
    let handle = world.install_map(map);
    let class = ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut line = WallLine { tiles: (1..7).map(|x| [x, 3]).collect(), ..Default::default() };
    let mut built = Vec::new();
    while let Some((tile, ..)) = line.next_piece(&world, world.map_by_handle(handle).unwrap(), None, class) {
        built.push(tile);
    }
    assert_eq!(line.tiles.len(), 6);
    assert_eq!(built, [[2, 3], [4, 3], [5, 3], [6, 3]]);
}

#[test]
fn wall_line_tiles_truncate_and_drop_repeats() {
    let world = &crate::World::new();
    let tiles = wall_line_tiles(world, Point::new(1.5, 1.5), Point::new(1.5, 1.5));
    assert_eq!(tiles, vec![[1, 1]]);
    let tiles = wall_line_tiles(world, Point::new(0.0, 0.0), Point::new(3.0, 0.0));
    assert_eq!(tiles, vec![[0, 0], [1, 0], [2, 0], [3, 0]]);
}

#[test]
fn rows_point_at_each_x() {
    let mut g = Grid::new(3, 0u8);
    g.set(2, 1, 5);
    let r = Rows::from_grid(&mut g);
    assert_eq!(r.len(), 3);
    assert_eq!(r.get(2, 1), 5);
}

#[test]
fn settings_carry_the_scalars_and_the_rings() {
    let mut m = RandomMap::default();
    m.sc.percent_land = 0.5;
    m.sc.is_space_map = true;
    m.kind_spacing[3] = [4, 5];
    m.ring.min_radius = 2.0;
    let s = m.settings();
    assert_eq!(s.percent_land, 0.5);
    assert_eq!(s.is_space_map, 1);
    assert_eq!(s.kind_spacing[3], [4, 5]);
    assert_eq!(s.ring.min_radius, 2.0);
}

#[test]
fn each_map_attempt_reseeds_both_generators_with_the_same_script_seed() {
    let mut generator = RandomMap::default();
    let grid = GridLayout::default();
    let settings = ScriptSettings { seed: 1, slots: 1, start_epoch: 15, script_size: 3 };
    generator.initialize_values(&grid, settings);
    generator.random.generate();
    generator.random_integers.generate_int(0, 7);
    generator.initialize_values(&grid, ScriptSettings { seed: u32::MAX, ..settings });
    assert_eq!(
        (generator.sc.seed, generator.random.0.seed, generator.random_integers.0.seed),
        (u32::MAX, u32::MAX, u32::MAX)
    );
    assert_eq!((generator.sc.player_count, generator.sc.start_epoch, generator.sc.map_size), (0, 15, 3));
}

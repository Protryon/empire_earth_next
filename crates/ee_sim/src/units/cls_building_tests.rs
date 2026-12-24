//! Terrain tests use the world map. Gate callbacks use a mock unit roster.

use super::*;
use crate::game_ids::TerrainType;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsRtsUnitFields, EeUnitsUnitFields};

struct MockUnit {
    rts: Box<EeUnitsRtsUnitFields>,
    unit: Box<EeUnitsUnitFields>,
    class: Box<EeUnitsUnitClassFields>,
    player: u64,
    player_id: i32,
    location: [f32; 3],
    max_velocity: f32,
    next: u64,
}

#[derive(Default)]
struct Mock {
    units: Vec<MockUnit>,
    /// the set 0x62's unit types; the hostile (player, other id) pairs
    set: Vec<u32>,
    enemies: Vec<(u64, i32)>,
}

impl Mock {
    fn add(&mut self, x: f32, y: f32, player: i32, unit_type: u32, sphere: f32) -> u64 {
        let class = EeUnitsUnitClassFields {
            unit_type: unit_type as _,
            inner_collision_sphere: sphere,
            domains: Domains::LAND,
            ..Default::default()
        };
        self.units.push(MockUnit {
            rts: Box::default(),
            unit: Box::new(EeUnitsUnitFields { hit_points: 10, ..Default::default() }),
            class: Box::new(class),
            player: 100 + player as u64,
            player_id: player,
            location: [x, y, 0.0],
            max_velocity: 1.0,
            next: 0,
        });
        self.units.len() as u64 * 0x100
    }
    fn u(&mut self, obj: u64) -> &mut MockUnit {
        &mut self.units[(obj / 0x100 - 1) as usize]
    }
}

impl BuildingHost for Mock {
    fn unit(&mut self, obj: Option<crate::ids::UnitHandle>, _sim_world: &crate::World) -> EeUnitsUuUnit {
        let u = self.u(crate::ids::UnitHandle::opt_u64(obj));
        EeUnitsUuUnit {
            obj,
            rts: *u.rts,
            unit: *u.unit,
            class_fields: Some(*u.class),
            complex: obj,
            player: crate::ids::PlayerHandle::from_u64(u.player),
            player_id: u.player_id,
            location: u.location,
            stats_max_velocity: u.max_velocity,
            ..Default::default()
        }
    }
    fn gate_unit(&mut self, obj: Option<crate::ids::UnitHandle>, sim_world: &crate::World) -> (EeUnitsUuUnit, bool) {
        let unit = self.unit(obj, sim_world);
        let member = self.set.contains(&unit.class_fields.unwrap().unit_type);
        (unit, member)
    }
    fn position(&mut self, unit: Option<crate::ids::UnitHandle>) -> [f32; 3] {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).location
    }
    fn units_near(&mut self, _point: [f32; 3], _radius: f32) -> Vec<crate::ids::UnitHandle> {
        (1..=self.units.len()).map(|i| crate::ids::UnitHandle::fixture(i * 0x100)).collect()
    }
    fn enemy(&mut self, player: Option<crate::ids::PlayerHandle>, other_id: i32, _sim_world: &crate::World) -> bool {
        self.enemies.contains(&(crate::ids::PlayerHandle::opt_u64(player), other_id))
    }
    fn gate_pieces(&mut self, unit: Option<crate::ids::UnitHandle>) -> [Option<crate::ids::UnitHandle>; 3] {
        let next = self.u(crate::ids::UnitHandle::opt_u64(unit)).next;
        [unit, crate::ids::UnitHandle::from_u64(next), crate::ids::UnitHandle::from_u64(self.u(next).next)]
    }
}

fn grid(size: i32) -> (Box<crate::world::view_tests::FakeWorld>, World) {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = size;
    map.terrain.create_flat_mesh(size / 2, size / 2);
    map.reserve_tiles((size * size) as usize);
    map.reset_grid((size * size) as usize);
    for y in 0..size as usize {
        for x in 0..size as usize {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    let mut header = Box::new(FakeWorld::default());
    header.rts.map = Some(world.install_map(map));
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    (header, world)
}

#[test]
fn a_tile_faces_away_from_the_map_middle() {
    let (_header, m) = grid(20);
    // the middle is (10, 10): a tile below it faces north (0: the middle lies +y), one to its left faces 3
    assert_eq!(facing_quarter(&m, 10, 2), 0);
    assert_eq!(facing_quarter(&m, 10, 18), 1);
    assert_eq!(facing_quarter(&m, 2, 10), 2);
    assert_eq!(facing_quarter(&m, 18, 10), 3);
    assert_eq!(facing_quarter(&m, 10, 10), 2, "the middle itself");
    // a space map: the continent's hull centre
    assert_eq!(quarter(2, 0, 20, Some([2, 2])), 0);
}

#[test]
fn installed_buildings_face_their_planet_center_in_space() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
    let mut w = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 8;
    map.terrain.create_flat_mesh(4, 4);
    map.terrain.set_is_space(4, 3, true);
    w.install_map(map);
    let (_, planet) = w.areas_mut().alloc(Table::Continents);
    w.areas_mut().continent_mut(planet).unwrap().base.area.hull_center = crate::astar::hull::EeHullPoint::new(4, 2);
    let mut cm = EeAStarCmRecord::new();
    cm.width = 8;
    cm.height = 8;
    cm.continent_ids = Some(vec![1; 64].into());
    cm.tables_mut().tables[Table::Continents as usize] = vec![None, Some(planet)];
    crate::astar::pm::install_standalone(&mut w, cm);
    assert_eq!(facing_quarter(&w, 4, 4), 2);
    w.set_standalone_rate(2, 1.);
    assert_eq!(facing_quarter(&w, 4, 4), 1);
}

#[test]
fn terrain_runs_count_until_the_terrain_changes() {
    let (_header, mut m) = grid(10);
    for x in 5..10 {
        m.map_mut().unwrap().tile_mut(x, 4).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    }
    assert_eq!(terrain_run(m.map(), 4, 4, 1, 0, 5, TerrainType::DEEP_WATER), (true, 5));
    assert_eq!(terrain_run(m.map(), 6, 4, 1, 0, 5, TerrainType::DEEP_WATER), (false, 3), "the map ends");
    assert_eq!(
        terrain_run(m.map(), 0, 0, -1, 0, 5, TerrainType::LAND),
        (false, 0),
        "the unsigned coordinate wraps off the map"
    );
}

#[test]
fn a_navy_yard_faces_the_water() {
    let (_header, mut m) = grid(20);
    // its quarter (0: +y) has no water; the next side (+x) has 5 tiles of it
    for x in 11..17 {
        m.map_mut().unwrap().tile_mut(x, 2).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    }
    assert_eq!(navy_yard_facing(&m, 10, 2), 2);
    // no side has a full run: the longest
    let (_header, mut m) = grid(20);
    m.map_mut().unwrap().tile_mut(9, 2).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    m.map_mut().unwrap().tile_mut(8, 2).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
    assert_eq!(navy_yard_facing(&m, 10, 2), 3);
}

#[test]
fn a_dock_faces_the_most_space() {
    let (_header, mut m) = grid(20);
    for y in 0..10 {
        m.map_mut().unwrap().tile_mut(11, y).unwrap().set_terrain_type(TerrainType::SPACE);
        m.map_mut().unwrap().tile_mut(12, y).unwrap().set_terrain_type(TerrainType::SPACE);
    }
    for x in 11..17 {
        m.map_mut().unwrap().tile_mut(x, 5).unwrap().set_terrain_type(TerrainType::SPACE);
    }
    assert_eq!(dock_facing(&m, 10, 5), 2);
}

#[test]
fn gate_pieces_turn_and_line_up() {
    assert_eq!(gate_part_turn(2, 4), (9, Some(std::f32::consts::PI)));
    assert_eq!(gate_part_turn(3, 0), (10, Some(0.78539819)));
    assert_eq!(gate_part_turn(1, 2), (11, None));
    assert_eq!(gate_part_turn(7, 4), (11, None));
    assert_eq!(wall_gate_tiles([5, 5], 3), vec![[7, 3], [6, 4], [5, 5], [4, 6], [3, 7]]);
    assert_eq!(wall_gate_tiles([5, 5], 2), vec![[5, 3], [5, 4], [5, 5], [5, 6], [5, 7]]);
    assert!(wall_gate_tiles([5, 5], 0).is_empty());
}

#[test]
fn a_gate_line_is_level_on_flat_tiles_or_ramps_within_0_6() {
    let (_header, mut m) = grid(10);
    let tiles = wall_gate_tiles([5, 5], 1);
    assert!(tiles_level(&m, &tiles));
    m.map_mut().unwrap().terrain.set_z(8, 5, 0.6);
    m.map_mut().unwrap().terrain.set_z(8, 6, 0.6);
    assert!(tiles_level(&m, &tiles));
    m.map_mut().unwrap().terrain.set_z(8, 5, 0.7);
    assert!(!tiles_level(&m, &tiles));
    m.map_mut().unwrap().terrain.set_z(8, 5, 0.0);
    assert!(!tiles_level(&m, &tiles), "one raised corner");
    m.map_mut().unwrap().terrain.set_z(8, 6, 0.);
    assert!(!tiles_level(&m, &[[10, 5]]), "off the map");
}

#[test]
fn a_gate_opens_for_friends_and_against_enemies_near_it() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    let gate = m.add(5.0, 5.0, 1, 0x200, 0.5);
    let door = m.add(6.0, 5.0, 1, 0x200, 0.5);
    let post = m.add(7.0, 5.0, 1, 0x200, 0.5);
    m.u(gate).next = door;
    m.u(door).next = post;
    // the pieces themselves are near, but they do not move
    for piece in [gate, door, post] {
        m.u(piece).max_velocity = 0.0;
    }
    // a friendly soldier 1.2 from the post (range (0.25 + 1)^2 = 1.5625)
    let soldier = m.add(8.2, 5.0, 1, 0x10, 0.5);
    assert!(passer_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    assert!(!enemies_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    // standing still it does not pass; an enemy of the set does, for both tests
    m.u(soldier).max_velocity = 0.0;
    assert!(!passer_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    m.u(soldier).player = 102;
    m.u(soldier).player_id = 2;
    m.enemies.push((101, 2));
    m.enemies.push((102, 1));
    assert!(!passer_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    m.set.push(0x10);
    assert!(passer_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    assert!(enemies_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
    // too far
    m.u(soldier).location = [9.5, 5.0, 0.0];
    assert!(!enemies_near(&mut m, crate::ids::UnitHandle::from_u64(gate), sim_world));
}

//! map.rs over a small square map host: the bodies' calls and the values they leave.

use crate::app::map::{self, CliffBounds, EeAppMapDims, MapHost, PaintRect, Terrain};
use crate::game_ids::TerrainType;
use crate::terrain::ColorSetId;
use ee_base::math::types::GeVector;
use ee_base::random::URandom;
use ee_base::sparse::TilePoint;
use std::collections::BTreeMap;

const N: i32 = 6;

struct Mock {
    z: Vec<f32>,
    normals: Vec<GeVector>,
    texture: Vec<u32>,
    terrain_type: Vec<TerrainType>,
    water: Vec<bool>,
    colors: BTreeMap<(u32, u32), u32>,
    references: BTreeMap<(u32, u32), i32>,
    log: Vec<String>,
    near: Vec<[i32; 2]>,
    sees: bool,
    disabled: bool,
    dry_after_sight: Option<[i32; 2]>,
}

impl Mock {
    fn new() -> Self {
        let points = ((N + 1) * (N + 1)) as usize;
        let tiles = (N * N) as usize;
        Mock {
            z: vec![1.0; points],
            normals: vec![GeVector { x: 0.0, y: 0.0, z: 1.0 }; points],
            texture: vec![0; tiles],
            terrain_type: vec![TerrainType::LAND; tiles],
            water: vec![true; tiles],
            colors: BTreeMap::new(),
            references: BTreeMap::new(),
            log: Vec::new(),
            near: Vec::new(),
            sees: true,
            disabled: false,
            dry_after_sight: None,
        }
    }
    fn p(x: u32, y: u32) -> usize {
        (y as usize) * (N as usize + 1) + x as usize
    }
    fn t(x: i32, y: i32) -> usize {
        (y * N + x) as usize
    }
}

fn dims() -> EeAppMapDims {
    EeAppMapDims { size: N, l195610: 3, l195614: 3, f1955f4: 0.5, base_terrain: 1, cliff_terrain: 0, players: 2 }
}

impl MapHost for Mock {
    fn tile(&mut self, x: i32, y: i32) -> bool {
        (x as u32) < N as u32 && (y as u32) < N as u32
    }
    fn terrain_type(&mut self, x: i32, y: i32) -> TerrainType {
        self.terrain_type[Self::t(x, y)]
    }
    fn set_terrain_type(&mut self, x: i32, y: i32, terrain_type: TerrainType) {
        self.terrain_type[Self::t(x, y)] = terrain_type;
    }
    fn set_tile_terrain(&mut self, TilePoint { x, y }: TilePoint, texture_set: i32, unload: bool) {
        self.texture[Self::t(x, y)] = texture_set as u32;
        self.log.push(format!("tex {x} {y} {texture_set} {unload}"));
    }
    fn terrain(&mut self, id: i32) -> Terrain {
        // terrain i: texture set 10 + i, type 20 + i, colour type 30 + i
        Terrain { texture_set: 10 + id, terrain_type: TerrainType::new(20 + id), color_type: 30 + id }
    }
    fn color_set(&mut self, color_type: i32) -> ColorSetId {
        ColorSetId((color_type + 100) as u32)
    }
    fn cliff(&mut self, _id: i32) -> (i32, i32) {
        (2, 5)
    }
    fn z(&mut self, x: u32, y: u32) -> f32 {
        self.z[Self::p(x, y)]
    }
    fn normal(&mut self, x: u32, y: u32) -> GeVector {
        self.normals[Self::p(x, y)]
    }
    fn texture_set(&mut self, x: u32, y: u32) -> u32 {
        self.texture[Self::t(x as i32, y as i32)]
    }
    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        x < N as u32 && y < N as u32
    }
    fn valid_point(&mut self, x: u32, y: u32) -> bool {
        x <= N as u32 && y <= N as u32
    }
    fn space_tile(&mut self, _x: u32, _y: u32) -> bool {
        false
    }
    fn set_color_set(&mut self, x: u32, y: u32, set: ColorSetId) {
        self.colors.insert((x, y), set.0);
    }
    fn set_water_color_set(&mut self, x: u32, y: u32) {
        self.colors.insert((x, y), 999);
    }
}
impl map::SightMap for Mock {
    fn next_water(
        &mut self,
        scan: &mut map::SightScan,
        _sim_world: &crate::World,
    ) -> Option<(Option<crate::ids::TileHandle>, [i32; 2])> {
        scan.prepare(|_, _, _| (!self.disabled).then(|| (self.sees, self.near.clone())))?;
        scan.next_water(|[x, y]| {
            (self.valid_tile(x as u32, y as u32) && self.water[Self::t(x, y)])
                .then(|| crate::ids::TileHandle::from_raw(Self::t(x, y) as u64))
        })
    }
    fn sight_at(
        &mut self,
        tile: Option<crate::ids::TileHandle>,
        [x, y]: [i32; 2],
        add: bool,
        shared: bool,
        _sim_world: &mut crate::World,
    ) {
        assert_eq!(tile, crate::ids::TileHandle::from_raw(Self::t(x, y) as u64));
        if let Some([tx, ty]) = self.dry_after_sight.take() {
            self.water[Self::t(tx, ty)] = false;
            self.sees = false;
            self.near.clear();
        }
        self.log.push(format!("sight {x} {y} {add} {shared}"));
    }
    fn show(&mut self, [x, y]: [i32; 2], on: bool, _sim_world: &mut crate::World) {
        self.log.push(format!("cell {x} {y} {on}"));
        *self.references.entry((x as u32, y as u32)).or_default() += if on { 1 } else { -1 };
    }
}

#[test]
fn ftol_truncates_and_gives_the_indefinite_value_out_of_range() {
    assert_eq!(map::ftol(2.9), 2);
    assert_eq!(map::ftol(-2.9), -2);
    assert_eq!(map::ftol(f32::NAN), i32::MIN);
    assert_eq!(map::ftol(1e30), i32::MIN);
    assert_eq!(map::ftol(-1e30), i32::MIN);
}

#[test]
fn tile_count_is_the_square_minus_the_corner_triangles() {
    let d = EeAppMapDims { size: 10, l195610: 4, l195614: 6, ..Default::default() };
    // 100 - 2 * (4 * 3 / 2 + 6 * 5 / 2) = 100 - 2 * 21
    assert_eq!(map::tile_count(&d), 58);
}

#[test]
fn update_water_types_the_four_tiles_and_colours_the_vertex() {
    let mut m = Mock::new();
    m.texture[Mock::t(2, 2)] = 3;
    m.texture[Mock::t(1, 1)] = 4;
    map::update_water(&mut m, &dims(), 2, 2);
    // each tile's type from the terrain its texture set indexes
    assert_eq!(m.terrain_type[Mock::t(2, 2)], TerrainType::new(23));
    assert_eq!(m.terrain_type[Mock::t(1, 1)], TerrainType::new(24));
    assert_eq!(m.terrain_type[Mock::t(1, 2)], TerrainType::new(20));
    // above water: the colour set of the lower-left tile's terrain (texture 4 -> colour type 34 -> set 134)
    assert_eq!(m.colors[&(2, 2)], 134);
    m.z[Mock::p(2, 2)] = -0.5;
    map::update_water(&mut m, &dims(), 2, 2);
    assert_eq!(m.colors[&(2, 2)], 999);
}

#[test]
fn set_cliff_color_sets_skips_the_outer_corners_and_the_water() {
    let mut m = Mock::new();
    m.z[Mock::p(2, 3)] = -1.0; // below -f1955f4: kept
    map::set_cliff_color_sets(&mut m, &dims(), PaintRect { left: 1, right: 2, top: 3, bottom: 2 }, 7);
    let mut got: Vec<_> = m.colors.keys().copied().collect();
    got.sort();
    // the bottom row: its left tile only corner 1, the others corners 0 and 1; the top row's left tile corners 1, 3
    assert_eq!(got, vec![(2, 3), (2, 4), (3, 3), (3, 4)].into_iter().filter(|&k| k != (2, 3)).collect::<Vec<_>>());
    assert!(m.colors.values().all(|&s| s == 107));
}

#[test]
fn paint_terrain_types_the_tile_and_paints_its_lower_left_neighbours() {
    let mut m = Mock::new();
    map::paint_terrain(&mut m, &dims(), TilePoint { x: 3, y: 3 }, 2);
    assert_eq!(m.terrain_type[Mock::t(3, 3)], TerrainType::new(22));
    assert_eq!(m.log, vec!["tex 2 2 12 true", "tex 2 3 12 true", "tex 3 2 12 true", "tex 3 3 12 true"]);
    // off the map: nothing
    m.log.clear();
    map::paint_terrain(&mut m, &dims(), TilePoint { x: -1, y: 3 }, 2);
    assert!(m.log.is_empty());
}

#[test]
fn paint_terrain_rect_paints_top_down_then_colours() {
    let mut m = Mock::new();
    map::paint_terrain_rect(
        &mut m,
        &dims(),
        PaintRect { left: 0, right: 1, top: 1, bottom: 0 },
        3,
        4,
        &Default::default(),
    );
    assert_eq!(m.log, vec!["tex 0 1 13 true", "tex 1 1 13 true", "tex 0 0 13 true", "tex 1 0 13 true"]);
    assert!(m.terrain_type[..2].iter().all(|&t| t == TerrainType::new(23)));
    assert!(m.colors.values().all(|&s| s == 104));
}

#[test]
fn painting_and_cliff_scans_agree_on_a_non_square_region() {
    let area = PaintRect { left: 1, right: 3, top: 4, bottom: 3 };
    assert_eq!(area.tiles().collect::<Vec<_>>(), [[1, 4], [2, 4], [3, 4], [1, 3], [2, 3], [3, 3]]);
    let mut m = Mock::new();
    map::paint_terrain_rect(&mut m, &dims(), area, 3, 4, &[[2, 4]].into());
    assert_eq!(m.log, ["tex 1 4 13 true", "tex 3 4 13 true", "tex 1 3 13 true", "tex 2 3 13 true", "tex 3 3 13 true"]);
    assert_eq!(m.colors.get(&(3, 5)), Some(&104));

    let mut m = Mock::new();
    m.terrain_type.fill(TerrainType::CLIFF);
    map::remove_flat_cliffs(&mut m, &dims(), area.cliff_bounds(0));
    for x in 0..N {
        for y in 0..N {
            let inside = (1..=3).contains(&x) && (3..=4).contains(&y);
            assert_eq!(m.terrain_type[Mock::t(x, y)] != TerrainType::CLIFF, inside, "{x},{y}");
        }
    }
}

#[test]
fn cliff_margins_keep_the_unsigned_start_and_wrapping_end() {
    let area = PaintRect { left: 1, right: i32::MAX, top: 4, bottom: 3 };
    let expanded = area.cliff_bounds(2);
    assert_eq!(expanded, CliffBounds { left: -1, right: i32::MIN + 2, bottom: 1, top: 7 });
    let mut m = Mock::new();
    m.terrain_type.fill(TerrainType::CLIFF);
    let at_edge = PaintRect { right: 2, ..area }.cliff_bounds(2);
    map::remove_flat_cliffs(&mut m, &dims(), at_edge);
    assert!(m.terrain_type.iter().all(|&kind| kind == TerrainType::CLIFF));
    assert!(PaintRect { left: 2, right: 1, ..area }.tiles().next().is_none());
    assert!(PaintRect { bottom: 3, top: 2, ..area }.tiles().next().is_none());
}

#[test]
fn update_cliffs_makes_steep_tiles_cliffs_with_the_random_table() {
    let mut m = Mock::new();
    // tile (2, 2) steep: its corner (3, 3) high
    m.z[Mock::p(3, 3)] = 3.0;
    map::update_cliffs(&mut m, &dims(), CliffBounds::square(N));
    assert_eq!(m.terrain_type[Mock::t(2, 2)], TerrainType::CLIFF);
    // flat normals face neither slope: the table's entries, drawn from seed 0
    let mut r = URandom { seed: 0 };
    let table: Vec<i32> = (0..32 * 32).map(|_| r.generate_int(0, 3) + 2).collect();
    let expect = |tx: usize, ty: usize| 10 + table[tx * 32 + ty];
    assert_eq!(m.texture[Mock::t(1, 1)] as i32, expect(1, 1));
    assert_eq!(m.texture[Mock::t(2, 1)] as i32, expect(2, 1));
    assert_eq!(m.texture[Mock::t(2, 2)] as i32, expect(2, 2));
    // a normal facing +x takes the last cliff terrain
    let mut m = Mock::new();
    m.z[Mock::p(3, 3)] = 3.0;
    let facing = {
        let mut v = GeVector { x: 1.0, y: 0.0, z: 1.0 };
        v.normalize();
        v
    };
    for p in m.normals.iter_mut() {
        *p = facing;
    }
    map::update_cliffs(&mut m, &dims(), CliffBounds::square(N));
    assert_eq!(m.texture[Mock::t(1, 1)], 15);
}

#[test]
fn update_cliffs_counts_cliff_neighbours() {
    let mut m = Mock::new();
    // three of tile (1, 1)'s lower-left neighbours on a cliff texture (12..=15)
    for (x, y) in [(0, 0), (1, 0), (0, 1)] {
        m.texture[Mock::t(x, y)] = 13;
    }
    map::update_cliffs(&mut m, &dims(), CliffBounds { left: 1, right: 2, bottom: 1, top: 2 });
    assert_eq!(m.terrain_type[Mock::t(1, 1)], TerrainType::CLIFF);
    // an edge tile: its missing neighbours count (no space map)
    let mut m = Mock::new();
    map::update_cliffs(&mut m, &dims(), CliffBounds::square(1));
    assert_eq!(m.terrain_type[Mock::t(0, 0)], TerrainType::CLIFF);
}

#[test]
fn remove_flat_cliffs_repaints_the_base_terrain() {
    let mut m = Mock::new();
    m.terrain_type[Mock::t(2, 2)] = TerrainType::CLIFF;
    m.terrain_type[Mock::t(3, 3)] = TerrainType::CLIFF;
    m.z[Mock::p(4, 4)] = 5.0; // (3, 3) stays steep
    map::remove_flat_cliffs(&mut m, &dims(), CliffBounds::square(N));
    assert_eq!(m.terrain_type[Mock::t(2, 2)], TerrainType::new(21));
    assert_eq!(m.terrain_type[Mock::t(3, 3)], TerrainType::CLIFF);
}

#[test]
fn checksum_sums_a_window_and_advances_the_cursor() {
    let mut world = crate::World::new();
    let mut m = Box::new(crate::world::Map::new(1.));
    m.rts.size = 100;
    m.rts.u19561c = 3;
    m.reserve_tiles(1);
    m.reset_grid(10000);
    let (i, _) = m.take_next_tile(0.).unwrap();
    m.set_grid_slot(1, 1, Some(i));
    let tile = m.tile_mut(1, 1).unwrap();
    tile.set_terrain_type(TerrainType::SHALLOW_WATER);
    tile.set_visibility_word(0, 0x0203_0105);
    tile.set_visibility_word(1, 7);
    m.terrain.create_flat_mesh(2, 2);
    for y in 1..=2 {
        for x in 1..=2 {
            m.terrain.set_z(x, y, 1.);
        }
    }
    let live = world.install_map(m);
    // Terrain, three low visibility bytes, and four corner heights.
    use crate::app::capture;
    use crate::units::sync_checksum::{compute, MAP_FLAG};
    world.restore_gameplay_seed(7);
    let bytes = capture::tests::recorded_on("map checksum", world.shared.recording.clone(), |_| {
        assert_eq!(compute(&mut world, 1, 2), 9);
        assert_eq!(compute(&mut world, MAP_FLAG, 2), 9 + 10 + 5 + 3 + 7 + 4000);
    });
    let payload = [0u32, 4025, 64].map(u32::to_le_bytes).concat();
    assert_eq!(bytes, capture::record_bytes(u32::from_le_bytes(*b"MAPK"), &payload));
    assert_eq!(world.map().unwrap().fields.checksum_cursor, 64);
    let mut published = crate::world::view_tests::FakeWorld::default();
    published.rts.map = Some(live);
    crate::world::game_hooks::GameSession::publish(
        &mut world,
        crate::world::WorldView::fixture(&published).fixture_records(),
    );
    world.install_map(Box::new(crate::world::Map::new(1.)));
    for cursor in [6400, 6464, 0] {
        assert_eq!(map::compute_checksum(&mut world), 0);
        assert_eq!(world.map_by_handle(live).unwrap().fields.checksum_cursor, cursor);
    }
    assert_eq!(map::compute_checksum(&mut world), 4025);
    assert_eq!(world.map().unwrap().fields.checksum_cursor, 0);
}

#[test]
fn sight_reaches_only_flagged_tiles_and_counts_the_local_players() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    m.near = vec![[1, 1], [2, 2], [9, 9]];
    m.water[Mock::t(2, 2)] = false;
    map::sight(&mut m, 1.0, 1.0, 2.0, true, true, sim_world);
    assert_eq!(m.log, vec!["sight 1 1 true true", "cell 1 1 true"]);
    assert_eq!(m.references[&(1, 1)], 1);
    m.log.clear();
    m.sees = false;
    map::sight(&mut m, 1.0, 1.0, 2.0, false, false, sim_world);
    assert_eq!(m.log, vec!["sight 1 1 false false"]);
    assert_eq!(m.references[&(1, 1)], 1);
}

#[test]
fn disabled_sight_skips_changes_and_visible_removal_balances_references() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    m.near = vec![[2, 1]];
    m.disabled = true;
    map::sight(&mut m, 2.0, 1.0, 1.0, false, true, sim_world);
    assert!(m.log.is_empty());
    assert!(m.references.is_empty());
    m.disabled = false;
    for add in [true, false] {
        map::sight(&mut m, 2.0, 1.0, 1.0, false, add, sim_world);
    }
    assert_eq!(m.log, ["sight 2 1 true false", "cell 2 1 true", "sight 2 1 false false", "cell 2 1 false"]);
    assert_eq!(m.references[&(2, 1)], 0);
}

#[test]
fn sight_samples_visibility_and_candidates_once_but_rechecks_the_water() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::new();
    m.near = vec![[0, 0], [1, 1], [2, 2]];
    m.dry_after_sight = Some([1, 1]);
    map::sight(&mut m, 1., 1., 2., false, true, sim_world);
    assert_eq!(m.log, ["sight 0 0 true false", "cell 0 0 true", "sight 2 2 true false", "cell 2 2 true"]);
}

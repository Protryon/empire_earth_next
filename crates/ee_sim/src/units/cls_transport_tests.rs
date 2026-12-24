//! cls_transport.rs's tests: the transports' bodies over a mock world (a small map of terrains and continent ids,
//! units with their records), each checked against the C++ body's statements worked by hand.

use super::*;
use crate::game_ids::TerrainType;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use std::collections::BTreeMap;

struct MockUnit {
    rts: Box<EeUnitsRtsUnitFields>,
    _unit: Box<EeUnitsUnitFields>,
    cx: Box<EeUnitsComplexUnitFields>,
    class: Box<EeUnitsUnitClassFields>,
    player: u64,
    location: [f32; 3],
    container: u64,
    cargo: Vec<u64>,
    waypoints: Vec<Ge3DPoint>,
    goal: i32,
    queued: i32,
    load_goal: Option<Tile>,
}

#[derive(Default)]
struct Mock {
    resumes: usize,
    move_after_path: Option<[f32; 3]>,
    checks: Vec<(&'static str, Tile)>,
    /// (terrain, continent id) by tile
    tiles: BTreeMap<(i32, i32), (TerrainType, u16)>,
    units: Vec<MockUnit>,
    /// the continents' categories by id (a continent's handle is its id + 0x1000)
    categories: BTreeMap<u16, u8>,
    links: Vec<(u16, u16)>,
    adjacent: BTreeMap<u16, Vec<u16>>,
    /// tiles a blocker stands on
    blocked: Vec<Tile>,
    /// the shore lists by (continent id, region id)
    shores: BTreeMap<(u16, u16), Vec<Tile>>,
    /// a path length for every question (10000: none)
    path: f32,
    /// the operations that write (set_location), in order
    log: Vec<String>,
}

const CONT: usize = 0x1000;

fn number(continent: Option<AreaHandle>) -> u16 {
    (continent.unwrap().raw() - CONT) as u16
}

fn tile_xy(tile: TileHandle) -> Tile {
    let tile = tile.raw() - 0x10_0000;
    [(tile / 0x100) as i32, (tile % 0x100) as i32]
}

impl Mock {
    fn map(w: i32, h: i32, terrain: TerrainType, id: u16) -> Mock {
        let mut m = Mock { path: 1.0, ..Default::default() };
        for x in 0..w {
            for y in 0..h {
                m.tiles.insert((x, y), (terrain, id));
            }
        }
        m.categories.insert(id, TR_CONTINENT_LAND);
        m
    }
    fn set(&mut self, x: i32, y: i32, terrain: TerrainType, id: u16) {
        self.tiles.insert((x, y), (terrain, id));
    }
    fn class(
        category: EEUnitCategory,
        unit_type: u32,
        f: impl FnOnce(&mut EeUnitsUnitClassFields),
    ) -> Box<EeUnitsUnitClassFields> {
        let mut c = EeUnitsUnitClassFields { category, unit_type: unit_type as _, ..Default::default() };
        f(&mut c);
        Box::new(c)
    }
    fn add(&mut self, x: i32, y: i32, class: Box<EeUnitsUnitClassFields>) -> u64 {
        let id = self.units.len() as u64 + 1;
        self.units.push(MockUnit {
            rts: Box::new(EeUnitsRtsUnitFields { tile_x: x as _, tile_y: y as _, ..Default::default() }),
            _unit: Box::default(),
            cx: Box::new(EeUnitsComplexUnitFields { is_commandable: true, ..Default::default() }),
            class,
            player: 5,
            location: [x as f32 + 0.5, y as f32 + 0.5, 0.0],
            container: 0,
            cargo: Vec::new(),
            waypoints: Vec::new(),
            goal: -1,
            queued: 0,
            load_goal: None,
        });
        id * 0x100
    }
    fn u(&mut self, obj: u64) -> &mut MockUnit {
        &mut self.units[(obj / 0x100 - 1) as usize]
    }
    fn cls(&mut self, obj: u64) -> Cls {
        Cls(*self.u(obj).class)
    }
}

impl TransportMap for Mock {
    fn surrounding_tiles(&mut self, unit: Option<crate::ids::UnitHandle>) -> Vec<Tile> {
        let t = Un(self.unit(unit)).tile();
        ring_tiles(t[0], t[1]).to_vec()
    }
    fn line_blocked(&mut self, _from: Tile, to: Tile, _sim_world: &crate::World) -> bool {
        self.checks.push(("line", to));
        false
    }
    fn unload_origin(&mut self, unit: Option<crate::ids::UnitHandle>) -> (Tile, crate::units::uu_line::CombatCapture) {
        (self.unit(unit).tile, Default::default())
    }
    fn unit(&mut self, obj: Option<crate::ids::UnitHandle>) -> TrUnit {
        let u = self.u(crate::ids::UnitHandle::opt_u64(obj));
        TrUnit {
            uu: EeUnitsUuUnit {
                obj,
                player: crate::ids::PlayerHandle::from_u64(u.player),
                location: u.location,
                ..Default::default()
            },
            tile: [u.rts.tile_x as i32, u.rts.tile_y as i32],
            class: *u.class,
            cx: (*u.cx).clone(),
        }
    }
    fn map_tile(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> Option<TileHandle> {
        self.tiles.contains_key(&(x, y)).then(|| TileHandle::fixture(0x10_0000 + (x as usize) * 0x100 + y as usize))
    }
    fn tile_terrain(&mut self, tile: TileHandle) -> TerrainType {
        let [x, y] = tile_xy(tile);
        self.tiles[&(x, y)].0
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        x == 0 || y == 0
    }
    fn tile_visible_to(&mut self, _tile: TileHandle, player: Option<crate::ids::PlayerHandle>) -> bool {
        player == crate::ids::PlayerHandle::from_raw(5)
    }
    fn tile_location(&mut self, x: i32, y: i32) -> Ge3DPoint {
        Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: 0.0 }
    }
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.tiles.get(&(x, y)).map_or(0, |t| t.1)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> Option<AreaHandle> {
        match self.continent_id(x, y) {
            0 => None,
            id => Some(AreaHandle::fixture(CONT + usize::from(id))),
        }
    }
    fn continent_number(&mut self, continent: Option<AreaHandle>) -> u16 {
        number(continent)
    }
    fn continent_category(&mut self, continent: Option<AreaHandle>) -> u8 {
        self.categories.get(&number(continent)).copied().unwrap_or(0)
    }
    fn continent_by_id(&mut self, id: u16) -> Option<AreaHandle> {
        self.categories.contains_key(&id).then(|| AreaHandle::fixture(CONT + usize::from(id)))
    }
    fn continent_of(&mut self, [x, y]: Tile, _kind: PathRegion) -> u16 {
        // the region of a tile: its id + 100 on water
        match self.tiles.get(&(x, y)) {
            Some(&(TerrainType::DEEP_WATER, id)) => id,
            Some(_) => 0,
            None => 0,
        }
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        self.links.contains(&(row, column))
    }
    fn next_to_area(&mut self, x: i32, y: i32, id: u16) -> bool {
        ring_tiles(x, y).iter().chain(std::iter::once(&[x, y])).any(|t| self.continent_id(t[0], t[1]) == id)
    }
    fn adjacent_ids(&mut self, id: u16) -> Vec<u16> {
        self.adjacent.get(&id).cloned().unwrap_or_default()
    }
    fn shore_in_region(&mut self, continent: Option<AreaHandle>, id: u16, _kind: PathRegion) -> Vec<Tile> {
        self.shores.get(&(number(continent), id)).cloned().unwrap_or_default()
    }
    fn shore_next_to(&mut self, continent: Option<AreaHandle>, id: u16) -> Vec<Tile> {
        self.shores.get(&(number(continent), id)).cloned().unwrap_or_default()
    }
    fn blocked(
        &mut self,
        _player: Option<crate::ids::PlayerHandle>,
        _unit_type: u32,
        tile: TileHandle,
        _sim_world: &crate::World,
    ) -> bool {
        let at = tile_xy(tile);
        self.checks.push(("standing", at));
        self.blocked.contains(&at)
    }
    fn tile_line(&mut self, _: &crate::units::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
        // a straight line along x or y (the tests' lines)
        let (dx, dy) = ((to[0] - from[0]).signum(), (to[1] - from[1]).signum());
        let n = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
        (0..=n).map(|i| [from[0] + dx * i, from[1] + dy * i]).collect()
    }
    fn tiles_in_radius(&mut self, at: Tile) -> Vec<Tile> {
        let mut out = Vec::new();
        for x in -2..=2 {
            for y in -2..=2 {
                out.push([at[0] + x, at[1] + y]);
            }
        }
        out
    }
    fn line_tiles(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        self.tile_line(&Default::default(), from, to)
    }
    fn load_goal_tile(&mut self, unit: Option<crate::ids::UnitHandle>) -> Option<Tile> {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).load_goal
    }
    fn cargo(&mut self, unit: Option<crate::ids::UnitHandle>, index: i32) -> Option<crate::ids::UnitHandle> {
        crate::ids::UnitHandle::from_u64(self.u(crate::ids::UnitHandle::opt_u64(unit)).cargo[index as usize])
    }
    fn container(&mut self, unit: Option<crate::ids::UnitHandle>) -> Option<crate::ids::UnitHandle> {
        crate::ids::UnitHandle::from_u64(self.u(crate::ids::UnitHandle::opt_u64(unit)).container)
    }
    fn waypoints(&mut self, unit: Option<crate::ids::UnitHandle>) -> i32 {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).waypoints.len() as i32
    }
    fn next_waypoint(&mut self, unit: Option<crate::ids::UnitHandle>) -> Ge3DPoint {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).waypoints.first().copied().unwrap_or_default()
    }
    fn queue_goals(&mut self, unit: Option<crate::ids::UnitHandle>, _index: i32) -> i32 {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).queued
    }
    fn goal_kind(&mut self, unit: Option<crate::ids::UnitHandle>, _sim_world: &crate::World) -> i32 {
        self.u(crate::ids::UnitHandle::opt_u64(unit)).goal
    }
}

fn can_load(m: &mut Mock, cls: Cls, t: u64, u: u64, sim_world: &mut crate::World) -> bool {
    Boarding::read(m, cls, crate::ids::UnitHandle::from_u64(t), crate::ids::UnitHandle::from_u64(u), sim_world)
        .finish(m, sim_world)
}
#[allow(clippy::too_many_arguments)]
fn can_unload_near(
    m: &mut Mock,
    cls: Cls,
    t: u64,
    u: u64,
    unload: Tile,
    first: Tile,
    destination: Tile,
    sim_world: &mut crate::World,
) -> bool {
    Trial::read(
        m,
        cls,
        crate::ids::UnitHandle::from_u64(t),
        crate::ids::UnitHandle::from_u64(u),
        unload,
        first,
        destination,
    )
    .is_some_and(|trial| trial.run(m, sim_world))
}
fn unload_tiles(m: &mut Mock, cls: Cls, t: u64, dest: Tile, out: &mut [Tile; 3], sim_world: &mut crate::World) -> bool {
    let Some(plan) = Unload::read(m, cls, crate::ids::UnitHandle::from_u64(t), dest, out, sim_world) else {
        return false;
    };
    plan.finish(m, out, sim_world);
    true
}

impl TrHost for Mock {
    fn retry_load(&mut self, plan: &Boarding, sim_world: &crate::World) -> bool {
        self.resumes += 1;
        plan.recheck(self, sim_world)
    }
    fn cargo_trial(&mut self, route: &mut Route, line: bool, sim_world: &crate::World) -> Option<Trial> {
        self.resumes += 1;
        route.trial(self, line, sim_world)
    }

    fn path_length(
        &mut self,
        unit: Option<crate::ids::UnitHandle>,
        _tile: &mut Tile,
        _walls: bool,
        _sim_world: &mut crate::World,
    ) -> f32 {
        if let Some(position) = self.move_after_path.take() {
            self.u(crate::ids::UnitHandle::opt_u64(unit)).location = position;
        }
        self.path
    }
    fn set_location(&mut self, unit: Option<crate::ids::UnitHandle>, point: Ge3DPoint, _sim_world: &mut crate::World) {
        self.log.push(format!("set {:x} {} {}", crate::ids::UnitHandle::opt_u64(unit), point.x, point.y));
    }
}

fn land_transport(m: &mut Mock, x: i32, y: i32) -> u64 {
    m.add(
        x,
        y,
        Mock::class(EEUnitCategory::kUnitCategoryLandTransport, 0x50, |c| {
            c.load_range = 2.0;
            c.unload_range = 3.0;
            c.max_velocity = 2.0;
        }),
    )
}

fn soldier(m: &mut Mock, x: i32, y: i32) -> u64 {
    m.add(
        x,
        y,
        Mock::class(EEUnitCategory::kUnitCategoryLand8, 0x10, |c| {
            c.can_enter_land_transports = true;
            c.can_enter_sea_transports = true;
            c.max_velocity = 1.0;
        }),
    )
}

#[test]
fn the_ring_lists_the_sides_then_the_corners() {
    assert_eq!(ring_tiles(5, 5), [[5, 6], [5, 4], [6, 5], [4, 5], [4, 6], [6, 6], [6, 4], [4, 4]]);
}

#[test]
fn tile_distances_square_in_long_and_sum_as_floats() {
    assert_eq!(tile_distance_squared([0, 0], [3, 4]), 25.0);
    assert_eq!(tile_distance_long([1, 1], [4, 5]), 25);
    assert_eq!(tile_distance_squared([TR_NONE, 0], [0, 0]), 1.0e8);
}

fn unit_handle(unit: u64) -> UnitHandle {
    UnitHandle::from_u64(unit).unwrap()
}

#[test]
fn the_gathering_tile_is_the_nearest_unit_first_found_on_ties() {
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let a = soldier(&mut m, 5, 5);
    let b = soldier(&mut m, 2, 2);
    let c = soldier(&mut m, 2, 2);
    let mut out = [9, 9];
    assert_eq!(gathering_tile(&mut m, &[a, b, c].map(unit_handle), [1, 1], &mut out), 1);
    assert_eq!(out, [2, 2]);
    let mut out = [9, 9];
    assert_eq!(gathering_tile(&mut m, &[], [1, 1], &mut out), 0);
    assert_eq!(out, [9, 9]);
}

#[test]
fn the_carry_tests_read_the_cargo_class_and_the_continents() {
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 3, 3);
    let s = soldier(&mut m, 4, 4);
    let cls = m.cls(t);
    assert!(can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(t), crate::ids::UnitHandle::from_u64(s)));
    m.set(4, 4, TerrainType::LAND, 2);
    assert!(!can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(t), crate::ids::UnitHandle::from_u64(s)));
    m.u(s).rts.tile_x = TR_NONE as _;
    assert!(!can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(t), crate::ids::UnitHandle::from_u64(s)));
    // a plain class carries nothing
    let plain = Cls(*Mock::class(EEUnitCategory::kUnitCategoryLand8, 0x10, |_| {}));
    assert!(!can_carry(&mut m, plain, crate::ids::UnitHandle::from_u64(t), crate::ids::UnitHandle::from_u64(s)));
}

#[test]
fn naval_carry_needs_connected_continents() {
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let ship = m.add(3, 3, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    let s = soldier(&mut m, 8, 8);
    m.set(8, 8, TerrainType::LAND, 2);
    m.categories.insert(2, TR_CONTINENT_LAND);
    m.categories.insert(3, TR_CONTINENT_WATER);
    let cls = m.cls(ship);
    assert!(!can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), crate::ids::UnitHandle::from_u64(s)));
    // continent 1 borders water 3, which links to continent 2 (mTileFlags[to * w + neighbour])
    m.adjacent.insert(1, vec![3]);
    m.links.push((2, 3));
    assert!(can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), crate::ids::UnitHandle::from_u64(s)));
    // a cliff neighbour does not connect
    m.categories.insert(3, TR_CONTINENT_CLIFF);
    assert!(!can_carry(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), crate::ids::UnitHandle::from_u64(s)));
}

#[test]
fn unload_tests_by_kind() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    m.set(5, 5, TerrainType::CLIFF, 1);
    m.set(6, 6, TerrainType::LAND, 2);
    let t = land_transport(&mut m, 3, 3);
    let cls = m.cls(t);
    assert!(can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(t), 4, 4, sim_world));
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(t), 5, 5, sim_world), "a cliff");
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(t), 0, 4, sim_world), "a map edge");
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(t), 6, 6, sim_world), "another continent");
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(t), 20, 4, sim_world), "off the map");
    // the fortress: within its unload range (3) of the transport's location
    let f = m.add(3, 3, Mock::class(EEUnitCategory::kUnitCategoryFortress, 0x70, |c| c.unload_range = 3.0));
    let fc = m.cls(f);
    assert!(can_unload_at(&mut m, fc, crate::ids::UnitHandle::from_u64(f), 5, 3, sim_world));
    assert!(!can_unload_at(&mut m, fc, crate::ids::UnitHandle::from_u64(f), 7, 3, sim_world));
    // a teleporter: any visible tile
    let tp = m.add(3, 3, Mock::class(EEUnitCategory::kUnitCategoryFortress, TR_TYPE_TELEPORTER, |_| {}));
    let tc = m.cls(tp);
    assert!(can_unload_at(&mut m, tc, crate::ids::UnitHandle::from_u64(tp), 6, 6, sim_world));
    m.u(tp).player = 6;
    assert!(!can_unload_at(&mut m, tc, crate::ids::UnitHandle::from_u64(tp), 6, 6, sim_world));
    // the helicopter: not deep water
    let h = m.add(3, 3, Mock::class(EEUnitCategory::kUnitCategoryHelicopterTransport, 0x71, |_| {}));
    let hc = m.cls(h);
    m.set(7, 7, TerrainType::DEEP_WATER, 3);
    assert!(!can_unload_at(&mut m, hc, crate::ids::UnitHandle::from_u64(h), 7, 7, sim_world));
    assert!(can_unload_at(&mut m, hc, crate::ids::UnitHandle::from_u64(h), 6, 6, sim_world));
}

#[test]
fn a_naval_transport_unloads_where_its_water_links() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    for y in 0..10 {
        m.set(5, y, TerrainType::DEEP_WATER, 3);
    }
    m.categories.insert(3, TR_CONTINENT_WATER);
    m.categories.insert(2, TR_CONTINENT_LAND);
    for x in 6..10 {
        for y in 0..10 {
            m.set(x, y, TerrainType::LAND, 2);
        }
    }
    let ship = m.add(5, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    let cls = m.cls(ship);
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), 7, 4, sim_world));
    m.links.push((3, 2));
    assert!(can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), 7, 4, sim_world));
    assert!(!can_unload_at(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), 5, 3, sim_world), "deep water");
}

#[test]
fn can_load_by_path_or_next_to_the_transport() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 3, 3);
    let s = soldier(&mut m, 4, 3);
    let cls = m.cls(t);
    m.path = 1.5;
    assert!(can_load(&mut m, cls, t, s, sim_world), "1.5 * 1.5 <= 4");
    m.path = 3.0;
    assert!(can_load(&mut m, cls, t, s, sim_world), "a surrounding tile");
    m.u(s).rts.tile_x = 6;
    assert!(!can_load(&mut m, cls, t, s, sim_world));
}

#[test]
fn can_load_across_water_through_the_goal_tile() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    m.set(6, 3, TerrainType::LAND, 2);
    let t = land_transport(&mut m, 3, 3);
    let s = soldier(&mut m, 6, 3);
    let cls = m.cls(t);
    m.u(t).load_goal = Some([5, 3]);
    m.path = 1.0;
    // the unit is 1.5 from the tile (2.25 < 4), the transport 2.5 more: 6.25 + 2.25 >= 4
    assert!(!can_load(&mut m, cls, t, s, sim_world));
    m.u(t).location = [5.0, 3.0, 0.0];
    assert!(can_load(&mut m, cls, t, s, sim_world));
    m.path = TR_NO_PATH;
    assert!(can_load(&mut m, cls, t, s, sim_world), "close enough with a clear line");
    m.move_after_path = Some([9.0, 3.0, 0.0]);
    m.checks.clear();
    assert!(!can_load(&mut m, cls, t, s, sim_world), "failed path can move the cargo out of range");
    assert!(m.checks.is_empty(), "line check must use the new location");
}

#[test]
fn can_unload_near_tries_the_cargo_on_the_tile_and_takes_it_off() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 3, 3);
    let s = soldier(&mut m, 4, 4);
    let cls = m.cls(t);
    m.path = 2.0;
    assert!(can_unload_near(&mut m, cls, t, s, [3, 3], [3, 3], [5, 5], sim_world));
    assert_eq!(m.log, vec![format!("set {s:x} 3.5 3.5"), format!("set {s:x} -10000 -10000")]);
    m.path = 3.0;
    assert!(!can_unload_near(&mut m, cls, t, s, [3, 3], [3, 3], [5, 5], sim_world), "9 is not under 9");
    // across water: the transport's distance to the first cargo tile counts
    m.set(5, 5, TerrainType::LAND, 2);
    m.path = 1.0;
    m.log.clear();
    assert!(can_unload_near(&mut m, cls, t, s, [3, 3], [4, 4], [5, 5], sim_world));
    assert!(!can_unload_near(&mut m, cls, t, s, [3, 3], [6, 6], [5, 5], sim_world));
    assert_eq!(m.log.len(), 2, "the far tile is never tried");
}

#[test]
fn the_landing_tile_from_deep_water_is_the_free_ring_tile_nearest_the_target() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    for y in 0..10 {
        m.set(4, y, TerrainType::DEEP_WATER, 3);
    }
    let ship = m.add(4, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    let cls = m.cls(ship);
    // the ring tiles next to the water continent 3: x 3 and 5
    assert_eq!(
        landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [4, 4], [8, 4], sim_world),
        Some([5, 4])
    );
    m.blocked.push([5, 4]);
    m.checks.clear();
    // (5, 5) and (5, 3) are equally near: a tie goes to the later ring tile (`<=`)
    assert_eq!(
        landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [4, 4], [8, 4], sim_world),
        Some([5, 3])
    );
    assert_eq!(&m.checks[..3], &[("standing", [5, 4]), ("standing", [3, 4]), ("line", [3, 4])]);
    // shallow water and land: the unload tile itself; a cliff: the transport's tile; off the map: nothing
    assert_eq!(
        landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [2, 2], [8, 4], sim_world),
        Some([2, 2])
    );
    m.set(2, 2, TerrainType::CLIFF, 1);
    assert_eq!(
        landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [2, 2], [8, 4], sim_world),
        Some([4, 4])
    );
    assert_eq!(landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [20, 2], [8, 4], sim_world), None);
}

#[test]
fn the_best_shore_tile_scans_from_the_last_tile_down() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    for y in 0..10 {
        m.set(5, y, TerrainType::DEEP_WATER, 3);
    }
    for x in 6..10 {
        for y in 0..10 {
            m.set(x, y, TerrainType::LAND, 2);
        }
    }
    m.categories.insert(2, TR_CONTINENT_LAND);
    m.categories.insert(3, TR_CONTINENT_WATER);
    let ship = m.add(5, 2, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    // continent 2's shore in water region 3: two tiles, equally far from the target: the earlier one wins (the scan
    // runs from the last down and keeps ties)
    m.shores.insert((2, 3), vec![[6, 4], [6, 6]]);
    let mut out = [0, 0];
    let d = best_shore_tile(
        &mut m,
        crate::ids::UnitHandle::from_u64(ship),
        [5, 2],
        [8, 5],
        [8, 5],
        false,
        &mut out,
        sim_world,
    );
    assert_eq!(out, [6, 4]);
    assert_eq!(d, ee_base::math::um::sqrt(5.0));
    // none: -10000 and 0
    m.shores.clear();
    let mut out = [0, 0];
    assert_eq!(
        best_shore_tile(
            &mut m,
            crate::ids::UnitHandle::from_u64(ship),
            [5, 2],
            [8, 5],
            [8, 5],
            false,
            &mut out,
            sim_world
        ),
        0.0
    );
    assert_eq!(out, [TR_NONE, TR_NONE]);
}

#[test]
fn filtering_keeps_the_order_of_both_lists() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 3, 3);
    let a = soldier(&mut m, 4, 4);
    let b = soldier(&mut m, 5, 5);
    let c = soldier(&mut m, 6, 6);
    let d = soldier(&mut m, 7, 7);
    m.u(b).cx.calamity_flags = 0x10;
    m.u(d).container = t;
    let cls = m.cls(t);
    let (mut units, mut rejected) =
        ([a, b, c, d].map(UnitHandle::from_u64).to_vec(), vec![Some(UnitHandle::fixture(99))]);
    filter_loadable(&mut m, cls, &mut units, crate::ids::UnitHandle::from_u64(t), &mut rejected, sim_world);
    assert_eq!(units, [a, c].map(UnitHandle::from_u64));
    assert_eq!(rejected, [99, b, d].map(UnitHandle::from_u64));
}

#[test]
fn the_land_rendezvous_splits_the_line_by_speed() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(20, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 2, 5);
    let s = soldier(&mut m, 11, 5);
    let cls = m.cls(t);
    let (mut a, mut b) = ([0, 0], [0, 0]);
    rendezvous_tiles(&mut m, cls, &[unit_handle(s)], crate::ids::UnitHandle::from_u64(t), &mut a, &mut b, sim_world);
    assert_eq!(m.resumes, 0, "the entire land rendezvous shares a single borrow");
    // ten line tiles, the transport's share 2 / 3: index 6
    assert_eq!(a, [8, 5]);
    assert_eq!(b, [8, 5]);
}

#[test]
fn meeting_tiles_fall_back_to_the_nearest_open_tile() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let t = land_transport(&mut m, 2, 2);
    let s = soldier(&mut m, 6, 6);
    let cls = m.cls(t);
    m.set(6, 6, TerrainType::LAND, 2);
    let (mut io_t, mut io_u) = ([2, 2], [6, 6]);
    meeting_tiles(
        &mut m,
        cls,
        crate::ids::UnitHandle::from_u64(t),
        crate::ids::UnitHandle::from_u64(s),
        &mut io_t,
        &mut io_u,
        sim_world,
    );
    // the nearest tile on the transport's continent within two: (5, 5)... the sort's first at distance 1 is (5, 6)
    assert_eq!(io_u, [5, 6]);
}

#[test]
fn unload_tiles_by_kind() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let f = m.add(3, 3, Mock::class(EEUnitCategory::kUnitCategoryFortress, 0x70, |_| {}));
    let cls = m.cls(f);
    let mut out = [[0, 0]; 3];
    assert!(unload_tiles(&mut m, cls, f, [7, 7], &mut out, sim_world));
    assert_eq!(out, [[3, 3]; 3]);
    let t = land_transport(&mut m, 3, 3);
    let cls = m.cls(t);
    assert!(unload_tiles(&mut m, cls, t, [7, 7], &mut out, sim_world));
    assert_eq!(out, [[7, 7]; 3]);
    let plain = Cls(*Mock::class(EEUnitCategory::kUnitCategoryLand8, 0x10, |_| {}));
    let mut out = [[1, 1]; 3];
    assert!(!unload_tiles(&mut m, plain, t, [7, 7], &mut out, sim_world));
    assert_eq!(out, [[1, 1]; 3]);
}

#[test]
fn a_naval_transport_arrives_at_its_last_tile_at_speed_or_slow() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::DEEP_WATER, 3);
    let ship = m.add(4, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    m.u(ship).cx.collision_radius = 0.5;
    assert!(naval_has_arrived(&mut m, crate::ids::UnitHandle::from_u64(ship), 0.01, sim_world), "slow");
    assert!(!naval_has_arrived(&mut m, crate::ids::UnitHandle::from_u64(ship), 0.3, sim_world));
    m.u(ship).waypoints = vec![Ge3DPoint { x: 4.2, y: 4.7, z: 0.0 }, Ge3DPoint::default()];
    assert!(naval_has_arrived(&mut m, crate::ids::UnitHandle::from_u64(ship), 0.3, sim_world));
    assert!(!naval_has_arrived(&mut m, crate::ids::UnitHandle::from_u64(ship), 0.6, sim_world));
    m.u(ship).cx.collision_state = 8;
    assert!(naval_has_arrived(&mut m, crate::ids::UnitHandle::from_u64(ship), 0.6, sim_world), "sinking");
}

#[test]
fn a_deep_water_ring_without_a_shore_needs_no_continuation() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::DEEP_WATER, 3);
    let ship = m.add(4, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    let cls = m.cls(ship);
    assert_eq!(
        landing_tile(&mut m, cls, crate::ids::UnitHandle::from_u64(ship), [4, 4], [8, 4], sim_world),
        Some([4, 4])
    );
    assert_eq!(m.resumes, 0);
    assert!(m.checks.is_empty());
}

#[test]
fn a_reachable_destination_still_runs_the_second_cargo_trial() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    let ship = m.add(4, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |c| c.unload_range = 3.0));
    let cargo = soldier(&mut m, 4, 4);
    m.u(ship).cargo.push(cargo);
    let cls = m.cls(ship);
    let mut out = [[0, 0]; 3];
    assert!(unload_tiles(&mut m, cls, ship, [5, 4], &mut out, sim_world));
    assert_eq!(out, [[5, 4]; 3]);
    let trial = [format!("set {cargo:x} 5.5 4.5"), format!("set {cargo:x} -10000 -10000")];
    assert_eq!(m.log.len(), 4);
    assert_eq!(&m.log[..2], &trial);
    assert_eq!(&m.log[2..], &trial);
}

#[test]
fn naval_rendezvous_checks_the_shore_in_one_borrow() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::map(10, 10, TerrainType::LAND, 1);
    m.set(4, 4, TerrainType::DEEP_WATER, 3);
    m.categories.insert(3, TR_CONTINENT_WATER);
    m.links.push((3, 1));
    m.shores.insert((3, 3), vec![[4, 4]]);
    let ship = m.add(4, 4, Mock::class(EEUnitCategory::kUnitCategoryNavalTransport, 0x60, |_| {}));
    let passenger = soldier(&mut m, 8, 4);
    let cls = m.cls(ship);
    let (mut berth, mut shore) = ([0, 0], [0, 0]);
    rendezvous_tiles(
        &mut m,
        cls,
        &[unit_handle(passenger)],
        crate::ids::UnitHandle::from_u64(ship),
        &mut berth,
        &mut shore,
        sim_world,
    );
    assert_eq!(berth, [4, 4]);
    assert_eq!(m.resumes, 0);
    assert!(m.checks.contains(&("line", [5, 4])));
    assert_eq!(shore, [5, 4]);
}

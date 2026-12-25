//! The round-2 unit utilities' tests (uu_world.rs) over a small world of their own: the units' frames and the
//! writes the bodies make, recorded in order.

use crate::astar::cm_query::PathRegion;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, ClassId, GroupId, MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitCategory;
use crate::units::uu_line::{LineResult, WallProbe};
use ee_data::known;
use std::collections::BTreeMap;

use ee_base::math::types::GeTransformation;

use crate::units::host::Numbered;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::units::uu::*;
use crate::units::uu_tiles::Tile;
use crate::units::uu_world::*;

struct Unit {
    rts: Box<EeUnitsRtsUnitFields>,
    unit: Box<EeUnitsUnitFields>,
    cx: Box<EeUnitsComplexUnitFields>,
    class: Box<EeUnitsUnitClassFields>,
    player: u64,
    location: [f32; 3],
    command: EEUnitActionID,
    goal: Option<crate::unit_ids::EEUnitGoalKind>,
}

/// A map of `w` x `h` flat tiles at height 0, the units on it, and every write the bodies make (`acts`).
#[derive(Default)]
struct World {
    tiles: BTreeMap<(i32, i32), Vec<UnitHandle>>,
    heights: BTreeMap<(i32, i32), f32>,
    units: Vec<Unit>,
    acts: Vec<String>,
    near: Vec<UnitHandle>,
    group: Vec<UnitHandle>,
    replacement_builder: Option<UnitHandle>,
    search_reads: usize,
    assignments: Vec<(UnitHandle, UnitHandle)>,
    off_map: Option<UnitHandle>,
    path: Option<Tile>,
    map_reads: u32,
    placement_reads: u32,
    surfaces: u32,
    terrain_reads: u32,
    sight: f32,
}

fn h_of(obj: UnitHandle) -> usize {
    obj.raw() / 0x100 - 1
}

impl World {
    fn new(w: i32, h: i32) -> World {
        let mut m = World { sight: 4.0, ..Default::default() };
        for x in 0..w {
            for y in 0..h {
                m.tiles.insert((x, y), Vec::new());
            }
        }
        m
    }
    fn add(
        &mut self,
        x: i32,
        y: i32,
        unit_type: ClassId,
        player: u64,
        f: impl FnOnce(&mut EeUnitsUnitClassFields),
    ) -> UnitHandle {
        let mut class = EeUnitsUnitClassFields { unit_type: unit_type as _, tile_size: 1, ..Default::default() };
        class.inner_collision_sphere = 0.5;
        f(&mut class);
        let id = self.units.len() as u64 + 1;
        self.units.push(Unit {
            rts: Box::new(EeUnitsRtsUnitFields {
                tile_xy: Some([x, y]),
                unit_id: (id * 10) as _,
                is_valid: true,
                ..Default::default()
            }),
            unit: Box::new(EeUnitsUnitFields { hit_points: 10, ..Default::default() }),
            cx: Box::default(),
            class: Box::new(class),
            player,
            location: [x as f32 + 0.5, y as f32 + 0.5, 0.0],
            command: EEUnitActionID::kActionIdle,
            goal: None,
        });
        let obj = UnitHandle::from_u64(id * 0x100).unwrap();
        if let Some(t) = self.tiles.get_mut(&(x, y)) {
            t.push(obj);
        }
        obj
    }
    fn u(&self, obj: UnitHandle) -> &Unit {
        &self.units[h_of(obj)]
    }
}

/// The class of a unit of the mock world: the number after the unit's.
fn class_of(unit: UnitHandle) -> Option<UnitClassHandle> {
    UnitClassHandle::from_u64(unit.raw_u64() + 1)
}

fn tile_handle(x: i32, y: i32) -> TileHandle {
    TileHandle::from_u64(0x1_0000_0000 | ((x as u32 as u64) << 16) | (y as u32 as u64)).unwrap()
}

fn tile_of(tile: TileHandle) -> (i32, i32) {
    let tile = tile.raw_u64();
    (((tile >> 16) & 0xffff) as u16 as i16 as i32, (tile & 0xffff) as u16 as i16 as i32)
}

impl SearchHost for World {
    fn search_terrain<R>(&mut self, read: impl FnOnce(&mut dyn SearchTerrain) -> R) -> R {
        self.terrain_reads += 1;
        read(self)
    }
    fn position(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        self.u(obj.unwrap()).location
    }
    fn line_blocked(&mut self, _from: Tile, _to: Tile, _sim_world: &crate::World) -> bool {
        false
    }
}

impl SearchTerrain for World {
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        point
    }
    fn terrain_tilt(&mut self, _m: &GeTransformation, _roll: bool) -> f32 {
        0.0
    }
    fn continent_of(&mut self, _tile: Tile, _kind: PathRegion) -> u16 {
        1
    }

    fn surrounding_tiles(&mut self, _target: Option<UnitHandle>, _virtual_call: bool) -> Vec<Tile> {
        Vec::new()
    }

    fn container_continent(&mut self, _container: Option<UnitHandle>, _unit: Option<UnitHandle>) -> Option<AreaHandle> {
        Some(AreaHandle::fixture(1))
    }
    fn linked(&mut self, _a: Option<AreaHandle>, _b: Option<AreaHandle>) -> bool {
        false
    }
    fn passable_flags(&mut self, _class: Option<UnitClassHandle>, _unit: Option<UnitHandle>) -> i32 {
        1
    }
    fn build_continent(&mut self, _at: Tile) -> u16 {
        1
    }
    fn build_region(&mut self, id: u16) -> Option<AreaHandle> {
        AreaHandle::from_u64(id.into())
    }
    fn selected_region(
        &mut self,
        _player: Option<PlayerHandle>,
    ) -> Option<(AreaHandle, Option<crate::astar::kinds::ContinentCategory>)> {
        None
    }
    fn citizen_flags(&mut self, _player: Option<PlayerHandle>) -> i32 {
        1
    }
    fn surface(&mut self, tile: TileHandle) -> TerrainType {
        self.surfaces += 1;
        self.tile_terrain(tile)
    }
    fn flat_site(&mut self, [x, y]: Tile) -> bool {
        self.is_tile_flat(x, y)
    }
    fn tile_continent(&mut self, _tile: Tile) -> Option<AreaHandle> {
        Some(AreaHandle::fixture(1))
    }
    fn connected_for(&mut self, _unit: Option<UnitHandle>, [a, b]: [Option<AreaHandle>; 2]) -> bool {
        a == b
    }
    fn connected(&mut self, [a, b]: [Option<AreaHandle>; 2], _flags: i32) -> bool {
        a == b
    }
    fn drop_point(&mut self, target: Option<UnitHandle>) -> [f32; 3] {
        let l = self.u(target.unwrap()).location;
        [l[0], l[1] + 1.0, l[2]]
    }
    fn unit_point(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        self.position(obj)
    }
    fn crosses_trees(&mut self, actor: crate::units::unit_queries::UnitQueries) -> bool {
        self.can_move_on_terrain(actor.class, actor.unit, TerrainType::FOREST)
    }
}

impl crate::units::uu::UnitEdits for World {
    fn set_animation(&mut self, complex: Option<UnitHandle>, animation: i32, _sim_world: &mut crate::World) {
        self.acts.push(format!("animation {} {animation}", h_of(complex.unwrap())));
    }
    fn set_transformation(
        &mut self,
        complex: Option<UnitHandle>,
        m: &GeTransformation,
        _sim_world: &mut crate::World,
    ) -> [[f32; 4]; 4] {
        self.acts.push(format!("frame {}", h_of(complex.unwrap())));
        m.m
    }
    fn center_offset(
        &mut self,
        _complex: Option<UnitHandle>,
        x: f32,
        y: f32,
        _sim_world: &mut crate::World,
    ) -> (f32, f32) {
        (x, y)
    }
}

impl UuHost for World {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader), _sim_world: &crate::World) {
        self.placement_reads += 1;
        read(self)
    }
    fn published_map(&mut self, _sim_world: &crate::World) -> PublishedMap {
        self.map_reads += 1;
        PublishedMap { handle: Some(MapHandle::fixture(7)), size: 16 }
    }
    fn map_tile(&mut self, _map: Option<MapHandle>, x: i32, y: i32, _sim_world: &crate::World) -> Option<TileHandle> {
        if self.tiles.contains_key(&(x, y)) {
            Some(tile_handle(x, y))
        } else {
            None
        }
    }
    fn tile_terrain(&mut self, _tile: TileHandle) -> TerrainType {
        TerrainType::LAND
    }
    fn tile_height(&mut self, tile: TileHandle) -> f32 {
        self.heights.get(&tile_of(tile)).copied().unwrap_or(0.0)
    }
    fn tile_units(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>> {
        self.tiles[&tile_of(tile)].iter().copied().map(Some).collect()
    }
    fn is_edge_tile(&mut self, _x: i32, _y: i32, _sim_world: &crate::World) -> bool {
        false
    }
    fn raised_corners(&mut self, _map: Option<MapHandle>, _x: i32, _y: i32) -> i32 {
        0
    }
    fn mesh_z(&mut self, _map: Option<MapHandle>, x: i32, y: i32) -> f32 {
        (x + y) as f32 * 0.1
    }
    fn mesh_ground(&mut self, _x: f32, _y: f32) -> f32 {
        0.05
    }
    fn unit(&mut self, obj: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsUuUnit {
        if obj.is_none() {
            return EeUnitsUuUnit::default();
        }
        let u = self.u(obj.unwrap());
        EeUnitsUuUnit {
            obj,
            rts: *u.rts,
            unit: *u.unit,
            cx: Some(crate::units::uu::UuComplexFields::from_fields(&u.cx)),
            class_fields: Some(*u.class),
            class_obj: class_of(obj.unwrap()),
            complex: obj,
            player: Option::<PlayerHandle>::numbered(u.player as usize),
            tile: Some(tile_handle(u.rts.tile_or_far()[0], u.rts.tile_or_far()[1])),
            player_id: u.player as i32,
            on_map: u8::from(self.off_map != obj),
            location: u.location,
            has_stats: 1,
            command: u.command,
            ..Default::default()
        }
    }
    fn class_of_type(&mut self, unit_type: ClassId, _sim_world: &crate::World) -> EeUnitsUuClass {
        match self.units.iter().position(|u| u.class.unit_type == unit_type) {
            Some(i) => EeUnitsUuClass {
                obj: UnitClassHandle::from_u64((i as u64 + 1) * 0x100 + 1),
                fields: *self.units[i].class,
                ..Default::default()
            },
            None => EeUnitsUuClass::default(),
        }
    }
    fn class(&mut self, class_obj: Option<UnitClassHandle>) -> EeUnitsUuClass {
        EeUnitsUuClass {
            obj: class_obj,
            fields: *self.u(UnitHandle::from_u64(UnitClassHandle::opt_u64(class_obj) - 1).unwrap()).class,
            ..Default::default()
        }
    }
    fn passable_by(&mut self, _obj: Option<UnitHandle>, _by: Option<UnitHandle>) -> bool {
        false
    }
    fn can_move_on_terrain(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        terrain: TerrainType,
    ) -> bool {
        // the even units move on terrain 1
        terrain == TerrainType::DEEP_WATER && h_of(unit.unwrap()).is_multiple_of(2)
    }
    fn continent_tile_flag(&mut self, _x: i32, _y: i32) -> i32 {
        0
    }
    fn tile_line(
        &mut self,
        _: &crate::units::uu_line::CombatCapture,
        [x1, y1]: Tile,
        [x2, _y2]: Tile,
        _ends: bool,
        _thin: bool,
    ) -> Vec<Tile> {
        self.acts.push(format!("line {x1} {y1} {x2}"));
        // a horizontal line without its ends
        let step = if x2 >= x1 { 1 } else { -1 };
        let mut out = Vec::new();
        let mut x = x1 + step;
        while x != x2 {
            out.push([x, y1]);
            x += step;
        }
        out
    }
    fn reserved(&mut self, _group: GroupId, _point: [f32; 3], _sim_world: &crate::World) -> bool {
        false
    }
    fn enemy(&mut self, player: Option<PlayerHandle>, other_id: i32, _sim_world: &crate::World) -> bool {
        player != Option::<PlayerHandle>::numbered(other_id as usize)
    }
    fn is_human(&mut self, _player: Option<PlayerHandle>, _sim_world: &crate::World) -> bool {
        false
    }
    fn inspect_unit(
        &mut self,
        obj: Option<UnitHandle>,
        _overlap: Option<Overlap>,
        sim_world: &crate::World,
    ) -> (EeUnitsUuUnit, bool) {
        (self.unit(obj, sim_world), false)
    }
    fn part(&mut self, _complex: Option<UnitHandle>, _next: bool) -> Option<UnitHandle> {
        None
    }
    fn facing_quarter(&mut self, _x: i32, _y: i32) -> i32 {
        0
    }
    fn location(&mut self, complex: Option<UnitHandle>, _sim_world: &crate::World) -> GeTransformation {
        let mut m = GeTransformation::IDENTITY;
        let l = self.u(complex.unwrap()).location;
        m.m[0][3] = l[0];
        m.m[1][3] = l[1];
        m.m[2][3] = l[2];
        m
    }

    fn is_tile_flat(&mut self, _x: i32, _y: i32) -> bool {
        true
    }
    fn tile_visible_to(&mut self, tile: TileHandle, _player: Option<PlayerHandle>) -> bool {
        tile_of(tile).0 >= 3
    }
    fn saves_visibility(&mut self, _player: Option<PlayerHandle>) -> bool {
        false
    }
    fn naval_occupied(&mut self, _x: i32, _y: i32) -> bool {
        false
    }
    fn goal_kind(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<Option<crate::unit_ids::EEUnitGoalKind>> {
        self.u(unit.unwrap()).goal.map(Some)
    }
    fn stats_range(&mut self, _unit: Option<UnitHandle>) -> f32 {
        0.0
    }

    fn part_left_out(&mut self, _piece: Option<UnitHandle>) -> bool {
        false
    }
    fn path_area_id(&mut self, _x: i32, _y: i32) -> u16 {
        0
    }
    fn gate_ends(&mut self, _gate: Option<UnitHandle>) -> [[f32; 3]; 2] {
        [[0.0; 3]; 2]
    }
}

impl WorldSearch for World {
    fn valid_ground(&mut self, [x, y]: Tile) -> bool {
        self.tiles.contains_key(&(x, y))
    }
    fn placement_position(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        self.position(unit)
    }
    fn wall_crew(&mut self, group: GroupId, _: &[Option<UnitHandle>]) -> WallCrew {
        WallCrew {
            group,
            count: self.group.len() as i32,
            note: crate::units::uu_note::Note::begin(&crate::World::new(), 73).pause(),
        }
    }
    fn record_assignment(&mut self, unit: Option<UnitHandle>, piece: Option<UnitHandle>) {
        self.assignments.push((unit.unwrap(), piece.unwrap()));
    }
    fn group_unit(&mut self, _group: GroupId, i: i32) -> Option<UnitHandle> {
        Some(self.group[i as usize])
    }
    fn line_of_sight(&mut self, _complex: Option<UnitHandle>) -> f32 {
        self.sight
    }
    fn units_near(&mut self, _center: [f32; 3], _radius: f32) -> Vec<UnitHandle> {
        self.near.clone()
    }
    fn editor_transport_takes(&mut self, _player: Option<PlayerHandle>, unit_type: ClassId) -> bool {
        unit_type == ClassId::new(0x70)
    }
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<UnitHandle> {
        crate::units::uu_world::spacing_candidates([x, y], 4, |rx, ry, units| {
            units.extend(
                (0..self.units.len())
                    .filter(|&i| {
                        self.units[i].rts.tile_or_far()[0] / 4 == rx && self.units[i].rts.tile_or_far()[1] / 4 == ry
                    })
                    .map(|i| UnitHandle::fixture((i + 1) * 0x100)),
            );
        })
    }
}

impl DepositReader for World {
    fn deposit_site(&mut self, container: Option<UnitHandle>, sim_world: &crate::World) -> DepositSite {
        DepositSite { factor: 1.5, unit: self.unit(container, sim_world) }
    }
    type Target = UnitHandle;
    fn last_resource(&mut self, unit: Option<UnitHandle>) -> (Option<UnitHandle>, UnitHandle) {
        // the unit's site: the unit after it
        let unit = unit.unwrap();
        (UnitHandle::from_u64(unit.raw_u64() + 0x100), unit)
    }
    fn distance_squared_to_unit(&mut self, _complex: Option<UnitHandle>, _other: Option<UnitHandle>) -> f32 {
        4.0
    }
}

impl UuWorld for World {
    fn read_search<R>(&mut self, read: impl FnOnce(&mut dyn WorldSearch) -> R, _sim_world: &crate::World) -> R {
        self.search_reads += 1;
        read(self)
    }

    fn add_build_target(&mut self, unit: Option<UnitHandle>, piece: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.acts.push(format!("build {} {}", h_of(unit.unwrap()), h_of(piece.unwrap())));
        if let Some(next) = self.replacement_builder.take() {
            self.group[1] = next;
        }
    }
    fn restart_idle(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.acts.push(format!("restart {}", h_of(unit.unwrap())));
    }
    fn wall_rise(&mut self, _wall: Option<UnitHandle>, _sim_world: &crate::World) -> f32 {
        2.0
    }
    fn find_path(
        &mut self,
        _unit: Option<UnitHandle>,
        from: Tile,
        to: Tile,
        search: SearchWindow,
        limit: u32,
        _walls: bool,
        _sim_world: &mut crate::World,
    ) -> Option<Tile> {
        assert_eq!(search.map, Some(MapHandle::fixture(7)));
        let b = search.bounds;
        self.acts.push(format!("path {from:?} {to:?} {b:?} {limit}"));
        self.path
    }
    fn make_wall_piece(
        &mut self,
        _class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        x: i32,
        y: i32,
        corner: i32,
        placement: &mut WallPlacement<'_>,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        assert!(matches!(placement, WallPlacement::Foundation));
        self.acts.push(format!("piece {x} {y} {corner}"));
        Some(self.add(x, y, ClassId::new(0x60), PlayerHandle::opt_u64(player), |c| c.is_wall = true))
    }

    type DepositTarget = UnitHandle;
    fn deposit_effect(&mut self, unit: UnitHandle) {
        self.acts.push(format!("effect {}", h_of(unit)));
    }
    fn credit_deposit(&mut self, _container: Option<UnitHandle>, unit: Option<UnitHandle>, credit: DepositCredit) {
        let DepositCredit { amount, carried, near, bonus, series } = credit;
        self.acts.push(format!("resource {amount} {carried} {near} {bonus}"));
        if let Some(series) = series {
            self.acts.push(format!("statistic {} {amount}", series as u8));
        }
        let u = &mut self.units[h_of(unit.unwrap())];
        if u.unit.resource_amount != 0 {
            u.unit.resource_amount = 0;
        }
    }
}

#[test]
fn a_submarine_dives_to_its_depth_above_the_seabed() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let sub = w.add(2, 3, ClassId::new(9), 1, |c| c.cruise_altitude = 1.5);
    // its disc of tiles (0.5 + 1 around (2.5, 3.5)); the highest mesh point under them
    let map = w.map(sim_world);
    let ground = seabed_under(&mut w, Some(sub), map, 2.5, 3.5, sim_world);
    assert!((ground - 0.9).abs() < 1e-6, "{ground}");
    assert_eq!(seabed_depth(&mut w, Some(sub), map, [2.5, 3.5, 0.5], sim_world), -0.4);
    assert_eq!(seabed_depth(&mut w, Some(sub), map, [2.5, 3.5, 1.0], sim_world), -1.5);
    assert_eq!(adjust_dive_depth(&mut w, Some(sub), map, [2.5, 3.5, 0.5], sim_world), -0.4);
    assert_eq!(adjust_dive_depth(&mut w, Some(sub), map, [2.5, 3.5, 1.0], sim_world), 0.995);
    // off the mesh: 0
    let edge = w.add(7, 7, ClassId::new(9), 1, |c| c.cruise_altitude = 1.0);
    assert_eq!(seabed_under(&mut w, Some(edge), map, 7.5, 7.5, sim_world), 0.0);
    assert_eq!(w.placement_reads, 0, "depth checks stay on the borrowed terrain");
}

#[test]
fn the_selection_bounds_follow_the_terrain_filter() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let a = w.add(4, 4, ClassId::new(1), 1, |_| {});
    let b = w.add(1, 6, ClassId::new(1), 1, |_| {});
    let c = w.add(6, 2, ClassId::new(1), 1, |_| {});
    let units = [a, b, c];
    let mut r = [9.0; 4];
    selection_bounds(&mut w, &[], &mut r, 0, sim_world);
    assert_eq!(r, [9.0; 4]);
    selection_bounds(&mut w, &units, &mut r, 0, sim_world);
    assert_eq!(w.placement_reads, 1);
    assert_eq!(r, [1.0, 2.0, 6.0, 6.0]);
    // filter 2: only the units that move on terrain 1 (the even ones: c) beside the first
    selection_bounds(&mut w, &units, &mut r, 2, sim_world);
    assert_eq!(r, [4.0, 2.0, 6.0, 4.0]);
    selection_bounds(&mut w, &units, &mut r, 1, sim_world);
    assert_eq!(w.placement_reads, 3, "one borrow per nonempty selection, even with terrain filters");
    assert_eq!(r, [1.0, 4.0, 4.0, 6.0]);
}

#[test]
fn the_radius_and_the_angle_from_north_follow_the_facing() {
    let mut w = World::new(8, 8);
    let a = w.add(4, 4, ClassId::new(1), 1, |c| c.inner_collision_sphere = 2.0);
    let ahead = w.add(4, 6, ClassId::new(1), 1, |_| {});
    let side = w.add(6, 4, ClassId::new(1), 1, |_| {});
    // facing north: a unit straight north sees it end on (the full radius); one to the side a tenth
    let actor = w.record(Some(a));
    let transform = w.transform(actor.0.complex);
    assert_eq!(unit_radius(&actor, w.record(Some(ahead)).0.location, transform), 2.0);
    assert_eq!(unit_radius(&actor, w.record(Some(side)).0.location, transform), 0.2);
    assert_eq!(angle_from_north([0.0, 5.0, 0.0], [0.0, 0.0, 0.0]), 0.0);
    let east = angle_from_north([5.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    assert!((east - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
}

#[test]
fn the_gather_reach_measures_to_the_targets_point() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let unit = w.add(2, 2, ClassId::new(1), 1, |_| {});
    let tree = w.add(2, 3, ClassId::new(2), 0, |_| {});
    // the target's point is a tile above its location (the mock's drop point): 2 tiles away, squared 4
    assert_eq!(gather_distance_squared(&mut w, Some(unit), Some(tree), None, sim_world), 4.0);
    assert_eq!(gather_distance_squared(&mut w, Some(unit), Some(tree), Some([2.5, 4.0, 0.0]), sim_world), 0.25);
    // Unplaced targets use the tile centre, even if their model has moved.
    w.off_map = Some(tree);
    w.units[h_of(tree)].location = [5.0, 5.0, 0.0];
    assert_eq!(gather_distance_squared(&mut w, Some(unit), Some(tree), None, sim_world), 1.0);
    assert_eq!(gather_distance_squared(&mut w, Some(unit), Some(tree), Some([2.5, 3.5, 0.0]), sim_world), 0.0);
    let map = w.map(sim_world);
    let actor = UuView(w.unit(Some(unit), sim_world));
    assert!(!footprint_visible(&mut w, actor, map, Some(PlayerHandle::fixture(1))));
    let seen = w.add(3, 2, ClassId::new(1), 1, |_| {});
    let visible = UuView(w.unit(Some(seen), sim_world));
    assert!(footprint_visible(&mut w, visible, map, Some(PlayerHandle::fixture(1))));
    assert!(!footprint_visible(&mut w, visible, None, Some(PlayerHandle::fixture(1))));
}

#[test]
fn the_escape_point_flees_the_widest_gap() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(16, 16);
    let unit = w.add(8, 8, ClassId::new(1), 1, |_| {});
    let complex = w.unit(Some(unit), sim_world).complex;
    // no attacker: nothing written
    let mut out = [1.0, 2.0];
    assert!(!escape_point(&mut w, Some(unit), complex, &mut out, sim_world));
    assert_eq!(out, [1.0, 2.0]);
    // one attacker east: a step of half the sight (2 tiles) west
    let east = w.add(10, 8, ClassId::new(1), 2, |_| {});
    let friend = w.add(9, 8, ClassId::new(1), 1, |_| {});
    w.near = vec![friend, east];
    assert_eq!(enemies_around(&mut w, Some(unit), sim_world), vec![east]);
    assert!(escape_point(&mut w, Some(unit), complex, &mut out, sim_world));
    assert_eq!(out, [6.0, 8.0]);
    // two attackers, north and east: between them, pushed out to the reach
    let north = w.add(8, 10, ClassId::new(1), 2, |_| {});
    w.near = vec![east, north];
    assert!(escape_point(&mut w, Some(unit), complex, &mut out, sim_world));
    assert!(out[0] > 8.0 && out[1] > 8.0, "{out:?}");
}

fn footprint_map() -> Box<crate::world::Map> {
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for x in 0..2 {
        for y in 0..2 {
            let (slot, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, y, Some(slot));
        }
    }
    map
}

#[test]
fn footprint_holders_follow_only_installed_tiles_and_yield_at_the_last_release() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let map = Some(world.install_map(footprint_map()));
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut tiles = footprint_order([0, 0], 3);
    assert!(link_footprint(UnitStep::for_tick(&mut world, unit), map, &mut tiles, true).is_none());
    assert_eq!(world.units().holders(id), Some(5));
    for [x, y] in footprint_order([0, 0], 2) {
        assert_eq!(world.map().unwrap().tile(x.into(), y.into()).unwrap().units(), vec![unit]);
    }
    // Remove the external reference and leave only the four tile holders.
    assert_eq!(world.units_mut().release_holder(id), Some(4));
    let mut tiles = footprint_order([0, 0], 3);
    let pending = link_footprint(UnitStep::for_tick(&mut world, unit), map, &mut tiles, false).unwrap();
    assert_eq!(pending.unit, Some(unit));
    assert_eq!(world.units().holders(id), Some(1));
    assert_eq!(tiles.next(), Some([1, 2]));
    for [x, y] in footprint_order([0, 0], 2) {
        assert!(world.map().unwrap().tile(x.into(), y.into()).unwrap().units().is_empty());
    }
    // A callback can replace the active map. The old footprint must not
    // acquire any occupants in the replacement.
    world.install_map(footprint_map());
    assert!(link_footprint(UnitStep::for_tick(&mut world, unit), map, &mut footprint_order([0, 0], 2), true).is_none());
    assert_eq!(world.units().holders(id), Some(1));
    assert!(world.map().unwrap().tile(0, 0).unwrap().units().is_empty());
}

#[test]
fn a_footprint_for_no_unit_changes_no_tile() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let map = Some(world.install_map(footprint_map()));
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    assert!(link_footprint(UnitStep::for_tick(&mut world, unit), map, &mut footprint_order([0, 0], 1), true).is_none());
    let holders = world.units().holders(id);
    for add in [true, false] {
        let nobody = UnitStep::for_tick(&mut world, None::<UnitHandle>);
        assert!(link_footprint(nobody, map, &mut footprint_order([0, 0], 2), add).is_none());
        for [x, y] in footprint_order([0, 0], 2) {
            let there: &[UnitHandle] = if [x, y] == [0, 0] { &[unit] } else { &[] };
            assert_eq!(world.map().unwrap().tile(x.into(), y.into()).unwrap().units(), there);
        }
        assert_eq!(world.units().holders(id), holders);
    }
}

#[test]
fn a_building_registers_before_clearing_and_rechecks_later_tiles_after_a_kill() {
    use crate::units::kinds::{class_kinds_of, ClassKinds};
    assert_eq!(footprint_order([6, 6], 2).collect::<Vec<_>>(), [[6, 6], [6, 7], [7, 6], [7, 7]]);
    assert_eq!(footprint_order([6, 6], 0).collect::<Vec<_>>(), [[6, 6]]);
    let mut world = crate::World::new();
    let mut map = footprint_map();
    map.init_unit_regions(2, 1);
    world.install_map(map);
    let class = crate::ids::ClassId::new(4);
    let mut tree = crate::world::UnitClass::new();
    tree.fields.category =
        (0..).map_while(EEUnitCategory::from_id).find(|&c| class_kinds_of(c).is(ClassKinds::AMBIENT)).unwrap();
    tree.fields.is_deletable = true;
    tree.fields.unit_type = ClassId::new(0);
    world.unit_classes_mut().insert(class, tree);
    let plant = |world: &mut crate::World, x: i64, y: i64| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
        u.unit.unit_class = Some(class);
        u.unit.resource_amount = 25;
        let (id, handle) = world.units_mut().insert(u, true);
        world.map_mut().unwrap().tile_mut(x, y).unwrap().add_unit_raw(handle);
        (id, handle)
    };
    let (first, tree) = plant(&mut world, 0, 0);
    let building = crate::ids::ClassId::new(5);
    let mut c = crate::world::UnitClass::new();
    c.fields.tile_size = 2;
    c.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    world.unit_classes_mut().insert(building, c);
    let (id, fort) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(id).unwrap();
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.tile_xy = Some([0, 0]);
    unit.rts.tile_node = Some(id);
    unit.unit.unit_class = Some(building);
    unit.unit.complex_unit = Some(id);
    let fort_view = UuView(unit_record(&world, Some(fort)));
    let mut scan = BuildingClearance::begin(&mut world, fort_view, true).unwrap();
    assert_eq!(world.map().unwrap().unit_regions_ref().unwrap().region(1, 1).unwrap(), &[Some(fort)]);
    assert_eq!(scan.next_removal(&mut world), Some(Some(tree)));
    assert_eq!(world.units().get(first).unwrap().unit.resource_amount, 0);
    let (_, same_tile) = plant(&mut world, 0, 0);
    let (_, later_tile) = plant(&mut world, 1, 1);
    assert_eq!(scan.next_removal(&mut world), Some(Some(later_tile)));
    assert_eq!(scan.next_removal(&mut world), None);
    assert_eq!(world.units().get_by_handle(same_tile).unwrap().unit.resource_amount, 25);
    assert!(BuildingClearance::begin(&mut world, fort_view, false).is_none());
    assert!(world.map().unwrap().unit_regions_ref().unwrap().region(1, 1).unwrap().is_empty());
}

#[test]
fn clearance_uses_the_replacement_footprint_but_records_the_source_tile() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(4);
    let class = world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
    let player = crate::ids::PlayerId::new(1).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    let handle = world.name_player(&mut owner);
    world.set_player(player, owner);

    let mut old = Box::new(crate::world::Unit::new(true));
    old.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    old.rts.tile_xy = Some([2, 3]);
    let (_, source) = world.units_mut().insert(old, false);
    let mut new = Box::new(crate::world::Unit::new(true));
    new.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    new.rts.tile_xy = Some([6, 9]);
    new.rts.player = Some(player);
    new.unit.unit_class = Some(id);
    let (_, replacement) = world.units_mut().insert(new, false);

    assert_eq!(
        ClearanceSite::Unpack {
            source: Some(source),
            replacement: Some(replacement),
            player: Some(PlayerHandle::fixture(73))
        }
        .resolve(&world),
        SiteInputs {
            unit: Some(replacement),
            class: Some(class),
            player: Some(PlayerHandle::fixture(73)),
            at: [2, 3],
            force: true
        }
    );
    assert_eq!(
        ClearanceSite::Current { unit: Some(replacement) }.resolve(&world),
        SiteInputs { unit: Some(replacement), class: Some(class), player: Some(handle), at: [6, 9], force: false }
    );
    assert_eq!(
        ClearanceSite::Volcano { caster: Some(replacement), class: crate::ids::ClassId::new(4), at: [8, 7] }
            .resolve(&world),
        SiteInputs { unit: None, class: Some(class), player: Some(handle), at: [8, 7], force: true }
    );
}

#[test]
fn the_units_on_a_site_step_aside_unless_busy_or_hostile() {
    let mut w = World::new(8, 8);
    let class_unit = w.add(0, 0, ClassId::new(0x60), 1, |c| c.tile_size = 2);
    let idle = w.add(3, 3, ClassId::new(1), 1, |_| {});
    let busy = w.add(4, 3, ClassId::new(1), 1, |_| {});
    w.units[h_of(busy)].command = EEUnitActionID::kActionPrepareToMove;
    let enemy = w.add(3, 4, ClassId::new(1), 2, |_| {});
    let flier = w.add(4, 4, ClassId::new(1), 1, |c| c.can_fly = true);
    w.units[h_of(flier)].location[2] = 3.0;
    // the class's square around (4, 4): tiles 3..5
    let mut site =
        SiteClearance::new(&mut w, None, (class_of(class_unit), Some(PlayerHandle::fixture(1)), [4, 4]), false);
    let mover = site.next_move(&mut w).unwrap();
    assert_eq!((mover.complex, mover.at, mover.id), (Some(idle), [3, 3], 20));
    assert_eq!(site.next_move(&mut w), None);
    let mut forced =
        SiteClearance::new(&mut w, None, (class_of(class_unit), Some(PlayerHandle::fixture(1)), [4, 4]), true);
    let moved: Vec<_> = std::iter::from_fn(|| forced.next_move(&mut w)).map(|m| m.complex).collect();
    assert_eq!(moved, [idle, enemy, busy].map(Some));
    assert_eq!(w.placement_reads, 0);
}

#[test]
fn movement_resumes_with_live_commands_but_the_original_tile_roster() {
    let mut w = World::new(8, 8);
    let class = w.add(0, 0, ClassId::new(0x60), 1, |c| c.tile_size = 2);
    let first = w.add(3, 3, ClassId::new(1), 1, |_| {});
    let waiting = w.add(3, 3, ClassId::new(1), 1, |_| {});
    let mut site = SiteClearance::new(&mut w, None, (class_of(class), Some(PlayerHandle::fixture(1)), [4, 4]), false);
    assert_eq!(site.next_move(&mut w).unwrap().complex, Some(first));
    w.units[h_of(waiting)].command = EEUnitActionID::kActionPrepareToMove;
    w.add(3, 3, ClassId::new(1), 1, |_| {});
    let later = w.add(3, 4, ClassId::new(1), 1, |_| {});
    assert_eq!(site.next_move(&mut w).unwrap().complex, Some(later));
    assert_eq!(site.next_move(&mut w), None);
}

#[test]
fn the_wall_builders_spread_then_step_along() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let pieces: Vec<_> = (0..5).map(|i| Some(w.add(i, 0, ClassId::new(0x60), 1, |_| {}))).collect();
    w.group = (0..3).map(|i| w.add(i, 5, ClassId::new(1), 1, |_| {})).collect();
    w.units[h_of(w.group[1])].goal = Some(crate::unit_ids::EEUnitGoalKind::kGoalLoadTransport);
    build_wall(&mut w, GroupId::from_raw(1 << 32 | 9).unwrap(), &pieces, sim_world);
    assert_eq!(w.acts, vec!["build 5 0", "build 6 2", "build 7 4", "build 5 1", "build 6 1", "build 7 3", "restart 6"]);
    w.acts.clear();
    build_wall(&mut w, GroupId::from_raw(1 << 32 | 9).unwrap(), &[], sim_world);
    assert!(w.acts.is_empty());
}

#[test]
fn wall_rechecks_the_next_builder_and_goal_after_each_assignment() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let pieces: Vec<_> = (0..2).map(|i| Some(w.add(i, 0, ClassId::new(0x60), 1, |_| {}))).collect();
    w.group = (0..2).map(|i| w.add(i, 5, ClassId::new(1), 1, |_| {})).collect();
    let next = w.add(2, 5, ClassId::new(1), 1, |_| {});
    w.units[h_of(next)].goal = Some(crate::unit_ids::EEUnitGoalKind::kGoalLoadTransport);
    w.replacement_builder = Some(next);
    build_wall(&mut w, GroupId::from_raw(1 << 32 | 9).unwrap(), &pieces, sim_world);
    assert_eq!(w.search_reads, 2, "crew, first assignment and IDs share a borrow");
    assert_eq!(w.assignments, [(w.group[0], pieces[0].unwrap()), (next, pieces[1].unwrap())]);
    assert_eq!(w.acts, vec!["build 2 0", "build 4 1", "restart 4"]);
}

fn build_foundation(w: &mut World, wall: WallClass, out: &mut Vec<Option<UnitHandle>>, sim_world: &mut crate::World) {
    let mut plan = WallPlan::new(w, [1.2, 2.0], [4.9, 2.0], wall, Some(PlayerHandle::fixture(1)), true, sim_world);
    let mut checks = 0;
    while let Some(action) = plan.next(w, true, sim_world) {
        match action {
            WallAction::CheckCost(class) => {
                assert!(class.is_some());
                checks += 1;
                assert!(checks <= 2, "a resumed wall must not repeat pricing");
                plan.priced(true);
            }
            command => plan.apply(w, command, &mut WallPlacement::Foundation, out, sim_world),
        }
    }
    assert_eq!(checks, 2);
}

#[test]
fn wall_resumes_with_the_price_decision_and_live_terrain() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let class = w.add(0, 7, ClassId::new(0x60), 1, |c| {
        c.is_wall = true;
        c.terrain_types[0] = true;
    });
    let wall = WallClass::read(&mut w, class_of(class));
    let mut plan = WallPlan::new(&mut w, [1.2, 2.0], [4.9, 2.0], wall, Some(PlayerHandle::fixture(1)), true, sim_world);
    assert!(matches!(plan.next(&mut w, true, sim_world), Some(WallAction::CheckCost(_))));
    plan.priced(false);
    assert!(matches!(plan.next(&mut w, true, sim_world), Some(WallAction::CheckCost(_))));
    plan.priced(true);
    // A callback places a wall on the second tile during output delivery.
    w.add(3, 2, ClassId::new(0x60), 1, |c| c.is_wall = true);
    assert!(matches!(plan.next(&mut w, true, sim_world), Some(WallAction::Shape(..))));
    assert!(plan.next(&mut w, true, sim_world).is_none());
}

#[test]
fn a_planned_wall_places_its_pieces_and_reshapes_the_old() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let class = w.add(0, 7, ClassId::new(0x60), 1, |c| {
        c.is_wall = true;
        c.terrain_types[0] = true;
    });
    let mut out = Vec::new();
    let wall = WallClass::read(&mut w, class_of(class));
    assert_eq!(wall.record_type(), 0x60);
    build_foundation(&mut w, wall, &mut out, sim_world);
    // the mock's line has no ends: the two tiles between (2, 2) and (3, 2), each a new piece
    assert_eq!(out.len(), 2);
    assert_eq!(w.acts.iter().filter(|a| a.starts_with("piece")).count(), 2, "{:?}", w.acts);
    // again: the pieces stand there now, so they are reshaped instead
    w.acts.clear();
    let mut again = Vec::new();
    let wall = WallClass::read(&mut w, class_of(class));
    assert_eq!(wall.record_type(), 0x60);
    build_foundation(&mut w, wall, &mut again, sim_world);
    assert!(again.is_empty());
    assert_eq!(w.acts.iter().filter(|a| a.starts_with("animation")).count(), 2, "{:?}", w.acts);
}

#[test]
fn a_wall_on_the_line_blocks_it() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    assert_eq!(
        line_blocked(&mut w, [1, 1], [5, 1], sim_world),
        LineResult { blocked: false, wall: WallProbe::Checked(None), last: [4, 1] }
    );
    let wall = Some(w.add(3, 1, ClassId::new(0x60), 1, |c| c.is_wall = true));
    // bare: one tile up, above the start's height
    assert_eq!(tile_top_above(&mut w, 3, 1, 0.5, true, sim_world), (true, wall));
    assert_eq!(tile_top_above(&mut w, 3, 1, 0.5, false, sim_world), (true, wall));
    assert_eq!(tile_top_above(&mut w, 2, 1, -1.0, true, sim_world), (false, None));
    assert_eq!(tile_top_above(&mut w, 2, 1, -1.0, false, sim_world), (true, None));
    let reads = w.placement_reads;
    let result = line_blocked(&mut w, [1, 1], [5, 1], sim_world);
    assert_eq!(result, LineResult { blocked: true, wall: WallProbe::Checked(wall), last: [3, 1] });
    assert_eq!(w.placement_reads - reads, 1, "endpoints, line capture and obstruction scan share one read");
    assert_eq!(tile_top_above(&mut w, 20, 1, -1., false, sim_world), (false, None));
    assert_eq!(tile_top_above(&mut w, 3, 1, 1., true, sim_world), (false, wall));
    assert_eq!(tile_top_above(&mut w, 3, 1, 1., false, sim_world), (true, wall));
    assert_eq!(line_blocked(&mut w, [1, 1], [20, 1], sim_world), LineResult::default());
}

#[test]
fn the_path_length_is_the_straight_distance_when_the_path_arrives() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(16, 16);
    let unit = w.add(2, 2, ClassId::new(1), 1, |_| {});
    let mut tile = [8, 10];
    let record = w.record(Some(unit));
    let origin = record.tile();
    let map = w.published_map(sim_world);
    w.path = Some([8, 10]);
    assert_eq!(path_length_to(&mut w, Some(unit), map, origin, &mut tile, 100, false, sim_world), 10.0);
    assert_eq!(w.map_reads, 1);
    assert_eq!(tile, [8, 10]);
    assert_eq!(w.acts, vec!["path [2, 2] [8, 10] [0, 0, 12, 14] 50"]);
    w.path = Some([7, 10]);
    assert_eq!(path_length_to(&mut w, Some(unit), map, origin, &mut tile, 3, false, sim_world), 10000.0);
    assert_eq!(tile, [-1, -1]);
}

#[test]
fn the_sound_fades_off_screen_and_far_away() {
    let mut v = EeUnitsUuSoundView { seen: 0, ..Default::default() };
    assert_eq!(sound_parameters(&v, 0.8, [0.0; 3]), [0.0, 0.0, 1.0]);
    v = EeUnitsUuSoundView { seen: 1, screen: [0.5, 0.0, 0.0], depth: 10.0, camera: [0.0; 3], y_clip: 0.75, zoom: 1.0 };
    // panned a third right, at full volume (near the camera: no edge fade)
    let p = sound_parameters(&v, 0.8, [1.0, 1.0, 1.0]);
    assert_eq!(p[0], 0.8);
    assert!((p[1] - 1.0 / 3.0).abs() < 1e-6);
    // far: 31 of the 27..35 fade
    v.depth = 31.0;
    assert_eq!(sound_parameters(&v, 1.0, [10.0, 0.0, 0.0])[0], 0.5);
    // behind the camera by 2: half
    v.depth = -2.0;
    assert_eq!(sound_parameters(&v, 1.0, [1.0, 0.0, 0.0])[0], 0.5);
    // off the screen's side, far from the camera: faded by the edge
    v.depth = 5.0;
    v.screen = [1.1, 0.0, 0.0];
    assert!((sound_parameters(&v, 1.0, [10.0, 0.0, 0.0])[0] - 0.6).abs() < 1e-5);
    assert_eq!(doppler_pitch(0.0, 3.0, &GeTransformation::IDENTITY, [0.0; 3]), None);
    assert_eq!(doppler_pitch(1.0, 0.0, &GeTransformation::IDENTITY, [0.0; 3]), None);
    // moving north towards a camera to the north: higher
    assert!(doppler_pitch(1.0, 2.0, &GeTransformation::IDENTITY, [0.0, 50.0, 0.0]).unwrap() > 1.0);
}

#[test]
fn deposit_uses_the_current_owner_and_keeps_the_load_until_after_tracing() {
    let mut world = crate::World::new();
    let player = crate::ids::PlayerId::new(1).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    owner.saved.resource_caps[2] = 0;
    let handle = world.name_player(&mut owner);
    world.set_player(player, owner);
    let (_, container) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.resource_type = ResourceType::ANY;
    unit.unit.resource_amount = 9;
    let (id, carrier) = world.units_mut().insert(unit, false);
    let credit = DepositCredit { amount: 13, carried: 9, near: false, bonus: 0., series: None };
    // These records can change between planning and applying the credit.
    world.units_mut().get_by_handle_mut(container).unwrap().rts.player = Some(player);
    world.units_mut().get_by_handle_mut(carrier).unwrap().unit.resource_type = ResourceType::FOOD;
    assert_eq!(credit.credit(&mut world, Some(container), Some(carrier)), (Some(handle), ResourceType::FOOD));
    assert_eq!(world.player_by_handle(handle).unwrap().saved.resource_caps[2], 13);
    assert_eq!(world.units().get(id).unwrap().unit.resource_amount, 9);
    credit.finish(&mut world, Some(container), Some(carrier));
    assert_eq!(world.units().get(id).unwrap().unit.resource_amount, 0);
}

#[test]
fn a_deposit_near_a_garrisoned_town_gains_its_bonus() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(8, 8);
    let town = w.add(1, 1, known::unit::B_TOWN_CENTER, 1, |c| {
        c.garrison_capacity = 5;
        c.garrison_bonus = 0.1;
    });
    w.add(7, 7, known::unit::B_SETTLEMENT, 1, |c| {
        c.garrison_capacity = 2;
        c.garrison_bonus = 0.05;
    });
    w.add(7, 6, known::unit::B_CAPITOL, 1, |c| c.garrison_bonus = 0.2);
    w.units[h_of(town)].cx.garrison_count = 4;
    let miner = w.add(2, 2, ClassId::new(1), 1, |_| {});
    w.units[h_of(miner)].unit.resource_type = ResourceType::GOLD as _;
    w.units[h_of(miner)].unit.resource_amount = 10;
    w.add(3, 3, ClassId::new(3), 0, |_| {}); // the miner's site (the mock's last resource)
    let load = UuView(w.unit(Some(miner), sim_world));
    let deposit = deposit_load(&mut w, Some(miner), Some(town), load, sim_world);
    assert!(w.acts.is_empty());
    assert_eq!(w.units[h_of(miner)].unit.resource_amount, 10);
    apply_deposit(&mut w, Some(miner), Some(town), deposit, sim_world);
    // 15 carried after the factor; levels 2 (settlement) and 2 (town centre): bonus 0.3, 15 * 1.3 = 19.5 -> 20
    assert_eq!(w.acts, vec!["effect 3", "resource 20 10 true 0.3", "statistic 9 20"]);
    assert_eq!(w.units[h_of(miner)].unit.resource_amount, 0);
}

#[test]
fn the_editor_places_away_from_the_edges_and_other_units() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(12, 12);
    let flag = w.add(0, 11, ClassId::new(0x50), 1, |c| {
        c.terrain_types[0] = true;
        c.is_complex = 1;
        c.inner_collision_sphere = 1.0;
    });
    let _ = flag;
    let can_place = |w: &mut World, ty, at, position| {
        let site = crate::units::uu_place::PlacementSite::read(w, ty, position);
        editor_can_place(w, Some(PlayerHandle::fixture(1)), at, site, sim_world)
    };
    // into a transport under the mouse: only the edges count
    w.add(0, 10, ClassId::new(0x70), 1, |_| {});
    assert!(can_place(&mut w, ClassId::new(0x70), [5.5, 5.5, 0.0], [5, 5]));
    assert!(!can_place(&mut w, ClassId::new(0x70), [0.5, 5.5, 0.0], [0, 5]));
    // a complex unit on open ground, then next to another unit
    assert_eq!(w.surfaces, 0, "transport bypasses the terrain test");
    assert!(can_place(&mut w, ClassId::new(0x50), [5.5, 5.5, 0.0], [5, 5]));
    assert_eq!(w.surfaces, 1);
    assert_eq!((w.placement_reads, w.terrain_reads), (0, 0), "the borrowed editor site needs no host reads");
    w.add(6, 5, ClassId::new(1), 2, |_| {});
    assert!(can_place(&mut w, ClassId::new(0x50), [5.5, 5.5, 0.0], [5, 5]));
    assert!(!can_place(&mut w, ClassId::new(0x50), [6.0, 5.5, 0.0], [5, 5]));
    assert!(can_place(&mut w, ClassId::new(0x50), [9.5, 9.5, 0.0], [9, 9]));
    // off the map: never; the type 0x167 on the map: anywhere but the edges
    assert!(!can_place(&mut w, ClassId::new(0x50), [20.5, 5.5, 0.0], [20, 5]));
    assert!(can_place(&mut w, ClassId::new(0x167), [5.5, 5.5, 0.0], [5, 5]));
}

#[test]
fn the_heading_between_two_points_is_the_arctangent_of_the_ground_step() {
    assert_eq!(heading_between([1.0, 1.0, 5.0], [1.0, 4.0, 0.0]), 0.0);
    let west = heading_between([0.0, 0.0, 0.0], [-2.0, 0.0, 0.0]);
    assert!((west - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{west}");
    assert_eq!(heading_between([0.0, 0.0, 0.0], [3.0, -1.0, 0.0]), ee_base::math::um::um_arctan2(-3.0, -1.0));
}

#[test]
fn the_sound_view_reads_the_tile_first_and_the_camera_only_when_seen() {
    let v = sound_view(None, || panic!("hidden source requested a projection"));
    assert_eq!(v, EeUnitsUuSoundView::default());
    let v = sound_view(Some([4.0, 5.0, 6.0]), || SoundProjection {
        screen: [1.0, 2.0, 3.0],
        depth: 9.0,
        y_clip: 70.0,
        zoom: 1.5,
    });
    assert_eq!(
        v,
        EeUnitsUuSoundView {
            seen: 1,
            screen: [1.0, 2.0, 3.0],
            depth: 9.0,
            camera: [4.0, 5.0, 6.0],
            y_clip: 70.0,
            zoom: 1.5
        }
    );
}

#[test]
fn sound_uses_frame_camera_but_game_clip_zoom_and_projection_mode() {
    use crate::geom::viewport::GeViewport;
    let mut camera = crate::world::camera_targets::CameraView::default();
    let game = GeViewport { y_clipping_plane: 70.0, ..Default::default() };
    let frame = GeViewport {
        perspective_scale: 1.0,
        perspective_depth_offset: 8.0,
        orthographic_scale: 3.0,
        ..Default::default()
    };
    (camera.frame, camera.game, camera.zoom) = (frame, (game, false), 1.5);
    let p = project_sound(&camera, [2.0, 2.0, 4.0]);
    assert_eq!((p.screen, p.depth, p.y_clip, p.zoom), ([1.0, 2.0, 4.0], 2.0, 70.0, 1.5));
    let p = project_sound(&camera, [2.0, 0.0, 4.0]);
    assert_eq!((p.screen, p.depth), ([2.0, 4.0, 8.0], 0.0));
    camera.game.1 = true;
    let p = project_sound(&camera, [2.0, 2.0, 4.0]);
    assert_eq!((p.screen, p.depth), ([6.0, 12.0, 0.0], 1.0));
}

#[test]
fn spacing_walk_keeps_row_order_and_duplicate_region_members() {
    let list = crate::units::uu_world::spacing_candidates([6, 7], 4, |x, y, units| {
        units.extend([7, 100 + 10 * y + x].map(|unit| UnitHandle::fixture(unit as usize)));
    });
    let order = [7, 100, 7, 101, 7, 102, 7, 110, 7, 111, 7, 112, 7, 120, 7, 121, 7, 122];
    assert_eq!(list, order.map(UnitHandle::fixture));
}

#[test]
fn submarine_placement_resolves_the_part_while_motion_uses_the_supplied_unit() {
    use crate::world::Unit;
    let mut world = crate::World::new();
    let (key, parent) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let (part, complex) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    assert_eq!(Dive::Placement(Some(parent)).unit(&world), None);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(part);
    assert_eq!(Dive::Placement(Some(parent)).unit(&world), Some(complex));
    assert_eq!(Dive::Motion(Some(complex)).unit(&world), Some(complex));
}

#[test]
fn a_clear_adjacent_line_skips_the_wall_query_but_a_diagonal_probes_a_corner() {
    let sim_world = &crate::World::new();
    let mut w = World::new(8, 8);
    assert_eq!(
        line_blocked(&mut w, [1, 1], [2, 1], sim_world),
        LineResult { blocked: false, wall: WallProbe::Unchecked, last: [1, 1] }
    );
    assert_eq!(
        line_blocked(&mut w, [1, 1], [2, 2], sim_world),
        LineResult { blocked: false, wall: WallProbe::Checked(None), last: [1, 1] }
    );
    w.add(2, 1, ClassId::new(0x60), 1, |c| c.is_wall = true);
    let second = w.add(1, 2, ClassId::new(0x60), 1, |c| c.is_wall = true);
    assert_eq!(
        line_blocked(&mut w, [1, 1], [2, 2], sim_world),
        LineResult { blocked: true, wall: WallProbe::Checked(Some(second)), last: [2, 1] }
    );
}

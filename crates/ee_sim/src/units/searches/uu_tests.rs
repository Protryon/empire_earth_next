//! The unit utilities' tests: the pure geometry against hand-worked values, the world searches over a mock map.

// Keep negated float comparisons for unordered values.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
use crate::astar::cm_query::PathRegion;
use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::ids::{AreaHandle, GroupId, MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::{Domains, EEUnitCategory};
use ee_data::known;
use std::collections::BTreeMap;

use ee_base::math::types::GeTransformation;

use crate::units::host::Numbered;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::units::uu::*;
use crate::units::uu_tiles::*;

// ---- the pure geometry ----

#[test]
fn squared_tile_distance_keeps_the_wrapped_signed_word() {
    assert_eq!(wrapping_distance_squared([-3, 7], [1, 4]), 25);
    assert_eq!(wrapping_distance_squared([i32::MIN, 4], [i32::MAX, -1]), 26);
    assert_eq!(wrapping_distance_squared([0, 0], [65_536, 4]), 16);
    assert_eq!(wrapping_distance_squared([32_768, 32_768], [0, 0]), i32::MIN);
}

#[test]
fn the_sub_tile_steps_follow_the_cases() {
    // the tile itself: four spots of a half-tile unit, the square always
    let s = sub_tile_steps(0.5, 1, [0, 0], false);
    assert_eq!(s, EeUnitsUuSteps { start_x: 0.25, start_y: 0.25, step_x: 0.0, step_y: 0.5, count: 4 });
    // from the left (dx -1, dy 0): from the far side, down the tile, one side's spots
    let s = sub_tile_steps(0.5, 1, [-1, 0], false);
    assert_eq!(s, EeUnitsUuSteps { start_x: 0.75, start_y: 0.75, step_x: 0.0, step_y: -0.5, count: 2 });
    // the leg's length matches: one spot
    assert_eq!(sub_tile_steps(0.5, 2, [-1, 2], false).count, 1);
    assert_eq!(sub_tile_steps(0.5, 3, [-1, 2], false).count, 2);
    assert_eq!(sub_tile_steps(0.5, 3, [-1, 2], true).count, 4);
    // the corner (1, 1): a half step
    let s = sub_tile_steps(0.25, 1, [1, 1], false);
    assert_eq!(s, EeUnitsUuSteps { start_x: 0.125, start_y: 0.125, step_x: 0.0, step_y: 0.125, count: 1 });
    // an unlisted pair falls through to the truncated square
    let s = sub_tile_steps(0.3, 1, [5, 5], false);
    assert_eq!((s.start_x, s.step_y, s.count), (0.15, 0.3, 9));
    // a zero size: the C++'s integer indefinite, squared (wrapping)
    assert_eq!(sub_tile_steps(0.0, 1, [9, 9], false).count, 0);
}

#[test]
fn the_rings_list_their_tiles_in_order() {
    assert_eq!(square_ring(TileFootprint::square([5, 5], 1)), vec![[4, 5], [6, 5], [5, 4], [5, 6]]);
    assert_eq!(
        square_ring(TileFootprint::rectangle([0, 0], [2, 1])),
        vec![[-1, 0], [2, 0], [0, -1], [0, 1], [1, -1], [1, 1]]
    );
    assert_eq!(
        square_ring_tiles([0, 0], 1),
        vec![[-1, 1], [0, 1], [1, 1], [-1, 0], [1, 0], [-1, -1], [0, -1], [1, -1]]
    );
    assert_eq!(square_ring_tiles([3, 3], 0), vec![[3, 3], [3, 3]]);
    let mut out = vec![[9, 9]];
    tiles_in_radius([0, 0], 1, false, &mut out);
    assert_eq!(out, vec![[9, 9], [-1, -1], [-1, 0], [0, -1], [0, 0]]);
    let mut out = Vec::new();
    tiles_in_radius([0, 0], 1, true, &mut out);
    assert_eq!(out.len(), 9);
    let mut out = Vec::new();
    tiles_in_radius([0, 0], 0x8000_0000, true, &mut out);
    assert!(out.is_empty());
}

#[test]
fn the_tiles_near_a_point_are_those_whose_nearest_point_is_in_reach() {
    let mut out = Vec::new();
    tiles_near_point(5.5, 5.5, 0.5, &mut out);
    assert_eq!(out, vec![[5, 5]]);
    let mut out = Vec::new();
    tiles_near_point(5.5, 5.5, 1.2, &mut out);
    // the corners' nearest points are 0.707 away: in; the ring past them is not
    assert_eq!(out, vec![[4, 4], [4, 5], [4, 6], [5, 4], [5, 5], [5, 6], [6, 4], [6, 5], [6, 6]]);
}

#[test]
fn the_diagonal_corners_and_repeats_drop() {
    // walking back from (2, 2): (1, 1) is one step on, so (1, 2)... the tile after (0, 0) when the last differs by
    // (+1, +1)
    let mut t = vec![[0, 0], [0, 1], [1, 1]];
    drop_diagonal_corners(&mut t);
    assert_eq!(t, vec![[0, 0], [1, 1]]);
    let mut t = vec![[0, 0], [1, 0], [2, 0]];
    drop_diagonal_corners(&mut t);
    assert_eq!(t, vec![[0, 0], [1, 0], [2, 0]]);
    let mut t: Vec<Tile> = Vec::new();
    drop_diagonal_corners(&mut t);
    let mut t = vec![[1000, 1000], [1, 1], [1, 1], [2, 2], [1, 1]];
    drop_repeated_tiles(&mut t);
    assert_eq!(t, vec![[1, 1], [2, 2], [1, 1]]);
}

#[test]
fn the_compass_turns_and_steps() {
    for d in 0..8 {
        assert_eq!(turn_direction(d, 8, true), d);
        assert_eq!(turn_direction(turn_direction(d, 3, true), 3, false), d);
    }
    assert_eq!(turn_direction(0, 1, true), 4);
    assert_eq!(turn_direction(3, 1, false), 7);
    assert_eq!(turn_direction(9, 4, true), 9);
    assert_eq!(turn_direction(2, 0, true), 2);
    assert_eq!(tile_in_direction([10, 10], 0, 2), [8, 12]);
    assert_eq!(tile_in_direction([10, 10], 7, 1), [11, 9]);
    assert_eq!(tile_in_direction([10, 10], 8, 1), [10, 10]);
    assert_eq!(move_in_direction(10.25, 3.5, 6, 2), [12.25, 3.5]);
    assert_eq!(slot_tile([4, 4], 1), [2, 6]);
    assert_eq!(slot_tile([4, 4], 9), [4, 4]);
    // north (straight up y): sector 4; east: 6; south: 3 (the wrap); west: 1
    assert_eq!(tile_direction([0, 0], [0, 5]), 4);
    assert_eq!(tile_direction([0, 0], [5, 0]), 6);
    assert_eq!(tile_direction([0, 0], [0, -5]), 3);
    assert_eq!(tile_direction([0, 0], [-5, 0]), 1);
}

#[test]
fn compass_steps_round_trip_from_offset_and_wrapping_tiles() {
    for start in [[-7, 33], [i32::MAX, i32::MIN]] {
        for direction in 0..8 {
            let target = tile_in_direction(start, direction, 3);
            assert_eq!(tile_direction(start, target), direction);
            assert_eq!(tile_in_direction(target, direction, -3), start);
        }
    }
}

#[test]
fn the_wall_pieces_turn_as_the_corners_ask() {
    assert_eq!(wall_piece(1), EeUnitsUuWallPiece { frame_set: 9, turns: 1, yaw: 1.5707964 });
    assert_eq!(wall_piece(2), EeUnitsUuWallPiece { frame_set: 9, turns: 0, yaw: 0.0 });
    assert_eq!(wall_piece(10).frame_set, 3);
    assert_eq!(wall_piece(0).frame_set, 11);
    assert_eq!(wall_piece(-4).frame_set, 11);
}

#[test]
fn a_jittered_heading_stays_in_a_half_turn() {
    assert_eq!(jitter_heading(0.0, 0.0), 0.0);
    let a = jitter_heading(3.0, 10.0);
    assert!(a > -std::f32::consts::PI && a <= std::f32::consts::PI);
    assert_eq!(ceil(1.2), 2);
    assert_eq!(ceil(-1.2), -1);
    assert_eq!(trunc_long(f32::NAN), i32::MIN);
    assert_eq!(trunc_long(-2.7), -2);
}

// ---- a mock world ----

struct MockUnit {
    rts: Box<EeUnitsRtsUnitFields>,
    unit: Box<EeUnitsUnitFields>,
    cx: Box<EeUnitsComplexUnitFields>,
    class: Box<EeUnitsUnitClassFields>,
    player: u64,
    position: [f32; 3],
    passable: bool,
    foundation: bool,
}

/// A tile's terrain, height and units (an empty entry for a unit that is gone).
type MockTile = (TerrainType, f32, Vec<Option<UnitHandle>>);

#[derive(Default)]
struct Mock {
    reads: usize,
    scans: usize,
    selection: Option<(AreaHandle, Option<crate::astar::kinds::ContinentCategory>)>,
    block_once: Option<(i32, i32)>,
    line_checks: Vec<(Tile, Tile)>,
    parts: Vec<UnitHandle>,
    tiles: BTreeMap<(i32, i32), MockTile>,
    units: Vec<MockUnit>,
    lines: Vec<(i32, i32, i32, i32)>,
    regions: Vec<(i32, i32)>,
}

const MAP: Option<MapHandle> = Some(MapHandle::fixture(7));

impl Mock {
    fn with_tiles(w: i32, h: i32) -> Mock {
        let mut m = Mock::default();
        for x in 0..w {
            for y in 0..h {
                m.tiles.insert((x, y), (TerrainType::LAND, 0.0, Vec::new()));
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
        self.units.push(MockUnit {
            rts: Box::new(EeUnitsRtsUnitFields {
                tile_xy: Some([x, y]),
                unit_id: (id * 10) as _,
                ..Default::default()
            }),
            unit: Box::new(EeUnitsUnitFields { hit_points: 10, ..Default::default() }),
            cx: Box::default(),
            class: Box::new(class),
            player,
            position: [x as f32 + 0.5, y as f32 + 0.5, 0.0],
            passable: false,
            foundation: false,
        });
        let obj = UnitHandle::from_u64(id * 0x100).unwrap();
        if let Some(t) = self.tiles.get_mut(&(x, y)) {
            t.2.push(Some(obj));
        }
        obj
    }
    fn u(&self, obj: UnitHandle) -> &MockUnit {
        &self.units[obj.raw() / 0x100 - 1]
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

impl SearchHost for Mock {
    fn search_terrain<R>(&mut self, read: impl FnOnce(&mut dyn SearchTerrain) -> R) -> R {
        self.scans += 1;
        read(self)
    }
    fn position(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        self.u(obj.unwrap()).position
    }
    fn line_blocked(&mut self, from: Tile, to: Tile, _sim_world: &crate::World) -> bool {
        self.line_checks.push((from, to));
        if let Some(next) = self.block_once.take() {
            self.tiles.get_mut(&next).unwrap().0 = TerrainType::new(3);
            return true;
        }
        false
    }
}

impl crate::units::uu_place::DockTerrain for Mock {
    fn dock_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        thin: bool,
    ) -> Vec<Tile> {
        self.tile_line(capture, from, to, true, thin)
    }
    fn open_water_tile(&mut self, [x, y]: [u32; 2], _shore: Tile) -> bool {
        self.tiles.contains_key(&(x as i32, y as i32))
    }
    fn footprint_continent(&mut self, _complex: Option<UnitHandle>, _kind: PathRegion) -> u16 {
        1
    }
    fn clear_channel(&mut self, _tiles: &[Tile], _kind: PathRegion) -> bool {
        true
    }
}
impl SearchTerrain for Mock {
    fn ground_point(&mut self, point: [f32; 3]) -> [f32; 3] {
        [point[0], point[1], 2.0]
    }
    fn terrain_tilt(&mut self, _m: &GeTransformation, _roll: bool) -> f32 {
        0.0
    }
    fn continent_of(&mut self, _tile: Tile, _kind: PathRegion) -> u16 {
        1
    }

    fn surrounding_tiles(&mut self, target: Option<UnitHandle>, _virtual_call: bool) -> Vec<Tile> {
        let u = self.u(target.unwrap());
        square_ring(TileFootprint::square(u.rts.tile_or_far(), 1))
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
        self.selection
    }
    fn citizen_flags(&mut self, _player: Option<PlayerHandle>) -> i32 {
        1
    }
    fn surface(&mut self, tile: TileHandle) -> TerrainType {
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
        self.u(target.unwrap()).position
    }
    fn unit_point(&mut self, obj: Option<UnitHandle>) -> [f32; 3] {
        self.position(obj)
    }
    fn crosses_trees(&mut self, actor: crate::units::unit_queries::UnitQueries) -> bool {
        self.can_move_on_terrain(actor.class, actor.unit, TerrainType::FOREST)
    }
}

impl FarmScan for Mock {
    fn placement<R>(&mut self, f: impl FnOnce(&mut dyn PlacementReader) -> R) -> R {
        f(self)
    }
    fn farm_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        free_only: bool,
    ) -> Option<UnitHandle> {
        let sim_world = &mut crate::World::new();
        let other = UuView(self.unit(unit, sim_world));
        if !other.on_map() {
            return None;
        }
        available_farm(UuView(self.unit(other.0.complex, sim_world)), player, free_only, |_| 0)
    }
}

impl crate::units::uu::UnitEdits for Mock {
    fn set_animation(&mut self, complex: Option<UnitHandle>, animation: i32, _sim_world: &mut crate::World) {
        let i = complex.unwrap().raw() / 0x100 - 1;
        self.units[i].cx.animation = animation as _;
    }
    fn set_transformation(
        &mut self,
        _complex: Option<UnitHandle>,
        m: &GeTransformation,
        _sim_world: &mut crate::World,
    ) -> [[f32; 4]; 4] {
        m.m
    }
    fn center_offset(
        &mut self,
        _complex: Option<UnitHandle>,
        x: f32,
        y: f32,
        _sim_world: &mut crate::World,
    ) -> (f32, f32) {
        (x + 0.5, y + 0.5)
    }
}

impl UuHost for Mock {
    fn visit_placement(&mut self, read: &mut dyn FnMut(&mut dyn PlacementReader), _sim_world: &crate::World) {
        self.reads += 1;
        read(self)
    }
    fn published_map(&mut self, _sim_world: &crate::World) -> PublishedMap {
        PublishedMap { handle: MAP, size: 0 }
    }
    fn map_tile(&mut self, _map: Option<MapHandle>, x: i32, y: i32, _sim_world: &crate::World) -> Option<TileHandle> {
        if self.tiles.contains_key(&(x, y)) {
            Some(tile_handle(x, y))
        } else {
            None
        }
    }
    fn tile_terrain(&mut self, tile: TileHandle) -> TerrainType {
        self.tiles[&tile_of(tile)].0
    }
    fn tile_height(&mut self, tile: TileHandle) -> f32 {
        self.tiles[&tile_of(tile)].1
    }
    fn tile_units(&mut self, tile: TileHandle) -> Vec<Option<UnitHandle>> {
        self.tiles[&tile_of(tile)].2.clone()
    }
    fn is_edge_tile(&mut self, x: i32, _y: i32, _sim_world: &crate::World) -> bool {
        x == 0
    }
    fn raised_corners(&mut self, _map: Option<MapHandle>, _x: i32, _y: i32) -> i32 {
        0
    }
    fn mesh_z(&mut self, _map: Option<MapHandle>, _x: i32, _y: i32) -> f32 {
        0.0
    }
    fn mesh_ground(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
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
            on_map: 1,
            location: u.position,
            foundation: u.foundation,
            own_foundation: u.foundation,
            ..Default::default()
        }
    }
    fn class_of_type(&mut self, unit_type: ClassId, _sim_world: &crate::World) -> EeUnitsUuClass {
        let found = self.units.iter().position(|u| u.class.unit_type == unit_type);
        match found {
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
    fn passable_by(&mut self, obj: Option<UnitHandle>, _by: Option<UnitHandle>) -> bool {
        self.u(obj.unwrap()).passable
    }
    fn can_move_on_terrain(
        &mut self,
        _class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        terrain: TerrainType,
    ) -> bool {
        terrain == TerrainType::LAND
    }
    fn continent_tile_flag(&mut self, _x: i32, _y: i32) -> i32 {
        0
    }
    fn tile_line(
        &mut self,
        _: &crate::units::uu_line::CombatCapture,
        [x1, y1]: Tile,
        [x2, y2]: Tile,
        _ends: bool,
        _thin: bool,
    ) -> Vec<Tile> {
        self.lines.push((x1, y1, x2, y2));
        // a straight horizontal line, enough for the tests
        let step = if x2 >= x1 { 1 } else { -1 };
        let mut out = Vec::new();
        let mut x = x1;
        loop {
            out.push([x, y1]);
            if x == x2 {
                break;
            }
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
    fn part(&mut self, complex: Option<UnitHandle>, next: bool) -> Option<UnitHandle> {
        let index = self.parts.iter().position(|&piece| Some(piece) == complex)?;
        let neighbor = if next { index + 1 } else { index.wrapping_sub(1) };
        self.parts.get(neighbor).copied()
    }
    fn facing_quarter(&mut self, _x: i32, _y: i32) -> i32 {
        0
    }
    fn location(&mut self, _complex: Option<UnitHandle>, _sim_world: &crate::World) -> GeTransformation {
        GeTransformation::IDENTITY
    }

    fn is_tile_flat(&mut self, _x: i32, _y: i32) -> bool {
        true
    }
    fn tile_visible_to(&mut self, _tile: TileHandle, _player: Option<PlayerHandle>) -> bool {
        true
    }
    fn saves_visibility(&mut self, _player: Option<PlayerHandle>) -> bool {
        false
    }
    fn naval_occupied(&mut self, x: i32, y: i32) -> bool {
        crate::units::uu_place::naval_occupied([x, y], 4, |rx, ry| i32::from(self.regions.contains(&(rx, ry))))
    }
    fn goal_kind(
        &mut self,
        _unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<Option<crate::unit_ids::EEUnitGoalKind>> {
        None
    }
    fn stats_range(&mut self, _unit: Option<UnitHandle>) -> f32 {
        0.0
    }

    fn part_left_out(&mut self, _piece: Option<UnitHandle>) -> bool {
        false
    }
    fn path_area_id(&mut self, x: i32, _y: i32) -> u16 {
        u16::from(x >= 8)
    }
    fn gate_ends(&mut self, _gate: Option<UnitHandle>) -> [[f32; 3]; 2] {
        [[0.0; 3], [0.0, 10.0, 0.0]]
    }
}

#[test]
fn the_units_on_tiles_come_in_tile_and_node_order() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(8, 8);
    let a = m.add(2, 2, ClassId::new(5), 1, |_| {});
    let b = m.add(2, 2, ClassId::new(6), 1, |_| {});
    let c = m.add(3, 2, ClassId::new(5), 2, |_| {});
    let mut out = vec![UnitHandle::fixture(99)];
    assert_eq!(units_on(&mut m, &[[3, 2], [2, 2], [20, 20]], &mut out, sim_world), 3);
    assert_eq!(out, vec![UnitHandle::fixture(99), c, a, b]);
    // the last tile first; no big unit: no sort
    let mut out = Vec::new();
    assert_eq!(units_on_tiles_in(&mut m, &[[3, 2], [2, 2]], &mut out), 3);
    assert_eq!(out, vec![a, b, c]);
    // a big unit: by descending id, once each
    m.units[0].class.tile_size = 2;
    m.tiles.get_mut(&(3, 2)).unwrap().2.push(Some(a));
    let mut out = Vec::new();
    assert_eq!(units_on_tiles_in(&mut m, &[[3, 2], [2, 2]], &mut out), 3);
    assert_eq!(out, vec![c, b, a]);
    let mut out = Vec::new();
    assert_eq!(
        units_of_type_on_tiles(
            &mut m,
            &[[2, 2], [3, 2]],
            Some(Some(PlayerHandle::fixture(1))),
            ClassId::new(5),
            &mut out,
            sim_world
        ),
        2
    );
    assert_eq!(out, vec![a, a]);
    assert_eq!(tile_unit_of_type(&mut m, [2, 2], ClassId::new(6), None, sim_world), Some(b));
    assert_eq!(
        tile_unit_of_type(&mut m, [2, 2], ClassId::new(6), Some(Some(PlayerHandle::fixture(2))), sim_world),
        None
    );
    m.units[1].unit.hit_points = 0;
    assert_eq!(tile_unit_of_type(&mut m, [2, 2], ClassId::new(6), None, sim_world), None);
    let mut out = Vec::new();
    let roster = (0..m.units.len())
        .filter(|&i| m.units[i].player == 2)
        .map(|i| UnitHandle::fixture((i + 1) * 0x100))
        .collect::<Vec<_>>();
    assert_eq!(player_units_of_type_in(&mut m, roster.into_iter(), ClassId::new(5), &mut out), 1);
    assert_eq!(out, vec![c]);
}

#[test]
fn the_corners_close_between_two_walls() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(8, 8);
    m.add(2, 3, ClassId::new(9), 1, |c| c.is_wall = true);
    m.add(3, 2, ClassId::new(9), 1, |c| c.is_wall = true);
    assert!(is_corner_blocked(&mut m, [2, 3], [3, 2], sim_world));
    assert!(!is_corner_blocked(&mut m, [2, 3], [4, 4], sim_world));
    assert!(!is_corner_blocked(&mut m, [2, 3], [30, 4], sim_world));
    m.tiles.get_mut(&(2, 3)).unwrap().2.insert(0, None);
    assert!(!is_corner_blocked(&mut m, [2, 3], [3, 2], sim_world));
    m.tiles.get_mut(&(2, 3)).unwrap().2.remove(0);
    // the ring around (3, 3): its top-left corner (2, 2) is closed by the walls at (2, 3) and (3, 2); so is the
    // bottom-left one (2, 4): the C++ tests (x - 1, bottom - 1) with (x, height + 1), here the same two tiles
    let footprint = TileFootprint::square([3, 3], 1);
    assert_eq!(ring_corners(&mut m, 0, footprint, sim_world), vec![[4, 2], [4, 4]]);
    assert_eq!(ring_corners(&mut m, 0x100, footprint, sim_world), vec![[4, 2], [4, 4]]);
    assert_eq!(ring_corners(&mut m, 1, footprint, sim_world).len(), 4);
    let mut out = vec![[0, 0]];
    block_ring(&mut m, 1, footprint, &mut out, true, sim_world);
    assert_eq!(out.len(), 9);
    block_ring(&mut m, 1, footprint, &mut out, false, sim_world);
    assert_eq!(out.len(), 8);
}

#[test]
fn the_rings_drop_edge_tiles_and_keep_their_orders() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(8, 8);
    let ring = ring_tiles(&mut m, TileSquare::new([4, 4], 1), 1, 1, sim_world);
    // the centre first, then the eight in the C++'s order (sides (3,4) (5,4) (4,3) (4,5), corners (3,3) (3,5) (5,3)
    // (5,5): indices 8 2 6 1 7 3 5 0 4)
    assert_eq!(ring, vec![[4, 4], [4, 3], [5, 3], [5, 4], [5, 5], [4, 5], [3, 5], [3, 4], [3, 3]]);
    // the tile on the edge (x 0) is dropped
    assert_eq!(ring_tiles(&mut m, TileSquare::new([1, 4], 1), 1, 1, sim_world).len(), 6);
    assert_eq!(ring_tiles(&mut m, TileSquare::new([4, 4], 1), 0, 1, sim_world), vec![[4, 4]]);
    let sorted = sorted_ring_tiles(&mut m, [6.9, 4.2, 0.0], TileSquare::new([4, 4], 1), 1, 1, sim_world);
    // nearest (6, 4) first: (5, 4), then (5, 3) and (5, 5) at 2 (in the ring's order: a stable insertion sort)
    assert_eq!(&sorted[..3], &[[5, 4], [5, 3], [5, 5]]);
    let before = m.reads;
    m.read_placement(
        |reader| {
            let origin = [6.9, 4.2, 0.];
            assert_eq!(sorted_ring_tiles_in(reader, origin, TileSquare::new([4, 4], 1), 1, 1), sorted);
            assert_eq!(sorted_ring_tiles_in(reader, origin, TileSquare::new([4, 4], 1), 0, 0), [[4, 4]]);
        },
        sim_world,
    );
    assert_eq!(m.reads - before, 1);
}

#[test]
fn a_wall_line_extends_along_the_players_walls() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    for x in 6..9 {
        m.add(x, 5, ClassId::new(9), 1, |c| c.is_wall = true);
    }
    let mut out = Vec::new();
    extend_wall(&mut m, [4, 5], [5, 5], Some(PlayerHandle::fixture(1)), ClassId::new(9), &mut out, sim_world);
    assert_eq!(out, vec![[8, 5], [7, 5], [6, 5]]);
    let mut out = Vec::new();
    assert_eq!(
        extend_wall_line(
            &mut m,
            &[[3, 5], [5, 5]],
            Some(PlayerHandle::fixture(1)),
            ClassId::new(9),
            &mut out,
            sim_world
        ),
        0
    );
    // nothing before (3, 5); after (5, 5) the line's steps of two: (7, 5), then (9, 5) holds no wall
    assert_eq!(out, vec![[3, 5], [5, 5], [7, 5]]);
    // a single tile beside one wall: extended to it
    let mut out = Vec::new();
    extend_wall_line(&mut m, &[[9, 5]], Some(PlayerHandle::fixture(1)), ClassId::new(9), &mut out, sim_world);
    assert_eq!(out, vec![[6, 5], [7, 5], [8, 5], [9, 5]]);
    assert_eq!(wall_line(&mut m, &Default::default(), [2, 2], [2, 2]), vec![[2, 2]]);
    assert_eq!(wall_line(&mut m, &Default::default(), [2, 2], [5, 2]), vec![[2, 2], [3, 2], [4, 2], [5, 2]]);
    assert_eq!(m.lines, vec![(2, 2, 5, 2)]);
}

#[test]
fn flat_wall_lines_have_flat_pieces_and_junctions_take_the_plain_piece() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    let before = m.reads;
    assert_eq!(pick_wall_pieces(&mut m, MAP, &[[2, 2], [2, 3], [2, 4], [2, 5]], sim_world), vec![0, 2, 2, 0]);
    assert_eq!(m.reads - before, 1, "one terrain read for the full line");
    assert_eq!(pick_wall_pieces(&mut m, MAP, &[[2, 2], [3, 2], [4, 2]], sim_world), vec![0, 1, 0]);
    assert_eq!(pick_wall_pieces(&mut m, MAP, &[[2, 2], [3, 3], [4, 4]], sim_world), vec![0, 4, 0]);
    assert!(pick_wall_pieces(&mut m, MAP, &[], sim_world).is_empty());
    let w = m.add(5, 5, ClassId::new(9), 1, |c| c.is_wall = true);
    m.add(4, 5, ClassId::new(9), 1, |c| c.is_wall = true);
    m.add(6, 5, ClassId::new(9), 1, |c| c.is_wall = true);
    let before = m.reads;
    make_wall_junctions(&mut m, &[w], &[], Some(PlayerHandle::fixture(1)), MAP, sim_world);
    assert_eq!(m.reads - before, 1, "one read for all adjacent wall tiles");
    assert_eq!(m.u(w).cx.animation, 0);
    // a placed tile below-right counts (the unsigned difference 0 or 1); one above-left does not
    make_wall_junctions(&mut m, &[w], &[[4, 4]], Some(PlayerHandle::fixture(1)), MAP, sim_world);
    assert_eq!(m.u(w).cx.animation, 0);
    make_wall_junctions(&mut m, &[w], &[[6, 6]], Some(PlayerHandle::fixture(1)), MAP, sim_world);
    assert_eq!(m.u(w).cx.animation, 0xb);
}

#[test]
fn units_stand_aside_or_block_as_their_owners_and_speeds_say() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(8, 8);
    let placed = m.add(1, 1, ClassId::new(40), 1, |_| {});
    let friend = m.add(3, 3, ClassId::new(41), 1, |_| {});
    let foe = m.add(3, 3, ClassId::new(42), 2, |_| {});
    // a friendly unit with no speed blocks; with speed it makes way
    assert_eq!(
        tile_unit_standing(&mut m, Some(friend), Some(PlayerHandle::fixture(1)), ClassId::new(40), false, sim_world),
        2
    );
    m.units[1].cx.current_physics_action = 1;
    assert_eq!(
        tile_unit_standing(&mut m, Some(foe), Some(PlayerHandle::fixture(1)), ClassId::new(40), false, sim_world),
        1
    );
    m.units[2].cx.current_physics_action = 1;
    assert_eq!(
        tile_unit_standing(&mut m, Some(foe), Some(PlayerHandle::fixture(1)), ClassId::new(40), false, sim_world),
        2
    );
    assert_eq!(tile_unit_standing(&mut m, Some(foe), None, ClassId::new(40), false, sim_world), 2);
    m.units[2].class.is_decoration = true;
    assert_eq!(
        tile_unit_standing(&mut m, Some(foe), Some(PlayerHandle::fixture(1)), ClassId::new(40), false, sim_world),
        0
    );
    let mut out = Vec::new();
    let t = m.map_tile(MAP, 3, 3, sim_world);
    let before = m.reads;
    assert!(tile_units_standing(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(40),
        t,
        false,
        2,
        &mut out,
        sim_world
    ));
    assert_eq!(m.reads - before, 1, "all occupants share one standing check");
    assert_eq!(out, vec![friend]);
    assert!(!tile_units_standing(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(40),
        None,
        false,
        2,
        &mut out,
        sim_world
    ));
    assert!(out.is_empty());
    let terrain = m.tile_terrain(t.unwrap());
    assert!(!is_tile_unblocked(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(40),
        TileOccupancy { terrain, units: vec![None, Some(friend), Some(foe)] }
    ));
    assert!(!is_tile_unblocked(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(40),
        TileOccupancy { terrain: TerrainType::SPACE, units: Vec::new() }
    ));
    assert!(is_tile_unblocked(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(40),
        TileOccupancy { terrain, units: vec![None, Some(foe)] }
    ));
    let _ = placed;
}

#[test]
fn a_unit_stands_on_free_land_and_finds_a_spot() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(8, 8);
    let me = m.add(2, 2, ClassId::new(50), 1, |_| {});
    assert!(can_stand_on(&mut m, [3, 3], Some(me), sim_world));
    assert!(!can_stand_on(&mut m, [0, 3], Some(me), sim_world));
    assert!(!can_stand_on(&mut m, [9, 3], Some(me), sim_world));
    m.tiles.get_mut(&(4, 4)).unwrap().0 = TerrainType::new(3);
    assert!(!can_stand_on(&mut m, [4, 4], Some(me), sim_world));
    let other = m.add(3, 4, ClassId::new(51), 1, |_| {});
    assert!(!can_stand_on(&mut m, [3, 4], Some(me), sim_world));
    m.units[1].passable = true;
    assert!(can_stand_on(&mut m, [3, 4], Some(me), sim_world));
    assert_eq!(m.reads, 6, "one visit per standing query, including every occupant");
    let _ = other;
    // an empty tile entered from (3, 3) away: the first spot, a quarter in (the corner case (3, 3))
    let mut at = [0.0, 0.0, 7.0];
    assert!(find_place_on_tile(&mut m, Some(me), None, 2, 2, 1, 5, 5, 0, &mut at, sim_world));
    assert_eq!(at, [5.25, 5.25, 7.0]);
    // a collidable unit in the middle of the tile takes every spot of a big unit
    m.add(5, 5, ClassId::new(52), 2, |c| c.is_collidable = true);
    m.units[0].class.inner_collision_sphere = 1.0;
    assert!(!find_place_on_tile(&mut m, Some(me), None, 5, 5, 1, 5, 5, 0, &mut at, sim_world));
}

#[test]
fn placement_uses_a_supplied_class_without_replacing_the_actor() {
    let mut map = Mock::with_tiles(4, 4);
    let unit = map.add(1, 1, ClassId::new(70), 1, |_| {});
    let replacement = map.add(2, 1, ClassId::new(91), 1, |_| {});
    let selected = PlacementActor::read(&mut map, Some(unit), class_of(replacement));
    assert_eq!(selected.class.unit_type(), ClassId::new(91));
    assert_eq!(selected.unit.unwrap().class().unit_type(), ClassId::new(70));
    let fallback = PlacementActor::read(&mut map, Some(unit), None);
    assert_eq!(fallback.class.unit_type(), ClassId::new(70));
    let editor = PlacementActor::read(&mut map, None, class_of(replacement));
    assert!(editor.unit.is_none());
    assert_eq!(editor.class.unit_type(), ClassId::new(91));
}

#[test]
fn the_placement_turns_and_grounds_the_place_found() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(12, 12);
    let me = m.add(5, 5, ClassId::new(60), 1, |_| {});
    let mut t = GeTransformation::IDENTITY;
    let mut request = crate::units::uc_produce::FindPlacement {
        point: [0.0; 3],
        unit: Some(me),
        class: None,
        x: 5,
        y: 5,
        size: 1,
        rings: 2,
        flags: [true, false, false, false],
        target: None,
    };
    let search = PlacementSearch::read(&mut m, request, sim_world);
    assert_eq!(search.class.unit_type(), ClassId::new(60));
    assert!(find_placement(&mut m, search, &mut t, sim_world));
    assert_eq!(t.m[2][3], 2.0);
    // south: the yaw pi
    assert!(t.m[0][0] < -0.99);
    // no ring and no centre: nothing
    let mut t = GeTransformation::IDENTITY;
    request.rings = 0;
    let search = PlacementSearch::read(&mut m, request, sim_world);
    assert!(!find_placement(&mut m, search, &mut t, sim_world));
    assert_eq!(t, GeTransformation::IDENTITY);
}

#[test]
fn the_random_turns_draw_as_the_cpp() {
    let mut stream = ee_base::random::RandomStream::default();
    let mut expected = ee_base::random::RandomStream::default();
    stream.set_seed(404);
    expected.set_seed(404);
    let turn = expected.generate_int(0, 3) + 3;
    let side = expected.generate_int(0, 1) != 0;
    assert_eq!(turn_away([stream.generate(), stream.generate()], 0, 1), turn_direction(0, turn, side));
    assert_eq!(stream.seed(), expected.seed());
    let mut world = crate::World::new();
    world.restore_gameplay_seed(stream.seed());
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| jitter(
            &owner,
            world.defer_gameplay_draw(),
            1.0,
            5.0,
            5.0,
            world
        )),
        Some(jitter_heading(1.0, 5.0))
    );
    assert_eq!(owner.0.lock().unwrap().gameplay_seed(), expected.seed());
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| jitter(
            &owner,
            world.defer_gameplay_draw(),
            1.0,
            -20.0,
            20.0,
            world
        )),
        Some(jitter_heading(1.0, expected.generate() * 40.0 - 20.0))
    );
    assert_eq!(owner.0.lock().unwrap().gameplay_seed(), expected.seed());
}

#[test]
fn a_farm_is_found_on_the_slot_tiles_and_granaries_beside_a_farm() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    let me = m.add(8, 8, ClassId::new(70), 1, |_| {});
    // the granary class (size 1: nine rings)
    m.add(15, 15, known::unit::B_GRANARY, 3, |_| {});
    let farm = m.add(6, 10, known::unit::B_FARM, 1, |_| {});
    let farmer = UuView(m.unit(Some(me), sim_world));
    let plot = UuView(m.unit(Some(farm), sim_world));
    let reads = m.reads;
    let mut ring = 0;
    assert_eq!(find_free_farm(&mut m, farmer, false, &mut ring), Some(farm));
    assert_eq!(ring, 2);
    let mut ring = 2;
    assert_eq!(find_free_farm(&mut m, farmer, false, &mut ring), None);
    assert_eq!(ring, 9);
    let mut out = Vec::new();
    assert!(!farm_drop_sites(&mut m, plot, &mut out));
    let g = m.add(7, 11, known::unit::B_GRANARY, 1, |_| {});
    assert!(farm_drop_sites(&mut m, plot, &mut out));
    assert_eq!(out, vec![g]);
    assert_eq!(m.reads, reads);
}

#[test]
fn a_farm_without_a_size_has_no_drop_sites() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    m.add(0, 0, known::unit::B_GRANARY, 1, |_| {});
    let flat = m.add(5, 5, ClassId::new(80), 1, |c| c.tile_size = 0);
    let flat = UuView(m.unit(Some(flat), sim_world));
    let mut out = Vec::new();
    assert!(!farm_drop_sites(&mut m, flat, &mut out));
    assert!(!farm_drop_sites(&mut m, UuView(EeUnitsUuUnit::default()), &mut out));
    assert!(out.is_empty());
}

#[test]
fn footprints_and_resource_spots() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    let big = m.add(4, 4, ClassId::new(80), 1, |c| c.tile_size = 2);
    let mut out = vec![[0, 0]];
    footprint_tiles(&mut m, Some(big), &mut out, sim_world);
    assert_eq!(out, vec![[4, 4], [4, 5], [5, 4], [5, 5]]);
    let mut spots = Vec::new();
    let resource = UuView(m.unit(Some(big), sim_world));
    let map = m.map(sim_world);
    resource_spots(&mut m, resource, None, &mut spots);
    assert!(spots.is_empty());
    resource_spots(&mut m, resource, map, &mut spots);
    // the ring of a 4-square around (3, 3): the corners first, then the sides
    assert_eq!(spots.len(), 4 + 16);
    assert_eq!(spots[0], [2, 2]);
    m.add(2, 2, ClassId::new(81), 1, |_| {});
    let mut spots = Vec::new();
    resource_spots(&mut m, resource, map, &mut spots);
    assert_eq!(spots.len(), 19);
    let (d, at) = nearest_footprint_tile(&mut m, Some(big), [7.0, 7.0, 0.0], sim_world);
    assert_eq!((d, at), (2.5 * 2.5 / 2.5 * 0.0 + 1.5 * 1.5 * 2.0, [5, 5]));
}

// ---- the placement and path leaves ----

#[test]
fn a_site_takes_a_unit_on_free_land_with_neighbours() {
    let sim_world = &mut crate::World::new();
    use crate::units::uu_place::{block_takes, can_place_unit_on_tile};
    let mut m = Mock::with_tiles(8, 8);
    m.add(7, 7, ClassId::new(90), 1, |c| c.terrain_types[0] = true);
    let mut flag = None;
    assert!(can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        3,
        3,
        false,
        false,
        &mut flag,
        sim_world
    ));
    assert_eq!(flag, Some(false));
    // off the map; on its border (a neighbour missing)
    assert!(!can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        9,
        3,
        false,
        false,
        &mut flag,
        sim_world
    ));
    assert!(!can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        0,
        3,
        false,
        false,
        &mut flag,
        sim_world
    ));
    // a blocking friend (no speed); then a foe standing still makes way
    m.add(4, 4, ClassId::new(91), 1, |_| {});
    assert!(!can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        4,
        4,
        false,
        false,
        &mut flag,
        sim_world
    ));
    m.add(5, 5, ClassId::new(92), 2, |_| {});
    assert!(can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        5,
        5,
        false,
        false,
        &mut flag,
        sim_world
    ));
    assert_eq!(flag, Some(true));
    let before = m.scans;
    assert!(m.search_terrain(|r| block_takes(
        r,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(90),
        [1, 1],
        [3, 2],
        false,
        sim_world
    )));
    assert_eq!(m.scans, before + 1);
    assert!(!m.search_terrain(|r| block_takes(
        r,
        Some(PlayerHandle::fixture(1)),
        ClassId::new(90),
        [3, 3],
        [2, 2],
        false,
        sim_world
    )));
    assert_eq!(m.scans, before + 2);
    m.selection = Some((AreaHandle::fixture(2), Some(crate::astar::kinds::ContinentCategory::Land)));
    assert!(!can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        3,
        3,
        false,
        false,
        &mut flag,
        sim_world
    ));
    assert_eq!(flag, Some(true)); // a rejected placement leaves the output untouched
    assert!(can_place_unit_on_tile(
        &mut m,
        Some(PlayerHandle::fixture(1)),
        None,
        ClassId::new(90),
        3,
        3,
        true,
        false,
        &mut flag,
        sim_world
    ));
    assert_eq!(flag, Some(false));
}

#[test]
fn a_ship_path_keeps_its_ends_its_first_points_and_the_points_near_units() {
    use crate::units::uu_place::naval_path;
    let mut m = Mock::with_tiles(32, 32);
    let ship = m.add(1, 1, ClassId::new(93), 1, |c| c.domains = Domains::SEA);
    let path: Vec<[f32; 3]> = (0..10).map(|i| [2.5 + i as f32, 2.5, 0.]).collect();
    // on one row: from the fifth point the start's row matches, so each is dropped until three are
    let kept = naval_path(&mut m, Some(ship), &path);
    assert_eq!(kept.first(), Some(&0));
    assert_eq!(kept.last(), Some(&9));
    assert!(kept.contains(&1) && kept.contains(&4));
    // a unit in a region beside the path keeps the point there
    m.regions.push((7 / 4, 2 / 4));
    let kept = naval_path(&mut m, Some(ship), &path);
    assert!(kept.contains(&5));
    assert_eq!(m.reads, 0, "no re-entry for goal, region or standing checks");
    assert!(naval_path(&mut m, Some(ship), &[]).is_empty());
    assert_eq!(naval_path(&mut m, Some(ship), &[[1.0, 1.0, 0.]]), vec![0]);
}

#[test]
fn a_fan_of_lines_is_sorted_by_row_and_unique() {
    use crate::units::uu_place::fan_tiles;
    let mut m = Mock::with_tiles(16, 16);
    let tiles = fan_tiles(&mut m, &Default::default(), [4.5, 4.5], 3.0, 0.0, 0.0, 2);
    // three rays at angle 0: one line (the later rays end where the first did)
    assert_eq!(tiles, vec![[7, 4], [6, 4], [5, 4], [4, 4]]);
    assert_eq!(m.lines.len(), 1);
}

#[test]
fn a_launch_from_a_free_dock_faces_its_first_yaw() {
    use crate::units::uu_place::dock_ship_placement;
    let mut m = Mock::with_tiles(32, 32);
    let dock = m.add(10, 10, ClassId::new(94), 1, |_| {});
    let ship = m.add(20, 20, ClassId::new(95), 1, |c| {
        c.inner_collision_sphere = 1.0;
        c.outer_collision_sphere = 2.0;
    });
    let mut t = GeTransformation::IDENTITY;
    let site = crate::units::uu_place::DockSite::read(&mut m, class_of(ship), Some(dock));
    assert_eq!(site.class.unit_type(), ClassId::new(95));
    assert_eq!(site.actor.obj(), Some(dock));
    let launch = dock_ship_placement(&mut m, [0.0; 3], site, false, true, &mut t);
    assert!(launch.found);
    // the step from the class's radius: half 1, inner 1, distance 2.5, step 0.2; the first yaw is the last launch
    // yaw (0) plus the step; the unit's next launch yaw one step on
    assert!((launch.yaw.unwrap() - 0.4).abs() < 1e-6);
    assert!(t.m[0][3] > 10.5);
}

#[test]
fn space_launch_uses_the_full_dock_footprint_without_requesting_another_scan() {
    use crate::units::uu_place::{dock_ship_placement, DockSite};
    let mut m = Mock::with_tiles(32, 32);
    let dock = m.add(10, 10, ClassId::new(94), 1, |c| c.tile_size = 4);
    let ship = m.add(20, 20, ClassId::new(95), 1, |c| {
        c.inner_collision_sphere = 1.0;
        c.outer_collision_sphere = 2.0;
    });
    let mut t = GeTransformation::IDENTITY;
    let site = DockSite::read(&mut m, class_of(ship), Some(dock));
    let launch = dock_ship_placement(&mut m, [0.0; 3], site, false, false, &mut t);
    assert!(launch.found);
    assert_eq!(m.lines[0], (12, 12, 15, 13));
    assert_eq!((m.reads, m.scans), (0, 0));
}

#[test]
fn launch_commit_writes_the_actor_but_captures_its_current_producer() {
    use crate::units::{step::UnitStep, uu_place::DockLaunch};
    let mut world = crate::World::new();
    let mut producer = Box::new(crate::world::Unit::new(true));
    producer.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    producer.complex.launch_yaw = 1.25;
    let (parent, _) = world.units_mut().insert(producer, true);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    actor.unit.complex_unit = Some(parent);
    let (id, unit) = world.units_mut().insert(actor, true);
    let launch = DockLaunch { found: true, yaw: Some(0.75) };
    assert_eq!(launch.finish(UnitStep::new(&mut world, unit, false), true), Some(1.25));
    assert_eq!(world.units().get(id).unwrap().complex.launch_yaw, 0.75);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let unchanged = DockLaunch { found: false, yaw: None };
    assert_eq!(unchanged.finish(UnitStep::new(&mut world, unit, false), true), Some(0.75));
    world.units_mut().remove(id);
    assert_eq!(launch.finish(UnitStep::new(&mut world, unit, false), true), Some(0.));
}

// ---- the spot searches ----

#[test]
fn an_open_spot_is_the_nearest_free_point_around_the_target() {
    let sim_world = &mut crate::World::new();
    use crate::units::uu_spots::{find_open_spot, units_near_tile};
    let mut m = Mock::with_tiles(16, 16);
    let me = m.add(2, 5, ClassId::new(96), 1, |c| c.inner_collision_sphere = 1.0);
    let target = m.add(5, 5, ClassId::new(97), 2, |c| c.inner_collision_sphere = 1.0);
    m.units[0].position = [2.5, 5.5, 0.0];
    let near = units_near_tile(&mut m, [5.5, 5.5, 0.0], 2.5);
    assert_eq!(near, vec![target]);
    assert_eq!(units_near_tile(&mut m, [5.5, 5.5, 0.0], 3.0).len(), 2);
    let mut at = [0.0, 0.0, 9.0];
    assert!(find_open_spot(&mut m, Some(me), Some(target), &mut at, sim_world));
    // the side toward the unit: (5.5 - 1, 5.5)
    assert_eq!(at, [4.5, 5.5, 9.0]);
    // a collidable blocker on that spot: the next nearest, the corner listed first of the two at the same distance
    // (the sort of eight is an insertion sort: ties keep the list's order)
    let b = m.add(4, 5, ClassId::new(98), 2, |c| c.is_collidable = true);
    m.units[2].position = [4.5, 5.5, 0.0];
    assert!(find_open_spot(&mut m, Some(me), Some(target), &mut at, sim_world));
    assert_eq!(at, [4.5, 4.5, 9.0]);
    // Each scan includes the nearby units, reservations and all blockers.
    assert_eq!((m.scans, m.reads), (2, 0));
    let _ = b;
}

#[test]
fn the_attack_part_is_the_nearest_piece() {
    let sim_world = &mut crate::World::new();
    use crate::units::uu_spots::attack_part;
    let mut m = Mock::with_tiles(16, 16);
    let me = m.add(1, 1, ClassId::new(99), 1, |_| {});
    let wall = m.add(5, 5, ClassId::new(100), 2, |_| {});
    assert_eq!(attack_part(&mut m, Some(me), Some(wall), sim_world), Some(wall));
    assert_eq!(m.reads, 1);
    let near = m.add(3, 3, ClassId::new(100), 2, |_| {});
    let far = m.add(7, 7, ClassId::new(100), 2, |_| {});
    m.parts = vec![wall, near, far];
    assert_eq!(attack_part(&mut m, Some(me), Some(far), sim_world), Some(near));
    assert_eq!(m.reads, 2);
}

#[test]
fn placement_without_a_continent_manager_has_no_path_area() {
    let world = crate::World::new();
    let mut reader = crate::units::uu_cases::View(&world);
    assert_eq!(reader.path_area([1, 2]), 0);
}

#[test]
fn a_resource_spot_prefers_the_units_path_area() {
    let sim_world = &mut crate::World::new();
    use crate::units::uu_spots::{find_next_free_tile, find_resource_spot, wall_spot};
    let mut m = Mock::with_tiles(16, 16);
    let me = m.add(9, 5, ClassId::new(101), 1, |_| {});
    let mine = m.add(7, 5, ClassId::new(102), 0, |_| {});
    let mut at = [0.0, 0.0, 0.0];
    let resource = m.record(Some(mine));
    assert!(find_resource_spot(&mut m, Some(me), Some(mine), resource, &mut at, sim_world));
    // the mine's own tile first (a small target), then its ring nearest the unit; the path area (x >= 8) first
    assert_eq!(at[0].floor(), 8.0);
    let mut at2 = [0.0; 3];
    let target = crate::units::uu_spots::FreeTileTarget::read(&mut m, Some(me), Some(mine));
    assert!(find_next_free_tile(&mut m, Some(me), target, &mut at2, sim_world));
    let mut at3 = [0.0; 3];
    assert!(wall_spot(&mut m, Some(me), Some(mine), resource, &mut at3, sim_world));
    assert_eq!(at2, at3);
}

#[test]
fn unit_snapshots_resolve_links_in_the_caller_world_and_refresh_after_mutation() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::player_views::unit_info;
    use crate::world::{unit::Unit, unit_class::UnitClass, unit_class_upgrade::UnitClassUpgrade};

    let mut world = crate::World::new();
    let owner = PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(owner, player);
    let class = ClassId::new(3);
    let mut c = UnitClass::new();
    c.fields.weight = 4;
    c.fields.is_wall = true;
    world.unit_classes_mut().insert(class, c);
    let mut upgrade = UnitClassUpgrade::new(Some(class));
    upgrade.fields.attack = 45.0;
    let stats = world.register_upgrade(upgrade);
    let mut link = Box::new(Unit::new(true));
    link.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    link.unit.stats = Some(stats);
    link.complex.is_built = true;
    link.physical_model.location.m[0][3] = 5.5;
    let (complex, cx) = world.units_mut().insert(link, true);
    let mut unit = Box::new(Unit::new(false));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    unit.rts.player = Some(owner);
    unit.unit.unit_class = Some(class);
    unit.unit.complex_unit = Some(complex);
    let (id, obj) = world.units_mut().insert(unit, false);
    let linked = world.units_mut().get_mut(complex).unwrap();
    linked.complex.container = Some(id);
    linked.complex.previous_part = Some(id);

    let utility = unit_record(&world, Some(obj));
    let mut placed = UnitClass::new();
    placed.fields.overlap_unit_set = 2;
    world.unit_classes_mut().insert(ClassId::new(4), placed);
    assert!(!inspect_unit(&world, Some(obj), Some(Overlap::Class(ClassId::new(4)))).1);
    for _ in 0..2 {
        crate::app::unit_sets::load_record_in(&mut world, &[0; 184]);
    }
    let mut row = [0; 184];
    row[0x68] = 2;
    crate::app::unit_sets::load_record_in(&mut world, &row);
    assert!(inspect_unit(&world, Some(obj), Some(Overlap::Class(ClassId::new(4)))).1);
    assert!(inspect_unit(&world, Some(obj), Some(Overlap::Set(2))).1);
    assert!(!inspect_unit(&world, Some(obj), Some(Overlap::Set(-1))).1);
    let bookkeeping = unit_info(&world, Some(obj));
    assert_eq!(utility.player_id, 2);
    assert_eq!(utility.complex, Some(cx));
    assert_eq!(utility.location[0], 5.5);
    assert_eq!(utility.stats_attack, 45.0);
    assert_eq!(bookkeeping.container, Some(obj));
    assert!(!bookkeeping.first_part);
    assert!(bookkeeping.built && bookkeeping.wall);
    assert_eq!(bookkeeping.population, 4);

    world.units_mut().remove(complex);
    assert_eq!(unit_record(&world, Some(obj)).complex, None);
    assert!(!unit_info(&world, Some(obj)).built);
    assert_eq!(unit_record(&crate::World::new(), Some(obj)).obj, None);
    assert_eq!(utility.complex, Some(cx));
}

#[test]
fn ship_clearance_distinguishes_missing_center_and_missing_corner() {
    use crate::units::uu_place::naval_occupied;
    let mut visits = Vec::new();
    assert!(!naval_occupied([8, 8], 2, |x, y| {
        visits.push((x, y));
        if x == 4 && y == 4 {
            -1
        } else {
            0
        }
    }));
    assert_eq!(visits, [(4, 4), (3, 3), (5, 3), (5, 5), (3, 5)]);
    assert!(naval_occupied([8, 8], 2, |x, y| if x == 3 && y == 3 { -1 } else { 0 }));
    assert!(!naval_occupied([0, 0], 4, |x, y| {
        assert_eq!((x, y), (0, 0));
        0
    }));
}

#[test]
fn free_farm_resolves_tile_link_and_worker_count_in_one_arena() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(4);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = known::unit::B_FARM;
    world.unit_classes_mut().insert(id, class);
    let mut farm = Box::new(crate::world::Unit::new(true));
    farm.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    farm.unit.unit_class = Some(id);
    farm.unit.hit_points = 5;
    farm.complex.is_built = true;
    let (key, f) = world.units_mut().insert(farm, true);
    let mut piece = Box::new(crate::world::Unit::new(false));
    piece.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    piece.rts.tile_node = Some(key);
    piece.unit.complex_unit = Some(key);
    let (_, u) = world.units_mut().insert(piece, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    assert_eq!(UnitStep::new(&mut world, u, false).farm_candidate(None, true), Some(f));
    let mut worker = Box::new(crate::world::Unit::new(true));
    worker.complex.gathered_resource = Some(key);
    let (_, h) = world.units_mut().insert(worker, true);
    world.units_mut().set_gathering(h, true);
    assert_eq!(UnitStep::new(&mut world, u, false).farm_candidate(None, true), None);
    assert_eq!(UnitStep::new(&mut world, u, false).farm_candidate(None, false), Some(f));
    world.units_mut().remove(key);
    assert_eq!(UnitStep::new(&mut world, u, false).farm_candidate(None, false), None);
}

#[test]
fn headerless_wall_reads_the_diagonal_slope_from_the_installed_mesh() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 32;
    map.terrain.create_flat_mesh(16, 16);
    map.reserve_tiles(3);
    map.reset_grid(32 * 32);
    for x in 15..=17 {
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(x, x, Some(slot));
    }
    map.terrain.set_z(16, 16, 1.);
    map.terrain.set_z(16, 17, 1.);
    let handle = Some(world.install_map(map));
    let tiles = [[15, 15], [16, 16], [17, 17]];
    assert_eq!(crate::units::uu_cases::View(&world).map_handle(), None);
    world.set_standalone_rate(2, 1.);
    let mut reader = crate::units::uu_cases::View(&world);
    let map = reader.map_handle();
    assert_eq!(map, handle);
    assert_eq!(reader.wall_corners(map, [16, 16]), 2);
    assert_eq!(reader.mesh_elevation(None, [16, 16]), 1.);
    assert_eq!(wall_pieces_in(&mut reader, map, &tiles), [0, 12, 0]);
    let mesh = &mut world.map_mut().unwrap().terrain;
    mesh.set_z(16, 16, 0.);
    mesh.set_z(17, 17, 1.);
    assert_eq!(pick_wall_pieces_in(&world, map, &tiles), [0, 10, 0]);
}

#[test]
fn placement_walk_retains_stale_slots_and_distinguishes_installed_from_published_maps() {
    use crate::world::{Map, Unit};
    let mut w = crate::World::new();
    let mut live = Box::new(Unit::new(false));
    live.rts.unit_id = 92;
    let (_, first) = w.units_mut().insert(live, false);
    let mut duplicate = Box::new(Unit::new(false));
    duplicate.rts.unit_id = 92;
    let (_, second) = w.units_mut().insert(duplicate, false);
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (slot, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(4, 5, Some(slot));
    let tile = map.tile_mut(4, 5).unwrap();
    // Two handles that no unit has: each keeps its place, and is read as no unit.
    for unit in [first, UnitHandle::fixture(0x77), UnitHandle::fixture(usize::MAX), second] {
        tile.add_unit_raw(unit);
    }
    let map = Some(w.install_map(map));
    assert_eq!(crate::units::uu_cases::View(&w).map_handle(), None);
    assert_eq!(crate::units::uu_cases::View(&w).occupants(map, [4, 5]), [Some(second), None, None, Some(first)]);
    assert!(crate::units::uu_cases::View(&w).occupants(map, [-1, 5]).is_empty());
    let mut units = vec![second, first];
    sort_unique_by_id_descending(&mut crate::units::uu_cases::View(&w), &mut units);
    assert_eq!(units, [second]);
    w.install_map(Box::new(Map::new(2.0)));
    assert!(crate::units::uu_cases::View(&w).occupants(map, [4, 5]).is_empty());
}

#[test]
fn a_plain_piece_only_inherits_foundation_through_its_link() {
    let mut world = crate::World::new();
    let mut building = Box::new(crate::world::Unit::new(true));
    building.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    building.complex.is_foundation = true;
    let (key, building) = world.units_mut().insert(building, true);
    let mut piece = Box::new(crate::world::Unit::new(false));
    piece.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    piece.unit.complex_unit = Some(key);
    let (_, piece) = world.units_mut().insert(piece, false);
    let linked = unit_record(&world, Some(piece));
    assert!(linked.foundation);
    assert!(!linked.own_foundation);
    assert!(unit_record(&world, Some(building)).own_foundation);
}

#[test]
fn resource_ring_keeps_the_prefix_and_checks_foundations_after_passability() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(12, 12);
    let resource = m.add(4, 4, ClassId::new(80), 1, |c| c.tile_size = 2);
    m.add(2, 2, ClassId::new(81), 1, |c| c.category = EEUnitCategory::kUnitCategoryLandCitizen);
    m.add(2, 7, ClassId::new(82), 1, |_| {});
    m.units[2].passable = true;
    m.units[2].foundation = true;
    let record = UuView(m.unit(Some(resource), sim_world));
    let mut spots = vec![[100, 100]];
    let before = m.reads;
    resource_spots(&mut m, record, MAP, &mut spots);
    assert_eq!(&spots[..2], &[[100, 100], [2, 2]]);
    assert!(!spots.contains(&[2, 7]));
    m.units[2].foundation = false;
    spots.clear();
    resource_spots(&mut m, record, MAP, &mut spots);
    assert!(spots.contains(&[2, 7]));
    assert_eq!(m.reads, before);
}

#[test]
fn gate_links_append_and_airport_facing_replaces_in_one_read_each() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::with_tiles(16, 16);
    let first = m.add(3, 3, ClassId::new(80), 1, |c| c.category = EEUnitCategory::kUnitCategoryGate);
    let second = m.add(4, 3, ClassId::new(80), 1, |c| c.category = EEUnitCategory::kUnitCategoryGate);
    m.parts = vec![first, second];
    let mut out = vec![[0, 0]];
    footprint_tiles(&mut m, Some(second), &mut out, sim_world);
    assert_eq!(out, [[0, 0], [3, 3], [4, 3]]);
    assert_eq!(m.reads, 1);

    let airport = m.add(6, 7, known::unit::B_AIRPORT, 1, |_| {});
    footprint_tiles(&mut m, Some(airport), &mut out, sim_world);
    assert_eq!(out, [[6, 7], [6, 8], [6, 9], [6, 10]]);
    assert_eq!(m.reads, 2);
}

#[test]
fn nearby_candidates_resume_after_a_blocked_line_on_fresh_terrain() {
    let sim_world = &mut crate::World::new();
    let mut map = Mock::with_tiles(8, 8);
    let unit = map.add(1, 1, ClassId::new(50), 1, |_| {});
    let container = map.add(2, 2, ClassId::new(51), 1, |_| {});
    map.block_once = Some((4, 4));
    let mut out = [0., 0., 7.];
    let tiles = [[0, 3], [3, 3], [4, 4], [5, 5]];
    assert!(pick_tile_near(&mut map, &tiles, Some(unit), Some(container), false, &mut out, sim_world));
    assert_eq!(out, [5.25, 5.25, 7.]);
    assert_eq!(map.scans, 2);
    assert_eq!(map.reads, 1, "only the initial actor pair precedes the scans");
}

#[test]
fn nearby_candidates_check_the_line_from_each_tile_to_the_container() {
    let world = crate::World::new();
    let mut map = Mock::with_tiles(10, 10);
    let unit = map.add(1, 1, ClassId::new(50), 1, |_| {});
    let container = map.add(2, 3, ClassId::new(51), 1, |_| {});
    map.block_once = Some((8, 7));
    let mut out = [0.0; 3];
    let candidates = [[4, 5], [6, 7]];
    assert!(pick_tile_near(&mut map, &candidates, Some(unit), Some(container), false, &mut out, &world));
    assert_eq!(map.line_checks, [([4, 5], [2, 3]), ([6, 7], [2, 3])]);
    map.line_checks.clear();
    assert!(pick_tile_near(&mut map, &candidates, Some(unit), Some(container), true, &mut out, &world));
    assert!(map.line_checks.is_empty());
}

#[test]
fn firing_ring_joins_the_rings_and_sorts_by_distance() {
    let tiles = combine_rings([10., 10., 0.], vec![[20, 20], [11, 10]], vec![[30, 30], [10, 12]]);
    assert_eq!(tiles, [[11, 10], [10, 12], [20, 20], [30, 30]]);
    let tied = combine_rings([10., 10., 0.], vec![[9, 10]], vec![[10, 11]]);
    assert_eq!(tied, [[10, 11], [9, 10]]);
}

#[test]
fn routing_ship_keeps_the_last_bend_before_its_start_tile() {
    let mut m = Mock::with_tiles(32, 32);
    let ship = m.add(1, 1, ClassId::new(93), 1, |c| c.domains = Domains::SEA);
    // Routes are stored destination first. Dropping point five cuts the corner.
    let mut path: Vec<_> = (0..6).map(|i| [2.5 + i as f32, 2.5, 0.]).collect();
    path.push([7.5, 3.5, 0.]);
    assert!(crate::units::uu_place::naval_path(&mut m, Some(ship), &path).contains(&5));
}

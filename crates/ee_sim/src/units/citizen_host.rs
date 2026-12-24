//! Citizen searches over borrowed map and goal records. Only callbacks and
//! noted utility calls have access to the simulation owner.

#![cfg(not(test))]

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{GoalId, PlayerHandle, UnitHandle};
use crate::units::citizen::{CitizenRecords, CzTile, EeUnitsCzUnit, StorageRecords};
use std::ops::Deref;

use crate::units::{unit_geom, uu_direct};

/// A unit's tile (`tile_x`, `tile_y`, 32-bit longs)
fn tile_of(world: &crate::World, u: UnitHandle) -> (i32, i32) {
    let (x, y) = unit_geom::geometry_in(world, u, |_, v| Some(v.tile_xy())).expect("a live unit");
    (x as i32, y as i32)
}

pub(super) struct Arena<W>(pub(super) W);
impl<W: Deref<Target = crate::World>> Arena<W> {
    fn tile_record(&self, handle: crate::ids::TileHandle) -> Option<&crate::world::Tile> {
        let map = self.0.map_for_tile(handle)?;
        map.tile_by_array_index(map.array_index_of_handle(handle)? as usize)
    }
}

impl<W: Deref<Target = crate::World>> CitizenRecords for Arena<W> {
    fn can_gather(&mut self, u: UnitHandle, target: UnitHandle, [x, y]: CzTile) -> bool {
        crate::units::eu_body::gather_class_in(
            &self.0,
            (Some(u), Some(target)),
            (i64::from(x), i64::from(y)),
            (false, false),
        )
        .is_some()
    }
    fn side_tiles(&mut self, x: i32, y: i32, size: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::square_ring(self.0.deref(), x, y, size, size, true);
    }
    fn ring_corners(&mut self, corners: i32, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::corners_in(&self.0, corners, [x, y], [width, height], false);
    }
    fn square_ring(&mut self, x: i32, y: i32, width: i32, height: i32, tiles: &mut Vec<CzTile>) {
        *tiles = uu_direct::square_ring(self.0.deref(), x, y, width, height, false);
    }
    fn unit(&mut self, u: UnitHandle) -> EeUnitsCzUnit {
        unit_geom::geometry_in(&self.0, u, |w, v| Some(cz_unit_fields(w, v))).unwrap_or_default()
    }
    fn map_size(&mut self) -> (u32, u32) {
        // `gMapWidth`, `gMapHeight` (units round 20: the C++ cases of the continent manager went)
        let map = crate::astar::world_view::search_map_in(&self.0);
        map.dimensions.expect("the continent manager is registered")
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<crate::ids::TileHandle> {
        self.0.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))).and_then(crate::world::Tile::key)
    }
    fn tile_units(&mut self, tile: crate::ids::TileHandle) -> Vec<UnitHandle> {
        self.tile_record(tile).map(crate::world::Tile::unit_snapshot).unwrap_or_default()
    }
    fn tile_terrain(&mut self, tile: crate::ids::TileHandle) -> TerrainType {
        self.tile_record(tile).map(|v| v.terrain_type()).unwrap_or_default()
    }
    fn tile_height(&mut self, tile: crate::ids::TileHandle) -> f32 {
        self.tile_record(tile).map(|v| v.height()).unwrap_or(0.0)
    }
    fn distance_2d(&mut self, u: UnitHandle, x: f32, y: f32) -> f32 {
        // the unit's complex unit's DistanceSquared2D
        unit_geom::geometry_in(&self.0, u, |world, v| {
            let l = v.complex_unit_in(world).expect("a complex unit").location();
            Some(unit_geom::distance_squared_2d([l[0], l[1]], [x, y]))
        })
        .expect("a live unit")
    }
    fn tile_distance(&mut self, u: UnitHandle, center: UnitHandle) -> f32 {
        // GetTileDistanceSquared: the tiles' long differences, y first, squared and summed, then a float
        let (a, b) = (tile_of(&self.0, u), tile_of(&self.0, center));
        let dy = a.1.wrapping_sub(b.1);
        let dx = a.0.wrapping_sub(b.0);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
    }
    fn path_area(&mut self, x: i32, y: i32) -> u16 {
        crate::units::group_obj::GroupRecords::path_area_at(self.0.deref(), i64::from(x), i64::from(y))
    }
    fn gather_units(&mut self, goal: Option<GoalId>) -> (Option<UnitHandle>, Option<UnitHandle>) {
        crate::units::gather::gather_units_in(&self.0, goal)
    }
    fn active_resource(&mut self, goal: Option<GoalId>) -> Option<UnitHandle> {
        crate::units::gather::active_resource_in(&self.0, goal)
    }
    fn wall_type(&mut self, goal: Option<GoalId>) -> Option<u32> {
        let world = self.0.deref();
        let (kind, class) = crate::units::build::target_type_and_class_in(world, goal);
        crate::units::host_fwd::class_fields_in(world, class)
            .expect("a build target's class")
            .is_wall
            .then_some(kind as u32)
    }
    fn can_take(&mut self, storage: Option<UnitHandle>, resource_type: ResourceType) -> bool {
        // `storage->CanTake(u, type)` (ee/EEUnit.h): a storage of any resource, or of this one
        let held = crate::units::rec::unit_in(&self.0, storage).map_or(ResourceType::NONE, |u| u.unit.resource_type);
        held == ResourceType::ANY || held == resource_type
    }
    fn distance_to_unit(&mut self, a: UnitHandle, b: UnitHandle) -> f32 {
        unit_geom::distance_squared_to_unit_of_in(&self.0, a, b)
    }
    fn distance_to(&mut self, a: UnitHandle, b: UnitHandle) -> f32 {
        unit_geom::complex_distance_in(&self.0, a, b).expect("live units")
    }
    fn player_units(&mut self, player: Option<PlayerHandle>) -> Vec<UnitHandle> {
        crate::units::player_units::Roster::Player(player).handles_in(&self.0, false)
    }
}
impl StorageRecords for Arena<&mut crate::World> {
    fn empty_load(&mut self, u: UnitHandle, resource_type: ResourceType) {
        super::uc_body::UnitEdit::EmptyLoad(resource_type).apply_in(self.0, u);
    }
}
/// The citizen bodies' reads of a unit (`EE_UNITS_CZ_UNIT`, once a C++ fill) over the views: the unit's, its
/// complex unit's (`complex_unit`) and its class's.
// (`c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there)
#[allow(clippy::unnecessary_cast)]
fn cz_unit_fields(world: &crate::World, u: &crate::world::UnitView) -> EeUnitsCzUnit {
    let class = u.class_in(world);
    let x = u.complex_unit_in(world);
    let (tx, ty) = u.tile_xy();
    let mut o = EeUnitsCzUnit {
        obj: Some(u.key()),
        complex: x.as_ref().map(|x| x.key()),
        player: u.player_in(world).map(|p| p.key()),
        goal_state: x.and_then(|x| x.goal_id()),
        goal_kind: x.and_then(|x| x.goal_in(world)).map_or(-1, |g| i32::from(g.0)),
        tile_x: tx as i32,
        tile_y: ty as i32,
        hit_points: u.hit_points() as i32,
        resource_type: u.resource_type(),
        on_map: u8::from(u.has_tile_node()),
        disabled: u8::from(x.is_some_and(|x| x.complex_fields().is_disabled)),
        built: u8::from(x.is_some_and(|x| x.is_built())),
        foundation: u8::from(x.is_some_and(|x| x.complex_fields().is_foundation)),
        ..EeUnitsCzUnit::default()
    };
    if let Some(c) = class {
        o.category = c.category();
        o.unit_type = c.unit_type().raw() as u32;
        o.set_roles = c.unit_class().fields.set_roles;
        o.family = c.family() as u32;
        o.tile_size = c.tile_size() as i32;
        o.drop_site = u8::from(crate::units::rust_goal::class_drop_site(&c));
    }
    o
}

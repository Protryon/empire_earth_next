//! Transport, flight and building queries against live simulation records.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::units::cls_air::{self as air, AirHost, ConditionHost, FlightHost};
use crate::units::cls_building::{self as bld, BuildingHost};
use crate::units::cls_transport::{self as tr, Cls, TrHost};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::uu::{EeUnitsUuUnit, UuHost};
use crate::units::uu_host::Game;
use crate::units::uu_tiles::Tile;

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::unit_queries::UnitQueries;
use crate::units::{goal_obj, rec, waypoints};
use crate::world::UnitView;

fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

pub(super) fn current_goal(unit: u64) -> u64 {
    rec::with_unit(unit, |u| u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw)).unwrap_or_default()
}
pub(super) fn has_location(goal: u64) -> bool {
    let kind = goal_obj::goal_kind_at(goal as usize);
    goal != 0 && (kind == K::kGoalLocation as u8 || kind == K::kGoalHealUnit as u8)
}
pub(super) fn air_control(unit: u64) -> Option<crate::ids::AtcId> {
    rec::with_unit_and_class(unit, |world, u, class| {
        let index = usize::try_from(i64::from(class?.fields.mAirTrafficType) - 1).ok()?;
        world.player(u.rts.mPlayer?)?.objects.mAirTraffic.get(index).copied().flatten()
    })
    .flatten()
}
pub(super) fn set_flight_goal(unit: u64, point: Ge3DPoint, keep_exploration: bool) {
    let goal = crate::units::goal_calls::ee_units_goal_new_location(
        false, point.x, point.y, point.z, true, false, 0., false, 0,
    );
    let keep = keep_exploration && {
        let state = current_goal(unit);
        state != 0 && i64::from(goal_obj::goal_kind_at(state as usize)) == GOAL_EXPLORE
    };
    if !keep {
        crate::units::cu_misc::clear_goal_queue(&mut crate::units::cu_body::game::Game::default(), unit, 0);
    }
    crate::units::goals::ee_units_unit_set_goal(unit, goal, keep, 0);
}

const GOAL_LOCATION: i64 = 1;
const GOAL_ATTACK_UNIT: i64 = 2;
const GOAL_ATTACK_GROUND: i64 = 3;
const GOAL_PATROL: i64 = 9;
const GOAL_EXPLORE: i64 = 10;

/// The game's world for the class bodies.
pub struct ClsGame(pub Game);

/// The naval building's `HasSunk` (the dock): the trigger's sunk test ([`cond::sunk`]) over the same statements.
pub(crate) fn has_sunk(unit: u64) -> bool {
    cond::sunk(&mut ClsGame(Game), unit)
}

impl TrHost for ClsGame {
    fn unit(&mut self, obj: u64) -> tr::TrUnit {
        crate::units::host_fwd::with_unit_and_class(obj, |world, u, cls| tr::TrUnit {
            uu: crate::units::uu::unit_record(world, obj),
            tile: [u.rts.mTileX, u.rts.mTileY],
            class: cls.map(|c| c.fields).unwrap_or_default(),
            cx: u.complex.clone(),
        })
        .unwrap_or_default()
    }
    fn class(&mut self, class: u64) -> EeUnitsUnitClassFields {
        class_fields(class)
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        let map = self.0.map();
        self.0.map_tile(map, x, y)
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        self.0.tile_terrain(tile)
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        self.0.is_edge_tile(x, y)
    }
    fn tile_visible_to(&mut self, tile: u64, player: u64) -> bool {
        self.0.tile_visible_to(tile, player)
    }
    fn tile_location(&mut self, x: i32, y: i32) -> Ge3DPoint {
        point(rec::MapSource::Active(0).read(|m| m.tile_location(x, y)).flatten().unwrap_or_default())
    }
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.0.continent_id(x, y)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        self.0.continent_at(x, y)
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        self.0.continent_number(continent)
    }
    fn continent_category(&mut self, continent: u64) -> u8 {
        self.0.continent_category(continent)
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        self.0.continent_by_id(id)
    }
    fn continent_of(&mut self, x: i32, y: i32, kind: i32) -> u16 {
        self.0.continent_of(x, y, kind)
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        self.0.continent_link(row, column)
    }
    fn next_to_area(&mut self, x: i32, y: i32, id: u16) -> bool {
        crate::astar::world_view::cm().is_some_and(|r| crate::astar::cm_queries::is_next_to_area(r, x, y, id))
    }
    fn adjacent_ids(&mut self, id: u16) -> Vec<u16> {
        crate::astar::world_view::cm().map(|r| crate::astar::cm_queries::adjacent_ids(r, id, false)).unwrap_or_default()
    }
    fn shore_in_region(&mut self, continent: u64, id: u16, kind: i32) -> Vec<Tile> {
        crate::astar::area_shore::ee_astar_continent_shore_in_regions(continent, &[id], kind)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn shore_next_to(&mut self, continent: u64, id: u16) -> Vec<Tile> {
        crate::astar::area_shore::ee_astar_continent_shore_next_to(continent, id)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn blocked(&mut self, player: u64, unit_type: u32, tile: u64) -> bool {
        // EEGetBlockingUnits' answer (ee_units_uu_tile_units_standing's, its note included)
        crate::units::uu_ffi::tile_units_standing(player, unit_type as i32, tile, false, 2).0
    }
    fn line_blocked(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        self.0.line_blocked(x1, y1, x2, y2)
    }
    fn tile_line(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        self.0.tile_line(from[0], from[1], to[0], to[1], true, false)
    }
    fn tiles_in_radius(&mut self, at: Tile) -> Vec<Tile> {
        let mut tiles = Vec::new();
        crate::units::uu_ffi::tiles_in_radius(at[0], at[1], 2, true, &mut tiles);
        tiles
    }
    fn line_tiles(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        // `U2DPoint(from).GetLineTiles(U2DPoint(to), 1.0f, list)` (ee_base u2d.rs)
        let (from, to) = ([from[0] as i32, from[1] as i32], [to[0] as i32, to[1] as i32]);
        ee_base::math::u2d::line_tiles(from, to, 1.0).iter().map(|t| [t[0] as i32, t[1] as i32]).collect()
    }
    fn path_length(&mut self, unit: u64, tile: &mut Tile, walls: bool) -> f32 {
        // EEGetPathLengthTo(unit, tile, 0x10, walls) (its note included)
        let mut at = [tile[0], tile[1]];
        let length = crate::units::uu_ffi::path_length_to(unit, &mut at, 0x10, walls);
        *tile = [at[0], at[1]];
        length
    }
    fn set_location(&mut self, unit: u64, point: Ge3DPoint) {
        crate::units::u12a_small::game::cu_set_location(unit, point.x, point.y, point.z, false);
    }
    fn surrounding_tiles(&mut self, unit: u64) -> Vec<Tile> {
        // `unit->mUnitClass->GetSurroundingTiles(unit, tiles, 0, false)` (units round 21: was the host's)
        let class = crate::units::rec::unit_class_handle(unit);
        crate::units::uu_host::surrounding_tiles_of(class, unit, 0)
    }
    fn load_goal_tile(&mut self, unit: u64) -> Option<Tile> {
        let goal = current_goal(unit);
        if goal == 0 || goal_obj::goal_kind_at(goal as usize) != K::kGoalLoadTransport as u8 {
            return None;
        }
        let [x, y] = crate::units::load::load_unit_tile(goal);
        Some([x as i32, y as i32])
    }
    fn cargo(&mut self, unit: u64, index: i32) -> u64 {
        UnitQueries { unit, class: 0 }
            .inspect_link(|w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some(w.units().handle_of_opt(*u.complex.mCargo.get(usize::try_from(index).ok()?)?))
            })
            .unwrap_or_default()
    }
    fn container(&mut self, unit: u64) -> u64 {
        UnitQueries { unit, class: 0 }
            .inspect_link(|w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some(w.units().handle_of_opt(u.complex.mContainer))
            })
            .unwrap_or_default()
    }
    fn waypoints(&mut self, unit: u64) -> i32 {
        waypoints::with_list(unit, |l| l.len()).unwrap_or(0) as i32
    }
    fn next_waypoint(&mut self, unit: u64) -> Ge3DPoint {
        self.next_flight_point(unit).unwrap_or_default()
    }
    fn queue_goals(&mut self, unit: u64, index: i32) -> i32 {
        crate::units::goals::queue_len(unit, index as u32 as usize).unwrap_or(0) as i32
    }
    fn goal_kind(&mut self, unit: u64) -> i32 {
        self.0.goal_kind(unit)
    }
}

impl AirHost for ClsGame {
    fn plain(&mut self, obj: u64) -> air::Plain {
        crate::units::host_fwd::with_unit_and_class(obj, |w, u, cls| {
            let mut p = air::Plain {
                tile: crate::units::rec::tile_handle_in(w, u.rts.mTile),
                velocity: u.complex.mVelocity,
                arrived: u.complex.mHasArrived,
                ammunition: u.complex.mAmmunition as u32,
                flight_time: u.complex.mFlightTime,
                clearance: u.complex.mIsClearanceGranted,
                hit_points: u.unit.mHitPoints,
                ..Default::default()
            };
            if let Some(c) = cls {
                p.domains = c.fields.mDomains;
                p.traffic = c.fields.mAirTrafficType as i32;
                p.category = c.fields.mCategory;
            }
            p
        })
        .unwrap_or_default()
    }
    fn physics_order(&mut self, unit: u64) -> u32 {
        crate::units::rec::with_unit(unit, |u| u.complex.mCurrentPhysicsOrder).unwrap_or(0)
    }
    fn unit_type(&mut self, unit: u64) -> u32 {
        crate::units::host_fwd::with_unit_and_class(unit, |_, _, cls| cls.map(|c| c.fields.mUnitType))
            .flatten()
            .unwrap_or(0)
    }
    fn location(&mut self, unit: u64) -> GeTransformation {
        self.0.location(unit)
    }
    fn turn_speeds(&mut self, unit: u64) -> (f32, f32) {
        UnitQueries { unit, class: 0 }
            .inspect_link(|w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some({
                    let s = &w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?.fields;
                    (s.mMaxVelocity, s.mMaxAngularVelocity)
                })
            })
            .unwrap_or_default()
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        let map = self.0.map();
        self.0.map_tile(map, x, y)
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        self.0.tile_height(tile)
    }
    fn mesh_z(&mut self, x: i32, y: i32) -> f32 {
        let map = self.0.map();
        self.0.mesh_z(map, x, y)
    }
    fn tile_line(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        self.0.tile_line(from[0], from[1], to[0], to[1], true, false)
    }
    fn tiles_near_point(&mut self, point: Ge3DPoint, distance: f32) -> Vec<Tile> {
        let mut tiles = Vec::new();
        crate::units::uu_ffi::tiles_near_point([point.x, point.y, point.z], distance, &mut tiles);
        tiles
    }
}

impl FlightHost for ClsGame {
    fn home_base(&mut self, unit: u64) -> u64 {
        UnitQueries { unit, class: 0 }
            .inspect_link(|w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some(w.units().handle_of_opt(u.complex.mHomeBase))
            })
            .unwrap_or_default()
    }
    fn waypoints(&mut self, unit: u64) -> i32 {
        waypoints::with_list(unit, |l| l.len()).unwrap_or(0) as i32
    }
    fn next_waypoint(&mut self, unit: u64) -> Ge3DPoint {
        self.next_flight_point(unit).unwrap_or_default()
    }
    fn flight_target(&mut self, unit: u64) -> Option<Ge3DPoint> {
        let goal = current_goal(unit);
        if goal == 0 {
            return None;
        }
        match i64::from(goal_obj::goal_kind_at(goal as usize)) {
            GOAL_LOCATION | GOAL_ATTACK_GROUND => {
                Some(crate::combat::goal_objects::ee_combat_ground_target_point(goal))
            }
            GOAL_ATTACK_UNIT => {
                let other = crate::combat::goal_attack::attack_of(goal).target;
                if other == 0 {
                    return None;
                }
                // Simple targets use the tile centre. Complex targets use their model location.
                let at = UnitQueries { unit: other, class: 0 }
                    .inspect_link(|world, unit| {
                        let unit = unit?;
                        if let Some(complex) = unit.unit.mComplexUnit.and_then(|id| UnitView::from_world_id(world, id))
                        {
                            return Some(complex.location_in(world));
                        }
                        let tile = world.map()?.tile_at_pos(unit.rts.mTile?)?;
                        Some([unit.rts.mTileX as f32 + 0.5, unit.rts.mTileY as f32 + 0.5, tile.height()])
                    })
                    .unwrap_or_default();
                Some(point(at))
            }
            GOAL_PATROL => {
                let target = goal_obj::invoke(goal, crate::units::rust_goal::GoalAction::PatrolTarget, (0, 0)) as u64;
                Some(point(
                    rec::with_world_unit(target, |w, _| {
                        UnitView::from_world_handle(w, target).map(|u| u.location_in(w))
                    })
                    .flatten()
                    .unwrap_or_default(),
                ))
            }
            GOAL_EXPLORE => {
                let mut p = [0.; 3];
                crate::units::goal_calls::ee_units_goal_explore_center(
                    crate::units::rust_goal::GoalAction::ExploreTile,
                    goal,
                    &mut p,
                );
                Some(point(p))
            }
            _ => None,
        }
    }
    fn drop_path(&mut self, unit: u64) {
        waypoints::drop_path_safe(unit);
    }
    fn add_waypoint(&mut self, _class: u64, unit: u64, point: Ge3DPoint, snap: bool) {
        crate::units::cls_move_host::ee_units_mv_add_waypoint_at(unit, point.x, point.y, point.z, u8::from(snap));
    }
    fn path_toward(&mut self, _class: u64, unit: u64, from: Ge3DPoint, to: Ge3DPoint, snap: bool) {
        // PathToward's one call
        crate::units::cls_move_host::ee_units_mv_path_toward(
            unit,
            from.x,
            from.y,
            from.z,
            to.x,
            to.y,
            to.z,
            u8::from(snap),
        );
    }
    fn fly_to_goal(&mut self, class: u64, point: Ge3DPoint, unit: u64) {
        #[cfg(not(test))]
        crate::units::uca_air::fly_to_goal(
            &mut crate::units::uc_body::game::Game::default(),
            class,
            unit,
            [point.x, point.y, point.z],
        );
        #[cfg(test)]
        let _ = (class, unit, point);
    }
    fn runway_goal(&mut self, unit: u64, point: Ge3DPoint) {
        set_flight_goal(unit, point, true);
    }
}

impl BuildingHost for ClsGame {
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        self.0.unit(obj)
    }
    fn gate_unit_info(&mut self, obj: u64) -> (i32, u8, u32, f32) {
        crate::units::host_fwd::with_unit_and_class(obj, |_, u, cls| {
            let c = cls?;
            Some((u.unit.mHitPoints, c.fields.mDomains, c.fields.mUnitType, c.fields.mInnerCollisionSphere))
        })
        .flatten()
        .unwrap_or((0, 0, 0, 0.0))
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        let map = self.0.map();
        self.0.map_tile(map, x, y)
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        self.0.tile_terrain(tile)
    }
    fn raised_corners(&mut self, x: i32, y: i32) -> i32 {
        let map = self.0.map();
        self.0.raised_corners(map, x, y)
    }
    fn mesh_z(&mut self, x: i32, y: i32) -> f32 {
        let map = self.0.map();
        self.0.mesh_z(map, x, y)
    }
    fn is_space_map(&mut self) -> bool {
        crate::units::host_fwd::is_space_map() != 0
    }
    fn map_size(&mut self) -> i32 {
        rec::MapSource::Active(0).read(|m| m.rts.mSize as i32).unwrap_or(0)
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        self.0.continent_at(x, y)
    }
    fn hull_center(&mut self, continent: u64) -> Tile {
        let hc = crate::astar::objects::with_area(continent, |ar, _| ar.hull_center).unwrap_or_default();
        [hc.x as i32, hc.y as i32]
    }
    fn position(&mut self, unit: u64) -> [f32; 3] {
        self.0.position(unit)
    }
    fn units_near(&mut self, point: [f32; 3], radius: f32) -> Vec<u64> {
        // EEGetUnitsNear (ee_units_uu_units_near's units)
        crate::units::uu_ffi::units_near(point, radius)
    }
    fn unit_set_contains(&mut self, unit_type: u32, set: i32) -> bool {
        self.0.unit_set_contains(unit_type, set)
    }
    fn enemy(&mut self, player: u64, other_id: i32) -> bool {
        self.0.enemy(player, other_id)
    }
    fn part(&mut self, complex: u64, next: bool) -> u64 {
        self.0.part(complex, next)
    }
}

impl ConditionHost for ClsGame {
    fn command_type(&mut self, unit: u64) -> i32 {
        rec::with_world_unit(unit, |w, _| {
            let u = UnitView::from_world_handle(w, unit)?;
            if !u.is_complex() {
                return None;
            }
            Some(u.command_type() as i32)
        })
        .flatten()
        .unwrap_or_default()
    }
    fn next_flight_point(&mut self, unit: u64) -> Option<Ge3DPoint> {
        waypoints::with_list(unit, |l| l.front().map(|w| point(w.location))).flatten()
    }
    fn position(&mut self, unit: u64) -> Ge3DPoint {
        let p = self.0.position(unit);
        Ge3DPoint { x: p[0], y: p[1], z: p[2] }
    }
    fn ground_height(&mut self, point: Ge3DPoint) -> f32 {
        #[cfg(not(test))]
        return crate::units::uca_air::ground_height(
            &mut crate::units::uc_body::game::Game::default(),
            0,
            [point.x, point.y, point.z],
        );
        #[cfg(test)]
        point.x
    }
    fn bomb_on_target(&mut self, class: u64, unit: u64) -> bool {
        crate::units::ucn_noted::ee_units_ucn_bomb_on_target(class, unit)
    }
    fn away_from_goal(&mut self, class: u64, unit: u64) -> bool {
        crate::units::ucn_noted::ee_units_ucn_away_from_goal(class, unit)
    }
    fn projectile_category(&mut self, class: u64) -> i32 {
        crate::world::game_hooks::with_world(|w| air::projectile_category_in(w, class).unwrap_or(0) as i32)
    }
    fn attack_target_alive(&mut self, unit: u64) -> bool {
        UnitQueries { unit, class: 0 }.inspect_link(|w, u| {
            let Some(goal) = u.and_then(|u| u.complex.mGoalState).and_then(|id| w.goals().get(id)) else {
                return false;
            };
            if goal.kind != K::kGoalAttackUnit as u8 {
                return false;
            }
            let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return false };
            w.units().get_by_handle(attack.target).is_some_and(|u| u.unit.mHitPoints > 0)
        })
    }
    fn goal_has_location(&mut self, unit: u64) -> bool {
        UnitQueries { unit, class: 0 }.inspect_link(|w, u| {
            u.and_then(|u| u.complex.mGoalState)
                .and_then(|id| w.goals().get(id))
                .is_some_and(|g| g.kind == K::kGoalLocation as u8 || g.kind == K::kGoalHealUnit as u8)
        })
    }
    fn request_queued(&mut self, unit: u64) -> bool {
        // the unit in its air traffic control's landing or take-off queue
        let Some(control) = air_control(unit) else {
            return false;
        };
        let plane = unit as usize as *mut c_void;
        crate::units::atc::host_queue_position(control, plane, 1) >= 0
            || crate::units::atc::host_queue_position(control, plane, 0) >= 0
    }
}

/// The game host and a class object's record.
fn game(class: u64) -> (ClsGame, Cls) {
    let mut h = ClsGame(Game);
    let fields = TrHost::class(&mut h, class);
    (h, Cls(fields))
}

/// A `U2DPoint<long>`.
///
/// `EEUnitClass::CanUnloadAt`.
pub fn ee_units_tr_can_unload_at(class: u64, transport: u64, x: i32, y: i32) -> bool {
    let (mut h, cls) = game(class);
    tr::can_unload_at(&mut h, cls, transport, x, y)
}

/// `EEUnitClass::CanLoad`.
pub fn ee_units_tr_can_load(class: u64, transport: u64, unit: u64) -> bool {
    let (mut h, cls) = game(class);
    tr::can_load(&mut h, cls, transport, unit)
}

/// `EEUnitClass::CanUnloadNear` (`tiles`: the unload, first cargo and destination tiles).
pub fn ee_units_tr_can_unload_near(
    class: u64,
    transport: u64,
    cargo: u64,
    unload: [i32; 2],
    first: [i32; 2],
    destination: [i32; 2],
) -> bool {
    let (mut h, cls) = game(class);
    tr::can_unload_near(&mut h, cls, transport, cargo, unload, first, destination)
}

/// `EEUnitClass::FindRendezvousTiles`.
pub fn ee_units_tr_rendezvous_tiles(
    class: u64,
    units: &[u64],
    transport: u64,
    out_transport: &mut [i32; 2],
    out_unit: &mut [i32; 2],
) {
    let (mut h, cls) = game(class);
    tr::rendezvous_tiles(&mut h, cls, units, transport, out_transport, out_unit);
}

/// `EEUnitClass::FindUnloadTiles`.
pub fn ee_units_tr_unload_tiles(
    class: u64,
    transport: u64,
    destination: [i32; 2],
    out_unload: &mut [i32; 2],
    out_first: &mut [i32; 2],
    out_tile: &mut [i32; 2],
) {
    let (mut h, cls) = game(class);
    let mut out = [*out_unload, *out_first, *out_tile];
    if tr::unload_tiles(&mut h, cls, transport, destination, &mut out) {
        *out_unload = out[0];
        *out_first = out[1];
        *out_tile = out[2];
    }
}

/// `FilterLoadable` over Rust lists.
pub fn tr_filter_loadable_list(class: u64, units: &mut Vec<u64>, transport: u64, rejected: &mut Vec<u64>) {
    let (mut h, cls) = game(class);
    tr::filter_loadable(&mut h, cls, units, transport, rejected);
}

/// `EEUnitClass::HasArrived` of the naval transport.
pub fn ee_units_tr_naval_has_arrived(unit: u64, value: f32) -> bool {
    let mut h = ClsGame(Game);
    tr::naval_has_arrived(&mut h, unit, value)
}

fn class_fields(class: u64) -> EeUnitsUnitClassFields {
    crate::units::host_fwd::class_fields_opt(class).unwrap_or_default()
}

/// `EEUnitClass::GetHeightAt` (`class` the unit's class object).
pub fn ee_units_cls_height_at(class: u64, unit: u64, x: f32, y: f32, z: f32) -> f32 {
    let mut h = ClsGame(Game);
    let fields = class_fields(class);
    air::height_at(&mut h, &fields, unit, Ge3DPoint { x, y, z })
}

/// `EEUnitClass::GetNextFlightState`.
pub fn ee_units_cls_next_flight_state(unit: u64) -> u32 {
    air::next_flight_state(&mut ClsGame(Game), unit)
}

/// `EEUnitClass::ApproachRunway` (`class` the plane's class object).
pub fn ee_units_cls_approach_runway(class: u64, unit: u64, dx: i32, dy: i32) {
    let mut h = ClsGame(Game);
    let fields = class_fields(class);
    air::approach_runway(&mut h, class, &fields, unit, dx, dy);
}

/// `EEUnitClass::TakeOffFromRunway`.
pub fn ee_units_cls_take_off_from_runway(class: u64, unit: u64, dx: i32, dy: i32) {
    let mut h = ClsGame(Game);
    let fields = class_fields(class);
    air::take_off_from_runway(&mut h, class, &fields, unit, dx, dy);
}

/// `EEGetFacingQuarter`.
pub fn ee_units_cls_facing_quarter(x: i32, y: i32) -> i32 {
    bld::facing_quarter(&mut ClsGame(Game), x, y)
}

/// A navy yard's facing at a tile (`GetNavyYardFacing`).
pub fn ee_units_cls_navy_yard_facing(x: u32, y: u32) -> i32 {
    bld::navy_yard_facing(&mut ClsGame(Game), x, y)
}

/// `EEGetDockFacing`.
pub fn ee_units_cls_dock_facing(x: u32, y: u32) -> i32 {
    bld::dock_facing(&mut ClsGame(Game), x, y)
}

/// `EEAreTilesLevel`.
pub fn tiles_level(tiles: &[Tile]) -> bool {
    bld::tiles_level(&mut ClsGame(Game), tiles)
}

/// The gate's `AreEnemiesNear` (`passers` false) or `IsPasserNear`.
pub fn ee_units_cls_gate_near(unit: u64, passers: bool) -> bool {
    let mut h = ClsGame(Game);
    if passers {
        bld::passer_near(&mut h, unit)
    } else {
        bld::enemies_near(&mut h, unit)
    }
}

/// `EEUnitClass::HasArrived` of the landing kinds (`animal`: the air animal's).
pub fn ee_units_cls_landing_has_arrived(class: u64, unit: u64, value: f32, animal: bool) -> bool {
    let mut h = ClsGame(Game);
    let fields = class_fields(class);
    air::landing_has_arrived(&mut h, &fields, unit, value, animal)
}

// ---- the trigger answers (cls_condition.rs) over `ee_units_cls_cond_host` (EEUnitAI.cpp)
use crate::units::cls_condition::{self as cond, Answer, CombatKind, CondHost, EeUnitsCondIo};

/// The trigger host (`ee_units_cls_cond_host`, EEUnitAI.cpp) after the statements that are one Rust call
/// (uai_fwd_view.rs).
pub(crate) fn cond_host(op: i32, a: u64, b: u64, c: i64, d: i64, io: Option<&mut EeUnitsCondIo>) -> i64 {
    crate::units::uai_fwd_view::cond_fwd(op, a, b, c, d, io).unwrap_or(0)
}

/// The trigger host's plain reads of the unit `a` over the world views (the units' behaviour lane, round 2; they
/// were EEUnitAI.cpp `ee_units_cls_cond_host`'s cases): its goals, last attacker, line of sight, cargo count and
/// position; None for the C++ host's.
fn cond_view(op: i32, a: u64, b: u64, c: i64, io: &mut EeUnitsCondIo) -> Option<i64> {
    use crate::units::cls_condition::{
        EE_UNITS_COND_CARGO, EE_UNITS_COND_CRUSADER, EE_UNITS_COND_DISTANCE_TO, EE_UNITS_COND_GOAL,
        EE_UNITS_COND_INITIAL_CONTACT, EE_UNITS_COND_LAST_ATTACKER, EE_UNITS_COND_LINE_OF_SIGHT,
        EE_UNITS_COND_MINE_DEPLETED, EE_UNITS_COND_POSITION, EE_UNITS_COND_TILE,
    };
    use crate::units::cls_condition::{
        EE_UNITS_COND_GOAL_INFO, EE_UNITS_COND_LOCATION_QUEUED, EE_UNITS_COND_QUEUED_GOAL,
        EE_UNITS_COND_SECONDARY_TARGET,
    };
    /// `IsCrusader()`'s unit types (the four crusaders)
    const CRUSADER_TYPES: [u64; 4] = [0x2e6, 0x2e7, 0x2e8, 0x2e9];
    if !matches!(
        op,
        EE_UNITS_COND_GOAL
            | EE_UNITS_COND_LAST_ATTACKER
            | EE_UNITS_COND_LINE_OF_SIGHT
            | EE_UNITS_COND_CARGO
            | EE_UNITS_COND_POSITION
            | EE_UNITS_COND_DISTANCE_TO
            | EE_UNITS_COND_INITIAL_CONTACT
            | EE_UNITS_COND_TILE
            | EE_UNITS_COND_CRUSADER
            | EE_UNITS_COND_GOAL_INFO
            | EE_UNITS_COND_LOCATION_QUEUED
            | EE_UNITS_COND_QUEUED_GOAL
            | EE_UNITS_COND_SECONDARY_TARGET
            | EE_UNITS_COND_MINE_DEPLETED
    ) {
        return None;
    }
    crate::world::game_hooks::with_world(|world| {
        if op == EE_UNITS_COND_GOAL_INFO {
            return Some(cond::Goal::from_world(world, b).flags());
        }
        if matches!(op, EE_UNITS_COND_LOCATION_QUEUED | EE_UNITS_COND_QUEUED_GOAL) {
            let index = if op == EE_UNITS_COND_LOCATION_QUEUED { 0 } else { c as u32 as usize };
            let queue = world.units().get_by_handle(a).and_then(|u| u.owned_goal_queue(index));
            let found = queue.is_some_and(|q| {
                if op == EE_UNITS_COND_LOCATION_QUEUED {
                    q.goals.iter().any(|&id| cond::Goal::from_world(world, id).is_unforced_location())
                } else {
                    q.goals.first().is_some_and(|&id| id != 0)
                }
            });
            return Some(i64::from(found));
        }
        if op == EE_UNITS_COND_SECONDARY_TARGET {
            let goal =
                world.units().get_by_handle(a).and_then(|u| u.complex.mGoalState).and_then(|id| world.goals().get(id));
            let Some(goal) = goal.filter(|goal| goal.kind == crate::combat::goal_dispatch::GOAL_ATTACK_UNIT) else {
                return Some(0);
            };
            let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return Some(0) };
            return Some(i64::from(world.units().get_by_handle(attack.target).is_some_and(|u| u.unit.mHitPoints > 0)));
        }
        let u = crate::world::UnitView::from_world_handle(world, a)?;
        if !u.is_complex() {
            return None;
        }
        Some(match op {
            EE_UNITS_COND_GOAL => (if c != 0 { u.goal_handle() } else { u.active_goal_handle() }) as i64,
            EE_UNITS_COND_LAST_ATTACKER => world.units().handle_of_opt(u.complex_fields().mLastAttacker) as i64,
            EE_UNITS_COND_LINE_OF_SIGHT => {
                io.f = crate::units::unit_geom::line_of_sight(&u);
                0
            }
            EE_UNITS_COND_CARGO => u.cargo_len() as i64,
            EE_UNITS_COND_DISTANCE_TO => {
                // DistanceSquaredTo(other complex unit)
                let other = crate::world::UnitView::from_world_handle(world, b)?;
                io.f = crate::units::unit_geom::distance_squared_to(&u, &other);
                0
            }
            EE_UNITS_COND_INITIAL_CONTACT => {
                io.p = u.contact_location();
                0
            }
            EE_UNITS_COND_TILE => {
                // mTile->GetHeight() out, mTile->mTerrainType
                let tile = u.tile_in(world)?;
                io.f = tile.height();
                tile.terrain_type()
            }
            EE_UNITS_COND_CRUSADER => i64::from(CRUSADER_TYPES.contains(&u.class_in(world)?.unit_type())),
            EE_UNITS_COND_MINE_DEPLETED => {
                // mMine == NULL || !mMine->mIsValid || mMine->mResourceAmount <= 0
                let mine = u.complex_fields().mMine.and_then(|id| world.units().get(id));
                i64::from(mine.is_none_or(|m| !m.rts.mIsValid || m.unit.mResourceAmount <= 0))
            }
            _ => {
                io.p = u.location();
                0
            }
        })
    })
}

/// The trigger host's goal answers (the units' behaviour lane, round 3: the goals and their queues are Rust objects,
/// goal_obj.rs and goals.rs; they were EEUnitAI.cpp `ee_units_cls_cond_host`'s cases); None for the C++ host's.
fn cond_goal(op: i32, a: u64, b: u64, c: i64) -> Option<i64> {
    use crate::units::cls_condition::{
        EE_UNITS_COND_GOAL_CONDITION, EE_UNITS_COND_GOAL_ELAPSED, EE_UNITS_COND_GOAL_TARGET,
    };
    use crate::units::goal_obj;
    Some(match op {
        EE_UNITS_COND_GOAL_CONDITION => {
            let event = c as u32 as u64;
            i64::from(goal_obj::invoke(b, crate::units::rust_goal::GoalAction::Evaluate, (a, event)) != 0)
        }
        EE_UNITS_COND_GOAL_ELAPSED => {
            // (unsigned long)(gPhysics->mGameTime - GetStartTime()) >= (unsigned long)inMs
            let start = goal_obj::goal_start_time(b);
            let now = goal_obj::game_time();
            i64::from(now.wrapping_sub(start) >= c as u32)
        }
        EE_UNITS_COND_GOAL_TARGET => crate::combat::goal_attack::attack_of(b).target as i64,
        _ => return None,
    })
}

impl crate::units::uai_cond::UaiHost for ClsGame {
    fn behavior(&mut self, unit: u64) -> ee_data::tables::EeDataUnitBehaviorFields {
        let id = crate::units::rec::with_unit(unit, |u| u.complex.mBehavior).flatten();
        crate::world::unit_fields::behavior_fields(id).unwrap_or_default()
    }
    fn conversion(&mut self, priest: u64, target: u64) -> (bool, Option<bool>) {
        crate::units::ucp_people::game::conversion(priest, target)
    }
    fn uai(&mut self, op: i32, a: u64, b: u64, c: i64, d: i64, io: &mut EeUnitsCondIo) -> i64 {
        if op == crate::units::uai_cond::EE_UNITS_UAI_WAIT_SCALE {
            return crate::units::uai_cond::UNIT_AI_WAIT_SCALE;
        }
        if let Some(v) = crate::units::cu_view::cond_host_view(op, a, b, c, io) {
            return v;
        }
        cond_host(op, a, b, c, d, Some(io))
    }
    fn uai_location(&mut self, unit: u64) -> [f32; 3] {
        CondHost::location(self, unit)
    }
}

/// Resolve the unit link, flags and optional condition body in the same
/// arena read. Evaluation can re-enter the game and must run after the read.
fn condition_goal(unit: u64, state: bool, event: Option<u32>) -> Option<(cond::Goal, bool)> {
    use crate::units::goal_obj::GoalCall;
    let (info, check) = crate::units::host_fwd::with_world_unit(unit, |world, u| {
        if u.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            return None;
        }
        let id = if state { u.complex.mGoalState } else { u.complex.mActiveGoal }?;
        let record = world.goals().get(id);
        let info = cond::Goal::from_record(id.to_raw(), record);
        let check = event.map(|event| {
            (GoalCall::from_record(id.to_raw(), crate::units::rust_goal::GoalAction::Evaluate, record), event)
        });
        Some((info, check))
    })??;
    let matched = check.is_some_and(|(call, event)| call.invoke((unit, u64::from(event))) != 0);
    Some((info, matched))
}

impl CondHost for ClsGame {
    fn unit_snap(&mut self, obj: u64) -> cond::CondUnit {
        crate::units::host_fwd::with_unit_and_class(obj, |world, u, cls| cond::CondUnit {
            uu: crate::units::uu::unit_record(world, obj),
            cx: u.complex.clone(),
            unit: u.unit,
            class: cls.map(|c| c.fields).unwrap_or_default(),
        })
        .unwrap_or_default()
    }
    fn goal_info(&mut self, unit: u64, state: bool) -> Option<cond::Goal> {
        condition_goal(unit, state, None).map(|(info, _)| info)
    }
    fn evaluate_active(&mut self, unit: u64, event: u32, flags: bool) -> cond::GoalAnswer {
        match condition_goal(unit, false, Some(event)) {
            Some((info, true)) => cond::GoalAnswer::Matched(info.obj),
            Some((info, false)) if flags => cond::GoalAnswer::Fallback(Some(info)),
            _ => cond::GoalAnswer::Fallback(None),
        }
    }
    fn class(&mut self, class: u64) -> EeUnitsUnitClassFields {
        class_fields(class)
    }
    fn location(&mut self, unit: u64) -> [f32; 3] {
        let m = self.0.location(unit);
        [m.m[0][3], m.m[1][3], m.m[2][3]]
    }
    fn op(&mut self, op: i32, a: u64, b: u64, c: i64, d: i64, io: &mut EeUnitsCondIo) -> i64 {
        if let Some(v) = cond_view(op, a, b, c, io) {
            return v;
        }
        // the unit's path (the paths lane's round 1: waypoints.rs)
        // SAFETY (each): the trigger's live complex unit `a`
        match op {
            cond::EE_UNITS_COND_AUTO_WAYPOINT => return i64::from(crate::units::waypoints::next_auto(a)),
            cond::EE_UNITS_COND_WAYPOINT_STEP => return crate::units::waypoints::waypoint_step(a, c),
            cond::EE_UNITS_COND_WAYPOINTS => {
                return crate::units::waypoints::with_list(a, |l| l.len()).unwrap_or(0) as i64;
            }
            _ => {}
        }
        if let Some(v) = cond_goal(op, a, b, c) {
            return v;
        }
        // the compound answers (uai_cond.rs over the C++ statements)
        if let Some(v) = crate::units::uai_cond::compound(self, op, a, b, c, io) {
            return v;
        }
        if let Some(v) = crate::units::cu_view::cond_host_view(op, a, b, c, io) {
            return v;
        }
        cond_host(op, a, b, c, d, Some(io))
    }
    fn landing(&mut self, class: u64, unit: u64, event: u32, animal: bool) -> Option<i32> {
        if animal {
            air::air_animal_condition(self, unit, event)
        } else {
            let fields = class_fields(class);
            air::landable_condition(self, class, &fields, unit, event)
        }
    }
}

/// Resolve the condition directly, including any shot-specific goal test.
pub fn ee_units_cls_condition(class: u64, unit: u64, event: u32) -> i32 {
    use crate::combat::goals::{EE_COMBAT_GOAL_MISSILE, EE_COMBAT_GOAL_PROJECTILE, EE_COMBAT_GOAL_TORPEDO};
    let kind = match cond::condition(&mut ClsGame(Game), class, unit, event) {
        Answer::Value(value) => return value,
        Answer::Combat(CombatKind::Torpedo) => EE_COMBAT_GOAL_TORPEDO,
        Answer::Combat(CombatKind::Missile) => EE_COMBAT_GOAL_MISSILE,
        Answer::Combat(CombatKind::Projectile) => EE_COMBAT_GOAL_PROJECTILE,
    };
    let target = crate::combat::cg_query::cgq_shot_target(unit);
    crate::combat::cg_goal::ee_units_cg_condition(kind, unit, event, target, 0, class)
}

/// `EEUnitClass::BaseEvaluateCondition` (the common answer of the class `class`).
pub fn ee_units_cls_base_condition(class: u64, unit: u64, event: u32) -> i32 {
    let mut h = ClsGame(Game);
    let fields = CondHost::class(&mut h, class);
    cond::base(&mut h, class, &fields, unit, event)
}

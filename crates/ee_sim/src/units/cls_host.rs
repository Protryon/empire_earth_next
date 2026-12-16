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
use crate::units::uu::SearchHost;
use crate::units::uu::{EeUnitsUuUnit, UuHost};
use crate::units::uu_host::Session;
use crate::units::uu_tiles::Tile;

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::unit_queries::UnitQueries;
use crate::units::{rec, waypoints};

fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

pub(super) fn current_goal(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    rec::with_unit_in(owner, unit, |u| u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw)).unwrap_or_default()
}
pub(super) fn movement_goal(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> Option<(u64, Ge3DPoint)> {
    UnitQueries { unit, class: 0 }.inspect_target_for(owner, |target| {
        let goal = target.current_goal();
        Some((goal.handle, point(goal.movement()?.location)))
    })
}
pub(super) fn air_control(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> Option<crate::ids::AtcId> {
    rec::with_unit_and_class_in(owner, unit, air_control_in).flatten()
}

pub(super) fn air_control_in(
    world: &crate::World,
    u: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> Option<crate::ids::AtcId> {
    let index = usize::try_from(i64::from(class?.fields.mAirTrafficType) - 1).ok()?;
    world.player(u.rts.mPlayer?)?.objects.mAirTraffic.get(index).copied().flatten()
}
pub(super) fn set_flight_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    point: Ge3DPoint,
    keep_exploration: bool,
) {
    let goal = crate::units::goal_calls::goal_new_location_in(
        owner,
        false,
        crate::units::location::EeUnitsLocationGoal {
            location: [point.x, point.y, point.z],
            forced_move: true,
            ..Default::default()
        },
    );
    let keep = keep_exploration
        && UnitQueries { unit, class: 0 }
            .inspect_target_for(owner, |target| target.current_goal().is_kind(K::kGoalExplore));
    if !keep {
        crate::units::cu_misc::clear_goal_queue(&mut crate::units::cu_body::game::Game::for_owner(owner), unit, 0);
    }
    crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { index: 0, goal }, keep);
}

/// The game's world for the class bodies.
pub struct ClsGame<'a> {
    pub(super) queries: Session<'a>,
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
}
impl<'a> ClsGame<'a> {
    pub(super) fn new(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
        Self { queries: Session(owner), owner }
    }
}

/// The naval building's `HasSunk` (the dock): the trigger's sunk test ([`cond::sunk`]) over the same statements.
pub(crate) fn has_sunk(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> bool {
    cond::sunk(&mut ClsGame::new(owner), unit)
}

/// Registered terrain, continent and unit records for one uninterrupted search.
pub struct TransportView<'w> {
    world: &'w crate::World,
    manager: Option<&'w crate::astar::cm::EeAStarCmRecord>,
    map: u64,
}

impl<'w> TransportView<'w> {
    fn new(world: &'w crate::World) -> Self {
        use super::uu::PlacementReader;
        Self {
            world,
            manager: crate::astar::world_view::RegisteredManager::in_world(world).record(),
            map: super::uu_cases::View(world).map_handle(),
        }
    }
    fn class(&self, handle: u64) -> Cls {
        Cls(crate::units::host_fwd::class_fields_in(self.world, handle).unwrap_or_default())
    }
    fn complex(&self, unit: u64) -> Option<&crate::world::Unit> {
        rec::unit_in(self.world, unit)
            .filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
    }
}

impl tr::TransportMap for TransportView<'_> {
    fn unload_origin(&mut self, unit: u64) -> (Tile, crate::units::uu_line::CombatCapture) {
        let tile = rec::unit_in(self.world, unit).map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]);
        (tile, crate::units::uu_line::CombatCapture::new(&self.world.shared.recording))
    }
    fn unit(&mut self, obj: u64) -> tr::TrUnit {
        let Some((u, cls)) = rec::unit_and_class_in(self.world, obj) else { return Default::default() };
        tr::TrUnit {
            uu: crate::units::uu::unit_record(self.world, obj),
            tile: [u.rts.mTileX, u.rts.mTileY],
            class: cls.map(|c| c.fields).unwrap_or_default(),
            cx: u.complex.clone(),
        }
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        use super::uu::PlacementReader;
        super::uu_cases::View(self.world).tile_handle(self.map, [x, y])
    }
    fn tile_terrain(&mut self, tile: u64) -> i32 {
        rec::TileSource::Handle(tile)
            .in_world(self.world)
            .map_or(0, |t| crate::world::TileView::from_tile(t).terrain_type() as i32)
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        self.world.map().is_some_and(|m| crate::terrain::ground::is_edge_tile(&m.rts, x, y))
    }
    fn tile_visible_to(&mut self, tile: u64, player: u64) -> bool {
        use crate::units::player::PlayerQuery;
        crate::units::tile_sight::VisibleTile(tile).query_in(self.world, player)
    }
    fn tile_location(&mut self, x: i32, y: i32) -> Ge3DPoint {
        point(self.world.map().and_then(|m| m.tile_location(x, y)).unwrap_or_default())
    }
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.manager.map_or(0, |r| r.continent_id_at_in(self.world, crate::astar::continent_grid::TilePoint { x, y }))
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        let id = self.continent_id(x, y);
        self.manager.map_or(0, |r| r.continent_of_id(id))
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        crate::astar::objects::inspect_continent_in(self.world, continent, |c| c.id).unwrap_or(0)
    }
    fn continent_category(&mut self, continent: u64) -> u8 {
        crate::astar::objects::inspect_continent_in(self.world, continent, |c| c.category).unwrap_or(0)
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        self.manager.map_or(0, |r| r.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize))
    }
    fn continent_of(&mut self, x: i32, y: i32, kind: i32) -> u16 {
        self.manager.map_or(0, |r| r.region_id_in(self.world, crate::astar::continent_grid::TilePoint { x, y }, kind))
    }
    fn continent_link(&mut self, row: u16, column: u16) -> bool {
        self.manager.is_some_and(|r| r.adjacent(row as usize, column as usize))
    }
    fn next_to_area(&mut self, x: i32, y: i32, id: u16) -> bool {
        self.manager.is_some_and(|r| crate::astar::cm_queries::is_next_to_area(self.world, r, x, y, id))
    }
    fn adjacent_ids(&mut self, id: u16) -> Vec<u16> {
        self.manager.map(|r| crate::astar::cm_queries::adjacent_ids(r, id, false)).unwrap_or_default()
    }
    fn shore_in_region(&mut self, continent: u64, id: u16, kind: i32) -> Vec<Tile> {
        crate::astar::area_shore::continent_shore_in_regions_in(self.world, continent, &[id], kind)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn shore_next_to(&mut self, continent: u64, id: u16) -> Vec<Tile> {
        crate::astar::area_shore::continent_shore_next_to(self.world, continent, id)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn blocked(&mut self, player: u64, unit_type: u32, tile: u64) -> bool {
        super::uu_ffi::standing_units(
            &mut super::uu_cases::View(self.world),
            (player, rec::TileSource::Handle(tile)),
            (unit_type as i32, 2),
            false,
        )
        .finish()
        .0
    }
    fn tile_line(&mut self, capture: &crate::units::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
        crate::units::uu_line::tile_line_recorded(
            crate::app::capture_record::Record::commit,
            capture,
            from,
            to,
            true,
            false,
        )
        .iter()
        .map(|&(x, y)| [x, y])
        .collect()
    }
    fn tiles_in_radius(&mut self, at: Tile) -> Vec<Tile> {
        let mut tiles = Vec::new();
        crate::units::uu_ffi::tiles_in_radius(&self.world.shared.recording, at[0], at[1], 2, true, &mut tiles);
        tiles
    }
    fn line_tiles(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        ee_base::math::u2d::line_tiles(from, to, 1.0)
    }
    fn load_goal_tile(&mut self, unit: u64) -> Option<Tile> {
        let goal = UnitQueries { unit, class: 0 }.resolve(self.world).current_goal();
        if !goal.is_kind(K::kGoalLoadTransport) {
            return None;
        }
        Some(match &goal.record?.state {
            crate::world::GoalKind::Load(load) => load.unit_tile(),
            _ => [0; 2],
        })
    }
    fn cargo(&mut self, unit: u64, index: i32) -> u64 {
        let cargo =
            self.complex(unit).and_then(|u| u.complex.mCargo.get(usize::try_from(index).ok()?)).copied().flatten();
        self.world.units().handle_of_opt(cargo)
    }
    fn container(&mut self, unit: u64) -> u64 {
        self.world.units().handle_of_opt(self.complex(unit).and_then(|u| u.complex.mContainer))
    }
    fn waypoints(&mut self, unit: u64) -> i32 {
        rec::unit_in(self.world, unit).and_then(|u| u.waypoints.as_deref()).map_or(0, |l| l.len() as i32)
    }
    fn next_waypoint(&mut self, unit: u64) -> Ge3DPoint {
        rec::unit_in(self.world, unit)
            .and_then(|u| u.waypoints.as_deref()?.front())
            .map(|w| point(w.location))
            .unwrap_or_default()
    }
    fn queue_goals(&mut self, unit: u64, index: i32) -> i32 {
        crate::units::goals::with_queue_in(self.world, unit, index as u32 as usize, |q| q.len()).unwrap_or(0) as i32
    }
    fn goal_kind(&mut self, unit: u64) -> i32 {
        use super::uu::PlacementReader;
        super::uu_cases::View(self.world).goal(unit)
    }
}

impl TrHost for ClsGame<'_> {
    type Map<'w> = TransportView<'w>;
    fn survey<R>(&mut self, read: impl FnOnce(&mut Self::Map<'_>) -> R) -> R {
        self.owner.inspect(|world| read(&mut TransportView::new(world)))
    }
    fn line_blocked(&mut self, [x1, y1]: Tile, [x2, y2]: Tile) -> bool {
        self.queries.line_blocked(x1, y1, x2, y2)
    }
    fn path_length(&mut self, unit: u64, tile: &mut Tile, walls: bool) -> f32 {
        // EEGetPathLengthTo(unit, tile, 0x10, walls) (its note included)
        let mut at = [tile[0], tile[1]];
        let length = crate::units::uu_ffi::path_length_to_in(self.owner, unit, &mut at, 0x10, walls);
        *tile = [at[0], at[1]];
        length
    }
    fn set_location(&mut self, unit: u64, point: Ge3DPoint) {
        crate::units::u12a_small::game::cu_set_location(self.owner, unit, point.x, point.y, point.z, false);
    }
    fn surrounding_tiles(&mut self, unit: u64) -> Vec<Tile> {
        // `unit->mUnitClass->GetSurroundingTiles(unit, tiles, 0, false)` (units round 21: was the host's)
        let class = self.owner.inspect(|w| crate::units::rec::unit_class_handle_in(w, unit));
        crate::units::uu_host::surrounding_tiles_of(self.owner, class, unit, 0)
    }
}

impl AirHost for ClsGame<'_> {
    fn flight_origin(&mut self, unit: u64) -> (GeTransformation, crate::units::uu_line::CombatCapture) {
        use crate::units::uu::PlacementRead;
        self.queries.read_placement(|r| (r.transform(unit), r.capture()))
    }
    fn plain(&mut self, obj: u64) -> air::Plain {
        rec::with_unit_and_class_in(self.owner, obj, |w, u, cls| {
            let mut p = air::Plain {
                tile: crate::units::rec::tile_handle_in(w, u.rts.mTile),
                velocity: u.complex.mVelocity,
                arrived: u.complex.mHasArrived,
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
        crate::units::rec::with_unit_in(self.owner, unit, |u| u.complex.mCurrentPhysicsOrder).unwrap_or(0)
    }
    fn unit_type(&mut self, unit: u64) -> u32 {
        rec::with_unit_and_class_in(self.owner, unit, |_, _, cls| cls.map(|c| c.fields.mUnitType))
            .flatten()
            .unwrap_or(0)
    }
    fn location(&mut self, unit: u64) -> GeTransformation {
        self.queries.location(unit)
    }
    fn turn_speeds(&mut self, unit: u64) -> (f32, f32) {
        UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some({
                    let s = &w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?.fields;
                    (s.mMaxVelocity, s.mMaxAngularVelocity)
                })
            })
            .unwrap_or_default()
    }
    fn map_tile(&mut self, x: i32, y: i32) -> u64 {
        let map = self.queries.map();
        self.queries.map_tile(map, x, y)
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        self.queries.tile_height(tile)
    }
    fn mesh_z(&mut self, x: i32, y: i32) -> f32 {
        let map = self.queries.map();
        self.queries.mesh_z(map, x, y)
    }
    fn tile_line(&mut self, capture: &crate::units::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
        self.queries.tile_line(capture, from, to, true, false)
    }
    fn tiles_near_point(&mut self, point: Ge3DPoint, distance: f32) -> Vec<Tile> {
        let mut tiles = Vec::new();
        crate::units::uu_ffi::tiles_near_point_in(self.owner, [point.x, point.y, point.z], distance, &mut tiles);
        tiles
    }
}

impl FlightHost for ClsGame<'_> {
    fn home_base(&mut self, unit: u64) -> u64 {
        UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |w, u| {
                let u = u.filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)?;
                Some(w.units().handle_of_opt(u.complex.mHomeBase))
            })
            .unwrap_or_default()
    }
    fn waypoints(&mut self, unit: u64) -> i32 {
        rec::with_unit_in(self.owner, unit, |u| u.waypoints.as_deref().map_or(0, |l| l.len())).unwrap_or(0) as i32
    }
    fn next_waypoint(&mut self, unit: u64) -> Ge3DPoint {
        self.next_flight_point(unit).unwrap_or_default()
    }
    fn flight_target(&mut self, unit: u64) -> Option<Ge3DPoint> {
        UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, u| air::flight_target(world, u?)).map(point)
    }
    fn drop_path(&mut self, unit: u64) {
        waypoints::drop_path(self.owner, unit);
    }
    fn add_waypoint(&mut self, _class: u64, unit: u64, point: Ge3DPoint, snap: bool) {
        crate::units::cls_move_host::ee_units_mv_add_waypoint_at_in(
            self.owner,
            unit,
            point.x,
            point.y,
            point.z,
            u8::from(snap),
        );
    }
    fn path_toward(&mut self, _class: u64, unit: u64, from: Ge3DPoint, to: Ge3DPoint, snap: bool) {
        // PathToward's one call
        crate::units::cls_move_host::ee_units_mv_path_toward_in(
            self.owner,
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
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            class,
            unit,
            [point.x, point.y, point.z],
        );
        #[cfg(test)]
        let _ = (class, unit, point);
    }
    fn runway_goal(&mut self, unit: u64, point: Ge3DPoint) {
        set_flight_goal(self.owner, unit, point, true);
    }
}

impl BuildingHost for ClsGame<'_> {
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        self.queries.unit(obj)
    }
    fn gate_unit(&mut self, obj: u64) -> (EeUnitsUuUnit, bool) {
        self.queries.inspect_unit(obj, Some(crate::units::uu::Overlap::Set(crate::units::cls_building::GATE_SET)))
    }
    fn position(&mut self, unit: u64) -> [f32; 3] {
        self.queries.position(unit)
    }
    fn units_near(&mut self, point: [f32; 3], radius: f32) -> Vec<u64> {
        // EEGetUnitsNear (ee_units_uu_units_near's units)
        crate::units::uu_ffi::units_near_in(self.owner, point, radius)
    }
    fn enemy(&mut self, player: u64, other_id: i32) -> bool {
        self.queries.enemy(player, other_id)
    }
    fn gate_pieces(&mut self, unit: u64) -> [u64; 3] {
        use super::uu::PlacementReader;
        self.owner.inspect(|world| {
            let mut view = super::uu_cases::View(world);
            let next = view.linked_part(unit, true);
            [unit, next, view.linked_part(next, true)]
        })
    }
}

impl ConditionHost for ClsGame<'_> {
    fn next_flight_point(&mut self, unit: u64) -> Option<Ge3DPoint> {
        rec::with_unit_in(self.owner, unit, |u| u.waypoints.as_deref()?.front().map(|w| point(w.location))).flatten()
    }
    fn position(&mut self, unit: u64) -> Ge3DPoint {
        let p = self.queries.position(unit);
        Ge3DPoint { x: p[0], y: p[1], z: p[2] }
    }
    fn ground_height(&mut self, point: Ge3DPoint) -> f32 {
        #[cfg(not(test))]
        return crate::units::uca_air::ground_height(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            0,
            [point.x, point.y, point.z],
        );
        #[cfg(test)]
        point.x
    }
    fn bomb_on_target(&mut self, class: u64, unit: u64) -> bool {
        crate::units::ucn_noted::ee_units_ucn_bomb_on_target(self.owner, class, unit)
    }
    fn away_from_goal(&mut self, class: u64, unit: u64) -> bool {
        crate::units::ucn_noted::ee_units_ucn_away_from_goal(self.owner, class, unit)
    }
    fn bomb_spent(&mut self, class: u64, unit: u64) -> Option<bool> {
        UnitQueries { unit, class }.inspect_link_for(self.owner, |w, u| air::bomb_spent(w, class, u))
    }
    fn attack_target_alive(&mut self, unit: u64) -> bool {
        UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |w, u| {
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
        movement_goal(self.owner, unit).is_some()
    }
    fn request_queued(&mut self, unit: u64) -> bool {
        // the unit in its air traffic control's landing or take-off queue
        let Some(control) = air_control(self.owner, unit) else {
            return false;
        };
        let plane = unit as usize as *mut c_void;
        use crate::units::atc::{host_queue_position, AirportQueue};
        host_queue_position(self.owner, control, plane, AirportQueue::Landing) >= 0
            || host_queue_position(self.owner, control, plane, AirportQueue::Takeoff) >= 0
    }
}

/// The game host and a class object's record.
fn game(owner: &dyn crate::world::game_hooks::GameWorld, class: u64) -> (ClsGame<'_>, Cls) {
    (ClsGame::new(owner), Cls(class_fields(owner, class)))
}

/// A `U2DPoint<long>`.
///
/// `EEUnitClass::CanUnloadAt`.
pub fn ee_units_tr_can_unload_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    x: i32,
    y: i32,
) -> bool {
    ClsGame::new(owner).survey(|view| {
        let cls = view.class(class);
        tr::can_unload_at(view, cls, transport, x, y)
    })
}

/// `EEUnitClass::CanLoad`.
pub fn ee_units_tr_can_load(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    unit: u64,
) -> bool {
    let (mut h, cls) = game(owner, class);
    tr::can_load(&mut h, cls, transport, unit)
}

/// `EEUnitClass::CanUnloadNear` (`tiles`: the unload, first cargo and destination tiles).
pub fn ee_units_tr_can_unload_near(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    cargo: u64,
    unload: [i32; 2],
    first: [i32; 2],
    destination: [i32; 2],
) -> bool {
    let (mut h, cls) = game(owner, class);
    tr::can_unload_near(&mut h, cls, transport, cargo, unload, first, destination)
}

/// `EEUnitClass::FindRendezvousTiles`.
pub fn ee_units_tr_rendezvous_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    units: &[u64],
    transport: u64,
    out_transport: &mut [i32; 2],
    out_unit: &mut [i32; 2],
) {
    let (mut h, cls) = game(owner, class);
    tr::rendezvous_tiles(&mut h, cls, units, transport, out_transport, out_unit);
}

/// `EEUnitClass::FindUnloadTiles`.
pub fn ee_units_tr_unload_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    destination: [i32; 2],
    out_unload: &mut [i32; 2],
    out_first: &mut [i32; 2],
    out_tile: &mut [i32; 2],
) {
    let (mut h, cls) = game(owner, class);
    let mut out = [*out_unload, *out_first, *out_tile];
    if tr::unload_tiles(&mut h, cls, transport, destination, &mut out) {
        *out_unload = out[0];
        *out_first = out[1];
        *out_tile = out[2];
    }
}

/// `FilterLoadable` over Rust lists.
pub fn tr_filter_loadable_list(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) {
    ClsGame::new(owner).survey(|view| {
        let cls = view.class(class);
        tr::filter_loadable(view, cls, units, transport, rejected)
    });
}

/// `EEUnitClass::HasArrived` of the naval transport.
pub fn ee_units_tr_naval_has_arrived(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, value: f32) -> bool {
    let mut h = ClsGame::new(owner);
    h.survey(|view| tr::naval_has_arrived(view, unit, value))
}

fn class_fields(owner: &dyn crate::world::game_hooks::GameWorld, class: u64) -> EeUnitsUnitClassFields {
    owner.inspect(|world| crate::units::host_fwd::class_fields_in(world, class)).unwrap_or_default()
}

/// `EEUnitClass::GetHeightAt` (`class` the unit's class object).
pub fn ee_units_cls_height_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    x: f32,
    y: f32,
    z: f32,
) -> f32 {
    let mut h = ClsGame::new(owner);
    let fields = class_fields(owner, class);
    air::height_at(&mut h, &fields, unit, Ge3DPoint { x, y, z })
}

/// `EEUnitClass::GetNextFlightState`.
pub fn ee_units_cls_next_flight_state(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u32 {
    air::next_flight_state(&mut ClsGame::new(owner), unit)
}

/// `EEUnitClass::ApproachRunway` (`class` the plane's class object).
pub fn ee_units_cls_approach_runway(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    dx: i32,
    dy: i32,
) {
    let mut h = ClsGame::new(owner);
    let fields = class_fields(owner, class);
    air::approach_runway(&mut h, class, &fields, unit, dx, dy);
}

/// `EEUnitClass::TakeOffFromRunway`.
pub fn ee_units_cls_take_off_from_runway(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    dx: i32,
    dy: i32,
) {
    let mut h = ClsGame::new(owner);
    let fields = class_fields(owner, class);
    air::take_off_from_runway(&mut h, class, &fields, unit, dx, dy);
}

/// `EEGetFacingQuarter`.
pub fn ee_units_cls_facing_quarter(owner: &dyn crate::world::game_hooks::GameWorld, x: i32, y: i32) -> i32 {
    owner.inspect(|world| bld::facing_quarter(world, x, y))
}

/// A navy yard's facing at a tile (`GetNavyYardFacing`).
pub fn ee_units_cls_navy_yard_facing(owner: &dyn crate::world::game_hooks::GameWorld, x: u32, y: u32) -> i32 {
    owner.inspect(|world| bld::navy_yard_facing(world, x, y))
}

/// `EEGetDockFacing`.
pub fn ee_units_cls_dock_facing(owner: &dyn crate::world::game_hooks::GameWorld, x: u32, y: u32) -> i32 {
    owner.inspect(|world| bld::dock_facing(world, x, y))
}

/// `EEAreTilesLevel`.
pub fn tiles_level(owner: &dyn crate::world::game_hooks::GameWorld, tiles: &[Tile]) -> bool {
    owner.inspect(|world| bld::tiles_level(world, tiles))
}

/// The gate's `AreEnemiesNear` (`passers` false) or `IsPasserNear`.
pub fn ee_units_cls_gate_near(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, passers: bool) -> bool {
    let mut h = ClsGame::new(owner);
    if passers {
        bld::passer_near(&mut h, unit)
    } else {
        bld::enemies_near(&mut h, unit)
    }
}

use crate::units::cls_condition::{self as cond, Answer, CombatKind, CondHost, MapCheck, Member, WaypointCheck};
use crate::units::uai_cond;

impl CondHost for ClsGame<'_> {
    fn unit_snap(&mut self, obj: u64) -> cond::CondUnit {
        rec::with_unit_and_class_in(self.owner, obj, |world, u, cls| cond::CondUnit {
            uu: crate::units::uu::unit_record(world, obj),
            cx: u.complex.clone(),
            unit: u.unit,
            class: cls.map(|c| c.fields).unwrap_or_default(),
        })
        .unwrap_or_default()
    }
    fn goal_info(&mut self, unit: u64, state: bool) -> Option<cond::Goal> {
        let focus = if state { cond::Focus::CurrentGoal } else { cond::Focus::ActiveGoal };
        self.trigger_state(unit, focus).goal
    }
    fn evaluate_active(&mut self, unit: u64, event: u32, flags: bool) -> cond::GoalAnswer {
        let snapshot = self.trigger_state(unit, cond::Focus::Evaluate);
        // Dispatch only after releasing the world. A callback can replace the
        // current goal or attacker, but the fallback flags belong to this goal.
        if let (Some(info), Some(call)) = (snapshot.goal, snapshot.evaluation) {
            if call.invoke_in(self.owner, (unit, u64::from(event))) != 0 {
                return cond::GoalAnswer::Matched(info.obj);
            }
            return cond::GoalAnswer::Fallback(flags.then_some(info));
        }
        cond::GoalAnswer::Inactive { last_attacker: snapshot.last_attacker, cargo: snapshot.cargo }
    }
    fn class(&mut self, class: u64) -> EeUnitsUnitClassFields {
        class_fields(self.owner, class)
    }
    fn location(&mut self, unit: u64) -> [f32; 3] {
        let m = self.queries.location(unit);
        [m.m[0][3], m.m[1][3], m.m[2][3]]
    }
    fn trigger_state(&mut self, unit: u64, focus: cond::Focus) -> cond::TriggerState {
        UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |world, source| cond::TriggerState::read(world, source, focus))
    }
    fn goal_elapsed(&mut self, unit: u64, goal: u64, ms: u32) -> bool {
        self.trigger_state(unit, cond::Focus::GoalClock(goal)).elapsed >= ms
    }
    fn goal_target(&mut self, _unit: u64, goal: u64) -> u64 {
        crate::combat::goal_attack::attack_of_for(self.owner, goal).target
    }
    fn auto_waypoint(&mut self, unit: u64) -> bool {
        self.trigger_state(unit, cond::Focus::AutoWaypoint).auto_waypoint_queued
            && crate::units::waypoints::can_advance_auto_path(self.owner, unit)
    }
    fn waypoint_step(&mut self, unit: u64, check: WaypointCheck) -> bool {
        crate::units::waypoints::waypoint_step(self.owner, unit, check)
    }
    fn waypoints(&mut self, unit: u64) -> usize {
        crate::units::rec::with_unit_in(self.owner, unit, |u| u.waypoints.as_deref().map_or(0, |l| l.len()))
            .unwrap_or(0)
    }
    fn in_reach(&mut self, unit: u64, target: u64) -> bool {
        crate::units::u12a_small::is_in_reach(
            Default::default(),
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            target,
        )
    }
    fn can_reach(&mut self, unit: u64, target: u64) -> bool {
        crate::units::cu_small::reach(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            target,
            false,
        )
    }
    fn condition_target(&mut self, unit: u64) -> u64 {
        crate::units::cu_world::condition_target(&mut crate::units::cu_body::game::Game::for_owner(self.owner), unit)
    }
    fn distance_3d(&mut self, unit: u64, point: [f32; 3]) -> f32 {
        crate::units::uc_rest::game::distance_3d(self.owner, unit, point)
    }
    fn move_freely(&mut self, unit: u64) -> bool {
        crate::combat::cg_context::moves_freely_for(self.owner, unit).unwrap_or(false)
    }
    fn conversion_cost(&mut self, unit: u64) -> i32 {
        crate::units::uc_host_fwd::conversion_cost_and_trace(self.owner, unit).0
    }
    fn can_damage(&mut self, class: u64, family: u32, ammo: i32) -> bool {
        UnitQueries { unit: 0, class }.inspect_target_for(self.owner, |target| {
            crate::units::rec::ClassRef::Handle(class).resolve(target.world).is_some_and(|c| {
                !c.fields.mIsFlare && target.world.unit_classes().damage_factor(family as i32, ammo) != 0.0
            })
        })
    }
    fn hit_distance(&mut self, unit: u64, target: u64) -> f32 {
        crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, target, (-10000.0, -10000.0))
    }
    fn enemy_in_range(&mut self, unit: u64) -> bool {
        crate::combat::cg_query::enemy_within_range_for(self.owner, unit)
    }
    fn can_convert(&mut self, unit: u64, target: u64) -> bool {
        crate::units::ucp_people::game::conversion(self.owner, unit, target).0
    }
    fn frame_count(&mut self, unit: u64) -> u32 {
        let model = crate::units::host_fwd::unit_model_state(self.owner, unit);
        model.assets.graphics.fields(model.handle).map_or(0, |g| g.mFrameCounts[model.animation])
    }
    fn sunk_top_z(&mut self, unit: u64) -> f32 {
        crate::units::uai_fwd_view::sunk_top_z(self.owner, unit)
    }
    fn unit_behavior(&mut self, unit: u64) -> ee_data::tables::EeDataUnitBehaviorFields {
        uai_cond::UaiHost::behavior(self, unit)
    }
    fn drop_location(&mut self, unit: u64) -> (u64, [f32; 3]) {
        uai_cond::drop_location(self, unit)
    }
    fn response_range(&mut self, unit: u64) -> f32 {
        uai_cond::response_range(self, unit)
    }
    fn owner(&mut self, unit: u64) -> cond::Owner {
        uai_cond::owner(self, unit)
    }
    fn map_test(&mut self, unit: u64, test: MapCheck) -> bool {
        uai_cond::map_test(self, unit, test)
    }
    fn obstacle(&mut self, unit: u64) -> bool {
        uai_cond::obstacle(self, unit)
    }
    fn animal_fields(&mut self, animal: u64) -> ee_data::tables::EeDataAnimalFields {
        self.owner.inspect(|w| w.data.animal_fields(animal)).unwrap_or_default()
    }
    fn attack_nearby(&mut self, unit: u64, _class: u64, goal: u64) -> bool {
        uai_cond::attack_nearby(self, unit, goal)
    }
    fn ground_z(&mut self, _unit: u64, point: [f32; 3]) -> f32 {
        uai_cond::UaiHost::ground_point(self, point)
    }
    fn has_build_target(&mut self, unit: u64) -> bool {
        uai_cond::UaiHost::has_queued_build(self, unit)
    }
    fn start_next_build(&mut self, unit: u64) -> bool {
        uai_cond::start_next_build(self, unit)
    }
    fn member(&mut self, unit: u64, class: u64, member: Member) -> bool {
        uai_cond::member(self, unit, class, member)
    }
    fn launch(&mut self, unit: u64, clearance: bool) -> bool {
        uai_cond::launch(self, unit, clearance)
    }
    fn landing(&mut self, class: u64, unit: u64, event: u32, animal: bool) -> Option<i32> {
        if animal {
            air::air_animal_condition(self, unit, event)
        } else {
            air::landable_condition(self, class, unit, event)
        }
    }
}

/// Resolve the condition directly, including any shot-specific goal test.
pub fn ee_units_cls_condition(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    event: u32,
) -> i32 {
    use crate::combat::goals::CombatGoal;
    let kind = match cond::condition(&mut ClsGame::new(owner), class, unit, event) {
        Answer::Value(value) => return value,
        Answer::Combat(CombatKind::Torpedo) => CombatGoal::Torpedo,
        Answer::Combat(CombatKind::Missile) => CombatGoal::Missile,
        Answer::Combat(CombatKind::Projectile) => CombatGoal::Projectile,
    };
    let target = crate::combat::cg_query::shot_target_for(owner, unit);
    crate::combat::cg_goal::game::condition_for_owner(
        owner,
        crate::combat::cg_goal::game::GoalConditionCall { kind, unit, event, target, goal: 0, class },
    )
}

/// `EEUnitClass::BaseEvaluateCondition` (the common answer of the class `class`).
pub fn ee_units_cls_base_condition(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    event: u32,
) -> i32 {
    let mut h = ClsGame::new(owner);
    let fields = CondHost::class(&mut h, class);
    cond::base(&mut h, class, &fields, unit, event)
}

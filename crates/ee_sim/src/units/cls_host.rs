//! Transport, flight and building queries against live simulation records.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::astar::cm_query::PathRegion;
use crate::ids::{AreaHandle, PlayerHandle, UnitClassHandle, UnitHandle};
use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::units::cls_air::{self as air, FlightHost};
use crate::units::cls_building::BuildingHost;
use crate::units::cls_transport::{self as tr, Cls, TrHost};
use crate::units::uu::EeUnitsUuUnit;
use crate::units::uu_host::Session;
use crate::units::uu_tiles::Tile;

use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::rec;
use crate::units::unit_queries::UnitQueries;

fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

pub(super) fn current_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<crate::ids::GoalId> {
    rec::with_unit_in(owner, unit, |u| u.complex.mGoalState, sim_world).unwrap_or_default()
}
pub(super) fn set_flight_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    point: Ge3DPoint,
    runway: bool,
    sim_world: &mut crate::World,
) {
    use super::goal_obj::GoalMutation;
    let (goal, keep) = air::FlightGoal { unit, point, runway }.commit_for(owner, sim_world);
    if !keep {
        crate::units::cu_misc::clear_goal_queue(
            &mut crate::units::cu_body::game::Game::for_owner(owner),
            unit,
            0,
            sim_world,
        );
    }
    crate::units::goals::unit_set_goal_in(
        owner,
        unit,
        crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
        keep,
        sim_world,
    );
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

/// Registered terrain, continent and unit records for one uninterrupted search.
pub struct TransportView<'w> {
    world: &'w crate::World,
    manager: Option<&'w crate::astar::cm::EeAStarCmRecord>,
    map: u64,
}

impl<'w> TransportView<'w> {
    pub(super) fn new(world: &'w crate::World, sim_world: &crate::World) -> Self {
        Self::from_records(&mut super::uu_cases::View(world), sim_world)
    }
    fn from_records(records: &mut super::uu_cases::View<'w>, _sim_world: &crate::World) -> Self {
        use super::uu::PlacementReader;
        let world = records.0;
        Self { world, manager: rec::order_terrain(world), map: records.map_handle() }
    }
    pub(super) fn class(&self, handle: Option<UnitClassHandle>) -> Cls {
        Cls(crate::units::host_fwd::class_fields_in(self.world, handle).unwrap_or_default())
    }
    fn complex(&self, unit: Option<UnitHandle>) -> Option<&crate::world::Unit> {
        rec::unit_in(self.world, unit)
            .filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
    }
}

impl tr::TransportMap for TransportView<'_> {
    fn surrounding_tiles(&mut self, unit: Option<UnitHandle>) -> Vec<Tile> {
        let class = crate::units::rec::unit_class_handle_in(self.world, unit);
        let mut tiles = Vec::new();
        super::ucn_noted::surrounding_tiles_in(self.world, (class, UnitHandle::opt_u64(unit)), &mut tiles, 0, false);
        tiles
    }
    fn line_blocked(&mut self, [x1, y1]: Tile, [x2, y2]: Tile, sim_world: &crate::World) -> bool {
        super::uu::SearchHost::line_blocked(&mut self.world, x1, y1, x2, y2, sim_world)
    }
    fn unload_origin(&mut self, unit: Option<UnitHandle>) -> (Tile, crate::units::uu_line::CombatCapture) {
        let tile = rec::unit_in(self.world, unit).map_or([0; 2], |u| [u.rts.mTileX, u.rts.mTileY]);
        (tile, crate::units::uu_line::CombatCapture::new(&self.world.shared.recording))
    }
    fn unit(&mut self, obj: Option<UnitHandle>) -> tr::TrUnit {
        let Some((u, cls)) = rec::unit_and_class_in(self.world, obj) else { return Default::default() };
        tr::TrUnit {
            uu: crate::units::uu::unit_record(self.world, obj),
            tile: [u.rts.mTileX, u.rts.mTileY],
            class: cls.map(|c| c.fields).unwrap_or_default(),
            cx: u.complex.clone(),
        }
    }
    fn map_tile(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> u64 {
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
    fn tile_visible_to(&mut self, tile: u64, player: Option<PlayerHandle>) -> bool {
        use crate::units::player::PlayerQuery;
        crate::units::tile_sight::VisibleTile(crate::ids::TileHandle::from_u64(tile)).query_in(self.world, player)
    }
    fn tile_location(&mut self, x: i32, y: i32) -> Ge3DPoint {
        point(self.world.map().and_then(|m| m.tile_location(x, y)).unwrap_or_default())
    }
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.manager.map_or(0, |r| r.continent_id_at_in(self.world, crate::astar::continent_grid::TilePoint { x, y }))
    }
    fn continent_at(&mut self, x: i32, y: i32) -> u64 {
        let id = self.continent_id(x, y);
        AreaHandle::opt_u64(self.manager.and_then(|r| r.continent_of_id(id)))
    }
    fn continent_number(&mut self, continent: u64) -> u16 {
        crate::astar::objects::inspect_continent_in(self.world, continent, |c| c.id).unwrap_or(0)
    }
    fn continent_category(&mut self, continent: u64) -> u8 {
        crate::astar::objects::inspect_continent_in(self.world, continent, |c| c.category).unwrap_or(0)
    }
    fn continent_by_id(&mut self, id: u16) -> u64 {
        let table = crate::astar::cm::EeAStarCmTable::Continents;
        AreaHandle::opt_u64(self.manager.and_then(|r| r.table_at(table, id as usize)))
    }
    fn continent_of(&mut self, [x, y]: Tile, kind: PathRegion) -> u16 {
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
    fn shore_in_region(&mut self, continent: u64, id: u16, kind: PathRegion) -> Vec<Tile> {
        crate::astar::area_shore::continent_shore_in_regions_in(
            self.world,
            self.manager.expect("transport terrain"),
            AreaHandle::from_u64(continent),
            &[id],
            kind,
        )
        .into_iter()
        .map(|(x, y)| [x, y])
        .collect()
    }
    fn shore_next_to(&mut self, continent: u64, id: u16) -> Vec<Tile> {
        crate::astar::area_shore::continent_shore_next_to(self.world, self.manager, AreaHandle::from_u64(continent), id)
            .into_iter()
            .map(|(x, y)| [x, y])
            .collect()
    }
    fn blocked(&mut self, player: Option<PlayerHandle>, unit_type: u32, tile: u64, sim_world: &crate::World) -> bool {
        super::uu_ffi::standing_units(
            &mut super::uu_cases::View(self.world),
            (player, rec::TileSource::Handle(tile)),
            (unit_type as i32, 2),
            false,
            sim_world,
        )
        .finish(sim_world)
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
        crate::units::uu_ffi::tiles_in_radius(self.world, at[0], at[1], 2, true, &mut tiles);
        tiles
    }
    fn line_tiles(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        ee_base::math::u2d::line_tiles(from, to, 1.0)
    }
    fn load_goal_tile(&mut self, unit: Option<UnitHandle>) -> Option<Tile> {
        let goal = UnitQueries { unit, class: None }.resolve(self.world).current_goal();
        if !goal.is_kind(K::kGoalLoadTransport) {
            return None;
        }
        Some(match &goal.record?.state {
            crate::world::GoalKind::Load(load) => load.unit_tile(),
            _ => [0; 2],
        })
    }
    fn cargo(&mut self, unit: Option<UnitHandle>, index: i32) -> Option<UnitHandle> {
        let cargo =
            self.complex(unit).and_then(|u| u.complex.mCargo.get(usize::try_from(index).ok()?)).copied().flatten();
        cargo.and_then(|id| self.world.units().key_of(id))
    }
    fn container(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        self.complex(unit).and_then(|u| u.complex.mContainer).and_then(|id| self.world.units().key_of(id))
    }
    fn waypoints(&mut self, unit: Option<UnitHandle>) -> i32 {
        rec::unit_in(self.world, unit).and_then(|u| u.waypoints.as_deref()).map_or(0, |l| l.len() as i32)
    }
    fn next_waypoint(&mut self, unit: Option<UnitHandle>) -> Ge3DPoint {
        rec::unit_in(self.world, unit)
            .and_then(|u| u.waypoints.as_deref()?.front())
            .map(|w| point(w.location))
            .unwrap_or_default()
    }
    fn queue_goals(&mut self, unit: Option<UnitHandle>, index: i32) -> i32 {
        crate::units::goals::with_queue_in(self.world, unit, index as u32 as usize, |q| q.len()).unwrap_or(0) as i32
    }
    fn goal_kind(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
        use super::uu::PlacementReader;
        super::uu_cases::View(self.world).goal(unit)
    }
}

impl TrHost for ClsGame<'_> {
    fn retry_load(&mut self, plan: &tr::Boarding, sim_world: &crate::World) -> bool {
        super::uu_cases::read_records_in(
            self.owner,
            |v| plan.recheck(&mut TransportView::from_records(v, sim_world), sim_world),
            sim_world,
        )
    }
    fn cargo_trial(&mut self, route: &mut tr::Route, line: bool, sim_world: &crate::World) -> Option<tr::Trial> {
        super::uu_cases::read_records_in(
            self.owner,
            |v| route.trial(&mut TransportView::from_records(v, sim_world), line, sim_world),
            sim_world,
        )
    }

    fn path_length(
        &mut self,
        unit: Option<UnitHandle>,
        tile: &mut Tile,
        walls: bool,
        sim_world: &mut crate::World,
    ) -> f32 {
        // EEGetPathLengthTo(unit, tile, 0x10, walls) (its note included)
        let mut at = [tile[0], tile[1]];
        let length = crate::units::uu_ffi::path_length_to_in(self.owner, unit, &mut at, 0x10, walls, sim_world);
        *tile = [at[0], at[1]];
        length
    }
    fn set_location(&mut self, unit: Option<UnitHandle>, point: Ge3DPoint, sim_world: &mut crate::World) {
        crate::units::u12a_small::game::cu_set_location(
            self.owner,
            UnitHandle::opt_u64(unit),
            point.x,
            point.y,
            point.z,
            false,
            sim_world,
        );
    }
}

impl air::HeightMap for super::uu_cases::View<'_> {
    fn flight_origin(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> (GeTransformation, crate::units::uu_line::CombatCapture) {
        use super::uu::PlacementReader;
        (self.transform(unit), self.capture())
    }
    fn physics_order(&mut self, unit: Option<UnitHandle>) -> u32 {
        rec::unit_in(self.0, unit).map_or(0, |u| u.complex.mCurrentPhysicsOrder)
    }
    fn circle_speeds(&mut self, unit: Option<UnitHandle>) -> (f32, f32) {
        air::turn_speeds_in(self.0, rec::unit_in(self.0, unit))
    }
    fn height_tile(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> u64 {
        use super::uu::PlacementReader;
        let map = self.map_handle();
        self.tile_handle(map, [x, y])
    }
    fn ground_z(&mut self, tile: u64) -> f32 {
        super::uu::PlacementReader::height(self, tile)
    }
    fn mesh_z(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> f32 {
        use super::uu::PlacementReader;
        let map = self.map_handle();
        self.mesh_elevation(map, [x, y])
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
        .into_iter()
        .map(|(x, y)| [x, y])
        .collect()
    }
    fn tiles_near_point(&mut self, point: Ge3DPoint, distance: f32) -> Vec<Tile> {
        let mut tiles = Vec::new();
        super::uu_ffi::tiles_near_point_recorded(self.0, [point.x, point.y, point.z], distance, &mut tiles);
        tiles
    }
}

impl FlightHost for ClsGame<'_> {
    fn flight_turn(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<air::FlightTurn> {
        use super::uu::PlacementReader;
        UnitQueries { unit, class: None }.inspect_link_for(
            self.owner,
            |world, u| {
                let speeds = air::turn_speeds_in(world, u);
                let unit_record = u?;
                let target = unit_record
                    .waypoints
                    .as_deref()
                    .and_then(|l| l.front())
                    .map(|w| w.location)
                    .or_else(|| air::flight_target(world, unit_record))?;
                Some(air::FlightTurn {
                    speeds,
                    target: point(target),
                    location: super::uu_cases::View(world).transform(unit),
                })
            },
            sim_world,
        )
    }
    fn add_waypoint(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        point: Ge3DPoint,
        snap: bool,
        sim_world: &mut crate::World,
    ) {
        crate::units::cls_move_host::ee_units_mv_add_waypoint_at_in(
            self.owner,
            unit,
            point.x,
            point.y,
            point.z,
            u8::from(snap),
            sim_world,
        );
    }
    fn path_toward(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        from: Ge3DPoint,
        to: Ge3DPoint,
        snap: bool,
        sim_world: &mut crate::World,
    ) {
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
            sim_world,
        );
    }
    fn fly_to_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        point: Ge3DPoint,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::uca_air::fly_to_goal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            class,
            UnitHandle::opt_u64(unit),
            [point.x, point.y, point.z],
            sim_world,
        );
        #[cfg(test)]
        let _ = (class, unit, point);
    }
    fn runway_goal(&mut self, unit: Option<UnitHandle>, [x, y]: [f32; 2], sim_world: &mut crate::World) {
        set_flight_goal(self.owner, unit, Ge3DPoint { x, y, z: 0. }, true, sim_world);
    }
}

/// Gate search is read-only, including the region scan and hostility tests.
impl BuildingHost for super::uu_cases::View<'_> {
    fn unit(&mut self, obj: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsUuUnit {
        use super::uu::PlacementReader;
        self.placed(obj, None).0
    }
    fn gate_unit(&mut self, obj: Option<UnitHandle>, _sim_world: &crate::World) -> (EeUnitsUuUnit, bool) {
        use super::uu::PlacementReader;
        self.placed(obj, Some(crate::units::uu::Overlap::Set(crate::units::cls_building::GATE_SET)))
    }
    fn position(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        super::unit_geom::position_of_in(self.0, unit)
    }
    fn units_near(&mut self, point: [f32; 3], radius: f32) -> Vec<u64> {
        use super::uu_ffi::{collect_matching, RegionFilter};
        let mut units = Vec::new();
        collect_matching(
            self.0,
            super::uu_reads::near_rect(point, radius),
            RegionFilter::Near(point, radius),
            &mut units,
        );
        units
    }
    fn enemy(&mut self, player: Option<PlayerHandle>, other_id: i32, _sim_world: &crate::World) -> bool {
        use super::uu::PlacementReader;
        self.hostile(player, other_id)
    }
    fn gate_pieces(&mut self, unit: Option<UnitHandle>) -> [Option<UnitHandle>; 3] {
        use super::uu::PlacementReader;
        let next = self.linked_part(unit, true);
        [unit, next, self.linked_part(next, true)]
    }
}

/// `EEUnitClass::HasArrived` of the naval transport.
pub(super) fn naval_transport_arrived(world: &crate::World, unit: Option<UnitHandle>, value: f32) -> bool {
    tr::naval_has_arrived(&mut TransportView::new(world, world), unit, value, world)
}

/// `EEUnitClass::GetNextFlightState`.
pub fn ee_units_cls_next_flight_state(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> u32 {
    air::next_flight_state(&mut ClsGame::new(owner), unit, sim_world)
}

use crate::units::cls_condition::{self as cond, Answer, CombatKind, CondHost, Member, WaypointCheck};
use crate::units::uai_cond;

pub(super) enum ConditionAction {
    Attack(cond::NearbyRequest),
    Launch(bool),
    Select(Option<UnitClassHandle>),
}
type AttackSearch = (u8, Option<super::uu_search::game::PreparedSearch>);
enum ConditionEffect {
    Attack(Option<crate::ids::GoalId>, Option<Box<AttackSearch>>),
    Launch(uai_cond::Departure),
    Select(super::ucn_noted::Selection),
}
impl ConditionAction {
    fn advance(self, world: &mut crate::World, unit: Option<UnitHandle>) -> ConditionEffect {
        let step = super::step::UnitStep::for_tick(world, unit);
        match self {
            Self::Attack(request) => {
                let source = step.key.and_then(|key| step.world.units().get(key));
                let plan = request.plan(step.world, source);
                ConditionEffect::Attack(request.goal, plan.map(|plan| Box::new(plan.prepare(step))))
            }
            Self::Launch(clearance) => ConditionEffect::Launch(step.departure(clearance)),
            Self::Select(class) => ConditionEffect::Select(super::ucn_noted::Selection::prepare(
                step.world,
                class,
                UnitHandle::opt_u64(unit),
            )),
        }
    }
    pub(super) fn run(self, h: &mut ClsGame<'_>, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        match h.owner.update_in(sim_world, |world| self.advance(world, unit)) {
            ConditionEffect::Attack(goal, search) => {
                let result = search.map(|plan| {
                    let (kind, search) = *plan;
                    (kind, search.and_then(|plan| plan.run(h.owner, unit, sim_world)))
                });
                let result = result.map(|(kind, target)| (kind, UnitHandle::opt_u64(target)));
                uai_cond::attack_nearby(h, UnitHandle::opt_u64(unit), goal, result, sim_world)
            }
            ConditionEffect::Launch(next) => next.finish(h.owner, UnitHandle::opt_u64(unit), sim_world),
            ConditionEffect::Select(next) => next.finish(h.owner, UnitHandle::opt_u64(unit), sim_world),
        }
    }
}

impl CondHost for ClsGame<'_> {
    type TriggerRecords<'w> = cond::Records<'w>;
    fn assess<R>(&mut self, decision: impl FnOnce(&mut Self::TriggerRecords<'_>) -> R, sim_world: &crate::World) -> R {
        super::uu_cases::read_records_in(self.owner, |view| decision(&mut cond::Records::new(view.0)), sim_world)
    }

    fn invoke_goal(
        &mut self,
        unit: Option<UnitHandle>,
        event: u32,
        active: cond::ActiveGoal,
        sim_world: &mut crate::World,
    ) -> bool {
        match active.trigger {
            cond::GoalTrigger::Answered(answer) => answer,
            cond::GoalTrigger::Call(call) => {
                let args = crate::units::rust_goal::GoalArgs::Event(unit, event.into());
                call.invoke_in(self.owner, args, sim_world) != 0
            }
        }
    }
    fn waypoint_step(&mut self, unit: Option<UnitHandle>, check: WaypointCheck, sim_world: &mut crate::World) -> bool {
        crate::units::waypoints::waypoint_step(self.owner, UnitHandle::opt_u64(unit), check, sim_world)
    }
    fn in_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        crate::units::u12a_small::is_in_reach(
            Default::default(),
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            UnitHandle::opt_u64(unit),
            UnitHandle::opt_u64(target),
            sim_world,
        )
    }
    fn can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        crate::combat::cg_query::can_reach_unit(self.owner, unit, target, sim_world)
    }
    fn condition_target(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<UnitHandle> {
        crate::units::cu_world::condition_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            sim_world,
        )
    }
    fn distance_3d(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &crate::World) -> f32 {
        crate::units::uc_rest::game::distance_3d(self.owner, unit, point, sim_world)
    }
    fn conversion_cost(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
        crate::units::uc_host_fwd::conversion_cost_and_trace(self.owner, unit, sim_world).0
    }
    fn hit_distance(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> f32 {
        crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, target, (-10000.0, -10000.0), sim_world)
    }
    fn enemy_in_range(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::combat::cg_query::enemy_within_range_for(self.owner, unit, sim_world)
    }
    fn can_convert(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        crate::units::ucp_people::game::conversion(
            self.owner,
            UnitHandle::opt_u64(unit),
            UnitHandle::opt_u64(target),
            sim_world,
        )
        .0
    }
    fn sunk_top_z(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        UnitQueries { unit, class: None }
            .inspect_target_for(self.owner, crate::units::uai_fwd_view::SinkingModel::read, sim_world)
            .top_z()
    }
    fn drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, [f32; 3]) {
        let (target, point) = uai_cond::drop_location(self, UnitHandle::opt_u64(unit), sim_world);
        (UnitHandle::from_u64(target), point)
    }
    fn obstacle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        uai_cond::obstacle(self.owner, UnitHandle::opt_u64(unit), sim_world)
    }
    fn attack_nearby(
        &mut self,
        unit: Option<UnitHandle>,
        _class: Option<UnitClassHandle>,
        request: cond::NearbyRequest,
        sim_world: &mut crate::World,
    ) -> bool {
        // The timer and target profile refer to the same unit generation.
        // Only a search that ran resets the timer, even if it found no one.
        ConditionAction::Attack(request).run(self, unit, sim_world)
    }
    fn start_next_build(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        uai_cond::start_next_build(self, UnitHandle::opt_u64(unit), sim_world)
    }
    fn member(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        member: Member,
        sim_world: &mut crate::World,
    ) -> bool {
        uai_cond::member(self, UnitHandle::opt_u64(unit), class, member, sim_world)
    }
    fn launch(&mut self, unit: Option<UnitHandle>, clearance: bool, sim_world: &mut crate::World) -> bool {
        ConditionAction::Launch(clearance).run(self, unit, sim_world)
    }
    fn bomb_on_target(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        super::ucn_noted::bomb_on_target(self.owner, UnitQueries { class, unit }, sim_world)
    }
    fn away_from_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool {
        super::ucn_noted::away_from_goal(self.owner, UnitQueries { class, unit }, sim_world)
    }
}

/// Resolve the condition directly, including any shot-specific goal test.
pub fn ee_units_cls_condition(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    event: u32,
    sim_world: &mut crate::World,
) -> i32 {
    use crate::combat::goals::CombatGoal;
    let kind = match cond::condition(&mut ClsGame::new(owner), class, unit, event, sim_world) {
        Answer::Value(value) => return value,
        Answer::Combat(CombatKind::Torpedo) => CombatGoal::Torpedo,
        Answer::Combat(CombatKind::Missile) => CombatGoal::Missile,
        Answer::Combat(CombatKind::Projectile) => CombatGoal::Projectile,
    };
    crate::combat::cg_goal::game::condition_for_owner(
        owner,
        crate::combat::cg_goal::game::GoalConditionCall { kind, unit, event, goal: None, class },
        sim_world,
    )
}

/// `EEUnitClass::BaseEvaluateCondition` (the common answer of the class `class`).
pub fn ee_units_cls_base_condition(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    event: u32,
    sim_world: &mut crate::World,
) -> i32 {
    let mut h = ClsGame::new(owner);
    cond::base(&mut h, class, unit, event, sim_world)
}

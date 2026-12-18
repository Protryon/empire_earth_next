//! Movement and pathfinding for live units.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::units::cls_host::ClsGame;
use crate::units::cls_move::{self as mv, MoveHost};
use crate::units::uu::{EeUnitsUuUnit, UuHost};
use crate::units::uu_ffi;

use crate::units::uu_tiles::Tile;

use crate::units::{goal_obj, rec, waypoints};
fn point(p: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x: p[0], y: p[1], z: p[2] }
}

/// A deck correction and its new route belong to the same aircraft generation.
pub(super) enum RoutePlan {
    Edit(mv::RouteEdit),
    Circle,
    Height(u64, super::cls_carrier::RouteHeight),
    SpaceshipHolding(u64, Ge3DPoint),
    Holding(u64, super::cls_carrier_host::Holding),
    Dock(u64),
    ReturnToAirport(u64),
    Land(super::cls_carrier::Landing),
    OrientAndDock(ee_base::math::types::GeOrientation),
}

impl RoutePlan {
    pub(super) fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
        enum FollowUp {
            Dock(super::ucbd_note::Note),
            Holding(u64, super::cls_carrier_host::HoldingPause),
            CircleDraw(crate::world::game_hooks::PendingDraw),
            NewGoal(Ge3DPoint),
            Fly(u64, Ge3DPoint),
        }
        let mut plan = self;
        loop {
            let follow_up = super::step::UnitStep::for_owner(owner, unit, |mut step| {
                let class = match plan {
                    Self::Holding(class, phase) => {
                        return phase.advance(step, class).map(|pause| FollowUp::Holding(class, pause))
                    }
                    Self::Edit(route) => {
                        route.install(&mut step);
                        return None;
                    }
                    Self::Circle => {
                        if !step.circle_if_reachable() {
                            let draw = match step.world.try_gameplay_draw() {
                                Ok(draw) => draw,
                                Err(wait) => return Some(FollowUp::CircleDraw(wait)),
                            };
                            let plane = step.world.units_mut().get_mut(step.key?)?;
                            super::cls_carrier::CircleSide::from_draw(draw).apply(&mut plane.complex);
                        }
                        return None;
                    }
                    Self::Height(class, mode) => {
                        step.update_route_height(class, mode);
                        return None;
                    }
                    Self::SpaceshipHolding(class, from) => {
                        let home = step.key.and_then(|id| step.world.units().get(id)).and_then(|u| u.complex.mHomeBase);
                        let home = step.world.units().handle_of_opt(home);
                        if step.holding_route(class, from, home) {
                            step.update_route_height(class, super::cls_carrier::RouteHeight::Spaceship);
                        }
                        return None;
                    }
                    Self::Land(landing) => {
                        return landing.install(step).map(FollowUp::NewGoal);
                    }
                    Self::ReturnToAirport(class) => {
                        return step.return_to_airport(class).map(|point| FollowUp::Fly(class, point));
                    }
                    Self::Dock(class) => class,
                    Self::OrientAndDock(orientation) => step.orient_on_deck(orientation),
                };
                let mut note = super::ucn_noted::dock_inputs(step.world, class, unit);
                let to = super::cls_carrier_host::dock_target(&mut step);
                mv::RouteEdit::Flight { from: None, to, snap: true }.install(&mut step);
                if note.is_on() {
                    note.s(step.world, unit);
                }
                Some(FollowUp::Dock(note))
            });
            match follow_up {
                Some(FollowUp::Holding(class, pause)) => {
                    let Some(next) = super::cls_carrier_host::Holding::resume(class, pause, owner, unit) else {
                        return;
                    };
                    plan = next;
                    continue;
                }
                Some(FollowUp::CircleDraw(wait)) => {
                    let Some(draw) = wait.finish(owner) else { return };
                    let side = super::cls_carrier::CircleSide::from_draw(draw);
                    ClsGame::new(owner).edit_cx(unit, |cx| side.apply(cx));
                }
                Some(FollowUp::Dock(note)) => note.commit(),
                Some(FollowUp::NewGoal(deck)) => super::cls_host::set_flight_goal(owner, unit, deck, false),
                Some(FollowUp::Fly(class, point)) => {
                    super::cls_carrier::CarrierHost::fly_to_goal(&mut ClsGame::new(owner), class, point, unit);
                }
                None => {}
            }
            break;
        }
    }
}

impl MoveHost for ClsGame<'_> {
    fn flee_sight(&mut self, unit: u64) -> (Option<f32>, std::sync::Arc<crate::world::game_hooks::SharedWorld>) {
        use super::uu::PlacementReader;
        super::uu_cases::read_records_in(self.owner, |records| {
            let sight = (records.placed(unit, None).0.player_id != 0).then(|| {
                let u = crate::world::UnitView::from_world_handle(records.0, unit).expect("a live unit");
                crate::units::unit_geom::line_of_sight(&u)
            });
            (sight, records.0.shared.clone())
        })
    }
    fn unit(&mut self, obj: u64) -> EeUnitsUuUnit {
        self.queries.unit(obj)
    }
    fn route<R>(&mut self, class: u64, unit: u64, read: impl FnOnce(mv::Route<'_>) -> R) -> R {
        super::unit_queries::UnitQueries { unit, class }
            .inspect_link_for(self.owner, |world, u| read(mv::Route::read(world, class, u)))
    }
    fn melee_approach(&mut self, unit: u64, attack: u64) -> Option<(f32, bool)> {
        rec::with_unit_and_class_in(self.owner, unit, |world, u, cls| {
            let fields = &cls?.fields;
            let record = world.goals().get_raw(attack)?;
            let moving_melee = fields.mIsMelee && u.complex.mVelocity > 0.;
            if !moving_melee || record.kind != crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8 {
                return None;
            }
            let first = match &record.state {
                crate::world::GoalKind::AttackUnit(a) => a.sidestep == 0,
                _ => true,
            };
            Some((fields.mInnerCollisionSphere, first))
        })
        .flatten()
    }
    fn motion<R>(&mut self, obj: u64, f: impl FnOnce(mv::Motion<'_>) -> R) -> Option<R> {
        if obj == 0 {
            return None;
        }
        crate::units::step::UnitStep::for_owner(self.owner, obj, |step| {
            let u = step.world.units_mut().get_mut(step.key?)?;
            Some(f(mv::Motion { tile: [u.rts.mTileX, u.rts.mTileY], record: &u.unit, cx: &mut u.complex }))
        })
    }
    fn path_input(&mut self, unit: u64) -> mv::PathInput {
        rec::with_unit_and_class_in(self.owner, unit, |world, u, class| mv::PathInput {
            goal: u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw),
            attack: u.complex.mActiveGoal.map_or(0, crate::ids::GoalId::to_raw),
            position: point(crate::units::unit_geom::position_of_in(world, unit)),
            radius: class.map_or(0., |c| c.fields.mInnerCollisionSphere),
        })
        .expect("a live unit")
    }
    fn unit_tile(&mut self, obj: u64) -> Tile {
        rec::with_unit_in(self.owner, obj, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or([0, 0])
    }
    fn location(&mut self, unit: u64) -> GeTransformation {
        self.queries.location(unit)
    }
    fn occupants(&mut self, at: Tile) -> Option<Vec<u64>> {
        use super::uu::PlacementRead;
        self.queries.read_placement(|reader| {
            let map = reader.map_handle();
            let tile = reader.tile_handle(map, at);
            (tile != 0).then(|| reader.tile_occupants(tile))
        })
    }
    fn passable_by(&mut self, obj: u64, by: u64) -> bool {
        use super::uu::PlacementRead;
        self.queries.read_placement(|view| view.passable(obj, by))
    }
    fn can_stand_on(&mut self, tile: Tile, unit: u64) -> bool {
        uu_ffi::can_stand_on_in(self.owner, tile, unit)
    }
    fn tile_top_above(&mut self, x: i32, y: i32) -> bool {
        uu_ffi::tile_top_above_in(self.owner, [x, y], 0.0, true).0
    }
    fn unit_tiles(&mut self, unit: u64, margin: f32) -> Vec<Tile> {
        // `EEGetUnitTiles` (53) on an empty vector, noted as its entry point notes it
        crate::units::uu_ffi::unit_tiles_in(self.owner, unit, margin)
    }
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile> {
        self.queries.tile_line(capture, from, to, ends, thin)
    }
    fn move_in_direction(
        &mut self,
        recording: &crate::app::capture::Recording,
        x: f32,
        y: f32,
        direction: i32,
        distance: i32,
    ) -> [f32; 2] {
        uu_ffi::move_in_direction(recording, x, y, direction, distance)
    }
    fn turn_away(&mut self, shared: &crate::world::game_hooks::SharedWorld, direction: i32, spread: bool) -> i32 {
        uu_ffi::ee_units_uu_turn_away(shared, direction, i32::from(spread))
    }
    fn pursuer_of(&mut self, unit: u64) -> u64 {
        crate::units::uu_search::game::pursuer_of_in(self.owner, unit)
    }
    fn direction_to(&mut self, recording: &crate::app::capture::Recording, from: u64, to: u64) -> i32 {
        // `EEGetDirectionTo` of the two units' tiles (its UUNT note)
        let (a, b) = super::uu_cases::read_records_in(self.owner, |reader| {
            let tile = |unit| rec::unit_in(reader.0, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            (tile(from), tile(to))
        });
        uu_ffi::tile_direction(recording, a, b)
    }
    fn random_1_2(&mut self, random: &ee_base::random::RandomStream) -> i32 {
        random.generate_int(1, 2)
    }
    fn goal(&mut self, unit: u64) -> u64 {
        crate::units::cls_host::current_goal(self.owner, unit)
    }
    fn detour(
        &mut self,
        (class, unit): (u64, u64),
        count: i32,
    ) -> (i32, Option<mv::Obstacle>, crate::units::uu_line::CombatCapture) {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, u| {
            let index = mv::Route::read(world, class, u).bounded_index(count);
            let blocker = u.and_then(|u| world.units().get(u.complex.mBlockingUnit?));
            let obstacle = blocker.map(|b| {
                let radius =
                    b.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0., |c| c.fields.mInnerCollisionSphere);
                if radius >= 2. {
                    mv::Obstacle::Footprint(b.as_handle())
                } else {
                    mv::Obstacle::One([b.rts.mTileX, b.rts.mTileY])
                }
            });
            (index, obstacle, crate::units::uu_line::CombatCapture::new(&world.shared.recording))
        })
    }
    fn last_attacker(&mut self, unit: u64) -> u64 {
        crate::units::unit_queries::UnitQueries { unit, class: 0 }
            .inspect_link_for(self.owner, |w, u| w.units().handle_of_opt(u.and_then(|u| u.complex.mLastAttacker)))
    }
    fn clear_last_attacker(&mut self, unit: u64) {
        let attacker = self.last_attacker(unit);
        if attacker != 0 {
            crate::units::cu_fwd_view::release_unit_ref_in(self.owner, attacker);
        }
        self.edit_cx(unit, |cx| cx.mLastAttacker = None);
    }
    fn begin_route(&mut self, (class, unit): (u64, u64), attack: u64) -> (i32, Option<Ge3DPoint>) {
        super::step::UnitStep::for_owner(self.owner, unit, |step| step.begin_route(class, attack))
    }
    fn goal_location(&mut self, goal: u64) -> Ge3DPoint {
        let mut p = [0.; 3];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Location,
            goal,
            0,
            &mut p,
            true,
        );
        point(p)
    }
    fn goal_destination(&mut self, goal: u64, unit: u64, from: Ge3DPoint) -> Ge3DPoint {
        let mut p = [from.x, from.y, from.z];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Destination,
            goal,
            unit,
            &mut p,
            true,
        );
        point(p)
    }
    fn sidestep(&mut self, attack: u64, change: crate::combat::goal_attack::Sidestep) {
        use goal_obj::GoalMutation;
        (attack, change).commit_for(self.owner);
    }
    fn retarget_candidate(&mut self, attack: u64, goal: u64) -> Option<u64> {
        super::uu_cases::read_records_in(self.owner, |view| mv::retarget_candidate(view.0, attack, goal))
    }
    fn stop_and_check_wood(&mut self, unit: u64, goal: u64) -> bool {
        // The blocker callback may have changed the unit. The movement
        // decision still uses the original goal generation.
        crate::units::step::UnitStep::for_owner(self.owner, unit, |step| {
            if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                mv::Motion { tile: [u.rts.mTileX, u.rts.mTileY], record: &u.unit, cx: &mut u.complex }
                    .stop_for_collision();
            }
            const RESOURCE_WOOD: u32 = 3;
            let link = goal_obj::GoalLink::read(step.world, crate::ids::GoalId::from_raw(goal));
            link.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalGather)
                && step
                    .world
                    .units()
                    .get_by_handle(link.gather_resource())
                    .is_some_and(|u| u.unit.mResourceType == RESOURCE_WOOD)
        })
    }
    fn ignore_target(&mut self, unit: u64, target: u64) {
        crate::units::cu_small::ignore_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            target,
        );
    }
    fn melee_retarget(&mut self, unit: u64, target: u64, attack: u64) -> bool {
        // units round 19 (was the C++ case over EEFOFindNewTargetInMeleeRange): `EEFindNewTarget(the melee screen of
        // (unit, target), attack, unit, its tile, 1, target && target's class mIsWall, 1)`
        use crate::units::uu_search::{game::ScreenedSearch, TargetScreen};
        let range = crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, target, (-10000.0, -10000.0));
        let (search, wall) = super::uu_cases::read_records_in(self.owner, |view| {
            let world = view.0;
            let tile = rec::unit_in(world, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            let wall = rec::unit_in(world, target)
                .and_then(|u| world.class(u.unit.mUnitClass?))
                .is_some_and(|c| c.fields.mIsWall);
            (ScreenedSearch::around(world, tile, 1), wall)
        });
        search.run(self.owner, TargetScreen::Melee { unit, range }, attack, unit, wall)
    }
    fn set_blocking_unit(&mut self, unit: u64, blocker: u64) {
        crate::units::cu_world::set_blocking_unit(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            blocker,
        );
    }
    fn drop_path(&mut self, unit: u64) {
        waypoints::drop_path(self.owner, unit);
    }
    fn install_route(&mut self, unit: u64, route: mv::RouteEdit) {
        RoutePlan::Edit(route).apply(self.owner, unit);
    }
    fn find_bounded_path(&mut self, unit: u64, to: Tile) -> Vec<Ge3DPoint> {
        let (map, kind, from) =
            super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, u| {
                let at = u.map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
                let domains = u.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mDomains);
                (world.map().map_or(0, |m| m.as_handle()), mv::bounded_kind(domains), at)
            });
        let (_, path) =
            crate::astar::pm_entry::find_bounded_path(self.owner, unit, map, kind, from, (to[0], to[1]), 50);
        path.iter().map(|p| Ge3DPoint { x: p.x, y: p.y, z: p.z }).collect()
    }
    fn start_action(&mut self, unit: u64, action: i32) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            i64::from(action),
        );
    }
    fn action_changed(&mut self, class: u64, unit: u64) {
        crate::units::uck_kinds::game::action_changed_in(self.owner, class, unit);
    }
    fn route_to_goal(&mut self, (class, unit): (u64, u64), goal: u64, point: Ge3DPoint) {
        use crate::astar::modifier_obj::GraphPlanner;
        use crate::astar::pm::PathCall;
        use crate::units::step::UnitStep;
        crate::astar::pm::issue_order(
            self.owner,
            |world| {
                let mut step = UnitStep::for_tick(world, unit);
                let location = step.path_start_location(class)?;
                let Some(to) = mv::destination_tile(&location, point) else {
                    return Some(PathCall::CancelPaths { unit, auto_paths: true });
                };
                let (origin, mv::PathOptions { revs, graph, arg8 }) = step.begin_path_request(goal, &location);
                let (from, modifier) = match origin {
                    mv::PathOrigin::Ready(tile) => (tile, None),
                    mv::PathOrigin::CheckAvoidance(player) => {
                        let player = step.world.player_by_handle(player).expect("live computer player");
                        let modifier = crate::cp::player_game::avoids_enemies_in(step.world, player, unit)
                            .then(|| GraphPlanner::enemy_avoidance(player.raw_id()));
                        (step.finish_path_request(goal), modifier)
                    }
                };
                Some(PathCall::RequestUnitPath {
                    unit,
                    from,
                    to: (to[0], to[1]),
                    unlimited: false,
                    revs: i64::from(revs),
                    graph,
                    modifier,
                    arg8,
                })
            },
            |world| UnitStep::for_tick(world, unit).finish_goal_route(),
        );
    }
    fn flee_goal(&mut self, unit: u64, to: [f32; 2], previous: u64) {
        use goal_obj::GoalMutation;
        let (goal, keep) = mv::FleeGoal { previous, to }.commit_for(self.owner);
        crate::units::goals::unit_set_goal_in(
            self.owner,
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
            keep,
        );
    }
}

/// `EEUnitClass::FindPath(unit)`.
pub fn ee_units_mv_find_path(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::find_path(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::NextWaypoint(unit)`.
pub fn ee_units_mv_next_waypoint(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::next_waypoint(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::AddWaypointAt(unit, x, y, z, snap)`.
pub fn ee_units_mv_add_waypoint_at_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    x: f32,
    y: f32,
    z: f32,
    snap: u8,
) {
    mv::add_waypoint_at(&mut ClsGame::new(owner), unit, x, y, z, snap != 0);
}

/// `EEUnitClass::PathToward(unit, from, to, snap)` (the points' x, y, z).
#[allow(clippy::too_many_arguments)] // the two points' coordinates
pub fn ee_units_mv_path_toward_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    fx: f32,
    fy: f32,
    fz: f32,
    tx: f32,
    ty: f32,
    tz: f32,
    snap: u8,
) {
    let (from, to) = (Ge3DPoint { x: fx, y: fy, z: fz }, Ge3DPoint { x: tx, y: ty, z: tz });
    mv::path_toward(&mut ClsGame::new(owner), unit, from, to, snap != 0);
}

/// `EEUnitClass::PathToGoal(unit)`.
pub fn ee_units_mv_path_to_goal(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::path_to_goal(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::Flee(unit)`.
pub fn ee_units_mv_flee(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::flee(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::FleeAttacker(unit)`.
pub fn ee_units_mv_flee_attacker(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    mv::flee_attacker(&mut ClsGame::new(owner), class, unit);
}

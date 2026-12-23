//! Movement and pathfinding for live units.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitClassHandle};
use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::units::cls_host::ClsGame;
use crate::units::cls_move::{self as mv, MoveHost};
use crate::units::uu::{EeUnitsUuUnit, UuHost};
use crate::units::uu_ffi;

use crate::units::uu_tiles::Tile;

use crate::units::{goal_obj, rec};
fn point(p: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x: p[0], y: p[1], z: p[2] }
}

/// Apply route edits and collision responses until a callback needs the world.
pub(super) enum RoutePlan {
    Edit(mv::RouteEdit),
    Motion(mv::MotionChange),
    Centre,
    Escape,
    Approach {
        class: Option<UnitClassHandle>,
        altitude: super::landing::Altitude,
        from: [f32; 3],
        target: [f32; 3],
        snap: bool,
    },
    FlyOff {
        class: Option<UnitClassHandle>,
        point: [f32; 2],
    },
    CircleSide(super::cls_carrier::CircleSide),
    PathToGoal(Option<UnitClassHandle>),
    Airfield(Option<UnitClassHandle>, super::ucn_noted::Flight),
    FailedDetour(Option<GoalId>, Option<super::cu_body::LinkDrain>),
    Circle,
    Height(Option<UnitClassHandle>, super::cls_carrier::RouteHeight),
    SpaceshipHolding(Option<UnitClassHandle>, Ge3DPoint),
    Holding(Option<UnitClassHandle>, super::cls_carrier_host::Holding),
    Dock(Option<UnitClassHandle>),
    ReturnToAirport(Option<UnitClassHandle>),
    Land(super::cls_carrier::Landing),
    OrientAndDock(ee_base::math::types::GeOrientation),
}

enum FollowUp {
    Escape(GoalId),
    Destination(Option<UnitClassHandle>, Option<GoalId>),
    Centre(super::uc_create::CentreMove),
    Airfield(Option<UnitClassHandle>, super::ucn_noted::Flight, super::ucn_noted::FlightPlan),
    Dock(super::ucbd_note::Note),
    Blocker(Option<GoalId>, super::cu_body::LinkDrain, super::step::FinalRelease),
    Collision(i32),
    Holding(Option<UnitClassHandle>, super::cls_carrier_host::HoldingPause),
    CircleDraw(crate::world::game_hooks::PendingDraw),
    NewGoal(Ge3DPoint),
    Fly(Option<UnitClassHandle>, Ge3DPoint),
}
impl RoutePlan {
    fn advance(self, world: &mut crate::World, unit: u64) -> Option<FollowUp> {
        let mut step = super::step::UnitStep::for_tick(world, unit);
        let class = match self {
            Self::Airfield(class, flight) => {
                return Some(FollowUp::Airfield(class, flight, flight.prepare(step, class)))
            }
            Self::Motion(change) => {
                change.apply(step.motion()?.cx);
                return None;
            }
            Self::Centre => return Some(FollowUp::Centre(step.centre_move())),
            Self::Escape => {
                let [x, y] = uu_ffi::computer_escape_point(step.world, crate::ids::UnitHandle::from_u64(unit))?;
                step.drop_path();
                let goal = super::goal_obj::GoalSeed::Location(super::location::EeUnitsLocationGoal {
                    location: [x, y, 0.],
                    forced_move: true,
                    ..Default::default()
                })
                .insert_in(step.world, false)
                .expect("a location needs no targets");
                return Some(FollowUp::Escape(goal));
            }
            Self::PathToGoal(class) => {
                let goal = step.key.and_then(|id| step.world.units().get(id)).and_then(|u| u.complex.mGoalState);
                step.drop_path();
                return Some(FollowUp::Destination(class, goal));
            }
            Self::CircleSide(side) => {
                side.apply(step.motion()?.cx);
                return None;
            }
            Self::Approach { class, altitude, from, mut target, snap } => {
                altitude.apply(step.world, class, &mut target);
                step.landing_point(&mut target);
                mv::RouteEdit::Flight { from: Some(point(from)), to: point(target), snap }.install(&mut step);
                return None;
            }
            Self::FlyOff { class, point: [x, y] } => {
                step.drop_path();
                let z = super::uc_create::ClassProfile::in_world(step.world, class).unwrap_or_default().cruise;
                mv::RouteEdit::Flight { from: None, to: Ge3DPoint::new(x, y, z), snap: true }.install(&mut step);
                return None;
            }

            Self::Holding(class, phase) => {
                return phase.advance(step, class).map(|pause| FollowUp::Holding(class, pause))
            }
            Self::FailedDetour(goal, resume) => {
                return match step.failed_detour(goal, resume) {
                    Ok(action) => action.map(FollowUp::Collision),
                    Err((drain, last)) => Some(FollowUp::Blocker(goal, drain, last)),
                };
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
    }

    pub(super) fn apply(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        sim_world: &mut crate::World,
    ) {
        let mut plan = self;
        loop {
            let follow_up = owner.update_in(sim_world, |world| plan.advance(world, unit));
            match follow_up {
                Some(FollowUp::Escape(goal)) => {
                    super::uc_create::start_escape(
                        &mut super::uc_body::game::Game::for_owner(owner),
                        crate::ids::UnitHandle::from_u64(unit),
                        goal,
                        sim_world,
                    );
                }
                Some(FollowUp::Airfield(class, flight, start)) => start.finish(owner, class, unit, flight, sim_world),
                Some(FollowUp::Centre(action)) => match action {
                    super::uc_create::CentreMove::Step(t) => {
                        super::uu_body::game::update_tile(
                            owner,
                            crate::ids::UnitHandle::from_u64(unit),
                            &t.m,
                            sim_world,
                        );
                    }
                    super::uc_create::CentreMove::Assign(goal) => super::goals::unit_set_goal_in(
                        owner,
                        unit,
                        super::goals::QueueEntry { index: 0, goal: Some(goal) },
                        false,
                        sim_world,
                    ),
                },
                Some(FollowUp::Destination(class, goal)) => {
                    let mut host = ClsGame::new(owner);
                    let target = host.goal_destination(goal, unit, Ge3DPoint::default(), sim_world);
                    host.route_to_goal((class, unit), goal, target, sim_world);
                }
                Some(FollowUp::Holding(class, pause)) => {
                    let Some(next) = super::cls_carrier_host::Holding::resume(class, pause, owner, unit, sim_world)
                    else {
                        return;
                    };
                    plan = next;
                    continue;
                }
                Some(FollowUp::Blocker(goal, drain, last)) => {
                    last.finish(owner, sim_world);
                    plan = Self::FailedDetour(goal, Some(drain));
                    continue;
                }
                Some(FollowUp::Collision(action)) => {
                    mv::collision_action(&mut ClsGame::new(owner), unit, action, sim_world)
                }
                Some(FollowUp::CircleDraw(wait)) => {
                    let Some(draw) = wait.finish(owner, sim_world) else { return };
                    let side = super::cls_carrier::CircleSide::from_draw(draw);
                    plan = Self::CircleSide(side);
                    continue;
                }
                Some(FollowUp::Dock(note)) => note.commit(sim_world),
                Some(FollowUp::NewGoal(deck)) => super::cls_host::set_flight_goal(owner, unit, deck, false, sim_world),
                Some(FollowUp::Fly(class, point)) => {
                    super::cls_carrier::CarrierHost::fly_to_goal(
                        &mut ClsGame::new(owner),
                        class,
                        point,
                        unit,
                        sim_world,
                    );
                }
                None => {}
            }
            break;
        }
    }
}

impl MoveHost for ClsGame<'_> {
    fn escape(&mut self, unit: u64, enemy: u64, sim_world: &mut crate::World) -> Option<mv::Escape> {
        mv::Escape::plan(self.owner, unit, enemy, sim_world)
    }
    fn unit(&mut self, obj: u64, sim_world: &crate::World) -> EeUnitsUuUnit {
        self.queries.unit(crate::ids::UnitHandle::from_u64(obj), sim_world)
    }
    fn route<R>(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: u64,
        read: impl FnOnce(mv::Route<'_>) -> R,
        sim_world: &crate::World,
    ) -> R {
        super::unit_queries::UnitQueries { unit, class }.inspect_link_for(
            self.owner,
            |world, u| read(mv::Route::read(world, class, u)),
            sim_world,
        )
    }
    fn start_detour(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, u64),
        attack: Option<GoalId>,
        approach: Option<(Option<GoalId>, Ge3DPoint, Ge3DPoint)>,
        sim_world: &mut crate::World,
    ) -> mv::DetourStart {
        // Goal-location callbacks precede this edit. Only a first sidestep
        // needs to leave the arena before resetting the attack and reading the path.
        self.owner.update_in(sim_world, |world| {
            let mut step = super::step::UnitStep::for_tick(world, unit);
            if let Some((path_goal, position, target)) = approach {
                if let Some((u, Some(class))) = rec::unit_and_class_in(step.world, unit) {
                    let sphere = class.fields.mInnerCollisionSphere;
                    let range = sphere + sphere + 5.;
                    if class.fields.mIsMelee
                        && u.complex.mVelocity > 0.
                        && target.x > 0.1
                        && position.distance_to_squared(target) < range * range
                    {
                        if let Some(goal) = step
                            .world
                            .goals()
                            .get(attack)
                            .filter(|g| g.kind == crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8)
                        {
                            let first = match &goal.state {
                                crate::world::GoalKind::AttackUnit(a) => a.sidestep == 0,
                                _ => true,
                            };
                            step.drop_path();
                            if first {
                                return mv::DetourStart::Sidestep(mv::retarget_candidate(
                                    step.world, attack, path_goal,
                                ));
                            }
                        }
                    }
                }
            }
            let (count, first) = step.begin_route(class, attack);
            mv::DetourStart::Route(count, first)
        })
    }
    fn change_motion(&mut self, unit: u64, change: mv::MotionChange, sim_world: &mut crate::World) {
        RoutePlan::Motion(change).apply(self.owner, unit, sim_world);
    }
    fn path_input(&mut self, unit: u64, sim_world: &crate::World) -> mv::PathInput {
        rec::with_unit_and_class_in(
            self.owner,
            unit,
            |world, u, class| mv::PathInput {
                goal: u.complex.mGoalState,
                attack: u.complex.mActiveGoal,
                position: point(crate::units::unit_geom::position_of_in(world, unit)),
                radius: class.map_or(0., |c| c.fields.mInnerCollisionSphere),
            },
            sim_world,
        )
        .expect("a live unit")
    }
    fn unit_tile(&mut self, obj: u64, sim_world: &crate::World) -> Tile {
        rec::with_unit_in(self.owner, obj, |u| [u.rts.mTileX, u.rts.mTileY], sim_world).unwrap_or([0, 0])
    }
    fn location(&mut self, unit: u64, sim_world: &crate::World) -> GeTransformation {
        self.queries.location(crate::ids::UnitHandle::from_u64(unit), sim_world)
    }
    fn occupants(&mut self, at: Tile, sim_world: &crate::World) -> Option<Vec<u64>> {
        use super::uu::PlacementRead;
        self.queries.read_placement(
            |reader| {
                let map = reader.map_handle();
                let tile = reader.tile_handle(map, at);
                (tile != 0).then(|| reader.tile_occupants(tile))
            },
            sim_world,
        )
    }
    fn passable_by(&mut self, obj: u64, by: u64, sim_world: &crate::World) -> bool {
        use super::uu::PlacementRead;
        self.queries.read_placement(
            |view| view.passable(crate::ids::UnitHandle::from_u64(obj), crate::ids::UnitHandle::from_u64(by)),
            sim_world,
        )
    }
    fn can_stand_on(&mut self, tile: Tile, unit: u64, sim_world: &crate::World) -> bool {
        uu_ffi::can_stand_on_in(self.owner, tile, crate::ids::UnitHandle::from_u64(unit), sim_world)
    }
    fn tile_top_above(&mut self, x: i32, y: i32, sim_world: &crate::World) -> bool {
        uu_ffi::tile_top_above_in(self.owner, [x, y], 0.0, true, sim_world).0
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
        x: f32,
        y: f32,
        direction: i32,
        distance: i32,
        sim_world: &crate::World,
    ) -> [f32; 2] {
        uu_ffi::move_in_direction(sim_world, x, y, direction, distance)
    }
    fn pursuer_of(&mut self, unit: u64, sim_world: &crate::World) -> u64 {
        crate::ids::UnitHandle::opt_u64(crate::units::uu_search::game::pursuer_of_in(
            self.owner,
            crate::ids::UnitHandle::from_u64(unit),
            sim_world,
        ))
    }
    fn goal(&mut self, unit: u64, sim_world: &crate::World) -> Option<GoalId> {
        crate::units::cls_host::current_goal(self.owner, unit, sim_world)
    }
    fn arrival_or_detour(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, u64),
        count: i32,
        tile: Tile,
        sim_world: &mut crate::World,
    ) -> Option<(i32, crate::units::uu_line::CombatCapture)> {
        // Destination callbacks may have replaced the path. Keep the original count.
        self.owner.update_in(sim_world, |world| {
            let mut step = super::step::UnitStep::for_tick(world, unit);
            if step.motion().map_or(tile == [0, 0], |motion| motion.begin_detour(tile)) {
                return None;
            }
            // The blocker and its footprint are both simulation data. Record
            // the footprint before appending its tiles to the bounded path.
            let world = &*step.world;
            let u = rec::unit_in(world, unit);
            let index = mv::Route::read(world, class, u).bounded_index(count);
            let blocker = u.and_then(|u| world.units().get(u.complex.mBlockingUnit?));
            let (single, footprint) = if let Some(b) = blocker {
                let radius =
                    b.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0., |c| c.fields.mInnerCollisionSphere);
                if radius >= 2. {
                    (None, uu_ffi::unit_tiles_matching(world, b.key(), 0., None))
                } else {
                    (Some([b.rts.mTileX, b.rts.mTileY]), Vec::new())
                }
            } else {
                (None, Vec::new())
            };
            let capture = crate::units::uu_line::CombatCapture::new(&world.shared.recording);
            if let Some(motion) = step.motion() {
                mv::MotionChange::Blocked { single, footprint }.apply(motion.cx);
            }
            Some((index, capture))
        })
    }
    fn goal_and_attacker(&mut self, unit: u64, sim_world: &crate::World) -> (Option<GoalId>, u64) {
        super::unit_queries::UnitQueries { unit, class: None }.inspect_link_for(
            self.owner,
            |world, u| {
                let Some(u) = u else { return (None, 0) };
                let goal = u.complex.mGoalState;
                (goal, world.units().handle_of_opt(u.complex.mLastAttacker))
            },
            sim_world,
        )
    }
    fn clear_last_attacker(&mut self, unit: u64, sim_world: &mut crate::World) {
        use super::cu_body::{game::Game, release_links, LinkSlot};
        release_links(
            &mut Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(unit),
            &[LinkSlot::LastAttacker],
            sim_world,
        );
    }
    fn goal_location(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Ge3DPoint {
        let mut p = [0.; 3];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Location,
            goal,
            None,
            &mut p,
            true,
            sim_world,
        );
        point(p)
    }
    fn goal_destination(
        &mut self,
        goal: Option<GoalId>,
        unit: u64,
        from: Ge3DPoint,
        sim_world: &mut crate::World,
    ) -> Ge3DPoint {
        let mut p = [from.x, from.y, from.z];
        crate::units::goal_calls::goal_point_in(
            self.owner,
            crate::units::rust_goal::GoalAction::Destination,
            goal,
            crate::ids::UnitHandle::from_u64(unit),
            &mut p,
            true,
            sim_world,
        );
        point(p)
    }
    fn sidestep(
        &mut self,
        attack: Option<GoalId>,
        change: crate::combat::goal_attack::Sidestep,
        sim_world: &mut crate::World,
    ) {
        use goal_obj::GoalMutation;
        (attack, change).commit_for(self.owner, sim_world);
    }
    fn failed_detour(&mut self, unit: u64, goal: Option<GoalId>, sim_world: &mut crate::World) {
        RoutePlan::FailedDetour(goal, None).apply(self.owner, unit, sim_world);
    }
    fn ignore_target(&mut self, unit: u64, target: u64, sim_world: &mut crate::World) {
        crate::units::cu_small::ignore_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(unit),
            crate::ids::UnitHandle::from_u64(target),
            sim_world,
        );
    }
    fn melee_retarget(&mut self, unit: u64, target: u64, attack: Option<GoalId>, sim_world: &mut crate::World) -> bool {
        // units round 19 (was the C++ case over EEFOFindNewTargetInMeleeRange): `EEFindNewTarget(the melee screen of
        // (unit, target), attack, unit, its tile, 1, target && target's class mIsWall, 1)`
        use crate::units::uu_search::{game::ScreenedSearch, TargetScreen};
        let range = crate::combat::cg_query::hit_distance_squared_for(
            self.owner,
            crate::ids::UnitHandle::from_u64(unit),
            crate::ids::UnitHandle::from_u64(target),
            (-10000.0, -10000.0),
            sim_world,
        );
        let (search, wall) = super::uu_cases::read_records_in(
            self.owner,
            |view| {
                let world = view.0;
                let tile = rec::unit_in(world, unit).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
                let wall = rec::unit_in(world, target)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .is_some_and(|c| c.fields.mIsWall);
                (ScreenedSearch::around(world, tile, 1), wall)
            },
            sim_world,
        );
        search.run(
            self.owner,
            TargetScreen::Melee { unit: crate::ids::UnitHandle::from_u64(unit), range },
            attack,
            crate::ids::UnitHandle::from_u64(unit),
            wall,
            sim_world,
        )
    }
    fn set_blocking_unit(&mut self, unit: u64, blocker: u64, sim_world: &mut crate::World) {
        crate::units::cu_world::set_blocking_unit(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(unit),
            crate::ids::UnitHandle::from_u64(blocker),
            sim_world,
        );
    }
    fn install_route(&mut self, unit: u64, route: mv::RouteEdit, sim_world: &mut crate::World) {
        RoutePlan::Edit(route).apply(self.owner, unit, sim_world);
    }
    fn find_bounded_path(&mut self, unit: u64, to: Tile, sim_world: &mut crate::World) -> Vec<Ge3DPoint> {
        let (map, kind, from, limit) = super::unit_queries::UnitQueries { unit, class: None }.inspect_link_for(
            self.owner,
            |world, u| {
                let at = u.map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
                let domains = u.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mDomains);
                let limit = u.map_or(50, |u| {
                    mv::detour_limit(domains, u.complex.mCollisionState, u.waypoints.as_deref().map_or(0, |p| p.len()))
                });
                (world.map().map_or(0, |m| m.as_handle()), mv::bounded_kind(domains), at, limit)
            },
            sim_world,
        );
        let (_, path) = crate::astar::pm_entry::find_bounded_path(
            self.owner,
            crate::ids::UnitHandle::from_u64(unit),
            map,
            kind,
            from,
            (to[0], to[1]),
            limit,
            sim_world,
        );
        path.iter().map(|p| Ge3DPoint { x: p.x, y: p.y, z: p.z }).collect()
    }
    fn start_action(&mut self, unit: u64, action: i32, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            crate::ids::UnitHandle::from_u64(unit),
            i64::from(action),
            sim_world,
        );
    }
    fn action_changed(&mut self, class: Option<UnitClassHandle>, unit: u64, sim_world: &mut crate::World) {
        crate::units::uck_kinds::game::action_changed_in(self.owner, class, unit, sim_world);
    }
    fn route_to_goal(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, u64),
        goal: Option<GoalId>,
        point: Ge3DPoint,
        sim_world: &mut crate::World,
    ) {
        use crate::astar::modifier_obj::GraphPlanner;
        use crate::astar::pm::PathCall;
        use crate::units::step::UnitStep;
        crate::astar::pm::issue_order(
            self.owner,
            |world| {
                let walker = crate::ids::UnitHandle::from_u64(unit);
                let mut step = UnitStep::for_tick(world, unit);
                let location = step.path_start_location(class)?;
                let Some(to) = mv::destination_tile(&location, point) else {
                    return Some(PathCall::CancelPaths { unit: walker, auto_paths: true });
                };
                let (origin, mv::PathOptions { revs, graph, arg8 }) = step.begin_path_request(goal, &location);
                let (from, modifier) = match origin {
                    mv::PathOrigin::Ready(tile) => (tile, None),
                    mv::PathOrigin::CheckAvoidance(player) => {
                        let player = step.world.player_by_handle(player).expect("live computer player");
                        let modifier = walker
                            .is_some_and(|unit| crate::cp::player_game::avoids_enemies_in(step.world, player, unit))
                            .then(|| GraphPlanner::enemy_avoidance(player.raw_id()));
                        (step.finish_path_request(goal), modifier)
                    }
                };
                Some(PathCall::RequestUnitPath {
                    unit: walker,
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
            sim_world,
        );
    }
    fn flee_goal(&mut self, unit: u64, to: [f32; 2], previous: Option<GoalId>, sim_world: &mut crate::World) {
        use goal_obj::GoalMutation;
        let (goal, keep) = mv::FleeGoal { previous, to }.commit_for(self.owner, sim_world);
        crate::units::goals::unit_set_goal_in(
            self.owner,
            unit,
            crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
            keep,
            sim_world,
        );
    }
}

/// `EEUnitClass::FindPath(unit)`.
pub fn ee_units_mv_find_path(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    mv::find_path(&mut ClsGame::new(owner), class, unit, sim_world);
}

/// `EEUnitClass::NextWaypoint(unit)`.
pub fn ee_units_mv_next_waypoint(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    mv::next_waypoint(&mut ClsGame::new(owner), class, unit, sim_world);
}

/// `EEUnitClass::AddWaypointAt(unit, x, y, z, snap)`.
pub fn ee_units_mv_add_waypoint_at_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    x: f32,
    y: f32,
    z: f32,
    snap: u8,
    sim_world: &mut crate::World,
) {
    mv::add_waypoint_at(&mut ClsGame::new(owner), unit, x, y, z, snap != 0, sim_world);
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
    sim_world: &mut crate::World,
) {
    let (from, to) = (Ge3DPoint { x: fx, y: fy, z: fz }, Ge3DPoint { x: tx, y: ty, z: tz });
    mv::path_toward(&mut ClsGame::new(owner), unit, from, to, snap != 0, sim_world);
}

/// `EEUnitClass::PathToGoal(unit)`.
pub fn ee_units_mv_path_to_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    RoutePlan::PathToGoal(class).apply(owner, unit, sim_world);
}

/// `EEUnitClass::Flee(unit)`.
pub fn ee_units_mv_flee(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    mv::flee(&mut ClsGame::new(owner), class, unit, sim_world);
}

/// `EEUnitClass::FleeAttacker(unit)`.
pub fn ee_units_mv_flee_attacker(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: Option<UnitClassHandle>,
    unit: u64,
    sim_world: &mut crate::World,
) {
    mv::flee_attacker(&mut ClsGame::new(owner), class, unit, sim_world);
}

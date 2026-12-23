//! The movement bodies of `EEUnitClass` (the unit classes cluster, round 1; EEUnitClass.cpp until this round):
//! `FindPath` (the melee sidestep, the bounded path toward the next waypoints), the class's `NextWaypoint` (the
//! blocked-tile and cut-corner tests), `PathToGoal`, `PathToward`, `AddWaypointAt`, `BaseHasArrived`, `Flee` and
//! `FleeAttacker`. The C++ members are one-line calls of the entry points in cls_move_host.rs.
//!
//! The world is the [`MoveHost`]: the unit's and class's plain members are read (and the plain stores the C++ made
//! on them written) in place on the records their objects derive from ([`EeUnitsUuUnit`]), never across a host call;
//! the unit utilities the C++ called (`EECanStandOn`, `EEIsTileTopAbove`, `EEGetUnitTiles`, `EEGetTileLine`,
//! `EEMoveInDirection`, `EETurnAway`) are the same Rust entry points with their UUTL notes; everything else (the
//! goals, the waypoints, the path manager, the random draws, the actions) is a host question or statement, asked in
//! the C++'s order.
//!
//! Determinism (RUST_PLAN 2.1): the C++'s float operations in order, `long` as `i32`, `UMFloor` and
//! `UMFloorUnsigned` as ee_base's, `UMFloatToLong` as `lrintf`.

// The C++'s negated float comparisons (`!(a < b)`) are kept as written: they differ from the flipped comparison for
// a NaN.
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::unnecessary_cast)]

use crate::combat::goal_attack::Sidestep;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};

use crate::units::unit_fields::EeUnitsComplexUnitFields;
use crate::units::uu::EeUnitsUuUnit;
use crate::units::uu_tiles::Tile;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::{floor, floor_unsigned, lrintf, um_arctan2};

/// The C++ enums the bodies test.
/// cbindgen:ignore
pub mod k {
    pub const MV_MOVEMENT_AIR: u8 = 1;
    pub const MV_MOVEMENT_LAND: u8 = 2;
    pub const MV_MOVEMENT_SEA: u8 = 4;
    pub const MV_MOVEMENT_SPACE: u8 = 8;
    pub const MV_GOAL_LOCATION: i32 = 1;
    pub const MV_GOAL_ATTACK_UNIT: i32 = 2;
    pub const MV_GOAL_EXPLORE: i32 = 10;
    pub const MV_ACTION_FIND_NEW_RESOURCE: i32 = 4006;
    pub const MV_ACTION_IDLE: i32 = 5000;
    pub const MV_ACTION_PREPARE_TO_MOVE: i32 = 8000;
    /// `kHeadingUnset`
    pub const MV_HEADING_UNSET: f32 = -10000.0;
    /// `kMinWaypointDistanceSquared`
    pub const MV_MIN_WAYPOINT_DISTANCE_SQUARED: f32 = 36.0;
    /// `kFleeDistanceScale`
    pub const MV_FLEE_DISTANCE_SCALE: f32 = 1.5;
    /// `k447AF0` (the near point of `PathToward`)
    pub const MV_NEAR: f32 = 0.01;
    /// the squeezed side's count
    pub const MV_SQUEEZED: i32 = 0x7fff_ffff;
}
use k::*;

/// The speed and turn rate must come from the same movement group.
#[derive(Debug, PartialEq)]
pub struct PathStride {
    step: f32,
    height: f32,
}

impl PathStride {
    pub(super) fn new(linear: f32, angular: f32, height: f32) -> Self {
        Self { step: linear * 2.0 / angular, height }
    }
}

/// Motion records for one generation. Test the current tile and collision
/// state before updating them, without retaining any fields over a callback.
pub struct Motion<'a> {
    pub tile: Tile,
    pub velocity_floor: f32,
    pub cx: &'a mut EeUnitsComplexUnitFields,
}

impl Motion<'_> {
    // Replanning from the same tile must not immediately send us back
    // down the previous failed leg. Forget exclusions after moving, on a
    // fresh route, or after a bounded number of exclusions.
    pub(super) fn begin_detour(self, destination: Tile) -> bool {
        if self.tile != destination {
            let cx = &mut *self.cx;
            let last = [cx.mCollisionTile.mX, cx.mCollisionTile.mY];
            if cx.mCollisionState != 1 || last != self.tile || cx.mBoundedPathTiles.len() >= 24 {
                cx.mBoundedPathTiles.clear();
            } else {
                cx.mBoundedPathTiles.retain(|p| {
                    let t = [p.mX, p.mY];
                    t != self.tile && t != destination
                });
            }
            cx.mCollisionTile = bounded_tile(self.tile);
        }
        self.arrive(destination)
    }

    pub(super) fn arrive(self, destination: Tile) -> bool {
        if self.tile != destination {
            return false;
        }
        self.cx.mHasArrived = true;
        self.cx.mCollisionResolutionCount = 0.0;
        true
    }

    pub(super) fn stop_for_collision(self) {
        self.cx.mCollisionResolutionCount = 0.;
        crate::units::cu_inline::set_velocity(self.cx, self.velocity_floor, 0.);
        if self.cx.mCurrentPhysicsAction != 6 {
            self.cx.mCurrentPhysicsAction = 6;
        }
    }

    fn repeated_collision(self) -> bool {
        if self.cx.mCollisionState == 2 {
            return true;
        }
        self.cx.mCollisionState = 2;
        false
    }
}

impl super::step::UnitStep<'_> {
    pub(super) fn motion(&mut self) -> Option<Motion<'_>> {
        let velocity_floor = crate::units::cu_inline::velocity_floor(self.world, self.key?);
        let u = self.world.units_mut().get_mut(self.key?)?;
        Some(Motion { tile: [u.rts.mTileX, u.rts.mTileY], velocity_floor, cx: &mut u.complex })
    }

    /// A failed detour marks the first collision. Only a repeat stops
    /// movement. If releasing the blocker calls a destructor, continue
    /// with the current motion record but the original gather goal.
    pub(super) fn failed_detour(
        mut self,
        goal: Option<GoalId>,
        resume: Option<super::cu_body::LinkDrain>,
    ) -> Result<Option<i32>, (super::cu_body::LinkDrain, super::step::FinalRelease)> {
        use super::cu_body::LinkSlot;
        let mut drain = if let Some(drain) = resume {
            drain
        } else {
            if !self.motion().is_some_and(|motion| motion.repeated_collision()) || self.fleet_escape() {
                return Ok(None);
            }
            super::cu_body::LinkDrain::default()
        };
        if let Some(last) =
            drain.advance(super::step::UnitStep::for_tick(self.world, self.handle), &[LinkSlot::Blocking])
        {
            return Err((drain, last));
        }
        if let Some(motion) = self.motion() {
            motion.stop_for_collision();
        }
        const RESOURCE_WOOD: u32 = 3;
        let link = super::goal_obj::GoalLink::read(self.world, goal);
        let wood = link.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalGather)
            && self
                .world
                .units()
                .get_by_handle(link.gather_resource())
                .is_some_and(|u| u.unit.mResourceType == RESOURCE_WOOD);
        Ok(Some(if wood { MV_ACTION_FIND_NEW_RESOURCE } else { MV_ACTION_IDLE }))
    }

    /// After dropping a path, the attack handle and route may both have changed.
    pub(super) fn begin_route(
        self,
        class: Option<UnitClassHandle>,
        attack: Option<GoalId>,
    ) -> (i32, Option<Ge3DPoint>) {
        if self.world.goals().get(attack).is_some_and(|g| i32::from(g.kind) == MV_GOAL_ATTACK_UNIT) {
            Sidestep::Reset.apply_in(self.world, attack);
        }
        Route::read(self.world, class, self.world.units().get_by_handle(self.handle)).start()
    }
}

pub(super) struct FleeGoal {
    pub previous: Option<GoalId>,
    pub to: [f32; 2],
}

impl super::goal_obj::GoalMutation for FleeGoal {
    type Pending = (GoalId, bool);

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let keep = world.goals().get(self.previous).is_some_and(|goal| i32::from(goal.kind) == MV_GOAL_EXPLORE);
        let goal = super::goal_obj::GoalSeed::Location(super::location::EeUnitsLocationGoal {
            location: [self.to[0], self.to[1], 0.],
            forced_move: true,
            ..Default::default()
        })
        .insert_in(world, true)
        .expect("a location needs no targets");
        (goal, keep)
    }
}

/// The path cursor and physical origin at a single movement decision.
/// The dispatch class can differ from the unit's current class.
pub struct Route<'a> {
    pub(super) path: Option<&'a super::waypoints::EeUnitsWaypoints>,
    pub(super) origin: [f32; 3],
    pub(super) domains: u8,
    pub(super) unit_domains: u8,
}

impl<'a> Route<'a> {
    pub(super) fn read(
        world: &'a crate::World,
        class: Option<UnitClassHandle>,
        u: Option<&'a crate::world::Unit>,
    ) -> Self {
        let origin = u.map_or([0.; 3], |u| {
            let t = &u.physical_model.location;
            [t.x(), t.y(), t.z()]
        });
        Self {
            path: u.and_then(|u| u.waypoints.as_deref()),
            origin,
            domains: world.unit_classes().by_handle(class).map_or(0, |c| c.fields.mDomains),
            unit_domains: u
                .and_then(|u| u.unit.mUnitClass)
                .and_then(|id| world.class(id))
                .map_or(0, |c| c.fields.mDomains),
        }
    }

    fn len(&self) -> i32 {
        self.path.map_or(0, |p| p.len() as i32)
    }

    fn point(&self, index: i32) -> Ge3DPoint {
        let [x, y, z] =
            self.path.map(|p| p.get(index as usize).expect("a waypoint index").location).unwrap_or_default();
        Ge3DPoint { x, y, z }
    }

    fn start(&self) -> (i32, Option<Ge3DPoint>) {
        let count = self.len();
        (
            count,
            (count != 0 && (self.unit_domains & (MV_MOVEMENT_SEA | MV_MOVEMENT_SPACE) == 0 || count >= 3))
                .then(|| self.point(0)),
        )
    }

    pub(super) fn bounded_index(&self, count: i32) -> i32 {
        if self.domains & (MV_MOVEMENT_AIR | MV_MOVEMENT_SEA | MV_MOVEMENT_SPACE) == 0 {
            return (count - 1).min(7);
        }
        for i in 0..count {
            let p = self.point(i);
            let [x, y, z] = self.origin;
            let (dx, dy, dz) = (x - p.x, y - p.y, z - p.z);
            if dx * dx + dy * dy + dz * dz >= MV_MIN_WAYPOINT_DISTANCE_SQUARED {
                return i;
            }
        }
        count - 1
    }

    fn land_step(&self) -> Option<Ge3DPoint> {
        if self.domains & MV_MOVEMENT_LAND == 0 {
            return None;
        }
        let [x, y, z] = self.path?.second()?;
        Some(Ge3DPoint { x, y, z })
    }
}

/// Resolve the target after dropping the previous path. Its complex unit
/// and the path goal can both have changed in the meantime.
pub(super) fn retarget_candidate(
    world: &crate::World,
    attack: Option<GoalId>,
    goal: Option<GoalId>,
) -> Option<Option<UnitHandle>> {
    let target = match world.goals().kind_state(attack) {
        Some(crate::world::GoalKind::AttackUnit(a)) => UnitHandle::opt_u64(a.target),
        _ => 0,
    };
    let target = super::rec::complex_handle_in(world, target);
    let wall = super::rec::unit_and_class_in(world, target).and_then(|(_, c)| c).is_some_and(|c| c.fields.mIsWall);
    (wall || !world.goals().get(goal).is_some_and(|g| g.b1c)).then_some(UnitHandle::from_u64(target))
}

/// Capture the two goal handles with the actor's current collision geometry.
pub struct PathInput {
    pub(super) goal: Option<GoalId>,
    pub(super) attack: Option<GoalId>,
    pub(super) position: Ge3DPoint,
    pub(super) radius: f32,
}

#[cfg(not(test))]
pub enum DetourStart {
    Route(i32, Option<Ge3DPoint>),
    Sidestep(Option<Option<UnitHandle>>),
}

#[cfg(test)]
pub enum Obstacle {
    One(Tile),
    Footprint(Option<UnitHandle>),
}

// A failed search leaves state 2. Before abandoning a multi-step land
// route, allow a wider search around a crowded passage with the same
// blocker exclusions. Short final approaches use their own recovery.
pub(super) fn detour_limit(domains: u8, state: u16, remaining: usize) -> i32 {
    if domains == MV_MOVEMENT_LAND && state == 2 && remaining > 1 {
        256
    } else {
        50
    }
}

pub(super) fn bounded_kind(domains: u8) -> i32 {
    if domains & MV_MOVEMENT_SEA != 0 {
        2
    } else if domains & MV_MOVEMENT_SPACE != 0 {
        16
    } else {
        1
    }
}

pub struct Escape {
    direction: i32,
    distance: i32,
}

impl Escape {
    /// Player zero draws a distance before reading either tile. A trace may
    /// move the pursuer, so resume at that read after the observer returns.
    pub(super) fn plan(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        use super::uu_note::{tile_direction, Note};
        use crate::world::game_hooks::GameplayPair;
        let turn = |world: &mut crate::World, distance, spread: bool| {
            let tile = |handle| super::rec::unit_in(world, handle).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            let direction = tile_direction(world, tile(unit), tile(enemy));
            let note = Note::begin(world, 32);
            note.i(direction.into()).i(i64::from(spread));
            (Self { direction, distance }, spread, note.pause(), GameplayPair::begin(world))
        };
        let distance = |draw| ee_base::random::RandomStream::integer_from_draw(draw, 1, 2);
        use crate::world::game_hooks::DrawStep::{Done, Wait};
        let (mut escape, spread, note, draws) = owner.draw_phase(
            |world, resumed| {
                if let Some(((), draw)) = resumed {
                    return Done(Some(turn(world, distance(draw), false)));
                }
                let Some(view) = crate::world::UnitView::from_world_handle(world, unit) else { return Done(None) };
                if view.player_in(world).is_some_and(|p| p.id() == 0) {
                    match world.try_gameplay_draw() {
                        Ok(draw) => Done(Some(turn(world, distance(draw), false))),
                        Err(wait) => Wait((), wait),
                    }
                } else {
                    let sight = super::unit_geom::line_of_sight(&view);
                    Done(Some(turn(world, lrintf(sight * MV_FLEE_DISTANCE_SCALE), true)))
                }
            },
            sim_world,
        )?;
        escape.direction = super::uu::turn_away(draws.finish(owner, sim_world)?, escape.direction, i32::from(spread));
        note.resume(sim_world).i(escape.direction.into());
        Some(escape)
    }
}

/// The world the movement bodies ask (the game's: cls_move_host.rs). Units, classes and goals are their objects'
/// addresses; 0 is NULL.
pub trait MoveHost {
    fn escape(
        &mut self,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Escape>;
    /// a unit's records and pointer members (`obj` an `EEUnit*`)
    fn unit(&mut self, obj: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsUuUnit;
    fn route<R>(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        read: impl FnOnce(Route<'_>) -> R,
        sim_world: &crate::World,
    ) -> R;
    /// The first melee sidestep resolves its target after releasing the path.
    #[cfg(not(test))]
    fn start_detour(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        attack: Option<GoalId>,
        approach: Option<(Option<GoalId>, Ge3DPoint, Ge3DPoint)>,
        sim_world: &mut crate::World,
    ) -> DetourStart;
    #[cfg(test)]
    fn melee_approach(&mut self, unit: Option<UnitHandle>, attack: Option<GoalId>) -> Option<(f32, bool)>;
    #[cfg(test)]
    fn motion<R>(
        &mut self,
        obj: Option<UnitHandle>,
        f: impl FnOnce(Motion<'_>) -> R,
        sim_world: &crate::World,
    ) -> Option<R>;
    #[cfg(test)]
    fn edit_cx(
        &mut self,
        obj: Option<UnitHandle>,
        f: impl FnOnce(&mut EeUnitsComplexUnitFields),
        sim_world: &crate::World,
    ) {
        self.motion(obj, |motion| f(motion.cx), sim_world);
    }
    fn path_input(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> PathInput;
    fn unit_tile(&mut self, obj: Option<UnitHandle>, sim_world: &crate::World) -> Tile;
    /// the unit's `mPhysicalModel.GetLocation()`
    fn location(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> GeTransformation;
    /// None denotes an off-map tile. A valid tile may have no occupants.
    fn occupants(&mut self, tile: Tile, sim_world: &crate::World) -> Option<Vec<u64>>;
    /// `obj->IsPassableBy(by)`
    fn passable_by(&mut self, obj: Option<UnitHandle>, by: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    /// the unit utilities (their UUTL notes): `EECanStandOn`, `EEIsTileTopAbove(x, y, 0, &wall, true)`,
    /// `EEGetUnitTiles(unit, out, margin)`, `EEGetTileLine(.., ends, thin)`, `EEMoveInDirection`, `EETurnAway`
    fn can_stand_on(&mut self, tile: Tile, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn tile_top_above(&mut self, x: i32, y: i32, sim_world: &crate::World) -> bool;
    #[cfg(test)]
    fn unit_tiles(&mut self, unit: Option<UnitHandle>, margin: f32) -> Vec<Tile>;
    fn tile_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        ends: bool,
        thin: bool,
    ) -> Vec<Tile>;
    fn move_in_direction(
        &mut self,
        x: f32,
        y: f32,
        direction: i32,
        distance: i32,
        sim_world: &crate::World,
    ) -> [f32; 2];
    fn pursuer_of(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle>;
    /// the unit's `mGoalState`, `mActiveGoal`, `mBlockingUnit`, `mLastAttacker` (released and cleared by
    /// `clear_last_attacker`)
    fn goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId>;
    #[cfg(test)]
    fn detour(
        &mut self,
        dispatch: (Option<UnitClassHandle>, Option<UnitHandle>),
        count: i32,
        sim_world: &crate::World,
    ) -> (i32, Option<Obstacle>, crate::units::uu_line::CombatCapture);
    #[cfg(not(test))]
    fn arrival_or_detour(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        count: i32,
        tile: Tile,
        sim_world: &mut crate::World,
    ) -> Option<(i32, crate::units::uu_line::CombatCapture)>;
    #[cfg(not(test))]
    fn change_motion(&mut self, unit: Option<UnitHandle>, change: MotionChange, sim_world: &mut crate::World);
    #[cfg(test)]
    fn change_motion(&mut self, unit: Option<UnitHandle>, change: MotionChange, sim_world: &crate::World) {
        self.edit_cx(unit, |cx| change.apply(cx), sim_world);
    }
    fn goal_and_attacker(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (Option<GoalId>, Option<UnitHandle>);
    fn clear_last_attacker(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    /// a goal's `mKind`, `GetGoalLocation`, `GetDestination(unit)`, `mB1C`, `mB1D`, `mPathAttempts += n`, the
    /// attack's `GetSidestepCount`/`SetSidestepCount`, `GetAttackTarget()->GetComplexUnit()`, the location goal's
    /// `GetIsAutoWaypoint`, `GetGroupPathState`/`SetGroupPathState`; a gather goal on wood (`EEGatherGoalCast`)
    #[cfg(test)]
    fn begin_route(
        &mut self,
        dispatch: (Option<UnitClassHandle>, Option<UnitHandle>),
        attack: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> (i32, Option<Ge3DPoint>);
    fn goal_location(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Ge3DPoint;
    /// `GetDestination` reads its out point as an input too (EEUGRust's `PointOut`): `from` is the point it is given
    fn goal_destination(
        &mut self,
        goal: Option<GoalId>,
        unit: Option<UnitHandle>,
        from: Ge3DPoint,
        sim_world: &mut crate::World,
    ) -> Ge3DPoint;
    fn sidestep(&mut self, attack: Option<GoalId>, change: Sidestep, sim_world: &mut crate::World);
    #[cfg(test)]
    fn retarget_candidate(&mut self, attack: Option<GoalId>, goal: Option<GoalId>) -> Option<Option<UnitHandle>>;
    fn failed_detour(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World);
    /// `IgnoreTarget(target)`, the melee retarget (`EEFindNewTarget` over `EEFOFindNewTargetInMeleeRange(unit,
    /// target)`, from the unit's tile, with the attack goal), `SetBlockingUnit`, `DropPath`, `AddWaypoint`, the
    /// waypoints' count and location `i`, `GetSecondWaypoint` (Some when 0), `NextWaypoint()`,
    /// `GetNextWaypointPoint`, `GetQueueGoals(0).size()`, `DistanceSquared3D`
    fn ignore_target(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World);
    fn melee_retarget(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        attack: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn set_blocking_unit(
        &mut self,
        unit: Option<UnitHandle>,
        blocker: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn drop_path(&mut self, unit: Option<UnitHandle>);
    fn install_route(&mut self, unit: Option<UnitHandle>, route: RouteEdit, sim_world: &mut crate::World);
    /// `gPathManager.FindBoundedPath(unit, map, kind, unit tile, to, out, 50, true, &reached)`'s path;
    /// `EEPathManager::MergeWaypoints(path, unit->mWaypoints, 0)`
    fn find_bounded_path(&mut self, unit: Option<UnitHandle>, to: Tile, sim_world: &mut crate::World)
        -> Vec<Ge3DPoint>;
    /// `StartAction`, the class's `ActionChanged(unit)`, `UpdateWaterState(true)`,
    /// `gPathManager.CancelPaths(unit, true)`, `mInitialContactLocation = point`
    fn start_action(&mut self, unit: Option<UnitHandle>, action: i32, sim_world: &mut crate::World);
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    /// Re-read the unit after GetDestination, then publish the resulting
    /// movement action after the path manager releases the queues.
    fn route_to_goal(
        &mut self,
        dispatch: (Option<UnitClassHandle>, Option<UnitHandle>),
        goal: Option<GoalId>,
        point: Ge3DPoint,
        sim_world: &mut crate::World,
    );
    /// `SetGoal(EEUGRust::NewLocation(GE2DPoint(x, y), true, true, false, 0, false, 0), keep, 0)`
    fn flee_goal(
        &mut self,
        unit: Option<UnitHandle>,
        to: [f32; 2],
        previous: Option<GoalId>,
        sim_world: &mut crate::World,
    );
}

pub enum MotionChange {
    Collision(u16),
    Blocked { single: Option<Tile>, footprint: Vec<Tile> },
    Line { line: Vec<Tile>, target: Tile },
    ResetCount,
}

impl MotionChange {
    pub(super) fn apply(self, cx: &mut EeUnitsComplexUnitFields) {
        match self {
            Self::Collision(value) => cx.mCollisionState = value,
            Self::ResetCount => cx.mCollisionResolutionCount = 0.,
            Self::Blocked { single, footprint } => {
                cx.mBoundedPathTiles.extend(single.into_iter().chain(footprint).map(bounded_tile));
                cx.mCollisionResolutionCount = 0.;
            }
            Self::Line { line, target } => {
                cx.mBoundedPathTiles.extend(line.into_iter().filter(|t| *t != target).map(bounded_tile))
            }
        }
    }
}

fn set_collision_state<H: MoveHost + ?Sized>(h: &mut H, obj: Option<UnitHandle>, v: u16, sim_world: &mut crate::World) {
    h.change_motion(obj, MotionChange::Collision(v), sim_world);
}

fn floor_tile(p: Ge3DPoint) -> Tile {
    [floor(p.x), floor(p.y)]
}

/// The sidestep's side test: the tile's unit count, or the squeeze when the tile is a diagonal step past two
/// raised corners (`None`: the side cannot be stood on).
fn side_count<H: MoveHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    at: Tile,
    count: &mut i32,
    sim_world: &crate::World,
) -> Option<bool> {
    if !h.can_stand_on(at, obj, sim_world) {
        return None;
    }
    let t = h.unit_tile(obj, sim_world);
    if (at[0] - t[0]).abs() == 1
        && (at[1] - t[1]).abs() == 1
        && h.tile_top_above(at[0], t[1], sim_world)
        && h.tile_top_above(t[0], at[1], sim_world)
    {
        *count = MV_SQUEEZED;
        return Some(true);
    }
    *count = count.wrapping_add(h.occupants(at, sim_world).map_or(0, |units| units.len() as i32));
    Some(false)
}

fn bounded_tile([x, y]: Tile) -> crate::world::unit_fields::EeUnitsTilePoint {
    crate::world::unit_fields::EeUnitsTilePoint { mX: x, mY: y }
}

/// `EEUnitClass::FindPath(unit)` (`class` the `this`).
pub fn find_path<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let PathInput { goal, attack, position, .. } = h.path_input(unit, sim_world);
    // the C++'s one point: the goal's location, later the destination's input
    let mut located = Ge3DPoint::default();
    if goal.is_some() {
        let goal_point = h.goal_location(goal, sim_world);
        located = goal_point;
        #[cfg(test)]
        if let Some((sphere, first_step)) = h.melee_approach(unit, attack) {
            let range = sphere + sphere + 5.0;
            let first = if goal_point.x > 0.1 && position.distance_to_squared(goal_point) < range * range {
                h.drop_path(unit);
                first_step
            } else {
                false
            };
            if first {
                let candidate = h.retarget_candidate(attack, goal);
                sidestep(h, class, unit, goal, attack, goal_point, candidate, sim_world);
                return;
            }
        }
    }
    #[cfg(not(test))]
    let (count, first) =
        match h.start_detour((class, unit), attack, (goal.is_some()).then_some((goal, position, located)), sim_world) {
            DetourStart::Route(count, first) => (count, first),
            DetourStart::Sidestep(candidate) => {
                return sidestep(h, class, unit, goal, attack, located, candidate, sim_world)
            }
        };
    #[cfg(test)]
    let (count, first) = h.begin_route((class, unit), attack, sim_world);
    let mut goal_point = if let Some(p) = first {
        p
    } else if goal.is_some() {
        h.goal_destination(goal, unit, located, sim_world)
    } else {
        h.path_input(unit, sim_world).position
    };
    let mut tile = floor_tile(goal_point);
    #[cfg(not(test))]
    let detour = h.arrival_or_detour((class, unit), count, tile, sim_world);
    #[cfg(test)]
    let detour = if h.motion(unit, |motion| motion.begin_detour(tile), sim_world).unwrap_or(tile == [0, 0]) {
        None
    } else {
        let (index, obstacle, capture) = h.detour((class, unit), count, sim_world);
        let footprint =
            if let Some(Obstacle::Footprint(carrier)) = obstacle { h.unit_tiles(carrier, 0.) } else { Vec::new() };
        let single = if let Some(Obstacle::One(point)) = obstacle { Some(point) } else { None };
        h.change_motion(unit, MotionChange::Blocked { single, footprint }, sim_world);
        Some((index, capture))
    };
    let Some((index, capture)) = detour else {
        h.set_blocking_unit(unit, None, sim_world);
        set_collision_state(h, unit, 8, sim_world);
        return;
    };
    h.set_blocking_unit(unit, None, sim_world);
    let from = [floor_unsigned(position.x) as i32, floor_unsigned(position.y) as i32];
    let to = [floor_unsigned(goal_point.x) as i32, floor_unsigned(goal_point.y) as i32];
    let mut line = h.tile_line(&capture, from, to, false, true);
    let selected = h.route(
        class,
        unit,
        |route| {
            // A ship clipping a diagonal corner may have just one open
            // cardinal exit. Keep that exit available to the bounded search.
            if route.unit_domains & (MV_MOVEMENT_SEA | MV_MOVEMENT_SPACE) == 0
                && from[0].abs_diff(to[0]) == 1
                && from[1].abs_diff(to[1]) == 1
            {
                line.push([from[0], to[1]]);
                line.push([to[0], from[1]]);
            }
            if count > 1 {
                line.push(floor_tile(route.point(0)));
            }
            (index >= 0).then(|| route.point(index))
        },
        sim_world,
    );
    // With no queued waypoint, route to the goal destination resolved
    // above. Routing back to the current tile cannot clear a blocker.
    goal_point = selected.unwrap_or(goal_point);
    tile = floor_tile(goal_point);
    h.change_motion(unit, MotionChange::Line { line, target: tile }, sim_world);
    let mut path = h.find_bounded_path(unit, tile, sim_world);
    // A distant join can be occupied or outside the local search budget.
    // Try the first waypoint beyond the blocked step without clearing the
    // exclusions. The normal splice retains the rest of the order.
    if path.is_empty() && index > 1 {
        // A second failed ship detour ends the order. Keep the same
        // exclusions and try rejoining just beyond the blocked step.
        #[cfg(not(test))]
        let retry = sim_world.units().get_by_handle(unit).is_some_and(|u| u.complex.mCollisionState == 2);
        #[cfg(test)]
        let retry = h.motion(unit, |m| m.cx.mCollisionState == 2, sim_world).unwrap_or(false);
        let near = h.route(
            class,
            unit,
            |route| {
                let ship = matches!(route.unit_domains, MV_MOVEMENT_SEA | MV_MOVEMENT_SPACE);
                ((route.unit_domains == MV_MOVEMENT_LAND || (ship && retry)) && route.len() > 1).then(|| route.point(1))
            },
            sim_world,
        );
        if let Some(point) = near {
            let join = floor_tile(point);
            if join != from && join != to && join != tile {
                path = h.find_bounded_path(unit, join, sim_world);
                goal_point = point;
                tile = join;
            }
        }
    }
    if path.len() > 1 {
        let last = *path.last().expect("a path");
        if floor(last.x) == tile[0] && floor(last.y) == tile[1] {
            path.pop();
            path.push(goal_point);
            if count == 1 && !retry_final_leg(sim_world, unit, &mut path) {
                h.failed_detour(unit, goal, sim_world);
                return;
            }
            h.install_route(unit, RouteEdit::Detour { path, trim: true }, sim_world);
            return;
        }
        if let Some(p) = h.route(
            class,
            unit,
            |route| {
                let count = route.len();
                (count > 1).then(|| route.point(count - 2))
            },
            sim_world,
        ) {
            if floor(p.x) == tile[0] && floor(p.y) == tile[1] {
                h.install_route(unit, RouteEdit::Detour { path, trim: false }, sim_world);
                return;
            }
        }
    }
    h.failed_detour(unit, goal, sim_world);
}

pub(super) fn collision_action<H: MoveHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    action: i32,
    sim_world: &mut crate::World,
) {
    h.start_action(unit, action, sim_world);
    let unit_class = h.unit(unit, sim_world).class_obj;
    h.action_changed(unit_class, unit, sim_world);
    set_collision_state(h, unit, 0, sim_world);
}

/// `FindPath`'s melee sidestep: retarget, else step to the side with fewer units beside the unit and its goal.
#[allow(clippy::too_many_arguments)]
fn sidestep<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    attack: Option<GoalId>,
    mut goal_point: Ge3DPoint,
    candidate: Option<Option<UnitHandle>>,
    sim_world: &mut crate::World,
) {
    if let Some(target) = candidate {
        h.ignore_target(unit, target, sim_world);
        if h.melee_retarget(unit, target, attack, sim_world) {
            h.sidestep(attack, Sidestep::Reset, sim_world);
            return;
        }
    }
    h.change_motion(unit, MotionChange::ResetCount, sim_world);
    h.set_blocking_unit(unit, None, sim_world);
    let PathInput { mut position, radius, .. } = h.path_input(unit, sim_world);
    let mut side = GeVector::new(-(goal_point.y - position.y), goal_point.x - position.x, 0.0);
    let mut left = 0i32;
    let mut right = 0i32;
    side.normalize();
    let scale = radius + radius;
    side.x *= scale;
    side.y *= scale;
    side.z *= scale;
    // the left side: beside the unit, then beside the goal
    position.y += side.y;
    position.x += side.x;
    let left_squeezed = side_count(h, unit, floor_tile(position), &mut left, sim_world) == Some(true);
    goal_point.y += side.y;
    goal_point.x += side.x;
    if !left_squeezed {
        side_count(h, unit, floor_tile(goal_point), &mut left, sim_world);
    }
    // the right side (a squeeze beside the unit settles it)
    position.y -= side.y + side.y;
    position.x -= side.x + side.x;
    let squeezed = side_count(h, unit, floor_tile(position), &mut right, sim_world) == Some(true);
    if !squeezed {
        goal_point.y -= side.y + side.y;
        goal_point.x -= side.x + side.x;
        side_count(h, unit, floor_tile(goal_point), &mut right, sim_world);
    }
    if right >= left || right == MV_SQUEEZED {
        if left == MV_SQUEEZED {
            h.sidestep(attack, Sidestep::Blocked, sim_world);
            find_path(h, class, unit, sim_world);
            return;
        }
        position.y += side.y + side.y;
        position.x += side.x + side.x;
        goal_point.y += side.y + side.y;
        goal_point.x += side.x + side.x;
    }
    h.install_route(unit, RouteEdit::Sidestep { points: [position, goal_point], attack, goal }, sim_world);
}

/// Walks a tile's unit nodes while `stop` is false: the last node's unit becomes the blocker, and a unit that does
/// not let the walker pass stops the walk (the C++'s `for (node; node && !flag; ...)`).
fn blocked_on<H: MoveHost + ?Sized>(
    h: &mut H,
    units: Vec<u64>,
    unit: Option<UnitHandle>,
    blocker: &mut Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    for other in units {
        *blocker = UnitHandle::from_u64(other);
        if other != 0 && !h.passable_by(UnitHandle::from_u64(other), unit, sim_world) {
            return true;
        }
    }
    false
}

/// `EEUnitClass::NextWaypoint(unit)`: a land unit whose next waypoint's tile is blocked, or whose diagonal step
/// cuts two blocked corners, notes the blocker (collision state 2); then the unit's `NextWaypoint()`.
pub fn next_waypoint<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let mut first_corner = false;
    let mut second_corner = false;
    let mut blocker = None;
    let mut blocked = false;
    if let Some(next) = h.route(class, unit, |route| route.land_step(), sim_world) {
        if let Some(units) = h.occupants(floor_tile(next), sim_world) {
            blocked = blocked_on(h, units, unit, &mut blocker, sim_world);
        }
        if !blocked {
            let here = h.unit(unit, sim_world).location;
            if (floor(here[0]) - floor(next.x)).abs() == 1 && (floor(here[1]) - floor(next.y)).abs() == 1 {
                first_corner = h
                    .occupants([floor(here[0]), floor(next.y)], sim_world)
                    .is_none_or(|units| blocked_on(h, units, unit, &mut blocker, sim_world));
                if first_corner {
                    second_corner = h
                        .occupants([floor(next.x), floor(here[1])], sim_world)
                        .is_none_or(|units| blocked_on(h, units, unit, &mut blocker, sim_world));
                }
            }
        }
        if blocked || first_corner && second_corner {
            blocked = true;
            h.set_blocking_unit(unit, blocker, sim_world);
        }
    }
    h.install_route(unit, RouteEdit::Advance { blocked }, sim_world);
}

/// `EEUnitClass::BaseHasArrived(unit, value)`: whether the unit has reached its current waypoint, given the
/// distance left.
pub(super) fn base_has_arrived(world: &crate::World, unit: &crate::world::Unit, radius: f32, value: f32) -> bool {
    if unit.complex.mCollisionState == 8 {
        return true;
    }
    let path = unit.waypoints.as_deref();
    let count = path.map_or(0, |list| list.len() as i32);
    let intermediate = count > 1
        || unit.complex.mGoalState.and_then(|id| world.goals().get(id)).is_some_and(|goal| {
            let kind = i32::from(goal.kind);
            kind == MV_GOAL_EXPLORE
                || (kind == MV_GOAL_LOCATION && unit.owned_goal_queue(0).is_some_and(|q| q.goals.len() as i32 > 1))
        });
    if !intermediate {
        return count == 1 && value < 0.05;
    }
    let location = path.and_then(|list| list.front()).map_or_else(Ge3DPoint::default, |point| Ge3DPoint {
        x: point.location[0],
        y: point.location[1],
        z: 0.0,
    });
    value <= radius && ([unit.rts.mTileX, unit.rts.mTileY] == floor_tile(location) || value < 0.05)
}

/// Check the installed tile first. Only an off-map point with snapping
/// enabled needs the order map's nearest-tile calculation.
pub(super) fn waypoint_height_in(world: &crate::World, p: Ge3DPoint, snap: bool) -> Option<f32> {
    if let Some((_, tile)) = super::uc_body::placement_tile(world, floor_tile(p)) {
        return Some(tile.height());
    }
    if !snap {
        return None;
    }
    let map = super::rec::MapSource::Order.select(world).expect("terrain map");
    let (x, y) = map.terrain.closest_tile_to_point(p);
    map.tile(i64::from(x as u32), i64::from(y as u32)).map(|tile| tile.height())
}

/// `EEUnitClass::AddWaypointAt(unit, x, y, z, snap)`: a waypoint `z` above the tile's ground (on water at `z`);
/// off the map it snaps to the closest tile or is dropped.
pub fn add_waypoint_at<H: MoveHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: f32,
    y: f32,
    z: f32,
    snap: bool,
    sim_world: &mut crate::World,
) {
    h.install_route(unit, RouteEdit::Flight { from: None, to: Ge3DPoint { x, y, z }, snap }, sim_world);
}

/// `EEUnitClass::PathToward(unit, from, to, snap)`: waypoints along the line at turning-radius steps and cruise
/// altitude (a near point: one waypoint).
pub fn path_toward<H: MoveHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    from: Ge3DPoint,
    to: Ge3DPoint,
    snap: bool,
    sim_world: &mut crate::World,
) {
    h.install_route(unit, RouteEdit::Flight { from: Some(from), to, snap }, sim_world);
}

/// Complete changes between movement callbacks. A flight samples terrain at
/// every turning step, while a bounded detour splices the old route first.
pub enum RouteEdit {
    Detour { path: Vec<Ge3DPoint>, trim: bool },
    Sidestep { points: [Ge3DPoint; 2], attack: Option<GoalId>, goal: Option<GoalId> },
    Advance { blocked: bool },
    Flight { from: Option<Ge3DPoint>, to: Ge3DPoint, snap: bool },
}

fn flight_points(
    from: Option<Ge3DPoint>,
    to: Ge3DPoint,
    stride: impl FnOnce() -> PathStride,
    mut height_at: impl FnMut(Ge3DPoint) -> Option<f32>,
) -> Vec<Ge3DPoint> {
    let mut points = Vec::new();
    if let Some(from) = from {
        let PathStride { step, height } = stride();
        let direction = GeVector::new(to.x - from.x, to.y - from.y, 0.);
        if direction.magnitude_squared() > MV_NEAR * MV_NEAR {
            let mut first = true;
            from.interpolate_to(to, step, |mut p| {
                if !first {
                    p.z = height;
                    points.push(p);
                }
                first = false;
            });
        } else {
            points.push(to);
        }
    } else {
        points.push(to);
    }
    points.retain_mut(|p| {
        let Some(height) = height_at(*p) else {
            return false;
        };
        if height >= 0. {
            let z = height + p.z;
            p.z = z;
        }
        true
    });
    points
}

fn detour_points(path: Vec<Ge3DPoint>, previous: &[[f32; 3]], trim: bool, tile: Tile) -> Vec<[f32; 3]> {
    let mut points: Vec<_> = path.into_iter().map(|p| [p.x, p.y, p.z]).collect();
    super::waypoints::merge(&mut points, previous);
    // The bounded result runs from the mover to the join point. After
    // merging, the tail is the original destination, even on a one-leg route.
    if trim && points.first().is_some_and(|p| [floor(p[0]), floor(p[1])] == tile) {
        points.remove(0);
    }
    points
}

// A one-step search cannot exclude its own destination. If the same
// approach failed twice, try the two perpendicular lanes in stable order.
// Keep every leg cardinal so that a blocked corner cannot be cut.
fn final_approach(from: Tile, to: Tile, mut clear: impl FnMut(Tile) -> bool) -> Option<[Tile; 2]> {
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    if dx.abs() + dy.abs() != 1 {
        return None;
    }
    for sign in [1, -1] {
        let offset = |[x, y]: Tile| [x - sign * dy, y + sign * dx];
        let lane = [offset(from), offset(to)];
        if clear(lane[0]) && clear(lane[1]) {
            return Some(lane);
        }
    }
    None
}

// Reject an identical, blocked final approach when neither side is
// open. Reinstalling it as a successful detour resets collision recovery
// on every search, so the unit can remain stuck indefinitely.
fn retry_final_leg(world: &crate::World, handle: Option<UnitHandle>, path: &mut Vec<Ge3DPoint>) -> bool {
    let [start, end] = path.as_slice() else { return true };
    let from = floor_tile(*start);
    let to = floor_tile(*end);
    if from[0].abs_diff(to[0]) + from[1].abs_diff(to[1]) != 1 {
        return true;
    }
    let Some(unit) = world.units().get_by_handle(handle) else { return true };
    let Some(view) = crate::world::UnitView::from_world_handle(world, handle) else { return true };
    if !matches!(unit.complex.mCollisionState, 1 | 2)
        || from != [unit.rts.mTileX, unit.rts.mTileY]
        || view.class_in(world).is_none_or(|c| c.domains() != MV_MOVEMENT_LAND)
        || view.goal_in(world).is_none_or(|g| g.0 != super::location::GOAL_LOCATION)
        || super::location::get_in(world, view.goal_id()).auto_waypoint
    {
        return true;
    }
    let Some(map) = world.map() else { return true };
    let Some(lane) = final_approach(from, to, |pt| {
        map.tile(pt[0].into(), pt[1].into()).is_some_and(|t| t.units().is_empty())
            && super::uu::can_stand_at(&mut super::uu_cases::View(world), pt, handle)
    }) else {
        return false;
    };
    path.splice(
        1..1,
        lane.map(|[x, y]| Ge3DPoint {
            x: x as f32 + 0.5,
            y: y as f32 + 0.5,
            z: map.tile(x.into(), y.into()).expect("checked side tile").height(),
        }),
    );
    true
}

impl RouteEdit {
    pub(super) fn install(self, step: &mut super::step::UnitStep<'_>) {
        match self {
            Self::Detour { path, trim } => {
                let Some(u) = step.world.units().get_by_handle(step.handle) else {
                    return;
                };
                let previous = u.waypoints.as_deref().map(|w| w.locations()).unwrap_or_default();
                let points = detour_points(path, &previous, trim, [u.rts.mTileX, u.rts.mTileY]);
                step.drop_path();
                for point in points {
                    step.append_waypoint(point, false);
                }
                if let Some(u) = step.world.units_mut().get_by_handle_mut(step.handle) {
                    u.complex.mHasArrived = false;
                    u.complex.mCollisionState = 1;
                }
            }
            Self::Sidestep { points, attack, goal } => {
                for p in points {
                    step.append_waypoint([p.x, p.y, p.z], false);
                }
                Sidestep::Completed { path: goal }.apply_in(step.world, attack);
            }
            Self::Advance { blocked } => step.advance_waypoint(blocked),
            Self::Flight { from, to, snap } => {
                let points = flight_points(
                    from,
                    to,
                    || {
                        let Some(unit) = step.world.units().get_by_handle(step.handle) else {
                            return PathStride::new(0., 0., 0.);
                        };
                        let rates = super::pm_flight::rates_in(step.world, unit);
                        let cruise = unit
                            .unit
                            .mUnitClass
                            .and_then(|id| step.world.class(id))
                            .map_or(0., |class| class.fields.mCruiseAltitude);
                        PathStride::new(rates.linear.max, rates.angular.max, cruise)
                    },
                    |p| waypoint_height_in(step.world, p, snap),
                );
                for p in points {
                    step.append_waypoint([p.x, p.y, p.z], snap);
                }
            }
        }
    }
}

/// Options fixed before the player's avoidance query can reenter movement.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PathOptions {
    pub revs: i32,
    pub graph: bool,
    pub arg8: bool,
}

impl PathOptions {
    fn prepare(location: bool, b1d: bool, auto_waypoint: bool, group_path_state: &mut u8) -> Self {
        let graph = !(b1d || location && auto_waypoint);
        if location && *group_path_state == 1 {
            *group_path_state = 2;
            Self { revs: 15, graph, arg8: false }
        } else {
            Self { revs: -1, graph, arg8: location && !graph }
        }
    }
}

fn set_first_contact(cx: &mut EeUnitsComplexUnitFields, location: &GeTransformation) -> bool {
    if cx.mInitialContactHeading != MV_HEADING_UNSET {
        return false;
    }
    let position = Ge3DPoint { x: location.x(), y: location.y(), z: 0.0 };
    let direction = location.apply_vector(GeVector::new(0.0, 1.0, 0.0));
    let heading = um_arctan2(-direction.x, direction.y);
    if cx.mInitialContactLocation != position {
        cx.mInitialContactLocation = position;
    }
    if cx.mInitialContactHeading != heading {
        cx.mInitialContactHeading = heading;
    }
    true
}

/// For computer players the avoidance decision and its capture precede
/// the path-attempt counter and origin tile read.
#[derive(Debug, PartialEq)]
pub(super) enum PathOrigin {
    Ready((i32, i32)),
    CheckAvoidance(Option<crate::ids::PlayerHandle>),
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn path_start_location(&mut self, class: Option<UnitClassHandle>) -> Option<GeTransformation> {
        if self
            .world
            .unit_classes()
            .by_handle(class)
            .is_some_and(|c| c.fields.mDomains & (MV_MOVEMENT_SEA | MV_MOVEMENT_SPACE) != 0)
        {
            self.update_water_state(true);
        }
        // Velocity belongs to the linked complex unit. The requested
        // unit supplies the actual transformation, as in GetLocation.
        let source = crate::world::UnitView::from_world_id(self.world, self.key?)?;
        let complex = source.complex_unit_in(self.world)?;
        let stats = self.world.upgrade(crate::ids::StatsHandle::opt_u64(complex.unit_fields().mStats))?;
        (stats.fields.mMaxVelocity > 0.).then(|| GeTransformation { m: source.transform_in(self.world) })
    }
    pub(super) fn finish_goal_route(self) {
        if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            if u.waypoints.as_ref().is_none_or(|path| path.is_empty()) && u.complex.mCurrentPhysicsAction != 4 {
                u.complex.mCurrentPhysicsAction = 4;
            }
        }
    }

    /// Use the originally requested goal even if destination callbacks have
    /// changed the current queue. Never follow a recycled slot.
    pub(super) fn begin_path_request(
        &mut self,
        goal: Option<GoalId>,
        location: &GeTransformation,
    ) -> (PathOrigin, PathOptions) {
        let owner = self.key.and_then(|key| self.world.units_mut().get_mut(key)).and_then(|unit| {
            set_first_contact(&mut unit.complex, location);
            unit.rts.mPlayer
        });
        let player = crate::units::rec::player_handle_in(self.world, owner);
        let record = self.world.goals_mut().get_mut(goal);
        let b1d = record.as_ref().is_some_and(|g| g.b1d);
        let location_order = record.filter(|g| i32::from(g.kind) == MV_GOAL_LOCATION);
        let options = match location_order {
            Some(g) => match &mut g.state {
                crate::world::GoalKind::Location(l) => {
                    PathOptions::prepare(true, b1d, l.auto_waypoint, &mut l.group_path_state)
                }
                _ => PathOptions::prepare(true, b1d, false, &mut 0),
            },
            None => PathOptions::prepare(false, b1d, false, &mut 0),
        };
        let origin = if self
            .world
            .player_by_handle(player)
            .is_some_and(|p| p.kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Computer)
        {
            PathOrigin::CheckAvoidance(crate::ids::PlayerHandle::from_u64(player))
        } else {
            PathOrigin::Ready(self.finish_path_request(goal))
        };
        (origin, options)
    }

    pub(super) fn finish_path_request(&mut self, goal: Option<GoalId>) -> (i32, i32) {
        crate::units::goal_obj::goal_add_path_attempts_in(self.world, goal, 1);
        self.key.and_then(|id| self.world.units().get(id)).map_or((0, 0), |unit| (unit.rts.mTileX, unit.rts.mTileY))
    }
}

pub(super) fn destination_tile(location: &GeTransformation, point: Ge3DPoint) -> Option<Tile> {
    if location.x() == point.x && location.y() == point.y && location.z() == point.z {
        None
    } else {
        Some(floor_tile(point))
    }
}

/// `EEUnitClass::PathToGoal(unit)`: a path request from the unit's tile to its goal (its paths cancelled when it
/// stands there), the start heading when unset; physics action 4 when it has no waypoints afterwards.
#[cfg(test)]
pub fn path_to_goal<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let goal = h.goal(unit, sim_world);
    h.drop_path(unit);
    let goal_point = h.goal_destination(goal, unit, Ge3DPoint::default(), sim_world);
    h.route_to_goal((class, unit), goal, goal_point, sim_world);
}

/// Try up to eight directions. A stale session cancels the remaining actions.
fn flee_from<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    enemy: Option<UnitHandle>,
    old_goal: Option<GoalId>,
    sim_world: &mut crate::World,
) -> Option<()> {
    let Escape { mut direction, distance } = h.escape(unit, enemy, sim_world)?;
    let mut count = 0;
    let mut destination;
    loop {
        let here = h.unit(unit, sim_world).location;
        destination = h.move_in_direction(here[0], here[1], direction, distance, sim_world);
        direction = direction.wrapping_add(1) % 8;
        count += 1;
        if count > 7 {
            break;
        }
        if h.can_stand_on([floor(destination[0]), floor(destination[1])], unit, sim_world) {
            break;
        }
    }
    if count <= 7 {
        h.flee_goal(unit, destination, old_goal, sim_world);
        h.start_action(unit, MV_ACTION_PREPARE_TO_MOVE, sim_world);
        h.action_changed(class, unit, sim_world);
    } else {
        idle(h, unit, sim_world);
    }
    Some(())
}

/// Idles the unit through its own class (`mUnitClass->ActionChanged`).
fn idle<H: MoveHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.start_action(unit, MV_ACTION_IDLE, sim_world);
    let unit_class = h.unit(unit, sim_world).class_obj;
    h.action_changed(unit_class, unit, sim_world);
}

/// `EEUnitClass::Flee(unit)`: runs from the unit's pursuer, else idles.
pub fn flee<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let _ = flee_pursuer(h, class, unit, sim_world);
}

fn flee_pursuer<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<()> {
    let old_goal = h.goal(unit, sim_world);
    let enemy = h.pursuer_of(unit, sim_world);
    if enemy.is_some() {
        return flee_from(h, class, unit, enemy, old_goal, sim_world);
    }
    idle(h, unit, sim_world);
    Some(())
}

/// `EEUnitClass::FleeAttacker(unit)`: runs from the last attacker (else the pursuer; neither: `Flee`), then
/// releases the last attacker.
pub fn flee_attacker<H: MoveHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let (old_goal, mut enemy) = h.goal_and_attacker(unit, sim_world);
    if enemy.is_none() {
        enemy = h.pursuer_of(unit, sim_world);
    }
    let completed = if enemy.is_some() {
        flee_from(h, class, unit, enemy, old_goal, sim_world)
    } else {
        flee_pursuer(h, class, unit, sim_world)
    };
    if completed.is_some() {
        h.clear_last_attacker(unit, sim_world);
    }
}

#[cfg(test)]
#[path = "cls_move_tests.rs"]
pub(crate) mod tests;

//! Compose effect and task operations from smaller world operations. Each
//! sequence follows the execution order in EESMEffect.cpp. The active run
//! owns temporary groups, goals, transforms and placement results.

use crate::scenario::run_state::EeScenarioRunState;
use crate::scenario::world_route::{AiToggle, Favorite, LoadKind, WorldOp};
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::um_arctan2;

use crate::scenario::effect::*;

// ---- the statements (`a` the arguments, ids of units, indices of players; `f(x)` a float's bits)

/// The categories (ee/EEUnitClassIDs.h): an airplane, a planet spaceship; and those Set Favorite Units never takes
/// as the land unit (`SMENotLand`).
const CATEGORY_AIRPLANE: i64 = 3;
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
const NOT_LAND: [i64; 22] = [0, 1, 2, 3, 4, 9, 10, 11, 12, 14, 17, 18, 19, 20, 21, 22, 24, 25, 31, 32, 33, 34];
/// `kActionCircle`
const ACTION_CIRCLE: i64 = 1008;
/// The tech node kinds: a wall (`mKind == 6`: the wall planner places it), a wonder (4).
const NODE_WALL: i64 = 6;
const NODE_WONDER: i64 = 4;

/// The action numbers the sequences end with (`kAction*`, ee/EEUnitAction.h).
const ACTION_TAKEOFF: i64 = 1000;
const ACTION_ATTACK_ENEMY_UNIT: i64 = 2001;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const ACTION_DROPOFF_RESOURCE: i64 = 4011;
const ACTION_IDLE: i64 = 5000;
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
const ACTION_MOVE_TO_NEXT_PATROL_POINT: i64 = 8013;
const ACTION_FIND_UNEXPLORED_AREA: i64 = 11002;
const ACTION_TURN_TO_FACE_HEALEE: i64 = 16002;
/// The graphic effects' kinds (ee/EEEffectKindIDs.h).
const EFFECT_SMOKE_MUZZLE_BLAST: i64 = 0x14;
const EFFECT_WINTER_BREATH: i64 = 0x16;
const EFFECT_TRACERS: i64 = 0x21;
const EFFECT_SHELLS: i64 = 0x26;
const EFFECT_RAIN: i64 = 0x2a;
const EFFECT_MARCHING_LINE: i64 = 0x2d;
const EFFECT_SNOW: i64 = 0x3d;
/// `kSMEOneDegree` (0x446090, read by the facing test).
const ONE_DEGREE: f32 = 0.017_453_292;
/// The calamity target kinds (`EE_CALAMITY_TARGET_UNIT`, `_LOCATION`).
const CALAMITY_TARGET_UNIT: i64 = crate::tech::calamity_class::EE_CALAMITY_TARGET_UNIT as i64;
const CALAMITY_TARGET_LOCATION: i64 = crate::tech::calamity_class::EE_CALAMITY_TARGET_LOCATION as i64;

/// Run-local placement and orientation use native coordinates. Only actions
/// owned by another subsystem need to pass through the statement handler.
pub(super) trait EffectWorld {
    fn apply(&mut self, op: WorldOp) -> i64;
    fn state(&mut self) -> &mut EeScenarioRunState;
    fn transform(&self, id: u32) -> Option<GeTransformation>;
    fn created_transform(&self, handle: u64) -> Option<GeTransformation>;
    fn terrain_height(&self, x: i32, y: i32) -> Option<f32>;
    fn off_map_position(&self, id: u32) -> (f32, f32);
    fn cruise_altitude(&self, id: u32) -> f32;

    fn copy_transform(&mut self, id: u32) {
        if let Some(t) = self.transform(id) {
            self.state().mTransformation = t;
        }
    }
}

#[cfg(not(test))]
impl<G: crate::scenario::entry::ScenarioGame> EffectWorld for crate::scenario::host::EeScenarioHost<'_, G> {
    fn apply(&mut self, op: WorldOp) -> i64 {
        self.call_world(op)
    }
    fn state(&mut self) -> &mut EeScenarioRunState {
        self.ctx.run_state_mut().expect("effect run")
    }
    fn transform(&self, id: u32) -> Option<GeTransformation> {
        self.created_transform(crate::scenario::entry::unit_by_id(id.into()))
    }
    fn created_transform(&self, handle: u64) -> Option<GeTransformation> {
        crate::scenario::world_views::unit_transform(handle)
    }
    fn terrain_height(&self, x: i32, y: i32) -> Option<f32> {
        crate::scenario::world_views::read_tile(x, y, crate::world::Tile::height)
    }
    fn off_map_position(&self, id: u32) -> (f32, f32) {
        let handle = crate::scenario::entry::unit_by_id(id.into());
        crate::scenario::world_views::read_complex(handle, |_, _, unit| {
            let p = unit.complex.mU0DC;
            (p.x, p.y)
        })
        .unwrap_or_default()
    }
    fn cruise_altitude(&self, id: u32) -> f32 {
        let handle = crate::scenario::entry::unit_by_id(id.into());
        crate::scenario::world_views::cruise_altitude(handle).unwrap_or_default()
    }
}

pub(super) fn compose(w: &mut dyn EffectWorld, op: WorldOp) -> Option<i64> {
    // SMEAction: the action, then the class's ActionChanged
    let action = |w: &mut dyn EffectWorld, unit: u32, act: i32| {
        w.apply(WorldOp::StartAction(unit, act));
        w.apply(WorldOp::ActionChanged(unit));
    };
    // SMEGroupGoal: the group goal set, the action, the plan
    let group_goal = |w: &mut dyn EffectWorld, act: i64| {
        w.apply(WorldOp::GroupSetGoal);
        w.apply(WorldOp::GroupAction(act as i32));
        w.apply(WorldOp::GroupPlan);
    };
    let unit = |w: &mut dyn EffectWorld, id: i64, field: EffectUnitField| w.apply(WorldOp::Unit(id as u32, field));
    Some(match op {
        WorldOp::Action(arg0, arg1) => {
            action(w, arg0, arg1);
            0
        }
        WorldOp::TaskPrepare(arg0) => {
            w.apply(WorldOp::Detach(arg0));
            w.apply(WorldOp::SetDisabled(arg0, false));
            w.apply(WorldOp::SetCommandable(arg0, true));
            let deletable = unit(w, arg0.into(), EffectUnitField::ClassDeletable);
            w.apply(WorldOp::SetDeletable(arg0, deletable != 0));
            0
        }
        WorldOp::GroupNew(arg0) => {
            w.apply(WorldOp::GroupCreate(arg0));
            w.apply(WorldOp::GroupPend(arg0));
            0
        }
        WorldOp::GroupAddTasked(arg0) => {
            if w.apply(WorldOp::HasComplex(arg0)) != 0
                && unit(w, arg0.into(), EffectUnitField::Air) != 0
                && unit(w, arg0.into(), EffectUnitField::Command) == ACTION_IDLE
            {
                w.apply(WorldOp::ApplyRefuel(arg0));
                w.apply(WorldOp::ApplyRearm(arg0));
            }
            w.apply(WorldOp::GroupAdd(arg0));
            0
        }
        WorldOp::GroupCanGather(arg0) => {
            // both searches first, then the gatherer's test and the carrier's
            w.apply(WorldOp::GroupFind);
            w.apply(WorldOp::GroupFindNaval);
            let can = |w: &mut dyn EffectWorld, slot: usize| {
                w.apply(WorldOp::Found(slot)) != 0 && w.apply(WorldOp::FoundCanGather(slot, arg0)) != 0
            };
            (can(w, 0) || can(w, 1)) as i64
        }
        WorldOp::GroupGather(arg0) | WorldOp::GroupDropoff(arg0) => {
            w.apply(WorldOp::GroupSpreadAtUnit(arg0));
            w.apply(WorldOp::GroupClearGoal);
            let gather = matches!(op, WorldOp::GroupGather(..));
            w.apply((if gather { WorldOp::GoalGather } else { WorldOp::GoalDropoff })(arg0));
            group_goal(w, if gather { ACTION_GATHER_RESOURCE } else { ACTION_DROPOFF_RESOURCE });
            0
        }
        WorldOp::GroupAttack(arg0) => {
            w.apply(WorldOp::GroupSpreadAround(arg0));
            w.apply(WorldOp::GroupClearGoal);
            w.apply(WorldOp::GoalAttack(arg0));
            group_goal(w, ACTION_ATTACK_ENEMY_UNIT);
            0
        }
        WorldOp::Heal(arg0, arg1) => {
            w.apply(WorldOp::UgoalHeal(arg1));
            w.apply(WorldOp::ClearQueue(arg0, 0));
            w.apply(WorldOp::UnitSetGoal(arg0));
            action(w, arg0, ACTION_TURN_TO_FACE_HEALEE as i32);
            0
        }
        WorldOp::LoadGoal(load, target) => {
            use crate::unit_ids::EEUnitGoalKind::{kGoalLoadGarrison, kGoalLoadTransport};
            let (kind, cast) = match load {
                LoadKind::Garrison => (kGoalLoadGarrison, WorldOp::GoalCastGarrison(target)),
                LoadKind::Transport => (kGoalLoadTransport, WorldOp::GoalCastTransport(target)),
            };
            if unit(w, target.into(), EffectUnitField::HasGoal) != 0
                && w.apply(WorldOp::GoalKind(target)) == kind as i64
            {
                w.apply(cast);
                w.apply(WorldOp::GoalAddLoad);
                return Some(0);
            }
            w.apply(WorldOp::GoalNewLoad(kind as u8, target));
            1
        }
        WorldOp::SetGoal(arg0, arg1) | WorldOp::SetGoalClone(arg0, arg1) => {
            w.apply(WorldOp::ClearGoals(arg0, 0));
            let set = if matches!(op, WorldOp::SetGoal(..)) { WorldOp::SetRunGoal } else { WorldOp::SetRunGoalClone };
            w.apply(set(arg0));
            action(w, arg0, arg1);
            0
        }
        WorldOp::LoadFilter(arg0) => {
            w.apply(WorldOp::LoadClear);
            let n = w.apply(WorldOp::GroupCount) as u32;
            for u in 0..n {
                if w.apply(WorldOp::GroupUnitIsNot(u as i32, arg0)) != 0 {
                    w.apply(WorldOp::LoadPushGroupUnit(u as i32));
                }
            }
            w.apply(WorldOp::FilterLoadable(arg0));
            0
        }
        WorldOp::RejectedMove(arg0, arg1) => {
            w.apply(WorldOp::GroupFinish);
            let n = w.apply(WorldOp::RejectedCount) as u32;
            for i in 0..n {
                w.apply(WorldOp::GroupAddRejected(i as usize));
            }
            w.apply(WorldOp::GroupKeepMobile);
            w.apply(WorldOp::GoalTile(arg0, arg1));
            group_goal(w, ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::Repair(arg0, arg1) => {
            w.apply(WorldOp::OrderRepair(arg0, arg1));
            action(w, arg0, ACTION_IDLE as i32);
            0
        }
        WorldOp::Acknowledge(arg0) => {
            if w.apply(WorldOp::GroupFirst) >= 0 {
                w.apply(WorldOp::ApplyAcknowledge(arg0));
            }
            0
        }
        WorldOp::GroupPatrolPoint(arg0) => {
            w.apply(WorldOp::GroupKeepMobile);
            w.apply(WorldOp::GoalPatrolPoint(arg0));
            w.apply(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::GroupPatrolTo(arg0, arg1, arg2, arg3) => {
            w.apply(WorldOp::GoalPatrolNew);
            if w.apply(WorldOp::GroupFirst) >= 0
                && (!arg3 || (w.apply(WorldOp::FirstTileX) != -10000 && w.apply(WorldOp::FirstTileY) != -10000))
            {
                w.apply(WorldOp::PatrolAddFirst(arg0));
                w.apply(WorldOp::PatrolAdd(arg0, arg1, arg2));
                w.apply(WorldOp::FirstAddPatrol);
            }
            w.apply(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::AirQueue(arg0, arg1, arg2, arg3) => {
            w.apply(WorldOp::ClearQueue(arg0, 0));
            w.apply(WorldOp::ClearQueue(arg0, 1));
            w.apply(WorldOp::QueueLocation(arg0, arg1, arg2, arg3, 0));
            w.apply(WorldOp::QueueLocation(arg0, arg1, arg2, arg3, 1));
            w.apply(WorldOp::QueueAddTime(arg0, 1, 1));
            0
        }
        WorldOp::LocationGoal(arg0, arg1, arg2, arg3, arg4) => {
            w.apply(WorldOp::UgoalLocation(arg1, arg2, arg3));
            w.apply(WorldOp::ClearGoals(arg0, 0));
            w.apply(WorldOp::UnitSetGoal(arg0));
            if !arg4 || unit(w, arg0.into(), EffectUnitField::Container) < 0 {
                action(w, arg0, ACTION_TAKEOFF as i32);
            }
            0
        }
        WorldOp::GroupMove(arg0, arg1, arg2) => {
            w.apply(WorldOp::GroupClearGoal);
            w.apply(WorldOp::GoalMove(arg0, arg1, arg2));
            group_goal(w, ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::CalNodes(arg0, arg1) => {
            w.apply(WorldOp::CalClear);
            w.apply(WorldOp::NodeIds(arg0));
            let n = w.apply(WorldOp::NodeCount).max(0) as usize;
            for i in 0..n {
                if w.apply(WorldOp::NodeCalamity(arg0, i)) as u32 == arg1
                    && w.apply(WorldOp::ApplyNodeAvailable(arg0, i)) != 0
                {
                    w.apply(WorldOp::CalPush(i));
                }
            }
            0
        }
        WorldOp::CalValidTarget(caster, target) => i64::from(
            w.apply(WorldOp::CalHas) != 0
                && w.apply(WorldOp::CalKind) == CALAMITY_TARGET_UNIT
                && w.apply(WorldOp::CalIsValidTarget(caster, target)) != 0,
        ),
        WorldOp::CalValidLocation(caster, x, y) => i64::from(
            w.apply(WorldOp::CalHas) != 0
                && w.apply(WorldOp::CalKind) == CALAMITY_TARGET_LOCATION
                && w.apply(WorldOp::CalIsValidLocation(caster, x, y)) != 0,
        ),
        WorldOp::Cast(caster, player, target) => {
            let n = w.apply(WorldOp::CalCount).max(0) as usize;
            for i in 0..n {
                if w.apply(WorldOp::CalContains(caster, player, i)) == 0 {
                    continue;
                }
                w.apply(WorldOp::UgoalCast(caster, target, i));
                w.apply(WorldOp::ClearGoals(caster, 0));
                w.apply(WorldOp::UnitSetGoal(caster));
                action(w, caster, ACTION_PREPARE_TO_MOVE as i32);
                break;
            }
            0
        }
        WorldOp::Unload(arg0, arg1, arg2) => {
            w.apply(WorldOp::UgoalUnload(arg0, arg1, arg2));
            if unit(w, arg0.into(), EffectUnitField::Transport) != 0
                && unit(w, arg0.into(), EffectUnitField::Cargo) > 0
                && w.apply(WorldOp::UgoalCanUnload) != 0
            {
                w.apply(WorldOp::ClearGoals(arg0, 0));
                w.apply(WorldOp::UnitSetGoal(arg0));
            } else {
                w.apply(WorldOp::UgoalDelete);
                w.apply(WorldOp::ClearGoals(arg0, 0));
                w.apply(WorldOp::UgoalPoint(arg1, arg2));
                w.apply(WorldOp::UnitSetGoal(arg0));
            }
            action(w, arg0, ACTION_PREPARE_TO_MOVE as i32);
            0
        }
        WorldOp::AreaLocation(x, y) => {
            w.state().mPlace = Ge2DPoint { x, y };
            0
        }
        WorldOp::ObjectEvaluate(arg0) => {
            if w.apply(WorldOp::ObjectExists(arg0)) == 0 {
                return Some(-1);
            }
            w.apply(WorldOp::ApplyObjectEvaluate(arg0))
        }
        WorldOp::Kill(arg0, arg1) => {
            w.apply(WorldOp::Hold(arg0));
            w.apply(WorldOp::HeldKill(arg1));
            if w.apply(WorldOp::HeldOnNode) == 0 {
                w.apply(WorldOp::HeldPlayerKill);
            }
            0
        }
        WorldOp::FaceTest(id, yaw) => {
            let heading = w.transform(id).map_or_else(|| um_arctan2(0., 0.), |t| um_arctan2(t.m[1][0], t.m[0][0]));
            ((yaw - heading).abs() >= ONE_DEGREE) as i64
        }
        WorldOp::FaceSet(id, yaw) => {
            if let Some(t) = w.transform(id) {
                w.state().mFace = t;
            }
            w.apply(WorldOp::FaceOrient(yaw, 0.0, 0.0));
            w.apply(WorldOp::FaceApply(id));
            let s = w.state();
            let m = &s.mFace.m;
            s.mFacePoint = Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] };
            w.apply(WorldOp::ApplyPlaceOnGround(id));
            0
        }
        WorldOp::FaceGoal(id, yaw) => {
            w.apply(WorldOp::ClearGoals(id, 0));
            w.apply(WorldOp::UgoalFace(id, yaw));
            w.apply(WorldOp::UnitSetGoal(id));
            action(w, id, ACTION_PREPARE_TO_MOVE as i32);
            0
        }
        WorldOp::RefreshPanel => {
            if w.apply(WorldOp::MainForm) != 0 {
                w.apply(WorldOp::RefreshGroup);
            }
            0
        }
        WorldOp::StanceExplore(arg0) => {
            stance_group(w, arg0);
            w.apply(WorldOp::GroupClearGoal);
            w.apply(WorldOp::GoalExplore);
            group_goal(w, ACTION_FIND_UNEXPLORED_AREA);
            0
        }
        WorldOp::Lock(arg0, arg1) => {
            // a single-piece unit (a non-gate, or a gate created by a Create effect) has no second or fourth part
            if (w.apply(WorldOp::Locked(arg0)) != 0) != arg1 {
                w.apply(WorldOp::SetLocked(arg0, arg1));
            }
            for part in [WorldOp::GateSecond, WorldOp::GateFourth] {
                let p = w.apply(part(arg0)) as u64;
                if p != 0 && (w.apply(WorldOp::PartLocked(p)) != 0) != arg1 {
                    w.apply(WorldOp::PartSetLocked(p, arg1));
                }
            }
            0
        }
        WorldOp::StanceTownPatrol(arg0) => {
            if w.apply(WorldOp::TownFind(arg0)) == 0
                || w.apply(WorldOp::TownPatrol) == 0
                || w.apply(WorldOp::PatrolNearest(arg0)) == 0
            {
                return Some(0);
            }
            stance_group(w, arg0);
            w.apply(WorldOp::GoalTownPatrol);
            w.apply(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::Behavior(arg0, arg1) => {
            if w.apply(WorldOp::BehaviorIs(arg0, arg1)) == 0 {
                w.apply(WorldOp::SetBehavior(arg0, arg1));
            }
            0
        }
        WorldOp::PlayerResult(arg0, arg1) => {
            w.apply(WorldOp::SetGameResult(arg0, if arg1 { 1 } else { 2 }));
            w.apply(WorldOp::RemovePlayer(arg1, arg0));
            0
        }
        WorldOp::TechRemove(arg0) => {
            if w.apply(WorldOp::TechMakesUnit(arg0)) != 0 && w.apply(WorldOp::TechClassExists(arg0)) != 0 {
                w.apply(WorldOp::TechReplaceQueued(arg0));
            }
            w.apply(WorldOp::TechObsolete(arg0));
            0
        }
        WorldOp::SeesAll(arg0, arg1) => {
            w.apply(WorldOp::SetSeesAll(arg0, arg1));
            if w.apply(WorldOp::PlayerIsCurrent(arg0)) != 0 {
                w.apply(WorldOp::MinimapRedraw);
            }
            0
        }
        WorldOp::CivPoints(arg0, arg1) => {
            w.apply(WorldOp::CivAdd(arg0, arg1));
            w.apply(WorldOp::CivBlink);
            trumpets(w);
            0
        }
        WorldOp::TriggerSet(index, change) => {
            use crate::scenario::world_route::TriggerChange::*;
            w.apply(match change {
                ResetTimer => WorldOp::TriggerStart(index, 0),
                SetOn(on) => WorldOp::ApplyTriggerOn(index, on),
                SetFired(fired) => WorldOp::ApplyTriggerFired(index, fired),
            });
            0
        }
        WorldOp::GfxBegin(arg0) => {
            let graphic = w.apply(WorldOp::GfxGet(arg0)) as u64;
            if graphic == 0 {
                return Some(-1);
            }
            w.apply(WorldOp::GfxLoad);
            let kind = w.apply(WorldOp::GfxKind(graphic));
            let weather = matches!(kind, EFFECT_RAIN | EFFECT_SNOW);
            let pair =
                matches!(kind, EFFECT_TRACERS | EFFECT_SHELLS | EFFECT_WINTER_BREATH | EFFECT_SMOKE_MUZZLE_BLAST);
            (if weather { EE_SCENARIO_GFX_WEATHER } else { 0 })
                | (if pair { EE_SCENARIO_GFX_PAIR } else { 0 })
                | (if kind == EFFECT_MARCHING_LINE { EE_SCENARIO_GFX_MARCHING } else { 0 })
        }
        WorldOp::GfxPlaced(arg0, arg1) => {
            let x = arg0 as f32 + 0.5;
            let y = arg1 as f32 + 0.5;
            let mut z = w.terrain_height(arg0, arg1).unwrap_or_default();
            if w.apply(WorldOp::TileWater(arg0, arg1)) != 0 {
                z = 0.0;
            }
            w.state().mPoint = Ge3DPoint { x, y, z };
            w.apply(WorldOp::PlacedCreate);
            0
        }
        WorldOp::Weather(enabled) => {
            if w.apply(WorldOp::EnvExists) != 0 {
                w.apply(WorldOp::EnvSet(enabled));
            }
            0
        }
        WorldOp::AiToggle(player, toggle, on) => w.apply(match toggle {
            AiToggle::Active => WorldOp::AiSetActive(player, on),
            AiToggle::Cheating => WorldOp::AiSetCheating(player, on),
            AiToggle::Attack => WorldOp::AiSetAttack(player, on),
            AiToggle::Defense => WorldOp::AiSetDefense(player, on),
            AiToggle::Building => WorldOp::AiSetBuilding(player, on),
            AiToggle::Exploration => WorldOp::AiSetExploration(player, on),
            AiToggle::IgnoreOthers => WorldOp::AiIgnoreOthers(player, on),
            AiToggle::Gathering => WorldOp::AiSetGathering(player, on),
        }),
        WorldOp::AiFavorite(player, favorite, class) => w.apply(match favorite {
            Favorite::Air => WorldOp::AiFavoriteAir(player, class),
            Favorite::Land => WorldOp::AiFavoriteLand(player, class),
            Favorite::Sea => WorldOp::AiFavoriteSea(player, class),
        }),
        WorldOp::CameraZoom(level) => {
            w.apply(WorldOp::CameraMode);
            w.apply(WorldOp::CameraSetZoom(level));
            0
        }
        WorldOp::AreaTakeOffMap(arg0) => {
            take_off_map(w, arg0);
            0
        }
        WorldOp::AreaPlace(arg0) => {
            place_in_area(w, arg0);
            0
        }
        WorldOp::TechAdd(arg0) => {
            tech_add(w, arg0);
            0
        }
        WorldOp::Class(arg0) => class_value(w, arg0),
        _ => return None,
    })
}

/// `SMETakeOffMap`: Task-Area with an unset area takes unit `id` off the map (its 2D position kept, out of its
/// airport, out of the selection).
fn take_off_map(w: &mut dyn EffectWorld, id: u32) {
    let airport_out = |w: &mut dyn EffectWorld| {
        if w.apply(WorldOp::Airport(id)) != 0 {
            w.apply(WorldOp::AirportRemove(id));
        }
        if w.apply(WorldOp::SelectedLocally(id)) != 0 {
            w.apply(WorldOp::Post424);
        }
    };
    if w.apply(WorldOp::LandBuilding(id)) == 0 {
        // (the original tests IsLandBuilding again here: its linked parts' branch is never taken)
        w.apply(WorldOp::LandBuilding(id));
        w.copy_transform(id);
        w.apply(WorldOp::Set2DFromT(id));
        airport_out(w);
        w.apply(WorldOp::TakeOffMap(id));
        if w.apply(WorldOp::OffMapInfo(id)) != 0 {
            w.apply(WorldOp::OffMapReason(id));
        }
    } else {
        w.copy_transform(id);
        w.apply(WorldOp::LastMapPosition(id));
        w.apply(WorldOp::Set2DFromT(id));
    }
    airport_out(w);
}

/// `SMEPlaceInArea`: Task-Area's off-map unit `id` placed in the task area (the object's area check pointed at it
/// for FindPlacement), on the ground at the location's tile, turned with the terrain, idle or circling.
fn place_in_area(w: &mut dyn EffectWorld, id: u32) {
    let saved =
        [w.apply(WorldOp::ObjInAreaCheck), w.apply(WorldOp::ObjArea), w.apply(WorldOp::ObjNearCheck)].map(|v| v as u32);
    w.apply(WorldOp::ObjSetInAreaCheck(1));
    let area = w.apply(WorldOp::EffectTaskArea) as u32;
    w.apply(WorldOp::ObjSetArea(area));
    w.apply(WorldOp::ObjSetNearCheck(0));
    if w.apply(WorldOp::TaskAreaOffMap) != 0 || w.apply(WorldOp::TaskFindPlacement(id)) != 0 {
        w.copy_transform(id);
        if w.apply(WorldOp::TaskAreaOffMap) != 0 {
            let (x, y) = w.off_map_position(id);
            let m = &mut w.state().mTransformation.m;
            m[0][3] = x;
            m[1][3] = y;
        } else {
            let Ge2DPoint { x, y } = w.state().mPlace;
            let m = &mut w.state().mTransformation.m;
            if x == -10000.0 {
                m[0][3] = -10000.0;
                m[1][3] = -10000.0;
            } else {
                m[0][3] = x + 0.5;
                m[1][3] = y + 0.5;
                if let Some(height) = w.terrain_height(x as i32, y as i32) {
                    if w.apply(WorldOp::UnitAir(id)) == 0 {
                        w.state().mTransformation.m[2][3] = height;
                    } else if w.transform(id).map_or(0., |t| t.m[2][3]) < height {
                        let altitude = w.cruise_altitude(id);
                        w.state().mTransformation.m[2][3] = altitude;
                    }
                }
            }
        }
        if w.state().mTransformation.m[0][3] != -10000.0 {
            w.state().reset_ground();
            if w.apply(WorldOp::Pitches(id)) != 0 {
                w.apply(WorldOp::TerrainPitch);
            }
            if w.apply(WorldOp::Rolls(id)) != 0 {
                w.apply(WorldOp::TerrainRoll);
            }
            w.apply(WorldOp::TOrientHeading(id));
            if w.apply(WorldOp::ContainerNull(id)) != 0 {
                w.apply(WorldOp::ApplyTApply(id));
            } else {
                w.apply(WorldOp::UnloadCargo(id));
            }
            let size = w.apply(WorldOp::TileSize(id)) as i32;
            if size > 1 {
                let offset = size as f32 * 0.5;
                let m = &mut w.state().mTransformation.m;
                m[0][3] += offset;
                m[1][3] += offset;
                w.apply(WorldOp::TSetLocation(id));
            }
            if w.apply(WorldOp::Airport(id)) != 0 {
                w.apply(WorldOp::AirportAdd(id));
            }
            let category = w.apply(WorldOp::Category(id));
            let circles = (category == CATEGORY_AIRPLANE || category == CATEGORY_PLANET_SPACESHIP)
                && (w.apply(WorldOp::FlightTime(id)) != 0 || w.apply(WorldOp::HomeBase(id)) != 0);
            w.apply(WorldOp::StartAction(id, if circles { ACTION_CIRCLE } else { ACTION_IDLE } as i32));
            w.apply(WorldOp::ActionChanged(id));
        }
    }
    w.apply(WorldOp::ObjSetInAreaCheck(saved[0]));
    w.apply(WorldOp::ObjSetArea(saved[1]));
    w.apply(WorldOp::ObjSetNearCheck(saved[2]));
}

/// `SMETechAdd`: Modify Tech Tree's add for player `p`: an epoch's node made available (the range raised), any other
/// node researched past the epochs, its unit media loaded.
fn tech_add(w: &mut dyn EffectWorld, p: i32) {
    let tech = w.apply(WorldOp::EffectTech) as i32;
    if tech < w.apply(WorldOp::EpochCount) as i32 {
        if (w.apply(WorldOp::TreeEndEpoch(p)) as i32) < tech {
            w.apply(WorldOp::TreeResetRange(p));
        }
        w.apply(WorldOp::TechMakeAvailable(p));
        return;
    }
    for op in [
        WorldOp::TechMakeAvailable,
        WorldOp::TechEpochZero,
        WorldOp::TechObsoleteEpoch,
        WorldOp::TechScenObsoleted,
        WorldOp::TechSetObsolete,
    ] {
        w.apply(op(p));
    }
    if w.apply(WorldOp::TechNeedsMedia(p)) != 0 {
        w.apply(WorldOp::TechLoadMedia(p));
        w.apply(WorldOp::TechMediaLoaded(p));
    }
    if w.apply(WorldOp::ApplyTechKind(p)) == NODE_WONDER {
        w.apply(WorldOp::TreeWondersZero(p));
    }
    w.apply(WorldOp::TechResearch(p));
}

/// `SMEClassValue`: class `c`'s tests for Set Favorite Units (`EE_SCENARIO_CLASS_*`; 0 for no class).
fn class_value(w: &mut dyn EffectWorld, c: i32) -> i64 {
    if c < 0 || c as u64 >= w.apply(WorldOp::ClassCount) as u64 || w.apply(WorldOp::ClassExists(c)) == 0 {
        return 0;
    }
    let mut v = EE_SCENARIO_CLASS_EXISTS;
    for (op, flag) in [
        (WorldOp::ClassAir(c), EE_SCENARIO_CLASS_AIR),
        (WorldOp::ClassSea(c), EE_SCENARIO_CLASS_SEA),
        (WorldOp::ClassProjectile(c), EE_SCENARIO_CLASS_PROJECTILE),
        (WorldOp::ClassLandBuilding(c), EE_SCENARIO_CLASS_LAND_BUILDING),
        (WorldOp::ClassAttacks(c), EE_SCENARIO_CLASS_ATTACKS),
        (WorldOp::ClassMoves(c), EE_SCENARIO_CLASS_MOVES),
        (WorldOp::ClassFliesOver(c), EE_SCENARIO_CLASS_FLIES_OVER),
    ] {
        if w.apply(op) != 0 {
            v |= flag;
        }
    }
    if NOT_LAND.contains(&w.apply(WorldOp::ClassCategory(c))) {
        v |= EE_SCENARIO_CLASS_NOT_LAND;
    }
    v
}

/// Use the selected object's unit class when copying an existing unit.
/// Placement always uses the resolved unit type.
pub(super) fn create_unit(w: &mut dyn EffectWorld, player: i32, unit_type: i32, copy_from: Option<u32>) {
    let class = match copy_from {
        Some(index) => w.apply(WorldOp::ObjectUnitClass(index)),
        None => w.apply(WorldOp::CreationClass(unit_type)),
    } as u64;
    if w.apply(WorldOp::FindPlacement(unit_type)) == 0 {
        return;
    }
    let unit = if w.apply(WorldOp::CreationTechNode(player, class)) != 0
        && w.apply(WorldOp::CreationTechKind(player, class)) == NODE_WALL
    {
        let location = &mut w.state().mCreateLocation;
        location.x += 0.5;
        location.y += 0.5;
        w.apply(WorldOp::PlanWall(class, player));
        let unit = w.apply(WorldOp::PiecesFirst);
        w.apply(WorldOp::PiecesClear);
        unit
    } else {
        w.apply(WorldOp::IsLandBuilding(class));
        w.apply(WorldOp::Create(class, player))
    } as u64;
    if w.apply(WorldOp::OnNode(unit)) != 0 {
        w.apply(WorldOp::SetBuilt(unit));
    }
    if w.apply(WorldOp::Air(unit)) != 0 {
        w.apply(WorldOp::CreationRefuel(unit));
        w.apply(WorldOp::CreationRearm(unit));
        // towards the map centre
        let size = w.apply(WorldOp::MapSize) as f32;
        let Ge2DPoint { x, y } = w.state().mCreateLocation;
        let mut direction = GeVector { x: size * 0.5 - x, y: size * 0.5 - y, z: 0.0 };
        direction.normalize();
        let heading = um_arctan2(-direction.x, direction.y);
        if let Some(t) = w.created_transform(unit) {
            w.state().mCreateTransform = t;
        }
        w.apply(WorldOp::TOrient(heading));
        w.apply(WorldOp::CreationTApply(unit));
    }
    if w.apply(WorldOp::OnNode(unit)) != 0 && w.apply(WorldOp::ComplexPower(unit)) as i32 > 0 {
        w.apply(WorldOp::SetPower(unit));
    }
    w.apply(WorldOp::Pending(player));
    w.apply(WorldOp::Flush);
    w.apply(WorldOp::CreationPlaceOnGround(unit));
    if w.apply(WorldOp::AttributeCheck) != 0 {
        w.apply(WorldOp::CreationChangeUnit(unit));
    }
    if copy_from.is_none() {
        w.apply(WorldOp::PushCreated(unit));
    }
    if w.apply(WorldOp::Sound(unit)) != 0 && w.apply(WorldOp::SoundLocal(unit)) != 0 {
        w.apply(WorldOp::CreationSoundPlay(unit));
    }
}

/// A stance's group of one unit: made, the unit added, pending on its player, kept mobile.
fn stance_group(w: &mut dyn EffectWorld, id: u32) {
    w.apply(WorldOp::UnitGroupCreate(id));
    w.apply(WorldOp::GroupAddComplex(id));
    w.apply(WorldOp::UnitGroupPend(id));
    w.apply(WorldOp::GroupKeepMobile);
}

/// `SMEPlayTrumpets`: the trumpets' sound played when it exists.
fn trumpets(w: &mut dyn EffectWorld) {
    if w.apply(WorldOp::Trumpets) != 0 {
        w.apply(WorldOp::TrumpetsPlay);
    }
}

#[cfg(test)]
#[path = "world_compose_tests.rs"]
mod tests;

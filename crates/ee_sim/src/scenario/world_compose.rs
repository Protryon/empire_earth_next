//! Compose effect and task operations from smaller world operations. Each
//! sequence follows the execution order in EESMEffect.cpp. The active run
//! owns temporary groups, goals, transforms and placement results.

use crate::scenario::world_route::{AiToggle, Favorite, LoadKind, WorldOp};
use ee_base::math::types::GeVector;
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

fn bits(v: f32) -> i64 {
    v.to_bits() as i64
}

fn float(v: i64) -> f32 {
    f32::from_bits(v as u32)
}

fn pack(x: i64, y: i64) -> i64 {
    (x as u32 as i64) | ((y as u32 as u64) << 32) as i64
}

/// The world operation `op` with `a` composed of the C++ statements `cpp` runs, or `None` when the C++ answers it.
pub fn compose(cpp: &mut dyn FnMut(WorldOp) -> i64, op: WorldOp) -> Option<i64> {
    let w = cpp;
    // SMEAction: the action, then the class's ActionChanged
    let action = |w: &mut dyn FnMut(WorldOp) -> i64, unit: i64, act: i64| {
        w(WorldOp::StartAction(unit, act));
        w(WorldOp::ActionChanged(unit));
    };
    // SMEGroupGoal: the group goal set, the action, the plan
    let group_goal = |w: &mut dyn FnMut(WorldOp) -> i64, act: i64| {
        w(WorldOp::GroupSetGoal);
        w(WorldOp::GroupAction(act as i32));
        w(WorldOp::GroupPlan);
    };
    let unit = |w: &mut dyn FnMut(WorldOp) -> i64, id: i64, field: EffectUnitField| w(WorldOp::Unit(id, field));
    Some(match op {
        WorldOp::Action(arg0, arg1) => {
            action(w, arg0, arg1);
            0
        }
        WorldOp::TaskPrepare(arg0) => {
            w(WorldOp::Detach(arg0.into()));
            w(WorldOp::SetDisabled(arg0, false));
            w(WorldOp::SetCommandable(arg0, true));
            let deletable = unit(w, arg0.into(), EffectUnitField::ClassDeletable);
            w(WorldOp::SetDeletable(arg0, deletable != 0));
            0
        }
        WorldOp::GroupNew(arg0) => {
            w(WorldOp::GroupCreate(arg0));
            w(WorldOp::GroupPend(arg0));
            0
        }
        WorldOp::GroupAddTasked(arg0) => {
            if w(WorldOp::HasComplex(arg0.into())) != 0
                && unit(w, arg0.into(), EffectUnitField::Air) != 0
                && unit(w, arg0.into(), EffectUnitField::Command) == ACTION_IDLE
            {
                w(WorldOp::ApplyRefuel(arg0.into()));
                w(WorldOp::ApplyRearm(arg0.into()));
            }
            w(WorldOp::GroupAdd(arg0));
            0
        }
        WorldOp::GroupCanGather(arg0) => {
            // both searches first, then the gatherer's test and the carrier's
            w(WorldOp::GroupFind);
            w(WorldOp::GroupFindNaval);
            let can = |w: &mut dyn FnMut(WorldOp) -> i64, slot: usize| {
                w(WorldOp::Found(slot)) != 0 && w(WorldOp::FoundCanGather(slot, arg0)) != 0
            };
            (can(w, 0) || can(w, 1)) as i64
        }
        WorldOp::GroupGather(arg0) | WorldOp::GroupDropoff(arg0) => {
            w(WorldOp::GroupSpreadAtUnit(arg0));
            w(WorldOp::GroupClearGoal);
            let gather = matches!(op, WorldOp::GroupGather(..));
            w((if gather { WorldOp::GoalGather } else { WorldOp::GoalDropoff })(arg0));
            group_goal(w, if gather { ACTION_GATHER_RESOURCE } else { ACTION_DROPOFF_RESOURCE });
            0
        }
        WorldOp::GroupAttack(arg0) => {
            w(WorldOp::GroupSpreadAround(arg0));
            w(WorldOp::GroupClearGoal);
            w(WorldOp::GoalAttack(arg0));
            group_goal(w, ACTION_ATTACK_ENEMY_UNIT);
            0
        }
        WorldOp::Heal(arg0, arg1) => {
            w(WorldOp::UgoalHeal(arg1));
            w(WorldOp::ClearQueue(arg0, 0));
            w(WorldOp::UnitSetGoal(arg0));
            action(w, arg0.into(), ACTION_TURN_TO_FACE_HEALEE);
            0
        }
        WorldOp::LoadGoal(load, target) => {
            use crate::unit_ids::EEUnitGoalKind::{kGoalLoadGarrison, kGoalLoadTransport};
            let (kind, cast) = match load {
                LoadKind::Garrison => (kGoalLoadGarrison, WorldOp::GoalCastGarrison(target)),
                LoadKind::Transport => (kGoalLoadTransport, WorldOp::GoalCastTransport(target)),
            };
            if unit(w, target.into(), EffectUnitField::HasGoal) != 0
                && w(WorldOp::GoalKind(target.into())) == kind as i64
            {
                w(cast);
                w(WorldOp::GoalAddLoad);
                return Some(0);
            }
            w(WorldOp::GoalNewLoad(kind as u8, target));
            1
        }
        WorldOp::SetGoal(arg0, arg1) | WorldOp::SetGoalClone(arg0, arg1) => {
            w(WorldOp::ClearGoals(arg0, 0));
            let set = if matches!(op, WorldOp::SetGoal(..)) { WorldOp::SetRunGoal } else { WorldOp::SetRunGoalClone };
            w(set(arg0));
            action(w, arg0.into(), arg1.into());
            0
        }
        WorldOp::LoadFilter(arg0) => {
            w(WorldOp::LoadClear);
            let n = w(WorldOp::GroupCount) as u32;
            for u in 0..n {
                if w(WorldOp::GroupUnitIsNot(u as i32, arg0)) != 0 {
                    w(WorldOp::LoadPushGroupUnit(u as i32));
                }
            }
            w(WorldOp::FilterLoadable(arg0));
            0
        }
        WorldOp::RejectedMove(arg0, arg1) => {
            w(WorldOp::GroupFinish);
            let n = w(WorldOp::RejectedCount) as u32;
            for i in 0..n {
                w(WorldOp::GroupAddRejected(i as usize));
            }
            w(WorldOp::GroupKeepMobile);
            w(WorldOp::GoalTile(arg0, arg1));
            group_goal(w, ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::Repair(arg0, arg1) => {
            w(WorldOp::OrderRepair(arg0, arg1));
            action(w, arg0.into(), ACTION_IDLE);
            0
        }
        WorldOp::Acknowledge(arg0) => {
            if w(WorldOp::GroupFirst) >= 0 {
                w(WorldOp::ApplyAcknowledge(arg0));
            }
            0
        }
        WorldOp::GroupPatrolPoint(arg0) => {
            w(WorldOp::GroupKeepMobile);
            w(WorldOp::GoalPatrolPoint(arg0));
            w(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::GroupPatrolTo(arg0, arg1, arg2, arg3) => {
            w(WorldOp::GoalPatrolNew);
            if w(WorldOp::GroupFirst) >= 0
                && (!arg3 || (w(WorldOp::FirstTileX) != -10000 && w(WorldOp::FirstTileY) != -10000))
            {
                w(WorldOp::PatrolAddFirst(arg0));
                w(WorldOp::PatrolAdd(arg0, arg1, arg2));
                w(WorldOp::FirstAddPatrol);
            }
            w(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::AirQueue(arg0, arg1, arg2, arg3) => {
            w(WorldOp::ClearQueue(arg0, 0));
            w(WorldOp::ClearQueue(arg0, 1));
            w(WorldOp::QueueLocation(arg0, arg1, arg2, arg3, 0));
            w(WorldOp::QueueLocation(arg0, arg1, arg2, arg3, 1));
            w(WorldOp::QueueAddTime(arg0, 1, 1));
            0
        }
        WorldOp::LocationGoal(arg0, arg1, arg2, arg3, arg4) => {
            w(WorldOp::UgoalLocation(arg1, arg2, arg3));
            w(WorldOp::ClearGoals(arg0, 0));
            w(WorldOp::UnitSetGoal(arg0));
            if !arg4 || unit(w, arg0.into(), EffectUnitField::Container) < 0 {
                action(w, arg0.into(), ACTION_TAKEOFF);
            }
            0
        }
        WorldOp::GroupMove(arg0, arg1, arg2) => {
            w(WorldOp::GroupClearGoal);
            w(WorldOp::GoalMove(arg0, arg1, arg2));
            group_goal(w, ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::CalNodes(arg0, arg1) => {
            w(WorldOp::CalClear);
            w(WorldOp::NodeIds(arg0));
            let n = w(WorldOp::NodeCount);
            for i in 0..n {
                if w(WorldOp::NodeCalamity(arg0, i)) as u32 == arg1 as u32
                    && w(WorldOp::ApplyNodeAvailable(arg0, i)) != 0
                {
                    w(WorldOp::CalPush(i));
                }
            }
            0
        }
        WorldOp::CalValidTarget(arg0, arg1) | WorldOp::CalValidLocation(arg0, arg1, _) => {
            let target = matches!(op, WorldOp::CalValidTarget(..));
            let arg2 = if let WorldOp::CalValidLocation(_, _, y) = op { y } else { 0 };
            let kind = if target { CALAMITY_TARGET_UNIT } else { CALAMITY_TARGET_LOCATION };
            (w(WorldOp::CalHas) != 0
                && w(WorldOp::CalKind) == kind
                && if target {
                    w(WorldOp::CalIsValidTarget(arg0, arg1)) != 0
                } else {
                    w(WorldOp::CalIsValidLocation(arg0, arg1, arg2)) != 0
                }) as i64
        }
        WorldOp::Cast(arg0, arg1, arg2, arg3, arg4) => {
            let n = w(WorldOp::CalCount);
            for i in 0..n {
                if w(WorldOp::CalContains(arg0, arg3, i)) == 0 {
                    continue;
                }
                w(WorldOp::UgoalCast(arg0, arg1, arg2, arg4, i));
                w(WorldOp::ClearGoals(arg0 as u32, 0));
                w(WorldOp::UnitSetGoal(arg0 as u32));
                action(w, arg0, ACTION_PREPARE_TO_MOVE);
                break;
            }
            0
        }
        WorldOp::Unload(arg0, arg1, arg2) => {
            w(WorldOp::UgoalUnload(arg0, arg1, arg2));
            if unit(w, arg0.into(), EffectUnitField::Transport) != 0
                && unit(w, arg0.into(), EffectUnitField::Cargo) > 0
                && w(WorldOp::UgoalCanUnload) != 0
            {
                w(WorldOp::ClearGoals(arg0, 0));
                w(WorldOp::UnitSetGoal(arg0));
            } else {
                w(WorldOp::UgoalDelete);
                w(WorldOp::ClearGoals(arg0, 0));
                w(WorldOp::UgoalPoint(arg1, arg2));
                w(WorldOp::UnitSetGoal(arg0));
            }
            action(w, arg0.into(), ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::AreaLocation(arg0, arg1) => w(WorldOp::PlaceSet(arg0, arg1)),
        WorldOp::AreaState(arg0) => {
            if w(WorldOp::AreaExists(arg0)) == 0 {
                return Some(-1);
            }
            let unset = w(WorldOp::AreaUnset(arg0)) != 0;
            let off = w(WorldOp::AreaOffMap(arg0)) != 0;
            unset as i64 | ((off as i64) << 1)
        }
        WorldOp::ObjectEvaluate(arg0) => {
            if w(WorldOp::ObjectExists(arg0)) == 0 {
                return Some(-1);
            }
            w(WorldOp::ApplyObjectEvaluate(arg0))
        }
        WorldOp::TileHeight(arg0, arg1) => {
            if w(WorldOp::TileExists(arg0, arg1)) == 0 {
                return Some(-1);
            }
            w(WorldOp::ApplyTileHeight(arg0, arg1))
        }
        WorldOp::Kill(arg0, arg1) => {
            w(WorldOp::Hold(arg0));
            w(WorldOp::HeldKill(arg1));
            if w(WorldOp::HeldOnNode) == 0 {
                w(WorldOp::HeldPlayerKill);
            }
            0
        }
        WorldOp::FaceTest(arg0, arg1) => {
            let y = w(WorldOp::LocationAt(arg0, 1, 0));
            let x = w(WorldOp::LocationAt(arg0, 0, 0));
            let heading = um_arctan2(float(y), float(x));
            ((float(arg1) - heading).abs() >= ONE_DEGREE) as i64
        }
        WorldOp::FaceSet(arg0, arg1) => {
            w(WorldOp::FaceFromUnit(arg0));
            w(WorldOp::FaceOrient(arg1, bits(0.0), bits(0.0)));
            w(WorldOp::FaceApply(arg0));
            w(WorldOp::FacePoint);
            w(WorldOp::ApplyPlaceOnGround(arg0));
            0
        }
        WorldOp::FaceGoal(arg0, arg1) => {
            w(WorldOp::ClearGoals(arg0 as u32, 0));
            w(WorldOp::UgoalFace(arg0, arg1));
            w(WorldOp::UnitSetGoal(arg0 as u32));
            action(w, arg0, ACTION_PREPARE_TO_MOVE);
            0
        }
        WorldOp::RefreshPanel => {
            if w(WorldOp::MainForm) != 0 {
                w(WorldOp::RefreshGroup);
            }
            0
        }
        WorldOp::StanceExplore(arg0) => {
            stance_group(w, arg0);
            w(WorldOp::GroupClearGoal);
            w(WorldOp::GoalExplore);
            group_goal(w, ACTION_FIND_UNEXPLORED_AREA);
            0
        }
        WorldOp::Lock(arg0, arg1) => {
            // a single-piece unit (a non-gate, or a gate created by a Create effect) has no second or fourth part
            if (w(WorldOp::Locked(arg0)) != 0) != (arg1 != 0) {
                w(WorldOp::SetLocked(arg0, arg1));
            }
            for part in [WorldOp::GateSecond, WorldOp::GateFourth] {
                let p = w(part(arg0));
                if p != 0 && (w(WorldOp::PartLocked(p)) != 0) != (arg1 != 0) {
                    w(WorldOp::PartSetLocked(p, arg1));
                }
            }
            0
        }
        WorldOp::StanceTownPatrol(arg0) => {
            if w(WorldOp::TownFind(arg0)) == 0 || w(WorldOp::TownPatrol) == 0 || w(WorldOp::PatrolNearest(arg0)) == 0 {
                return Some(0);
            }
            stance_group(w, arg0);
            w(WorldOp::GoalTownPatrol);
            w(WorldOp::GroupClearGoal);
            group_goal(w, ACTION_MOVE_TO_NEXT_PATROL_POINT);
            0
        }
        WorldOp::Behavior(arg0, arg1) => {
            if w(WorldOp::BehaviorIs(arg0, arg1)) == 0 {
                w(WorldOp::SetBehavior(arg0, arg1));
            }
            0
        }
        WorldOp::PlayerResult(arg0, arg1) => {
            w(WorldOp::SetGameResult(arg0, if arg1 != 0 { 1 } else { 2 }));
            w(WorldOp::RemovePlayer((arg1 != 0) as i64, arg0));
            0
        }
        WorldOp::Fade(arg0) => w(if arg0 != 0 { WorldOp::FadeIn } else { WorldOp::FadeOut }),
        WorldOp::TechRemove(arg0) => {
            if w(WorldOp::TechMakesUnit(arg0)) != 0 && w(WorldOp::TechClassExists(arg0)) != 0 {
                w(WorldOp::TechReplaceQueued(arg0));
            }
            w(WorldOp::TechObsolete(arg0));
            0
        }
        WorldOp::SeesAll(arg0, arg1) => {
            w(WorldOp::SetSeesAll(arg0, arg1));
            if w(WorldOp::PlayerIsCurrent(arg0)) != 0 {
                w(WorldOp::MinimapRedraw);
            }
            0
        }
        WorldOp::CivPoints(arg0, arg1) => {
            w(WorldOp::CivAdd(arg0, arg1));
            w(WorldOp::CivBlink);
            trumpets(w);
            0
        }
        WorldOp::FlareUnitTile(arg0) => {
            if w(WorldOp::UnitHasComplex(arg0)) != 0 && w(WorldOp::UnitInContainer(arg0)) == 0 {
                if w(WorldOp::UnitOnTile(arg0)) == 0 {
                    return Some(-1);
                }
                let (x, y) = (w(WorldOp::UnitTileX(arg0)), w(WorldOp::UnitTileY(arg0)));
                return Some(pack(x, y));
            }
            if w(WorldOp::ContainerOnTile(arg0)) == 0 {
                return Some(-1);
            }
            let (x, y) = (w(WorldOp::ContainerTileX(arg0)), w(WorldOp::ContainerTileY(arg0)));
            pack(x, y)
        }
        WorldOp::TriggerSet(arg0, arg1, arg2) => {
            let set = match arg1 {
                0 => WorldOp::TriggerStart,
                1 => WorldOp::ApplyTriggerOn,
                _ => WorldOp::ApplyTriggerFired,
            };
            w(set(arg0, arg2));
            0
        }
        WorldOp::GfxBegin(arg0) => {
            let graphic = w(WorldOp::GfxGet(arg0));
            if graphic == 0 {
                return Some(-1);
            }
            w(WorldOp::GfxLoad);
            let kind = w(WorldOp::GfxKind(graphic));
            let weather = matches!(kind, EFFECT_RAIN | EFFECT_SNOW);
            let pair =
                matches!(kind, EFFECT_TRACERS | EFFECT_SHELLS | EFFECT_WINTER_BREATH | EFFECT_SMOKE_MUZZLE_BLAST);
            (if weather { EE_SCENARIO_GFX_WEATHER } else { 0 })
                | (if pair { EE_SCENARIO_GFX_PAIR } else { 0 })
                | (if kind == EFFECT_MARCHING_LINE { EE_SCENARIO_GFX_MARCHING } else { 0 })
        }
        WorldOp::GfxWeather(arg0, arg1, arg2) => {
            match arg0 {
                0 => {
                    w(WorldOp::TilesClear);
                }
                1 => {
                    w(WorldOp::TilesPush(arg1, arg2));
                }
                _ => {
                    w(WorldOp::WeatherCreate);
                }
            }
            0
        }
        WorldOp::GfxPlaced(arg0, arg1) => {
            let x = (arg0 as i32) as f32 + 0.5;
            let y = (arg1 as i32) as f32 + 0.5;
            let mut z = float(w(WorldOp::TileGetHeight(arg0, arg1)));
            if w(WorldOp::TileWater(arg0, arg1)) != 0 {
                z = 0.0;
            }
            w(WorldOp::PointSet(bits(x), bits(y), bits(z)));
            w(WorldOp::PlacedCreate);
            0
        }
        WorldOp::Weather(arg0) => {
            if w(WorldOp::EnvExists) != 0 {
                w(WorldOp::EnvSet(arg0));
            }
            0
        }
        WorldOp::AiToggle(player, toggle, on) => w(match toggle {
            AiToggle::Active => WorldOp::AiSetActive(player, on),
            AiToggle::Cheating => WorldOp::AiSetCheating(player, on),
            AiToggle::Attack => WorldOp::AiSetAttack(player, on),
            AiToggle::Defense => WorldOp::AiSetDefense(player, on),
            AiToggle::Building => WorldOp::AiSetBuilding(player, on),
            AiToggle::Exploration => WorldOp::AiSetExploration(player, on),
            AiToggle::IgnoreOthers => WorldOp::AiIgnoreOthers(player, on),
            AiToggle::Gathering => WorldOp::AiSetGathering(player, on),
        }),
        WorldOp::AiFavorite(player, favorite, class) => w(match favorite {
            Favorite::Air => WorldOp::AiFavoriteAir(player, class),
            Favorite::Land => WorldOp::AiFavoriteLand(player, class),
            Favorite::Sea => WorldOp::AiFavoriteSea(player, class),
        }),
        WorldOp::CameraZoom(level) => {
            w(WorldOp::CameraMode);
            w(WorldOp::CameraSetZoom(level));
            0
        }
        WorldOp::AreaTakeOffMap(arg0) => {
            take_off_map(w, arg0.into());
            0
        }
        WorldOp::AreaPlace(arg0) => {
            place_in_area(w, arg0.into());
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
fn take_off_map(w: &mut dyn FnMut(WorldOp) -> i64, id: i64) {
    let airport_out = |w: &mut dyn FnMut(WorldOp) -> i64| {
        if w(WorldOp::Airport(id)) != 0 {
            w(WorldOp::AirportRemove(id));
        }
        if w(WorldOp::SelectedLocally(id)) != 0 {
            w(WorldOp::Post424);
        }
    };
    if w(WorldOp::LandBuilding(id)) == 0 {
        // (the original tests IsLandBuilding again here: its linked parts' branch is never taken)
        w(WorldOp::LandBuilding(id));
        w(WorldOp::TFromUnit(id));
        w(WorldOp::Set2DFromT(id));
        airport_out(w);
        w(WorldOp::TakeOffMap(id));
        if w(WorldOp::OffMapInfo(id)) != 0 {
            w(WorldOp::OffMapReason(id));
        }
    } else {
        w(WorldOp::TFromUnit(id));
        w(WorldOp::LastMapPosition(id));
        w(WorldOp::Set2DFromT(id));
    }
    airport_out(w);
}

/// `SMEPlaceInArea`: Task-Area's off-map unit `id` placed in the task area (the object's area check pointed at it
/// for FindPlacement), on the ground at the location's tile, turned with the terrain, idle or circling.
fn place_in_area(w: &mut dyn FnMut(WorldOp) -> i64, id: i64) {
    let saved = [w(WorldOp::ObjInAreaCheck), w(WorldOp::ObjArea), w(WorldOp::ObjNearCheck)];
    w(WorldOp::ObjSetInAreaCheck(1));
    let area = w(WorldOp::EffectTaskArea);
    w(WorldOp::ObjSetArea(area));
    w(WorldOp::ObjSetNearCheck(0));
    if w(WorldOp::TaskAreaOffMap) != 0 || w(WorldOp::TaskFindPlacement(id)) != 0 {
        w(WorldOp::TFromUnit(id));
        if w(WorldOp::TaskAreaOffMap) != 0 {
            let x = w(WorldOp::U0DcX(id));
            w(WorldOp::TSetX(x));
            let y = w(WorldOp::U0DcY(id));
            w(WorldOp::TSetY(y));
        } else if float(w(WorldOp::PlaceX)) != -10000.0 {
            let x = float(w(WorldOp::PlaceX));
            w(WorldOp::TSetX(bits(x + 0.5)));
            let y = float(w(WorldOp::PlaceY));
            w(WorldOp::TSetY(bits(y + 0.5)));
            let tile = [i64::from(x as i32), i64::from(y as i32)];
            if w(WorldOp::TileExists(tile[0], tile[1])) != 0 {
                if w(WorldOp::UnitAir(id)) == 0 {
                    let height = w(WorldOp::ApplyTileHeight(tile[0], tile[1]));
                    w(WorldOp::TSetZ(height));
                } else if float(w(WorldOp::UnitZ(id))) < float(w(WorldOp::ApplyTileHeight(tile[0], tile[1]))) {
                    let cruise = w(WorldOp::Cruise(id));
                    w(WorldOp::TSetZ(cruise));
                }
            }
        } else {
            w(WorldOp::TSetX(bits(-10000.0)));
            w(WorldOp::TSetY(bits(-10000.0)));
        }
        if float(w(WorldOp::TX)) != -10000.0 {
            w(WorldOp::GroundIdentity);
            w(WorldOp::GroundPosition);
            if w(WorldOp::Pitches(id)) != 0 {
                w(WorldOp::TerrainPitch);
            }
            if w(WorldOp::Rolls(id)) != 0 {
                w(WorldOp::TerrainRoll);
            }
            w(WorldOp::TOrientHeading(id));
            if w(WorldOp::ContainerNull(id)) != 0 {
                w(WorldOp::ApplyTApply(id));
            } else {
                w(WorldOp::UnloadCargo(id));
            }
            let size = w(WorldOp::TileSize(id)) as i32;
            if size > 1 {
                let offset = size as f32 * 0.5;
                let tx = float(w(WorldOp::TX));
                w(WorldOp::TSetX(bits(tx + offset)));
                let ty = float(w(WorldOp::TY));
                w(WorldOp::TSetY(bits(ty + offset)));
                w(WorldOp::TSetLocation(id));
            }
            if w(WorldOp::Airport(id)) != 0 {
                w(WorldOp::AirportAdd(id));
            }
            let category = w(WorldOp::Category(id));
            let circles = (category == CATEGORY_AIRPLANE || category == CATEGORY_PLANET_SPACESHIP)
                && (w(WorldOp::FlightTime(id)) != 0 || w(WorldOp::HomeBase(id)) != 0);
            w(WorldOp::StartAction(id, if circles { ACTION_CIRCLE } else { ACTION_IDLE }));
            w(WorldOp::ActionChanged(id));
        }
    }
    w(WorldOp::ObjSetInAreaCheck(saved[0]));
    w(WorldOp::ObjSetArea(saved[1]));
    w(WorldOp::ObjSetNearCheck(saved[2]));
}

/// `SMETechAdd`: Modify Tech Tree's add for player `p`: an epoch's node made available (the range raised), any other
/// node researched past the epochs, its unit media loaded.
fn tech_add(w: &mut dyn FnMut(WorldOp) -> i64, p: i64) {
    let tech = w(WorldOp::EffectTech) as i32;
    if tech < w(WorldOp::EpochCount) as i32 {
        if (w(WorldOp::TreeEndEpoch(p)) as i32) < tech {
            w(WorldOp::TreeResetRange(p));
        }
        w(WorldOp::TechMakeAvailable(p));
        return;
    }
    for op in [
        WorldOp::TechMakeAvailable,
        WorldOp::TechEpochZero,
        WorldOp::TechObsoleteEpoch,
        WorldOp::TechScenObsoleted,
        WorldOp::TechSetObsolete,
    ] {
        w(op(p));
    }
    if w(WorldOp::TechNeedsMedia(p)) != 0 {
        w(WorldOp::TechLoadMedia(p));
        w(WorldOp::TechMediaLoaded(p));
    }
    if w(WorldOp::ApplyTechKind(p)) == NODE_WONDER {
        w(WorldOp::TreeWondersZero(p));
    }
    w(WorldOp::TechResearch(p));
}

/// `SMEClassValue`: class `c`'s tests for Set Favorite Units (`EE_SCENARIO_CLASS_*`; 0 for no class).
fn class_value(w: &mut dyn FnMut(WorldOp) -> i64, c: i64) -> i64 {
    if c < 0 || c as u64 >= w(WorldOp::ClassCount) as u64 || w(WorldOp::ClassExists(c)) == 0 {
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
        if w(op) != 0 {
            v |= flag;
        }
    }
    if NOT_LAND.contains(&w(WorldOp::ClassCategory(c))) {
        v |= EE_SCENARIO_CLASS_NOT_LAND;
    }
    v
}

/// `EESMCreateUnit`: Create Units' unit for player `player` (create.rs `Host::create_unit`): of class
/// `gUnitClassTable[unit_type]` when `create`, else of the object's unit `index`'s class; placed, finished and kept
/// when created.
pub fn create_unit(cpp: &mut dyn FnMut(WorldOp) -> i64, player: i32, unit_type: i32, create: bool, index: u32) {
    let w = cpp;
    let class = if create { w(WorldOp::CreationClass(unit_type)) } else { w(WorldOp::ObjectUnitClass(index)) } as u64;
    if w(WorldOp::FindPlacement(unit_type)) == 0 {
        return;
    }
    let unit = if w(WorldOp::CreationTechNode(player, class)) != 0
        && w(WorldOp::CreationTechKind(player, class)) == NODE_WALL
    {
        let x = float(w(WorldOp::LocationX)) + 0.5;
        let y = float(w(WorldOp::LocationY)) + 0.5;
        w(WorldOp::LocationSet(x, y));
        w(WorldOp::PlanWall(class, player));
        let unit = w(WorldOp::PiecesFirst);
        w(WorldOp::PiecesClear);
        unit
    } else {
        w(WorldOp::IsLandBuilding(class));
        w(WorldOp::Create(class, player))
    } as u64;
    if w(WorldOp::OnNode(unit)) != 0 {
        w(WorldOp::SetBuilt(unit));
    }
    if w(WorldOp::Air(unit)) != 0 {
        w(WorldOp::CreationRefuel(unit));
        w(WorldOp::CreationRearm(unit));
        // towards the map centre
        let size = w(WorldOp::MapSize) as f32;
        let (x, y) = (float(w(WorldOp::LocationX)), float(w(WorldOp::LocationY)));
        let mut direction = GeVector { x: size * 0.5 - x, y: size * 0.5 - y, z: 0.0 };
        direction.normalize();
        let heading = um_arctan2(-direction.x, direction.y);
        w(WorldOp::TFrom(unit));
        w(WorldOp::TOrient(heading));
        w(WorldOp::CreationTApply(unit));
    }
    if w(WorldOp::OnNode(unit)) != 0 && w(WorldOp::ComplexPower(unit)) as i32 > 0 {
        w(WorldOp::SetPower(unit));
    }
    w(WorldOp::Pending(player));
    w(WorldOp::Flush);
    w(WorldOp::CreationPlaceOnGround(unit));
    if w(WorldOp::AttributeCheck) != 0 {
        w(WorldOp::CreationChangeUnit(unit));
    }
    if create {
        w(WorldOp::PushCreated(unit));
    }
    if w(WorldOp::Sound(unit)) != 0 && w(WorldOp::SoundLocal(unit)) != 0 {
        w(WorldOp::CreationSoundPlay(unit));
    }
}

/// A stance's group of one unit: made, the unit added, pending on its player, kept mobile.
fn stance_group(w: &mut dyn FnMut(WorldOp) -> i64, id: i64) {
    w(WorldOp::UnitGroupCreate(id));
    w(WorldOp::GroupAddComplex(id));
    w(WorldOp::UnitGroupPend(id));
    w(WorldOp::GroupKeepMobile);
}

/// `SMEPlayTrumpets`: the trumpets' sound played when it exists.
fn trumpets(w: &mut dyn FnMut(WorldOp) -> i64) {
    if w(WorldOp::Trumpets) != 0 {
        w(WorldOp::TrumpetsPlay);
    }
}

#[cfg(test)]
#[path = "world_compose_tests.rs"]
mod tests;

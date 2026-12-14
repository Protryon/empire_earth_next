//! Assign units to targets and issue orders for TaskUnitsToObject and
//! TaskUnitsToArea. The active run owns the group, goals and rejected
//! load candidates. Rejected units accumulate throughout the run.

#![allow(clippy::unnecessary_cast, clippy::collapsible_match)]

use crate::scenario::effect::*;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::scenario::placement::EE_SCENARIO_TILES_AREA;
use crate::scenario::world_route::WorldOp;

const TASK_NORMAL: u64 = 0;
const TASK_PATROL: u64 = 1;
const TASK_ATTACK_MOVE: u64 = 2;
const TASK_LOAD: u64 = 3;
const TASK_UNLOAD: u64 = 4;
const TASK_GARRISON: u64 = 5;
/// `kSMTaskActionCalamityBase`: above it, calamity `mTaskAction - 6`.
const TASK_CALAMITY_BASE: u64 = 6;
/// No tile (`-10000`).
const OFF: i64 = -10000;

fn bits(v: f32) -> i64 {
    v.to_bits() as i64
}

/// A unit the task effects take: living, complex, not rotting or dead, commandable or disabled.
fn taskable<H: Host>(h: &mut H, id: i64) -> bool {
    if !alive_complex(h, id) {
        return false;
    }
    let command = unit(h, id, EE_SCENARIO_UV_COMMAND);
    if matches!(
        command,
        EE_SCENARIO_K_ACTION_RESOURCES_ROTTING
            | EE_SCENARIO_K_ACTION_UNIT_ROTTING
            | EE_SCENARIO_K_ACTION_DEAD
            | EE_SCENARIO_K_ACTION_RESOURCES_DEPLETING
    ) {
        return false;
    }
    true
}

fn enabled<H: Host>(h: &mut H, id: i64) -> bool {
    unit(h, id, EE_SCENARIO_UV_DISABLED) != 0 || unit(h, id, EE_SCENARIO_UV_COMMANDABLE) != 0
}

/// A unit on a map tile, or an aircraft in a container.
fn on_map_or_carried<H: Host>(h: &mut H, id: i64) -> bool {
    let (x, y) = tile(h, id);
    (x != OFF && y != OFF)
        || (flies(unit(h, id, EE_SCENARIO_UV_CATEGORY)) && unit(h, id, EE_SCENARIO_UV_CONTAINER) != -1)
}

/// The group's units, each read when the loop reaches it (the group's count read each time, as the originals did).
fn for_group<H: Host>(h: &mut H, mut each: impl FnMut(&mut H, i64)) {
    let mut u = 0;
    while u < w(h, WorldOp::GroupCount, &[]) {
        let id = w(h, WorldOp::GroupUnit, &[u]);
        each(h, id);
        u += 1;
    }
}

/// Splits units by their player's index (the originals' 16 lists; an index outside them is dropped).
fn by_player<H: Host>(h: &mut H, units: &[i64]) -> Vec<Vec<i64>> {
    let mut per = vec![Vec::new(); 16];
    for &id in units {
        let p = unit(h, id, EE_SCENARIO_UV_PLAYER_INDEX);
        if (0..16).contains(&p) {
            per[p as usize].push(id);
        }
    }
    per
}

/// Each unit of the group that may cast, given the kept class and technologies: `valid` tests it.
fn cast_group<H: Host>(h: &mut H, p: i64, target: i64, x: i64, y: i64, valid: impl Fn(&mut H, i64) -> bool) {
    for_group(h, |h, id| {
        if valid(h, id) {
            w(h, WorldOp::Cast, &[id, target, x, p, y]);
        }
    });
}

enum Next {
    Done,
    Move,
}

/// Task-Object: the object's living units dealt round-robin to the task object's units, grouped per player.
pub fn task_units_to_object<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let (object, task) = (e.mObject, e.mTaskObject);
    if h.object(object as i32).is_none() || h.object(task as i32).is_none() {
        return;
    }
    evaluate(h, object);
    evaluate(h, task);
    let ta = e.mTaskAction as u64;
    let n = count(h, object);
    let mut sources = Vec::new();
    for i in 0..n {
        let id = unit_at(h, object, i);
        if !taskable(h, id) {
            continue;
        }
        if unit(h, id, EE_SCENARIO_UV_ON_TILE) == 0
            && (unit(h, id, EE_SCENARIO_UV_CONTAINER) == -1
                || unit(h, id, EE_SCENARIO_UV_CONTAINER_TYPE) != EE_SCENARIO_K_TYPE_AIRPORT)
        {
            continue;
        }
        if !enabled(h, id) {
            continue;
        }
        w(h, WorldOp::TaskPrepare, &[id]);
        sources.push(id);
    }
    let nt = count(h, task);
    let mut targets = Vec::new();
    for j in 0..nt {
        let id = unit_at(h, task, j);
        if exists(h, id) {
            targets.push(id);
        }
    }
    if sources.is_empty() || targets.is_empty() {
        return;
    }
    let pairs = sources.len().min(targets.len());
    let mut buckets = vec![Vec::new(); pairs];
    for (s, &id) in sources.iter().enumerate() {
        buckets[s % pairs].push(id);
    }
    let normal = (ta == TASK_NORMAL) as i64;
    for (t, &target) in targets.iter().take(pairs).enumerate() {
        let (tx, ty) = tile(h, target);
        if tx == OFF || ty == OFF {
            continue;
        }
        let per = by_player(h, &buckets[t]);
        for (p, units) in per.iter().enumerate() {
            if units.is_empty() {
                continue;
            }
            let p = p as i64;
            if ta > TASK_CALAMITY_BASE {
                w(h, WorldOp::CalNodes, &[p, ta as i64 - 6]);
            }
            w(h, WorldOp::GroupNew, &[p]);
            for &id in units {
                w(h, WorldOp::GroupAddTasked, &[id]);
            }
            let next = object_order(h, ta, p, target, (tx, ty));
            if let Next::Done = next {
                continue;
            }
            // move
            if unit(h, target, EE_SCENARIO_UV_ON_TILE) == 0 {
                continue;
            }
            let (x, y) = tile(h, target);
            let (x, y) = (bits(x as i32 as f32), bits(y as i32 as f32));
            w(h, WorldOp::GroupKeepMobile, &[]);
            let first = w(h, WorldOp::GroupFirst, &[]);
            if first == -1 {
                continue;
            }
            match ta {
                TASK_PATROL => {
                    w(h, WorldOp::GroupPatrolTo, &[p, x, y, 0]);
                }
                TASK_NORMAL | TASK_ATTACK_MOVE | TASK_LOAD | TASK_UNLOAD | TASK_GARRISON => {
                    if flies(unit(h, first, EE_SCENARIO_UV_CATEGORY))
                        && (unit(h, first, EE_SCENARIO_UV_COMPLEX) == 0
                            || unit(h, first, EE_SCENARIO_UV_COMMAND) == EE_SCENARIO_K_ACTION_IDLE)
                    {
                        for_group(h, |h, id| {
                            if unit(h, id, EE_SCENARIO_UV_CONTAINER) != -1 {
                                w(h, WorldOp::AirQueue, &[id, x, y, normal]);
                            } else if unit(h, id, EE_SCENARIO_UV_ON_TILE) != 0 {
                                w(h, WorldOp::LocationGoal, &[id, x, y, normal, 0]);
                            }
                        });
                    } else {
                        w(h, WorldOp::GroupMove, &[x, y, normal]);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The order of one player's group against `target` before any move: `Move` when it falls to the move.
fn object_order<H: Host>(h: &mut H, ta: u64, p: i64, target: i64, (tx, ty): (i64, i64)) -> Next {
    if ta == TASK_ATTACK_MOVE || ta == TASK_PATROL {
        return Next::Move;
    }
    if ta > TASK_CALAMITY_BASE {
        if w(h, WorldOp::CalTargetKind, &[ta as i64 - 6]) != 3 {
            return Next::Done;
        }
        cast_group(h, p, target, OFF, OFF, |h, id| w(h, WorldOp::CalValidTarget, &[id, target]) != 0);
        return Next::Done;
    }
    if w(h, WorldOp::GroupCanGather, &[target]) != 0 {
        w(h, WorldOp::GroupGather, &[target]);
        return Next::Done;
    }
    let target_player = unit(h, target, EE_SCENARIO_UV_PLAYER);
    let me = h.read(ScenarioRead::PlayerId(p as i32));
    let first = w(h, WorldOp::GroupFirst, &[]);
    if target_player != me
        && h.read(ScenarioRead::Enemy(p as i32, target_player as i32)) != 0
        && first != -1
        && unit(h, first, EE_SCENARIO_UV_CATEGORY) != EE_SCENARIO_K_CATEGORY_NAVAL_CITIZEN
    {
        if ta != TASK_NORMAL {
            return Next::Move;
        }
        w(h, WorldOp::GroupAttack, &[target]);
        return Next::Done;
    }
    let target_complex = unit(h, target, EE_SCENARIO_UV_COMPLEX) != 0;
    if target_complex && first != -1 && w(h, WorldOp::CanHeal, &[first, target]) != 0 {
        for_group(h, |h, id| {
            if w(h, WorldOp::CanHeal, &[id, target]) != 0 {
                w(h, WorldOp::Heal, &[id, target]);
            }
        });
        return Next::Done;
    }
    if target_player != me {
        return Next::Move;
    }
    if ta == TASK_GARRISON && target_complex && unit(h, target, EE_SCENARIO_UV_GARRISON) > 0 {
        w(h, WorldOp::GroupSpread, &[tx, ty]);
        w(h, WorldOp::LoadClear, &[]);
        for_group(h, |h, id| {
            w(h, WorldOp::LoadPush, &[id]);
        });
        if w(h, WorldOp::LoadCount, &[]) <= 0 {
            return Next::Done;
        }
        let mut delete = false;
        if w(h, WorldOp::LoadGoal, &[0, target]) != 0 {
            if w(h, WorldOp::GoalValid, &[]) != 0 {
                w(h, WorldOp::SetGoal, &[target, EE_SCENARIO_K_ACTION_PREPARE_TO_MOVE]);
            } else {
                delete = true;
            }
        }
        if w(h, WorldOp::GoalValid, &[]) != 0 {
            load_units_follow(h);
            if w(h, WorldOp::LoadCount, &[]) > 0 {
                delete = false;
            }
        }
        if delete {
            w(h, WorldOp::GoalDelete, &[]);
        }
        return Next::Done;
    }
    if ta == TASK_LOAD && target_complex {
        if unit(h, target, EE_SCENARIO_UV_TRANSPORT) == 0 {
            return Next::Move;
        }
        w(h, WorldOp::LoadFilter, &[target]);
        let mut done = false;
        let destination = if w(h, WorldOp::LoadCount, &[]) > 0 {
            done = true;
            if w(h, WorldOp::LoadGoal, &[1, target]) != 0 {
                w(h, WorldOp::SetGoal, &[target, EE_SCENARIO_K_ACTION_PREPARE_TO_MOVE]);
            }
            let d = unpack(w(h, WorldOp::GoalLoadTile, &[]));
            load_units_follow(h);
            d
        } else {
            tile(h, target)
        };
        if w(h, WorldOp::RejectedCount, &[]) > 0 {
            w(h, WorldOp::RejectedMove, &[destination.0, destination.1]);
        }
        return if done { Next::Done } else { Next::Move };
    }
    let target_type = unit(h, target, EE_SCENARIO_UV_TYPE);
    if unit(h, target, EE_SCENARIO_UV_LAND_BUILDING) != 0 && unit(h, target, EE_SCENARIO_UV_DAMAGED) != 0 {
        w(h, WorldOp::GroupSpread, &[tx, ty]);
        let n = w(h, WorldOp::GroupCount, &[]);
        for u in 0..n {
            let id = w(h, WorldOp::GroupUnit, &[u]);
            w(h, WorldOp::Repair, &[id, target]);
        }
    } else if unit(h, target, EE_SCENARIO_UV_DROP_SITE) != 0
        || target_type == EE_SCENARIO_K_TYPE_DOCK
        || target_type == EE_SCENARIO_K_TYPE_NAVY_YARD
    {
        w(h, WorldOp::GroupDropoff, &[target]);
        if w(h, WorldOp::GroupCount, &[]) != 0 {
            w(h, WorldOp::Acknowledge, &[p]);
        }
        return Next::Done;
    } else if target_type == EE_SCENARIO_K_TYPE_PATH_POINT {
        w(h, WorldOp::GroupPatrolPoint, &[target]);
    } else {
        return Next::Move;
    }
    if w(h, WorldOp::GroupFirst, &[]) != -1 {
        w(h, WorldOp::Acknowledge, &[p]);
    }
    Next::Done
}

/// Each unit of the load list takes a clone of the run's goal (the list's count read each time).
fn load_units_follow<H: Host>(h: &mut H) {
    let mut k = 0;
    while k < w(h, WorldOp::LoadCount, &[]) {
        let id = w(h, WorldOp::LoadAt, &[k]);
        w(h, WorldOp::SetGoalClone, &[id, EE_SCENARIO_K_ACTION_PREPARE_TO_MOVE]);
        k += 1;
    }
}

/// Task-Area: the object's living units sent to a random tile of the task area per player (move, patrol, unload,
/// calamity); off-map units placed in the area; with the area unset, every unit taken off the map.
pub fn task_units_to_area<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let (object, area) = (e.mObject, e.mTaskArea);
    let state = area_state(h, area);
    if let (Some(_), Some((unset, off))) = (h.object(object as i32), state) {
        let mut target = (0i64, 0i64);
        if !unset && !off {
            let tiles = h.tiles(EE_SCENARIO_TILES_AREA, area as i32, 0, 0);
            // an area with no tiles (anchored to a unit that is gone) has no destination
            if tiles.is_empty() {
                return;
            }
            let index = h.read(ScenarioRead::Random(0, tiles.len() as i32 - 1));
            let (x, y) = tiles[index as usize];
            target = (bits(x as f32), bits(y as f32));
            w(h, WorldOp::AreaLocation, &[target.0, target.1]);
        }
        evaluate(h, object);
        let n = count(h, object);
        let mut moving = Vec::new();
        for i in 0..n {
            let id = unit_at(h, object, i);
            if !taskable(h, id) || !enabled(h, id) {
                continue;
            }
            w(h, WorldOp::TaskPrepare, &[id]);
            if unset {
                w(h, WorldOp::AreaTakeOffMap, &[id]);
            } else if on_map_or_carried(h, id) {
                moving.push(id);
            } else {
                w(h, WorldOp::AreaPlace, &[id]);
            }
        }
        let per = by_player(h, &moving);
        let ta = e.mTaskAction as u64;
        let normal = (ta == TASK_NORMAL) as i64;
        let (tx, ty) = target;
        let (ix, iy) = (f32::from_bits(tx as u32) as i64, f32::from_bits(ty as u32) as i64);
        for (p, units) in per.iter().enumerate() {
            if unset || area_state(h, area).is_some_and(|s| s.1) {
                break;
            }
            if units.is_empty() {
                continue;
            }
            let p = p as i64;
            if ta > TASK_CALAMITY_BASE {
                w(h, WorldOp::CalNodes, &[p, ta as i64 - 6]);
            }
            w(h, WorldOp::GroupNew, &[p]);
            for &id in units {
                w(h, WorldOp::GroupAdd, &[id]);
            }
            w(h, WorldOp::GroupKeepMobile, &[]);
            if w(h, WorldOp::GroupCount, &[]) == 0 {
                continue;
            }
            let first = w(h, WorldOp::GroupFirst, &[]);
            match ta {
                TASK_NORMAL | TASK_ATTACK_MOVE => {
                    if flies(unit(h, first, EE_SCENARIO_UV_CATEGORY))
                        && (unit(h, first, EE_SCENARIO_UV_COMPLEX) == 0
                            || unit(h, first, EE_SCENARIO_UV_COMMAND) == EE_SCENARIO_K_ACTION_IDLE)
                    {
                        for_group(h, |h, id| {
                            w(h, WorldOp::LocationGoal, &[id, tx, ty, normal, 1]);
                        });
                    } else {
                        w(h, WorldOp::GroupMove, &[tx, ty, normal]);
                    }
                }
                TASK_PATROL => {
                    w(h, WorldOp::GroupPatrolTo, &[p, tx, ty, 1]);
                }
                TASK_UNLOAD => {
                    for_group(h, |h, id| {
                        w(h, WorldOp::Unload, &[id, tx, ty]);
                    });
                }
                _ if ta > TASK_CALAMITY_BASE => {
                    if w(h, WorldOp::CalTargetKind, &[ta as i64 - 6]) == 2 {
                        cast_group(h, p, -1, ix, iy, |h, id| w(h, WorldOp::CalValidLocation, &[id, ix, iy]) != 0);
                    }
                }
                _ => {}
            }
        }
    }
    w(h, WorldOp::UpdateActive, &[]);
}

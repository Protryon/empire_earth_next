//! Assign units to targets and issue orders for TaskUnitsToObject and
//! TaskUnitsToArea. The active run owns the group, goals and rejected
//! load candidates. Rejected units accumulate throughout the run.

#![allow(clippy::unnecessary_cast, clippy::collapsible_match)]

use crate::scenario::effect::*;
use crate::scenario::effect_types::{LoadKind, TaskTarget};
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::group_orders::{GroupFinish, TaskBatch, TaskDestination};
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::scenario::transport_orders::LoadPreparation;
use crate::tech::calamity_class::{EE_CALAMITY_TARGET_LOCATION, EE_CALAMITY_TARGET_UNIT};

const TASK_NORMAL: u32 = 0;
const TASK_PATROL: u32 = 1;
const TASK_ATTACK_MOVE: u32 = 2;
const TASK_LOAD: u32 = 3;
const TASK_UNLOAD: u32 = 4;
const TASK_GARRISON: u32 = 5;
/// `kSMTaskActionCalamityBase`: above it, calamity `mTaskAction - 6`.
const TASK_CALAMITY_BASE: u32 = 6;
/// No tile (`-10000`).
const OFF: i64 = -10000;

/// A unit the task effects take: living, complex, not rotting or dead, commandable or disabled.
pub(super) fn taskable(u: &EffectUnit) -> bool {
    u.alive_complex()
        && (u.disabled || u.commandable)
        && !matches!(
            i64::from(u.command),
            EE_SCENARIO_K_ACTION_RESOURCES_ROTTING
                | EE_SCENARIO_K_ACTION_UNIT_ROTTING
                | EE_SCENARIO_K_ACTION_DEAD
                | EE_SCENARIO_K_ACTION_RESOURCES_DEPLETING
        )
}

/// A unit on a map tile, or an aircraft in a container.
pub(super) fn on_map_or_carried(u: &EffectUnit) -> bool {
    let (x, y) = u.tile;
    (i64::from(x) != OFF && i64::from(y) != OFF) || (flies(i64::from(u.category)) && u.container.is_some())
}

fn idle_aircraft(u: &EffectUnit) -> bool {
    flies(i64::from(u.category)) && (!u.complex() || i64::from(u.command) == EE_SCENARIO_K_ACTION_IDLE)
}

/// The group's units, each read when the loop reaches it (the group's count read each time, as the originals did).
fn for_group<H: EffectHost>(
    h: &mut H,
    mut each: impl FnMut(&mut H, i64, &mut crate::World),
    sim_world: &mut crate::World,
) {
    let mut u = 0;
    loop {
        let slot = h.group_slot(u, sim_world);
        if u >= slot.count {
            break;
        }
        each(h, slot.id.map_or(-1, i64::from), sim_world);
        u += 1;
    }
}

/// Splits units by their player's index (the originals' 16 lists; an index outside them is dropped).
fn by_player<H: EffectHost>(h: &mut H, units: &[i64], sim_world: &crate::World) -> Vec<Vec<i64>> {
    let mut per = vec![Vec::new(); 16];
    for &id in units {
        let p = unit(h, id, sim_world).player_index;
        if (0..16).contains(&p) {
            per[p as usize].push(id);
        }
    }
    per
}

/// Each unit of the group that may cast, given the kept class and technologies: `valid` tests it.
fn cast_group<H: EffectHost>(h: &mut H, player: u32, target: TaskTarget, sim_world: &mut crate::World) {
    for_group(
        h,
        |h, id, sim_world| {
            let caster = id as u32;
            h.order_calamity(caster, player, target, sim_world);
        },
        sim_world,
    );
}

enum Next {
    Done,
    Move,
}

/// Task-Object: the object's living units dealt round-robin to the task object's units, grouped per player.
pub fn task_units_to_object<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let (object, task) = (e.mObject, e.mTaskObject);
    if h.prepare_object(object, super::object_effects::ObjectUse::Task(task), sim_world).is_none() {
        return;
    }
    evaluate(h, task, sim_world);
    let ta = e.mTaskAction;
    let TaskBatch { sources, targets } = h.prepare_task(object, TaskDestination::Object(task), sim_world);
    if sources.is_empty() || targets.is_empty() {
        return;
    }
    let pairs = sources.len().min(targets.len());
    let mut buckets = vec![Vec::new(); pairs];
    for (s, &id) in sources.iter().enumerate() {
        buckets[s % pairs].push(id);
    }
    let normal = ta == TASK_NORMAL;
    for (t, &target) in targets.iter().take(pairs).enumerate() {
        let (tx, ty) = tile(h, target, sim_world);
        if tx == OFF || ty == OFF {
            continue;
        }
        let per = by_player(h, &buckets[t], sim_world);
        for (p, units) in per.iter().enumerate() {
            if units.is_empty() {
                continue;
            }
            let p = p as u32;
            let spell =
                (ta > TASK_CALAMITY_BASE).then(|| super::calamity_effects::CalamityIndex(ta - TASK_CALAMITY_BASE));
            h.task_group(p, units, true, spell, sim_world);
            let next = object_order(h, ta, p, target, (tx, ty), sim_world);
            if let Next::Done = next {
                continue;
            }
            // move
            if !unit(h, target, sim_world).on_tile {
                continue;
            }
            let (x, y) = tile(h, target, sim_world);
            let (x, y) = (x as i32 as f32, y as i32 as f32);
            h.group_keep_mobile(sim_world);
            let Some(first) = h.group_slot(0, sim_world).id else { continue };
            match ta {
                TASK_PATROL => {
                    h.group_patrol_to(p, x, y, false, sim_world);
                }
                TASK_NORMAL | TASK_ATTACK_MOVE | TASK_LOAD | TASK_UNLOAD | TASK_GARRISON => {
                    if idle_aircraft(&unit(h, i64::from(first), sim_world)) {
                        for_group(
                            h,
                            |h, id, sim_world| {
                                let source = unit(h, id, sim_world);
                                if source.container.is_some() {
                                    h.queue_aircraft(id as u32, [x, y], normal, sim_world);
                                } else if source.on_tile {
                                    h.takeoff_to(id as u32, [x, y], normal, false, sim_world);
                                }
                            },
                            sim_world,
                        );
                    } else {
                        h.group_move(x, y, normal, sim_world);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The order of one player's group against `target` before any move: `Move` when it falls to the move.
fn object_order<H: EffectHost>(
    h: &mut H,
    ta: u32,
    p: u32,
    target: i64,
    (tx, ty): (i64, i64),
    sim_world: &mut crate::World,
) -> Next {
    if ta == TASK_ATTACK_MOVE || ta == TASK_PATROL {
        return Next::Move;
    }
    if ta > TASK_CALAMITY_BASE {
        if h.task_calamity_target(super::calamity_effects::CalamityIndex(ta - TASK_CALAMITY_BASE), sim_world)
            != Some(EE_CALAMITY_TARGET_UNIT)
        {
            return Next::Done;
        }
        cast_group(h, p, TaskTarget::Unit(target as u32), sim_world);
        return Next::Done;
    }
    if h.group_can_gather(target as u32, sim_world) {
        h.group_gather(target as u32, sim_world);
        return Next::Done;
    }
    let target_player = i64::from(unit(h, target, sim_world).player);
    let me = h.read(ScenarioRead::PlayerId(p as i32), sim_world);
    let first = h.group_slot(0, sim_world).id;
    if target_player != me
        && h.read(ScenarioRead::Enemy(p as i32, target_player as i32), sim_world) != 0
        && first.is_some_and(|id| {
            i64::from(unit(h, i64::from(id), sim_world).category) != EE_SCENARIO_K_CATEGORY_NAVAL_CITIZEN
        })
    {
        if ta != TASK_NORMAL {
            return Next::Move;
        }
        h.group_attack(target as u32, sim_world);
        return Next::Done;
    }
    let target_complex = unit(h, target, sim_world).complex();
    if target_complex && first.is_some_and(|id| h.can_heal(id, target as u32, sim_world)) {
        for_group(
            h,
            |h, id, sim_world| {
                if h.can_heal(id as u32, target as u32, sim_world) {
                    h.order_heal(id as u32, target as u32, sim_world);
                }
            },
            sim_world,
        );
        return Next::Done;
    }
    if target_player != me {
        return Next::Move;
    }
    if ta == TASK_GARRISON && target_complex && unit(h, target, sim_world).garrison > 0 {
        h.group_spread(tx as i32, ty as i32, sim_world);
        let prepared = h.prepare_load_goal(LoadKind::Garrison, target as u32, sim_world);
        if prepared == LoadPreparation::Empty {
            return Next::Done;
        }
        let mut delete = false;
        if prepared == LoadPreparation::Created {
            if h.load_goal_valid(sim_world) {
                h.assign_load_goal(target as u32, sim_world);
            } else {
                delete = true;
            }
        }
        if h.load_goal_valid(sim_world) {
            load_units_follow(h, sim_world);
            if h.load_count() > 0 {
                delete = false;
            }
        }
        if delete {
            h.delete_load_goal(sim_world);
        }
        return Next::Done;
    }
    if ta == TASK_LOAD && target_complex {
        let prepared = h.prepare_load_goal(LoadKind::Transport, target as u32, sim_world);
        if prepared == LoadPreparation::NotTransport {
            return Next::Move;
        }
        let done = prepared != LoadPreparation::Empty;
        let destination = if done {
            if prepared == LoadPreparation::Created {
                h.assign_load_goal(target as u32, sim_world);
            }
            let [x, y] = h.goal_load_tile(sim_world);
            load_units_follow(h, sim_world);
            (i64::from(x), i64::from(y))
        } else {
            tile(h, target, sim_world)
        };
        if h.has_rejected_units() {
            h.move_rejected([destination.0 as i32, destination.1 as i32], sim_world);
        }
        return if done { Next::Done } else { Next::Move };
    }
    let destination = unit(h, target, sim_world);
    let target_type = i64::from(destination.unit_type);
    let finish = if destination.land_building && destination.damaged {
        h.group_spread(tx as i32, ty as i32, sim_world);
        GroupFinish::Repair(target as u32)
    } else if destination.drop_site
        || target_type == EE_SCENARIO_K_TYPE_DOCK
        || target_type == EE_SCENARIO_K_TYPE_NAVY_YARD
    {
        h.group_dropoff(target as u32, sim_world);
        GroupFinish::Dropoff
    } else if target_type == EE_SCENARIO_K_TYPE_PATH_POINT {
        h.group_patrol_point(target as u32, sim_world);
        GroupFinish::PatrolPoint
    } else {
        return Next::Move;
    };
    h.finish_group(p, finish, sim_world);
    Next::Done
}

/// Each unit of the load list takes a clone of the run's goal (the list's count read each time).
fn load_units_follow<H: EffectHost>(h: &mut H, sim_world: &mut crate::World) {
    let mut k = 0;
    while k < h.load_count() {
        let id = h.load_unit_id(k, sim_world);
        h.assign_load_clone(id, sim_world);
        k += 1;
    }
}

/// Task-Area: the object's living units sent to a random tile of the task area per player (move, patrol, unload,
/// calamity); off-map units placed in the area; with the area unset, every unit taken off the map.
pub fn task_units_to_area<H: EffectHost>(h: &mut H, e: &EeScenarioEffectFields, sim_world: &mut crate::World) {
    let (object, area) = (e.mObject, e.mTaskArea);
    if let Some(destination) = h.target_area(area, Some(object), sim_world) {
        let unset = matches!(destination, AreaTarget::Unset);
        let mut target = (0.0, 0.0);
        if let AreaTarget::Tiles(tiles) = destination {
            // an area with no tiles (anchored to a unit that is gone) has no destination
            if tiles.is_empty() {
                return;
            }
            let index = h.read(ScenarioRead::Random(0, tiles.len() as i32 - 1), sim_world);
            let (x, y) = tiles[index as usize];
            target = (x as f32, y as f32);
            h.set_area_location(target);
        }
        evaluate(h, object, sim_world);
        let moving = h.prepare_task(object, TaskDestination::Area { unset }, sim_world);
        let per = by_player(h, &moving.sources, sim_world);
        let ta = e.mTaskAction;
        let normal = ta == TASK_NORMAL;
        let (tx, ty) = target;
        let (ix, iy) = (tx as i64 as i32, ty as i64 as i32);
        for (p, units) in per.iter().enumerate() {
            if unset || h.read(ScenarioRead::AreaOffMap(area), sim_world) != 0 {
                break;
            }
            if units.is_empty() {
                continue;
            }
            let p = p as u32;
            let spell =
                (ta > TASK_CALAMITY_BASE).then(|| super::calamity_effects::CalamityIndex(ta - TASK_CALAMITY_BASE));
            h.task_group(p, units, false, spell, sim_world);
            h.group_keep_mobile(sim_world);
            let first = h.group_slot(0, sim_world);
            if first.count == 0 {
                continue;
            }
            let first = first.id.map_or(-1, i64::from);
            match ta {
                TASK_NORMAL | TASK_ATTACK_MOVE => {
                    if idle_aircraft(&unit(h, first, sim_world)) {
                        for_group(
                            h,
                            |h, id, sim_world| {
                                h.takeoff_to(id as u32, [tx, ty], normal, true, sim_world);
                            },
                            sim_world,
                        );
                    } else {
                        h.group_move(tx, ty, normal, sim_world);
                    }
                }
                TASK_PATROL => {
                    h.group_patrol_to(p, tx, ty, true, sim_world);
                }
                TASK_UNLOAD => {
                    for_group(
                        h,
                        |h, id, sim_world| {
                            h.order_unload(id as u32, [tx, ty], sim_world);
                        },
                        sim_world,
                    );
                }
                _ if ta > TASK_CALAMITY_BASE => {
                    if h.task_calamity_target(
                        super::calamity_effects::CalamityIndex(ta - TASK_CALAMITY_BASE),
                        sim_world,
                    ) == Some(EE_CALAMITY_TARGET_LOCATION)
                    {
                        cast_group(h, p, TaskTarget::Tile(ix, iy), sim_world);
                    }
                }
                _ => {}
            }
        }
    }
    h.update_active_units(sim_world);
}

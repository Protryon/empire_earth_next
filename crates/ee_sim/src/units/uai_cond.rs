//! The trigger host's compound answers over their C++ statements (the units' lane, round 8; were EEUnitAI.cpp
//! `ee_units_cls_cond_host`'s multi-statement cases and `EEUnitClass::AttackNearby`): the behaviour flags, the drop
//! location, the response range, the owner, the off-map tests, the obstacle wait, the herd, `AttackNearby`, the ground
//! height, the build queue, the attack goal's flags, the class members and the launch. The host processes
//! the queries in the original order. The point and height results are returned directly through `io`.
//!
//! Determinism: the obstacle wait's `UMFloatToLong` is `lrintf` over the original's `float` products; the random
//! draw is the host's one `GetRandom(0.75f, 1.25f)`.

use crate::units::cls_condition::*;
use ee_base::math::um::{floor, floor_unsigned, lrintf};

const UNIT_AI_WAIT_SCALE: i32 = 4000;

/// `kUnitAINoHeading`
const NO_HEADING: f32 = -10000.0;
/// `kUnitAIShortWaitFactor`, `kUnitAILongWaitFactor`
const SHORT_WAIT: f32 = 0.5;
const LONG_WAIT: f32 = 1.5;
const GOAL_LOCATION: i64 = 1;
const GOAL_ATTACK_UNIT: i64 = 2;
const GOAL_BUILD_REPAIR: i64 = 4;
const GOAL_PATROL: i64 = 9;
const GOAL_EXPLORE: i64 = 10;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
const ACTION_MOVE_TO_REPAIR_SITE: i64 = 8017;

/// Read before the random draw. A blocked unit neither consumes a draw nor clears the collision count.
pub enum ObstacleState {
    Blocked,
    Waiting { goal: u64 },
}

/// Current motion sampled after the wait draw, before any collision count reset.
#[derive(Default, Clone, Copy)]
pub struct Motion {
    pub melee: bool,
    pub category: i64,
    pub velocity: f32,
    pub collisions: f32,
}

/// Simulation queries and commands used by unit AI conditions, in decision order.
pub trait UaiHost {
    /// Read the current behavior once per decision. No attached behavior means no permissions.
    fn behavior(&mut self, unit: u64) -> ee_data::tables::EeDataUnitBehaviorFields;
    /// Conversion result and shield status, if checked, for this target only.
    fn conversion(&mut self, priest: u64, target: u64) -> (bool, Option<bool>);
    fn goal_kind(&mut self, goal: u64) -> i64;
    fn goal_forced_move(&mut self, goal: u64) -> bool;
    fn goal_b1c(&mut self, goal: u64) -> bool;
    fn search_timer(&mut self, unit: u64) -> i64;
    fn contact_heading(&mut self, unit: u64) -> f32;
    fn contact_location(&mut self, unit: u64) -> [f32; 3];
    fn find_target_near(&mut self, unit: u64, x: i64, y: i64, radius: f32) -> u64;
    fn find_nearby_target(&mut self, unit: u64) -> u64;
    fn goal_state(&mut self, unit: u64) -> u64;
    fn obstacle_state(&mut self, unit: u64) -> ObstacleState;
    fn is_land_building(&mut self, target: u64) -> i64;
    fn attack_of(&mut self, target: u64) -> f32;
    fn category(&mut self, unit: u64) -> i64;
    fn as_complex(&mut self, target: u64) -> u64;
    fn new_attack(&mut self, unit: u64, target: u64) -> u64;
    fn set_goal(&mut self, unit: u64, goal: u64, keep: bool);
    fn notice_foreign(&mut self, unit: u64, target: u64);
    fn restart_search(&mut self, unit: u64);
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3]) -> i64;
    fn has_computer(&mut self, unit: u64) -> bool;
    fn has_human(&mut self, unit: u64) -> bool;
    fn disabled(&mut self, target: u64) -> bool;
    fn protected(&mut self, target: u64) -> bool;
    fn same_player(&mut self, unit: u64, target: u64) -> bool;
    fn stance(&mut self, unit: u64, target: u64) -> i64;
    fn cp_response_range(&mut self, unit: u64) -> Option<f32>;
    fn default_response_range(&mut self) -> f32;
    fn valid_tile(&mut self, x: i64, y: i64) -> bool;
    fn space_tile(&mut self, x: i64, y: i64) -> i64;
    fn stray(&mut self, unit: u64) -> i64;

    fn random(&mut self, low: f32, high: f32) -> f32;
    fn motion(&mut self, unit: u64) -> Motion;
    fn clear_collision_count(&mut self, unit: u64);
    fn herd(&mut self, unit: u64) -> u64;
    fn herd_group_attack(&mut self, herd: u64) -> bool;
    fn herd_parental(&mut self, herd: u64) -> bool;
    fn herd_group_flee(&mut self, herd: u64) -> bool;
    fn ground_point(&mut self, point: [f32; 3]) -> f32;
    fn citizen_queue_size(&mut self, unit: u64) -> i64;
    fn pop_build_target(&mut self, unit: u64) -> u64;
    fn new_build_repair(&mut self, unit: u64, site: u64) -> u64;
    fn start_action(&mut self, unit: u64, action: i64);
    fn attack_goal(&mut self, unit: u64) -> u64;
    fn attack_target(&mut self, goal: u64) -> u64;
    fn on_map(&mut self, target: u64) -> bool;
    fn convert_attack(&mut self, goal: u64) -> bool;
    fn select_to_release(&mut self, unit: u64, class: u64) -> i64;
    fn erupt_volcano(&mut self, unit: u64, class: u64) -> i64;
    fn has_sunk(&mut self, unit: u64, class: u64) -> i64;
    fn enemies_near(&mut self, unit: u64, class: u64) -> i64;
    fn passer_near(&mut self, unit: u64, class: u64) -> i64;
    fn traffic_queue_length(&mut self, unit: u64) -> i64;
    fn exiting_id(&mut self, unit: u64) -> i64;
    fn find_passenger(&mut self, unit: u64, id: i64) -> u64;
    fn clearance(&mut self, cargo: u64) -> i64;
    fn set_exiting(&mut self, unit: u64, id: i64);
    fn world_unit(&mut self, id: i64) -> u64;
    fn complex_of(&mut self, target: u64) -> u64;
    fn remove_plane(&mut self, unit: u64, plane: u64);
    /// unit `a`'s location (`mPhysicalModel.GetLocation()`'s x, y, z)
    fn uai_location(&mut self, unit: u64) -> [f32; 3];
}

/// `EEUnitClass::AttackNearby(unit, goal)`: when the search timer ran out or the unit attack-moves, a target near
/// the initial contact or seen, an attack goal on it (ahead of a move, patrol or explore goal); the search timer
/// restarted. Returns whether it gave the goal.
pub fn attack_nearby<H: UaiHost + ?Sized>(h: &mut H, unit: u64, goal: u64) -> bool {
    let kind = if goal != 0 { h.goal_kind(goal) } else { 0 };
    let mut result = false;
    let mut idle = goal != 0;
    if idle {
        idle = kind == GOAL_LOCATION;
        if idle {
            idle = !h.goal_forced_move(goal);
        }
    }
    if h.search_timer(unit) <= 0 || idle {
        let target = if h.contact_heading(unit) != NO_HEADING
            && h.behavior(unit).mReturnsToInitialContactLocation
            && (goal == 0 || !h.goal_b1c(goal))
        {
            let [x, y, _] = h.contact_location(unit);
            h.find_target_near(unit, i64::from(floor(x)), i64::from(floor(y)), 1.0)
        } else {
            h.find_nearby_target(unit)
        };
        if target != 0 {
            let state = h.goal_state(unit);
            if state == 0
                || h.goal_kind(state) != GOAL_ATTACK_UNIT
                || h.goal_b1c(state)
                || h.is_land_building(target) != 1
                || h.attack_of(target) != 0.0
            {
                let mut attack = true;
                if h.category(unit) == CATEGORY_BUILDING_PRIEST {
                    let other = h.as_complex(target);
                    if other != 0 {
                        let (allowed, shielded) = h.conversion(unit, other);
                        attack = allowed && shielded != Some(true);
                    }
                }
                if attack {
                    let new_goal = h.new_attack(unit, target);
                    let keep = goal != 0 && matches!(kind, GOAL_LOCATION | GOAL_PATROL | GOAL_EXPLORE);
                    h.set_goal(unit, new_goal, keep);
                    result = true;
                    h.notice_foreign(unit, target);
                }
            }
        }
        h.restart_search(unit);
    }
    result
}

/// `EE_UNITS_COND_OBSTACLE`: blocked, or the collision count past a random wait (shorter for a melee attacker,
/// longer for a citizen going to build); the count cleared when it is.
fn obstacle<H: UaiHost + ?Sized>(h: &mut H, unit: u64, io: &mut EeUnitsCondIo) -> i64 {
    let ObstacleState::Waiting { goal } = h.obstacle_state(unit) else { return 1 };
    io.p[..2].copy_from_slice(&[0.75, 1.25]);
    let random = h.random(io.p[0], io.p[1]);
    let motion = h.motion(unit);
    let scale = UNIT_AI_WAIT_SCALE;
    let mut wait = lrintf(random * scale as f32) as u32;
    if motion.melee && motion.velocity > 0.0 && goal != 0 && h.goal_kind(goal) == GOAL_ATTACK_UNIT {
        wait = lrintf(wait as f32 * SHORT_WAIT) as u32;
    } else if matches!(motion.category, CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
        && motion.velocity > 0.0
        && goal != 0
        && h.goal_kind(goal) == GOAL_BUILD_REPAIR
    {
        wait = lrintf(wait as f32 * LONG_WAIT) as u32;
    }
    io.f = motion.collisions;
    if motion.collisions <= wait as f32 {
        return 0;
    }
    h.clear_collision_count(unit);
    1
}

/// `EE_UNITS_COND_LAUNCH`: `c` 0, the plane may go (the queue empty or no exiting unit); else whether the exiting
/// unit has clearance (a vanished one is dropped from the queue)
fn launch<H: UaiHost + ?Sized>(h: &mut H, unit: u64, c: i64) -> i64 {
    if c == 0 {
        return i64::from(h.traffic_queue_length(unit) == 0 || h.exiting_id(unit) == -1);
    }
    let id = h.exiting_id(unit);
    if id == -1 {
        return 0;
    }
    let cargo = h.find_passenger(unit, id);
    if cargo != 0 {
        return h.clearance(cargo);
    }
    h.set_exiting(unit, -1);
    let other = h.world_unit(id);
    if other != 0 {
        let complex = h.complex_of(other);
        if complex != 0 {
            h.remove_plane(unit, complex);
        }
    }
    0
}

/// The compound answers: `Some` for the operations this module answers (`EE_UNITS_COND_*`), None for the others.
pub fn compound<H: UaiHost + ?Sized>(
    h: &mut H,
    op: i32,
    a: u64,
    b: u64,
    c: i64,
    io: &mut EeUnitsCondIo,
) -> Option<i64> {
    let unit = a;
    let v = match op {
        EE_UNITS_COND_BEHAVIOR => {
            let behavior = h.behavior(a);
            i64::from(behavior.mCanTargetEnemies)
                | i64::from(behavior.mCanFlee) << 1
                | i64::from(behavior.mCanPursuePastInitialContactLOS) << 2
                | i64::from(behavior.mReturnsToInitialContactLocation) << 3
        }
        EE_UNITS_COND_DROP_LOCATION => {
            io.p = [0.0; 3];
            h.find_drop(unit, &mut io.p)
        }
        EE_UNITS_COND_RESPONSE_RANGE => {
            if h.has_computer(unit) {
                if let Some(range) = h.cp_response_range(unit) {
                    io.f = range;
                }
            } else {
                io.f = h.default_response_range();
            }
            0
        }
        EE_UNITS_COND_OWNER => i64::from(h.has_computer(unit)) | i64::from(h.has_human(unit)) << 1,
        EE_UNITS_COND_OFF_MAP => {
            if c == 0 || c == 1 {
                let l = h.uai_location(a);
                let (x, y) = (i64::from(floor_unsigned(l[0])), i64::from(floor_unsigned(l[1])));
                if c == 0 {
                    i64::from(!h.valid_tile(x, y))
                } else {
                    h.space_tile(x, y)
                }
            } else {
                h.stray(unit)
            }
        }
        EE_UNITS_COND_OBSTACLE => obstacle(h, unit, io),
        EE_UNITS_COND_HERD => {
            let herd = h.herd(unit);
            if herd == 0 {
                0
            } else {
                1 | i64::from(h.herd_group_attack(herd)) << 1
                    | i64::from(h.herd_parental(herd)) << 2
                    | i64::from(h.herd_group_flee(herd)) << 3
            }
        }
        EE_UNITS_COND_ATTACK_NEARBY => i64::from(attack_nearby(h, a, c as u64)),
        EE_UNITS_COND_GROUND_Z => {
            io.f = h.ground_point(io.p);
            0
        }
        EE_UNITS_COND_BUILD_QUEUE => {
            if c == 0 {
                h.citizen_queue_size(unit)
            } else {
                let site = h.pop_build_target(unit);
                if site == 0 {
                    0
                } else {
                    let goal = h.new_build_repair(unit, site);
                    h.set_goal(unit, goal, false);
                    h.start_action(unit, ACTION_MOVE_TO_REPAIR_SITE);
                    1
                }
            }
        }
        EE_UNITS_COND_ATTACK_GOAL => {
            let goal = h.attack_goal(unit);
            if goal == 0 {
                0
            } else {
                let t = h.attack_target(goal);
                let valid = t != 0 && (!h.on_map(t) || !h.disabled(t) || h.protected(t));
                let friendly = t != 0 && (h.same_player(unit, t) || h.stance(unit, t) == 0);
                1 | i64::from(valid) << 1 | i64::from(h.convert_attack(goal)) << 2 | i64::from(friendly) << 3
            }
        }
        EE_UNITS_COND_MEMBER => match c {
            0 => h.select_to_release(unit, b),
            1 => h.erupt_volcano(unit, b),
            2 => h.has_sunk(unit, b),
            3 => h.enemies_near(unit, b),
            _ => h.passer_near(unit, b),
        },
        EE_UNITS_COND_LAUNCH => launch(h, unit, c),
        _ => return None,
    };

    Some(v)
}

#[cfg(test)]
#[path = "uai_cond_tests.rs"]
mod tests;

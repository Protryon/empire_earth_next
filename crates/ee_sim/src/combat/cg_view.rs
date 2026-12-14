//! The combat goals' hosts' plain statements over the world views (the units' lane, round 13, second leg): the
//! statements of EECombatGoals.cpp's `ee_units_cg_host`, `EEQueryRead`, `EEQueryHandle`, `EEQueryAct` and
//! `EEWorldOp` that read or store one member of a Rust record (the unit's, its class's, its stats') or that called
//! a unit or class member whose inline body is one call of a Rust entry point, answered here before the C++ is
//! asked (cg_goal.rs and cg_query.rs for the first, reads.rs for the query host, world.rs and cg_world.rs for the
//! world host); their cases left the C++. The answers convert as the C++ returns did.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::cg_goal::*;
use crate::combat::cg_query::*;
use crate::combat::world::*;
use crate::combat::world_views::{read_world, stats_in, write_unit};
use crate::world::view::UnitView;
use std::os::raw::c_void;

fn p(h: u64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(h as usize)
}

/// `ee_units_cg_host`'s statement `op` (`unit` the goal's unit, `a` an object, `b`, `c` values, `f` floats out).
pub(crate) fn cg_plain(op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    let class_of = |h: u64| read_world(|w| UnitView::from_world_handle(w, h)?.class_in(w).map(|k| k.handle()));
    Some(match op {
        // units round 21: the statements that were one call of a Rust body (the kinds' dispatcher, the goal
        // calls, the reads' entry points) or record reads
        EE_UNITS_CG_GROUND_IMPACT | EE_UNITS_CG_WATER_IMPACT => {
            i64::from(crate::units::uck_dispatch::game::check_impact(a, unit, op == EE_UNITS_CG_WATER_IMPACT))
        }
        EE_UNITS_CG_ATTACK_IMPACT => {
            let goal = crate::units::goal_calls::attack(false, unit, a, false);
            crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
            0
        }
        EE_UNITS_CG_IN_RANGE_TO_HIT => {
            i64::from(cgq_world(EE_COMBAT_WORLD_IN_RANGE_TO_HIT, unit, a, 0, None, None) != 0)
        }
        EE_UNITS_CG_SEEN => i64::from(ee_units_cgq_is_seen_by(a, player_of(unit), b != 0)),
        EE_UNITS_CG_GATE_CLOSED => i64::from(cgq_gate_closed(unit, a)),
        EE_UNITS_CG_STILL_REACHABLE => i64::from(cgq_still_reachable(unit, a)),
        EE_UNITS_CG_HEAL_IN_RANGE => i64::from(cgq_heal_in_range(unit, a)),
        EE_UNITS_CG_ENEMY_IN_RANGE => i64::from(cgq_is_enemy_within_range(unit)),
        EE_UNITS_CG_MISSILE_CONDITION => {
            use crate::combat::goals::EE_COMBAT_GOAL_MISSILE;
            let target = cgq_shot_target(unit);
            i64::from(ee_units_cg_condition(EE_COMBAT_GOAL_MISSILE, unit, b as u32, target, 0, a) as u32)
        }
        EE_UNITS_CG_REPAIRABLE => read_world(|w| {
            let o = UnitView::from_world_handle(w, a)?;
            let hp = o.hit_points();
            Some(i64::from(hp > 0 && hp < stats_in(w, &o)?.max_hit_points() && o.is_built()))
        })?,
        EE_UNITS_CG_RETARGET_GATE => {
            crate::units::goal_obj::invoke(a, crate::units::rust_goal::GoalAction::RetargetGate, (0, 0));
            0
        }
        // units round 20 (fork C): the owner's kind tag; EEGetAttackFrameSet over the records
        EE_UNITS_CG_HUMAN => crate::units::cu_fwd_view::human(crate::units::cu_fwd_view::owner(unit)),
        EE_UNITS_CG_ATTACK_FRAME_SET => i64::from(crate::units::cu_fwd_view::attack_frame_set(unit)),
        // units round 17: members whose inline body is one Rust call
        EE_UNITS_CG_FACES => {
            let class = class_of(unit)?;
            i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(class, unit, a, b != 0))
        }
        EE_UNITS_CG_SOUND_FRAME => {
            let model = crate::units::host_fwd::unit_model(unit);
            crate::units::rec::with_graphic_fields(model, |g| g.mSound1Frames[b as usize] as i32 as i64).unwrap_or(0)
        }
        EE_UNITS_CG_FACES_POINT => {
            let class = class_of(unit)?;
            let g = crate::combat::goal_objects::ee_combat_ground_target_point(a);
            i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(class, unit, g.x, g.y, true))
        }
        EE_UNITS_CG_IN_REACH => i64::from(crate::units::u12a_small::is_in_reach(
            Default::default(),
            &mut crate::units::cu_body::game::Game::default(),
            unit,
            a,
        )),
        EE_UNITS_CG_CAN_REACH_TILE => {
            let r = crate::units::cu_world::can_reach_tile(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                b as i32 as i64,
                c as i32 as i64,
            );
            i64::from(r)
        }
        // units round 16 (fork C): the one-call statements
        EE_UNITS_CG_DISTANCE_SQUARED => {
            f[0] = crate::cp::place_world::ee_cp_distance_squared_to_unit(unit, a);
            0
        }
        EE_UNITS_CG_BORDERING => {
            i64::from(crate::units::cu_small::reach(&mut crate::units::cu_body::game::Game::default(), unit, a, true))
        }
        EE_UNITS_CG_FIND_IMPACT => crate::units::ucn_noted::ee_units_ucn_impact_unit(unit) as i64,
        EE_UNITS_CG_TARGET_COMPLEX => {
            read_world(|w| Some(UnitView::from_world_handle(w, a)?.complex_unit_handle_in(w) as i64))?
        }
        EE_UNITS_CG_STATS_SCALE => {
            f[0] = read_world(|w| stats_in(w, &UnitView::from_world_handle(w, unit)?).map(|s| s.scale()))?;
            0
        }
        EE_UNITS_CG_LINE_OF_SIGHT => {
            f[0] = read_world(|w| {
                let u = UnitView::from_world_handle(w, unit)?;
                let sight: f32 = stats_in(w, &u)?.upgrade().fields.mLineOfSight;
                Some(sight + u.sight())
            })?;
            0
        }
        EE_UNITS_CG_CLASS => {
            read_world(|w| Some(UnitView::from_world_handle(w, a)?.class_in(w).map_or(0, |k| k.handle() as i64)))?
        }
        EE_UNITS_CG_PHYSICS_ACTION | EE_UNITS_CG_SEARCH_TIMER => {
            write_unit(unit, |u| match op {
                EE_UNITS_CG_PHYSICS_ACTION => u.complex.mCurrentPhysicsAction = b as u32,
                _ => {
                    if u.complex.mTargetSearchTimer != b as i32 {
                        u.complex.mTargetSearchTimer = b as i32;
                    }
                }
            })?;
            0
        }
        EE_UNITS_CG_ANIMATION => {
            read_world(|w| Some(UnitView::from_world_handle(w, unit)?.complex_fields().mAnimation as i32 as i64))?
        }
        EE_UNITS_CG_SET_ANIMATION => {
            crate::units::cu_body::set_animation(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                b as i32 as i64,
                -1,
                false,
            );
            0
        }
        EE_UNITS_CG_DROP_PATH => {
            crate::units::waypoints::ee_units_waypoints_drop(unit);
            0
        }
        EE_UNITS_CG_FRAME => {
            read_world(|w| Some(UnitView::from_world_handle(w, unit)?.model_frame_in(w) as i32 as i64))?
        }
        EE_UNITS_CG_FIRE_SHOT => {
            let class = class_of(unit)?;
            crate::units::ucn_noted::ee_units_ucn_fire_shot(class, unit);
            0
        }
        EE_UNITS_CG_FIRING_HIGH => {
            read_world(|w| Some(i64::from(UnitView::from_world_handle(w, unit)?.complex_fields().mIsFiringHigh)))?
        }
        EE_UNITS_CG_TURRET_ANGLE => {
            f[0] =
                read_world(|w| Some(UnitView::from_world_handle(w, unit)?.complex_fields().mTurretAngles[c as usize]))?;
            0
        }
        // the goals' accessors and the unit's timers, each inline over a Rust entry point or a record member
        // (units round 14): the attack goal `a`'s tile, convert flag and target, the heal goal's target, the
        // goal's path attempts, the reload and target search timers
        EE_UNITS_CG_ATTACK_TILE_X => crate::combat::goal_attack::ee_combat_attack_of(a).tile[0] as i32 as i64,
        EE_UNITS_CG_ATTACK_TILE_Y => crate::combat::goal_attack::ee_combat_attack_of(a).tile[1] as i32 as i64,
        EE_UNITS_CG_CONVERT => i64::from(crate::combat::goal_attack::ee_combat_attack_of(a).convert != 0),
        EE_UNITS_CG_ATTACK_TARGET => crate::combat::goal_attack::ee_combat_attack_of(a).target as i64,
        EE_UNITS_CG_HEAL_TARGET => crate::combat::goal_heal::ee_combat_heal_target(a) as i64,
        EE_UNITS_CG_PATH_ATTEMPTS => {
            use crate::units::goal_calls::ee_units_goal_set_path_attempts;
            ee_units_goal_set_path_attempts(a, b as i32);
            0
        }
        EE_UNITS_CG_RELOAD_TIMER => {
            crate::units::cu_world::refresh_reload_timer(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                b as i32 as i64,
            );
            0
        }
        _ => return None,
    })
}

/// `unit->mPhysicalModel.GetLocation()`'s 4x4 matrix.
pub(crate) fn cg_location(unit: u64) -> [[f32; 4]; 4] {
    read_world(|w| UnitView::from_world_handle(w, unit).map_or([[0.0; 4]; 4], |u| u.transform_in(w)))
}

/// `unit->SetTransformation(*m, true)` (its x and y are its last column).
pub(crate) fn cg_set_transformation(unit: u64, m: &ee_base::math::types::GeTransformation) {
    crate::units::u12a_small::game::set_transformation_of(unit, &m.m, true);
}

/// The player handle of the unit `unit` (`GetPlayer()`, 0 none).
fn player_of(unit: u64) -> u64 {
    crate::units::rec::unit_player_handle(unit)
}

/// `EEQueryShotClass(class)`: what FireShot's class has (a projectile class, ammunition, a muzzle flash, a shot
/// effect).
pub(super) fn shot_class(class: u64) -> ShotClass {
    crate::combat::world_views::read_class(class, |k| ShotClass {
        projectile: k.links.mProjectileClass.is_some(),
        ammunition: k.fields.mUsesAmmunition,
        muzzle_flash: !k.links.mMuzzleFlashEffect.is_null(),
        shot_effect: !k.links.mShotEffect.is_null(),
    })
    .unwrap_or_default()
}

pub(super) fn take_hit(victim: u64, source: u64, amount: i32) {
    let owner = crate::units::cu_fwd_view::owner(source);
    let id = crate::combat::world_views::read_player(owner, |pl| pl.rts.mPlayerID as u32).unwrap_or(0);
    crate::units::eu_hit::game::ee_units_eu_take_hit(p(victim), p(source), i64::from(amount), id, 1);
}

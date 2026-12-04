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
use crate::combat::cg_world::*;
use crate::combat::reads::*;
use crate::combat::world::*;
use crate::units::uc_view::{complex_mut, links};
use crate::world::view::{ClassView, StatsView, UnitView, WorldRead};
use crate::world_field;
use std::os::raw::{c_long, c_ulong, c_void};

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// `SetAnimation(part, -1, 0)` of the unit.
fn set_animation(unit: u64, part: i64) {
    use crate::units::cu_body::{game::ee_units_cu_body, EE_UNITS_CU_DO_SET_ANIMATION};
    // SAFETY: the member's call on the live unit
    unsafe { ee_units_cu_body(EE_UNITS_CU_DO_SET_ANIMATION, p(unit), part, -1, 0) };
}

/// `StartAction(action)` of the unit.
fn start_action(unit: u64, action: i64) {
    use crate::units::cu_body::{game::ee_units_cu_body, EE_UNITS_CU_DO_START_ACTION};
    // SAFETY: the member's call on the live unit
    unsafe { ee_units_cu_body(EE_UNITS_CU_DO_START_ACTION, p(unit), action, 0, 0) };
}

/// `unit->mUnitClass->ActionChanged(unit)`.
fn action_changed(u: &UnitView<'_>) -> Option<()> {
    let class = u.class()?.handle();
    let w = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
    // SAFETY: the member's call on the live unit and its class
    unsafe { crate::units::uck_kinds::game::ee_units_uck_call(w, p(class), p(u.handle()), 0, 0, 0, 0.0) };
    Some(())
}

/// `ee_units_cg_host`'s statement `op` (`unit` the goal's unit, `a` an object, `b`, `c` values, `f` floats out).
pub(crate) fn cg_plain(op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    // SAFETY: the goal's step runs inside the C++ call that handed over its live objects (the world held)
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let u = || unsafe { UnitView::of(&t, unit) };
    // SAFETY: as above
    let o = || unsafe { UnitView::of(&t, a) };
    Some(match op {
        // units round 21: the statements that were one call of a Rust body (the kinds' dispatcher, the goal
        // calls, the reads' entry points) or record reads
        EE_UNITS_CG_GROUND_IMPACT | EE_UNITS_CG_WATER_IMPACT => {
            use crate::units::cls_dispatch::{EE_UNITS_BODY_CHECK_GROUND_IMPACT, EE_UNITS_BODY_CHECK_WATER_IMPACT};
            let row = if op == EE_UNITS_CG_GROUND_IMPACT {
                EE_UNITS_BODY_CHECK_GROUND_IMPACT
            } else {
                EE_UNITS_BODY_CHECK_WATER_IMPACT
            };
            let none = std::ptr::null_mut();
            // SAFETY: the dispatcher's call on the live class `a` and unit
            let r =
                unsafe { crate::units::uck_dispatch::game::ee_units_uck_dispatch(row, p(a), p(unit), 0, 0, 0, none) };
            i64::from(r != 0)
        }
        EE_UNITS_CG_ATTACK_IMPACT => {
            use crate::combat::goal_dispatch::EE_COMBAT_GOAL_NEW_ATTACK;
            use crate::units::goal_calls::ee_units_goal_new_call;
            // SAFETY: NewAttackUnit(unit, a, false, false) of the live units
            let goal = unsafe { ee_units_goal_new_call(2, false, EE_COMBAT_GOAL_NEW_ATTACK, unit, a, 0, 0, 0) };
            crate::units::goals::ee_units_unit_set_goal(unit, goal as usize as u64, false, 0);
            0
        }
        EE_UNITS_CG_IN_RANGE_TO_HIT => {
            let none = std::ptr::null_mut();
            // SAFETY: the live unit and target
            i64::from(unsafe { ee_units_cgq_world(EE_COMBAT_WORLD_IN_RANGE_TO_HIT, unit, a, 0, none, none) } != 0)
        }
        // SAFETY: (the four below) the live units and goal
        EE_UNITS_CG_SEEN => i64::from(unsafe { ee_units_cgq_is_seen_by(a, player_of(unit), b != 0) }),
        // SAFETY: as above
        EE_UNITS_CG_GATE_CLOSED => i64::from(unsafe { ee_units_cgq_gate_closed(unit, a) }),
        // SAFETY: as above
        EE_UNITS_CG_STILL_REACHABLE => i64::from(unsafe { ee_units_cgq_still_reachable(unit, a) }),
        // SAFETY: as above
        EE_UNITS_CG_HEAL_IN_RANGE => i64::from(unsafe { ee_units_cgq_heal_in_range(unit, a) }),
        // SAFETY: the live unit
        EE_UNITS_CG_ENEMY_IN_RANGE => i64::from(unsafe { ee_units_cgq_is_enemy_within_range(unit) }),
        EE_UNITS_CG_MISSILE_CONDITION => {
            use crate::combat::goals::EE_COMBAT_GOAL_MISSILE;
            // SAFETY: the live shot
            let target = unsafe { ee_units_cgq_shot_target(unit) };
            i64::from(ee_units_cg_condition(EE_COMBAT_GOAL_MISSILE, unit, b as u32, target, 0, a) as u32)
        }
        EE_UNITS_CG_REPAIRABLE => {
            let o = o()?;
            let hp = o.hit_points();
            i64::from(hp > 0 && hp < o.stats()?.max_hit_points() && o.is_built())
        }
        EE_UNITS_CG_RETARGET_GATE => {
            use crate::combat::goal_dispatch::EE_COMBAT_GOAL_RETARGET_GATE;
            let none = std::ptr::null_mut();
            // SAFETY: the live goal `a`
            unsafe {
                crate::units::goal_obj::ee_units_goal_call(EE_COMBAT_GOAL_RETARGET_GATE, p(a).cast(), 0, 0, none)
            };
            0
        }
        // units round 20 (fork C): the owner's kind tag; EEGetAttackFrameSet over the records
        // SAFETY: the goal's live unit
        EE_UNITS_CG_HUMAN => crate::units::cu_fwd_view::human(unsafe { crate::units::cu_fwd_view::owner(unit) }),
        // SAFETY: as above
        EE_UNITS_CG_ATTACK_FRAME_SET => i64::from(unsafe { crate::units::cu_fwd_view::attack_frame_set(unit) }),
        // units round 17: members whose inline body is one Rust call
        EE_UNITS_CG_FACES => {
            let class = u()?.class()?.handle();
            i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(class, unit, a, b != 0))
        }
        EE_UNITS_CG_SOUND_FRAME => {
            // SAFETY: live unit and model
            unsafe {
                let model = crate::units::host_fwd::unit_model(unit);
                (*crate::units::rec::graphic(model)).mSound1Frames[b as usize] as i32 as i64
            }
        }
        EE_UNITS_CG_FACES_POINT => {
            let class = u()?.class()?.handle();
            let g = crate::combat::goal_objects::ee_combat_ground_target_point(a);
            i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(class, unit, g.x, g.y, true))
        }
        EE_UNITS_CG_IN_REACH => {
            let w = crate::units::u12a_small::EE_UNITS_CU_T_DO_IS_IN_REACH;
            // SAFETY: the member's call on the live unit and target
            let r = unsafe { crate::units::u12a_small::game::ee_units_cu_tiny(w, p(unit), p(a), 0, 0, 0.0, 0.0, 0.0) };
            i64::from(r != 0)
        }
        EE_UNITS_CG_CAN_REACH_TILE => {
            use crate::units::{cu_body::game::ee_units_cu_body, cu_world::EE_UNITS_CU_DO_CAN_REACH_TILE};
            // SAFETY: the member's call on the live unit
            let r = unsafe {
                ee_units_cu_body(EE_UNITS_CU_DO_CAN_REACH_TILE, p(unit), b as c_long as i64, c as c_long as i64, 0)
            };
            i64::from(r != 0)
        }
        EE_UNITS_CG_SET_TRANSFORMATION => {
            // SetTransformation(t, true): the transformation's x and y (its last column)
            // SAFETY: the statement's transformation
            let m = unsafe { &*(b as usize as *const [[f32; 4]; 4]) };
            let w = crate::units::u12a_small::EE_UNITS_CU_T_DO_SET_TRANSFORMATION;
            // SAFETY: the member's call on the live unit
            unsafe {
                crate::units::u12a_small::game::ee_units_cu_tiny(w, p(unit), p(b as u64), 1, 0, m[0][3], m[1][3], 0.0)
            };
            0
        }
        // units round 16 (fork C): the one-call statements
        EE_UNITS_CG_DISTANCE_SQUARED => {
            // SAFETY: the live unit and target
            f[0] = unsafe { crate::cp::place_world::ee_cp_distance_squared_to_unit(unit, a) };
            0
        }
        EE_UNITS_CG_BORDERING => {
            let w = crate::units::cu_small::EE_UNITS_CU_S_DO_IS_ON_TILE_BORDERING;
            // SAFETY: as above
            let r =
                unsafe { crate::units::cu_small::game::ee_units_cu_small(w, unit as usize as _, a as usize as _, 0) };
            i64::from(r != 0)
        }
        EE_UNITS_CG_FIND_IMPACT => crate::units::ucn_noted::ee_units_ucn_impact_unit(unit) as i64,
        EE_UNITS_CG_TARGET_COMPLEX => o()?.complex_unit_handle() as i64,
        EE_UNITS_CG_STATS_SCALE => {
            f[0] = u()?.stats()?.scale();
            0
        }
        EE_UNITS_CG_LINE_OF_SIGHT => {
            let u = u()?;
            let sight: f32 = world_field!(u.stats()?.fields(), mLineOfSight);
            f[0] = sight + u.sight();
            0
        }
        EE_UNITS_CG_CLASS => o()?.class().map_or(0, |k| k.handle() as i64),
        EE_UNITS_CG_PHYSICS_ACTION => {
            // SAFETY: the unit's member
            unsafe { (*complex_mut(&u()?)).mCurrentPhysicsAction = b as c_ulong };
            0
        }
        EE_UNITS_CG_ANIMATION => world_field!(u()?.complex(), mAnimation) as i32 as i64,
        EE_UNITS_CG_SET_ANIMATION => {
            set_animation(unit, b as c_long as i64);
            0
        }
        EE_UNITS_CG_DROP_PATH => {
            // SAFETY: the member's call on the live unit
            unsafe { crate::units::waypoints::ee_units_waypoints_drop(unit) };
            0
        }
        EE_UNITS_CG_FRAME => u()?.model_frame() as i32 as i64,
        EE_UNITS_CG_FIRE_SHOT => {
            let class = u()?.class()?.handle();
            crate::units::ucn_noted::ee_units_ucn_fire_shot(class, unit);
            0
        }
        EE_UNITS_CG_FIRING_HIGH => i64::from(world_field!(u()?.complex(), mIsFiringHigh)),
        EE_UNITS_CG_TURRET_ANGLE => {
            let angles: *mut f32 = world_field!(u()?.complex(), mTurretAngles);
            // SAFETY: the unit's turret angle c (one per turret part)
            f[0] = unsafe { *angles.add(c as usize) };
            0
        }
        EE_UNITS_CG_LOCATION => {
            let rows = u()?.transform();
            // SAFETY: the caller's sixteen floats
            unsafe { std::ptr::write(b as usize as *mut [[f32; 4]; 4], rows) };
            0
        }
        // the goals' accessors and the unit's timers, each inline over a Rust entry point or a record member
        // (units round 14): the attack goal `a`'s tile, convert flag and target, the heal goal's target, the
        // ground goal's point (into `b`), the goal's path attempts, the reload and target search timers
        EE_UNITS_CG_ATTACK_TILE_X => crate::combat::goal_attack::ee_combat_attack_of(a).tile[0] as c_long as i64,
        EE_UNITS_CG_ATTACK_TILE_Y => crate::combat::goal_attack::ee_combat_attack_of(a).tile[1] as c_long as i64,
        EE_UNITS_CG_CONVERT => i64::from(crate::combat::goal_attack::ee_combat_attack_of(a).convert != 0),
        EE_UNITS_CG_ATTACK_TARGET => crate::combat::goal_attack::ee_combat_attack_of(a).target as i64,
        EE_UNITS_CG_HEAL_TARGET => crate::combat::goal_heal::ee_combat_heal_target(a) as i64,
        EE_UNITS_CG_GROUND_TARGET => {
            let point = crate::combat::goal_objects::ee_combat_ground_target_point(a);
            // SAFETY: the caller's GE3DPoint
            unsafe { std::ptr::write(b as usize as *mut ee_base::math::types::Ge3DPoint, point) };
            0
        }
        EE_UNITS_CG_PATH_ATTEMPTS => {
            use crate::units::goal_calls::ee_units_goal_set_path_attempts;
            use crate::units::rust_goal::EE_UNITS_GOAL_SET_PATH_ATTEMPTS;
            // SAFETY: `a` is the live goal
            unsafe {
                ee_units_goal_set_path_attempts(EE_UNITS_GOAL_SET_PATH_ATTEMPTS, a as usize as *mut _, b as c_long)
            };
            0
        }
        EE_UNITS_CG_RELOAD_TIMER => {
            use crate::units::cu_body::game::ee_units_cu_body;
            use crate::units::cu_world::EE_UNITS_CU_DO_SET_RANDOM_RELOAD_TIMER;
            // SAFETY: SetRandomReloadTimer's call on the live unit
            unsafe { ee_units_cu_body(EE_UNITS_CU_DO_SET_RANDOM_RELOAD_TIMER, p(unit), b as c_long as i64, 0, 0) };
            0
        }
        EE_UNITS_CG_SEARCH_TIMER => {
            let cx = complex_mut(&u()?);
            // SAFETY: the live unit's record (SetTargetSearchTimer: stored when it differs)
            unsafe {
                if (*cx).mTargetSearchTimer != b as c_long {
                    (*cx).mTargetSearchTimer = b as c_long;
                }
            }
            0
        }
        _ => return None,
    })
}

/// `EEQueryRead`'s plain reads of `object`.
pub(crate) fn query_plain_read(t: &WorldRead, code: i32, object: u64) -> Option<u32> {
    // SAFETY: the query's handles are live units (the world held)
    let o = || unsafe { UnitView::of(t, object) };
    Some(match code {
        EE_COMBAT_Q_SCALE => o()?.model_scale().to_bits(),
        // units round 18: a Rust-owned array of the unit's record
        EE_COMBAT_Q_IGNORED_COUNT => {
            use crate::world::unit_arrays::RawArray;
            o()?.complex_fields().mIgnoredTargets.len() as u32
        }
        EE_COMBAT_Q_LINE_OF_SIGHT => {
            let o = o()?;
            let sight: f32 = world_field!(o.stats()?.fields(), mLineOfSight);
            (sight + o.sight()).to_bits()
        }
        EE_COMBAT_Q_CONTACT_X => o()?.contact_location()[0].to_bits(),
        EE_COMBAT_Q_CONTACT_Y => o()?.contact_location()[1].to_bits(),
        EE_COMBAT_Q_CONTACT_Z => o()?.contact_location()[2].to_bits(),
        EE_COMBAT_Q_PROJECTILE_CATEGORY => {
            let class = o()?.class()?;
            // SAFETY: the class's projectile class (0: none)
            unsafe { ClassView::of(t, class.projectile_class_handle()) }
                .map_or(EE_COMBAT_Q_NONE, |k| k.category() as u32)
        }
        EE_COMBAT_Q_SPARKS_EFFECT => u32::from(!world_field!(links(&o()?.class()?), mImpactSparksEffect).is_null()),
        // units round 16: the behaviour's flag (an EEUnitBehavior: its record is its only base)
        EE_COMBAT_Q_TARGETS_ENEMIES => {
            // SAFETY: a live complex unit with a behaviour, as the C++ read it
            unsafe {
                let behavior =
                    (*crate::units::rec::complex(object)).mBehavior as *const ee_data::tables::EeDataUnitBehaviorFields;
                crate::units::rec::flag(std::ptr::addr_of!((*behavior).mCanTargetEnemies)) as u32
            }
        }
        _ => return None,
    })
}

/// The query and world hosts' context: EECombatGoals.cpp's `EEQueryContext`, whose first base is the record.
fn context(ctx: *mut c_void) -> *mut EeUnitsQueryFields {
    ctx.cast()
}

/// The player handle of the unit `unit` (`GetPlayer()`, 0 none).
fn player_of(unit: u64) -> u64 {
    // SAFETY: a live unit the C++ dereferenced
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    unsafe { UnitView::of(&t, unit) }.and_then(|u| u.player()).map_or(0, |q| q.handle())
}

/// `EEQueryRead`'s statements on the call's context (units round 16): its goal's reads and the cases that were one
/// call of a Rust entry point with the context's unit or class.
///
/// # Safety
/// `ctx` is the C++ query host's live context; `object` the handle the C++ dereferenced.
pub(crate) unsafe fn query_context_read(ctx: *mut c_void, code: i32, object: u64, arg: i32) -> Option<u32> {
    // SAFETY: the caller's contract
    let c = unsafe { *context(ctx) };
    let unit = c.mUnit as usize as u64;
    // SAFETY: (every call below) the context's live unit, goal or class and the live object, as the C++ had them;
    // IsStillReachable's context has its attack goal
    unsafe {
        Some(match code {
            // units round 20 (fork C): were EEQueryRead's (the unit sets: app unit_sets.rs; the calls' Rust bodies)
            EE_COMBAT_Q_UNIT_SET => {
                let class = (*crate::units::rec::unit(object)).mUnitClass as u64;
                let f = (class as usize + crate::world::layout::layout().unit_class_fields as usize)
                    as *const crate::world::unit_class_fields::EeUnitsUnitClassFields;
                let unit_type = (*f).mUnitType as c_long as u32;
                u32::from(crate::app::unit_sets::ee_unit_sets_contains(arg as c_ulong as usize, unit_type))
            }
            EE_COMBAT_Q_PASSABLE => {
                use crate::units::unit_calls::{game::ee_units_unit_call, EE_UNITS_VC_IS_PASSABLE_BY};
                u32::from(ee_units_unit_call(EE_UNITS_VC_IS_PASSABLE_BY, p(object), unit as i64, 0, 0, 0) != 0)
            }
            EE_COMBAT_Q_IGNORED => u32::from(
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_IS_TARGET_IGNORED,
                    p(unit),
                    p(object),
                    1,
                ) != 0,
            ),
            crate::combat::leaves::EE_COMBAT_Q_WAYPOINTS => crate::units::waypoints::list(object).len() as u32,
            crate::combat::reads::EE_COMBAT_Q_PATH_ATTEMPTS => {
                (*crate::units::rec::goal(c.mGoal as usize as u64)).path_attempts as u32
            }
            EE_COMBAT_Q_TARGETABLE => {
                let t = WorldRead::begin();
                let class = UnitView::of(&t, object).and_then(|o| o.class()).map_or(0, |k| k.handle());
                u32::from(crate::units::uu_ffi::ee_units_uu_targetable(if arg != 0 { unit } else { 0 }, class, 0))
            }
            EE_COMBAT_Q_CAN_REACH_UNIT => u32::from(
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_CAN_REACH_UNIT,
                    p(unit),
                    p(object),
                    0,
                ) != 0,
            ),
            EE_COMBAT_Q_ATTACK_REACHABLE => u32::from(ee_units_cgq_attack_reachable_from_zero(unit, object)),
            EE_COMBAT_Q_SEEN => u32::from(ee_units_cgq_is_seen_by(object, player_of(unit), true)),
            EE_COMBAT_Q_HIT_DISTANCE_SQUARED => {
                ee_units_cgq_hit_distance_squared(unit, object, -10000.0, -10000.0).to_bits()
            }
            EE_COMBAT_Q_IN_RANGE_TO_HIT => {
                let none = std::ptr::null_mut();
                u32::from(ee_units_cgq_world(EE_COMBAT_WORLD_IN_RANGE_TO_HIT, unit, object, 0, none, none) != 0)
            }
            EE_COMBAT_Q_BALLISTIC_HIT => {
                let what = crate::units::uu_body::EE_UNITS_UB_DO_CAN_BALLISTIC_HIT;
                u32::from(crate::units::uu_body::game::ee_units_ub_body(what, unit, object, 0, 0, 0) != 0)
            }
            EE_COMBAT_Q_CONTACT_RANGE => u32::from(ee_units_cgq_in_contact_range_bits(unit, object, arg)),
            // `EEQueryShotClass(mClass)`: a projectile class, ammunition, a muzzle flash, a shot effect
            EE_COMBAT_Q_SHOT_CLASS => shot_class(c.mClass as usize as u64)?,
            _ => return None,
        })
    }
}

/// `EEQueryShotClass(class)`: what FireShot's class has (a projectile class, ammunition, a muzzle flash, a shot
/// effect).
fn shot_class(class: u64) -> Option<u32> {
    // SAFETY: the call's live class
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let k = unsafe { ClassView::of(&t, class) }?;
    let l = links(&k);
    let uses: bool = world_field!(k.fields(), mUsesAmmunition);
    let has = |b: bool, flag: u32| if b { flag } else { 0 };
    Some(
        has(!world_field!(l, mProjectileClass).is_null(), EE_COMBAT_SHOT_CLASS_PROJECTILE)
            | has(uses, EE_COMBAT_SHOT_CLASS_AMMUNITION)
            | has(!world_field!(l, mMuzzleFlashEffect).is_null(), EE_COMBAT_SHOT_CLASS_MUZZLE_FLASH)
            | has(!world_field!(l, mShotEffect).is_null(), EE_COMBAT_SHOT_CLASS_SHOT_EFFECT),
    )
}

/// `EEQueryHandle`'s statements on the call's context: its goal's attack target.
///
/// # Safety
/// `ctx` is the C++ query host's live context.
pub(crate) unsafe fn query_context_handle(ctx: *mut c_void, code: i32) -> Option<u64> {
    Some(match code {
        EE_COMBAT_H_TARGET => {
            // SAFETY: the caller's contract
            let goal = unsafe { (*context(ctx)).mGoal } as usize as u64;
            crate::combat::goal_attack::ee_combat_attack_of(goal).target
        }
        _ => return None,
    })
}

/// `EEQueryAct`'s statement `code` on the call's context (units round 20, fork C: was the C++'s IgnoreTarget)
///
/// # Safety
/// As [`query_context_read`].
pub(crate) unsafe fn query_context_act(ctx: *mut c_void, code: i32, object: u64) -> Option<()> {
    // SAFETY: the caller's contract
    let unit = unsafe { (*context(ctx)).mUnit } as usize as u64;
    match code {
        EE_COMBAT_A_IGNORE => {
            let what = crate::units::cu_small::EE_UNITS_CU_S_DO_IGNORE_TARGET;
            // SAFETY: the context's live unit and the live target
            unsafe { crate::units::cu_small::game::ee_units_cu_small(what, p(unit), p(object), 0) };
            Some(())
        }
        _ => None,
    }
}

/// `EEWorldOp`'s statements on the call's context and the ones that were one call of a Rust entry point (units
/// round 16).
///
/// # Safety
/// `ctx` is the C++ world host's live context; `object`, `other` and the argument pointers live as the C++ had them.
pub(crate) unsafe fn world_context(
    ctx: *mut c_void,
    code: i32,
    object: u64,
    other: u64,
    a: &EeCombatWorldArgs,
) -> Option<u64> {
    let c = context(ctx);
    // SAFETY: (every access and call below) the caller's contract
    unsafe {
        let class = p((*c).mClass as usize as u64);
        let point = std::ptr::addr_of_mut!((*c).mPoint).cast::<[f32; 3]>();
        Some(match code {
            EE_COMBAT_W_UE_CLEAR => {
                (*c).mEffect = std::ptr::null_mut();
                0
            }
            EE_COMBAT_W_UE_HAS => u64::from(!(*c).mEffect.is_null()),
            // units round 20 (fork C): were EEWorldOp's (the goals' set, the targets' ignore list, the reach, the
            // last attacker's count, the hit: their Rust bodies)
            EE_COMBAT_W_AG_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(object, (*c).mAttackedGoal as u64, true, 0);
                0
            }
            EE_COMBAT_W_HELP_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(object, (*c).mHelpGoal as u64, true, 0);
                0
            }
            EE_COMBAT_W_IS_IGNORED => u64::from(
                crate::units::cu_small::game::ee_units_cu_small(
                    crate::units::cu_small::EE_UNITS_CU_S_DO_IS_TARGET_IGNORED,
                    p(object),
                    p(other),
                    1,
                ) != 0,
            ),
            EE_COMBAT_W_OTHER_CONTINENT => {
                let what = crate::units::cu_world::EE_UNITS_CU_DO_IS_ON_OTHER_CONTINENT_THAN;
                u64::from(crate::units::cu_body::game::ee_units_cu_body(what, p(object), other as i64, 0, 0) != 0)
            }
            EE_COMBAT_W_DEREFERENCE_LAST_ATTACKER => {
                let r = (*((object as usize + crate::world::heads::COMPLEX_UNIT_FIELDS)
                    as *const crate::world::unit_fields::EeUnitsComplexUnitFields))
                    .mLastAttacker as u64;
                crate::units::cu_fwd_view::unit_dereference(r);
                0
            }
            crate::combat::damage::EE_COMBAT_W_TAKE_HIT => {
                let owner = crate::units::cu_fwd_view::owner(other);
                let id = (*crate::world::player_fields::rts_of(owner)).mPlayerID as u32;
                crate::units::eu_hit::game::ee_units_eu_take_hit(p(object), p(other), a[0] as c_long as i64, id, 1);
                0
            }
            // units round 20 (fork C): `CreateUnitEffect(object, mEffect, NULL, false, 0, 0)` (world effects.rs)
            EE_COMBAT_W_UE_CREATE => {
                crate::units::cu_fwd_view::unit_effect(object, (*c).mEffect as u64, false);
                0
            }
            EE_COMBAT_W_UE_GET => {
                let what = crate::units::cu_world::EE_UNITS_CU_DO_GET_EFFECT;
                let effect = std::ptr::addr_of_mut!((*c).mEffect) as usize as i64;
                u64::from(crate::units::cu_body::game::ee_units_cu_body(what, p(object), 3, effect, 0) != 0)
            }
            EE_COMBAT_W_LAUNCH_STORED_MISSILE => {
                let what = crate::units::ucs_shots::EE_UNITS_UCS_DO_LAUNCH_STORED;
                crate::units::ucs_shots::game::ee_units_ucs_call(what, class, p(object), 0, std::ptr::null());
                0
            }
            EE_COMBAT_W_RELOAD => {
                let what = crate::units::cu_world::EE_UNITS_CU_DO_SET_RANDOM_RELOAD_TIMER;
                crate::units::cu_body::game::ee_units_cu_body(what, p(object), a[0] as c_long as i64, 0, 0);
                0
            }
            EE_COMBAT_W_FIND_DROP => ee_units_cgq_find_drop_location(object, 0, point),
            EE_COMBAT_W_LINE_BLOCKED_AT => u64::from(
                crate::units::uu_line::game::ee_units_lf_line_blocked(
                    object,
                    other,
                    a[0] as usize as *mut u64,
                    a[1] as usize as *mut c_long,
                    a[2] as usize as *mut c_long,
                ) != 0,
            ),
            EE_COMBAT_W_LAUNCH_SHOT | EE_COMBAT_W_LAUNCH_FROM_TURRET => {
                let what = if code == EE_COMBAT_W_LAUNCH_SHOT {
                    crate::units::uc_create::EE_UNITS_UC_DO_LAUNCH_SHOT
                } else {
                    crate::units::uc_create::EE_UNITS_UC_DO_LAUNCH_FROM_TURRET
                };
                let none = std::ptr::null();
                crate::units::uc_create::game::ee_units_uc_call(what, class, p(object), other, 0, 0, point, none);
                0
            }
            EE_COMBAT_W_ATTACK_REACHABLE => {
                let [x, y] = &mut (*c).mTile;
                u64::from(ee_units_cgq_is_attack_reachable(object, other, x, y))
            }
            crate::combat::leaves::EE_COMBAT_W_NEW_TARGET_NEAR_OLD => {
                let what = crate::units::uu_body::EE_UNITS_UB_DO_FIND_NEW_TARGET_NEAR_OLD;
                crate::units::uu_body::game::ee_units_ub_body(what, object, other, 0, 0, 0);
                0
            }
            EE_COMBAT_W_SEEN_BY_OWNER => u64::from(ee_units_cgq_is_seen_by(object, player_of(other), true)),
            _ => return None,
        })
    }
}

/// `EEWorldOp`'s reads of the call's class (the host's `mClass`) and of the rules (units round 16).
pub(crate) fn world_class_plain(code: i32, class: u64) -> Option<u64> {
    let rules = &crate::tech::civ::rules().combat;
    Some(match code {
        EE_COMBAT_W_HC_SHOT_EFFECT => {
            let links = (class as usize + crate::world::layout::layout().class_links as usize)
                as *const crate::world::unit_class_fields::EeUnitsUnitClassLinks;
            // SAFETY: the call's live class
            u64::from(unsafe { !(*links).mShotEffect.is_null() })
        }
        // `EEGetRules().mCombat`'s `long`s (the C++ rules mirror the Rust ones: tech::civ::rules)
        EE_COMBAT_W_RULE_MINIMUM_DAMAGE => rules.minimum_damage as c_long as i64 as u64,
        EE_COMBAT_W_RULE_TRAMPLE_DAMAGE => rules.trample_damage as c_long as i64 as u64,
        // and its floats, as their bits (units round 17)
        EE_COMBAT_W_RULE_ELEVATION_STEP => u64::from(rules.elevation_step.to_bits()),
        EE_COMBAT_W_RULE_ALLY_FACTOR => u64::from(rules.ally_factor.to_bits()),
        EE_COMBAT_W_RULE_HERD_ALLY_FACTOR => u64::from(rules.herd_ally_factor.to_bits()),
        EE_COMBAT_W_RULE_TRAMPLE_THRESHOLD => u64::from(rules.trample_threshold.to_bits()),
        EE_COMBAT_W_RULE_DEAD_FOOD_SHARE => u64::from(rules.dead_food_share.to_bits()),
        _ => return None,
    })
}

/// `EEQueryHandle`'s plain reads of `object`.
pub(crate) fn query_plain_handle(code: i32, object: u64) -> Option<u64> {
    // SAFETY: as query_plain_read
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let o = || unsafe { UnitView::of(&t, object) };
    Some(match code {
        EE_COMBAT_H_COMPLEX => o().map_or(0, |u| u.complex_unit_handle()),
        EE_COMBAT_H_PREVIOUS_PART => o()?.previous_part_handle(),
        EE_COMBAT_H_OWNER => o()?.owner_handle(),
        // SAFETY: the shot's live unit
        EE_COMBAT_H_GOAL_TARGET => unsafe { crate::combat::cg_query::ee_units_cgq_shot_target(object) },
        // the unit's `mTileNode->mPrev` (a unit or the chain's head) and `->mNext`; its active (attack) goal's
        // target (units round 14)
        EE_COMBAT_H_TILE_PREV | EE_COMBAT_H_TILE_NEXT => {
            let at = |object: u64, offset: usize| (object as usize + offset) as *const usize;
            let slot = if code == EE_COMBAT_H_TILE_NEXT { 0 } else { std::mem::size_of::<usize>() };
            // SAFETY: the live unit's tile node (RTSUnitLink: mNext, then mPrev)
            unsafe {
                let node = *at(object, crate::world::layout::layout().unit_tile_node() as usize);
                *at(node as u64, slot) as u64
            }
        }
        crate::combat::leaves::EE_COMBAT_H_ACTIVE_GOAL_TARGET => {
            crate::combat::goal_attack::ee_combat_attack_of(o()?.active_goal_handle()).target
        }
        _ => return None,
    })
}

/// `EEQueryAct`'s one-member stores on `object`.
pub(crate) fn query_plain_act(code: i32, object: u64, arg: i32) -> Option<()> {
    // SAFETY: as query_plain_read
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let o = unsafe { UnitView::of(&t, object) }?;
    let cx = complex_mut(&o);
    match code {
        // SAFETY: the unit's members
        EE_COMBAT_A_FIRING_HIGH => unsafe { (*cx).mIsFiringHigh = true },
        // SAFETY: as above
        EE_COMBAT_A_WEAPON_TAG => unsafe { (*cx).mWeaponTagPoint = arg as u32 as c_ulong },
        _ => return None,
    }
    Some(())
}

/// `EEWorldOp`'s plain statements (`object`, `other` the handles, `args` the block).
pub(crate) fn world_plain(code: i32, object: u64, other: u64, args: &EeCombatWorldArgs) -> Option<u64> {
    // SAFETY: the host's call runs on the simulation thread, which holds the world; its handles are live
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let u = || unsafe { UnitView::of(&t, object) };
    // SAFETY: as above
    let o = || unsafe { UnitView::of(&t, other) };
    // SAFETY: as above (args[0] a class)
    let k = || unsafe { ClassView::of(&t, args[0] as u64) };
    let bits = |v: f32| u64::from(v.to_bits());
    let long = |v: c_long| v as i64 as u64;
    Some(match code {
        // units round 18: the ignored targets are a Rust-owned array of the unit's record (was a deque)
        EE_COMBAT_W_IGN_TILE_X
        | EE_COMBAT_W_IGN_TILE_Y
        | EE_COMBAT_W_IGN_FROM_X
        | EE_COMBAT_W_IGN_FROM_Y
        | EE_COMBAT_W_IGN_UNIT_ID
        | EE_COMBAT_W_IGN_TIME
        | EE_COMBAT_W_IGN_ERASE_TO_END
        | EE_COMBAT_W_IGN_ERASE_RANGE
        | EE_COMBAT_W_IGN_PUSH_FRONT
        | EE_COMBAT_W_IGN_SET_TILE_X
        | EE_COMBAT_W_IGN_SET_TILE_Y
        | EE_COMBAT_W_IGN_SET_FROM_X
        | EE_COMBAT_W_IGN_SET_FROM_Y
        | EE_COMBAT_W_IGN_SET_UNIT_ID
        | EE_COMBAT_W_IGN_SET_TIME
        | EE_COMBAT_W_IGNORED_TIME => {
            use crate::world::unit_arrays::RawArray;
            // SAFETY: the unit's member
            let ign = unsafe { &mut (*complex_mut(&u()?)).mIgnoredTargets };
            let i = args[0] as usize;
            match code {
                EE_COMBAT_W_IGN_TILE_X => long(ign.as_slice()[i].mTileX),
                EE_COMBAT_W_IGN_TILE_Y => long(ign.as_slice()[i].mTileY),
                EE_COMBAT_W_IGN_FROM_X => long(ign.as_slice()[i].mFromX),
                EE_COMBAT_W_IGN_FROM_Y => long(ign.as_slice()[i].mFromY),
                EE_COMBAT_W_IGN_UNIT_ID => u64::from(ign.as_slice()[i].mUnitID),
                EE_COMBAT_W_IGN_TIME => u64::from(ign.as_slice()[i].mTime),
                EE_COMBAT_W_IGN_ERASE_TO_END => {
                    ign.with(|v| v.truncate(i));
                    0
                }
                EE_COMBAT_W_IGN_ERASE_RANGE => {
                    ign.with(|v| drop(v.drain(i..args[1] as usize)));
                    0
                }
                EE_COMBAT_W_IGN_PUSH_FRONT => {
                    ign.insert(0, crate::world::unit_fields::EeUnitsIgnoredTarget::default());
                    0
                }
                EE_COMBAT_W_IGNORED_TIME => {
                    ign.as_mut_slice()[i].mTime = args[1] as c_ulong;
                    0
                }
                _ => {
                    let front = &mut ign.as_mut_slice()[0];
                    match code {
                        EE_COMBAT_W_IGN_SET_TILE_X => front.mTileX = args[0] as c_long,
                        EE_COMBAT_W_IGN_SET_TILE_Y => front.mTileY = args[0] as c_long,
                        EE_COMBAT_W_IGN_SET_FROM_X => front.mFromX = args[0] as c_long,
                        EE_COMBAT_W_IGN_SET_FROM_Y => front.mFromY = args[0] as c_long,
                        EE_COMBAT_W_IGN_SET_UNIT_ID => front.mUnitID = args[0] as c_ulong,
                        _ => front.mTime = args[0] as c_ulong,
                    }
                    0
                }
            }
        }
        EE_COMBAT_W_HAS_LAST_ATTACKER => u64::from(u()?.last_attacker_handle() != 0),
        EE_COMBAT_W_CLEAR_LAST_ATTACKER => {
            // SAFETY: the unit's member
            unsafe { (*complex_mut(&u()?)).mLastAttacker = std::ptr::null_mut() };
            0
        }
        EE_COMBAT_W_HC_CATEGORY => u()?.class()?.category(),
        EE_COMBAT_W_HC_SPECIAL_ATTACK => u64::from(world_field!(u()?.complex(), mIsSpecialAttack)),
        EE_COMBAT_W_HC_LAUNCHER => u()?.launcher_class_handle(),
        EE_COMBAT_W_HC_UPGRADE_AREA => {
            // SAFETY: the stats the block names
            bits(world_field!(unsafe { StatsView::of(&t, args[0] as u64) }?.fields(), mAreaEffect))
        }
        EE_COMBAT_W_HC_CLASS_ATTACK => bits(world_field!(k()?.fields(), mAttack) as f32),
        EE_COMBAT_W_HC_CLASS_AREA => bits(world_field!(k()?.fields(), mAreaEffect)),
        EE_COMBAT_W_HC_CLASS_AMMO => long(world_field!(k()?.fields(), mAmmoType)),
        EE_COMBAT_W_HC_CLASS_WEAPON => long(world_field!(k()?.fields(), mWeapon)),
        EE_COMBAT_W_HC_CLASS_CATEGORY => k()?.category(),
        EE_COMBAT_W_HC_CLASS_FRIENDLY => bits(world_field!(k()?.fields(), mFriendlyDamageFactor)),
        EE_COMBAT_W_RING_TILE_X => o()?.tile_xy().0 as u64,
        EE_COMBAT_W_RING_TILE_Y => o()?.tile_xy().1 as u64,
        EE_COMBAT_W_RING_TILE_SIZE => o()?.class()?.tile_size() as u64,
        EE_COMBAT_W_ACTION_CHANGED => {
            action_changed(&u()?)?;
            0
        }
        EE_COMBAT_W_START_ACTION => {
            start_action(object, args[0] as c_ulong as c_long as i64);
            0
        }
        EE_COMBAT_W_IGNORE => {
            let w = crate::units::cu_small::EE_UNITS_CU_S_DO_IGNORE_TARGET;
            // SAFETY: the member's call on the live units
            unsafe { crate::units::cu_small::game::ee_units_cu_small(w, p(object), p(other), 0) };
            0
        }
        _ => return None,
    })
}

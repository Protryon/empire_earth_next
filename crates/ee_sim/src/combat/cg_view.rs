//! Combat world operations and model transforms.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::cg_query::*;
use crate::combat::cg_world::*;
use crate::combat::world::*;
use crate::combat::world_views::{read_unit, read_world, write_unit};
use crate::world::view::UnitView;
use std::cell::RefCell;
use std::os::raw::c_void;

fn p(h: u64) -> *mut c_void {
    core::ptr::with_exposed_provenance_mut(h as usize)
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
pub(super) fn shot_class(class: u64) -> Option<u32> {
    crate::combat::world_views::read_class(class, |k| {
        let l = &k.links;
        let uses: bool = k.fields.mUsesAmmunition;
        let has = |b: bool, flag: u32| if b { flag } else { 0 };
        has(l.mProjectileClass.is_some(), EE_COMBAT_SHOT_CLASS_PROJECTILE)
            | has(uses, EE_COMBAT_SHOT_CLASS_AMMUNITION)
            | has(!l.mMuzzleFlashEffect.is_null(), EE_COMBAT_SHOT_CLASS_MUZZLE_FLASH)
            | has(!l.mShotEffect.is_null(), EE_COMBAT_SHOT_CLASS_SHOT_EFFECT)
    })
}

/// `EEWorldOp`'s statements on the call's context and the ones that were one call of a Rust entry point (units
/// round 16).
pub(crate) fn world_context(
    ctx: &RefCell<QueryContext>,
    code: i32,
    object: u64,
    other: u64,
    a: &mut EeCombatWorldArgs,
) -> Option<u64> {
    let class_h = ctx.borrow().class;
    let class = p(class_h);
    {
        Some(match code {
            // units round 20 (fork C): were EEWorldOp's (the goals' set, the targets' ignore list, the reach, the
            // last attacker's count, the hit: their Rust bodies)
            EE_COMBAT_W_AG_SET_GOAL => {
                let goal = ctx.borrow().attacked_goal;
                crate::units::goals::ee_units_unit_set_goal(object, goal, true, 0);
                0
            }
            EE_COMBAT_W_HELP_SET_GOAL => {
                let goal = ctx.borrow().help_goal;
                crate::units::goals::ee_units_unit_set_goal(object, goal, true, 0);
                0
            }
            EE_COMBAT_W_IS_IGNORED => u64::from(crate::units::cu_small::is_target_ignored(
                &mut crate::units::cu_body::game::Game::default(),
                object,
                other,
                true,
            )),
            EE_COMBAT_W_OTHER_CONTINENT => u64::from(crate::units::cu_world::is_on_other_continent_than(
                &mut crate::units::cu_body::game::Game::default(),
                object,
                other as u64,
            )),
            EE_COMBAT_W_DEREFERENCE_LAST_ATTACKER => {
                let r = crate::combat::world_views::read_world(|w| {
                    let units = w.units();
                    units.get_by_handle(object).map_or(0, |u| units.handle_of_opt(u.complex.mLastAttacker))
                });
                crate::units::cu_fwd_view::unit_dereference(r);
                0
            }
            EE_COMBAT_W_LAUNCH_STORED_MISSILE => {
                crate::units::ucs_shots::launch_stored(
                    &mut crate::units::uc_body::game::Game::default(),
                    class as usize as u64,
                    object,
                );
                0
            }
            EE_COMBAT_W_RELOAD => {
                crate::units::cu_world::refresh_reload_timer(
                    &mut crate::units::cu_body::game::Game::default(),
                    object,
                    a[0] as i32 as i64,
                );
                0
            }
            EE_COMBAT_W_FIND_DROP => {
                let pt = ctx.borrow().point;
                let mut arr = [pt.x, pt.y, pt.z];
                let r = ee_units_cgq_find_drop_location(object, 0, &mut arr);
                ctx.borrow_mut().point = ee_base::math::types::Ge3DPoint { x: arr[0], y: arr[1], z: arr[2] };
                r
            }
            EE_COMBAT_W_LINE_BLOCKED_AT => {
                let mut blocker: u64 = 0;
                let (mut x, mut y): (i32, i32) = (0, 0);
                let blocked =
                    crate::units::uu_line::game::ee_units_lf_line_blocked(object, other, &mut blocker, &mut x, &mut y)
                        != 0;
                a[0] = blocker as i64;
                a[1] = i64::from(x);
                a[2] = i64::from(y);
                u64::from(blocked)
            }
            EE_COMBAT_W_LAUNCH_SHOT | EE_COMBAT_W_LAUNCH_FROM_TURRET => {
                let pt = ctx.borrow().point;
                let location = [pt.x, pt.y, pt.z];
                if code == EE_COMBAT_W_LAUNCH_SHOT {
                    crate::units::uc_create::launch_shot(
                        &mut crate::units::uc_body::game::Game::default(),
                        class as usize as u64,
                        object,
                        other,
                        location,
                        0,
                    );
                } else {
                    crate::units::uc_create::launch_from_turret(
                        &mut crate::units::uc_body::game::Game::default(),
                        class as usize as u64,
                        object,
                        other,
                        location,
                    );
                }
                0
            }
            EE_COMBAT_W_ATTACK_REACHABLE => {
                let [mut x, mut y] = ctx.borrow().tile;
                let r = u64::from(cgq_is_attack_reachable(object, other, &mut x, &mut y));
                ctx.borrow_mut().tile = [x, y];
                r
            }
            crate::combat::leaves::EE_COMBAT_W_NEW_TARGET_NEAR_OLD => {
                crate::units::uu_body::find_new_target_near_old(
                    &mut crate::units::uu_body::game::host(),
                    object,
                    other,
                );
                0
            }
            EE_COMBAT_W_SEEN_BY_OWNER => u64::from(ee_units_cgq_is_seen_by(object, player_of(other), true)),
            _ => return None,
        })
    }
}

pub(super) fn take_hit(victim: u64, source: u64, amount: i32) {
    let owner = crate::units::cu_fwd_view::owner(source);
    let id = crate::combat::world_views::read_player(owner, |pl| pl.rts.mPlayerID as u32).unwrap_or(0);
    crate::units::eu_hit::game::ee_units_eu_take_hit(p(victim), p(source), i64::from(amount), id, 1);
}

/// `EEWorldOp`'s plain statements (`object`, `other` the handles, `args` the block).
pub(crate) fn world_plain(code: i32, object: u64, other: u64, args: &EeCombatWorldArgs) -> Option<u64> {
    {
        Some(match code {
            EE_COMBAT_W_HAS_LAST_ATTACKER => read_unit(object, |u| u64::from(u.complex.mLastAttacker.is_some()))?,
            EE_COMBAT_W_CLEAR_LAST_ATTACKER => {
                write_unit(object, |u| {
                    u.complex.mLastAttacker = None;
                })?;
                0
            }
            EE_COMBAT_W_RING_TILE_X | EE_COMBAT_W_RING_TILE_Y | EE_COMBAT_W_RING_TILE_SIZE => read_world(|w| {
                let o = || UnitView::from_world_handle(w, other);
                Some(match code {
                    EE_COMBAT_W_RING_TILE_X => o()?.tile_xy().0 as u64,
                    EE_COMBAT_W_RING_TILE_Y => o()?.tile_xy().1 as u64,
                    EE_COMBAT_W_RING_TILE_SIZE => o()?.class_in(w)?.tile_size() as u64,
                    _ => return None,
                })
            })?,
            EE_COMBAT_W_ACTION_CHANGED => {
                let class = read_world(|w| Some(UnitView::from_world_handle(w, object)?.class_in(w)?.handle()))?;
                crate::units::uck_kinds::game::action_changed(class, object);
                0
            }
            EE_COMBAT_W_START_ACTION => {
                crate::units::cu_body::start_action(
                    &mut crate::units::cu_body::game::Game::default(),
                    object,
                    args[0] as u32 as i32 as i64,
                );
                0
            }
            EE_COMBAT_W_IGNORE => {
                crate::units::cu_small::ignore_target(&mut crate::units::cu_body::game::Game::default(), object, other);
                0
            }
            _ => return None,
        })
    }
}

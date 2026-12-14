//! The class bodies' hosts' statements that were one call of a unit or class member whose inline body (ee/EEUnit.h)
//! is one call of a Rust entry point (the units' lane, round 13): the entry point is called here with the arguments
//! the member passed on, before the C++ host is asked; their cases left the hosts' switches. As the members: a
//! `long` truncated, an `unsigned long` zero-extended, a bool 0 or 1, the base records' addresses for the
//! record-taking entry points (`SetVelocity`, `GetNumGoalQueues`, `CanMoveOnTerrain`), the transformation's x and y
//! (its last column) for `SetTransformation`.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_view::{Ctx, Kind};
use std::os::raw::c_void;

use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_rest::*;


fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

fn long(v: i64) -> i64 {
    v as i32 as i64
}

/// The statement `op` of the host `kind` when it is such a call.
pub(crate) fn fwd_view(
    scratch: &mut super::uc_scratch_view::Scratch,
    kind: Kind,
    x: &Ctx<'_>,
    op: i32,
    b: i64,
    c: i64,
    f: &mut [f32; 4],
) -> Option<i64> {
    let (class, unit, a) = (x.class, x.unit, x.a);
    {
        let v = match (kind, op) {
            // the class host's (every kind's host passes them on)
            (_, EE_UNITS_UC_DROP_PATH) => {
                crate::units::waypoints::ee_units_waypoints_drop(unit);
                0
            }
            (_, EE_UNITS_UC_R_CAN_REACH) => i64::from(crate::units::cu_small::reach(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                a,
                false,
            )),
            (_, EE_UNITS_UC_R_FACES_POINT) => {
                i64::from(crate::units::ucn_noted::faces_point(scratch.capture, class, unit, f[0], f[1], b != 0))
            }

            (_, EE_UNITS_UC_SET_OWNER) => {
                crate::units::u12a_small::set_owner(&mut crate::units::cu_body::game::Game::default(), a, unit);
                0
            }
            (_, EE_UNITS_UC_SET_GOAL) => {
                crate::units::goals::ee_units_unit_set_goal(a, b as u64, false, 0);
                0
            }
            (_, EE_UNITS_UC_SET_GOAL_SELF) => {
                crate::units::goals::ee_units_unit_set_goal(unit, a, false, 0);
                0
            }
            (_, EE_UNITS_UC_SET_ANIMATION_FRAME) => {
                crate::units::cu_small::set_animation_frame(
                    &mut crate::units::cu_body::game::Game::default(),
                    unit,
                    b as u32 as i64,
                );
                0
            }
            (_, EE_UNITS_UC_RELEASE_SOUND) => {
                crate::units::cu_small::release_sound(&mut crate::units::cu_body::game::Game::default(), unit);
                0
            }
            (_, EE_UNITS_UC_SET_SOUND) => {
                crate::units::cu_small::set_sound(&mut crate::units::cu_body::game::Game::default(), unit, a);
                0
            }
            (_, EE_UNITS_UC_FIRE_SHOT) => {
                crate::units::ucn_noted::ee_units_ucn_fire_shot(class, unit);
                0
            }
            // the one-call statements of the class, ground, buildings and air hosts (units round 16, fork C)
            (_, EE_UNITS_UC_R_LANDING_POINT) => {
                let mut pt = [f[0], f[1], f[2]];
                crate::units::landing::ee_units_find_landing_point(unit, &mut pt);
                f[..3].copy_from_slice(&pt);
                0
            }
            // the one-call statements of round 17 (fork B): the members' Rust bodies, as the members called them
            (_, EE_UNITS_UC_R_HEIGHT_AT) => {
                f[0] = crate::units::ucn_noted::ee_units_ucn_height_at(class, unit, f[0], f[1], f[2]);
                0
            }
            _ => return None,
        };
        Some(v)
    }
}

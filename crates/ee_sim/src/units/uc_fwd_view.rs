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
use std::ptr::{null, null_mut};

use crate::units::cls_dispatch::*;
use crate::units::cls_status_host::*;
use crate::units::cu_more::*;
use crate::units::cu_small::*;
use crate::units::u12a_small::*;
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_class::EE_UNITS_UC_REGISTER_CLASS;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use crate::units::uc_rest::*;
use crate::units::ucg_ground::*;
use crate::units::ucg_sea::*;
use crate::units::uck_kinds::*;
use crate::units::ucp_people::*;
use crate::units::ucs_impact::*;
use crate::units::ucs_shots::*;
use crate::units::ucx_transports::*;

use crate::units::cu_more::game::ee_units_cu_more;
use crate::units::cu_small::game::ee_units_cu_small;
use crate::units::u12a_small::game::ee_units_cu_tiny;
use crate::units::uc_produce::game::ee_units_uc_produce;
use crate::units::uck_dispatch::game::run_dispatch;
use crate::units::uck_kinds::game::ee_units_uck_call;

fn p(h: u64) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(h as usize)
}

/// A statement's answer: 0 (the member returned nothing, or its answer was dropped).
fn done(_: i64) -> i64 {
    0
}

fn long(v: i64) -> i64 {
    v as i32 as i64
}

/// `SetTransformation(*m, true)` of the complex unit `unit`.
///
fn set_transformation(unit: u64, m: u64) -> i64 {
    crate::units::u12a_small::game::set_transformation_handle(unit, m, true);
    0
}

/// `player->mAirTraffic[kind - 1]` (None for no control).
fn player_atc(player: u64, kind: i64) -> Option<crate::ids::AtcId> {
    crate::units::uc_view::player_atc(player, kind)
}

fn carrier_aircraft(carrier: u64, player: i64) -> i64 {
    crate::units::uca_air::carrier_aircraft(&mut crate::units::uc_body::game::Game::default(), carrier, player as i32);
    0
}

/// `(int64_t)(uint32_t)x | (int64_t)((uint64_t)(uint32_t)y << 32)`: `CreateUnit`'s tile.
fn xy(x: i64, y: i64) -> i64 {
    (x as u32 as u64 | ((y as u32 as u64) << 32)) as i64
}

fn dispatch_create(row: usize, objs: [u64; 2], arg: i64, player: i64, foundation: bool) -> i64 {
    crate::units::uck_dispatch::game::call(row, [objs[0], 0, objs[1]], [arg, player * 2 + i64::from(foundation)], None)
}

/// `class->CreateUnit(tile, player, foundation, creator)` (`ee_units_uck_dispatch`: the member's one call).
pub(crate) fn create_unit(class: u64, creator: u64, tile: i64, player: i64, foundation: bool) -> i64 {
    dispatch_create(crate::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT, [class, creator], tile, player, foundation)
}

/// The new unit's `mComplexUnit` (`GetComplexUnit()`, the member read; 0 for no unit).
///
/// `unit->mComplexUnit` (0 when `unit` is 0 or not in the arena).
pub(crate) fn complex_of(unit: i64) -> i64 {
    crate::units::rec::complex_handle(unit as u64) as i64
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
    let (k, u, o, n) = (p(class), p(unit), p(a), null_mut::<c_void>());
    {
        let v = match (kind, op) {
            // the class host's (every kind's host passes them on)
            (_, EE_UNITS_UC_DROP_PATH) => {
                crate::units::waypoints::ee_units_waypoints_drop(unit);
                0
            }
            (_, EE_UNITS_UC_SET_ANIMATION) => {
                crate::units::cu_body::set_animation(
                    &mut crate::units::cu_body::game::Game::default(),
                    unit,
                    long(b),
                    -1,
                    false,
                );
                0
            }
            (_, EE_UNITS_UC_LOAD_CARGO) => {
                crate::units::cu_cargo::load_cargo(
                    &mut crate::units::cu_body::game::Game::default(),
                    unit,
                    a as u64,
                    true,
                    false,
                );
                0
            }
            (_, EE_UNITS_UC_R_SET_TRANSFORMATION) => set_transformation(unit, a),
            (_, EE_UNITS_UC_R_CAN_REACH) => i64::from(ee_units_cu_small(EE_UNITS_CU_S_DO_CAN_REACH_UNIT, u, o, 0) != 0),
            (_, EE_UNITS_UC_R_FACES_POINT) => {
                i64::from(crate::units::ucn_noted::faces_point(scratch.capture, class, unit, f[0], f[1], b != 0))
            }
            (_, EE_UNITS_UC_CLASS_FLIES_OVER) => {
                i64::from(run_dispatch(EE_UNITS_BODY_FLIES_OVER as usize, (a, 0), (0, 0, 0), None) != 0)
            }
            (_, EE_UNITS_UC_IS_LAND_BUILDING) => {
                i64::from(run_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING as usize, (a, 0), (0, 0, 0), None) != 0)
            }
            (_, EE_UNITS_UC_CLOAKABLE_CHAIN) => {
                crate::units::player_rest::game::ee_units_cloak_chain(a, 0, true);
                0
            }
            (_, EE_UNITS_UC_CLEAR_GOAL_QUEUE) => {
                crate::units::cu_misc::clear_goal_queue(&mut crate::units::cu_body::game::Game::default(), a, 0);
                0
            }
            (_, EE_UNITS_UC_PRODUCE_UNIT) => i64::from(ee_units_uc_produce(k, u, o, true)),
            (_, EE_UNITS_UC_PLAY_NO_EFFECT) => {
                crate::units::cu_misc::play_effect(&mut crate::units::cu_body::game::Game::default(), unit, 100000);
                0
            }
            (_, EE_UNITS_UC_UPDATE_ORBITALS) => {
                update_orbitals(&mut crate::units::uc_body::game::Game::default(), unit);
                0
            }
            (_, EE_UNITS_UC_UPDATE_CAMOUFLAGE_TIMER) => {
                ee_units_st_camouflage(class, unit);
                0
            }
            (_, EE_UNITS_UC_UPDATE_EFFECTS) => {
                done(ee_units_uck_call(EE_UNITS_UCK_DO_UPDATE_EFFECTS, k, u, 0, 0, 0, 0.0))
            }
            (_, EE_UNITS_UC_UPDATE_RESOURCES_ROTTING) | (Kind::Ground, EE_UNITS_UCG_RESOURCES_ROTTING) => {
                crate::units::ucp_people::game::resources_rotting(unit);
                0
            }
            (_, EE_UNITS_UC_SET_OWNER) => done(ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_OWNER, o, u, 0, 0, 0.0, 0.0, 0.0)),
            (_, EE_UNITS_UC_START_ACTION) => {
                crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), a, long(b));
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
            (_, EE_UNITS_UC_SIMPLE_UNIT_CREATED) => {
                done(run_dispatch(EE_UNITS_BODY_SIMPLE_UNIT_CREATED as usize, (class, 0), (a, 0, 0), None))
            }
            (_, EE_UNITS_UC_GROUND_LOCATION) => {
                let mut pt = [f[0], f[1], f[2]];
                let r =
                    done(run_dispatch(EE_UNITS_BODY_GROUND_LOCATION as usize, (class, 0), (0, 0, 0), Some(&mut pt)));
                f[..3].copy_from_slice(&pt);
                r
            }
            (_, EE_UNITS_UC_NUM_GOAL_QUEUES) => {
                i64::from(crate::units::cls_answers::num_goal_queues(x.cls()?.fields().get()))
            }
            (_, EE_UNITS_UC_UNIT_CREATED) => {
                done(run_dispatch(EE_UNITS_BODY_UNIT_CREATED as usize, (class, a), (0, 0, 0), None))
            }
            (_, EE_UNITS_UC_SET_HIT_POINTS_OF) => {
                crate::units::eu_body::game::set_hit_points(a, long(b));
                0
            }
            (_, EE_UNITS_UC_SET_HIT_POINTS_SELF) => {
                crate::units::eu_body::game::set_hit_points(unit, long(b));
                0
            }
            (_, EE_UNITS_UC_SET_FULL_HIT_POINTS) => {
                let max = x.u()?.stats()?.max_hit_points();
                crate::units::eu_body::game::set_hit_points(unit, max);
                0
            }
            (_, EE_UNITS_UC_MOVE_TO) => {
                crate::units::eu_body::game::move_to(a, (long(b), long(c)), true);
                0
            }
            (_, EE_UNITS_UC_SET_ANIMATION_OF) => {
                crate::units::cu_body::set_animation(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    long(b),
                    -1,
                    false,
                );
                0
            }
            (_, EE_UNITS_UC_START_ACTION_SELF) => {
                crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), unit, long(b));
                0
            }
            (_, EE_UNITS_UC_CLASS_ACTION_CHANGED) => {
                done(ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, k, u, 0, 0, 0, 0.0))
            }
            (_, EE_UNITS_UC_ACTION_CHANGED) => {
                let of = x.o()?.class()?.handle();
                done(ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, p(of), o, 0, 0, 0, 0.0))
            }
            (_, EE_UNITS_UC_ACTION_CHANGED_SELF) => {
                let of = x.u()?.class()?.handle();
                done(ee_units_uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, p(of), u, 0, 0, 0, 0.0))
            }
            (_, EE_UNITS_UC_SET_ANIMATION_FRAME) => {
                done(ee_units_cu_small(EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME, u, n, b as u32 as i64))
            }
            (_, EE_UNITS_UC_RELEASE_SOUND) => done(ee_units_cu_small(EE_UNITS_CU_S_DO_RELEASE_SOUND, u, n, 0)),
            (_, EE_UNITS_UC_SET_SOUND) => done(ee_units_cu_small(EE_UNITS_CU_S_DO_SET_SOUND, u, o, 0)),
            (_, EE_UNITS_UC_FIRE_SHOT) => {
                crate::units::ucn_noted::ee_units_ucn_fire_shot(class, unit);
                0
            }
            // the air classes'
            // Building and fortress creation both clear the built flag.
            // Only the later completion operation may trigger replanting.
            (Kind::People, EE_UNITS_UCP_CLEAR_GOALS) => {
                crate::units::cu_life::clear_goals(&mut crate::units::cu_body::game::Game::default(), unit, 0);
                0
            }
            (Kind::Transports, EE_UNITS_UCX_SET_BUILT) => {
                crate::units::cu_body::game::clear_built(unit);
                0
            }
            // the ground classes'
            (Kind::Ground, EE_UNITS_UCG_SET_TRANSFORMATION) => set_transformation(unit, a),
            (Kind::Ground, EE_UNITS_UCG_SET_LOCATION_OF) => {
                done(ee_units_cu_tiny(EE_UNITS_CU_T_DO_SET_LOCATION, o, null(), 1, 0, f[0], f[1], f[2]))
            }
            // the shots'
            (Kind::Shots, EE_UNITS_UCS_PLACE_ON_GROUND) => {
                ee_units_cu_more(EE_UNITS_CUM_DO_PLACE_ON_GROUND, unit, 0, 0, 0, f[0], f[1], f[2], None, None);
                0
            }
            (Kind::Shots, EE_UNITS_UCS_CAN_MOVE) => {
                let me = x.u()?;
                let terrain = me.tile()?.terrain_type();
                let stats = me.stats();
                let classf = x.cls()?;
                i64::from(
                    crate::units::cls_answers::ee_units_cls_can_move_on_terrain(
                        classf.fields().get(),
                        stats.map(|s| s.fields().get()),
                        terrain as i32,
                    ) != 0,
                )
            }
            (Kind::Shots, EE_UNITS_UCS_UNLOAD_NOW) => {
                crate::units::cu_cargo::unload_cargo_now(
                    &mut crate::units::cu_body::game::Game::default(),
                    unit,
                    a as u64,
                );
                0
            }
            (Kind::Shots, EE_UNITS_UCS_LAUNCH_SHOT) => {
                launch_shot(
                    &mut crate::units::uc_body::game::Game::default(),
                    class,
                    unit,
                    a,
                    [f[0], f[1], f[2]],
                    b as u64,
                );
                0
            }
            // the transports'
            (Kind::Transports, EE_UNITS_UCX_UNLOAD_AT_TILE) => {
                crate::units::cu_cargo::unload_cargo_at_tile(
                    &mut crate::units::cu_body::game::Game::default(),
                    unit,
                    long(b),
                    long(c),
                    a != 0,
                );
                0
            }
            (Kind::Transports, EE_UNITS_UCX_UNLOAD_NOW_OF) => {
                crate::units::cu_cargo::unload_cargo_now(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b as u64,
                );
                0
            }
            (Kind::Transports, EE_UNITS_UCX_SET_TRANSFORMATION) => set_transformation(unit, a),
            // the one-call statements of the class, ground, buildings and air hosts (units round 16, fork C)
            (_, EE_UNITS_UC_REGISTER_CLASS) => {
                register_class(a);
                0
            }
            (_, EE_UNITS_UC_ATC_CARGO) => {
                let id = player_atc(x.u()?.player()?.handle(), b)?;
                crate::units::atc::with_atc(id, |atc| i64::from(atc.cargo(c as i32)))?
            }
            (_, EE_UNITS_UC_ATC_FREE_WEIGHT) => {
                crate::units::atc::host_free_cargo_weight(player_atc(x.u()?.player()?.handle(), b)?, u) as i64
            }
            (_, EE_UNITS_UC_CARRIER_AIRCRAFT) => carrier_aircraft(a, -1),
            (_, EE_UNITS_UCG_CARRIER_AIRCRAFT) => carrier_aircraft(a, i64::from(x.u()?.player()?.id())),
            (_, EE_UNITS_UC_R_LANDING_POINT) => {
                let mut pt = [f[0], f[1], f[2]];
                crate::units::landing::ee_units_find_landing_point(unit, &mut pt);
                f[..3].copy_from_slice(&pt);
                0
            }
            // the one-call statements of round 17 (fork B): the members' Rust bodies, as the members called them
            (_, EE_UNITS_UC_HEAL_IN_RANGE) => {
                let target = crate::combat::goal_heal::ee_combat_heal_target(a);
                i64::from(crate::combat::cg_query::cgq_heal_in_range(unit, target))
            }
            (_, EE_UNITS_UC_R_HEIGHT_AT) | (_, EE_UNITS_UCX_HEIGHT_AT) => {
                f[0] = crate::units::ucn_noted::ee_units_ucn_height_at(class, unit, f[0], f[1], f[2]);
                0
            }
            (_, EE_UNITS_UC_CREATE_UNIT) => {
                let player = i64::from(x.u()?.player()?.id());
                complex_of(create_unit(a, 0, xy(long(b), long(c)), player, false))
            }
            (_, EE_UNITS_UC_CREATE_UNIT_FOR) => create_unit(a, 0, b, long(c), false),
            (_, EE_UNITS_UC_CREATE_UNIT_BY) => create_unit(a, unit, b, long(c), false),
            (_, EE_UNITS_UCG_BASE_SIMPLE_CREATED) => {
                let max = x.o()?.stats()?.max_hit_points();
                crate::units::eu_body::game::set_hit_points(a, max);
                0
            }
            _ => return None,
        };
        Some(v)
    }
}

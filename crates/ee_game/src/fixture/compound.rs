//! The fixture's compound operations (game core round 9): what EETestFixture.cpp's host computed in a case of several
//! statements is done here over finer operations, one C++ statement each ([`EeFixtureOp`]'s second half). The callers
//! keep their operations: [`super::host::Call::run`] answers a compound one here, with the same result, outputs and
//! sink the C++ case gave.
//!
//! Only harness sessions (the tour, gates.sh's games) run the fixture.

use ee_base::plat_core::sim::{set_sim_seed, SIM_PORT_OFFSET};

use super::host::{Call, EeFixtureCall, EeFixtureOp as Op, EeFixtureSink};
use crate::gamecpp as gc;
use ee_base::plat_core::time::{milliseconds, time_factor};

/// A fine operation on handle `h`.
fn on(op: Op, h: u64) -> Call {
    Call::new(op).h(h)
}

/// A fine operation's result.
fn go(fixture_owner: &crate::sim_world::WorldCell, op: Op, h: u64, i: &[i64], sim_world: &mut ee_sim::World) -> i64 {
    on(op, h).i(i).go(fixture_owner, sim_world)
}

/// A game message as local input (`gCommunications->ProcessLocalUserInput(message, kSlotNone)`; it takes the
/// message's reference).
fn send_local(message: usize) {
    crate::gamecpp::net::global().local_input(message, 255).ok();
}

/// A fine operation's float answer (its f0).
fn fl(fixture_owner: &crate::sim_world::WorldCell, op: Op, h: u64, i: &[i64], sim_world: &mut ee_sim::World) -> f32 {
    on(op, h).i(i).run(fixture_owner, sim_world).f(0)
}

/// The compound operations: Some(result) when `call` is one (its outputs written), None for a host operation.
pub(super) fn run(
    fixture_owner: &crate::sim_world::WorldCell,
    call: &mut EeFixtureCall,
    command: &str,
    ids: &[i32],
    sink: &mut EeFixtureSink,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    let i = call.i;
    let c = call;
    let result = match c.op {
        Op::SetSwitch => {
            if i[0] == 0 {
                set_sim_seed(Some(i[1] as u32));
            } else {
                SIM_PORT_OFFSET.set(i[1] as i32);
            }
            0
        }
        Op::Install => {
            if i[0] == 0 {
                // the game's debug output (PlatDebugOutput: the renderer's log, EE-AI lines, ...) to stderr
                ee_base::plat_core::sim::set_debug_handler(Some(debug_to_stderr));
                // the fault report (sim_driver fault.rs, EE-SIM's own)
                crate::sim_driver::fault::install("EE-AOC");
            } else {
                super::boxsel::LASSO_ON.store(true, std::sync::atomic::Ordering::SeqCst);
                crate::physics::install_message_hook(message_hook);
            }
            0
        }
        Op::Clock => {
            let (num, den) = time_factor();
            c.i[0] = num as i64;
            c.i[1] = den as i64;
            c.i[2] = milliseconds() as i64;
            0
        }
        Op::MouseSet | Op::MouseFix => {
            if go(fixture_owner, Op::FxMousePresent, 0, &[], sim_world) == 0 {
                if c.op == Op::MouseSet {
                    0
                } else {
                    -1
                }
            } else {
                let (x, y) = (c.f[0], c.f[1]);
                let mut result = 1;
                go(fixture_owner, Op::FxMouseLock, 0, &[], sim_world);
                if c.op == Op::MouseSet
                    || fl(fixture_owner, Op::FxMouseX, 0, &[], sim_world) != x
                    || fl(fixture_owner, Op::FxMouseY, 0, &[], sim_world) != y
                {
                    gc::mouse_set_position_xy(x, y);
                } else {
                    result = 0;
                }
                c.f[0] = fl(fixture_owner, Op::FxMouseX, 0, &[], sim_world);
                c.f[1] = fl(fixture_owner, Op::FxMouseY, 0, &[], sim_world);
                go(fixture_owner, Op::FxMouseUnlock, 0, &[], sim_world);
                result
            }
        }
        Op::Modifiers => match go(fixture_owner, Op::FxModifierState, 0, &[], sim_world) {
            0 => 0,
            s if s == go(fixture_owner, Op::FxShiftModifier, 0, &[], sim_world) => 1,
            _ => 2,
        },
        Op::ViewRect => {
            for k in 0..4 {
                c.f[k] = fl(fixture_owner, Op::FxViewSide, 0, &[k as i64], sim_world);
            }
            0
        }
        Op::Post => {
            use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
            use ee_sim::message_ids::EEMessageID as M;
            let message = match i[0] {
                0 => {
                    let list = V::ids(crate::gamecpp::mrecord::Ids::Units(ids));
                    new_record(M::kMessageSelectTheseUnits as u8, &[list])
                }
                1 => new_record(M::kMessageKillUnit as u8, &[V::integer(0)]), // the first selected unit
                2 => new_record(
                    M::kMessagePathTo as u8,
                    &[
                        V::float(0.0),
                        V::float(c.f[0]),
                        V::float(c.f[1]),
                        V::integer(0),
                        V::integer(1),
                        V::integer(0),
                        V::integer(0),
                    ],
                ),
                _ => new_record(M::kMessageStopActiveGroup as u8, &[]),
            };
            // a UI action sends it as local input, as the UI's own buttons do (on the UI thread)
            crate::sim_driver::sed_run::post_call(send_local, message);
            0
        }
        Op::CenterCamera => {
            // posted outside the world's lock, as the mini map's click does
            let action = go(fixture_owner, Op::FxNewCenterCamera, 0, &[], sim_world) as u64;
            go(fixture_owner, Op::FxCenterCameraAt, action, &[i[0], i[1]], sim_world);
            crate::gamecpp::game_actions_cpp_host::release(action as usize, sim_world);
            0
        }
        Op::Physics => {
            let Some(physics) = fixture_owner.try_physics() else { return Some(0) };
            let worker = physics.worker();
            let status = gc::records::PhysicsStatus::of(sim_world);
            let ticks_per_second = worker.rts.mTicksPerSecond.get();
            c.i[..5].copy_from_slice(&[
                i64::from(status.game_ms),
                i64::from(status.ticks),
                i64::from(status.game_over),
                i64::from(status.average_ms),
                i64::from(ticks_per_second),
            ]);
            1
        }
        Op::Comms => {
            if go(fixture_owner, Op::FxCommsPresent, 0, &[], sim_world) == 0 {
                0
            } else {
                for k in 0..6 {
                    c.i[k] = go(fixture_owner, Op::FxCommsValue, 0, &[k as i64], sim_world);
                }
                1
            }
        }
        Op::Camera => {
            // The scroll check compares polls a second apart.
            if crate::sim_driver::sim_host::world_map_and_lock(sim_world).0 == 0 {
                0
            } else {
                let Some(cam) = fixture_owner.camera.snapshot() else { return Some(0) };
                let focus = cam.focus;
                c.f[0] = focus.x;
                c.f[1] = focus.y;
                c.f[2] = focus.z;
                c.f[3] = cam.end_focus.x;
                c.f[4] = cam.end_focus.y;
                c.f[5] = cam.zoom;
                c.i[0] = i64::from(cam.mode);
                c.i[1] = go(fixture_owner, Op::FxMapSize, 0, &[], sim_world);
                c.i[2] = i64::from(crate::gamecpp::camera_io::mesh_valid(
                    crate::gamecpp::map::map_in(sim_world),
                    c.f[0],
                    c.f[1],
                    false,
                    sim_world,
                ));
                c.i[3] = i64::from(crate::gamecpp::camera_io::mesh_valid(
                    crate::gamecpp::map::map_in(sim_world),
                    c.f[3],
                    c.f[4],
                    false,
                    sim_world,
                ));
                1
            }
        }
        Op::ActiveGroup => {
            let group = go(fixture_owner, Op::FxActiveGroup, 0, &[], sim_world) as u64;
            if group == 0 {
                0
            } else {
                for u in 0..go(fixture_owner, Op::FxGroupUnitCount, group, &[], sim_world) {
                    sink.ids.push(go(fixture_owner, Op::FxGroupUnit, group, &[u], sim_world));
                }
                1
            }
        }
        Op::Pick => {
            let unit = Call::new(Op::FxPickUnit).i(&[i[0]]).f(&[c.f[0], c.f[1]]).go(fixture_owner, sim_world) as u64;
            if unit != 0 {
                gc::unit_id(unit as usize, sim_world)
            } else {
                -1
            }
        }
        Op::PointTile => {
            let a = Call::new(Op::FxPointUnitOrTile).f(&[c.f[0], c.f[1]]).run(fixture_owner, sim_world);
            if a.result == 0
                || a.call.h2 == 0
                || go(fixture_owner, Op::FxTileSeenByLocal, a.call.h2, &[], sim_world) == 0
            {
                0
            } else {
                c.f[0] = a.f(2);
                c.f[1] = a.f(3);
                c.f[2] = a.f(4);
                1
            }
        }
        Op::NearestRoute => {
            // EEMPatrol(-1): the first unit's nearest town's route (EEUnitHost town point)
            let town = go(fixture_owner, Op::FxNearestTown, c.h, &[], sim_world) as u64;
            let route =
                if town != 0 { go(fixture_owner, Op::FxTownPatrolGroup, town, &[], sim_world) as u64 } else { 0 };
            let point = if route != 0 {
                use crate::gamecpp::records::{read_unit_in, UnitKey};
                read_unit_in(
                    UnitKey::Handle(c.h as usize),
                    |world, unit| {
                        let route = world.patrol_groups().get(ee_sim::ids::PatrolGroupId::from_raw(route)?)?;
                        let point = route.closest(world.units(), [unit.rts.mTileX, unit.rts.mTileY]);
                        Some(ee_sim::ids::UnitHandle::opt_u64(point))
                    },
                    sim_world,
                )
                .unwrap_or(0)
            } else {
                0
            };
            if point == 0 {
                -1
            } else {
                c.h2 = go(fixture_owner, Op::FxUnitPatrolGroup, point, &[], sim_world) as u64;
                gc::unit_id(point as usize, sim_world)
            }
        }
        Op::Goal => goal(fixture_owner, c, sim_world),
        Op::MessageValue => {
            // the game record's member i0 (an int32, a bool or a float: EEMRecord::Get, its size verified)
            use crate::gamecpp::mrecord::field;
            let m = c.h as usize;
            let index = i[0] as u32;
            match i[1] {
                0 => i64::from(i32::from_le_bytes(field(m, index))),
                1 => i64::from(field::<1>(m, index)[0] != 0),
                _ => {
                    c.f[0] = f32::from_le_bytes(field(m, index));
                    0
                }
            }
        }
        Op::BuildQueue => {
            for k in 0..go(fixture_owner, Op::FxBuildQueueSize, c.h, &[], sim_world) {
                sink.ids.push(go(fixture_owner, Op::FxBuildQueueAt, c.h, &[k], sim_world));
            }
            0
        }
        Op::LobbyPost => super::lobby::post(command, i[0] as u64),
        Op::LobbySnapshot => super::lobby::snapshot(sink),
        // ---- the fine operations whose C++ was a forwarder to Rust or a read of a Rust record (was the C++ host's)
        Op::FxMousePresent => i64::from(crate::rts::mouse::present()),
        Op::FxCommsPresent => i64::from(gc::net::present()),
        Op::FxUnitPatrolGroup => {
            crate::gamecpp::records::with_unit(c.h as usize, |rec| rec.complex.mPatrolGroup, sim_world)
                .map_or(0, ee_sim::ids::PatrolGroupId::to_raw) as i64
        }
        Op::FxTownPatrolGroup => sim_world
            .towns()
            .get(c.h)
            .and_then(|obj| obj.town.mPatrolGroup)
            .map_or(0, ee_sim::ids::PatrolGroupId::to_raw) as i64,
        Op::FxCommsValue => {
            use ee_net::net::ffi_comms::EeNetCommsField as N;
            use ee_net::net::ffi_server::EeNetSvGet as S;
            let net = gc::net::global();
            match i[0] {
                0 => i64::from(net.get(N::CtsProcessed)),
                1 => i64::from(net.get(N::LastTickReceived) as i32),
                2 => i64::from(net.get(N::IsGamePaused) != 0),
                3 => i64::from(net.get(N::IsMultiplayerSession) != 0),
                // the local server's physics tick (the PT its latest communications tick lets the physics run
                // to) and its PTs a communications tick; -1 without a local server (a client)
                4 if net.is_server() => i64::from(net.sv_get(S::CurrentPhysicsTick)),
                _ if net.is_server() => i64::from(net.sv_get(S::PTsPerCt)),
                _ => -1,
            }
        }
        _ => return None,
    };
    Some(result)
}

/// The goal kinds the fixture classes (`kGoalGather`, `kGoalLocation`, `kGoalAttackUnit`, `kGoalAttackGround`,
/// `kGoalPatrol`, `kGoalBuildRepair`, `kGoalExplore`; EETestFixture.cpp static_asserts them), in class order 0..6.
pub const FIXTURE_GOAL_KINDS: [i64; 7] = [6, 1, 2, 3, 9, 4, 10];

/// [`Op::Goal`]: goal h's kind; i0 its class, i1 its target's id, h2 its target or patrol group, (f0, f1) its point.
fn goal(fixture_owner: &crate::sim_world::WorldCell, c: &mut EeFixtureCall, sim_world: &mut ee_sim::World) -> i64 {
    let kind = go(fixture_owner, Op::FxGoalKind, c.h, &[], sim_world);
    let class = FIXTURE_GOAL_KINDS.iter().position(|&k| k == kind).map_or(7, |p| p as i64);
    c.i[0] = class;
    let mut target = 0u64;
    match class {
        0 => target = go(fixture_owner, Op::FxGoalGatherResource, c.h, &[], sim_world) as u64,
        1 | 3 => {
            let point = if class == 3 { Op::FxGoalGroundAt } else { Op::FxGoalLocationAt };
            c.f[0] = fl(fixture_owner, point, c.h, &[0], sim_world);
            c.f[1] = fl(fixture_owner, point, c.h, &[1], sim_world);
        }
        2 => target = go(fixture_owner, Op::FxGoalAttackTarget, c.h, &[], sim_world) as u64,
        4 => {
            target = go(fixture_owner, Op::FxGoalPatrolTarget, c.h, &[], sim_world) as u64;
            c.i[2] = go(fixture_owner, Op::FxGoalPatrolGroup, c.h, &[], sim_world);
        }
        _ => {}
    }
    c.i[1] = if target != 0 { gc::unit_id(target as usize, sim_world) } else { -1 };
    c.h2 = target;
    kind
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_goal_classes_are_the_cases_order() {
        // gather 0, location 1, attack 2, ground 3, patrol 4, build 5, explore 6, other 7
        assert_eq!(FIXTURE_GOAL_KINDS.iter().position(|&k| k == 9), Some(4));
        let mut sorted = FIXTURE_GOAL_KINDS.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 7);
    }
}

/// The debug line the debugger harness read (no debugger runs under the fixture driver): "debugstring <text>", with a
/// new line unless the text ends in one (was EETestFixture.cpp's DebugToStderr).
pub fn debug_line(text: &[u8]) -> Vec<u8> {
    let mut line = b"debugstring ".to_vec();
    line.extend_from_slice(text);
    if text.last() != Some(&10) {
        line.push(10); // a new line
    }
    line
}

/// set_debug_handler's handler: the line on the C library's stderr, flushed.
fn debug_to_stderr(text: &std::ffi::CStr) {
    crate::sim_driver::stdio::write(2, &debug_line(text.to_bytes()), true);
}

/// gEEMessageExecutedTestHook (EEPhysics::DrainInput, the world's write lock held): an input message before (phase
/// 0) and after (1) it executes, and whether the local player sent it (was EETestFixture.cpp's MessageHook).
///
/// # Safety
/// `message` is the executing message.
fn message_hook(
    fixture_owner: &crate::sim_world::WorldCell,
    message: usize,
    phase: i32,
    sim_world: &mut ee_sim::World,
) {
    let m = message as u64;
    let kind = go(fixture_owner, Op::FxMessageType, m, &[], sim_world) as u64;
    let local = go(fixture_owner, Op::FxMessageLocal, m, &[], sim_world) != 0;
    super::orders::message(fixture_owner, m, kind, local, phase, sim_world);
}

#[cfg(test)]
mod debug_line_tests {
    #[test]
    fn a_new_line_unless_the_text_ends_in_one() {
        assert_eq!(super::debug_line(b"GX up"), b"debugstring GX up\x0a");
        assert_eq!(super::debug_line(b"x\x0a"), b"debugstring x\x0a");
        assert_eq!(super::debug_line(b""), b"debugstring \x0a");
    }
}

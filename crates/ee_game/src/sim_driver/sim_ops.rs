//! TEST ONLY: game operations for EE-SIM. Screen actions go through the models
//! in [`super::sim_host`]. The remaining operations access simulation records.

use crate::gamecpp as gc;
use ee_base::math::types::GeTransformation;
use std::ffi::c_void;

/// The host operations (`p` the object, `a` and `f` the integer and float arguments, `s` a text). A pointer is
/// answered as an integer.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeSimDriverSim {
    // the physics and the world
    NumPlayers = 20,
    PlayerSetStance,

    PlayerAddPendingUnits,
    SendToAllAndWait,
    DerefMessage,
    // the platform switches
    SetScenarioDialogs,
    // the units
    UnitIsBuilding,
    UnitType,
    ComplexOnMap,
    ComplexAttack,
    ComplexIsPriest,
    ComplexPosition = Self::ComplexIsPriest as u32 + 2,
    ComplexSetGoal,
    NewAttackUnit = Self::ComplexSetGoal as u32 + 2,
    NewAttackGround,
    // the unit classes
    ClassCreateUnit = Self::NewAttackGround as u32 + 4,
    ClassLaunchProjectile,
    ClassStep,
    ClassWaterImpact,
    ClassGroundImpact,
    // the capture and its sweeps
    DialogShowing = Self::ClassGroundImpact as u32 + 4,
    ShowDialogMessage,
    // the state dump (dump.rs)
    DmWorldFirstUnit = Self::ShowDialogMessage as u32 + 9,
    DmUnitChecksum,
    DmComplexChecksum,

    DmUnitPlayerId = 66,
    DmCxCommand,
    DmCxWpCount,
    DmCxFrame,
    DmCxQueues,
    DmCxQueueSize,
    DmCxGoal,
    DmGoalOos,
    DmCxAeCount = 78,
    DmCxAffectingCount,
    DmCxAffectingUnitId,
    DmCxLocX = Self::DmCxAffectingUnitId as u32 + 10,
    DmCxLocY,
    DmCxLocZ,
    DmCxWpX,
    DmCxWpY,
    DmCxWpZ,
    DmCxWpDistance,
    DmCxWpStart,
    DmCxAeX,
    DmCxAeY,
}

use EeSimDriverSim as O;

fn call(op: O, p: usize, a: &[i64], f: &[f32], _s: Option<&str>) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    direct(op, p, &ai, &fi).unwrap_or(0)
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp).
fn direct(op: O, p: usize, a: &[i64; 6], f: &[f32; 4]) -> Option<i64> {
    use gc::records as rec;
    let cpp = p as *mut c_void;
    let r = match op {
        // the world, the network, the scenario
        O::NumPlayers => crate::gamecpp::records::world_rts().mNumPlayers as i64,
        O::SendToAllAndWait => {
            if let Some(s) = gc::net::global().server {
                s.send_to_all_and_wait(cpp as usize, 15000, 12).ok();
            }
            0
        }
        O::DerefMessage => {
            crate::lle::nemsg::release(p);
            0
        }
        O::ShowDialogMessage => {
            crate::sim_world::WorldScope::with_current(|scope| {
                crate::physics::show_dialog(
                    scope.owner.expect("live scenario owner"),
                    scope.view().expect("live scenario world"),
                )
            });
            0
        }
        // the units and their classes (the records; the class bodies' dispatch)
        O::UnitIsBuilding => {
            // EEUnitClass::IsBuilding: the class body table's row by category (ee/EEUnitKind.h EEClassBody)
            let category = crate::gamecpp::records::with_class(rec::unit_class(p), |rec| rec.fields.mCategory);
            i64::from(ee_sim::units::cls_dispatch::is_building(category as usize))
        }
        O::UnitType => {
            crate::gamecpp::records::with_class(rec::unit_class(p), |rec| rec.fields.mUnitType) as i32 as i64
        }
        O::ComplexOnMap => i64::from(crate::gamecpp::records::with_unit(p, |rec| rec.rts.mTileNode.is_some())),
        O::ComplexIsPriest => i64::from(ee_sim::units::uc_is::is_priest(rec::unit_class(p) as u64)),
        O::ComplexPosition => crate::gamecpp::gameops_direct::un_position(p, &[a[0]], &[]),
        O::ComplexSetGoal => {
            ee_sim::units::goals::unit_set_goal_in(
                crate::sim_world::cell(),
                p as u64,
                ee_sim::units::goals::QueueEntry { goal: a[0] as u64, index: 0 },
                false,
            );
            0
        }
        O::NewAttackUnit => {
            crate::gamecpp::gameops_direct::new_attack_unit(crate::sim_world::cell(), p, &[a[0], 0, 0], &[])
        }
        O::NewAttackGround => {
            crate::gamecpp::gameops_direct::new_attack_ground(crate::sim_world::cell(), 0, &[f.as_ptr() as i64, 0], &[])
        }
        O::ClassCreateUnit => ee_sim::units::uck_dispatch::game::create_unit(
            crate::sim_world::cell(),
            p as u64,
            a[3] as u64,
            [a[0] as i32, a[1] as i32],
            a[2] as i32,
            false,
        ),
        O::ClassLaunchProjectile => {
            ee_sim::units::uck_dispatch::game::launch_projectile(
                crate::sim_world::cell(),
                p as u64,
                a[0] as u64,
                [f[0], f[1], f[2]],
            );
            0
        }
        O::ClassWaterImpact | O::ClassGroundImpact => i64::from(ee_sim::units::uck_dispatch::game::check_impact(
            crate::sim_world::cell(),
            p as u64,
            a[0] as u64,
            op == O::ClassWaterImpact,
        )),
        // the state dump's (dump.rs)
        O::DmUnitChecksum => {
            let c = gc::complex_cast(p);
            if c == 0 {
                0
            } else {
                i64::from(ee_sim::units::cu_life::get_checksum(
                    &mut ee_sim::units::cu_body::game::Game::for_owner(crate::sim_world::cell()),
                    c as u64,
                    a[0] as u32,
                ) as i32 as u32)
            }
        }
        O::DmComplexChecksum => i64::from(ee_sim::units::cu_life::get_checksum(
            &mut ee_sim::units::cu_body::game::Game::for_owner(crate::sim_world::cell()),
            cpp as u64,
            a[0] as u32,
        ) as i32 as u32),
        O::DmUnitPlayerId => {
            let pl = rec::unit_player(p);
            if pl == 0 {
                -1
            } else {
                crate::gamecpp::records::player_rts(pl).mPlayerID as i64
            }
        }
        O::DmWorldFirstUnit => crate::sim_world::installed_cell()
            .and_then(|owner| rec::read_unit_in(owner, rec::UnitKey::FirstPlaced, |_, u| Some(u.as_handle() as i64)))
            .unwrap_or_default(),
        O::DmGoalOos => {
            let r = ee_sim::units::goal_obj::invoke_in(
                crate::sim_world::cell(),
                p as u64,
                ee_sim::units::rust_goal::GoalAction::Checksum,
                (0, 0),
            );
            i64::from(r as i32 as u32)
        }
        _ => return crate::test_fixture::sim_direct(op, p, a, f),
    };
    Some(r)
}

/// `u != NULL ? u->GetUnitID() : 0` (the record's id).
pub(super) fn unit_id(u: usize) -> i64 {
    if u == 0 {
        0
    } else {
        crate::gamecpp::records::with_unit(u, |rec| rec.rts.mUnitID) as i64
    }
}

/// The complex unit's physical model's location (`mPhysicalModel.GetLocation()`, copied).
pub fn location(cx: usize) -> GeTransformation {
    gc::records::with_unit_in(crate::sim_world::cell(), cx, |unit| unit.physical_model.location)
}

/// The float operations answered here (as [`direct`]).
fn direct_float(op: O, p: usize, a: &[i64; 6]) -> Option<f64> {
    Some(match op {
        O::ComplexAttack => f64::from(crate::gamecpp::records::with_upgrade(
            ee_sim::ids::StatsHandle::opt_raw(crate::gamecpp::records::with_unit(p, |rec| rec.unit.mStats)),
            |rec| rec.fields.mAttack,
        )),
        O::DmCxLocX => f64::from(location(p).m[0][3]),
        O::DmCxLocY => f64::from(location(p).m[1][3]),
        O::DmCxLocZ => f64::from(location(p).m[2][3]),
        _ => return crate::test_fixture::sim_direct_float(op, p, a),
    })
}

/// An operation with integer arguments.
pub fn h(op: O, p: usize, a: &[i64]) -> i64 {
    call(op, p, a, &[], None)
}

/// An operation with integer and float arguments.
pub fn hf(op: O, p: usize, a: &[i64], f: &[f32]) -> i64 {
    call(op, p, a, f, None)
}

/// An operation with a text.
pub fn hs(op: O, p: usize, s: &str) -> i64 {
    call(op, p, &[], &[], Some(s))
}

/// A float (a C++ float, widened).
pub fn hd(op: O, p: usize, a: &[i64], f: &[f32]) -> f32 {
    let _ = f;
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    direct_float(op, p, &ai).unwrap_or(0.0) as f32
}

/// A double (a C++ float or double, as the C++ widened it).
pub fn hdd(op: O, p: usize, a: &[i64]) -> f64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    direct_float(op, p, &ai).unwrap_or(0.0)
}

pub use crate::frame::FrameGuard as UiLock;

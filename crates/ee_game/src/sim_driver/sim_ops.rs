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

    SendToAllAndWait = Self::NumPlayers as u32 + 3,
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
    ClassWaterImpact = Self::ClassLaunchProjectile as u32 + 2,
    ClassGroundImpact,
    // the state dump (dump.rs)
    DmWorldFirstUnit = Self::ClassGroundImpact as u32 + 14,

    DmUnitPlayerId = 66,
    DmCxCommand,
    DmCxWpCount,
    DmCxFrame,
    DmCxQueues,
    DmCxQueueSize,
    DmCxGoal,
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

fn call(op: O, p: usize, a: &[i64], f: &[f32], _s: Option<&str>, sim_world: &mut ee_sim::World) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    direct(op, p, &ai, &fi, sim_world).unwrap_or(0)
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp).
fn direct(op: O, p: usize, a: &[i64; 6], f: &[f32; 4], sim_world: &mut ee_sim::World) -> Option<i64> {
    use gc::records as rec;
    let cpp = p as *mut c_void;
    let r = match op {
        // the world, the network, the scenario
        O::NumPlayers => crate::gamecpp::records::world_rts(&sim_world.shared).mNumPlayers as i64,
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
        // the units and their classes (the records; the class bodies' dispatch)
        O::UnitIsBuilding => {
            // EEUnitClass::IsBuilding: the class body table's row by category (ee/EEUnitKind.h EEClassBody)
            let category = crate::gamecpp::records::with_class(
                rec::unit_class(p, sim_world),
                |rec| rec.fields.mCategory,
                sim_world,
            );
            i64::from(ee_sim::units::cls_dispatch::is_building(category as usize))
        }
        O::UnitType => {
            crate::gamecpp::records::with_class(rec::unit_class(p, sim_world), |rec| rec.fields.mUnitType, sim_world)
                as i32 as i64
        }
        O::ComplexOnMap => {
            i64::from(crate::gamecpp::records::with_unit(p, |rec| rec.rts.mTileNode.is_some(), sim_world))
        }
        O::ComplexIsPriest => i64::from(ee_sim::units::uc_is::is_priest(rec::unit_class(p, sim_world) as u64)),
        O::ComplexPosition => crate::gamecpp::gameops_direct::un_position(p, &[a[0]], &[], sim_world),
        // the state dump's (dump.rs)
        O::DmUnitPlayerId => {
            let pl = rec::unit_player(p, sim_world);
            if pl == 0 {
                -1
            } else {
                crate::gamecpp::records::player_rts(pl, sim_world).mPlayerID as i64
            }
        }
        O::DmWorldFirstUnit => {
            rec::read_unit_in(rec::UnitKey::FirstPlaced, |_, u| Some(u.as_handle() as i64), sim_world)
                .unwrap_or_default()
        }
        _ => return crate::test_fixture::sim_direct(op, p, a, f, sim_world),
    };
    Some(r)
}

/// The complex unit's physical model's location (`mPhysicalModel.GetLocation()`, copied).
pub fn location(cx: usize, sim_world: &ee_sim::World) -> GeTransformation {
    gc::records::with_unit_in(cx, |unit| unit.physical_model.location, sim_world)
}

/// The float operations answered here (as [`direct`]).
fn direct_float(op: O, p: usize, a: &[i64; 6], sim_world: &ee_sim::World) -> Option<f64> {
    Some(match op {
        O::ComplexAttack => f64::from(crate::gamecpp::records::with_upgrade(
            ee_sim::ids::StatsHandle::opt_raw(crate::gamecpp::records::with_unit(p, |rec| rec.unit.mStats, sim_world)),
            |rec| rec.fields.mAttack,
            sim_world,
        )),
        O::DmCxLocX => f64::from(location(p, sim_world).m[0][3]),
        O::DmCxLocY => f64::from(location(p, sim_world).m[1][3]),
        O::DmCxLocZ => f64::from(location(p, sim_world).m[2][3]),
        _ => return crate::test_fixture::sim_direct_float(op, p, a, sim_world),
    })
}

/// An operation with integer arguments.
pub fn h(op: O, p: usize, a: &[i64], sim_world: &mut ee_sim::World) -> i64 {
    call(op, p, a, &[], None, sim_world)
}

/// An operation with integer and float arguments.
pub fn hf(op: O, p: usize, a: &[i64], f: &[f32], sim_world: &mut ee_sim::World) -> i64 {
    call(op, p, a, f, None, sim_world)
}

/// An operation with a text.
pub fn hs(op: O, p: usize, s: &str, sim_world: &mut ee_sim::World) -> i64 {
    call(op, p, &[], &[], Some(s), sim_world)
}

/// A float (a C++ float, widened).
pub fn hd(op: O, p: usize, a: &[i64], f: &[f32], sim_world: &ee_sim::World) -> f32 {
    let _ = f;
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    direct_float(op, p, &ai, sim_world).unwrap_or(0.0) as f32
}

/// A double (a C++ float or double, as the C++ widened it).
pub fn hdd(op: O, p: usize, a: &[i64], sim_world: &ee_sim::World) -> f64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    direct_float(op, p, &ai, sim_world).unwrap_or(0.0)
}

pub use crate::frame::FrameGuard as UiLock;

//! TEST ONLY: what EE-SIM's driver ([`super::sim_host`]) asks of the game's objects beyond the host table: one
//! operation per C++ call or member. Those whose C++ forwarded to Rust or read a Rust record are answered here
//! ([`direct`]: the toolkit's Rust objects by their C++ pointers, the records, the Rust bodies); the rest are the
//! C++ host's (EETestFixture.cpp `ee_simcpp_sim`, `ee_simcpp_sim_text`, `ee_simcpp_sim_float`: a one-statement case
//! each; was EESim.cpp). The pattern of [`super::sed_host`].

use crate::gamecpp as gc;
use ee_base::math::types::GeTransformation;
use ee_ui::controlobj::EeUiControlCall;
use ee_ui::formobj::EeUiFormCall;
use ee_ui::obj::EeUiOp;
use std::ffi::{c_char, c_long, c_ulong, c_void, CStr, CString};

/// The host operations (`p` the object, `a` and `f` the integer and float arguments, `s` a text). A pointer is
/// answered as an integer.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeSimDriverSim {
    // the user interface
    EditorForm = 1,
    FormId,
    FormShellOf,
    ShellKindName,
    FormTypeName,
    FormControlCount,
    FormControl,
    ControlTriggerEvent,
    ControlFire,
    ComboOf,
    ComboList,
    ComboSelection,
    ComboSetSelection,
    ListLineCount,
    ListData,
    ListSelection,
    ListChangeSelection,
    ScreenEventOf,
    ScreenEventCode,
    // the physics and the world
    NumPlayers,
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
    ComplexSetLocation,
    ComplexPosition,
    ComplexSetGoal,
    SearchAlongList,
    NewAttackUnit,
    NewAttackGround,
    CanHeal,
    // the unit classes
    ClassCount,
    ClassAcceleration,
    ClassCreateUnit,
    ClassLaunchProjectile,
    ClassStep,
    ClassWaterImpact,
    ClassGroundImpact,
    // the capture and its sweeps
    PhysicsRandom,
    GroupCommandSweep,
    MiniMapSnapshot,
    DialogShowing,
    ShowDialogMessage,
    // the map's sight (the app sweep)
    MapAddSight,
    MapRemoveSight,
    MapFogSeen,
    // the state dump (dump.rs)
    DmPhysLastOos,
    DmPhysSetLastOos,
    DmPhysOos,
    DmPhysSeed,
    DmPhysInputs,
    DmWorldFirstUnit,
    DmUnitChecksum,
    DmComplexChecksum,
    DmActiveUnitId,
    DmTownHullCount,
    DmTownHullX,
    DmTownHullY,

    DmPathDump,
    DmUnitPlayerId,
    DmCxCommand,
    DmCxWpCount,
    DmCxFrame,
    DmCxQueues,
    DmCxQueueSize,
    DmCxGoal,
    DmGoalOos,
    DmGoalDump,
    DmCxContactHead,
    DmNodeNext,
    DmNodeUnitId,
    DmCxAeCount,
    DmCxAffectingCount,
    DmCxAffectingUnitId,
    DmCxSize,
    DmUnitSize,
    DmCalClass,
    DmCalOos,
    DmCalTileX,
    DmCalTileY,
    DmCalTargetUnitId,
    DmCalCasterId,
    DmMapRegions,
    DmCxLocX,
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

/// cbindgen:ignore
mod sys {
    use std::ffi::{c_char, c_void};

    use super::EeSimDriverSim;

    extern "C" {
        // EETestFixture.cpp
        pub fn ee_simcpp_sim(op: EeSimDriverSim, p: usize, a: *const i64, f: *const f32, s: *const c_char) -> i64;
        pub fn ee_simcpp_sim_text(op: EeSimDriverSim, p: usize, a: i64) -> *const c_char;
        pub fn ee_simcpp_sim_float(op: EeSimDriverSim, p: usize, a: *const i64, f: *const f32) -> f64;
        // ee_sim units (exports of private modules)
        pub fn ee_units_sr_search_along_list(unit: u64, x: i32, y: i32, scale: f32) -> u64;
        pub fn ee_units_lf_can_heal(unit: u64, target: u64) -> u8;
        pub fn ee_units_uck_dispatch(
            row: usize,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut f32,
        ) -> i64;
        pub fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
    }
}

fn call(op: O, p: usize, a: &[i64], f: &[f32], s: Option<&str>) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    if let Some(r) = direct(op, p, &ai, &fi) {
        return r;
    }
    let text = s.map(|s| CString::new(s.replace('\0', "")).expect("no NUL"));
    // SAFETY: the host's operation over the C++ objects the caller holds (the locks the C++ took)
    unsafe {
        sys::ee_simcpp_sim(op, p, ai.as_ptr(), fi.as_ptr(), text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()))
    }
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp).
fn direct(op: O, p: usize, a: &[i64; 6], f: &[f32; 4]) -> Option<i64> {
    use ee_ui::direct as ui;
    use gc::records as rec;
    let cpp = p as *mut c_void;
    let null = std::ptr::null_mut::<c_void>();
    let r = match op {
        // the user interface: the toolkit's Rust objects by their C++ pointers (ee_ui direct.rs)
        O::FormId => ui::form_call(cpp, EeUiFormCall::FormId, 0, 0) as i64,
        O::FormControlCount => ui::form_call(cpp, EeUiFormCall::ControlCount, 0, 0) as i64,
        O::FormControl => ui::control(cpp, a[0] as c_ulong) as i64,
        O::ControlTriggerEvent => {
            ui::control_call(cpp, EeUiControlCall::TriggerEvent, a[0] as c_ulong as isize, 0) as i64
        }
        O::ControlFire => {
            ui::control_call(cpp, EeUiControlCall::FireTrigger, a[0] as c_ulong as isize, 0);
            0
        }
        O::ComboOf => (if ui::is(ui::Kind::Combo, cpp) { p } else { 0 }) as i64,
        O::ComboList => ui::combo_list(cpp) as i64,
        O::ComboSelection => {
            let c = ui::find(ui::Kind::Combo, cpp) as *const ee_ui::comboobj::EeUiCombo;
            // SAFETY: a live combo box; the caller's out number
            unsafe { ee_ui::comboobj::ee_ui_combo_current_selection(c, a[0] as *mut c_ulong) as i64 }
        }
        O::ComboSetSelection => {
            ui::combo_call(cpp, ee_ui::comboobj::EeUiComboCall::SetCurrentSelection, a[0] as c_ulong as isize, 0);
            0
        }
        O::ListLineCount => ui::list_op(cpp, EeUiOp::ListLineCount, 0, 0, 0).map_or(0, |r| r.0) as i64,
        O::ListSelection => {
            let l = ui::find(ui::Kind::List, cpp) as *const ee_ui::listobj::EeUiList;
            // SAFETY: a live list box; the caller's out number
            unsafe { ee_ui::listobj::ee_ui_list_current_selection(l, a[0] as *mut c_ulong) as i64 }
        }
        O::ListChangeSelection => {
            let (i, fire, scroll) = (a[0] as c_ulong as isize, (a[1] != 0) as isize, (a[2] != 0) as isize);
            ui::list_op(cpp, EeUiOp::ListChangeSelection, i, fire, scroll);
            0
        }
        // the world, the network, the scenario
        O::NumPlayers => rec::g_rts().mNumPlayers as i64,
        O::SendToAllAndWait => {
            ee_net::net::ffi_server::ee_net_sv_send_to_all_and_wait(gc::net::global().server, cpp, 15000, 12);
            0
        }
        O::DerefMessage => {
            crate::lle::nemsg::release(p);
            0
        }
        O::ShowDialogMessage => {
            let manager = rec::g_fields().mScenarioManager as *mut c_void;
            ee_sim::scenario::entry::ee_scenario_en_manager(
                manager,
                ee_sim::scenario::entry::EE_SCENARIO_MN_SHOW_DIALOG,
            );
            0
        }
        // the units and their classes (the records; the class bodies' dispatch)
        O::UnitIsBuilding => {
            // EEUnitClass::IsBuilding: the class body table's row by category (ee/EEUnitKind.h EEClassBody)
            let category = rec::uc(rec::un(p).mUnitClass as usize).mCategory;
            use ee_sim::units::cls_dispatch::{EE_UNITS_BODY_IS_BUILDING, EE_UNIT_CLASS_BODIES};
            i64::from(category < 256 && EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_IS_BUILDING][category as usize] == 1)
        }
        O::UnitType => rec::uc(rec::un(p).mUnitClass as usize).mUnitType as c_long as i64,
        O::ComplexOnMap => i64::from(!rec::rts(p).mTileNode.is_null()),
        O::ComplexIsPriest => i64::from(ee_sim::units::uc_is::ee_units_uc_is(
            rec::un(p).mUnitClass as u64,
            ee_sim::units::uc_is::EE_UNITS_UC_IS_PRIEST,
        )),
        O::ComplexPosition => crate::gamecpp::gameops_direct::un_position(p, &[a[0]], &[]),
        O::ComplexSetGoal => {
            ee_sim::units::goals::ee_units_unit_set_goal(p as u64, a[0] as u64, false, 0);
            0
        }
        O::SearchAlongList => {
            // SAFETY: the unit-list search over the live world (the C++ inline's call)
            unsafe { sys::ee_units_sr_search_along_list(p as u64, a[0] as i32, a[1] as i32, f[0]) };
            0
        }
        O::NewAttackUnit => crate::gamecpp::gameops_direct::new_attack_unit(p, &[a[0], 0, 0], &[]),
        O::NewAttackGround => crate::gamecpp::gameops_direct::new_attack_ground(0, &[f.as_ptr() as i64, 0], &[]),
        O::CanHeal => {
            // SAFETY: as SearchAlongList (EECanHeal's call)
            unsafe { sys::ee_units_lf_can_heal(p as u64, a[0] as u64) };
            0
        }
        O::ClassCount => crate::tech_tree::objects::class_count(),
        O::ClassCreateUnit => {
            let xy = i64::from(a[0] as u32) | (i64::from(a[1] as u32) << 32);
            let player = a[2] as c_ulong as c_long as i64;
            // SAFETY: the class body's dispatch (EEUnitClass::CreateUnit's)
            unsafe { sys::ee_units_uck_dispatch(UCK_CREATE_UNIT, cpp, null, a[3] as u64, xy, player * 2, null.cast()) }
        }
        O::ClassLaunchProjectile => {
            let at = [f[0], f[1], f[2]];
            let unit = a[0] as *mut c_void;
            // SAFETY: as ClassCreateUnit (LaunchProjectile's)
            unsafe {
                sys::ee_units_uck_dispatch(UCK_LAUNCH_PROJECTILE, cpp, unit, at.as_ptr() as u64, 0, 0, null.cast())
            };
            0
        }
        O::ClassWaterImpact | O::ClassGroundImpact => {
            let row = if op == O::ClassWaterImpact { UCK_WATER_IMPACT } else { UCK_GROUND_IMPACT };
            // SAFETY: as ClassCreateUnit (CheckWaterImpact's, CheckGroundImpact's)
            i64::from(unsafe { sys::ee_units_uck_dispatch(row, cpp, a[0] as *mut c_void, 0, 0, 0, null.cast()) } != 0)
        }
        // the map's sight (EEMap::AddSight, RemoveSight, FogSeen of the world's map)
        O::MapAddSight | O::MapRemoveSight => {
            let map = gc::map::world_map() as *mut c_void;
            gc::map_more::ee_gamecpp_mx_sight(map, cpp, f[0], f[1], f[2], a[0] != 0, op == O::MapAddSight);
            0
        }
        O::MapFogSeen => {
            gc::map::ee_gamecpp_map_sight_pass(
                gc::map::world_map() as *mut core::ffi::c_void,
                0,
                p as *mut core::ffi::c_void,
            );
            0
        }
        // the state dump's (dump.rs)
        O::DmPhysOos => {
            let physics = gc::globals::get!(gPhysics);
            crate::physics::ee_physics_out_of_synch_checksum(physics, false, a[0] as c_ulong) as i64
        }
        O::DmPhysSeed => crate::gamecpp::stats_capture::physics_seed() as i64,
        O::DmUnitChecksum => {
            // the virtual GetChecksum: EEComplexUnit's (its Rust body), 0 for a plain EEUnit
            let c = gc::h(gc::O::FxDynComplex, p, &[]) as usize;
            if c == 0 {
                0
            } else {
                // SAFETY: a live complex unit
                i64::from(
                    unsafe { sys::ee_units_cu_body(CU_DO_GET_CHECKSUM, c as *mut c_void, a[0], 0, 0) } as c_long as u32
                )
            }
        }
        // SAFETY: a live complex unit (EEComplexUnit::GetChecksum's body)
        O::DmComplexChecksum => {
            i64::from(unsafe { sys::ee_units_cu_body(CU_DO_GET_CHECKSUM, cpp, a[0], 0, 0) } as c_long as u32)
        }
        O::DmUnitPlayerId => {
            let pl = rec::rts(p).mPlayer as usize;
            if pl == 0 {
                -1
            } else {
                // SAFETY: the unit's live player
                unsafe { (*rec::pl_rts(pl)).mPlayerID as i64 }
            }
        }
        O::DmWorldFirstUnit => crate::gamecpp::app_direct::world_first_unit(rec::g_world()) as i64,
        O::DmPathDump => {
            // SAFETY: the game's path manager; the dump file the caller holds (gPathManager.DumpSim's call)
            unsafe {
                ee_sim::astar::pm::ee_path_manager_dump_file(ee_sim::astar::pm::global(), 0, a[0] as *mut c_void)
            };
            0
        }
        O::DmActiveUnitId => unit_id(crate::rts::units::ee_rts_unit_resolve(a[0] as u32) as usize),
        O::DmGoalOos => {
            let goal = p as *const ee_sim::units::goal_obj::EeUnitsGoalBase;
            // SAFETY: a live goal (EEUnitGoal::GetOutOfSynchChecksum's call)
            let r =
                unsafe { ee_sim::units::goal_obj::ee_units_goal_call(GOAL_CHECKSUM, goal, 0, 0, std::ptr::null_mut()) };
            i64::from(r as c_long as u32)
        }
        O::DmCalOos => i64::from(gc::calamity_objects::ee_gamecpp_calamity_checksum(cpp) as u32),
        O::DmCalTargetUnitId => unit_id(rec::cal_links(p).mTargetUnit as usize),
        O::DmCalCasterId => unit_id(rec::cal_links(p).mCasterUnit as usize),
        _ => return crate::test_fixture::sim_direct(op, p, a, f),
    };
    Some(r)
}

/// `u != NULL ? u->GetUnitID() : 0` (the record's id).
fn unit_id(u: usize) -> i64 {
    if u == 0 {
        0
    } else {
        gc::records::rts(u).mUnitID as i64
    }
}

/// The complex unit's physical model's location (`mPhysicalModel.GetLocation()`, copied).
pub fn location(cx: usize) -> GeTransformation {
    let mut t = GeTransformation::default();
    crate::gamecpp::gameops_direct::cx_location(cx, &[&mut t as *mut GeTransformation as i64], &[]);
    t
}

/// The float operations answered here (as [`direct`]).
fn direct_float(op: O, p: usize, a: &[i64; 6]) -> Option<f64> {
    use gc::records as rec;
    Some(match op {
        O::ComplexAttack => f64::from(rec::stats(rec::un(p).mStats as usize).mAttack),
        O::ClassAcceleration => f64::from(rec::uc(p).mAcceleration),
        O::DmCxLocX => f64::from(location(p).m[0][3]),
        O::DmCxLocY => f64::from(location(p).m[1][3]),
        O::DmCxLocZ => f64::from(location(p).m[2][3]),
        _ => return crate::test_fixture::sim_direct_float(op, p, a),
    })
}

/// The text operations answered here (as [`direct`]).
fn direct_text(op: O, p: usize, a: i64) -> Option<String> {
    match op {
        O::ListData => Some(
            ee_ui::direct::list_line(p as *mut c_void, a as c_ulong as isize)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default(),
        ),
        _ => crate::test_fixture::sim_direct_text(op, p),
    }
}

const UCK_GROUND_IMPACT: usize = ee_sim::units::cls_dispatch::EE_UNITS_BODY_CHECK_GROUND_IMPACT;
const UCK_WATER_IMPACT: usize = ee_sim::units::cls_dispatch::EE_UNITS_BODY_CHECK_WATER_IMPACT;
const UCK_CREATE_UNIT: usize = ee_sim::units::cls_dispatch::EE_UNITS_BODY_CREATE_UNIT;
const UCK_LAUNCH_PROJECTILE: usize = ee_sim::units::cls_dispatch::EE_UNITS_BODY_LAUNCH_PROJECTILE;
const GOAL_CHECKSUM: i32 = ee_sim::units::rust_goal::EE_UNITS_GOAL_CHECKSUM;
const CU_DO_GET_CHECKSUM: i32 = ee_sim::units::cu_life::EE_UNITS_CU_DO_GET_CHECKSUM;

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

/// A text the object holds (NULL: empty).
pub fn ht(op: O, p: usize, a: i64) -> String {
    if let Some(t) = direct_text(op, p, a) {
        return t;
    }
    // SAFETY: as call; the text is copied at once
    unsafe {
        let t = sys::ee_simcpp_sim_text(op, p, a);
        if t.is_null() {
            String::new()
        } else {
            CStr::from_ptr(t as *const c_char).to_string_lossy().into_owned()
        }
    }
}

/// A float (a C++ float, widened).
pub fn hd(op: O, p: usize, a: &[i64], f: &[f32]) -> f32 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    if let Some(r) = direct_float(op, p, &ai) {
        return r as f32;
    }
    // SAFETY: as call
    unsafe { sys::ee_simcpp_sim_float(op, p, ai.as_ptr(), fi.as_ptr()) as f32 }
}

/// A double (a C++ float or double, as the C++ widened it).
pub fn hdd(op: O, p: usize, a: &[i64]) -> f64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let fi = [0f32; 4];
    if let Some(r) = direct_float(op, p, &ai) {
        return r;
    }
    // SAFETY: as call
    unsafe { sys::ee_simcpp_sim_float(op, p, ai.as_ptr(), fi.as_ptr()) }
}

/// The user interface's copy lock held while it lives (`UILock`).
pub struct UiLock;

impl UiLock {
    pub fn hold() -> UiLock {
        gc::h(gc::O::UiLockForCopy, 0, &[]);
        UiLock
    }
}

impl Drop for UiLock {
    fn drop(&mut self) {
        gc::h(gc::O::UiUnlockForCopy, 0, &[]);
    }
}

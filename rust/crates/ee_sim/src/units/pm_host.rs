//! The physics models' host in the game. Game core round 27: the unit's, goals', class's and combat's calls are
//! answered here over ee_sim's own bodies and records (EEPhysics.cpp's `ee_units_pm_host_*` C++ is gone); the map's,
//! the terrain mesh's, the effects' and the carrier's tag points are ee_game's (`ee_units_pm_host_*` in ee_game
//! pm_host.rs: ee_sim reaches no render code). Absent from a test binary.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use ee_base::math::types::{Ge3DPlane, Ge3DPoint, GeOrientation, GeTransformation};

use crate::app::capture_record;
use crate::units::cls_dispatch::{EE_UNITS_BODY_FLIES_OVER, EE_UNITS_BODY_IS_LAND_BUILDING};
use crate::units::cu_body::game::ee_units_cu_body as cu_body;
use crate::units::cu_body::{EE_UNITS_CU_DO_SET_ANIMATION, EE_UNITS_CU_DO_START_ACTION};
use crate::units::cu_misc::EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE;
use crate::units::cu_more::game::ee_units_cu_more as cu_more;
use crate::units::cu_more::EE_UNITS_CUM_DO_PLACE_ON_GROUND;
use crate::units::cu_world::EE_UNITS_CU_DO_SET_BLOCKING_UNIT;
use crate::units::eu_hit::game::ee_units_eu_take_hit as take_hit;
use crate::units::pm::{EeUnitsPmClass, EeUnitsPmStats, EeUnitsPmTick, EeUnitsPmTile, EeUnitsPmUnit, PmHost};
use crate::units::pm_flight::{self, FlightHost};
use crate::units::pm_note;
use crate::units::u12a_small::game::ee_units_cu_tiny as cu_tiny;
use crate::units::u12a_small::EE_UNITS_CU_T_DO_SET_LOCATION_XY;
use crate::units::uck_dispatch::game::ee_units_uck_dispatch as uck_dispatch;
use crate::units::uck_kinds::game::ee_units_uck_call as uck_call;
use crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
use crate::units::unit_calls::game::ee_units_unit_call as unit_call;
use crate::units::unit_calls::EE_UNITS_VC_IS_PASSABLE_BY;
use crate::world::layout::layout;
use crate::world::view::PlayerView;
use crate::world::view::{UnitView, WorldRead};
use crate::world_field;

extern "C" {
    fn ee_units_pm_host_collision(flags: u8) -> u32;
    fn ee_units_pm_host_is_edge_tile(x: i32, y: i32) -> u8;
    pub(crate) fn ee_units_pm_host_ground_point(x: f32, y: f32, z: f32, out: *mut f32);
    fn ee_units_pm_host_terrain_tilt(m: *const f32, roll: u8) -> f32;
    fn ee_units_pm_host_carrier(which: i32, carrier: u64, index: i32, m: *mut f32, out: *mut f32) -> u64;
    fn ee_units_pm_host_edge_plane(which: i32) -> *const f32;
    pub(crate) fn ee_units_pm_host_mesh(which: i32, x: f32, y: f32) -> f32;
    fn ee_units_pm_host_effect(which: i32, obj: u64, point: *mut f32);
}

/// The goal asks ([`goal_ask`]): the attack goal's cast and target, the heal goal's cast and target, the gather goal's
/// resource, the build goal's target, the cast-calamity goal's cast and target location, the goal's location, whether
/// it has a location (a location or heal goal) and its yaw
const ASK_ATTACK_CAST: i32 = 0;
const ASK_ATTACK_TARGET: i32 = 1;
const ASK_HEAL_CAST: i32 = 2;
const ASK_HEAL_TARGET: i32 = 3;
const ASK_GATHER_RESOURCE: i32 = 4;
const ASK_BUILD_TARGET: i32 = 5;
const ASK_CAST_CALAMITY: i32 = 6;
const ASK_CALAMITY_LOCATION: i32 = 7;
const ASK_LOCATION: i32 = 8;
const ASK_HAS_LOCATION: i32 = 9;
const ASK_YAW: i32 = 10;
/// The goals' kinds (`kGoalGather`, `kGoalBuildRepair`)
const GOAL_GATHER: u8 = 6;
const GOAL_BUILD_REPAIR: u8 = 4;
/// `ee_units_pm_host_effect`'s: the class's splash at the point, its death effect, the impact decal, the land ripple
const EFFECT_SPLASH: i32 = 0;
const EFFECT_DEATH: i32 = 1;
const EFFECT_DECAL: i32 = 2;
const EFFECT_RIPPLE: i32 = 3;
/// `ee_units_pm_host_mesh`'s: the mesh's tile at the point's floors is valid; its height at the point
const MESH_VALID: i32 = 0;
const MESH_Z: i32 = 1;
/// a gate's `mCommand->mType` that leaves it open
const GATE_OPEN_COMMAND: u32 = 0x3a99;
/// `kUnitCategoryGate`
const CATEGORY_GATE: u64 = 0x19;

/// The pointer member at `base + offset` (0 for a null base).
fn pointer_at(base: u64, offset: u64) -> u64 {
    if base == 0 {
        return 0;
    }
    // SAFETY: a live object's pointer member (the physics' caller holds the world)
    unsafe { std::ptr::read_unaligned((base as usize + offset as usize) as *const usize) as u64 }
}

/// `EEUpdateUnitTile(&matrix, unit, &x, &y)` (the tile ignored; uu_body.rs)
fn update_tile(obj: u64, m: &[f32; 16]) {
    let mut m = *m;
    let mut tile: [std::ffi::c_long; 2] = [0; 2];
    let [x, y] = &mut tile;
    // SAFETY: the live unit, this side's matrix and tile
    unsafe {
        crate::units::uu_body::game::ee_units_ub_body(
            crate::units::uu_body::EE_UNITS_UB_DO_UPDATE_UNIT_TILE,
            m.as_mut_ptr() as usize as u64,
            obj,
            x as *mut std::ffi::c_long as usize as i64,
            y as *mut std::ffi::c_long as usize as i64,
            0,
        )
    };
}

/// An effect at the point (`EFFECT_*`).
fn effect(which: i32, obj: u64, p: Ge3DPoint) {
    let mut p = [p.x, p.y, p.z];
    unsafe { ee_units_pm_host_effect(which, obj, p.as_mut_ptr()) }
}

/// `ee_units_pm_host_carrier`'s: the carrier's tag point list (0: none), the list's count, its location scaled by its
/// stats, a tag point at its frame
const CARRIER_TAGS: i32 = 0;
const CARRIER_TAG_COUNT: i32 = 1;
const CARRIER_SCALE: i32 = 2;
const CARRIER_POINT: i32 = 3;

fn carrier_op(which: i32, of: u64, index: i32, m: Option<&mut [f32; 16]>, out: Option<&mut [f32; 3]>) -> u64 {
    let m = m.map_or(std::ptr::null_mut(), |m| m.as_mut_ptr());
    let out = out.map_or(std::ptr::null_mut(), |o| o.as_mut_ptr());
    unsafe { ee_units_pm_host_carrier(which, of, index, m, out) }
}

/// A goal's kind (`mKind`; the goal is live).
fn goal_kind_of(goal: u64) -> u8 {
    // SAFETY: a live goal's head record
    unsafe { crate::units::goal_obj::base(goal) }.kind
}

/// The goal ask `which` (`ASK_*`) of `goal` (the unit's `mGoalState`, or a cast an ask answered); a point ask's
/// point in `out`. The C++ was `EEAttackUnitCast`, `GetAttackTarget()`, `EEHealGoalCast`, `GetHealTarget()`,
/// `GetGatherResource()`, `GetBuildTarget()`, `EECastCalamityGoalCast`, `GetCalamityTargetLocation`,
/// `GetGoalLocation`, `EEGoalHasLocation`, the location's yaw.
fn goal_ask(which: i32, goal: u64, out: &mut [f32; 3]) -> u64 {
    use crate::unit_ids::EEUnitGoalKind as K;
    let cast = |kind: K| if goal != 0 && goal_kind_of(goal) == kind as u8 { goal } else { 0 };
    let g = goal as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
    let fields = |op: i32| {
        // SAFETY: a live goal; no answer block
        unsafe { crate::units::goal_obj::ee_units_goal_call(op, g, 0, 0, std::ptr::null_mut()) as u64 }
    };
    // SAFETY (the point asks): a live goal; `out` this side's point
    match which {
        ASK_ATTACK_CAST => cast(K::kGoalAttackUnit),
        ASK_ATTACK_TARGET => crate::combat::goal_attack::ee_combat_attack_of(goal).target,
        ASK_HEAL_CAST => cast(K::kGoalHealUnit),
        ASK_HEAL_TARGET => crate::combat::goal_heal::ee_combat_heal_target(goal),
        ASK_GATHER_RESOURCE => fields(crate::units::rust_goal::EE_UNITS_GOAL_GATHER_FIELDS),
        ASK_BUILD_TARGET => fields(crate::units::rust_goal::EE_UNITS_GOAL_BUILD_FIELDS),
        ASK_CAST_CALAMITY => cast(K::kGoalCastCalamity),
        ASK_CALAMITY_LOCATION => {
            let op = crate::units::rust_goal::EE_UNITS_GOAL_CALAMITY_TARGET_LOCATION;
            unsafe { crate::units::goal_calls::ee_units_goal_point(op, g, 0, out, false) };
            0
        }
        ASK_LOCATION => {
            let op = crate::units::rust_goal::EE_UNITS_GOAL_LOCATION;
            unsafe { crate::units::goal_calls::ee_units_goal_point(op, g, 0, out, true) };
            0
        }
        ASK_HAS_LOCATION => {
            let k = if goal != 0 { goal_kind_of(goal) } else { 0 };
            u64::from(goal != 0 && (k == K::kGoalLocation as u8 || k == K::kGoalHealUnit as u8))
        }
        _ => {
            out[0] = unsafe { crate::units::goal_calls::ee_units_goal_location_yaw_any(g) };
            0
        }
    }
}

fn goal(which: i32, goal: u64) -> u64 {
    goal_ask(which, goal, &mut [0.0; 3])
}

fn goal_point(which: i32, goal: u64) -> Ge3DPoint {
    let mut p = [0.0f32; 3];
    goal_ask(which, goal, &mut p);
    point(p)
}

/// A complex unit's statement through its C++ host (`EE_UNITS_CU_*`: cu_body.rs' game host).
fn cu_host(op: i32, obj: u64, a: u64) -> i64 {
    use crate::units::cu_body::CuHost;
    crate::units::cu_body::game::Game.cu(op, obj, a, 0, 0, &mut [0.0; 4])
}

/// The unit's `GetModel()->GetNumParts()` (the update host's turret test reads it too: uai_fwd_view.rs).
pub(crate) fn model_parts(obj: u64) -> i32 {
    cu_host(crate::units::cu_life::EE_UNITS_CU_UNIT_MODEL_PARTS, obj, obj) as i32
}

/// The unit's `GetModel()` (an `EEGraphicObject*`: its stats' model, a foundation's player graphic).
fn model_of(obj: u64) -> u64 {
    cu_host(crate::units::cu_body::EE_UNITS_CU_MODEL, obj, 0) as u64
}

/// `SetTransformation(transformation, true)` (`m` a `GETransformation`'s sixteen floats: x, y its last column's).
fn set_transformation_at(obj: u64, m: *const f32) {
    // SAFETY: the live complex unit; `m` sixteen floats that live for the call
    unsafe {
        let (x, y) = (*m.add(3), *m.add(7));
        let op = crate::units::u12a_small::EE_UNITS_CU_T_DO_SET_TRANSFORMATION;
        cu_tiny(op, vp(obj), m.cast(), 1, 0, x, y, 0.0)
    };
}

/// `HasSwimAnimation()`: the unit can move on terrain kind 1 and its model has more than one frame of animation 2.
pub fn has_swim_animation(obj: u64) -> bool {
    if !Game.can_move_on_terrain(obj, 1) {
        return false;
    }
    let model = model_of(obj);
    // SAFETY: the unit's live model's record
    unsafe { (*crate::units::rec::graphic(model)).mFrameCounts[2] > 1 }
}

/// `kTerrainDeepWater`
const TERRAIN_DEEP_WATER: i64 = 1;

/// `IsSwimming()`: it has a swim animation, stands on deep water and cruises above the ground.
pub fn is_swimming(obj: u64) -> bool {
    if !has_swim_animation(obj) {
        return false;
    }
    let (deep, cruise, at) = with_unit(obj, |u| {
        let deep = u.tile().is_some_and(|t| t.terrain_type() == TERRAIN_DEEP_WATER);
        let cruise: f32 = u.class().map_or(0.0, |c| world_field!(c.fields(), mCruiseAltitude));
        (deep, cruise, u.location())
    });
    // SAFETY: ee_game's mesh read
    deep && cruise > unsafe { ee_units_pm_host_mesh(MESH_Z, at[0], at[1]) }
}

/// `IsSwimming()` for the hosts that still ask the C++ (EE_UNITS_CU_IS_SWIMMING, the action's swimming read).
///
/// # Safety
/// `unit` is a live complex unit, on the simulation thread.
#[no_mangle]
pub unsafe extern "C" fn ee_units_pm_is_swimming(unit: *mut std::ffi::c_void) -> bool {
    is_swimming(unit as usize as u64)
}

/// `HasSwimAnimation()` for the hosts that still ask the C++.
///
/// # Safety
/// As [`ee_units_pm_is_swimming`].
#[no_mangle]
pub unsafe extern "C" fn ee_units_pm_has_swim_animation(unit: *mut std::ffi::c_void) -> bool {
    has_swim_animation(unit as usize as u64)
}

/// The unit's `mGoalState` (0: none).
fn goal_state(obj: u64) -> u64 {
    with_unit(obj, |u| u.goal_handle())
}

/// The class's effects (`GetEffects()` indexes): the death, splash and shell hole effects
const CLASS_EFFECT_DEATH: usize = 1;
const CLASS_EFFECT_SPLASH: usize = 8;
const CLASS_EFFECT_SHELL_HOLE: usize = 26;

/// `f` over the view of the live unit `obj` (the physics model's caller holds the world).
fn with_unit<R: Default>(obj: u64, f: impl FnOnce(&UnitView<'_>) -> R) -> R {
    // SAFETY: the physics' call runs on the simulation thread inside the C++ caller's hold of the world; `obj` is
    // the live unit it hands in
    let t = unsafe { WorldRead::begin() };
    match unsafe { UnitView::of(&t, obj) } {
        Some(u) => f(&u),
        None => R::default(),
    }
}

/// The object as the C++ calls' pointer.
fn vp(obj: u64) -> *mut std::ffi::c_void {
    obj as usize as *mut std::ffi::c_void
}

fn null() -> *mut std::ffi::c_void {
    std::ptr::null_mut()
}

fn null_f() -> *mut f32 {
    std::ptr::null_mut()
}

/// The unit's `mUnitClass` (0: none).
fn class_of(obj: u64) -> u64 {
    with_unit(obj, |u| u.class().map_or(0, |c| c.handle()))
}

/// The unit's `mPlayer` (0: none).
fn player_of(obj: u64) -> u64 {
    with_unit(obj, |u| u.player().map_or(0, |p| p.handle()))
}

/// A complex unit's body (`ee_units_cu_body`).
fn cu_do(what: i32, obj: u64, a: i64, b: i64, c: i64) {
    // SAFETY: the live complex unit the physics hands in
    unsafe { cu_body(what, vp(obj), a, b, c) };
}

/// `gPhysics->GetRandom()`: the physics stream's draw (its `URandom` member).
pub(crate) fn physics_random() -> f32 {
    // SAFETY: the registered address of the `gPhysics` pointer variable, the live physics and its URandom member
    unsafe {
        let physics = std::ptr::read_unaligned(layout().physics_pointer as usize as *const usize);
        ee_base::random::ee_urandom_generate(
            (physics + layout().physics_random as usize) as *mut ee_base::random::EeURandom,
        )
    }
}

/// `unit->IsPassableBy(obj)` (a unit's virtual).
pub(crate) unsafe fn passable_by(unit: u64, obj: u64) -> bool {
    // SAFETY: the caller's contract: live units
    unsafe { unit_call(EE_UNITS_VC_IS_PASSABLE_BY, vp(unit), obj as i64, 0, 0, 0) != 0 }
}

/// The unit's `GEOrientation` member at `offset` (`mAngularVelocity`, `mOrientation`): yaw, pitch, roll.
/// A member of the complex unit's record: its offset in the object (the record's at its head's: world heads.rs).
macro_rules! cx_at {
    ($member:ident) => {
        (crate::world::heads::COMPLEX_UNIT_FIELDS
            + std::mem::offset_of!(crate::units::unit_fields::EeUnitsComplexUnitFields, $member)) as u64
    };
}

fn read_orientation(obj: u64, offset: u64) -> [f32; 3] {
    // SAFETY: a live complex unit's member (the physics' caller holds the world)
    unsafe { std::ptr::read_unaligned((obj as usize + offset as usize) as *const [f32; 3]) }
}

/// The member's store (`= GEOrientation(yaw, pitch, roll)`).
fn write_orientation(obj: u64, offset: u64, o: GeOrientation) {
    // SAFETY: as above; no reference to the member is held
    unsafe { std::ptr::write_unaligned((obj as usize + offset as usize) as *mut [f32; 3], [o.yaw, o.pitch, o.roll]) }
}

fn matrix(m: &[f32; 16]) -> GeTransformation {
    let mut t = GeTransformation::default();
    for r in 0..4 {
        t.m[r].copy_from_slice(&m[r * 4..r * 4 + 4]);
    }
    t
}

fn flat(t: &GeTransformation) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for r in 0..4 {
        out[r * 4..r * 4 + 4].copy_from_slice(&t.m[r]);
    }
    out
}

fn point(p: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x: p[0], y: p[1], z: p[2] }
}

fn orientation(o: [f32; 3]) -> GeOrientation {
    GeOrientation { yaw: o[0], pitch: o[1], roll: o[2] }
}

/// The game's host: the C++ functions.
pub struct Game;

// SAFETY (every call): the C++ functions take the objects the C++ handed in (live units, tiles, nodes under the
// world lock) and pointers to this side's buffers of the sizes they write.
impl PmHost for Game {
    fn tick(&mut self) -> EeUnitsPmTick {
        // SAFETY: the physics' call runs inside the C++ caller's hold of the world
        let t = unsafe { WorldRead::begin() };
        let mut out = EeUnitsPmTick::default();
        if let Some(p) = crate::world::view::WorldView::global(&t).and_then(|w| w.physics()) {
            out.tick_seconds = world_field!(p, mTickSeconds);
            out.ticks_per_second = world_field!(p, mTicksPerGameSecond);
            out.tick_time = world_field!(p, mTickTime);
            out.game_time = world_field!(p, mGameTime) as i32;
        }
        out.collision_period = unsafe { ee_units_pm_host_collision(0) };
        out.detection_flags = unsafe { ee_units_pm_host_collision(1) };
        out.trample_min = pm_flight::trample_min();
        out.height_epsilon = HEIGHT_EPSILON;
        out
    }
    fn random(&mut self) -> f32 {
        physics_random()
    }
    fn noting(&mut self) -> bool {
        crate::units::notes::noting()
    }
    fn note(&mut self, kind: u32, id: u32, words: &[u32]) {
        crate::units::notes::state(kind, id, words)
    }
    fn view(&mut self, obj: u64) -> EeUnitsPmUnit {
        // the records' places in the object (the C++ `PMView`'s base casts)
        let at = |offset: u64| (obj as usize + offset as usize) as *mut u8;
        EeUnitsPmUnit {
            obj,
            rts: at(crate::world::heads::RTS_UNIT_FIELDS as u64).cast(),
            unit: at(crate::world::heads::UNIT_FIELDS as u64).cast(),
            cx: at(crate::world::heads::COMPLEX_UNIT_FIELDS as u64).cast(),
        }
    }
    fn class(&mut self, obj: u64) -> EeUnitsPmClass {
        with_unit(obj, |u| {
            let Some(class) = u.class() else { return EeUnitsPmClass::default() };
            let f = class.fields();
            let b = |v: bool| u8::from(v);
            EeUnitsPmClass {
                category: class.category() as u32,
                unit_type: class.unit_type() as u32,
                air_traffic_type: world_field!(f, mAirTrafficType) as i32,
                tile_size: class.tile_size() as i32,
                pitches_with_terrain: b(world_field!(f, mPitchesWithTerrain)),
                rolls_with_terrain: b(world_field!(f, mRollsWithTerrain)),
                fires_broadside: b(world_field!(f, mFiresBroadside)),
                is_melee: b(world_field!(f, mIsMelee)),
                has_splash_effect: b(class.effect_handle(CLASS_EFFECT_SPLASH) != 0),
                has_death_effect: b(class.effect_handle(CLASS_EFFECT_DEATH) != 0),
                has_shell_hole_effect: b(class.effect_handle(CLASS_EFFECT_SHELL_HOLE) != 0),
                cruise_altitude: world_field!(f, mCruiseAltitude),
                slope_penalty: world_field!(f, mSlopeSpeedPenalty),
                bob_pitch: world_field!(f, mBobPitch),
                bob_height: world_field!(f, mBobHeight),
                scale: world_field!(f, mScale),
                max_velocity: world_field!(f, mMaxVelocity),
                max_roll: world_field!(f, mMaxRoll),
                inner_collision_sphere: world_field!(f, mInnerCollisionSphere),
                facing_offset: world_field!(f, mFacingOffset),
                angular_acceleration: world_field!(f, mAngularAcceleration),
                max_angular_velocity: world_field!(f, mMaxAngularVelocity),
            }
        })
    }
    fn stats(&mut self, obj: u64) -> EeUnitsPmStats {
        with_unit(obj, |u| {
            let Some(stats) = u.stats() else { return EeUnitsPmStats::default() };
            let f = stats.fields();
            EeUnitsPmStats {
                max_velocity: world_field!(f, mMaxVelocity),
                acceleration: world_field!(f, mAcceleration),
                angular_acceleration: world_field!(f, mAngularAcceleration),
                max_angular_velocity: world_field!(f, mMaxAngularVelocity),
                scale: world_field!(f, mScale),
            }
        })
    }
    fn location(&mut self, obj: u64) -> GeTransformation {
        let rows = with_unit(obj, |u| u.transform());
        let mut m = [0.0f32; 16];
        for (r, row) in rows.iter().enumerate() {
            m[r * 4..r * 4 + 4].copy_from_slice(row);
        }
        matrix(&m)
    }
    fn set_transformation(&mut self, obj: u64, t: &GeTransformation) {
        let m = flat(t);
        set_transformation_at(obj, m.as_ptr())
    }
    fn refresh_transformation(&mut self, obj: u64) {
        // `SetTransformation(mPhysicalModel.GetLocation(), true)`: the member itself (the body reads it after moving)
        set_transformation_at(obj, (obj as usize + layout().complex_location as usize) as *const f32)
    }
    fn set_location(&mut self, obj: u64, t: &GeTransformation) {
        // `mPhysicalModel.SetLocation(transformation)`
        let m = flat(t);
        cu_host(crate::units::u12a_small::EE_UNITS_CU_T_PM_SET_LOCATION, obj, m.as_ptr() as usize as u64);
    }
    fn set_location_point(&mut self, obj: u64, p: Ge3DPoint) {
        // `SetLocation(GE3DPoint(x, y, z), true)`
        let op = crate::units::u12a_small::EE_UNITS_CU_T_DO_SET_LOCATION;
        // SAFETY: the live complex unit
        unsafe { cu_tiny(op, vp(obj), std::ptr::null(), 1, 0, p.x, p.y, p.z) };
    }
    fn set_location_xy(&mut self, obj: u64, x: f32, y: f32) {
        // SAFETY: the live complex unit
        unsafe { cu_tiny(EE_UNITS_CU_T_DO_SET_LOCATION_XY, vp(obj), std::ptr::null(), 1, 0, x, y, 0.0) };
    }
    fn update_tile(&mut self, obj: u64, t: &GeTransformation) {
        update_tile(obj, &flat(t))
    }
    fn set_scale(&mut self, obj: u64, s: f32) {
        // `mPhysicalModel.SetScale(s)`
        // SAFETY: the live complex unit's physical model scale (a float)
        unsafe { std::ptr::write_unaligned((obj as usize + layout().complex_scale as usize) as *mut f32, s) }
    }
    fn angular_velocity(&mut self, obj: u64) -> GeOrientation {
        orientation(read_orientation(obj, cx_at!(mAngularVelocity)))
    }
    fn set_angular_velocity(&mut self, obj: u64, o: GeOrientation) {
        write_orientation(obj, cx_at!(mAngularVelocity), o)
    }
    fn orientation(&mut self, obj: u64) -> GeOrientation {
        orientation(read_orientation(obj, cx_at!(mOrientation)))
    }
    fn set_orientation(&mut self, obj: u64, o: GeOrientation) {
        write_orientation(obj, cx_at!(mOrientation), o)
    }
    fn max_velocity(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_MAX_VELOCITY) }
    }
    fn acceleration(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_ACCELERATION) }
    }
    fn inverse_acceleration(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_INVERSE_ACCELERATION) }
    }
    fn angular_acceleration(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_ANGULAR_ACCELERATION) }
    }
    fn max_angular_velocity(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_MAX_ANGULAR_VELOCITY) }
    }
    fn inverse_angular_acceleration(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_INVERSE_ANGULAR_ACCELERATION) }
    }
    // the waypoints: Rust's list (waypoints.rs); `obj` is the model's live complex unit
    fn waypoint_count(&mut self, obj: u64) -> i32 {
        unsafe { crate::units::waypoints::list(obj) }.len() as i32
    }
    fn next_waypoint(&mut self, obj: u64, out: &mut Ge3DPoint) -> i32 {
        match unsafe { crate::units::waypoints::list(obj) }.front() {
            Some(w) => {
                *out = point(w.location);
                0
            }
            None => crate::units::waypoints::EE_UNITS_WAYPOINTS_NONE,
        }
    }
    fn first_waypoint_z(&mut self, obj: u64) -> f32 {
        unsafe { crate::units::waypoints::list(obj) }.front().map_or(0.0, |w| w.location[2])
    }
    fn path_length(&mut self, obj: u64, io: &mut f32) {
        if let Some((_, l)) = unsafe { crate::units::waypoints::list(obj) }.path_start() {
            *io = l;
        }
    }
    fn path_start(&mut self, obj: u64) -> Ge3DPoint {
        // the list's start (the origin for an empty list)
        unsafe { crate::units::waypoints::list(obj) }.path_start().map_or(Ge3DPoint::default(), |(p, _)| point(p))
    }
    fn command_type(&mut self, obj: u64) -> u32 {
        with_unit(obj, |u| u.command_type())
    }
    fn model_parts(&mut self, obj: u64) -> i32 {
        model_parts(obj)
    }
    fn frame_time(&mut self, obj: u64, animation: u32) -> u32 {
        // `GetModel()->mFrameTimes[animation]`
        let model = model_of(obj);
        // SAFETY: the unit's live model's record; the animation is a state index, as the C++ subscript
        unsafe {
            let times = std::ptr::addr_of!((*crate::units::rec::graphic(model)).mFrameTimes);
            crate::units::rec::item(times, animation as i64) as u32
        }
    }
    fn tile_of(&mut self, obj: u64) -> u64 {
        with_unit(obj, |u| u.tile().map_or(0, |t| t.handle()))
    }
    fn goal_kind(&mut self, obj: u64) -> u8 {
        with_unit(obj, |u| u.goal().map_or(0, |g| g.0))
    }
    fn attack_target(&mut self, obj: u64) -> u64 {
        let cast = goal(ASK_ATTACK_CAST, goal_state(obj));
        if cast == 0 {
            return 0;
        }
        goal(ASK_ATTACK_TARGET, cast)
    }
    fn heal_target(&mut self, obj: u64) -> u64 {
        let cast = goal(ASK_HEAL_CAST, goal_state(obj));
        if cast == 0 {
            return 0;
        }
        goal(ASK_HEAL_TARGET, cast)
    }
    fn is_cast_goal(&mut self, obj: u64) -> bool {
        goal(ASK_CAST_CALAMITY, goal_state(obj)) != 0
    }
    fn goal_location(&mut self, obj: u64) -> Ge3DPoint {
        let g = goal_state(obj);
        if g == 0 {
            return Ge3DPoint::default();
        }
        goal_point(ASK_LOCATION, g)
    }
    fn calamity_target_location(&mut self, obj: u64) -> Ge3DPoint {
        let cast = goal(ASK_CAST_CALAMITY, goal_state(obj));
        if cast == 0 {
            return Ge3DPoint::default();
        }
        goal_point(ASK_CALAMITY_LOCATION, cast)
    }
    fn goal_facing(&mut self, obj: u64, yaw: &mut f32) -> bool {
        // `GetGoal()`: a location goal or a heal goal (yaw 0)
        let g = goal_state(obj);
        if goal(ASK_HAS_LOCATION, g) == 0 {
            return false;
        }
        *yaw = goal_point(ASK_YAW, g).x;
        true
    }
    fn gather_resource(&mut self, obj: u64) -> u64 {
        let g = goal_state(obj);
        if g == 0 || self.goal_kind(obj) != GOAL_GATHER {
            return 0;
        }
        goal(ASK_GATHER_RESOURCE, g)
    }
    fn build_target(&mut self, obj: u64) -> u64 {
        let g = goal_state(obj);
        if g == 0 || self.goal_kind(obj) != GOAL_BUILD_REPAIR {
            return 0;
        }
        goal(ASK_BUILD_TARGET, g)
    }
    fn resource_type(&mut self, unit: u64) -> u32 {
        with_unit(unit, |u| u.resource_type() as u32)
    }
    fn unit_complex(&mut self, unit: u64) -> u64 {
        with_unit(unit, |u| u.complex_unit_handle())
    }
    fn unit_tile(&mut self, unit: u64) -> (i32, i32) {
        with_unit(unit, |u| {
            let (x, y) = u.tile_xy();
            (x as i32, y as i32)
        })
    }
    fn unit_category(&mut self, unit: u64) -> u32 {
        with_unit(unit, |u| u.class().map_or(0, |c| c.category() as u32))
    }
    fn flies_over(&mut self, unit: u64) -> bool {
        let class = class_of(unit);
        // SAFETY: the live unit's class
        unsafe { uck_dispatch(EE_UNITS_BODY_FLIES_OVER, vp(class), null(), 0, 0, 0, null_f()) != 0 }
    }
    fn has_arrived(&mut self, obj: u64, distance: f32) -> bool {
        crate::units::ucn_noted::ee_units_ucn_has_arrived(class_of(obj), obj, distance)
    }
    fn is_swimming(&mut self, obj: u64) -> bool {
        is_swimming(obj)
    }
    fn place_on_ground(&mut self, obj: u64, p: Ge3DPoint) {
        // SAFETY: the live complex unit
        unsafe { cu_more(EE_UNITS_CUM_DO_PLACE_ON_GROUND, vp(obj), 0, 0, 0, p.x, p.y, p.z, null_f(), null_f()) };
    }
    fn height_at(&mut self, obj: u64, p: Ge3DPoint) -> f32 {
        crate::units::ucn_noted::ee_units_ucn_height_at(class_of(obj), obj, p.x, p.y, p.z)
    }
    fn set_animation(&mut self, obj: u64, a: i32, b: i32, paused: bool) {
        cu_do(EE_UNITS_CU_DO_SET_ANIMATION, obj, a as i64, b as i64, i64::from(paused));
    }
    fn set_blocking_unit(&mut self, obj: u64, blocker: u64) {
        cu_do(EE_UNITS_CU_DO_SET_BLOCKING_UNIT, obj, blocker as i64, 0, 0);
    }
    fn clear_goal_queue(&mut self, obj: u64) {
        cu_do(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, obj, 0, 0, 0);
    }
    fn start_action(&mut self, obj: u64, action: i32) {
        cu_do(EE_UNITS_CU_DO_START_ACTION, obj, action as i64, 0, 0);
    }
    fn action_changed(&mut self, obj: u64) {
        let class = class_of(obj);
        // SAFETY: the live unit and its class
        unsafe { uck_call(EE_UNITS_UCK_DO_ACTION_CHANGED, vp(class), vp(obj), 0, 0, 0, 0.0) };
    }
    fn can_stand_on(&mut self, obj: u64, x: i32, y: i32) -> bool {
        crate::units::uu_ffi::ee_units_uu_can_stand_on(x, y, obj) != 0
    }
    fn friendly(&mut self, obj: u64, other: u64) -> bool {
        // `other->mPlayer == obj->mPlayer || obj->mPlayer->mEnemies[other->mPlayer->mPlayerID] == 0`
        let (mine, theirs) = (player_of(obj), player_of(other));
        if theirs == mine {
            return true;
        }
        // SAFETY: the physics' caller holds the world; the players are live
        let t = unsafe { WorldRead::begin() };
        let (Some(m), Some(o)) = (unsafe { PlayerView::of(&t, mine) }, unsafe { PlayerView::of(&t, theirs) }) else {
            return false;
        };
        m.enemy(o.id() as usize) == 0
    }
    fn trample(&mut self, obj: u64, other: u64) {
        // the shared damage function (ee_combat damage.rs; combat.yaml trample_damage/_threshold), then the hit
        let mut amount: std::ffi::c_long = 0;
        // `EECombatComputeDamage(kDamageTrample, unit, other, mStats->GetAttack(), mUnitClass->mAmmoType,
        // mUnitClass->mWeapon, 0.0f, amount)`
        let (class, attack, ammo, weapon) = with_unit(obj, |u| {
            let attack: f32 = u.stats().map_or(0.0, |s| world_field!(s.fields(), mAttack));
            let (ammo, weapon): (std::ffi::c_long, std::ffi::c_long) =
                u.class().map_or((0, 0), |c| (world_field!(c.fields(), mAmmoType), world_field!(c.fields(), mWeapon)));
            (u.class().map_or(0, |c| c.handle()), attack, ammo, weapon)
        });
        let form = crate::combat::DAMAGE_TRAMPLE;
        // SAFETY: the live units and class; this side's amount
        let hit = unsafe {
            crate::combat::cg_query::ee_units_cgq_compute_damage(
                form,
                obj,
                other,
                class,
                attack,
                ammo,
                weapon,
                0.0,
                &mut amount,
            )
        };
        if hit {
            let player = with_unit(obj, |u| u.player().map_or(0, |p| p.id()));
            // SAFETY: the live units
            unsafe { take_hit(vp(other), vp(obj), amount as i64, player, 1) };
        }
    }
    fn contact_first(&mut self, obj: u64) -> u64 {
        pointer_at(obj, layout().complex_contacts_head)
    }
    fn contact_next(&mut self, node: u64) -> u64 {
        pointer_at(node, layout().contact_node_next)
    }
    fn contact_unit(&mut self, node: u64) -> u64 {
        pointer_at(node, layout().contact_node_data)
    }
    fn contact_count(&mut self, obj: u64) -> i32 {
        with_unit(obj, |u| u.contacts().0 as i32)
    }
    fn contact_gate(&mut self, obj: u64) -> i32 {
        // 0 none, 1 a gate the unit collides with, 2 a closed gate
        let (category, command) = with_unit(obj, |u| (u.class().map_or(0, |c| c.category()), u.command_type()));
        if category != CATEGORY_GATE {
            return 0;
        }
        // `EEUnitClassOfKind<EE_CLASS_KIND_GATE>(mUnitClass)`
        let gate = with_unit(obj, |u| {
            // SAFETY: the live class's record
            u.class().is_some_and(|c| {
                crate::units::cls_condition::class_kinds(unsafe { &*c.fields().ptr() })
                    & crate::units::kinds::EE_CLASS_KIND_GATE
                    != 0
            })
        });
        if gate && command != GATE_OPEN_COMMAND {
            return 2;
        }
        1
    }
    fn tile(&mut self, x: i32, y: i32) -> u64 {
        // `gWorld.mMap->GetTile(x, y)` (0 off the map)
        // SAFETY: the physics' caller holds the world
        let t = unsafe { WorldRead::begin() };
        crate::world::view::WorldView::global(&t)
            .and_then(|w| w.map())
            .and_then(|m| m.tile(x as u32 as i64, y as u32 as i64))
            .map_or(0, |v| v.handle())
    }
    fn tile_info(&mut self, tile: u64) -> EeUnitsPmTile {
        // SAFETY: the physics' call runs inside the C++ caller's hold of the world; `tile` is a live tile or 0
        let t = unsafe { WorldRead::begin() };
        match unsafe { crate::world::view::TileView::of(&t, tile) } {
            Some(v) => {
                EeUnitsPmTile { terrain_type: v.terrain_type() as i32, ai_value: v.ai_value(), height: v.height() }
            }
            None => EeUnitsPmTile::default(),
        }
    }
    fn tile_unit_first(&mut self, tile: u64) -> u64 {
        pointer_at(tile, layout().tile_units)
    }
    fn tile_unit_next(&mut self, node: u64) -> u64 {
        pointer_at(node, layout().unit_node_next)
    }
    fn tile_unit(&mut self, node: u64) -> u64 {
        pointer_at(node, layout().unit_node_unit)
    }
    fn is_edge_tile(&mut self, x: i32, y: i32) -> bool {
        unsafe { ee_units_pm_host_is_edge_tile(x, y) != 0 }
    }
    fn can_move_on_terrain(&mut self, obj: u64, terrain: i32) -> bool {
        with_unit(obj, |u| {
            let Some(c) = u.class() else { return false };
            let stats = u.stats().map(|s| s.fields());
            // SAFETY: live records of the unit's class and stats
            unsafe {
                crate::units::cls_answers::can_move_on_terrain(&*c.fields().ptr(), stats.map(|s| &*s.ptr()), terrain)
            }
        })
    }
    fn passable_by(&mut self, unit: u64, obj: u64) -> bool {
        // SAFETY: the live units
        unsafe { passable_by(unit, obj) }
    }
    fn unbuilt_land_building(&mut self, unit: u64) -> bool {
        // `mUnitClass->IsLandBuilding() && !mComplexUnit->mIsBuilt`
        let class = class_of(unit);
        // SAFETY: the live unit's class
        if unsafe { uck_dispatch(EE_UNITS_BODY_IS_LAND_BUILDING, vp(class), null(), 0, 0, 0, null_f()) } == 0 {
            return false;
        }
        !with_unit(unit, |u| u.complex_unit().is_some_and(|c| c.is_built()))
    }
    fn ground_point(&mut self, p: Ge3DPoint) -> Ge3DPoint {
        let mut out = [0.0f32; 3];
        unsafe { ee_units_pm_host_ground_point(p.x, p.y, p.z, out.as_mut_ptr()) };
        point(out)
    }
    fn terrain_pitch(&mut self, t: &GeTransformation) -> f32 {
        let m = flat(t);
        unsafe { ee_units_pm_host_terrain_tilt(m.as_ptr(), 0) }
    }
    fn terrain_roll(&mut self, t: &GeTransformation) -> f32 {
        let m = flat(t);
        unsafe { ee_units_pm_host_terrain_tilt(m.as_ptr(), 1) }
    }
    fn edge_planes(&mut self) -> [Ge3DPlane; 4] {
        // the terrain mesh's left, right, front and back planes (`GE3DPlane`: its point, its normal)
        let plane = |i: i32| {
            // SAFETY: the mesh's live plane member: six floats
            let f = unsafe { std::ptr::read_unaligned(ee_units_pm_host_edge_plane(i) as *const [f32; 6]) };
            Ge3DPlane {
                point: point([f[0], f[1], f[2]]),
                normal: ee_base::math::types::GeVector { x: f[3], y: f[4], z: f[5] },
            }
        };
        [plane(0), plane(1), plane(2), plane(3)]
    }
    fn mesh_ground(&mut self, x: f32, y: f32) -> f32 {
        // the descending plane's floor: the mesh's height at the point, 0 off its tiles
        if unsafe { ee_units_pm_host_mesh(MESH_VALID, x, y) } == 0.0 {
            return 0.0;
        }
        unsafe { ee_units_pm_host_mesh(MESH_Z, x, y) }
    }
    fn adjust_dive_depth(&mut self, obj: u64, io: &mut Ge3DPoint) {
        let p = [io.x, io.y, io.z];
        // SAFETY: the live unit (uu_world.rs's adjust_dive_depth)
        io.z = unsafe { crate::units::uu_ffi::ee_units_uu_seabed(1, obj, &p) };
    }
    fn splash(&mut self, obj: u64, p: Ge3DPoint) {
        effect(EFFECT_SPLASH, obj, p)
    }
    fn death_effect(&mut self, obj: u64) {
        effect(EFFECT_DEATH, obj, Ge3DPoint::default())
    }
    fn impact_decal(&mut self, obj: u64, p: Ge3DPoint) {
        effect(EFFECT_DECAL, obj, p)
    }
    fn land_ripple(&mut self, p: Ge3DPoint) {
        effect(EFFECT_RIPPLE, 0, p)
    }
    fn carrier_tag_count(&mut self, carrier: u64) -> i32 {
        // the carrier's tag points of its animation (pm_air.rs's deck walk): their count, -1 without a list
        let tags = carrier_op(CARRIER_TAGS, carrier, 0, None, None);
        if tags == 0 {
            return -1;
        }
        carrier_op(CARRIER_TAG_COUNT, tags, 0, None, None) as i32
    }
    fn carrier_tag(&mut self, carrier: u64, index: i32) -> Ge3DPoint {
        // point `index` at the carrier's frame in its location scaled by its stats (IsDocked's and FollowCarrier's
        // EETagPointList::Scale and GetPoint)
        let mut p = [0.0f32; 3];
        let tags = carrier_op(CARRIER_TAGS, carrier, 0, None, None);
        if tags == 0 {
            return point(p);
        }
        let mut m = flat(&PmHost::location(self, carrier));
        carrier_op(CARRIER_SCALE, carrier, 0, Some(&mut m), None);
        let mut q = [0.0f32; 3];
        carrier_op(CARRIER_POINT, carrier, index, Some(&mut m), Some(&mut q));
        p = q;
        point(p)
    }
    fn route_dock_waypoint(&mut self, obj: u64) {
        pm_note::with_notes(|n| n.deck_walk());
        crate::units::ucn_noted::ee_units_ucn_route_dock_waypoint(class_of(obj), obj)
    }
    fn home_base(&mut self, obj: u64) -> u64 {
        with_unit(obj, |u| u.home_base_handle())
    }
    fn gate_links(&mut self, obj: u64, carrier: &mut u64, last: &mut u64) -> bool {
        // a gate's first part (no previous part, a next one): its last linked carrier and last linked part
        let (previous, next) = with_unit(obj, |u| (u.previous_part_handle(), u.next_part_handle()));
        if !(previous == 0 && next != 0) {
            return false;
        }
        // the gate class's `GetLastLinkedCarrier(unit)` (`GetLastLinked(unit)->mPreviousPart`), `GetLastLinked(unit)`
        let class = class_of(obj);
        let last_linked = || {
            let op = crate::units::uc_rest::EE_UNITS_UC_DO_R_LAST_LINKED;
            // SAFETY: the live gate class and unit
            unsafe {
                crate::units::uc_rest::game::ee_units_uc_rest(op, vp(class), null(), obj, 0, 0, std::ptr::null_mut())
                    as u64
            }
        };
        let first = last_linked();
        *carrier = with_unit(first, |u| u.previous_part_handle());
        *last = last_linked();
        true
    }
    fn projectile_step0(&mut self, obj: u64) {
        pm_flight::projectile_step0(self, obj)
    }
    fn projectile_step2(&mut self, obj: u64) {
        pm_flight::projectile_step2(self, obj)
    }
    fn missile_step0(&mut self, obj: u64) {
        pm_flight::missile_step0(self, obj)
    }
}

/// The unit's complex record (the live unit the physics hands in).
fn cx(obj: u64) -> *mut crate::units::unit_fields::EeUnitsComplexUnitFields {
    (obj as usize + crate::world::heads::COMPLEX_UNIT_FIELDS) as *mut _
}

/// The projectile's and the missile's reads and writes (pm_flight.rs).
impl FlightHost for Game {
    fn location(&mut self, obj: u64) -> [f32; 16] {
        flat(&PmHost::location(self, obj))
    }
    fn set_contact_location(&mut self, obj: u64, p: [f32; 3]) {
        // SAFETY: the live unit's GE3DPoint member (`mInitialContactLocation = p`)
        unsafe {
            std::ptr::write_unaligned((obj as usize + cx_at!(mInitialContactLocation) as usize) as *mut [f32; 3], p)
        }
    }
    fn flight_time(&mut self, obj: u64) -> i32 {
        // SAFETY: the live unit's record
        unsafe { (*cx(obj)).mFlightTime as i32 }
    }
    fn class_gravity(&mut self, obj: u64) -> f32 {
        with_unit(obj, |u| u.class().map_or(0.0, |c| world_field!(c.fields(), mAcceleration)))
    }
    fn orientation(&mut self, obj: u64) -> [f32; 3] {
        read_orientation(obj, cx_at!(mOrientation))
    }
    fn is_meteor(&mut self, obj: u64) -> bool {
        with_unit(obj, |u| u.class().is_some_and(|c| c.unit_type() == UNIT_TYPE_METEOR))
    }
    fn max_velocity(&mut self, obj: u64) -> f32 {
        unsafe { pm_flight::unit_rate(obj, pm_flight::EE_UNITS_PM_RATE_MAX_VELOCITY) }
    }
    fn launch_speed(&mut self, obj: u64, launcher: bool) -> f32 {
        // `mPlayer->mUnitClassUpgrades[(launcher ? mLauncherClass : mUnitClass)->mUnitType]->mLaunchSpeed`
        let (player, class) = with_unit(obj, |u| {
            let class = if launcher { u.launcher_class_handle() } else { u.class().map_or(0, |c| c.handle()) };
            (u.player().map_or(0, |p| p.handle()), class)
        });
        // SAFETY: the physics' caller holds the world; the live class and stats
        let t = unsafe { WorldRead::begin() };
        let unit_type = unsafe { crate::world::view::ClassView::of(&t, class) }.map_or(0, |c| c.unit_type());
        let upgrade = crate::units::player_upgrades::at(player, unit_type as usize);
        unsafe { crate::world::view::StatsView::of(&t, upgrade) }
            .map_or(0.0, |s| world_field!(s.fields(), mLaunchSpeed))
    }
    fn projectile_start(&mut self, obj: u64) -> [f32; 3] {
        read_orientation(obj, cx_at!(mProjectileStart))
    }
    fn tick_seconds(&mut self) -> f32 {
        PmHost::tick(self).tick_seconds
    }
    fn ground_z(&mut self, p: [f32; 3]) -> f32 {
        self.ground_point(point(p)).z
    }
    fn velocity(&mut self, obj: u64) -> f32 {
        // SAFETY: the live unit's record
        unsafe { (*cx(obj)).mVelocity }
    }
    fn stats(&mut self, obj: u64) -> [f32; 3] {
        let s = PmHost::stats(self, obj);
        [s.max_velocity, s.acceleration, s.max_angular_velocity]
    }
    fn drop_target(&mut self, obj: u64) -> [f32; 3] {
        let mut p = [0.0f32; 3];
        // `EECombatFindDropLocation(unit, NULL, p)`
        // SAFETY: the live unit; this side's point
        unsafe { crate::combat::cg_query::ee_units_cgq_find_drop_location(obj, 0, &mut p) };
        p
    }
    fn set_velocity(&mut self, obj: u64, v: f32) {
        let u = Game.view(obj);
        // SAFETY: the live unit's records
        unsafe { crate::units::cu_inline::ee_units_cu_set_velocity(u.unit, u.cx, v) }
    }
    fn update_tile(&mut self, obj: u64, m: &[f32; 16]) {
        update_tile(obj, m)
    }
    fn capture(&mut self, tag: u32, input: &[u8], output: &[u8]) {
        if !capture_record::active() {
            return;
        }
        let mut r = capture_record::Record::new(tag);
        r.bytes(input);
        r.bytes(output);
        r.commit();
    }
}

/// `kUnitTypeMeteor` (ee/EEUnitClassIDs.h)
const UNIT_TYPE_METEOR: u64 = 0x325;

/// `kHeightEpsilon` (ee/EEGlobalConstants.h)
const HEIGHT_EPSILON: f32 = 0.01;

/// TEST ONLY: the PMST note of a step of model `kind` (pm_note.rs): the unit's state after it, read in place.
pub fn note_step(kind: i32, obj: u64, action: u32) {
    let unit = Game.view(obj);
    let m = flat(&PmHost::location(&mut Game, obj));
    let angular = read_orientation(obj, cx_at!(mAngularVelocity));
    let contact = read_orientation(obj, cx_at!(mInitialContactLocation));
    let orient = read_orientation(obj, cx_at!(mOrientation));
    // SAFETY: the live unit's records (the step's caller holds the world)
    let (rts, fields, c) = unsafe { (&*unit.rts, &*unit.unit, &*unit.cx) };
    // the blocking unit's id, 0xfffffffe for none (an EEUnit or EEComplexUnit: RTSUnit's record at the same place)
    let blocker = if c.mBlockingUnit.is_null() {
        0xffff_fffe
    } else {
        // SAFETY: the blocker is a live unit (the world holds it)
        unsafe { (*Game.view(c.mBlockingUnit as u64).rts).mUnitID as u32 }
    };
    let floats = [
        c.mVelocity,
        angular[0],
        angular[1],
        angular[2],
        c.mPushVelocityX,
        c.mPushVelocityY,
        c.mRoll,
        c.mF220,
        c.mCollisionResolutionCount,
        contact[0],
        contact[1],
        contact[2],
        orient[0],
        orient[1],
        orient[2],
        c.mHeight,
    ];
    let mut words: Vec<u32> = m.iter().map(|f| f.to_bits()).collect();
    words.extend(floats.iter().map(|f| f.to_bits()));
    words.extend([
        u32::from(c.mCollisionState),
        blocker,
        c.mCurrentPhysicsAction as u32,
        rts.mTileX as u32,
        rts.mTileY as u32,
        u32::from(c.mHasArrived),
        c.mAnimation as u32,
        u32::from(c.mIsAnimationPaused),
        c.mAnimationTime as u32,
        fields.mHitPoints as u32,
        c.mPushImmuneUntil as u32,
    ]);
    let ticks = {
        // SAFETY: on the physics thread inside the C++ caller's hold of the world
        let t = unsafe { WorldRead::begin() };
        crate::world::view::WorldView::global(&t)
            .and_then(|w| w.physics())
            .map_or(0, |p| world_field!(p, mNumTicksDone) as u32)
    };
    pm_note::note(ticks, kind as u32, rts.mUnitID as u32, action, &words);
}

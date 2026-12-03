//! The class host's scratch values, kept here (the units' lane, round 14): EEUnitClass.cpp's file statics that one
//! statement filled and the next read back (the three combat formulas' outputs, Heal's effect handle, the closest
//! tile, the turret part) are this thread's cells, and the statements that only stored or read them are answered
//! here before the C++ host is asked. A statement that still calls C++ is passed on to `ee_units_uc_host` with the
//! cell's address in an operand the original left unused; the ones whose callee is Rust call it from here.
//! [`uc_view`](super::uc_view::uc_view) asks [`scratch_view`] after the kinds' own statements.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::cell::{Cell, RefCell};
use std::os::raw::{c_long, c_ulong, c_void};

use crate::combat::captured::{ee_combat_heal_captured, ee_combat_regenerate_captured, ee_combat_timer_captured};
use crate::combat::{
    EeCombatHealIn, EeCombatHealOut, EeCombatRegenerateIn, EeCombatRegenerateOut, EeCombatTimerIn, EeCombatTimerOut,
};
use crate::units::uc_anim::*;
use crate::units::uc_body::game::ee_units_uc_host;
use crate::units::uc_body::*;
use crate::units::uc_class::*;
use crate::units::uc_create::*;
use crate::units::uc_media::{EE_UNITS_UC_CLASS_DEREFERENCE, EE_UNITS_UC_EFFECT_DEREFERENCE};
use crate::units::uc_produce::*;
use crate::units::uc_rest::{
    EE_UNITS_UC_R_CLASS_DEREFERENCE, EE_UNITS_UC_R_CLASS_REFERENCE, EE_UNITS_UC_R_ELEVATION_ATTACKER,
    EE_UNITS_UC_R_ELEVATION_LAUNCHER, EE_UNITS_UC_R_ELEVATION_TARGET, EE_UNITS_UC_R_SET_GONE_TIME,
    EE_UNITS_UC_R_VEC_TILES_CLEAR, EE_UNITS_UC_R_VEC_TILES_SIZE,
};
use crate::units::uc_view::Ctx;
use crate::units::uca_air::EE_UNITS_UCA_LOCATION_MATRIX;
use crate::units::ucb_gate::{
    EE_UNITS_UCB_GATE_TILES_CLEAR, EE_UNITS_UCB_LOCATION_MATRIX_OF, EE_UNITS_UCB_MESH_Z,
    EE_UNITS_UCB_PLAYER_UNITS_OF_TYPE, EE_UNITS_UCB_RING, EE_UNITS_UCB_SORT_UNIQUE, EE_UNITS_UCB_TILES_LEVEL,
    EE_UNITS_UCB_TILES_SIZE, EE_UNITS_UCB_TILES_VEC, EE_UNITS_UCB_TILE_X, EE_UNITS_UCB_TILE_Y, EE_UNITS_UCB_UNITS_AT,
    EE_UNITS_UCB_UNITS_CLEAR, EE_UNITS_UCB_UNITS_OF_TYPE_ON_TILES, EE_UNITS_UCB_UNITS_ON, EE_UNITS_UCB_UNITS_SIZE,
    EE_UNITS_UCB_UNITS_VEC, EE_UNITS_UCB_WALL_GATE_TILES,
};
use crate::units::ucb_release::EE_UNITS_UCB_TILES_CLEAR;
use crate::units::ucg_sea::{EE_UNITS_UCG_GROUND_POINT, EE_UNITS_UCG_MESH_Z, EE_UNITS_UCG_TERRAIN_Z};
use crate::units::ucp_people::{EE_UNITS_UCP_GET_BUNDESWEHR, EE_UNITS_UCP_POWER_IS_PREREQUISITE};
use crate::units::ucs_impact::EE_UNITS_UCS_GROUND_POINT;
use crate::units::ucx_transports::EE_UNITS_UCX_UNLOAD_COST;
use crate::world::unit_fields::EeUnitsEffectHandle;
use crate::world::view::UnitView;
use crate::world_field;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;

thread_local! {
    /// `EECombatTimer`'s, `EECombatHeal`'s and `EECombatRegenerate`'s last outputs (each read right after it)
    static TIMER: Cell<EeCombatTimerOut> = Cell::new(EeCombatTimerOut::default());
    static HEAL: Cell<EeCombatHealOut> = Cell::new(EeCombatHealOut::default());
    static REGENERATE: Cell<EeCombatRegenerateOut> = Cell::new(EeCombatRegenerateOut::default());
    /// Heal's effect handle (the effect manager fills it; 0 when it makes none)
    static HANDLE: Cell<EeUnitsEffectHandle> = const { Cell::new(EeUnitsEffectHandle { mValue: 0 }) };
    /// the closest tile's x and y (`GetClosestTile`'s and `EEUpdateUnitTile`'s outputs)
    static TILE: Cell<[c_long; 2]> = const { Cell::new([0; 2]) };
    /// `FindTurretPart`'s part index
    static PART: Cell<c_ulong> = const { Cell::new(0) };
    /// CreateUnitClasses' dbobjects file (an `FSFileSpec*`, `EEDbFindFile`'s output)
    static DB_FILE: Cell<usize> = const { Cell::new(0) };
    /// ProduceUnit's tile line (units round 22: was EEUnitClass.cpp's `sUcLine`)
    static LINE: RefCell<Vec<Tile>> = const { RefCell::new(Vec::new()) };
    /// the gate bodies' unit and tile lists, one per local of the originals (ucb_gate.rs; units round 22: were
    /// EEUnitClass.cpp's `sUcbUnits[9]` and `sUcbTiles[3]`); a handle is the list's address
    static UNIT_LISTS: [RefCell<Vec<u64>>; 9] = const { [const { RefCell::new(Vec::new()) }; 9] };
    static TILE_LISTS: [RefCell<Vec<Tile>>; 3] = const { [const { RefCell::new(Vec::new()) }; 3] };
}

type Tile = [i32; 2];

// the map's C++ reads (EEPhysics.cpp, EEFOFindNewTargetNearOldTarget.cpp)
use crate::units::pm_host::{ee_units_pm_host_ground_point, ee_units_pm_host_mesh};
use crate::units::uu_host::ee_units_uu_host_mesh_z;

/// A gate body's unit list by its handle ([`gate_units`]).
///
/// # Safety
/// `handle` is one of this thread's [`gate_units`] lists, not otherwise borrowed.
pub(crate) unsafe fn unit_list<'a>(handle: u64) -> &'a mut Vec<u64> {
    // SAFETY: the caller's contract
    unsafe { &mut *(handle as usize as *mut Vec<u64>) }
}

/// A gate body's tile list by its handle.
///
/// # Safety
/// As [`unit_list`], of the tile lists.
unsafe fn tile_list<'a>(handle: u64) -> &'a mut Vec<Tile> {
    // SAFETY: the caller's contract
    unsafe { &mut *(handle as usize as *mut Vec<Tile>) }
}

/// `theUnit->GetModel()`: a complex foundation's is its player's foundation graphic (uu_body.rs), else its upgrade's
/// model.
fn unit_model(x: &Ctx<'_>) -> Option<u64> {
    let u = x.u()?;
    if u.is_complex() && world_field!(u.complex(), mIsFoundation) {
        let w = crate::units::uu_body::EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC;
        // SAFETY: the live unit's player and class; EEGetPlayerClassGraphic's body
        return Some(unsafe {
            let (player, class) =
                ((*crate::units::rec::rts(x.unit)).mPlayer, (*crate::units::rec::unit(x.unit)).mUnitClass);
            crate::units::uu_body::game::ee_units_ub_body(w, player as u64, class as u64, 0, 0, 0) as u64
        });
    }
    Some(world_field!(crate::units::uc_view::stats_links(&u.stats()?), mModel) as u64)
}

/// `EEGetRules().Epoch(unit's player's mTechnologies->mCurrentEpoch)`: the rules' epoch (clamped; the defaults
/// without epochs, as ee_data's `ee_data_rules_epoch`).
fn unit_epoch_media(x: &Ctx<'_>) -> Option<ee_data::generated::rules_gen::EpochMedia> {
    let epoch = x.u()?.player()?.tech_tree()?.current_epoch();
    let epochs = &crate::tech::civ::rules().epochs;
    if epochs.is_empty() {
        return Some(Default::default());
    }
    let k = if epoch < 0 { 0 } else { epoch as usize };
    Some(epochs[k.min(epochs.len() - 1)].clone())
}

/// The Bundeswehr power's record, if any.
fn bundeswehr() -> Option<crate::tech::civ::EeTechCivPower> {
    let id = crate::tech_consts::EECivPowerID::kCivPowerBundeswehr as i32;
    crate::tech::civ::tables().power(id).copied()
}

/// The gate bodies' unit list `which` (its handle).
pub(crate) fn gate_units(which: usize) -> u64 {
    UNIT_LISTS.with(|l| l[which].as_ptr() as usize as u64)
}

fn host(x: &Ctx<'_>, op: i32, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
    let p = |h: u64| h as usize as *mut c_void;
    // SAFETY: the C++ host's statement with the live class, unit and objects the body handed over
    unsafe { ee_units_uc_host(op, p(x.class), p(x.unit), a, b, c, f) }
}

/// `(int32_t)` of a `long` member, as the formulas' inputs took them.
fn i(v: c_long) -> i32 {
    v as i32
}

/// The statement `op` when it is one of the scratch values'.
pub(crate) fn scratch_view(x: &Ctx<'_>, op: i32, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    let interval = || crate::tech::civ::rules().combat.regeneration_interval;
    Some(match op {
        // CreateUnitClasses' dbobjects file: found into the cell (its address in a), tested, loaded and deleted (its value
        // in a)
        EE_UNITS_UC_DB_FIND => host(x, op, DB_FILE.with(|d| d.as_ptr() as usize as u64), b, c, f),
        EE_UNITS_UC_DB_FILE => i64::from(DB_FILE.get() != 0),
        EE_UNITS_UC_DB_LOAD | EE_UNITS_UC_DB_DELETE => host(x, op, DB_FILE.get() as u64, b, c, f),
        // `gPhysics->GetRandom()`
        EE_UNITS_UC_RANDOM => {
            f[0] = crate::units::uc_view::physics_generate();
            0
        }
        // HealGarrison's timer: EECombatTimer({mRegenerationTimer, gPhysics->mTickTimeMs, the rules' interval})
        EE_UNITS_UC_COMBAT_TIMER => {
            let u = x.u()?;
            let input = EeCombatTimerIn {
                timer: i(world_field!(u.complex(), mRegenerationTimer)),
                tick_ms: x.world()?.tick_ms() as c_long as i32,
                interval: interval(),
            };
            let out = ee_combat_timer_captured(&input);
            TIMER.set(out);
            i64::from(out.due)
        }
        EE_UNITS_UC_TIMER_VALUE => i64::from(TIMER.get().timer),
        // a garrisoned unit a's heal: EECombatHeal({a->GetHitPoints(), mStats->mHealingPoints, a's max hit points})
        EE_UNITS_UC_COMBAT_HEAL => {
            let (u, o) = (x.u()?, x.o()?);
            let input = EeCombatHealIn {
                hit_points: o.hit_points() as i32,
                healing: i(world_field!(u.stats()?.fields(), mHealingPoints)),
                max_hit_points: o.stats()?.max_hit_points() as i32,
            };
            let out = ee_combat_heal_captured(&input);
            HEAL.set(out);
            i64::from(out.set)
        }
        EE_UNITS_UC_HEAL_HIT_POINTS => i64::from(HEAL.get().hit_points),
        // Regenerate's: EECombatRegenerate({mRegenerationTimer, the tick, mHitPoints, the stats' regeneration and
        // maximum, the rules' interval})
        EE_UNITS_UC_COMBAT_REGENERATE => {
            let u = x.u()?;
            let stats = u.stats()?;
            let input = EeCombatRegenerateIn {
                timer: i(world_field!(u.complex(), mRegenerationTimer)),
                tick_ms: x.world()?.tick_ms() as c_long as i32,
                hit_points: u.hit_points() as i32,
                regeneration: i(world_field!(stats.fields(), mRegeneration)),
                max_hit_points: stats.max_hit_points() as i32,
                interval: interval(),
            };
            let out = ee_combat_regenerate_captured(&input);
            REGENERATE.set(out);
            i64::from(out.set)
        }
        EE_UNITS_UC_REGENERATE_HIT_POINTS => i64::from(REGENERATE.get().hit_points),
        EE_UNITS_UC_REGENERATE_TIMER => i64::from(REGENERATE.get().timer),
        // Heal's handle: reset, filled by the effect's creation (its address in c), read
        EE_UNITS_UC_RESET_HANDLE => {
            HANDLE.set(EeUnitsEffectHandle { mValue: 0 });
            0
        }
        EE_UNITS_UC_HEAL_BETWEEN | EE_UNITS_UC_HEAL_ON_TARGET => {
            host(x, op, x.a, b, HANDLE.with(|h| h.as_ptr() as usize as i64), f)
        }
        EE_UNITS_UC_HANDLE => i64::from(HANDLE.get().mValue),
        // the closest tile of the point f (from b, c) into the cell (its address in a), then its x and y
        EE_UNITS_UC_CLOSEST_TILE => {
            TILE.set([b as c_long, c as c_long]);
            host(x, op, TILE.with(|t| t.as_ptr() as usize as u64), b, c, f)
        }
        EE_UNITS_UC_TILE_OUT_X => TILE.get()[0] as i64,
        EE_UNITS_UC_TILE_OUT_Y => TILE.get()[1] as i64,
        // `EEUpdateUnitTile(a, theUnit, &x, &y)` (its body is Rust: uu_body.rs)
        EE_UNITS_UC_UPDATE_UNIT_TILE => {
            let tile = TILE.with(|t| t.as_ptr() as usize);
            let y = tile + std::mem::size_of::<c_long>();
            // SAFETY: the body's own entry point, with the transformation and unit the member passed on
            unsafe {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_UPDATE_UNIT_TILE,
                    x.a,
                    x.unit,
                    tile as i64,
                    y as i64,
                    0,
                )
            };
            0
        }
        // the turret part into the cell (its address in a), then the part
        EE_UNITS_UC_FIND_TURRET_PART => host(x, op, PART.with(|p| p.as_ptr() as usize as u64), b, c, f),
        EE_UNITS_UC_TURRET_PART => PART.get() as i64,
        // `CreateUnitAt(*b, theUnit->GetPlayer()->GetPlayerID(), false, theUnit)`: its one Rust call (uc_fwd_view.rs)
        EE_UNITS_UC_CREATE_AT => {
            let player = x.u()?.player()?.id() as c_long as i64;
            // SAFETY: the member's call on the live class and unit the body handed over
            unsafe { crate::units::uc_fwd_view::create_unit_at(x.a, x.unit, b as u64, player, false) }
        }
        // `theOther->CanGather(b, b->GetTileX(), b->GetTileY(), false, true)` (its body is Rust: eu_body.rs)
        EE_UNITS_UC_CAN_GATHER => {
            // SAFETY: the resource the body handed over
            let (tx, ty) = unsafe { UnitView::of(x.t, b as u64) }?.tile_xy();
            let p = |h: u64| h as usize as *mut c_void;
            // SAFETY: the member's call
            i64::from(
                unsafe { crate::units::eu_body::game::ee_units_eu_can_gather(p(x.a), p(b as u64), tx, ty, 0, 1) } != 0,
            )
        }
        // effect a's `Covers(owner's player id, unit b, the owner's location's x and y)` (its owner `mUnit` from the
        // C++ host; `EEAreaEffect::Covers` is ee_game's, out of ee_sim's reach)
        EE_UNITS_UC_EFFECT_COVERS => {
            let owner = host(x, EE_UNITS_UC_EFFECT_OWNER, x.a, 0, 0, &mut [0.0; 4]) as u64;
            // SAFETY: the effect's live owner
            let o = unsafe { UnitView::of(x.t, owner) }?;
            let (player, at) = (u64::from(o.player()?.id()), o.location());
            // the C++ statement with the owner's player id in c and its x and y in f
            f[0] = at[0];
            f[1] = at[1];
            host(x, op, x.a, b, player as i64, f)
        }
        // ProduceUnit's ship and flier: *c = unit a's location at the placement *b's yaw (no pitch or roll), set
        EE_UNITS_UC_ALIGN_YAW => {
            let o = x.o()?;
            // SAFETY: the body's two transformations (its buffers)
            let (placement, adjusted) =
                unsafe { (&*(b as usize as *const GeTransformation), &mut *(c as usize as *mut GeTransformation)) };
            *adjusted = GeTransformation { m: o.transform() };
            let yaw = placement.orientation().yaw;
            adjusted.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
            let p = |h: u64| h as usize as *mut c_void;
            // SAFETY: `SetTransformation(adjusted, true)`'s entry point (u12a_small.rs)
            unsafe {
                crate::units::u12a_small::game::ee_units_cu_tiny(
                    crate::units::u12a_small::EE_UNITS_CU_T_DO_SET_TRANSFORMATION,
                    p(x.a),
                    c as usize as *const c_void,
                    1,
                    0,
                    adjusted.m[0][3],
                    adjusted.m[1][3],
                    0.0,
                )
            };
            0
        }
        // the counted objects' Reference and Dereference (a class, an effect: UReferenceCounter's, by kind; a unit:
        // RTSUnit's)
        EE_UNITS_UC_EFFECT_REFERENCE | EE_UNITS_UC_R_CLASS_REFERENCE => {
            // SAFETY: a live counted object the body holds
            unsafe { ee_base::util::refcount::reference(x.a as usize as *mut c_void) };
            0
        }
        EE_UNITS_UC_R_CLASS_DEREFERENCE | EE_UNITS_UC_CLASS_DEREFERENCE | EE_UNITS_UC_EFFECT_DEREFERENCE => {
            // SAFETY: a live counted object the body holds a reference to
            unsafe { ee_base::util::refcount::release(x.a as usize as *mut c_void) };
            0
        }
        EE_UNITS_UC_REFERENCE => {
            // SAFETY: a live unit
            unsafe { crate::units::cu_fwd_view::unit_reference(x.a) };
            0
        }
        EE_UNITS_UC_DEREFERENCE => {
            // SAFETY: a live unit the body holds a reference to
            unsafe { crate::units::cu_fwd_view::unit_dereference(x.a) };
            0
        }
        // the world's map: the ground point of f, the mesh's height at f's x and y or at the vertex (b, c) (CreateUnit's
        // map, which may be one being made, stays the C++ host's)
        EE_UNITS_UCG_GROUND_POINT | EE_UNITS_UCS_GROUND_POINT => {
            let mut out = [0.0f32; 3];
            // SAFETY: the C++ map read into a local
            unsafe { ee_units_pm_host_ground_point(f[0], f[1], f[2], out.as_mut_ptr()) };
            f[..3].copy_from_slice(&out);
            0
        }
        EE_UNITS_UCG_MESH_Z | EE_UNITS_UCB_MESH_Z => {
            // SAFETY: the C++ map read
            f[0] = unsafe { ee_units_pm_host_mesh(1, f[0], f[1]) };
            0
        }
        EE_UNITS_UCG_TERRAIN_Z => {
            let map = x.world()?.map()?.handle();
            // SAFETY: the live map
            f[0] = unsafe { ee_units_uu_host_mesh_z(map, b as i32, c as i32) };
            0
        }
        EE_UNITS_UCX_UNLOAD_COST => i64::from(crate::units::ucx_transports::FORTRESS_UNLOAD_COST),
        // `gWorld.mTimeOfDay`
        EE_UNITS_UC_TIME_OF_DAY => {
            f[0] = world_field!(x.world()?.fields(), mTimeOfDay);
            0
        }
        // `*b = unit a's mPhysicalModel.GetLocation()` (the air bodies': `*a = the unit's`)
        EE_UNITS_UC_LOCATION_MATRIX | EE_UNITS_UCB_LOCATION_MATRIX_OF => {
            let m = x.o()?.transform();
            // SAFETY: the body's transformation buffer
            unsafe { *(b as usize as *mut GeTransformation) = GeTransformation { m } };
            0
        }
        EE_UNITS_UCA_LOCATION_MATRIX => {
            let m = x.u()?.transform();
            // SAFETY: the body's transformation buffer
            unsafe { *(x.a as usize as *mut GeTransformation) = GeTransformation { m } };
            0
        }
        // `EEGetRules().mCombat.IsElevationLauncher(b)` (Attacker, Target)
        EE_UNITS_UC_R_ELEVATION_LAUNCHER | EE_UNITS_UC_R_ELEVATION_ATTACKER | EE_UNITS_UC_R_ELEVATION_TARGET => {
            let combat = &crate::tech::civ::rules().combat;
            let list = match op {
                EE_UNITS_UC_R_ELEVATION_LAUNCHER => &combat.elevation_launchers,
                EE_UNITS_UC_R_ELEVATION_ATTACKER => &combat.elevation_attackers,
                _ => &combat.elevation_targets,
            };
            i64::from(list.contains(&(b as c_long as i32)))
        }
        // `class->mLastUnitGoneTime = TMGetTime()`
        EE_UNITS_UC_R_SET_GONE_TIME => {
            let p = crate::units::uc_view::class_mut(&x.cls()?);
            // SAFETY: the class's member
            unsafe { (*p).mLastUnitGoneTime = ee_base::time::ee_time_get() as c_long };
            0
        }
        // unit a's first goal queue's new goal b (goals.rs)
        EE_UNITS_UC_QUEUE_GOAL_ON => {
            crate::units::goals::ee_units_unit_queue_goal(x.a, b as u64, 0);
            0
        }
        // `ee_units_group_contains(theUnit->GetPlayer()->mActiveGroup, theUnit)` (group_host.rs)
        EE_UNITS_UC_GROUP_CONTAINS | EE_UNITS_UC_PLAYER_GROUP_CONTAINS => {
            let group = x.u()?.player()?.active_group_handle();
            // SAFETY: the player's live selection (an EEGroup is its record) and the live unit
            i64::from(unsafe {
                crate::units::group_host::ee_units_group_contains(
                    group as usize as *mut _,
                    x.unit as usize as *mut c_void,
                )
            })
        }
        // a gate's first part's `GetCommandType()` (uc_rest.rs)
        crate::units::uck_dispatch::EE_UNITS_UCK_D_FIRST_PART_COMMAND => {
            let w = crate::units::uc_rest::EE_UNITS_UC_DO_R_FIRST_PART;
            let null = std::ptr::null_mut();
            // SAFETY: the member's call on the live unit
            let first = unsafe {
                crate::units::uc_rest::game::ee_units_uc_rest(w, null, null, x.unit, 0, 0, std::ptr::null_mut())
            };
            // SAFETY: the live first part
            i64::from(unsafe { UnitView::of(x.t, first as u64) }?.command_type())
        }
        // `EECanHeal(theUnit, theOther)` (uu_fill.rs)
        crate::units::uc_rest::EE_UNITS_UC_R_CAN_HEAL => {
            i64::from(crate::units::uu_fill::game::ee_units_lf_can_heal(x.unit, x.a) != 0)
        }
        // the registered unit types (uc_rest.rs): `sUnitTypes.push_back(b)`; sorted by their classes' names (the
        // language strings of `mNameStringID`, missing ones empty)
        crate::units::uc_rest::EE_UNITS_UC_R_TYPES_PUSH => {
            crate::units::uc_rest::unit_types_push(b as c_ulong as u32);
            0
        }
        EE_UNITS_UC_SORT_TYPES => {
            crate::units::uc_rest::unit_types_sort(|t| {
                let id = crate::world::ClassView::by_index(x.t, t as usize)
                    .map_or(0, |c| world_field!(c.fields(), mNameStringID));
                ee_base::util::strings::resource_string(id as u16).unwrap_or("").as_bytes().to_vec()
            });
            0
        }
        // the unit's model's animation state b (its record's arrays: `GetModel()->mLoops[b]` ..)
        EE_UNITS_UC_MODEL_LOOPS
        | EE_UNITS_UC_MODEL_SPEED_SCALED
        | EE_UNITS_UC_MODEL_SHARES_FRAMES
        | EE_UNITS_UC_MODEL_HOLD_TIME
        | EE_UNITS_UC_MODEL_START_FRAME
        | EE_UNITS_UC_MODEL_LAST_FRAME
        | EE_UNITS_UC_MODEL_FRAME_COUNT
        | EE_UNITS_UC_MODEL_FRAME_TIME
        | EE_UNITS_UC_MODEL_SOUND1_FRAME
        | EE_UNITS_UC_MODEL_SOUND2_FRAME => {
            use std::ptr::addr_of;
            let g = crate::units::rec::graphic(unit_model(x)?);
            // SAFETY: the unit's live model's record; the C++ subscripts had no check either
            unsafe {
                match op {
                    EE_UNITS_UC_MODEL_LOOPS => i64::from(crate::units::rec::item(addr_of!((*g).mLoops), b)),
                    EE_UNITS_UC_MODEL_SPEED_SCALED => {
                        i64::from(crate::units::rec::item(addr_of!((*g).mIsSpeedScaled), b))
                    }
                    EE_UNITS_UC_MODEL_SHARES_FRAMES => {
                        i64::from(crate::units::rec::item(addr_of!((*g).mSharesFrames), b))
                    }
                    EE_UNITS_UC_MODEL_HOLD_TIME => crate::units::rec::item(addr_of!((*g).mHoldTimes), b) as u64 as i64,
                    EE_UNITS_UC_MODEL_START_FRAME => {
                        crate::units::rec::item(addr_of!((*g).mStartFrames), b) as u64 as i64
                    }
                    EE_UNITS_UC_MODEL_LAST_FRAME => {
                        crate::units::rec::item(addr_of!((*g).mLastFrames), b) as u64 as i64
                    }
                    EE_UNITS_UC_MODEL_FRAME_COUNT => {
                        crate::units::rec::item(addr_of!((*g).mFrameCounts), b) as u64 as i64
                    }
                    EE_UNITS_UC_MODEL_FRAME_TIME => {
                        crate::units::rec::item(addr_of!((*g).mFrameTimes), b) as u64 as i64
                    }
                    EE_UNITS_UC_MODEL_SOUND1_FRAME => {
                        crate::units::rec::item(addr_of!((*g).mSound1Frames), b) as u64 as i64
                    }
                    _ => crate::units::rec::item(addr_of!((*g).mSound2Frames), b) as u64 as i64,
                }
            }
        }
        // effect a's `static_cast<unsigned long>(mKind)` (its record); sound a's `mSampleID`
        EE_UNITS_UC_EFFECT_KIND => {
            let at = x.a as usize + crate::world::layout::layout().graphic_effect_fields as usize;
            // SAFETY: the live effect's record
            unsafe { (*(at as *const ee_data::tables::EeDataGraphicEffectFields)).mKind as c_ulong as u64 as i64 }
        }
        EE_UNITS_UC_SAMPLE_ID => {
            let at = x.a as usize + crate::world::layout::layout().sound_sample_id as usize;
            // SAFETY: the live sound object's member
            unsafe { *(at as *const c_ulong) as u64 as i64 }
        }
        // tile a's `GetHeight()`
        crate::units::uca_air::EE_UNITS_UCA_TILE_HEIGHT_OF => {
            // SAFETY: the live tile the body found
            f[0] = unsafe { crate::world::TileView::of(x.t, x.a) }?.height();
            0
        }
        // `gUIManager->mInScenarioEditor && !gWorld.mGameScreenActive`
        crate::units::ucb_gate::EE_UNITS_UCB_IN_EDITOR => {
            extern "C" {
                // ee_game's (screens ui_objects.rs): `gUIManager->mInScenarioEditor`
                #[link_name = "ee_screens_ui_in_scenario_editor"]
                fn g_in_scenario_editor() -> bool;
            }
            // SAFETY: ee_game's read of the UI manager's record (false without one)
            i64::from(unsafe { g_in_scenario_editor() } && !x.world()?.game_screen_active())
        }
        // `gUnitClassTable[b] = class a`
        crate::units::uc_rest::EE_UNITS_UC_R_TABLE_SET => {
            // SAFETY: CreateUnitClasses' slot b of the sized table
            unsafe { crate::world::view::class_table_set(b as usize, x.a) };
            0
        }
        // the unit utilities' bodies (uu_body.rs) the C++ statements called: EEMovePassengers(a, unit, false),
        // EEGetHelicopterPriestDestination(unit, f), EEFindTargetNear(unit, b, c, f0), EEConvertUnit(a, the unit's
        // player id, true) / EEConvertUnit(unit, 0, false)
        EE_UNITS_UC_MOVE_PASSENGERS
        | crate::units::uc_rest::EE_UNITS_UC_R_PRIEST_DESTINATION
        | crate::units::uca_air::EE_UNITS_UCA_FIND_TARGET_NEAR
        | crate::units::ucp_people::EE_UNITS_UCP_CONVERT_UNIT
        | crate::units::uca_air::EE_UNITS_UCA_CONVERT => {
            use crate::units::uu_body::*;
            let (what, a, bb, cc, dd, ee) = match op {
                EE_UNITS_UC_MOVE_PASSENGERS => (EE_UNITS_UB_DO_MOVE_PASSENGERS, x.a, x.unit, 0, 0, 0),
                crate::units::uc_rest::EE_UNITS_UC_R_PRIEST_DESTINATION => {
                    (EE_UNITS_UB_DO_HELICOPTER_PRIEST_DESTINATION, x.unit, f.as_mut_ptr() as usize as u64, 0, 0, 0)
                }
                crate::units::uca_air::EE_UNITS_UCA_FIND_TARGET_NEAR => (
                    EE_UNITS_UB_DO_FIND_TARGET_NEAR,
                    x.unit,
                    0,
                    b as c_long as i64,
                    c as c_long as i64,
                    i64::from(f[0].to_bits()),
                ),
                crate::units::ucp_people::EE_UNITS_UCP_CONVERT_UNIT => {
                    (EE_UNITS_UB_DO_CONVERT_UNIT, x.a, 0, i64::from(x.u()?.player()?.id()), 1, 0)
                }
                _ => (EE_UNITS_UB_DO_CONVERT_UNIT, x.unit, 0, 0, 0, 0),
            };
            // SAFETY: the bodies' entry point on the live units the member handed over
            unsafe { game::ee_units_ub_body(what, a, bb, cc, dd, ee) }
        }
        // `theUnit->GetCargo(b)` (its Rust array, unchecked as the C++)
        EE_UNITS_UC_CARGO_AT => {
            // SAFETY: the live complex unit's cargo array
            unsafe { *(*crate::units::rec::complex(x.unit)).mCargo.mData.offset(b as isize) as usize as i64 }
        }
        // the unit's epoch's removal media (the rules): the effects' count, the pitch offset, the thunder interval
        crate::units::ucp_people::EE_UNITS_UCP_REMOVAL_EFFECT_COUNT => {
            unit_epoch_media(x)?.removal_effects.len() as i64
        }
        crate::units::ucp_people::EE_UNITS_UCP_REMOVAL_PITCH_OFFSET => {
            f[0] = unit_epoch_media(x)?.removal_pitch_offset;
            0
        }
        crate::units::ucp_people::EE_UNITS_UCP_THUNDER_EVERY => i64::from(unit_epoch_media(x)?.removal_thunder_every),
        // ProduceUnit's tile line: from unit a's tile to (b, c), both ends, thin (EEGetTileLine; uu_line.rs)
        EE_UNITS_UC_LINE_RESET => {
            LINE.with(|l| l.borrow_mut().clear());
            0
        }
        EE_UNITS_UC_TILE_LINE => {
            let (tx, ty) = x.o()?.tile_xy();
            let mut h = crate::units::uu_line::game_host();
            let line =
                crate::units::uu_line::tile_line_recorded(&mut h, tx as i32, ty as i32, b as i32, c as i32, true, true);
            LINE.with(|l| *l.borrow_mut() = line.iter().map(|&(x, y)| [x, y]).collect());
            0
        }
        EE_UNITS_UC_LINE_LEN => LINE.with(|l| l.borrow().len() as i64),
        EE_UNITS_UC_LINE_X => LINE.with(|l| l.borrow().get(b as usize).map_or(0, |t| i64::from(t[0]))),
        EE_UNITS_UC_LINE_Y => LINE.with(|l| l.borrow().get(b as usize).map_or(0, |t| i64::from(t[1]))),
        // the gate bodies' lists (ucb_gate.rs): Rust's, a handle the list's address
        EE_UNITS_UCB_UNITS_VEC => gate_units(b as usize) as i64,
        EE_UNITS_UCB_TILES_VEC => TILE_LISTS.with(|l| l[b as usize].as_ptr() as usize as i64),
        // SAFETY (the list statements): the handles are the gate bodies' lists, used one at a time
        EE_UNITS_UCB_UNITS_SIZE => unsafe { unit_list(x.a) }.len() as i64,
        EE_UNITS_UCB_UNITS_AT => (unsafe { unit_list(x.a) })[b as usize] as i64,
        EE_UNITS_UCB_UNITS_CLEAR => {
            unsafe { unit_list(x.a) }.clear();
            0
        }
        EE_UNITS_UCB_GATE_TILES_CLEAR => {
            unsafe { tile_list(x.a) }.clear();
            0
        }
        EE_UNITS_UCB_TILES_SIZE => unsafe { tile_list(x.a) }.len() as i64,
        EE_UNITS_UCB_TILE_X => i64::from(unsafe { tile_list(x.a) }[b as usize][0]),
        EE_UNITS_UCB_TILE_Y => i64::from(unsafe { tile_list(x.a) }[b as usize][1]),
        EE_UNITS_UCB_WALL_GATE_TILES => {
            crate::units::ucn_noted::wall_gate_tiles_into(b as i32, (b >> 32) as i32, c as i32, unsafe {
                tile_list(x.a)
            });
            0
        }
        EE_UNITS_UCB_UNITS_ON => {
            let tiles = unsafe { tile_list(x.a) }.clone();
            crate::units::uu_ffi::units_on(&tiles, unsafe { unit_list(b as u64) });
            0
        }
        EE_UNITS_UCB_UNITS_OF_TYPE_ON_TILES => {
            let tiles = unsafe { tile_list(x.a) }.clone();
            crate::units::uu_ffi::units_of_type_on_tiles(&tiles, b as i32, unsafe { unit_list(c as u64) });
            0
        }
        EE_UNITS_UCB_PLAYER_UNITS_OF_TYPE => {
            crate::units::uu_ffi::player_units_of_type(b as i32, c as i32, unsafe { unit_list(x.a) });
            0
        }
        EE_UNITS_UCB_RING => {
            *unsafe { tile_list(x.a) } = crate::units::uu_ffi::square_ring_tiles(b as i32, (b >> 32) as i32, c as i32);
            0
        }
        EE_UNITS_UCB_TILES_LEVEL => i64::from(crate::units::ucn_noted::tiles_level(unsafe { tile_list(x.a) })),
        // a C++ tile vector's (a building's surrounding tiles): `clear()`, `size()`, and EESortUnique's sort (MSVC's
        // `std::sort` with U2DPoint's `<`: the lower y, then the larger x) and `unique`
        EE_UNITS_UCB_TILES_CLEAR | EE_UNITS_UC_R_VEC_TILES_CLEAR => {
            // SAFETY: the body's live vector
            unsafe { crate::units::uu_host::set_tiles(x.a as usize as *mut c_void, &[]) };
            0
        }
        // SAFETY: the body's live vector
        EE_UNITS_UC_R_VEC_TILES_SIZE => {
            unsafe { crate::units::uu_host::tiles_of(x.a as usize as *const c_void) }.len() as i64
        }
        EE_UNITS_UCB_SORT_UNIQUE => {
            let v = x.a as usize as *mut c_void;
            // SAFETY: the body's live vector
            let mut tiles = unsafe { crate::units::uu_host::tiles_of(v) };
            crate::units::msvc_sort::sort_by(&mut tiles, |p, q| p[1] < q[1] || (p[1] == q[1] && p[0] > q[0]));
            tiles.dedup();
            // SAFETY: as above
            unsafe { crate::units::uu_host::set_tiles(v, &tiles) };
            0
        }
        // ResearchTechnology's Bundeswehr test (`GetPower(kCivPowerBundeswehr, ...)`, then the power's technology is
        // node a's first prerequisite)
        EE_UNITS_UCP_GET_BUNDESWEHR => i64::from(bundeswehr().is_some()),
        EE_UNITS_UCP_POWER_IS_PREREQUISITE => i64::from(
            bundeswehr().unwrap_or_default().mTechnology as c_long
                == crate::units::tech_cases::node_prerequisite1(x.a as usize),
        ),
        _ => return None,
    })
}

//! The unit host's plain reads and stores (the units' lane, round 13): the `EE_UNITS_CU_*` statements of
//! `ee_units_cu_host` (EEComplexUnit.cpp) that only read or write a member of the unit's, another unit's, a class's,
//! a class upgrade's or a player's Rust record (or a pointer member the world layout registers) are answered here,
//! before the game's host is asked ([`cu_view`], from cu_body.rs `Game::cu`). Each answer has the C++ statement's
//! type conversion: a `long` sign-extends, an `unsigned long`, a `uint32_t` or a float's bits zero-extend, a pointer
//! is its address, a `bool` 0 or 1.

use crate::records::{EeRtsWorldFields, EeWorldFields};
use crate::units::atc;
use crate::units::cu_body::*;
use crate::units::cu_cargo::*;
use crate::units::cu_dump::*;
use crate::units::cu_life::*;
use crate::units::cu_misc::*;
use crate::units::cu_more::*;
use crate::units::cu_small::*;
use crate::units::cu_world::*;
use crate::units::eu_body::{EE_UNITS_EU_DO_MOVE_TO, EE_UNITS_EU_DO_SET_HIT_POINTS};
use crate::units::goals;
use crate::units::rec;
use crate::units::u12a_small::*;
use crate::units::uc_is::{EE_UNITS_UC_IS_AIR_BASE, EE_UNITS_UC_IS_TRANSPORT};
use crate::world::layout::{layout, EeWorldLayout};
use crate::world::player_fields::{EeUnitsPlayerFields, EeUnitsPlayerSaved, EeUnitsRtsPlayerFields};
use crate::world::stats_fields::{EeUnitsUnitClassUpgradeFields, EeUnitsUnitClassUpgradeLinks};
use crate::world::unit_arrays::RawArray;
use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
use crate::world::unit_fields::{
    EeCxxOrbital, EeCxxWheel, EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields,
};
use crate::world::WorldRead;
use std::os::raw::{c_long, c_ulong};
use std::ptr::{addr_of, addr_of_mut};

/// `kCivPowerInsurance`
const KCIV_POWER_INSURANCE: i32 = 45;
/// `kGoalBuildRepair` (an `EEUnitGoal`'s `mKind`)
const CU_VIEW_GOAL_BUILD_REPAIR: u8 = 4;
/// `kUnitCategoryAirplane`, `kUnitCategoryPlanetSpaceship`
const CU_VIEW_CATEGORY_AIRPLANE: c_ulong = 3;
const CU_VIEW_CATEGORY_PLANET_SPACESHIP: c_ulong = 34;

/// The record at `object + offset`.
fn at<T>(object: u64, offset: u64) -> *mut T {
    (object as usize + offset as usize) as *mut T
}

/// The pointer member at `object + offset`.
///
/// # Safety
/// The bytes there are a live pointer member.
unsafe fn word(object: u64, offset: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { *at::<usize>(object, offset) as u64 }
}

/// A `bool` member read as its byte (a byte other than 0 or 1 is a C++ `true`).
macro_rules! flag {
    ($record:expr, $field:ident) => {
        *(addr_of!((*$record).$field) as *const u8) != 0
    };
}

/// A pointer as the host's answer (its address).
fn h<T>(p: *mut T) -> i64 {
    p as usize as i64
}

/// `player->mAirTraffic[kind - 1]`
fn player_atc(player: u64, kind: i64) -> *mut crate::units::atc::EeUnitsAtc {
    crate::units::uc_view::player_atc(player, kind) as usize as *mut _
}

fn p(h: u64) -> *mut std::ffi::c_void {
    h as usize as *mut _
}

fn long(v: c_long) -> i64 {
    v as i64
}

fn ulong(v: c_ulong) -> i64 {
    v as u64 as i64
}

fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// The low 32 bits of an `unsigned long` (the C++ `(uint32_t)` cast; a no-op where `long` is 32-bit)
#[allow(clippy::unnecessary_cast)]
fn low32(v: c_ulong) -> u32 {
    v as u32
}

fn float(b: i64) -> f32 {
    f32::from_bits(b as u32)
}

/// Tile `tile`'s visibility count for `player` above `above` or the player's `mSeesAll` (`EETile::IsVisibleTo`: 0,
/// `IsSeenBy`: 1; false for no tile).
pub(crate) fn tile_seen(tile: u64, player: u64, above: u32) -> bool {
    // SAFETY: as above; a live tile and player
    let t = unsafe { crate::world::WorldRead::begin() };
    // SAFETY: as above
    let views = unsafe { (crate::world::view::TileView::of(&t, tile), crate::world::view::PlayerView::of(&t, player)) };
    match views {
        (Some(tile), Some(p)) => tile.visibility(p.id() as usize) > above || p.sees_all(),
        _ => false,
    }
}

/// An `EEOrbital`'s or `EEWheel`'s `mAngle` (ee/EEGraphicObject.h, ee/EEWheel.h: both a model pointer and two
/// floats, the angle last; no vtable).
fn part_angle<T>(part: *mut T) -> *mut f32 {
    (part as usize + std::mem::size_of::<usize>() + std::mem::size_of::<f32>()) as *mut f32
}

thread_local! {
    /// RepairPointers' new turret angles (the C++'s `sRepairTurrets`)
    static REPAIR_TURRETS: std::cell::Cell<*mut f32> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

use crate::world::unit_arrays::{turret_angles_free, turret_angles_new};

/// A unit object's records, by its handle.
#[derive(Clone, Copy)]
struct U(u64, &'static EeWorldLayout);

impl U {
    fn rts(self) -> *mut EeUnitsRtsUnitFields {
        at(self.0, crate::world::heads::RTS_UNIT_FIELDS as u64)
    }
    fn uf(self) -> *mut EeUnitsUnitFields {
        at(self.0, crate::world::heads::UNIT_FIELDS as u64)
    }
    fn cx(self) -> *mut EeUnitsComplexUnitFields {
        at(self.0, crate::world::heads::COMPLEX_UNIT_FIELDS as u64)
    }
    /// # Safety
    /// A live `EEUnit` with a class.
    unsafe fn class(self) -> *mut EeUnitsUnitClassFields {
        // SAFETY: the caller's contract
        at(unsafe { (*self.uf()).mUnitClass } as u64, std::mem::offset_of!(crate::world::UnitClass, fields) as u64)
    }
    /// # Safety
    /// As [`U::class`].
    unsafe fn links(self) -> *mut EeUnitsUnitClassLinks {
        // SAFETY: the caller's contract
        at(unsafe { (*self.uf()).mUnitClass } as u64, std::mem::offset_of!(crate::world::UnitClass, links) as u64)
    }
    /// # Safety
    /// A live `EEUnit` with stats.
    unsafe fn stats(self) -> *mut EeUnitsUnitClassUpgradeFields {
        // SAFETY: the caller's contract
        at(unsafe { (*self.uf()).mStats } as u64, std::mem::offset_of!(crate::world::UnitClassUpgrade, fields) as u64)
    }
    /// # Safety
    /// A live `EEUnit` with stats.
    unsafe fn stats_links(self) -> *mut EeUnitsUnitClassUpgradeLinks {
        // SAFETY: the caller's contract
        at(unsafe { (*self.uf()).mStats } as u64, std::mem::offset_of!(crate::world::UnitClassUpgrade, links) as u64)
    }
    /// `mPlayer` (an `EEPlayer*`)
    ///
    /// # Safety
    /// A live unit.
    unsafe fn player(self) -> u64 {
        // SAFETY: the caller's contract
        unsafe { word(self.0, self.1.unit_player()) }
    }
    /// `mComplexUnit`
    ///
    /// # Safety
    /// A live `EEUnit`.
    unsafe fn complex(self) -> U {
        // SAFETY: the caller's contract
        U(unsafe { (*self.uf()).mComplexUnit } as u64, self.1)
    }
    /// `mCargo.size()`
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn cargo_len(self) -> u64 {
        // SAFETY: the caller's contract
        unsafe { (*self.cx()).mCargo.len() as u64 }
    }
    /// `mCargo[i]`
    ///
    /// # Safety
    /// A live complex unit; `i` below the size.
    unsafe fn cargo(self, i: u64) -> u64 {
        // SAFETY: the caller's contract
        unsafe { (*self.cx()).mCargo.as_slice()[i as usize] as u64 }
    }
    /// `mBuildQueue.size()`
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn queue_len(self) -> u64 {
        // SAFETY: the caller's contract
        unsafe { (*self.cx()).mBuildQueue.len() as u64 }
    }
    /// `&mBuildQueue[i]`
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn entry(self, i: u64) -> u64 {
        // SAFETY: the caller's contract
        unsafe { (*self.cx()).mBuildQueue.mData as u64 + i * self.1.build_entry_stride }
    }
    /// `mCommand ? mCommand->mType : 0`
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn command_type(self) -> i64 {
        // SAFETY: the caller's contract: the action is live while the unit points to it
        unsafe {
            let action = (*self.cx()).mCommand as u64;
            if action == 0 {
                0
            } else {
                i64::from(*at::<u32>(action, self.1.action_type))
            }
        }
    }
    /// `mGoalState` (0: none) and its `mKind`
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn goal_kind(self) -> Option<u8> {
        // SAFETY: the caller's contract: the goal is live while the unit points to it
        unsafe {
            let goal = (*self.cx()).mGoalState as u64;
            (goal != 0).then(|| crate::units::goal_obj::goal_kind_at(goal as usize))
        }
    }
    /// `mPhysicalModel.GetLocation()`'s x, y, z (the transformation's last column)
    ///
    /// # Safety
    /// A live complex unit.
    unsafe fn location(self, i: usize) -> f32 {
        // SAFETY: the caller's contract
        unsafe { (*at::<[[f32; 4]; 4]>(self.0, self.1.complex_location))[i][3] }
    }
}

/// A player's records, by its handle.
#[derive(Clone, Copy)]
struct P(u64);

impl P {
    fn rts(self) -> *mut EeUnitsRtsPlayerFields {
        crate::world::player_fields::rts_of(self.0)
    }
    fn saved(self) -> *mut EeUnitsPlayerSaved {
        crate::world::player_fields::saved_of(self.0)
    }
    fn fields(self) -> *mut EeUnitsPlayerFields {
        crate::world::player_fields::fields_of(self.0)
    }
    /// `mComputerPlayer != NULL`
    ///
    /// # Safety
    /// A live player.
    unsafe fn has_computer(self) -> bool {
        // SAFETY: the caller's contract
        unsafe { !(*crate::world::player_fields::objects_of(self.0)).mComputerPlayer.is_null() }
    }
    /// `mHumanPlayer != NULL`
    ///
    /// # Safety
    /// A live player.
    unsafe fn has_human(self) -> bool {
        // SAFETY: the caller's contract
        unsafe { !(*crate::world::player_fields::objects_of(self.0)).mHumanPlayer.is_null() }
    }
    /// `mEnemies[other's mPlayerID]`
    ///
    /// # Safety
    /// Both live players.
    unsafe fn enemy_of(self, other: P) -> c_ulong {
        // SAFETY: the caller's contract
        unsafe { (*self.saved()).mEnemies[(*other.rts()).mPlayerID as usize] }
    }
}

/// `a->mPlayer->mEnemies[b->mPlayer->GetPlayerID()]` of two units (the players' records in place)
///
/// # Safety
/// Both live units with live players.
pub(crate) unsafe fn units_enemy_state(a: u64, b: u64) -> c_ulong {
    let l = layout();
    // SAFETY: the caller's contract
    unsafe { P(U(a, l).player()).enemy_of(P(U(b, l).player())) }
}

/// `kUnitCategorySubmergedNaval`, `kUnitCategorySeaAnimal`, `kActionUnderAttack`
const CU_VIEW_CATEGORY_SUBMERGED_NAVAL: c_ulong = 10;
const CU_VIEW_CATEGORY_SEA_ANIMAL: c_ulong = 27;
const CU_VIEW_ACTION_UNDER_ATTACK: i64 = 2018;

/// `ee_units_cu_body(what, unit, a, b, c)` (an `EEComplexUnit` member's Rust body); the host's 0
///
/// # Safety
/// `unit` a live complex unit.
unsafe fn body(what: i32, unit: u64, a: i64, b: i64, c: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::cu_body::game::ee_units_cu_body(what, unit as usize as _, a, b, c) };
    0
}

/// `ee_units_cu_small(what, unit, a, b)`; the host's 0
///
/// # Safety
/// As [`body`].
unsafe fn small(what: i32, unit: u64, a: u64, b: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::cu_small::game::ee_units_cu_small(what, unit as usize as _, a as usize as _, b) };
    0
}

/// `ee_units_cu_tiny(what, unit, a, 0, 0, 0, 0, 0)`; the host's 0
///
/// # Safety
/// As [`body`].
unsafe fn tiny(what: i32, unit: u64, a: u64) -> i64 {
    // SAFETY: the caller's contract
    unsafe {
        crate::units::u12a_small::game::ee_units_cu_tiny(what, unit as usize as _, a as usize as _, 0, 0, 0.0, 0.0, 0.0)
    };
    0
}

/// `mIsDisabled && !IsProtected()` of a complex unit (protected: disabled, by reason 0x1a or 0x1c)
///
/// # Safety
/// A live complex unit.
unsafe fn disabled_unprotected(u: U) -> bool {
    // SAFETY: the caller's contract
    unsafe {
        let disabled = flag!(u.cx(), mIsDisabled);
        let reason = (*u.cx()).mDisabledReason;
        disabled && !(disabled && (reason == 0x1a || reason == 0x1c))
    }
}

/// `gWorld.mMap->GetTile(x, y)` (0 off the map or without a map; the arguments as the `unsigned long`s it takes)
pub(crate) fn map_tile(x: i64, y: i64) -> i64 {
    // SAFETY: the statements run on the simulation thread inside the C++ caller's hold of the world
    let t = unsafe { crate::world::view::WorldRead::begin() };
    let ux = x as c_long as c_ulong as u64 as i64;
    let uy = y as c_long as c_ulong as u64 as i64;
    crate::world::view::WorldView::global(&t)
        .and_then(|w| w.map())
        .and_then(|m| m.tile(ux, uy))
        .map_or(0, |tile| tile.handle() as i64)
}

/// `gWorld.mMap` (0: none)
fn world_map() -> u64 {
    // SAFETY: as [`map_tile`]
    unsafe { (*world_rts()).mMap as u64 }
}

/// `gPhysics->mGameTime` (the physics' `long`)
///
/// # Safety
/// The physics exists.
pub(crate) unsafe fn game_time() -> i64 {
    let l = layout();
    // SAFETY: the caller's contract
    unsafe {
        let physics = word(l.physics_pointer, 0);
        long((*at::<crate::units::physics_save::EeUnitsPhysicsSaved>(physics, l.physics_saved)).mGameTime)
    }
}

std::thread_local! {
    /// TakeHit's hit formula answer (the C++ `sHitOut`)
    static CU_VIEW_HIT_OUT: std::cell::Cell<crate::combat::EeCombatHitPointsOut> =
        const { std::cell::Cell::new(crate::combat::EeCombatHitPointsOut { hit_points: 0, badly_hurt: 0 }) };
}

/// The answer of `ee_units_cu_host`'s statement `op` when it is a plain record read or store (None: the game's
/// host answers it).
///
/// # Safety
/// As the host's: `unit` is the live complex unit of the body (0 for the pool's statements), `a` the statement's
/// object, on the simulation thread inside the C++ member that handed over the unit.
pub(crate) unsafe fn cu_view(op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    let l = layout();
    let u = U(unit, l);
    let o = U(a, l);
    // the host's `theClass`: the class `a`, else the unit's
    let class = |_l: &EeWorldLayout| -> *mut EeUnitsUnitClassFields {
        if a != 0 {
            at(a, std::mem::offset_of!(crate::world::UnitClass, fields) as u64)
        } else {
            // SAFETY: the unit's class (the host's preamble reads it too)
            unsafe { u.class() }
        }
    };
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            // units round 17 (fork A): the math members are the record's (cu_dump.rs, cu_life.rs, cu_misc.rs)
            EE_UNITS_CU_DUMP_ANGULAR_VELOCITY => {
                let v = (*u.cx()).mAngularVelocity;
                f[0] = match b {
                    0 => v.yaw,
                    1 => v.pitch,
                    _ => v.roll,
                };
                0
            }
            EE_UNITS_CU_DUMP_PROJECTILE_START => {
                let v = (*u.cx()).mProjectileStart;
                f[0] = match b {
                    0 => v.x,
                    1 => v.y,
                    _ => v.z,
                };
                0
            }
            EE_UNITS_CU_TIME_WARP_COLOR => {
                // `SetColor(kTimeWarpColor)`
                (*u.cx()).mColor = ee_base::math::types::GeColor { red: 0.2, green: 0.2, blue: 1.0 };
                0
            }
            EE_UNITS_CU_COPY_PROJECTILE_START => {
                (*u.cx()).mProjectileStart = (*o.cx()).mProjectileStart;
                0
            }
            EE_UNITS_CU_COPY_ANGULAR_VELOCITY => {
                (*u.cx()).mAngularVelocity = (*o.cx()).mAngularVelocity;
                0
            }
            EE_UNITS_CU_COPY_ORIENTATION => {
                (*u.cx()).mOrientation = (*o.cx()).mOrientation;
                0
            }
            EE_UNITS_CU_COPY_CONTACT_LOCATION => {
                (*u.cx()).mInitialContactLocation = (*o.cx()).mInitialContactLocation;
                0
            }
            EE_UNITS_CU_COPY_LAST_MAP_POSITION => {
                (*u.cx()).mLastMapPosition = (*o.cx()).mLastMapPosition;
                0
            }
            EE_UNITS_CU_COPY_U0DC => {
                (*u.cx()).mU0DC = (*o.cx()).mU0DC;
                0
            }
            EE_UNITS_CU_RESET_LAST_MAP_POSITION => {
                (*u.cx()).mLastMapPosition = ee_base::math::types::Ge3DPoint::default();
                0
            }
            EE_UNITS_CU_RESET_U0DC_X => {
                (*u.cx()).mU0DC.x = -10000.0;
                0
            }
            EE_UNITS_CU_RESET_U0DC_Y => {
                (*u.cx()).mU0DC.y = -10000.0;
                0
            }
            EE_UNITS_CU_RESET_PROJECTILE_START => {
                (*u.cx()).mProjectileStart = ee_base::math::types::Ge3DPoint::default();
                0
            }
            EE_UNITS_CU_RESET_PITCH => {
                (*u.cx()).mAngularVelocity.pitch = 0.0;
                0
            }
            EE_UNITS_CU_RESET_YAW => {
                (*u.cx()).mAngularVelocity.yaw = 0.0;
                0
            }
            EE_UNITS_CU_RESET_ROLL => {
                (*u.cx()).mAngularVelocity.roll = 0.0;
                0
            }
            EE_UNITS_CU_RESET_ORIENTATION => {
                (*u.cx()).mOrientation = (*u.cx()).mAngularVelocity;
                0
            }
            EE_UNITS_CU_RESET_BLUE => {
                (*u.cx()).mColor.blue = 1.0;
                0
            }
            EE_UNITS_CU_RESET_GREEN => {
                (*u.cx()).mColor.green = 1.0;
                0
            }
            EE_UNITS_CU_RESET_RED => {
                (*u.cx()).mColor.red = 1.0;
                0
            }
            // units round 16 (fork C): the air traffic calls on the unit's player's controller
            EE_UNITS_CU_ATC_REMOVE_AIRPORT => {
                atc::ee_units_atc_remove_airport(player_atc(u.player(), b), p(unit));
                0
            }
            EE_UNITS_CU_ATC_REMOVE_CARGO => {
                atc::host_remove_cargo_weight(player_atc(u.player(), b), p(unit));
                0
            }
            EE_UNITS_CU_ATC_ADD_AIRPORT => {
                atc::host_add_airport(player_atc(u.player(), b), p(unit));
                0
            }
            EE_UNITS_CU_PART_ATC_ADD_AIRPORT => {
                atc::host_add_airport(player_atc(b as u64, c), p(a));
                0
            }
            EE_UNITS_CU_ATC_CARGO => {
                let kind = long((*class(l)).mAirTrafficType);
                (*player_atc(u.player(), kind)).cargo(b as i32) as i64
            }
            EE_UNITS_CU_ATC_CLEAR_AIRPORT_QUEUE => {
                let kind = long((*u.class()).mAirTrafficType);
                atc::host_clear_airport_queue(player_atc(u.player(), kind), p(unit), b as u32 as c_long);
                0
            }
            // units round 16 (fork B): `EEIsLineToUnitBlocked(a, unit, &b->unit, &b->x, &b->y)`
            EE_UNITS_CU_LINE_FROM_BLOCKED => {
                let out = b as usize as *mut c_long;
                let blocked = crate::units::uu_line::game::ee_units_lf_line_blocked(
                    a,
                    unit,
                    b as usize as *mut u64,
                    out.byte_add(std::mem::size_of::<usize>()),
                    out.byte_add(std::mem::size_of::<usize>()).add(1),
                );
                i64::from(blocked != 0)
            }
            // units round 14: the bodies' own copies of a transformation (Init's placement), IsNextToTile's rings
            // into the body's tiles, Kill's insurance power record (were C++ scratch statics)
            EE_UNITS_CU_TRANSFORMATION_COPY => {
                *(b as usize as *mut [[f32; 4]; 4]) = *(a as usize as *const [[f32; 4]; 4]);
                0
            }
            EE_UNITS_CU_SCRATCH_SQUARE_RING | EE_UNITS_CU_SCRATCH_RING_CORNERS => {
                #[allow(clippy::unnecessary_cast)] // `c_long` is 64 bits off Windows
                let (x, y) = ((*u.rts()).mTileX as i32, (*u.rts()).mTileY as i32);
                #[allow(clippy::unnecessary_cast)] // `c_long` is 64 bits off Windows
                let size = (*u.class()).mTileSize as i32;
                *(b as usize as *mut Vec<crate::units::uu_tiles::Tile>) = if op == EE_UNITS_CU_SCRATCH_SQUARE_RING {
                    crate::units::uu_ffi::square_ring(x, y, size, size, true)
                } else {
                    crate::units::uu_ffi::ring_corners(0, x, y, size, size, true)
                };
                0
            }
            EE_UNITS_CU_GET_INSURANCE => {
                let found = crate::tech::civ::tables().power(KCIV_POWER_INSURANCE).copied();
                *(b as usize as *mut crate::tech::civ::EeTechCivPower) = found.unwrap_or_default();
                i64::from(found.is_some())
            }
            // units round 14: CanReachTile's destination (the tile's corner and height, into f) and
            // attach point (unused: the C++ statics until then)
            EE_UNITS_CU_SET_DESTINATION => {
                let tile = map_tile(b, c);
                if tile == 0 {
                    return None;
                }
                f[0] = b as c_long as f32;
                f[1] = c as c_long as f32;
                f[2] = crate::world::map::tile_mut(tile as u64).map_or(0.0, |t| t.height());
                0
            }
            EE_UNITS_CU_APPROACH_ATTACH => {
                crate::units::uu_fill::game::ee_units_lf_attach_point(unit, &mut [0.0; 3]);
                0
            }
            // the unit's own members
            EE_UNITS_CU_T_WEAPON_TAG => i64::from(low32((*u.cx()).mWeaponTagPoint)),
            EE_UNITS_CU_T_SET_OWNER_FIELD => {
                (*u.cx()).mOwner = a as usize as _;
                0
            }
            EE_UNITS_CU_S_HAS_SOUND => i64::from(!(*u.cx()).mSound.is_null()),
            EE_UNITS_CU_S_SET_SOUND => {
                (*u.cx()).mSound = a as usize as _;
                0
            }
            EE_UNITS_CU_S_HEAL_EFFECT_NONE => i64::from((*u.cx()).mHealEffect.mValue == u32::MAX),
            EE_UNITS_CU_S_CLEAR_HEAL_EFFECT | EE_UNITS_CU_RESET_HEAL_EFFECT => {
                (*u.cx()).mHealEffect.mValue = u32::MAX;
                0
            }
            EE_UNITS_CU_CONVERSION_IS_NONE => i64::from((*u.cx()).mConversionEffect.mValue == u32::MAX),
            EE_UNITS_CU_RESET_CONVERSION_EFFECT => {
                (*u.cx()).mConversionEffect.mValue = u32::MAX;
                0
            }
            EE_UNITS_CU_FIRE_EFFECT => i64::from((*u.cx()).mFireEffect.mValue),
            EE_UNITS_CU_CLEAR_FIRE_EFFECT | EE_UNITS_CU_RESET_FIRE_EFFECT => {
                (*u.cx()).mFireEffect.mValue = 0;
                0
            }
            EE_UNITS_CU_S_SET_INVALID => {
                *(addr_of!((*u.rts()).mIsValid) as *mut u8) = 0;
                0
            }
            EE_UNITS_CU_HIT_POINTS | EE_UNITS_CUM_HIT_POINTS => long((*u.uf()).mHitPoints),
            EE_UNITS_CU_PREVIOUS_PART => h((*u.cx()).mPreviousPart),
            EE_UNITS_CU_NEXT_PART => h((*u.cx()).mNextPart),
            EE_UNITS_CU_IS_BUILT | EE_UNITS_CUM_IS_BUILT => i64::from(flag!(u.cx(), mIsBuilt)),
            EE_UNITS_CU_LAST_ATTACKER => h((*u.cx()).mLastAttacker),
            EE_UNITS_CU_CLEAR_LAST_ATTACKER => {
                (*u.cx()).mLastAttacker = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_OWNER => h((*u.cx()).mOwner),
            EE_UNITS_CU_CLEAR_OWNER => {
                (*u.cx()).mOwner = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_HOLDER => h((*u.cx()).mHolder),
            EE_UNITS_CU_CLEAR_HOLDER_FIELD => {
                (*u.cx()).mHolder = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_CONTAINER => h((*u.cx()).mContainer),
            EE_UNITS_CU_CLEAR_CONTAINER => {
                (*u.cx()).mContainer = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_CLEAR_GOAL_STATE => {
                (*u.cx()).mGoalState = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_CLEAR_ACTIVE_GOAL => {
                (*u.cx()).mActiveGoal = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_CURRENT_RESEARCH => long((*u.cx()).mCurrentResearch),
            EE_UNITS_CU_SET_CURRENT_RESEARCH => {
                (*u.cx()).mCurrentResearch = b as c_long;
                0
            }
            EE_UNITS_CU_SOUND => h((*u.cx()).mSound),
            EE_UNITS_CU_CLEAR_SOUND => {
                (*u.cx()).mSound = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_PATROL_GROUP => (*u.cx()).mPatrolGroup as usize as i64,
            EE_UNITS_CU_CLEAR_PATROL_GROUP => {
                (*u.cx()).mPatrolGroup = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_SET_PATROL_GROUP_FIELD => {
                (*u.cx()).mPatrolGroup = a as usize as *mut _;
                0
            }
            EE_UNITS_CU_CLEAR_PREVIOUS_PART => {
                (*u.cx()).mPreviousPart = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_CLEAR_NEXT_PART => {
                (*u.cx()).mNextPart = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_HOME_BASE => h((*u.cx()).mHomeBase),
            EE_UNITS_CU_CLEAR_HOME_BASE => {
                (*u.cx()).mHomeBase = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_MINE => h((*u.cx()).mMine),
            EE_UNITS_CU_CLEAR_MINE => {
                (*u.cx()).mMine = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_FOUNDATION_FIELD => i64::from(flag!(u.cx(), mIsFoundation)),
            EE_UNITS_CU_CLEAR_FOUNDATION => {
                (*u.cx()).mIsFoundation = false;
                0
            }
            EE_UNITS_CU_SET_FOUNDATION => {
                (*u.cx()).mIsFoundation = b != 0;
                0
            }
            EE_UNITS_CU_SET_PRODUCTION_TIME => {
                (*u.cx()).mProductionTime = b as c_long;
                0
            }
            EE_UNITS_CU_HAS_COMMAND => i64::from(!(*u.cx()).mCommand.is_null()),
            EE_UNITS_CU_COMMAND_TYPE | EE_UNITS_CU_COMMAND_KIND => u.command_type(),
            EE_UNITS_CU_ANIMATION => ulong((*u.cx()).mAnimation),
            EE_UNITS_CU_SET_ANIMATION_FIELD => {
                (*u.cx()).mAnimation = b as c_long as c_ulong;
                0
            }
            EE_UNITS_CU_CLEAR_ANIMATION_TIME => {
                (*u.cx()).mAnimationTime = 0;
                0
            }
            EE_UNITS_CU_SET_PAUSED => {
                (*u.cx()).mIsAnimationPaused = b != 0;
                0
            }
            EE_UNITS_CU_PM_FRAME => long(*at::<c_ulong>(unit, l.complex_frame) as c_long),
            EE_UNITS_CU_DUMP_FRAME => ulong(*at::<c_ulong>(unit, l.complex_frame)),
            EE_UNITS_CU_PLAYER => u.player() as i64,
            EE_UNITS_CU_HAS_PLAYER => i64::from(u.player() != 0),
            EE_UNITS_CU_LOCATION_X => bits(u.location(0)),
            EE_UNITS_CU_LOCATION_Y => bits(u.location(1)),
            EE_UNITS_CU_QUEUE_SIZE | EE_UNITS_CUM_BUILD_QUEUE_SIZE => u.queue_len() as i64,
            EE_UNITS_CU_QUEUE_EMPTY => i64::from(u.queue_len() == 0),
            EE_UNITS_CU_QUEUE_FRONT_TECHNOLOGY => long(*at::<c_long>(u.entry(0), l.build_entry_technology)),
            EE_UNITS_CU_QUEUE_FRONT_FLAG => long(*at::<c_long>(u.entry(0), l.build_entry_flag)),
            EE_UNITS_CU_QUEUE_BACK_TECHNOLOGY => {
                long(*at::<c_long>(u.entry(u.queue_len().wrapping_sub(1)), l.build_entry_technology))
            }
            EE_UNITS_CU_QUEUE_TECHNOLOGY_AT => long(*at::<c_long>(u.entry(b as u64), l.build_entry_technology)),
            EE_UNITS_CU_QUEUE_SET_TECHNOLOGY_AT => {
                *at::<c_long>(u.entry(b as u64), l.build_entry_technology) = c as c_long;
                0
            }
            EE_UNITS_CU_CARGO_ROOM => long((*u.cx()).mCargoRoom),
            EE_UNITS_CU_SET_CARGO_ROOM => {
                (*u.cx()).mCargoRoom = b as c_long;
                0
            }
            EE_UNITS_CU_GARRISON_COUNT => long((*u.cx()).mGarrisonCount),
            EE_UNITS_CU_SET_GARRISON_COUNT => {
                (*u.cx()).mGarrisonCount = b as c_long;
                0
            }
            EE_UNITS_CU_GARRISON_POPULATION => long((*u.cx()).mGarrisonPopulation),
            EE_UNITS_CU_SET_GARRISON_POPULATION => {
                (*u.cx()).mGarrisonPopulation = b as c_long;
                0
            }
            EE_UNITS_CU_CARGO_COUNT | EE_UNITS_CU_CARGO_SIZE | EE_UNITS_CU_NUM_CARGO_UNITS => u.cargo_len() as i64,
            EE_UNITS_CU_CARGO_AT => u.cargo(b as c_ulong as u64) as i64,
            EE_UNITS_CU_CARGO_ID_AT => ulong((*U(u.cargo(b as c_ulong as u64), l).rts()).mUnitID),
            EE_UNITS_CU_TILE_X_FIELD | EE_UNITS_CU_GET_TILE_X => long((*u.rts()).mTileX),
            EE_UNITS_CU_TILE_Y => long((*u.rts()).mTileY),
            EE_UNITS_CU_DUMP_TILE => long(if b == 0 { (*u.rts()).mTileX } else { (*u.rts()).mTileY }),
            EE_UNITS_CU_DUMP_COLLISION_TILE => {
                long(if b == 0 { (*u.cx()).mCollisionTile.mX } else { (*u.cx()).mCollisionTile.mY })
            }
            EE_UNITS_CU_RESET_COLLISION_TILE_X => {
                (*u.cx()).mCollisionTile.mX = -10000;
                0
            }
            EE_UNITS_CU_RESET_COLLISION_TILE_Y => {
                (*u.cx()).mCollisionTile.mY = -10000;
                0
            }
            EE_UNITS_CU_COLLISION_STATE => i64::from((*u.cx()).mCollisionState),
            EE_UNITS_CU_TILE | EE_UNITS_CU_TILE_POINTER => word(unit, l.unit_tile()) as i64,
            // units round 15: a goal's kind (its Rust record), the parts' arrays handed over
            EE_UNITS_CU_GOAL_KIND_OF => i64::from(crate::units::goal_obj::goal_kind_at(a as usize)),
            // units round 16: a tech node's and its data's members, a model's (graphic object's) frames by state
            EE_UNITS_CU_NODE_MAKES_UNIT => rec::flag(addr_of!((*rec::node_data(a)).mMakesUnit)),
            EE_UNITS_CU_NODE_UNIT_CLASS | EE_UNITS_CU_NODE_CLASS_INDEX => long((*rec::node_data(a)).mUnitClass),
            EE_UNITS_CU_NODE_KIND => long((*rec::node_data(a)).mKind),
            EE_UNITS_CU_NODE_ALLOWED => rec::flag(addr_of!((*rec::node(a)).mIsAllowed)),
            EE_UNITS_CU_SET_NODE_ALLOWED => {
                (*rec::node(a)).mIsAllowed = b != 0;
                0
            }
            EE_UNITS_CU_MODEL_START_FRAME => long(rec::item(addr_of!((*rec::graphic(a)).mStartFrames), b) as c_long),
            EE_UNITS_CU_MODEL_LAST_FRAME => long(rec::item(addr_of!((*rec::graphic(a)).mLastFrames), b) as c_long),
            EE_UNITS_CU_MODEL_SOUND1_FRAME => long(rec::item(addr_of!((*rec::graphic(a)).mSound1Frames), b) as c_long),
            EE_UNITS_CU_MODEL_SOUND2_FRAME => long(rec::item(addr_of!((*rec::graphic(a)).mSound2Frames), b) as c_long),
            EE_UNITS_CU_GRAPHIC_START_FRAME => ulong(rec::item(addr_of!((*rec::graphic(a)).mStartFrames), b)),
            EE_UNITS_CU_GRAPHIC_FRAME_COUNT => ulong(rec::item(addr_of!((*rec::graphic(a)).mFrameCounts), b)),
            EE_UNITS_CU_GRAPHIC_LAST_FRAME => ulong(rec::item(addr_of!((*rec::graphic(a)).mLastFrames), b)),
            // units round 15 (fork D): the cases that were one call of a Rust body
            EE_UNITS_CU_S_SET_HOLDER_OF => body(EE_UNITS_CU_DO_SET_HOLDER, a, unit as i64, 0, 0),
            EE_UNITS_CU_CONTAINER_RELEASE => {
                body(EE_UNITS_CU_DO_RELEASE_CARGO, h((*u.cx()).mContainer) as u64, unit as i64, 0, 0)
            }
            EE_UNITS_CU_CONTACT_REMOVE_THIS => {
                body(EE_UNITS_CU_DO_REMOVE_CONTACT_UNIT, word(a, l.contact_node_data), unit as i64, 0, 0)
            }
            EE_UNITS_CU_REPLACE_CARGO_WITH_THIS => {
                body(EE_UNITS_CU_DO_REPLACE_CARGO, a, b as u64 as i64, unit as i64, 0)
            }
            EE_UNITS_CUM_QUEUE_UNCAPTURED => {
                body(EE_UNITS_CU_DO_QUEUE_RESEARCH, unit, b as c_long as i64, i64::from(c != 0), 0)
            }
            EE_UNITS_CU_CREATE_DEATH_UNIT => {
                crate::units::uc_body::game::ee_units_uc_body(
                    crate::units::uc_body::EE_UNITS_UC_DO_CREATE_DEATH_UNIT,
                    (*u.uf()).mUnitClass as *mut _,
                    unit as usize as *mut _,
                );
                0
            }
            EE_UNITS_CU_CARGO_ADDED | EE_UNITS_CU_CARGO_REMOVED | EE_UNITS_CU_CARGO_UNLOADED => {
                use crate::units::cls_dispatch::*;
                let (row, flag) = match op {
                    EE_UNITS_CU_CARGO_ADDED => (EE_UNITS_BODY_CARGO_ADDED, i64::from(b != 0)),
                    EE_UNITS_CU_CARGO_REMOVED => (EE_UNITS_BODY_CARGO_REMOVED, 0),
                    _ => (EE_UNITS_BODY_CARGO_UNLOADED, 0),
                };
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    row,
                    (*u.uf()).mUnitClass as *mut _,
                    unit as usize as *mut _,
                    a,
                    flag,
                    0,
                    std::ptr::null_mut(),
                );
                0
            }
            EE_UNITS_CU_TURRET_ANGLES_ASSIGN => {
                (*u.cx()).mTurretAngles = a as usize as *mut f32;
                0
            }
            EE_UNITS_CU_ORBITALS_ASSIGN => {
                (*u.cx()).mOrbitals = a as usize as *mut _;
                0
            }
            EE_UNITS_CU_WHEELS_ASSIGN => {
                (*u.cx()).mWheels = a as usize as *mut _;
                0
            }
            EE_UNITS_CU_GOAL_IS_BUILD => i64::from(u.goal_kind() == Some(CU_VIEW_GOAL_BUILD_REPAIR)),
            EE_UNITS_CU_HAS_GOAL_STATE => i64::from(!(*u.cx()).mGoalState.is_null()),
            EE_UNITS_CU_GOAL_KIND => i64::from(u.goal_kind()?),
            EE_UNITS_CU_CLEAR_SHIFT_QUEUED => {
                (*u.cx()).mHasShiftQueuedBuild = false;
                0
            }
            EE_UNITS_CU_SET_WATER_STATE => {
                (*u.cx()).mWaterState = b as c_long;
                0
            }
            EE_UNITS_CU_CLEAR_TURRET_ANGLES | EE_UNITS_CUM_TURRETS_NULL => {
                (*u.cx()).mTurretAngles = std::ptr::null_mut();
                0
            }
            // units round 22: the turret angles are Rust's allocations (world unit_arrays.rs)
            EE_UNITS_CUM_TURRETS_DELETE | EE_UNITS_CU_DELETE_TURRET_ANGLES => {
                turret_angles_free((*u.cx()).mTurretAngles);
                0
            }
            EE_UNITS_CUM_TURRETS_NEW => {
                (*u.cx()).mTurretAngles = turret_angles_new(b as c_ulong as usize);
                0
            }
            EE_UNITS_CU_SCRATCH_ANGLES_NEW => turret_angles_new(b as usize) as usize as i64,
            EE_UNITS_CU_SCRATCH_ANGLE_COPY => {
                let keep = (b as c_ulong) < (c as c_ulong);
                *(a as usize as *mut f32).add(b as usize) =
                    if keep { *(*u.cx()).mTurretAngles.add(b as usize) } else { 0.0 };
                0
            }
            EE_UNITS_CUM_TURRET_ZERO => {
                *(*u.cx()).mTurretAngles.add(b as c_ulong as usize) = 0.0;
                0
            }
            EE_UNITS_CU_SET_ORBITAL_COUNT | EE_UNITS_CU_SET_NUM_ORBITALS => {
                (*u.cx()).mNumOrbitals = b as c_ulong;
                0
            }
            EE_UNITS_CU_ZERO_NUM_ORBITALS => {
                (*u.cx()).mNumOrbitals = 0;
                0
            }
            EE_UNITS_CU_NUM_ORBITALS => ulong((*u.cx()).mNumOrbitals),
            EE_UNITS_CU_CLEAR_ORBITALS => {
                (*u.cx()).mOrbitals = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_SET_WHEEL_COUNT | EE_UNITS_CU_SET_NUM_WHEELS => {
                (*u.cx()).mNumWheels = b as c_ulong;
                0
            }
            EE_UNITS_CU_ZERO_NUM_WHEELS => {
                (*u.cx()).mNumWheels = 0;
                0
            }
            EE_UNITS_CU_NUM_WHEELS => ulong((*u.cx()).mNumWheels),
            EE_UNITS_CU_CLEAR_WHEELS => {
                (*u.cx()).mWheels = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_DISABLED => i64::from(flag!(u.cx(), mIsDisabled)),
            EE_UNITS_CU_SET_DISABLED_FIELD => {
                (*u.cx()).mIsDisabled = b != 0;
                0
            }
            EE_UNITS_CU_SET_DISABLED_REASON => {
                (*u.cx()).mDisabledReason = b as c_long as c_ulong;
                0
            }
            EE_UNITS_CU_IS_CLOAKED => i64::from((*u.cx()).mCloaked > 0),
            EE_UNITS_CU_CLOAKED => ulong((*u.cx()).mCloaked),
            EE_UNITS_CU_CLEAR_CLOAKED_TIME => {
                (*u.cx()).mCloaked = 0;
                0
            }
            EE_UNITS_CU_CLOAKABLE => i64::from(flag!(u.cx(), mIsCloakable)),
            EE_UNITS_CU_CLOAKED_FIELD => i64::from(flag!(u.cx(), mIsCloaked)),
            EE_UNITS_CU_CLEAR_CLOAKABLE => {
                (*u.cx()).mIsCloakable = false;
                0
            }
            EE_UNITS_CU_CLEAR_CLOAKED => {
                (*u.cx()).mIsCloaked = false;
                0
            }
            EE_UNITS_CU_SET_CAMOUFLAGE_TIMER => {
                (*u.cx()).mCamouflageTimer = b as c_ulong;
                0
            }
            EE_UNITS_CU_SET_U32C => {
                (*u.cx()).mU32C = b as c_ulong;
                0
            }
            EE_UNITS_CU_GATHERED => h((*u.cx()).mGatheredResource),
            EE_UNITS_CU_GATHERED_VALID => i64::from(flag!(U((*u.cx()).mGatheredResource as u64, l).rts(), mIsValid)),
            EE_UNITS_CU_SET_GATHERED_FIELD => {
                (*u.cx()).mGatheredResource = a as usize as _;
                0
            }
            EE_UNITS_CU_PREVIOUS_NEXT => h((*U((*u.cx()).mPreviousPart as u64, l).cx()).mNextPart),
            EE_UNITS_CU_CLEAR_PREVIOUS_NEXT => {
                (*U((*u.cx()).mPreviousPart as u64, l).cx()).mNextPart = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_SET_PREVIOUS_PART => {
                (*u.cx()).mPreviousPart = a as usize as _;
                0
            }
            EE_UNITS_CU_SET_PREVIOUS_NEXT_THIS => {
                (*U((*u.cx()).mPreviousPart as u64, l).cx()).mNextPart = unit as usize as _;
                0
            }
            EE_UNITS_CU_HAS_CLASS => i64::from(!(*u.uf()).mUnitClass.is_null()),
            EE_UNITS_CU_IS_LOCKED => i64::from(flag!(u.cx(), mIsLocked)),
            EE_UNITS_CU_IS_COLLIDABLE => i64::from((*u.cx()).mIsCollidable != 0),
            EE_UNITS_CU_GROWTH => bits((*u.cx()).mGrowth),
            EE_UNITS_CU_SET_GROWTH => {
                (*u.cx()).mGrowth = float(b);
                0
            }
            EE_UNITS_CU_COLLISION_RADIUS => bits((*u.cx()).mCollisionRadius),
            EE_UNITS_CU_SET_COLLISION_RADIUS => {
                (*u.cx()).mCollisionRadius = float(b);
                0
            }
            EE_UNITS_CU_ZERO_NUM_AREA_EFFECTS => {
                (*u.cx()).mNumAreaEffects = 0;
                0
            }
            EE_UNITS_CU_COUNT_AREA_EFFECT => {
                (*u.cx()).mNumAreaEffects = (*u.cx()).mNumAreaEffects.wrapping_add(1);
                0
            }
            EE_UNITS_CU_IS_DELETABLE => i64::from(flag!(u.cx(), mIsDeletable)),
            EE_UNITS_CU_BLOCKING_UNIT => h((*u.cx()).mBlockingUnit),
            EE_UNITS_CU_SET_BLOCKING_FIELD => {
                (*u.cx()).mBlockingUnit = a as usize as _;
                0
            }
            EE_UNITS_CU_LAST_RESOURCE => h((*u.cx()).mLastResource),
            EE_UNITS_CU_SET_LAST_RESOURCE_FIELD => {
                (*u.cx()).mLastResource = a as usize as _;
                0
            }
            EE_UNITS_CU_SET_HOLDER_FIELD => {
                (*u.cx()).mHolder = a as usize as _;
                0
            }
            EE_UNITS_CU_SET_MINE_FIELD => {
                (*u.cx()).mMine = a as usize as _;
                0
            }
            EE_UNITS_CU_SET_HOME_BASE_FIELD => {
                (*u.cx()).mHomeBase = a as usize as _;
                0
            }
            EE_UNITS_CU_BEHAVIOR => h((*u.cx()).mBehavior),
            EE_UNITS_CU_SET_BEHAVIOR => {
                (*u.cx()).mBehavior = a as usize as _;
                0
            }
            EE_UNITS_CU_CLEAR_FIELD => {
                let cx = u.cx();
                match b {
                    EE_UNITS_CU_FIELD_LAUNCHER_CLASS => (*cx).mLauncherClass = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_OWNER => (*cx).mOwner = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_ACTIVE_GROUP => (*cx).mActiveGroup = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_PREVIOUS_PART => (*cx).mPreviousPart = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_NEXT_PART => (*cx).mNextPart = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_HOME_BASE => (*cx).mHomeBase = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_CONTAINER => (*cx).mContainer = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_SOUND => (*cx).mSound = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_ACTIVE_GOAL => (*cx).mActiveGoal = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_GOAL_STATE => (*cx).mGoalState = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_BLOCKING_UNIT => (*cx).mBlockingUnit = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_PATROL_GROUP => (*cx).mPatrolGroup = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_TURRET_ANGLES => (*cx).mTurretAngles = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_ORBITALS => (*cx).mOrbitals = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_WHEELS => (*cx).mWheels = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_GATHERED_RESOURCE => (*cx).mGatheredResource = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_LAST_RESOURCE => (*cx).mLastResource = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_COMMAND => (*cx).mCommand = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_LAST_ATTACKER => (*cx).mLastAttacker = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_MINE => (*cx).mMine = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_HERD => (*cx).mHerd = std::ptr::null_mut(),
                    EE_UNITS_CU_FIELD_HOLDER => (*cx).mHolder = std::ptr::null_mut(),
                    _ => {}
                }
                0
            }
            // the Rust calls the C++ statements forwarded to
            EE_UNITS_CU_T_IN_REACH => i64::from(crate::combat::cg_query::cgq_in_reach(unit, a)),
            EE_UNITS_CU_T_READ_ENTER => i64::from(crate::combat::cg_query::ee_combat_host_read_enter(0)),
            EE_UNITS_CU_T_READ_LEAVE => {
                crate::combat::cg_query::ee_combat_host_read_leave(0);
                0
            }
            EE_UNITS_CU_PATROL_REMOVE => {
                crate::units::patrol_group::game_remove((*u.cx()).mPatrolGroup as u64, unit);
                0
            }
            EE_UNITS_CU_PATROL_DEREFERENCE => {
                crate::units::patrol_group::game_dereference((*u.cx()).mPatrolGroup as u64);
                0
            }
            EE_UNITS_CU_PATROL_REFERENCE => {
                crate::units::patrol_group::reference(a);
                0
            }
            EE_UNITS_CU_CAN_STAND_ON => {
                i64::from(crate::units::uu_ffi::ee_units_uu_can_stand_on(b as i32, c as i32, unit))
            }
            EE_UNITS_CU_CLOAKED_ENEMY => {
                i64::from(crate::units::uu_ffi::ee_units_uu_cloaked_enemy(unit, current_player()?))
            }
            EE_UNITS_CU_COMPLEX_RESET => {
                crate::units::unit_bulk::ee_units_complex_reset(u.cx(), a as usize as _);
                0
            }
            EE_UNITS_CU_COMPLEX_COPY => {
                crate::units::unit_bulk::ee_units_complex_copy(b as u32, u.cx(), U(c as u64, l).cx(), a as usize as _);
                0
            }
            EE_UNITS_CU_S_NOT_CURRENT_PLAYER => i64::from(current_player()? != u.player()),
            EE_UNITS_CU_CURRENT_PLAYER => current_player()? as i64,
            EE_UNITS_CU_NUM_PLAYERS => ulong((*world_rts()).mNumPlayers),
            EE_UNITS_CU_PLAYER_AT => world_player(Some(u64::from(b as u16)).filter(|&i| i < 17)?) as i64,
            EE_UNITS_CUM_SCALE_OF => {
                f[0] = *at::<f32>(o.complex().0, l.complex_scale);
                0
            }
            // the members that are one Rust call (ee/EEUnit.h's inline forwarders), as the C++ statement made it
            EE_UNITS_CU_START_ACTION => body(EE_UNITS_CU_DO_START_ACTION, unit, b as c_long as i64, 0, 0),
            EE_UNITS_CU_UNIT_START_ACTION => body(EE_UNITS_CU_DO_START_ACTION, a, b as c_long as i64, 0, 0),
            EE_UNITS_CU_PLAY_EFFECT => body(EE_UNITS_CU_DO_PLAY_EFFECT, unit, b as c_long as i64, 0, 0),
            EE_UNITS_CU_CLEAR_GOALS => body(EE_UNITS_CU_DO_CLEAR_GOALS, unit, 0, 0, 0),
            EE_UNITS_CU_UPDATE_JIT => body(EE_UNITS_CU_DO_UPDATE_JIT, unit, 0, 0, 0),
            EE_UNITS_CU_KILL_CARGO => body(EE_UNITS_CU_DO_KILL_CARGO, unit, 0, 0, 0),
            EE_UNITS_CU_CANCEL_QUEUED_PRODUCTION => body(EE_UNITS_CU_DO_CANCEL_QUEUED_PRODUCTION, unit, 0, 0, 0),
            EE_UNITS_CU_RELEASE_FIRE_EFFECT => body(EE_UNITS_CU_DO_RELEASE_FIRE_EFFECT, unit, 0, 0, 0),
            EE_UNITS_CU_RELEASE_CONVERSION_EFFECT => body(EE_UNITS_CU_DO_RELEASE_CONVERSION_EFFECT, unit, 0, 0, 0),
            EE_UNITS_CU_UPDATE_CAMOUFLAGE => body(EE_UNITS_CU_DO_UPDATE_CAMOUFLAGE, unit, b as c_long as i64, 0, 0),
            EE_UNITS_CU_UPDATE_CAMOUFLAGE_COMMAND => {
                body(EE_UNITS_CU_DO_UPDATE_CAMOUFLAGE, unit, u.command_type() as c_long as i64, 0, 0)
            }
            EE_UNITS_CU_CLEAR_GATHERED | EE_UNITS_CU_CLEAR_GATHERED_RESOURCE => {
                body(EE_UNITS_CU_DO_SET_GATHERED_RESOURCE, unit, 0, 0, 0)
            }
            EE_UNITS_CU_LINK_PART_TO => body(EE_UNITS_CU_DO_LINK_PART, unit, a as i64, 0, 0),
            EE_UNITS_CU_ADD_BUILD_TARGET_UNIT => body(EE_UNITS_CU_DO_ADD_BUILD_TARGET, unit, a as i64, 0, 0),
            EE_UNITS_CU_RELEASE_CARGO => body(EE_UNITS_CU_DO_RELEASE_CARGO, unit, a as i64, 0, 0),
            EE_UNITS_CU_TAKE_OFF_MAP => body(EE_UNITS_CU_DO_TAKE_OFF_MAP, a, 0, 0, 0),
            EE_UNITS_CU_ADD_CONTACT => body(EE_UNITS_CU_DO_ADD_CONTACT, a, b, 0, 0),
            EE_UNITS_CU_CLEAR_GOAL_QUEUE | EE_UNITS_CU_S_CLEAR_GOAL_QUEUE => {
                body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, unit, b as c_ulong as i64, 0, 0)
            }
            EE_UNITS_CU_PAY_INSURANCE => body(EE_UNITS_CU_DO_PAY_INSURANCE, unit, i64::from(b as u32), 0, 0),
            EE_UNITS_CU_T_MOVE_TO_LOCATION => {
                body(EE_UNITS_CU_DO_MOVE_TO_LOCATION, unit, bits(f[0]), bits(f[1]), i64::from(b != 0))
            }
            EE_UNITS_CU_SET_ANIMATION_STATE => body(EE_UNITS_CU_DO_SET_ANIMATION, unit, b as c_long as i64, -1, 0),
            EE_UNITS_CU_COPY_ANIMATION => {
                body(EE_UNITS_CU_DO_SET_ANIMATION, unit, (*o.cx()).mAnimation as c_long as i64, -1, 0)
            }
            EE_UNITS_CU_UPDATE_WATER_STATE_OFF => body(EE_UNITS_CU_DO_UPDATE_WATER_STATE, unit, 0, 0, 0),
            EE_UNITS_CU_SET_HIT_POINTS => {
                crate::units::eu_body::game::ee_units_eu_body(
                    EE_UNITS_EU_DO_SET_HIT_POINTS,
                    unit as usize as _,
                    b as c_long as i64,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_CU_MOVE_TO | EE_UNITS_CU_MOVE_TO_UPDATE => {
                let update = op == EE_UNITS_CU_MOVE_TO_UPDATE && a != 0;
                crate::units::eu_body::game::ee_units_eu_body(
                    EE_UNITS_EU_DO_MOVE_TO,
                    unit as usize as _,
                    b as c_long as i64,
                    c as c_long as i64,
                    i64::from(update),
                );
                0
            }
            EE_UNITS_CU_CLEAR_HOLDER => tiny(EE_UNITS_CU_T_DO_CLEAR_HOLDER, unit, 0),
            EE_UNITS_CU_HELD_CLEAR_HOLDER => {
                let held = (*u.cx()).mHeldUnits.as_slice()[b as usize] as u64;
                tiny(EE_UNITS_CU_T_DO_CLEAR_HOLDER, held, 0)
            }
            EE_UNITS_CU_SET_OWNER => tiny(EE_UNITS_CU_T_DO_SET_OWNER, unit, a),
            EE_UNITS_CU_CLEAR_GARRISON => {
                crate::units::u12a_small::clear_garrison(&mut *u.cx());
                0
            }
            EE_UNITS_CU_CLEAR_COLLISION => {
                crate::units::u12a_small::clear_collision_state(&mut *u.cx());
                0
            }
            EE_UNITS_CU_RELEASE_HEAL_EFFECT => small(EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT, unit, 0, 0),
            EE_UNITS_CU_RELEASE_SOUND => small(EE_UNITS_CU_S_DO_RELEASE_SOUND, unit, 0, 0),
            EE_UNITS_CU_COPY_SOUND => small(EE_UNITS_CU_S_DO_SET_SOUND, unit, (*o.cx()).mSound as u64, 0),
            EE_UNITS_CU_SET_ANIMATION_FRAME => {
                small(EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME, unit, 0, b as c_ulong as i64)
            }
            EE_UNITS_CU_COPY_ANIMATION_FRAME => {
                small(EE_UNITS_CU_S_DO_SET_ANIMATION_FRAME, unit, 0, ulong(*at::<c_ulong>(a, l.complex_frame)))
            }
            EE_UNITS_CU_DROP_PATH => {
                crate::units::waypoints::ee_units_waypoints_drop(unit);
                0
            }
            EE_UNITS_CU_DROP_FINISHED_GOALS => {
                goals::ee_units_unit_drop_finished_goals(unit, false);
                0
            }
            EE_UNITS_CU_STOP => {
                crate::units::cu_inline::ee_units_cu_set_velocity(u.uf(), u.cx(), 0.0);
                0
            }
            EE_UNITS_CU_SET_PRODUCTION_TIME_FIELD => {
                (*u.cx()).mProductionTime = b as c_long;
                0
            }
            EE_UNITS_CU_SET_RELOAD_TIMER => {
                (*u.cx()).mReloadTimer = b as c_long;
                0
            }
            EE_UNITS_CU_SET_TINTED => {
                (*u.cx()).mIsTinted = b != 0;
                0
            }
            EE_UNITS_CU_CLEAR_TINT => {
                (*u.cx()).mIsTinted = false;
                0
            }
            EE_UNITS_CU_UNIT_DISABLED_UNPROTECTED => i64::from(disabled_unprotected(o)),
            EE_UNITS_CU_IS_AIR_CATEGORY => i64::from(matches!(
                (*class(l)).mCategory,
                CU_VIEW_CATEGORY_SUBMERGED_NAVAL | CU_VIEW_CATEGORY_SEA_ANIMAL
            )),
            EE_UNITS_CU_IS_TRANSPORT => {
                i64::from(crate::units::uc_is::ee_units_uc_is((*u.uf()).mUnitClass as u64, EE_UNITS_UC_IS_TRANSPORT))
            }
            EE_UNITS_CU_IS_AIR_BASE => {
                i64::from(crate::units::uc_is::ee_units_uc_is((*u.uf()).mUnitClass as u64, EE_UNITS_UC_IS_AIR_BASE))
            }
            // the held units, the cargo and the contacts (a vector's elements, the contact list's nodes)
            EE_UNITS_CU_HELD_COUNT => (*u.cx()).mHeldUnits.len() as i64,
            EE_UNITS_CU_HELD_FIND => {
                (*u.cx()).mHeldUnits.as_slice().iter().position(|&h| h as u64 == a).map_or(-1, |i| i as i64)
            }
            // units round 18: the held units, unit variables and bounded path tiles are Rust-owned arrays
            EE_UNITS_CU_S_HELD_PUSH => {
                (*u.cx()).mHeldUnits.push(a as usize as _);
                0
            }
            // units round 22 (G2: was the C++'s std::sort): MSVC's order of the held units by growth, ties included
            EE_UNITS_CU_S_HELD_SORT => {
                let growth = |h: u64| (*U(h, l).cx()).mGrowth;
                crate::units::msvc_sort::sort_by((*u.cx()).mHeldUnits.as_mut_slice(), |x, y| {
                    growth(*x as usize as u64) < growth(*y as usize as u64)
                });
                0
            }
            EE_UNITS_CU_HELD_ERASE => {
                (*u.cx()).mHeldUnits.remove(b as usize);
                0
            }
            EE_UNITS_CU_HELD_DEREFERENCE => {
                crate::units::cu_fwd_view::unit_dereference((*u.cx()).mHeldUnits.as_slice()[b as usize] as u64);
                0
            }
            EE_UNITS_CU_HELD_CLEAR => {
                (*u.cx()).mHeldUnits.clear();
                0
            }
            EE_UNITS_CU_COPY_UNIT_VARIABLES => {
                (*u.cx()).mUnitVariables.assign((*o.cx()).mUnitVariables.as_slice());
                0
            }
            EE_UNITS_CU_RESET_UNIT_VARIABLES => {
                (*u.cx()).mUnitVariables.clear();
                0
            }
            EE_UNITS_CU_RESIZE_UNIT_VARIABLES => {
                (*u.cx()).mUnitVariables.with(|v| v.resize(3, 0));
                0
            }
            // the citizen's build targets (a Rust-owned array; was a deque)
            EE_UNITS_CU_BUILD_TARGET_COUNT => (*u.cx()).mCitizenBuildQueue.len() as i64,
            EE_UNITS_CU_CITIZEN_AT => (*u.cx()).mCitizenBuildQueue.as_slice()[b as usize] as i64,
            EE_UNITS_CU_CITIZEN_FRONT => (*u.cx()).mCitizenBuildQueue.as_slice()[0] as i64,
            EE_UNITS_CU_BUILD_TARGET_DEREFERENCE => {
                crate::units::cu_fwd_view::unit_dereference((*u.cx()).mCitizenBuildQueue.as_slice()[b as usize] as u64);
                0
            }
            EE_UNITS_CU_CITIZEN_FRONT_DEREFERENCE => {
                crate::units::cu_fwd_view::unit_dereference((*u.cx()).mCitizenBuildQueue.as_slice()[0] as u64);
                0
            }
            EE_UNITS_CU_BUILD_TARGETS_CLEAR | EE_UNITS_CU_RESET_CITIZEN_QUEUE => {
                (*u.cx()).mCitizenBuildQueue.clear();
                0
            }
            EE_UNITS_CU_BUILD_QUEUE_PUSH_FRONT => {
                (*u.cx()).mCitizenBuildQueue.insert(0, a as usize as _);
                0
            }
            EE_UNITS_CU_BUILD_QUEUE_PUSH_BACK => {
                (*u.cx()).mCitizenBuildQueue.push(a as usize as _);
                0
            }
            EE_UNITS_CU_BUILD_QUEUE_ERASE_AT => {
                (*u.cx()).mCitizenBuildQueue.remove(b as usize);
                0
            }
            EE_UNITS_CU_CITIZEN_POP_FRONT => {
                (*u.cx()).mCitizenBuildQueue.remove(0);
                0
            }
            EE_UNITS_CU_DUMP_QUEUE_SIZE => {
                let c = &*u.cx();
                (if b == 0 { c.mBuildQueue.len() } else { c.mCitizenBuildQueue.len() }) as i64
            }
            EE_UNITS_CU_IGNORED_CLEAR => {
                (*u.cx()).mIgnoredTargets.clear();
                0
            }
            EE_UNITS_CU_RESET_BOUNDED_PATH_TILES => {
                (*u.cx()).mBoundedPathTiles.clear();
                0
            }
            EE_UNITS_CU_HELD_HOLDER_IS_THIS => {
                let held = (*u.cx()).mHeldUnits.as_slice()[b as usize] as u64;
                i64::from((*U(held, l).cx()).mHolder as u64 == unit)
            }
            EE_UNITS_CU_CARGO_SET_AT => {
                (*u.cx()).mCargo.as_mut_slice()[b as usize] = a as usize as _;
                0
            }
            EE_UNITS_CU_CARGO_PUSH => {
                (*u.cx()).mCargo.push(a as usize as _);
                0
            }
            EE_UNITS_CU_CARGO_ERASE_AT => {
                (*u.cx()).mCargo.remove(b as usize);
                0
            }
            EE_UNITS_CU_CARGO_DEREFERENCE_AT => {
                crate::units::cu_fwd_view::unit_dereference((*u.cx()).mCargo.as_slice()[b as usize] as u64);
                0
            }
            // the build queue (units round 18: a Rust-owned array); an entry's flag is the C++ bool's 0 or 1
            EE_UNITS_CU_QUEUE_POP_FRONT => {
                (*u.cx()).mBuildQueue.remove(0);
                0
            }
            EE_UNITS_CU_QUEUE_POP_BACK => {
                let n = (*u.cx()).mBuildQueue.len();
                (*u.cx()).mBuildQueue.remove(n - 1);
                0
            }
            EE_UNITS_CU_QUEUE_CLEAR | EE_UNITS_CU_RESET_BUILD_QUEUE => {
                (*u.cx()).mBuildQueue.clear();
                0
            }
            EE_UNITS_CU_QUEUE_PUSH_BACK => {
                (*u.cx()).mBuildQueue.push(production_entry(b, c));
                0
            }
            EE_UNITS_CU_QUEUE_PUSH_FRONT => {
                (*u.cx()).mBuildQueue.insert(0, production_entry(b, c));
                0
            }
            EE_UNITS_CU_QUEUE_ERASE_AT => {
                (*u.cx()).mBuildQueue.remove(b as usize);
                0
            }
            EE_UNITS_CU_COPY_BUILD_QUEUE => {
                (*u.cx()).mBuildQueue.assign((*o.cx()).mBuildQueue.as_slice());
                0
            }
            EE_UNITS_CU_RESET_CARGO => {
                (*u.cx()).mCargo.clear();
                0
            }
            EE_UNITS_CU_CONTACTS_HEAD => word(unit, l.complex_contacts_head) as i64,
            EE_UNITS_CU_CONTACT_NEXT => word(a, l.contact_node_next) as i64,
            EE_UNITS_CU_CONTACTS_FIND | EE_UNITS_CU_CONTACT_MISSING => {
                let node = ee_base::util::pool::ee_util_list_find(at(unit, l.complex_contacts_head), a as usize as _);
                if op == EE_UNITS_CU_CONTACT_MISSING {
                    i64::from(node.is_null())
                } else {
                    node as usize as i64
                }
            }
            EE_UNITS_CU_CLASS_TABLE => {
                let t = crate::world::view::WorldRead::begin();
                usize::try_from(b as c_long)
                    .ok()
                    .and_then(|i| crate::world::view::ClassView::by_index(&t, i))
                    .map_or(0, |k| k.handle() as i64)
            }
            // the map's tiles (the units on one: snapshot cursor over `Tile::units`)
            EE_UNITS_CU_MAP_TILE => map_tile(b, c),
            EE_UNITS_CU_TILE_TERRAIN => crate::world::map::tile_mut(a).map_or(0, |t| i64::from(t.terrain_type())),
            EE_UNITS_CU_TILE_LEVEL => crate::world::map::tile_mut(a).map_or(0, |t| i64::from(t.ai_value())),
            EE_UNITS_CU_TILE_FIRST_NODE => {
                crate::world::map::tile_mut(a).map_or(0, |t| crate::world::map::tile_cursor::first(t) as i64)
            }
            EE_UNITS_CU_NODE_NEXT => crate::world::map::tile_cursor::next(a) as i64,
            EE_UNITS_CU_NODE_COMPLEX => U(crate::world::map::tile_cursor::unit(a), l).complex().0 as i64,
            EE_UNITS_CU_GAME_TIME => game_time(),
            // the goal queues (Rust's: goals.rs; past the queues the C++ indexed unchecked)
            EE_UNITS_CU_S_NUM_GOAL_QUEUES | EE_UNITS_CU_GOAL_QUEUE_COUNT => goals::unit_queues(unit).len() as i64,
            EE_UNITS_CU_UNIT_GOAL_QUEUE_COUNT => goals::unit_queues(a).len() as i64,
            EE_UNITS_CU_FIRST_QUEUE_LEN => goals::queue_len(unit, 0)? as i64,
            EE_UNITS_CU_QUEUE_GOAL_COUNT => goals::queue_len(unit, b as usize)? as i64,
            EE_UNITS_CU_UNIT_GOAL_COUNT => goals::queue_len(a, b as usize)? as i64,
            EE_UNITS_CU_QUEUE_GOAL_AT => goal_at(unit, b, c as usize)? as i64,
            EE_UNITS_CU_UNIT_GOAL_AT => goal_at(a, b, c as usize)? as i64,
            EE_UNITS_CU_QUEUE_FRONT_GOAL => goal_at(unit, b, 0)? as i64,
            EE_UNITS_CU_GOAL_CHANGED => {
                let len = goals::queue_len(unit, b as usize)?;
                i64::from(len <= c as usize || goal_at(unit, b, c as usize)? != a)
            }
            EE_UNITS_CU_QUEUED_GOAL => goals::queued_goal(unit, b as c_ulong as usize) as i64,
            EE_UNITS_CU_REFRESH_GOALS => {
                goals::refresh_goals(unit);
                0
            }
            EE_UNITS_CU_REFRESH_ACTIVE_GOAL => {
                goals::refresh_active_goal(unit);
                0
            }
            EE_UNITS_CU_SET_IS_CITIZEN => {
                (*u.cx()).mIsCitizen = b != 0;
                0
            }
            EE_UNITS_CUM_UNIT_ID => long((*u.rts()).mUnitID as c_long),
            // through the unit's mComplexUnit (GetChecksum's, the dump's)
            EE_UNITS_CU_TIMES_UPDATED => ulong((*u.complex().cx()).mTimesUpdated),
            EE_UNITS_CU_HAS_ACTIVE_GROUP => i64::from(!(*u.complex().cx()).mActiveGroup.is_null()),
            EE_UNITS_CU_NO_ACTIVE_GROUP => i64::from((*u.complex().cx()).mActiveGroup.is_null()),
            EE_UNITS_CU_HAS_GOAL_STATE_NOW => i64::from(!(*u.complex().cx()).mGoalState.is_null()),
            EE_UNITS_CU_COMMAND_OR_ZERO => u.complex().command_type(),
            EE_UNITS_CU_CHECKSUM_LOCATION => bits(u.complex().location(match b {
                0 => 0,
                1 => 1,
                _ => 2,
            })),
            EE_UNITS_CU_HEIGHT => bits((*u.complex().cx()).mHeight),
            // the unit's class and stats
            EE_UNITS_CU_CLASS_INACTIVE => i64::from(flag!(u.class(), mIsInactive)),
            EE_UNITS_CU_UNIT_TYPE | EE_UNITS_CUM_UNIT_TYPE => long((*u.class()).mUnitType as c_long),
            EE_UNITS_CU_CLASS_TYPE_FIELD => ulong((*u.class()).mUnitType),
            EE_UNITS_CU_CATEGORY => ulong((*u.class()).mCategory),
            EE_UNITS_CU_CIRCLES => i64::from(matches!(
                (*u.class()).mCategory,
                CU_VIEW_CATEGORY_AIRPLANE | CU_VIEW_CATEGORY_PLANET_SPACESHIP
            )),
            EE_UNITS_CU_AIR_TRAFFIC_TYPE => long((*u.class()).mAirTrafficType),
            EE_UNITS_CU_HAS_DEATH_SPAWN => i64::from(!(*u.links()).mDeathSpawnClass.is_null()),
            EE_UNITS_CU_HAS_REMAINS => i64::from(!(*u.links()).mRemainsClass.is_null()),
            EE_UNITS_CU_PROJECTILE_CLASS => h((*u.links()).mProjectileClass),
            EE_UNITS_CU_CLASS_BEHAVIOR => h((*u.links()).mBehavior),
            EE_UNITS_CU_IS_PROJECTILE => i64::from(flag!(u.class(), mIsProjectile)),
            EE_UNITS_CU_GARRISON_CAPACITY => long((*u.class()).mGarrisonCapacity),
            EE_UNITS_CU_TILE_SIZE | EE_UNITS_CUM_TILE_SIZE => long((*u.class()).mTileSize),
            EE_UNITS_CU_CLASS_DOMAINS => i64::from((*u.class()).mDomains),
            EE_UNITS_CU_WATER_KIND => long((*u.class()).mWaterKind),
            EE_UNITS_CU_IS_WALL => i64::from(flag!(u.class(), mIsWall)),
            EE_UNITS_CU_SHOOTS_HIGH => i64::from(flag!(u.class(), mShootsHigh)),
            EE_UNITS_CU_BLOCKS_TILE => i64::from(flag!(u.class(), mBlocksTile)),
            EE_UNITS_CU_IS_MELEE => i64::from(flag!(u.class(), mIsMelee)),
            EE_UNITS_CU_INNER_SPHERE => bits((*u.class()).mInnerCollisionSphere),
            EE_UNITS_CU_CLASS_INITIAL_GARRISON => long((*u.class()).mInitialGarrisonCount),
            EE_UNITS_CU_CLASS_CLOAKABLE => i64::from(flag!(u.class(), mIsCloakable)),
            EE_UNITS_CU_CLASS_FAMILY => ulong((*u.class()).mFamily),
            EE_UNITS_CUM_PITCHES => i64::from(flag!(u.class(), mPitchesWithTerrain)),
            EE_UNITS_CUM_ROLLS => i64::from(flag!(u.class(), mRollsWithTerrain)),
            EE_UNITS_CU_STATS_RANGE => bits((*u.stats()).mRange),
            EE_UNITS_CU_STATS_SCALE => bits((*u.stats()).mScale),
            EE_UNITS_CUM_STATS_SCALE => {
                f[0] = (*u.stats()).mScale;
                0
            }
            EE_UNITS_CU_FIRES_OVER_WALLS => i64::from(flag!(u.stats(), mCanFireOverWalls)),
            EE_UNITS_CU_STATS_AREA_TEMPLATE => long(*(*u.stats()).mAreaEffectTemplates.get(b as usize)?),
            EE_UNITS_CU_STATS_RELOAD_TIME => long((*u.stats()).mReloadTime),
            EE_UNITS_CU_STATS_POWER_REGENERATION => long((*u.stats()).mPowerRegeneration),
            EE_UNITS_CU_STATS_ATTACK => bits((*u.stats()).mAttack),
            EE_UNITS_CU_STATS_MAX_VELOCITY => bits((*u.stats()).mMaxVelocity),
            EE_UNITS_CUM_MAX_HIT_POINTS => long((*u.stats()).mMaxHitPoints),
            // `theClass` (the class `a`, else the unit's)
            EE_UNITS_CU_CLASS_WEIGHT => long((*class(l)).mWeight),
            EE_UNITS_CU_CLASS_UNIT_TYPE => ulong((*class(l)).mUnitType),
            EE_UNITS_CU_CLASS_TECHNOLOGY => long((*class(l)).mTechnology),
            EE_UNITS_CU_DOMAINS => i64::from((*class(l)).mDomains),
            EE_UNITS_CU_CLASS_CATEGORY | EE_UNITS_CU_CLASS_CATEGORY_OF => ulong((*class(l)).mCategory),
            EE_UNITS_CU_CLASS_AI_KIND => ulong((*class(l)).mAIKind),
            EE_UNITS_CU_CLASS_TILE_SIZE_OF => long((*class(l)).mTileSize),
            EE_UNITS_CU_CLASS_SCALE => bits((*class(l)).mScale),
            EE_UNITS_CU_INIT_CARGO_ROOM => {
                (*u.cx()).mCargoRoom = (*class(l)).mTransportCapacity;
                0
            }
            EE_UNITS_CU_INIT_COLLISION_RADIUS => {
                (*u.cx()).mCollisionRadius = (*class(l)).mInnerCollisionSphere;
                0
            }
            EE_UNITS_CU_INIT_DELETABLE => {
                (*u.cx()).mIsDeletable = flag!(class(l), mIsDeletable);
                0
            }
            // the other unit `a`'s
            EE_UNITS_CU_PART_IS_BUILT => i64::from(flag!(o.cx(), mIsBuilt)),
            EE_UNITS_CU_PART_SET_BUILT => {
                (*o.cx()).mIsBuilt = b != 0;
                0
            }
            EE_UNITS_CU_PART_AIR_TRAFFIC_TYPE => long((*o.class()).mAirTrafficType),
            EE_UNITS_CU_PART_UNIT_TYPE | EE_UNITS_CU_UNIT_UNIT_TYPE => long((*o.class()).mUnitType as c_long),
            EE_UNITS_CU_PART_PAID => {
                (*o.cx()).mIsPaidFor = true;
                0
            }
            EE_UNITS_CU_PART_NEXT => h((*o.cx()).mNextPart),
            EE_UNITS_CU_OTHER_COLLIDABLE => long((*o.cx()).mIsCollidable),
            EE_UNITS_CU_OTHER_HIT_POINTS | EE_UNITS_CU_UNIT_HIT_POINTS => long((*o.uf()).mHitPoints),
            EE_UNITS_CU_OTHER_CLASS => h((*o.uf()).mUnitClass),
            EE_UNITS_CU_UNIT_WEIGHT | EE_UNITS_CU_UNIT_POPULATION_COST => long((*o.class()).mWeight),
            EE_UNITS_CU_UNIT_CONTAINER => h((*o.cx()).mContainer),
            EE_UNITS_CU_SET_CONTAINER_THIS => {
                (*o.cx()).mContainer = unit as usize as _;
                0
            }
            EE_UNITS_CU_UNIT_CLEAR_CONTAINER => {
                (*o.cx()).mContainer = std::ptr::null_mut();
                0
            }
            EE_UNITS_CU_UNIT_PREVIOUS_PART => h((*o.cx()).mPreviousPart),
            EE_UNITS_CU_UNIT_CATEGORY => ulong((*o.class()).mCategory),
            EE_UNITS_CU_UNIT_DOMAINS => i64::from((*o.class()).mDomains),
            EE_UNITS_CU_UNIT_CRUISE_ALTITUDE => bits((*o.class()).mCruiseAltitude),
            EE_UNITS_CU_UNIT_TILE_X | EE_UNITS_CUM_TILE_X_OF => long((*o.rts()).mTileX),
            EE_UNITS_CU_UNIT_TILE_Y | EE_UNITS_CUM_TILE_Y_OF => long((*o.rts()).mTileY),
            EE_UNITS_CU_UNIT_TILE => long(if b == 0 { (*o.rts()).mTileX } else { (*o.rts()).mTileY }),
            EE_UNITS_CU_UNIT_TILE_SIZE | EE_UNITS_CUM_TILE_SIZE_OF => long((*o.class()).mTileSize),
            EE_UNITS_CU_UNIT_PLANET => i64::from((*o.complex().cx()).mPlanetID),
            EE_UNITS_CU_AREA_EFFECT_OF => bits((*o.stats()).mAreaEffect),
            EE_UNITS_CU_UNIT_VALID => i64::from(flag!(o.rts(), mIsValid)),
            EE_UNITS_CU_OTHER_OWNER => h((*o.cx()).mOwner),
            EE_UNITS_CU_UNIT_NUM_ORBITALS => ulong((*o.cx()).mNumOrbitals),
            EE_UNITS_CU_UNIT_NUM_WHEELS => ulong((*o.cx()).mNumWheels),
            EE_UNITS_CU_UNIT_CURRENT_RESEARCH => long((*o.cx()).mCurrentResearch),
            EE_UNITS_CU_SAME_UNIT_TYPE => i64::from((*u.class()).mUnitType == (*o.class()).mUnitType),
            EE_UNITS_CU_SAME_TILE_SIZE => i64::from((*o.class()).mTileSize == (*u.class()).mTileSize),
            EE_UNITS_CU_SAME_PLAYER => i64::from(o.player() == u.player()),
            EE_UNITS_CU_COPY_CONTACT_HEADING => {
                (*u.cx()).mInitialContactHeading = (*o.cx()).mInitialContactHeading;
                0
            }
            EE_UNITS_CU_COPY_BEHAVIOR => {
                (*u.cx()).mBehavior = (*o.cx()).mBehavior;
                0
            }
            EE_UNITS_CU_COPY_HEIGHT => {
                (*u.cx()).mHeight = (*o.cx()).mHeight;
                0
            }
            EE_UNITS_CU_COPY_HOME_BASE => {
                (*u.cx()).mHomeBase = (*o.cx()).mHomeBase;
                0
            }
            EE_UNITS_CU_COPY_CONTAINER => {
                (*u.cx()).mContainer = (*o.cx()).mContainer;
                0
            }
            EE_UNITS_CU_COPY_COMMAND => {
                (*u.cx()).mCommand = (*o.cx()).mCommand;
                0
            }
            // units round 22 (were the C++ host's): the orbitals' and wheels' angles, the swap pairs' units
            EE_UNITS_CU_WHEEL_ANGLE_ZERO => {
                *part_angle(*(*u.cx()).mWheels.add(b as usize)) = 0.0;
                0
            }
            EE_UNITS_CU_COPY_ORBITAL_ANGLE => {
                *part_angle(*(*u.cx()).mOrbitals.add(b as usize)) = *part_angle(*(*o.cx()).mOrbitals.add(b as usize));
                0
            }
            EE_UNITS_CU_COPY_WHEEL_ANGLE => {
                *part_angle(*(*u.cx()).mWheels.add(b as usize)) = *part_angle(*(*o.cx()).mWheels.add(b as usize));
                0
            }
            EE_UNITS_CU_SCRATCH_ORBITAL_KEEP_ANGLE => {
                let new = *(a as usize as *const *mut EeCxxOrbital).add(b as usize);
                *part_angle(new) = *part_angle(*(*u.cx()).mOrbitals.add(b as usize));
                0
            }
            EE_UNITS_CU_SCRATCH_WHEEL_KEEP_ANGLE => {
                let new = *(a as usize as *const *mut EeCxxWheel).add(b as usize);
                *part_angle(new) = *part_angle(*(*u.cx()).mWheels.add(b as usize));
                0
            }
            // the physics' swaps (ee_game physics.rs EePhysicsSwapList, game core round 27: the (old, new) pairs'
            // data and their count; was a std::vector<EEPUnitSwap>)
            EE_UNITS_CU_PAIRS_SIZE => *(a as usize as *const usize).add(1) as i64,
            EE_UNITS_CU_PAIR_UNIT => {
                *(*(a as usize as *const *const u64)).add(2 * b as usize + (c != 0) as usize) as i64
            }
            EE_UNITS_CU_COPY_TURRET_ANGLE => {
                *(*u.cx()).mTurretAngles.add(b as usize) = *(*o.cx()).mTurretAngles.add(b as usize);
                0
            }
            // the class upgrade `a`'s
            EE_UNITS_CU_UPGRADE_MAX_HIT_POINTS => {
                long((*(a as usize as *const crate::world::UnitClassUpgrade)).fields.mMaxHitPoints)
            }
            EE_UNITS_CU_UPGRADE_POWER => long((*(a as usize as *const crate::world::UnitClassUpgrade)).fields.mPower),
            EE_UNITS_CU_UPGRADE_FLIGHT_TIME => {
                long((*(a as usize as *const crate::world::UnitClassUpgrade)).fields.mFlightTime)
            }
            EE_UNITS_CU_UPGRADE_RELOAD_TIME => {
                long((*(a as usize as *const crate::world::UnitClassUpgrade)).fields.mReloadTime)
            }
            // the players'
            EE_UNITS_CU_ENEMY_STATE => ulong(P(a).enemy_of(P(u.player()))),
            EE_UNITS_CU_HOSTILE => {
                let (mine, theirs) = (P(u.player()), P(o.player()));
                i64::from(theirs.0 != mine.0 && mine.enemy_of(theirs) != 0)
            }
            EE_UNITS_CU_PLAYER_IS_FRIEND => {
                let (mine, them) = (P(u.player()), P(a));
                i64::from(them.0 == mine.0 || mine.enemy_of(them) == 0)
            }
            EE_UNITS_CU_REFUND_TOTAL => long(*(*P(a).saved()).mInsuranceRefunds.get(b as usize)?),
            EE_UNITS_CU_SET_REFUND_TOTAL => {
                *(*P(a).saved()).mInsuranceRefunds.get_mut(b as usize)? = c as c_long;
                0
            }
            EE_UNITS_CU_RESOURCE => long(*(*P(a).saved()).mResourceCaps.get(b as usize)?),
            EE_UNITS_CU_VITAL_BUILDINGS => long((*P(u.player()).saved()).mNumVitalBuildings),
            EE_UNITS_CU_NUM_CAPITOLS => long((*P(u.player()).saved()).mNumCapitols),
            EE_UNITS_CU_HAS_COMPUTER_PLAYER => i64::from(P(u.player()).has_computer()),
            EE_UNITS_CU_PLAYER_ID | EE_UNITS_CU_DUMP_PLAYER_ID | EE_UNITS_CUM_PLAYER_ID => {
                ulong((*P(u.player()).rts()).mPlayerID)
            }
            EE_UNITS_CU_HEROES_IN_PRODUCTION => long((*P(u.player()).fields()).mNumHeroesInProduction),
            EE_UNITS_CU_SET_HEROES_IN_PRODUCTION => {
                (*P(u.player()).fields()).mNumHeroesInProduction = b as c_long;
                0
            }
            EE_UNITS_CU_HERO_LIMIT => long((*P(u.player()).fields()).mHeroLimit),
            EE_UNITS_CU_JIT_MANUFACTURING => i64::from(flag!(P(u.player()).fields(), mJITManufacturing)),
            EE_UNITS_CU_INSTANT_BUILD => i64::from(flag!(P(u.player()).fields(), mInstantBuild)),
            _ => return None,
        }
    };
    Some(v)
}

/// `kActionIdle`, `kHiddenFlagMoved`, `kMovementAir`, `kResourceNone`
const CU_VIEW_ACTION_IDLE: u32 = 5000;
const CU_VIEW_HIDDEN_FLAG_MOVED: u8 = 16;
const CU_VIEW_MOVEMENT_AIR: u8 = 1;
const CU_VIEW_RESOURCE_NONE: c_ulong = 0;

/// `gWorld`'s `RTSWorld` record.
fn world_rts() -> *mut EeRtsWorldFields {
    let l = layout();
    at(l.world_address, l.rts_world_fields)
}

/// `gWorld`'s `EEWorld` record.
fn world_fields() -> *mut EeWorldFields {
    let l = layout();
    at(l.world_address, l.world_fields)
}

/// `gWorld`'s pointer member at `offset`.
///
/// # Safety
/// The world is live.
unsafe fn world_word(offset: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { word(layout().world_address, offset) }
}

/// `gWorld.mPlayers[index]`
///
/// # Safety
/// The world is live; `index` below its 17 slots.
unsafe fn world_player(index: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*world_rts()).mPlayers[index as usize] as u64 }
}

/// The answer of `ee_units_eu_host`'s statement `op` (EEUnit.cpp; the statements of eu_hit.rs and eu_body.rs) when
/// it is a plain record read or store (None: the game's host answers it).
///
/// # Safety
/// As the host's: `unit` a live `EEUnit`, `a` the statement's object (the other unit: the unit itself for 0).
pub(crate) unsafe fn eu_view(op: i32, unit: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::eu_body::*;
    use crate::units::eu_hit::*;
    let l = layout();
    let u = U(unit, l);
    let o = U(if a != 0 { a } else { unit }, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            // units round 22 (was the C++ host's): gWorld.mMap->GetTile(b, c)->IsVisibleTo(unit's player)
            EE_UNITS_EU_TILE_VISIBLE => {
                let player = (*u.rts()).mPlayer as usize as u64;
                i64::from(tile_seen(map_tile(b, c) as u64, player, 0))
            }
            // EECPUnitsOnDealt(gWorld.mPlayers[b]->mComputerPlayer, c, unit): the per-unit interface's hit event
            // (player/tech round 8; was EECPNextUnits.cpp's)
            EE_UNITS_EU_ON_DEALT => {
                let cp = (*crate::world::player_fields::objects_of(world_player(b as u64))).mComputerPlayer as u64;
                if cp != 0 {
                    let state = (*crate::cp::objects::objects_of(cp)).mUnitsState;
                    if !state.is_null() && unit != 0 {
                        crate::ai::units_bind::ee_ai_units_on_dealt(state, cp as usize as _, c as c_long, unit);
                    }
                }
                0
            }
            // units round 16 (fork C): the air traffic's tile distance (`theOther`: `a`, else the unit)
            EE_UNITS_EU_TILE_DISTANCE_SQUARED => i64::from(atc::unit_tile_distance_squared(p(unit), p(o.0)).to_bits()),
            // units round 15 (fork D): the class's badly-hurt body
            EE_UNITS_EU_BADLY_HURT => {
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_BADLY_HURT,
                    (*u.uf()).mUnitClass as *mut _,
                    std::ptr::null_mut(),
                    unit,
                    0,
                    0,
                    std::ptr::null_mut(),
                );
                0
            }
            EE_UNITS_EU_COMPLEX => u.complex().0 as i64,
            EE_UNITS_EU_IN_CINEMATIC => {
                i64::from(*(core::ptr::addr_of!((*world_fields()).mInCinematic) as *const u8) != 0)
            }
            EE_UNITS_EU_REGIONS => {
                let map = world_map();
                if map == 0 {
                    0
                } else {
                    let t = WorldRead::begin();
                    crate::world::MapView::of(&t, map).map_or(0, |m| m.as_map().unit_regions_handle() as i64)
                }
            }
            EE_UNITS_EU_SET_TILE => {
                *at::<usize>(unit, l.unit_tile()) = map_tile(b, c) as usize;
                0
            }
            EE_UNITS_EU_MAP_TILE_EXISTS => i64::from(map_tile(b, c) != 0),
            EE_UNITS_EU_TERRAIN_OF => {
                crate::world::map::tile_mut(word(o.0, l.unit_tile())).map_or(0, |t| i64::from(t.terrain_type()))
            }
            // units round 14: EEComplexUnit::ApplyMorale (the formula's CBMO record as the C++ made it)
            EE_UNITS_EU_APPLY_MORALE => {
                let cx = u.complex().cx();
                let rules = &crate::tech::civ::rules().combat;
                #[allow(clippy::unnecessary_cast)] // `c_long` is 64 bits off Windows
                let input = crate::combat::EeCombatMoraleIn {
                    value: b as i32,
                    positive: (*cx).mPositiveMorale as i32,
                    negative: (*cx).mNegativeMorale as i32,
                    positive_share: rules.positive_morale,
                    negative_share: rules.negative_morale,
                };
                i64::from(crate::combat::captured::ee_combat_morale_captured(&input))
            }
            EE_UNITS_EU_HIT_FORMULA => {
                let input = crate::combat::EeCombatHitPointsIn {
                    hit_points: b as i32,
                    damage: c as i32,
                    max_hit_points: long((*u.stats()).mMaxHitPoints) as i32,
                };
                let out = crate::combat::captured::ee_combat_hit_points_captured(&input);
                CU_VIEW_HIT_OUT.with(|h| h.set(out));
                0
            }
            EE_UNITS_EU_HIT_BADLY_HURT => i64::from(CU_VIEW_HIT_OUT.with(|h| h.get()).badly_hurt),
            EE_UNITS_EU_HIT_NEW_POINTS => i64::from(CU_VIEW_HIT_OUT.with(|h| h.get()).hit_points),
            EE_UNITS_EU_DISABLED_UNPROTECTED => i64::from(disabled_unprotected(u.complex())),
            EE_UNITS_EU_START_UNDER_ATTACK => {
                body(EE_UNITS_CU_DO_START_ACTION, u.complex().0, CU_VIEW_ACTION_UNDER_ATTACK, 0, 0)
            }
            EE_UNITS_EU_SET_LAST_ATTACKER => {
                crate::units::eu_more::game::ee_units_eu_more(
                    crate::units::eu_more::EE_UNITS_EUM_DO_SET_LAST_ATTACKER,
                    u.complex().0 as usize as _,
                    a as usize as _,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_EU_TARGETABLE => {
                i64::from(crate::units::uu_ffi::ee_units_uu_targetable(unit, (*o.uf()).mUnitClass as u64, 0))
            }
            EE_UNITS_EU_CLOAKED_ENEMY => {
                i64::from(crate::units::uu_ffi::ee_units_uu_cloaked_enemy(unit, current_player()?))
            }
            EE_UNITS_EU_REGIONS_SIZE => {
                i64::from((*(a as usize as *const crate::combat::regions::EeCombatUnitRegions)).size())
            }
            EE_UNITS_EU_PREVIOUS_PART => h((*u.complex().cx()).mPreviousPart),
            EE_UNITS_EU_NO_PREVIOUS_PART => i64::from((*u.complex().cx()).mPreviousPart.is_null()),
            EE_UNITS_EU_HIT_POINTS => long((*u.uf()).mHitPoints),
            EE_UNITS_EU_SET_HIT_POINTS => {
                (*u.uf()).mHitPoints = b as c_long;
                0
            }
            EE_UNITS_EU_HAS_SPARKS => i64::from(!(*u.links()).mImpactSparksEffect.is_null()),
            EE_UNITS_EU_HAS_BLOOD => i64::from(!(*u.links()).mImpactBloodEffect.is_null()),
            EE_UNITS_EU_HAS_DEATH_EFFECT => i64::from(!(*u.links()).mDeathEffect.is_null()),
            EE_UNITS_EU_DAMAGE_EFFECT => h((*u.links()).mDamageEffect),
            EE_UNITS_EU_ON_MAP => i64::from(word(o.0, l.unit_tile_node()) != 0),
            EE_UNITS_EU_HAS_TILE_NODE => i64::from(word(unit, l.unit_tile_node()) != 0),
            EE_UNITS_EU_SHOWS_DAMAGE => {
                i64::from(word(unit, l.unit_tile_node()) == 0 || flag!(u.complex().cx(), mIsBuilt))
            }
            EE_UNITS_EU_IS_ENEMY => {
                let (mine, theirs) = (P(u.player()), P(o.player()));
                i64::from(theirs.0 != mine.0 && mine.enemy_of(theirs) != 0)
            }
            EE_UNITS_EU_ENEMY_OF => i64::from(P(u.player()).enemy_of(P(o.player())) != 0),
            EE_UNITS_EU_SAME_PLAYER => i64::from(o.player() == u.player()),
            EE_UNITS_EU_OWNER => h((*o.complex().cx()).mOwner),
            EE_UNITS_EU_COMPLEX_OF => o.complex().0 as i64,
            EE_UNITS_EU_IS_IDLE => {
                let action = (*u.complex().cx()).mCommand as u64;
                i64::from(action != 0 && *at::<u32>(action, l.action_type) == CU_VIEW_ACTION_IDLE)
            }
            EE_UNITS_EU_NUM_PLAYERS => ulong((*world_rts()).mNumPlayers),
            EE_UNITS_EU_FIRST_PLAYER_ID => ulong((*P(world_player(0)).rts()).mPlayerID),
            EE_UNITS_EU_IS_CURRENT_PLAYER => {
                let current = (*world_fields()).mCurrentPlayer;
                if !(0..17).contains(&current) {
                    return None;
                }
                i64::from(u.player() == world_player(current as i64 as u64))
            }
            EE_UNITS_EU_HAS_MAP => i64::from(!(*world_rts()).mMap.is_null()),
            EE_UNITS_EU_TILE_X => long((*o.rts()).mTileX),
            EE_UNITS_EU_TILE_Y => long((*o.rts()).mTileY),
            EE_UNITS_EU_SET_TILE_X => {
                (*u.rts()).mTileX = b as c_long;
                0
            }
            EE_UNITS_EU_SET_TILE_Y => {
                (*u.rts()).mTileY = b as c_long;
                0
            }
            EE_UNITS_EU_TILE => word(unit, l.unit_tile()) as i64,
            EE_UNITS_EU_CONTAINER => h((*U(a, l).cx()).mContainer),
            EE_UNITS_EU_CATEGORY => ulong((*u.class()).mCategory),
            EE_UNITS_EU_UNIT_TYPE => ulong((*u.class()).mUnitType),
            EE_UNITS_EU_CLASS_TILE_SIZE => long((*u.class()).mTileSize),
            EE_UNITS_EU_CLASS_INACTIVE => i64::from(flag!(u.class(), mIsInactive)),
            EE_UNITS_EU_HAS_INFLUENCE => i64::from((*u.class()).mInfluence != 0),
            EE_UNITS_EU_CLASS_HIDES => {
                let k = u.class();
                i64::from(
                    flag!(k, mIsObstacle)
                        && (*k).mDomains & CU_VIEW_MOVEMENT_AIR == 0
                        && !flag!(k, mIsProjectile)
                        && (*k).mMaxVelocity == 0.0,
                )
            }
            EE_UNITS_EU_COMPLEX_CATEGORY => ulong((*u.complex().class()).mCategory),
            EE_UNITS_EU_TARGET_SEARCH_TIMER => long((*u.complex().cx()).mTargetSearchTimer),
            EE_UNITS_EU_CLEAR_TARGET_SEARCH_TIMER => {
                (*u.complex().cx()).mTargetSearchTimer = 0;
                0
            }
            EE_UNITS_EU_AMMUNITION => ulong((*u.complex().cx()).mAmmunition),
            EE_UNITS_EU_FLIGHT_TIME => long((*u.complex().cx()).mFlightTime),
            EE_UNITS_EU_CLEAR_FLIGHT_TIME => {
                (*u.complex().cx()).mFlightTime = 0;
                0
            }
            EE_UNITS_EU_KEEP_COLLISION_COUNT => {
                let cx = u.complex().cx();
                (*cx).mF24C = (*cx).mCollisionResolutionCount;
                0
            }
            EE_UNITS_EU_CLEAR_COLLISION_COUNT => {
                (*u.complex().cx()).mCollisionResolutionCount = 0.0;
                0
            }
            EE_UNITS_EU_PLAYER_ID => ulong((*P(u.player()).rts()).mPlayerID),
            EE_UNITS_EU_MARK_MOVED => {
                (*u.uf()).mHiddenFlags |= CU_VIEW_HIDDEN_FLAG_MOVED;
                0
            }
            EE_UNITS_EU_HAS_DEATH_SOUND => i64::from(!(*u.stats_links()).mDeathSound.is_null()),
            EE_UNITS_EU_CARRIES => i64::from((*u.stats()).mCarryAmount > 0),
            EE_UNITS_EU_SET_RESOURCE_AMOUNT => {
                (*u.uf()).mResourceAmount = b as c_long;
                0
            }
            EE_UNITS_EU_TAKE_RESOURCE => {
                (*u.uf()).mResourceAmount = (*u.uf()).mResourceAmount.wrapping_sub(b as c_long);
                0
            }
            EE_UNITS_EU_RESOURCE_AMOUNT => long((*u.uf()).mResourceAmount),
            EE_UNITS_EU_RESOURCE_AMOUNT_OF => long((*o.uf()).mResourceAmount),
            EE_UNITS_EU_RESOURCE_TYPE_OF => ulong((*o.uf()).mResourceType),
            EE_UNITS_EU_CATEGORY_OF => ulong((*o.class()).mCategory),
            EE_UNITS_EU_UNIT_TYPE_OF => long((*o.class()).mUnitType as c_long),
            EE_UNITS_EU_TILE_SIZE_OF => long((*o.class()).mTileSize),
            EE_UNITS_EU_IS_BUILT_OF => i64::from(flag!(o.complex().cx(), mIsBuilt)),
            EE_UNITS_EU_HIT_POINTS_OF => long((*o.uf()).mHitPoints),
            EE_UNITS_EU_FULL_HEALTH_OF => i64::from((*o.uf()).mHitPoints == (*o.stats()).mMaxHitPoints),
            _ => return None,
        }
    };
    Some(v)
}

/// The answer of the unit host's eu_more.rs statement `op` (EEUnit.cpp; eu_more.rs's and eu_describe.rs's statements)
/// when it is a plain record read or store (None: the game's host answers it).
///
/// # Safety
/// As the host's: `unit` a live `EEUnit` (or the unit being made), `a` the statement's object.
pub(crate) unsafe fn eum_view(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::eu_describe::*;
    use crate::units::eu_more::*;
    let l = layout();
    let u = U(unit, l);
    let o = U(a, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            EE_UNITS_EUM_GAME_TIME => game_time(),
            EE_UNITS_EUM_AS_UNIT => {
                if a != 0 && *at::<u8>(a, l.unit_object_kind()) >= crate::units::kinds::EE_OBJECT_UNIT {
                    a as i64
                } else {
                    0
                }
            }
            EE_UNITS_EUM_ZERO_HIT_POINTS => {
                (*u.uf()).mHitPoints = 0;
                0
            }
            EE_UNITS_EUM_SET_HIT_POINTS_FIELD => {
                (*u.uf()).mHitPoints = b as c_long;
                0
            }
            EE_UNITS_EUM_HIT_POINTS_OF => long((*o.uf()).mHitPoints),
            EE_UNITS_EUM_HAS_COMPLEX => i64::from(!(*u.uf()).mComplexUnit.is_null()),
            EE_UNITS_EUM_COPY_RESOURCE_TYPE => {
                (*u.uf()).mResourceType = (*o.uf()).mResourceType;
                0
            }
            EE_UNITS_EUM_COPY_RESOURCE_AMOUNT => {
                (*u.uf()).mResourceAmount = (*o.uf()).mResourceAmount;
                0
            }
            EE_UNITS_EUM_ZERO_RESOURCE_AMOUNT => {
                (*u.uf()).mResourceAmount = 0;
                0
            }
            EE_UNITS_EUM_RESOURCE_TYPE_NONE => {
                (*u.uf()).mResourceType = CU_VIEW_RESOURCE_NONE;
                0
            }
            EE_UNITS_EUM_HAS_RESOURCE => i64::from((*u.uf()).mResourceType != CU_VIEW_RESOURCE_NONE),
            EE_UNITS_EUM_SET_PLAYER => {
                *at::<usize>(unit, l.unit_player()) = a as usize;
                0
            }
            EE_UNITS_EUM_SET_CLASS => {
                (*u.uf()).mUnitClass = a as usize as _;
                0
            }
            EE_UNITS_EUM_SET_COMPLEX_SELF => {
                (*u.uf()).mComplexUnit = unit as usize as _;
                0
            }
            EE_UNITS_EUM_CLEAR_CLASS => {
                (*u.uf()).mUnitClass = std::ptr::null_mut();
                0
            }
            EE_UNITS_EUM_CLEAR_COMPLEX => {
                (*u.uf()).mComplexUnit = std::ptr::null_mut();
                0
            }
            EE_UNITS_EUM_CLEAR_HIDDEN => {
                (*u.uf()).mHiddenFlags = 0;
                0
            }
            EE_UNITS_EUM_CLEAR_STATS => {
                (*u.uf()).mStats = std::ptr::null_mut();
                0
            }
            EE_UNITS_EUM_CATEGORY_OF => ulong((*o.class()).mCategory),
            EE_UNITS_EUM_LAST_ATTACKER => h((*u.cx()).mLastAttacker),
            EE_UNITS_EUM_SET_LAST_ATTACKER => {
                (*u.cx()).mLastAttacker = a as usize as _;
                0
            }
            EE_UNITS_EUM_CX_ZERO_DISABLED_REASON => {
                (*u.cx()).mDisabledReason = 0;
                0
            }
            EE_UNITS_EUM_SET_OBJECT_KIND => {
                *at::<u8>(unit, l.unit_object_kind()) = b as u8;
                0
            }
            EE_UNITS_EUM_SET_INVALID => {
                *(addr_of!((*u.rts()).mIsValid) as *mut u8) = 0;
                0
            }
            _ => return None,
        }
    };
    Some(v)
}

/// The answer of `ee_units_uh_host`'s statement `op` (EEUnitHost.cpp; uh_body.rs's statements: units by id, other
/// objects by address) when it is a plain record read or store (None: the game's host answers it).
///
/// # Safety
/// As the host's: the ids name units of the world, the objects are live, on the simulation thread.
pub(crate) unsafe fn uh_view(op: i32, a: u64, b: u64, _c: i64, _d: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::goal_spec::resolve;
    use crate::units::uh_body::*;
    let l = layout();
    // `ComplexOf(a)` / `UnitOf(a)` (the registry's unit of the id a), the object b
    let id = || U(resolve(a as u32), l);
    let o = U(b, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            EE_UNITS_UH_MAP_TILE => map_tile(_c, _d),
            EE_UNITS_UH_TILE_UNITS => {
                crate::world::map::tile_mut(b).map_or(0, |t| crate::world::map::tile_cursor::first(t) as i64)
            }
            EE_UNITS_UH_NODE_NEXT => crate::world::map::tile_cursor::next(b) as i64,
            EE_UNITS_UH_TILE_HEIGHT => {
                f[0] = crate::world::map::tile_mut(b).map_or(0.0, |t| t.height());
                0
            }
            EE_UNITS_UH_TILE_X => long((*id().rts()).mTileX),
            EE_UNITS_UH_TILE_Y => long((*id().rts()).mTileY),
            EE_UNITS_UH_OBJECT_ID => i64::from(low32((*o.rts()).mUnitID)),
            EE_UNITS_UH_SET_SHIFT_QUEUED => {
                (*id().complex().cx()).mHasShiftQueuedBuild = true;
                0
            }
            EE_UNITS_UH_PLAYER_ID => ulong((*P(a).rts()).mPlayerID),
            EE_UNITS_UH_UNIT_TYPE_OF => ulong((*o.class()).mUnitType),
            EE_UNITS_UH_COMPLEX_OF_UNIT => o.complex().0 as i64,
            EE_UNITS_UH_COMPLEX | EE_UNITS_UH_UNIT_OF => id().0 as i64,
            EE_UNITS_UH_UNIT_TILE => {
                let unit = id().0;
                if unit == 0 {
                    0
                } else {
                    word(unit, l.unit_tile()) as i64
                }
            }
            EE_UNITS_UH_MAX_VELOCITY => {
                f[0] = (*id().stats()).mMaxVelocity;
                0
            }
            EE_UNITS_UH_GOAL_STATE => h((*id().cx()).mGoalState),
            EE_UNITS_UH_GOAL_KIND => i64::from(crate::units::goal_obj::goal_kind_at(b as usize)),
            EE_UNITS_UH_HAS_TILE_NODE => i64::from(word(b, l.unit_tile_node()) != 0),
            EE_UNITS_UH_STATS_CREATION_SOUND => h((*o.stats_links()).mCreationSound),
            EE_UNITS_UH_CAN_GARRISON => i64::from(flag!(id().class(), mCanGarrison)),
            // units round 22 (was the C++ host's, with its sUhPower): the Bundeswehr power's technology is node b's
            // first prerequisite
            EE_UNITS_UH_NODE_BUNDESWEHR => {
                let bundeswehr = crate::tech_consts::EECivPowerID::kCivPowerBundeswehr as i32;
                let t = crate::world::WorldRead::begin();
                let first = crate::world::tech_view::NodeView::of(&t, b)
                    .and_then(|n| n.data())
                    .map(|d| (*d.ptr()).mPrerequisite1 as i64);
                i64::from(
                    crate::tech::civ::tables()
                        .power(bundeswehr)
                        .is_some_and(|p| first == Some(i64::from(p.mTechnology))),
                )
            }
            EE_UNITS_UH_CURRENT_PLAYER_ID => {
                let current = (*world_fields()).mCurrentPlayer;
                if !(0..17).contains(&current) {
                    return None;
                }
                ulong((*P(world_player(current as i64 as u64)).rts()).mPlayerID)
            }
            _ => return None,
        }
    };
    Some(v)
}

/// `gWorld.GetCurrentPlayer()` (None for an index outside the 17 slots, which the C++ read past)
///
/// # Safety
/// The world is live.
unsafe fn current_player() -> Option<u64> {
    // SAFETY: the caller's contract
    unsafe {
        let current = (*world_fields()).mCurrentPlayer;
        (0..17).contains(&current).then(|| world_player(current as i64 as u64))
    }
}

/// The answer of the AI step's statement `op` (ai.rs's statements; the calls: EEUnitAI.cpp) when it is a plain
/// record read or store (None: the game's host answers it).
///
/// # Safety
/// As the host's: `unit` the live complex unit stepped, `a` the statement's object.
pub(crate) unsafe fn ai_view(op: i32, unit: u64, a: u64, b: i64) -> Option<i64> {
    use crate::units::ai::*;
    let l = layout();
    let u = U(unit, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            // units round 15 (fork D): the statements that were one Rust call
            EE_UNITS_AI_H_DROP_FINISHED_GOALS => {
                goals::ee_units_unit_drop_finished_goals(unit, false);
                0
            }
            EE_UNITS_AI_H_UPDATE_CAMOUFLAGE => body(EE_UNITS_CU_DO_UPDATE_CAMOUFLAGE, unit, b as c_long as i64, 0, 0),
            EE_UNITS_AI_H_COMMAND_TYPE => u.command_type(),
            EE_UNITS_AI_H_NEXT_TRIGGER_TIME => ulong((*u.cx()).mNextTriggerTime),
            EE_UNITS_AI_H_GOAL_KIND => u.goal_kind().map_or(-1, i64::from),
            EE_UNITS_AI_H_COMMAND => h((*u.cx()).mCommand),
            EE_UNITS_AI_H_HAS_GOAL => i64::from(!(*u.cx()).mGoalState.is_null()),
            EE_UNITS_AI_H_ACTION_TYPE => i64::from(*at::<u32>(a, l.action_type)),
            EE_UNITS_AI_H_SET_COMMAND => {
                (*u.cx()).mCommand = a as usize as _;
                0
            }
            EE_UNITS_AI_H_SET_NEXT_TRIGGER_TIME => {
                (*u.cx()).mNextTriggerTime = b as c_ulong;
                0
            }
            EE_UNITS_AI_H_UNIT_ID => ulong((*u.rts()).mUnitID),
            EE_UNITS_AI_H_IS_CITIZEN => i64::from(flag!(u.cx(), mIsCitizen)),
            EE_UNITS_AI_H_GAME_TIME => {
                let physics = word(l.physics_pointer, 0);
                long((*at::<crate::units::physics_save::EeUnitsPhysicsSaved>(physics, l.physics_saved)).mGameTime)
            }
            _ => return None,
        }
    };
    Some(v)
}

/// The answer of the cloaking utilities' statement `op` (uu_cloak.rs's statements) when it is a plain record read or
/// store (None: a world call, the sight host's: EEComplexUnit.cpp). Units round 14: EECloakingUtilities.cpp is gone.
///
/// # Safety
/// As the host's: `a` the statement's live object.
pub(crate) unsafe fn ck_view(op: i32, a: u64, c: i64, d: i64, f: &mut [f32; 4]) -> Option<i64> {
    use crate::units::uu_cloak::*;
    let l = layout();
    let o = U(a, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            EE_UNITS_CK_COMMAND_TYPE => o.command_type(),
            EE_UNITS_CK_ROT_FRACTION => {
                bits((*o.complex().cx()).mRottingAwayTime as f32 / (*o.class()).mRottingTime as f32)
            }
            EE_UNITS_CK_HAS_ROTTING_TIME => i64::from((*o.class()).mRottingTime != 0),
            EE_UNITS_CK_IS_CLOAKABLE => i64::from(flag!(o.cx(), mIsCloakable)),
            EE_UNITS_CK_IS_CLOAKED => i64::from(flag!(o.cx(), mIsCloaked)),
            EE_UNITS_CK_OPACITY => bits((*o.cx()).mOpacity),
            EE_UNITS_CK_CURRENT_PLAYER => current_player()? as i64,
            EE_UNITS_CK_PLAYER => o.player() as i64,
            EE_UNITS_CK_ENEMY_OF_VIEWER => ulong(P(o.player()).enemy_of(P(current_player()?))),
            EE_UNITS_CK_OBSERVER => i64::from(flag!(P(current_player()?).rts(), mObserverMode)),
            EE_UNITS_CK_SET_FLOAT => {
                *at::<f32>(a, 0) = f[0];
                0
            }
            EE_UNITS_CK_CLOAKED => long((*o.cx()).mCloaked as c_long),
            EE_UNITS_CK_CLEAR_CLOAKED => {
                (*o.cx()).mCloaked = 0;
                0
            }
            EE_UNITS_CK_KEEP_CLOAK => {
                (*o.cx()).mCloaked = c as u32 as c_ulong;
                0
            }
            EE_UNITS_CK_TERRAIN => match map_tile(c, d) {
                0 => -1,
                tile => crate::world::map::tile_mut(tile as u64).map_or(-1, |t| i64::from(t.terrain_type())),
            },
            EE_UNITS_CK_IS_EDGE => {
                let t = WorldRead::begin();
                let m = crate::world::MapView::of(&t, world_map())?;
                let r = &m.as_map().rts;
                let (x, y) = (c as c_long, d as c_long);
                i64::from(
                    x.wrapping_add(y) == r.mL195608
                        || y.wrapping_sub(x) == r.mL195610
                        || x.wrapping_add(y) == r.mL19560C
                        || x.wrapping_sub(y) == r.mL195610,
                )
            }
            EE_UNITS_CK_IS_LAND => i64::from(crate::astar::continent_grid::is_land(c as i32)),
            EE_UNITS_CK_FIRST_UNIT => world_word(l.world_units_first) as i64,
            EE_UNITS_CK_NEXT_UNIT => word(word(a, l.unit_tile_node()), 0) as i64,
            EE_UNITS_CK_TILE_X => long((*o.rts()).mTileX),
            EE_UNITS_CK_TILE_Y => long((*o.rts()).mTileY),
            EE_UNITS_CK_COMPLEX_OF => o.complex().0 as i64,
            EE_UNITS_CK_DOMAINS => i64::from((*o.class()).mDomains),
            EE_UNITS_CK_UNIT_TYPE => ulong((*o.class()).mUnitType),
            EE_UNITS_CK_SET_PLANET => {
                (*o.cx()).mPlanetID = c as u16;
                0
            }
            _ => return None,
        }
    };
    Some(v)
}

/// The answer of the store host's statement `op` (us_check.rs's and us_fill.rs's statements; units round 14: every
/// statement, the C++ host EEUnitStore.cpp deleted; None: an unknown op, 0).
///
/// # Safety
/// As the host's: `a` the statement's live unit or player.
pub(crate) unsafe fn us_view(op: i32, a: u64, b: i64, c: u64, out: *mut std::ffi::c_void) -> Option<i64> {
    use crate::units::us_check::*;
    use crate::units::us_fill::*;
    let l = layout();
    let o = U(a, l);
    // SAFETY: the host's contract: each statement reads a member of live objects, as its C++ did
    let v = unsafe {
        match op {
            EE_UNITS_US_FILL => {
                crate::units::us_fill::game::ee_units_store_fill(out.cast(), a, b as u32, c);
                0
            }
            EE_UNITS_US_CHAIN_FIRST => world_word(l.world_units_first) as i64,
            // `mTileNode->mNext` (an `RTSUnitLink`: `mNext`, then `mPrev`)
            EE_UNITS_US_CHAIN_NEXT => word(word(a, l.unit_tile_node()), 0) as i64,
            EE_UNITS_US_CHECKSUM => {
                // the virtual `GetChecksum`: `EEUnit`'s returns 0, `EEComplexUnit`'s is the cu body's
                if *at::<u8>(a, l.unit_object_kind()) >= crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                    i64::from(crate::units::cu_body::game::ee_units_cu_body(
                        EE_UNITS_CU_DO_GET_CHECKSUM,
                        a as usize as _,
                        b,
                        0,
                        0,
                    ) as c_long as u32)
                } else {
                    0
                }
            }
            EE_UNITS_US_ORDER_COUNT => crate::app::active_ffi::ee_app_active_list(0, std::ptr::null_mut(), 0) as i64,
            EE_UNITS_US_ORDER_ID => i64::from(crate::app::active_ffi::ee_app_active_at(0, b as usize)),
            EE_UNITS_US_TICK => {
                let physics = word(l.physics_pointer, 0);
                if physics == 0 {
                    0
                } else {
                    ulong(
                        (*at::<crate::units::physics_save::EeUnitsPhysicsSaved>(physics, l.physics_saved))
                            .mNumTicksDone,
                    )
                }
            }
            EE_UNITS_US_EXIT => std::process::exit(3),
            EE_UNITS_US_F_ON_MAP => {
                let node = word(a, l.unit_tile_node());
                i64::from(node != 0 && word(node, std::mem::size_of::<usize>() as u64) != 0)
            }
            EE_UNITS_US_B_IN_STORE => i64::from(*at::<u8>(a, l.unit_in_store()) != 0),
            EE_UNITS_US_B_SET_IN_STORE => {
                *at::<bool>(a, l.unit_in_store()) = b != 0;
                0
            }
            EE_UNITS_US_PLAYER => world_player(u64::try_from(b).ok().filter(|&i| i < 17)?) as i64,
            EE_UNITS_US_PLAYER_ID => ulong((*P(a).rts()).mPlayerID),
            EE_UNITS_US_PLAYER_RTS => a as i64,
            EE_UNITS_US_FIRST_UNIT => (*crate::world::player_fields::objects_of(a)).mFirstUnit as i64,
            EE_UNITS_US_NEXT_UNIT => word(a, l.unit_next()) as i64,
            EE_UNITS_US_UNIT_PLAYER => {
                if *at::<u8>(a, l.unit_object_kind()) >= crate::units::kinds::EE_OBJECT_UNIT {
                    o.player() as i64
                } else {
                    0
                }
            }
            EE_UNITS_US_UNIT_ID => i64::from(low32((*o.rts()).mUnitID)),
            EE_UNITS_US_F_OBJECT_KIND => i64::from(*at::<u8>(a, l.unit_object_kind())),
            EE_UNITS_US_F_STATS => h((*o.uf()).mStats),
            EE_UNITS_US_F_LOCATION => bits(o.location(match b {
                0 => 0,
                1 => 1,
                _ => 2,
            })),
            EE_UNITS_US_F_FIELDS => match b {
                0 => o.rts() as i64,
                1 => o.uf() as i64,
                _ => o.cx() as i64,
            },
            EE_UNITS_US_B_RAW_PLAYER => o.player() as i64,
            EE_UNITS_US_B_ENEMY => i64::from(low32(*(*P(a).saved()).mEnemies.get(b as usize)?)),
            _ => return None,
        }
    };
    Some(v)
}

/// `mGoalQueues[queue].mGoals[index]` of a unit (None past the queues; 0 past the goals)
fn goal_at(unit: u64, queue: i64, index: usize) -> Option<u64> {
    let q = *goals::unit_queues(unit).get(queue as usize)?;
    // SAFETY: a live queue of the unit
    Some(unsafe { (*q).goal(index) }.unwrap_or(0))
}

/// The answer of `ee_units_wp_host`'s statement `op` (EEComplexUnit.cpp; waypoints.rs's and the path manager's
/// statements on the unit's goals) when the goal queues answer it (None: the game's host answers it).
pub(crate) fn wp_view(op: i32, unit: u64) -> Option<i64> {
    use crate::units::waypoints::*;
    Some(match op {
        EE_UNITS_WP_QUEUE_LENGTH => goals::queue_len(unit, 0)? as i64,
        EE_UNITS_WP_QUEUE_BACK => goal_at(unit, 0, goals::queue_len(unit, 0)?.wrapping_sub(1))? as i64,
        EE_UNITS_WP_REFRESH_GOALS => {
            goals::refresh_goals(unit);
            0
        }
        EE_UNITS_WP_REFRESH_ACTIVE_GOAL => {
            goals::refresh_active_goal(unit);
            0
        }
        // units round 18: the bounded path tiles are a Rust-owned array of the unit's record
        EE_UNITS_WP_CLEAR_BOUNDED => {
            // SAFETY: the path bodies' live complex unit
            unsafe { (*U(unit, layout()).cx()).mBoundedPathTiles.clear() };
            0
        }
        _ => return None,
    })
}

/// `kUnitCategoryBomb`
const CU_VIEW_CATEGORY_BOMB: c_ulong = 11;

/// The update context's unit and class (`EEUpdateUnit`, `EEUpdateClass`).
///
/// # Safety
/// `ctx` is a sequence's live `EEUpdateContext`.
unsafe fn upd_of(ctx: *mut std::ffi::c_void) -> (U, u64) {
    let l = layout();
    let ctx = ctx as *mut crate::units::upd_entry::EeUnitsUpdateContext;
    // SAFETY: the caller's contract
    unsafe { (U((*ctx).mUnit as u64, l), (*ctx).mClass as u64) }
}

/// The answer of `EEUpdateRead`'s read `code` (EEUnitUpdate.cpp) when it is a plain record read (None: the game's
/// host answers it).
///
/// # Safety
/// `ctx` is a sequence's live `EEUpdateContext`, on the simulation thread.
pub(crate) unsafe fn upd_read_view(ctx: *mut std::ffi::c_void, code: i32) -> Option<i64> {
    use crate::units::actions::*;
    use crate::units::update::*;
    let l = layout();
    // SAFETY: the caller's contract; each read is a member of live objects, as its C++ did
    unsafe {
        let (u, class) = upd_of(ctx);
        let links = &(*(class as usize as *const crate::world::UnitClass)).links;
        Some(match code {
            EE_UNITS_UPD_R_FRAME => ulong(*at::<c_ulong>(u.0, l.complex_frame)),
            EE_UNITS_UPD_R_PHYSICS_MODEL => i64::from(!links.mPhysicsModel.is_null()),
            EE_UNITS_UPD_R_MINE => i64::from(!(*u.cx()).mMine.is_null()),
            EE_UNITS_UPD_R_MINE_RESOURCE_TYPE => ulong((*U((*u.cx()).mMine as u64, l).uf()).mResourceType),
            EE_UNITS_ACT_R_QUEUED_GOALS => i64::from(goals::queue_len(u.0, 0)? > 1),
            EE_UNITS_ACT_R_DEATH_EFFECT => i64::from(!links.mDeathEffect.is_null()),
            EE_UNITS_ACT_R_DEATH_SOUND => i64::from(!(*u.stats_links()).mDeathSound.is_null()),
            EE_UNITS_ACT_R_BLOOD_STAIN => i64::from(!(*u.links()).mBloodStainEffect.is_null()),
            EE_UNITS_ACT_R_HOME_BASE => i64::from(!(*u.cx()).mHomeBase.is_null()),
            EE_UNITS_ACT_R_BOMBER => {
                let projectile = links.mProjectileClass as u64;
                i64::from(
                    projectile != 0
                        && (*(projectile as usize as *const crate::world::UnitClass)).fields.mCategory
                            == CU_VIEW_CATEGORY_BOMB,
                )
            }
            _ => return None,
        })
    }
}

/// The answer of `EEUpdateAct`'s operation `code` (EEUnitUpdate.cpp) when it is a record read or store or one Rust
/// call (None: the game's host does it); the C++ statement's answer (0 for a statement).
///
/// # Safety
/// As [`upd_read_view`]; `a` and `b` the operation's arguments (objects and buffers live for the call).
pub(crate) unsafe fn upd_act_view(ctx: *mut std::ffi::c_void, code: i32, a: i64, b: i64) -> Option<i64> {
    use crate::units::actions::*;
    use crate::units::upd_split::*;
    use crate::units::update::*;
    let l = layout();
    // SAFETY: the caller's contract; each statement reads or writes members of live objects, as its C++ did
    unsafe {
        let (u, _) = upd_of(ctx);
        let unit = u.0;
        Some(match code {
            // units round 16: the goal's start time (its head record)
            EE_UNITS_ACT_GOAL_START_TIME => {
                (*rec::goal((*u.cx()).mGoalState as u64)).start_time = game_time() as c_ulong;
                0
            }
            EE_UNITS_UPD_RELEASE_CONVERSION_EFFECT | EE_UNITS_ACT_RELEASE_CONVERSION_EFFECT => {
                body(EE_UNITS_CU_DO_RELEASE_CONVERSION_EFFECT, unit, 0, 0, 0)
            }
            EE_UNITS_ACT_RELEASE_HEAL_EFFECT => small(EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT, unit, 0, 0),
            EE_UNITS_ACT_SET_ANIMATION => {
                body(EE_UNITS_CU_DO_SET_ANIMATION, unit, a as c_long as i64, -1, i64::from(b != 0))
            }
            EE_UNITS_ACT_UPDATE_WATER_STATE => body(EE_UNITS_CU_DO_UPDATE_WATER_STATE, unit, 0, 0, 0),
            EE_UNITS_ACT_CLEAR_GOALS => body(EE_UNITS_CU_DO_CLEAR_GOALS, unit, a as c_long as i64, 0, 0),
            EE_UNITS_ACT_FLEE_AFTER_CALAMITY => body(EE_UNITS_CU_DO_FLEE_AFTER_CALAMITY, unit, 0, 0, 0),
            EE_UNITS_ACT_START_ACTION => body(EE_UNITS_CU_DO_START_ACTION, unit, a as c_ulong as c_long as i64, 0, 0),
            EE_UNITS_UPD_X_START_ACTION_OF => {
                body(EE_UNITS_CU_DO_START_ACTION, a as u64, b as c_ulong as c_long as i64, 0, 0)
            }
            EE_UNITS_ACT_DROP_PATH => {
                crate::units::waypoints::ee_units_waypoints_drop(unit);
                0
            }
            EE_UNITS_UPD_GOAL_QUEUES => {
                goals::ee_units_goal_queues_tick(unit);
                0
            }
            EE_UNITS_UPD_OPACITY_CHAIN | EE_UNITS_ACT_OPAQUE_CHAIN => {
                let mut value = if code == EE_UNITS_ACT_OPAQUE_CHAIN { 1.0f32 } else { float(a) };
                crate::units::uca_air::game::ee_units_uca_call(
                    crate::units::uca_air::EE_UNITS_UCA_DO_OPACITY_CHAIN,
                    std::ptr::null_mut(),
                    unit as usize as _,
                    0,
                    0,
                    0,
                    &mut value,
                );
                0
            }
            EE_UNITS_UPD_X_OPEN_FRACTION => {
                let v = float(a);
                if (*u.cx()).mOpenFraction != v {
                    (*u.cx()).mOpenFraction = v;
                }
                0
            }
            EE_UNITS_UPD_X_LOCATION_MATRIX => {
                std::ptr::copy_nonoverlapping(at::<f32>(unit, l.complex_location), a as usize as *mut f32, 16);
                0
            }
            EE_UNITS_UPD_X_LOCATION => {
                let out = a as usize as *mut f32;
                for i in 0..3 {
                    *out.add(i) = u.location(i);
                }
                0
            }
            EE_UNITS_UPD_X_SET_CONTACT_LOCATION => {
                let (to, from) = (
                    addr_of_mut!((*u.cx()).mInitialContactLocation).cast::<[f32; 3]>(),
                    *(a as usize as *const [f32; 3]),
                );
                let now = *to;
                if !(now[0] == from[0] && now[1] == from[1] && now[2] == from[2]) {
                    *to = from;
                }
                0
            }
            EE_UNITS_UPD_X_CONTACT_LOCATION => {
                *(a as usize as *mut [f32; 3]) = *addr_of_mut!((*u.cx()).mInitialContactLocation).cast::<[f32; 3]>();
                0
            }
            EE_UNITS_UPD_X_STORE_CONTACT_LOCATION => {
                *addr_of_mut!((*u.cx()).mInitialContactLocation).cast::<[f32; 3]>() = *(a as usize as *const [f32; 3]);
                0
            }
            EE_UNITS_UPD_X_CONTACT_HEADING => bits((*u.cx()).mInitialContactHeading),
            EE_UNITS_UPD_X_STORE_CONTACT_HEADING => {
                (*u.cx()).mInitialContactHeading = float(a);
                0
            }
            EE_UNITS_UPD_X_UNIT => unit as i64,
            EE_UNITS_UPD_X_NEXT_PART_OF => h((*U(a as u64, l).cx()).mNextPart),
            EE_UNITS_UPD_X_CLEAR_HEALEE => {
                (*(ctx as *mut crate::units::upd_entry::EeUnitsUpdateContext)).mHealee = std::ptr::null_mut();
                0
            }
            EE_UNITS_UPD_X_DEATH_SOUND => h((*u.stats_links()).mDeathSound),
            _ => return None,
        })
    }
}

/// The answer of `ee_units_cls_cond_host`'s statement `op` (EEUnitAI.cpp; the trigger answers' and uai_cond.rs's
/// statements) when it is a plain record read or store or one Rust call (None: the game's host answers it).
///
/// # Safety
/// As the host's: `a` the trigger's live complex unit, `b` the statement's object.
pub(crate) unsafe fn cond_host_view(
    op: i32,
    a: u64,
    b: u64,
    c: i64,
    io: &mut crate::units::cls_condition::EeUnitsCondIo,
) -> Option<i64> {
    use crate::units::cls_condition::*;
    use crate::units::uai_cond::*;
    let l = layout();
    let u = U(a, l);
    let o = U(b, l);
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    unsafe {
        // units round 15: the behaviour's flags (an EEUnitBehavior: its record is its only base)
        let behavior = || (*u.cx()).mBehavior as usize as *const ee_data::tables::EeDataUnitBehaviorFields;
        // units round 16 (fork C): the unit's player's air traffic for its class's kind (CondTraffic)
        let traffic = || player_atc(u.player(), long((*u.class()).mAirTrafficType));
        Some(match op {
            // units round 16 (fork C): the one-call statements
            EE_UNITS_COND_CONDITION_TARGET => {
                crate::units::cu_body::game::ee_units_cu_body(EE_UNITS_CU_DO_CONDITION_TARGET, p(a), 0, 0, 0)
            }
            EE_UNITS_UAI_POP_BUILD_TARGET => {
                crate::units::cu_body::game::ee_units_cu_body(EE_UNITS_CU_DO_POP_BUILD_TARGET, p(a), 0, 0, 0)
            }
            EE_UNITS_UAI_SELECT_TO_RELEASE => i64::from(crate::units::ucn_noted::ee_units_ucn_select_to_release(b, a)),
            EE_UNITS_UAI_ENEMIES_NEAR => i64::from(crate::units::ucn_noted::ee_units_ucn_gate_near(b, a, false)),
            EE_UNITS_UAI_PASSER_NEAR => i64::from(crate::units::ucn_noted::ee_units_ucn_gate_near(b, a, true)),
            EE_UNITS_UAI_TRAFFIC_QUEUE_LENGTH => atc::host_queue_length(traffic(), p(a)) as i64,
            EE_UNITS_UAI_REMOVE_PLANE => {
                atc::host_remove_plane(traffic(), p(a), p(b));
                0
            }
            EE_UNITS_UAI_RETURNS_TO_CONTACT => i64::from(flag!(behavior(), mReturnsToInitialContactLocation)),
            // units round 15 (fork D): the class's volcano and sinking bodies (b the class)
            EE_UNITS_UAI_ERUPT_VOLCANO => i64::from(
                crate::units::uc_rest::game::ee_units_uc_rest(
                    crate::units::uc_rest::EE_UNITS_UC_DO_R_ERUPT_VOLCANO,
                    b as usize as *mut _,
                    a as usize as *mut _,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                ) != 0,
            ),
            EE_UNITS_UAI_HAS_SUNK => i64::from(
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    crate::units::cls_dispatch::EE_UNITS_BODY_HAS_SUNK,
                    b as usize as *mut _,
                    a as usize as *mut _,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                ) != 0,
            ),
            EE_UNITS_UAI_CAN_TARGET_ENEMIES => i64::from(flag!(behavior(), mCanTargetEnemies)),
            EE_UNITS_UAI_CAN_FLEE => i64::from(flag!(behavior(), mCanFlee)),
            EE_UNITS_UAI_CAN_PURSUE => i64::from(flag!(behavior(), mCanPursuePastInitialContactLOS)),
            EE_UNITS_COND_IN_REACH => {
                let r = crate::units::u12a_small::game::ee_units_cu_tiny(
                    EE_UNITS_CU_T_DO_IS_IN_REACH,
                    a as usize as _,
                    b as usize as _,
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                );
                i64::from(r != 0)
            }
            EE_UNITS_COND_CAN_REACH => {
                let r = crate::units::cu_small::game::ee_units_cu_small(
                    EE_UNITS_CU_S_DO_CAN_REACH_UNIT,
                    a as usize as _,
                    b as usize as _,
                    0,
                );
                i64::from(r != 0)
            }
            EE_UNITS_UAI_GOAL_KIND => i64::from(crate::units::goal_obj::goal_kind_at(b as usize)),
            EE_UNITS_UAI_GOAL_B1C => i64::from(
                *(addr_of!((*(b as usize as *const crate::units::goal_obj::EeUnitsGoalBase)).b1c) as *const u8) != 0,
            ),
            EE_UNITS_UAI_SEARCH_TIMER => long((*u.cx()).mTargetSearchTimer),
            EE_UNITS_UAI_CONTACT_HEADING => {
                io.f = (*u.cx()).mInitialContactHeading;
                0
            }
            EE_UNITS_UAI_CONTACT_LOCATION => {
                io.p = *addr_of!((*crate::units::rec::complex(a)).mInitialContactLocation).cast::<[f32; 3]>();
                0
            }
            EE_UNITS_UAI_GOAL_STATE => h((*u.cx()).mGoalState),
            EE_UNITS_UAI_ACTIVE_GOAL => h((*u.cx()).mActiveGoal),
            EE_UNITS_UAI_ATTACK_OF => {
                io.f = (*o.stats()).mAttack;
                0
            }
            EE_UNITS_UAI_CATEGORY => ulong((*u.class()).mCategory),
            EE_UNITS_UAI_AS_COMPLEX => {
                if b != 0 && *at::<u8>(b, l.unit_object_kind()) == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                    b as i64
                } else {
                    0
                }
            }
            EE_UNITS_UAI_HAS_COMPUTER => i64::from(P(u.player()).has_computer()),
            EE_UNITS_UAI_HAS_HUMAN => i64::from(P(u.player()).has_human()),
            EE_UNITS_UAI_HAS_BLOCKING => i64::from(!(*u.cx()).mBlockingUnit.is_null()),
            EE_UNITS_UAI_IS_MELEE => i64::from(flag!(u.class(), mIsMelee)),
            EE_UNITS_UAI_VELOCITY => {
                io.f = (*u.cx()).mVelocity;
                0
            }
            EE_UNITS_UAI_COLLISION_COUNT => {
                io.f = (*u.cx()).mCollisionResolutionCount;
                0
            }
            EE_UNITS_UAI_CLEAR_COLLISION_COUNT => {
                (*u.cx()).mCollisionResolutionCount = 0.0;
                0
            }
            EE_UNITS_UAI_HERD => h((*u.cx()).mHerd),
            EE_UNITS_UAI_START_ACTION => body(EE_UNITS_CU_DO_START_ACTION, a, c as c_long as i64, 0, 0),
            EE_UNITS_UAI_ON_MAP => i64::from(word(b, l.unit_tile_node()) != 0),
            EE_UNITS_UAI_DISABLED => i64::from(flag!(o.complex().cx(), mIsDisabled)),
            EE_UNITS_UAI_PROTECTED => {
                let cx = o.complex().cx();
                let reason = (*cx).mDisabledReason;
                i64::from(flag!(cx, mIsDisabled) && (reason == 0x1a || reason == 0x1c))
            }
            EE_UNITS_UAI_SAME_PLAYER => i64::from(o.player() == u.player()),
            EE_UNITS_UAI_STANCE => ulong(P(u.player()).enemy_of(P(o.player()))),
            EE_UNITS_UAI_EXITING_ID => long((*u.cx()).mExitingUnitID),
            EE_UNITS_UAI_CLEARANCE => i64::from(flag!(o.cx(), mIsClearanceGranted)),
            EE_UNITS_UAI_SET_EXITING => {
                (*u.cx()).mExitingUnitID = c as c_long;
                0
            }
            EE_UNITS_UAI_RESTART_SEARCH => {
                (*u.cx()).mTargetSearchTimer = (*u.class()).mTargetSearchInterval;
                0
            }
            EE_UNITS_UAI_COMPLEX_OF => o.complex().0 as i64,
            _ => return None,
        })
    }
}

/// `kUnitCategoryResource`
const CU_VIEW_CATEGORY_RESOURCE: c_ulong = 1;

thread_local! {
    /// `RepairPointers`' kept cargo (its local vector)
    /// `RepairPointers`' kept research (its local vector)
    static REPAIR_RESEARCH: std::cell::RefCell<Vec<crate::world::unit_fields::EeUnitsProductionEntry>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// the load's build queue entry's second (its scratch value)
    static LOAD_SECOND: std::cell::Cell<c_ulong> = const { std::cell::Cell::new(0) };
    /// the load's slot of the next held unit or unit variable (its scratch value)
    static LOAD_SLOT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static REPAIR_CARGO: std::cell::RefCell<Vec<*mut crate::world::unit_fields::EeCxxComplexUnit>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `EEProductionEntry{technology, flag != 0}` (the host's EECuEntry)
fn production_entry(technology: i64, flag: i64) -> crate::world::unit_fields::EeUnitsProductionEntry {
    crate::world::unit_fields::EeUnitsProductionEntry {
        mTechnology: technology as c_long,
        mFlag: c_long::from(flag != 0),
    }
}

/// `USavedID(p)`: a saved id held in a pointer member (its low 32 bits)
fn saved_id<T>(p: *mut T) -> i64 {
    i64::from(p as usize as u32)
}

/// The answer of `ee_units_dop_host`'s statement `op` (EEComplexDoppelganger.cpp; dop_repair.rs's, dop_file.rs's,
/// dop_load.rs's and dop_more.rs's statements) when it is a plain record read or store or one Rust call (None: the
/// game's host answers it). `fields` is a doppelganger's record (`EeUnitsComplexDopFields::of`).
///
/// # Safety
/// As the host's: `unit` the body's live complex unit or doppelganger, `a` the statement's object.
#[allow(clippy::unnecessary_cast)] // c_long/c_ulong are 32-bit on Windows, 64-bit on LP64
pub(crate) unsafe fn dop_view(
    op: i32,
    unit: u64,
    a: u64,
    b: i64,
    c: i64,
    fields: &mut dyn FnMut() -> *mut crate::units::obj_fields::EeUnitsComplexDopFields,
) -> Option<i64> {
    use crate::units::dop_file::*;
    use crate::units::dop_load::*;
    use crate::units::dop_more::*;
    use crate::units::dop_repair::*;
    let l = layout();
    let u = U(unit, l);
    let o = U(a, l);
    // SAFETY: the host's contract: the live unit's held unit `i`
    let held = |i: i64| unsafe { (*u.cx()).mHeldUnits.as_mut_slice().as_mut_ptr().add(i as usize) as *mut usize };
    // SAFETY: the host's contract: each statement reads or writes a member of live objects, as its C++ did
    unsafe {
        Some(match op {
            // units round 16 (fork C): the old save's attack goal takes the unit as its attacker again
            EE_UNITS_DOP_SET_ATTACKER => {
                crate::combat::goal_attack::ee_combat_attack_set_field(a, 0, unit);
                0
            }
            // units round 16: a tech node's and its data's members
            EE_UNITS_DOP_NODE_DISALLOW => {
                (*rec::node(a)).mIsAllowed = false;
                0
            }
            EE_UNITS_DOP_NODE_KIND => long((*rec::node_data(a)).mKind),
            // the complex unit's
            EE_UNITS_DOP_COMMAND_IS_NULL => i64::from((*u.cx()).mCommand.is_null()),
            EE_UNITS_DOP_HAS_CLASS => i64::from(!(*u.uf()).mUnitClass.is_null()),
            // the cargo (units round 18: a Rust-owned array; RepairPointers' kept cargo a scratch list)
            EE_UNITS_DOP_BUILD_QUEUE_CLEAR => {
                (*u.cx()).mBuildQueue.clear();
                0
            }
            EE_UNITS_DOP_SCRATCH_RESEARCH_CLEAR => {
                REPAIR_RESEARCH.with_borrow_mut(|v| v.clear());
                0
            }
            EE_UNITS_DOP_SCRATCH_RESEARCH_PUSH => {
                REPAIR_RESEARCH.with_borrow_mut(|v| v.push((*u.cx()).mBuildQueue.as_slice()[b as usize]));
                0
            }
            EE_UNITS_DOP_BUILD_QUEUE_ASSIGN => {
                REPAIR_RESEARCH.with_borrow(|v| (*u.cx()).mBuildQueue.assign(v));
                0
            }
            // units round 18: the repair's statements that were one Rust call
            EE_UNITS_DOP_HAS_LOADED_ID => i64::from(crate::units::player_lists::ee_units_lists_has(
                crate::units::player_lists::player_lists(u.player()),
                crate::units::player_lists::EE_UNITS_LISTS_LOADED_IDS,
                b as c_ulong as u64,
            )),
            EE_UNITS_DOP_ADD_STRANDED => {
                crate::units::player_lists::ee_units_lists_add(
                    crate::units::player_lists::player_lists(u.player()),
                    crate::units::player_lists::EE_UNITS_LISTS_STRANDED,
                    unit,
                );
                0
            }
            EE_UNITS_DOP_ADD_REPATROL => {
                crate::units::player_rest::game::ee_units_player_rest(
                    p(u.player()),
                    crate::units::player_rest::EE_UNITS_PLAYER_REST_ADD_TO_REPATROL,
                    unit,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_DOP_PLAYER_PATROL_GROUP => crate::units::player_body::game::ee_units_player_body(
                p(u.player()),
                crate::units::player_body::EE_UNITS_PLAYER_DO_PATROL_GROUP,
                saved_id((*u.cx()).mPatrolGroup) as u64,
                0,
                0,
                0.0,
            ),
            EE_UNITS_DOP_MAKE_AREA_EFFECTS => body(EE_UNITS_CU_DO_MAKE_AREA_EFFECTS, unit, 0, 0, 0),
            EE_UNITS_DOP_REFERENCE => {
                crate::units::cu_fwd_view::unit_reference(a);
                0
            }
            EE_UNITS_DOP_CONTACTS_TAKE..=EE_UNITS_DOP_CONTACTS_ADD => {
                return crate::units::dop_contacts::restore_op(op, a, b, c)
            }
            // units round 18 (fork B): the statements that were one Rust call (the doppelganger's base bodies, the
            // goal queues, the fractions) or a plain store
            EE_UNITS_DOP_BASE_LOAD => crate::units::dm_dop::game::ee_units_dm_dop(
                crate::units::dm_dop::EE_UNITS_DM_DG_DO_LOAD,
                p(unit),
                p(a),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) as c_long as i64,
            EE_UNITS_DOP_BASE_SAVE => crate::units::dm_dop::game::ee_units_dm_dop(
                crate::units::dm_dop::EE_UNITS_DM_DG_DO_SAVE,
                p(unit),
                p(a),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) as c_long as i64,
            EE_UNITS_DOP_BASE_INITIALIZE => {
                crate::units::dm_dop::game::ee_units_dm_dop(
                    crate::units::dm_dop::EE_UNITS_DM_DG_DO_INITIALIZE,
                    p(unit),
                    p(a),
                    p(b as u64),
                    p(c as u64),
                );
                0
            }
            EE_UNITS_DOP_BASE_INITIALIZE_COPY => {
                crate::units::dm_dop::game::ee_units_dm_dop(
                    crate::units::dm_dop::EE_UNITS_DM_DG_DO_INITIALIZE_COPY,
                    p(unit),
                    p(a),
                    p(b as u64),
                    p(c as u64),
                );
                0
            }
            EE_UNITS_DOPX_BASE_CLEAR => {
                crate::units::dm_dop::game::ee_units_dm_dop(
                    crate::units::dm_dop::EE_UNITS_DM_DG_DO_CLEAR,
                    p(unit),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                0
            }
            EE_UNITS_DOPX_BASE_REPAIR => crate::units::dm_dop::game::ee_units_dm_dop(
                crate::units::dm_dop::EE_UNITS_DM_DG_DO_REPAIR_POINTERS,
                p(unit),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) as c_long as i64,
            EE_UNITS_DOP_READ_MODEL_ID => {
                let at = b as usize as *mut c_long;
                let mut v = *at as i32;
                #[allow(unused_imports)]
                use ee_base::fs::FsFile;
                let r = ee_base::fs::CppFile(p(a)).read_i32(&mut v);
                *at = v as c_long;
                i64::from(r)
            }
            EE_UNITS_DOP_GOAL_QUEUE_CLEAR => {
                goals::EeUnitsGoalQueue::clear(goals::unit_queues(unit)[b as usize], &mut goals::Goals);
                0
            }
            EE_UNITS_DOP_FIRST_QUEUE_POP_BACK => {
                goals::EeUnitsGoalQueue::pop_delete(goals::unit_queues(unit)[0], false, &mut goals::Goals);
                0
            }
            EE_UNITS_DOP_SET_FRAME => {
                *((unit as usize + l.complex_frame as usize) as *mut c_ulong) = b as c_ulong;
                0
            }
            EE_UNITS_DOPX_FINISH_FRACTIONS => {
                let (stats, class) = (crate::units::rec::stats(unit), crate::units::rec::class(unit));
                let input = crate::units::unit_load::EeUnitsFinishLoadIn {
                    max_hit_points: (*stats).mMaxHitPoints,
                    flight_time: (*stats).mFlightTime,
                    garrison_capacity: (*class).mGarrisonCapacity,
                    power: (*stats).mPower,
                };
                crate::units::unit_load::ee_units_unit_finish_fractions(u.cx(), &input);
                0
            }
            // the seen unit's virtual IsFoundation (a complex unit's mIsFoundation)
            EE_UNITS_DOP_SEEN_IS_FOUNDATION => crate::units::cu_fwd_view::is_foundation(a),
            EE_UNITS_DOP_FOUNDATION_OF => {
                (*fields()).mIsFoundation = crate::units::cu_fwd_view::is_foundation(a) != 0;
                0
            }
            EE_UNITS_DOPX_ADD_TO_TILES => {
                let seen = (*crate::units::obj_fields::EeUnitsDopFields::of(unit)).mUnit as usize as u64;
                let airport = (*crate::units::rec::class(seen)).mUnitType == 66; // kUnitTypeAirport
                crate::units::dm_body::game::ee_units_dm_body(
                    crate::units::dm_body::EE_UNITS_DM_DO_ADD_TO_TILES,
                    p(unit),
                    (*fields()).mTileX as i64,
                    (*fields()).mTileY as i64,
                    i64::from(airport),
                );
                0
            }
            // units round 18 (fork B): the complex doppelganger's transformation, a record member now
            EE_UNITS_DOP_LOAD_TRANSFORMATION => {
                (crate::host::game().ee_ge_t_load)((&raw mut (*fields()).mTransformation).cast(), p(a));
                0
            }
            EE_UNITS_DOP_SAVE_TRANSFORMATION => {
                (crate::host::game().ee_ge_t_save)((&raw const (*fields()).mTransformation).cast(), p(a));
                0
            }
            EE_UNITS_DOP_TRANSFORMATION_OF => {
                (*fields()).mTransformation =
                    *((a as usize + l.complex_location as usize) as *const ee_base::math::types::GeTransformation);
                0
            }
            EE_UNITS_DOP_IDENTITY => {
                (*fields()).mTransformation = ee_base::math::types::GeTransformation::IDENTITY;
                0
            }
            EE_UNITS_DOP_SET_POSITION => {
                let m = &mut (*fields()).mTransformation.m;
                m[0][3] = f32::from_bits(b as u32);
                m[1][3] = f32::from_bits(c as u32);
                m[2][3] = f32::from_bits(a as i64 as u32);
                0
            }
            EE_UNITS_DOP_COPY_TRANSFORMATION => {
                (*fields()).mTransformation =
                    (*crate::units::obj_fields::EeUnitsComplexDopFields::of(a)).mTransformation;
                0
            }
            // units round 18 (fork B): the units of saved ids through the world (game_hooks.rs)
            EE_UNITS_DOP_CITIZEN_RESOLVE => {
                let slot = (*u.cx()).mCitizenBuildQueue.as_mut_slice().as_mut_ptr().add(b as usize);
                *slot = crate::world::game_hooks::world_unit(saved_id(*slot) as u32) as usize as _;
                0
            }
            EE_UNITS_DOP_HELD_RESOLVE => {
                let slot = held(b);
                *slot = crate::world::game_hooks::world_complex(saved_id(*slot as *mut u8) as u32) as usize;
                0
            }
            EE_UNITS_DOP_WORLD_COMPLEX => crate::world::game_hooks::world_complex(b as c_ulong as u32) as i64,
            EE_UNITS_DOP_IS_WORLD_UNIT => i64::from(crate::world::game_hooks::world_unit(b as c_ulong as u32) == unit),
            EE_UNITS_DOP_GATHERED_LINK => {
                crate::world::game_hooks::world_eeunit(saved_id((*u.cx()).mGatheredResource) as u32) as i64
            }
            EE_UNITS_DOP_MINE_LINK => crate::world::game_hooks::world_eeunit(saved_id((*u.cx()).mMine) as u32) as i64,
            EE_UNITS_DOP_LAST_RESOURCE_LINK => {
                crate::world::game_hooks::world_eeunit(saved_id((*u.cx()).mLastResource) as u32) as i64
            }
            EE_UNITS_DOP_HAS_GHOSTS => i64::from(crate::save_versions::EESaveHasGhosts(b as c_ulong, c as c_ulong)),
            EE_UNITS_DOP_HAS_LIVE_STATE => {
                i64::from(crate::save_versions::EESaveHasLiveState(b as c_ulong, c as c_ulong))
            }
            EE_UNITS_DOP_HAS_RUNNING_STATE => {
                i64::from(crate::save_versions::EESaveHasRunningState(b as c_ulong, c as c_ulong))
            }
            EE_UNITS_DOPX_FREE => {
                crate::units::dm_body::game::ee_units_dm_body(
                    crate::units::dm_body::EE_UNITS_DM_DO_FREE,
                    p(unit),
                    0,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_DOP_CITIZEN_QUEUE_CLEAR => {
                (*u.cx()).mCitizenBuildQueue.clear();
                0
            }
            EE_UNITS_DOP_CITIZEN_COUNT => (*u.cx()).mCitizenBuildQueue.len() as i64,
            EE_UNITS_DOP_CITIZEN_REFERENCE => {
                crate::units::cu_fwd_view::unit_reference((*u.cx()).mCitizenBuildQueue.as_slice()[b as usize] as u64);
                0
            }
            EE_UNITS_DOP_IGNORED_TARGETS_CLEAR => {
                (*u.cx()).mIgnoredTargets.clear();
                0
            }
            EE_UNITS_DOP_IGNORED_TARGETS_PUSH => {
                let v = std::slice::from_raw_parts(a as usize as *const i64, 6);
                (*u.cx()).mIgnoredTargets.push(crate::world::unit_fields::EeUnitsIgnoredTarget {
                    mTileX: v[0] as c_long,
                    mTileY: v[1] as c_long,
                    mFromX: v[2] as c_long,
                    mFromY: v[3] as c_long,
                    mUnitID: v[4] as c_ulong,
                    mTime: v[5] as c_ulong,
                });
                0
            }
            EE_UNITS_DOP_CARGO_CLEAR => {
                (*u.cx()).mCargo.clear();
                0
            }
            EE_UNITS_DOP_SCRATCH_CARGO_CLEAR => {
                REPAIR_CARGO.with_borrow_mut(|v| v.clear());
                0
            }
            EE_UNITS_DOP_SCRATCH_CARGO_PUSH => {
                REPAIR_CARGO.with_borrow_mut(|v| v.push(a as usize as _));
                0
            }
            EE_UNITS_DOP_CARGO_ASSIGN => {
                REPAIR_CARGO.with_borrow(|v| (*u.cx()).mCargo.assign(v));
                0
            }
            EE_UNITS_DOP_HAS_CARGO_SELF => i64::from((*o.cx()).mCargo.as_slice().contains(&(unit as usize as _))),
            EE_UNITS_DOP_HAS_CARGO_ID => {
                i64::from((*o.cx()).mCargo.as_slice().contains(&((*u.rts()).mUnitID as usize as _)))
            }
            EE_UNITS_DOP_START_ACTION => body(EE_UNITS_CU_DO_START_ACTION, unit, b as c_long as i64, 0, 0),
            EE_UNITS_DOP_SET_PATROL_GROUP => {
                (*u.cx()).mPatrolGroup = a as usize as *mut _;
                0
            }
            EE_UNITS_DOP_SET_CURRENT_RESEARCH => {
                (*u.cx()).mCurrentResearch = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_PREVIOUS_PART => {
                (*u.cx()).mPreviousPart = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_NEXT_PART => {
                (*u.cx()).mNextPart = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_HOME_BASE => {
                (*u.cx()).mHomeBase = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_CONTAINER => {
                (*u.cx()).mContainer = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_GATHERED_FIELD => {
                (*u.cx()).mGatheredResource = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_LAST_RESOURCE_FIELD => {
                (*u.cx()).mLastResource = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_LAST_ATTACKER => {
                (*u.cx()).mLastAttacker = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_OWNER => {
                (*u.cx()).mOwner = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_MINE => {
                (*u.cx()).mMine = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_HOLDER => {
                (*u.cx()).mHolder = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_BEHAVIOR => {
                (*u.cx()).mBehavior = a as usize as _;
                0
            }
            EE_UNITS_DOP_SET_HERD => {
                (*u.cx()).mHerd = a as usize as _;
                0
            }
            EE_UNITS_DOP_HELD_COUNT => (*u.cx()).mHeldUnits.len() as i64,
            EE_UNITS_DOP_HELD_ERASE => {
                (*u.cx()).mHeldUnits.remove(b as usize);
                0
            }
            EE_UNITS_DOP_BOUNDED_PATH_TILES_CLEAR => {
                (*u.cx()).mBoundedPathTiles.clear();
                0
            }
            EE_UNITS_DOP_BOUNDED_PATH_TILES_PUSH => {
                (*u.cx())
                    .mBoundedPathTiles
                    .push(crate::world::unit_fields::EeUnitsTilePoint { mX: b as c_long, mY: c as c_long });
                0
            }
            EE_UNITS_DOP_SET_HELD => {
                *held(b) = a as usize;
                0
            }
            EE_UNITS_DOP_HELD_AT => *held(b) as i64,
            EE_UNITS_DOP_GOAL_QUEUE_COUNT => goals::unit_queues(unit).len() as i64,
            EE_UNITS_DOP_GOAL_COUNT => goals::queue_len(unit, b as usize)? as i64,
            EE_UNITS_DOP_GOAL_AT => goal_at(unit, b, c as usize)? as i64,
            EE_UNITS_DOP_FIRST_QUEUE_BACK => goal_at(unit, 0, goals::queue_len(unit, 0)?.wrapping_sub(1))? as i64,
            EE_UNITS_DOP_GOAL_KIND => i64::from(crate::units::goal_obj::goal_kind_at(a as usize)),
            EE_UNITS_DOP_CARGO_COUNT => u.cargo_len() as i64,
            EE_UNITS_DOP_CARGO_ID => i64::from(u.cargo(b as u64) as u32),
            EE_UNITS_DOP_COMMAND_TYPE | EE_UNITS_DOP_COMMAND_KIND => u.command_type(),
            EE_UNITS_DOP_PHYSICS_ACTION => ulong((*u.cx()).mCurrentPhysicsAction),
            EE_UNITS_DOP_SET_PHYSICS_ACTION => {
                (*u.cx()).mCurrentPhysicsAction = b as c_long as c_ulong;
                0
            }
            EE_UNITS_DOP_PATROL_IS_UNSET => i64::from((*u.cx()).mPatrolGroup as usize == usize::MAX),
            EE_UNITS_DOP_PATROL_GROUP => (*u.cx()).mPatrolGroup as usize as i64,
            EE_UNITS_DOP_PATROL_REFERENCE => {
                crate::units::patrol_group::reference((*u.cx()).mPatrolGroup as u64);
                0
            }
            EE_UNITS_DOP_PREVIOUS_PART_ID => saved_id((*u.cx()).mPreviousPart),
            EE_UNITS_DOP_NEXT_PART_ID => saved_id((*u.cx()).mNextPart),
            EE_UNITS_DOP_HOME_BASE_ID => saved_id((*u.cx()).mHomeBase),
            EE_UNITS_DOP_CONTAINER_ID => saved_id((*u.cx()).mContainer),
            EE_UNITS_DOP_LAST_ATTACKER_ID => saved_id((*u.cx()).mLastAttacker),
            EE_UNITS_DOP_OWNER_ID => saved_id((*u.cx()).mOwner),
            EE_UNITS_DOP_HOLDER_ID => saved_id((*u.cx()).mHolder),
            EE_UNITS_DOP_BEHAVIOR_ID => saved_id((*u.cx()).mBehavior),
            EE_UNITS_DOP_OWNER_IS_UNSET => {
                let owner = (*u.cx()).mOwner as usize;
                i64::from(owner == usize::MAX || owner == 0)
            }
            EE_UNITS_DOP_MINE_IS_UNSET => i64::from((*u.cx()).mMine as usize == usize::MAX),
            EE_UNITS_DOP_HOLDER_IS_UNSET => i64::from((*u.cx()).mHolder as usize == usize::MAX),
            EE_UNITS_DOP_TRANSPORT_CAPACITY => long((*o.class()).mTransportCapacity),
            EE_UNITS_DOP_CURRENT_RESEARCH => long((*u.cx()).mCurrentResearch),
            EE_UNITS_DOP_SET_PRODUCTION_TIME => {
                (*u.cx()).mProductionTime = b as c_long;
                0
            }
            EE_UNITS_DOP_BUILD_QUEUE_COUNT => u.queue_len() as i64,
            EE_UNITS_DOP_BUILD_QUEUE_TECH => long(*at::<c_long>(u.entry(b as u64), l.build_entry_technology)),
            EE_UNITS_DOP_NUM_TURRET_ANGLES => long((*u.cx()).mNumTurretAngles),
            EE_UNITS_DOP_TURRET_ANGLE => bits(*(*u.cx()).mTurretAngles.add(b as usize)),
            EE_UNITS_DOP_HAS_TURRET_ANGLES => i64::from(!(*u.cx()).mTurretAngles.is_null()),
            // units round 22: RepairPointers' new angles (were the C++'s sRepairTurrets, new float[] and delete[])
            // units round 22 (were the C++ host's): a build goal's technology, the behaviours' table (ee_data's)
            EE_UNITS_DOP_BUILD_TECH => {
                use crate::units::rust_goal::EE_UNITS_GOAL_BUILD_FIELDS;
                let goal = a as usize as *const crate::units::goal_obj::EeUnitsGoalBase;
                crate::units::goal_calls::ee_units_goal_field(EE_UNITS_GOAL_BUILD_FIELDS, goal, 1) as c_long as i64
            }
            EE_UNITS_DOP_BEHAVIOR_GET => {
                ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, b as c_ulong as usize)
                    as usize as i64
            }
            EE_UNITS_DOP_DEFAULT_BEHAVIOR => {
                ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, 5) as usize as i64
            }
            EE_UNITS_DOP_SCRATCH_TURRETS_NEW => {
                let angles = if b == 0 { std::ptr::null_mut() } else { turret_angles_new(b as usize) };
                REPAIR_TURRETS.with(|r| r.set(angles));
                0
            }
            EE_UNITS_DOP_SCRATCH_TURRET_SET => {
                *REPAIR_TURRETS.with(|r| r.get()).add(b as usize) = f32::from_bits(c as u32);
                0
            }
            EE_UNITS_DOP_TURRETS_DELETE => {
                turret_angles_free((*u.cx()).mTurretAngles);
                0
            }
            EE_UNITS_DOP_TURRETS_ASSIGN => {
                (*u.cx()).mTurretAngles = REPAIR_TURRETS.with(|r| r.get());
                0
            }
            EE_UNITS_DOP_SET_TURRET_ANGLE => {
                *(*u.cx()).mTurretAngles.add(b as usize) = f32::from_bits(c as u32);
                0
            }
            EE_UNITS_DOP_HIT_POINTS => long((*u.uf()).mHitPoints),
            EE_UNITS_DOP_IS_BUILT => i64::from(flag!(u.cx(), mIsBuilt)),
            EE_UNITS_DOP_BEHAVIOR => h((*u.cx()).mBehavior),
            EE_UNITS_DOP_CLASS_BEHAVIOR => h((*u.links()).mBehavior),
            EE_UNITS_DOP_HAS_PLAYER => i64::from(u.player() != 0),
            EE_UNITS_DOP_SET_WEAPON_TAG_POINT => {
                (*u.cx()).mWeaponTagPoint = b as c_long as c_ulong;
                0
            }
            EE_UNITS_DOP_NUM_AREA_EFFECTS => ulong((*u.cx()).mNumAreaEffects),
            EE_UNITS_DOP_SET_NUM_AREA_EFFECTS => {
                (*u.cx()).mNumAreaEffects = b as c_ulong;
                0
            }
            EE_UNITS_DOP_REFRESH_GOALS => {
                goals::refresh_goals(unit);
                0
            }
            EE_UNITS_DOP_REFRESH_ACTIVE_GOAL => {
                goals::refresh_active_goal(unit);
                0
            }
            EE_UNITS_DOP_CLASS_ROTTING_TIME => long((*u.class()).mRottingTime),
            EE_UNITS_DOP_ROTTING_AWAY_TIME => long((*u.cx()).mRottingAwayTime),
            EE_UNITS_DOP_SET_ROTTING_AWAY_TIME => {
                (*u.cx()).mRottingAwayTime = b as c_long;
                0
            }
            EE_UNITS_DOP_DELETABLE_FROM_CLASS => {
                (*u.cx()).mIsDeletable = flag!(u.class(), mIsDeletable);
                0
            }
            EE_UNITS_DOP_CATEGORY => ulong((*u.class()).mCategory),
            EE_UNITS_DOP_RESOURCE_AMOUNT => long((*u.uf()).mResourceAmount),
            EE_UNITS_DOP_SET_RESOURCE_AMOUNT => {
                (*u.uf()).mResourceAmount = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_GATHERED_RESOURCE => body(EE_UNITS_CU_DO_SET_GATHERED_RESOURCE, unit, a as i64, 0, 0),
            EE_UNITS_DOP_SET_LAST_RESOURCE => body(EE_UNITS_CU_DO_SET_LAST_RESOURCE, unit, a as i64, 0, 0),
            EE_UNITS_DOP_LINK_USABLE => {
                i64::from((*o.rts()).mUnitID != 0 || (*o.uf()).mResourceType != CU_VIEW_RESOURCE_NONE)
            }
            // dop_load.rs's live state
            EE_UNITS_DOP_SET_ANIMATION_FRACTION => {
                (*u.cx()).mAnimationFraction = f32::from_bits(b as u32);
                0
            }
            EE_UNITS_DOP_SET_NEXT_FRAME => {
                (*u.cx()).mNextFrame = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_COLLISION_RADIUS => {
                (*u.cx()).mCollisionRadius = f32::from_bits(b as u32);
                0
            }
            EE_UNITS_DOP_SET_PUSH_VELOCITY_X => {
                (*u.cx()).mPushVelocityX = f32::from_bits(b as u32);
                0
            }
            EE_UNITS_DOP_SET_PUSH_VELOCITY_Y => {
                (*u.cx()).mPushVelocityY = f32::from_bits(b as u32);
                0
            }
            EE_UNITS_DOP_SET_F24C => {
                (*u.cx()).mF24C = f32::from_bits(b as u32);
                0
            }
            EE_UNITS_DOP_SET_AI_STATE => {
                (*u.cx()).mAIState = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_NEXT_TRIGGER_TIME => {
                (*u.cx()).mNextTriggerTime = b as c_ulong;
                0
            }
            EE_UNITS_DOP_SET_FLIGHT_TIME => {
                (*u.cx()).mFlightTime = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_LAST_HIT_POINTS => {
                (*u.cx()).mLastHitPoints = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_GARRISON_COUNT => {
                (*u.cx()).mGarrisonCount = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_POWER => {
                (*u.cx()).mPower = b as c_long;
                0
            }
            // the seen unit `a`'s (a doppelganger's Initialize)
            EE_UNITS_DOP_SEEN_IS_RESOURCE => i64::from((*o.class()).mCategory == CU_VIEW_CATEGORY_RESOURCE),
            EE_UNITS_DOP_SEEN_COMPLEX => o.complex().0 as i64,
            EE_UNITS_DOP_SEEN_IS_BUILT => i64::from(flag!(o.cx(), mIsBuilt)),
            EE_UNITS_DOP_HALF_SIZE => bits((*o.class()).mTileSize as f32 * 0.5),
            EE_UNITS_DOP_SEEN_TILE => long(if b == 0 { (*o.rts()).mTileX } else { (*o.rts()).mTileY }),
            // the doppelganger's record
            EE_UNITS_DOP_PACK_RESOURCE => {
                (*fields()).mPackedHitPoints = (*o.uf()).mResourceAmount | 0x8000_0000u32 as c_long;
                0
            }
            EE_UNITS_DOP_PACK_HIT_POINTS => {
                (*fields()).mPackedHitPoints = (*o.uf()).mHitPoints;
                0
            }
            EE_UNITS_DOP_MARK_BUILT => {
                let f = fields();
                (*f).mPackedHitPoints |= 0x8000_0000u32 as c_long;
                0
            }
            EE_UNITS_DOP_FRAME_OF => {
                (*fields()).mFrame = *at::<c_ulong>(a, l.complex_frame);
                0
            }
            EE_UNITS_DOP_ANIMATION_OF => {
                (*fields()).mAnimation = (*o.cx()).mAnimation;
                0
            }
            EE_UNITS_DOP_SCALE_OF => {
                (*fields()).mScale = *at::<f32>(a, l.complex_scale);
                0
            }
            EE_UNITS_DOP_SCALE_OF_CLASS => {
                (*fields()).mScale = (*o.class()).mScale;
                0
            }
            EE_UNITS_DOP_FRAME_ZERO | EE_UNITS_DOPX_ZERO_FRAME => {
                (*fields()).mFrame = 0;
                0
            }
            EE_UNITS_DOP_ANIMATION_ZERO | EE_UNITS_DOPX_ZERO_ANIMATION => {
                (*fields()).mAnimation = 0;
                0
            }
            EE_UNITS_DOP_NOT_FOUNDATION | EE_UNITS_DOPX_NOT_FOUNDATION => {
                (*fields()).mIsFoundation = false;
                0
            }
            EE_UNITS_DOP_SET_TILE_X => {
                (*fields()).mTileX = b as c_long;
                0
            }
            EE_UNITS_DOP_SET_TILE_Y => {
                (*fields()).mTileY = b as c_long;
                0
            }
            EE_UNITS_DOPX_TILE_X_OFF => {
                (*fields()).mTileX = -10000;
                0
            }
            EE_UNITS_DOPX_TILE_Y_OFF => {
                (*fields()).mTileY = -10000;
                0
            }
            EE_UNITS_DOPX_ZERO_SCALE => {
                (*fields()).mScale = 0.0;
                0
            }
            EE_UNITS_DOPX_CLEAR_MODEL => {
                (*fields()).mModel = std::ptr::null_mut();
                0
            }
            EE_UNITS_DOPX_ZERO_HIT_POINTS => {
                (*fields()).mPackedHitPoints = 0;
                0
            }
            EE_UNITS_DOPX_HAS_MODEL => i64::from(!(*fields()).mModel.is_null()),
            EE_UNITS_DOPX_SET_MODEL => {
                (*fields()).mModel = a as usize as _;
                0
            }
            EE_UNITS_DOPX_MODEL_SAVED_ID => saved_id((*fields()).mModel),
            _ => return None,
        })
    }
}

/// The answer of `EEUnitSaveOperation`'s statement `op` (EEComplexDoppelganger.cpp; dop_save.rs's and dop_load.rs's
/// statements on the complex unit `unit`) when it is a plain record read or store or one Rust call (None: the game's
/// callback answers it).
///
/// # Safety
/// `unit` is the live complex unit the save or load is for, on the simulation thread.
pub(crate) unsafe fn save_view(
    unit: u64,
    op: i32,
    index: u32,
    io: &mut crate::units::unit_save::EeUnitsUnitSaveIo,
) -> Option<i32> {
    use crate::units::dop_load::*;
    use crate::units::dop_save::*;
    use crate::units::unit_load::EE_UNITS_UNIT_LOAD_SET;
    if let Some(v) = crate::units::dop_contacts::load_op(unit, op, index, io.i) {
        if op == EE_UNITS_UNIT_LOAD_GET {
            io.i = v;
        }
        return Some(0);
    }
    let l = layout();
    let u = U(unit, l);
    // SAFETY: the caller's contract: each statement reads or writes a member of the live unit, as its C++ did
    unsafe {
        match op {
            EE_UNITS_DOPS_TURRET_ANGLE => io.f = *(*u.cx()).mTurretAngles.add(index as usize),
            EE_UNITS_DOPS_GOAL_QUEUE_COUNT => io.i = goals::unit_queues(unit).len() as i64,
            EE_UNITS_DOPS_HAS_HERD => io.i = i64::from(!(*u.cx()).mHerd.is_null()),
            // units round 18: the citizen queue and the ignored targets are Rust-owned arrays
            EE_UNITS_DOPS_CITIZEN_QUEUE_SIZE => io.i = (*u.cx()).mCitizenBuildQueue.len() as i64,
            EE_UNITS_DOPS_CITIZEN_VALID => {
                let target = (*u.cx()).mCitizenBuildQueue.as_slice()[index as usize] as u64;
                io.i = i64::from((*U(target, l).rts()).mIsValid)
            }
            EE_UNITS_DOPS_CITIZEN_ID => {
                let target = (*u.cx()).mCitizenBuildQueue.as_slice()[index as usize] as u64;
                io.i = ulong((*U(target, l).rts()).mUnitID)
            }
            EE_UNITS_DOPS_IGNORED_COUNT => io.i = (*u.cx()).mIgnoredTargets.len() as i64,
            EE_UNITS_DOPS_IGNORED_TILE_X => io.i = long((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mTileX),
            EE_UNITS_DOPS_IGNORED_TILE_Y => io.i = long((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mTileY),
            EE_UNITS_DOPS_IGNORED_FROM_X => io.i = long((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mFromX),
            EE_UNITS_DOPS_IGNORED_FROM_Y => io.i = long((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mFromY),
            EE_UNITS_DOPS_IGNORED_UNIT_ID => io.i = ulong((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mUnitID),
            EE_UNITS_DOPS_IGNORED_TIME => io.i = ulong((*u.cx()).mIgnoredTargets.as_slice()[index as usize].mTime),
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_CLEAR => {
                (*u.cx()).mCitizenBuildQueue.clear()
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_CITIZEN_QUEUE_PUSH => {
                (*u.cx()).mCitizenBuildQueue.push(io.i as c_ulong as usize as _)
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_CLEAR => {
                (*u.cx()).mBuildQueue.clear()
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND => {
                LOAD_SECOND.set(io.i as c_ulong)
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH => {
                (*u.cx()).mBuildQueue.push(crate::world::unit_fields::EeUnitsProductionEntry {
                    mTechnology: io.i as c_long,
                    mFlag: LOAD_SECOND.get() as c_long,
                })
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_HELD_RESIZE => {
                (*u.cx()).mHeldUnits.with(|v| v.resize(io.i as c_long as usize, std::ptr::null_mut()))
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_SLOT => LOAD_SLOT.set(io.i as usize),
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_HELD_UNIT => {
                (*u.cx()).mHeldUnits.as_mut_slice()[LOAD_SLOT.get()] = io.i as c_ulong as usize as _
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE => {
                (*u.cx()).mUnitVariables.as_mut_slice()[LOAD_SLOT.get()] = io.i as c_long
            }
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_CARGO_CLEAR => (*u.cx()).mCargo.clear(),
            EE_UNITS_UNIT_LOAD_SET if index == EE_UNITS_UNIT_LOAD_SET_CARGO_PUSH => {
                (*u.cx()).mCargo.push(io.i as c_ulong as usize as _)
            }
            EE_UNITS_DOPS_HAS_CLASS => io.i = i64::from(!(*u.uf()).mUnitClass.is_null()),
            EE_UNITS_DOPS_CLASS_SCALE => io.f = (*u.class()).mScale,
            EE_UNITS_DOPS_HAS_LAST_ATTACKER => io.i = i64::from(!(*u.cx()).mLastAttacker.is_null()),
            EE_UNITS_DOPS_CLEAR_LAST_ATTACKER => (*u.cx()).mLastAttacker = std::ptr::null_mut(),
            EE_UNITS_DOPS_HAS_OWNER => io.i = i64::from(!(*u.cx()).mOwner.is_null()),
            EE_UNITS_DOPS_CLEAR_OWNER => (*u.cx()).mOwner = std::ptr::null_mut(),
            EE_UNITS_DOPS_START_ACTION => {
                body(EE_UNITS_CU_DO_START_ACTION, unit, io.i as c_ulong as c_long as i64, 0, 0);
            }
            EE_UNITS_UNIT_LOAD_GET if index == EE_UNITS_UNIT_LOAD_GET_TURRET_COUNT => {
                io.i = if (*u.cx()).mTurretAngles.is_null() { 0 } else { long((*u.cx()).mNumTurretAngles) }
            }
            EE_UNITS_UNIT_LOAD_GET if index == EE_UNITS_UNIT_LOAD_GET_TURRET_ANGLE => {
                io.f = *(*u.cx()).mTurretAngles.add(io.i as usize)
            }
            _ => return None,
        }
    }
    Some(0)
}

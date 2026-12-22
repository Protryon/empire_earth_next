//! Stream a unit into its arena records, preserving the original error labels.
//! Reacquire the record after each gameplay callback. Saved IDs remain in
//! pending_load_refs until pointer repair runs after the load.
//!
//! Kept quirks: the original's locals carried from one read to the next (`theValue`, `theFraction`, `theFlag`,
//! `theState`), the fractions copied into the `long`s whatever their read returned (`FinishLoad` turns them back),
//! the results it ignored (the first collision tile word, the times updated, the holder's id) or overwrote (the build
//! queue's, the citizen queue's and the cargo's sections; a held unit read failing on the last one), its four error
//! labels (`LoadFlags`, `LoadLegacy`, `LoadLateVersions`, `LoadFinalVersions`) and its version tests. A bool crosses
//! the callback as 0 or 1 (a hand-edited byte other than 0 or 1 becomes true, as in player_save.rs).

#![allow(non_snake_case)]
#![allow(clippy::unnecessary_cast)]

use crate::ids::UnitHandle;
use crate::save_versions::LoadSource;
use crate::units::dop_load::Restore;
use crate::units::dop_records::{RecordEdit, RecordUpdate, UnitEdit};
use crate::units::goals::EeUnitsGoalQueue;
use crate::units::save_prim::SaveIo;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::units::unit_save::EeUnitsUnitSaveIn;
use crate::world::Unit;
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

/// Safe scoped access to a unit record field block so no `&mut` borrow is held across host callbacks.
pub trait RecordAccess<T> {
    fn get_with<R>(&mut self, f: impl FnOnce(&T) -> R, sim_world: &mut crate::World) -> R;
    fn set_with<R>(&mut self, f: impl FnOnce(&mut T) -> R, sim_world: &mut crate::World) -> R;
}

impl RecordAccess<EeUnitsComplexUnitFields> for EeUnitsComplexUnitFields {
    fn get_with<R>(&mut self, f: impl FnOnce(&EeUnitsComplexUnitFields) -> R, _sim_world: &mut crate::World) -> R {
        f(self)
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut EeUnitsComplexUnitFields) -> R, _sim_world: &mut crate::World) -> R {
        f(self)
    }
}

impl<T, A: RecordAccess<T> + ?Sized> RecordAccess<T> for &mut A {
    fn get_with<R>(&mut self, f: impl FnOnce(&T) -> R, sim_world: &mut crate::World) -> R {
        (**self).get_with(f, sim_world)
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut T) -> R, sim_world: &mut crate::World) -> R {
        (**self).set_with(f, sim_world)
    }
}

/// Only complex units suspend for goals, paths and reference releases.
/// The header and base unit are read directly in the opening edit.
struct ArenaUnit<'a, O> {
    records: &'a mut O,
    handle: u64,
}

impl<O: super::eu_more::UnitRecords> RecordAccess<EeUnitsComplexUnitFields> for ArenaUnit<'_, O> {
    fn get_with<R>(&mut self, f: impl FnOnce(&EeUnitsComplexUnitFields) -> R, sim_world: &mut crate::World) -> R {
        self.records.records(
            |world| {
                let unit = super::rec::unit_in(world, self.handle).expect("live unit");
                f(&unit.complex)
            },
            sim_world,
        )
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut EeUnitsComplexUnitFields) -> R, sim_world: &mut crate::World) -> R {
        self.records.records(
            |world| {
                let unit = super::rec::unit_mut_in(world, self.handle).expect("live unit");
                f(&mut unit.complex)
            },
            sim_world,
        )
    }
}

/// A pending link to be resolved after all units are available.
#[derive(Clone, Copy)]
pub(super) enum Link {
    PatrolGroup,
    PreviousPart,
    NextPart,
    HomeBase,
    Container,
    GatheredResource,
    LastAttacker,
    BlockingUnit,
    Owner,
    Mine,
    Holder,
    Behavior,
    LastResource,
}
impl Link {
    pub(super) fn save_id(self, u: &mut Unit, id: u32) {
        match self {
            Self::PatrolGroup => {
                u.complex.mPatrolGroup = None;
                u.pending_load_refs_mut().patrol_group = id;
            }
            Self::PreviousPart => {
                u.complex.mPreviousPart = None;
                u.pending_load_refs_mut().previous_part = id;
            }
            Self::NextPart => {
                u.complex.mNextPart = None;
                u.pending_load_refs_mut().next_part = id;
            }
            Self::HomeBase => {
                u.complex.mHomeBase = None;
                u.pending_load_refs_mut().home_base = id;
            }
            Self::Container => {
                u.complex.mContainer = None;
                u.pending_load_refs_mut().container = id;
            }
            Self::GatheredResource => {
                u.complex.mGatheredResource = None;
                u.pending_load_refs_mut().gathered_resource = id;
            }
            Self::LastAttacker => {
                u.complex.mLastAttacker = None;
                u.pending_load_refs_mut().last_attacker = id;
            }
            Self::BlockingUnit => {
                u.complex.mBlockingUnit = None;
                u.pending_load_refs_mut().blocking_unit = (id != u32::MAX).then(|| crate::ids::SavedUnitId::new(id));
            }
            Self::Owner => {
                u.complex.mOwner = None;
                u.pending_load_refs_mut().owner = id;
            }
            Self::Mine => {
                u.complex.mMine = None;
                u.pending_load_refs_mut().mine = id;
            }
            Self::Holder => {
                u.complex.mHolder = None;
                u.pending_load_refs_mut().holder = id;
            }
            Self::Behavior => {
                u.complex.mBehavior = None;
                u.pending_load_refs_mut().behavior = id;
            }
            Self::LastResource => {
                u.complex.mLastResource = None;
                u.pending_load_refs_mut().last_resource = id;
            }
        }
    }
}

/// Detach the owned queue before any goal destructor or file callback.
/// An in-range borrowed slot uses an empty stand-in for this section. An
/// out-of-range index uses the load's shared spare queue instead.
struct TakeSavedQueue(usize);
impl RecordUpdate for TakeSavedQueue {
    type Output = Option<crate::units::goals::EeUnitsGoalQueue>;
    fn apply(self, world: &mut crate::World, unit: u64) -> Self::Output {
        let u = crate::units::rec::unit_mut_in(world, unit)?;
        if self.0 >= u.goal_queue_count() {
            return None;
        }
        let empty = crate::units::goals::EeUnitsGoalQueue { unit: UnitHandle::from_u64(unit), ..Default::default() };
        Some(match u.owned_goal_queue_mut(self.0) {
            Some(slot) => std::mem::replace(slot, empty),
            None => empty,
        })
    }
}

pub(super) trait Loader: Restore {
    /// Slice-backed imports can reject an impossible length before resizing.
    fn check_turret_count(&mut self, _count: i64) -> bool {
        true
    }
    fn link(&mut self, link: Link, id: u32, sim_world: &mut crate::World) {
        self.edit(UnitEdit::SavedLink(link, id), sim_world);
    }
    fn restore_pose(&mut self, pose: SavedPose, sim_world: &mut crate::World);
    fn release_attacker(&mut self, sim_world: &mut crate::World);
    fn release_owner(&mut self, sim_world: &mut crate::World);
    fn waypoints(&mut self, points: &mut super::waypoints::EeUnitsWaypoints) -> i32;
    fn goal_queues(&mut self, sim_world: &mut crate::World) -> i32;
    fn projectile_start(&mut self, value: &mut Ge3DPoint) -> i32;
    fn location(&mut self, sim_world: &mut crate::World) -> i32;
    fn orientation(&mut self, value: &mut GeOrientation) -> i32;
    fn pair(&mut self, value: &mut U2DPointFloat) -> i32;
    fn color(&mut self, value: &mut GeColor) -> i32;
    fn path(&mut self, sim_world: &mut crate::World) -> i32;
    fn last_map_position(&mut self, value: &mut Ge3DPoint) -> i32;
}
/// `kUnsetHeading` (0x446db0): `mInitialContactHeading` before its read.
pub const EE_UNITS_UNSET_HEADING: f32 = -10000.0;

/// The reader: the host, the primitives, and the original's locals carried between reads.
struct R<'a, H: SaveIo> {
    host: &'a mut H,
    /// `theValue` (an `unsigned long`)
    value: i64,
    /// `theFraction`
    fraction: f32,
    /// `theFlag`
    flag: u8,
    /// `theState` (a `long`)
    state: i64,
    /// the file's minor version (the build queue's entries)
    minor: u32,
}

impl<H: SaveIo> R<'_, H> {
    fn long(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as i32;
        (self.host.read_long(&mut v), i64::from(v))
    }
    fn ulong(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as u32;
        (self.host.read_ulong(&mut v), i64::from(v))
    }
    fn ushort(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as u16;
        (self.host.read_ushort(&mut v), i64::from(v))
    }
    fn read_f(&mut self, mut v: f32) -> (i32, f32) {
        (self.host.read_float(&mut v), v)
    }
    fn read_b(&mut self, old: u8) -> (i32, u8) {
        let mut v = old != 0;
        (self.host.read_bool(&mut v), u8::from(v))
    }
    /// `inFile.Read(theValue)`
    fn value(&mut self) -> i32 {
        let (r, v) = self.ulong(self.value);
        self.value = v;
        r
    }
    /// `inFile.Read(theFraction)`
    fn fraction(&mut self) -> i32 {
        let (r, v) = self.read_f(self.fraction);
        self.fraction = v;
        r
    }
}

/// Reads an integer member (`long`, `unsigned long`, `unsigned short`) through scoped record access.
macro_rules! rd_int {
    (local, $r:expr, $p:expr, $f:ident, $op:ident) => {{
        let (res, v) = $r.$op($p.$f as i64);
        $p.$f = v as _;
        res
    }};
    ($arena:ident, $r:expr, $p:expr, $f:ident, $op:ident) => {{
        let old = $p.get_with(|rec| rec.$f, $arena) as i64;
        let (res, v) = $r.$op(old);
        $p.set_with(|rec| rec.$f = v as _, $arena);
        res
    }};
}
macro_rules! rd_long {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, long)
    };
}
macro_rules! rd_ulong {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, ulong)
    };
}
macro_rules! rd_ushort {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, ushort)
    };
}
macro_rules! rd_part {
    (local, $rd:expr, $cx:expr, $codec:ident, $($field:ident).+) => {{
        let mut value = $cx.$($field).+;
        let status = $rd.host.$codec(&mut value);
        $cx.$($field).+ = value;
        status
    }};
    ($arena:ident, $rd:expr, $cx:expr, $codec:ident, $($field:ident).+) => {{
        let mut value = $cx.get_with(|x| x.$($field).+, $arena);
        let status = $rd.host.$codec(&mut value);
        $cx.set_with(|x| x.$($field).+ = value, $arena);
        status
    }};
}
macro_rules! rd_float {
    ($arena:ident, $r:expr, $p:expr, $($f:ident).+) => {
        rd_part!($arena, $r,$p,read_float,$($f).+)
    };
}
macro_rules! rd_bool {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_part!($arena, $r, $p, read_bool, $f)
    };
}
/// Stores a value into a member (no read).
macro_rules! put {
    (local, $p:expr, $f:ident, $v:expr) => {
        $p.$f = $v
    };
    ($arena:ident, $p:expr, $f:ident, $v:expr) => {
        $p.set_with(|rec| rec.$f = $v, $arena)
    };
}
/// The original's `memcpy(&this->m, &theFraction, 4)`: the float's bits into the `long`'s low 32 bits.
macro_rules! put_bits {
    (local, $p:expr, $f:ident, $v:expr) => {
        $p.$f = ($v as f32).to_bits() as i32
    };
    ($arena:ident, $p:expr, $f:ident, $v:expr) => {
        $p.set_with(|rec| rec.$f = ($v as f32).to_bits() as i32, $arena)
    };
}

/// Runs the reads in order while each returns 0; the first non-zero result (0 when all read).
macro_rules! chain {
    ($($e:expr),+ $(,)?) => {{
        let mut r = 0;
        $( if r == 0 { r = $e; } )+
        r
    }};
}

/// `RTSUnit::Load`: the tile, the id, the flags (the editor selection cleared). The first read error.
pub fn rts_load(host: &mut impl SaveIo, rts: &mut EeUnitsRtsUnitFields) -> i32 {
    let status = chain!(
        host.read_long(&mut rts.mTileX),
        host.read_long(&mut rts.mTileY),
        host.read_ulong(&mut rts.mUnitID),
        host.read_bool(&mut rts.mIsQueuedForDelete),
    );
    if status != 0 {
        return status;
    }
    // The editor selection is cleared even on a short read of its own byte.
    let status = host.read_bool(&mut rts.mIsEditorSelected);
    rts.mIsEditorSelected = false;
    chain!(status, host.read_bool(&mut rts.mIsValid))
}

/// The saved fraction occupies the hit-point word until FinishLoad. A
/// truncated float still replaces that word with the bytes read so far.
pub fn unit_load(host: &mut impl SaveIo, rts: &mut EeUnitsRtsUnitFields, unit: &mut EeUnitsUnitFields) -> i32 {
    chain!(rts_load(host, rts), unit_load_rest(host, unit))
}

fn unit_load_rest(host: &mut impl SaveIo, unit: &mut EeUnitsUnitFields) -> i32 {
    let status = host.read_ulong(&mut unit.mResourceType);
    if status != 0 {
        return status;
    }
    let mut fraction = 0.0;
    let status = host.read_float(&mut fraction);
    unit.mHitPoints = fraction.to_bits() as i32;
    let mut unused = 0;
    chain!(status, host.read_long(&mut unit.mResourceAmount), host.read_long(&mut unused))
}

/// `EEComplexUnit::Load` after `EEUnit::Load` (its result `base`): the sections, the members, the version-dependent
/// tail in the original order. The caller reads the live state after a successful tail.
pub(super) fn complex_load_rest<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    host: &mut H,
    mut cx: C,
    inp: &EeUnitsUnitSaveIn,
    base: i32,
    initial_behavior: Option<crate::ids::BehaviorId>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut rd = R { host, value: 0, fraction: 0.0, flag: 0, state: 0, minor: inp.minor };
    let (major, minor) = (inp.major, inp.minor);
    let mut r = base;
    if r == 0 {
        // (a failed read goes on at LoadFlags, whose first read starts a new result)
        load_to_flags(&mut rd, &mut cx, initial_behavior, sim_world);
        r = cx.set_with(|fields| load_flags(&mut rd, fields, minor), sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::GatheredResource, rd.value as u32, sim_world);
            if r == 0 {
                r = rd_ulong!(sim_world, rd, cx, mNumAreaEffects);
                if r == 0 {
                    r = rd_ulong!(sim_world, rd, cx, mU2FC);
                }
            }
        }
        rd.host.release_attacker(sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::LastAttacker, rd.value as u32, sim_world);
        }
        rd.host.release_owner(sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::Owner, rd.value as u32, sim_world);
            if r == 0 {
                r = rd.fraction();
                put_bits!(sim_world, cx, mGarrisonCount, rd.fraction);
                if r == 0 {
                    r = chain!(
                        rd_long!(sim_world, rd, cx, mGarrisonPopulation),
                        rd_bool!(sim_world, rd, cx, mIsPaidFor),
                        rd_long!(sim_world, rd, cx, mNumBuilders)
                    );
                }
            }
        }
        rd.value = 0xffff_ffff;
        rd.host.link(Link::Mine, u32::MAX, sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::Mine, rd.value as u32, sim_world);
            if r == 0 {
                r = chain!(
                    load_tint(rd.host, &mut cx, sim_world),
                    rd_bool!(sim_world, rd, cx, mIsTinted),
                    rd_bool!(sim_world, rd, cx, mIsLocked),
                    rd_ulong!(sim_world, rd, cx, mGateDirection),
                    rd_float!(sim_world, rd, cx, mOpenFraction),
                );
                if r == 0 {
                    r = chain!(rd.host.goal_queues(sim_world), load_effects(rd.host, &mut cx, sim_world));
                }
            }
        }
        rd.value = 0;
        if r == 0 {
            r = rd.value();
            rd.host.edit(UnitEdit::Herd(crate::ids::HerdHandle::from_raw(rd.value as u32 as usize)), sim_world);
        }
        rd.value = 0xffff_ffff;
        if r == 0 {
            // (its result not kept)
            rd.value();
            rd.host.link(Link::Holder, rd.value as u32, sim_world);
        }
        let (res, jumped) = crate::units::dop_load::held_units(rd.host, &mut rd.value, sim_world);
        r = res;
        if !jumped {
            r = load_to_late(&mut rd, &mut cx, sim_world);
        }
        // LoadLateVersions:
        if minor >= 0xc9 && r == 0 {
            r = rd_bool!(sim_world, rd, cx, mIsFoundation);
            if r == 0 && (major != 0 || minor >= 0xcd) {
                // (its loop reads into the original's `theState`)
                r = crate::units::dop_load::unit_variables(rd.host, &mut rd.state, sim_world);
            }
        }
    }
    // If there are no legacy defaults to install, a failed section must
    // not ask for the unit again after a callback.
    if r != 0 && minor >= 0xf3 && (major != 0 || minor >= 0xf4) {
        return r;
    }
    r = cx.set_with(|fields| load_versions(&mut rd, fields, major, minor, r), sim_world);
    if r == 0 && crate::save_versions::EESaveHasBlockingUnit(major, minor) {
        r = rd.value();
        if r == 0 {
            rd.host.link(Link::BlockingUnit, rd.value as u32, sim_world);
        }
    }
    if r == 0 && crate::save_versions::EESaveHasUnitRoll(major, minor) {
        r = chain!(
            rd_float!(sim_world, rd, cx, mRoll),
            rd_bool!(sim_world, rd, cx, mIsPacked),
            rd_bool!(sim_world, rd, cx, mHasShiftQueuedBuild),
        );
    }
    r
}

fn load_versions(
    rd: &mut R<'_, impl Loader>,
    cx: &mut EeUnitsComplexUnitFields,
    major: u32,
    minor: u32,
    mut r: i32,
) -> i32 {
    if minor >= 0xd3 && r == 0 {
        r = rd_long!(local, rd, cx, mFormationRank);
        if r == 0 {
            r = rd_long!(local, rd, cx, mWaterState);
        }
    }
    if minor >= 0xd5 && r == 0 {
        r = rd_part!(local, rd, cx, last_map_position, mLastMapPosition);
    }
    if minor >= 0xe2 && r == 0 {
        r = rd_ulong!(local, rd, cx, mCloaked);
    }
    if minor >= 0xe8 && r == 0 {
        r = rd_ulong!(local, rd, cx, mCamouflageTimer);
    }
    // LoadFinalVersions:
    if major == 0 && minor <= 0xea {
        put!(local, cx, mIsSpecialAttack, false);
        put!(local, cx, mDisabledReason, 0);
    } else if r == 0 {
        r = rd_bool!(local, rd, cx, mIsSpecialAttack);
        if r == 0 {
            r = rd_ulong!(local, rd, cx, mDisabledReason);
        }
    }
    if minor < 0xf3 {
        put!(local, cx, mPlanetID, 0);
    } else if r == 0 {
        r = rd_ushort!(local, rd, cx, mPlanetID);
    }
    if major == 0 && minor < 0xf4 {
        put!(local, cx, mSight, 0.0);
    } else if r == 0 {
        r = rd_float!(local, rd, cx, mSight);
    }
    if (major != 0 || minor >= 0xf5) && r == 0 {
        r = rd_ulong!(local, rd, cx, mU32C);
    }
    if !crate::save_versions::EESaveHasPushImmunity(major, minor) {
        put!(local, cx, mPushImmuneUntil, 0);
    } else if r == 0 {
        r = rd_ulong!(local, rd, cx, mPushImmuneUntil);
    }
    r
}

fn load_flags(rd: &mut R<'_, impl SaveIo>, cx: &mut EeUnitsComplexUnitFields, minor: u32) -> i32 {
    // LoadFlags:
    let mut r = chain!(
        rd_ulong!(local, rd, cx, mConversionStartTime),
        rd_ushort!(local, rd, cx, mCollisionState),
        rd_bool!(local, rd, cx, mIsDisabled),
        rd_bool!(local, rd, cx, mIsDeletable),
        rd_bool!(local, rd, cx, mIsCommandable),
        rd_bool!(local, rd, cx, mIsAnimationPaused),
        rd_bool!(local, rd, cx, mHasArrived),
        rd_bool!(local, rd, cx, mIsPathDone),
        rd_bool!(local, rd, cx, mIsClearanceGranted),
    );
    if r == 0 {
        r = rd_bool!(local, rd, cx, mIsBuilt);
    }
    // LoadLegacy:
    if minor <= 0x1b {
        for _ in 0..2 {
            if r == 0 {
                let (res, v) = rd.read_b(rd.flag);
                rd.flag = v;
                r = res;
            }
        }
    } else {
        if r == 0 {
            r = rd_float!(local, rd, cx, mOpacity);
        }
        if r == 0 {
            r = rd_bool!(local, rd, cx, mIsCloaked);
        }
    }
    r
}

/// From the build queue to the times updated: the part a failed read leaves for `LoadFlags` (whose first read
/// starts a new result).
fn load_to_flags<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    rd: &mut R<'_, H>,
    cx: &mut C,
    initial_behavior: Option<crate::ids::BehaviorId>,
    sim_world: &mut crate::World,
) -> i32 {
    put!(sim_world, cx, mInitialContactHeading, EE_UNITS_UNSET_HEADING);
    // Each count starts a fresh result, including after a short section.
    use crate::units::dop_load as dl;
    let (_, build) = dl::build_queue(rd.host, rd.minor);
    let (_, citizens) = dl::ids(rd.host, &mut rd.value);
    let (_, cargo) = dl::ids(rd.host, &mut rd.value);
    let mut waypoints = super::waypoints::EeUnitsWaypoints::default();
    let mut r = rd.host.waypoints(&mut waypoints);
    rd.host.edit(
        UnitEdit::Orders(super::dop_records::SavedOrders {
            behavior: initial_behavior,
            build,
            citizens,
            cargo,
            waypoints,
        }),
        sim_world,
    );
    if r != 0 {
        return r;
    }
    r = chain!(rd_part!(sim_world, rd, cx, projectile_start, mProjectileStart), rd.host.location(sim_world));
    if r != 0 {
        return r;
    }
    let (res, flag) = rd.read_b(rd.flag);
    rd.flag = flag;
    put!(sim_world, cx, mIsFiringHigh, flag != 0);
    if res != 0 {
        return res;
    }
    // theScale
    let (res, scale) = rd.read_f(0.0);
    if res != 0 {
        return res;
    }
    let (status, pose) = read_pose(rd, cx, scale, sim_world);
    rd.host.restore_pose(pose, sim_world);
    if status != 0 {
        return status;
    }
    cx.set_with(|fields| load_motion(rd, fields), sim_world)
}

/// The action callback has finished. Turret angles, movement and timers
/// now come from one uninterrupted section of the primitive stream.
fn load_motion(rd: &mut R<'_, impl Loader>, cx: &mut EeUnitsComplexUnitFields) -> i32 {
    // thePartsResult and theCount
    let (parts, count) = rd.long(0);
    if parts == 0 && !rd.host.check_turret_count(count) {
        return 1;
    }
    let parts = chain!(parts, load_turrets(rd.host, cx, count));
    if parts != 0 {
        return parts;
    }
    let mut r = chain!(
        rd_float!(local, rd, cx, mHeight),
        rd_float!(local, rd, cx, mVelocity),
        rd_float!(local, rd, cx, mF220),
        rd_float!(local, rd, cx, mF21C),
        rd_long!(local, rd, cx, mCurrentResearch),
        rd_ulong!(local, rd, cx, mAnimation),
        rd_ulong!(local, rd, cx, mCurrentPhysicsAction),
        rd_ulong!(local, rd, cx, mCurrentPhysicsOrder),
        rd_ulong!(local, rd, cx, mFacing),
        rd_float!(local, rd, cx, mLaunchYaw),
    );
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, mLastHitPoints, rd.fraction);
    if r != 0 {
        return r;
    }
    r = chain!(
        rd_long!(local, rd, cx, mExitingUnitID),
        rd_long!(local, rd, cx, mCrewHitPoints),
        rd_long!(local, rd, cx, mProductionTime)
    );
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, mFlightTime, rd.fraction);
    if r != 0 {
        return r;
    }
    r = chain!(
        rd_long!(local, rd, cx, mReloadTimer),
        rd_long!(local, rd, cx, mCargoRoom),
        rd_long!(local, rd, cx, mRottingAwayTime),
        rd_long!(local, rd, cx, mTargetSearchTimer),
        rd_long!(local, rd, cx, mWorkTimer),
        rd_long!(local, rd, cx, mRegenerationTimer),
        rd_float!(local, rd, cx, mHealSearchTimer),
        rd_float!(local, rd, cx, mCollisionResolutionCount),
        rd_long!(local, rd, cx, mWakeTimer),
        rd_long!(local, rd, cx, mTrailEffectTimer),
        rd_ulong!(local, rd, cx, mAmmunition),
        rd_ulong!(local, rd, cx, mAnimationTime),
        rd.value(),
        rd_ulong!(local, rd, cx, mWeaponTagPoint),
    );
    if r != 0 {
        return r;
    }
    // (its result not kept)
    rd_ulong!(local, rd, cx, mTimesUpdated);
    0
}

// Commit even a partially decoded field. Seed its successor from the same
// live record after the read, so a file callback can change the next value.
fn load_tint(
    host: &mut impl Loader,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut pair = cx.get_with(|x| x.mU0DC, sim_world);
    let status = host.pair(&mut pair);
    let mut detached = cx.set_with(
        |x| {
            x.mU0DC = pair;
            x.mIsDetachedFromAI
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.read_bool(&mut detached);
    let mut color = cx.set_with(
        |x| {
            x.mIsDetachedFromAI = detached;
            x.mColor
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.color(&mut color);
    cx.set_with(|x| x.mColor = color, sim_world);
    status
}

fn load_effects(
    host: &mut impl SaveIo,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut conversion = cx.get_with(|x| x.mConversionEffect.mValue, sim_world);
    let status = host.read_ulong(&mut conversion);
    let mut heal = cx.set_with(
        |x| {
            x.mConversionEffect.mValue = conversion;
            x.mHealEffect.mValue
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.read_ulong(&mut heal);
    cx.set_with(|x| x.mHealEffect.mValue = heal, sim_world);
    status
}

/// The primitive stream from the model scale through the saved action.
/// A failed read still installs each field the decoder attempted. The first
/// operation that can reenter the simulation is starting the resolved action.
pub(super) struct SavedPose {
    pub(super) scale: f32,
    frame: u32,
    collision: Option<[i32; 2]>,
    pub(super) launcher: Option<u32>,
    links: [Option<u32>; 5],
    pub(super) action: Option<u32>,
}

impl SavedPose {
    pub(super) fn install(&self, unit: &mut Unit) {
        unit.physical_model.frame = self.frame;
        if let Some([x, y]) = self.collision {
            unit.complex.mCollisionTile.mX = x;
            unit.complex.mCollisionTile.mY = y;
        }
        let links = [Link::PatrolGroup, Link::PreviousPart, Link::NextPart, Link::HomeBase, Link::Container];
        for (link, saved) in links.into_iter().zip(self.links) {
            if let Some(id) = saved {
                link.save_id(unit, id);
            }
        }
    }
}

impl RecordUpdate<(u64, LoadSource)> for SavedPose {
    type Output = Option<i64>;
    fn apply(self, world: &mut crate::World, (unit, source): (u64, LoadSource)) -> Self::Output {
        RecordEdit::Scale { saved: self.scale, source }.apply(world, unit);
        if let Some(index) = self.launcher {
            RecordEdit::LauncherClass(index).apply(world, unit);
        }
        self.install(crate::units::rec::unit_mut_in(world, unit)?);
        let action = self.action?;
        let view = crate::world::view::UnitView::from_world_handle(world, unit)?;
        let class = view.class_in(world)?;
        saved_action(action, |id| crate::units::script::class_action(world, class.unit_class(), id as i32) != 0)
    }
}

fn read_pose(
    rd: &mut R<'_, impl Loader>,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    scale: f32,
    sim_world: &mut crate::World,
) -> (i32, SavedPose) {
    let mut status = rd.value();
    let mut pose =
        SavedPose { scale, frame: rd.value as u32, collision: None, launcher: None, links: [None; 5], action: None };
    status = chain!(status, load_rotation(rd.host, cx, sim_world));
    if status != 0 {
        return (status, pose);
    }
    // The first collision word's result is ignored. Both words use theState.
    let (_, x) = rd.long(rd.state);
    let (res, y) = rd.long(x);
    rd.state = y;
    pose.collision = Some([x as i32, y as i32]);
    status = chain!(res, rd.value());
    if status != 0 {
        return (status, pose);
    }
    pose.launcher = Some(rd.value as u32);
    for link in &mut pose.links {
        status = rd.value();
        *link = Some(rd.value as u32);
        if status != 0 {
            return (status, pose);
        }
    }
    // The action has its own local, initialized to zero even on a short read.
    let (status, action) = rd.ulong(0);
    pose.action = Some(action as u32);
    (status, pose)
}

fn load_rotation(
    host: &mut impl Loader,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut velocity = cx.get_with(|x| x.mAngularVelocity, sim_world);
    let status = host.orientation(&mut velocity);
    let mut orientation = cx.set_with(
        |x| {
            x.mAngularVelocity = velocity;
            x.mOrientation
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.orientation(&mut orientation);
    cx.set_with(|x| x.mOrientation = orientation, sim_world);
    status
}

fn load_turrets(host: &mut impl SaveIo, cx: &mut EeUnitsComplexUnitFields, count: i64) -> i32 {
    cx.mTurretAngles = vec![0.; count as u32 as usize];
    cx.mNumTurretAngles = count as _;
    for angle in &mut cx.mTurretAngles {
        let status = host.read_float(angle);
        if status != 0 {
            return status;
        }
    }
    0
}

/// From the growth to the last resource: the part after the held units (a failed read goes on at
/// `LoadLateVersions`). The result.
fn load_to_late<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    rd: &mut R<'_, H>,
    cx: &mut C,
    sim_world: &mut crate::World,
) -> i32 {
    let mut r = cx.set_with(
        |cx| {
            chain!(
                rd_float!(local, rd, cx, mGrowth),
                rd_bool!(local, rd, cx, mB34F),
                rd_bool!(local, rd, cx, mIsRegrowing),
                rd_ulong!(local, rd, cx, mNumAttackers),
                rd_ulong!(local, rd, cx, mGrowTime),
                rd_ulong!(local, rd, cx, mGrazeTime),
                rd_part!(local, rd, cx, read_ulong, mFireEffect.mValue),
            )
        },
        sim_world,
    );
    if r != 0 {
        return r;
    }
    // the path's result is overwritten by the morale's first read
    rd.host.path(sim_world);
    r = cx.set_with(|cx| load_morale(rd, cx), sim_world);
    if r != 0 {
        return r;
    }
    r = rd.value();
    rd.host.link(Link::Behavior, rd.value as u32, sim_world);
    if r == 0 {
        r = rd_ushort!(sim_world, rd, cx, mExperience);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::LastResource, rd.value as u32, sim_world);
        }
    }
    r
}

fn load_morale(rd: &mut R<'_, impl SaveIo>, cx: &mut EeUnitsComplexUnitFields) -> i32 {
    let mut r = chain!(rd_long!(local, rd, cx, mPositiveMorale), rd_long!(local, rd, cx, mNegativeMorale));
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, mPower, rd.fraction);
    if r != 0 {
        return r;
    }
    chain!(
        rd_long!(local, rd, cx, mPowerRegenTimer),
        rd_bool!(local, rd, cx, mIsCloakable),
        rd_float!(local, rd, cx, mInitialContactLocation.x),
        rd_float!(local, rd, cx, mInitialContactLocation.y),
        rd_float!(local, rd, cx, mInitialContactLocation.z),
        rd_float!(local, rd, cx, mInitialContactHeading),
    )
}

/// Load the depth's record types against the live unit.
pub(super) fn load_with<H: Loader>(
    host: &mut H,
    records: &mut impl super::eu_more::UnitRecords,
    handle: u64,
    inp: &EeUnitsUnitSaveIn,
    sim_world: &mut crate::World,
) -> i32 {
    let (status, depth, behavior) = records.records(
        |world| {
            let unit = super::rec::unit_mut_in(world, handle).expect("live unit");
            let depth = unit.rts.mObjectKind.mValue;
            let mut status = rts_load(host, &mut unit.rts);
            if status == 0 && depth >= 1 {
                status = unit_load_rest(host, &mut unit.unit);
            }
            let behavior = if depth >= 2 { crate::world::unit_fields::behavior_id_from_index(world, 5) } else { None };
            (status, depth, behavior)
        },
        sim_world,
    );
    if depth < 2 {
        return status;
    }
    let status = complex_load_rest(host, ArenaUnit { records, handle }, inp, status, behavior, sim_world);
    if status != 0 || inp.live_state == 0 {
        return status;
    }
    // No callback occurs between the turret snapshot and the final live ID.
    // Queue only complete records, while the same world still owns the unit.
    records.records(
        |world| {
            let angles = super::rec::unit_in(world, handle).map_or_else(Vec::new, |unit| {
                let x = &unit.complex;
                x.mTurretAngles.iter().take(x.mNumTurretAngles.max(0) as usize).copied().collect()
            });
            match super::dop_load::live_state(host, inp.running_state != 0, angles) {
                Err(code) => code,
                Ok(state) => {
                    super::step::UnitStep::for_tick(world, handle).stage_live_state(state);
                    0
                }
            }
        },
        sim_world,
    )
}

/// The maxima `EEComplexUnit::FinishLoad` turns the saved fractions back into amounts with (the unit's stats' and
/// class's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsFinishLoadIn {
    /// `mStats->mMaxHitPoints` (the last hit points' fraction)
    pub max_hit_points: i32,
    /// `mStats->mFlightTime`
    pub flight_time: i32,
    /// `GetUnitClass()->mGarrisonCapacity`
    pub garrison_capacity: i32,
    /// `mStats->mPower`
    pub power: i32,
}

/// The float a load left in a `long`'s first four bytes (`memcpy(&theFraction, &this->m, 4)`; little-endian).
fn bits_of(value: i32) -> f32 {
    f32::from_bits(value as u32)
}

/// One fraction back into an amount: `(long)(fraction * maximum + 0.00001f)`, at least 1 when the fraction is not 0.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn amount(fraction: f32, product: f32) -> i32 {
    let v = (product + 0.00001) as i32;
    if fraction != 0.0 && v == 0 {
        1
    } else {
        v
    }
}

/// `EEComplexUnit::FinishLoad`'s four fractions (0x5f3395), in its order and with its operand order.
pub fn finish_fractions(cx: &mut EeUnitsComplexUnitFields, input: &EeUnitsFinishLoadIn) {
    let f = bits_of(cx.mLastHitPoints);
    cx.mLastHitPoints = amount(f, input.max_hit_points as f32 * f);
    let f = bits_of(cx.mFlightTime);
    cx.mFlightTime = amount(f, f * input.flight_time as f32);
    let f = bits_of(cx.mGarrisonCount);
    cx.mGarrisonCount = amount(f, f * input.garrison_capacity as f32);
    let f = bits_of(cx.mPower);
    cx.mPower = amount(f, f * input.power as f32);
}

impl super::step::UnitStep<'_> {
    /// Finish the base unit after complex load callbacks. The saved fraction
    /// is untouched until both class and per-player stats can be resolved.
    pub(super) fn finish_load(self) {
        let Some(id) = self.key else { return };
        let Some(unit) = self.world.units().get(id) else { return };
        if unit.unit.mUnitClass.and_then(|class| self.world.class(class)).is_none() {
            return;
        }
        let Some(stats) = self.world.upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats)) else { return };
        let max_hp = stats.fields.mMaxHitPoints;
        let unit = self.world.units_mut().get_mut(id).expect("resolved unit");
        finish_hit_points(&mut unit.unit, max_hp);
    }
}

/// `EEUnit::FinishLoad`'s hit points (0x629973): rounded by `UMFloatToLong` (the UCRT's `lrintf`), unlike the four.
pub fn finish_hit_points(unit: &mut EeUnitsUnitFields, max_hit_points: i32) {
    let f = bits_of(unit.mHitPoints);
    let v = ee_base::math::um::lrintf(max_hit_points as f32 * f + 0.00001) as i32;
    unit.mHitPoints = if f != 0.0 && v == 0 { 1 } else { v };
}

#[cfg(test)]
#[path = "unit_load_tests.rs"]
mod tests;

#[cfg(test)]
pub(crate) use tests::loaded_built_flag;

/// Resolve the launcher before borrowing the unit vector from the same World.
pub(super) fn restore_launcher_class(w: &mut crate::World, id: crate::ids::UnitId, index: u32) {
    let class = if index == 0 || index == u32::MAX {
        None
    } else {
        w.unit_classes().handle_at(index as usize).map(|_| crate::ids::ClassId::new(index as u16))
    };
    if let Some(u) = w.units_mut().get_mut(id) {
        u.complex.mLauncherClass = class;
    }
}
pub(super) fn saved_scale(saved: f32, scenario: bool, class: impl FnOnce() -> Option<f32>) -> f32 {
    if scenario || saved == 0. {
        class().unwrap_or(if saved == 0. { 1. } else { saved })
    } else {
        saved
    }
}
pub(super) fn saved_action(action: u32, find: impl FnOnce(u32) -> bool) -> Option<i64> {
    find(action).then_some(if action == 0 { 5000 } else { i64::from(action as i32) })
}

/// A closed path flag means the tile belongs to the pending list. The original
/// appended the tile even when a failed read left it only partially updated.
pub(super) fn pending_path(file: &mut impl SaveIo, load: impl FnOnce() -> (i32, [i32; 2])) -> (i32, Option<[i32; 2]>) {
    let mut closed = false;
    let r = file.read_bool(&mut closed);
    let (r, tile) = if r == 0 { load() } else { (r, [0, 0]) };
    (r, (!closed).then_some(tile))
}
/// Reinstall even a partially read queue before detaching its successor.
/// Goal loading may change the slot count, so both use the live record.
pub(super) struct QueueStep {
    finished: Option<(usize, EeUnitsGoalQueue)>,
    next: Option<usize>,
}

impl RecordUpdate for QueueStep {
    type Output = Option<EeUnitsGoalQueue>;
    fn apply(self, world: &mut crate::World, unit: u64) -> Self::Output {
        if let Some((index, queue)) = self.finished {
            crate::units::goals::QueueChange::Restore(index, queue)
                .apply(world, crate::ids::UnitHandle::from_u64(unit)?);
        }
        TakeSavedQueue(self.next?).apply(world, unit)
    }
}

pub(super) fn load_queues<H: SaveIo>(
    file: &mut H,
    sim_world: &mut crate::World,
    mut step: impl FnMut(&mut H, QueueStep, &mut crate::World) -> Option<EeUnitsGoalQueue>,
    mut read: impl FnMut(&mut H, Option<&mut EeUnitsGoalQueue>, &mut crate::World) -> i32,
) -> i32 {
    let mut count = 0;
    let mut status = file.read_ulong(&mut count);
    let mut finished = None;
    for index in 0..=count {
        let next = (status == 0 && index < count).then_some(index as usize);
        if finished.is_none() && next.is_none() {
            break;
        }
        let mut queue = step(file, QueueStep { finished: finished.take(), next }, sim_world);
        let Some(slot) = next else { break };
        status = read(file, queue.as_mut(), sim_world);
        finished = queue.map(|q| (slot, q));
    }
    status
}

//! Unit writer. Primitive values come from the depth's saved record copy.
//! The writer resolves live links and streams compound data between writes.
//!
//! Kept quirks: the results the original ignored (the collision tile's x, the open fraction, the holder's id, the
//! foundation flag) and the ones it overwrote (the goal queues' count, the held units' count, the unit variables'
//! count each start a new result whatever came before).

#![allow(non_snake_case)]
// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts to the i64 slot are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

use crate::units::save_prim::SaveIo;
use crate::world::unit_fields::EeUnitsIgnoredTarget;
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SavedId {
    Frame,
    LauncherClass,
    PatrolGroup,
    PreviousPart,
    NextPart,
    HomeBase,
    Container,
    Command,
    GatheredResource,
    LastAttacker,
    Owner,
    Mine,
    Herd,
    Holder,
    Behavior,
    LastResource,
    ConversionEffect,
    HealEffect,
    BlockingUnit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Maximum {
    HitPoints,
    FlightTime,
    Power,
    Garrison,
}
/// The save's inputs: the version, whether it carries the port's live state (0.254) and running state (0.256).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUnitSaveIn {
    pub major: u32,
    pub minor: u32,
    pub live_state: u8,
    pub running_state: u8,
}

pub(super) trait Writer: SaveIo {
    fn id(&mut self, key: SavedId) -> i64;
    fn maximum(&mut self, key: Maximum) -> i64;
    fn scale(&mut self) -> f32;
    fn save_build_queue(&mut self) -> i32;
    fn save_citizen_queue(&mut self) -> i32;
    fn save_cargo(&mut self) -> i32;
    fn save_waypoints(&mut self) -> i32;
    fn save_turret_angles(&mut self) -> i32;
    #[cfg(test)]
    fn save_goal_queues(&mut self, _count: usize) -> i32;
    #[cfg(not(test))]
    fn queue_count(&self) -> usize;
    #[cfg(test)]
    fn queue_count(&self) -> usize {
        0
    }
    fn save_held_units(&mut self) -> i32;
    fn save_unit_variables(&mut self) -> i32;
    fn save_ignored_targets(&mut self, targets: &[EeUnitsIgnoredTarget]) -> i32;
    fn save_bounded_path_tiles(&mut self) -> i32;
    fn save_contacts(&mut self) -> i32;
    fn save_projectile_start(&mut self, pt: Ge3DPoint) -> i32;
    fn save_location(&mut self) -> i32;
    fn save_angular_velocity(&mut self, v: GeOrientation) -> i32;
    fn save_orientation(&mut self, v: GeOrientation) -> i32;
    fn save_pair(&mut self, p: U2DPointFloat) -> i32;
    fn save_color(&mut self, c: GeColor) -> i32;
    fn save_fire_effect(&mut self, v: u32) -> i32;
    #[cfg(test)]
    fn save_path(&mut self) -> i32;
    fn save_last_map_position(&mut self, pt: Ge3DPoint) -> i32;
}
/// The writer: the host and the primitives.
struct W<'a, H: Writer> {
    host: &'a mut H,
}

impl<H: Writer> W<'_, H> {
    fn long(&mut self, v: i64) -> i32 {
        self.host.write_long(v as i32)
    }
    fn ulong(&mut self, v: i64) -> i32 {
        self.host.write_ulong(v as u32)
    }
    fn float(&mut self, v: f32) -> i32 {
        self.host.write_float(v)
    }
    fn bool(&mut self, v: u8) -> i32 {
        self.host.write_bool(v != 0)
    }
    fn ushort(&mut self, v: u16) -> i32 {
        self.host.write_ushort(v)
    }
}

/// Reads a plain member from a live record reference.
macro_rules! get {
    ($p:expr, $f:ident) => {
        $p.$f
    };
}

/// A `bool` member's byte (0 or 1).
macro_rules! flag {
    ($p:expr, $f:ident) => {
        u8::from($p.$f)
    };
}

/// A count over a maximum as the original's `float` fraction: `(float)value / max` (the `long` maximum converted to
/// `float`), 0 when either is under 1.
fn fraction(value: i64, max: i64) -> f32 {
    if value < 1 || max < 1 {
        0.0
    } else {
        value as f32 / max as f32
    }
}

/// `RTSUnit::Save`: the tile, the id and the flags (the editor selection written as false; versions up to 0.6 the id
/// and the tile only). The first write error.
pub(super) fn rts_save<H: Writer>(host: &mut H, rts: &EeUnitsRtsUnitFields, inp: &EeUnitsUnitSaveIn) -> i32 {
    let mut w = W { host };
    let (x, y, id) = (get!(rts, mTileX) as i64, get!(rts, mTileY) as i64, get!(rts, mUnitID) as i64);
    if inp.major == 0 && inp.minor <= 6 {
        let mut r = w.ulong(id);
        if r == 0 {
            r = w.long(x);
            if r == 0 {
                r = w.long(y);
            }
        }
        return r;
    }
    let mut r = w.long(x);
    if r == 0 {
        r = w.long(y);
        if r == 0 {
            r = w.ulong(id);
            if r == 0 {
                r = w.bool(flag!(rts, mIsQueuedForDelete));
                if r == 0 {
                    r = w.bool(0);
                    if r == 0 {
                        r = w.bool(flag!(rts, mIsValid));
                    }
                }
            }
        }
    }
    r
}

/// `EEUnit::Save`: the base unit's part, the resource type, the hit points as a fraction of the stats' maximum, the
/// amount, a zero. The first write error.
pub(super) fn unit_save<H: Writer>(
    host: &mut H,
    rts: &EeUnitsRtsUnitFields,
    unit: &EeUnitsUnitFields,
    inp: &EeUnitsUnitSaveIn,
) -> i32 {
    let r = rts_save(host, rts, inp);
    if r != 0 {
        return r;
    }
    let mut w = W { host };
    let r = w.ulong(get!(unit, mResourceType) as i64);
    if r != 0 {
        return r;
    }
    // (float)mHitPoints / mStats->mMaxHitPoints: no guard (a zero maximum divides by zero, as the original)
    let max = w.host.maximum(Maximum::HitPoints);
    let r = w.float(get!(unit, mHitPoints) as i64 as f32 / max as f32);
    if r != 0 {
        return r;
    }
    let mut r = w.long(get!(unit, mResourceAmount) as i64);
    if r == 0 {
        r = w.long(0);
    }
    r
}

/// Runs the writes in order while each returns 0; the first non-zero result (0 when all wrote).
macro_rules! chain {
    ($($e:expr),+ $(,)?) => {{
        let mut r = 0;
        $( if r == 0 { r = $e; } )+
        r
    }};
}

/// The borrowed writer can transfer file primitives directly. Goal archives
/// and path-manager work can call the simulation, so return to the owner for
/// those sections and resume with the actual status from each.
pub(super) enum SavePhase<'a> {
    Begin(&'a UnitSnapshot),
    AfterGoals(&'a EeUnitsComplexUnitFields, i32),
    AfterPath(&'a EeUnitsComplexUnitFields, i32),
}

pub(super) enum SaveAction {
    Goals(usize),
    Path,
    Done(i32),
}

impl<'a> SavePhase<'a> {
    pub(super) fn advance(self, host: &mut impl Writer, inp: &EeUnitsUnitSaveIn) -> SaveAction {
        let mut w = W { host };
        let cx = match self {
            Self::Begin(snapshot) => {
                let Some(unit) = &snapshot.unit else { return SaveAction::Done(rts_save(w.host, &snapshot.rts, inp)) };
                let r = unit_save(w.host, &snapshot.rts, unit, inp);
                if r != 0 {
                    return SaveAction::Done(r);
                }
                let Some(cx) = &snapshot.complex else { return SaveAction::Done(r) };
                // An earlier error is overwritten by the goal queue count.
                save_to_goals(&mut w, cx);
                return SaveAction::Goals(w.host.queue_count());
            }
            Self::AfterGoals(cx, status) => {
                if save_to_path(&mut w, cx, status) == 0 {
                    return SaveAction::Path;
                }
                cx
            }
            Self::AfterPath(cx, status) => {
                if status == 0 {
                    save_to_final(&mut w, cx);
                }
                cx
            }
        };
        SaveAction::Done(save_final_fields(&mut w, cx, inp))
    }

    #[cfg(test)]
    fn run(self, host: &mut impl Writer, inp: &EeUnitsUnitSaveIn) -> i32 {
        let cx = match self {
            Self::Begin(snapshot) => snapshot.complex.as_ref(),
            Self::AfterGoals(cx, _) | Self::AfterPath(cx, _) => Some(cx),
        };
        let mut phase = self;
        loop {
            phase = match phase.advance(host, inp) {
                SaveAction::Goals(count) => Self::AfterGoals(cx.unwrap(), host.save_goal_queues(count)),
                SaveAction::Path => Self::AfterPath(cx.unwrap(), host.save_path()),
                SaveAction::Done(status) => return status,
            };
        }
    }
}

#[cfg(test)]
pub(super) fn complex_save_rest<H: Writer>(
    host: &mut H,
    cx: &EeUnitsComplexUnitFields,
    inp: &EeUnitsUnitSaveIn,
) -> i32 {
    save_to_goals(&mut W { host }, cx);
    let count = host.queue_count();
    SavePhase::AfterGoals(cx, host.save_goal_queues(count)).run(host, inp)
}

fn save_to_path<H: Writer>(w: &mut W<'_, H>, cx: &EeUnitsComplexUnitFields, mut r: i32) -> i32 {
    if r == 0 {
        let v = w.host.id(SavedId::ConversionEffect);
        r = w.long(v);
        if r == 0 {
            let v = w.host.id(SavedId::HealEffect);
            r = w.long(v);
        }
    }
    let herd = w.host.id(SavedId::Herd);
    if r == 0 {
        r = w.ulong(herd);
    }

    let holder = w.host.id(SavedId::Holder);
    if r == 0 {
        w.ulong(holder);
    }
    let held = w.host.save_held_units();
    if held != 0 {
        return held;
    }
    chain!(
        w.float(get!(cx, mGrowth)),
        w.bool(flag!(cx, mB34F)),
        w.bool(flag!(cx, mIsRegrowing)),
        w.ulong(get!(cx, mNumAttackers) as i64),
        w.ulong(get!(cx, mGrowTime) as i64),
        w.ulong(get!(cx, mGrazeTime) as i64),
        w.host.save_fire_effect(cx.mFireEffect.mValue),
    )
}

fn save_final_fields<H: Writer>(w: &mut W<'_, H>, cx: &EeUnitsComplexUnitFields, inp: &EeUnitsUnitSaveIn) -> i32 {
    // This count starts a fresh status, including after any path failure.
    let mut r = w.host.save_unit_variables();
    if r != 0 {
        return r;
    }
    r = chain!(
        w.long(get!(cx, mFormationRank) as i64),
        w.long(get!(cx, mWaterState) as i64),
        w.host.save_last_map_position(cx.mLastMapPosition),
        w.ulong(get!(cx, mCloaked) as i64),
        w.ulong(get!(cx, mCamouflageTimer) as i64),
        w.bool(flag!(cx, mIsSpecialAttack)),
        w.ulong(get!(cx, mDisabledReason) as i64),
        w.ushort(get!(cx, mPlanetID)),
        w.float(get!(cx, mSight)),
        w.ulong(get!(cx, mU32C) as i64),
    );
    if r == 0 && crate::save_versions::EESaveHasPushImmunity(inp.major, inp.minor) {
        r = w.ulong(get!(cx, mPushImmuneUntil) as i64);
    }
    if r == 0 && crate::save_versions::EESaveHasBlockingUnit(inp.major, inp.minor) {
        let blocker = w.host.id(SavedId::BlockingUnit);
        r = w.ulong(blocker);
    }
    if r == 0 && crate::save_versions::EESaveHasUnitRoll(inp.major, inp.minor) {
        r = chain!(
            w.float(get!(cx, mRoll)),
            w.bool(flag!(cx, mIsPacked)),
            w.bool(flag!(cx, mHasShiftQueuedBuild)),
        );
    }
    if r == 0 && inp.live_state != 0 {
        r = chain!(
            w.float(get!(cx, mAnimationFraction)),
            w.long(get!(cx, mNextFrame) as i64),
            w.float(get!(cx, mCollisionRadius)),
            w.float(get!(cx, mPushVelocityX)),
            w.float(get!(cx, mPushVelocityY)),
            w.float(get!(cx, mF24C)),
            w.long(get!(cx, mAIState) as i64),
            w.ulong(get!(cx, mNextTriggerTime) as i64),
            w.host.save_ignored_targets(&cx.mIgnoredTargets),
        );
        if r == 0 {
            r = w.host.save_bounded_path_tiles();
        }
        if r == 0 && inp.running_state != 0 {
            let frame = w.host.id(SavedId::Frame);
            r = chain!(
                w.ulong(frame),
                w.long(get!(cx, mFlightTime) as i64),
                w.long(get!(cx, mRottingAwayTime) as i64),
                w.long(get!(cx, mCurrentResearch) as i64),
                w.long(get!(cx, mLastHitPoints) as i64),
                w.long(get!(cx, mGarrisonCount) as i64),
                w.long(get!(cx, mPower) as i64),
                w.host.save_contacts(),
            );
        }
    }
    r
}

/// From the build queue to the open fraction (the part a failed write leaves for `SaveGoals`).
fn save_to_goals<H: Writer>(w: &mut W<'_, H>, cx: &EeUnitsComplexUnitFields) -> i32 {
    // each section's count write starts a new result: the build queue's, the citizen queue's and the cargo's errors
    // are not tested
    w.host.save_build_queue();
    w.host.save_citizen_queue();
    w.host.save_cargo();
    let mut r = w.host.save_waypoints();
    if r != 0 {
        return r;
    }
    r = chain!(
        w.host.save_projectile_start(cx.mProjectileStart),
        w.host.save_location(),
        w.bool(flag!(cx, mIsFiringHigh)),
    );
    if r != 0 {
        return r;
    }
    let scale = w.host.scale();
    r = w.float(scale);
    if r != 0 {
        return r;
    }
    let frame = w.host.id(SavedId::Frame);
    r = chain!(
        w.ulong(frame),
        w.host.save_angular_velocity(cx.mAngularVelocity),
        w.host.save_orientation(cx.mOrientation),
    );
    if r != 0 {
        return r;
    }
    w.long(i64::from(cx.mCollisionTile.mX));
    r = w.long(i64::from(cx.mCollisionTile.mY));
    if r != 0 {
        return r;
    }
    for id in [
        SavedId::LauncherClass,
        SavedId::PatrolGroup,
        SavedId::PreviousPart,
        SavedId::NextPart,
        SavedId::HomeBase,
        SavedId::Container,
        SavedId::Command,
    ] {
        let v = w.host.id(id);
        r = w.ulong(v);
        if r != 0 {
            return r;
        }
    }
    r = w.host.save_turret_angles();
    r = chain!(
        r,
        w.float(get!(cx, mHeight)),
        w.float(get!(cx, mVelocity)),
        w.float(get!(cx, mF220)),
        w.float(get!(cx, mF21C)),
        w.long(get!(cx, mCurrentResearch) as i64),
        w.ulong(get!(cx, mAnimation) as i64),
        w.ulong(get!(cx, mCurrentPhysicsAction) as i64),
        w.ulong(get!(cx, mCurrentPhysicsOrder) as i64),
        w.ulong(get!(cx, mFacing) as i64),
        w.float(get!(cx, mLaunchYaw)),
    );
    if r != 0 {
        return r;
    }
    let max_hp = w.host.maximum(Maximum::HitPoints);
    r = chain!(
        w.float(fraction(get!(cx, mLastHitPoints) as i64, max_hp)),
        w.long(get!(cx, mExitingUnitID) as i64),
        w.long(get!(cx, mCrewHitPoints) as i64),
        w.long(get!(cx, mProductionTime) as i64),
    );
    if r != 0 {
        return r;
    }
    let max_flight = w.host.maximum(Maximum::FlightTime);
    r = chain!(
        w.float(fraction(get!(cx, mFlightTime) as i64, max_flight)),
        w.long(get!(cx, mReloadTimer) as i64),
        w.long(get!(cx, mCargoRoom) as i64),
        w.long(get!(cx, mRottingAwayTime) as i64),
        w.long(get!(cx, mTargetSearchTimer) as i64),
        w.long(get!(cx, mWorkTimer) as i64),
        w.long(get!(cx, mRegenerationTimer) as i64),
        w.float(get!(cx, mHealSearchTimer)),
        w.float(get!(cx, mCollisionResolutionCount)),
        w.long(get!(cx, mWakeTimer) as i64),
        w.long(get!(cx, mTrailEffectTimer) as i64),
        w.ulong(get!(cx, mAmmunition) as i64),
        w.ulong(get!(cx, mAnimationTime) as i64),
        w.ulong(0),
        w.ulong(get!(cx, mWeaponTagPoint) as i64),
        w.ulong(get!(cx, mTimesUpdated) as i64),
        w.ulong(get!(cx, mConversionStartTime) as i64),
        w.ushort(get!(cx, mCollisionState)),
        w.bool(flag!(cx, mIsDisabled)),
        w.bool(flag!(cx, mIsDeletable)),
        w.bool(flag!(cx, mIsCommandable)),
        w.bool(flag!(cx, mIsAnimationPaused)),
        w.bool(flag!(cx, mHasArrived)),
        w.bool(flag!(cx, mIsPathDone)),
        w.bool(flag!(cx, mIsClearanceGranted)),
        w.bool(flag!(cx, mIsBuilt)),
        w.float(get!(cx, mOpacity)),
        w.bool(flag!(cx, mIsCloaked)),
    );
    if r != 0 {
        return r;
    }
    let v = w.host.id(SavedId::GatheredResource);
    r = w.ulong(v);
    if r != 0 {
        return r;
    }
    // theState = mNumAreaEffects: the unsigned long written as a long
    r = chain!(w.long(get!(cx, mNumAreaEffects) as i64), w.ulong(get!(cx, mU2FC) as i64));
    if r != 0 {
        return r;
    }
    for id in [SavedId::LastAttacker, SavedId::Owner] {
        let v = w.host.id(id);
        r = w.ulong(v);
        if r != 0 {
            return r;
        }
    }
    let max_garrison = w.host.maximum(Maximum::Garrison);
    r = chain!(
        w.float(fraction(get!(cx, mGarrisonCount) as i64, max_garrison)),
        w.long(get!(cx, mGarrisonPopulation) as i64),
        w.bool(flag!(cx, mIsPaidFor)),
        w.long(get!(cx, mNumBuilders) as i64),
    );
    if r != 0 {
        return r;
    }
    let mine = w.host.id(SavedId::Mine);
    r = chain!(
        w.ulong(mine),
        w.host.save_pair(cx.mU0DC),
        w.bool(flag!(cx, mIsDetachedFromAI)),
        w.host.save_color(cx.mColor),
        w.bool(flag!(cx, mIsTinted)),
        w.bool(flag!(cx, mIsLocked)),
        w.ulong(get!(cx, mGateDirection) as i64),
    );
    if r != 0 {
        return r;
    }
    // (the open fraction's result was not kept)
    w.float(get!(cx, mOpenFraction));
    0
}

/// From the morale fields to the foundation flag (the part a failed write leaves for `SaveFinalFields`).
fn save_to_final<H: Writer>(w: &mut W<'_, H>, cx: &EeUnitsComplexUnitFields) {
    let r = chain!(w.long(get!(cx, mPositiveMorale) as i64), w.long(get!(cx, mNegativeMorale) as i64),);
    if r != 0 {
        return;
    }
    // (float)mPower / mStats->mPower, 0 for a maximum under 1 (the power itself is not tested)
    let max_power = w.host.maximum(Maximum::Power);
    let power = if max_power < 1 { 0.0 } else { get!(cx, mPower) as i64 as f32 / max_power as f32 };
    let r = chain!(w.float(power), w.long(get!(cx, mPowerRegenTimer) as i64), w.bool(flag!(cx, mIsCloakable)));
    if r != 0 {
        return;
    }
    let contact = cx.mInitialContactLocation;
    if chain!(w.float(contact.x), w.float(contact.y), w.float(contact.z), w.float(cx.mInitialContactHeading)) != 0 {
        return;
    }
    let behavior = w.host.id(SavedId::Behavior);
    if chain!(w.ulong(behavior), w.ushort(get!(cx, mExperience))) != 0 {
        return;
    }
    let last = w.host.id(SavedId::LastResource);
    if w.ulong(last) == 0 {
        w.bool(flag!(cx, mIsFoundation));
    }
}

/// Snapshot scalar records before the first write. Look up related records
/// as they are reached in the stream.
pub(super) struct UnitSnapshot {
    rts: EeUnitsRtsUnitFields,
    unit: Option<EeUnitsUnitFields>,
    pub(super) complex: Option<EeUnitsComplexUnitFields>,
}

impl UnitSnapshot {
    #[cfg(test)]
    pub(super) fn depth(&self) -> i32 {
        i32::from(self.rts.mObjectKind.mValue)
    }

    pub(super) fn capture(u: &crate::world::Unit) -> Self {
        let depth = u.rts.mObjectKind.mValue;
        Self { rts: u.rts, unit: (depth >= 1).then_some(u.unit), complex: (depth >= 2).then(|| u.complex.clone()) }
    }

    #[cfg(test)]
    pub(super) fn write(&self, host: &mut impl Writer, inp: &EeUnitsUnitSaveIn) -> i32 {
        SavePhase::Begin(self).run(host, inp)
    }
}

#[cfg(test)]
#[path = "unit_stream_tests.rs"]
pub(super) mod stream;
#[cfg(test)]
#[path = "unit_save_tests.rs"]
mod tests;

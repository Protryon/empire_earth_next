//! The units' stats (RUST_PLAN R5b.4): `EEUnitClassUpgrade`'s plain members, a player's upgrade of a unit class
//! (`mStats` of every unit of that class and player), as a Rust record the C++ class derives from (the
//! twenty-eighth round: `class EEUnitClassUpgrade : public EeUnitsUnitClassUpgradeFields`, ee/EEUnit.h), as
//! unit_class_fields.rs did for the class. The fields keep their C++ names and types (`c_long`/`c_ulong` are the
//! C++ `long`/`unsigned long` on every data model) and their order (+0x84 `mAreaEffectScale` .. +0x168
//! `mIsInitialized` in the original); the two volatile busy flags stay C++ members (a Rust field cannot be volatile).
//!
//! Every reader goes to the record itself. `Init`'s copies from the class's record ([`init`], [`init_finish`]) and
//! `SetMaxVelocity` ([`set_max_velocity`]) are here.

#![allow(non_snake_case)]

use crate::units::unit_class_fields::EeUnitsUnitClassFields;
pub use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;

/// `EEUnitClassUpgrade::Init`'s copies from the class before `Reapply` (the original's statements in order; the
/// media setters and `SetRange` stay C++, which write none of these): the gather times, the scale, the speeds, the
/// armour, attack and the other numbers, the flags, the conversions and scales, `mBC` and the inverses.
pub fn init(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields) {
    u.mGatherTimes = c.mGatherTimes;
    u.mScale = c.mScale;
    u.mAreaEffect = c.mAreaEffect;
    u.mLineOfSight = c.mLineOfSight;
    u.mAcceleration = c.mAcceleration;
    u.mMaxVelocity = c.mMaxVelocity;
    u.mAngularAcceleration = c.mAngularAcceleration;
    u.mMaxAngularVelocity = c.mMaxAngularVelocity;
    u.mTurretMaxAngularVelocity = c.mTurretMaxAngularVelocity;
    for i in 0..6 {
        u.mArmor[i] = c.mArmor[i] as f32;
    }
    u.mReloadTime = c.mReloadTime;
    u.mAttack = c.mAttack as f32;
    u.mWorkRate = c.mWorkRate;
    u.mFlightTime = c.mFlightTime;
    u.mPowerRegeneration = c.mPowerRegeneration;
    u.mLeadership = c.mLeadership as f32;
    u.mMaxObjectCarry = c.mMaxObjectCarry;
    u.mRepairRate = c.mRepairRate;
    u.mMaxHitPoints = c.mHitPoints;
    u.mCarryAmount = c.mCarryAmount;
    u.mHealingPoints = c.mHealingPoints;
    u.mCanFireOverWalls = c.mCanFireOverWalls;
    u.mBuildsOnElevation = c.mBuildsOnElevation;
    u.mConvertsBuildings = c.mConvertsBuildings;
    u.mConvertsPriests = c.mConvertsPriests;
    u.mConversionResistance = c.mConversionResistance;
    u.mConversionRate = c.mConversionRate;
    u.mCostScale = c.mCostScale;
    u.mBuildTimeScale = c.mBuildTimeScale;
    u.mAreaEffectScale = c.mAreaEffectScale;
    u.mPower = c.mPower;
    u.mRegeneration = c.mRegeneration;
    u.mBC = if u.mAcceleration < u.mMaxVelocity { u.mAcceleration } else { u.mMaxVelocity };
    u.mInverseAcceleration = 1.0f32 / u.mAcceleration;
    u.mInverseAngularAcceleration = 1.0f32 / u.mAngularAcceleration;
    u.mInverseMaxAngularVelocity = 1.0f32 / u.mMaxAngularVelocity;
    u.mInverseMaxVelocity = 1.0f32 / u.mMaxVelocity;
    u.mInverseTurretMaxAngularVelocity = 1.0f32 / u.mTurretMaxAngularVelocity;
}

/// `Init` after `Reapply`: the area-effect templates, the wonder unit set, initialised, the camera focus (0.5) and
/// the terrain mask (a bit per terrain the class crosses; 0x4000 added for a forest crosser).
pub fn init_finish(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields) {
    u.mAreaEffectTemplates = c.mAreaEffectTemplates;
    u.mWonderUnitSet = c.mWonderUnitSet;
    u.mIsInitialized = true;
    u.mCameraFocus = 0.5f32;
    u.mTerrainMask = 0;
    for j in 0..0x11u32 {
        if !c.mTerrainTypes[j as usize] {
            continue;
        }
        let bit = 1 << j;
        if bit & u.mTerrainMask == 0 {
            u.mTerrainMask |= bit;
        }
    }
    if c.mCanCrossForest && (u.mTerrainMask >> 0xe) & 1 == 0 {
        u.mTerrainMask |= 0x4000;
    }
}

/// `EEUnitClassUpgrade::SetMaxVelocity`: the top speed, the acceleration and turn rates (turret too) scaled by its
/// ratio to the class's, and the inverses.
pub fn set_max_velocity(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields, value: f32) {
    let ratio = value / c.mMaxVelocity;
    u.mMaxVelocity = value;
    u.mAcceleration = c.mAcceleration * ratio;
    u.mAngularAcceleration = c.mAngularAcceleration * ratio;
    u.mMaxAngularVelocity = c.mMaxAngularVelocity * ratio;
    u.mTurretMaxAngularVelocity = c.mTurretMaxAngularVelocity * ratio;
    u.mInverseAcceleration = 1.0f32 / u.mAcceleration;
    u.mInverseAngularAcceleration = 1.0f32 / u.mAngularAcceleration;
    u.mInverseMaxAngularVelocity = 1.0f32 / u.mMaxAngularVelocity;
    u.mInverseMaxVelocity = 1.0f32 / value;
    u.mInverseTurretMaxAngularVelocity = 1.0f32 / u.mTurretMaxAngularVelocity;
}

/// `SetMaxVelocity` ([`set_max_velocity`]).
pub fn ee_units_upgrade_set_max_velocity(
    upgrade: &mut EeUnitsUnitClassUpgradeFields,
    class: &EeUnitsUnitClassFields,
    value: f32,
) {
    set_max_velocity(upgrade, class, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class() -> Box<EeUnitsUnitClassFields> {
        let mut c = Box::<EeUnitsUnitClassFields>::default();
        c.mGatherTimes = [1, 2, 3, 4, 5, 6, 7];
        c.mScale = 1.25;
        c.mAreaEffect = 0.5;
        c.mLineOfSight = 9.0;
        c.mAcceleration = 3.0;
        c.mMaxVelocity = 2.0;
        c.mAngularAcceleration = 4.0;
        c.mMaxAngularVelocity = 8.0;
        c.mTurretMaxAngularVelocity = 0.0;
        c.mArmor = [1, -2, 3, 16_777_217, 5, 6];
        c.mReloadTime = 2000;
        c.mAttack = 7;
        c.mLeadership = 3;
        c.mHitPoints = 120;
        c.mHealingPoints = 4;
        c.mPower = 50;
        c.mRegeneration = 2;
        c.mCanFireOverWalls = true;
        c.mConvertsPriests = true;
        c.mAreaEffectTemplates = [9, 8, 7, 6];
        c.mWonderUnitSet = 11;
        c.mTerrainTypes[0] = true;
        c.mTerrainTypes[3] = true;
        c.mTerrainTypes[16] = true;
        c.mCanCrossForest = true;
        c
    }

    #[test]
    fn init_copies_the_class_as_the_original() {
        let c = class();
        let mut u = EeUnitsUnitClassUpgradeFields { mRange: 6.0, mLaunchSpeed: 1.5, ..Default::default() };
        init(&mut u, &c);
        assert_eq!(u.mGatherTimes, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!((u.mScale, u.mMaxVelocity, u.mAcceleration), (1.25, 2.0, 3.0));
        // (float)long: round to nearest even past 2^24
        assert_eq!(u.mArmor, [1.0, -2.0, 3.0, 16_777_216.0, 5.0, 6.0]);
        assert_eq!((u.mAttack, u.mLeadership, u.mMaxHitPoints, u.mReloadTime), (7.0, 3.0, 120, 2000));
        assert!(u.mCanFireOverWalls && u.mConvertsPriests && !u.mBuildsOnElevation && !u.mConvertsBuildings);
        // the smaller of acceleration and top speed; the inverses, a zero turret rate's infinite
        assert_eq!(u.mBC, 2.0);
        assert_eq!((u.mInverseAcceleration, u.mInverseMaxVelocity), (1.0 / 3.0, 0.5));
        assert_eq!(u.mInverseTurretMaxAngularVelocity, f32::INFINITY);
        // SetRange's two are not Init's copies
        assert_eq!((u.mRange, u.mLaunchSpeed), (6.0, 1.5));
        assert!(!u.mIsInitialized);
        init_finish(&mut u, &c);
        assert_eq!((u.mAreaEffectTemplates, u.mWonderUnitSet), ([9, 8, 7, 6], 11));
        assert!(u.mIsInitialized);
        assert_eq!(u.mCameraFocus, 0.5);
        assert_eq!(u.mTerrainMask, 1 | 8 | 0x1_0000 | 0x4000);
        // a forest terrain already set: no second bit
        let mut c2 = class();
        c2.mTerrainTypes[14] = true;
        init_finish(&mut u, &c2);
        assert_eq!(u.mTerrainMask, 1 | 8 | 0x1_0000 | 0x4000);
        c2.mCanCrossForest = false;
        c2.mTerrainTypes[14] = false;
        init_finish(&mut u, &c2);
        assert_eq!(u.mTerrainMask, 1 | 8 | 0x1_0000);
    }

    #[test]
    fn set_max_velocity_scales_by_the_ratio() {
        let c = class();
        let mut u = EeUnitsUnitClassUpgradeFields::default();
        init(&mut u, &c);
        set_max_velocity(&mut u, &c, 3.0);
        let ratio = 3.0f32 / 2.0;
        assert_eq!(u.mMaxVelocity, 3.0);
        assert_eq!(u.mAcceleration, 3.0 * ratio);
        assert_eq!(u.mMaxAngularVelocity, 8.0 * ratio);
        assert_eq!(u.mInverseMaxVelocity, 1.0 / 3.0);
        assert_eq!(u.mInverseAngularAcceleration, 1.0 / (4.0 * ratio));
        // mBC is Init's only
        assert_eq!(u.mBC, 2.0);
    }
}

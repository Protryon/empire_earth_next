//! The Set AI Variable effect (`EESMEffect::SetAIVariable`) as data: for each AI behaviour (`kCPBehavior*`,
//! ee/EECPBehavior.h) the computer player's tuning fields it stores and the value each gets from the effect's two
//! integers and its float, in the original's order, on each chosen computer player.

use crate::cp::fields::EeCpFields;
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::ftol;

/// `UMFloatToLong` as the Windows build computes it (`UMRint`: `cvtss2si` inside 2^30, the UCRT's `lrintf` beyond):
/// round half to even, exactly 2^31 as `i32::MIN`, and 0 for NaN or a value beyond (the UCRT's answers: the golden
/// `golden_aivar.txt` pins 0 beyond; ee_ge um.rs `lrintf`, measured over the UCRT, the 2^31 case).
#[inline]
pub fn lrintf(value: f32) -> i32 {
    let rounded = ee_base::math::um::rint(value);
    // exactly 2^31 is the conversion's i32::MIN, as the UCRT's lrintf answers (ee_ge um.rs lrintf, measured)
    if (-2_147_483_648.0..=2_147_483_648.0).contains(&rounded) {
        rounded as i64 as i32
    } else {
        0
    }
}

/// A number of the computer player's record that the effect sets.
type LongField = fn(&mut EeCpFields) -> &mut i32;
type FloatField = fn(&mut EeCpFields) -> &mut f32;

/// One store on a computer player.
#[derive(Clone, Copy, Debug)]
pub enum AiWrite {
    Long(LongField, i32),
    Float(FloatField, f32),
    /// The next attack's time from the clock now, with a random draw: whoever applies the writes does it.
    NextAttackNow,
    IslandExpansionTimer(u32),
    DmAttackFrequencyModifier(f32),
    DmInitialAttackModifier(f32),
}

impl AiWrite {
    pub fn store(self, fields: &mut EeCpFields) {
        match self {
            // (the original also mirrored the building counts into the civilization manager's)
            Self::Long(field, value) => *field(fields) = value,
            Self::Float(field, value) => *field(fields) = value,
            Self::NextAttackNow => {}
            Self::IslandExpansionTimer(value) => fields.set_island_expansion_timer(value),
            Self::DmAttackFrequencyModifier(value) => fields.set_dm_attack_frequency_modifier(value),
            Self::DmInitialAttackModifier(value) => fields.set_dm_initial_attack_modifier(value),
        }
    }
}

/// A whole number of the effect: its first or second integer, their minimum or maximum, minutes in ms, the float cut
/// toward zero or rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whole {
    I1,
    I2,
    Min,
    Max,
    I1Minutes,
    I2Minutes,
    FMinutes,
    FCut,
    FRound,
}

/// A real number of the effect: its float as it is or squared, or an integer percent as a fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Real {
    F,
    FSquared,
    I1Percent,
    I2Percent,
}

/// A store of a behaviour with the value it takes from the effect.
#[derive(Clone, Copy, Debug)]
enum Store {
    Long(LongField, Whole),
    Float(FloatField, Real),
    NextAttackNow,
    IslandExpansionTimer(Whole),
    DmAttackFrequencyModifier(Real),
    DmInitialAttackModifier(Real),
}

/// The writes of a behaviour, and whether the applied effect is also kept for a saved game's replay
/// (`AddV134Effect`): the building counts but towers, tank factories and anti-aircraft buildings.
fn plan(behaviour: i32) -> (&'static [Store], bool) {
    use Real::*;
    use Store::*;
    use Whole::*;
    macro_rules! w {
        ($($e:expr),* $(,)?) => {{
            const WRITES: &[Store] = &[$($e),*];
            WRITES
        }};
    }
    // the units per building from the first integer, the most buildings from the float
    macro_rules! count {
        ($per:ident, $most:ident) => {
            w![Long(|c| &mut c.$per, I1), Long(|c| &mut c.$most, FRound)]
        };
    }
    let writes: &'static [Store] = match behaviour {
        1 => w![Long(|c| &mut c.mInitialAttackDelayMax, Max), Long(|c| &mut c.mInitialAttackDelayMin, Min)],
        2 => w![Long(|c| &mut c.mAttackDelayModifierEasy, I1), Long(|c| &mut c.mAttackDelayModifierHard, I2)],
        4 => w![
            Long(|c| &mut c.mAssistAlliesDelayEasy, I1Minutes),
            Long(|c| &mut c.mAssistAlliesDelayMedium, I2Minutes),
            Long(|c| &mut c.mAssistAlliesDelayHard, FMinutes),
        ],
        6 => w![Long(|c| &mut c.mAttackFrequencyMin, Min), Long(|c| &mut c.mAttackFrequencyMax, Max), NextAttackNow,],
        7 => w![Long(|c| &mut c.mAttackFrequencyModifierEasy, I1), Long(|c| &mut c.mAttackFrequencyModifierHard, I2)],
        8 => w![Long(|c| &mut c.mNumLandExplorers, I1)],
        9 => w![Long(|c| &mut c.mNumSeaExplorers, I1)],
        10 => w![Long(|c| &mut c.mNumAirExplorers, I1)],
        11 => w![
            Long(|c| &mut c.mAttackGroupModifierEasy, I1),
            Long(|c| &mut c.mAttackGroupModifierMedium, I2),
            Long(|c| &mut c.mAttackGroupModifierHard, FCut),
        ],
        12 => w![Float(|c| &mut c.mMilitaryCountWeight, I1Percent), Float(|c| &mut c.mWorkerCountWeight, I2Percent)],
        13 => w![Long(|c| &mut c.mAttackGroupSizeMin, Min), Long(|c| &mut c.mAttackGroupSizeMax, Max)],
        14 => w![Long(|c| &mut c.mDropOffDistance, I1)],
        15 => w![Long(|c| &mut c.mResearchFrequency, I1)],
        46 => w![Long(|c| &mut c.mNumImprovedUnitTypes, I1)],
        47 => w![Long(|c| &mut c.mNumImprovedAttributes, I1)],
        0x10 => w![Long(|c| &mut c.mLD7C, Min), Long(|c| &mut c.mLD78, Max)],
        18 => w![Long(|c| &mut c.mInitialAttackDelayPerEpoch, I1)],
        19 => w![Long(|c| &mut c.mAttackDelayFloor, Min), Long(|c| &mut c.mAttackDelayCeiling, Max)],
        20 => w![Float(|c| &mut c.mDefensiveUnitCap, F)],
        21 => w![Long(|c| &mut c.mAttackFrequencyFloor, Min), Long(|c| &mut c.mAttackFrequencyCeiling, Max)],
        22 => w![Float(|c| &mut c.mAttackFrequencyPerEpoch, F)],
        23 => {
            w![Long(|c| &mut c.mResearchFrequencyModifierEasy, I1), Long(|c| &mut c.mResearchFrequencyModifierHard, I2)]
        }
        25 => w![Long(|c| &mut c.mAttackEnemyChance, I1)],
        26 => w![Long(|c| &mut c.mAttackToClaimResourceChance, I1)],
        27 => w![Long(|c| &mut c.mAttackForRevengeChance, I1)],
        28 => w![Long(|c| &mut c.mEpochFrequencyMin, Min), Long(|c| &mut c.mEpochFrequencyMax, Max)],
        // the building counts
        30 => count!(mUnitsPerBarracks, mBarracksMax),
        31 => count!(mUnitsPerArcheryRange, mArcheryRangeMax),
        32 => count!(mUnitsPerStable, mStableMax),
        33 => count!(mUnitsPerDock, mDockMax),
        34 => count!(mUnitsPerSiegeFactory, mSiegeFactoryMax),
        35 => count!(mUnitsPerNavalYard, mNavalYardMax),
        36 => count!(mUnitsPerAirport, mAirportMax),
        37 => count!(mUnitsPerCyberFactory, mCyberFactoryMax),
        38 => count!(mUnitsPerUniversity, mUniversityMax),
        39 => count!(mUnitsPerTemple, mTempleMax),
        40 => count!(mUnitsPerHospital, mHospitalMax),
        41 => count!(mUnitsPerGranary, mGranaryMax),
        42 => count!(mUnitsPerCyberLab, mCyberLabMax),
        117 => count!(mUnitsPerSpaceDock, mSpaceDockMax),
        43 => w![Float(|c| &mut c.mMilitaryPopPercentage, F)],
        45 => w![Float(|c| &mut c.mSpecializedUnitPercentage, F)],
        // the triggers compare it with squared distances: squared as EECPBehaviorTable::Load squares the database's
        48 => w![Float(|c| &mut c.mMaxAttackResponseRange, FSquared)],
        49 => {
            w![
                Long(|c| &mut c.mPriestMaxPerGroup, I1),
                Float(|c| &mut c.mPriestChance, I2Percent),
                Float(|c| &mut c.mPriestPopPercentage, F),
            ]
        }
        50 => w![
            Long(|c| &mut c.mProphetMaxPerGroup, I1),
            Float(|c| &mut c.mProphetChance, I2Percent),
            Float(|c| &mut c.mProphetPopPercentage, F),
        ],
        51 => w![
            Long(|c| &mut c.mHeroMaxPerGroup, I1),
            Float(|c| &mut c.mHeroChance, I2Percent),
            Float(|c| &mut c.mHeroPopPercentage, F)
        ],
        52 => w![
            Long(|c| &mut c.mCarrierMaxPerGroup, I1),
            Float(|c| &mut c.mCarrierChance, I2Percent),
            Float(|c| &mut c.mCarrierPopPercentage, F),
        ],
        53 => w![Float(|c| &mut c.mRPSSelectionNonIslands, F)],
        55 => w![Long(|c| &mut c.mEnableStockCivilization, I1)],
        56 => w![Long(|c| &mut c.mEnableStockResource, I1)],
        57 => w![Long(|c| &mut c.mEnableStockResearch, I1)],
        58 => w![Long(|c| &mut c.mEnableStockProduction, I1)],
        59 => w![Long(|c| &mut c.mEnableStockBuild, I1)],
        0x3c => w![Long(|c| &mut c.mLE80, I1)],
        61 => w![Long(|c| &mut c.mEnableStockDefense, I1)],
        62 => w![Long(|c| &mut c.mEnableStockExploration, I1)],
        63 => w![Long(|c| &mut c.mEnableStockCombat, I1)],
        64 => w![Long(|c| &mut c.mManagerEpochAdvanceWait, I1)],
        65 => w![Long(|c| &mut c.mManagerAttackWait, I1)],
        66 => w![Long(|c| &mut c.mMaxEnabledManagers, I1)],
        // a percentage, as Init (the user scales it by 0.01)
        67 => w![Float(|c| &mut c.mUnitCostMedium, F)],
        68 => w![Float(|c| &mut c.mEnableInterval, F)],
        69 => w![Float(|c| &mut c.mAidThreatThreshold, F)],
        70 => w![Float(|c| &mut c.mGuardChokepointPercentage, F)],
        71 => w![Float(|c| &mut c.mGuardContinentPercentage, F)],
        72 => w![Float(|c| &mut c.mGuardHighGroundPercentage, F)],
        73 => w![Float(|c| &mut c.mGuardTownLandPercentage, F)],
        0x4a => w![Float(|c| &mut c.mFC44, F)],
        0x4b => w![Float(|c| &mut c.mFC50, F)],
        0x4c => w![Float(|c| &mut c.mFC58, F)],
        77 => w![Float(|c| &mut c.mGuardChokepointAirPercentage, F)],
        78 => w![Float(|c| &mut c.mGuardTownPercentage, F)],
        0x4f => w![Float(|c| &mut c.mFC38, F)],
        0x50 => w![Float(|c| &mut c.mFC40, F)],
        0x51 => w![Float(|c| &mut c.mFC4C, F)],
        82 => w![Float(|c| &mut c.mGuardWaterwayPercentage, F)],
        0x53 => w![Float(|c| &mut c.mFC3C, F)],
        0x54 => w![Float(|c| &mut c.mFC48, F)],
        0x55 => w![Float(|c| &mut c.mFC54, F)],
        86 => w![Long(|c| &mut c.mNumChokePointsToGuard, I1)],
        87 => w![Long(|c| &mut c.mDefenseGroupSizeMin, Min), Long(|c| &mut c.mDefenseGroupSizeMax, Max)],
        88 => w![
            Long(|c| &mut c.mDefensiveUnitUpdateEasy, I1),
            Long(|c| &mut c.mDefensiveUnitUpdateMedium, I2),
            Long(|c| &mut c.mDefensiveUnitUpdateHard, FCut),
        ],
        89 => w![Long(|c| &mut c.mReplenishDelayMin, Min), Long(|c| &mut c.mReplenishDelayMax, Max)],
        90 => w![Float(|c| &mut c.mTownGuardPercentage, F)],
        91 => w![Float(|c| &mut c.mComputerAggression, F)],
        95 => count!(mUnitsPerTower, mTowerMax),
        96 => w![Long(|c| &mut c.mUnitCostReductionEasy, I1), Long(|c| &mut c.mUnitCostReductionHard, I2)],
        29 => w![Long(|c| &mut c.mEpochFrequencyModifierEasy, I1), Long(|c| &mut c.mEpochFrequencyModifierHard, I2)],
        97 => w![
            Long(|c| &mut c.mExpansionTimerEasy, I1),
            Long(|c| &mut c.mExpansionTimerMedium, I2),
            Long(|c| &mut c.mExpansionTimerHard, FRound),
        ],
        98 => w![
            Long(|c| &mut c.mPopLimitAdjustmentEasy, I1),
            Long(|c| &mut c.mPopLimitAdjustmentMedium, I2),
            Long(|c| &mut c.mPopLimitAdjustmentHard, FRound),
        ],
        99 => w![Long(|c| &mut c.mTownCenterUpgradeTimer, I1)],
        100 => w![Long(|c| &mut c.mCapitolUpgradeTimer, I1)],
        102 => w![Long(|c| &mut c.mEpochCatchUpMin, I1), Long(|c| &mut c.mEpochCatchUpMax, I2)],
        103 => w![Long(|c| &mut c.mMinMilitaryBuildingsEasy, I1)],
        104 => w![Long(|c| &mut c.mMinMilitaryBuildingsHard, I1)],
        105 => w![Float(|c| &mut c.mDMEarlyAttackScale, I1Percent)],
        106 => w![Long(|c| &mut c.mMinMilitaryBuildingsMedium, I1)],
        108 => count!(mUnitsPerTankFactory, mTankFactoryMax),
        109 => count!(mUnitsPerAntiAirBuilding, mAntiAirMax),
        54 => w![Float(|c| &mut c.mSpecializedUnitChance, F)],
        110 => w![Float(|c| &mut c.mRPSSelectionIslands, F)],
        111 => w![Float(|c| &mut c.mNavalUnitWeight, F)],
        112 => w![Float(|c| &mut c.mAirUnitWeight, F)],
        113 => w![Long(|c| &mut c.mMaxFlameThrowers, I1)],
        114 => w![
            Long(|c| &mut c.mTownGuardUpdateEasy, I1),
            Long(|c| &mut c.mTownGuardUpdateMedium, I2),
            Long(|c| &mut c.mTownGuardUpdateHard, FCut),
        ],
        115 => w![
            Long(|c| &mut c.mDMTownGuardUpdateEasy, I1),
            Long(|c| &mut c.mDMTownGuardUpdateMedium, I2),
            Long(|c| &mut c.mDMTownGuardUpdateHard, FCut),
        ],
        116 => w![
            Long(|c| &mut c.mDMDefensiveUnitUpdateEasy, I1),
            Long(|c| &mut c.mDMDefensiveUnitUpdateMedium, I2),
            Long(|c| &mut c.mDMDefensiveUnitUpdateHard, FCut),
        ],
        118 => w![Long(|c| &mut c.mShipMaintenanceTimer, I1)],
        5 => w![
            Long(|c| &mut c.mShipsToMaintainEasy, I1),
            Long(|c| &mut c.mShipsToMaintainMedium, I2),
            Long(|c| &mut c.mShipsToMaintainHard, FCut),
        ],
        44 => w![
            Long(|c| &mut c.mShipsToMaintainDMEasy, I1),
            Long(|c| &mut c.mShipsToMaintainDMMedium, I2),
            Long(|c| &mut c.mShipsToMaintainDMHard, FCut),
        ],
        119 => w![Float(|c| &mut c.mSiegeWeaponPercentage, F)],
        120 => w![Long(|c| &mut c.mBonzaiAttackLevel, I1)],
        121 => w![IslandExpansionTimer(I1)],
        122 => w![DmAttackFrequencyModifier(F)],
        123 => w![DmInitialAttackModifier(F)],
        _ => w![],
    };
    (writes, (30..=42).contains(&behaviour) || behaviour == 117)
}

/// A value of the effect's numbers, as the original's expression (`long` wrapping arithmetic, the C cast's
/// truncation, `lrintf`, `f32` products).
fn whole(v: Whole, e: &EeScenarioEffectFields) -> i32 {
    let (i1, i2, fl) = (e.mIntValue1, e.mIntValue2, e.mFloatValue);
    match v {
        Whole::I1 => i1,
        Whole::I2 => i2,
        Whole::Min => i1.min(i2),
        Whole::Max => i1.max(i2),
        Whole::I1Minutes => i1.wrapping_mul(60000),
        Whole::I2Minutes => i2.wrapping_mul(60000),
        Whole::FMinutes => ftol(fl * 60000.0),
        Whole::FCut => ftol(fl),
        Whole::FRound => lrintf(fl),
    }
}

fn real(v: Real, e: &EeScenarioEffectFields) -> f32 {
    match v {
        Real::F => e.mFloatValue,
        Real::FSquared => e.mFloatValue * e.mFloatValue,
        Real::I1Percent => e.mIntValue1 as f32 * 0.01,
        Real::I2Percent => e.mIntValue2 as f32 * 0.01,
    }
}

#[cfg(not(test))]
pub(super) fn supported_variable(
    e: &EeScenarioEffectFields,
    options: Option<&crate::app::options_fields::EeAppOptionsFields>,
) -> bool {
    let (writes, _) = plan(e.mAIAttribute as i32);
    !writes.is_empty()
        && writes.iter().all(|write| {
            !matches!(write, Store::NextAttackNow)
                || options.is_some_and(|o| {
                    o.mEpochEnd
                        .checked_sub(o.mEpochStart)
                        .and_then(|span| span.checked_add(1))
                        .is_some_and(|span| span > 0)
                })
        })
}

/// `EESMEffect::SetAIVariable`'s stores for the effect's behaviour (`mAIAttribute`) into `out`, in order; returns
/// whether the effect is kept for a saved game (`AddV134Effect` once per computer player it applies to).
pub fn ai_variable(e: &EeScenarioEffectFields, out: &mut Vec<AiWrite>) -> bool {
    let (writes, deferred) = plan(e.mAIAttribute as i32);
    out.extend(writes.iter().map(|&write| match write {
        Store::Long(field, v) => AiWrite::Long(field, whole(v, e)),
        Store::Float(field, v) => AiWrite::Float(field, real(v, e)),
        Store::NextAttackNow => AiWrite::NextAttackNow,
        Store::IslandExpansionTimer(v) => AiWrite::IslandExpansionTimer(whole(v, e) as u32),
        Store::DmAttackFrequencyModifier(v) => AiWrite::DmAttackFrequencyModifier(real(v, e)),
        Store::DmInitialAttackModifier(v) => AiWrite::DmInitialAttackModifier(real(v, e)),
    }));
    deferred
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::fields::effect_defaults;

    fn effect(attribute: u32, i1: i32, i2: i32, f: f32) -> EeScenarioEffectFields {
        let mut e = effect_defaults();
        e.mAIAttribute = attribute as _;
        e.mIntValue1 = i1;
        e.mIntValue2 = i2;
        e.mFloatValue = f;
        e
    }

    #[test]
    fn lrintf_rounds_half_to_even_and_gives_0_out_of_range() {
        assert_eq!((lrintf(2.5), lrintf(3.5), lrintf(-2.5), lrintf(f32::NAN)), (2, 4, -2, 0));
        assert_eq!((lrintf(1.5e9), lrintf(-2.5e9), lrintf(f32::INFINITY)), (1_500_000_000, 0, 0));
        assert_eq!((lrintf(2_147_483_648.0), lrintf(-2_147_483_648.0), lrintf(4.3e9)), (i32::MIN, i32::MIN, 0));
    }

    macro_rules! named {
        ($kind:ty: $($name:literal $field:ident)*) => {
            [$(($name, (|c| &mut c.$field) as $kind)),*]
        };
    }

    /// Every field the effect can set, by the name in the golden's lines; the buildings' counts are in `BUILDINGS`.
    const LONGS: [(&str, LongField); 96] = named! { LongField:
            "mInitialAttackDelayMax" mInitialAttackDelayMax "mInitialAttackDelayMin" mInitialAttackDelayMin
            "mAttackDelayModifierEasy" mAttackDelayModifierEasy "mAttackDelayModifierHard" mAttackDelayModifierHard
            "mAssistAlliesDelayEasy" mAssistAlliesDelayEasy "mAssistAlliesDelayMedium" mAssistAlliesDelayMedium
            "mAssistAlliesDelayHard" mAssistAlliesDelayHard "mAttackFrequencyMin" mAttackFrequencyMin
            "mAttackFrequencyMax" mAttackFrequencyMax "mAttackFrequencyModifierEasy" mAttackFrequencyModifierEasy
            "mAttackFrequencyModifierHard" mAttackFrequencyModifierHard "mNumLandExplorers" mNumLandExplorers
            "mNumSeaExplorers" mNumSeaExplorers "mNumAirExplorers" mNumAirExplorers
            "mAttackGroupModifierEasy" mAttackGroupModifierEasy
            "mAttackGroupModifierMedium" mAttackGroupModifierMedium
            "mAttackGroupModifierHard" mAttackGroupModifierHard "mAttackGroupSizeMin" mAttackGroupSizeMin
            "mAttackGroupSizeMax" mAttackGroupSizeMax "mDropOffDistance" mDropOffDistance
            "mResearchFrequency" mResearchFrequency "mNumImprovedUnitTypes" mNumImprovedUnitTypes
            "mNumImprovedAttributes" mNumImprovedAttributes "mLD7C" mLD7C "mLD78" mLD78
            "mInitialAttackDelayPerEpoch" mInitialAttackDelayPerEpoch "mAttackDelayFloor" mAttackDelayFloor
            "mAttackDelayCeiling" mAttackDelayCeiling "mAttackFrequencyFloor" mAttackFrequencyFloor
            "mAttackFrequencyCeiling" mAttackFrequencyCeiling
            "mResearchFrequencyModifierEasy" mResearchFrequencyModifierEasy
            "mResearchFrequencyModifierHard" mResearchFrequencyModifierHard "mAttackEnemyChance" mAttackEnemyChance
            "mAttackToClaimResourceChance" mAttackToClaimResourceChance
            "mAttackForRevengeChance" mAttackForRevengeChance "mEpochFrequencyMin" mEpochFrequencyMin
            "mEpochFrequencyMax" mEpochFrequencyMax "mPriestMaxPerGroup" mPriestMaxPerGroup
            "mProphetMaxPerGroup" mProphetMaxPerGroup "mHeroMaxPerGroup" mHeroMaxPerGroup
            "mCarrierMaxPerGroup" mCarrierMaxPerGroup "mEnableStockCivilization" mEnableStockCivilization
            "mEnableStockResource" mEnableStockResource "mEnableStockResearch" mEnableStockResearch
            "mEnableStockProduction" mEnableStockProduction "mEnableStockBuild" mEnableStockBuild "mLE80" mLE80
            "mEnableStockDefense" mEnableStockDefense "mEnableStockExploration" mEnableStockExploration
            "mEnableStockCombat" mEnableStockCombat "mManagerEpochAdvanceWait" mManagerEpochAdvanceWait
            "mManagerAttackWait" mManagerAttackWait "mMaxEnabledManagers" mMaxEnabledManagers
            "mNumChokePointsToGuard" mNumChokePointsToGuard "mDefenseGroupSizeMin" mDefenseGroupSizeMin
            "mDefenseGroupSizeMax" mDefenseGroupSizeMax "mDefensiveUnitUpdateEasy" mDefensiveUnitUpdateEasy
            "mDefensiveUnitUpdateMedium" mDefensiveUnitUpdateMedium
            "mDefensiveUnitUpdateHard" mDefensiveUnitUpdateHard "mReplenishDelayMin" mReplenishDelayMin
            "mReplenishDelayMax" mReplenishDelayMax "mUnitCostReductionEasy" mUnitCostReductionEasy
            "mUnitCostReductionHard" mUnitCostReductionHard "mEpochFrequencyModifierEasy" mEpochFrequencyModifierEasy
            "mEpochFrequencyModifierHard" mEpochFrequencyModifierHard "mExpansionTimerEasy" mExpansionTimerEasy
            "mExpansionTimerMedium" mExpansionTimerMedium "mExpansionTimerHard" mExpansionTimerHard
            "mPopLimitAdjustmentEasy" mPopLimitAdjustmentEasy "mPopLimitAdjustmentMedium" mPopLimitAdjustmentMedium
            "mPopLimitAdjustmentHard" mPopLimitAdjustmentHard "mTownCenterUpgradeTimer" mTownCenterUpgradeTimer
            "mCapitolUpgradeTimer" mCapitolUpgradeTimer "mEpochCatchUpMin" mEpochCatchUpMin
            "mEpochCatchUpMax" mEpochCatchUpMax "mMinMilitaryBuildingsEasy" mMinMilitaryBuildingsEasy
            "mMinMilitaryBuildingsHard" mMinMilitaryBuildingsHard
            "mMinMilitaryBuildingsMedium" mMinMilitaryBuildingsMedium "mMaxFlameThrowers" mMaxFlameThrowers
            "mTownGuardUpdateEasy" mTownGuardUpdateEasy "mTownGuardUpdateMedium" mTownGuardUpdateMedium
            "mTownGuardUpdateHard" mTownGuardUpdateHard "mDMTownGuardUpdateEasy" mDMTownGuardUpdateEasy
            "mDMTownGuardUpdateMedium" mDMTownGuardUpdateMedium "mDMTownGuardUpdateHard" mDMTownGuardUpdateHard
            "mDMDefensiveUnitUpdateEasy" mDMDefensiveUnitUpdateEasy
            "mDMDefensiveUnitUpdateMedium" mDMDefensiveUnitUpdateMedium
            "mDMDefensiveUnitUpdateHard" mDMDefensiveUnitUpdateHard "mShipMaintenanceTimer" mShipMaintenanceTimer
            "mShipsToMaintainEasy" mShipsToMaintainEasy "mShipsToMaintainMedium" mShipsToMaintainMedium
            "mShipsToMaintainHard" mShipsToMaintainHard "mShipsToMaintainDMEasy" mShipsToMaintainDMEasy
            "mShipsToMaintainDMMedium" mShipsToMaintainDMMedium "mShipsToMaintainDMHard" mShipsToMaintainDMHard
            "mBonzaiAttackLevel" mBonzaiAttackLevel
    };
    const FLOATS: [(&str, FloatField); 43] = named! { FloatField:
            "mDefensiveUnitCap" mDefensiveUnitCap "mAttackFrequencyPerEpoch" mAttackFrequencyPerEpoch
            "mMilitaryCountWeight" mMilitaryCountWeight "mWorkerCountWeight" mWorkerCountWeight
            "mMilitaryPopPercentage" mMilitaryPopPercentage "mSpecializedUnitPercentage" mSpecializedUnitPercentage
            "mMaxAttackResponseRange" mMaxAttackResponseRange "mPriestChance" mPriestChance
            "mPriestPopPercentage" mPriestPopPercentage "mProphetChance" mProphetChance
            "mProphetPopPercentage" mProphetPopPercentage "mHeroChance" mHeroChance
            "mHeroPopPercentage" mHeroPopPercentage "mCarrierChance" mCarrierChance
            "mCarrierPopPercentage" mCarrierPopPercentage "mRPSSelectionNonIslands" mRPSSelectionNonIslands
            "mUnitCostMedium" mUnitCostMedium "mEnableInterval" mEnableInterval
            "mAidThreatThreshold" mAidThreatThreshold "mGuardChokepointPercentage" mGuardChokepointPercentage
            "mGuardContinentPercentage" mGuardContinentPercentage
            "mGuardHighGroundPercentage" mGuardHighGroundPercentage
            "mGuardTownLandPercentage" mGuardTownLandPercentage "mFC44" mFC44 "mFC50" mFC50 "mFC58" mFC58
            "mGuardChokepointAirPercentage" mGuardChokepointAirPercentage "mGuardTownPercentage" mGuardTownPercentage
            "mFC38" mFC38 "mFC40" mFC40 "mFC4C" mFC4C "mGuardWaterwayPercentage" mGuardWaterwayPercentage
            "mFC3C" mFC3C "mFC48" mFC48 "mFC54" mFC54 "mTownGuardPercentage" mTownGuardPercentage
            "mComputerAggression" mComputerAggression "mDMEarlyAttackScale" mDMEarlyAttackScale
            "mSpecializedUnitChance" mSpecializedUnitChance "mRPSSelectionIslands" mRPSSelectionIslands
            "mNavalUnitWeight" mNavalUnitWeight "mAirUnitWeight" mAirUnitWeight
            "mSiegeWeaponPercentage" mSiegeWeaponPercentage
    };
    /// The buildings' `m<Building>Max` and `mUnitsPer<Building>`, and the unit type of the golden's second copy.
    const BUILDINGS: [([(&str, LongField); 2], u32); 17] = [
        (named! { LongField: "mBarracksMax" mBarracksMax "mUnitsPerBarracks" mUnitsPerBarracks }, 0x22),
        (named! { LongField: "mArcheryRangeMax" mArcheryRangeMax "mUnitsPerArcheryRange" mUnitsPerArcheryRange }, 0x36),
        (named! { LongField: "mStableMax" mStableMax "mUnitsPerStable" mUnitsPerStable }, 0x40),
        (named! { LongField: "mDockMax" mDockMax "mUnitsPerDock" mUnitsPerDock }, 0x24),
        (named! { LongField: "mSiegeFactoryMax" mSiegeFactoryMax "mUnitsPerSiegeFactory" mUnitsPerSiegeFactory }, 0x3f),
        (named! { LongField: "mNavalYardMax" mNavalYardMax "mUnitsPerNavalYard" mUnitsPerNavalYard }, 0x41),
        (named! { LongField: "mAirportMax" mAirportMax "mUnitsPerAirport" mUnitsPerAirport }, 0x42),
        (named! { LongField: "mCyberFactoryMax" mCyberFactoryMax "mUnitsPerCyberFactory" mUnitsPerCyberFactory }, 0x45),
        (named! { LongField: "mUniversityMax" mUniversityMax "mUnitsPerUniversity" mUnitsPerUniversity }, 0x3c),
        (named! { LongField: "mTempleMax" mTempleMax "mUnitsPerTemple" mUnitsPerTemple }, 0x27),
        (named! { LongField: "mHospitalMax" mHospitalMax "mUnitsPerHospital" mUnitsPerHospital }, 0x3e),
        (named! { LongField: "mGranaryMax" mGranaryMax "mUnitsPerGranary" mUnitsPerGranary }, 0x2a),
        (named! { LongField: "mCyberLabMax" mCyberLabMax "mUnitsPerCyberLab" mUnitsPerCyberLab }, 0x24a),
        (named! { LongField: "mSpaceDockMax" mSpaceDockMax "mUnitsPerSpaceDock" mUnitsPerSpaceDock }, 0x2d8),
        (named! { LongField: "mTowerMax" mTowerMax "mUnitsPerTower" mUnitsPerTower }, 0x2f),
        (named! { LongField: "mTankFactoryMax" mTankFactoryMax "mUnitsPerTankFactory" mUnitsPerTankFactory }, 0x44),
        (named! { LongField: "mAntiAirMax" mAntiAirMax "mUnitsPerAntiAirBuilding" mUnitsPerAntiAirBuilding }, 0x91),
    ];
    /// A golden value: a `long` or the bits of a `float` (any NaN one value).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Val {
        L(i64),
        F(u32),
    }

    fn float_of(text: &str) -> f32 {
        match text {
            "nan" | "-nan" | "-nan(ind)" | "nan(ind)" => f32::NAN,
            "inf" => f32::INFINITY,
            "-inf" => f32::NEG_INFINITY,
            _ => text.parse::<f32>().unwrap(),
        }
    }

    fn fbits(v: f32) -> u32 {
        if v.is_nan() {
            0x7fc0_0000
        } else {
            v.to_bits()
        }
    }

    /// A computer player with every field that the effect can set at one value. Its difficulty takes no call.
    fn model(long: i32, float: f32) -> EeCpFields {
        let mut model = EeCpFields { mDifficulty: 99, ..Default::default() };
        for (_, field) in LONGS.into_iter().chain(BUILDINGS.into_iter().flat_map(|(counts, _)| counts)) {
            *field(&mut model) = long;
        }
        for (_, field) in FLOATS {
            *field(&mut model) = float;
        }
        model
    }

    /// `golden_aivar.txt` (TEST ONLY scratch driver over the original switch and its 34 inline setters, a stand-in
    /// computer player whose fields start at a sentinel: per behaviour 0..130 and value set, the calls made, the
    /// deferred flag, every field stored and the civilization manager's counts) against the plan applied to a model.
    #[test]
    fn golden_matches_the_original_switch() {
        let text = include_str!("golden_aivar.txt");
        let mut lines = 0;
        for line in text.lines() {
            let (head, rest) = line.split_once(':').unwrap();
            let mut it = head.split(' ');
            let b: u32 = it.next().unwrap()[2..].parse().unwrap();
            let i1 = it.next().unwrap()[3..].parse::<i64>().unwrap() as i32;
            let i2 = it.next().unwrap()[3..].parse::<i64>().unwrap() as i32;
            let f = float_of(&it.next().unwrap()[2..]);
            // the golden: calls in order, then the deferred flag and the stores by name
            let mut want_calls = Vec::new();
            let mut want = std::collections::BTreeMap::new();
            let mut want_deferred = false;
            for tok in rest.split(' ').filter(|t| !t.is_empty()) {
                if tok == "call" {
                    continue;
                }
                if let Some((name, arg)) = tok.strip_suffix(')').and_then(|t| t.split_once('(')) {
                    want_calls.push((name.to_string(), arg.to_string()));
                } else if let Some(d) = tok.strip_prefix("deferred=") {
                    want_deferred = d == "1";
                } else {
                    let (name, value) = tok.split_once('=').unwrap();
                    let v = if FLOATS.iter().any(|(field, _)| *field == name) {
                        Val::F(fbits(float_of(value)))
                    } else {
                        Val::L(value.parse().unwrap())
                    };
                    want.insert(name.to_string(), v);
                }
            }
            // the plan applied to two models: what is the same in both was stored
            let mut out = Vec::new();
            let deferred = ai_variable(&effect(b, i1, i2, f), &mut out);
            let mut got_calls = Vec::new();
            for write in &out {
                got_calls.extend(match *write {
                    AiWrite::Long(..) | AiWrite::Float(..) => None,
                    AiWrite::NextAttackNow => Some(("SetNextAttackTime", "777".to_string())),
                    AiWrite::IslandExpansionTimer(v) => Some(("SetIslandExpansionTimer", v.to_string())),
                    AiWrite::DmAttackFrequencyModifier(v) => Some(("SetDMAttackFrequencyModifier", v.to_string())),
                    AiWrite::DmInitialAttackModifier(v) => Some(("SetDMInitialAttackModifier", v.to_string())),
                });
            }
            let mut models = [model(1, 1.0), model(2, 2.0)];
            for model in &mut models {
                out.iter().for_each(|write| write.store(model));
            }
            let [one, two] = &mut models;
            let mut long = |field: LongField| {
                let value = *field(one);
                (value == *field(two)).then_some(Val::L(value.into()))
            };
            let mut got = std::collections::BTreeMap::new();
            for (name, field) in LONGS {
                got.extend(long(field).map(|v| (name.to_string(), v)));
            }
            for (counts, unit_type) in BUILDINGS {
                for ((name, field), copy) in counts.into_iter().zip(["max", "per"]) {
                    if let Some(v) = long(field) {
                        got.insert(name.to_string(), v);
                        got.insert(format!("{copy}[{unit_type}]"), v);
                    }
                }
            }
            for (name, field) in FLOATS {
                let bits = fbits(*field(one));
                got.extend((bits == fbits(*field(two))).then_some((name.to_string(), Val::F(bits))));
            }
            assert_eq!(deferred, want_deferred, "{line}");
            assert_eq!(got, want, "{line}");
            // the float calls' arguments are printed %.9g: compared as floats
            assert_eq!(got_calls.len(), want_calls.len(), "{line}");
            for ((gn, ga), (wn, wa)) in got_calls.iter().zip(&want_calls) {
                assert_eq!(gn, wn, "{line}");
                if gn.starts_with("SetDM") {
                    assert_eq!(fbits(float_of(ga)), fbits(float_of(wa)), "{line}");
                } else {
                    assert_eq!(ga, wa, "{line}");
                }
            }
            lines += 1;
        }
        assert_eq!(lines, 130 * 6 * 11);
    }

    /// A computer player after the effect.
    fn stored(behaviour: u32, i1: i32, i2: i32, f: f32) -> (EeCpFields, bool) {
        let (mut fields, mut writes) = (EeCpFields::default(), Vec::new());
        let kept = ai_variable(&effect(behaviour, i1, i2, f), &mut writes);
        writes.into_iter().for_each(|write| write.store(&mut fields));
        (fields, kept)
    }

    #[test]
    fn ranges_take_min_and_max_and_minutes_wrap() {
        let (f, kept) = stored(1, 9, 4, 0.0);
        assert_eq!((f.mInitialAttackDelayMax, f.mInitialAttackDelayMin, kept), (9, 4, false));
        let (f, _) = stored(4, 2, 100_000, 1.5);
        let got = [f.mAssistAlliesDelayEasy, f.mAssistAlliesDelayMedium, f.mAssistAlliesDelayHard];
        assert_eq!(got, [120_000, 100_000i32.wrapping_mul(60000), 90_000]);
    }

    #[test]
    fn building_counts_round_the_float_and_most_are_kept() {
        let (f, kept) = stored(30, 6, 0, 2.5);
        assert_eq!((f.mUnitsPerBarracks, f.mBarracksMax, kept), (6, 2, true));
        let most: [(u32, LongField, bool); 5] = [
            (42, |f| &mut f.mCyberLabMax, true),
            (117, |f| &mut f.mSpaceDockMax, true),
            (95, |f| &mut f.mTowerMax, false),
            (108, |f| &mut f.mTankFactoryMax, false),
            (109, |f| &mut f.mAntiAirMax, false),
        ];
        for (behaviour, field, kept) in most {
            let (mut f, was_kept) = stored(behaviour, 1, 0, 3.5);
            assert_eq!((*field(&mut f), was_kept), (4, kept));
        }
    }

    #[test]
    fn floats_percentages_squares_cuts_and_calls() {
        assert_eq!(stored(48, 0, 0, 3.0).0.mMaxAttackResponseRange, 9.0);
        let (f, _) = stored(49, 3, 25, 0.5);
        assert_eq!((f.mPriestChance, f.mPriestPopPercentage), (25.0f32 * 0.01, 0.5));
        assert_eq!(stored(11, 1, 2, -2.7).0.mAttackGroupModifierHard, -2);
        let mut out = Vec::new();
        ai_variable(&effect(6, 5, 3, 0.0), &mut out);
        assert!(matches!(out[..], [AiWrite::Long(_, 3), AiWrite::Long(_, 5), AiWrite::NextAttackNow]));
        out.clear();
        ai_variable(&effect(121, 7, 0, 0.0), &mut out);
        assert!(matches!(out[..], [AiWrite::IslandExpansionTimer(7)]));
        // the unhandled behaviours store nothing
        for b in [0, 3, 17, 24, 92, 93, 94, 101, 107, 124, 125, 200] {
            out.clear();
            assert!(!ai_variable(&effect(b, 1, 2, 3.0), &mut out));
            assert!(out.is_empty(), "{b}");
        }
    }

    #[test]
    fn a_next_attack_draw_always_finishes_the_current_player() {
        for behaviour in 0..256 {
            let (writes, deferred) = plan(behaviour);
            for (index, write) in writes.iter().enumerate() {
                if matches!(write, Store::NextAttackNow) {
                    assert_eq!(index + 1, writes.len());
                    assert!(!deferred);
                }
            }
        }
    }
}

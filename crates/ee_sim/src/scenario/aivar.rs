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
        1 => w![Long(|c| &mut c.initial_attack_delay_max, Max), Long(|c| &mut c.initial_attack_delay_min, Min)],
        2 => w![Long(|c| &mut c.attack_delay_modifier_easy, I1), Long(|c| &mut c.attack_delay_modifier_hard, I2)],
        4 => w![
            Long(|c| &mut c.assist_allies_delay_easy, I1Minutes),
            Long(|c| &mut c.assist_allies_delay_medium, I2Minutes),
            Long(|c| &mut c.assist_allies_delay_hard, FMinutes),
        ],
        6 => w![Long(|c| &mut c.attack_frequency_min, Min), Long(|c| &mut c.attack_frequency_max, Max), NextAttackNow,],
        7 => {
            w![Long(|c| &mut c.attack_frequency_modifier_easy, I1), Long(|c| &mut c.attack_frequency_modifier_hard, I2)]
        }
        8 => w![Long(|c| &mut c.num_land_explorers, I1)],
        9 => w![Long(|c| &mut c.num_sea_explorers, I1)],
        10 => w![Long(|c| &mut c.num_air_explorers, I1)],
        11 => w![
            Long(|c| &mut c.attack_group_modifier_easy, I1),
            Long(|c| &mut c.attack_group_modifier_medium, I2),
            Long(|c| &mut c.attack_group_modifier_hard, FCut),
        ],
        12 => w![Float(|c| &mut c.military_count_weight, I1Percent), Float(|c| &mut c.worker_count_weight, I2Percent)],
        13 => w![Long(|c| &mut c.attack_group_size_min, Min), Long(|c| &mut c.attack_group_size_max, Max)],
        14 => w![Long(|c| &mut c.drop_off_distance, I1)],
        15 => w![Long(|c| &mut c.research_frequency, I1)],
        46 => w![Long(|c| &mut c.num_improved_unit_types, I1)],
        47 => w![Long(|c| &mut c.num_improved_attributes, I1)],
        0x10 => w![Long(|c| &mut c.ld7c, Min), Long(|c| &mut c.ld78, Max)],
        18 => w![Long(|c| &mut c.initial_attack_delay_per_epoch, I1)],
        19 => w![Long(|c| &mut c.attack_delay_floor, Min), Long(|c| &mut c.attack_delay_ceiling, Max)],
        20 => w![Float(|c| &mut c.defensive_unit_cap, F)],
        21 => w![Long(|c| &mut c.attack_frequency_floor, Min), Long(|c| &mut c.attack_frequency_ceiling, Max)],
        22 => w![Float(|c| &mut c.attack_frequency_per_epoch, F)],
        23 => {
            w![
                Long(|c| &mut c.research_frequency_modifier_easy, I1),
                Long(|c| &mut c.research_frequency_modifier_hard, I2)
            ]
        }
        25 => w![Long(|c| &mut c.attack_enemy_chance, I1)],
        26 => w![Long(|c| &mut c.attack_to_claim_resource_chance, I1)],
        27 => w![Long(|c| &mut c.attack_for_revenge_chance, I1)],
        28 => w![Long(|c| &mut c.epoch_frequency_min, Min), Long(|c| &mut c.epoch_frequency_max, Max)],
        // the building counts
        30 => count!(units_per_barracks, barracks_max),
        31 => count!(units_per_archery_range, archery_range_max),
        32 => count!(units_per_stable, stable_max),
        33 => count!(units_per_dock, dock_max),
        34 => count!(units_per_siege_factory, siege_factory_max),
        35 => count!(units_per_naval_yard, naval_yard_max),
        36 => count!(units_per_airport, airport_max),
        37 => count!(units_per_cyber_factory, cyber_factory_max),
        38 => count!(units_per_university, university_max),
        39 => count!(units_per_temple, temple_max),
        40 => count!(units_per_hospital, hospital_max),
        41 => count!(units_per_granary, granary_max),
        42 => count!(units_per_cyber_lab, cyber_lab_max),
        117 => count!(units_per_space_dock, space_dock_max),
        43 => w![Float(|c| &mut c.military_pop_percentage, F)],
        45 => w![Float(|c| &mut c.specialized_unit_percentage, F)],
        // the triggers compare it with squared distances: squared as EECPBehaviorTable::Load squares the database's
        48 => w![Float(|c| &mut c.max_attack_response_range, FSquared)],
        49 => {
            w![
                Long(|c| &mut c.priest_max_per_group, I1),
                Float(|c| &mut c.priest_chance, I2Percent),
                Float(|c| &mut c.priest_pop_percentage, F),
            ]
        }
        50 => w![
            Long(|c| &mut c.prophet_max_per_group, I1),
            Float(|c| &mut c.prophet_chance, I2Percent),
            Float(|c| &mut c.prophet_pop_percentage, F),
        ],
        51 => w![
            Long(|c| &mut c.hero_max_per_group, I1),
            Float(|c| &mut c.hero_chance, I2Percent),
            Float(|c| &mut c.hero_pop_percentage, F)
        ],
        52 => w![
            Long(|c| &mut c.carrier_max_per_group, I1),
            Float(|c| &mut c.carrier_chance, I2Percent),
            Float(|c| &mut c.carrier_pop_percentage, F),
        ],
        53 => w![Float(|c| &mut c.rps_selection_non_islands, F)],
        55 => w![Long(|c| &mut c.enable_stock_civilization, I1)],
        56 => w![Long(|c| &mut c.enable_stock_resource, I1)],
        57 => w![Long(|c| &mut c.enable_stock_research, I1)],
        58 => w![Long(|c| &mut c.enable_stock_production, I1)],
        59 => w![Long(|c| &mut c.enable_stock_build, I1)],
        0x3c => w![Long(|c| &mut c.le80, I1)],
        61 => w![Long(|c| &mut c.enable_stock_defense, I1)],
        62 => w![Long(|c| &mut c.enable_stock_exploration, I1)],
        63 => w![Long(|c| &mut c.enable_stock_combat, I1)],
        64 => w![Long(|c| &mut c.manager_epoch_advance_wait, I1)],
        65 => w![Long(|c| &mut c.manager_attack_wait, I1)],
        66 => w![Long(|c| &mut c.max_enabled_managers, I1)],
        // a percentage, as Init (the user scales it by 0.01)
        67 => w![Float(|c| &mut c.unit_cost_medium, F)],
        68 => w![Float(|c| &mut c.enable_interval, F)],
        69 => w![Float(|c| &mut c.aid_threat_threshold, F)],
        70 => w![Float(|c| &mut c.guard_chokepoint_percentage, F)],
        71 => w![Float(|c| &mut c.guard_continent_percentage, F)],
        72 => w![Float(|c| &mut c.guard_high_ground_percentage, F)],
        73 => w![Float(|c| &mut c.guard_town_land_percentage, F)],
        0x4a => w![Float(|c| &mut c.fc44, F)],
        0x4b => w![Float(|c| &mut c.fc50, F)],
        0x4c => w![Float(|c| &mut c.fc58, F)],
        77 => w![Float(|c| &mut c.guard_chokepoint_air_percentage, F)],
        78 => w![Float(|c| &mut c.guard_town_percentage, F)],
        0x4f => w![Float(|c| &mut c.fc38, F)],
        0x50 => w![Float(|c| &mut c.fc40, F)],
        0x51 => w![Float(|c| &mut c.fc4c, F)],
        82 => w![Float(|c| &mut c.guard_waterway_percentage, F)],
        0x53 => w![Float(|c| &mut c.fc3c, F)],
        0x54 => w![Float(|c| &mut c.fc48, F)],
        0x55 => w![Float(|c| &mut c.fc54, F)],
        86 => w![Long(|c| &mut c.num_choke_points_to_guard, I1)],
        87 => w![Long(|c| &mut c.defense_group_size_min, Min), Long(|c| &mut c.defense_group_size_max, Max)],
        88 => w![
            Long(|c| &mut c.defensive_unit_update_easy, I1),
            Long(|c| &mut c.defensive_unit_update_medium, I2),
            Long(|c| &mut c.defensive_unit_update_hard, FCut),
        ],
        89 => w![Long(|c| &mut c.replenish_delay_min, Min), Long(|c| &mut c.replenish_delay_max, Max)],
        90 => w![Float(|c| &mut c.town_guard_percentage, F)],
        91 => w![Float(|c| &mut c.computer_aggression, F)],
        95 => count!(units_per_tower, tower_max),
        96 => w![Long(|c| &mut c.unit_cost_reduction_easy, I1), Long(|c| &mut c.unit_cost_reduction_hard, I2)],
        29 => {
            w![Long(|c| &mut c.epoch_frequency_modifier_easy, I1), Long(|c| &mut c.epoch_frequency_modifier_hard, I2)]
        }
        97 => w![
            Long(|c| &mut c.expansion_timer_easy, I1),
            Long(|c| &mut c.expansion_timer_medium, I2),
            Long(|c| &mut c.expansion_timer_hard, FRound),
        ],
        98 => w![
            Long(|c| &mut c.pop_limit_adjustment_easy, I1),
            Long(|c| &mut c.pop_limit_adjustment_medium, I2),
            Long(|c| &mut c.pop_limit_adjustment_hard, FRound),
        ],
        99 => w![Long(|c| &mut c.town_center_upgrade_timer, I1)],
        100 => w![Long(|c| &mut c.capitol_upgrade_timer, I1)],
        102 => w![Long(|c| &mut c.epoch_catch_up_min, I1), Long(|c| &mut c.epoch_catch_up_max, I2)],
        103 => w![Long(|c| &mut c.min_military_buildings_easy, I1)],
        104 => w![Long(|c| &mut c.min_military_buildings_hard, I1)],
        105 => w![Float(|c| &mut c.dm_early_attack_scale, I1Percent)],
        106 => w![Long(|c| &mut c.min_military_buildings_medium, I1)],
        108 => count!(units_per_tank_factory, tank_factory_max),
        109 => count!(units_per_anti_air_building, anti_air_max),
        54 => w![Float(|c| &mut c.specialized_unit_chance, F)],
        110 => w![Float(|c| &mut c.rps_selection_islands, F)],
        111 => w![Float(|c| &mut c.naval_unit_weight, F)],
        112 => w![Float(|c| &mut c.air_unit_weight, F)],
        113 => w![Long(|c| &mut c.max_flame_throwers, I1)],
        114 => w![
            Long(|c| &mut c.town_guard_update_easy, I1),
            Long(|c| &mut c.town_guard_update_medium, I2),
            Long(|c| &mut c.town_guard_update_hard, FCut),
        ],
        115 => w![
            Long(|c| &mut c.dm_town_guard_update_easy, I1),
            Long(|c| &mut c.dm_town_guard_update_medium, I2),
            Long(|c| &mut c.dm_town_guard_update_hard, FCut),
        ],
        116 => w![
            Long(|c| &mut c.dm_defensive_unit_update_easy, I1),
            Long(|c| &mut c.dm_defensive_unit_update_medium, I2),
            Long(|c| &mut c.dm_defensive_unit_update_hard, FCut),
        ],
        118 => w![Long(|c| &mut c.ship_maintenance_timer, I1)],
        5 => w![
            Long(|c| &mut c.ships_to_maintain_easy, I1),
            Long(|c| &mut c.ships_to_maintain_medium, I2),
            Long(|c| &mut c.ships_to_maintain_hard, FCut),
        ],
        44 => w![
            Long(|c| &mut c.ships_to_maintain_dm_easy, I1),
            Long(|c| &mut c.ships_to_maintain_dm_medium, I2),
            Long(|c| &mut c.ships_to_maintain_dm_hard, FCut),
        ],
        119 => w![Float(|c| &mut c.siege_weapon_percentage, F)],
        120 => w![Long(|c| &mut c.bonzai_attack_level, I1)],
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
    let (i1, i2, fl) = (e.int_value1, e.int_value2, e.float_value);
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
        Real::F => e.float_value,
        Real::FSquared => e.float_value * e.float_value,
        Real::I1Percent => e.int_value1 as f32 * 0.01,
        Real::I2Percent => e.int_value2 as f32 * 0.01,
    }
}

#[cfg(not(test))]
pub(super) fn supported_variable(
    e: &EeScenarioEffectFields,
    options: Option<&crate::app::options_fields::EeAppOptionsFields>,
) -> bool {
    let (writes, _) = plan(e.ai_attribute as i32);
    !writes.is_empty()
        && writes.iter().all(|write| {
            !matches!(write, Store::NextAttackNow)
                || options.is_some_and(|o| {
                    o.epoch_end
                        .checked_sub(o.epoch_start)
                        .and_then(|span| span.checked_add(1))
                        .is_some_and(|span| span > 0)
                })
        })
}

/// `EESMEffect::SetAIVariable`'s stores for the effect's behaviour (`ai_attribute`) into `out`, in order; returns
/// whether the effect is kept for a saved game (`AddV134Effect` once per computer player it applies to).
pub fn ai_variable(e: &EeScenarioEffectFields, out: &mut Vec<AiWrite>) -> bool {
    let (writes, deferred) = plan(e.ai_attribute as i32);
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
        e.ai_attribute = attribute as _;
        e.int_value1 = i1;
        e.int_value2 = i2;
        e.float_value = f;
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
            "mInitialAttackDelayMax" initial_attack_delay_max "mInitialAttackDelayMin" initial_attack_delay_min
            "mAttackDelayModifierEasy" attack_delay_modifier_easy "mAttackDelayModifierHard" attack_delay_modifier_hard
            "mAssistAlliesDelayEasy" assist_allies_delay_easy "mAssistAlliesDelayMedium" assist_allies_delay_medium
            "mAssistAlliesDelayHard" assist_allies_delay_hard "mAttackFrequencyMin" attack_frequency_min
            "mAttackFrequencyMax" attack_frequency_max "mAttackFrequencyModifierEasy" attack_frequency_modifier_easy
            "mAttackFrequencyModifierHard" attack_frequency_modifier_hard "mNumLandExplorers" num_land_explorers
            "mNumSeaExplorers" num_sea_explorers "mNumAirExplorers" num_air_explorers
            "mAttackGroupModifierEasy" attack_group_modifier_easy
            "mAttackGroupModifierMedium" attack_group_modifier_medium
            "mAttackGroupModifierHard" attack_group_modifier_hard "mAttackGroupSizeMin" attack_group_size_min
            "mAttackGroupSizeMax" attack_group_size_max "mDropOffDistance" drop_off_distance
            "mResearchFrequency" research_frequency "mNumImprovedUnitTypes" num_improved_unit_types
            "mNumImprovedAttributes" num_improved_attributes "mLD7C" ld7c "mLD78" ld78
            "mInitialAttackDelayPerEpoch" initial_attack_delay_per_epoch "mAttackDelayFloor" attack_delay_floor
            "mAttackDelayCeiling" attack_delay_ceiling "mAttackFrequencyFloor" attack_frequency_floor
            "mAttackFrequencyCeiling" attack_frequency_ceiling
            "mResearchFrequencyModifierEasy" research_frequency_modifier_easy
            "mResearchFrequencyModifierHard" research_frequency_modifier_hard "mAttackEnemyChance" attack_enemy_chance
            "mAttackToClaimResourceChance" attack_to_claim_resource_chance
            "mAttackForRevengeChance" attack_for_revenge_chance "mEpochFrequencyMin" epoch_frequency_min
            "mEpochFrequencyMax" epoch_frequency_max "mPriestMaxPerGroup" priest_max_per_group
            "mProphetMaxPerGroup" prophet_max_per_group "mHeroMaxPerGroup" hero_max_per_group
            "mCarrierMaxPerGroup" carrier_max_per_group "mEnableStockCivilization" enable_stock_civilization
            "mEnableStockResource" enable_stock_resource "mEnableStockResearch" enable_stock_research
            "mEnableStockProduction" enable_stock_production "mEnableStockBuild" enable_stock_build "mLE80" le80
            "mEnableStockDefense" enable_stock_defense "mEnableStockExploration" enable_stock_exploration
            "mEnableStockCombat" enable_stock_combat "mManagerEpochAdvanceWait" manager_epoch_advance_wait
            "mManagerAttackWait" manager_attack_wait "mMaxEnabledManagers" max_enabled_managers
            "mNumChokePointsToGuard" num_choke_points_to_guard "mDefenseGroupSizeMin" defense_group_size_min
            "mDefenseGroupSizeMax" defense_group_size_max "mDefensiveUnitUpdateEasy" defensive_unit_update_easy
            "mDefensiveUnitUpdateMedium" defensive_unit_update_medium
            "mDefensiveUnitUpdateHard" defensive_unit_update_hard "mReplenishDelayMin" replenish_delay_min
            "mReplenishDelayMax" replenish_delay_max "mUnitCostReductionEasy" unit_cost_reduction_easy
            "mUnitCostReductionHard" unit_cost_reduction_hard "mEpochFrequencyModifierEasy" epoch_frequency_modifier_easy
            "mEpochFrequencyModifierHard" epoch_frequency_modifier_hard "mExpansionTimerEasy" expansion_timer_easy
            "mExpansionTimerMedium" expansion_timer_medium "mExpansionTimerHard" expansion_timer_hard
            "mPopLimitAdjustmentEasy" pop_limit_adjustment_easy "mPopLimitAdjustmentMedium" pop_limit_adjustment_medium
            "mPopLimitAdjustmentHard" pop_limit_adjustment_hard "mTownCenterUpgradeTimer" town_center_upgrade_timer
            "mCapitolUpgradeTimer" capitol_upgrade_timer "mEpochCatchUpMin" epoch_catch_up_min
            "mEpochCatchUpMax" epoch_catch_up_max "mMinMilitaryBuildingsEasy" min_military_buildings_easy
            "mMinMilitaryBuildingsHard" min_military_buildings_hard
            "mMinMilitaryBuildingsMedium" min_military_buildings_medium "mMaxFlameThrowers" max_flame_throwers
            "mTownGuardUpdateEasy" town_guard_update_easy "mTownGuardUpdateMedium" town_guard_update_medium
            "mTownGuardUpdateHard" town_guard_update_hard "mDMTownGuardUpdateEasy" dm_town_guard_update_easy
            "mDMTownGuardUpdateMedium" dm_town_guard_update_medium "mDMTownGuardUpdateHard" dm_town_guard_update_hard
            "mDMDefensiveUnitUpdateEasy" dm_defensive_unit_update_easy
            "mDMDefensiveUnitUpdateMedium" dm_defensive_unit_update_medium
            "mDMDefensiveUnitUpdateHard" dm_defensive_unit_update_hard "mShipMaintenanceTimer" ship_maintenance_timer
            "mShipsToMaintainEasy" ships_to_maintain_easy "mShipsToMaintainMedium" ships_to_maintain_medium
            "mShipsToMaintainHard" ships_to_maintain_hard "mShipsToMaintainDMEasy" ships_to_maintain_dm_easy
            "mShipsToMaintainDMMedium" ships_to_maintain_dm_medium "mShipsToMaintainDMHard" ships_to_maintain_dm_hard
            "mBonzaiAttackLevel" bonzai_attack_level
    };
    const FLOATS: [(&str, FloatField); 43] = named! { FloatField:
            "mDefensiveUnitCap" defensive_unit_cap "mAttackFrequencyPerEpoch" attack_frequency_per_epoch
            "mMilitaryCountWeight" military_count_weight "mWorkerCountWeight" worker_count_weight
            "mMilitaryPopPercentage" military_pop_percentage "mSpecializedUnitPercentage" specialized_unit_percentage
            "mMaxAttackResponseRange" max_attack_response_range "mPriestChance" priest_chance
            "mPriestPopPercentage" priest_pop_percentage "mProphetChance" prophet_chance
            "mProphetPopPercentage" prophet_pop_percentage "mHeroChance" hero_chance
            "mHeroPopPercentage" hero_pop_percentage "mCarrierChance" carrier_chance
            "mCarrierPopPercentage" carrier_pop_percentage "mRPSSelectionNonIslands" rps_selection_non_islands
            "mUnitCostMedium" unit_cost_medium "mEnableInterval" enable_interval
            "mAidThreatThreshold" aid_threat_threshold "mGuardChokepointPercentage" guard_chokepoint_percentage
            "mGuardContinentPercentage" guard_continent_percentage
            "mGuardHighGroundPercentage" guard_high_ground_percentage
            "mGuardTownLandPercentage" guard_town_land_percentage "mFC44" fc44 "mFC50" fc50 "mFC58" fc58
            "mGuardChokepointAirPercentage" guard_chokepoint_air_percentage "mGuardTownPercentage" guard_town_percentage
            "mFC38" fc38 "mFC40" fc40 "mFC4C" fc4c "mGuardWaterwayPercentage" guard_waterway_percentage
            "mFC3C" fc3c "mFC48" fc48 "mFC54" fc54 "mTownGuardPercentage" town_guard_percentage
            "mComputerAggression" computer_aggression "mDMEarlyAttackScale" dm_early_attack_scale
            "mSpecializedUnitChance" specialized_unit_chance "mRPSSelectionIslands" rps_selection_islands
            "mNavalUnitWeight" naval_unit_weight "mAirUnitWeight" air_unit_weight
            "mSiegeWeaponPercentage" siege_weapon_percentage
    };
    /// The buildings' `m<Building>Max` and `mUnitsPer<Building>`, and the unit type of the golden's second copy.
    const BUILDINGS: [([(&str, LongField); 2], u32); 17] = [
        (named! { LongField: "mBarracksMax" barracks_max "mUnitsPerBarracks" units_per_barracks }, 0x22),
        (
            named! { LongField: "mArcheryRangeMax" archery_range_max "mUnitsPerArcheryRange" units_per_archery_range },
            0x36,
        ),
        (named! { LongField: "mStableMax" stable_max "mUnitsPerStable" units_per_stable }, 0x40),
        (named! { LongField: "mDockMax" dock_max "mUnitsPerDock" units_per_dock }, 0x24),
        (
            named! { LongField: "mSiegeFactoryMax" siege_factory_max "mUnitsPerSiegeFactory" units_per_siege_factory },
            0x3f,
        ),
        (named! { LongField: "mNavalYardMax" naval_yard_max "mUnitsPerNavalYard" units_per_naval_yard }, 0x41),
        (named! { LongField: "mAirportMax" airport_max "mUnitsPerAirport" units_per_airport }, 0x42),
        (
            named! { LongField: "mCyberFactoryMax" cyber_factory_max "mUnitsPerCyberFactory" units_per_cyber_factory },
            0x45,
        ),
        (named! { LongField: "mUniversityMax" university_max "mUnitsPerUniversity" units_per_university }, 0x3c),
        (named! { LongField: "mTempleMax" temple_max "mUnitsPerTemple" units_per_temple }, 0x27),
        (named! { LongField: "mHospitalMax" hospital_max "mUnitsPerHospital" units_per_hospital }, 0x3e),
        (named! { LongField: "mGranaryMax" granary_max "mUnitsPerGranary" units_per_granary }, 0x2a),
        (named! { LongField: "mCyberLabMax" cyber_lab_max "mUnitsPerCyberLab" units_per_cyber_lab }, 0x24a),
        (named! { LongField: "mSpaceDockMax" space_dock_max "mUnitsPerSpaceDock" units_per_space_dock }, 0x2d8),
        (named! { LongField: "mTowerMax" tower_max "mUnitsPerTower" units_per_tower }, 0x2f),
        (named! { LongField: "mTankFactoryMax" tank_factory_max "mUnitsPerTankFactory" units_per_tank_factory }, 0x44),
        (named! { LongField: "mAntiAirMax" anti_air_max "mUnitsPerAntiAirBuilding" units_per_anti_air_building }, 0x91),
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
        let mut model = EeCpFields { difficulty: 99, ..Default::default() };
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
        assert_eq!((f.initial_attack_delay_max, f.initial_attack_delay_min, kept), (9, 4, false));
        let (f, _) = stored(4, 2, 100_000, 1.5);
        let got = [f.assist_allies_delay_easy, f.assist_allies_delay_medium, f.assist_allies_delay_hard];
        assert_eq!(got, [120_000, 100_000i32.wrapping_mul(60000), 90_000]);
    }

    #[test]
    fn building_counts_round_the_float_and_most_are_kept() {
        let (f, kept) = stored(30, 6, 0, 2.5);
        assert_eq!((f.units_per_barracks, f.barracks_max, kept), (6, 2, true));
        let most: [(u32, LongField, bool); 5] = [
            (42, |f| &mut f.cyber_lab_max, true),
            (117, |f| &mut f.space_dock_max, true),
            (95, |f| &mut f.tower_max, false),
            (108, |f| &mut f.tank_factory_max, false),
            (109, |f| &mut f.anti_air_max, false),
        ];
        for (behaviour, field, kept) in most {
            let (mut f, was_kept) = stored(behaviour, 1, 0, 3.5);
            assert_eq!((*field(&mut f), was_kept), (4, kept));
        }
    }

    #[test]
    fn floats_percentages_squares_cuts_and_calls() {
        assert_eq!(stored(48, 0, 0, 3.0).0.max_attack_response_range, 9.0);
        let (f, _) = stored(49, 3, 25, 0.5);
        assert_eq!((f.priest_chance, f.priest_pop_percentage), (25.0f32 * 0.01, 0.5));
        assert_eq!(stored(11, 1, 2, -2.7).0.attack_group_modifier_hard, -2);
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

//! The civilization builder's simulation in Rust (the civilization builder lane, round 2): an upgrade applied to a
//! player (`EECivilizationManager::ApplyUpgrade`, 0x281e4d, with its `EECBProcessUpgrade` over the category's unit
//! set, 0x2823e2/0x282409), one level on a class's upgrade (`ApplyUpgradeLevel`, 0x281ed3: civbuilder.yaml's applies,
//! `EECBUpgradeArmor` 0x28239e) and a civilization power granted (`EECivPowersManager::ApplyPower`, 0x2832a3:
//! civpowers.yaml's effects).
//!
//! The stats come in as a plain view ([`EeTechCivStats`]: the class upgrade's stats a level changes and the class's
//! base values), read by the host before each stat and written back one stat at a time (the range through the
//! upgrade's `SetRange`, the speed through `SetMaxVelocity`, both ee_units'). The world (the unit set, the game
//! variant, the player's fields, the units' sight, the hit points' rescale, the power's research, media, sight pulse
//! and camouflage, the tech tree's nodes) is the host's too ([`CivHost`]; EECivilizationManager.cpp).
//!
//! Determinism (RUST_PLAN 2.1): the C++'s `f32` operations in its order (`(float)long * value`, then the add), its
//! truncating casts (`(long)` as [`to_long`]: the x86-64 conversion, the "indefinite" value out of range), wrapping
//! integer adds in the C++ `long`'s width.

use crate::tech::civ::{self, find_attribute, find_power_rule, EeTechCivUpgrade, LEVEL_BITS, LEVEL_MASK, POWER_FIRST};
use ee_data::generated::rules_gen::*;

/// A class upgrade's stats a level changes (`up_*`; the C++ `long`s as i64) and its class's base values (`class_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeTechCivStats {
    pub up_attack: f32,
    pub up_reload_time: i64,
    pub up_armor: [f32; 6],
    pub up_range: f32,
    pub up_line_of_sight: f32,
    pub up_max_velocity: f32,
    pub up_flight_time: i64,
    pub up_area_effect: f32,
    pub up_gather_times: [i64; 7],
    pub up_build_time_scale: f32,
    pub up_repair_rate: i64,
    pub up_area_effect_scale: f32,
    pub up_cost_scale: f32,
    pub class_attack: i64,
    pub class_reload_time: i64,
    pub class_armor: [i64; 6],
    pub class_range: f32,
    pub class_line_of_sight: f32,
    pub class_max_velocity: f32,
    pub class_flight_time: i64,
    pub class_area_effect: f32,
    pub class_gather_times: [i64; 7],
    pub class_repair_rate: i64,
    pub class_area_effect_scale: f32,
    /// the class's `mCategory` as the C++ `long`
    pub class_category: i64,
}

/// One updated attribute. A stale snapshot must never overwrite the other
/// fields, even if media or visibility callbacks have run since the read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UpgradeChange {
    Attack(f32),
    ReloadTime(i64),
    Armor([f32; 6]),
    Range(f32),
    LineOfSight(f32),
    Speed(f32),
    FlightTime(i64),
    AreaEffect(f32),
    GatherTimes([i64; 7]),
    BuildTime(f32),
    RepairRate(i64),
    AreaEffectScale(f32),
    Cost(f32),
}

pub trait CivHost {
    fn set_exists(&mut self, set: i64) -> bool;
    fn class_count(&mut self) -> i64;
    fn set_contains(&mut self, set: i64, unit: i64) -> bool;
    fn class_stats(&mut self, player: i32, unit: i64) -> Option<EeTechCivStats>;
    fn write_stat(&mut self, player: i32, unit: i64, stat: UpgradeChange);
    fn variant_factor(&mut self, unit: i64) -> f32;
    fn hit_points(&mut self, player: i32, unit: i64, value: f32);
    fn sight(&mut self, player: i32, unit: i64, enabled: bool);
    fn conversion(&mut self, player: i32) -> f32;
    fn set_conversion(&mut self, player: i32, value: f32);
    fn high_ground(&mut self, player: i32) -> f32;
    fn set_high_ground(&mut self, player: i32, value: f32);
    fn share_bonus(&mut self, player: i32) -> i32;
    fn set_share_bonus(&mut self, player: i32, value: i32);
    fn population_limit(&mut self, player: i32) -> i32;
    fn area_effects(&mut self, player: i32);
    fn research(&mut self, player: i32, tech: i64);
    fn researched(&mut self, player: i32, tech: i64) -> Option<bool>;
    fn research_node(&mut self, player: i32, tech: i64);
    fn load_sound(&mut self, player: i32, id: i64);
    fn load_effect(&mut self, player: i32, id: i64);
    fn pulse_sight(&mut self, player: i32, unit: i64, radius: f32);
    fn mining_limit(&mut self, player: i32, value: i32);
    fn camouflage(&mut self, player: i32);
    fn allow_tech(&mut self, player: i32, tech: i64, allow: bool);
}

/// `(long)value` as the x86-64 build compiles it: toward zero, the conversion's "indefinite" value (the type's
/// minimum) for NaN or out of range.
pub fn to_long(value: f32) -> i32 {
    if std::mem::size_of::<i32>() == 4 {
        crate::tech::ftol(value)
    } else if (-9.223_372e18..9.223_372e18).contains(&value) {
        value as i64 as i32
    } else {
        i32::MIN
    }
}

/// A C++ `long` held as i64, as the C++ reads it.
fn long(v: i64) -> i32 {
    v as i32
}

/// A float stat by a non-share mode: + the value, or x (1 + the value).
pub fn mode_f32(current: f32, mode: i32, value: f32) -> f32 {
    if mode == K_CIV_MODE_ADD {
        current + value
    } else {
        current * (1.0f32 + value)
    }
}

/// An integer stat by a non-share mode (rounded).
pub fn mode_long(current: i32, mode: i32, value: f32) -> i32 {
    if mode == K_CIV_MODE_ADD {
        return current.wrapping_add(to_long(value + if value < 0.0 { -0.5f32 } else { 0.5f32 }));
    }
    to_long(current as f32 * (1.0f32 + value) + 0.5f32)
}

/// A share of a class's integer base, rounded, at least 1 (`EECBUpgradeArmor`, the flight time and repair rate).
fn share_at_least_one(base: i64, value: f32) -> i32 {
    let add = to_long(long(base) as f32 * value + 0.5f32);
    if add < 1 {
        1
    } else {
        add
    }
}

/// A share of a class's float base, at least 1.
fn share_f32_at_least_one(base: f32, value: f32) -> f32 {
    let add = base * value;
    if add < 1.0f32 {
        1.0f32
    } else {
        add
    }
}

/// `EECivilizationManager::ApplyUpgrade`: the upgrade's level for the player on every unit class of its category's
/// unit set; false without a level value.
pub fn apply_upgrade<H: CivHost>(h: &mut H, upgrade: EeTechCivUpgrade, player: i32) -> bool {
    let index = upgrade & LEVEL_MASK;
    let Some(info) = civ::upgrade_info(upgrade >> LEVEL_BITS, index) else {
        return false;
    };
    let set = info.unit_set;
    let value = info.level.mValue;
    // EEUnitSetManager::ForEach: the set's EEUnitSet::ForEach when there is one (every unit type 1.. it holds)
    if h.set_exists(set as i64) {
        let count = h.class_count();
        for unit_type in 1..count {
            if h.set_contains(set as i64, unit_type) {
                process_upgrade(h, player, index, value, unit_type);
            }
        }
    }
    true
}

/// `EECBProcessUpgrade::Execute`: the level on the player's upgrade of one unit class (hit points scaled by the game
/// variant).
fn process_upgrade<H: CivHost>(h: &mut H, player: i32, index: u32, value: f32, unit_type: i64) {
    if h.class_stats(player, unit_type).is_none() {
        return;
    }
    let value = if index == 2 { (h.variant_factor(unit_type) + 1.0f32) * value } else { value };
    apply_upgrade_level(h, index, unit_type, value, player);
}

/// `ApplyUpgradeLevel`: what the level's attribute raises (civbuilder.yaml's applies) on the player's upgrade of a
/// unit class. An attribute that applies a power applies only its power; one that raises the line of sight takes
/// the class's units' sight off around it.
pub fn apply_upgrade_level<H: CivHost>(h: &mut H, index: u32, unit_type: i64, value: f32, player: i32) {
    let r = civ::rules();
    let Some(attribute) = find_attribute(&r, index as i32) else {
        return;
    };
    let mut sight = false;
    for apply in &attribute.applies {
        if apply.stat == K_CIV_STAT_POWER {
            apply_power(h, player, apply.power.wrapping_add(POWER_FIRST));
            return;
        }
        sight = sight || apply.stat == K_CIV_STAT_LINE_OF_SIGHT;
    }
    if sight {
        h.sight(player, unit_type, false);
    }
    for apply in &attribute.applies {
        let Some(stats) = h.class_stats(player, unit_type) else {
            break;
        };
        let category = stats.class_category;
        if (apply.only_category >= 0 && category != apply.only_category as i64)
            || (apply.except_category >= 0 && category == apply.except_category as i64)
        {
            continue;
        }
        apply_stat(h, apply, stats, unit_type, value, player);
    }
    if sight {
        h.sight(player, unit_type, true);
    }
}

/// One stat of an attribute: the share mode is the original's rule for that stat (the base value is the class's).
fn apply_stat<H: CivHost>(h: &mut H, apply: &CivApply, mut s: EeTechCivStats, unit_type: i64, value: f32, player: i32) {
    let mode = apply.mode;
    let share = mode == K_CIV_MODE_SHARE;
    let stat = match apply.stat {
        K_CIV_STAT_ATTACK => {
            if !share {
                s.up_attack = mode_f32(s.up_attack, mode, value);
            } else if long(s.class_attack) != 0 {
                s.up_attack += share_f32_at_least_one(long(s.class_attack) as f32, value);
            }
            UpgradeChange::Attack(s.up_attack)
        }
        K_CIV_STAT_HIT_POINTS => {
            h.hit_points(player, unit_type, value);
            return;
        }
        K_CIV_STAT_RELOAD_TIME => {
            let reload = long(s.up_reload_time);
            let reload = if !share {
                mode_long(reload, mode, value)
            } else {
                reload.wrapping_sub(to_long(long(s.class_reload_time) as f32 * value + 0.5f32))
            };
            s.up_reload_time = reload as i64;
            UpgradeChange::ReloadTime(s.up_reload_time)
        }
        K_CIV_STAT_ARMOR => {
            // EECBUpgradeArmor for the six kinds (whatever the mode)
            for k in 0..6 {
                s.up_armor[k] += share_at_least_one(s.class_armor[k], value) as f32;
            }
            UpgradeChange::Armor(s.up_armor)
        }
        K_CIV_STAT_RANGE => {
            s.up_range = if !share {
                mode_f32(s.up_range, mode, value)
            } else {
                s.up_range + share_f32_at_least_one(s.class_range, value)
            };
            UpgradeChange::Range(s.up_range)
        }
        K_CIV_STAT_LINE_OF_SIGHT => {
            if !share {
                s.up_line_of_sight = mode_f32(s.up_line_of_sight, mode, value);
            } else {
                s.up_line_of_sight += share_f32_at_least_one(s.class_line_of_sight, value);
            }
            UpgradeChange::LineOfSight(s.up_line_of_sight)
        }
        K_CIV_STAT_SPEED => {
            s.up_max_velocity = if !share {
                mode_f32(s.up_max_velocity, mode, value)
            } else {
                s.class_max_velocity * value + s.up_max_velocity
            };
            UpgradeChange::Speed(s.up_max_velocity)
        }
        K_CIV_STAT_FLIGHT_TIME => {
            let flight = long(s.up_flight_time);
            let flight = if !share {
                mode_long(flight, mode, value)
            } else {
                flight.wrapping_add(share_at_least_one(s.class_flight_time, value))
            };
            s.up_flight_time = flight as i64;
            UpgradeChange::FlightTime(s.up_flight_time)
        }
        K_CIV_STAT_AREA_EFFECT => {
            if !share {
                s.up_area_effect = mode_f32(s.up_area_effect, mode, value);
            } else {
                s.up_area_effect += s.class_area_effect * value;
            }
            UpgradeChange::AreaEffect(s.up_area_effect)
        }
        K_CIV_STAT_GATHER_TIME => {
            // a slot outside the seven: the original wrote past the array; nothing here
            let Some(slot) = usize::try_from(apply.slot).ok().filter(|&k| k < 7) else {
                return;
            };
            let gather = long(s.up_gather_times[slot]);
            let gather = if !share {
                mode_long(gather, mode, value)
            } else {
                gather.wrapping_sub(to_long(long(s.class_gather_times[slot]) as f32 * value + 0.5f32))
            };
            s.up_gather_times[slot] = gather as i64;
            UpgradeChange::GatherTimes(s.up_gather_times)
        }
        K_CIV_STAT_BUILD_TIME => {
            s.up_build_time_scale = if share {
                s.up_build_time_scale * (1.0f32 - value)
            } else {
                mode_f32(s.up_build_time_scale, mode, value)
            };
            UpgradeChange::BuildTime(s.up_build_time_scale)
        }
        K_CIV_STAT_CONVERSION => {
            let factor = h.conversion(player);
            let factor = if share { factor * value } else { mode_f32(factor, mode, value) };
            h.set_conversion(player, factor);
            return;
        }
        K_CIV_STAT_REPAIR_RATE => {
            let repair = long(s.up_repair_rate);
            let repair = if !share {
                mode_long(repair, mode, value)
            } else {
                repair.wrapping_add(share_at_least_one(s.class_repair_rate, value))
            };
            s.up_repair_rate = repair as i64;
            UpgradeChange::RepairRate(s.up_repair_rate)
        }
        K_CIV_STAT_AREA_EFFECT_SCALE => {
            if !share {
                s.up_area_effect_scale = mode_f32(s.up_area_effect_scale, mode, value);
            } else {
                s.up_area_effect_scale += share_f32_at_least_one(s.class_area_effect_scale, value);
            }
            h.write_stat(player, unit_type, UpgradeChange::AreaEffectScale(s.up_area_effect_scale));
            h.area_effects(player);
            return;
        }
        K_CIV_STAT_HIGH_GROUND => {
            let bonus = h.high_ground(player);
            let bonus = if share { bonus + value } else { mode_f32(bonus, mode, value) };
            h.set_high_ground(player, bonus);
            return;
        }
        K_CIV_STAT_POPULATION => {
            h.population_limit(player);
            if share {
                // `mShareBonus += (long)(GetPopulationLimit(0) * value + 0.5f)`: the right side first
                let add = to_long(h.population_limit(player) as f32 * value + 0.5f32);
                let bonus = h.share_bonus(player);
                h.set_share_bonus(player, bonus.wrapping_add(add));
            } else {
                let bonus = h.share_bonus(player);
                h.set_share_bonus(player, mode_long(bonus, mode, value));
            }
            h.population_limit(player);
            return;
        }
        K_CIV_STAT_COST => {
            s.up_cost_scale =
                if share { s.up_cost_scale * (1.0f32 - value) } else { mode_f32(s.up_cost_scale, mode, value) };
            UpgradeChange::Cost(s.up_cost_scale)
        }
        _ => return,
    };
    h.write_stat(player, unit_type, stat);
}

/// `EECivPowersManager::ApplyPower`: a bought power for a player: its technology researched, then civpowers.yaml's
/// effects (C++ primitives the data selects and parameterises).
pub fn apply_power<H: CivHost>(h: &mut H, player: i32, id: i32) {
    let Some(power) = civ::ee_tech_civ_power_record(id).filter(|p| p.mID > 0 && p.mID == id) else {
        return;
    };
    h.research(player, power.mTechnology as i64);
    let r = civ::rules();
    let Some(rule) = find_power_rule(&r, id.wrapping_sub(POWER_FIRST)) else {
        return;
    };
    for e in &rule.effects {
        match e.action {
            K_POWER_RESEARCH_IF_RESEARCHED => {
                if h.researched(player, e.if_tech as i64) == Some(true) {
                    h.research_node(player, e.tech as i64);
                }
            }
            K_POWER_LOAD_SOUND => {
                h.load_sound(player, e.sound as i64);
            }
            K_POWER_LOAD_EFFECT => {
                h.load_effect(player, e.effect as i64);
            }
            K_POWER_PULSE_SIGHT => {
                h.pulse_sight(player, e.unit_type as i64, power.mAmount);
            }
            K_POWER_SET_MINING_LIMIT => {
                h.mining_limit(player, power.mMiningLimit as i32);
            }
            K_POWER_ENABLE_CAMOUFLAGE => {
                h.camouflage(player);
            }
            K_POWER_DISALLOW_TECH => {
                h.allow_tech(player, e.tech as i64, false);
            }
            K_POWER_ALLOW_TECH => {
                h.allow_tech(player, e.tech as i64, true);
            }
            _ => {}
        }
    }
}

//! A unit class's improvement levels in Rust (RUST_PLAN R5b.4, the twentieth round): `EEUnitClassImprovement`'s
//! arithmetic (0x23a5bf..0x23b61a): whether an improvement applies, the class's base value and one level's step, the
//! integer and float step sums, a level change on the upgrade's stats, the reapplication of the levels, and the upgrade
//! button's gain. The levels (16 saved words and the points spent) are the caller's; the class's fields and the
//! upgrade's stats come and go as plain records ([`EeUnitsImproveClass`], [`EeUnitsImproveStats`]), made in Rust from
//! the class's and the upgrade's own records (round 28: [`improve_class`], [`improve_stats`]); a level change writes
//! back only the stat it moved (range with line of sight through [`set_range`], speed through
//! `stats::set_max_velocity`), as the C++'s switch did.
//!
//! Determinism (RUST_PLAN 2.1): the original's `f32` sums one step at a time, its truncating casts (`(long)` of the
//! step and of the gain's rounded values, in range), the step factor 0.1 when the table leaves it 0.

use crate::game_ids::ArmorKind;
use crate::game_ids::EEImprovementKind::{self, *};
#[cfg(test)]
use crate::ids::ClassId;
use crate::unit_ids::EEUnitCategory;
use crate::units::stats::EeUnitsUnitClassUpgradeFields;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;

/// The class's six improvement flags in improvement table order.
const ARMOR_IMPROVEMENTS: [ArmorKind; 6] =
    [ArmorKind::Arrow, ArmorKind::Gun, ArmorKind::Laser, ArmorKind::Missile, ArmorKind::Pierce, ArmorKind::Shock];

fn armor_place(improvement: EEImprovementKind) -> Option<usize> {
    ARMOR_IMPROVEMENTS.iter().position(|kind| kind.improvement() == improvement)
}

/// `kRoundUp` (0x449ad0): added before the gain's float values are truncated
const ROUND_UP: f32 = 0.5001;

/// A unit class's fields the improvements read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsImproveClass {
    pub area_effect: f32,
    pub attack: i32,
    pub armor: [i32; 6],
    pub flight_time: i32,
    pub power: i32,
    pub hit_points: i32,
    pub leadership: i32,
    pub range: f32,
    pub repair_rate: i32,
    pub max_velocity: f32,
    pub carry_amount: i32,
    pub transport_capacity: i32,
    /// the class's `upgrades_area_effect`, `upgrades_arrow_armor` .. `upgrades_shock_armor` (in [`ARMOR_IMPROVEMENTS`]'s order),
    /// `upgrades_repair`
    pub upgrades_area_effect: bool,
    pub upgrades_armor: [bool; 6],
    pub upgrades_repair: bool,
    /// the class has an improvement table (`improvements`), and its entries' step factors
    pub has_table: bool,
    pub step_factors: [f32; 16],
}

/// An upgrade's stats a level change moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsImproveStats {
    pub area_effect: f32,
    pub attack: f32,
    pub armor: [f32; 6],
    pub flight_time: i32,
    pub power: i32,
    pub max_hit_points: i32,
    pub leadership: f32,
    pub range: f32,
    pub line_of_sight: f32,
    pub repair_rate: i32,
    pub max_velocity: f32,
    pub carry_amount: i32,
    /// the upgrade's own class has a flight time (a flight-time-or-power change moves the flight time)
    pub upgrade_has_flight_time: bool,
}

/// `CanUpgrade`: an improvement applies (its upgrade flag, or a base stat above 0, range above 1).
pub fn can_upgrade(c: &EeUnitsImproveClass, improvement: EEImprovementKind) -> bool {
    if let Some(armor) = armor_place(improvement) {
        return c.upgrades_armor[armor];
    }
    match improvement {
        kImprovementAreaEffect => c.upgrades_area_effect,
        kImprovementAttack => c.attack > 0,
        kImprovementFlightTimeOrPower => c.flight_time > 0 || c.power > 0,
        kImprovementHitPoints => c.hit_points > 0,
        kImprovementLeadership => c.leadership > 0,
        kImprovementRange => c.range > 1.0,
        kImprovementRepair => c.upgrades_repair,
        kImprovementSpeed => c.max_velocity > 0.0,
        kImprovementTransport => c.transport_capacity > 0,
        _ => false,
    }
}

/// `GetBaseValue`: the class's base stat (flight time when it has one, else power).
pub fn base_value(c: &EeUnitsImproveClass, improvement: EEImprovementKind) -> f32 {
    if let Some(armor) = armor_place(improvement) {
        return c.armor[ARMOR_IMPROVEMENTS[armor].index()] as f32;
    }
    match improvement {
        kImprovementAreaEffect => c.area_effect,
        kImprovementAttack => c.attack as f32,
        kImprovementFlightTimeOrPower => (if c.flight_time > 0 { c.flight_time } else { c.power }) as f32,
        kImprovementHitPoints => c.hit_points as f32,
        kImprovementLeadership => c.leadership as f32,
        kImprovementRange => c.range,
        kImprovementRepair => c.repair_rate as f32,
        kImprovementSpeed => c.max_velocity,
        kImprovementTransport => c.carry_amount as f32,
        _ => 0.0,
    }
}

/// `GetCost`: one level's points (1 for the armours, else 2).
pub fn cost(improvement: EEImprovementKind) -> i32 {
    if armor_place(improvement).is_some() {
        1
    } else {
        2
    }
}

/// `GetStep`: the table's factor (0.1 when 0; 0 for repair) times the base value.
pub fn step(c: &EeUnitsImproveClass, improvement: EEImprovementKind) -> f32 {
    let mut factor = 0.0f32;
    if improvement != kImprovementRepair {
        factor = c.step_factors[improvement as usize];
        if factor == 0.0 {
            factor = 0.1;
        }
    }
    base_value(c, improvement) * factor
}

/// `AddIntSteps`: an integer stat moved `count` steps (the step truncated, at least `minimum`).
pub fn add_int_steps(
    c: &EeUnitsImproveClass,
    improvement: EEImprovementKind,
    value: i32,
    minimum: i32,
    count: i32,
    negative: bool,
) -> i32 {
    let mut s = step(c, improvement) as i32;
    if s < minimum {
        s = minimum;
    }
    s = s.wrapping_mul(if negative { -1 } else { 1 });
    if count > 0 {
        value.wrapping_add(s.wrapping_mul(count))
    } else {
        value
    }
}

/// `AddFloatSteps`: a float stat moved `count` steps, one addition at a time (the step at least `minimum`).
pub fn add_float_steps(
    c: &EeUnitsImproveClass,
    improvement: EEImprovementKind,
    value: f32,
    minimum: f32,
    count: i32,
    negative: bool,
) -> f32 {
    let mut s = step(c, improvement);
    if s < minimum {
        s = minimum;
    }
    s *= if !negative { 1.0 } else { -1.0 };
    let mut v = value;
    let mut i = count;
    while i > 0 {
        v += s;
        i -= 1;
    }
    v
}

/// The float improvements' stat, minimum step and display scale (area effect in tenths, speed in twentieths).
fn float_stat(s: &EeUnitsImproveStats, improvement: EEImprovementKind) -> Option<(f32, f32, f32)> {
    if let Some(armor) = armor_place(improvement) {
        return Some((s.armor[ARMOR_IMPROVEMENTS[armor].index()], 1.0, 1.0));
    }
    Some(match improvement {
        kImprovementAreaEffect => (s.area_effect, 0.1, 10.0),
        kImprovementAttack => (s.attack, 1.0, 1.0),
        kImprovementLeadership => (s.leadership, 1.0, 1.0),
        kImprovementRange => (s.range, 1.0, 1.0),
        kImprovementSpeed => (s.max_velocity, 0.05, 20.0),
        _ => return None,
    })
}

/// `ChangeLevel`: the level and the points spent moved by `delta`, the upgrade's stat as many steps (range also moves
/// line of sight; hit points at least 1); nothing without the class's table. True when the stats changed.
pub fn change_level(
    c: &EeUnitsImproveClass,
    s: &mut EeUnitsImproveStats,
    levels: &mut [i32; 16],
    total_cost: &mut i32,
    improvement: EEImprovementKind,
    delta: i32,
) -> bool {
    let points = cost(improvement);
    if !c.has_table {
        return false;
    }
    let k = improvement as usize;
    levels[k] = levels[k].wrapping_add(delta);
    *total_cost = total_cost.wrapping_add(points.wrapping_mul(delta));
    let negative = delta < 0;
    let count = delta.wrapping_abs();
    if let Some((value, minimum, _)) = float_stat(s, improvement) {
        let v = add_float_steps(c, improvement, value, minimum, count, negative);
        if let Some(armor) = armor_place(improvement) {
            s.armor[ARMOR_IMPROVEMENTS[armor].index()] = v;
            return true;
        }
        match improvement {
            kImprovementAreaEffect => s.area_effect = v,
            kImprovementAttack => s.attack = v,
            kImprovementLeadership => s.leadership = v,
            kImprovementRange => {
                s.range = v;
                s.line_of_sight = add_float_steps(c, improvement, s.line_of_sight, 1.0, count, negative);
            }
            _ => s.max_velocity = v,
        }
        return true;
    }
    match improvement {
        kImprovementFlightTimeOrPower => {
            if s.upgrade_has_flight_time {
                s.flight_time = add_int_steps(c, improvement, s.flight_time, 1, count, negative);
            } else {
                s.power = add_int_steps(c, improvement, s.power, 1, count, negative);
            }
        }
        kImprovementHitPoints => {
            s.max_hit_points = add_int_steps(c, improvement, s.max_hit_points, 1, count, negative).max(1)
        }
        kImprovementRepair => s.repair_rate = add_int_steps(c, improvement, s.repair_rate, 1, count, negative),
        kImprovementTransport => s.carry_amount = add_int_steps(c, improvement, s.carry_amount, 1, count, negative),
        _ => return false,
    }
    true
}

/// `GetGainText`'s number: the stat gain of the improvement's step to level `level + 1` (flight time in seconds,
/// area effect in tenths, speed in twentieths; 0 without the class's table).
pub fn gain(
    c: &EeUnitsImproveClass,
    s: &EeUnitsImproveStats,
    levels: &[i32; 16],
    level: i32,
    improvement: EEImprovementKind,
) -> i32 {
    let mut count = level.wrapping_sub(levels[improvement as usize]).wrapping_add(1);
    let negative = count < 0;
    if negative {
        count = count.wrapping_neg();
    }
    if !c.has_table {
        return 0;
    }
    if let Some((value, minimum, scale)) = float_stat(s, improvement) {
        let at = |n: i32| (add_float_steps(c, improvement, value, minimum, n, negative) * scale + ROUND_UP) as i32;
        return at(count).wrapping_sub(at(count - 1));
    }
    let int = |v: i32, n: i32| add_int_steps(c, improvement, v, 1, n, negative);
    match improvement {
        kImprovementFlightTimeOrPower => {
            if c.flight_time > 0 {
                int(s.flight_time, count) / 1000 + int(s.flight_time, count - 1) / -1000
            } else {
                int(s.power, count).wrapping_sub(int(s.power, count - 1))
            }
        }
        kImprovementHitPoints => int(s.max_hit_points, count).wrapping_sub(int(s.max_hit_points, count - 1)),
        kImprovementRepair => int(s.repair_rate, count).wrapping_sub(int(s.repair_rate, count - 1)),
        kImprovementTransport => int(s.carry_amount, count).wrapping_sub(int(s.carry_amount, count - 1)),
        _ => 0,
    }
}

// ---- the C++ seam

// ---- the records in place (round 28): the class's record and the upgrade's (stats.rs) read and written by the
// C++'s `ChangeLevel`, `GetGainText` and `CanUpgrade` through the calls below; `SetRange` with them

/// The class's fields the improvements read ([`EeUnitsImproveClass`], the C++'s old `ClassRecord`): its record and
/// its improvement table's step factors (None: no table).
pub fn improve_class(c: &EeUnitsUnitClassFields, step_factors: Option<&[f32; 16]>) -> EeUnitsImproveClass {
    EeUnitsImproveClass {
        area_effect: c.area_effect,
        attack: c.attack,
        armor: c.armor,
        flight_time: c.flight_time,
        power: c.power,
        hit_points: c.hit_points,
        leadership: c.leadership,
        range: c.range,
        repair_rate: c.repair_rate,
        max_velocity: c.max_velocity,
        carry_amount: c.carry_amount,
        transport_capacity: c.transport_capacity,
        upgrades_area_effect: c.upgrades_area_effect,
        upgrades_armor: ARMOR_IMPROVEMENTS.map(|kind| c.upgrades_armor(kind)),
        upgrades_repair: c.upgrades_repair,
        has_table: step_factors.is_some(),
        step_factors: step_factors.copied().unwrap_or_default(),
    }
}

/// The upgrade's stats a level change moves ([`EeUnitsImproveStats`], the C++'s old `StatsRecord`); `own` is the
/// upgrade's own class (`unit_class`).
pub fn improve_stats(u: &EeUnitsUnitClassUpgradeFields, own: &EeUnitsUnitClassFields) -> EeUnitsImproveStats {
    EeUnitsImproveStats {
        area_effect: u.area_effect,
        attack: u.attack,
        armor: u.armor,
        flight_time: u.flight_time,
        power: u.power,
        max_hit_points: u.max_hit_points,
        leadership: u.leadership,
        range: u.range,
        line_of_sight: u.line_of_sight,
        repair_rate: u.repair_rate,
        max_velocity: u.max_velocity,
        carry_amount: u.carry_amount,
        upgrade_has_flight_time: own.flight_time > 0,
    }
}

/// `EEUnitClassUpgrade::SetRange`: the range and the projectile's launch speed to reach it at 45 degrees (a bomb:
/// its top speed; a Roman Legionnaire aims for its heal range; no projectile: 0). `own` is the upgrade's class,
/// `projectile` its `projectile_class`.
pub fn set_range(
    u: &mut EeUnitsUnitClassUpgradeFields,
    own: &EeUnitsUnitClassFields,
    projectile: Option<&EeUnitsUnitClassFields>,
    value: f32,
) {
    // the original's 0.78539819f
    let cosine = ee_base::math::um::um_cos(std::f32::consts::FRAC_PI_4);
    u.range = value;
    u.launch_speed = match projectile {
        Some(p) if p.category == EEUnitCategory::kUnitCategoryBomb => p.max_velocity,
        Some(p) => {
            let reach = if own.has_role(ee_data::unit_roles::Role::ActsAtHealRange) { own.heal_range } else { value };
            (p.acceleration * reach / (cosine * cosine * 2.0f32)).sqrt()
        }
        None => 0.0,
    };
}

/// `ChangeLevel` over the records: the level and points spent moved, and the stat the change moved written back to
/// the upgrade (range through [`set_range`] with line of sight, speed through `set_max_velocity`), as the C++'s
/// switch did. `class` is the class the call names, `own` the upgrade's (`unit_class`), `projectile` its projectile.
#[allow(clippy::too_many_arguments)]
pub fn change_level_records(
    class: &EeUnitsUnitClassFields,
    step_factors: Option<&[f32; 16]>,
    u: &mut EeUnitsUnitClassUpgradeFields,
    own: &EeUnitsUnitClassFields,
    projectile: Option<&EeUnitsUnitClassFields>,
    levels: &mut [i32; 16],
    total_cost: &mut i32,
    improvement: EEImprovementKind,
    delta: i32,
) {
    let c = improve_class(class, step_factors);
    let mut s = improve_stats(u, own);
    if !change_level(&c, &mut s, levels, total_cost, improvement, delta) {
        return;
    }
    match improvement {
        kImprovementAreaEffect => u.area_effect = s.area_effect,
        kImprovementAttack => u.attack = s.attack,
        kImprovementArrowArmor
        | kImprovementGunArmor
        | kImprovementLaserArmor
        | kImprovementMissileArmor
        | kImprovementPierceArmor
        | kImprovementShockArmor => u.armor = s.armor,
        kImprovementFlightTimeOrPower => {
            if s.upgrade_has_flight_time {
                u.flight_time = s.flight_time;
            } else {
                u.power = s.power;
            }
        }
        kImprovementHitPoints => u.max_hit_points = s.max_hit_points,
        kImprovementLeadership => u.leadership = s.leadership,
        kImprovementRange => {
            set_range(u, own, projectile, s.range);
            u.line_of_sight = s.line_of_sight;
        }
        kImprovementRepair => u.repair_rate = s.repair_rate,
        kImprovementSpeed => crate::units::stats::set_max_velocity(u, own, s.max_velocity),
        kImprovementTransport => u.carry_amount = s.carry_amount,
    }
}

/// `CanUpgrade` over the class's record.
pub fn improve_can_upgrade_class(class: &EeUnitsUnitClassFields, improvement: EEImprovementKind) -> bool {
    can_upgrade(&improve_class(class, None), improvement)
}

/// `EEUnitClassImprovement::GetName(class, improvement, name)` (units round 22: was EEUnitClass.cpp's): the
/// improvement's NUL-terminated language string bytes (flight time or power by the class's flight time;
/// `None` if the resource string is missing).
pub fn class_improvement_name(class: &EeUnitsUnitClassFields, improvement: EEImprovementKind) -> Option<Vec<u8>> {
    use ee_base::string_ids::*;
    let id = match improvement {
        kImprovementAreaEffect => IDS_AREA_EFFECT,
        kImprovementAttack => IDS_IMPROVEMENT_ATTACK,
        kImprovementArrowArmor => IDS_ARROW,
        kImprovementGunArmor => IDS_GUN,
        kImprovementLaserArmor => IDS_LASER,
        kImprovementMissileArmor => IDS_MISSILE,
        kImprovementPierceArmor => IDS_PIERCE,
        kImprovementShockArmor => IDS_SHOCK,
        kImprovementFlightTimeOrPower if class.flight_time > 0 => IDS_IMPROVEMENT_FLIGHT_TIME,
        kImprovementFlightTimeOrPower => IDS_IMPROVEMENT_POWER,
        kImprovementHitPoints => IDS_IMPROVEMENT_HIT_POINTS,
        kImprovementLeadership => IDS_LEADERSHIP,
        kImprovementRange => IDS_IMPROVEMENT_RANGE,
        kImprovementRepair => IDS_IMPROVEMENT_REPAIR,
        kImprovementSpeed => IDS_IMPROVEMENT_SPEED,
        kImprovementTransport => IDS_TRANSPORT,
    };
    ee_base::util::strings::resource_string_for_get(id as u16)
}

/// `ChangeLevel` over the records ([`change_level_records`]); `table` the class's improvement table (`None`: none; its
/// factors' offsets are the 16 step factors).
#[allow(clippy::too_many_arguments)]
pub fn improve_change_level_records(
    class: &EeUnitsUnitClassFields,
    table: Option<&ee_data::tables::EeDataUpgradeFields>,
    upgrade: &mut EeUnitsUnitClassUpgradeFields,
    own: &EeUnitsUnitClassFields,
    projectile: Option<&EeUnitsUnitClassFields>,
    levels: &mut [i32; 16],
    total_cost: &mut i32,
    improvement: EEImprovementKind,
    delta: i32,
) {
    let factors = table.map(|t| t.factors.map(|f| f.offset));
    change_level_records(class, factors.as_ref(), upgrade, own, projectile, levels, total_cost, improvement, delta);
}

/// `GetGainText`'s number over the records (the class is the upgrade's own).
pub fn improve_gain_records(
    class: &EeUnitsUnitClassFields,
    table: Option<&ee_data::tables::EeDataUpgradeFields>,
    upgrade: &EeUnitsUnitClassUpgradeFields,
    levels: &[i32; 16],
    level: i32,
    improvement: EEImprovementKind,
) -> i32 {
    let factors = table.map(|t| t.factors.map(|f| f.offset));
    let c = improve_class(class, factors.as_ref());
    let s = improve_stats(upgrade, class);
    gain(&c, &s, levels, level, improvement)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class() -> EeUnitsImproveClass {
        let mut c = EeUnitsImproveClass {
            area_effect: 0.5,
            attack: 12,
            armor: [3, 4, 5, 6, 7, 8],
            hit_points: 100,
            leadership: 0,
            range: 6.0,
            repair_rate: 5,
            max_velocity: 1.25,
            carry_amount: 10,
            transport_capacity: 0,
            flight_time: 0,
            power: 40,
            has_table: true,
            ..Default::default()
        };
        c.step_factors[1] = 0.25;
        c.upgrades_armor[0] = true;
        c
    }

    #[test]
    fn each_armor_improvement_changes_only_its_own_slot() {
        let improvements = [
            kImprovementShockArmor,
            kImprovementArrowArmor,
            kImprovementPierceArmor,
            kImprovementGunArmor,
            kImprovementLaserArmor,
            kImprovementMissileArmor,
        ];
        for (slot, improvement) in improvements.into_iter().enumerate() {
            let kind = ArmorKind::from_id(slot as u32).unwrap();
            assert_eq!(kind.improvement(), improvement);
            let c = class();
            assert_eq!(base_value(&c, improvement), (slot + 3) as f32);
            let mut expected = [10., 11., 12., 13., 14., 15.];
            let mut stats = EeUnitsImproveStats { armor: expected, ..Default::default() };
            let mut levels = [0; 16];
            let mut total = 0;
            assert!(change_level(&c, &mut stats, &mut levels, &mut total, improvement, 1));
            expected[slot] += 1.;
            assert_eq!(stats.armor, expected);
            assert_eq!((levels[improvement as usize], total), (1, 1));
        }
        assert_eq!(ArmorKind::from_id(6), None);
    }

    #[test]
    fn applicability_base_values_costs_and_steps() {
        let c = class();
        assert!(
            can_upgrade(&c, kImprovementAttack)
                && can_upgrade(&c, kImprovementArrowArmor)
                && !can_upgrade(&c, kImprovementGunArmor)
        );
        assert!(
            can_upgrade(&c, kImprovementFlightTimeOrPower)
                && can_upgrade(&c, kImprovementRange)
                && !can_upgrade(&c, kImprovementLeadership)
        );
        // the armours: arrow 1, gun 3, laser 4, missile 5, pierce 2, shock 0
        assert_eq!(
            (
                base_value(&c, kImprovementArrowArmor),
                base_value(&c, kImprovementPierceArmor),
                base_value(&c, kImprovementShockArmor)
            ),
            (4.0, 5.0, 3.0)
        );
        assert_eq!(base_value(&c, kImprovementFlightTimeOrPower), 40.0);
        assert_eq!((cost(kImprovementArrowArmor), cost(kImprovementShockArmor), cost(kImprovementAttack)), (1, 1, 2));
        assert_eq!(step(&c, kImprovementAttack), 3.0);
        assert_eq!(step(&c, kImprovementHitPoints), 100.0 * 0.1);
        assert_eq!(step(&c, kImprovementRepair), 0.0);
    }

    #[test]
    fn level_changes_move_the_stats() {
        let c = class();
        let mut s = EeUnitsImproveStats {
            attack: 12.0,
            max_hit_points: 100,
            range: 6.0,
            line_of_sight: 8.0,
            repair_rate: 5,
            max_velocity: 1.25,
            power: 40,
            ..Default::default()
        };
        let mut levels = [1i32; 16];
        let mut total = 0;
        assert!(change_level(&c, &mut s, &mut levels, &mut total, kImprovementAttack, 2));
        assert_eq!((s.attack, levels[1], total), (18.0, 3, 4));
        // range: at least 1 a step, line of sight with it
        change_level(&c, &mut s, &mut levels, &mut total, kImprovementRange, 1);
        assert_eq!((s.range, s.line_of_sight), (7.0, 9.0));
        // repair's step is 0: at least 1
        change_level(&c, &mut s, &mut levels, &mut total, kImprovementRepair, 1);
        assert_eq!(s.repair_rate, 6);
        // hit points down stay at least 1
        change_level(&c, &mut s, &mut levels, &mut total, kImprovementHitPoints, -20);
        assert_eq!(s.max_hit_points, 1);
        change_level(&c, &mut s, &mut levels, &mut total, kImprovementFlightTimeOrPower, 1);
        assert_eq!(s.power, 44);
        // speed: 1.25 * 0.1 = 0.125 a step, one f32 addition at a time
        change_level(&c, &mut s, &mut levels, &mut total, kImprovementSpeed, 3);
        assert_eq!(s.max_velocity, 1.25f32 + 0.125 + 0.125 + 0.125);
        // no table: nothing moves
        let mut none = c;
        none.has_table = false;
        let before = s;
        assert!(!change_level(&none, &mut s, &mut levels, &mut total, kImprovementAttack, 1));
        assert_eq!(s, before);
    }

    #[test]
    fn the_gain_of_the_next_level() {
        let c = class();
        let s =
            EeUnitsImproveStats { attack: 12.0, area_effect: 0.5, max_velocity: 1.25, power: 40, ..Default::default() };
        let levels = [1i32; 16];
        assert_eq!(gain(&c, &s, &levels, 1, kImprovementAttack), 3);
        // area effect in tenths: a step of 0.1 at least (0.05 computed)
        assert_eq!(gain(&c, &s, &levels, 1, kImprovementAreaEffect), 1);
        // speed in twentieths: 0.125 a step: (1.25 + 0.125) * 20 = 27.5 -> 28, 1.25 * 20 = 25 -> 25
        assert_eq!(gain(&c, &s, &levels, 1, kImprovementSpeed), 3);
        assert_eq!(gain(&c, &s, &levels, 1, kImprovementFlightTimeOrPower), 4);
        let mut none = c;
        none.has_table = false;
        assert_eq!(gain(&none, &s, &levels, 1, kImprovementAttack), 0);
    }

    fn class_record() -> Box<EeUnitsUnitClassFields> {
        let mut c = Box::<EeUnitsUnitClassFields>::default();
        c.attack = 12;
        c.armor = [3, 4, 5, 6, 7, 8];
        c.hit_points = 100;
        c.range = 6.0;
        c.max_velocity = 2.0;
        c.acceleration = 4.0;
        c.angular_acceleration = 1.0;
        c.max_angular_velocity = 1.0;
        c.turret_max_angular_velocity = 1.0;
        c.upgrades_gun_armor = true;
        c
    }

    #[test]
    fn the_records_give_the_old_records() {
        let c = class_record();
        let r = improve_class(&c, None);
        assert_eq!((r.attack, r.hit_points, r.range, r.has_table), (12, 100, 6.0, false));
        assert_eq!(r.upgrades_armor, [false, true, false, false, false, false]);
        assert!(
            can_upgrade(&r, kImprovementGunArmor)
                && !can_upgrade(&r, kImprovementArrowArmor)
                && can_upgrade(&r, kImprovementRange)
        );
        let factors = [0.25f32; 16];
        assert!(improve_class(&c, Some(&factors)).has_table);
        let mut u = EeUnitsUnitClassUpgradeFields::default();
        crate::units::stats::init(&mut u, &c);
        let s = improve_stats(&u, &c);
        assert_eq!((s.attack, s.max_hit_points, s.upgrade_has_flight_time), (12.0, 100, false));
    }

    #[test]
    fn set_range_aims_the_projectile() {
        let own = class_record();
        let mut u = EeUnitsUnitClassUpgradeFields::default();
        set_range(&mut u, &own, None, 7.0);
        assert_eq!((u.range, u.launch_speed), (7.0, 0.0));
        let mut p = class_record();
        p.acceleration = 9.8;
        set_range(&mut u, &own, Some(&p), 7.0);
        let cosine = ee_base::math::um::um_cos(std::f32::consts::FRAC_PI_4);
        assert_eq!(u.launch_speed, (9.8f32 * 7.0 / (cosine * cosine * 2.0)).sqrt());
        // the legionnaire aims for its heal range; a bomb falls at its top speed
        let mut legion = class_record();
        legion.unit_type = ClassId::new(0x2dc);
        legion.heal_range = 3.0;
        set_range(&mut u, &legion, Some(&p), 7.0);
        assert_eq!((u.range, u.launch_speed), (7.0, (9.8f32 * 3.0 / (cosine * cosine * 2.0)).sqrt()));
        p.category = EEUnitCategory::kUnitCategoryBomb;
        set_range(&mut u, &own, Some(&p), 7.0);
        assert_eq!(u.launch_speed, 2.0);
    }

    #[test]
    fn change_level_writes_the_moved_stat_back() {
        let c = class_record();
        let factors = [0.5f32; 16];
        let mut u = EeUnitsUnitClassUpgradeFields::default();
        crate::units::stats::init(&mut u, &c);
        let mut levels = [1i32; 16];
        let mut total = 0;
        // no table: nothing moves, not even the level
        change_level_records(&c, None, &mut u, &c, None, &mut levels, &mut total, kImprovementHitPoints, 1);
        assert_eq!((levels[9], u.max_hit_points), (1, 100));
        change_level_records(&c, Some(&factors), &mut u, &c, None, &mut levels, &mut total, kImprovementHitPoints, 2);
        assert_eq!((levels[9], total, u.max_hit_points), (3, 4, 200));
        // speed through SetMaxVelocity: the acceleration scaled too
        change_level_records(&c, Some(&factors), &mut u, &c, None, &mut levels, &mut total, kImprovementSpeed, 1);
        assert_eq!((u.max_velocity, u.acceleration), (3.0, 4.0 * 1.5));
        // range through SetRange, with line of sight (Init's SetRange is the C++'s)
        set_range(&mut u, &c, None, c.range);
        let los = u.line_of_sight;
        change_level_records(&c, Some(&factors), &mut u, &c, None, &mut levels, &mut total, kImprovementRange, 1);
        assert_eq!((u.range, u.line_of_sight, u.launch_speed), (9.0, los + 3.0, 0.0));
        // an armour: the six written back, one moved
        change_level_records(&c, Some(&factors), &mut u, &c, None, &mut levels, &mut total, kImprovementGunArmor, 1);
        assert_eq!(u.armor[3], 6.0 + 3.0);
        assert_eq!(u.armor[0], 3.0);
    }
}

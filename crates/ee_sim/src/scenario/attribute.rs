//! `EESMObject::GetUnitAttribute`: a unit's value for an object's attribute filter (and a message's `/#OA` tag):
//! the current value, the bonus of its upgrade over the class, or the total, optionally as a percentage of a
//! capacity. The 474-line switch is a table here: each attribute names the unit's value, how it is computed and
//! which capacity its percentage takes; the unit's members come through one read
//! (`ScenarioRead::UnitField`, one typed field per member: `long`s and `bool`s as integers, `float`s as bits).
//! The arithmetic is the original's in `f32` (`theResult * 100.0f / theCapacity`, the C cast's truncation `ftol`).

use crate::scenario::aivar::lrintf;
use crate::scenario::ftol;
use crate::scenario::host::Host;
use crate::scenario::host::ScenarioRead;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum UnitField {
    HasComplex,
    HasStats,
    HasClass,
    HitPoints,
    ResourceType,
    ResourceAmount,
    FlightTime,
    Cargo,
    Garrison,
    Ammunition,
    Paused,
    ReloadTimer,
    Scale,
    Power,
    Rotting,
    Built,
    Variable(u32),
    StatsMaxHitPoints,
    StatsCarry,
    StatsFlightTime,
    StatsMaxCarry,
    StatsReload,
    StatsScale,
    StatsPower,
    StatsArmor(u32),
    StatsAttack,
    StatsWorkRate,
    StatsLeadership,
    StatsRepair,
    StatsHealing,
    StatsRange,
    StatsLineOfSight,
    StatsVelocity,
    StatsInitialized,
    StatsCameraFocus,

    Class(ClassField),
    /// Base value from the upgrade's class, which can differ from the current class.
    UpgradeClass(ClassField),
}
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum ClassField {
    Garrison,
    Ammunition,
    Rotting,
    Power,
    Armor(u32),
    Reload,
    Attack,
    WorkRate,
    FlightTime,
    Leadership,
    MaxCarry,
    Repair,
    HitPoints,
    Carry,
    Healing,
    Range,
    LineOfSight,
    Velocity,
    Transport,
    Weight,
    TileSize,
    Cruise,
    MinRange,
    Air,
    Land,
    Sea,
    Fortress,
}

/// `kResourceFood` .. `kResourceIron` for the attributes Stone, Gold, Wood, Food, Iron (2..6).
const RESOURCES: [i64; 5] = [4, 5, 3, 2, 6];

/// The unit's reads.
struct UnitFields<'a> {
    read: &'a mut dyn FnMut(UnitField) -> i64,
}

impl UnitFields<'_> {
    fn int(&mut self, field: UnitField) -> i64 {
        (self.read)(field)
    }
    /// A `long` (32 bits in the original).
    fn long(&mut self, field: UnitField) -> i32 {
        self.int(field) as i32
    }
    fn float(&mut self, field: UnitField) -> f32 {
        f32::from_bits(self.int(field) as u32)
    }
    fn has(&mut self, field: UnitField) -> bool {
        self.int(field) != 0
    }
}

/// `(long)(theResult * 100.0f / theCapacity)`.
fn percent_of(result: i32, capacity: f32) -> i32 {
    ftol(result as f32 * 100.0f32 / capacity)
}

/// The current values' percentage: of a capacity `cap` (as a float), 100 at or without it, the value itself at 0.
fn current_percent(result: i32, cap_float: f32, cap: i32) -> i32 {
    if cap_float > 0.0 {
        if result == 0 {
            return 0;
        }
        if result != cap {
            return percent_of(result, cap_float);
        }
    }
    100
}

/// The totals' percentage over the unit's class value `of` (> its threshold), 100 otherwise.
fn total_percent(result: i32, above: bool, of: f32) -> i32 {
    if above {
        percent_of(result, of)
    } else {
        100
    }
}

/// `EESMObject::GetUnitAttribute(attribute, percent, the host's unit, 0, 0)` for a unit that is not NULL.
pub fn unit_attribute(host: &mut dyn Host, attribute: u32, percent: bool) -> i32 {
    attribute_from(&mut |field| host.read(ScenarioRead::UnitField(field)), attribute, percent)
}

/// The host adapter and the borrowed World reader share the same field order and arithmetic.
pub(super) fn attribute_from(read: &mut dyn FnMut(UnitField) -> i64, attribute: u32, percent: bool) -> i32 {
    let mut u = UnitFields { read };
    let complex = u.has(UnitField::HasComplex);
    let stats = u.has(UnitField::HasStats);
    let class = u.has(UnitField::HasClass);
    // a current value with its capacity's percentage (`ok`: the capacity's owner is there)
    let current = |u: &mut UnitFields, result: i32, ok: bool, cap: UnitField| -> i32 {
        if percent && ok {
            let value = u.long(cap);
            current_percent(result, value as f32, value)
        } else {
            result
        }
    };
    // a total or bonus over an integer field of the unit's class
    let over_int = |u: &mut UnitFields, result: i32, field: UnitField| -> i32 {
        if percent {
            let of = u.long(field);
            total_percent(result, of > 0, of as f32)
        } else {
            result
        }
    };
    let over_float = |u: &mut UnitFields, result: i32, field: UnitField| -> i32 {
        if percent {
            let of = u.float(field);
            total_percent(result, of > 0.0, of)
        } else {
            result
        }
    };

    match attribute {
        0 => {
            let r = u.long(UnitField::HitPoints);
            current(&mut u, r, stats, UnitField::StatsMaxHitPoints)
        }
        1..=6 => {
            if attribute >= 2 && u.int(UnitField::ResourceType) as u32 as i64 != RESOURCES[attribute as usize - 2] {
                return 0;
            }
            let r = u.long(UnitField::ResourceAmount);
            current(&mut u, r, stats, UnitField::StatsCarry)
        }
        7..=10 | 12 | 14 | 15 if !complex => 0,
        7 => {
            let r = ftol(u.long(UnitField::FlightTime) as f32 / 1000.0);
            current(&mut u, r, stats, UnitField::StatsFlightTime)
        }
        8 => {
            let r = u.long(UnitField::Cargo);
            current(&mut u, r, stats, UnitField::StatsMaxCarry)
        }
        9 => {
            let r = u.long(UnitField::Garrison);
            current(&mut u, r, class, UnitField::Class(ClassField::Garrison))
        }
        10 => {
            let r = u.long(UnitField::Ammunition);
            if percent && class {
                // the capacity zero-extended before the conversion; the comparison as longs
                let cap = u.long(UnitField::Class(ClassField::Ammunition));
                current_percent(r, cap as u32 as f32, cap)
            } else {
                r
            }
        }
        11 | 16 => {
            if complex {
                u.long(if attribute == 11 { UnitField::Paused } else { UnitField::Built })
            } else {
                0
            }
        }
        12 => {
            let r = u.long(UnitField::ReloadTimer);
            current(&mut u, r, stats, UnitField::StatsReload)
        }
        13 => {
            if complex {
                let r = ftol(u.float(UnitField::Scale));
                if percent && stats {
                    let scale = u.float(UnitField::StatsScale);
                    if scale > 0.0 {
                        if r == 0 {
                            return 0;
                        }
                        if r != ftol(scale) {
                            return percent_of(r, scale);
                        }
                    }
                    return 100;
                }
                r
            } else if stats {
                lrintf(u.float(UnitField::StatsScale))
            } else {
                1
            }
        }
        14 => {
            let r = u.long(UnitField::Power);
            current(&mut u, r, stats, UnitField::StatsPower)
        }
        15 => {
            let r = u.long(UnitField::Rotting);
            current(&mut u, r, class, UnitField::Class(ClassField::Rotting))
        }
        17..=19 => {
            if complex {
                u.long(UnitField::Variable(attribute - 17))
            } else {
                0
            }
        }
        // the armors' bonus (a float less a long, cut) and total (the float cut)
        20..=25 | 42..=47 => {
            let i = if attribute >= 42 { attribute - 42 } else { attribute - 20 };
            let mut v = u.float(UnitField::StatsArmor(i));
            if attribute < 42 {
                v -= u.long(UnitField::UpgradeClass(ClassField::Armor(i))) as f32;
            }
            over_int(&mut u, ftol(v), UnitField::Class(ClassField::Armor(i)))
        }
        26 | 48 => {
            let mut r = u.long(UnitField::StatsReload);
            if attribute == 26 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(ClassField::Reload)));
            }
            over_int(&mut u, r, UnitField::Class(ClassField::Reload))
        }
        27 | 49 => {
            let mut v = u.float(UnitField::StatsAttack);
            if attribute == 27 {
                v -= u.long(UnitField::UpgradeClass(ClassField::Attack)) as f32;
            }
            over_int(&mut u, ftol(v), UnitField::Class(ClassField::Attack))
        }
        28 | 50 => {
            let mut r = u.long(UnitField::StatsWorkRate);
            if attribute == 28 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(ClassField::WorkRate)));
            }
            over_int(&mut u, r, UnitField::Class(ClassField::WorkRate))
        }
        29 | 51 => {
            let mut r = u.long(UnitField::StatsFlightTime);
            if attribute == 29 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(ClassField::FlightTime)));
            }
            let r = ftol(r as f32 / 1000.0);
            if percent {
                let of = u.long(UnitField::Class(ClassField::FlightTime));
                total_percent(r, of > 0, of as f32 / 1000.0)
            } else {
                r
            }
        }
        30 | 52 => {
            let mut v = u.float(UnitField::StatsLeadership);
            if attribute == 30 {
                v -= u.long(UnitField::UpgradeClass(ClassField::Leadership)) as f32;
            }
            over_int(&mut u, ftol(v), UnitField::Class(ClassField::Leadership))
        }
        31 | 53 => {
            let mut r = u.long(UnitField::StatsMaxCarry);
            if attribute == 31 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(ClassField::MaxCarry)));
            } else if r == 0 {
                let r = u.long(UnitField::Class(ClassField::Garrison));
                return if percent { 100 } else { r };
            }
            over_int(&mut u, r, UnitField::Class(ClassField::MaxCarry))
        }
        32 | 54 | 33 | 55 | 34 | 56 | 35 | 57 => {
            let (stat, of) = match attribute {
                32 | 54 => (UnitField::StatsRepair, ClassField::Repair),
                33 | 55 => (UnitField::StatsMaxHitPoints, ClassField::HitPoints),
                34 | 56 => (UnitField::StatsCarry, ClassField::Carry),
                _ => (UnitField::StatsHealing, ClassField::Healing),
            };
            let mut r = u.long(stat);
            if attribute < 42 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(of)));
            }
            over_int(&mut u, r, UnitField::Class(of))
        }
        36 | 58 | 37 | 59 => {
            let (stat, of) = if attribute == 36 || attribute == 58 {
                (UnitField::StatsRange, ClassField::Range)
            } else {
                (UnitField::StatsLineOfSight, ClassField::LineOfSight)
            };
            let mut v = u.float(stat);
            if attribute < 42 {
                v -= u.float(UnitField::UpgradeClass(of));
            }
            over_float(&mut u, ftol(v), UnitField::Class(of))
        }
        38 | 60 => {
            let mut v = u.float(UnitField::StatsVelocity);
            if attribute == 38 {
                v -= u.float(UnitField::UpgradeClass(ClassField::Velocity));
            }
            let r = ftol(v * 20.0);
            if percent {
                let of = u.float(UnitField::Class(ClassField::Velocity));
                total_percent(r, of > 0.0001, of * 20.0)
            } else {
                r
            }
        }
        39 | 61 => {
            let mut r = u.long(UnitField::StatsPower);
            if attribute == 39 {
                r = r.wrapping_sub(u.long(UnitField::UpgradeClass(ClassField::Power)));
            }
            if percent {
                let of = u.long(UnitField::Class(ClassField::Power));
                // Power+ compares the long, Total Power its float
                total_percent(r, if attribute == 39 { of > 0 } else { of as f32 > 0.0 }, of as f32)
            } else {
                r
            }
        }
        40 => u.long(UnitField::StatsInitialized),
        41 => ftol(u.float(UnitField::StatsCameraFocus) * 100.0),
        64..=72 => {
            let r = match attribute {
                64 => u.long(UnitField::Class(ClassField::Transport)),
                65 => u.long(UnitField::Class(ClassField::Weight)),
                66 => u.long(UnitField::Class(ClassField::TileSize)),
                67 => ftol(u.float(UnitField::Class(ClassField::Cruise))),
                68 => ftol(u.float(UnitField::Class(ClassField::MinRange))),
                _ => u.has(UnitField::Class(match attribute {
                    69 => ClassField::Air,
                    70 => ClassField::Land,
                    71 => ClassField::Sea,
                    _ => ClassField::Fortress,
                })) as i32,
            };
            if percent {
                100
            } else {
                r
            }
        }
        73 | 74 if percent => 100,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A unit as its fields (missing ones read 0).
    struct Mock(BTreeMap<UnitField, i64>);

    impl Host for Mock {
        fn read(&mut self, op: ScenarioRead) -> i64 {
            let ScenarioRead::UnitField(a) = op else { panic!("unexpected query {op:?}") };
            *self.0.get(&a).unwrap_or(&0)
        }
    }

    fn f(v: f32) -> i64 {
        v.to_bits() as i64
    }

    fn unit(extra: &[(UnitField, i64)]) -> Mock {
        let mut m = BTreeMap::new();
        for &(k, v) in
            [(UnitField::HasComplex, 1), (UnitField::HasStats, 1), (UnitField::HasClass, 1)].iter().chain(extra)
        {
            m.insert(k, v);
        }
        Mock(m)
    }

    #[test]
    fn hit_points_and_their_percentage() {
        let mut m = unit(&[(UnitField::HitPoints, 30), (UnitField::StatsMaxHitPoints, 90)]);
        assert_eq!(unit_attribute(&mut m, 0, false), 30);
        assert_eq!(unit_attribute(&mut m, 0, true), 33);
        m.0.insert(UnitField::HitPoints, 90);
        assert_eq!(unit_attribute(&mut m, 0, true), 100);
        m.0.insert(UnitField::HitPoints, 0);
        assert_eq!(unit_attribute(&mut m, 0, true), 0);
        // no capacity: 100 even at 0
        m.0.insert(UnitField::StatsMaxHitPoints, 0);
        assert_eq!(unit_attribute(&mut m, 0, true), 100);
    }

    #[test]
    fn resources_by_type() {
        let mut m = unit(&[(UnitField::ResourceType, 5), (UnitField::ResourceAmount, 40)]);
        assert_eq!(unit_attribute(&mut m, 1, false), 40);
        assert_eq!(unit_attribute(&mut m, 3, false), 40); // gold
        assert_eq!(unit_attribute(&mut m, 2, false), 0); // stone
    }

    #[test]
    fn complex_values_need_a_complex_unit() {
        let mut m = unit(&[(UnitField::FlightTime, 2500), (UnitField::Built, 1)]);
        assert_eq!(unit_attribute(&mut m, 7, false), 2);
        assert_eq!(unit_attribute(&mut m, 16, false), 1);
        m.0.insert(UnitField::HasComplex, 0);
        assert_eq!(unit_attribute(&mut m, 7, false), 0);
        assert_eq!(unit_attribute(&mut m, 16, false), 0);
        // the scale without a complex unit: the upgrade's, rounded; 1 without an upgrade
        m.0.insert(UnitField::StatsScale, f(2.5));
        assert_eq!(unit_attribute(&mut m, 13, false), 2);
        m.0.insert(UnitField::HasStats, 0);
        assert_eq!(unit_attribute(&mut m, 13, false), 1);
    }

    #[test]
    fn armor_bonus_and_total() {
        let mut m = unit(&[
            (UnitField::StatsArmor(1), f(7.9)),
            (UnitField::UpgradeClass(ClassField::Armor(1)), 3),
            (UnitField::Class(ClassField::Armor(1)), 4),
        ]);
        assert_eq!(unit_attribute(&mut m, 21, false), 4); // 7.9 - 3 cut
        assert_eq!(unit_attribute(&mut m, 43, false), 7);
        assert_eq!(unit_attribute(&mut m, 43, true), 175); // 7 * 100 / 4
        m.0.insert(UnitField::Class(ClassField::Armor(1)), 0);
        assert_eq!(unit_attribute(&mut m, 43, true), 100);
    }

    #[test]
    fn velocity_flight_and_carry() {
        let mut m = unit(&[
            (UnitField::StatsVelocity, f(1.5)),
            (UnitField::Class(ClassField::Velocity), f(1.0)),
            (UnitField::StatsFlightTime, 30000),
            (UnitField::Class(ClassField::FlightTime), 20000),
            (UnitField::Class(ClassField::Garrison), 12),
        ]);
        assert_eq!(unit_attribute(&mut m, 60, false), 30);
        assert_eq!(unit_attribute(&mut m, 60, true), 150);
        assert_eq!(unit_attribute(&mut m, 51, true), 150);
        // no objects carried: the class's garrison, or 100
        assert_eq!(unit_attribute(&mut m, 53, false), 12);
        assert_eq!(unit_attribute(&mut m, 53, true), 100);
    }

    #[test]
    fn class_values_and_placeholders() {
        let mut m = unit(&[
            (UnitField::Class(ClassField::TileSize), 3),
            (UnitField::Class(ClassField::Sea), 1),
            (UnitField::Class(ClassField::MinRange), f(2.75)),
        ]);
        assert_eq!(unit_attribute(&mut m, 66, false), 3);
        assert_eq!(unit_attribute(&mut m, 66, true), 100);
        assert_eq!(unit_attribute(&mut m, 71, false), 1);
        assert_eq!(unit_attribute(&mut m, 68, false), 2);
        assert_eq!(unit_attribute(&mut m, 62, true), 0);
        assert_eq!(unit_attribute(&mut m, 73, true), 100);
        assert_eq!(unit_attribute(&mut m, 74, false), 0);
        assert_eq!(unit_attribute(&mut m, 200, true), 0);
    }

    #[test]
    fn percentages_cut_toward_zero_with_the_c_cast() {
        assert_eq!(percent_of(-1, 3.0), -33);
        assert_eq!(percent_of(i32::MAX, 0.5), i32::MIN);
    }
}

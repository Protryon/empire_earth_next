//! Scenario object filters and /#OA text read a unit, its complex owner, the player's
//! upgrade and both class records in one borrow. Bonuses use the upgrade's class,
//! while percentages use the unit's current class.

use crate::scenario::aivar::lrintf;
use crate::scenario::ftol;
use crate::scenario::kinds::{ClassAttribute, UnitAttribute};
use crate::world::{Unit, UnitClass, UnitClassUpgrade};

pub(super) struct UnitParts<'w> {
    pub unit: &'w Unit,
    pub complex: Option<&'w Unit>,
    pub stats: Option<&'w UnitClassUpgrade>,
    pub class: Option<&'w UnitClass>,
    pub stats_class: Option<&'w UnitClass>,
}

fn percent_of(result: i32, capacity: f32) -> i32 {
    ftol(result as f32 * 100.0 / capacity)
}

fn current_percent(result: i32, capacity: f32, whole: i32) -> i32 {
    if capacity > 0.0 {
        if result == 0 {
            return 0;
        }
        if result != whole {
            return percent_of(result, capacity);
        }
    }
    100
}

impl UnitParts<'_> {
    pub(super) fn attribute(&self, attribute: u32, percent: bool) -> i32 {
        let unit = &self.unit.unit;
        let stats = self.stats.map(|s| &s.fields);
        let class = self.class.map(|c| &c.fields);
        let current = |value, capacity: Option<i32>| match capacity {
            Some(cap) if percent => current_percent(value, cap as f32, cap),
            _ => value,
        };
        let Some(attribute) = UnitAttribute::from_number(attribute) else { return 0 };
        use UnitAttribute as A;
        let missing = self.fallback_scale();
        let (missing_bits, missing_flag) = (missing.to_bits() as i32, missing.to_bits() != 0);
        // the unit's own state, none without its complex owner
        let state = self.complex.map(|owner| &owner.complex);
        match attribute {
            A::HitPoints => current(unit.hit_points, stats.map(|s| s.max_hit_points)),
            A::Resource(resource) if unit.resource_type != resource => 0,
            A::AnyResource | A::Resource(_) => current(unit.resource_amount, stats.map(|s| s.carry_amount)),
            A::Scale => {
                let Some(owner) = self.complex else { return stats.map_or(1, |s| lrintf(s.scale)) };
                let result = ftol(owner.physical_model.scale);
                match stats {
                    Some(s) if percent => current_percent(result, s.scale, ftol(s.scale)),
                    _ => result,
                }
            }
            A::FlightTime => {
                state.map_or(0, |c| current(ftol(c.flight_time as f32 / 1000.0), stats.map(|s| s.flight_time)))
            }
            A::Cargo => state.map_or(0, |c| current(c.cargo.len() as i32, stats.map(|s| s.max_object_carry))),
            A::Garrison => state.map_or(0, |c| current(c.garrison_count, class.map(|k| k.garrison_capacity))),
            A::Ammunition => state.map_or(0, |c| {
                let result = c.ammunition as i32;
                match class {
                    // Compare signed counts, convert the capacity as unsigned.
                    Some(k) if percent => current_percent(result, k.ammunition as u32 as f32, k.ammunition),
                    _ => result,
                }
            }),
            A::AnimationPaused => state.map_or(0, |c| i32::from(c.is_animation_paused)),
            A::ReloadTime => state.map_or(0, |c| current(c.reload_timer, stats.map(|s| s.reload_time))),
            A::Power => state.map_or(0, |c| current(c.power, stats.map(|s| s.power))),
            A::RottingTime => state.map_or(0, |c| current(c.rotting_away_time, class.map(|k| k.rotting_time))),
            A::Built => state.map_or(0, |c| i32::from(c.is_built)),
            A::Variable(index) => state.and_then(|c| c.unit_variables.get(index).copied()).unwrap_or_default(),
            A::Bonus(of) => self.upgrade_value(of, true, percent),
            A::Total(of) => self.upgrade_value(of, false, percent),
            // the rest is the class's alone
            _ if percent => 100,
            A::TransportCapacity => class.map_or(missing_bits, |k| k.transport_capacity),
            A::Weight => class.map_or(missing_bits, |k| k.weight),
            A::TileSize => class.map_or(missing_bits, |k| k.tile_size),
            A::CruiseAltitude => ftol(class.map_or(missing, |k| k.cruise_altitude)),
            A::MinRange => ftol(class.map_or(missing, |k| k.min_range)),
            A::EntersAirTransports => i32::from(class.map_or(missing_flag, |k| k.can_enter_air_transports)),
            A::EntersLandTransports => i32::from(class.map_or(missing_flag, |k| k.can_enter_land_transports)),
            A::EntersSeaTransports => i32::from(class.map_or(missing_flag, |k| k.can_enter_sea_transports)),
            A::EntersFortresses => i32::from(class.map_or(missing_flag, |k| k.can_enter_fortresses)),
            A::Placeholder => 0,
        }
    }

    // Missing members historically returned the owner's scale, including its raw
    // signed bit pattern when an integer was requested. Missing owners return zero.
    fn fallback_scale(&self) -> f32 {
        self.complex.map_or(0.0, |c| c.physical_model.scale)
    }

    fn upgrade_value(&self, attribute: ClassAttribute, bonus: bool, percent: bool) -> i32 {
        let stats = self.stats.map(|s| &s.fields);
        let base = self.stats_class.map(|c| &c.fields);
        let class = self.class.map(|c| &c.fields);
        let scale = self.fallback_scale();
        let missing = scale.to_bits() as i32;
        let over = |result: i32, capacity: f32| {
            if !percent {
                result
            } else if capacity > 0.0 {
                percent_of(result, capacity)
            } else {
                100
            }
        };
        let number = |value: i32, original: i32, capacity: i32| {
            let result = if bonus { value.wrapping_sub(original) } else { value };
            over(result, capacity as f32)
        };
        let float = |value: f32, original: f32, capacity: f32| {
            let result = if bonus { value - original } else { value };
            over(ftol(result), capacity)
        };
        use ClassAttribute as C;
        match attribute {
            C::Armor(kind) => float(
                stats.map_or(scale, |s| s.armor[kind.index()]),
                base.map_or(missing, |k| k.armor[kind.index()]) as f32,
                class.map_or(missing, |k| k.armor[kind.index()]) as f32,
            ),
            C::ReloadTime => number(
                stats.map_or(missing, |s| s.reload_time),
                base.map_or(missing, |k| k.reload_time),
                class.map_or(missing, |k| k.reload_time),
            ),
            C::Attack => float(
                stats.map_or(scale, |s| s.attack),
                base.map_or(missing, |k| k.attack) as f32,
                class.map_or(missing, |k| k.attack) as f32,
            ),
            C::WorkRate => number(
                stats.map_or(missing, |s| s.work_rate),
                base.map_or(missing, |k| k.work_rate),
                class.map_or(missing, |k| k.work_rate),
            ),
            C::FlightTime => {
                let time = stats.map_or(missing, |s| s.flight_time);
                let time = if bonus { time.wrapping_sub(base.map_or(missing, |k| k.flight_time)) } else { time };
                over(ftol(time as f32 / 1000.), class.map_or(missing, |k| k.flight_time) as f32 / 1000.)
            }
            C::Leadership => float(
                stats.map_or(scale, |s| s.leadership),
                base.map_or(missing, |k| k.leadership) as f32,
                class.map_or(missing, |k| k.leadership) as f32,
            ),
            C::MaxObjectsCarried => {
                let count = stats.map_or(missing, |s| s.max_object_carry);
                if !bonus && count == 0 {
                    return if percent { 100 } else { class.map_or(missing, |k| k.garrison_capacity) };
                }
                number(
                    count,
                    base.map_or(missing, |k| k.max_object_carry),
                    class.map_or(missing, |k| k.max_object_carry),
                )
            }
            C::Repair => number(
                stats.map_or(missing, |s| s.repair_rate),
                base.map_or(missing, |k| k.repair_rate),
                class.map_or(missing, |k| k.repair_rate),
            ),
            C::HitPoints => number(
                stats.map_or(missing, |s| s.max_hit_points),
                base.map_or(missing, |k| k.hit_points),
                class.map_or(missing, |k| k.hit_points),
            ),
            C::CarryAmount => number(
                stats.map_or(missing, |s| s.carry_amount),
                base.map_or(missing, |k| k.carry_amount),
                class.map_or(missing, |k| k.carry_amount),
            ),
            C::Healing => number(
                stats.map_or(missing, |s| s.healing_points),
                base.map_or(missing, |k| k.healing_points),
                class.map_or(missing, |k| k.healing_points),
            ),
            C::Range => float(
                stats.map_or(scale, |s| s.range),
                base.map_or(scale, |k| k.range),
                class.map_or(scale, |k| k.range),
            ),
            C::LineOfSight => float(
                stats.map_or(scale, |s| s.line_of_sight),
                base.map_or(scale, |k| k.line_of_sight),
                class.map_or(scale, |k| k.line_of_sight),
            ),
            C::MaxVelocity => {
                let speed = stats.map_or(scale, |s| s.max_velocity);
                let speed = if bonus { speed - base.map_or(scale, |k| k.max_velocity) } else { speed };
                let result = ftol(speed * 20.);
                let capacity = class.map_or(scale, |k| k.max_velocity);
                if !percent {
                    result
                } else if capacity > 0.0001 {
                    percent_of(result, capacity * 20.)
                } else {
                    100
                }
            }
            C::Power => number(
                stats.map_or(missing, |s| s.power),
                base.map_or(missing, |k| k.power),
                class.map_or(missing, |k| k.power),
            ),
            C::AnimalAiActive => stats.map_or(missing, |s| i32::from(s.is_initialized)),
            C::CameraFocus => ftol(stats.map_or(scale, |s| s.camera_focus) * 100.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::ResourceType;

    struct Records {
        unit: Unit,
        owner: Unit,
        stats: Box<UnitClassUpgrade>,
        base: Box<UnitClass>,
        class: Box<UnitClass>,
    }

    impl Records {
        fn new() -> Self {
            Self {
                unit: Unit::new(false),
                owner: Unit::new(true),
                stats: UnitClassUpgrade::new(None),
                base: UnitClass::new(),
                class: UnitClass::new(),
            }
        }
        fn parts(&self) -> UnitParts<'_> {
            UnitParts {
                unit: &self.unit,
                complex: Some(&self.owner),
                stats: Some(&self.stats),
                class: Some(&self.class),
                stats_class: Some(&self.base),
            }
        }
    }

    #[test]
    fn hit_points_and_their_percentage() {
        let mut m = Records::new();
        m.unit.unit.hit_points = 30;
        m.stats.fields.max_hit_points = 90;
        assert_eq!(m.parts().attribute(0, false), 30);
        assert_eq!(m.parts().attribute(0, true), 33);
        m.unit.unit.hit_points = 90;
        assert_eq!(m.parts().attribute(0, true), 100);
        m.unit.unit.hit_points = 0;
        assert_eq!(m.parts().attribute(0, true), 0);
        m.stats.fields.max_hit_points = 0;
        assert_eq!(m.parts().attribute(0, true), 100);
    }

    #[test]
    fn resources_by_type() {
        let mut m = Records::new();
        m.unit.unit.resource_type = ResourceType::GOLD;
        m.unit.unit.resource_amount = 40;
        assert_eq!(m.parts().attribute(1, false), 40);
        assert_eq!(m.parts().attribute(3, false), 40);
        assert_eq!(m.parts().attribute(2, false), 0);
        m.unit.unit.resource_type = ResourceType::from_saved(0xffff_fff0);
        assert_eq!(m.parts().attribute(3, false), 0);
    }

    #[test]
    fn complex_values_need_a_complex_unit() {
        let mut m = Records::new();
        m.owner.complex.flight_time = 2500;
        m.owner.complex.is_built = true;
        m.owner.complex.is_animation_paused = true;
        m.stats.fields.scale = 2.5;
        let mut p = m.parts();
        assert_eq!(p.attribute(7, false), 2);
        assert_eq!(p.attribute(16, false), 1);
        assert_eq!(p.attribute(11, false), 1);
        p.complex = None;
        assert_eq!(p.attribute(7, false), 0);
        assert_eq!(p.attribute(16, false), 0);
        assert_eq!(p.attribute(13, false), 2);
        p.stats = None;
        assert_eq!(p.attribute(13, false), 1);
    }

    #[test]
    fn armor_bonus_and_total() {
        let mut m = Records::new();
        m.stats.fields.armor[1] = 7.9;
        m.base.fields.armor[1] = 3;
        m.class.fields.armor[1] = 4;
        assert_eq!(m.parts().attribute(21, false), 4);
        assert_eq!(m.parts().attribute(43, false), 7);
        assert_eq!(m.parts().attribute(43, true), 175);
        m.class.fields.armor[1] = 0;
        assert_eq!(m.parts().attribute(43, true), 100);
    }

    #[test]
    fn all_upgrade_bonuses_and_totals_read_the_corresponding_base_fields() {
        let mut m = Records::new();
        let s = &mut m.stats.fields;
        let base = &mut m.base.fields;
        s.armor = [10., 11., 12., 13., 14., 15.];
        base.armor = [1, 2, 3, 4, 5, 6];
        s.reload_time = 16;
        base.reload_time = 7;
        s.attack = 17.75;
        base.attack = 8;
        s.work_rate = 18;
        base.work_rate = 9;
        s.flight_time = 19_500;
        base.flight_time = 10_500;
        s.leadership = 20.5;
        base.leadership = 11;
        s.max_object_carry = 21;
        base.max_object_carry = 12;
        s.repair_rate = 22;
        base.repair_rate = 13;
        s.max_hit_points = 23;
        base.hit_points = 14;
        s.carry_amount = 24;
        base.carry_amount = 15;
        s.healing_points = 25;
        base.healing_points = 16;
        s.range = 26.5;
        base.range = 17.5;
        s.line_of_sight = 27.25;
        base.line_of_sight = 18.25;
        s.max_velocity = 1.4375;
        base.max_velocity = 0.9375;
        s.power = 29;
        base.power = 20;
        s.is_initialized = true;
        s.camera_focus = 0.75;
        let p = m.parts();
        for offset in 0..20 {
            let bonus = if offset == 18 { 10 } else { 9 };
            assert_eq!(p.attribute(20 + offset, false), bonus, "bonus {offset}");
            assert_eq!(p.attribute(42 + offset, false), 10 + offset as i32, "total {offset}");
        }
        assert_eq!(p.attribute(40, false), 1);
        assert_eq!(p.attribute(41, false), 75);
    }

    #[test]
    fn velocity_flight_and_carry() {
        let mut m = Records::new();
        m.stats.fields.max_velocity = 1.5;
        m.class.fields.max_velocity = 1.;
        m.stats.fields.flight_time = 30000;
        m.class.fields.flight_time = 20000;
        m.class.fields.garrison_capacity = 12;
        let p = m.parts();
        assert_eq!(p.attribute(60, false), 30);
        assert_eq!(p.attribute(60, true), 150);
        assert_eq!(p.attribute(51, true), 150);
        assert_eq!(p.attribute(53, false), 12);
        assert_eq!(p.attribute(53, true), 100);
    }

    #[test]
    fn class_values_and_placeholders() {
        let mut m = Records::new();
        m.class.fields.tile_size = 3;
        m.class.fields.can_enter_sea_transports = true;
        m.class.fields.min_range = 2.75;
        let p = m.parts();
        assert_eq!(p.attribute(66, false), 3);
        assert_eq!(p.attribute(66, true), 100);
        assert_eq!(p.attribute(71, false), 1);
        assert_eq!(p.attribute(68, false), 2);
        assert_eq!(p.attribute(62, true), 0);
        assert_eq!(p.attribute(73, true), 100);
        assert_eq!(p.attribute(74, false), 0);
        assert_eq!(p.attribute(200, true), 0);
    }

    #[test]
    fn missing_sources_keep_the_scale_fallback_but_variables_default_to_zero() {
        let mut m = Records::new();
        m.owner.physical_model.scale = 2.75;
        m.owner.complex.unit_variables = vec![8, -4];
        let mut p = m.parts();
        p.stats = None;
        p.class = None;
        p.stats_class = None;
        assert_eq!(p.attribute(17, false), 8);
        assert_eq!(p.attribute(18, false), -4);
        assert_eq!(p.attribute(19, false), 0);
        assert_eq!(p.attribute(58, false), 2);
        assert_eq!(p.attribute(55, false), 2.75f32.to_bits() as i32);
        assert_eq!(p.attribute(69, false), 1);
        p.complex = None;
        assert_eq!(p.attribute(55, false), 0);
    }

    #[test]
    fn percentages_cut_toward_zero_and_preserve_unsigned_ammunition_capacity() {
        assert_eq!(percent_of(-1, 3.0), -33);
        assert_eq!(percent_of(i32::MAX, 0.5), i32::MIN);
        let mut m = Records::new();
        m.owner.complex.ammunition = u32::MAX;
        m.class.fields.ammunition = -1;
        assert_eq!(m.parts().attribute(10, false), -1);
        assert_eq!(m.parts().attribute(10, true), 100);
        m.owner.complex.ammunition = 1;
        assert_eq!(m.parts().attribute(10, true), 0);
    }
}

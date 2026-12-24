//! The units' stats (RUST_PLAN R5b.4): `EEUnitClassUpgrade`'s plain members, a player's upgrade of a unit class
//! (`stats` of every unit of that class and player), as a Rust record the C++ class derives from (the
//! twenty-eighth round: `class EEUnitClassUpgrade : public EeUnitsUnitClassUpgradeFields`, ee/EEUnit.h), as
//! unit_class_fields.rs did for the class. The fields keep their C++ names and types (`c_long`/`c_ulong` are the
//! C++ `long`/`unsigned long` on every data model) and their order (+0x84 `area_effect_scale` .. +0x168
//! `is_initialized` in the original); the two volatile busy flags stay C++ members (a Rust field cannot be volatile).
//!
//! Every reader goes to the record itself. `Init`'s copies from the class's record ([`init`], [`init_finish`]) and
//! `SetMaxVelocity` ([`set_max_velocity`]) are here.

use crate::units::unit_class_fields::EeUnitsUnitClassFields;
pub use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;

/// `EEUnitClassUpgrade::Init`'s copies from the class before `Reapply` (the original's statements in order; the
/// media setters and `SetRange` stay C++, which write none of these): the gather times, the scale, the speeds, the
/// armour, attack and the other numbers, the flags, the conversions and scales, `bc` and the inverses.
pub fn init(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields) {
    u.gather_times = c.gather_times;
    u.scale = c.scale;
    u.area_effect = c.area_effect;
    u.line_of_sight = c.line_of_sight;
    u.acceleration = c.acceleration;
    u.max_velocity = c.max_velocity;
    u.angular_acceleration = c.angular_acceleration;
    u.max_angular_velocity = c.max_angular_velocity;
    u.turret_max_angular_velocity = c.turret_max_angular_velocity;
    for i in 0..6 {
        u.armor[i] = c.armor[i] as f32;
    }
    u.reload_time = c.reload_time;
    u.attack = c.attack as f32;
    u.work_rate = c.work_rate;
    u.flight_time = c.flight_time;
    u.power_regeneration = c.power_regeneration;
    u.leadership = c.leadership as f32;
    u.max_object_carry = c.max_object_carry;
    u.repair_rate = c.repair_rate;
    u.max_hit_points = c.hit_points;
    u.carry_amount = c.carry_amount;
    u.healing_points = c.healing_points;
    u.can_fire_over_walls = c.can_fire_over_walls;
    u.builds_on_elevation = c.builds_on_elevation;
    u.converts_buildings = c.converts_buildings;
    u.converts_priests = c.converts_priests;
    u.conversion_resistance = c.conversion_resistance;
    u.conversion_rate = c.conversion_rate;
    u.cost_scale = c.cost_scale;
    u.build_time_scale = c.build_time_scale;
    u.area_effect_scale = c.area_effect_scale;
    u.power = c.power;
    u.regeneration = c.regeneration;
    u.bc = if u.acceleration < u.max_velocity { u.acceleration } else { u.max_velocity };
    u.inverse_acceleration = 1.0f32 / u.acceleration;
    u.inverse_angular_acceleration = 1.0f32 / u.angular_acceleration;
    u.inverse_max_angular_velocity = 1.0f32 / u.max_angular_velocity;
    u.inverse_max_velocity = 1.0f32 / u.max_velocity;
    u.inverse_turret_max_angular_velocity = 1.0f32 / u.turret_max_angular_velocity;
}

/// `Init` after `Reapply`: the area-effect templates, the wonder unit set, initialised, the camera focus (0.5) and
/// the terrain mask (a bit per terrain the class crosses; 0x4000 added for a forest crosser).
pub fn init_finish(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields) {
    u.area_effect_templates = c.area_effect_templates;
    u.wonder_unit_set = c.wonder_unit_set;
    u.is_initialized = true;
    u.camera_focus = 0.5f32;
    u.terrain_mask = 0;
    for j in 0..0x11u32 {
        if !c.terrain_types[j as usize] {
            continue;
        }
        let bit = 1 << j;
        if bit & u.terrain_mask == 0 {
            u.terrain_mask |= bit;
        }
    }
    if c.can_cross_forest && (u.terrain_mask >> 0xe) & 1 == 0 {
        u.terrain_mask |= 0x4000;
    }
}

/// `EEUnitClassUpgrade::SetMaxVelocity`: the top speed, the acceleration and turn rates (turret too) scaled by its
/// ratio to the class's, and the inverses.
pub fn set_max_velocity(u: &mut EeUnitsUnitClassUpgradeFields, c: &EeUnitsUnitClassFields, value: f32) {
    let ratio = value / c.max_velocity;
    u.max_velocity = value;
    u.acceleration = c.acceleration * ratio;
    u.angular_acceleration = c.angular_acceleration * ratio;
    u.max_angular_velocity = c.max_angular_velocity * ratio;
    u.turret_max_angular_velocity = c.turret_max_angular_velocity * ratio;
    u.inverse_acceleration = 1.0f32 / u.acceleration;
    u.inverse_angular_acceleration = 1.0f32 / u.angular_acceleration;
    u.inverse_max_angular_velocity = 1.0f32 / u.max_angular_velocity;
    u.inverse_max_velocity = 1.0f32 / value;
    u.inverse_turret_max_angular_velocity = 1.0f32 / u.turret_max_angular_velocity;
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
        c.gather_times = [1, 2, 3, 4, 5, 6, 7];
        c.scale = 1.25;
        c.area_effect = 0.5;
        c.line_of_sight = 9.0;
        c.acceleration = 3.0;
        c.max_velocity = 2.0;
        c.angular_acceleration = 4.0;
        c.max_angular_velocity = 8.0;
        c.turret_max_angular_velocity = 0.0;
        c.armor = [1, -2, 3, 16_777_217, 5, 6];
        c.reload_time = 2000;
        c.attack = 7;
        c.leadership = 3;
        c.hit_points = 120;
        c.healing_points = 4;
        c.power = 50;
        c.regeneration = 2;
        c.can_fire_over_walls = true;
        c.converts_priests = true;
        c.area_effect_templates = [9, 8, 7, 6];
        c.wonder_unit_set = 11;
        c.terrain_types[0] = true;
        c.terrain_types[3] = true;
        c.terrain_types[16] = true;
        c.can_cross_forest = true;
        c
    }

    #[test]
    fn init_copies_the_class_as_the_original() {
        let c = class();
        let mut u = EeUnitsUnitClassUpgradeFields { range: 6.0, launch_speed: 1.5, ..Default::default() };
        init(&mut u, &c);
        assert_eq!(u.gather_times, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!((u.scale, u.max_velocity, u.acceleration), (1.25, 2.0, 3.0));
        // (float)long: round to nearest even past 2^24
        assert_eq!(u.armor, [1.0, -2.0, 3.0, 16_777_216.0, 5.0, 6.0]);
        assert_eq!((u.attack, u.leadership, u.max_hit_points, u.reload_time), (7.0, 3.0, 120, 2000));
        assert!(u.can_fire_over_walls && u.converts_priests && !u.builds_on_elevation && !u.converts_buildings);
        // the smaller of acceleration and top speed; the inverses, a zero turret rate's infinite
        assert_eq!(u.bc, 2.0);
        assert_eq!((u.inverse_acceleration, u.inverse_max_velocity), (1.0 / 3.0, 0.5));
        assert_eq!(u.inverse_turret_max_angular_velocity, f32::INFINITY);
        // SetRange's two are not Init's copies
        assert_eq!((u.range, u.launch_speed), (6.0, 1.5));
        assert!(!u.is_initialized);
        init_finish(&mut u, &c);
        assert_eq!((u.area_effect_templates, u.wonder_unit_set), ([9, 8, 7, 6], 11));
        assert!(u.is_initialized);
        assert_eq!(u.camera_focus, 0.5);
        assert_eq!(u.terrain_mask, 1 | 8 | 0x1_0000 | 0x4000);
        // a forest terrain already set: no second bit
        let mut c2 = class();
        c2.terrain_types[14] = true;
        init_finish(&mut u, &c2);
        assert_eq!(u.terrain_mask, 1 | 8 | 0x1_0000 | 0x4000);
        c2.can_cross_forest = false;
        c2.terrain_types[14] = false;
        init_finish(&mut u, &c2);
        assert_eq!(u.terrain_mask, 1 | 8 | 0x1_0000);
    }

    #[test]
    fn set_max_velocity_scales_by_the_ratio() {
        let c = class();
        let mut u = EeUnitsUnitClassUpgradeFields::default();
        init(&mut u, &c);
        set_max_velocity(&mut u, &c, 3.0);
        let ratio = 3.0f32 / 2.0;
        assert_eq!(u.max_velocity, 3.0);
        assert_eq!(u.acceleration, 3.0 * ratio);
        assert_eq!(u.max_angular_velocity, 8.0 * ratio);
        assert_eq!(u.inverse_max_velocity, 1.0 / 3.0);
        assert_eq!(u.inverse_angular_acceleration, 1.0 / (4.0 * ratio));
        // bc is Init's only
        assert_eq!(u.bc, 2.0);
    }
}

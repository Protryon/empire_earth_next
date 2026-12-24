//! The complex unit's whole-record operations (R5b.4, the thirty-first round): `EEComplexUnit::ResetEEComplexUnit`'s
//! defaults (0x5fac37), `CopyFrom`'s copies and scaled fractions (0x5f713d) and `OutOfSynchDump`'s lines (0x5f908d),
//! over the Rust record the class derives from ([`EeUnitsComplexUnitFields`]). The members that are not in the
//! record (pointers, containers, the physical model, the colour) stay the C++'s, which calls these at the point of
//! the original statements they replace; no call between them reads or writes the record.

use std::fmt::Write as _;

use crate::units::stats::EeUnitsUnitClassUpgradeFields;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

/// `ResetEEComplexUnit`'s heading of no initial contact (0x446db4).
pub const EE_UNITS_NO_HEADING: f32 = -10000.0;
/// `ResetEEComplexUnit`'s `ai_state`.
const RESET_AI_STATE: i32 = 300_000;
/// `kTechNone` (ee/EETechTreeTechID.h).
const EE_TECH_NONE: i32 = 100_000;

/// The values `ResetEEComplexUnit` reads off the world and the unit's class and stats (each as the original
/// computed it: the class's for a unit with a class, the stats' for one with a class and a player).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsComplexResetIn {
    /// `f220`: a random heading (`gPhysics->mRandom.Generate() * 6.2831855f`, drawn by the C++) or 6.2831855f
    pub heading: f32,
    /// `GetStats()->mReloadTime`, or 0
    pub reload_time: i32,
    /// `GetStats()->mPowerRegeneration`, or 0
    pub power_regeneration: i32,
    /// `GetUnitClass()->mInitialGarrisonCount`, or 0
    pub garrison_count: i32,
    /// `GetUnitClass()->mIsCloakable` (false without a class)
    pub cloakable: bool,
    /// `!GetUnitClass()->IsLandBuilding()` (false without a class)
    pub paid_for: bool,
}

/// `ResetEEComplexUnit`'s record members: every one but `u356`, `disabled_reason` and `u35e`, which it leaves, and
/// the members that joined the record in units round 17 (the points, orientations, color and patrol group: the
/// reset's own statements set them, in the original's order, or leave them, as `initial_contact_location`), the
/// area-effect lists (their own statements clear them) and the containers that joined it in units round 18 (Rust-owned
/// arrays: the reset's own statements clear and size them, before this; zeroing them here lost the unit variables'
/// three slots and leaked every array).
pub fn reset(cx: &mut EeUnitsComplexUnitFields, input: &EeUnitsComplexResetIn) {
    *cx = EeUnitsComplexUnitFields {
        u356: cx.u356,
        disabled_reason: cx.disabled_reason,
        u35e: cx.u35e,
        u0dc: cx.u0dc,
        projectile_start: cx.projectile_start,
        initial_contact_location: cx.initial_contact_location,
        last_map_position: cx.last_map_position,
        angular_velocity: cx.angular_velocity,
        orientation: cx.orientation,
        color: cx.color,
        patrol_group: cx.patrol_group,
        cargo: std::mem::take(&mut cx.cargo),
        build_queue: std::mem::take(&mut cx.build_queue),
        held_units: std::mem::take(&mut cx.held_units),
        unit_variables: std::mem::take(&mut cx.unit_variables),
        bounded_path_tiles: std::mem::take(&mut cx.bounded_path_tiles),
        citizen_build_queue: std::mem::take(&mut cx.citizen_build_queue),
        ignored_targets: std::mem::take(&mut cx.ignored_targets),
        area_effects: std::mem::take(&mut cx.area_effects),
        affecting_area_effects: std::mem::take(&mut cx.affecting_area_effects),
        initial_contact_heading: EE_UNITS_NO_HEADING,
        is_collidable: 1,
        f220: input.heading,
        next_trigger_time: u32::MAX,
        exiting_unit_id: -1,
        reload_timer: input.reload_time,
        power_regen_timer: input.power_regeneration,
        is_commandable: true,
        is_path_done: true,
        is_built: true,
        animation: 7,
        is_cloakable: input.cloakable,
        formation_slot: 1,
        garrison_count: input.garrison_count,
        is_deletable: true,
        is_paid_for: input.paid_for,
        current_research: EE_TECH_NONE,
        current_physics_action: 6,
        current_physics_order: 5,
        ai_state: RESET_AI_STATE,
        growth: 1.0,
        ..EeUnitsComplexUnitFields::default()
    };
}

/// The maxima `CopyFrom` scales by: the replaced unit's (`other_*`) and this unit's (`GetUpgrade(type)->m*`), and
/// whether the camouflage power lets the cloakable flag come over (both classes in its unit set).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsComplexCopyIn {
    pub other_max_hit_points: i32,
    pub max_hit_points: i32,
    pub other_power: i32,
    pub power: i32,
    pub other_flight_time: i32,
    pub flight_time: i32,
    pub other_reload_time: i32,
    pub reload_time: i32,
    pub copy_cloakable: bool,
}

/// `(float)value / maximum` as the original divided (a `long` over a `long` maximum converted to float).
#[allow(clippy::cast_precision_loss)]
fn fraction(value: i32, maximum: i32) -> f32 {
    value as f32 / maximum as f32
}

/// `UMFloatToLong(maximum * fraction)`.
#[allow(clippy::cast_precision_loss)]
fn scaled(maximum: i32, fraction: f32) -> i32 {
    ee_base::math::um::lrintf(maximum as f32 * fraction)
}

/// `CopyFrom`'s first block (0x5f713d, after the sound): the timers and plain state, the hit points, power, flight
/// time and reload timer scaled to this unit's maxima, the flags, and the camouflage timers (the cloakable flag only
/// when `copy_cloakable`), in the original's order.
pub fn copy_first(cx: &mut EeUnitsComplexUnitFields, other: &EeUnitsComplexUnitFields, input: &EeUnitsComplexCopyIn) {
    cx.velocity = other.velocity;
    cx.f220 = other.f220;
    cx.f21c = other.f21c;
    cx.opacity = other.opacity;
    cx.facing = other.facing;
    cx.crew_hit_points = other.crew_hit_points;
    cx.rotting_away_time = other.rotting_away_time;
    cx.target_search_timer = other.target_search_timer;
    cx.work_timer = other.work_timer;
    cx.regeneration_timer = other.regeneration_timer;
    cx.heal_search_timer = other.heal_search_timer;
    cx.wake_timer = other.wake_timer;
    cx.trail_effect_timer = other.trail_effect_timer;
    cx.gate_direction = other.gate_direction;
    cx.open_fraction = other.open_fraction;
    cx.experience = other.experience;
    cx.num_attackers = other.num_attackers;
    let f = fraction(other.last_hit_points, input.other_max_hit_points);
    cx.last_hit_points = scaled(input.max_hit_points, f);
    #[allow(clippy::cast_precision_loss)]
    let maximum = input.other_power as f32;
    let f = if maximum > 0.0 {
        #[allow(clippy::cast_precision_loss)]
        let power = other.power as f32;
        power / maximum
    } else {
        0.0
    };
    cx.power = scaled(input.power, f);
    cx.power_regen_timer = other.power_regen_timer;
    let f = fraction(other.flight_time, input.other_flight_time);
    cx.flight_time = scaled(input.flight_time, f);
    let f = fraction(other.reload_timer, input.other_reload_time);
    cx.reload_timer = scaled(input.reload_time, f);
    cx.ammunition = other.ammunition;
    cx.weapon_tag_point = 0;
    cx.is_commandable = other.is_commandable;
    cx.is_clearance_granted = other.is_clearance_granted;
    cx.is_built = other.is_built;
    cx.is_cloaked = other.is_cloaked;
    cx.conversion_start_time = other.conversion_start_time;
    cx.cloaked = other.cloaked;
    cx.launch_yaw = other.launch_yaw;
    cx.is_tinted = other.is_tinted;
    cx.is_locked = other.is_locked;
    cx.is_packed = other.is_packed;
    cx.is_special_attack = other.is_special_attack;
    if input.copy_cloakable {
        cx.is_cloakable = other.is_cloakable;
    }
    cx.camouflage_timer = other.camouflage_timer;
    cx.u32c = other.u32c;
}

/// `CopyFrom`'s second block (after `UpdateCamouflage`): the path requests, flags, physics action and order, growth
/// and calamities; the area effect counts start again.
pub fn copy_second(cx: &mut EeUnitsComplexUnitFields, other: &EeUnitsComplexUnitFields) {
    cx.is_firing_high = false;
    cx.num_path_requests = other.num_path_requests;
    cx.is_disabled = other.is_disabled;
    cx.is_deletable = other.is_deletable;
    cx.is_paid_for = other.is_paid_for;
    cx.current_physics_action = other.current_physics_action;
    cx.current_physics_order = other.current_physics_order;
    cx.growth = other.growth;
    cx.b34f = other.b34f;
    cx.is_regrowing = other.is_regrowing;
    cx.calamity_flags = other.calamity_flags;
    cx.num_area_effects = 0;
    cx.u2fc = 0;
}

/// `CopyFrom`'s last block (after the goals): the planet, production time and the AI's state.
pub fn copy_third(cx: &mut EeUnitsComplexUnitFields, other: &EeUnitsComplexUnitFields) {
    cx.planet_id = other.planet_id;
    cx.production_time = other.production_time;
    cx.ai_state = other.ai_state;
    cx.l334 = other.l334;
    cx.l338 = other.l338;
    cx.num_builders = other.num_builders;
    cx.is_detached_from_ai = other.is_detached_from_ai;
}

/// The values of `OutOfSynchDump` that are not in the records.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct EeUnitsComplexDumpIn {
    pub player_id: u32,
    pub tile_x: i32,
    pub tile_y: i32,
    /// `angular_velocity`'s yaw, pitch and roll
    pub angular_velocity: [f32; 3],
    pub build_queue: usize,
    pub citizen_build_queue: usize,
    pub collision_tile: [i32; 2],
    pub frame: i32,
    pub projectile_start: [f32; 3],
    /// `mPhysicalModel.GetLocation()`'s matrix, by row
    pub location: [[f32; 4]; 4],
}

/// One `%6.6f` (the dump's floats, printed as doubles).
fn f6(value: f32) -> String {
    format!("{:6.6}", f64::from(value))
}

/// The lines of `OutOfSynchDump` from the unit's id to its hit points (part 0) or from the physics action to the
/// planet (part 1), each as the original's `fprintf`.
#[allow(clippy::too_many_lines)]
pub fn dump(
    part: u32,
    rts: &EeUnitsRtsUnitFields,
    unit: &EeUnitsUnitFields,
    cx: &EeUnitsComplexUnitFields,
    class: &EeUnitsUnitClassFields,
    stats: &EeUnitsUnitClassUpgradeFields,
    d: &EeUnitsComplexDumpIn,
) -> String {
    const P: &str = "OUT OF SYNCH DUMP:  ";
    let mut s = String::new();
    // SAFETY (the bools): the records are live; a member read as a byte
    let b = |field: &bool| u8::from(*field);
    if part == 0 {
        s.push('\n');
        let _ = writeln!(s, "{P}**************  Unit ID: {:08x}  *************", rts.unit_id);
        let _ = writeln!(s, "{P}Times Updated:      {}", cx.times_updated);
        let _ = writeln!(s, "{P}Owner:              {:2}", d.player_id);
        let _ = writeln!(s, "{P}Object Type:        {:4}", class.unit_type);
        let _ = writeln!(s, "{P}Tile (x):           {:4}", d.tile_x);
        let _ = writeln!(s, "{P}Tile (y):           {:4}", d.tile_y);
        let _ = writeln!(s, "{P}Hit Points:         {:6}", unit.hit_points);
        return s;
    }
    let lines: [(&str, String); 22] = [
        ("CurrentPhysicsAction: ", format!("{:2}", cx.current_physics_action)),
        ("CurrentPhysicsOrder:  ", format!("{:2}", cx.current_physics_order)),
        ("Queued for delete:  ", format!("{:2}", b(&rts.is_queued_for_delete))),
        ("Ammunition:         ", format!("{:6}", cx.ammunition)),
        ("Animation:          ", format!("{:6}", cx.animation)),
        ("Yaw Velocity:       ", f6(d.angular_velocity[0])),
        ("Pitch Velocity:     ", f6(d.angular_velocity[1])),
        ("Roll Velocity:      ", f6(d.angular_velocity[2])),
        ("Blg Queue Count:    ", format!("{:6}", d.build_queue)),
        ("Cit Build Que Size: ", format!("{:6}", d.citizen_build_queue)),
        ("Clearance granted:  ", format!("{:2}", b(&cx.is_clearance_granted))),
        ("Coll Resolut Cnt:   ", f6(cx.collision_resolution_count)),
        ("Collision State:    ", format!("{:6}", cx.collision_state)),
        ("Collision Tile (x): ", format!("{:6}", d.collision_tile[0])),
        ("Collision Tile (y): ", format!("{:6}", d.collision_tile[1])),
        ("Crew Hit Points:    ", format!("{:6}", cx.crew_hit_points)),
        ("Current Frame:      ", format!("{:6}", d.frame)),
        ("Flight Time:        ", format!("{:6}", cx.flight_time)),
        ("ProjectileStart X:  ", f6(d.projectile_start[0])),
        ("ProjectileStart Y:  ", f6(d.projectile_start[1])),
        ("ProjectileStart Z:  ", f6(d.projectile_start[2])),
        ("Rotting Away Time:  ", format!("{:6}", cx.rotting_away_time)),
    ];
    for (label, value) in &lines {
        let _ = writeln!(s, "{P}{label}{value}");
    }
    let lines: [(&str, String); 36] = [
        ("Velocity:           ", f6(cx.velocity)),
        ("Affected by Grav:   ", format!("{:2}", b(&class.is_affected_by_gravity))),
        ("Ammunition:         ", format!("{:6}", class.ammunition)),
        ("Ammo Type:          ", format!("{:6}", class.ammo_type)),
        ("Base Accel:         ", f6(class.acceleration)),
        ("Ang Accel:\t\t\t", f6(stats.angular_acceleration)),
        ("Base Area Effect:   ", f6(class.area_effect)),
        ("Base Attack         ", format!("{:6}", class.attack)),
        ("Base Build On Elev: ", format!("{:2}", b(&class.builds_on_elevation))),
        ("Base Convert Blg:   ", format!("{:2}", b(&class.converts_buildings))),
        ("Base Conver Priest: ", format!("{:2}", b(&class.converts_priests))),
        ("Base Carry Ammt:    ", format!("{:6}", class.carry_amount)),
        ("Base Flight Time:   ", format!("{:6}", class.flight_time)),
        ("Base Healing Pts:   ", format!("{:6}", class.healing_points)),
        ("Base Hit Points:    ", format!("{:6}", class.hit_points)),
        ("LOS:\t\t\t\t", f6(stats.line_of_sight)),
        ("Max Ang Vel:\t\t", f6(stats.max_angular_velocity)),
        ("Base Max Obj Carry: ", format!("{:6}", class.max_object_carry)),
        ("Max Vel:\t\t\t", f6(stats.max_velocity)),
        ("Base Range:         ", f6(class.range)),
        ("Base Reload Time:   ", format!("{:6}", class.reload_time)),
        ("Base Repair Rate:   ", format!("{:6}", class.repair_rate)),
        ("Base Turret MaxAV:  ", f6(class.turret_max_angular_velocity)),
        ("Base Work Rate:     ", format!("{:6}", class.work_rate)),
        ("Fire While Moving:  ", format!("{:2}", b(&class.fires_while_moving))),
        ("Combat Reaction:    ", format!("{:6}", class.combat_reaction)),
        ("Cnvert % per sec:   ", f6(stats.conversion_rate)),
        ("Cruise Altitude:    ", f6(cx.height)),
        ("Inner Coll Sphere:  ", f6(class.inner_collision_sphere)),
        ("Min Range:          ", f6(class.min_range)),
        ("Missle Delay Time:  ", format!("{:6}", class.missile_delay_time)),
        ("Outer Coll Sphere:  ", f6(class.outer_collision_sphere)),
        ("Shoots High:        ", format!("{:2}", b(&class.shoots_high))),
        ("Model Location (x): ", f6(d.location[0][3])),
        ("Model Location (y): ", f6(d.location[1][3])),
        ("Model Location (z): ", f6(d.location[2][3])),
    ];
    for (label, value) in &lines {
        let _ = writeln!(s, "{P}{label}{value}");
    }
    for (r, row) in d.location.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            let _ = writeln!(s, "{P}Trans ({r},{c}):        {}", f6(*value));
        }
    }
    let _ = writeln!(s, "{P}Is Cloaked?:\t\t{:2}", b(&cx.is_cloaked));
    let _ = writeln!(s, "OUT OF SYNCH DUMP:\tPlanet ID:          {:6}", cx.planet_id);
    s
}

/// `ResetEEComplexUnit`'s record members.
pub fn ee_units_complex_reset(cx: &mut EeUnitsComplexUnitFields, input: &EeUnitsComplexResetIn) {
    reset(cx, input);
}

#[cfg(test)]
#[path = "unit_bulk_tests.rs"]
mod tests;

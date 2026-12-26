use super::*;
use crate::ids::ClassId;

fn reset_input() -> EeUnitsComplexResetIn {
    EeUnitsComplexResetIn {
        heading: 1.5,
        reload_time: 3000,
        power_regeneration: 7,
        garrison_count: 2,
        cloakable: true,
        paid_for: false,
    }
}

#[test]
fn reset_leaves_the_value_members_its_own_statements_set() {
    use ee_base::math::types::{Ge3DPoint, GeColor, U2DPointFloat};
    let contact = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mut cx = EeUnitsComplexUnitFields {
        u0dc: U2DPointFloat { x: -10000.0, y: -10000.0 },
        initial_contact_location: contact,
        color: GeColor { red: 1.0, green: 1.0, blue: 1.0 },
        ..Default::default()
    };
    reset(&mut cx, &reset_input());
    assert_eq!((cx.u0dc.x, cx.u0dc.y), (-10000.0, -10000.0));
    assert_eq!(cx.initial_contact_location, contact);
    assert_eq!(cx.color.blue, 1.0);
}

#[test]
fn reset_sets_the_originals_defaults_and_keeps_the_three_it_leaves() {
    let mut cx = EeUnitsComplexUnitFields {
        u356: 9,
        disabled_reason: Some(crate::ids::CalamityId::new(11)),
        u35e: 13,
        height: 4.0,
        times_updated: 77,
        is_foundation: true,
        has_shift_queued_build: true,
        camouflage_timer: 0x8000_0001,
        ..Default::default()
    };
    reset(&mut cx, &reset_input());
    assert_eq!((cx.u356, cx.disabled_reason, cx.u35e), (9, Some(crate::ids::CalamityId::new(11)), 13));
    assert_eq!(cx.initial_contact_heading, -10000.0);
    assert_eq!(cx.f220, 1.5);
    assert_eq!(cx.next_trigger_time, u32::MAX);
    assert_eq!((cx.exiting_unit_id, cx.reload_timer, cx.power_regen_timer), (-1, 3000, 7));
    assert_eq!((cx.animation, cx.formation_slot, cx.garrison_count), (7, 1, 2));
    assert_eq!((cx.current_research, cx.current_physics_action, cx.current_physics_order), (None, 6, TurnOrder::Ahead));
    assert_eq!((cx.ai_state, cx.is_collidable, cx.growth), (300_000, 1, 1.0));
    assert!(cx.is_commandable && cx.is_path_done && cx.is_built && cx.is_deletable && cx.is_cloakable);
    assert!(!cx.is_paid_for && !cx.is_foundation && !cx.has_shift_queued_build);
    assert_eq!((cx.height, cx.times_updated, cx.camouflage_timer), (0.0, 0, 0));
}

fn other() -> EeUnitsComplexUnitFields {
    EeUnitsComplexUnitFields {
        velocity: 2.5,
        last_hit_points: 50,
        power: 30,
        flight_time: 25,
        reload_timer: 1000,
        is_cloakable: true,
        camouflage_timer: 5,
        growth: 0.5,
        b34f: true,
        num_area_effects: 4,
        planet_id: 3,
        ai_state: 12,
        is_firing_high: true,
        ..Default::default()
    }
}

#[test]
fn copy_scales_the_fractions_to_this_units_maxima() {
    let mut limits = CopyLimits {
        source: UpgradeLimits { hit_points: 100, power: 60, flight_time: 100, reload_time: 2000 },
        target: UpgradeLimits { hit_points: 300, power: 10, flight_time: 40, reload_time: 3000 },
    };
    let mut cx = EeUnitsComplexUnitFields::default();
    copy_first(&mut cx, &other(), limits, false);
    assert_eq!(cx.velocity, 2.5);
    assert_eq!((cx.last_hit_points, cx.power, cx.flight_time, cx.reload_timer), (150, 5, 10, 1500));
    assert!(!cx.is_cloakable, "the camouflage set decides the cloakable flag");
    assert_eq!(cx.camouflage_timer, 5);
    limits.source.power = 0;
    copy_first(&mut cx, &other(), limits, true);
    assert_eq!(cx.power, 0, "no power maximum: a fraction of 0");
    assert!(cx.is_cloakable);
}

#[test]
fn only_power_skips_a_negative_maximum() {
    let limits = CopyLimits {
        source: UpgradeLimits { hit_points: -100, power: -60, flight_time: -100, reload_time: -2000 },
        target: UpgradeLimits { hit_points: 300, power: 10, flight_time: 40, reload_time: 3000 },
    };
    let mut cx = EeUnitsComplexUnitFields::default();
    copy_first(&mut cx, &other(), limits, false);
    assert_eq!((cx.last_hit_points, cx.power, cx.flight_time, cx.reload_timer), (-150, 0, -10, -1500));
}

#[test]
fn copy_rounds_to_nearest_even_as_lrintf() {
    let limits = CopyLimits {
        source: UpgradeLimits { hit_points: 4, flight_time: 1, reload_time: 1, ..Default::default() },
        target: UpgradeLimits { hit_points: 5, ..Default::default() },
    };
    let mut cx = EeUnitsComplexUnitFields::default();
    let o = EeUnitsComplexUnitFields { last_hit_points: 1, ..Default::default() };
    copy_first(&mut cx, &o, limits, false);
    assert_eq!(cx.last_hit_points, 1, "1.25 rounds to 1");
    let o = EeUnitsComplexUnitFields { last_hit_points: 2, ..Default::default() };
    copy_first(&mut cx, &o, limits, false);
    assert_eq!(cx.last_hit_points, 2, "2.5 rounds to even");
}

#[test]
fn the_second_and_third_blocks_copy_and_restart_the_area_effects() {
    let mut cx = EeUnitsComplexUnitFields { num_area_effects: 9, u2fc: 9, ..Default::default() };
    copy_second(&mut cx, &other());
    assert!(!cx.is_firing_high && cx.b34f);
    assert_eq!((cx.growth, cx.num_area_effects, cx.u2fc), (0.5, 0, 0));
    copy_third(&mut cx, &other());
    assert_eq!((cx.planet_id, cx.ai_state), (3, 12));
}

fn dump_in() -> EeUnitsComplexDumpIn {
    let mut location = [[0.0f32; 4]; 4];
    location[0][3] = 12.5;
    location[1][3] = -3.25;
    location[2][3] = 1.0;
    EeUnitsComplexDumpIn {
        player_id: 2,
        tile_x: 45,
        tile_y: 7,
        angular_velocity: [0.5, 0.0, -0.0],
        build_queue: 3,
        citizen_build_queue: 0,
        collision_tile: [-10000, -10000],
        frame: 4,
        projectile_start: [0.0; 3],
        location,
    }
}

#[test]
fn the_dumps_lines_are_the_originals_printf_formats() {
    let rts = EeUnitsRtsUnitFields { unit_id: 0x1a2b, ..Default::default() };
    let unit = EeUnitsUnitFields { hit_points: 250, ..Default::default() };
    let cx = EeUnitsComplexUnitFields { times_updated: 99, velocity: 1.0 / 3.0, planet_id: 5, ..Default::default() };
    let class = EeUnitsUnitClassFields { unit_type: ClassId::new(17), shoots_high: true, ..Default::default() };
    let stats = EeUnitsUnitClassUpgradeFields::default();
    let head = dump(0, &rts, &unit, &cx, &class, &stats, &dump_in());
    assert_eq!(
        head,
        "\nOUT OF SYNCH DUMP:  **************  Unit ID: 00001a2b  *************\n\
         OUT OF SYNCH DUMP:  Times Updated:      99\n\
         OUT OF SYNCH DUMP:  Owner:               2\n\
         OUT OF SYNCH DUMP:  Object Type:          17\n\
         OUT OF SYNCH DUMP:  Tile (x):             45\n\
         OUT OF SYNCH DUMP:  Tile (y):              7\n\
         OUT OF SYNCH DUMP:  Hit Points:            250\n"
    );
    let rest = dump(1, &rts, &unit, &cx, &class, &stats, &dump_in());
    assert!(rest.starts_with("OUT OF SYNCH DUMP:  CurrentPhysicsAction:  0\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Yaw Velocity:       0.500000\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Roll Velocity:      -0.000000\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Collision Tile (x): -10000\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Velocity:           0.333333\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Shoots High:         1\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Cnvert % per sec:   0.000000\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Model Location (y): -3.250000\n"));
    assert!(rest.contains("OUT OF SYNCH DUMP:  Trans (0,3):        12.500000\n"));
    assert!(rest.ends_with("OUT OF SYNCH DUMP:  Is Cloaked?:\t\t 0\nOUT OF SYNCH DUMP:\tPlanet ID:               5\n"));
    assert_eq!(rest.lines().count(), 22 + 36 + 16 + 2);
}

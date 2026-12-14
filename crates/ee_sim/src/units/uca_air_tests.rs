use super::*;
use crate::units::uc_mock::Mock;

impl UcaRust for Mock {
    fn physics_model(&self, _: u64) -> Option<i32> {
        Some(1)
    }
    fn angular_velocity(&self, _: u64) -> GeOrientation {
        GeOrientation { yaw: 0.5, pitch: 0.2, roll: 0.1 }
    }
    fn compute_roll(&mut self, model: i32, unit: u64, yaw: f32) -> f32 {
        assert_eq!((model, unit, yaw), (1, 2, 0.5));
        0.75
    }
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
        self.log.push((-10, unit, i64::from(snap), 0));
        self.floats_in.push((-10, [to[0], to[1], to[2], from[0]]));
    }
    fn add_waypoint_at(&mut self, unit: u64, p: [f32; 3], snap: bool) {
        self.log.push((-11, unit, i64::from(snap), 0));
        self.floats_in.push((-11, [p[0], p[1], p[2], 0.0]));
    }
    fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3] {
        self.log.push((-12, unit, 0, 0));
        [target[0] + 1.0, target[1], target[2]]
    }
}

fn path_to(h: &Mock) -> [f32; 3] {
    let f = h.floats_of(-10)[0];
    [f[0], f[1], f[2]]
}

#[test]
fn a_location_goal_flies_at_cruise_height_to_its_landing_point() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_STATE, 9)
        .answer(EE_UNITS_UCA_HAS_LOCATION, 1)
        .float(EE_UNITS_UCA_LOCATION_POINT, [4.0, 5.0, 6.0, 0.0])
        .float(EE_UNITS_UCA_CRUISE, [3.0, 0.0, 0.0, 0.0]);
    fly_to_goal(&mut h, 1, 2, [0.0; 3]);
    assert_eq!(h.floats_of(EE_UNITS_UCA_LANDING_POINT)[0], [4.0, 5.0, 3.0, 0.0]);
    assert_eq!(h.args(-10), [(2, 1, 0)]);
    assert!(!h.has(EE_UNITS_UCA_GOAL_CAST));
}

#[test]
fn an_explore_goal_without_a_target_finds_an_area_first() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_STATE, 9)
        .sequence(EE_UNITS_UCA_GOAL_CAST, &[0, 9, 9])
        .answer(EE_UNITS_UCA_AIR_TRAFFIC_TYPE, 2);
    fly_to_goal(&mut h, 1, 2, [0.0; 3]);
    assert_eq!(
        h.args(EE_UNITS_UCA_START_ACTION),
        [(0, ACTION_FIND_UNEXPLORED_AREA, 0), (0, ACTION_CONTINUE_TO_TAXI, 0)]
    );
    assert!(h.at(EE_UNITS_UCA_GOAL_STEP) < h.at(-10));
    assert_eq!(h.count(EE_UNITS_UCA_EXPLORE_CENTER), 2);
}

#[test]
fn an_attack_on_a_simple_unit_flies_to_its_footprint_centre() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_STATE, 9)
        .answer(EE_UNITS_UCA_ATTACK_TARGET, 30)
        .answer(EE_UNITS_UCA_TILE_SIZE_OF, 2)
        .answer(EE_UNITS_UCA_TILE_X_OF, 10)
        .answer(EE_UNITS_UCA_TILE_Y_OF, 20);
    fly_to_goal(&mut h, 1, 2, [0.0; 3]);
    assert_eq!(path_to(&h), [11.0, 21.0, 0.0]);
}

#[test]
fn ground_height_is_never_below_sea_level() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GET_TILE, 0)
        .answer(EE_UNITS_UCA_CLOSEST_TILE, 5)
        .float(EE_UNITS_UCA_TILE_HEIGHT_OF, [-2.0, 0.0, 0.0, 0.0]);
    assert_eq!(ground_height(&mut h, 1, [-1.5, 2.5, 0.0]), 0.0);
    assert_eq!(h.args(EE_UNITS_UCA_GET_TILE), [(0, -2, 2)]);
    assert_eq!(h.args(EE_UNITS_UCA_TILE_HEIGHT_OF), [(5, 0, 0)]);
}

#[test]
fn the_carrier_boards_its_plane_in_order() {
    let mut h = Mock::default().answer(EE_UNITS_UCA_ATC, 7);
    board_carrier(&mut h, (1, 2));
    let ops: Vec<i32> =
        h.ops().into_iter().filter(|&op| op != EE_UNITS_UCA_LOCATION && op != EE_UNITS_UCA_GOAL_STATE).collect();
    assert_eq!(
        ops,
        [
            EE_UNITS_UCA_ATC,
            EE_UNITS_UCA_ATC_REMOVE_PLANE,
            EE_UNITS_UCA_HOME_LOAD,
            EE_UNITS_UCA_SET_HOME_BASE,
            EE_UNITS_UCA_SET_COMMANDABLE,
            EE_UNITS_UCA_SET_HEIGHT
        ]
    );
}

#[test]
fn the_nearest_airport_is_kept_for_the_next_operation() {
    let mut h = Mock::default().answer(EE_UNITS_UCA_FIND_NEAREST_AIRPORT, 44);
    let airport = find_nearest_airport(&mut h, (1, 2));
    assert_eq!(airport, 44);
    set_home_base_found(&mut h, (1, 2), airport);
    assert_eq!(h.args(EE_UNITS_UCA_SET_HOME_BASE), [(44, 0, 0)]);
}

#[test]
fn a_takeoff_without_a_home_base_finds_its_container_airport() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_ATC, 7)
        .sequence(EE_UNITS_UCA_HOME_BASE, &[0, 0])
        .answer(EE_UNITS_UCA_ATC_SLOT_COUNT, 2)
        .answer(EE_UNITS_UCA_CONTAINER, 51)
        .sequence(EE_UNITS_UCA_ATC_SLOT_AIRPORT, &[50, 51, 51]);
    takeoff(&mut h, (1, 2));
    assert_eq!(h.args(EE_UNITS_UCA_SET_HOME_BASE), [(51, 0, 0)]);
    assert!(h.has(EE_UNITS_UCA_RETURN_TO_AIRPORT));
    assert!(!h.has(EE_UNITS_UCA_SET_STATS_FLIGHT_TIME));
}

#[test]
fn a_takeoff_from_a_runway_sets_flight_ammunition_and_height() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_HOME_BASE, 50)
        .answer(EE_UNITS_UCA_AIR_TRAFFIC_TYPE, 3)
        .answer(EE_UNITS_UCA_HOME_FACING, 2)
        .float(EE_UNITS_UCA_HEIGHT_AT, [4.5, 0.0, 0.0, 0.0]);
    takeoff(&mut h, (1, 2));
    assert_eq!(h.args(EE_UNITS_UCA_TAKE_OFF_RUNWAY), [(0, 1, 0)]);
    assert!(h.has(EE_UNITS_UCA_SET_AMMUNITION));
    assert_eq!(h.args(EE_UNITS_UCA_SET_ANIMATION), [(0, 0xd, 0)]);
    assert_eq!(h.floats_of(EE_UNITS_UCA_SET_HEIGHT)[0][0], 4.5);
}

#[test]
fn a_secondary_target_near_the_first_is_taken() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_CAST, 8)
        .answer(EE_UNITS_UCA_ATTACK_TARGET, 30)
        .answer(EE_UNITS_UCA_TILE_X_OF, 4)
        .answer(EE_UNITS_UCA_TILE_Y_OF, 5)
        .answer(EE_UNITS_UCA_FIND_TARGET_NEAR, 31)
        .answer(EE_UNITS_UCA_TARGETS_ENEMIES, 1);
    choose_secondary_target(&mut h, (1, 2));
    assert_eq!(h.args(EE_UNITS_UCA_FIND_TARGET_NEAR), [(0, 4, 5)]);
    assert_eq!(h.floats_of(EE_UNITS_UCA_FIND_TARGET_NEAR)[0][0], 3.0);
    assert_eq!(h.args(EE_UNITS_UCA_SET_ATTACK_TARGET), [(8, 31, 0)]);
    // none near: a move to the target's tile
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_CAST, 8)
        .answer(EE_UNITS_UCA_ATTACK_TARGET, 30)
        .answer(EE_UNITS_UCA_TILE_X_OF, 4)
        .answer(EE_UNITS_UCA_TILE_Y_OF, 5)
        .answer(EE_UNITS_UCA_NEW_LOCATION, 60);
    choose_secondary_target(&mut h, (1, 2));
    assert_eq!(h.floats_of(EE_UNITS_UCA_NEW_LOCATION)[0], [4.5, 5.5, 0.0, 0.0]);
    assert_eq!(h.args(EE_UNITS_UCA_SET_GOAL), [(60, 0, 0)]);
    assert!(h.at(EE_UNITS_UCA_START_ACTION) < h.at(EE_UNITS_UCA_ACTION_CHANGED));
}

#[test]
fn the_death_roll_copies_the_yaw_into_the_roll() {
    let mut h = Mock::default();
    death_roll(&mut h, 1, 2, false);
    assert!(matches!(
        h.edits.as_slice(),
        [
            (_, 2, UnitEdit::Roll(0.75)),
            (_, 2, UnitEdit::AngularVelocity(GeOrientation { yaw: 0.5, pitch: 0.2, roll: 0.5 }))
        ]
    ));
}

#[test]
fn a_bomb_lands_on_a_target_right_below() {
    // a level plane at height 2 dropping straight onto (0, 0.?, 0): gravity 2 (half 1), speed 0
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_CAST, 8)
        .float(EE_UNITS_UCA_GRAVITY, [2.0, 0.0, 0.0, 0.0])
        .float(EE_UNITS_UCA_STATS_SCALE, [1.0, 0.0, 0.0, 0.0])
        .float(EE_UNITS_UCA_FIND_DROP, [0.0, 0.0, -2.0, 0.0]);
    assert!(bomb_on_target(&mut h, 1, 2));
    // no attack goal: no bomb
    let mut h = Mock::default();
    assert!(!bomb_on_target(&mut h, 1, 2));
    assert!(!h.has(EE_UNITS_UCA_FIND_DROP));
}

#[test]
fn the_carrier_fills_with_its_best_fighter() {
    #[derive(Default)]
    struct Fleet {
        available: Option<usize>,
        loaded: Vec<u64>,
    }
    impl Carrier for Fleet {
        fn owner(&self, carrier: u64) -> i32 {
            assert_eq!(carrier, 2);
            3
        }
        fn fighter(&self, player: i32, priority: usize) -> Option<usize> {
            assert_eq!(player, 3);
            if self.available.is_some() {
                assert!(priority <= 1);
            }
            (self.available == Some(priority)).then_some(77)
        }
        fn aircraft_class(&self, index: usize) -> u64 {
            assert_eq!(index, if self.available.is_some() { 77 } else { 0x1f });
            88
        }
        fn cargo_count(&self, _: u64) -> i32 {
            1
        }
        fn capacity(&self, _: u64) -> i32 {
            3
        }
        fn create_fighter(&mut self, carrier: u64, class: u64, at: GeTransformation, player: i32) -> u64 {
            assert_eq!((carrier, class, player), (2, 88, 3));
            assert_eq!((at.m[0][3], at.m[1][3]), (-10000., -10000.));
            90 + self.loaded.len() as u64
        }
        fn embark(&mut self, carrier: u64, aircraft: u64) {
            assert_eq!(carrier, 2);
            self.loaded.push(aircraft);
        }
    }
    for available in [Some(1), None] {
        let mut h = Fleet { available, ..Default::default() };
        carrier_aircraft(&mut h, 2, -1);
        assert_eq!(h.loaded, [90, 91]);
    }
}

#[test]
fn a_plane_leaving_flies_off_the_map() {
    let mut h = Mock::default();
    let instruction = crate::units::script::AircraftDeparture {
        distance: 1000.0,
        flight_time_ms: 1_000_000,
        transfer_to_neutral: |unit| {
            assert_eq!(unit, 2);
            70
        },
    };
    fly_off_map(&mut h, 1, 2, [3., 4.], instruction);
    assert_eq!(h.args(EE_UNITS_UCA_SET_FLIGHT_TIME_OF), [(70, 1_000_000, 0)]);
    assert!(h.at(EE_UNITS_UCA_SET_FLIGHT_TIME_OF) > h.at(EE_UNITS_UCA_GET_TILE));
    assert_eq!(h.args(EE_UNITS_UCA_GET_TILE), [(0, 600, 800)]);
    assert_eq!(h.floats_of(EE_UNITS_UCA_NEW_LOCATION)[0], [600.5, 800.5, 0.0, 0.0]);
    assert_eq!(h.args(-11), [(70, 1, 0)]);
    assert_eq!(h.args(EE_UNITS_UC_START_ACTION), [(70, ACTION_FLY, 0)]);
}

#[test]
fn the_air_animal_lands_two_waypoints_ahead() {
    let mut h = Mock::default().answer(EE_UNITS_UCA_ATC, 7).float(EE_UNITS_UCA_CRUISE, [4.0, 0.0, 0.0, 0.0]);
    assert!(air_animal_return(&mut h, 1, 2));
    let w = h.floats_of(-11);
    assert_eq!(w[0], [0.0, 3.0, 0.0, 0.0]);
    assert_eq!(w[1], [0.0, 7.0, 3.0, 0.0]);
    assert!(h.at(EE_UNITS_UCA_SET_ORIENTATION) < h.at(-10));
    let mut h = Mock::default();
    assert!(air_animal_return(&mut h, 1, 2));
    assert!(!h.has(EE_UNITS_UCA_DROP_PATH));
}

#[test]
fn the_spaceship_dies_without_an_airport() {
    let mut h = Mock::default();
    spaceship_holding(&mut h, 1, 2);
    assert!(h.has(EE_UNITS_UCA_KILL));
    assert!(!h.has(EE_UNITS_UCA_DROP_PATH));
    let mut h = Mock::default().answer(EE_UNITS_UCA_HOME_BASE, 5).answer(EE_UNITS_UCA_HOME_TILE_X, 2);
    spaceship_holding(&mut h, 1, 2);
    assert_eq!(path_to(&h)[0], 3.5);
    assert!(h.has(EE_UNITS_UCA_SET_HEIGHT));
}

#[test]
fn the_helicopter_aims_at_its_target() {
    let mut h = Mock::default().answer(EE_UNITS_UCA_GOAL_KIND, GOAL_ATTACK_UNIT);
    helicopter_path(&mut h, 1, 2);
    assert_eq!(h.args(-12), [(2, 0, 0)]);
    assert_eq!(h.floats_of(EE_UNITS_UCA_LANDING_POINT)[0], [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(h.args(-10), [(2, 0, 0)]);
}

#[test]
fn the_opacity_chain_stops_at_a_part_already_set() {
    use crate::world::unit::{Unit, Units};
    let mut units = Units::new();
    let (head, handle) = units.insert(Box::new(Unit::new(true)), false);
    let (middle, _) = units.insert(Box::new(Unit::new(true)), false);
    let (tail, _) = units.insert(Box::new(Unit::new(true)), false);
    units.get_mut(head).unwrap().complex.mNextPart = Some(middle);
    units.get_mut(middle).unwrap().complex.mNextPart = Some(tail);
    units.get_mut(head).unwrap().complex.mOpacity = 1.;
    units.get_mut(middle).unwrap().complex.mOpacity = 0.5;
    units.get_mut(tail).unwrap().complex.mOpacity = 1.;
    set_opacity(&mut units, handle, 0.5);
    assert_eq!(units.get(head).unwrap().complex.mOpacity, 0.5);
    assert_eq!(units.get(tail).unwrap().complex.mOpacity, 1.);
    set_opacity(&mut units, handle, 0.);
    for id in [head, middle, tail] {
        assert_eq!(units.get(id).unwrap().complex.mOpacity, 0.);
    }
}

#[test]
fn landing_chooses_between_runway_and_carrier_and_keeps_the_queue_result() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_AIR_TRAFFIC_TYPE, 3)
        .answer(EE_UNITS_UCA_ATC, 17)
        .answer(EE_UNITS_UCA_ATC_QUEUE_LANDING, 8);
    approach_landing(&mut h, (1, 2), true);
    assert!(h.has(EE_UNITS_UCA_APPROACH_RUNWAY));
    assert!(!h.has(EE_UNITS_UCA_APPROACH_CARRIER));
    assert_eq!(queue_landing(&mut h, (1, 2)), 8);
    assert_eq!(h.args(EE_UNITS_UCA_ATC_QUEUE_LANDING), [(17, 0, 0)]);

    let mut carrier = Mock::default().answer(EE_UNITS_UCA_AIR_TRAFFIC_TYPE, 2);
    approach_carrier(&mut carrier, (1, 2), false);
    approach_landing(&mut carrier, (1, 2), true);
    take_off_from_carrier(&mut carrier, (1, 2));
    assert_eq!(carrier.args(EE_UNITS_UCA_APPROACH_CARRIER), [(0, 0, 0), (0, 1, 0)]);
    assert!(carrier.has(EE_UNITS_UCA_TAKE_OFF_CARRIER));
}

#[test]
fn flight_goals_use_current_location_and_the_computed_drop_point() {
    let mut h = Mock::default()
        .answer(EE_UNITS_UCA_GOAL_STATE, 15)
        .answer(EE_UNITS_UCA_GOAL_KIND, GOAL_EXPLORE)
        .float(EE_UNITS_UCA_FIND_DROP, [4., 5., 6., 0.])
        .float(EE_UNITS_UCA_LOCATION, [7., 8., 9., 0.])
        .float(EE_UNITS_UCA_DESTINATION, [1., 2., 3., 0.])
        .float(EE_UNITS_UCA_CRUISE, [10., 0., 0., 0.]);
    initial_attack_height(&mut h, (1, 2));
    contact_here(&mut h, (1, 2));
    bomber_ground_goal(&mut h, (1, 2));
    landable_path(&mut h, (1, 2));
    assert!(matches!(
        h.edits.as_slice(),
        [(_, 2, UnitEdit::RaiseToCruise(1)), (_, 2, UnitEdit::StartContact([7., 8., 9.]))]
    ));
    assert_eq!(h.floats_of(EE_UNITS_UCA_ATTACK_GROUND_GOAL)[0], [4., 5., 6., 0.]);
    assert_eq!(path_to(&h), [1., 2., 10.]);
}

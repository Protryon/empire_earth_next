use super::*;
use crate::units::uc_mock::Mock;
use crate::units::ucs_shots::fixture::Event;

#[test]
fn a_projectile_above_the_ground_has_not_hit() {
    // a projectile launched high, still above the ground: the test reads the ground and stops
    let mut h = Mock::default();
    h.shots.flight = 2000;
    h.shots.start_z = 10.;
    h.shots.position = [4.5, 5.5, 3.];
    h.shots.floor = 1.;
    h.shots.has_tile = true;
    assert!(!projectile_ground(&mut h, 1, 2));
    assert!(h.shots.events.contains(&Event::Tile([4, 5])));
    assert!(h.shots.events.contains(&Event::Capture(false)));
    assert!(!h.shots.events.iter().any(|e| matches!(e, Event::Attack(_))));
}

#[test]
fn a_projectile_on_the_ground_attacks_it() {
    let mut h = Mock::default();
    h.shots.flight = 2000;
    h.shots.start_z = 10.;
    h.shots.position = [4.5, 5.5, 0.5];
    h.shots.floor = 1.;
    h.shots.has_tile = true;
    assert!(projectile_ground(&mut h, 1, 2));
    let index = |event| h.shots.events.iter().position(|e| e == &event).unwrap();
    assert!(index(Event::Capture(false)) < index(Event::Attack([4.5, 5.5, 1.])));
}

#[test]
fn the_water_tests_are_captured_as_cbwi() {
    let mut h = Mock::default();
    missile_water(&mut h, 1, 2);
    assert!(h.shots.events.contains(&Event::Capture(true)));
    let mut h = Mock::default();
    projectile_water(&mut h, 1, 2);
    assert!(h.shots.events.contains(&Event::Capture(true)));
    let mut h = Mock::default();
    torpedo_ground(&mut h, 1, 2);
    assert!(h.shots.events.contains(&Event::Capture(false)));
}

#[test]
fn a_missile_without_a_goal_reads_its_record_in_order() {
    let mut h = Mock::default();
    h.shots.flight = 5;
    missile_ground(&mut h, 1, 2);
    assert_eq!(&h.shots.events[..4], &[Event::Goal, Event::Location, Event::Flight, Event::Launcher]);
    assert!(h.goal_queries.is_empty());
}

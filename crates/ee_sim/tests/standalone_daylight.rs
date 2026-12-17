//! Accepted day/night commands run before daylight advances on the next tick.
use ee_sim::netmsg::bodies::DaylightCommand;
use ee_sim::units::tick_driver::offline::{advance, Inputs};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;
use std::sync::Arc;

const TOGGLE: u8 = 0x62;
const SNAP: u8 = 0x63;

#[test]
fn wire_order_controls_the_daylight_applied_by_the_offline_tick() {
    let store = Arc::new(WorldStore::new(World::new()));
    let shared = store.shared();
    shared.clock.set_standalone_rate(2, 1.);
    shared.random.set_seed(7);
    shared.clock.update(|s| {
        s.mTicksToProcess = 2;
        s.mTimeOfDayRuns = true;
        s.mTimeOfDayStep = 0.003;
    });
    let mut input = Inputs { time_of_day: 0.75, ..Default::default() };
    for kind in [TOGGLE, SNAP] {
        DaylightCommand::decode(kind).unwrap().apply_offline(&shared.clock, &mut input);
    }
    assert_eq!(shared.random.seed(), 7);
    assert!(!shared.clock.saved().mTimeOfDayRuns);
    assert_eq!(input.time_of_day, 0.35);
    let stopped = advance(&store, input).unwrap().unwrap();
    assert_eq!(stopped.weather.daylight, None);
    assert_eq!(stopped.time_of_day, 0.35);
    assert_eq!(shared.clock.saved().mTimeOfDayStep, 0.003);

    let mut input = Inputs { time_of_day: stopped.time_of_day, yaw: stopped.weather.yaw, ..Default::default() };
    for kind in [SNAP, TOGGLE] {
        DaylightCommand::decode(kind).unwrap().apply_offline(&shared.clock, &mut input);
    }
    assert!(shared.clock.saved().mTimeOfDayRuns);
    let resumed = advance(&store, input).unwrap().unwrap();
    let expected = 0.35 + (0.003 + 0.5 * 0.0016666667);
    assert_eq!(resumed.weather.daylight, Some(expected));
    assert_eq!(resumed.time_of_day, expected);
    assert_eq!(shared.clock.saved().mTimeOfDayStep, 0.);
}

#[test]
fn toggles_are_session_local_and_do_not_replace_a_pending_hour() {
    let first = World::new();
    let other = World::new();
    let mut input = Inputs { time_of_day: 0.8, ..Default::default() };
    let toggle = DaylightCommand::decode(TOGGLE).unwrap();
    for expected in [true, false, true] {
        toggle.apply_offline(&first.shared.clock, &mut input);
        assert_eq!(input.time_of_day, 0.8);
        assert_eq!(first.shared.clock.saved().mTimeOfDayRuns, expected);
        assert!(!other.shared.clock.saved().mTimeOfDayRuns);
    }
    assert_eq!(DaylightCommand::decode(0xff), None);
}

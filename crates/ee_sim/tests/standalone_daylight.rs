//! Accepted day/night commands run before daylight advances on the next tick.
use ee_sim::netmsg::bodies::DaylightCommand;
use ee_sim::units::tick_driver::offline::{Server, Turn};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;
use std::sync::Arc;

const TOGGLE: u8 = 0x62;
const SNAP: u8 = 0x63;

#[test]
fn wire_order_controls_the_daylight_applied_by_the_offline_tick() {
    let store = Arc::new(WorldStore::new(World::new()));
    let shared = store.shared();
    store.update(|world| {
        world.set_standalone_rate(2, 1.);
        world.restore_gameplay_seed(7);
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mTicksToProcess: 2,
            mTimeOfDayRuns: true,
            mTimeOfDayStep: 0.003,
            ..world.shared.clock.saved()
        })
    });
    let mut server = Server { time_of_day: 0.75, ..Default::default() };
    for kind in [TOGGLE, SNAP] {
        server.cursor.pending_daylight.push(DaylightCommand::decode(kind).unwrap());
    }
    assert_eq!(store.inspect(|world| world.gameplay_seed()), 7);
    assert!(shared.clock.saved().mTimeOfDayRuns);
    assert_eq!(server.time_of_day, 0.75);
    let stopped = server.step(&store, None, Turn::default()).tick.unwrap().unwrap();
    assert!(server.cursor.pending_daylight.is_empty());
    assert!(!shared.clock.saved().mTimeOfDayRuns);
    assert_eq!(stopped.weather.daylight, None);
    assert_eq!(stopped.time_of_day, 0.35);
    assert_eq!(shared.clock.saved().mTimeOfDayStep, 0.003);

    for kind in [SNAP, TOGGLE] {
        server.cursor.pending_daylight.push(DaylightCommand::decode(kind).unwrap());
    }
    let resumed = server.step(&store, None, Turn::default()).tick.unwrap().unwrap();
    assert!(shared.clock.saved().mTimeOfDayRuns);
    let expected = 0.35 + (0.003 + 0.5 * 0.0016666667);
    assert_eq!(resumed.weather.daylight, Some(expected));
    assert_eq!(resumed.time_of_day, expected);
    assert_eq!(shared.clock.saved().mTimeOfDayStep, 0.);
}

#[test]
fn toggles_are_session_local_and_do_not_replace_a_pending_hour() {
    let first = Arc::new(WorldStore::default());
    let other = World::new();
    let mut server = Server { time_of_day: 0.8, ..Default::default() };
    let toggle = DaylightCommand::decode(TOGGLE).unwrap();
    for expected in [true, false, true] {
        server.cursor.pending_daylight.push(toggle);
        assert!(server.step(&first, None, Turn::default()).tick.unwrap().is_none());
        assert_eq!(server.time_of_day, 0.8);
        assert_eq!(first.shared().clock.saved().mTimeOfDayRuns, expected);
        assert!(!other.shared.clock.saved().mTimeOfDayRuns);
    }
    assert_eq!(DaylightCommand::decode(0xff), None);
}

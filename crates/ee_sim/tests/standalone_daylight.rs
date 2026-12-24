//! Accepted day/night commands run before daylight advances on the next tick.
use ee_sim::message_ids::GameMessageKind;
use ee_sim::netmsg::bodies::DaylightCommand;
use ee_sim::units::tick_driver::offline::{Server, Turn};
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;
use std::rc::Rc;

const TOGGLE: GameMessageKind = GameMessageKind::ToggleDayNight;
const SNAP: GameMessageKind = GameMessageKind::SnapToDaylight;

#[test]
fn wire_order_controls_the_daylight_applied_by_the_offline_tick() {
    let store = Rc::new(WorldStore::new(World::new()));
    store.update(|world| {
        world.set_standalone_rate(2, 1.);
        world.restore_gameplay_seed(7);
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            ticks_to_process: 2,
            time_of_day_runs: true,
            time_of_day_step: 0.003,
            ..world.saved_physics()
        })
    });
    let mut server = Server { time_of_day: 0.75, ..Default::default() };
    for kind in [TOGGLE, SNAP] {
        server.cursor.pending_daylight.push(DaylightCommand::decode(kind).unwrap());
    }
    assert_eq!(store.inspect(|world| world.gameplay_seed()), 7);
    assert!(store.inspect(|world| world.saved_physics()).time_of_day_runs);
    assert_eq!(server.time_of_day, 0.75);
    let stopped = server.step(&store, None, Turn::default()).tick.unwrap().unwrap();
    assert!(server.cursor.pending_daylight.is_empty());
    assert!(!store.inspect(|world| world.saved_physics()).time_of_day_runs);
    assert_eq!(stopped.weather.daylight, None);
    assert_eq!(stopped.time_of_day, 0.35);
    assert_eq!(store.inspect(|world| world.saved_physics()).time_of_day_step, 0.003);

    for kind in [SNAP, TOGGLE] {
        server.cursor.pending_daylight.push(DaylightCommand::decode(kind).unwrap());
    }
    let resumed = server.step(&store, None, Turn::default()).tick.unwrap().unwrap();
    assert!(store.inspect(|world| world.saved_physics()).time_of_day_runs);
    let expected = 0.35 + (0.003 + 0.5 * 0.0016666667);
    assert_eq!(resumed.weather.daylight, Some(expected));
    assert_eq!(resumed.time_of_day, expected);
    assert_eq!(store.inspect(|world| world.saved_physics()).time_of_day_step, 0.);
}

#[test]
fn toggles_are_session_local_and_do_not_replace_a_pending_hour() {
    let first = Rc::new(WorldStore::default());
    let other = World::new();
    let mut server = Server { time_of_day: 0.8, ..Default::default() };
    let toggle = DaylightCommand::decode(TOGGLE).unwrap();
    for expected in [true, false, true] {
        server.cursor.pending_daylight.push(toggle);
        assert!(server.step(&first, None, Turn::default()).tick.unwrap().is_none());
        assert_eq!(server.time_of_day, 0.8);
        assert_eq!(first.inspect(|world| world.saved_physics()).time_of_day_runs, expected);
        assert!(!other.saved_physics().time_of_day_runs);
    }
    assert_eq!(DaylightCommand::decode(GameMessageKind::EndCinematic), None);
}

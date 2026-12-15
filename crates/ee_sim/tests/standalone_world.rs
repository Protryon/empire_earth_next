//! Integration tests exercise ee_sim as a dependency, outside its unit-test cfg.
use ee_sim::world::game_hooks::{self, WorldAccess};
use ee_sim::World;

#[test]
fn standalone_owners_keep_separate_state_on_the_same_thread() {
    let first = WorldAccess::new(World::new());
    let second = WorldAccess::new(World::new());
    first.update(|world| {
        world.note_tick();
        assert_eq!(second.inspect(World::tick_count), 0);
    });
    assert_eq!(first.inspect(World::tick_count), 1);
    assert_eq!(second.inspect(World::tick_count), 0);
    assert!(!game_hooks::is_installed());
}

#[test]
fn reentrant_access_still_fails_and_releases_the_borrow() {
    let owner = WorldAccess::new(World::new());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        owner.inspect(|_| owner.update(World::note_tick));
    }));
    assert!(result.is_err());
    owner.update(World::note_tick);
    assert_eq!(owner.inspect(World::tick_count), 1);
}

#[cfg(not(feature = "test-world"))]
#[test]
fn optional_probes_do_not_create_an_implicit_world() {
    assert_eq!(game_hooks::try_with_world(|_| unreachable!()), None::<()>);
    let read = ee_sim::world::WorldRead::unpublished();
    assert!(ee_sim::world::UnitView::of(&read, 1).is_none());
    assert!(ee_sim::world::UnitView::of(&read, ee_sim::ids::SavedUnitId::new(7)).is_none());
    assert!(read.view().is_none());
    assert!(!game_hooks::is_installed());
}

#[cfg(feature = "test-world")]
#[test]
fn dependent_test_fixture_is_shared_only_on_its_thread() {
    game_hooks::with_world_mut(World::note_tick);
    assert_eq!(game_hooks::try_with_world(World::tick_count), Some(1));
    let other = std::thread::spawn(|| game_hooks::with_world(World::tick_count));
    assert_eq!(other.join().unwrap(), 0);
    assert_eq!(game_hooks::with_world(World::tick_count), 1);
}

#[cfg(feature = "test-world")]
#[test]
fn optional_probe_propagates_nested_access_errors() {
    let result =
        std::panic::catch_unwind(|| game_hooks::with_world_mut(|_| game_hooks::try_with_world(World::tick_count)));
    assert!(result.is_err());
    assert_eq!(game_hooks::try_with_world(World::tick_count), Some(0));
}

#[test]
fn recording_access_is_independent_of_a_state_borrow() {
    use std::sync::Arc;
    let owner = WorldAccess::new(World::new());
    let other = WorldAccess::new(World::new());
    let recording = owner.recording();
    assert!(!Arc::ptr_eq(&recording, &other.recording()));
    owner.update(|world| {
        assert!(Arc::ptr_eq(&recording, &owner.recording()));
        world.clear();
    });
    assert!(Arc::ptr_eq(&recording, &owner.recording()));
}

/// A restore callback is an input to one world. Scheduling another world's
/// restore and random draws between ticks must not alter any later observation.
#[test]
fn interleaving_a_second_session_preserves_the_entire_input_trace() {
    fn start(seed: u32) -> WorldAccess {
        let owner = WorldAccess::new(World::new());
        owner.shared().clock.publish();
        owner.shared().fixups.after_load_world(Box::new(move |world| {
            world.shared.random.set_seed(seed);
            world.shared.clock.update(|clock| clock.mCurrentTick = 7);
        }));
        owner
    }

    fn step(owner: &WorldAccess, elapsed: i32) -> (u64, u32, i32, i32, u32) {
        owner.shared().fixups.run(|task| assert!(owner.update(|world| task.apply(world)).is_none()));
        owner.update(|world| {
            world.note_tick();
            world.shared.clock.update(|clock| {
                clock.mCurrentTick += 1;
                clock.mGameTime += elapsed;
            });
            let clock = world.shared.clock.snapshot().unwrap();
            let draw = world.shared.random.generate_int(0, 1000);
            (world.tick_count(), clock.mCurrentTick, clock.mGameTime, draw, world.shared.random.seed())
        })
    }

    let input = [62, 63, 62, 63, 125, 250];
    let baseline = start(123);
    let expected = input.map(|elapsed| step(&baseline, elapsed));
    assert_eq!((expected[0].0, expected[0].1, expected[0].2), (1, 8, 62));
    let replay = start(123);
    let other = start(456);
    for (elapsed, expected_tick) in input.into_iter().zip(expected) {
        other.update(|world| {
            world.shared.random.generate();
            assert_eq!(step(&replay, elapsed), expected_tick);
        });
        step(&other, elapsed * 2);
    }
    assert_eq!(other.shared().clock.saved().mGameTime, 1250);
    assert!(!game_hooks::is_installed());
}

#[test]
fn shutdown_only_reaches_the_owners_session() {
    let first = World::new();
    let second = World::new();
    first.shared.clock.set_presentation_ms(u32::MAX);
    assert_eq!(second.shared.clock.presentation_ms(), 0);
    assert_eq!(first.shared.clock.presentation_ms(), u32::MAX);
    let observer = first.shared.clone();
    assert!(!observer.shutting_down());
    first.shared.begin_shutdown();
    assert!(observer.shutting_down());
    assert!(!second.shared.shutting_down());
}

#[test]
fn map_attempts_resolve_includes_from_their_own_inputs() {
    let mut map = ee_sim::rmap::object::RandomMap::default();
    map.sc.map_size = 2;
    map.sc.player_count = 4;
    for moons in [1, 3, 1] {
        map.set_random_map_values(b"main", |name| match name {
            b"main" => Some(b"#include \"settings\"\n".to_vec()),
            b"settings" => Some(format!("NumMoons {moons}\n").into_bytes()),
            _ => None,
        });
        assert_eq!(map.sc.num_moons, moons);
    }
    assert!(!game_hooks::is_installed());
}

#[test]
fn standalone_worlds_keep_tech_pricing_and_unit_lookups_isolated_without_hooks() {
    use ee_sim::tech::pricing::PreparedCost;
    use ee_sim::units::ffi::{resolve_unit_in, set_clearing_in, UnitLookup};

    let first = WorldAccess::new(World::new());
    let second = WorldAccess::new(World::new());

    let setup = |owner: &WorldAccess, food_cost: i32| {
        owner.update(|world| {
            let tree = world.tech_mut().new_tree();
            let node = world.tech_mut().new_node(false);
            let data = world.tech_mut().new_data();
            world.tech_mut().fields_mut(node).mTree = Some(tree);
            world.tech_mut().fields_mut(node).mData = Some(data);
            world.tech_mut().node_data_mut(node).unwrap().fields.mCosts[2] = food_cost;
            node
        })
    };

    let node_a = setup(&first, 120);
    let node_b = setup(&second, 350);
    assert_eq!(node_a, node_b);

    let cost_a = first.inspect(|w| PreparedCost::in_world(w, node_a, 3).resource(2, 1.0));
    let cost_b = second.inspect(|w| PreparedCost::in_world(w, node_b, 3).resource(2, 1.0));
    assert_eq!(cost_a, 120);
    assert_eq!(cost_b, 350);

    first.update(|w| {
        assert_eq!(UnitLookup::Live.resolve_in(w, 7), 0);
        assert!(resolve_unit_in(w, 7).is_none());
        let _ = set_clearing_in(w, true);
        let _ = set_clearing_in(w, false);
    });
    assert!(!game_hooks::is_installed());
}

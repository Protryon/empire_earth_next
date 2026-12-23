//! Integration tests exercise ee_sim as a dependency, outside its unit-test cfg.
use ee_sim::ids::UnitHandle;
use ee_sim::world::game_hooks;
use ee_sim::world::game_hooks::{GameWorld, WorldAccess, WorldStore};
use ee_sim::World;

fn restore_simulation(owner: &dyn GameWorld) {
    assert!(
        support_session::update(owner, |sim_world| game_hooks::LoadQueue::records_for(owner, sim_world)
            .next()
            .is_none()),
        "unexpected host record"
    );
}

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
}

#[test]
fn standalone_physics_commits_only_the_issuing_worlds_pending_groups() {
    use ee_sim::app::active::flush_world;
    use ee_sim::ids::PlayerId;
    use ee_sim::units::group_obj::EeUnitsPlayerGroups;
    use ee_sim::world::{Group, GroupKind, Player, Unit};

    let slot = PlayerId::new(3).unwrap();
    let setup = |world: &mut World| {
        let mut player = Box::new(Player::new());
        player.lists = Some(Box::default());
        let (_, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let holder = world.name_player(&mut player);
        let group = world.groups_mut().alloc(Group {
            player: Some(holder),
            kind: GroupKind::Active,
            references: 1,
            units: vec![unit],
            ..Default::default()
        });
        player.group_lists = Some(EeUnitsPlayerGroups { pending: vec![group], ..Default::default() });
        world.set_player(slot, player);
        group
    };
    let first = WorldStore::default();
    let second = WorldStore::default();
    let group = first.update(setup);
    assert_eq!(group, second.update(setup));
    first.update(|sim_world| flush_world(&first, sim_world));
    first.update(|sim_world| flush_world(&first, sim_world));
    first.inspect(|world| {
        let groups = world.player(slot).unwrap().group_lists.as_ref().unwrap();
        assert_eq!(groups.running, [group]);
        assert!(groups.pending.is_empty());
    });
    second.inspect(|world| {
        let groups = world.player(slot).unwrap().group_lists.as_ref().unwrap();
        assert_eq!(groups.pending, [group]);
        assert!(groups.running.is_empty());
    });
    assert!(first.update(World::take_outputs).is_none());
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

/// Cargo says nothing of the test programs it leaves out for want of a feature, so this says it.
#[cfg(not(feature = "test-rng"))]
#[test]
#[ignore = "left out: physics_replay, standalone_ai, standalone_clock, standalone_scenario; run with --features test-rng"]
fn tests_that_watch_draws() {}

#[cfg(not(feature = "test-world"))]
#[test]
fn optional_probes_do_not_create_an_implicit_world() {
    let read = ee_sim::world::WorldRead::unpublished();
    assert!(read.with_unit(1, |_| ()).is_none());
    assert!(read.with_unit(ee_sim::ids::SavedUnitId::new(7), |_| ()).is_none());
    assert!(ee_sim::world::GroupView::of(&read, ee_sim::ids::GroupId::from_raw(1 << 32).unwrap()).is_none());
    assert!(read.header().is_none());
}

#[cfg(feature = "test-world")]
#[test]
fn dependent_test_fixture_is_shared_only_on_its_thread() {
    game_hooks::with_world_mut(World::note_tick);
    assert_eq!(game_hooks::with_world(World::tick_count), 1);
    let other = std::thread::spawn(|| game_hooks::with_world(World::tick_count));
    assert_eq!(other.join().unwrap(), 0);
    assert_eq!(game_hooks::with_world(World::tick_count), 1);
}

#[cfg(feature = "test-world")]
#[test]
fn fixture_propagates_nested_access_errors() {
    let result = std::panic::catch_unwind(|| game_hooks::with_world_mut(|_| game_hooks::with_world(World::tick_count)));
    assert!(result.is_err());
    assert_eq!(game_hooks::with_world(World::tick_count), 0);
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

/// Interleaving two sessions must not perturb either restored sequence.
#[test]
fn interleaving_a_second_session_preserves_the_entire_input_trace() {
    fn start(seed: u32) -> WorldStore {
        let owner = WorldStore::default();
        owner.update(|world| {
            world.publish_clock();
            world.fixups.restore_tick(7, seed);
        });
        owner
    }

    fn step(owner: &WorldStore, elapsed: i32) -> (u64, u32, i32, i32, u32) {
        restore_simulation(owner);
        owner.update(|world| {
            world.note_tick();
            let mut saved = world.physics_snapshot(None);
            saved.mCurrentTick += 1;
            saved.mGameTime += elapsed;
            world.install_legacy_physics(saved);
            let clock = world.published_physics().unwrap();
            let draw = world.draw_int(0, 1000);
            (world.tick_count(), clock.mCurrentTick, clock.mGameTime, draw, world.gameplay_seed())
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
            world.draw();
            assert_eq!(step(&replay, elapsed), expected_tick);
        });
        step(&other, elapsed * 2);
    }
    assert_eq!(other.inspect(|world| world.saved_physics()).mGameTime, 1250);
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

    let cost_a = first.inspect(|w| PreparedCost::in_world(w, node_a, 3).resource(w, 2, 1.0));
    let cost_b = second.inspect(|w| PreparedCost::in_world(w, node_b, 3).resource(w, 2, 1.0));
    assert_eq!(cost_a, 120);
    assert_eq!(cost_b, 350);

    first.update(|w| {
        assert_eq!(UnitLookup::Live.resolve_in(w, 7), None);
        assert!(resolve_unit_in(w, 7).is_none());
        let _ = set_clearing_in(w, true);
        let _ = set_clearing_in(w, false);
    });
}

#[test]
fn standalone_worlds_keep_classes_groups_areas_and_doppelgangers_isolated_without_hooks() {
    use ee_sim::cp::herd_game::{delete_herd_in, new_herd_in};
    use ee_sim::cp::town_game::{delete_town_in, new_town_in};
    use ee_sim::ids::{ClassId, PlayerId};
    use ee_sim::units::dm_body;
    use ee_sim::units::group_host::GameGroups;
    use ee_sim::units::group_obj::{self, GroupRecords};
    use ee_sim::units::rec::ClassRef;
    use ee_sim::world::group::GroupKind;
    use ee_sim::world::{Player, UnitClass};

    let first = WorldStore::default();
    let second = WorldStore::default();
    // Otherwise both worlds issue the same handles, and a foreign one names a record of its own.
    second.update(|world| world.skip_handles(9));

    let setup = |owner: &WorldStore, unit_type: u32| {
        owner.update(|w| {
            let mut cls = UnitClass::new();
            cls.fields.mUnitType = unit_type;
            let cls_handle = w.unit_classes_mut().insert(ClassId::new(1), cls);
            let pid = PlayerId::new(1).unwrap();
            let tree = w.tech_mut().new_tree();
            w.tech_mut().tree_fields_mut(tree).mCurrentEpoch = unit_type as i32;
            let mut pl = Box::new(Player::new());
            pl.rts.mPlayerID = 1;
            pl.objects.mTechnologies = Some(tree);
            let pl_handle = w.name_player(&mut pl);
            w.set_player(pid, pl);
            let mut u = Box::new(ee_sim::world::Unit::new(true));
            u.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = Some(pid);
            u.unit.mHitPoints = 100;
            u.unit.mUnitClass = Some(ClassId::new(1));
            u.complex.mIsCommandable = true;
            u.physical_model.location.m[0][3] = unit_type as f32;
            let (uid, unit_handle) = w.units_mut().insert(u, true);
            w.units_mut().get_mut(uid).unwrap().unit.mComplexUnit = Some(uid);
            {
                let rec = ee_sim::astar::world_view::install_manager(w);
                rec.width = 4;
                rec.height = 4;
            }
            (cls_handle, pl_handle, unit_handle)
        })
    };

    let (cls_a, player_a, unit_a) = setup(&first, 111);
    let (cls_b, player_b, unit_b) = setup(&second, 222);

    // Flares resolve allies on the issuing world. A foreign handle cannot
    // discover the sender through a process-wide world.
    use ee_sim::units::player_events::{notify_flare, EventBatch};
    use ee_sim::units::player_lists::EeUnitsPlayerLists;
    first.update(|w| {
        let mut lists = Box::<EeUnitsPlayerLists>::default();
        lists.allies.push(player_a);
        w.player_by_handle_mut(player_a).unwrap().lists = Some(lists);
    });
    assert_eq!(first.update(|w| notify_flare(w, player_a, (1, 1))), 1);
    assert_eq!(second.update(|w| notify_flare(w, player_a, (1, 1))), 0);
    let mut flare = EventBatch::flare(player_a, (1, 1));
    while let Some(boundary) = first.update(|world| flare.advance(world)) {
        first.update(|sim_world| boundary.deliver(&first, sim_world));
    }
    first.update(|w| w.player_by_handle_mut(player_a).unwrap().lists = None);
    assert_eq!(first.update(|w| notify_flare(w, player_a, (1, 1))), 0);

    assert_eq!(first.inspect(|w| ClassRef::Slot(ClassId::new(1)).resolve(w).unwrap().fields.mUnitType), 111);
    assert_eq!(second.inspect(|w| ClassRef::Slot(ClassId::new(1)).resolve(w).unwrap().fields.mUnitType), 222);
    assert!(first.inspect(|w| ClassRef::Handle(Some(cls_b)).resolve(w).is_none()));
    assert!(second.inspect(|w| ClassRef::Handle(Some(cls_a)).resolve(w).is_none()));

    let mut groups_a = GameGroups::for_owner(&first);
    let mut groups_b = GameGroups::for_owner(&second);
    let group_a =
        first.update(|sim_world| group_obj::new(&mut groups_a, GroupKind::Active, Some(player_a), 0, sim_world));
    let group_b =
        second.update(|sim_world| group_obj::new(&mut groups_b, GroupKind::Active, Some(player_b), 0, sim_world));
    assert_eq!(first.inspect(|w| group_obj::len(w, group_a)), 0);
    assert_eq!(second.inspect(|w| group_obj::len(w, group_b)), 0);
    first.update(|sim_world| {
        group_obj::add(&mut groups_a, group_a, ee_sim::ids::UnitHandle::from_u64(unit_a).unwrap(), sim_world)
    });
    second.update(|sim_world| {
        group_obj::add(&mut groups_b, group_b, ee_sim::ids::UnitHandle::from_u64(unit_b).unwrap(), sim_world)
    });
    assert_eq!(first.inspect(|w| group_obj::len(w, group_a)), 1);
    assert_eq!(second.inspect(|w| group_obj::len(w, group_b)), 1);
    first.update(|sim_world| group_obj::clear(&mut groups_a, group_a, sim_world));
    second.update(|sim_world| group_obj::clear(&mut groups_b, group_b, sim_world));
    assert_eq!(first.inspect(|w| group_obj::len(w, group_a)), 0);
    assert_eq!(second.inspect(|w| group_obj::len(w, group_b)), 0);
    assert_eq!(
        first.inspect(|sim_world| ee_sim::units::unit_geom::position_of_for(&first, unit_a, sim_world)),
        [111.0, 0.0, 0.0]
    );
    assert_eq!(
        second.inspect(|sim_world| ee_sim::units::unit_geom::position_of_for(&second, unit_b, sim_world)),
        [222.0, 0.0, 0.0]
    );
    assert!(first.inspect(|sim_world| ee_sim::units::rec::with_unit_in(
        &first,
        unit_a,
        |u| u.as_handle() == unit_a,
        sim_world
    )
    .unwrap_or(false)));
    assert!(first.inspect(|sim_world| ee_sim::units::rec::with_unit_in(&first, unit_b, |_| (), sim_world).is_none()));
    for owner in [&first, &second] {
        owner.inspect(|records| {
            assert_eq!(records.path_area_at(0, 0), 0);
            assert_eq!(records.continent_at(0, 0), 0);
            assert_eq!(records.subsector_at(0, 0), (0, 0));
        });
    }
    assert_eq!(
        first.inspect(|w| {
            ee_sim::world::PlayerView::from_world_handle(w, player_a)
                .and_then(|p| p.tech_tree_in(w))
                .map_or(0, |t| t.current_epoch())
        }),
        111
    );
    assert_eq!(
        second.inspect(|w| {
            ee_sim::world::PlayerView::from_world_handle(w, player_b)
                .and_then(|p| p.tech_tree_in(w))
                .map_or(0, |t| t.current_epoch())
        }),
        222
    );
    first.update(|sim_world| group_obj::show_selection_areas(&mut groups_a, group_a, sim_world));
    second.update(|sim_world| group_obj::show_selection_areas(&mut groups_b, group_b, sim_world));
    first.update(|sim_world| {
        ee_sim::units::player_body::set_selected_viewed_unit(
            &mut groups_a,
            player_a,
            UnitHandle::from_u64(unit_a),
            sim_world,
        )
    });
    second.update(|sim_world| {
        ee_sim::units::player_body::set_selected_viewed_unit(
            &mut groups_b,
            player_b,
            UnitHandle::from_u64(unit_b),
            sim_world,
        )
    });
    assert_eq!(
        first.inspect(|w| w.player_by_handle(player_a).unwrap().objects.mSelectedViewedUnit),
        ee_sim::ids::UnitHandle::from_u64(unit_a)
    );
    assert_eq!(
        second.inspect(|w| w.player_by_handle(player_b).unwrap().objects.mSelectedViewedUnit),
        ee_sim::ids::UnitHandle::from_u64(unit_b)
    );
    first.update(|sim_world| {
        ee_sim::units::player_body::set_selected_viewed_unit(&mut groups_a, player_a, None, sim_world)
    });
    second.update(|sim_world| {
        ee_sim::units::player_body::set_selected_viewed_unit(&mut groups_b, player_b, None, sim_world)
    });

    let town_a = first.update(|sim_world| new_town_in(&first, player_a, 1, sim_world));
    let town_b = second.update(|sim_world| new_town_in(&second, player_b, 1, sim_world));
    let herd_a = first.update(|sim_world| new_herd_in(&first, player_a, (3, 1), sim_world));
    let herd_b = second.update(|sim_world| new_herd_in(&second, player_b, (4, 1), sim_world));
    assert!(second.inspect(|w| w.towns().get(town_a).is_none()));
    assert!(first.inspect(|w| w.towns().get(town_b).is_none()));
    first.update(|sim_world| delete_town_in(&first, town_a, sim_world));
    second.update(|sim_world| delete_town_in(&second, town_b, sim_world));
    first.update(|sim_world| delete_herd_in(&first, herd_a, sim_world));
    second.update(|sim_world| delete_herd_in(&second, herd_b, sim_world));

    let tree_a = first.update(|world| {
        let s = world.tech_mut();
        let t = s.new_tree();
        s.tree_fields_mut(t).mCurrentEpoch = 7;
        t
    });
    let tree_b = second.update(|world| {
        let s = world.tech_mut();
        let t = s.new_tree();
        s.tree_fields_mut(t).mCurrentEpoch = 11;
        t
    });
    assert_eq!(first.inspect(|world| world.tech().tree_fields(tree_a).mCurrentEpoch), 7);
    assert_eq!(second.inspect(|world| world.tech().tree_fields(tree_b).mCurrentEpoch), 11);

    // Equal image handles in different worlds must retire independently.
    let dm_a = first.update(|w| w.register_doppelganger(Default::default()));
    let dm_b = second.update(|w| w.register_doppelganger(Default::default()));
    assert_eq!(dm_a, dm_b);
    first.update(|sim_world| dm_body::free(&mut dm_body::game::Game::for_owner(&first), dm_a, sim_world));
    assert!(first.inspect(|w| w.doppelganger(dm_a).is_none()));
    assert!(second.inspect(|w| w.doppelganger(dm_b).is_some()));
    second.update(|sim_world| dm_body::free(&mut dm_body::game::Game::for_owner(&second), dm_b, sim_world));
    assert!(second.inspect(|w| w.doppelganger(dm_b).is_none()));
}

mod goals {
    use super::*;
    use ee_sim::units::goal_calls::*;
    use ee_sim::units::goal_obj::{capture_location_in, clone_goal_in, goal_base_in, goal_delete_in, invoke_in};
    use ee_sim::units::location::{EeUnitsLocationGoal, ACTION_PREPARE_TO_MOVE, GOAL_LOCATION};
    use ee_sim::units::rust_goal::GoalAction;

    #[test]
    fn equal_location_handles_execute_clone_and_retire_in_their_own_worlds() {
        let first = WorldStore::default();
        let second = WorldStore::default();
        let start =
            EeUnitsLocationGoal { location: [12.5, 17.25, 1.0], yaw: 0.75, forced_move: true, ..Default::default() };
        let other = EeUnitsLocationGoal { location: [50.5, 8.0, 7.0], ..Default::default() };
        let a = first.update(|sim_world| goal_new_location_in(&first, true, start, sim_world));
        let b = second.update(|sim_world| goal_new_location_in(&second, false, other, sim_world));
        assert_eq!(a, b);
        assert_eq!(
            first.update(|sim_world| capture_location_in(&first, a, sim_world)),
            (GOAL_LOCATION, 1, start.location)
        );
        assert_eq!(
            second.update(|sim_world| capture_location_in(&second, b, sim_world)),
            (GOAL_LOCATION, 1, other.location)
        );
        assert_eq!(
            first.update(|sim_world| invoke_in(
                &first,
                a,
                GoalAction::StartAction,
                ee_sim::units::rust_goal::GoalArgs::None,
                sim_world
            )),
            ACTION_PREPARE_TO_MOVE
        );

        // Clone while another session is borrowed. The copy has its own identity and movement state.
        let copy = second.inspect(|_| first.update(|sim_world| clone_goal_in(&first, a, sim_world))).unwrap();
        assert_ne!(copy, a);
        first.update(|sim_world| location_goal_set_point_for(&first, a, [21.0, 22.0, 23.0], sim_world));
        assert_eq!(first.update(|sim_world| capture_location_in(&first, a, sim_world).2), [21.0, 22.0, 23.0]);
        assert_eq!(
            first.update(|sim_world| capture_location_in(&first, copy, sim_world)),
            (GOAL_LOCATION, 2, start.location)
        );
        assert_eq!(first.inspect(|world| location_goal_of_in(world, copy)), start);
        assert!(first.inspect(|w| goal_base_in(w, copy).unwrap().b1c));
        assert!(!second.inspect(|w| goal_base_in(w, b).unwrap().b1c));

        first.update(|sim_world| goal_delete_in(&first, a, sim_world));
        let replacement = first.update(|sim_world| goal_new_location_in(&first, false, other, sim_world));
        assert_ne!(replacement, a);
        assert_eq!(first.update(|sim_world| clone_goal_in(&first, a, sim_world)), None);
        assert_eq!(
            first.update(|sim_world| capture_location_in(&first, replacement, sim_world)),
            (GOAL_LOCATION, 3, other.location)
        );
        assert_eq!(
            second.update(|sim_world| capture_location_in(&second, b, sim_world)),
            (GOAL_LOCATION, 1, other.location)
        );
        first.update(|sim_world| goal_delete_in(&first, replacement, sim_world));
        first.update(|sim_world| goal_delete_in(&first, copy, sim_world));
        second.update(|sim_world| goal_delete_in(&second, b, sim_world));
        assert!(first.inspect(|w| w.goals().is_empty()));
        assert!(second.inspect(|w| w.goals().is_empty()));
    }

    fn add_unit(owner: &WorldStore, id: u32, x: f32) -> u64 {
        owner.update(|w| {
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mUnitID = id;
            unit.physical_model.location.m[0][3] = x;
            let (key, handle) = w.units_mut().insert(unit, true);
            w.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            handle
        })
    }

    fn holders(owner: &WorldStore, unit: u64) -> u32 {
        owner.inspect(|w| w.units().get_by_handle(unit).unwrap().reference_count)
    }

    #[test]
    fn patrol_clones_keep_the_route_and_previous_point_alive() {
        use ee_sim::units::{patrol, patrol_group};
        let first = WorldStore::default();
        let second = WorldStore::default();
        let start = |world: &mut ee_sim::World| {
            let goal = empty_patrol_in(world, true);
            (goal, patrol::group_in(world, goal).unwrap())
        };
        let (seed, route) = first.update(start);
        let (other, other_route) = second.update(start);
        assert_eq!(route, other_route);
        let previous = add_unit(&first, 101, 3.5);
        let current = add_unit(&first, 102, 7.5);
        first.update(|w| {
            patrol_group::set_group_points(w, route, &[previous, current].map(|p| UnitHandle::from_u64(p).unwrap()))
        });
        let order =
            first.update(|sim_world| patrol_in(&first, true, Some(route), UnitHandle::from_u64(current), sim_world));
        let copy = first.update(|sim_world| clone_goal_in(&first, order, sim_world)).unwrap();
        assert_eq!(first.inspect(|world| patrol::group_in(world, copy)), Some(route));
        assert_eq!(first.update(|sim_world| capture_location_in(&first, order, sim_world).2), [7.5, 0., 0.]);
        assert_eq!(first.update(|sim_world| capture_location_in(&first, copy, sim_world).2), [3.5, 0., 0.]);
        assert_eq!((holders(&first, previous), holders(&first, current)), (2, 2));

        // Clear the route's point list. Each goal still owns its individual target.
        first.update(|w| patrol_group::set_group_points(w, route, &[]));
        first.update(|sim_world| goal_delete_in(&first, seed, sim_world));
        first.update(|sim_world| goal_delete_in(&first, order, sim_world));
        assert_eq!((holders(&first, previous), holders(&first, current)), (2, 1));
        assert!(first.inspect(|w| w.patrol_groups().get(route).is_some()));
        first.update(|sim_world| goal_delete_in(&first, copy, sim_world));
        assert_eq!(holders(&first, previous), 1);
        assert!(first.inspect(|w| w.patrol_groups().is_empty() && w.goals().is_empty()));
        assert!(second.inspect(|w| w.patrol_groups().get(route).is_some()));
        second.update(|sim_world| goal_delete_in(&second, other, sim_world));
        assert!(second.inspect(|w| w.patrol_groups().is_empty() && w.goals().is_empty()));
    }

    #[test]
    fn clearing_a_mixed_unit_queue_releases_targets_and_combat_goals() {
        use ee_sim::combat::goal_dispatch::GOAL_ATTACK_GROUND;
        use ee_sim::units::goals::{clear_queue_in, grow_unit_goal_queues, queue_len, unit_queue_goal_in, QueueEntry};
        let owner = WorldStore::default();
        let worker = add_unit(&owner, 1, 2.0);
        owner.update(|w| grow_unit_goal_queues(w.units_mut().get_by_handle_mut(worker).unwrap(), 1));
        let resource = add_unit(&owner, 2, 9.0);
        let storage = add_unit(&owner, 3, 5.0);
        let gather = owner.update(|sim_world| {
            gather_in(
                &owner,
                true,
                ee_sim::ids::UnitHandle::from_u64(resource),
                ee_sim::ids::UnitHandle::from_u64(storage),
                sim_world,
            )
        });
        let target = [3.5, 4.25, -1.0];
        let attack = owner.update(|sim_world| attack_ground_in(&owner, false, target, sim_world));
        for goal in [gather, attack] {
            owner.update(|sim_world| {
                unit_queue_goal_in(&owner, worker, QueueEntry { index: 0, goal: Some(goal) }, sim_world)
            });
        }
        assert_eq!(owner.inspect(|sim_world| queue_len(worker, 0, sim_world)), Some(2));
        assert_eq!(
            owner.update(|sim_world| capture_location_in(&owner, attack, sim_world)),
            (GOAL_ATTACK_GROUND, 2, target)
        );
        assert_eq!((holders(&owner, resource), holders(&owner, storage)), (2, 2));
        owner.update(|sim_world| clear_queue_in(&owner, worker, 0, sim_world));
        assert_eq!(owner.inspect(|sim_world| queue_len(worker, 0, sim_world)), Some(0));
        assert_eq!((holders(&owner, resource), holders(&owner, storage)), (1, 1));
        assert!(owner.inspect(|w| w.goals().is_empty()));
    }
}

#[test]
fn standalone_effects_need_no_renderer_and_remain_local() {
    use ee_sim::world::effects::{EffectCreated, EffectHandle, EffectPlace, EffectRequest, EFFECT_NOT_MADE};
    use ee_sim::world::outputs::Output;
    let first = WorldStore::default();
    let second = WorldStore::default();
    let owner = &first;
    let request = EffectRequest {
        graphic_effect: ee_sim::world::graphic_effects::GraphicEffectId::from_handle(17),
        place: EffectPlace::Placed { at: Default::default() },
    };
    let answer = owner.update(|w| w.create_effect(request));
    assert_eq!(answer, EffectCreated { result: EFFECT_NOT_MADE, handle: EffectHandle::NONE });
    assert!(first.update(World::take_outputs).is_none());
    first.shared().graphic_effects.replace(vec![Some(ee_sim::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 2, ..Default::default() },
        object: None,
        linked: [0; 3],
    })]);
    let request = EffectRequest { graphic_effect: first.shared().graphic_effects.id(0), ..request };
    let answer = owner.update(|w| w.create_effect(request));
    assert_eq!(answer, EffectCreated { result: 0, handle: EffectHandle(1) });
    owner.update(|w| w.destroy_effect(answer.handle));
    assert!(second.update(World::take_outputs).is_none());
    let outputs = first.update(World::take_outputs).unwrap();
    assert_eq!(
        outputs,
        [Output::Effect { request, reserved: Some(answer.handle) }, Output::DestroyEffect(answer.handle)]
    );
    assert!(first.update(World::take_outputs).is_none());
}

#[test]
fn effects_and_volcanoes_advance_only_their_own_session() {
    let first = WorldStore::default();
    let second = WorldStore::default();
    let a = first.shared();
    let b = second.shared();
    let physics = first.inspect(|world| world.gameplay_seed());
    let mut reference = ee_base::random::URandom::new(1);
    let initial = reference.generate();
    assert_eq!(a.effect_random.random(), initial);
    a.effect_random.set_jitter_seed(7);
    assert_eq!(b.effect_random.random_seed(), 1);
    assert_eq!(b.effect_random.jitter_seed(), 1);
    first.update(World::clear);
    assert_eq!(first.shared().effect_random.jitter_seed(), 7);
    assert_eq!(first.shared().effect_random.random(), reference.generate());
    assert_eq!(b.effect_random.random(), initial);
    assert_eq!(first.inspect(|world| world.gameplay_seed()), physics);
}

#[test]
fn effect_holders_survive_handle_reuse_without_releasing_the_replacement() {
    use ee_sim::world::effect_store::{plan, EffectEntry, EffectStore};
    use ee_sim::world::graphic_effects::GraphicKind;
    use ee_sim::world::Unit;

    fn run(store: &WorldStore) -> (u32, u32, u32) {
        let owner: &dyn GameWorld = store;
        let mut effects = EffectStore::new();
        let (id, unit) = store.update(|w| w.units_mut().insert_unit(Box::new(Unit::new(true)), false));
        assert!(plan(EffectEntry::Unit, GraphicKind(9), true, true, false).create);
        let first = effects.add(1, true, 0);
        let held = store.update(|sim_world| owner.retain_effect_unit(Some(unit), sim_world));
        assert_eq!(held, Some(id));
        assert_eq!(store.inspect(|w| w.units().holders(id)), Some(2));

        let (next, reused) = store.update(|w| {
            let old = w.units_mut().remove(id).unwrap();
            w.units_mut().insert_unit(old.unit, false)
        });
        assert_eq!(unit, reused);
        assert_ne!(next, id);
        let second = effects.add(2, true, 0);
        let current = store.update(|sim_world| owner.retain_effect_unit(Some(reused), sim_world));
        assert_eq!(current, Some(next));
        effects.queue_destroy(first);
        assert_eq!(effects.take_destroyed(), Some(first));
        store.update(|sim_world| owner.release_effect_unit(Some(unit), held, sim_world));
        effects.unlink(effects.find(first).unwrap());
        assert!(effects.erase(first));
        assert_eq!(effects.head(), effects.find(second));
        assert_eq!(store.inspect(|w| w.units().holders(next)), Some(2));
        store.update(|sim_world| owner.release_effect_unit(Some(reused), current, sim_world));
        (first, second, store.inspect(|w| w.units().holders(next).unwrap()))
    }

    assert_eq!(run(&WorldStore::default()), (1, 2, 1));
    assert_eq!(run(&WorldStore::default()), (1, 2, 1));
}

#[test]
fn connected_store_commits_before_delivery_and_can_reenter_without_holding_the_lock() {
    use ee_sim::world::effects::EffectHandle;
    use ee_sim::world::game_hooks::{Access, LocalHost};
    use ee_sim::world::outputs::Output;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Session {
        store: WorldStore,
        seen: Mutex<Vec<(u32, u64)>>,
    }

    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }

    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver(&self, batch: Vec<Output>) {
            assert_eq!(batch.len(), 1);
            let records = batch;
            let [Output::DestroyEffect(EffectHandle(id))] = records.as_slice() else { panic!("unexpected batch") };
            let owner: &dyn GameWorld = self;
            let tick = support_session::inspect(owner, World::tick_count);
            self.seen.lock().unwrap().push((*id, tick));
            if *id == 1 {
                support_session::update(owner, World::note_tick);
                support_session::update(owner, |w| w.destroy_effect(EffectHandle(2)));
            }
        }
    }

    let first = Session::default();
    let second = Session::default();
    let owner: &dyn GameWorld = &first;
    support_session::update(owner, World::note_tick);
    assert!(first.seen.lock().unwrap().is_empty());
    support_session::update(owner, |w| w.destroy_effect(EffectHandle(1)));
    assert_eq!(*first.seen.lock().unwrap(), [(1, 1), (2, 2)]);
    assert!(first.store.update(World::take_outputs).is_none());
    assert!(second.seen.lock().unwrap().is_empty());
    assert_eq!(second.store.inspect(World::tick_count), 0);
}

#[test]
fn restored_tick_and_ordered_outputs_match_between_connected_and_standalone_stores() {
    use ee_sim::world::game_hooks::{Access, LocalHost};
    use ee_sim::world::outputs::Output;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Connected {
        store: WorldStore,
        events: Mutex<Vec<Output>>,
    }

    impl GameWorld for Connected {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }

    impl LocalHost for Connected {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver(&self, batch: Vec<Output>) {
            self.events.lock().unwrap().extend(batch);
        }
    }

    fn advance(owner: &dyn GameWorld, unit: u32) -> (u32, u32) {
        restore_simulation(owner);
        support_session::update(owner, |w| {
            let mut saved = w.physics_snapshot(None);
            saved.mCurrentTick += 1;
            w.install_legacy_physics(saved);
            w.request_replant(unit);
            let draw = w.draw_int(0, 1000);
            w.improvement_rejected(draw.to_le_bytes().to_vec());
        });
        support_session::update(owner, |w| w.request_replant(unit + 1));
        support_session::inspect(owner, |w| (w.saved_physics().mCurrentTick, w.gameplay_seed()))
    }

    let live = Connected::default();
    live.store.update(|world| {
        world.publish_clock();
        world.fixups.restore_tick(7, 123);
    });
    let mut replay = WorldStore::default();
    replay.update(|world| {
        world.publish_clock();
        world.fixups.restore_tick(7, 123);
    });
    for unit in 10..18 {
        let (tick, seed) = advance(&live, unit);
        assert_eq!(advance(&replay, unit), (tick, seed));
        let expected = std::mem::take(&mut *live.events.lock().unwrap());
        assert_eq!(expected.len(), 3);
        assert_eq!(replay.update(World::take_outputs).unwrap(), expected);
        assert!(live.store.update(World::take_outputs).is_none());
        if unit == 13 {
            replay = WorldStore::default();
            replay.update(|world| {
                world.publish_clock();
                world.fixups.restore_tick(tick, seed);
            });
        }
    }
}

#[test]
fn physics_time_and_weather_replay_across_a_clock_restore_with_different_host_times() {
    fn run(store: &WorldStore, yaw: f32, start: u32) -> (u32, i32, i32, u32, [u32; 4]) {
        let tick = store
            .update(|world| ee_sim::units::physics_tick::PhysicsTick::begin(world, start))
            .expect("live physics tick");
        let saved = store.inspect(|world| world.saved_physics());
        let (angle, direction) = saved.advance_wind(yaw, store.update(|world| world.draw()));
        store.update(|world| world.finish_physics_tick(start.wrapping_add(13)));
        (
            tick.clock_ms.to_bits(),
            saved.mGameTime,
            saved.mTickRandom,
            store.inspect(|world| world.gameplay_seed()),
            [angle, direction.x, direction.y, direction.z].map(f32::to_bits),
        )
    }

    let live = WorldStore::default();
    live.update(|world| {
        world.set_physics_rate(16, 1.0);
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mTicksToProcess: 9,
            ..world.saved_physics()
        })
    });
    live.update(|world| world.restore_gameplay_seed(755));
    let first = run(&live, 0.0, 5);
    assert_eq!(first.1, 62);
    let checkpoint = live.inspect(|world| world.saved_physics());
    let seed = live.inspect(|world| world.gameplay_seed());
    let replay = WorldStore::default();
    let mut yaw = f32::from_bits(first.4[0]);
    let expected = run(&live, yaw, 55);
    replay.update(|world| world.install_legacy_physics(checkpoint));
    replay.update(|world| world.restore_gameplay_seed(seed));
    assert_eq!(run(&replay, yaw, u32::MAX - 4), expected);
    assert_eq!(expected.1, 125);
    yaw = f32::from_bits(expected.4[0]);
    for i in 0..7 {
        let tick = run(&live, yaw, 105 + i * 50);
        assert_eq!(run(&replay, yaw, 5000 + i * 200), tick);
        yaw = f32::from_bits(tick.4[0]);
    }
    assert_eq!(live.inspect(|world| world.saved_physics()).mNumTicksDone, 9);
    assert_ne!(
        live.inspect(|world| world.saved_physics()).mTickStartTime,
        replay.inspect(|world| world.saved_physics()).mTickStartTime
    );
    assert_eq!(live.inspect(|world| world.gameplay_seed()), replay.inspect(|world| world.gameplay_seed()));
}

#[test]
fn empty_world_flush_needs_only_the_initial_borrow() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Empty {
        store: WorldStore,
        entered: AtomicBool,
    }
    impl GameWorld for Empty {
        fn access(&self, _: &'static std::panic::Location<'static>) -> ee_sim::world::game_hooks::Access<'_> {
            assert!(!self.entered.swap(true, Ordering::Relaxed), "unexpected phase break");
            ee_sim::world::game_hooks::Access::Standalone(&self.store)
        }
    }
    let session = Empty { store: WorldStore::default(), entered: AtomicBool::new(false) };
    support_session::update(&session, |sim_world| ee_sim::app::active::flush_world(&session, sim_world));
    assert!(session.entered.load(Ordering::Relaxed));
}

fn pending_granary(store: &WorldStore) -> (ee_sim::ids::PlayerId, ee_sim::ids::SavedUnitId, ee_sim::ids::GroupId) {
    use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, UnitId};
    use ee_sim::units::group_obj::EeUnitsPlayerGroups;
    use ee_sim::world::{Group, GroupKind, Player, Unit, UnitClass};

    let slot = PlayerId::new(1).unwrap();
    let farm = SavedUnitId::from_parts(slot, 7);
    let group = store.update(|world| {
        let class = ClassId::new(1);
        let mut granary = UnitClass::new();
        granary.fields.mUnitType = 0x34;
        world.unit_classes_mut().insert(class, granary);
        let mut record = Box::new(Unit::new(true));
        record.rts.mPlayer = Some(slot);
        record.rts.mUnitID = farm.raw();
        record.rts.mTileNode = Some(UnitId::from_parts(1, u32::MAX));
        record.unit.mUnitClass = Some(class);
        let (key, handle) = world.units_mut().insert_unit(record, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        let mut player = Box::new(Player::new());
        player.lists = Some(Box::default());
        player.buckets[7].first = Some(handle);
        player.buckets[7].count = 1;
        let holder = world.name_player(&mut player);
        let group = world.groups_mut().alloc(Group {
            player: Some(holder),
            kind: GroupKind::Active,
            references: 1,
            units: vec![handle],
            ..Default::default()
        });
        player.group_lists = Some(EeUnitsPlayerGroups { pending: vec![group], ..Default::default() });
        world.set_player(slot, player);
        world.request_replant(farm.raw());
        world.request_replant(farm.raw());
        group
    });
    (slot, farm, group)
}

#[test]
fn connected_replant_commits_only_after_the_read_only_admission() {
    use ee_sim::ids::ClassId;
    use ee_sim::netmsg::bodies::AcceptedReplant;
    use ee_sim::world::{outputs::Output, UnitClass};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Session {
        store: WorldStore,
        acquisitions: AtomicUsize,
        delivered_at: AtomicUsize,
    }

    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> game_hooks::Access<'_> {
            self.acquisitions.fetch_add(1, Ordering::Relaxed);
            game_hooks::Access::Connected(self)
        }
    }
    impl game_hooks::LocalHost for Session {
        fn store(&self) -> &game_hooks::WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, world: &mut World) {
            assert!(matches!(&batch[..], [Output::ProposeReplant { .. }, Output::ProposeReplant { .. }]));
            self.delivered_at.store(self.acquisitions.load(Ordering::Relaxed), Ordering::Relaxed);
            // The decision has released its records before the callback.
            assert!(world.take_outputs().is_none());
        }
    }

    for installed in [false, true] {
        let session = Session::default();
        let (_, farm, _) = pending_granary(&session.store);
        if installed {
            // No tree selects class zero. Production is refused, but its
            // decision still commits before the final active-list flush.
            session.store.update(|w| w.unit_classes_mut().insert(ClassId::new(0), UnitClass::new()));
        }
        session.store.update(|sim_world| AcceptedReplant::new(3, farm.raw() + 1).apply(&session, sim_world));
        assert_eq!(session.delivered_at.load(Ordering::Relaxed), 0);
        session.acquisitions.store(0, Ordering::Relaxed);
        session.store.update(|sim_world| AcceptedReplant::new(3, farm.raw()).apply(&session, sim_world));
        assert_eq!(session.delivered_at.load(Ordering::Relaxed), if installed { 1 } else { 2 });
    }
}

#[test]
fn standalone_replant_waits_for_the_accepted_record_and_flushes_in_its_position() {
    use ee_sim::netmsg::bodies::AcceptedReplant;
    use ee_sim::world::outputs::Output;

    let store = WorldStore::default();
    let (slot, farm, group) = pending_granary(&store);
    let proposals = store.update(World::take_outputs).unwrap();
    assert_eq!(proposals, [Output::ProposeReplant { unit_id: farm }, Output::ProposeReplant { unit_id: farm }]);
    // An unrelated stale order does not flush pending work. The accepted
    // granary command does, even when no farm technology is available.
    store.update(|sim_world| AcceptedReplant::new(3, farm.raw() + 1).apply(&store, sim_world));
    store.inspect(|world| assert_eq!(world.player(slot).unwrap().group_lists.as_ref().unwrap().pending, [group]));
    store.update(|sim_world| AcceptedReplant::new(3, farm.raw()).apply(&store, sim_world));
    store.inspect(|world| {
        let groups = world.player(slot).unwrap().group_lists.as_ref().unwrap();
        assert_eq!(groups.running, [group]);
        assert!(groups.pending.is_empty());
    });
    assert!(store.update(World::take_outputs).is_none());
}

#[path = "support/session.rs"]
mod support_session;

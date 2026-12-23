//! Use production registration and queue transfers. The temporary creator
//! references are released before saving, leaving only roster and list holds.
use ee_sim::ids::{PathRequestId, PlayerHandle, UnitHandle};
use ee_sim::{
    app::{
        active::{update_active_units, StepList},
        active_ffi::{active_list_in, queue_unit_in, set_active_in},
    },
    ids::{ClassId, PlayerId, SavedUnitId},
    units::{
        kinds::EE_OBJECT_COMPLEX_UNIT,
        player::{refs_of, with_ref},
        tick_driver::offline::{Roster, Seat, UnitArchive},
    },
    world::{game_hooks::WorldStore, Unit, UnitClass},
    World,
};

const CLASS: ClassId = ClassId::new(4);
const A: u32 = 0x01000009;
const B: u32 = 0x01000002;

fn slot() -> PlayerId {
    PlayerId::new(1).unwrap()
}

fn empty() -> World {
    let mut w = World::new();
    Roster { seats: vec![Seat::human(slot())], teams: vec![] }.install(&mut w).unwrap();
    let mut class = UnitClass::new();
    class.fields.mIsComplex = 1;
    class.fields.mUnitType = 91;
    class.fields.mIsInactive = false;
    w.unit_classes_mut().insert(CLASS, class);
    w
}

fn registered() -> WorldStore {
    registered_pair(empty(), CLASS)
}

fn registered_pair(mut world: World, first_class: ClassId) -> WorldStore {
    let tree = world.tech_mut().new_tree();
    world.player_mut(slot()).unwrap().objects.mTechnologies = Some(tree);
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let citizen = world.tech_mut().prepare_node(epoch);
    world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
        ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
    world.tech_mut().index_database_node(epoch, 0, citizen);
    let owner = world.player_handle(slot());
    let actors = [A, B].map(|id| {
        let mut actor = Box::new(Unit::new(true));
        actor.rts.mPlayer = Some(slot());
        actor.rts.mTileX = 1;
        actor.rts.mTileY = 1;
        actor.rts.mIsValid = true;
        actor.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        actor.rts.mUnitID = id;
        actor.unit.mUnitClass = Some(if id == A { first_class } else { CLASS });
        actor.unit.mHitPoints = 100;
        let (key, handle) = world.units_mut().insert_unit(actor, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        (key, handle)
    });
    let store = WorldStore::new(world);
    let refs = refs_of(&store, PlayerHandle::from_u64(owner)).unwrap();
    for (key, handle) in actors {
        with_ref(&refs, |p| store.update(|sim_world| p.add_unit(&store, handle, true, sim_world)));
        store.update(|world| assert_eq!(world.units_mut().release_holder(key), Some(2)));
    }
    store
}

fn check(store: &WorldStore, lists: [Vec<u32>; 3], holders: [u32; 2]) {
    store.inspect(|w| {
        assert_eq!(StepList::SAVE_ORDER.map(|kind| active_list_in(w, kind)), lists);
        assert_eq!([A, B].map(|id| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().reference_count), holders);
    });
}

fn queue(store: &WorldStore, id: u32, on: bool) {
    store.update(|world| {
        let handle = world.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle();
        queue_unit_in(world, handle, on);
    });
}

fn save(store: &WorldStore) -> Vec<u8> {
    store.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap())
}

/// The weather manager a test numbers so.
fn weather_key(number: usize) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn full_restore_and_install_resume_temporary_inactivity_in_order() {
    let source = registered();
    check(&source, [vec![], vec![A, B], vec![]], [2, 2]);
    source.update(|sim_world| update_active_units(&source, sim_world));
    queue(&source, A, false);
    queue(&source, B, true);
    // A redundant activation still owns its queue reference until the tick.
    check(&source, [vec![A, B], vec![B], vec![A]], [4, 4]);
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU5"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut new = empty();
    archive.install(&mut new).unwrap();
    let installed = WorldStore::new(new);
    let restored = registered();
    restored.update(|w| archive.restore(w)).unwrap();
    restored.update(|w| archive.restore(w)).unwrap();
    for store in [&source, &installed, &restored] {
        check(store, [vec![A, B], vec![B], vec![A]], [4, 4]);
        assert_eq!(save(store), bytes);
        store.update(|sim_world| update_active_units(store, sim_world));
        check(store, [vec![B], vec![], vec![]], [1, 3]);
        queue(store, A, true);
    }
    let paused = save(&source);
    assert_eq!(save(&installed), paused);
    assert_eq!(save(&restored), paused);
    let pending = UnitArchive::decode(&paused).unwrap();
    for store in [&source, &installed, &restored] {
        store.update(|sim_world| update_active_units(store, sim_world));
        check(store, [vec![B, A], vec![], vec![]], [3, 3]);
    }
    installed.update(|w| pending.restore(w)).unwrap();
    check(&installed, [vec![B], vec![A], vec![]], [2, 3]);
    installed.update(|sim_world| update_active_units(&installed, sim_world));
    assert_eq!(save(&source), save(&installed));
}

#[test]
fn reject_missing_references_unregistered_ids_and_invalid_queues() {
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    let bytes = save(&source);
    // The tail is Update count, two IDs, then two empty queue counts.
    for replacement in [A, 0x01000077] {
        let mut bad = bytes.clone();
        let last = bad.len() - 12;
        bad[last..last + 4].copy_from_slice(&replacement.to_le_bytes());
        assert!(UnitArchive::decode(&bad).is_err());
    }
    let mut partial = bytes;
    partial[8] = slot().raw();
    assert!(UnitArchive::decode(&partial).is_err());
    source.update(|w| {
        assert!(UnitArchive::capture_player(w, slot()).is_err());
        set_active_in(w, A, false);
        assert!(UnitArchive::capture(w).is_err());
        set_active_in(w, A, true);
        let key = w.units().id_by_saved(SavedUnitId::new(B)).unwrap();
        w.units_mut().release_holder(key);
        assert!(UnitArchive::capture(w).is_err());
    });
}

#[test]
fn inactive_archive_clears_previous_holders_and_keeps_the_old_format() {
    let source = registered();
    for id in [A, B] {
        queue(&source, id, false);
    }
    source.update(|sim_world| update_active_units(&source, sim_world));
    check(&source, [vec![], vec![], vec![]], [1, 1]);
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU2"));
    let dest = registered();
    dest.update(|sim_world| update_active_units(&dest, sim_world));
    let inactive = UnitArchive::decode(&bytes).unwrap();
    dest.update(|w| inactive.restore(w)).unwrap();
    check(&dest, [vec![], vec![], vec![]], [1, 1]);
    assert_eq!(save(&dest), bytes);
}

#[test]
fn live_boarding_restores_player_departure_and_pending_deactivation() {
    use ee_sim::{
        unit_ids::EEUnitCategory,
        units::{cu_body::game::Game, cu_cargo::load_cargo, group::EE_MOVEMENT_LAND, pm},
    };
    const FORTRESS: ClassId = ClassId::new(8);
    fn configured() -> World {
        let mut world = empty();
        let worker = world.unit_classes_mut().get_mut(CLASS).unwrap();
        worker.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen as u32;
        worker.fields.mWeight = 2;
        worker.fields.mDomains = EE_MOVEMENT_LAND;
        worker.links.mPhysicsModel = Some(pm::Kind::Land);
        let mut carrier = UnitClass::new();
        carrier.fields.mIsComplex = 1;
        carrier.fields.mUnitType = 0x2a0;
        carrier.fields.mCategory = EEUnitCategory::kUnitCategoryFortress as u32;
        carrier.fields.mTransportCapacity = 5;
        world.unit_classes_mut().insert(FORTRESS, carrier);
        world
    }
    let source = registered_pair(configured(), FORTRESS);
    source.update(|sim_world| update_active_units(&source, sim_world));
    let [fortress, worker] = source.update(|world| {
        let key = world.units().id_by_saved(SavedUnitId::new(A)).unwrap();
        world.units_mut().get_mut(key).unwrap().complex.mCargoRoom = 5;
        [A, B].map(|id| world.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle())
    });
    assert_eq!(
        source.update(|sim_world| load_cargo(
            &mut Game::for_owner(&source),
            ee_sim::ids::UnitHandle::from_u64(fortress),
            ee_sim::ids::UnitHandle::from_u64(worker),
            false,
            false,
            sim_world
        )),
        0
    );
    check(&source, [vec![A, B], vec![], vec![B]], [4, 6]);
    let bytes = save(&source);
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = configured();
    archive.install(&mut dest).unwrap();
    let restored = WorldStore::new(dest);
    for store in [&source, &restored] {
        assert_eq!(save(store), bytes);
        store.update(|sim_world| update_active_units(store, sim_world));
        check(store, [vec![A], vec![], vec![]], [4, 3]);
        store.inspect(|world| {
            let carrier = world.units().id_by_saved(SavedUnitId::new(A)).unwrap();
            let passenger = world.units().id_by_saved(SavedUnitId::new(B)).unwrap();
            let hold = &world.units().get(carrier).unwrap().complex;
            assert_eq!(hold.mCargoRoom, 3);
            assert_eq!(hold.mCargo, [Some(passenger)]);
            let unit = world.units().get(passenger).unwrap();
            assert_eq!(unit.complex.mContainer, Some(carrier));
            let records = &world.player(slot()).unwrap().lists.as_ref().unwrap().off_map;
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].mUnit.raw() as u64, unit.as_handle());
            assert_eq!(records[0].mLocation, [1, 1]);
            assert_eq!(records[0].mReason, 6);
        });
    }
    assert_eq!(save(&source), save(&restored));
}

#[test]
fn saved_and_network_selections_resume_shared_formation_orders() {
    use ee_sim::{
        formations::units::{formation_fields_in, formation_fields_mut_in},
        ids::TileNodeHandle,
        message_ids::EEMessageID,
        netmsg::{
            batch::FastSelection,
            bodies::{AcceptedCommand, AcceptedSelection, Record},
            records::{record_member, EE_NETMSG_RECORD_BYTES},
        },
        units::placement::{link_in, HEAD},
    };
    const SELECT: u8 = EEMessageID::kMessageSelectTheseUnits as u8;
    const SAVE: u8 = EEMessageID::kMessageSavedGroupCreate as u8;
    const RECALL: u8 = EEMessageID::kMessageSavedGroupSelect as u8;
    const FORM: u8 = 0x78;
    fn select(store: &WorldStore, kind: u8, id: u32) {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        if kind != SELECT {
            fields[record_member(kind, 1).offset as usize] = 3;
        }
        store.update(|sim_world| {
            AcceptedSelection::decode(1, kind, &mut fields, &id.to_le_bytes(), false).unwrap().apply(store, sim_world)
        });
    }
    fn formation(store: &WorldStore, kind: i32) {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        Record::new(FORM, &mut fields).set_i32(1, kind);
        let order = AcceptedCommand::decode(1, FORM, &mut fields).unwrap();
        store.update(|w| order.apply_in(w));
    }
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    let sender = source.update(|w| {
        let mut after = HEAD;
        for id in [A, B] {
            let key = w.units().id_by_saved(SavedUnitId::new(id)).unwrap();
            let row = w.units_mut().get_mut(key).unwrap();
            row.rts.mTileNode = TileNodeHandle::from_u64(key.to_raw());
            row.tile_node = Some(Default::default());
            let handle = row.as_handle();
            link_in(w, UnitHandle::from_u64(handle).unwrap(), after);
            after = handle as usize;
        }
        w.player_key(slot()).unwrap()
    });
    let pristine = UnitArchive::decode(&save(&source)).unwrap();
    select(&source, SELECT, A);
    select(&source, SAVE, 0);
    select(&source, SELECT, B);
    select(&source, RECALL, 0);
    source.update(|sim_world| FastSelection::copy_local(&source, sender, sim_world));
    formation(&source, 6);
    source.update(|w| {
        let active = w.player(slot()).unwrap().objects.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw);
        let handle = w.groups().get_raw(active).unwrap().formation;
        let f = formation_fields_mut_in(w, handle);
        f.mCenter = [5., 7., 11.];
        f.mMinRadius = 2.5;
    });
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU9"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut wrong = empty();
    wrong.unit_classes_mut().get_mut(CLASS).unwrap().fields.mKindFlags = 0x55;
    assert_eq!(archive.install(&mut wrong), Err("changed selection flags"));
    assert_eq!(wrong.player(slot()).unwrap().rts.mUnitCount, 0);
    let mut dest = empty();
    archive.install(&mut dest).unwrap();
    let restored = WorldStore::new(dest);
    for store in [&source, &restored] {
        store.update(|w| {
            archive.restore(w).unwrap();
            let p = &w.player(slot()).unwrap().objects;
            let hot = p.mGroups[3].map_or(0, ee_sim::ids::GroupId::to_raw);
            let saved = w.groups().get_raw(hot).unwrap();
            let member = w.units().get_by_saved(SavedUnitId::new(A)).unwrap();
            assert_eq!(saved.units, [member.key().unwrap()]);
            for key in [p.mActiveGroup, p.mSelectedGroup] {
                let g = w.groups().get(key.unwrap()).unwrap();
                assert_eq!(g.saved_group, hot);
                assert_eq!(g.units, saved.units);
                assert_eq!(g.type_counts.get(&91), Some(&1));
            }
            let active = w.groups().get_raw(p.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw)).unwrap();
            assert_eq!(active.formation, saved.formation);
            let f = formation_fields_in(w, active.formation);
            assert_eq!((f.mType, f.mCenter, f.mMinRadius), (6, [5., 7., 11.], 2.5));
        });
        assert_eq!(save(store), bytes);
        check(store, [vec![A, B], vec![], vec![]], [6, 3]);
        formation(store, 3);
        select(store, SELECT, B);
        select(store, RECALL, 0);
        store.inspect(|w| {
            let p = &w.player(slot()).unwrap().objects;
            let active = w.groups().get_raw(p.mActiveGroup.map_or(0, ee_sim::ids::GroupId::to_raw)).unwrap();
            assert_eq!(formation_fields_in(w, active.formation).mType, 3);
            assert_eq!(active.units, [w.units().get_by_saved(SavedUnitId::new(A)).unwrap().key().unwrap()]);
        });
    }
    assert_eq!(save(&source), save(&restored));
    restored.update(|w| pristine.restore(w)).unwrap();
    check(&restored, [vec![A, B], vec![], vec![]], [3, 3]);
    assert_eq!(save(&restored), pristine.encode().unwrap());
}

fn issue_movement_groups(source: &WorldStore) {
    use ee_sim::{
        units::{
            goal_calls::{goal_new_location_in, set_group_movement_for},
            group_host::GameGroups,
            group_obj::{self, GroupHost, GroupList},
            location::EeUnitsLocationGoal,
        },
        world::group::GroupKind,
    };
    let owner = source.inspect(|w| w.player_handle(slot()));
    let mut host = GameGroups::for_owner(source);
    // Allocate the pending group first so restore must rebind both goals
    // and memberships by identity, even with the same initial arena size.
    for (id, list, x) in [(B, GroupList::Pending, 4.), (A, GroupList::Running, 7.)] {
        let unit = source.inspect(|w| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle());
        let group = source.update(|sim_world| {
            group_obj::new(&mut host, GroupKind::Active, PlayerHandle::from_u64(owner), 0, sim_world)
        });
        source.update(|sim_world| {
            group_obj::add_member(&mut host, group, ee_sim::ids::UnitHandle::from_u64(unit).unwrap(), false, sim_world)
        });
        let goal = source.update(|sim_world| {
            goal_new_location_in(
                source,
                true,
                EeUnitsLocationGoal {
                    location: [x, 9., 0.],
                    forced_move: true,
                    should_face: true,
                    yaw: 0.25,
                    ..Default::default()
                },
                sim_world,
            )
        });
        source.update(|sim_world| set_group_movement_for(source, goal, true, sim_world));
        source.update(|sim_world| group_obj::set_goal(&mut host, group, Some(goal), id == B, sim_world));
        source.update(|sim_world| {
            host.player_groups_push(ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(), list, group, sim_world)
        });
    }
}

#[test]
fn movement_groups_keep_order_links_and_independent_goals_across_install() {
    use ee_sim::units::{goal_calls::location_goal_of_in, goal_obj::goal_base_in, group_host::GameGroups, group_obj};
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    let before = UnitArchive::decode(&save(&source)).unwrap();
    issue_movement_groups(&source);
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEUA"));
    let snapshot = UnitArchive::decode(&bytes).unwrap();
    let mut dest = empty();
    snapshot.install(&mut dest).unwrap();
    let installed = WorldStore::new(dest);
    let restored = registered();
    restored.update(|w| snapshot.restore(w)).unwrap();
    for store in [&source, &installed, &restored] {
        store.update(|w| snapshot.restore(w)).unwrap();
        assert!(store.update(|w| before.restore(w)).is_err());
        assert_eq!(save(store), bytes);
        check(store, [vec![A, B], vec![], vec![]], [4, 4]);
        let keys = store.inspect(|w| {
            let lists = w.player(slot()).unwrap().group_lists.as_ref().unwrap();
            assert_eq!((lists.running.len(), lists.pending.len()), (1, 1));
            let keys = [lists.running[0], lists.pending[0]];
            for (key, id, x, number) in [(keys[0], A, 7., 2), (keys[1], B, 4., 1)] {
                let g = w.groups().get(key).unwrap();
                let member = w.units().get_by_saved(SavedUnitId::new(id)).unwrap();
                assert_eq!(member.complex.mActiveGroup.unwrap(), key);
                assert_eq!(g.references, 2);
                assert_eq!(g.units, [member.key().unwrap()]);
                assert_eq!(g.fields.mIsQueued, id == B);
                assert!(g.fields.mMovesTogether);
                assert_eq!(goal_base_in(w, g.goal).unwrap().id, number);
                let point = location_goal_of_in(w, g.goal);
                assert_eq!(point.location, [x, 9., 0.]);
                assert!(point.forced_move && point.group_movement && point.should_face);
            }
            keys
        });
        for key in keys {
            store.update(|sim_world| group_obj::clear_goal(&mut GameGroups::for_owner(store), key, sim_world));
        }
        store.inspect(|w| assert!(w.goals().is_empty()));
    }
    assert_eq!(save(&source), save(&installed));
    source.update(|w| {
        let id = w.units().id_by_saved(SavedUnitId::new(B)).unwrap();
        w.units_mut().get_mut(id).unwrap().complex.mActiveGroup = None;
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "unlinked active member");
    });
}

#[test]
fn finished_groups_retain_once_until_promoted_members_are_released() {
    use ee_sim::units::{
        group_host::GameGroups,
        group_obj,
        player_roster::remove_killed_units,
        player_units::{add_pending_units, release_pending_units},
    };
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    issue_movement_groups(&source);
    let owner = source.inspect(|w| w.player_handle(slot()));
    source.update(|sim_world| {
        add_pending_units(&source, ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(), false, false, sim_world)
    });
    let [first, second] = source.update(|w| {
        let lists = w.player(slot()).unwrap().group_lists.as_ref().unwrap();
        let [a, b] = [lists.running[0], lists.running[1]];
        w.player_mut(slot()).unwrap().group_lists.as_mut().unwrap().pending[0] = a;
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "inconsistent pending group promotion");
        w.player_mut(slot()).unwrap().group_lists.as_mut().unwrap().pending[0] = b;
        w.groups_mut().get_mut(b).unwrap().destinations.insert(A, [1., 2., 3.]);
        assert_eq!(UnitArchive::capture(w).unwrap_err(), "invalid active order");
        let reserved = &mut w.groups_mut().get_mut(b).unwrap().destinations;
        reserved.remove(&A);
        reserved.insert(B, [3., 5., 7.]);
        [a, b]
    });
    for key in [second, first] {
        source.update(|sim_world| group_obj::finish(&mut GameGroups::for_owner(&source), key, sim_world));
    }
    let bytes = save(&source);
    let snapshot = UnitArchive::decode(&bytes).unwrap();
    let mut dest = empty();
    snapshot.install(&mut dest).unwrap();
    let installed = WorldStore::new(dest);
    let restored = registered();
    for store in [&source, &installed, &restored] {
        store.update(|w| snapshot.restore(w)).unwrap();
        assert_eq!(save(store), bytes);
        check(store, [vec![A, B], vec![], vec![]], [4, 4]);
        let (owner, keys) = store.inspect(|w| {
            let lists = w.player(slot()).unwrap().group_lists.as_ref().unwrap();
            let [a, b] = [lists.running[0], lists.running[1]];
            assert_eq!(lists.pending, [b]);
            assert_eq!(lists.finished, [b, a]);
            assert_eq!(group_obj::destinations(w, b), [(B, [3., 5., 7.])]);
            for key in [a, b] {
                let g = w.groups().get(key).unwrap();
                assert_eq!(g.references, 3);
                assert!(g.fields.mIsFinished);
                assert_eq!(g.goal, None);
            }
            (w.player_handle(slot()), [a, b])
        });
        store.update(|sim_world| {
            release_pending_units(store, ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(), sim_world)
        });
        store.update(|sim_world| {
            remove_killed_units(store, ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(), sim_world)
        });
        store.inspect(|w| {
            let lists = w.player(slot()).unwrap().group_lists.as_ref().unwrap();
            assert!(lists.pending.is_empty() && lists.running.is_empty() && lists.finished.is_empty());
            for key in keys {
                assert!(w.groups().get(key).is_none());
            }
            for id in [A, B] {
                assert!(w.units().get_by_saved(SavedUnitId::new(id)).unwrap().complex.mActiveGroup.is_none());
            }
            assert!(w.goals().is_empty());
        });
        check(store, [vec![A, B], vec![], vec![]], [3, 3]);
        // Retirement does not rewind the goal sequence.
        store.inspect(|w| assert_eq!(w.goal_counter(), 2));
    }
    assert_eq!(save(&source), save(&installed));
    assert_eq!(save(&source), save(&restored));
}

#[path = "support/route.rs"]
mod route;

#[test]
fn partially_expanded_group_paths_resume_in_manager_order_with_or_without_weather() {
    use ee_sim::{
        app::storm::{new_fields, StormRoute, StormSchedule, StormState, STORM_RAIN},
        astar::request::{self, EePathAsgFlags},
        units::{
            group_host::GameGroups,
            group_obj::{self, GroupHost, PathRequest, PathWork},
            tick_driver::{
                offline::{MatchArchive, MatchSections, MatchUnits, Server},
                WeatherManager,
            },
        },
        world::Map,
    };
    fn session() -> WorldStore {
        let store = registered();
        store.update(|w| {
            let mut map = Box::new(Map::new(1.));
            map.rts.mSize = 12;
            map.reserve_tiles(144);
            map.reset_grid(144);
            for y in 0..12 {
                for x in 0..12 {
                    let (index, _) = map.take_next_tile(0.).unwrap();
                    map.set_grid_slot(x, y, Some(index));
                }
            }
            w.install_map(map);
            w.set_standalone_rate(3, 1.5);
        });
        route::install(&store, false);
        store.update(|sim_world| update_active_units(&store, sim_world));
        drop(store.update(World::take_outputs));
        store
    }
    fn group(store: &WorldStore, id: u32) -> u64 {
        store.inspect(|w| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().complex.mActiveGroup.unwrap().to_raw())
    }
    fn search(store: &WorldStore) -> Option<PathRequestId> {
        store.update(|sim_world| {
            request::request_path(
                store,
                1,
                (0, 0),
                (11, 11),
                &EePathAsgFlags { player: 1, flags: [true; 17] },
                1,
                500,
                None,
                false,
                sim_world,
            )
        })
    }
    fn archive(store: &WorldStore, server: &Server) -> Vec<u8> {
        store.update(|w| drop(w.take_outputs()));
        MatchArchive::save(
            store,
            server,
            MatchSections { units: MatchUnits::All, round: None, ai: false, terrain: false },
        )
        .unwrap()
    }
    for with_weather in [false, true] {
        let source = session();
        // Only the source starts a projectile store. Restoration installs
        // the saved store and its shared effect sequence on fresh targets.
        source.update(World::start_offline_projectiles);
        issue_movement_groups(&source);
        // Consume an ID first. A reload must not allocate this sequence again.
        {
            let pending = search(&source);
            source.update(|sim_world| request::cancel_and_release(&source, pending.unwrap(), sim_world))
        };
        let mut server = Server::default();
        for id in [B, A] {
            let g = group(&source, id);
            let reply =
                PathWork::Reply(PathRequest { path: search(&source), unit_ids: vec![id as i32], ..Default::default() });
            assert!(source.update(|sim_world| GameGroups::for_owner(&source)
                .prepare_path(ee_sim::ids::GroupId::from_raw(g).expect("group key"), reply, None, sim_world)
                .is_none()));
            if with_weather && id == B {
                source.update(|world| world.storms.install_manager(weather_key(7)));
                let mut rain = StormState {
                    fields: new_fields(STORM_RAIN),
                    route: StormRoute { start: [0, 0], goal: [11, 11] },
                    ..Default::default()
                };
                let footprint = source.update(|sim_world| rain.route.footprint(&source, STORM_RAIN.into(), sim_world));
                source.update(|sim_world| rain.begin(&source, footprint.tiles, sim_world));
                source.update(|world| world.storms.add_state(weather_key(7), footprint.handle as usize, rain));
                server.weather =
                    Some(WeatherManager::Installed { manager: weather_key(7), schedule: StormSchedule::default() });
            }
        }
        route::advance(&source);
        source.inspect(|w| assert!(UnitArchive::capture(w).is_err()));
        let saved = archive(&source, &server);
        let snap = MatchArchive::decode(&saved).unwrap();
        let loaded = session();
        loaded.update(|w| snap.units.as_ref().unwrap().restore(w)).unwrap();
        let restored = snap
            .restore_turn(&loaded, with_weather.then_some((weather_key(8), StormSchedule::default().max_storms)))
            .unwrap();
        assert_eq!(saved, archive(&loaded, &restored));
        for _ in 0..16 {
            route::advance(&source);
            route::advance(&loaded);
            assert_eq!(archive(&source, &server), archive(&loaded, &restored));
        }
        let completed = archive(&source, &server);
        let snap = MatchArchive::decode(&completed).unwrap();
        let ready = session();
        ready.update(|w| snap.units.as_ref().unwrap().restore(w)).unwrap();
        snap.restore_turn(&ready, with_weather.then_some((weather_key(9), StormSchedule::default().max_storms)))
            .unwrap();
        for id in [A, B] {
            let paths = [&source, &loaded, &ready].map(|store| {
                let g = group(store, id);
                store.update(|w| {
                    let key =
                        group_obj::find_path_request(w, ee_sim::ids::GroupId::from_raw(g).expect("group key"), id)
                            .unwrap();
                    let path = w.groups_mut().get_raw_mut(g).unwrap().requests.remove(&key).unwrap().path;
                    (key, request::take_completed(w, path.unwrap()).unwrap())
                })
            });
            assert_eq!(paths[0], paths[1]);
            assert_eq!(paths[0], paths[2]);
            assert!(paths[0].1.len() > 90);
        }
    }
}

#[test]
fn exploration_group_and_member_keep_independent_searches_and_script_ownership() {
    use ee_sim::{
        ids::ActionHandle,
        unit_ids::EEUnitCategory,
        units::{
            goal_calls, goal_obj,
            goals::{grow_unit_goal_queues, unit_set_goal_in, QueueEntry},
            group::EE_MOVEMENT_LAND,
            group_host::GameGroups,
            group_obj::{self, GroupHost, GroupList},
            pm,
            rust_goal::{EeUnitsGoalIo, GoalAction},
            script,
        },
        world::group::GroupKind,
    };
    fn configured() -> World {
        let mut world = empty();
        let mut script = Box::<script::Script>::default();
        let action = script::action_id(b"FindUnexploredArea");
        script.actions.insert(action, Box::new(script::Action::new(action as u32)));
        script::link(&mut script);
        let installed = script.install(&mut world, b"explorer");
        let class = world.unit_classes_mut().get_mut(CLASS).unwrap();
        class.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen as u32;
        class.fields.mDomains = EE_MOVEMENT_LAND;
        class.links.mAIScript = installed;
        class.links.mPhysicsModel = Some(pm::Kind::Land);
        world
    }
    let source = registered_pair(configured(), CLASS);
    source.update(|sim_world| update_active_units(&source, sim_world));
    let (owner, actor) = source.update(|w| {
        let actor = w.units().get_by_saved(SavedUnitId::new(A)).unwrap().as_handle();
        grow_unit_goal_queues(w.units_mut().get_by_handle_mut(actor).unwrap(), 1);
        (w.player_handle(slot()), actor)
    });
    // Reproduce the group plan and cloned order issued by scenario task 7.
    let mut host = GameGroups::for_owner(&source);
    let group = source
        .update(|sim_world| group_obj::new(&mut host, GroupKind::Active, PlayerHandle::from_u64(owner), 0, sim_world));
    source.update(|sim_world| {
        host.player_groups_push(
            ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(),
            GroupList::Pending,
            group,
            sim_world,
        )
    });
    source.update(|sim_world| {
        group_obj::add_member(&mut host, group, ee_sim::ids::UnitHandle::from_u64(actor).unwrap(), false, sim_world)
    });
    let plan = source.update(|sim_world| goal_calls::explore_in(&source, true, sim_world));
    source.update(|sim_world| group_obj::set_goal(&mut host, group, Some(plan), false, sim_world));
    let member = source.update(|sim_world| goal_obj::clone_goal_in(&source, plan, sim_world));
    source
        .update(|sim_world| unit_set_goal_in(&source, actor, QueueEntry { goal: member, index: 0 }, false, sim_world));
    let action = script::action_id(b"FindUnexploredArea");
    source.update(|w| {
        w.groups_mut().get_mut(group).unwrap().fields.mAction = action;
        let command = script::class_action(w, w.class(CLASS).unwrap(), action);
        let cx = &mut w.units_mut().get_by_handle_mut(actor).unwrap().complex;
        cx.mCommand = Some(ActionHandle::from_u64(command).unwrap());
        cx.mIsDetachedFromAI = true;
        cx.mIsDeletable = true;
    });
    for (goal, x, y) in [(Some(plan), 3, 8), (member, 9, 11)] {
        let mut io = EeUnitsGoalIo::default();
        io.i[0] = x;
        io.i[1] = y;
        source.update(|sim_world| {
            goal_obj::invoke_io_in(
                &source,
                goal,
                GoalAction::ExploreSetTile,
                ee_sim::units::rust_goal::GoalArgs::None,
                &mut io,
                sim_world,
            )
        });
    }

    let bytes = save(&source);
    let snapshot = UnitArchive::decode(&bytes).unwrap();
    let mut dest = configured();
    snapshot.install(&mut dest).unwrap();
    snapshot.restore(&mut dest).unwrap();
    let restored = WorldStore::new(dest);
    assert_eq!(save(&restored), bytes);
    check(&restored, [vec![A, B], vec![], vec![]], [4, 3]);
    let (group_goal, unit_goal) = restored.inspect(|w| {
        let actor = w.units().get_by_saved(SavedUnitId::new(A)).unwrap();
        let cx = &actor.complex;
        assert!(cx.mIsDetachedFromAI && cx.mIsDeletable);
        assert_eq!(cx.mCommand, ActionHandle::from_u64(script::class_action(w, w.class(CLASS).unwrap(), action)));
        let key = w.player(slot()).unwrap().group_lists.as_ref().unwrap().pending[0];
        let group = w.groups().get(key).unwrap();
        assert_eq!(group.fields.mAction, action);
        (group.goal, actor.owned_goal_queue(0).unwrap().goal(0).unwrap())
    });
    assert_ne!(group_goal, unit_goal);
    for (goal, expected) in [(group_goal, [3, 8]), (unit_goal, [9, 11])] {
        let mut io = EeUnitsGoalIo::default();
        restored.update(|sim_world| {
            goal_obj::invoke_io_in(
                &restored,
                goal,
                GoalAction::ExploreTile,
                ee_sim::units::rust_goal::GoalArgs::None,
                &mut io,
                sim_world,
            )
        });
        assert_eq!([io.i[0], io.i[1]], expected);
    }
}

#[test]
fn herd_territories_rebind_in_order_and_leader_and_prey_retain_independently() {
    use ee_data::tables::{EeDataAnimalFields, SimulationData};
    use ee_sim::{
        astar::{cm_host, cm_io, continent_grid::TilePoint, world_view::install_manager},
        cp::herd::NO_UNIT,
        ids::HerdHandle,
        units::player_lists::PlayerList,
    };
    fn habitat(radius: i32) -> World {
        let mut world = empty();
        let mut data = SimulationData::default();
        data.animals.push((EeDataAnimalFields { mHerdRadius: radius, mHasLeader: true, ..Default::default() }, 0));
        world.install_data(data.into());
        world.unit_classes_mut().get_mut(CLASS).unwrap().fields.mAnimalID = 0;
        install_manager(&mut world).last_serial = 75;
        world
    }

    let source = registered_pair(habitat(5), CLASS);
    let (old, territory) = source.update(|world| {
        world.area_ids.herd = 37;
        let owner = world.player_handle(slot());
        let (_, first) = world.areas_mut().alloc_herd(9);
        let (_, other) = world.areas_mut().alloc_herd(9);
        for (h, number) in [(first, 21), (other, 13)] {
            let herd = world.areas_mut().herd_fields_mut(h).unwrap();
            herd.mID = number;
            herd.mPlayer = owner;
            herd.mAnimal = 1;
            herd.mIsActive = true;
            herd.mLeader = NO_UNIT;
            herd.mTarget = NO_UNIT;
            herd.mRadiusSquared = 25;
            herd.mHuntTime = 114;
            herd.mGrazeAreaID = 75;
            herd.mMaxUnits = 9;
            herd.mBirthTimer = 54321;
            herd.mBounds2.mTop = -2;
        }
        let herd = world.areas_mut().herd_fields_mut(first).unwrap();
        herd.mLists.units = vec![A, B];
        herd.mLeader = B;
        herd.mTarget = A;
        for id in [A, B] {
            let key = world.units().id_by_saved(SavedUnitId::new(id)).unwrap();
            world.units_mut().get_mut(key).unwrap().complex.mHerd = Some(first);
            world.units_mut().add_holder(key);
            world.units_mut().add_holder(key);
        }
        world.player_mut(slot()).unwrap().lists.get_or_insert_with(Default::default)[PlayerList::Herds] =
            vec![first.raw_u64(), other.raw_u64()];
        cm_host::area_create_in(
            world,
            first,
            &[TilePoint { x: 1, y: 1 }, TilePoint { x: 2, y: 1 }, TilePoint { x: 1, y: 2 }],
        );
        let mut territory = cm_io::area_bytes(world, first);
        territory[..4].copy_from_slice(&75u32.to_le_bytes());
        assert!(cm_io::read_area_bytes_in(world, first, &territory));
        let manager = install_manager(world);
        manager.last_serial = 75;
        manager.tables_mut().add_area(75, first);
        (first.raw_u64(), territory)
    });
    let bytes = save(&source);
    assert_eq!(&bytes[..4], b"EEUK");
    assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut corrupt = bytes.clone();
    let offset = bytes.windows(territory.len()).position(|w| w == territory).unwrap();
    corrupt[offset + 4] = 5; // a town cannot supply the herd's territory
    assert!(UnitArchive::decode(&corrupt).is_err());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut wrong = habitat(6);
    assert!(archive.install(&mut wrong).is_err());
    assert!(wrong.units().is_empty());
    assert_eq!(wrong.areas().herd_count(), 0);
    let mut occupied = habitat(5);
    install_manager(&mut occupied).tables_mut().add_area(75, ee_sim::ids::AreaHandle::from_raw(99).unwrap());
    assert!(archive.install(&mut occupied).is_err());
    assert!(occupied.units().is_empty());
    // Two worlds number their herds alike, so a destination leaves out the first serials.
    let destination = || {
        let mut world = habitat(5);
        world.skip_handles(9);
        world
    };
    let mut fresh = destination();
    archive.install(&mut fresh).unwrap();
    let installed = WorldStore::new(fresh);
    let restored = registered_pair(destination(), CLASS);
    for target in [&installed, &restored] {
        target.update(|w| archive.restore(w)).unwrap();
        target.update(|w| archive.restore(w)).unwrap();
        check(target, [vec![], vec![A, B], vec![]], [4, 4]);
        target.inspect(|world| {
            let handles = &world.player(slot()).unwrap().lists.as_deref().unwrap()[PlayerList::Herds];
            assert_eq!(handles.len(), 2);
            assert_ne!(handles[0], old);
            assert_eq!(world.area_ids.herd, 37);
            assert_eq!(cm_io::area_bytes(world, handles[0]), territory);
            let first = world.areas().herd_fields(handles[0]).unwrap();
            assert_eq!((first.mID, world.areas().herd_fields(handles[1]).unwrap().mID), (21, 13));
            assert_eq!(first.mPlayer, world.player_handle(slot()));
            assert_eq!((first.mLeader, first.mTarget), (B, A));
            assert_eq!(first.mLists.units, [A, B]);
            for id in [A, B] {
                let unit = world.units().get_by_saved(SavedUnitId::new(id)).unwrap();
                assert_eq!(unit.complex.mHerd, HerdHandle::from_u64(handles[0]));
            }
        });
        assert_eq!(save(target), bytes);
    }
    source.update(|w| {
        let key = w.units().id_by_saved(SavedUnitId::new(A)).unwrap();
        w.units_mut().release_holder(key);
        assert!(UnitArchive::capture(w).is_err());
        w.units_mut().add_holder(key);
        w.units_mut().get_mut(key).unwrap().complex.mHerd = None;
        assert!(UnitArchive::capture(w).is_err());
    });
}

#[test]
fn group_gather_rebinds_two_holds_on_the_same_farm_and_releases_both() {
    use ee_sim::{
        units::{
            gather::gather_units_in,
            goal_calls,
            group_host::GameGroups,
            group_obj::{self, GroupHost, GroupList},
        },
        world::group::GroupKind,
    };
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    let (owner, [actor, farm]) = source.inspect(|w| {
        (w.player_handle(slot()), [A, B].map(|id| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().as_handle()))
    });
    let mut host = GameGroups::for_owner(&source);
    let group = source
        .update(|sim_world| group_obj::new(&mut host, GroupKind::Active, PlayerHandle::from_u64(owner), 0, sim_world));
    source.update(|sim_world| {
        group_obj::add_member(&mut host, group, ee_sim::ids::UnitHandle::from_u64(actor).unwrap(), false, sim_world)
    });
    let goal = source.update(|sim_world| {
        goal_calls::gather_in(
            &source,
            true,
            ee_sim::ids::UnitHandle::from_u64(farm),
            ee_sim::ids::UnitHandle::from_u64(farm),
            sim_world,
        )
    });
    source.update(|sim_world| group_obj::set_goal(&mut host, group, Some(goal), false, sim_world));
    source.update(|sim_world| {
        host.player_groups_push(
            ee_sim::ids::PlayerHandle::from_u64(owner).unwrap(),
            GroupList::Pending,
            group,
            sim_world,
        )
    });
    let bytes = save(&source);
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = empty();
    archive.install(&mut dest).unwrap();
    let installed = WorldStore::new(dest);
    for store in [&source, &installed] {
        store.update(|w| archive.restore(w)).unwrap();
        assert_eq!(save(store), bytes);
        check(store, [vec![A, B], vec![], vec![]], [4, 5]);
        let key = store.inspect(|w| {
            let key = w.player(slot()).unwrap().group_lists.as_ref().unwrap().pending[0];
            let farm = w.units().get_by_saved(SavedUnitId::new(B)).unwrap().as_handle();
            let goal = w.groups().get(key).unwrap().goal;
            assert_eq!(
                gather_units_in(w, goal),
                (ee_sim::ids::UnitHandle::from_u64(farm), ee_sim::ids::UnitHandle::from_u64(farm))
            );
            key
        });
        store.update(|sim_world| group_obj::clear_goal(&mut GameGroups::for_owner(store), key, sim_world));
        check(store, [vec![A, B], vec![], vec![]], [4, 3]);
    }
}

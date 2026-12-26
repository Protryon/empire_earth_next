//! Use production registration and queue transfers. The temporary creator
//! references are released before saving, leaving only roster and list holds.
use ee_data::known;
use ee_sim::astar::kinds::{AreaType, MachineType};
use ee_sim::ids::PathRequestId;
use ee_sim::unit_ids::Domains;
use ee_sim::{
    app::{
        active::{update_active_units, StepList},
        active_ffi::{active_list_in, queue_unit_in, set_active_in},
    },
    ids::{ClassId, PlayerId, SavedUnitId},
    units::{
        kinds::ObjectKind,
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
    class.fields.is_complex = 1;
    class.fields.unit_type = ClassId::new(91);
    class.fields.is_inactive = false;
    w.unit_classes_mut().insert(CLASS, class);
    w
}

fn registered() -> WorldStore {
    registered_pair(empty(), CLASS)
}

fn registered_pair(mut world: World, first_class: ClassId) -> WorldStore {
    let tree = world.tech_mut().new_tree();
    world.player_mut(slot()).unwrap().objects.technologies = Some(tree);
    let epoch = world.tech_mut().prepare_epoch(tree, 0);
    let citizen = world.tech_mut().prepare_node(epoch);
    world.tech_mut().node_data_mut(citizen).unwrap().fields.id = known::tech::CITIZEN;
    world.tech_mut().index_database_node(epoch, 0, citizen);
    let store = WorldStore::new(world);
    enlist_pair(&store, first_class);
    store
}

fn enlist(store: &WorldStore) {
    enlist_pair(store, CLASS);
}

/// Give the player two new units with these numbers.
fn enlist_pair(store: &WorldStore, first_class: ClassId) {
    let owner = store.inspect(|world| world.player_key(slot()));
    let actors = [A, B].map(|id| {
        let mut actor = Box::new(Unit::new(true));
        actor.rts.player = Some(slot());
        actor.rts.tile_xy = Some([1, 1]);
        actor.rts.is_valid = true;
        actor.rts.object_kind = ObjectKind::ComplexUnit;
        actor.rts.unit_id = id;
        actor.unit.unit_class = Some(if id == A { first_class } else { CLASS });
        actor.unit.hit_points = 100;
        store.update(|world| {
            let (key, handle) = world.units_mut().insert(actor, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            (key, handle)
        })
    });
    let refs = refs_of(store, owner).unwrap();
    for (key, handle) in actors {
        with_ref(&refs, |p| store.update(|sim_world| p.add_unit(store, handle, true, sim_world)));
        store.update(|world| assert_eq!(world.units_mut().release_holder(key), Some(2)));
    }
}

fn check(store: &WorldStore, lists: [Vec<u32>; 3], holders: [u32; 2]) {
    store.inspect(|w| {
        assert_eq!(StepList::SAVE_ORDER.map(|kind| active_list_in(w, kind)), lists);
        assert_eq!([A, B].map(|id| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().reference_count), holders);
    });
}

fn queue(store: &WorldStore, id: u32, on: bool) {
    store.update(|world| {
        let handle = world.units().get_by_saved(SavedUnitId::new(id)).unwrap().key().unwrap();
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

/// A person who takes a computer player's seat in a scenario gets a copy of its units, with their numbers.
#[test]
fn units_that_come_back_with_the_numbers_of_the_dead_start_with_their_own_holders() {
    let store = registered();
    let player = store.inspect(|w| w.player_key(slot())).unwrap();
    store.update(|sim_world| ee_sim::units::player_roster::make_way(&store, player, sim_world));
    store.inspect(|w| assert!([A, B].iter().all(|&id| w.units().get_by_saved(SavedUnitId::new(id)).is_none())));
    enlist(&store);
    check(&store, [vec![], vec![A, B], vec![]], [2, 2]);
    store.update(|sim_world| update_active_units(&store, sim_world));
    check(&store, [vec![A, B], vec![], vec![]], [3, 3]);
}

/// The points of a town's patrol wait to join their player when the person's copy takes the player's place.
#[test]
fn a_unit_that_still_waits_to_join_its_player_dies_with_the_others() {
    let store = registered();
    let player = store.inspect(|w| w.player_key(slot())).unwrap();
    let mut point = Box::new(Unit::new(true));
    point.rts.player = Some(slot());
    point.rts.tile_xy = Some([1, 1]);
    point.rts.is_valid = true;
    point.rts.object_kind = ObjectKind::ComplexUnit;
    point.rts.unit_id = u32::MAX;
    point.unit.unit_class = Some(CLASS);
    point.unit.hit_points = 100;
    let point = store.update(|world| {
        let (key, handle) = world.units_mut().insert(point, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        world.player_mut(slot()).unwrap().lists.as_mut().unwrap().pending.push(handle);
        handle
    });
    store.update(|sim_world| ee_sim::units::player_roster::make_way(&store, player, sim_world));
    store.inspect(|w| {
        assert!(w.units().get_by_handle(point).is_none_or(|unit| !unit.rts.is_valid));
        assert!(w.player(slot()).unwrap().lists.as_ref().unwrap().pending.is_empty());
    });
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
        units::{cu_body::game::Game, cu_cargo::load_cargo, pm},
    };
    const FORTRESS: ClassId = ClassId::new(8);
    fn configured() -> World {
        let mut world = empty();
        let worker = world.unit_classes_mut().get_mut(CLASS).unwrap();
        worker.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        worker.fields.weight = 2;
        worker.fields.domains = Domains::LAND;
        worker.links.physics_model = Some(pm::Kind::Land);
        let mut carrier = UnitClass::new();
        carrier.fields.is_complex = 1;
        carrier.fields.unit_type = ClassId::new(0x2a0);
        carrier.fields.category = EEUnitCategory::kUnitCategoryFortress;
        carrier.fields.transport_capacity = 5;
        world.unit_classes_mut().insert(FORTRESS, carrier);
        world
    }
    let source = registered_pair(configured(), FORTRESS);
    source.update(|sim_world| update_active_units(&source, sim_world));
    let [fortress, worker] = source.update(|world| {
        let key = world.units().id_by_saved(SavedUnitId::new(A)).unwrap();
        world.units_mut().get_mut(key).unwrap().complex.cargo_room = 5;
        [A, B].map(|id| world.units().get_by_saved(SavedUnitId::new(id)).unwrap().key().unwrap())
    });
    assert_eq!(
        source.update(|sim_world| load_cargo(
            &mut Game::for_owner(&source),
            Some(fortress),
            Some(worker),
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
            assert_eq!(hold.cargo_room, 3);
            assert_eq!(hold.cargo, [Some(passenger)]);
            let unit = world.units().get(passenger).unwrap();
            assert_eq!(unit.complex.container, Some(carrier));
            let records = &world.player(slot()).unwrap().lists.as_ref().unwrap().off_map;
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].unit.live(), unit.key());
            assert_eq!(records[0].location, [1, 1]);
            assert_eq!(records[0].reason, 6);
        });
    }
    let bytes = save(&source);
    assert_eq!(bytes, save(&restored));
    // The passenger has no tile, also where the checkpoint is read.
    let mut later = configured();
    UnitArchive::decode(&bytes).unwrap().install(&mut later).unwrap();
    let tile = |world: &World| world.units().get_by_saved(SavedUnitId::new(B)).unwrap().rts.tile_xy;
    assert_eq!([source.inspect(tile), tile(&later)], [None; 2]);
}

#[test]
fn saved_and_network_selections_resume_shared_formation_orders() {
    use ee_sim::{
        formations::{
            units::{formation_fields_in, formation_fields_mut_in},
            FormationKind,
        },
        message_ids::GameMessageKind,
        netmsg::{
            batch::FastSelection,
            bodies::{AcceptedCommand, AcceptedSelection, Record},
            records::{record_member, EE_NETMSG_RECORD_BYTES},
        },
        units::placement::link_in,
    };
    const SELECT: GameMessageKind = GameMessageKind::SelectTheseUnits;
    const SAVE: GameMessageKind = GameMessageKind::SavedGroupCreate;
    const RECALL: GameMessageKind = GameMessageKind::SavedGroupSelect;
    const FORM: GameMessageKind = GameMessageKind::ChangeFormation;
    fn select(store: &WorldStore, kind: GameMessageKind, id: u32) {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        if kind != SELECT {
            fields[record_member(kind, 1).unwrap().offset] = 3;
        }
        store.update(|sim_world| {
            AcceptedSelection::decode(1, kind, &mut fields, &id.to_le_bytes(), false).unwrap().apply(store, sim_world)
        });
    }
    fn formation(store: &WorldStore, kind: FormationKind) {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        Record::new(FORM, &mut fields).set_i32(1, kind as i32);
        let order = AcceptedCommand::decode(1, FORM, &mut fields).unwrap();
        store.update(|w| order.apply_in(w));
    }
    let source = registered();
    source.update(|sim_world| update_active_units(&source, sim_world));
    let sender = source.update(|w| {
        let mut after = ee_sim::world::unit::Before::Head;
        for id in [A, B] {
            let key = w.units().id_by_saved(SavedUnitId::new(id)).unwrap();
            let row = w.units_mut().get_mut(key).unwrap();
            row.rts.tile_node = Some(key);
            row.tile_node = Some(Default::default());
            let handle = row.key().unwrap();
            link_in(w, handle, after);
            after = ee_sim::world::unit::Before::Unit(handle);
        }
        w.player_key(slot()).unwrap()
    });
    let pristine = UnitArchive::decode(&save(&source)).unwrap();
    select(&source, SELECT, A);
    select(&source, SAVE, 0);
    select(&source, SELECT, B);
    select(&source, RECALL, 0);
    source.update(|sim_world| FastSelection::copy_local(&source, sender, sim_world));
    formation(&source, FormationKind::InwardCircle);
    source.update(|w| {
        let active = w.player(slot()).unwrap().objects.active_group;
        let handle = w.groups().get(active).unwrap().formation;
        let f = formation_fields_mut_in(w, handle);
        f.center = [5., 7., 11.];
        f.min_radius = 2.5;
    });
    let bytes = save(&source);
    assert!(bytes.starts_with(b"EEU9"));
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut wrong = empty();
    wrong.unit_classes_mut().get_mut(CLASS).unwrap().fields.kind_flags = ee_sim::unit_ids::UnitKinds::from_bits(0x55);
    assert_eq!(archive.install(&mut wrong), Err("changed selection flags"));
    assert_eq!(wrong.player(slot()).unwrap().rts.unit_count, 0);
    let mut dest = empty();
    archive.install(&mut dest).unwrap();
    let restored = WorldStore::new(dest);
    for store in [&source, &restored] {
        store.update(|w| {
            archive.restore(w).unwrap();
            let p = &w.player(slot()).unwrap().objects;
            let hot = p.groups[3];
            let saved = w.groups().get(hot).unwrap();
            let member = w.units().get_by_saved(SavedUnitId::new(A)).unwrap();
            assert_eq!(saved.units, [member.key().unwrap()]);
            for key in [p.active_group, p.selected_group] {
                let g = w.groups().get(key.unwrap()).unwrap();
                assert_eq!(g.saved_group, ee_sim::world::group::HotKeyLink::Group(hot.unwrap()));
                assert_eq!(g.units, saved.units);
                assert_eq!(g.type_counts.get(&ClassId::new(91)), Some(&1));
            }
            let active = w.groups().get(p.active_group).unwrap();
            assert_eq!(active.formation, saved.formation);
            let f = formation_fields_in(w, active.formation);
            assert_eq!((f.kind, f.center, f.min_radius), (FormationKind::InwardCircle, [5., 7., 11.], 2.5));
        });
        assert_eq!(save(store), bytes);
        check(store, [vec![A, B], vec![], vec![]], [6, 3]);
        formation(store, FormationKind::StaggeredLine);
        select(store, SELECT, B);
        select(store, RECALL, 0);
        store.inspect(|w| {
            let p = &w.player(slot()).unwrap().objects;
            let active = w.groups().get(p.active_group).unwrap();
            assert_eq!(formation_fields_in(w, active.formation).kind, FormationKind::StaggeredLine);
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
    let owner = source.inspect(|w| w.player_key(slot()));
    let mut host = GameGroups::for_owner(source);
    // Allocate the pending group first so restore must rebind both goals
    // and memberships by identity, even with the same initial arena size.
    for (id, list, x) in [(B, GroupList::Pending, 4.), (A, GroupList::Running, 7.)] {
        let unit = source.inspect(|w| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().key().unwrap());
        let group = source.update(|sim_world| group_obj::new(&mut host, GroupKind::Active, owner, 0, sim_world));
        source.update(|sim_world| group_obj::add_member(&mut host, group, unit, false, sim_world));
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
        source.update(|sim_world| host.player_groups_push(owner.unwrap(), list, group, sim_world));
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
                assert_eq!(member.complex.active_group.unwrap(), key);
                assert_eq!(g.references, 2);
                assert_eq!(g.units, [member.key().unwrap()]);
                assert_eq!(g.fields.is_queued, id == B);
                assert!(g.fields.moves_together);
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
        w.units_mut().get_mut(id).unwrap().complex.active_group = None;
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
    let owner = source.inspect(|w| w.player_key(slot()).unwrap());
    source.update(|sim_world| add_pending_units(&source, owner, false, false, sim_world));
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
                assert!(g.fields.is_finished);
                assert_eq!(g.goal, None);
            }
            (w.player_key(slot()), [a, b])
        });
        store.update(|sim_world| release_pending_units(store, owner.unwrap(), sim_world));
        store.update(|sim_world| remove_killed_units(store, owner.unwrap(), sim_world));
        store.inspect(|w| {
            let lists = w.player(slot()).unwrap().group_lists.as_ref().unwrap();
            assert!(lists.pending.is_empty() && lists.running.is_empty() && lists.finished.is_empty());
            for key in keys {
                assert!(w.groups().get(key).is_none());
            }
            for id in [A, B] {
                assert!(w.units().get_by_saved(SavedUnitId::new(id)).unwrap().complex.active_group.is_none());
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
        app::storm::{new_fields, StormKind, StormRoute, StormSchedule, StormState},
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
            map.rts.size = 12;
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
    fn group(store: &WorldStore, id: u32) -> ee_sim::ids::GroupId {
        store.inspect(|w| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().complex.active_group.unwrap())
    }
    fn search(store: &WorldStore) -> Option<PathRequestId> {
        store.update(|sim_world| {
            ee_sim::astar::pm::call(
                store,
                ee_sim::astar::pm::PathCall::RequestPath {
                    player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                    from: (0, 0),
                    to: (11, 11),
                    flags: EePathAsgFlags { player: 1, flags: [true; 17] },
                    kind: MachineType::LAND,
                    revs: 500,
                    modifier: None,
                    unlimited: false,
                },
                sim_world,
            )
            .request()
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
            assert!(source
                .update(|sim_world| GameGroups::for_owner(&source).prepare_path(g, reply, None, sim_world).is_none()));
            if with_weather && id == B {
                source.update(|world| world.storms.install_manager(weather_key(7)));
                let mut rain = StormState {
                    fields: new_fields(StormKind::Rain),
                    route: StormRoute { start: [0, 0], goal: [11, 11] },
                    ..Default::default()
                };
                let footprint =
                    source.update(|sim_world| rain.route.footprint(&source, StormKind::Rain.into(), sim_world));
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
                    let key = group_obj::find_path_request(w, g, id).unwrap();
                    let path = w.groups_mut().get_mut(g).unwrap().requests.remove(&key).unwrap().path;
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
        unit_ids::EEUnitCategory,
        units::{
            goal_calls, goal_obj,
            goals::{grow_unit_goal_queues, unit_set_goal_in, QueueEntry},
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
        script.actions.insert(action, Box::new(script::Action::new(action)));
        script::link(&mut script);
        let installed = script.install(&mut world, b"explorer");
        let class = world.unit_classes_mut().get_mut(CLASS).unwrap();
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        class.fields.domains = Domains::LAND;
        class.links.ai_script = Some(installed);
        class.links.physics_model = Some(pm::Kind::Land);
        world
    }
    let source = registered_pair(configured(), CLASS);
    source.update(|sim_world| update_active_units(&source, sim_world));
    let (owner, actor) = source.update(|w| {
        let actor = w.units().get_by_saved(SavedUnitId::new(A)).unwrap().key().unwrap();
        grow_unit_goal_queues(w.units_mut().get_by_handle_mut(actor).unwrap(), 1);
        (w.player_key(slot()), actor)
    });
    // Reproduce the group plan and cloned order issued by scenario task 7.
    let mut host = GameGroups::for_owner(&source);
    let group = source.update(|sim_world| group_obj::new(&mut host, GroupKind::Active, owner, 0, sim_world));
    source.update(|sim_world| host.player_groups_push(owner.unwrap(), GroupList::Pending, group, sim_world));
    source.update(|sim_world| group_obj::add_member(&mut host, group, actor, false, sim_world));
    let plan = source.update(|sim_world| goal_calls::explore_in(&source, true, sim_world));
    source.update(|sim_world| group_obj::set_goal(&mut host, group, Some(plan), false, sim_world));
    let member = source.update(|sim_world| goal_obj::clone_goal_in(&source, plan, sim_world));
    source
        .update(|sim_world| unit_set_goal_in(&source, actor, QueueEntry { goal: member, index: 0 }, false, sim_world));
    let action = script::action_id(b"FindUnexploredArea");
    source.update(|w| {
        w.groups_mut().get_mut(group).unwrap().fields.action = action;
        let command = script::class_action(w, w.class(CLASS).unwrap(), action);
        let cx = &mut w.units_mut().get_by_handle_mut(actor).unwrap().complex;
        cx.command = Some(command.unwrap());
        cx.is_detached_from_ai = true;
        cx.is_deletable = true;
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
        assert!(cx.is_detached_from_ai && cx.is_deletable);
        assert_eq!(cx.command, script::class_action(w, w.class(CLASS).unwrap(), action));
        let key = w.player(slot()).unwrap().group_lists.as_ref().unwrap().pending[0];
        let group = w.groups().get(key).unwrap();
        assert_eq!(group.fields.action, action);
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
    use ee_sim::astar::{cm_host, cm_io, continent_grid::TilePoint, world_view::install_manager};
    fn habitat(radius: i32) -> World {
        let mut world = empty();
        let mut data = SimulationData::default();
        data.animals.push((EeDataAnimalFields { herd_radius: radius, has_leader: true, ..Default::default() }, 0));
        world.install_data(data.into());
        world.unit_classes_mut().get_mut(CLASS).unwrap().fields.animal_id = 0;
        install_manager(&mut world).last_serial = 75;
        world
    }

    let source = registered_pair(habitat(5), CLASS);
    let (old, territory) = source.update(|world| {
        world.area_ids.herd = 37;
        let owner = ee_sim::units::obj_fields::ImageLink::to(world.player_key(slot()));
        let (_, first) = world.areas_mut().alloc_herd(AreaType::Herd);
        let (_, other) = world.areas_mut().alloc_herd(AreaType::Herd);
        for (h, number) in [(first, 21), (other, 13)] {
            let herd = world.areas_mut().herd_fields_mut(h).unwrap();
            herd.id = number;
            herd.player = owner;
            herd.animal = 1;
            herd.is_active = true;
            herd.leader = None;
            herd.target = None;
            herd.radius_squared = 25;
            herd.hunt_time = 114;
            herd.graze_area_id = 75;
            herd.max_units = 9;
            herd.birth_timer = 54321;
            herd.bounds2.top = -2;
        }
        let herd = world.areas_mut().herd_fields_mut(first).unwrap();
        herd.lists.units = vec![Some(SavedUnitId::new(A)), Some(SavedUnitId::new(B))];
        herd.leader = Some(SavedUnitId::new(B));
        herd.target = Some(SavedUnitId::new(A));
        for id in [A, B] {
            let key = world.units().id_by_saved(SavedUnitId::new(id)).unwrap();
            world.units_mut().get_mut(key).unwrap().complex.herd = Some(first);
            world.units_mut().add_holder(key);
            world.units_mut().add_holder(key);
        }
        world.player_mut(slot()).unwrap().lists.get_or_insert_with(Default::default).herds =
            vec![Some(first), Some(other)];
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
        (first, territory)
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
            let handles = &world.player(slot()).unwrap().lists.as_deref().unwrap().herds;
            assert_eq!(handles.len(), 2);
            assert_ne!(handles[0], Some(old));
            assert_eq!(world.area_ids.herd, 37);
            assert_eq!(cm_io::area_bytes(world, handles[0]), territory);
            let first = world.areas().herd_fields(handles[0]).unwrap();
            assert_eq!((first.id, world.areas().herd_fields(handles[1]).unwrap().id), (21, 13));
            assert_eq!(first.player.live(), world.player_key(slot()));
            assert_eq!((first.leader, first.target), (Some(SavedUnitId::new(B)), Some(SavedUnitId::new(A))));
            assert_eq!(first.lists.units, [Some(SavedUnitId::new(A)), Some(SavedUnitId::new(B))]);
            for id in [A, B] {
                let unit = world.units().get_by_saved(SavedUnitId::new(id)).unwrap();
                assert_eq!(unit.complex.herd, handles[0]);
            }
        });
        assert_eq!(save(target), bytes);
    }
    source.update(|w| {
        let earlier = w.areas_mut().herd_fields_mut(old).unwrap().lists.units[0].take();
        assert!(UnitArchive::capture(w).is_err());
        w.areas_mut().herd_fields_mut(old).unwrap().lists.units[0] = earlier;
        assert!(UnitArchive::capture(w).is_ok());
        let key = w.units().id_by_saved(SavedUnitId::new(A)).unwrap();
        w.units_mut().release_holder(key);
        assert!(UnitArchive::capture(w).is_err());
        w.units_mut().add_holder(key);
        w.units_mut().get_mut(key).unwrap().complex.herd = None;
        assert!(UnitArchive::capture(w).is_err());
    });
}

#[test]
fn group_gather_can_be_the_last_holder_of_a_retired_tree() {
    use ee_sim::{
        units::{
            ffi::UnitLookup,
            goal_calls,
            group_host::GameGroups,
            group_obj::{self, GroupHost, GroupList},
        },
        world::{group::GroupKind, Map},
    };
    const TREE: ClassId = known::unit::TREE_09_SPRUCE;
    let tree = SavedUnitId::from_parts(slot(), 7);
    let content = |w: &mut World| {
        let mut class = UnitClass::new();
        class.fields.unit_type = TREE;
        class.fields.category = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryResource;
        w.unit_classes_mut().insert(TREE, class);
    };
    let source = registered();
    source.update(|w| update_active_units(&source, w));
    let (owner, actor, resource) = source.update(|w| {
        content(w);
        let mut u = Box::new(Unit::new(false));
        u.rts.player = Some(slot());
        u.rts.unit_id = tree.raw();
        u.rts.object_kind = ObjectKind::Unit;
        u.rts.tile_xy = Some([2, 1]);
        u.unit.unit_class = Some(TREE);
        u.unit.resource_type = ee_sim::game_ids::ResourceType::WOOD;
        let (_, resource) = w.units_mut().insert(u, false);
        (w.player_key(slot()), w.units().get_by_saved(SavedUnitId::new(A)).unwrap().key().unwrap(), resource)
    });
    let mut host = GameGroups::for_owner(&source);
    let group = source.update(|w| group_obj::new(&mut host, GroupKind::Active, owner, 0, w));
    source.update(|w| group_obj::add_member(&mut host, group, actor, false, w));
    let goal = source.update(|w| goal_calls::gather_in(&source, true, Some(resource), None, w));
    source.update(|w| group_obj::set_goal(&mut host, group, Some(goal), false, w));
    source.update(|w| host.player_groups_push(owner.unwrap(), GroupList::Pending, group, w));

    // Native load can keep the tree in the ID lookup after deletion.
    // Mark it in the file to exercise that state without a live index.
    let mut bytes = b"EEUX".to_vec();
    bytes.extend(save(&source));
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(tree.raw().to_le_bytes());
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = empty();
    content(&mut dest);
    let mut map = Box::new(Map::new(1.0));
    map.rts.size = 4;
    map.reserve_tiles(1);
    map.reset_grid(16);
    let (i, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(2, 1, Some(i));
    dest.install_map(map);
    archive.install(&mut dest).unwrap();
    let target = WorldStore::new(dest);
    target.update(|w| archive.restore(w)).unwrap();
    assert_eq!(save(&target), bytes);
    let group = target.inspect(|w| {
        let h = UnitLookup::Live.resolve_in(w, tree.raw()).unwrap();
        assert_eq!(w.units().get_by_handle(Some(h)).unwrap().reference_count, 1);
        assert!(w.units().id_by_saved(tree).is_none());
        w.player(slot()).unwrap().group_lists.as_ref().unwrap().pending[0]
    });
    target.update(|w| group_obj::clear_goal(&mut GameGroups::for_owner(&target), group, w));
    target.inspect(|w| assert!(UnitLookup::Live.resolve_in(w, tree.raw()).is_none()));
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
        (w.player_key(slot()), [A, B].map(|id| w.units().get_by_saved(SavedUnitId::new(id)).unwrap().key().unwrap()))
    });
    let mut host = GameGroups::for_owner(&source);
    let group = source.update(|sim_world| group_obj::new(&mut host, GroupKind::Active, owner, 0, sim_world));
    source.update(|sim_world| group_obj::add_member(&mut host, group, actor, false, sim_world));
    let goal = source.update(|sim_world| goal_calls::gather_in(&source, true, Some(farm), Some(farm), sim_world));
    source.update(|sim_world| group_obj::set_goal(&mut host, group, Some(goal), false, sim_world));
    source.update(|sim_world| host.player_groups_push(owner.unwrap(), GroupList::Pending, group, sim_world));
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
            let farm = w.units().get_by_saved(SavedUnitId::new(B)).unwrap().key().unwrap();
            let goal = w.groups().get(key).unwrap().goal;
            assert_eq!(gather_units_in(w, goal), (Some(farm), Some(farm)));
            key
        });
        store.update(|sim_world| group_obj::clear_goal(&mut GameGroups::for_owner(store), key, sim_world));
        check(store, [vec![A, B], vec![], vec![]], [4, 3]);
    }
}

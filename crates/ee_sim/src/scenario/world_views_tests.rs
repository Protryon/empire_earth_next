//! The world channel's view answers over the world views' fake objects (world/view_tests.rs' fixture).

use crate::scenario::host::ScenarioRead;

use super::*;
use crate::world::view_tests::{fixture, Fixture};

const SOLDIER: i64 = 0x0100_0002;
const TREE: i64 = 0x0100_0001;

/// Registers a live container unit matching `f.tree` in the global `World::units()` arena so `UnitView::container()`
/// resolves `f.soldier.complex.mContainer` through the real `UnitId` path; removes it on drop.
struct ArenaContainerGuard;

impl ArenaContainerGuard {
    fn install(f: &mut Fixture) -> Self {
        crate::scenario::world_views::write_world(|w| {
            w.units_mut().get_mut(f.soldier_id).unwrap().complex.mContainer = Some(f.tree_id);
        });
        Self
    }
}

#[test]
fn favorite_units_require_movement_and_air_and_sea_require_attack() {
    use crate::scenario::effect_types::Favorite::*;
    let mut fields = crate::world::unit_class_fields::EeUnitsUnitClassFields {
        mMaxVelocity: 1.,
        mCategory: EEUnitCategory::kUnitCategoryLandCitizen,
        ..Default::default()
    };
    assert!(favorite_eligible(Land, &fields));
    fields.mDomains = Domains::AIR;
    assert!(!favorite_eligible(Air, &fields));
    fields.mAttack = 1;
    assert!(favorite_eligible(Air, &fields));
    fields.mDomains = Domains::SEA;
    fields.mIsLandBuildingClass = true;
    assert!(favorite_eligible(Sea, &fields));
    fields.mIsProjectile = true;
    assert!(!favorite_eligible(Sea, &fields));
    fields.mIsProjectile = false;
    fields.mMaxVelocity = f32::NAN;
    assert!(!favorite_eligible(Sea, &fields));
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.mMaxVelocity = 1.;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let edit = ScenarioEdit::new(&mut world, None);
    assert_eq!(edit.favorite(Air, 1), None);
    assert_eq!(edit.favorite(Land, 1), Some(1));
    assert_eq!(edit.favorite(Sea, -1), None);
}

fn effect_target(f: &Fixture, handle: usize) -> EffectUnit {
    read_world(|world| effect_unit_in(world, Some(&WorldView::fixture(&f.world)), handle as u64)).unwrap()
}

#[test]
fn a_transport_is_identified_by_its_class() {
    let sim_world = &mut crate::World::new();
    let f = crate::world::view_tests::fixture_with_category(
        crate::unit_ids::EEUnitCategory::kUnitCategoryLandTransport,
        sim_world,
    );
    assert!(effect_target(&f, f.soldier_addr).transport);
}

#[test]
fn turn_eligibility_belongs_to_the_same_target_snapshot() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let id = write_world(|w| {
        let id = w.units().get(f.soldier_id).unwrap().unit.mComplexUnit.unwrap();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mMaxAngularVelocity = 1.;
        let stats = Some(w.register_upgrade(stats));
        let unit = w.units_mut().get_mut(id).unwrap();
        unit.unit.mStats = stats;
        unit.complex.mActiveGroup = None;
        id
    });
    let target = effect_target(&f, f.soldier_addr);
    write_world(|w| w.units_mut().get_mut(id).unwrap().unit.mStats = None);
    assert!(target.turns());
    assert!(!effect_target(&f, f.soldier_addr).turns());
}

#[test]
fn a_unit_s_values_by_id() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    write_world(|world| world.units_mut().get_mut(f.soldier_id).unwrap().complex.mContainer = None);
    // A complex unit without a container reports -1. A plain unit has no
    // complex record and follows the missing-field fallback instead.
    assert_eq!(effect_target(&f, f.soldier_addr).container, None);
    assert_eq!(read_world(|w| flare_tile(w, f.soldier_addr as u64)), Some((1, 1)));
    assert_eq!(read_world(|w| flare_tile(w, 0u64)), None);
    let _container = ArenaContainerGuard::install(&mut f);
    assert_eq!(read_world(|w| flare_tile(w, f.soldier_addr as u64)), Some((0, 0)));
    let u = effect_target(&f, f.soldier_addr);
    assert!(read_world(|world| effect_unit_in(world, Some(&WorldView::fixture(&f.world)), 0u64)).is_none());
    assert!(u.alive_complex() && u.damaged && u.on_tile);
    assert_eq!(u.hit_points, 90);
    assert_eq!(u.tile, (1, 1));
    assert_eq!((u.player, u.player_index), (1, 1));
    assert_eq!((u.unit_type, u.category), (0x2e7, Some(EEUnitCategory::kUnitCategoryLandCitizen)));
    assert_eq!(u.command, 5000);
    assert!(u.wall && u.has_goal);
    assert_eq!(u.id, SOLDIER as u32);
    assert_eq!(u.container, Some(TREE as u32));
    assert_eq!(u.cargo, 2);
    assert!(!u.transport);
    let tree = effect_target(&f, f.tree_addr);
    assert_eq!(tree.container, Some(0));
    assert!(!tree.complex());
    assert_eq!((tree.unit_type, tree.hit_points), (0, 40));
}

#[test]
fn the_effect_run_s_reads_of_units_tiles_and_the_effect() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    let _container = ArenaContainerGuard::install(&mut f);
    read_world(|world| {
        let unit = UnitView::from_world_handle(world, f.soldier_addr as u64).unwrap();
        let complex = unit.complex_unit_in(world).unwrap();
        assert!(complex.container_id().is_some());
        assert_eq!(unit.class_in(world).unwrap().category(), EEUnitCategory::kUnitCategoryLandCitizen);
        assert_eq!(complex.goal_in(world).unwrap().0, 11);
    });
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(None).records(
            |records| {
                let soldier = f.soldier_addr as u64;
                let (container, goal) = records.load_target(UnitHandle::from_u64(soldier).into());
                assert_eq!(container, UnitHandle::from_u64(soldier));
                assert_eq!(goal, Some((11, f.goal.unwrap())));
                assert_eq!(records.member_id(container), SOLDIER as u32);
                assert_eq!(records.member_id(0u64), u32::MAX);
                assert_eq!(records.complex_handle(u32::MAX), None);
                assert_eq!(records.load_target(ScenarioUnit::Handle(None)), (None, None));
                let slot = records.group_slot(None, 0);
                assert_eq!((slot.count, slot.id), (0, None));
            },
            sim_world,
        )
    });
    let transform = read_world(|w| unit_transform(w, f.soldier_addr as u64)).unwrap();
    assert_eq!(transform.m[1][3], 20.0);
    assert_eq!(transform.m[2][3], 30.0);
    assert!(read_world(|w| unit_transform(w, 0u64)).is_none());
    // the map: tile (1, 0) missing, (0, 0) deep water (terrain 1)
    read_world(|arena| {
        let map = WorldView::fixture(&f.world).in_arena(arena).map().unwrap();
        assert!(map.tile(0, 0).is_some());
        assert!(map.tile(1, 0).is_none());
        let water = map.tile(0, 0).unwrap();
        assert_eq!(placement_point(0, 0, 2.5, water.terrain_type() as i32).z, 0.);
        assert_eq!(placement_point(3, 4, 2.5, 0), ee_base::math::types::Ge3DPoint { x: 3.5, y: 4.5, z: 2.5 });
        assert_eq!(map.tile(1, 1).unwrap().height(), 1.0);
    });
    assert_eq!(WorldView::fixture(&f.world).current_player_index(), 1);
    use crate::scenario::effect_types::Favorite;
    for slot in [Favorite::Air, Favorite::Land, Favorite::Sea] {
        assert!(!read_world(|w| can_favor(w, slot, -1)));
        assert!(!read_world(|w| can_favor(w, slot, 1)));
    }
}

#[test]
fn the_class_attribute_reads_on_handles_and_the_world_s() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let world = WorldView::fixture(&f.world);
    read_world(|w| {
        let world = world.in_arena(w);
        let owner = world.player(1).unwrap();
        assert_eq!(owner.handle(), f.player_addr as u64);
        assert_eq!(owner.id(), 1);
        let tree = owner.first_unit_in(w).unwrap();
        assert_eq!(tree.handle(), f.tree_addr as u64);
        assert_eq!(tree.complex_key_in(w), None);
        let soldier = tree.next_in(w).unwrap();
        assert_eq!(soldier.handle(), f.soldier_addr as u64);
        assert_eq!(soldier.class_in(w).unwrap().handle(), UnitClassHandle::from_u64(f.class_addr as u64).unwrap());
        assert_eq!(soldier.id() as i64, SOLDIER);
        assert_eq!(world.map().unwrap().size(), 2);
    });
}

#[test]
fn the_unit_change_reads_the_context_s_unit() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr;
    let u = read_world(|w| change_state(w, soldier as u64)).unwrap();
    assert!(read_world(|w| change_state(w, 0u64)).is_none());
    assert_eq!((u.hp, u.max_hp), (90, 150));
    assert_eq!(u.power.1, -2);
    assert!(!u.resource);
}

#[test]
fn a_player_s_index_is_the_last_slot_holding_it() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    let p = crate::ids::PlayerHandle::from_raw(f.player_addr);
    f.world.rts.mPlayers[0] = p;
    let w = WorldView::fixture(&f.world);
    assert_eq!(player_index(&w, p), 1);
    assert_eq!(player_index(&w, crate::ids::PlayerHandle::from_raw(0x10)), -1);
}

#[test]
fn the_events_rounds_and_host_reads_from_the_views() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let published = f.world.publish_installed();
    f.world.publish_in(sim_world);
    let world = Some(WorldView::fixture(&f.world));
    let (player, tree, soldier) = (f.player_addr as u64, f.tree_addr as u64, f.soldier_addr as u64);
    read_world(|w| {
        let owner = WorldView::fixture(&f.world).in_arena(w).player(1).unwrap();
        assert_eq!(owner.handle(), player);
        assert_eq!(owner.id(), 1);
        assert_eq!(owner.first_unit_in(w).unwrap().handle(), tree);
        let first = crate::scenario::event::EventUnit::read(w, tree);
        assert_eq!(first.next, UnitHandle::from_u64(soldier));
        assert_eq!(first.complex, None);
        let second = crate::scenario::event::EventUnit::read(w, soldier);
        assert_eq!(second.view.unit_type, 0x2e7);
        assert_eq!(second.complex, UnitHandle::from_u64(soldier));
    });
    let w = WorldView::fixture(&f.world);
    let state = ScenarioContext::from(published);
    read_world(|world| {
        assert!(state.manager(world).is_none());
        assert_eq!(state.time_of_day(world), w.fields().get().mTimeOfDay);
        assert_eq!(state.players(world), 2);
        let player = |index| state.roster_slot(index, world).and_then(|slot| slot.resolve(world));
        assert_eq!(player(0), None);
        assert_eq!(player(1), crate::ids::PlayerHandle::from_raw(f.player_addr));
        assert_eq!(player(usize::MAX), None);
    });
    assert_eq!(w.player_handle(1), Some(player));
    assert_eq!(w.player_handle(0), None);
    let round = crate::scenario::round::EeScenarioRoundHost::new(
        crate::ids::ScenarioManagerId::from_raw(1 << 32).unwrap(),
        Some(2),
        published.into(),
    );
    read_world(|world| {
        assert_eq!(round.view(world).game_speed(), 1.5);
        assert_eq!(round.view(world).num_players(), 2);
        assert_eq!(round.view(world).in_cinematic(), state.cinematic(world));
    });
    assert_eq!(read_world(|world| object_unit(world, 0u64)), None);
    assert!(!read_world(|world| object_unit(world, tree as u64)).unwrap().complex);
    assert!(read_world(|world| object_unit(world, soldier as u64)).unwrap().complex);
    write_world(|w| {
        let first = w.units().key_of(f.soldier_id);
        let player = w.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(f.player_addr)).unwrap();
        player.buckets[SOLDIER as usize & 0x7f] = crate::units::player_objects::EeRtsUnitBucket { first, count: 1 };
    });
    assert_eq!(
        fixture_scene(None).owner().update(|sim_world| read_from(
            ScenarioContext::default(),
            ScenarioRead::World,
            sim_world
        )),
        Some(0)
    );
    assert_eq!(ScenarioContext::default().player_choice(3.into(), sim_world).fixed().ok(), Some(vec![]));
    assert_eq!(
        fixture_scene(None).owner().update(|sim_world| read_from(
            ScenarioContext::default(),
            ScenarioRead::ObjectExists(0),
            sim_world
        )),
        None
    );
    assert_eq!(
        fixture_scene(None).owner().update(|sim_world| read_from(
            ScenarioContext::default(),
            ScenarioRead::ClassTileSize(1),
            sim_world
        )),
        Some(0)
    );
    assert_eq!(
        fixture_scene(None).owner().update(|sim_world| read_from(
            ScenarioContext::default(),
            ScenarioRead::EvaluateObject(1, 0),
            sim_world
        )),
        None
    );
    let rd =
        |op| fixture_scene(None).owner().update(|sim_world| read_from(fixture_scene(Some(published)), op, sim_world));
    assert_eq!(rd(ScenarioRead::ObjectExists(0)), Some(0));
    let class = |id| {
        fixture_scene(None).owner().update(|sim_world| {
            fixture_scene(Some(published)).records(
                |records| {
                    records
                        .retained_unit(id)
                        .and_then(|unit| unit.class_in(records.world))
                        .map_or(0, |class| class.unit_type())
                },
                sim_world,
            )
        })
    };
    assert_eq!(class(u32::MAX), 0);
    assert_eq!(class(SOLDIER as u32 + 128), 0);
    crate::app::unit_sets::replace_records(&[
        Default::default(),
        Default::default(),
        crate::app::unit_sets::DbUnitSet { mID: 2, mUnitTypes: [9, 0, 0, 0, 0, 0, 0, 0], ..Default::default() },
    ]);
    assert_eq!(rd(ScenarioRead::UnitSetCount), Some(3));
    assert_eq!(rd(ScenarioRead::CategoryInSet(9, 2)), Some(1));
    assert_eq!(rd(ScenarioRead::CategoryInSet(8, 2)), Some(0));
    write_world(|w| {
        w.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(f.player_addr)).unwrap().stats_store.raise(
            5,
            19,
            1,
            crate::units::player_stats::Recording::On,
        )
    });
    write_world(|w| {
        w.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(f.player_addr)).unwrap().saved.mPopulationCount = 13
    });
    assert_eq!(rd(ScenarioRead::Population(1)), Some(13));
    assert_eq!(rd(ScenarioRead::Population(-1)), Some(0));
    assert_eq!(rd(ScenarioRead::Statistic(1, 5)), Some(19));
    assert_eq!(rd(ScenarioRead::Statistic(0, 5)), Some(0));
    assert_eq!(rd(ScenarioRead::UnitSetHas(1, 9)), Some(-1));
    assert_eq!(rd(ScenarioRead::UnitSetHas(2, 9)), Some(1));
    assert_eq!(rd(ScenarioRead::UnitSetHas(2, 8)), Some(0));
    assert_eq!(read_world(|w| state.player_choice(7.into(), w)).fixed().ok(), Some(vec![1]));
    assert_eq!(read_world(|w| state.player_choice(8.into(), w)).fixed().ok(), Some(vec![]));
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(published)).records(
            |records| {
                assert!(!records.matches_technology(&[-1, 12], 0, true));
                assert!(!records.matches_technology(&[], 0, false));
            },
            sim_world,
        )
    });
    assert_eq!(rd(ScenarioRead::PlayerExists(-1)), Some(0));
    assert_eq!(rd(ScenarioRead::PlayerId(1)), Some(1));
    assert_eq!(rd(ScenarioRead::Resource(1, 3)), Some(500));
    assert_eq!(rd(ScenarioRead::Resource(1, -1)), None);
    assert_eq!(rd(ScenarioRead::Resource(1, 7)), None);
    assert_eq!(read_world(|arena| map_size(w.in_arena(arena).map().unwrap())), (7, 8));
    read_world(|arena| {
        let filter = crate::scenario::object::EeScenarioObjectFilter { class: 0x2e7, ..Default::default() };
        assert_eq!(
            matching_player_units(arena, world, None, &[0, 1, -1, 1], &filter, sim_world),
            [SOLDIER as u32, SOLDIER as u32]
        );
        assert!(matching_player_units(arena, None, None, &[1], &filter, sim_world).is_empty());
    });
    assert_eq!(read_world(|world| line_of_sight(world, 0u64)), 0.0);
    assert_eq!(read_world(|world| unit_tile(world, soldier as u64)), (1, 1));
    assert_eq!(class(SOLDIER as u32), 0x2e7);
    read_world(|arena| {
        use crate::scenario::placement::PlacementSource;
        assert_eq!(placement_source(arena, Some(w), SOLDIER as u32, 1), PlacementSource::Radius(1, 1, 5.5));
        assert_eq!(placement_source(arena, Some(w), u32::MAX, 1), PlacementSource::Reuse);
        assert_eq!(placement_source(arena, Some(w), SOLDIER as u32, 9), PlacementSource::Clear);
    });
    assert_eq!(rd(ScenarioRead::ObjectExists(4)), Some(0));
    assert_eq!((rd(ScenarioRead::MapTileExists(0, 0)), rd(ScenarioRead::MapTileExists(-1, 0))), (Some(1), Some(0)));
    assert_eq!(rd(ScenarioRead::Random(0, 9)), None);
}

#[test]
fn a_gate_part_s_lock_and_a_graphic_effect_s_kind_on_the_handles_the_run_answered() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr as i64;
    let locked =
        || read_world(|world| UnitView::from_world_handle(world, soldier as u64).unwrap().complex_fields().mIsLocked);
    assert!(!locked());
    crate::scenario::world_views::write_world(|w| {
        w.units_mut().get_mut(f.soldier_id).unwrap().complex.mIsLocked = true;
    });
    assert!(locked());
    // Detached effects remain usable by their owners but cease to be scenario rows.
    let shared = crate::world::game_hooks::test_shared();
    let records = &shared.graphic_effects;
    records.replace(vec![Some(crate::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 0x3d, ..Default::default() },
        object: None,
        linked: [u32::MAX; 3],
    })]);
    let row = records.id(0).unwrap();
    assert_eq!(graphic_kind(records, row), GraphicKind::Weather);
    records.replace(Vec::new());
    assert_eq!(graphic_kind(records, row), GraphicKind::Single);
    assert_eq!(records.read(row, |r| r.fields.mKind), Some(0x3d));
    assert!(records.id(0).is_none());
}

#[test]
fn capture_reads_owned_queues_tile_links_and_player_points() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr as u64;
    let player = crate::ids::PlayerHandle::from_raw(f.player_addr);
    write_world(|world| {
        let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
        civ.mAvailablePoints = 13;
        civ.mMaxPoints = 27;
        world.units_mut().chain_first = Some(f.soldier_id);
        let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
        unit.tile_node =
            Some(crate::world::unit::RtsUnitLink { next: crate::ids::UnitHandle::from_raw(f.tree_addr), prev: None });
        unit.physical_model.location.m[2][3] = 14.25;
        unit.push_owned_goal_queue(Box::default());
        unit.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![None, Some(crate::ids::GoalId::fixture(99))],
            ..Default::default()
        }));
    });

    let state = read_world(|world| capture_player(world, player, 0));
    assert_eq!((state.available, state.maximum), (13, 27));
    assert_eq!(read_world(|world| capture_player(world, None, 0)).maximum, 0);
    use std::ops::ControlFlow::{Break, Continue};
    assert_eq!(read_world(|world| capture_placed_after(world, None)), Continue(UnitHandle::from_u64(soldier).unwrap()));
    assert_eq!(
        read_world(|world| capture_placed_after(world, Some(UnitHandle::from_u64(soldier).unwrap()))),
        Continue(UnitHandle::from_raw(f.tree_addr).unwrap())
    );
    assert_eq!(
        read_world(|world| capture_placed_after(world, Some(UnitHandle::from_u64(f.tree_addr as u64).unwrap()))),
        Break(0)
    );
    let complex = read_world(|world| capture_unit(world, soldier)).complex.unwrap();
    assert_eq!(complex.location[2][3], 14.25);
    let queues = complex.queues;
    assert_eq!(queues, [vec![], vec![-1, 0]]);
    assert_eq!(queues[1].get(2), None);
    assert_eq!(queues.get(2), None);
}

#[test]
fn the_capture_reads_a_goal_s_kind_from_its_head() {
    let sim_world = &mut crate::World::new();
    let _f = fixture(sim_world);
    let goal = write_world(|w| crate::units::goal_obj::goal_new_in(w, 0x2a, false, 0));
    let kind = read_world(|world| capture_goal_kind(world, Some(goal)));
    write_world(|w| crate::units::goal_obj::dealloc_in(w, goal));
    assert_eq!(kind, 0x2a);
    assert_eq!(read_world(|world| capture_goal_kind(world, None)), -1);
    assert_eq!(read_world(|world| capture_goal_kind(world, Some(goal))), 0);
}

#[test]
fn capture_rejects_an_object_id_when_querying_an_area() {
    let sim_world = &mut crate::World::new();
    let _f = fixture(sim_world);
    let oid =
        write_world(|world| world.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Objects));
    read_world(|world| {
        let lists = crate::scenario::store::ScenarioLists::new(world.scenario(), None);
        assert!(crate::scenario::sm_capture::capture_area(&lists, oid).is_none());
    });
    write_world(|world| world.scenario_mut().remove_element(oid));
}

#[test]
fn change_unit_keeps_resource_writes_on_the_part_and_complex_writes_on_its_owner() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Unit::new(true));
    owner.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    owner.complex.mUnitVariables = vec![8, 7];
    let (cid, _) = world.units_mut().insert(owner, false);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    part.unit.mComplexUnit = Some(cid);
    let (uid, handle) = world.units_mut().insert(part, false);
    for edit in [
        UnitEdit::ResourceAmount(-5),
        UnitEdit::FlightTime(4000),
        UnitEdit::Variable(1, -12),
        UnitEdit::Variable(2, 17),
        UnitEdit::Ammunition(u32::MAX),
        UnitEdit::Power(8),
        UnitEdit::Rotting(91),
        UnitEdit::ReloadTimer(7),
        UnitEdit::ResourceType(5),
    ] {
        assert_eq!(edit.apply(&mut world, handle), Some(0));
    }
    let state = change_state(&world, handle).unwrap();
    assert_eq!((state.amount, state.flight, state.variables, state.ammo), (-5, 4000, [8, -12, 0], u32::MAX));
    assert_eq!((state.power.1, state.rotting.1, state.reload.1), (8, 91, 7));
    assert_eq!(world.units().get(uid).unwrap().unit.mResourceType, 5);
    assert_eq!(world.units().get(cid).unwrap().complex.mUnitVariables, [8, -12]);
    assert_eq!(UnitEdit::Power(0).apply(&mut world, 0u64), None);
    assert_eq!(UnitEdit::FlightTime(0).apply(&mut world, 0u64), Some(0));
}

#[test]
fn scenario_capture_requires_the_callers_recording() {
    let empty = ScenarioContext::default();
    assert!(!empty.capturing());
    let bytes = crate::app::capture::tests::recorded_as("scenario-context", |owner| {
        let active = ScenarioContext { recording: Some(owner), ..empty };
        assert!(active.capturing());
        assert!(!empty.capturing());
    });
    assert!(bytes.is_empty());
}

#[test]
fn parent_pick_uses_its_scenario_list_and_player_bucket_together() {
    let sim_world = &mut crate::World::new();
    use crate::scenario::lists::ScenarioElementKind::Objects;
    let mut fixture = fixture(sim_world);
    let (manager, id) = write_world(|world| {
        let first = world.units().key_of(fixture.soldier_id);
        world.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(fixture.player_addr)).unwrap().buckets
            [SOLDIER as usize & 0x7f] = crate::units::player_objects::EeRtsUnitBucket { first, count: 1 };
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let id = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
        (manager, id)
    });
    fixture.world.fields.mScenarioManager = Some(manager);
    let header = fixture.world.publish_installed();
    let sim_manager =
        |lists: &crate::scenario::store::ScenarioLists<'_>| lists.manager().map(|m| m.lists.list(Objects).to_vec());
    let read = |op| read_world(|sim_world| read_from(fixture_scene(Some(header)), op, sim_world));
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(header)).records(
            |records| {
                // The header is the World's own: the caller's manager and the current one are the same.
                let installed = sim_manager(&records.lists()).expect("published manager");
                assert_eq!(sim_manager(&records.current_lists()), Some(installed));
                assert_eq!(records.endpoints([None, Some(u32::MAX)]), [None; 2]);
                assert!(records.geography().tile(-1, -1).is_none());
            },
            sim_world,
        )
    });
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(header)).edit(
            |edit| {
                let state = edit.transition(manager);
                assert!(state.selection(0).is_none());
                assert!(state.selection(1).is_some());
            },
            sim_world,
        )
    });
    use crate::scenario::store::{ScenarioLists, ScenarioStore};
    let mut current = ScenarioStore::default();
    let installed = current.new_manager();
    for (class, parent) in [(9, 1), (17, 0), (23, 2)] {
        let child = current.new_element(Objects);
        let filter = &mut current.element_mut(child).unwrap().as_object_mut().unwrap().mFields;
        filter.mClass = class;
        filter.mParent = parent;
        current.manager_mut(installed).unwrap().lists.list_mut(Objects).push(child);
    }
    let lists = ScenarioLists::new(&current, Some(installed));
    let scene = fixture_scene(Some(header));
    let pick = |index| {
        fixture_scene(None).owner().update(|sim_world| {
            let pick = scene.records(|records| records.class_pick(&lists, index, sim_world), sim_world);
            scene.choose_class(pick, sim_world)
        })
    };
    assert_eq!(pick(0), 9); // parent missing from retained manager
    assert_eq!(read(ScenarioRead::ObjectExists(0)), Some(1));
    assert_eq!(read(ScenarioRead::ObjectExists(1)), Some(0));
    write_world(|world| {
        let store = world.scenario_mut();
        let second = store.new_element(Objects);
        let third = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).extend([second, third]);
        store.element_mut(second).unwrap().as_object_mut().unwrap().mFields.mIsSelectOnMap = false;
        store.element_mut(third).unwrap().as_object_mut().unwrap().mFields.mIsSelectOnMap = false;
        let fields = &mut store.element_mut(id).unwrap().as_object_mut().unwrap().mFields;
        fields.mIsSelectOnMap = true;
        fields.mSelectedByCheck = 3;
    });
    assert_eq!(pick(0), 17); // parent filter comes from installed manager
    assert_eq!(pick(2), -1); // cycle in the installed list
    assert_eq!(read(ScenarioRead::ObjectSelectedByCheck(0)), Some(3));
    let parent = write_world(|world| {
        let store = world.scenario_mut();
        let parent = store.manager(manager).unwrap().lists.list(Objects)[1];
        store.element_mut(parent).unwrap().as_object_mut().unwrap().mFields.mIsSelectOnMap = true;
        parent
    });
    assert_eq!(pick(0), -1);
    write_world(|world| {
        for target in [id, parent] {
            world.scenario_mut().element_mut(target).unwrap().as_object_mut().unwrap().mUnits.items.push(SOLDIER as u32)
        }
    });
    assert_eq!(pick(0), 0x2e7);
    assert!(!fixture_scene(None)
        .owner()
        .update(|sim_world| fixture_scene(Some(header))
            .records(|records| records.saved(u32::MAX).selected_by(None), sim_world)));
    assert_eq!(read(ScenarioRead::MapTileDry(-1, -1)), Some(0));
    let member = crate::scenario::objeval::MemberCheck { index: 0, include_dead: true };
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(header)).records(
            |records| {
                use crate::scenario::placement::PlacementSource;
                assert_eq!(records.live_lists().object(0).unwrap().mUnits.items, [SOLDIER as u32]);
                let selection = records.object_selection(id, Some(member));
                assert_eq!(selection.count, 1);
                // The header's roster names the player whose bucket holds the soldier.
                assert_eq!(selection.candidate.unwrap().id, SOLDIER as i32);
                assert_eq!(records.saved(u32::MAX).attribute(0, false), 0);
                assert_eq!(records.placement_sources(0, 1), [PlacementSource::Radius(1, 1, 5.5)]);
                assert_eq!(records.attribute(u32::MAX, 0, false), 0);
            },
            sim_world,
        )
    });
    fixture_scene(None).owner().update(|sim_world| {
        let player = sim_world.player_by_handle_mut(crate::ids::PlayerHandle::from_raw(fixture.player_addr)).unwrap();
        player.buckets[SOLDIER as usize & 0x7f] = Default::default();
        fixture_scene(Some(header)).records(
            |records| {
                let selection = records.object_selection(id, Some(member));
                assert_eq!(selection.count, 1);
                assert!(selection.candidate.is_none()); // the object still names a soldier no bucket holds
            },
            sim_world,
        )
    });
    write_world(|world| world.scenario_mut().remove_manager(manager));
    assert_eq!(read(ScenarioRead::ObjectExists(0)), Some(0));
    assert_eq!(pick(0), 9);
}

#[test]
fn object_edits_recheck_limits_and_ignore_created_units_after_retirement() {
    use crate::scenario::{lists::ScenarioElementKind::Objects, objeval::ObjectEdit};
    let owner = TestOwner::new();
    let scene = owner.scene();
    let id = owner.update(|world| world.scenario_mut().new_element(Objects));
    assert!(owner.update(|sim_world| scene.edit(|edit| edit.current().is_none(), sim_world)));
    assert!(owner.update(|sim_world| scene.edit(|mut edit| edit.player(-1).is_none(), sim_world)));
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::Created(&[1, 2, 3])), sim_world));
    owner.update(|world| {
        let object = world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap();
        assert_eq!(object.mUnits.items, [1, 2, 3]);
        object.mFields.mIsDynamic = false;
        object.mFields.mMaxCount = 1;
    });
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::FinishRebuild(vec![3, 1, 2])), sim_world));
    let replacement = owner.update(|world| {
        let store = world.scenario_mut();
        let object = store.element(id).unwrap().as_object().unwrap();
        assert_eq!(object.mUnits.items, [3]);
        assert!(object.mFields.mIsSelectOnMap);
        store.remove_element(id);
        store.new_element(Objects)
    });
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::Created(&[9])), sim_world));
    owner.inspect(|world| {
        assert!(world.scenario().element(replacement).unwrap().as_object().unwrap().mUnits.items.is_empty())
    });
}

fn player_effect_fixture(
) -> (crate::world::view_tests::FakeWorld, crate::World, crate::ids::PlayerId, crate::ids::ScenarioManagerId) {
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut p = Box::new(crate::world::Player::new());
    p.rts.mPlayerID = 2;
    p.fields.mShareBonus = 4;
    world.set_player(slot, p);
    header.rts.mPlayers[2] = Some(world.player(slot).unwrap().handle());
    header.rts.mPlayerPopulationLimit = 200;
    let manager = world.scenario_mut().new_manager();
    header.fields.mScenarioManager = Some(manager);
    (header, world, slot, manager)
}

#[test]
fn published_slot_identity_survives_without_binding_a_different_players_records() {
    let (mut header, mut first, slot, _) = player_effect_fixture();
    let (_, mut second, _, _) = player_effect_fixture();
    second.skip_handles(9);
    let mut other = Box::new(crate::world::Player::new());
    other.rts.mPlayerID = 2;
    second.set_player(slot, other);
    first.player_mut(slot).unwrap().objects.mComputerPlayer = crate::ids::PlayerHandle::from_raw(0x1234);
    header.fields.mCurrentPlayer = 2;
    header.rts.mNumPlayers = 3;
    let published = header.publish_in(&mut first);
    let view = WorldView::fixture(&header);
    let scene = ScenarioContext::from(published);
    let handle = first.player(slot).unwrap().handle();
    assert_eq!(view.current_player_key(), Some(handle));
    assert_eq!(scene.player_choice(4.into(), &first).fixed().ok(), Some(vec![2]));
    let foreign = ScenarioContext::from(header.publish_in(&mut second));
    assert_eq!(foreign.player_choice(4.into(), &second).fixed().ok(), Some(vec![]));
    assert_eq!(scene.roster_slot(2, &first).unwrap().resolve(&first), Some(handle));
    assert_eq!(read_from(scene, ScenarioRead::PlayerId(2), &first), Some(2));
    // Both arenas have a player at slot 2. Only the first owns the published player.
    assert!(second.player(slot).is_some());
    assert_eq!(read_from(foreign, ScenarioRead::PlayerId(2), &second), None);
    assert!(roster_player(&second, Some(view), 2).is_none());
    assert_eq!(roster_player(&first, Some(view), 2).unwrap().key(), handle);
}

#[test]
fn deferred_computer_choice_uses_player_id_and_filters_human_and_missing_slots() {
    use crate::scenario::lists::ScenarioElementKind;
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let (header, mut world, slot, manager) = player_effect_fixture();
    let published = header.publish_in(&mut world);
    let player = world.player_mut(slot).unwrap();
    player.rts.mPlayerID = 3;
    player.kind.mKind = EeUnitsPlayerKindTag::Human;
    let mut edit = ScenarioEdit::new(&mut world, Some(published));
    assert_eq!(edit.computer_target(2), None);
    assert_eq!(edit.computer_target(-1), None);
    edit.player(2).unwrap().kind.mKind = EeUnitsPlayerKindTag::Plain;
    assert!(edit.computer_target(2).is_some());
    edit.defer_computer_effect(2, None);
    let pending = world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending);
    assert_eq!(pending.len(), 1);
    assert_eq!(world.scenario().element(pending[0]).unwrap().as_effect().unwrap().mFields.mPlayer, 9);
}

#[test]
fn population_effect_updates_the_live_bonus_and_queues_the_absolute_limit() {
    use crate::scenario::{
        lists::ScenarioElementKind,
        player::{Plan, SetAttribute},
    };
    let (header, mut world, slot, manager) = player_effect_fixture();
    let published = header.publish_in(&mut world);
    let view = published.of(&world);
    let request = SetAttribute { attribute: 8, mode: 1, amount: 5 };
    assert!(matches!(request.plan(&world, Some(view), -1), Plan::Skip));
    let Plan::Apply(change) = request.plan(&world, Some(view), 2) else { panic!("expected population change") };
    ScenarioEdit::new(&mut world, Some(published)).attribute(2, None, change);
    assert_eq!(world.player(slot).unwrap().fields.mShareBonus, 9);
    let pending = world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending);
    assert_eq!(pending.len(), 1);
    let fields = &world.scenario().element(pending[0]).unwrap().as_effect().unwrap().mFields;
    assert_eq!((fields.mPlayer, fields.mPlayerAttributeMode, fields.mPlayerAttributeAmount), (8, 0, 209));
}

#[test]
fn installed_controller_snapshot_survives_a_reentrant_draw() {
    use crate::ids::PlayerId;
    use crate::scenario::trigger_members::OfflineTrigger;
    use crate::units::player_kind::EeUnitsPlayerKindTag::{Computer, Human};
    use crate::world::{game_hooks::WorldStore, Player};
    let mut world = crate::World::new();
    let manager = world.scenario_mut().new_manager();
    for (slot, kind) in [(1, Human), (3, Computer), (5, Human)] {
        let mut player = Box::new(Player::new());
        player.kind.mKind = kind;
        world.set_player(PlayerId::new(slot).unwrap(), player);
    }
    let owner = WorldStore::new(world);
    let scene = ScenarioContext {
        owner: Some(&owner),
        offline: Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false }),
        ..Default::default()
    };
    assert_eq!(owner.update(|sim_world| scene.player_choice(4.into(), sim_world)).fixed().ok(), Some(vec![3]));
    let (player, slots) =
        owner.update(|sim_world| scene.player_choice(1.into(), sim_world)).resolve(true, |low, high| {
            assert_eq!((low, high), (0, 1));
            owner.update(|world| world.player_mut(PlayerId::new(5).unwrap()).unwrap().kind.mKind = Computer);
            0
        });
    assert_eq!((player, slots), (5, vec![5]));
    assert_eq!(owner.update(|sim_world| scene.player_choice(3.into(), sim_world)).fixed().ok(), Some(vec![1]));
    assert_eq!(owner.update(|sim_world| scene.player_choice(4.into(), sim_world)).fixed().ok(), Some(vec![3, 5]));
}

#[test]
fn effect_clock_follows_its_world_and_respects_publication() {
    let mut world = crate::World::new();
    let replacement = crate::World::new();
    world.set_standalone_rate(4, 1.5);
    world.set_scenario_cycle(1);
    let header = crate::world::view_tests::FakeWorld::default();
    let session = WorldView::fixture(&header).fixture_records();
    crate::world::game_hooks::GameSession::publish(&mut world, session);
    let scene = ScenarioContext::from(world.published().unwrap());
    assert!(!capture_clock(&world, scene, false).running);
    world.publish_clock();
    assert!(capture_clock(&world, scene, false).running);
    world.retire_clock();
    assert!(!capture_clock(&world, scene, false).running);

    let offline = ScenarioContext {
        offline: Some(crate::scenario::trigger_members::OfflineTrigger {
            manager: world.scenario_mut().new_manager(),
            difficulty: 0,
            time_of_day: 0.3,
            cinematic: true,
        }),
        shared: Some(&world.shared),
        offline_clock: world.standalone_daylight(),
        ..Default::default()
    };
    for current in [&world, &replacement] {
        let clock = capture_clock(current, offline, true);
        assert_eq!((clock.speed, clock.running, clock.weather), (1.5, true, true));
    }
    let admitted = ScenarioContext { offline_speed: Some(3.), ..offline };
    assert_eq!(capture_clock(&world, admitted, false).speed, 3.);
}

#[test]
fn installed_slot_resolves_the_recipient_after_a_creation_callback() {
    use crate::ids::PlayerId;
    use crate::scenario::trigger_members::OfflineTrigger;
    use crate::world::{game_hooks::WorldStore, Player};

    let mut world = crate::World::new();
    let manager = world.scenario_mut().new_manager();
    let slot = PlayerId::new(2).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    let owner = WorldStore::new(world);
    let scene = ScenarioContext {
        owner: Some(&owner),
        offline: Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false }),
        ..Default::default()
    };
    let recipient = owner.inspect(|world| scene.roster_slot(2, world)).unwrap();
    let mut replacement = Box::new(Player::new());
    let handle =
        crate::ids::PlayerHandle::from_u64((owner.update(|world| world.name_player(&mut replacement))).raw_u64())
            .unwrap();
    let original = owner.update(|world| world.set_player(slot, replacement)).unwrap();
    assert_ne!(original.handle(), handle);
    assert_eq!(owner.update(|sim_world| scene.edit(|phase| phase.roster_slot(2), sim_world)), Some(handle));
    assert_eq!(owner.inspect(|world| recipient.resolve(world)), Some(handle));
    assert_eq!(owner.update(|sim_world| scene.edit(|phase| phase.roster_slot(3), sim_world)), None);
}

#[test]
fn indexed_scan_keeps_fixed_owners_borrowed_but_suspends_for_draws_and_capture() {
    use crate::scenario::{lists::ScenarioElementKind::Objects, objeval::Boundary, trigger_members::OfflineTrigger};
    let mut world = crate::World::new();
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let id = store.new_element(Objects);
    store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
    let fields = &mut store.element_mut(id).unwrap().as_object_mut().unwrap().mFields;
    fields.mOwner = 7;
    fields.mIsDynamic = true;
    fields.mIsSelectOnMap = false;
    fields.mParent = 0;
    fields.mMinCount = 0;
    let start = |world: &mut crate::World, seed| {
        let mut phase = ScenarioEdit::new(world, None);
        phase.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
        phase
            .start_scan(false, seed, |records, seed| {
                let lists = records.current_lists();
                let selected = crate::scenario::objeval::Start::at(&lists, 0, seed)?;
                Some((selected, lists.object(0)?.mUnits.items.len()))
            })
            .unwrap()
    };
    world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap().mUnits.items.push(7);
    let crate::scenario::objeval::Evaluation { start: snapshot, scan, boundary, inputs } = start(&mut world, Some(51));
    assert_eq!(inputs, 1);
    assert_eq!(scan.area, snapshot.fields.mArea);
    assert_eq!(snapshot.before.unwrap().mCount, 1);
    assert!(world.scenario().element(id).unwrap().as_object().unwrap().mUnits.items.is_empty());
    assert!(matches!(boundary, Boundary::Owners { from_parent: false, choice: 7 }));
    assert!(matches!(start(&mut world, None).boundary, Boundary::Complete(false)));
    world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap().mFields.mOwner = 5;
    assert!(matches!(start(&mut world, None).boundary, Boundary::Owners { from_parent: false, choice: 5 }));
}

#[test]
fn task_area_requires_a_live_source_before_refreshing_tiles() {
    use crate::scenario::{
        host::{AreaRequest, AreaTarget},
        lists::ScenarioElementKind::{Areas, Objects},
        trigger_members::OfflineTrigger,
    };
    let mut world = crate::World::new();
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let area = store.new_element(Areas);
    let object = store.new_element(Objects);
    let lists = &mut store.manager_mut(manager).unwrap().lists;
    lists.list_mut(Areas).push(area);
    lists.list_mut(Objects).push(object);
    let query = |world: &mut crate::World, source| {
        let mut phase = ScenarioEdit::new(world, None);
        phase.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
        phase.area_target(0, AreaRequest::Task(source), None)
    };
    let anchor = &mut world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mAnchor;
    anchor.mX = -1;
    anchor.mY = 3;
    assert!(query(&mut world, 1).is_none());
    assert!(matches!(query(&mut world, 0), Some((AreaTarget::OffMap, None))));
    world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mAnchor.mX = -10000;
    assert!(matches!(query(&mut world, 0), Some((AreaTarget::Unset, None))));
}

#[test]
fn scalar_area_queries_keep_missing_unit_distinct_from_missing_area() {
    use crate::scenario::{lists::ScenarioElementKind::Areas, trigger_members::OfflineTrigger};
    let owner = TestOwner::new();
    let manager = owner.update(|world| {
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let id = store.new_element(Areas);
        store.manager_mut(manager).unwrap().lists.list_mut(Areas).push(id);
        store.element_mut(id).unwrap().as_area_mut().unwrap().mFields.set_rectangle(
            crate::scenario::area_fields::EeScenarioAreaRect { mLeft: 2., mTop: 1., mRight: 5., mBottom: 4. },
        );
        manager
    });
    let mut scene = owner.scene();
    scene.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
    assert_eq!(owner.update(|sim_world| read_from(scene, ScenarioRead::AreaContainsUnit(1, 7), sim_world)), Some(-1));
    assert_eq!(owner.update(|sim_world| read_from(scene, ScenarioRead::AreaContainsUnit(0, 7), sim_world)), Some(0));
    assert_eq!(owner.update(|sim_world| read_from(scene, ScenarioRead::AreaContainsTile(0, 2, 4), sim_world)), Some(1));
}

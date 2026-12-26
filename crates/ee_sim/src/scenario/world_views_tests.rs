//! The world channel's view answers over the world views' fake objects (world/view_tests.rs' fixture).

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::scenario::host::ScenarioRead;
use crate::scenario::placement::NearMode;
use crate::units::player_stats::Statistic;

use super::*;
use crate::world::view_tests::{fixture, Fixture};

/// The player's seat.
fn p(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

const SOLDIER: i64 = 0x0100_0002;
const TREE: i64 = 0x0100_0001;

/// Registers a live container unit matching `f.tree` in the global `World::units()` arena so `UnitView::container()`
/// resolves `f.soldier.complex.container` through the real `UnitId` path; removes it on drop.
struct ArenaContainerGuard;

impl ArenaContainerGuard {
    fn install(f: &mut Fixture) -> Self {
        crate::scenario::world_views::write_world(|w| {
            w.units_mut().get_mut(f.soldier_id).unwrap().complex.container = Some(f.tree_id);
        });
        Self
    }
}

#[test]
fn favorite_units_require_movement_and_air_and_sea_require_attack() {
    use crate::scenario::effect_types::Favorite::*;
    let mut fields = crate::world::unit_class_fields::EeUnitsUnitClassFields {
        max_velocity: 1.,
        category: EEUnitCategory::kUnitCategoryLandCitizen,
        ..Default::default()
    };
    assert!(favorite_eligible(Land, &fields));
    fields.domains = Domains::AIR;
    assert!(!favorite_eligible(Air, &fields));
    fields.attack = 1;
    assert!(favorite_eligible(Air, &fields));
    fields.domains = Domains::SEA;
    fields.is_land_building_class = true;
    assert!(favorite_eligible(Sea, &fields));
    fields.is_projectile = true;
    assert!(!favorite_eligible(Sea, &fields));
    fields.is_projectile = false;
    fields.max_velocity = f32::NAN;
    assert!(!favorite_eligible(Sea, &fields));
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.max_velocity = 1.;
    world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
    let edit = ScenarioEdit::new(&mut world, None);
    assert!(!edit.can_favor(Air, ClassId::new(1)));
    assert!(edit.can_favor(Land, ClassId::new(1)));
}

fn effect_target(f: &Fixture, handle: crate::ids::UnitHandle) -> EffectUnit {
    read_world(|world| effect_unit_in(world, Some(&WorldView::fixture(&f.world)), handle)).unwrap()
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
        let id = w.units().get(f.soldier_id).unwrap().unit.complex_unit.unwrap();
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.max_angular_velocity = 1.;
        let stats = Some(w.register_upgrade(stats));
        let unit = w.units_mut().get_mut(id).unwrap();
        unit.unit.stats = stats;
        unit.complex.active_group = None;
        id
    });
    let target = effect_target(&f, f.soldier_addr);
    write_world(|w| w.units_mut().get_mut(id).unwrap().unit.stats = None);
    assert!(target.turns());
    assert!(!effect_target(&f, f.soldier_addr).turns());
}

#[test]
fn a_unit_s_values_by_id() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    write_world(|world| world.units_mut().get_mut(f.soldier_id).unwrap().complex.container = None);
    // A complex unit without a container reports -1. A plain unit has no
    // complex record and follows the missing-field fallback instead.
    assert_eq!(effect_target(&f, f.soldier_addr).container, None);
    assert_eq!(read_world(|w| flare_tile(w, f.soldier_addr)), Some((1, 1)));
    assert_eq!(read_world(|w| flare_tile(w, None::<crate::ids::UnitHandle>)), None);
    let _container = ArenaContainerGuard::install(&mut f);
    assert_eq!(read_world(|w| flare_tile(w, f.soldier_addr)), Some((0, 0)));
    let u = effect_target(&f, f.soldier_addr);
    assert!(read_world(|world| effect_unit_in(
        world,
        Some(&WorldView::fixture(&f.world)),
        None::<crate::ids::UnitHandle>
    ))
    .is_none());
    assert!(u.alive_complex() && u.damaged && u.on_tile);
    assert_eq!(u.hit_points, 90);
    assert_eq!(u.tile, Some((1, 1)));
    assert_eq!((u.player, u.player_index), (PlayerId::new(1), PlayerId::new(1)));
    assert_eq!((u.unit_type, u.category), (ClassId::new(0x2e7), Some(EEUnitCategory::kUnitCategoryLandCitizen)));
    assert_eq!(u.command, crate::unit_ids::EEUnitActionID::kActionIdle);
    assert!(u.wall && u.has_goal);
    assert_eq!(u.id, SOLDIER as u32);
    assert_eq!(u.container, Some(TREE as u32));
    assert_eq!(u.cargo, 2);
    assert!(!u.transport);
    let tree = effect_target(&f, f.tree_addr);
    assert_eq!(tree.container, Some(0));
    assert!(!tree.complex());
    assert_eq!((tree.unit_type, tree.hit_points), (ClassId::new(0), 40));
}

#[test]
fn the_effect_run_s_reads_of_units_tiles_and_the_effect() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    let _container = ArenaContainerGuard::install(&mut f);
    read_world(|world| {
        let unit = UnitView::from_world_handle(world, f.soldier_addr).unwrap();
        let complex = unit.complex_unit_in(world).unwrap();
        assert!(complex.container_id().is_some());
        assert_eq!(unit.class_in(world).unwrap().category(), EEUnitCategory::kUnitCategoryLandCitizen);
        assert_eq!(complex.goal_in(world).unwrap().0, Some(EEUnitGoalKind::kGoalCastCalamity));
    });
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(None).records(
            |records| {
                let soldier = f.soldier_addr;
                let (container, goal) = records.load_target(Some(soldier).into());
                assert_eq!(container, Some(soldier));
                assert_eq!(goal, Some((EEUnitGoalKind::kGoalCastCalamity, f.goal.unwrap())));
                assert_eq!(records.member_id(container), SOLDIER as u32);
                assert_eq!(records.member_id(None::<crate::ids::UnitHandle>), u32::MAX);
                assert_eq!(records.complex_handle(u32::MAX), None);
                assert_eq!(records.load_target(ScenarioUnit::Handle(None)), (None, None));
                let slot = records.group_slot(None, 0);
                assert_eq!((slot.count, slot.id), (0, None));
            },
            sim_world,
        )
    });
    let transform = read_world(|w| unit_transform(w, f.soldier_addr)).unwrap();
    assert_eq!(transform.m[1][3], 20.0);
    assert_eq!(transform.m[2][3], 30.0);
    assert!(read_world(|w| unit_transform(w, None::<crate::ids::UnitHandle>)).is_none());
    // the map: tile (1, 0) missing, (0, 0) deep water (terrain 1)
    read_world(|arena| {
        let map = WorldView::fixture(&f.world).in_arena(arena).map().unwrap();
        assert!(map.tile(0, 0).is_some());
        assert!(map.tile(1, 0).is_none());
        let water = map.tile(0, 0).unwrap();
        assert_eq!(placement_point(0, 0, 2.5, water.terrain_type()).z, 0.);
        assert_eq!(
            placement_point(3, 4, 2.5, TerrainType::LAND),
            ee_base::math::types::Ge3DPoint { x: 3.5, y: 4.5, z: 2.5 }
        );
        assert_eq!(map.tile(1, 1).unwrap().height(), 1.0);
    });
    assert_eq!(WorldView::fixture(&f.world).current_player_index(), 1);
    use crate::scenario::effect_types::Favorite;
    for slot in [Favorite::Air, Favorite::Land, Favorite::Sea] {
        assert!(!read_world(|w| can_favor(w, slot, ClassId::new(1))));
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
        assert_eq!(owner.key(), f.player_key);
        assert_eq!(owner.id(), 1);
        let tree = owner.first_unit_in(w).unwrap();
        assert_eq!(tree.key(), f.tree_addr);
        assert_eq!(tree.complex_key_in(w), None);
        let soldier = tree.next_in(w).unwrap();
        assert_eq!(soldier.key(), f.soldier_addr);
        assert_eq!(soldier.class_in(w).unwrap().handle(), f.class_key);
        assert_eq!(soldier.id() as i64, SOLDIER);
        assert_eq!(world.map().unwrap().size(), 2);
    });
}

#[test]
fn the_unit_change_reads_the_context_s_unit() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr;
    let u = read_world(|w| change_state(w, soldier)).unwrap();
    assert!(read_world(|w| change_state(w, None::<crate::ids::UnitHandle>)).is_none());
    assert_eq!((u.hp, u.max_hp), (90, 150));
    assert_eq!(u.power.1, -2);
    assert!(!u.resource);
}

#[test]
fn a_player_s_index_is_the_last_slot_holding_it() {
    let sim_world = &mut crate::World::new();
    let mut f = fixture(sim_world);
    let player = Some(f.player_key);
    f.world.rts.players[0] = player;
    let w = WorldView::fixture(&f.world);
    assert_eq!(player_index(&w, player), PlayerId::new(1));
    assert_eq!(player_index(&w, Some(crate::ids::PlayerHandle::fixture(0x10))), None);
}

#[test]
fn the_events_rounds_and_host_reads_from_the_views() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let published = f.world.publish_installed();
    f.world.publish_in(sim_world);
    let world = Some(WorldView::fixture(&f.world));
    let (player, tree, soldier) = (f.player_key, f.tree_addr, f.soldier_addr);
    read_world(|w| {
        let owner = WorldView::fixture(&f.world).in_arena(w).player(1).unwrap();
        assert_eq!(owner.key(), player);
        assert_eq!(owner.id(), 1);
        assert_eq!(owner.first_unit_in(w).unwrap().key(), tree);
        let first = crate::scenario::event::EventUnit::read(w, tree);
        assert_eq!(first.next, Some(soldier));
        assert_eq!(first.complex, None);
        let second = crate::scenario::event::EventUnit::read(w, soldier);
        assert_eq!(second.view.unit_type, ClassId::new(0x2e7));
        assert_eq!(second.complex, Some(soldier));
    });
    let w = WorldView::fixture(&f.world);
    let state = ScenarioContext::from(published);
    read_world(|world| {
        assert!(state.manager(world).is_none());
        assert_eq!(state.time_of_day(world), w.fields().get().time_of_day);
        assert_eq!(state.players(world), 2);
        let player = |index| state.roster_slot(index, world).and_then(|slot| slot.resolve(world));
        assert_eq!(player(p(0)), None);
        assert_eq!(player(p(1)), Some(f.player_key));
        assert_eq!(player(p(16)), None);
    });
    assert_eq!(w.player_key(1), Some(player));
    assert_eq!(w.player_key(0), None);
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
    assert_eq!(read_world(|world| object_unit(world, None::<crate::ids::UnitHandle>)), None);
    assert!(!read_world(|world| object_unit(world, tree)).unwrap().complex);
    assert!(read_world(|world| object_unit(world, soldier)).unwrap().complex);
    write_world(|w| {
        let first = w.units().key_of(f.soldier_id);
        let player = w.player_by_handle_mut(f.player_key).unwrap();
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
    assert_eq!(ScenarioContext::default().class_tile_size(ClassId::new(1), sim_world), 0);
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
                        .map(|class| class.unit_type())
                        .unwrap_or_default()
                },
                sim_world,
            )
        })
    };
    assert_eq!(class(u32::MAX), ClassId::new(0));
    assert_eq!(class(SOLDIER as u32 + 128), ClassId::new(0));
    crate::app::unit_sets::replace_records(&[
        Default::default(),
        Default::default(),
        crate::app::unit_sets::DbUnitSet { id: 2, unit_types: [9, 0, 0, 0, 0, 0, 0, 0], ..Default::default() },
    ]);
    read_world(|world| {
        use crate::app::unit_sets::{contains_in, count_in, set_handle_in};
        assert_eq!(count_in(world), 3);
        assert!(set_handle_in(world, 1).is_none());
        assert!(set_handle_in(world, 2).is_some());
        assert!(contains_in(world, 2, ClassId::new(9)));
        assert!(!contains_in(world, 2, ClassId::new(8)));
    });
    write_world(|w| {
        w.player_by_handle_mut(f.player_key).unwrap().stats_store.raise(
            Statistic::Conversions,
            19,
            1,
            crate::units::player_stats::Recording::On,
        )
    });
    write_world(|w| w.player_by_handle_mut(f.player_key).unwrap().saved.population_count = 13);
    assert_eq!(rd(ScenarioRead::Population(p(1))), Some(13));
    assert_eq!(rd(ScenarioRead::Population(p(16))), Some(0));
    assert_eq!(rd(ScenarioRead::Statistic(p(1), Statistic::Conversions)), Some(19));
    assert_eq!(rd(ScenarioRead::Statistic(p(0), Statistic::Conversions)), Some(0));
    assert_eq!(read_world(|w| state.player_choice(7.into(), w)).fixed().ok(), Some(vec![p(1)]));
    assert_eq!(read_world(|w| state.player_choice(8.into(), w)).fixed().ok(), Some(vec![]));
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(published)).records(
            |records| {
                assert!(!records.matches_technology(&[p(16), p(12)], TechnologyId::new(0), true));
                assert!(!records.matches_technology(&[], TechnologyId::new(0), false));
            },
            sim_world,
        )
    });
    assert_eq!(rd(ScenarioRead::PlayerExists(p(16))), Some(0));
    assert_eq!(rd(ScenarioRead::PlayerId(p(1))), Some(1));
    assert_eq!(rd(ScenarioRead::Resource(p(1), ResourceType::WOOD)), Some(500));
    assert_eq!(rd(ScenarioRead::Resource(p(1), ResourceType::new(-1))), None);
    assert_eq!(rd(ScenarioRead::Resource(p(1), ResourceType::new(7))), None);
    assert_eq!(read_world(|arena| map_size(w.in_arena(arena).map().unwrap())), (7, 8));
    read_world(|arena| {
        let filter =
            crate::scenario::object::EeScenarioObjectFilter { class: Some(ClassId::new(0x2e7)), ..Default::default() };
        assert_eq!(
            matching_player_units(arena, world, None, &[p(0), p(1), p(16), p(1)], &filter),
            [SOLDIER as u32, SOLDIER as u32]
        );
        assert!(matching_player_units(arena, None, None, &[p(1)], &filter).is_empty());
    });
    assert_eq!(read_world(|world| line_of_sight(world, None::<crate::ids::UnitHandle>)), 0.0);
    assert_eq!(read_world(|world| unit_tile(world, soldier)), Some((1, 1)));
    assert_eq!(class(SOLDIER as u32), ClassId::new(0x2e7));
    read_world(|arena| {
        use crate::scenario::placement::PlacementSource;
        assert_eq!(
            placement_source(arena, Some(w), SOLDIER as u32, NearMode::Reach),
            PlacementSource::Radius(1, 1, 5.5)
        );
        assert_eq!(placement_source(arena, Some(w), u32::MAX, NearMode::Reach), PlacementSource::Reuse);
        assert_eq!(placement_source(arena, Some(w), SOLDIER as u32, NearMode::from_record(9)), PlacementSource::Clear);
    });
    assert_eq!(rd(ScenarioRead::ObjectExists(4)), Some(0));
    read_world(|world| {
        let scene = fixture_scene(Some(published));
        assert!(scene.tile_exists([0, 0], world));
        assert!(!scene.tile_exists([-1, 0], world));
        assert!(!scene.tile_exists([0, -1], world));
        assert!(!fixture_scene(None).tile_exists([0, 0], world));
    });
    assert_eq!(rd(ScenarioRead::Random(0, 9)), None);
}

#[test]
fn a_gate_part_s_lock_and_a_graphic_effect_s_kind_on_the_handles_the_run_answered() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr;
    let locked = || read_world(|world| UnitView::from_world_handle(world, soldier).unwrap().complex_fields().is_locked);
    assert!(!locked());
    crate::scenario::world_views::write_world(|w| {
        w.units_mut().get_mut(f.soldier_id).unwrap().complex.is_locked = true;
    });
    assert!(locked());
    // Detached effects remain usable by their owners but cease to be scenario rows.
    let shared = crate::world::game_hooks::test_shared();
    let records = &shared.graphic_effects;
    records.replace(vec![Some(crate::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { kind: 0x3d, ..Default::default() },
        object: None,
        linked: [u32::MAX; 3],
    })]);
    let row = records.id(0).unwrap();
    assert_eq!(graphic_kind(records, row), GraphicKind::Weather);
    records.replace(Vec::new());
    assert_eq!(graphic_kind(records, row), GraphicKind::Single);
    assert_eq!(records.read(row, |r| r.fields.kind), Some(0x3d));
    assert!(records.id(0).is_none());
}

#[test]
fn capture_reads_owned_queues_tile_links_and_player_points() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let soldier = f.soldier_addr;
    let player = Some(f.player_key);
    write_world(|world| {
        let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
        civ.available_points = 13;
        civ.max_points = 27;
        world.units_mut().chain_first = Some(f.soldier_id);
        let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
        unit.tile_node = Some(crate::world::unit::RtsUnitLink { next: Some(f.tree_addr), prev: None });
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
    assert_eq!(read_world(|world| capture_placed_after(world, None)), Continue(soldier));
    assert_eq!(read_world(|world| capture_placed_after(world, Some(soldier))), Continue(f.tree_addr));
    assert_eq!(read_world(|world| capture_placed_after(world, Some(f.tree_addr))), Break(0));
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
    let goal = write_world(|w| crate::units::goal_obj::goal_new_in(w, EEUnitGoalKind::kGoalHealUnit, false, 0));
    let kind = read_world(|world| capture_goal_kind(world, Some(goal)));
    write_world(|w| crate::units::goal_obj::dealloc_in(w, goal));
    assert_eq!(kind, 15);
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
    owner.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    owner.complex.unit_variables = vec![8, 7];
    let (cid, _) = world.units_mut().insert(owner, false);
    let mut part = Box::new(crate::world::Unit::new(false));
    part.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    part.unit.complex_unit = Some(cid);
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
        UnitEdit::ResourceType(ResourceType::GOLD),
    ] {
        assert_eq!(edit.apply(&mut world, handle), Some(0));
    }
    let state = change_state(&world, handle).unwrap();
    assert_eq!((state.amount, state.flight, state.variables, state.ammo), (-5, 4000, [8, -12, 0], u32::MAX));
    assert_eq!((state.power.1, state.rotting.1, state.reload.1), (8, 91, 7));
    assert_eq!(world.units().get(uid).unwrap().unit.resource_type, ResourceType::GOLD);
    assert_eq!(world.units().get(cid).unwrap().complex.unit_variables, [8, -12]);
    assert_eq!(UnitEdit::Power(0).apply(&mut world, None::<crate::ids::UnitHandle>), None);
    assert_eq!(UnitEdit::FlightTime(0).apply(&mut world, None::<crate::ids::UnitHandle>), Some(0));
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
        world.player_by_handle_mut(fixture.player_key).unwrap().buckets[SOLDIER as usize & 0x7f] =
            crate::units::player_objects::EeRtsUnitBucket { first, count: 1 };
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let id = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
        (manager, id)
    });
    fixture.world.fields.scenario_manager = Some(manager);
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
        let filter = &mut current.element_mut(child).unwrap().as_object_mut().unwrap().fields;
        filter.class = class;
        filter.parent = parent;
        current.manager_mut(installed).unwrap().lists.list_mut(Objects).push(child);
    }
    let lists = ScenarioLists::new(&current, Some(installed));
    let scene = fixture_scene(Some(header));
    let pick = |index| {
        fixture_scene(None).owner().update(|sim_world| {
            let pick = scene.records(|records| records.class_pick(&lists, index), sim_world);
            scene.choose_class(pick, sim_world)
        })
    };
    assert_eq!(pick(0), Some(crate::ids::ClassId::new(9))); // parent missing from retained manager
    assert_eq!(read(ScenarioRead::ObjectExists(0)), Some(1));
    assert_eq!(read(ScenarioRead::ObjectExists(1)), Some(0));
    write_world(|world| {
        let store = world.scenario_mut();
        let second = store.new_element(Objects);
        let third = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).extend([second, third]);
        store.element_mut(second).unwrap().as_object_mut().unwrap().fields.is_select_on_map = false;
        store.element_mut(third).unwrap().as_object_mut().unwrap().fields.is_select_on_map = false;
        let fields = &mut store.element_mut(id).unwrap().as_object_mut().unwrap().fields;
        fields.is_select_on_map = true;
        fields.selected_by_check = 3;
    });
    assert_eq!(pick(0), Some(crate::ids::ClassId::new(17))); // parent filter comes from installed manager
    assert_eq!(pick(2), None); // cycle in the installed list
    assert_eq!(read(ScenarioRead::ObjectSelectedByCheck(0)), Some(3));
    let parent = write_world(|world| {
        let store = world.scenario_mut();
        let parent = store.manager(manager).unwrap().lists.list(Objects)[1];
        store.element_mut(parent).unwrap().as_object_mut().unwrap().fields.is_select_on_map = true;
        parent
    });
    assert_eq!(pick(0), None);
    write_world(|world| {
        for target in [id, parent] {
            world.scenario_mut().element_mut(target).unwrap().as_object_mut().unwrap().units.items.push(SOLDIER as u32)
        }
    });
    assert_eq!(pick(0), Some(crate::ids::ClassId::new(0x2e7)));
    assert!(!fixture_scene(None)
        .owner()
        .update(|sim_world| fixture_scene(Some(header))
            .records(|records| records.saved(u32::MAX).selected_by(None), sim_world)));
    read_world(|world| assert!(!crate::scenario::object_reads::dry_tile_at(world, [-1, -1])));
    let member = crate::scenario::objeval::MemberCheck { index: 0, include_dead: true };
    fixture_scene(None).owner().update(|sim_world| {
        fixture_scene(Some(header)).records(
            |records| {
                use crate::scenario::placement::PlacementSource;
                assert_eq!(records.live_lists().object(0).unwrap().units.items, [SOLDIER as u32]);
                let selection = records.object_selection(id, Some(member));
                assert_eq!(selection.count, 1);
                // The header's roster names the player whose bucket holds the soldier.
                assert_eq!(selection.candidate.unwrap().id, SOLDIER as i32);
                assert_eq!(records.saved(u32::MAX).attribute(0, false), 0);
                assert_eq!(records.placement_sources(0, NearMode::Reach), [PlacementSource::Radius(1, 1, 5.5)]);
                assert_eq!(records.attribute(u32::MAX, 0, false), 0);
            },
            sim_world,
        )
    });
    fixture_scene(None).owner().update(|sim_world| {
        let player = sim_world.player_by_handle_mut(fixture.player_key).unwrap();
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
    assert_eq!(pick(0), Some(crate::ids::ClassId::new(9)));
}

#[test]
fn object_edits_recheck_limits_and_ignore_created_units_after_retirement() {
    use crate::scenario::{lists::ScenarioElementKind::Objects, objeval::ObjectEdit};
    let owner = TestOwner::new();
    let scene = owner.scene();
    let id = owner.update(|world| world.scenario_mut().new_element(Objects));
    assert!(owner.update(|sim_world| scene.edit(|edit| edit.current().is_none(), sim_world)));
    assert!(owner.update(|sim_world| scene.edit(|mut edit| edit.player(p(16)).is_none(), sim_world)));
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::Created(&[1, 2, 3])), sim_world));
    owner.update(|world| {
        let object = world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap();
        assert_eq!(object.units.items, [1, 2, 3]);
        object.fields.is_dynamic = false;
        object.fields.max_count = 1;
    });
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::FinishRebuild(vec![3, 1, 2])), sim_world));
    let replacement = owner.update(|world| {
        let store = world.scenario_mut();
        let object = store.element(id).unwrap().as_object().unwrap();
        assert_eq!(object.units.items, [3]);
        assert!(object.fields.is_select_on_map);
        store.remove_element(id);
        store.new_element(Objects)
    });
    owner.update(|sim_world| scene.edit(|edit| edit.object(id, ObjectEdit::Created(&[9])), sim_world));
    owner.inspect(|world| {
        assert!(world.scenario().element(replacement).unwrap().as_object().unwrap().units.items.is_empty())
    });
}

fn player_effect_fixture(
) -> (crate::world::view_tests::FakeWorld, crate::World, crate::ids::PlayerId, crate::ids::ScenarioManagerId) {
    let mut header = crate::world::view_tests::FakeWorld::default();
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(2).unwrap();
    let mut p = Box::new(crate::world::Player::new());
    p.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    p.fields.share_bonus = 4;
    world.set_player(slot, p);
    header.rts.players[2] = Some(world.player(slot).unwrap().handle());
    header.rts.player_population_limit = 200;
    let manager = world.scenario_mut().new_manager();
    header.fields.scenario_manager = Some(manager);
    (header, world, slot, manager)
}

#[test]
fn published_slot_identity_survives_without_binding_a_different_players_records() {
    let (mut header, mut first, slot, _) = player_effect_fixture();
    let (_, mut second, _, _) = player_effect_fixture();
    second.skip_handles(9);
    let mut other = Box::new(crate::world::Player::new());
    other.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    second.set_player(slot, other);
    first.player_mut(slot).unwrap().objects.computer_player = Some(crate::ids::PlayerHandle::fixture(0x1234));
    header.fields.current_player = 2;
    header.rts.num_players = 3;
    let published = header.publish_in(&mut first);
    let view = WorldView::fixture(&header);
    let scene = ScenarioContext::from(published);
    let handle = first.player(slot).unwrap().handle();
    assert_eq!(view.current_player_key(), Some(handle));
    assert_eq!(scene.player_choice(4.into(), &first).fixed().ok(), Some(vec![p(2)]));
    let foreign = ScenarioContext::from(header.publish_in(&mut second));
    assert_eq!(foreign.player_choice(4.into(), &second).fixed().ok(), Some(vec![]));
    assert_eq!(scene.roster_slot(p(2), &first).unwrap().resolve(&first), Some(handle));
    assert_eq!(read_from(scene, ScenarioRead::PlayerId(p(2)), &first), Some(2));
    // Both arenas have a player at slot 2. Only the first owns the published player.
    assert!(second.player(slot).is_some());
    assert_eq!(read_from(foreign, ScenarioRead::PlayerId(p(2)), &second), None);
    assert!(roster_player(&second, Some(view), p(2)).is_none());
    assert_eq!(roster_player(&first, Some(view), p(2)).unwrap().key(), handle);
}

#[test]
fn deferred_computer_choice_uses_player_id_and_filters_human_and_missing_slots() {
    use crate::scenario::lists::ScenarioElementKind;
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let (header, mut world, slot, manager) = player_effect_fixture();
    let published = header.publish_in(&mut world);
    let player = world.player_mut(slot).unwrap();
    player.rts.player_id = crate::ids::PlayerId::new(3).unwrap();
    player.kind.kind = EeUnitsPlayerKindTag::Human;
    let mut edit = ScenarioEdit::new(&mut world, Some(published));
    assert_eq!(edit.computer_target(p(2)), None);
    assert_eq!(edit.computer_target(p(16)), None);
    edit.player(p(2)).unwrap().kind.kind = EeUnitsPlayerKindTag::Plain;
    assert!(edit.computer_target(p(2)).is_some());
    edit.defer_computer_effect(p(2), None);
    let pending = world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending);
    assert_eq!(pending.len(), 1);
    assert_eq!(world.scenario().element(pending[0]).unwrap().as_effect().unwrap().fields.player, 9);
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
    assert!(matches!(request.plan(&world, Some(view), p(16)), Plan::Skip));
    let Plan::Apply(change) = request.plan(&world, Some(view), p(2)) else { panic!("expected population change") };
    ScenarioEdit::new(&mut world, Some(published)).attribute(p(2), None, change);
    assert_eq!(world.player(slot).unwrap().fields.share_bonus, 9);
    let pending = world.scenario().manager(manager).unwrap().lists.list(ScenarioElementKind::Pending);
    assert_eq!(pending.len(), 1);
    let fields = &world.scenario().element(pending[0]).unwrap().as_effect().unwrap().fields;
    assert_eq!((fields.player, fields.player_attribute_mode, fields.player_attribute_amount), (8, 0, 209));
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
        player.kind.kind = kind;
        world.set_player(PlayerId::new(slot).unwrap(), player);
    }
    let owner = WorldStore::new(world);
    let scene = ScenarioContext {
        owner: Some(&owner),
        offline: Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false }),
        ..Default::default()
    };
    assert_eq!(owner.update(|sim_world| scene.player_choice(4.into(), sim_world)).fixed().ok(), Some(vec![p(3)]));
    let (player, slots) =
        owner.update(|sim_world| scene.player_choice(1.into(), sim_world)).resolve(true, |low, high| {
            assert_eq!((low, high), (0, 1));
            owner.update(|world| world.player_mut(PlayerId::new(5).unwrap()).unwrap().kind.kind = Computer);
            0
        });
    assert_eq!((player, slots), (Some(p(5)), vec![p(5)]));
    assert_eq!(owner.update(|sim_world| scene.player_choice(3.into(), sim_world)).fixed().ok(), Some(vec![p(1)]));
    assert_eq!(owner.update(|sim_world| scene.player_choice(4.into(), sim_world)).fixed().ok(), Some(vec![p(3), p(5)]));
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
    let recipient = owner.inspect(|world| scene.roster_slot(p(2), world)).unwrap();
    let mut replacement = Box::new(Player::new());
    let handle = owner.update(|world| world.name_player(&mut replacement));
    let original = owner.update(|world| world.set_player(slot, replacement)).unwrap();
    assert_ne!(original.handle(), handle);
    assert_eq!(owner.update(|sim_world| scene.edit(|phase| phase.roster_slot(p(2)), sim_world)), Some(handle));
    assert_eq!(owner.inspect(|world| recipient.resolve(world)), Some(handle));
    assert_eq!(owner.update(|sim_world| scene.edit(|phase| phase.roster_slot(p(3)), sim_world)), None);
}

#[test]
fn indexed_scan_keeps_fixed_owners_borrowed_but_suspends_for_draws_and_capture() {
    use crate::scenario::{lists::ScenarioElementKind::Objects, objeval::Boundary, trigger_members::OfflineTrigger};
    let mut world = crate::World::new();
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let id = store.new_element(Objects);
    store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(id);
    let fields = &mut store.element_mut(id).unwrap().as_object_mut().unwrap().fields;
    fields.owner = 7;
    fields.is_dynamic = true;
    fields.is_select_on_map = false;
    fields.parent = 0;
    fields.min_count = 0;
    let start = |world: &mut crate::World, seed| {
        let mut phase = ScenarioEdit::new(world, None);
        phase.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
        phase
            .start_scan(false, seed, |records, seed| {
                let lists = records.current_lists();
                let selected = crate::scenario::objeval::Start::at(&lists, 0, seed)?;
                Some((selected, lists.object(0)?.units.items.len()))
            })
            .unwrap()
    };
    world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap().units.items.push(7);
    let crate::scenario::objeval::Evaluation { start: snapshot, scan, boundary, inputs } = start(&mut world, Some(51));
    assert_eq!(inputs, 1);
    assert_eq!(scan.area, snapshot.fields.area);
    assert_eq!(snapshot.before.unwrap().count, 1);
    assert!(world.scenario().element(id).unwrap().as_object().unwrap().units.items.is_empty());
    assert!(matches!(boundary, Boundary::Owners { from_parent: false, choice: 7 }));
    assert!(matches!(start(&mut world, None).boundary, Boundary::Complete(false)));
    world.scenario_mut().element_mut(id).unwrap().as_object_mut().unwrap().fields.owner = 5;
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
    let anchor = &mut world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().fields.anchor;
    anchor.x = -1;
    anchor.y = 3;
    assert!(query(&mut world, 1).is_none());
    assert!(matches!(query(&mut world, 0), Some((AreaTarget::OffMap, None))));
    world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().fields.anchor.x = -10000;
    assert!(matches!(query(&mut world, 0), Some((AreaTarget::Unset, None))));
}

#[test]
fn area_queries_keep_missing_unit_distinct_from_missing_area() {
    use crate::scenario::{lists::ScenarioElementKind::Areas, trigger_members::OfflineTrigger};
    let owner = TestOwner::new();
    let manager = owner.update(|world| {
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let id = store.new_element(Areas);
        store.manager_mut(manager).unwrap().lists.list_mut(Areas).push(id);
        store.element_mut(id).unwrap().as_area_mut().unwrap().fields.set_rectangle(
            crate::scenario::area_fields::EeScenarioAreaRect { left: 2., top: 1., right: 5., bottom: 4. },
        );
        manager
    });
    let mut scene = owner.scene();
    scene.offline = Some(OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false });
    use crate::scenario::area::AreaPoint;
    owner.update(|world| {
        let unit = AreaPoint::Unit(crate::ids::SavedUnitId::new(7));
        assert_eq!(scene.area_contains(1, unit, world), None);
        assert_eq!(scene.area_contains(0, unit, world), Some(false));
        assert_eq!(scene.area_contains(0, AreaPoint::Tile(2, 4), world), Some(true));
        assert_eq!(scene.area_contains(0, AreaPoint::Tile(6, 4), world), Some(false));
        assert_eq!(scene.area_contains(u32::MAX, AreaPoint::Tile(2, 4), world), None);
    });
}

use super::*;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;

fn roster<const N: usize>(ids: [u32; N]) -> [Option<SavedUnitId>; N] {
    ids.map(|id| SavedUnitId::from_record(id as i32))
}

#[test]
fn herd_draws_observe_reseeds_and_never_charge_a_replacement_session() {
    use crate::world::game_hooks::TestOwner;
    use std::sync::Arc;
    let owner = Arc::new(TestOwner::default());
    let game: &dyn GameWorld = owner.as_ref();
    let session = game.inspect(|world| world.shared.clone());

    game.update(|world| {
        world.observe_draws(|_, world| {
            world.ignore_draws();
            world.restore_gameplay_seed(73);
        });
    });
    let mut expected = ee_base::random::RandomStream::default();
    assert_eq!(game.update(|world| herd_draw(game, &session, world)), expected.generate());
    expected.set_seed(73);
    assert_eq!(game.update(|world| herd_draw(game, &session, world)), expected.generate());
    assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());
    game.update(|world| *world = crate::World::new());
    let seed = game.inspect(crate::World::gameplay_seed);
    assert_eq!(game.update(|world| herd_draw(game, &session, world)), 0.);
    assert_eq!(game.inspect(crate::World::gameplay_seed), seed);
}

#[test]
fn a_new_grazing_point_binds_live_tiles_but_a_sparse_retry_cannot_switch_sessions() {
    use crate::astar::continent_grid::TilePoint;
    use crate::world::game_hooks::TestOwner;
    use std::sync::Arc;
    let owner = Arc::new(TestOwner::default());
    let game: &dyn GameWorld = owner.as_ref();
    let initial = crate::World::new().shared.clone();
    let area = game.update(|world| {
        let (_, town) = world.towns_mut().alloc_town(None::<crate::ids::PlayerHandle>);
        world.towns_mut().get_mut(town).unwrap().area.tiles.set.create(&[TilePoint { x: 4, y: 6 }]);
        town
    });
    let sample = || {
        game.update(|sim_world| {
            terrain_point(game, &initial, |_| ((), Some(TerrainTarget::Area(area.into()))), sim_world)
        })
        .1
    };
    let point = sample().unwrap();
    assert_eq!([point.x, point.y], [4, 6]);
    let mut expected = ee_base::random::RandomStream::default();
    for _ in 0..3 {
        expected.generate();
    }
    assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());

    let replacement = initial.clone();
    game.update(|world| {
        world.observe_draws(move |_, world| {
            world.ignore_draws();
            world.shared = replacement.clone();
        });
    });
    assert!(sample().is_none());
    expected.generate();
    assert_eq!(game.inspect(crate::World::gameplay_seed), expected.seed());
}

#[test]
fn edge_corners_share_a_resolved_read_but_see_map_changes_after_a_draw() {
    use super::super::herd::EeHerdPoint;
    use crate::astar::{cm::EeAStarCmTable, continent_grid::TilePoint, world_view::install_manager};
    use std::{
        panic::Location,
        sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            Arc, Mutex,
        },
    };

    #[derive(Default)]
    struct Probe {
        world: Mutex<crate::World>,
        reads: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn read(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.reads.fetch_add(1, Relaxed);
            f(&self.world.try_lock().unwrap());
        }
        fn write(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            f(&mut self.world.try_lock().unwrap());
        }
    }
    let owner = Arc::new(Probe::default());
    let (edge, session) = {
        let mut world = owner.world.lock().unwrap();
        let table = EeAStarCmTable::Continents;
        let (_, edge) = world.areas_mut().alloc(table);
        world.areas_mut().continent_mut(edge).unwrap().rec.category = Some(ContinentCategory::MapEdge);
        install_manager(&mut world).tables_mut().tables[table as usize] = vec![None, Some(edge)];
        (edge, world.shared.clone())
    };
    let pick = || {
        (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| terrain_point(owner.as_ref(), &session, |_| ((), Some(TerrainTarget::Edge)), sim_world))
            .1
    };
    // Empty runs resolve directly to (0,0) after the region draw.
    assert_eq!(pick(), Some(EeHerdPoint::new(-10, -10)));
    assert_eq!(owner.reads.swap(0, Relaxed), 0);

    owner
        .world
        .lock()
        .unwrap()
        .areas_mut()
        .continent_mut(edge)
        .unwrap()
        .base
        .tiles
        .set
        .create(&[TilePoint { x: 10, y: 10 }]);
    let draws = Arc::new(AtomicUsize::new(0));
    let count = draws.clone();

    let observer = move |_, world: &mut crate::World| {
        // On the last sparse-coordinate draw put the first corner on the map.
        if count.fetch_add(1, Relaxed) == 3 {
            world.ignore_draws();
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.rts.size = 1;
            map.reserve_tiles(1);
            map.reset_grid(1);
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(0, 0, Some(index));
            world.install_map(map);
        }
    };
    owner.world.lock().unwrap().observe_draws(observer);
    assert_eq!(pick(), Some(EeHerdPoint::new(20, 0)));
    assert_eq!(draws.load(Relaxed), 4);
    assert_eq!(owner.reads.load(Relaxed), 0);
}

#[test]
fn installed_herds_choose_only_living_boats_in_their_own_sea() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Unit, UnitClass, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 4;
    map.init_unit_regions(1, 4);
    let class = crate::ids::ClassId::new(1);
    let mut boat = UnitClass::new();
    boat.fields.unit_type = known::unit::S04_FISHING_BOAT_BRONZE;
    boat.fields.domains = Domains::SEA;
    world.unit_classes_mut().insert(class, boat);
    let ships = [(1, 5), (2, 7), (1, 0)].map(|(y, hp)| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.rts.tile_xy = Some([1, y]);
        unit.unit.hit_points = hp;
        unit.unit.unit_class = Some(class);
        let (_, handle) = world.units_mut().insert(unit, false);
        map.unit_regions_mut().unwrap().add(0, 0, Some(handle));
        handle
    });
    world.install_map(map);
    let mut cm = EeAStarCmRecord::new();
    cm.width = 4;
    cm.height = 4;
    let mut grid = vec![1; 16];
    grid[6] = 2; // Column-major tile (1,2).
    cm.continent_ids = Some(grid.into());
    let mut continents = vec![None];
    for id in [1, 2] {
        let (_, handle) = world.areas_mut().alloc(EeAStarCmTable::Continents);
        let c = world.areas_mut().continent_mut(handle).unwrap();
        c.rec.id = id;
        c.rec.category = Some(ContinentCategory::Water);
        c.base.area.hull_bounds.right = 3;
        c.base.area.hull_bounds.bottom = 3;
        continents.push(Some(handle));
    }
    cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = continents;
    crate::astar::pm::install_standalone(&mut world, cm);
    let hunt = |w: &mut crate::World, sea| {
        let fields = crate::cp::herd::EeHerdFields { continent: sea, ..Default::default() };
        let data = w.data().clone();
        let search = TargetSearch::Begin {
            hunter: None,
            fields: &fields,
            data: &data,
            query: TargetQuery::Ships(ShipSearch::Hunt),
        };
        search.apply_in(w).break_value().unwrap().0
    };
    assert_eq!(hunt(&mut world, 1), Targets::Keep);
    world.set_standalone_rate(2, 1.);
    assert_eq!(hunt(&mut world, 1), Targets::Ships(vec![ships[0]]));
    assert_eq!(hunt(&mut world, 2), Targets::Ships(vec![ships[1]]));
    assert_eq!(destination(&world, [1, 1].into(), 1), Some(4));
    assert_eq!(destination(&world, [1, 2].into(), 1), None);
    let header = FakeWorld::default();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert_eq!(hunt(&mut world, 1), Targets::Keep);
    assert_eq!(destination(&world, [1, 1].into(), 1), None);
}

#[test]
fn disengage_resolves_after_release_but_applies_to_the_pre_shuffle_roster() {
    use std::ops::ControlFlow::{Break, Continue};
    let mut world = crate::World::new();
    let mut animal = || {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.graze_time = 51;
        world.units_mut().insert(unit, false)
    };
    let (id, old) = animal();
    let (a, first) = animal();
    let (b, second) = animal();
    world.units_mut().set_holders(id, 1);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, old), (8, first)], false);
    let mut fields = crate::cp::herd::EeHerdFields { target: Some(SavedUnitId::new(7)), ..Default::default() };
    fields.lists.units = roster([8, 9]).to_vec();
    let data = world.data().clone();
    let start = |query| TargetSearch::Begin { hunter: None, fields: &fields, data: &data, query };
    let Break((Targets::Grazers(units), _)) = start(TargetQuery::Rest).apply_in(&mut world) else {
        panic!("attack keeps target")
    };
    assert_eq!(units, [Some(first), None]);
    let Continue((_, resume)) = start(TargetQuery::Disengage).apply_in(&mut world) else {
        panic!("pursuit drops target")
    };
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(8, second)], false);
    let Break((Targets::Grazers(units), _)) = TargetSearch::Resume(resume).apply_in(&mut world) else {
        panic!("resume")
    };
    assert_eq!(units, [Some(second), None]);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(8, first)], false);
    assert!(GrazeTimers::Set { units: &units, time: 0 }.apply_in(&mut world).is_none());
    assert_eq!(world.units().get(a).unwrap().complex.graze_time, 51);
    assert_eq!(world.units().get(b).unwrap().complex.graze_time, 0);
}

#[test]
fn prey_search_keeps_the_leader_but_rechecks_the_roster_after_final_release() {
    use std::ops::ControlFlow::{Break, Continue};
    let mut w = crate::World::new();
    let mut animal = |x: f32| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.physical_model.location.m[0][3] = x;
        w.units_mut().insert(unit, false)
    };
    let (old_id, old) = animal(6.);
    let (_, leader) = animal(1.);
    let (_, near) = animal(3.);
    let (_, far) = animal(12.);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, old), (8, leader), (9, near), (10, far)], false);
    let (_, hunter) = w.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    let (_, prey) = w.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    let record = w.areas_mut().herd_fields_mut(prey).unwrap();
    record.animal_id = 2;
    record.animal = 1;
    record.continent = 4;
    record.lists.units = roster([10]).to_vec();
    let mut player = Box::new(crate::world::Player::new());
    player.lists.get_or_insert_default().herds = vec![Some(prey)];
    let fields = crate::cp::herd::EeHerdFields {
        player: crate::units::obj_fields::ImageLink::Live(w.name_player(&mut player)),
        leader: Some(SavedUnitId::new(8)),
        target: Some(SavedUnitId::new(7)),
        animal_id: 1,
        continent: 4,
        ..Default::default()
    };
    w.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let data = w.data().clone();
    let start = || TargetSearch::Begin { hunter: Some(hunter), fields: &fields, data: &data, query: TargetQuery::Prey };
    w.units_mut().set_holders(old_id, 2);
    let Break((first, notes)) = start().apply_in(&mut w) else { panic!("retained target") };
    notes.commit();
    assert_eq!(first, Targets::Prey(Some(far)));
    let Continue((release, region)) = start().apply_in(&mut w) else { panic!("last holder") };
    drop(release);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(8, far), (9, near), (10, far)], false);
    w.areas_mut().herd_fields_mut(prey).unwrap().lists.units = roster([10, 9]).to_vec();
    let Break((second, notes)) = TargetSearch::Resume(region).apply_in(&mut w) else { panic!("resume once") };
    notes.commit();
    assert_eq!(second, Targets::Prey(Some(near)));
    let ship = TargetSearch::Begin {
        hunter: Some(hunter),
        fields: &fields,
        data: &data,
        query: TargetQuery::Ships(ShipSearch::Hunt),
    };
    assert!(matches!(ship.apply_in(&mut w), Break((Targets::Keep, _))));
}

#[test]
fn join_and_retaliation_read_the_live_roster_before_callbacks() {
    let mut w = crate::World::new();
    let key = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.family = FamilyId::new(0);
    class.fields.is_flare = false;
    let class = w.unit_classes_mut().insert(key, class);
    w.unit_classes_mut().damage =
        crate::combat::damage_table::DamageTables::build(&[[100; crate::combat::DAMAGE_COLUMNS]], 1., 1., 1.);
    let mut attacker = Box::new(crate::world::Unit::new(true));
    attacker.unit.unit_class = Some(key);
    attacker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (attacker, target) = w.units_mut().insert(attacker, false);
    let mut animal = Box::new(crate::world::Unit::new(true));
    animal.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    animal.complex.last_attacker = Some(attacker);
    animal.rts.tile_xy = Some([4, 5]);
    let (_, unit) = w.units_mut().insert(animal, false);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, unit)], false);
    let ids = &roster([7, 8]);
    let (tiles, mut member) = GrazeTimers::Joined { unit, time: 456, ids }.apply_in(&mut w).unwrap();
    assert_eq!((member.graze_time, member.last_attacker), (456, Some(target)));
    assert_eq!(tiles, [crate::cp::herd::EeHerdPoint::default(), crate::cp::herd::EeHerdPoint::new(4, 5)]);
    member.attack = 0;
    assert_eq!(counter_attack(&w, &member, ids), None);
    member.attack = 1;
    member.ammo_type = 0;
    assert_eq!(counter_attack(&w, &member, ids), Some((target, vec![Some(unit), None])));
    w.unit_classes_mut().by_handle_mut(class).unwrap().fields.is_flare = true;
    assert_eq!(counter_attack(&w, &member, ids), None);
}

#[test]
fn a_member_edit_targets_the_herd_selected_before_the_callback() {
    use crate::astar::objects::AreaEdit;
    use crate::world::game_hooks::{GameWorld, TestOwner};
    let owner: &dyn GameWorld = &TestOwner::default();
    let (unit, first, second) = owner.update(|world| {
        let first = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd).1;
        let second = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd).1;
        let mut animal = Box::new(crate::world::Unit::new(true));
        animal.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        animal.complex.herd = Some(first);
        (world.units_mut().insert(animal, false).1, first, second)
    });
    owner.update(|sim_world| {
        AreaEdit::run_phase(
            owner,
            |w| member_edit(w, unit),
            |_, herd, _, _| std::ops::ControlFlow::Continue(herd),
            |fields, herd, _sim_world| {
                assert_eq!(herd, Some(first));
                {
                    let world = &mut *_sim_world;
                    world.units_mut().get_by_handle_mut(unit).unwrap().complex.herd = Some(second)
                }
                fields.state = 7;
            },
            sim_world,
        )
    });
    owner.inspect(|world| {
        assert_eq!(world.areas().herd_fields(first).unwrap().state, 7);
        assert_ne!(world.areas().herd_fields(second).unwrap().state, 7);
        assert!(matches!(member_edit(world, unit), AreaEdit::Update(h) if h == Some(second)));
        assert!(matches!(member_edit(world, UnitHandle::fixture(usize::MAX)), AreaEdit::Update(None)));
    });
}

#[test]
fn leaving_checks_the_live_queue_and_floors_negative_coordinates() {
    use crate::cp::herd::ExitState;
    use crate::units::location::EeUnitsLocationGoal;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    w.install_map(map);
    let mut animal = Box::new(crate::world::Unit::new(true));
    animal.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    animal.physical_model.location.m[0][3] = 0.5;
    animal.physical_model.location.m[1][3] = 0.5;
    let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let other = w.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    animal.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
        goals: vec![Some(goal), None, Some(other)],
        ..Default::default()
    }));
    let (id, unit) = w.units_mut().insert(animal, false);
    assert_eq!(exit_state_in(&w, Some(unit)), ExitState::NeedsGoal);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, unit)], false);
    let entries = roster([7, 7]);
    let mut walk = crate::cp::herd::ExitWalk::new(&entries);
    assert_eq!(walk.next_unit(&w), Some(Some(unit)));
    let location = EeUnitsLocationGoal { location: [-0.25, 0.5, 0.], ..Default::default() };
    w.goals_mut().set_kind_state(goal, crate::world::GoalKind::Location(location));
    assert_eq!(exit_state_in(&w, Some(unit)), ExitState::HeadingOut);
    assert_eq!(walk.next_unit(&w), None);
    assert!(!walk.all_outside);
    w.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = -0.1;
    assert_eq!(exit_state_in(&w, Some(unit)), ExitState::Outside);
}

#[test]
fn birth_and_growth_read_the_post_callback_records() {
    let mut w = crate::World::new();
    let species = ee_data::tables::EeDataAnimalFields { unit_type: 3, newborn_growth: 0.25, ..Default::default() };
    std::sync::Arc::make_mut(&mut w.data).animals = vec![(species, 0)];
    let class = w.unit_classes_mut().insert(crate::ids::ClassId::new(3), crate::world::UnitClass::new());
    let mut mother = Box::new(crate::world::Unit::new(true));
    mother.rts.tile_xy = Some([8, 4]);
    let (id, parent) = w.units_mut().insert(mother, false);
    assert!(Birth { parent, animal: 0 }.select_in(&w).is_none());
    let plan = Birth { parent, animal: 1 }.select_in(&w).unwrap();
    assert_eq!(
        (plan.class, plan.tile, plan.player, plan.growth),
        (Some(class), [8, 4], crate::ids::PlayerId::GAIA, 0.25)
    );
    let mut child = Box::new(crate::world::Unit::new(true));
    child.rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    assert!(!is_newborn_animal(&child));
    child.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    child.complex.holder = Some(id);
    child.complex.growth = 1.0;
    let (child, young) = w.units_mut().insert(child, false);
    assert!(is_newborn_animal(w.units().get(child).unwrap()));
    w.unit_classes_mut().by_handle_mut(class).unwrap().fields.target_search_interval = 37;
    let initialized =
        Newborn { class: Some(class), created: Some(young), growth: plan.growth, now: u32::MAX }.apply_in(&mut w);
    assert_eq!(initialized, Some(young));
    let fields = &w.units().get(child).unwrap().complex;
    assert_eq!((fields.grow_time, fields.target_search_timer), (3999, 37));
    assert_eq!((fields.growth, fields.holder), (plan.growth, Some(id)));
}

#[test]
fn only_chase_keeps_the_circle_and_moves_never_request_a_draw() {
    use crate::cp::herd::Formation;
    use crate::formations::units::{formation_dereference_in, formation_fields_in};
    let mut w = crate::World::new();
    let center = ee_base::math::types::Ge3DPoint { x: 5.0, y: 7.0, z: 9.0 };
    let session = w.shared.clone();
    let seed = w.gameplay_seed();
    for tile in [[-1, -1], [5, 7]] {
        let movement =
            CirclePlacement::Start(Formation::MoveTo { tile: tile.into(), continent: 0, radius: 2.0 }, &[], &session);
        assert!(movement.apply_in(&mut w).is_break());
        assert!(w.formations.is_empty());
    }
    let mut animal = Box::new(crate::world::Unit::new(true));
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.outer_collision_sphere = 0.5;
    w.unit_classes_mut().insert(class_id, class);
    animal.unit.unit_class = Some(class_id);
    let m = &mut animal.physical_model.location.m;
    m[0][3] = center.x;
    m[1][3] = center.y;
    m[2][3] = center.z;
    animal.complex.graze_time = 37;
    let (id, target) = w.units_mut().insert(animal, false);
    let holders = w.units().holders(id).unwrap();
    assert_eq!(JoinHerd { unit: target, herd: Some(HerdHandle::fixture(42)) }.apply_in(&mut w), (false, 37));
    assert_eq!(w.units().holders(id), Some(holders + 1));
    assert_eq!(w.units().get(id).unwrap().complex.herd, Some(HerdHandle::fixture(42)));
    assert_eq!(w.gameplay_seed(), seed);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, target)], false);
    let entries = roster([7]);
    let quiet = CirclePlacement::Start(Formation::Surround { target }, &entries, &session);
    let (members, slots) = quiet.apply_in(&mut w).break_value().unwrap();
    assert_eq!(members, [Some(target)]);
    assert_eq!(slots.len(), 1);
    let mut expected = ee_base::random::RandomStream::default();
    expected.set_seed(seed);
    expected.generate();
    assert_eq!(w.gameplay_seed(), expected.seed());
    let foreign = crate::World::new().shared.clone();
    let stale = CirclePlacement::Start(Formation::Surround { target }, &entries, &foreign);
    let deferred = stale.apply_in(&mut w).continue_value().unwrap();
    assert_eq!(w.gameplay_seed(), expected.seed());
    formation_dereference_in(&mut w, deferred.handle);
    w.observe_draws(|_, _| panic!("draw inside placement"));
    for (plan, keep) in
        [(Formation::Surround { target }, false), (Formation::Chase { target_id: SavedUnitId::new(7) }, true)]
    {
        w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, target)], false);
        let start = CirclePlacement::Start(plan, &entries, &session);
        let pending = start.apply_in(&mut w).continue_value().unwrap();
        let circle = pending.handle;
        assert_eq!(pending.retain, keep);
        assert_eq!(formation_fields_in(&w, circle).center, [5.0, 7.0, 9.0]);
        assert_eq!(formation_fields_in(&w, circle).min_radius, 0.5);
        // Do not resolve member IDs again after yielding for the draw.
        w.unit_ids = Default::default();
        let (members, slots) = CirclePlacement::Resume(pending, 1.75).apply_in(&mut w).break_value().unwrap();
        assert_eq!(members, [Some(target)]);
        assert_eq!(slots.len(), 1);
        if keep {
            assert_eq!(formation_fields_in(&w, circle).min_radius, 1.75);
            formation_dereference_in(&mut w, circle);
        }
        assert!(w.formations.is_empty());
    }
}

#[test]
fn native_missing_leader_uses_finished_hp_and_keeps_first_tie_and_saved_leader() {
    let mut world = crate::World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.animals.push((ee_data::tables::EeDataAnimalFields { has_leader: true, ..Default::default() }, 0));
    world.install_data(std::sync::Arc::new(data));
    let (_, herd) = world.areas_mut().alloc_herd(AreaType::Herd);
    let fields = world.areas_mut().herd_fields_mut(herd).unwrap();
    fields.leader = None;
    fields.animal = 1;
    fields.lists.units = roster([31, 18, 9]).to_vec();
    let [weak, first, tied] = [(31, 1.0f32, 10), (18, 0.5, 80), (9, 1.0, 40)].map(|(id, fraction, max)| {
        let mut member = Box::new(crate::world::Unit::new(true));
        member.rts.unit_id = id;
        member.unit.hit_points = fraction.to_bits() as i32;
        crate::units::unit_load::finish_hit_points(&mut member.unit, max);
        let (key, handle) = world.units_mut().insert(member, false);
        world.unit_ids.register(id, handle);
        key
    });
    let before = world.units().holders(first).unwrap();
    elect_native_leader(&mut world, herd).unwrap();
    world.units_mut().get_mut(tied).unwrap().unit.hit_points = 100;
    elect_native_leader(&mut world, herd).unwrap();
    assert_eq!(world.areas().herd_fields(herd).unwrap().leader, Some(SavedUnitId::new(18)));
    assert_eq!(world.units().holders(first), Some(before + 1));
    assert_eq!(world.units().holders(weak), Some(before));
    assert_eq!(world.units().holders(tied), Some(before));
}

#[test]
fn a_held_newborn_stays_with_its_parent_across_a_terrain_region_change() {
    use crate::cp::herd::{EeHerdFields, EeHerdPoint, EeHerdUnit};
    let mut world = crate::World::new();
    world.set_player(crate::ids::PlayerId::GAIA, Box::new(crate::world::Player::new()));
    let owner = world.player_key(crate::ids::PlayerId::GAIA);
    let point = EeHerdPoint::new(67, 91);
    let mut saved = EeHerdFields {
        player: crate::units::obj_fields::ImageLink::to(owner),
        animal_id: 5,
        max_units: 4,
        continent: 2,
        radius_squared: 400,
        ..Default::default()
    };
    saved.lists.loaded_tiles = Some(vec![point]);
    saved.lists.units = roster([37, 38]).to_vec();
    let home = stage_native(&mut world, &saved).unwrap();
    saved.lists.units = roster([35, 36]).to_vec();
    let other = stage_native(&mut world, &saved).unwrap();

    let mut parent = Box::new(crate::world::Unit::new(true));
    parent.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    parent.rts.unit_id = 37;
    parent.rts.tile_xy = Some([67, 91]);
    parent.rts.is_valid = true;
    parent.complex.growth = 1.0;
    parent.complex.herd = Some(home);
    let (parent_id, holder) = world.units_mut().insert(parent, false);
    world.unit_ids.register(37, holder);
    let mut chick = Box::new(crate::world::Unit::new(true));
    chick.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    chick.rts.unit_id = 570;
    chick.rts.is_valid = true;
    chick.rts.tile_xy = Some([67, 91]);
    chick.complex.growth = 0.45;
    chick.complex.holder = Some(parent_id);
    let (child_id, child) = world.units_mut().insert(chick, false);
    world.unit_ids.register(570, child);
    world.units_mut().get_mut(parent_id).unwrap().complex.held_units.push(Some(child_id));
    let young = EeHerdUnit { player: owner, animal_id: 5, ..member_record(&world, child) };
    assert_eq!((young.tile, young.holder), (point, Some(holder)));

    // The herd was founded in region 2. This tile now reports a different region.
    assert!(can_join(&world, home, &young));
    assert!(!can_join(&world, other, &young));
    assert!(!can_join(&world, home, &EeHerdUnit { holder: None, ..young }));
    assert!(!can_join(&world, home, &EeHerdUnit { growth: 1.0, ..young }));
    assert!(!can_join(&world, home, &EeHerdUnit { player: None, ..young }));
    assert!(!can_join(&world, home, &EeHerdUnit { animal_id: 6, ..young }));
    world.areas_mut().herd_fields_mut(home).unwrap().max_units = 2;
    assert!(!can_join(&world, home, &young));
    world.areas_mut().herd_fields_mut(home).unwrap().max_units = 4;
    // An empty roster slot cannot stand in for a missing parent or child.
    assert!(!can_join(&world, home, &EeHerdUnit { saved: None, ..young }));
    world.areas_mut().herd_fields_mut(home).unwrap().lists.units[0] = None;
    assert!(!can_join(&world, home, &young));
    world.units_mut().get_mut(parent_id).unwrap().rts.unit_id = u32::MAX;
    assert!(!can_join(&world, home, &young));
    world.units_mut().get_mut(parent_id).unwrap().rts.unit_id = 37;
    world.areas_mut().herd_fields_mut(home).unwrap().lists.units[0] = Some(SavedUnitId::new(37));
    world.units_mut().get_mut(parent_id).unwrap().rts.is_valid = false;
    assert!(!can_join(&world, home, &young));
    world.units_mut().get_mut(parent_id).unwrap().rts.is_valid = true;
    world.units_mut().get_mut(parent_id).unwrap().complex.held_units.clear();
    assert!(!can_join(&world, home, &young));
    // An ordinary local candidate still uses the existing territory check.
    world.areas_mut().herd_fields_mut(other).unwrap().continent = 0;
    assert!(can_join(&world, other, &EeHerdUnit { holder: None, growth: 1.0, ..young }));
}

#[test]
fn native_herd_restores_saved_territory_and_each_member_hold() {
    use crate::cp::herd::{EeHerdFields, EeHerdPoint};
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(0).unwrap();
    let mut member = Box::new(crate::world::Unit::new(true));
    member.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    member.rts.unit_id = 17;
    member.complex.growth = 0.5;
    let (key, handle) = world.units_mut().insert(member, false);
    world.unit_ids.register(17, handle);
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[17].first = Some(handle);
    player.buckets[17].count = 1;
    world.set_player(slot, player);
    let before = world.units().holders(key).unwrap();
    let mut saved = EeHerdFields {
        leader: Some(SavedUnitId::new(17)),
        target: Some(SavedUnitId::new(17)),
        continent: 4,
        ..Default::default()
    };
    saved.lists.units = roster([17, 42]).to_vec();
    saved.lists.loaded_tiles = Some(vec![EeHerdPoint::new(5, 6), EeHerdPoint::new(6, 6)]);
    let area = stage_native(&mut world, &saved).unwrap();
    assert_eq!(crate::astar::cm_io::area_tile_count_in(&world, area), 2);
    link_native(&mut world, area).unwrap();
    let herd = world.areas().herd_fields(area).unwrap();
    assert!(herd.is_active);
    assert_eq!(herd.lists.units, roster([17]));
    assert_eq!(
        (herd.leader, herd.target, herd.num_young, herd.continent),
        (Some(SavedUnitId::new(17)), Some(SavedUnitId::new(17)), 1, 4)
    );
    assert_eq!(herd.player, crate::units::obj_fields::ImageLink::to(world.player_key(slot)));
    assert_eq!(world.units().holders(key), Some(before + 3));
    assert_eq!(world.units().get(key).unwrap().complex.herd, Some(area));
}

#[test]
fn roster_repair_resolves_player_and_drops_missing_members_before_media() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::from_index(2).unwrap();
    world.set_player(slot, Box::new(crate::world::Player::new()));
    let mut data = ee_data::tables::SimulationData::default();
    data.animals.push((ee_data::tables::EeDataAnimalFields { herd_radius: 9, ..Default::default() }, 0));
    world.install_data(std::sync::Arc::new(data));
    let mut f = crate::cp::herd::EeHerdFields {
        player: crate::units::obj_fields::ImageLink::Saved(2),
        animal: 0,
        leader: Some(SavedUnitId::new(42)),
        ..Default::default()
    };
    f.lists.units = roster([42, u32::MAX, 13]).to_vec();
    restore_roster(&mut world, Some(HerdHandle::fixture(37)), &mut f);
    assert_eq!(f.player, crate::units::obj_fields::ImageLink::to(world.player_key(slot)));
    assert_eq!((f.animal, f.radius_squared, f.leader), (1, 81, None));
    assert!(f.lists.units.is_empty());
}

#[test]
fn saved_member_selection_observes_shadowing_and_retains_empty_slots() {
    let mut w = crate::World::new();
    let (_, prior) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (_, current) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    assert_eq!(RestoredMember(SavedUnitId::new(42)).select_in(&w), None);
    let generations = [(42, prior), (42, current)];
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&generations, false);
    let mut fields = crate::cp::herd::EeHerdFields { leader: None, ..Default::default() };
    fields.lists.units = roster([42, 7]).to_vec();
    let search = PreySearch::begin(&w, None, &fields, w.data());
    assert_eq!(search.leader, Some(current));
    w.units_mut().get_by_handle_mut(current).unwrap().unit.hit_points = 47;
    w.units_mut().get_by_handle_mut(prior).unwrap().unit.hit_points = 16;
    let member = |world: &crate::World| {
        super::super::herd::Member::from(SavedMember(Some(SavedUnitId::new(42))).select_in(world).unwrap())
    };
    assert_eq!(member(&w).hit_points, 47);
    let ids = roster([u32::MAX, 42, 7, 42]);
    assert_eq!(HerdMembers(&ids).select_in(&w), Some(vec![None, Some(current), None, Some(current)]));
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&generations, true);
    assert_eq!(HerdMembers(&ids).select_in(&w), Some(vec![None, Some(prior), None, Some(prior)]));
    assert_eq!(member(&w).hit_points, 16);
    assert_eq!(search.leader, Some(current));
    assert!(search.herds.is_empty());
    assert_eq!(PreySearch::begin(&w, None, &fields, w.data()).leader, Some(prior));
    let (_, hunter) = w.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    let (_, prey) = w.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
    w.areas_mut().herd_fields_mut(prey).unwrap().lists.units = ids.to_vec();
    let (members, measurements) = NearestPrey { hunter: Some(hunter), herds: &[prey] }.select_in(&w).unwrap();
    measurements.commit();
    assert_eq!(members, [None, Some(prior), None, Some(prior)]);
}

#[test]
fn tile_checks_keep_prepend_order_and_exempt_held_members() {
    let mut w = crate::World::new();
    let cid = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.terrain_types[3] = true;
    class.fields.attack = 17;
    w.unit_classes_mut().insert(cid, class);
    let mut mover = Box::new(crate::world::Unit::new(true));
    mover.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    mover.rts.unit_id = 41;
    mover.unit.unit_class = Some(cid);
    let (id, handle) = w.units_mut().insert(mover, false);
    let (other, member) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    w.units_mut().get_mut(other).unwrap().unit.complex_unit = Some(other);
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    let tile = map.tile_mut(0, 0).unwrap();
    tile.set_terrain_type(TerrainType::new(3));
    tile.add_unit_raw(crate::ids::UnitHandle::fixture(usize::MAX));
    tile.add_unit_raw(member);
    w.install_map(map);
    let pos = crate::ids::TilePos::new(0, 0);
    w.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(42, member)], false);
    assert_eq!(
        stand_nodes(&w, w.units().get(id).unwrap(), pos, &roster([42])).map(|nodes| nodes.collect::<Vec<_>>()),
        Some(vec![(Some(member), true), (None, false)])
    );
    w.units_mut().get_mut(other).unwrap().complex.holder = Some(id);
    assert_eq!(
        stand_nodes(&w, w.units().get(id).unwrap(), pos, &roster([42])).map(|nodes| nodes.collect::<Vec<_>>()),
        Some(vec![(Some(member), false), (None, false)])
    );
    w.map_mut().unwrap().tile_mut(0, 0).unwrap().set_terrain_type(TerrainType::ROCK);
    assert_eq!(
        stand_nodes(&w, w.units().get(id).unwrap(), pos, &roster([42])).map(|nodes| nodes.collect::<Vec<_>>()),
        None
    );
    w.units_mut().get_mut(id).unwrap().complex.last_attacker = Some(other);
    let mut info = crate::cp::herd::EeHerdUnit::default();
    unit_record(&w, crate::world::UnitView::from_world_handle(&w, handle).unwrap(), &mut info);
    assert_eq!((info.saved, info.attack, info.last_attacker), (Some(SavedUnitId::new(41)), 17, Some(member)));
}

fn boat() -> FilterUnit {
    FilterUnit {
        on_map: true,
        domains: Domains::SEA,
        unit_type: ClassId::new(0x6c),
        category: Some(EEUnitCategory::kUnitCategoryResource),
        player_id: 2,
        hit_points: 5,
    }
}

#[test]
fn the_filter_takes_living_sea_units_of_its_kind() {
    let b = boat();
    assert!(herd_filter(true, false, 0, &b, || unreachable!(), || unreachable!()));
    assert!(herd_filter(true, false, 0, &FilterUnit { unit_type: ClassId::new(0xd3), ..b }, || 0, || 0));
    assert!(!herd_filter(true, false, 0, &FilterUnit { unit_type: ClassId::new(0x6e), ..b }, || 0, || 0));
    assert!(!herd_filter(true, false, 0, &FilterUnit { domains: Domains::AIR, ..b }, || 0, || 0));
    assert!(!herd_filter(true, false, 0, &FilterUnit { on_map: false, ..b }, || 0, || 0));
    assert!(!herd_filter(true, false, 0, &FilterUnit { hit_points: 0, ..b }, || 0, || 0));
    // not huntable: any non-gaia ship but submarines and sea animals
    assert!(herd_filter(false, false, 0, &FilterUnit { unit_type: ClassId::new(9), ..b }, || 0, || 0));
    assert!(!herd_filter(false, false, 0, &FilterUnit { player_id: 0, ..b }, || 0, || 0));
    assert!(!herd_filter(
        false,
        false,
        0,
        &FilterUnit { category: Some(EEUnitCategory::kUnitCategorySeaAnimal), ..b },
        || 0,
        || 0
    ));
}

#[test]
fn the_filter_asks_the_continent_and_the_waypoints_only_when_needed() {
    let b = boat();
    assert!(herd_filter(true, true, 3, &b, || 3, || 2));
    assert!(!herd_filter(true, true, 3, &b, || 4, || unreachable!()));
    assert!(!herd_filter(true, true, 0, &b, || unreachable!(), || 1));
}

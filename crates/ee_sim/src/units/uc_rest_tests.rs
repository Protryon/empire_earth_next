use super::*;
use crate::game_ids::TerrainType;
use crate::ids::{AreaHandle, GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::uc_mock::Mock;

const VOLCANO_RADII: i32 = -71;
const VOLCANO_DRAW: i32 = -72;
const VOLCANO_TILE: i32 = -73;

#[derive(Debug, PartialEq)]
enum FlightRead {
    Drop,
    Aim,
    Goal,
    Priest,
    Landing([f32; 3]),
    Path(u64, [f32; 3], bool),
}
use FlightRead::*;
#[derive(Default)]
pub struct RestFixture {
    flight: Vec<FlightRead>,
    height_at: Option<usize>,

    pub terrain: TerrainType,
    pub edges: Vec<[i32; 2]>,
    sight: f32,
    reachable: u64,
    checked: Vec<u64>,
    continents: Vec<[i32; 2]>,
    land: std::collections::VecDeque<bool>,
    facing: Option<([f32; 2], bool)>,
}
impl PriestPath for Mock {
    fn drop_point(&mut self, _: Option<UnitHandle>) -> [f32; 3] {
        self.rest.flight.push(Drop);
        [0.; 3]
    }
    fn goal_destination(&mut self, _: Option<GoalId>, _: Option<UnitHandle>) -> [f32; 3] {
        self.rest.flight.push(Goal);
        [0.; 3]
    }
    fn priest_destination(&mut self, _: Option<UnitHandle>, _: &mut [f32; 3]) {
        self.rest.flight.push(Priest);
    }
    fn landing_point(&mut self, _: Option<UnitHandle>, p: &mut [f32; 3]) {
        self.rest.flight.push(Landing(*p));
    }
    fn path_toward(&mut self, unit: Option<UnitHandle>, _from: [f32; 3], to: [f32; 3], snap: bool) {
        self.rest.flight.push(Path(UnitHandle::opt_u64(unit), to, snap));
    }
    fn aim_point(&mut self, _: Option<UnitHandle>, _target: [f32; 3]) -> [f32; 3] {
        self.rest.flight.push(Aim);
        [1.0, 2.0, 3.0]
    }
}

impl ContainerHost for Mock {
    fn target_continent(&mut self, _: Option<UnitHandle>) -> Option<AreaHandle> {
        panic!("no target supplied")
    }
    fn scan_approach(&mut self, target: Option<AreaHandle>, tiles: Vec<[i32; 2]>) -> Option<AreaHandle> {
        choose_approach(
            target,
            tiles.into_iter().rev().map(|xy| {
                self.rest.continents.push(xy);
                let tile = self.tile_at(xy);
                (
                    Some(AreaHandle::fixture(7)),
                    tile != 0 && self.rest.land.pop_front().unwrap() && self.rest.terrain != TerrainType::CLIFF,
                )
            }),
        )
    }
    fn surrounding_tiles(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Vec<[i32; 2]> {
        self.log.push((-6, UnitClassHandle::opt_u64(class), UnitHandle::opt_u64(unit) as i64, 0));
        vec![[4, 5], [6, 7], [8, 9]]
    }
}

impl FacingHost for Mock {
    fn facing_point(
        &mut self,
        _: (Option<UnitClassHandle>, Option<UnitHandle>),
        xy: [f32; 2],
        tolerance: bool,
    ) -> bool {
        self.rest.facing = Some((xy, tolerance));
        true
    }
}

impl HealingSearch for Mock {
    fn healing_area(
        &mut self,
        _: Option<UnitHandle>,
        range: HealingRange,
        _sim_world: &crate::World,
    ) -> Vec<UnitHandle> {
        let HealingRange::Explicit(range) = range else { panic!("use a live unit for stats") };
        let radius = if range == 0. { self.rest.sight } else { range };
        self.log.push((-5, 0, radius as i64, 0));
        [11, 12, 13].map(UnitHandle::fixture).to_vec()
    }
    fn healing_candidate(
        &mut self,
        _: Option<UnitHandle>,
        other: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> bool {
        self.rest.checked.push(UnitHandle::opt_u64(other));
        true
    }
    fn target_reachable(
        &mut self,
        _: Option<UnitHandle>,
        other: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        other == UnitHandle::from_u64(self.rest.reachable)
    }
}
impl UcRestRust for Mock {
    fn missing_volcano(&mut self) {
        self.volcano_missing = true;
    }
    fn erupt_at(&mut self, unit: Option<UnitHandle>, point: [f32; 3], _sim_world: &mut crate::World) {
        self.eruption = Some((UnitHandle::opt_u64(unit), point));
    }

    fn volcano_site(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<VolcanoSite> {
        self.log.push((VOLCANO_RADII, 0, 0, 0));
        let radii = self.floats.get(&VOLCANO_RADII).map(|f| [f[0], f[1]])?;
        Some(VolcanoSite { radii, center: self.world_position(unit, sim_world) })
    }
    fn volcano_draw(&mut self) -> f32 {
        let index = self.args(VOLCANO_DRAW).len();
        self.log.push((VOLCANO_DRAW, 0, 0, 0));
        self.floats.get(&VOLCANO_DRAW).map_or(0.0, |f| f[index])
    }
    fn volcano_tile_height(&mut self, [x, y]: [i32; 2], _sim_world: &mut crate::World) -> Option<f32> {
        self.log.push((VOLCANO_TILE, 0, x.into(), y.into()));
        (x >= 0).then_some(3.5)
    }

    fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool) {
        self.rings.push((corners, ring, tiles.len(), append));
    }
}

#[test]
fn helicopter_orders_keep_the_issued_goal_and_release_the_world_before_reservation() {
    use crate::units::{landing::Altitude, location::EeUnitsLocationGoal};
    use crate::world::{
        game_hooks::{GameWorld, TestOwner},
        GoalKind, Unit, UnitClass,
    };
    let cell = TestOwner::default();
    let owner: &dyn GameWorld = &cell;
    let (unit, id, class, first) = owner.update(|world| {
        world.goals_mut().enable_fixture_orders();
        let mut class = UnitClass::new();
        class.fields.cruise_altitude = 7.;
        let class = world.unit_classes_mut().insert(ClassId::new(1), class);
        let mut unit = Box::new(Unit::new(true));
        unit.physical_model.location.m[0][3] = 4.;
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            GoalKind::Location(EeUnitsLocationGoal { location: [8., 9., 3.], ..Default::default() }),
        );
        unit.complex.goal_state = Some(goal);
        let (id, unit) = world.units_mut().insert(unit, false);
        (unit, id, class, goal)
    });
    let (origin, retained, request) = owner.inspect(|world| Helicopter::Transport.prepare(world, Some(unit)));
    assert_eq!(origin[0], 4.);
    assert_eq!(retained, Some(first));
    let Approach::Destination { call, cast: false } = request else { panic!("expected transport order") };
    let mut point = owner.update(|sim_world| call.destination_for(owner, Some(unit), sim_world));
    assert_eq!(point, [8., 9., 3.]);
    owner.update(|world| {
        world.goals_mut().remove(first);
        let replacement = world.goals_mut().alloc(EEUnitGoalKind::kGoalExplore, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(replacement);
        Altitude::Explore(retained).apply(world, Some(class), &mut point);
        assert_eq!(point[2], 3.);
        Altitude::Explore(Some(replacement)).apply(world, Some(class), &mut point);
        assert_eq!(point[2], 7.);
        world.unit_classes_mut().get_mut(ClassId::new(1)).unwrap().fields.cruise_altitude = 11.;
        Altitude::Cruise.apply(world, Some(class), &mut point);
        assert_eq!(point[2], 11.);
        let attack = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(attack);
        assert!(matches!(Helicopter::Gunship.prepare(world, Some(unit)).2, Approach::Aim));
        assert!(matches!(Helicopter::Transport.prepare(world, Some(unit)).2, Approach::Destination { .. }));
        let heal = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
        world.goals_mut().set_kind_state(
            heal,
            GoalKind::Heal(crate::combat::goal_heal::EeCombatHealGoal { target: Some(unit), ..Default::default() }),
        );
        world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(heal);
        let Approach::Heal(patient) = Helicopter::Priest.prepare(world, Some(unit)).2 else {
            panic!("expected patient position")
        };
        assert_eq!(patient[0], 4.);
    });
}

#[test]
fn a_helicopter_priest_aims_at_its_attack_and_lands() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_goal(Some(GoalId::fixture(9))).with_goal_kind(EEUnitGoalKind::kGoalAttackUnit);
    helicopter_priest_path(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.rest.flight, [Drop, Aim, Landing([1., 2., 3.]), Path(2, [1., 2., 3.], false)]);
    let mut h = Mock::default().with_goal(Some(GoalId::fixture(9))).with_goal_kind(EEUnitGoalKind::kGoalCastCalamity);
    helicopter_priest_path(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.rest.flight[..2], [Goal, Priest]);
    let mut h = Mock::default().with_goal_kind(EEUnitGoalKind::kGoalExplore).cruise(7.0);
    helicopter_priest_path(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.rest.flight.contains(&Landing([0., 0., 7.])));
}

#[test]
fn a_new_helicopter_priest_takes_its_height() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let mut pose = GeTransformation::IDENTITY;
    h.read_transform(Some(UnitHandle::fixture(2)), &mut pose.m, sim_world);
    crate::units::ucx_transports::Lift::Aircraft.create(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        pose,
        |host| {
            host.rest.height_at = Some(host.log.len());
            4.5
        },
        sim_world,
    );
    let (unit, completed, _) = h.transform_reads[0];
    assert_eq!(unit, 2);
    assert!(completed <= h.class_actions[0].2);
    let (at, id, z) = h.transform_writes[0];
    assert!(h.rest.height_at.unwrap() <= at);
    assert_eq!((id, z), (2, 4.5));
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::Height(4.5)));
}

#[test]
fn the_next_resource_is_searched_around_the_storage_first() {
    let origin =
        ResourceOrigin { storage: Some(UnitHandle::fixture(30)), range: lrintf(2.5 * 5.), ..Default::default() };
    let (first, retry) = origin.centers(UnitHandle::fixture(2), true);
    let mut calls = Vec::new();
    let found = std::iter::once(first).chain(retry).find_map(|center| {
        let center = center.raw_u64();
        calls.push((center, origin.range));
        if center == 30 {
            let worker = UnitHandle::fixture(9);
            assert_eq!(ResourceOrigin::default().centers(worker, false), (worker, None));
            None
        } else {
            Some(44)
        }
    });
    assert_eq!(found, Some(44));
    assert_eq!(calls, [(30, 12), (2, 12)]);
}

#[test]
fn the_elevation_factor_reads_the_launcher_and_heights() {
    let site = ElevationSite {
        category: Some(EEUnitCategory::kUnitCategoryHelicopterTransport),
        target_category: Some(EEUnitCategory::kUnitCategoryBomb),
        launcher: (Some(EEUnitCategory::kUnitCategoryHelicopter), 6.),
        high_bonus: 1.5,
        ..Default::default()
    };
    let mut rules = ee_data::generated::rules_gen::CombatRules {
        elevation_launchers: vec![EEUnitCategory::kUnitCategoryHelicopterTransport],
        elevation_attackers: vec![EEUnitCategory::kUnitCategoryHelicopter],
        elevation_targets: vec![EEUnitCategory::kUnitCategoryBomb],
        ..Default::default()
    };
    let mut rows = Vec::new();
    let input = site.input(true, &rules, |row| {
        rows.push(row as i64);
        row as u32 as f32
    });
    assert_eq!(rows, [53, 54, 55, 56]);
    assert_eq!(input.own_z, 6.);
    assert_eq!(input.high_bonus, 1.5);
    rules.elevation_launchers.clear();
    assert_eq!(site.input(true, &rules, |_| panic!("no rows for an ineligible class")), EeCombatElevationIn::default());
}

#[test]
fn resource_search_preserves_the_dispatch_and_reads_the_held_resource_before_storage() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryHelicopterTransport;
    let id = crate::ids::ClassId::new(1);
    let handle = world.unit_classes_mut().insert(id, class);
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    actor.unit.unit_class = Some(id);
    let (key, unit) = world.units_mut().insert(actor, true);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let (actor, class) = crate::units::rec::unit_and_class_in(&world, unit).unwrap();
    let origin = ResourceOrigin::read(&world, actor, class);
    assert_eq!(
        (origin.class, origin.category, origin.storage, origin.range),
        (Some(handle), Some(EEUnitCategory::kUnitCategoryHelicopterTransport), None, 0)
    );
    let actor_unit = unit;
    assert_eq!(origin.centers(actor_unit, false), (actor_unit, None));

    use crate::units::{gather::Edit, rust_goal::Held};
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalGather, false, 0);
    Edit::Resource(Held::Object(UnitHandle::fixture(30))).apply_in(world.goals_mut(), goal);
    Edit::Storage(Held::Object(UnitHandle::fixture(40))).apply_in(world.goals_mut(), goal);
    crate::units::rec::unit_mut_in(&mut world, unit).unwrap().complex.goal_state = Some(goal);
    let (actor, class) = crate::units::rec::unit_and_class_in(&world, unit).unwrap();
    let read = || ResourceOrigin::read(&world, actor, class);
    assert_eq!(read().centers(actor_unit, true), (UnitHandle::fixture(30), Some(actor_unit)));
    assert_eq!(read().centers(actor_unit, false), (actor_unit, None));
}

#[test]
fn registration_reads_pending_types_before_publishing_their_slots() {
    use crate::ids::ClassId;
    use crate::world::game_hooks::with_world_mut;
    with_world_mut(|world| {
        let table = world.unit_classes_mut();
        table.assign_slots(10);
        let handles = [table.alloc_pending(), table.alloc_pending()];
        for (handle, kind) in handles.into_iter().zip([4, 7]) {
            assert!(table.by_handle(handle).is_none());
            table.by_handle_mut(handle).unwrap().fields.unit_type = ClassId::new(kind as u16);
        }
        table.register_pending(UnitClassHandle::fixture(usize::MAX));
        for handle in handles {
            table.register_pending(handle);
        }
        assert_eq!(table.sorted_types(), &[ClassId::new(4), ClassId::new(7)]);
        assert_eq!(table.handle_at(0), None);
        assert_eq!(table.handle_at(4), Some(handles[0]));
        assert_eq!(table.handle_at(7), Some(handles[1]));
        table.clear();
    });
}

#[test]
fn the_class_table_releases() {
    use crate::{
        ids::ClassId,
        world::{UnitClass, UnitClassTable},
    };
    let mut table = UnitClassTable::new();
    let id = ClassId::new(1);
    let handle = table.insert(id, UnitClass::new());
    assert_eq!(table.id_of_handle(handle), Some(id));
    release_classes(&mut table);
    assert_eq!(table.len(), 2);
    assert!(table.get(id).is_none() && table.by_handle(handle).is_none());
}

#[test]
fn only_the_final_unit_sets_the_time() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(3);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.unit_class = Some(id);
    let (first, handle) = world.units_mut().insert(unit, false);
    unit_removed(&mut world, Some(handle), || panic!("class slot missing"));

    let mut class = crate::world::UnitClass::new();
    class.fields.num_units = 2;
    class.fields.last_unit_gone_time = 5;
    world.unit_classes_mut().insert(id, class);
    unit_removed(&mut world, Some(handle), || panic!("another unit is still alive"));
    let fields = &world.class(id).unwrap().fields;
    assert_eq!((fields.num_units, fields.last_unit_gone_time), (1, 5));

    let mut last = Box::new(crate::world::Unit::new(true));
    last.unit.unit_class = Some(id);
    let (_, second) = world.units_mut().insert(last, false);
    world.units_mut().remove(first);
    unit_removed(&mut world, Some(handle), || panic!("removed unit"));
    unit_removed(&mut world, Some(second), || 1234);
    let fields = &world.class(id).unwrap().fields;
    assert_eq!((fields.num_units, fields.last_unit_gone_time), (0, 1234));
}

#[test]
fn camouflage_preserves_the_timer() {
    let sim_world = &mut crate::World::new();
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.camouflage_timer = 0x8000_0005;
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut h = Mock::default();
    for value in [false, true] {
        set_camouflaged(&mut h, Some(handle), value, sim_world);
        h.edits.pop().unwrap().2.apply_in(&mut world, handle).unwrap();
        assert_eq!(world.units().get(id).unwrap().complex.camouflage_timer, if value { 0x8000_0005 } else { 5 });
    }
}

#[test]
fn group_speed_takes_precedence_until_the_group_splits_or_retires() {
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.inverse_max_velocity = 0.25;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.stats = Some(world.register_upgrade(stats));
    let group = world.groups_mut().alloc(Default::default());
    unit.complex.active_group = Some(group);
    let (id, _) = world.units_mut().insert(unit, false);
    let read = |world: &crate::World| inverse_max_velocity(world, world.units().get(id).unwrap());
    let fields = &mut world.groups_mut().get_mut(group).unwrap().fields;
    fields.moves_together = true;
    fields.inverse_speed = 0.75;
    assert_eq!(read(&world), 0.75);
    world.groups_mut().get_mut(group).unwrap().fields.moves_together = false;
    assert_eq!(read(&world), 0.25);
    world.groups_mut().remove(group);
    assert_eq!(read(&world), 0.25);
}

#[test]
fn small_unit_bodies() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().on_tile(4);
    base_tile(&mut h, Some(UnitHandle::fixture(2)), false);
    assert_eq!(h.ground.tiles, [(4, 2, false)]);
    let mut h = Mock::default();
    assert_eq!(distance_3d(&mut h, Some(UnitHandle::fixture(2)), [1.0, 2.0, 2.0], sim_world), 9.0);
}

#[test]
fn the_parts_follow_their_links() {
    let mut h = Mock::default();
    h.previous_parts
        .extend([(3, 2), (2, 1)].map(|(part, previous)| (UnitHandle::fixture(part), UnitHandle::fixture(previous))));
    assert_eq!(first_part(&mut h, Some(UnitHandle::fixture(3))), Some(UnitHandle::fixture(1)));
}

#[test]
fn the_volcano_erupts_toward_a_random_point() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    assert!(erupt_volcano(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert!(h.volcano_missing);
    assert_eq!(h.eruption, Some((2, [0., 0., 3.5])));
    assert_eq!(h.position_reads, [(1, 2)]);
    assert_eq!(h.ops(), [VOLCANO_RADII, VOLCANO_DRAW, VOLCANO_DRAW, VOLCANO_TILE]);
}

#[test]
fn healing_uses_base_sight_before_the_zero_range_fallback() {
    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.line_of_sight = 4.;
    let stats = world.register_upgrade(stats);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.stats = Some(stats);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.sight = 1.5;
    let (_, handle) = world.units_mut().insert(unit, false);
    assert_eq!(HealingRange::FromStats.resolve(&world, Some(handle)), 4.);
    assert_eq!(HealingRange::Explicit(0.).resolve(&world, Some(handle)), 5.5);
    world.upgrade_mut(stats).unwrap().fields.line_of_sight = 0.;
    assert_eq!(HealingRange::FromStats.resolve(&world, Some(handle)), 1.5);
}

#[test]
fn the_target_near_is_the_last_healable_reachable_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.rest.sight = 6.;
    h.rest.reachable = 12;
    assert_eq!(
        find_target_near(&mut h, Some(UnitHandle::fixture(2)), 0.0, sim_world),
        Some(Some(UnitHandle::fixture(12)))
    );
    assert_eq!(h.rest.checked, [13, 12]);
    assert_eq!(h.args(-5), [(0, 6, 0)]);
}

#[test]
fn explicit_range_without_a_reachable_healee_returns_none() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    h.rest.sight = 6.;
    assert_eq!(find_target_near(&mut h, Some(UnitHandle::fixture(2)), 3.0, sim_world), None);
    assert_eq!(h.rest.checked, [13, 12, 11]);
    assert_eq!(h.args(-5), [(0, 3, 0)]);
}

#[test]
fn the_container_continent_scans_the_tiles_from_the_end() {
    let mut h = Mock::default().with_tile(8);
    h.rest.land.extend([false, true]);
    let continent = container_continent(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), None);
    assert_eq!(continent, Some(AreaHandle::fixture(7)));
    assert_eq!(h.rest.continents, [[8, 9], [6, 7]]);
    assert_eq!(h.ops()[0], -6);
}

#[test]
fn a_free_tile_is_no_cliff_water_space_or_edge() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_tile(4);
    h.rest.terrain = TerrainType::new(3);
    assert!(tile_free(&mut h, 1, 2, sim_world));
    let mut h = Mock::default().with_tile(4);
    h.rest.terrain = TerrainType::SPACE;
    assert!(!tile_free(&mut h, 1, 2, sim_world));
    assert!(h.rest.edges.is_empty());
}

#[test]
fn a_unit_faces_its_target_tile_centre_when_simple() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_coords(3, 4);
    assert!(faces_target(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        Some(UnitHandle::fixture(9)),
        true,
        sim_world
    ));
    assert_eq!(h.rest.facing, Some(([3.5, 4.5], true)));
}

#[test]
fn the_base_ring_empties_the_list_unless_appending() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().tile_size(3);
    let mut tiles = vec![[1, 2], [3, 4]];
    base_surrounding(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        &mut tiles,
        1,
        false,
        sim_world,
    );
    assert!(tiles.is_empty());
    tiles.push([5, 6]);
    base_surrounding(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        Some(UnitHandle::fixture(2)),
        &mut tiles,
        0,
        true,
        sim_world,
    );
    assert_eq!(tiles, [[5, 6]]);
    assert_eq!(h.rings, [(1, [0, 0, 3, 3], 0, false), (0, [0, 0, 3, 3], 1, true)]);
}

#[test]
fn upgrade_cursor_keeps_the_initial_bound_but_rechecks_reloaded_slots() {
    let mut cursor = UpgradeCursor::default();
    assert_eq!(
        cursor.advance(4, &[0, 0x100, 0, 0x200].map(crate::ids::StatsHandle::from_raw)),
        Some(crate::ids::StatsHandle::fixture(0x100))
    );
    let reloaded = [0, 0, 0x300, 0, 0x400].map(crate::ids::StatsHandle::from_raw);
    assert_eq!(cursor.advance(5, &reloaded).unwrap().raw_u64(), 0x300);
    assert!(cursor.advance(5, &reloaded).is_none());
}

const SOUND_SLOTS: [crate::units::upgrade_media::SoundSlot; 6] = {
    use crate::units::upgrade_media::SoundSlot::*;
    [Creation, Death, AcknowledgeFirst, AcknowledgeSecond, SelectionFirst, SelectionSecond]
};

#[test]
fn an_upgrade_copies_its_class_then_reapplies() {
    use crate::ids::{ButtonHandle, GraphicObjectHandle, SoundObjectHandle};
    use crate::units::upgrade_media::MediaLink;
    let mut base = crate::world::UnitClass::new();
    base.fields.range = 11.0;
    base.fields.scale = 1.5;
    base.links.model = Some(GraphicObjectHandle::fixture(20));
    base.links.acknowledge_sounds = [21, 22].map(SoundObjectHandle::from_raw);
    base.links.creation_sound = Some(SoundObjectHandle::fixture(23));
    base.links.death_sound = Some(SoundObjectHandle::fixture(24));
    base.links.selection_sounds = [25, 26].map(SoundObjectHandle::from_raw);
    base.links.button = Some(ButtonHandle::fixture(19));
    let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(crate::World::new()));
    let owner: &dyn crate::world::game_hooks::GameWorld = &session;
    let (player, upgrade, initial) = owner.update(|w| {
        w.unit_classes_mut().insert(ClassId::new(1), base);
        assert_eq!(create_upgrade(w, ClassId::new(0)), None);
        let handle = create_upgrade(w, ClassId::new(1));
        let u = w.upgrade(handle).unwrap();
        assert_eq!(u.class_id(), Some(ClassId::new(1)));
        assert_eq!(u.links.button, Some(ButtonHandle::fixture(19)));
        assert_eq!(u.links.model, Some(GraphicObjectHandle::fixture(20)));
        assert_eq!(u.links.acknowledge_sounds, [21, 22].map(SoundObjectHandle::from_raw));
        assert_eq!(u.links.creation_sound, Some(SoundObjectHandle::fixture(23)));
        assert_eq!(u.links.death_sound, Some(SoundObjectHandle::fixture(24)));
        assert_eq!(u.links.selection_sounds, [25, 26].map(SoundObjectHandle::from_raw));
        let fields = u.fields;
        let mut p = Box::new(crate::world::Player::new());
        p.objects.upgrades = vec![None, handle];
        (w.register_unplaced_player(p), handle, fields)
    });
    owner.update(|world| {
        let u = world.upgrade_mut(upgrade).unwrap();
        u.links.set_media(MediaLink::Button(ButtonHandle::fixture(90)));
        u.links.set_media(MediaLink::Model(GraphicObjectHandle::fixture(90)));
        for slot in SOUND_SLOTS {
            u.links.set_media(MediaLink::Sound(slot, SoundObjectHandle::fixture(90)));
        }
        u.total_cost = 79;
        u.fields.max_hit_points = 42;
    });
    use crate::units::selection::UpgradeRefresh;
    let mut refresh = UpgradeRefresh::default();
    assert!(owner.update(|world| refresh.advance(world, player)).is_none());
    owner.update(|w| drop(w.take_player_by_addr(player)));
    let u = owner.update(|w| w.remove_upgrade(upgrade)).unwrap();
    assert_eq!(
        (u.links.button, u.links.model),
        (Some(ButtonHandle::fixture(19)), Some(GraphicObjectHandle::fixture(20)))
    );
    assert_eq!(SOUND_SLOTS.map(|slot| u.links.sound(slot)), [23, 24, 21, 22, 25, 26].map(SoundObjectHandle::from_raw));
    assert_eq!(u.total_cost, 0);
    assert_eq!(u.fields, initial);
    assert_eq!((u.fields.range, u.fields.scale), (11.0, 1.5));
    assert!(u.fields.is_initialized);
}

#[test]
fn volcano_retries_off_map_after_two_draws_and_uses_the_accepted_tile_height() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default()
        .float(VOLCANO_RADII, [2.0, 6.0, 0.0, 0.0])
        .with_position([1.25, 4.25, 8.0])
        .float(VOLCANO_DRAW, [0.0, 0.0, 0.5, 0.75]);
    assert!(erupt_volcano(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert!(!h.volcano_missing);
    assert_eq!(h.args(VOLCANO_RADII).len(), 1);
    assert_eq!(
        h.ops(),
        [VOLCANO_RADII, VOLCANO_DRAW, VOLCANO_DRAW, VOLCANO_TILE, VOLCANO_DRAW, VOLCANO_DRAW, VOLCANO_TILE]
    );
    assert_eq!(h.args(VOLCANO_TILE), [(0, -1, 4), (0, 6, 4)]);
    let (u, [x, y, z]) = h.eruption.unwrap();
    assert_eq!(u, 2);
    assert!((x - 6.25).abs() < 0.001 && (y - 4.25).abs() < 0.001);
    assert_eq!(z, 3.5);
}

#[test]
fn orbital_tick_updates_only_the_active_prefix_in_one_edit() {
    let sim_world = &mut crate::World::new();
    use crate::world::unit_fields::EeUnitsOrbital;
    use ee_base::math::um::{PI, TWO_PI};
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.num_orbitals = 3;
    unit.complex.orbitals = vec![
        EeUnitsOrbital { angle: 3.0, speed: 2.0, ..Default::default() },
        EeUnitsOrbital { angle: -3.0, speed: -2.0, ..Default::default() },
        EeUnitsOrbital { angle: PI, speed: 0.0, ..Default::default() },
        EeUnitsOrbital { angle: 1.0, speed: 1.0, ..Default::default() },
    ];
    let (id, handle) = world.units_mut().insert(unit, false);
    world.set_physics_rate(2, 1.);
    world.publish_clock();
    let mut h = Mock::default();
    update_orbitals(&mut h, handle, sim_world);
    assert_eq!(h.edits.len(), 1);
    let (_, target, edit) = h.edits[0];
    edit.apply_in(&mut world, UnitHandle::from_u64(target)).unwrap();
    let angles: Vec<_> = world.units().get(id).unwrap().complex.orbitals.iter().map(|o| o.angle).collect();
    assert_eq!(angles, [4.0 - TWO_PI, -4.0 + TWO_PI, PI, 1.0]);
}

#[test]
fn only_selectable_classes_are_listed_in_table_order_with_unsigned_domains() {
    let mut world = crate::World::new();
    let table = world.unit_classes_mut();
    for (index, unit_type, domains, selectable) in [(1, 99, 0x81, true), (2, 12, 1, false), (3, 17, 4, true)] {
        let mut c = crate::world::UnitClass::new();
        c.fields.unit_type = ClassId::new(unit_type as u16);
        c.fields.domains = Domains::from_bits(domains);
        c.fields.is_scenario_selectable = selectable;
        table.insert(crate::ids::ClassId::new(index), c);
    }
    for index in [3, 2, 4, 1] {
        table.push_sorted_type(crate::ids::ClassId::new(index));
    }
    assert_eq!(
        ScenarioUnitCatalog::snapshot(table).favorites(),
        [
            ScenarioUnitType { unit_type: ClassId::new(17), domains: Domains::SEA },
            ScenarioUnitType { unit_type: ClassId::new(99), domains: Domains::from_bits(0x81) },
        ]
    );
}

#[test]
fn object_picker_uses_sparse_slot_order_excludes_projectiles_and_keeps_slot_zero() {
    let mut table = crate::world::UnitClassTable::new();
    for (slot, category, selectable) in [(1, 9, true), (3, 12, true), (5, 0, false), (7, 0, true), (9, 1, true)] {
        let mut class = crate::world::UnitClass::new();
        class.fields.category = EEUnitCategory::from_id(category).unwrap();
        class.fields.is_scenario_selectable = selectable;
        class.fields.name_string_id = 100 + i32::from(slot);
        table.insert(ClassId::new(slot), class);
    }
    table.push_sorted_type(ClassId::new(9));
    table.push_sorted_type(ClassId::new(1));
    let mut expected = [(0, None), (7, Some(107)), (9, Some(109))].map(|(id, name)| (ClassId::new(id), name));
    assert_eq!(ScenarioUnitCatalog::snapshot(&table).objects(), expected);

    let catalog = ScenarioUnitCatalog::snapshot(&table);
    assert_eq!(catalog.class_name(5), Some(105));
    assert_eq!(catalog.class_name(-1), None);
    assert_eq!(catalog.class_name(8), None);
    assert_eq!(catalog.class_name(65543), None);
    let mut zero = crate::world::UnitClass::new();
    zero.fields.name_string_id = 42;
    zero.fields.is_scenario_selectable = true;
    table.insert(ClassId::new(0), zero);
    expected[0].1 = Some(42);
    assert_eq!(ScenarioUnitCatalog::snapshot(&table).objects(), expected);
}

#[test]
fn elevation_uses_launcher_height_and_target_class_from_the_supplied_world() {
    let mut world = crate::World::new();
    let mut class = |i, category| {
        let mut record = crate::world::UnitClass::new();
        record.fields.category = EEUnitCategory::from_id(category).unwrap();
        world.unit_classes_mut().insert(crate::ids::ClassId::new(i), record)
    };
    let missile = class(1, 17);
    class(2, 7);
    class(3, 11);
    let mut shot = Box::new(crate::world::Unit::new(true));
    shot.complex.launcher_class = Some(crate::ids::ClassId::new(2));
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.saved.high_ground_bonus = 0.25;
    world.set_player(owner, player);
    shot.rts.player = Some(owner);
    shot.complex.height = 6.;
    shot.physical_model.location.m[2][3] = 18.;
    let (_, unit) = world.units_mut().insert(shot, false);
    let mut defender = Box::new(crate::world::Unit::new(true));
    defender.unit.unit_class = Some(crate::ids::ClassId::new(3));
    defender.physical_model.location.m[2][3] = -2.;
    let (_, target) = world.units_mut().insert(defender, false);
    assert_eq!(
        ElevationSite::read(&world, missile.into(), Some(unit), Some(target)),
        ElevationSite {
            category: Some(EEUnitCategory::kUnitCategoryHelicopterTransport),
            target_category: Some(EEUnitCategory::kUnitCategoryBomb),
            launcher: (Some(EEUnitCategory::kUnitCategoryHelicopter), 6.),
            own_z: 18.,
            target_z: -2.,
            high_bonus: 0.25
        }
    );
    assert_eq!(ElevationSite::read(&world, None.into(), None, None), ElevationSite::default());
}

#[test]
fn gate_links_resolve_once_in_display_order_and_lock_only_the_doors() {
    let mut world = crate::World::new();
    let links = [(); 5].map(|_| world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
    let [gate, second, fourth, carrier, tail] = links.map(|(_, handle)| handle);
    assert_eq!(gate_parts(&world, Some(gate)), [None, None, Some(gate), None, Some(gate)]);
    for pair in links.windows(2) {
        world.units_mut().get_mut(pair[0].0).unwrap().complex.next_part = Some(pair[1].0);
        world.units_mut().get_mut(pair[1].0).unwrap().complex.previous_part = Some(pair[0].0);
    }
    assert_eq!(gate_parts(&world, Some(gate)), [carrier, second, gate, fourth, tail].map(Some));
    set_gate_lock(&mut world, Some(gate), true);
    assert_eq!(links.map(|(id, _)| world.units().get(id).unwrap().complex.is_locked), [true, true, true, false, false]);
    world.units_mut().remove(links[1].0).unwrap();
    assert_eq!(gate_parts(&world, Some(gate)), [None, None, Some(gate), None, Some(gate)]);
    set_gate_lock(&mut world, Some(gate), false);
    assert!(!world.units().get(links[0].0).unwrap().complex.is_locked);
}

#[test]
fn approach_prefers_matching_land_and_keeps_the_first_tile_on_failure() {
    let area = AreaHandle::from_raw;
    let candidates =
        [(3, true), (5, false), (7, true), (11, false)].map(|(continent, usable)| (area(continent), usable));
    assert_eq!(choose_approach(area(7), candidates.into_iter()), area(7));
    assert_eq!(choose_approach(area(5), candidates.into_iter()), area(11));
    assert_eq!(choose_approach(None, candidates.into_iter()), area(3));
    assert_eq!(choose_approach(None, std::iter::empty()), None);
}

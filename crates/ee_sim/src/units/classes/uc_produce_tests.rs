use super::*;
use crate::ids::ClassId;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use ee_data::known;
use std::collections::BTreeMap;

/// A unit that no table holds.
const fn u(number: usize) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(number))
}

#[derive(Default)]
struct Mock {
    orders: Vec<Option<GoalId>>,
    reads: usize,
    buildings: Vec<(Option<UnitHandle>, Option<UnitHandle>)>,
    current: Option<GoalId>,
    starts: Vec<(Option<UnitHandle>, EEUnitActionID)>,
    gather: Vec<(Option<UnitHandle>, Option<UnitHandle>, Option<GoalId>)>,
    edits: Vec<(Option<UnitHandle>, UnitEdit)>,
    garrison: Vec<(Option<GoalId>, Option<UnitHandle>)>,
    stopped_effects: Vec<Option<UnitHandle>>,
    handed: Vec<(Option<UnitHandle>, Option<GoalId>)>,
    changed: Vec<Option<UnitHandle>>,
    limit: i32,
    population: i32,
    aircraft: bool,
    loaded: Vec<(Option<UnitHandle>, Option<UnitHandle>)>,
    free_checks: usize,
    lines: Vec<(Option<UnitHandle>, [i32; 2])>,
    moved: Vec<(Option<GoalId>, [f32; 3])>,
    attack_after_move: bool,
    coords: [i32; 2],
    queued: Option<GoalId>,
    targets: BTreeMap<Option<GoalId>, Option<UnitHandle>>,
    goal_kinds: BTreeMap<Option<GoalId>, EEUnitGoalKind>,
    created: Vec<(Option<UnitHandle>, u64)>,
    aligned: Vec<Option<UnitHandle>>,
    cloaked: Vec<Option<UnitHandle>>,
    sounds: Vec<(Option<UnitHandle>, Option<UnitHandle>)>,
    finds: Vec<FindPlacement>,
    classes: BTreeMap<u64, crate::units::uc_create::ClassProfile>,
    docks: Vec<bool>,
    placed: bool,
    standable: Vec<(i32, i32)>,
}

fn tagged(tag: u32) -> Option<GoalId> {
    Some(GoalId::fixture(tag))
}

impl Mock {
    fn with_coords(mut self, x: i32, y: i32) -> Self {
        self.coords = [x, y];
        self
    }
    fn with_first_goal(mut self, tag: u32) -> Self {
        self.queued = tagged(tag);
        self
    }
    fn with_target(mut self, tag: u32, target: usize) -> Self {
        self.targets.insert(tagged(tag), u(target));
        self
    }
    fn with_goal_kind(mut self, tag: u32, kind: EEUnitGoalKind) -> Self {
        self.goal_kinds.insert(tagged(tag), kind);
        self
    }
    fn aircraft(mut self, id: u64, traffic: i32, weight: i32) -> Self {
        self.aircraft = true;
        let c = self.classes.entry(id).or_default();
        c.traffic = traffic;
        c.weight = weight;
        self
    }
    fn tile_size(mut self, id: u64, size: i32) -> Self {
        self.classes.entry(id).or_default().tile_size = size;
        self
    }
}

impl crate::units::uc_body::UnitActionHost for Mock {
    fn attack_unit_target(&mut self, goal: Option<GoalId>) -> Option<UnitHandle> {
        self.targets.get(&goal).copied().flatten()
    }
}
impl Production for Mock {
    fn dock_ship_placement(
        &mut self,
        _point: [f32; 3],
        _class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        _face: bool,
        facing_only: bool,
        _m: &mut [[f32; 4]; 4],
    ) -> bool {
        self.docks.push(facing_only);
        self.placed
    }

    fn create_for_producer(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        m: [[f32; 4]; 4],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        if self.aircraft {
            assert_eq!([m[0][3], m[1][3]], [-10000., -10000.])
        }
        self.created.push((unit, UnitClassHandle::opt_u64(class)));
        Some(UnitHandle::fixture(9))
    }
    fn finish_placement(
        &mut self,
        product: UnitQueries,
        _: [[f32; 4]; 4],
        _: &mut [[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) {
        if self.class_profile(product.class, sim_world).domains.has(Domains::SEA) {
            self.aligned.push(product.unit);
        }
        self.cloaked.push(product.unit);
    }
    fn production_site(
        &mut self,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> ProductionSite {
        ProductionSite {
            domains: self.class_profile(made, sim_world).domains,
            tile: self.tile_coords(producer.unit, sim_world),
            size: self.class_profile(producer.class, sim_world).tile_size,
            human: false,
        }
    }
    fn creation_sound(
        &mut self,
        producer: Option<UnitHandle>,
        created: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.sounds.push((producer, created))
    }

    fn inherit_build_target(
        &mut self,
        created: Option<UnitHandle>,
        target: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.buildings.push((created, target));
        self.orders.push(tagged(72));
    }
    fn next_order(
        &mut self,
        producer: Option<UnitHandle>,
        queue: usize,
        index: &mut usize,
        created: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Inheritance {
        let Some(goal) = self.queued_goal_at(producer, (queue, *index), sim_world) else {
            let goal = self.current_goal(created, sim_world);
            return Inheritance::Finished(goal.is_some().then(|| {
                assert_eq!(goal, tagged(1));
                EEUnitActionID::kActionIdle
            }));
        };
        *index += 1;
        if self.goal_suits(goal, created, sim_world) {
            match self.goal_type(goal, sim_world) {
                Some(EEUnitGoalKind::kGoalBuildRepair) => Inheritance::Build(Some(UnitHandle::fixture(41))),
                Some(EEUnitGoalKind::kGoalLoadGarrison) => Inheritance::Board(goal),
                _ => Inheritance::Copy(goal),
            }
        } else {
            Inheritance::Move(goal)
        }
    }
    fn copy_order(
        &mut self,
        queued: Option<GoalId>,
        created: Option<UnitHandle>,
        board: bool,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        let goal = self.clone_goal(queued, sim_world);
        if matches!(
            self.goal_type(goal, sim_world),
            Some(EEUnitGoalKind::kGoalLoadTransport) | Some(EEUnitGoalKind::kGoalLoadGarrison)
        ) {
            self.garrison.push((goal, created));
        }
        if board {
            assert_eq!(queued, tagged(71));
            self.garrison.push((tagged(42), created));
        }
        goal
    }
    fn adjust_order(
        &mut self,
        created: Option<UnitHandle>,
        goal: Option<GoalId>,
        step: OrderStep<'_>,
        sim_world: &mut crate::World,
    ) -> Adjustment {
        let seed = match step {
            OrderStep::Inspect(point) => Some(point),
            OrderStep::Place { producer, to, adjusted } => {
                if let Some(find) = self.order_placement(producer, created, to, sim_world) {
                    if self.find_placement(&find, adjusted, sim_world) {
                        self.set_goal_location(goal, [adjusted[0][3], adjusted[1][3], adjusted[2][3]]);
                    }
                }
                None
            }
        };
        match (self.goal_type(goal, sim_world), seed) {
            (Some(EEUnitGoalKind::kGoalLocation), Some(mut point)) => {
                self.read_goal_location(goal, &mut point, sim_world);
                Adjustment::Place(point)
            }
            (Some(EEUnitGoalKind::kGoalAttackUnit), _) => {
                let target = self.attack_unit_target(goal);
                self.gather.push((created, target, goal));
                Adjustment::Gather(GoalId::fixture(82))
            }
            _ => Adjustment::Keep,
        }
    }
    fn production_route(
        &mut self,
        producer: UnitQueries,
        made: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> Option<ProductionRoute> {
        let (population, limit) = (self.population, self.limit.wrapping_add(1));
        let unit = producer.unit;
        let product = self.class_profile(made, sim_world);
        if population.wrapping_add(product.weight) > limit {
            return None;
        }
        if !self.aircraft {
            let queue = if product.family == known::family::HELICOPTER
                && self.unit_type_id(unit, sim_world) != known::unit::B_NAVY_YARD
            {
                2
            } else {
                1
            };
            return Some(ProductionRoute::Place {
                queue,
                rings: 5,
                orientation: match self.first_queued_goal(unit, queue, sim_world) {
                    None => Orientation::None,
                    Some(first) => Orientation::Goal { first, face: true },
                },
            });
        }
        let boarding = if product.traffic == 0 {
            Boarding::Local { capacity: 8, room: 3 }
        } else {
            assert_eq!((unit, product.traffic), (Some(UnitHandle::fixture(1)), 2));
            Boarding::Airport(TrafficLoad { control: crate::ids::AtcId::from_raw(1 << 32 | 2), used: 4, capacity: 8 })
        };
        boarding
            .fits(product.weight, |control| {
                assert_eq!((unit, control), (Some(UnitHandle::fixture(1)), crate::ids::AtcId::from_raw(1 << 32 | 2)));
                self.free_checks += 1;
                3
            })
            .then_some(ProductionRoute::Aboard)
    }
    fn load_aircraft(&mut self, unit: Option<UnitHandle>, created: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.loaded.push((unit, created))
    }
    fn create_carrier_aircraft(&mut self, created: Option<UnitHandle>, sim_world: &mut crate::World) {
        assert!(!self.paratrooper_bomber(created, sim_world))
    }
}
impl Mock {
    fn order_placement(
        &mut self,
        producer: Option<UnitHandle>,
        created: Option<UnitHandle>,
        to: [i32; 2],
        sim_world: &crate::World,
    ) -> Option<FindPlacement> {
        self.lines.push((created, to));
        let at = order_tile(vec![(1, 0), (3, 0), (4, 0)], |[x, y]| self.standable.contains(&(x, y)))?;
        Some(FindPlacement::for_order(created, self.physical_position(producer, sim_world), 0.25, at))
    }
    fn set_goal_location(&mut self, goal: Option<GoalId>, at: [f32; 3]) {
        self.moved.push((goal, at));
        if self.attack_after_move {
            self.goal_kinds.insert(goal, EEUnitGoalKind::kGoalAttackUnit);
        }
    }
}
impl UcHost for Mock {
    fn queued_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        (queue, i): (usize, usize),
        _sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>> {
        assert_eq!((unit, queue), (Some(UnitHandle::fixture(1)), 1));
        self.reads += 1;
        self.orders.get(i).copied()
    }
    fn current_goal(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> Option<GoalId> {
        self.current
    }
    fn start_unit_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.starts.push((unit, action))
    }
    fn edit_unit(
        &mut self,
        unit: impl Into<crate::units::rec::UnitRef>,
        edit: UnitEdit,
        _sim_world: &mut crate::World,
    ) {
        let unit = unit.into().handle;
        self.edits.push((unit, edit))
    }
    fn stop_unit_effect(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.stopped_effects.push(unit)
    }
    fn unit_type_id(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> ClassId {
        ClassId::new(0)
    }
    fn paratrooper_bomber(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
        false
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        assert_eq!(unit, Some(UnitHandle::fixture(9)));
        self.handed.clear()
    }
    fn goal_suits(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        assert_eq!(unit, Some(UnitHandle::fixture(9)));
        goal == tagged(71)
    }
    fn clone_goal(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) -> Option<GoalId> {
        assert_eq!(goal, tagged(71));
        tagged(81)
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, _sim_world: &mut crate::World) {
        self.handed.push((unit, goal))
    }
    fn unit_action_changed(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.changed.push(unit)
    }

    fn new_location(&mut self, at: [f32; 3], _sim_world: &mut crate::World) -> GoalId {
        assert_eq!(at, [5.5, 6.5, 0.]);
        GoalId::fixture(80)
    }
    fn physical_position(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        [4.0, 3.0, 0.]
    }
    fn tile_coords(&mut self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> [i32; 2] {
        self.coords
    }
    fn first_queued_goal(&mut self, _: Option<UnitHandle>, _: usize, _sim_world: &mut crate::World) -> Option<GoalId> {
        self.queued
    }

    fn read_goal_location(&mut self, _goal: Option<GoalId>, point: &mut [f32; 3], _sim_world: &mut crate::World) {
        *point = [5.5, 6.5, 0.0];
    }
    fn goal_type(&mut self, goal: Option<GoalId>, _sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        self.goal_kinds.get(&goal).copied()
    }
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        self.classes.get(&UnitClassHandle::opt_u64(class)).copied().unwrap_or_default()
    }
}

impl UcRust for Mock {
    fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4], _sim_world: &crate::World) -> bool {
        self.finds.push(*p);
        m[0][3] = 7.0;
        self.placed
    }
}

/// a class (40) that fits the population
fn base() -> Mock {
    Mock { placed: true, limit: 10, ..Default::default() }
}

#[test]
fn no_room_in_the_population_produces_nothing() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { population: 3, ..Mock::default() };
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert!(h.created.is_empty());
}

#[test]
fn an_aircraft_is_loaded_into_the_air_traffic() {
    let sim_world = &mut crate::World::new();
    let mut h = base().aircraft(40, 2, 3);
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        true,
        sim_world
    ));
    assert_eq!(h.loaded, [(u(1), u(9))]);
    assert_eq!(h.free_checks, 1);
    assert_eq!(h.reads, 0, "a loaded unit takes no goals");
    assert_eq!(h.stopped_effects, [u(1)]);
    // full: nothing
    let mut h = base().aircraft(40, 2, 5);
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.free_checks, 0);
    let mut h = base().aircraft(40, 2, 4);
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.free_checks, 1);
}

#[test]
fn the_extra_population_slot_and_local_hold_both_allow_exact_fits() {
    let sim_world = &mut crate::World::new();
    let mut h = base().aircraft(40, 0, 3);
    h.population = 8;
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.loaded, [(u(1), u(9))]);
    h.population = 9;
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    h.population = 0;
    h.classes.get_mut(&40).unwrap().weight = 4;
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.loaded.len(), 1);
}

#[test]
fn a_ship_docks_and_a_land_unit_is_placed_by_the_producer() {
    let sim_world = &mut crate::World::new();
    let mut h = base();
    h.classes.entry(40).or_default().domains = Domains::SEA;
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.docks, [true]);
    assert_eq!(h.aligned, [u(9)]);
    assert_eq!(h.cloaked, [u(9)]);
    assert_eq!(h.sounds, [(u(1), u(9))]);
    let mut h = base().with_coords(12, 0).tile_size(100, 2);
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    let find = h.finds[0];
    assert_eq!(
        (find.footprint.origin[0], find.footprint.side, find.rings, find.target, find.class),
        (12, 2, 5, Some(UnitHandle::fixture(1)), Some(UnitClassHandle::fixture(40)))
    );
    assert!(find.corners, "a computer's search takes corners");
    assert!(!find.include_center && !find.face_point && !find.linked);
    // not placed: nothing
    let mut h = Mock { placed: false, ..base() };
    assert!(!produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
}

#[test]
fn the_queued_goals_are_handed_on() {
    let sim_world = &mut crate::World::new();
    // two queued goals: a build target (kept as such) and a location moved onto standable ground
    let mut h = base()
        .with_first_goal(70)
        .with_goal_kind(71, EEUnitGoalKind::kGoalBuildRepair)
        .with_goal_kind(80, EEUnitGoalKind::kGoalLocation);
    h.orders.push(tagged(71));
    h.current = tagged(1);
    h.standable.extend([(1, 0), (3, 0)]);
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.buildings, [(u(9), u(41))]);
    assert_eq!(h.reads, 3);
    assert_eq!(h.lines, [(u(9), [5, 6])]);
    let moved = h.finds.last().unwrap();
    assert_eq!((moved.unit, moved.rings), (Some(UnitHandle::fixture(9)), 2));
    assert!(moved.corners && moved.include_center && moved.face_point && !moved.linked);
    assert_eq!(h.moved, [(tagged(80), [7., 0., 0.])]);
    assert_eq!((moved.footprint.origin, moved.point), ([3, 0], [4., 3., 0.]));
    assert_eq!(h.handed, [(u(9), tagged(80))]);
    assert_eq!(h.changed, [u(9)]);
    assert_eq!(h.starts, [(u(9), EEUnitActionID::kActionIdle)]);
}

#[test]
fn placement_can_change_the_order_before_the_attack_check() {
    let sim_world = &mut crate::World::new();
    let mut h = base().with_first_goal(70).with_goal_kind(80, EEUnitGoalKind::kGoalLocation).with_target(80, 50);
    h.orders.push(tagged(72));
    h.attack_after_move = true;
    h.standable.extend([(1, 0), (3, 0)]);
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.moved, [(tagged(80), [7., 0., 0.])]);
    assert_eq!(h.gather, [(u(9), u(50), tagged(80))]);
    assert_eq!(h.handed, [(u(9), tagged(82))]);
    assert_eq!(h.edits, [(u(9), UnitEdit::GatherBehavior)]);
}

#[test]
fn a_citizens_attack_becomes_gathering() {
    let sim_world = &mut crate::World::new();
    let mut h = base().with_first_goal(70).with_goal_kind(81, EEUnitGoalKind::kGoalAttackUnit).with_target(81, 50);
    h.orders.push(tagged(71));
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.gather, [(u(9), u(50), tagged(81))]);
    assert_eq!(h.handed, [(u(9), tagged(82))]);
    assert_eq!(h.edits, [(u(9), UnitEdit::GatherBehavior)]);
}

#[test]
fn new_warship_avoids_both_occupied_and_incoming_berths() {
    use crate::units::location::EeUnitsLocationGoal;
    use crate::world::{GoalKind, Player, Unit, UnitClass};

    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(owner, Box::new(Player::new()));
    let class = ClassId::new(1);
    let mut galley = UnitClass::new();
    galley.fields.category = EEUnitCategory::kUnitCategoryNaval;
    galley.fields.outer_collision_sphere = 2.;
    world.unit_classes_mut().insert(class, galley);
    let mut launch = || {
        let mut boat = Box::new(Unit::new(true));
        boat.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        boat.rts.player = Some(owner);
        boat.unit.unit_class = Some(class);
        boat.unit.hit_points = 100;
        world.units_mut().insert(boat, false)
    };
    let (_, new_ship) = launch();
    let (key, earlier) = launch();
    let player = world.player_mut(owner).unwrap();
    player.lists = Some(Box::default());
    player.lists.as_mut().unwrap().pending.push(earlier);

    let target = [67.5, 63.5, 0.];
    let slot = EeUnitsLocationGoal { location: target, ..Default::default() };
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
    world.goals_mut().set_kind_state(goal, GoalKind::Location(slot));
    world.units_mut().get_mut(key).unwrap().complex.goal_state = Some(goal);
    let berths = ship_berths(&world, Some(new_ship));
    assert!(!berth_free(&berths, target));
    assert!(!berth_free(&berths, [68.5, 64.5, 0.]));
    assert!(berth_free(&berths, [69.5, 63.5, 0.]));

    let player = world.player_mut(owner).unwrap();
    player.lists.as_mut().unwrap().pending.clear();
    player.objects.first_unit = Some(earlier);
    let ship = world.units_mut().get_mut(key).unwrap();
    ship.complex.goal_state = None;
    ship.physical_model.location.m[0][3] = 67.5;
    ship.physical_model.location.m[1][3] = 63.5;
    assert!(!berth_free(&ship_berths(&world, Some(new_ship)), target));
    let peer = world.units_mut().get_mut(key).unwrap();
    peer.unit.hit_points = 0;
    assert!(ship_berths(&world, Some(new_ship)).is_empty());
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 100;
    world.unit_classes_mut().get_mut(class).unwrap().fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
    assert!(ship_berths(&world, Some(new_ship)).is_empty());
}

#[test]
fn only_an_unassigned_human_fishing_boat_gets_an_initial_search() {
    use crate::world::{Player, Unit, UnitClass};
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Human;
    world.set_player(player_id, player);
    let mut launch = |category: EEUnitCategory| {
        let class = crate::ids::ClassId::new(category as u16);
        let mut record = UnitClass::new();
        record.fields.category = category;
        world.unit_classes_mut().insert(class, record);
        let mut boat = Box::new(Unit::new(true));
        boat.rts.player = Some(player_id);
        boat.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        boat.unit.unit_class = Some(class);
        boat.push_owned_goal_queue(Box::default());
        world.units_mut().insert(boat, false)
    };
    let (_, land) = launch(EEUnitCategory::kUnitCategoryLandCitizen);
    let (id, boat) = launch(EEUnitCategory::kUnitCategoryNavalCitizen);
    assert_eq!(default_fishing_order(&mut world, Some(land)), None);
    let order = default_fishing_order(&mut world, Some(boat)).unwrap();
    assert!(matches!(world.goals().get(order).unwrap().state, crate::world::GoalKind::Gather(_)));
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(order));
    assert_eq!(default_fishing_order(&mut world, Some(boat)), None);
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.clear();
    world.set_player(player_id, Box::new(Player::new_computer()));
    assert_eq!(default_fishing_order(&mut world, Some(boat)), None);
}

#[test]
fn suitable_order_uses_the_current_class_and_goal_generation() {
    use crate::{
        ids::ClassId,
        world::{GoalKind, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let class = ClassId::new(1);
    let mut product = UnitClass::new();
    product.fields.can_garrison = true;
    world.unit_classes_mut().insert(class, product);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(class);
    let (id, created) = world.units_mut().insert(unit, true);
    let queued = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadGarrison, false, 0);
    world.goals_mut().set_kind_state(
        queued,
        GoalKind::Load(crate::units::load::Load::empty(EEUnitGoalKind::kGoalLoadGarrison).into()),
    );
    assert_eq!(Inheritance::suitable(&world, Some(queued), Some(created)), Inheritance::Board(Some(queued)));
    world.units_mut().get_mut(id).unwrap().unit.unit_class = None;
    assert_eq!(Inheritance::suitable(&world, Some(queued), Some(created)), Inheritance::Skip);
    world.goals_mut().remove(queued);
    let build = world.goals_mut().alloc(EEUnitGoalKind::kGoalBuildRepair, false, 0);
    assert_eq!(Inheritance::suitable(&world, Some(queued), Some(created)), Inheritance::Copy(Some(queued)));
    assert_eq!(Inheritance::suitable(&world, Some(build), Some(created)), Inheritance::Build(None));
}

#[test]
fn garrison_notifies_the_cloned_goal_and_the_active_load() {
    let sim_world = &mut crate::World::new();
    let mut h = base()
        .with_first_goal(71)
        .with_goal_kind(71, EEUnitGoalKind::kGoalLoadGarrison)
        .with_goal_kind(81, EEUnitGoalKind::kGoalLoadGarrison);
    h.orders.push(tagged(71));
    assert!(produce_unit(
        &mut h,
        Some(UnitClassHandle::fixture(100)),
        Some(UnitHandle::fixture(1)),
        Some(UnitClassHandle::fixture(40)),
        false,
        sim_world
    ));
    assert_eq!(h.garrison, [(tagged(81), u(9)), (tagged(42), u(9))]);
    assert_eq!(h.handed, [(u(9), tagged(81))]);
    assert!(h.starts.is_empty());
}

#[test]
fn a_skipped_garrison_resumes_the_live_queue_before_starting_the_product() {
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    let first = world.goals_mut().alloc(EEUnitGoalKind::kGoalLoadGarrison, false, 0);
    world.goals_mut().set_kind_state(
        first,
        GoalKind::Load(crate::units::load::Load::empty(EEUnitGoalKind::kGoalLoadGarrison).into()),
    );
    let second = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    let mut source = Box::new(Unit::new(true));
    source.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
        goals: vec![Some(first), Some(second)],
        ..Default::default()
    }));
    let (id, producer) = world.units_mut().insert(source, true);
    let (product, created) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let next = |w: &crate::World| QueueStep::read(w, Some(producer), 0, 1, Some(created), Some(Some(first)));
    assert!(matches!(next(&world),QueueStep::Test(goal,_call) if goal==Some(second)));
    world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.pop();
    assert!(matches!(next(&world), QueueStep::Assign(Inheritance::Finished(None))));
    world.units_mut().get_mut(product).unwrap().complex.goal_state = Some(second);
    assert!(matches!(next(&world), QueueStep::Start(_call)));
}

#[test]
fn producer_uses_the_requested_controller_and_preserves_its_generation() {
    use crate::units::atc;
    let mut world = crate::World::new();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    world.set_player(owner, Box::new(crate::world::Player::new()));
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.player = Some(owner);
    let (_, producer) = world.units_mut().insert(u, true);
    let control = world.atcs_mut().insert(atc::EeUnitsAtc { max_cargo: 8, used_cargo: 3, ..Default::default() });
    world.player_mut(owner).unwrap().objects.air_traffic[1] = Some(control);
    assert_eq!(TrafficLoad::read(&world, Some(producer), 0).control, None);
    assert_eq!(TrafficLoad::read(&world, Some(producer), i32::MAX).control, None);
    let load = TrafficLoad::read(&world, Some(producer), 2);
    assert_eq!((load.control, load.used, load.capacity), (Some(control), 3, 8));
    let mut product = crate::world::UnitClass::new();
    product.fields.category = EEUnitCategory::kUnitCategoryProjectile;
    product.fields.air_traffic_type = 2;
    product.fields.weight = 5;
    let made = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), product);
    assert_eq!(
        ProductionRoute::read(
            &world,
            UnitQueries { unit: Some(producer), class: None },
            Some(made),
            (6, 10),
            |_| panic!("over population limit")
        ),
        None
    );
    assert_eq!(
        ProductionRoute::read(&world, UnitQueries { unit: Some(producer), class: None }, Some(made), (5, 10), |id| {
            assert_eq!(id, Some(control));
            5
        }),
        Some(ProductionRoute::Aboard)
    );
    world.atcs_mut().remove(control);
    world.atcs_mut().insert(atc::EeUnitsAtc { max_cargo: 77, ..Default::default() });
    let stale = TrafficLoad::read(&world, Some(producer), 2);
    assert_eq!((stale.control, stale.used, stale.capacity), (Some(control), 0, 0));
}

#[test]
fn producer_capacity_comes_from_its_class_and_current_cargo_room() {
    use crate::{
        ids::ClassId,
        world::{Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let mut base = UnitClass::new();
    base.fields.transport_capacity = 14;
    let id = ClassId::new(1);
    world.unit_classes_mut().insert(id, base);
    let mut u = Box::new(Unit::new(true));
    u.unit.unit_class = Some(id);
    u.complex.cargo_room = 5;
    let (_, producer) = world.units_mut().insert(u, true);
    let mut product = UnitClass::new();
    product.fields.category = EEUnitCategory::kUnitCategoryProjectile;
    product.fields.weight = 4;
    let made = world.unit_classes_mut().insert(ClassId::new(2), product);
    assert!(matches!(
        Boarding::read(&world, Some(producer), world.unit_classes().by_handle(made)),
        Some(Boarding::Local { capacity: 14, room: 5 })
    ));
    assert!(Boarding::read(&world, Some(producer), None).is_none());
    let read = |population| {
        ProductionRoute::read(
            &world,
            UnitQueries { unit: Some(producer), class: None },
            Some(made),
            (population, 50),
            |_| panic!("local hold"),
        )
    };
    assert_eq!(read(47), None);
    assert_eq!(read(46), Some(ProductionRoute::Aboard));
}

#[test]
fn helicopter_order_uses_the_live_navy_yard_class() {
    use crate::{
        ids::ClassId,
        world::{Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let mut producer = Box::new(Unit::new(true));
    for raw in [10, 20, 30] {
        producer.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![tagged(raw)],
            ..Default::default()
        }));
    }
    let (id, unit) = world.units_mut().insert(producer, true);
    let mut product = UnitClass::new();
    product.fields.family = known::family::HELICOPTER;
    let made = world.unit_classes_mut().insert(ClassId::new(1), product);
    let read = |world: &crate::World| {
        ProductionRoute::read(world, UnitQueries { unit: Some(unit), class: None }, Some(made), (0, i32::MAX), |_| {
            panic!("ground placement")
        })
    };
    assert_eq!(
        read(&world),
        Some(ProductionRoute::Place {
            queue: 2,
            rings: 5,
            orientation: Orientation::Goal { first: GoalId::fixture(30), face: true }
        })
    );
    let mut base = UnitClass::new();
    base.fields.unit_type = known::unit::B_NAVY_YARD;
    world.unit_classes_mut().insert(ClassId::new(2), base);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(ClassId::new(2));
    assert_eq!(
        read(&world),
        Some(ProductionRoute::Place {
            queue: 1,
            rings: 5,
            orientation: Orientation::Goal { first: GoalId::fixture(20), face: true }
        })
    );
}

#[test]
fn airport_attack_faces_the_live_container_and_ground_search_uses_updated_tiles() {
    use crate::{
        ids::ClassId,
        world::{GoalKind, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let mut airport = UnitClass::new();
    airport.fields.unit_type = known::unit::B_AIRPORT;
    airport.fields.tile_size = 4;
    let class = world.unit_classes_mut().insert(ClassId::new(1), airport);
    let mut ship = Box::new(Unit::new(true));
    ship.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    ship.physical_model.location.m[0][3] = 9.;
    let (container, _) = world.units_mut().insert(ship, true);
    let (id, target) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    u.unit.complex_unit = Some(id);
    u.complex.container = Some(container);
    u.physical_model.location.m[0][3] = 2.;
    let order = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    let first = order;
    assert_eq!(Orientation::read(&world, Some(class), Some(first)), Orientation::None);
    world.goals_mut().get_mut(order).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(target),
            ..Default::default()
        });
    assert_eq!(Orientation::read(&world, None, Some(first)), Orientation::Goal { first, face: true });
    assert_eq!(Orientation::read(&world, Some(class), Some(first)), Orientation::Attack([9., 0., 0.]));
    let u = world.units_mut().get_mut(id).unwrap();
    u.complex.container = None;
    u.rts.tile_xy.get_or_insert_default()[1] = 7;
    assert_eq!(Orientation::read(&world, Some(class), Some(first)), Orientation::Attack([2., 0., 0.]));
    let location = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    assert_eq!(
        Orientation::read(&world, Some(class), Some(location)),
        Orientation::Goal { first: location, face: false }
    );
    let site = ProductionSite::read(&world, UnitQueries { unit: Some(target), class: Some(class) }, None);
    assert_eq!((site.tile[1], site.size), (7, 4));
}

#[test]
fn inherited_order_checks_only_the_tiles_through_the_nearest_valid_destination() {
    let mut visited = Vec::new();
    let at = order_tile(vec![(3, 0), (4, 1), (5, 2)], |tile| {
        visited.push(tile);
        tile[0] <= 4
    });
    assert_eq!(at, Some([4, 1]));
    assert_eq!(visited, [[5, 2], [4, 1]]);
    assert_eq!(order_tile(vec![(3, 0)], |_| false), None);
}

#[test]
fn spawn_alignment_resumes_with_the_class_and_position_after_movement() {
    let mut world = crate::World::new();
    let slot = crate::ids::ClassId::new(1);
    let mut ship = crate::world::UnitClass::new();
    ship.fields.domains = Domains::SEA;
    let class = world.unit_classes_mut().insert(slot, ship);
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let product = UnitQueries { unit: Some(unit), class: Some(class) };
    let mut alignment = SpawnAlignment::Ship;
    assert!(alignment.next_transform(&world, product, identity()).is_some());

    let fields = &mut world.unit_classes_mut().get_mut(slot).unwrap().fields;
    fields.category = (0..35)
        .filter_map(EEUnitCategory::from_id)
        .find(|&k| crate::units::cls_dispatch::flies_over(k, Domains::AIR))
        .unwrap();
    fields.domains = Domains::AIR;
    world.units_mut().get_mut(key).unwrap().physical_model.location.m[0][3] = 18.;
    assert_eq!(alignment.next_transform(&world, product, identity()).unwrap()[0][3], 18.);
    assert!(alignment.next_transform(&world, product, identity()).is_none());
    world.units_mut().remove(key);
    assert!(SpawnAlignment::Ship.next_transform(&world, product, identity()).is_none());
}

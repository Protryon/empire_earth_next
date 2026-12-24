use super::*;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::uc_mock::Mock;

/// A unit that no table holds.
const fn u(number: usize) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(number))
}

#[derive(Debug, PartialEq)]
enum Event {
    Path([f32; 3], bool),
    Waypoint(Option<UnitHandle>, [f32; 3], bool),
    Aim(Option<UnitHandle>),
    Landing([f32; 3]),
    Start(EEUnitActionID),
    Explore,
    Step,
    Map([i32; 2]),
    Traffic,
    Remove,
    Load,
    Home(Option<UnitHandle>),
    Commandable(bool),
    Height(f32),
    Return,
    Refuel,
    Animation,
    Takeoff((i32, i32)),
    Search([i32; 2], f32),
    Attack(Option<GoalId>, Option<UnitHandle>),
    NewLocation([f32; 3], bool),
    SetGoal(GoalId),
    Changed,
    Drop,
    DropPath,
    Orientation,
    Kill,
    FlightTime(Option<UnitHandle>, i32),
    Ground(Option<UnitHandle>, [f32; 3], bool),
    Patrol(Option<GoalId>),
}
use Event::*;

#[derive(Default)]
struct Flight {
    kind: Option<K>,
    tile: [i32; 2],
    size: i32,
    target: Option<UnitHandle>,
    cruise: f32,
    traffic_type: i32,
    traffic: bool,
    nearest: Option<UnitHandle>,
    home: Option<UnitHandle>,
    container: Option<UnitHandle>,
    slots: Vec<Option<UnitHandle>>,
    facing: u32,
    height: f32,
    nearby: Option<UnitHandle>,
    after_search: Option<[i32; 2]>,
    drop_at: [f32; 3],
    events: Vec<Event>,
    base: Mock,
}

impl UcHost for Flight {
    fn class_profile(&mut self, _: Option<UnitClassHandle>, _sim_world: &crate::World) -> ClassProfile {
        ClassProfile { cruise: self.cruise, ..Default::default() }
    }
    fn start_unit_action(&mut self, u: Option<UnitHandle>, a: EEUnitActionID, sim_world: &mut crate::World) {
        self.base.start_unit_action(u, a, sim_world)
    }
    fn unit_action_changed(&mut self, u: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.base.unit_action_changed(u, sim_world)
    }
    fn class_action_changed(
        &mut self,
        c: Option<UnitClassHandle>,
        u: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.base.class_action_changed(c, u, sim_world)
    }

    fn edit_unit(&mut self, unit: impl Into<crate::units::rec::UnitRef>, edit: UnitEdit, sim_world: &mut crate::World) {
        let unit = unit.into().handle;
        match &edit {
            UnitEdit::Commandable(v) => self.events.push(Commandable(*v)),
            UnitEdit::Orientation(_) => self.events.push(Orientation),
            UnitEdit::FlightTime(ms) => self.events.push(FlightTime(unit, *ms)),
            UnitEdit::FlightHeight(v) => self.events.push(Height(*v)),
            _ => {}
        }
        self.base.edit_unit(unit, edit, sim_world);
    }
}

impl UcaRust for Flight {
    fn spin_on_death(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        animal: bool,
        sim_world: &mut crate::World,
    ) {
        let spin = GeOrientation { yaw: 0.5, pitch: 0.2, roll: 0.1 };
        let motion = crate::units::pm::MotionSample { max_roll: 0.75, ..Default::default() };
        self.edit_unit(unit, death_spin(spin, Some(crate::units::pm::Kind::Airplane), animal, 0.5, motion), sim_world);
    }
    fn flight_order(
        &mut self,
        _: (Option<UnitClassHandle>, Option<UnitHandle>),
        retained: Option<Option<GoalId>>,
        _sim_world: &crate::World,
    ) -> FlightOrder {
        let goal = retained.unwrap_or(if self.kind.is_some() { Some(GoalId::fixture(8)) } else { None });
        if self.kind == Some(K::kGoalPatrol) {
            self.events.push(Patrol(goal));
        }
        FlightOrder {
            origin: [0.; 3],
            target_tile: EeUnitsRtsUnitFields::tile_from_numbers(self.tile[0], self.tile[1]),
            aircraft_tile: [2, 3],
            targets_enemies: true,
            cruise: self.cruise,
            goal,
            kind: self.kind,
            flag: true,
            target: self.target,
            projectile: false,
            point: if self.kind == Some(K::kGoalAttackUnit) {
                let offset = self.size as f32 * 0.5;
                [offset + self.tile[0] as f32, offset + self.tile[1] as f32, 0.]
            } else {
                [4., 5., 6.]
            },
        }
    }
    fn explore_center(&mut self, _: Option<GoalId>, _sim_world: &mut crate::World) -> [f32; 3] {
        self.events.push(Explore);
        [0.; 3]
    }
    fn start_action(&mut self, _: Option<UnitHandle>, action: EEUnitActionID, _sim_world: &mut crate::World) {
        self.events.push(Start(action));
    }
    fn step_goal(&mut self, _: Option<GoalId>, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Step);
    }
    fn traffic_type(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
        self.traffic_type
    }
    fn goal_location(&mut self, _: Option<GoalId>, _sim_world: &mut crate::World) -> [f32; 3] {
        unreachable!()
    }
    fn destination(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<GoalId>,
        _: &mut [f32; 3],
        _sim_world: &mut crate::World,
    ) {
        unreachable!()
    }
    fn drop_location(
        &mut self,
        _: Option<UnitHandle>,
        target: &mut [f32; 3],
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.events.push(Drop);
        *target = self.drop_at;
        None
    }
    fn tile_xy(&mut self, _: Option<UnitHandle>) -> [i32; 2] {
        self.tile
    }
    fn landing_point(&mut self, _: Option<UnitHandle>, target: &mut [f32; 3]) {
        self.events.push(Landing(*target));
    }
    fn airfield(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> Airfield {
        self.events.push(Traffic);
        let control = if self.traffic { AtcId::from_raw(1 << 32 | 7) } else { None };
        Airfield {
            transform: GeTransformation::IDENTITY,
            control,
            home: self.home,
            traffic_type: self.traffic_type,
            facing: self.facing,
        }
    }
    fn remove_plane(&mut self, field: Airfield, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        assert!(field.control.is_some());
        self.events.push(Remove);
    }
    fn load_at_home(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Load);
    }
    fn set_home(&mut self, _: Option<UnitHandle>, airport: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Home(airport));
    }
    fn take_off_carrier(&mut self, _: Option<UnitClassHandle>, _: Option<UnitHandle>) {
        unreachable!()
    }
    fn nearest_airport(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.airfield(unit, sim_world);
        self.nearest
    }
    fn home(&mut self, _: Option<UnitHandle>, _sim_world: &crate::World) -> Option<UnitHandle> {
        self.home
    }
    fn nearby_target(&mut self, _: Option<UnitHandle>, tile: [i32; 2], radius: f32) -> Option<UnitHandle> {
        self.events.push(Search(tile, radius));
        if let Some(at) = self.after_search.take() {
            self.tile = at;
        }
        self.nearby
    }
    fn set_attack_target(&mut self, goal: Option<GoalId>, enemy: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Attack(goal, enemy));
    }
    fn clear_goals(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        unreachable!()
    }
    fn new_location(&mut self, target: [f32; 3], flag: bool, _sim_world: &mut crate::World) -> GoalId {
        self.events.push(NewLocation(target, flag));
        GoalId::fixture(60)
    }
    fn set_goal(&mut self, _: Option<UnitHandle>, goal: GoalId, _sim_world: &mut crate::World) {
        self.events.push(SetGoal(goal));
    }
    fn goal_action(&mut self, _: GoalId, _sim_world: &mut crate::World) -> EEUnitActionID {
        EEUnitActionID::kActionInvalid
    }
    fn action_changed(&mut self, _: Option<UnitClassHandle>, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Changed);
    }
    fn assign_airport(
        &mut self,
        control: Option<AtcId>,
        unit: Option<UnitHandle>,
        choice: AirportChoice,
        sim_world: &mut crate::World,
    ) -> bool {
        if control.is_none() {
            return false;
        }
        let mut scan = AirportScan::new(choice);
        while let Some(base) = scan.select(|index| Some((*self.slots.get(index as usize)?, self.container))) {
            self.set_home(unit, base, sim_world)
        }
        scan.index != 0
    }
    fn kill(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Kill);
    }
    fn return_to_airport(&mut self, _: Option<UnitClassHandle>, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Return);
    }
    fn take_off_runway(&mut self, _: Option<UnitClassHandle>, _: Option<UnitHandle>, dir: (i32, i32)) {
        self.events.push(Takeoff(dir));
    }
    fn refuel(&mut self, _: Option<UnitHandle>, _: Option<UnitClassHandle>, _sim_world: &mut crate::World) {
        self.events.push(Refuel);
    }
    fn takeoff_animation(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.events.push(Animation);
    }
    fn install_holding(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        position: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        let home = self.home(unit, sim_world);
        if home.is_none() {
            return;
        }
        self.drop_path(unit);
        let [x, y] = self.tile_xy(home);
        let z = self.class_profile(class, sim_world).cruise;
        self.path_toward(unit, position, [x as f32 + 1.5, y as f32 + 1.5, z], true, sim_world);
        self.edit_unit(unit, UnitEdit::Commandable(false), sim_world);
        self.update_flight_height(class, unit, sim_world);
    }
    fn update_flight_height(
        &mut self,
        _: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.edit_unit(unit, UnitEdit::FlightHeight(self.height), sim_world);
    }
    fn queue_landing(&mut self, _: Airfield, _: Option<UnitHandle>, _sim_world: &mut crate::World) -> i32 {
        unreachable!()
    }
    fn attack_ground(&mut self, unit: Option<UnitHandle>, target: [f32; 3], flag: bool, _sim_world: &mut crate::World) {
        self.events.push(Ground(unit, target, flag));
    }
    fn attack_profile(
        &mut self,
        _unit: Option<UnitHandle>,
        _enemy: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> AttackProfile {
        AttackProfile::default()
    }
    fn hit_distance_squared(
        &mut self,
        _: Option<UnitHandle>,
        _: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> f32 {
        unreachable!()
    }
    fn drop_path(&mut self, _: Option<UnitHandle>) {
        self.events.push(DropPath);
    }
    fn install_return(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<([f32; 3], FlightOrder)> {
        let field = self.airfield(unit, sim_world);
        field.control?;
        let t = field.transform;
        self.drop_path(unit);
        let points = return_points(t, 0., self.cruise);
        for p in points {
            self.add_waypoint_at(unit, p, true);
        }
        self.edit_unit(unit, UnitEdit::Orientation(t.orientation()), sim_world);
        Some((points[1], self.flight_order((class, unit), None, sim_world)))
    }
    fn path_toward(
        &mut self,
        _: Option<UnitHandle>,
        _: [f32; 3],
        to: [f32; 3],
        snap: bool,
        _sim_world: &mut crate::World,
    ) {
        self.events.push(Path(to, snap));
    }
    fn add_waypoint_at(&mut self, unit: Option<UnitHandle>, p: [f32; 3], snap: bool) {
        self.events.push(Waypoint(unit, p, snap));
    }
    fn aim_point(&mut self, unit: Option<UnitHandle>, target: [f32; 3]) -> [f32; 3] {
        self.events.push(Aim(unit));
        [target[0] + 1., target[1], target[2]]
    }
}

#[test]
fn a_location_goal_flies_at_cruise_height_to_its_landing_point() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalLocation), cruise: 3., ..Default::default() };
    fly_to_goal(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), [0.; 3], sim_world);
    assert_eq!(h.events, [Landing([4., 5., 3.]), Path([4., 5., 3.], true)]);
}

#[test]
fn an_explore_goal_without_a_target_finds_an_area_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalExplore), traffic_type: 2, ..Default::default() };
    fly_to_goal(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), [0.; 3], sim_world);
    assert_eq!(
        h.events,
        [
            Explore,
            Start(EEUnitActionID::kActionFindUnexploredArea),
            Step,
            Explore,
            Start(EEUnitActionID::kActionContinueToTaxi),
            Landing([0.; 3]),
            Path([0.; 3], true)
        ]
    );
}

#[test]
fn patrol_uses_one_signed_tile_pair() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalPatrol), tile: [-2, -9], cruise: 2., ..Default::default() };
    fly_to_goal(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), [0.; 3], sim_world);
    assert_eq!(h.events, [Patrol(Some(GoalId::fixture(8))), Landing([-1.5, -8.5, 2.]), Path([-1.5, -8.5, 2.], true)]);
}

#[test]
fn an_attack_on_a_simple_unit_flies_to_its_footprint_centre() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalAttackUnit), target: u(30), size: 2, tile: [10, 20], ..Default::default() };
    fly_to_goal(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), [0.; 3], sim_world);
    assert_eq!(h.events, [Landing([11., 21., 0.]), Path([11., 21., 0.], true)]);
}

#[test]
fn the_carrier_boards_its_plane_in_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { traffic: true, ..Default::default() };
    board_carrier(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(h.events, [Traffic, Remove, Load, Home(None), Commandable(true), Height(0.)]);
}

#[test]
fn the_nearest_airport_is_kept_for_the_next_operation() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { nearest: u(44), ..Default::default() };
    let airport =
        find_nearest_airport(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(airport, Some(UnitHandle::fixture(44)));
    set_home_base_found(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), airport, sim_world);
    assert_eq!(h.events, [Traffic, Home(u(44))]);
}

#[test]
fn runway_selection_uses_the_home_only_for_takeoff_and_accepts_both_traffic_types() {
    for traffic_type in [1, 3] {
        let mut field = Airfield { traffic_type, facing: 1, ..Default::default() };
        assert!(matches!(field.route(false), FlightRoute::Assign(None)));
        assert!(matches!(field.route(true), FlightRoute::Runway((0, -1))));
        field.home = Some(UnitHandle::fixture(1));
        field.facing = 2;
        assert!(matches!(field.route(false), FlightRoute::Runway((1, 0))));
        field.traffic_type = 2;
        assert!(matches!(field.route(true), FlightRoute::Carrier));
        assert!(matches!(field.route(false), FlightRoute::Carrier));
    }
}

#[test]
fn a_takeoff_without_a_home_base_finds_its_container_airport() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { traffic: true, container: u(51), slots: vec![u(50), u(51)], ..Default::default() };
    takeoff(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(h.events, [Traffic, Home(u(51)), Return]);
}

#[test]
fn a_takeoff_from_a_runway_sets_flight_ammunition_and_height() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { home: u(50), traffic_type: 3, facing: 2, height: 4.5, ..Default::default() };
    takeoff(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(h.events, [Traffic, Takeoff((1, 0)), Refuel, Animation, Height(4.5)]);
}

#[test]
fn a_secondary_target_near_the_first_is_taken() {
    let sim_world = &mut crate::World::new();
    let mut h =
        Flight { kind: Some(K::kGoalAttackUnit), target: u(30), tile: [4, 5], nearby: u(31), ..Default::default() };
    choose_secondary_target(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(h.events, [Search([4, 5], 3.), Attack(Some(GoalId::fixture(8)), u(31))]);
    h.nearby = None;
    h.events.clear();
    choose_secondary_target(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(
        h.events,
        [
            Search([4, 5], 3.),
            NewLocation([4.5, 5.5, 0.], true),
            SetGoal(GoalId::fixture(60)),
            Start(EEUnitActionID::kActionInvalid),
            Changed
        ]
    );
}

#[test]
fn the_death_roll_copies_the_yaw_into_the_roll() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight::default();
    death_roll(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), false, sim_world);
    assert!(matches!(
        h.base.edits.as_slice(),
        [(_, 2, UnitEdit::DeathSpin { roll: Some(0.75), velocity: GeOrientation { yaw: 0.5, pitch: 0.2, roll: 0.5 } })]
    ));
}

#[test]
fn death_roll_uses_group_turn_speed_only_for_helicopters() {
    use crate::units::pm::{Kind, MotionSample, Rates};
    let spin = GeOrientation { yaw: -0.5, ..Default::default() };
    let sample = MotionSample {
        rolls: true,
        max_roll: 1.,
        angular: Rates { max: 2., ..Default::default() },
        ..Default::default()
    };
    let roll = |model, animal| {
        let UnitEdit::DeathSpin { roll, .. } = death_spin(spin, Some(model), animal, 0.5, sample) else {
            unreachable!()
        };
        roll
    };
    assert!((roll(Kind::Airplane, false).unwrap() + 1.).abs() < 1e-5);
    assert!((roll(Kind::Helicopter, true).unwrap() + 1. / 6.).abs() < 1e-5);
    assert_eq!(roll(Kind::Helicopter, false), None);
}

#[test]
fn return_waypoints_use_the_same_ground_and_keep_the_original_height_rule() {
    let t = GeTransformation::IDENTITY;
    assert_eq!(return_points(t, 3., 4.), [[0., 3., 3.], [0., 7., 3.]]);
    assert_eq!(return_points(t, 4., 4.), [[0., 3., 4.], [0., 7., 7.]]);
}

#[test]
fn a_bomb_lands_on_a_target_right_below() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalAttackUnit), drop_at: [0., 0., -2.], ..Default::default() };
    let launch = BombLaunch {
        transform: GeTransformation::IDENTITY,
        offset: [0., 0., 0.5],
        gravity: 2.,
        speed: 0.,
        scale: 1.,
        attack: true,
    };
    assert!(bomb_on_target(&mut h, Some(UnitHandle::fixture(2)), launch, sim_world));
    assert_eq!(h.events, [Drop]);
    let mut h = Flight::default();
    let launch =
        BombLaunch::read(&crate::World::new(), Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)));
    assert!(!bomb_on_target(&mut h, Some(UnitHandle::fixture(2)), launch, sim_world));
    assert!(h.events.is_empty());
}

#[test]
fn bomber_retargets_ground_with_the_original_goal_flag() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalAttackUnit), drop_at: [3., 4., 5.], ..Default::default() };
    bomber_ground_goal(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(h.events, [Drop, Ground(u(2), [3., 4., 5.], true)]);
}
#[test]
fn the_carrier_reads_the_default_class_and_rechecks_capacity_after_boarding() {
    let sim_world = &mut crate::World::new();
    struct Fleet {
        world: crate::World,
        loaded: Vec<Option<UnitHandle>>,
    }
    impl Carrier for Fleet {
        fn capacity(&self, _: Option<UnitHandle>, _sim_world: &crate::World) -> i32 {
            if self.loaded.len() == 2 {
                3
            } else {
                5
            }
        }
        fn create_fighter(
            &mut self,
            carrier: Option<UnitHandle>,
            class: Option<UnitClassHandle>,
            at: GeTransformation,
            player: crate::ids::PlayerId,
            _sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            assert!(self.world.units().get_by_handle(carrier).is_some());
            assert_eq!(class, Some(self.world.unit_classes().handle_at(CARRIER_DEFAULT_CLASS).unwrap()));
            assert_eq!(player.raw(), 3);
            assert_eq!((at.m[0][3], at.m[1][3]), (-10000., -10000.));
            u(90 + self.loaded.len())
        }
        fn embark(&mut self, carrier: Option<UnitHandle>, aircraft: Option<UnitHandle>, _sim_world: &mut crate::World) {
            assert!(self.world.units().get_by_handle(carrier).is_some());
            self.loaded.push(aircraft);
        }
    }
    for player in [None, crate::ids::PlayerId::new(3)] {
        let mut world = crate::World::new();
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.player_id = if player.is_none() { 3 } else { 2 };
        world.set_player(pid, owner);
        world
            .unit_classes_mut()
            .insert(crate::ids::ClassId::new(CARRIER_DEFAULT_CLASS as u16), crate::world::UnitClass::new());
        let key = crate::ids::ClassId::new(10);
        let mut model = crate::world::UnitClass::new();
        model.fields.transport_capacity = 5;
        world.unit_classes_mut().insert(key, model);
        let mut carrier = Box::new(crate::world::Unit::new(true));
        carrier.unit.unit_class = Some(key);
        carrier.rts.player = Some(pid);
        carrier.complex.cargo.push(None);
        let (_, unit) = world.units_mut().insert(carrier, false);
        let mut h = Fleet { world, loaded: vec![] };
        let plan = CarrierLoad::read(&h.world, Some(unit), player);
        assert_eq!((plan.capacity, plan.cargo), (5, 1));
        carrier_aircraft(&mut h, Some(unit), plan, sim_world);
        assert_eq!(h.loaded, [u(90), u(91)]);
    }
}

#[test]
fn a_plane_leaving_flies_off_the_map() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight::default();
    let on_map = DeparturePlan::project([3., 4.], |xy| xy == [600, 800]);
    assert_eq!(on_map.tile, [EeUnitsRtsUnitFields::OFF_MAP; 2]);
    let plan = DeparturePlan::project([3., 4.], |xy| {
        h.events.push(Map(xy));
        false
    });
    fly_off_map(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(70)), plan, sim_world);
    assert_eq!(
        h.events,
        [
            Map([600, 800]),
            FlightTime(u(70), 1_000_000),
            NewLocation([600.5, 800.5, 0.], true),
            DropPath,
            Waypoint(u(70), [600.5, 800.5, 0.], true),
            SetGoal(GoalId::fixture(60))
        ]
    );
    assert_eq!(h.base.start_actions, [(70, EEUnitActionID::kActionFly)]);
}

#[test]
fn the_air_animal_lands_two_waypoints_ahead() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { traffic: true, cruise: 4., ..Default::default() };
    assert!(air_animal_return(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert_eq!(
        h.events,
        [
            Traffic,
            DropPath,
            Waypoint(u(2), [0., 3., 0.], true),
            Waypoint(u(2), [0., 7., 3.], true),
            Orientation,
            Landing([0., 0., 4.]),
            Path([0., 0., 4.], true)
        ]
    );
    let mut h = Flight::default();
    assert!(air_animal_return(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world));
    assert_eq!(h.events, [Traffic]);
}

#[test]
fn the_spaceship_dies_without_an_airport() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight::default();
    spaceship_holding(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.events, [Traffic, Kill]);
    let mut h = Flight { home: u(5), tile: [2, 0], ..Default::default() };
    spaceship_holding(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.events, [Traffic, DropPath, Path([3.5, 1.5, 0.], true), Commandable(false), Height(0.)]);
}

#[test]
fn the_helicopter_aims_at_its_target() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight { kind: Some(K::kGoalAttackUnit), ..Default::default() };
    helicopter_path(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.events, [Drop, Aim(u(2)), Landing([1., 0., 0.]), Path([1., 0., 0.], false)]);
}
#[test]
fn the_opacity_chain_stops_at_a_part_already_set() {
    use crate::world::unit::{Unit, Units};
    let mut units = Units::new();
    let (head, handle) = units.insert(Box::new(Unit::new(true)), false);
    let (middle, _) = units.insert(Box::new(Unit::new(true)), false);
    let (tail, _) = units.insert(Box::new(Unit::new(true)), false);
    units.get_mut(head).unwrap().complex.next_part = Some(middle);
    units.get_mut(middle).unwrap().complex.next_part = Some(tail);
    units.get_mut(head).unwrap().complex.opacity = 1.;
    units.get_mut(middle).unwrap().complex.opacity = 0.5;
    units.get_mut(tail).unwrap().complex.opacity = 1.;
    set_opacity(&mut units, Some(handle), 0.5);
    assert_eq!(units.get(head).unwrap().complex.opacity, 0.5);
    assert_eq!(units.get(tail).unwrap().complex.opacity, 1.);
    set_opacity(&mut units, Some(handle), 0.);
    for id in [head, middle, tail] {
        assert_eq!(units.get(id).unwrap().complex.opacity, 0.);
    }
}

#[test]
fn an_airport_slot_uses_the_current_container_after_each_home_change() {
    use crate::units::atc;
    let mut world = crate::World::new();
    let mut insert = || {
        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        (id, world.units().key_of(id))
    };
    let (a, first) = insert();
    let (b, second) = insert();
    let (plane, aircraft) = insert();
    let aircraft = aircraft.unwrap();
    let slots = [a, b].map(atc::Slot::new);
    let control = world.atcs_mut().insert(atc::EeUnitsAtc { slots: slots.into(), ..Default::default() });
    world.units_mut().get_mut(plane).unwrap().complex.container = Some(a);
    assert_eq!(atc::airport_slot(&world, control, 0, aircraft), Some((first, first)));
    let mut scan = AirportScan::new(AirportChoice::Takeoff);
    assert_eq!(scan.select(|index| atc::airport_slot(&world, control, index, aircraft)), Some(first));
    world.units_mut().get_mut(plane).unwrap().complex.container = Some(b);
    assert_eq!(atc::airport_slot(&world, control, 1, aircraft), Some((second, second)));
    assert_eq!(scan.select(|index| atc::airport_slot(&world, control, index, aircraft)), Some(second));
    assert_eq!(scan.select(|index| atc::airport_slot(&world, control, index, aircraft)), None);
    world.units_mut().remove(b);
    assert_eq!(atc::airport_slot(&world, control, 0, aircraft), Some((first, None)));
    world.atcs_mut().remove(control);
    assert_eq!(atc::airport_slot(&world, control, 0, aircraft), None);
}

#[test]
fn returning_from_a_callback_reads_the_retained_order_or_the_new_one() {
    use crate::world::{GoalKind, Unit};
    let mut world = crate::World::new();
    let attack = world.goals_mut().alloc(K::kGoalAttackUnit, true, 0);
    world.goals_mut().get_mut(attack).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(UnitHandle::fixture(17)),
            ..Default::default()
        });
    let mut plane = Box::new(Unit::new(true));
    plane.complex.goal_state = Some(attack);
    let (id, unit) = world.units_mut().insert(plane, true);
    let initial = FlightOrder::read(&world, (None, Some(unit)), None);
    assert_eq!(
        (initial.goal, initial.kind, initial.target),
        (Some(attack), Some(K::kGoalAttackUnit), Some(UnitHandle::fixture(17)))
    );
    let next = world.goals_mut().alloc(K::kGoalExplore, false, 0);
    world.units_mut().get_mut(id).unwrap().complex.goal_state = Some(next);
    let old = world.goals_mut().get_mut(attack).unwrap();
    old.b1c = false;
    let GoalKind::AttackUnit(order) = &mut old.state else { panic!() };
    order.target = Some(UnitHandle::fixture(21));
    let retained = FlightOrder::read(&world, (None, Some(unit)), Some(Some(attack)));
    assert_eq!((retained.target, retained.flag), (Some(UnitHandle::fixture(21)), false));
    assert_eq!(FlightOrder::read(&world, (None, Some(unit)), None).goal, Some(next));
}

#[test]
fn the_home_runway_and_target_follow_live_unit_links() {
    use crate::{
        ids::{ClassId, PlayerId},
        world::{Player, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let player_id = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    let control = world.atcs_mut().insert(Default::default());
    player.objects.air_traffic[1] = Some(control);
    world.set_player(player_id, player);
    let class_id = ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.tile_size = 3;
    class.fields.air_traffic_type = 2;
    world.unit_classes_mut().insert(class_id, class);
    let mut base = Box::new(Unit::new(true));
    base.complex.facing = 5;
    base.complex.velocity = 0.5;
    base.physical_model.location.m[0][3] = -3.5;
    let (base_id, home) = world.units_mut().insert(base, true);
    let mut plane = Box::new(Unit::new(true));
    plane.rts.player = Some(player_id);
    plane.unit.unit_class = Some(class_id);
    plane.unit.complex_unit = Some(base_id);
    plane.complex.home_base = Some(base_id);
    plane.rts.tile_xy = Some([20, 22]);
    let (_, unit) = world.units_mut().insert(plane, true);
    let read = |world: &crate::World| {
        let (u, c) = crate::units::rec::unit_and_class_in(world, unit).unwrap();
        (Airfield::read(world, u, c), FlightTarget::read(world, u, c))
    };
    let (field, track) = read(&world);
    assert_eq!((field.control, field.facing, field.home, field.traffic_type), (Some(control), 5, Some(home), 2));
    assert_eq!(track.point[0], -3.5);
    assert!(track.moving());
    world.units_mut().remove(base_id);
    let (field, track) = read(&world);
    assert_eq!((field.home, field.facing), (None, 0));
    assert_eq!(track.point, [21.5, 23.5, 0.]);
    assert!(!track.moving());
}

#[test]
fn launch_and_route_refresh_aircraft_and_target_after_a_callback() {
    use crate::ids::ClassId;
    use crate::world::{GoalKind, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut projectile = UnitClass::new();
    projectile.fields.acceleration = 2.5;
    let ammo = ClassId::new(1);
    world.unit_classes_mut().insert(ammo, projectile);
    let mut dispatch = UnitClass::new();
    dispatch.fields.cruise_altitude = 6.;
    dispatch.links.projectile_class = Some(ammo);
    let class = world.unit_classes_mut().insert(ClassId::new(2), dispatch);
    let mut enemy = Box::new(Unit::new(true));
    enemy.rts.tile_xy = Some([-8, 5]);
    let (id, target) = world.units_mut().insert(enemy, true);
    let goal = world.goals_mut().alloc(K::kGoalAttackUnit, false, 0);
    world.goals_mut().get_mut(goal).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(target),
            ..Default::default()
        });
    let mut actor = Box::new(Unit::new(true));
    actor.complex.goal_state = Some(goal);
    actor.physical_model.location.m[0][3] = 4.;
    let (key, unit) = world.units_mut().insert(actor, true);
    let launch = BombLaunch::read(&world, Some(class), Some(unit));
    assert!(launch.attack);
    assert_eq!(
        (launch.gravity, launch.speed, launch.scale, launch.transform.m[0][3], launch.offset),
        (2.5, 0., 0., 4., [0., 0., 0.5])
    );
    let order = FlightOrder::read(&world, (Some(class), Some(unit)), None);
    assert_eq!((order.origin[0], order.target_tile, order.cruise), (4., Some([-8, 5]), 6.));
    world.units_mut().get_mut(key).unwrap().complex.goal_state = None;
    world.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[0] = 15;
    assert!(!BombLaunch::read(&world, Some(class), Some(unit)).attack);
    assert_eq!(FlightOrder::read(&world, (Some(class), Some(unit)), Some(Some(goal))).target_tile, Some([15, 5]));
}

#[test]
fn off_map_target_search_starts_at_plane_then_uses_fresh_target() {
    let sim_world = &mut crate::World::new();
    let mut h = Flight {
        kind: Some(K::kGoalAttackUnit),
        target: u(30),
        tile: [EeUnitsRtsUnitFields::OFF_MAP; 2],
        after_search: Some([6, 9]),
        cruise: 4.,
        ..Default::default()
    };
    choose_secondary_target(&mut h, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(
        h.events,
        [
            Search([2, 3], 3.),
            NewLocation([6.5, 9.5, 4.], true),
            SetGoal(GoalId::fixture(60)),
            Start(EEUnitActionID::kActionInvalid),
            Changed
        ]
    );
}

#[test]
fn holding_takes_the_first_base_and_unmatched_takeoff_still_returns() {
    let sim_world = &mut crate::World::new();
    let mut flight = Flight { traffic: true, container: u(60), slots: vec![u(50), u(51)], ..Default::default() };
    takeoff(&mut flight, (Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2))), sim_world);
    assert_eq!(flight.events, [Traffic, Return]);
    flight.events.clear();
    spaceship_holding(&mut flight, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(flight.events, [Traffic, Home(u(50))]);
}

#[test]
fn ground_order_copies_the_exact_point_from_the_retained_goal() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(K::kGoalAttackGround, true, 0);
    let target = [-0.0_f32, 18.5, -2.3].map(f32::to_bits);
    world.goals_mut().get_mut(goal).unwrap().state =
        crate::world::GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal { target });
    let order = FlightOrder::read(&world, (None, None), Some(Some(goal)));
    assert_eq!(order.point.map(f32::to_bits), target);
}

#[test]
fn patrol_order_reads_the_live_point_with_the_goal() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(K::kGoalPatrol, false, 0);
    let mut marker = Box::new(crate::world::Unit::new(false));
    marker.rts.tile_xy = Some([-8, 6]);
    let (id, point) = world.units_mut().insert(marker, false);
    crate::units::patrol::install_in(&mut world, goal, None, Some(point));
    let first = FlightOrder::read(&world, (None, None), Some(Some(goal)));
    assert_eq!(first.target_tile, Some([-8, 6]));
    world.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[0] = 3;
    assert_eq!(FlightOrder::read(&world, (None, None), Some(Some(goal))).target_tile, Some([3, 6]));
}

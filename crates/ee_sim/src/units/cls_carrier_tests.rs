//! cls_carrier.rs's tests: the flight plans over cls_move.rs' mock world (its carrier, tag, command, random and
//! reach fields), each checked against the C++ body's statements worked by hand.

use super::*;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::units::cls_move::k::MV_GOAL_LOCATION;
use crate::units::cls_move::path_toward;
use crate::units::cls_move::tests::{Mock, MockGoal};

impl CarrierHost for Mock {
    fn stats(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> EeUnitsUnitClassUpgradeFields {
        *self.u(UnitHandle::opt_u64(unit)).stats
    }
    fn home_base(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.home.get(&UnitHandle::opt_u64(unit)).copied().unwrap_or(0))
    }
    fn tag(&mut self, carrier: Option<UnitHandle>, _plane: Option<UnitHandle>, index: i32) -> Option<Ge3DPoint> {
        self.tags.get(&(UnitHandle::opt_u64(carrier), index)).copied()
    }
    fn flight_command(
        &mut self,
        cls: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> FlightCommand {
        let unit_type = self.unit(unit, sim_world).class_fields.map_or(0, |c| u64::from(c.unit_type));
        FlightCommand {
            cruise: self.classes[(UnitClassHandle::opt_u64(cls) - crate::units::cls_move::tests::CLASS) as usize]
                .cruise_altitude,
            command: self.command,
            unit_type,
        }
    }
    fn set_position(&mut self, unit: Option<UnitHandle>, p: Ge3DPoint, _sim_world: &mut crate::World) {
        self.u(UnitHandle::opt_u64(unit)).location = [p.x, p.y, p.z];
        self.say(format!("position {} {} {}", p.x, p.y, p.z));
    }
    fn set_scale(&mut self, _unit: Option<UnitHandle>, s: f32, _sim_world: &mut crate::World) {
        self.say(format!("scale {s}"));
    }
    fn route_dock_waypoint(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        route_dock_waypoint(self, unit, sim_world);
    }
    fn fly_to_goal(
        &mut self,
        _class: Option<UnitClassHandle>,
        p: Ge3DPoint,
        _unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.say(format!("fly {} {} {}", p.x, p.y, p.z));
    }
    fn land(&mut self, unit: Option<UnitHandle>, landing: Landing, sim_world: &mut crate::World) {
        let deck = landing.deck;
        if let Some(o) = landing.route(|edit| self.install_route(unit, edit, sim_world)) {
            self.say(format!("orientation {}", o.yaw));
        }
        self.say(format!("deck goal {} {} {}", deck.x, deck.y, deck.z));
    }
    fn location_goal_point(&mut self, unit: Option<UnitHandle>) -> Ge3DPoint {
        let g = self.u(UnitHandle::opt_u64(unit)).goal;
        self.g(g).location
    }
    fn hold(&mut self, cls: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let t = self.location(unit, sim_world);
        if self.home_base(unit).is_none() {
            if let Some(&a) = self.home.get(&0) {
                self.home.insert(UnitHandle::opt_u64(unit), a);
            } else {
                self.say("killed".into());
                return;
            }
        }
        self.drop_path(unit);
        let home = self.home_base(unit);
        let tile = self.unit_tile(home, sim_world);
        let target = at(tile[0] as f32 + 1.5, tile[1] as f32 + 1.5, self.flight_command(cls, unit, sim_world).cruise);
        path_toward(self, unit, at(t.x(), t.y(), t.z()), target, true, sim_world);
        let side = CircleSide::from_draw(self.circle_random.generate());
        self.finish_holding(cls, UnitHandle::opt_u64(unit), side, sim_world);
    }
    fn circle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let side = self
            .space
            .then(|| {
                let s = self.stats(unit, sim_world);
                let rates = (s.max_velocity, s.max_angular_velocity);
                CircleSide::reachable(self.location(unit, sim_world), rates, |(x, y)| self.reach.contains(&[x, y]))
            })
            .flatten()
            .unwrap_or_else(|| CircleSide::from_draw(self.circle_random.generate()));
        self.edit_cx(unit, |cx| side.apply(cx), sim_world);
    }
}

impl Mock {
    fn finish_holding(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: u64,
        side: CircleSide,
        sim_world: &crate::World,
    ) {
        let waypoint = self.u(unit).waypoints.first().copied();
        self.edit_cx(
            UnitHandle::from_u64(unit),
            |cx| {
                side.apply(cx);
                cx.is_commandable = false;
                if let Some(p) = waypoint {
                    if cx.height != p.z + 1. {
                        cx.height = p.z + 1.;
                    }
                }
            },
            sim_world,
        );
    }
}

fn carrier_world() -> (Mock, Option<UnitClassHandle>, u64, u64) {
    let mut m = Mock::map(40, 40);
    let c = m.class(|c| c.cruise_altitude = 4.0);
    let plane = m.add(10.5, 10.5, c);
    let carrier = m.add(20.5, 20.5, c);
    m.home.insert(plane, carrier);
    m.u(plane).stats.max_velocity = 2.0;
    m.u(plane).stats.max_angular_velocity = 1.0;
    m.u(plane).stats.scale = 2.0;
    (m, c, plane, carrier)
}

#[test]
fn route_dock_takes_tag_two_or_the_centre() {
    let sim_world = &mut crate::World::new();
    let (mut m, _c, plane, carrier) = carrier_world();
    route_dock_waypoint(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.log, ["drop_path", "waypoint 20.5 20.5 1.5 true"]);
    m.tags.insert((carrier, 2), at(21.0, 22.0, 0.25));
    m.log.clear();
    route_dock_waypoint(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.log, ["drop_path", "waypoint 21 22 0.75 true"]);
}

#[test]
fn return_to_airport_rolls_then_climbs() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 20;
    map.reserve_tiles(2);
    map.reset_grid(400);
    for y in [13, 17] {
        let (id, _) = map.take_next_tile(0.5).unwrap();
        map.set_grid_slot(10, y, Some(id));
    }
    world.install_map(map);
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let owner = crate::ids::PlayerId::new(1).unwrap();
    world.install_player_from_handle(owner, player);
    let kind = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.air_traffic_type = 1;
    class.fields.cruise_altitude = 4.;
    let class = world.unit_classes_mut().insert(kind, class);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.player = Some(owner);
    plane.unit.unit_class = Some(kind);
    plane.waypoints = Some(Box::default());
    plane.waypoints.as_deref_mut().unwrap().add([1.; 3], [0.; 3]);
    let t = &mut plane.physical_model.location;
    t.m[0][0] = 1.;
    t.m[1][1] = 1.;
    t.m[2][2] = 1.;
    set_position(t, at(10.5, 10.5, 0.));
    plane.complex.orientation.yaw = 1.;
    let (key, plane) = world.units_mut().insert(plane, true);
    assert_eq!(UnitStep::new(&mut world, plane, false).return_to_airport(Some(class)), None);
    assert_eq!(world.units().get(key).unwrap().waypoints.as_deref().unwrap().locations(), [[1.; 3]]);
    crate::units::atc::initialize_player(&mut world, player);
    assert_eq!(UnitStep::new(&mut world, plane, false).return_to_airport(Some(class)), Some(at(10.5, 17.5, 3.)));
    let record = world.units().get(key).unwrap();
    assert_eq!(record.waypoints.as_deref().unwrap().locations(), [[10.5, 13.5, 0.5], [10.5, 17.5, 3.5]]);
    assert_eq!(record.complex.orientation.yaw, 0.);
}

#[test]
fn approach_carrier_plans_the_deck() {
    let sim_world = &mut crate::World::new();
    let (mut m, c, plane, carrier) = carrier_world();
    // no tags: only the path dropped
    approach_carrier(&mut m, c, UnitHandle::from_u64(plane), true, sim_world);
    assert_eq!(m.log, ["drop_path"]);
    m.tags.insert((carrier, 0), at(20.0, 20.0, 0.5));
    m.tags.insert((carrier, 2), at(20.0, 21.0, 0.5));
    m.log.clear();
    m.u(plane).location = [10.5, 10.5, 1.0];
    approach_carrier(&mut m, c, UnitHandle::from_u64(plane), false, sim_world);
    // height 1 below cruise and below the glide point: the deck, then the carrier
    assert_eq!(m.log, ["drop_path", "waypoint 20 20 1 true", "waypoint 20.5 20.5 0.5 true", "deck goal 20 20 0.5"]);
    m.command = EEUnitActionID::kActionBrake;
    m.log.clear();
    approach_carrier(&mut m, c, UnitHandle::from_u64(plane), false, sim_world);
    assert_eq!(m.log, ["drop_path", "waypoint 20 21 1 true", "orientation 0", "deck goal 20 21 0.5"]);
}

#[test]
fn take_off_from_the_deck() {
    let sim_world = &mut crate::World::new();
    let (mut m, c, plane, carrier) = carrier_world();
    m.tags.insert((carrier, 0), at(20.0, 19.0, 1.0));
    m.tags.insert((carrier, 2), at(20.0, 22.0, 1.0));
    m.command = EEUnitActionID::kActionTakeoff;
    take_off_from_carrier(&mut m, c, UnitHandle::from_u64(plane), sim_world);
    // the deck start is low: scale 2 * (1 / 4 * 0.5 + 0.5); then the dock waypoint (tag 2)
    assert_eq!(m.log, ["drop_path", "position 20 19 1", "scale 1.25", "drop_path", "waypoint 20 22 1.5 true"]);
    m.command = EEUnitActionID::kActionInvalid;
    m.log.clear();
    take_off_from_carrier(&mut m, c, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.log, ["drop_path", "waypoint 20 32 3.3 true", "fly 20 32 1"]);
}

#[test]
fn away_from_goal_beyond_one() {
    let sim_world = &mut crate::World::new();
    let (mut m, _c, plane, carrier) = carrier_world();
    let g = m.goal(MockGoal { kind: MV_GOAL_LOCATION, location: at(20.5, 21.0, 1.0), ..Default::default() });
    m.u(plane).goal = g;
    assert!(!is_away_from_goal(&mut m, UnitHandle::from_u64(plane), sim_world));
    m.tags.insert((carrier, 0), at(23.0, 20.0, 1.0));
    assert!(is_away_from_goal(&mut m, UnitHandle::from_u64(plane), sim_world));
}

#[test]
fn circle_side_on_a_space_map_goes_where_it_can_reach() {
    let sim_world = &mut crate::World::new();
    let (mut m, _c, plane, _carrier) = carrier_world();
    m.circle_random.set_seed(8000);
    circle_side(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.u(plane).cx.current_physics_order, 1);
    let seed = m.circle_random.seed();
    assert_ne!(seed, 8000);
    m.space = true;
    // heading 0 (+y): left is -x, distance ceil(2 / 1) = 2: (10.5 + 2, 10.5) truncated is (12, 10)
    m.reach.push([12, 10]);
    m.log.clear();
    circle_side(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.u(plane).cx.current_physics_order, 0);
    assert!(m.log.is_empty());
    assert_eq!(m.circle_random.seed(), seed);
}

#[test]
fn a_tied_near_pair_checks_both_far_tiles_before_the_draw() {
    let sim_world = &mut crate::World::new();
    let (mut m, _, plane, _) = carrier_world();
    m.space = true;
    m.circle_random.set_seed(1);
    m.reach.extend([[12, 10], [8, 10], [6, 10]]);
    circle_side(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.u(plane).cx.current_physics_order, 1);
    assert_eq!(m.circle_random.seed(), 1);
    m.reach.push([14, 10]);
    circle_side(&mut m, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.u(plane).cx.current_physics_order, 0);
    assert_eq!(m.circle_random.seed(), ee_base::random::URandom::new(1).next_in_series());
}

#[test]
fn holding_pattern_over_the_home_airport() {
    let sim_world = &mut crate::World::new();
    let (mut m, c, plane, carrier) = carrier_world();
    m.home.clear();
    holding_pattern(&mut m, c, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.log, ["killed"]);
    m.home.insert(0, carrier);
    m.u(plane).cx.is_commandable = true;
    m.log.clear();
    m.circle_random.set_seed(1);
    holding_pattern(&mut m, c, UnitHandle::from_u64(plane), sim_world);
    assert!(!m.u(plane).cx.is_commandable);
    assert_eq!(m.u(plane).cx.current_physics_order, 0);
    assert_eq!(m.log[0], "drop_path");
    let height = m.u(plane).waypoints[0].z + 1.0;
    assert_eq!(m.u(plane).cx.height, height);
    assert_eq!(um_ceil(2.0), 2);
    assert_eq!(um_ceil(2.1), 3);
    assert_eq!(um_ceil(-0.5), 0);
}

#[test]
fn holding_takes_one_draw_and_takes_control_even_after_a_route_clear() {
    let sim_world = &mut crate::World::new();
    let (mut m, class, plane, _) = carrier_world();
    m.circle_random.set_seed(8000);
    m.circle_random.generate();
    let after_one = m.circle_random.seed();
    m.circle_random.set_seed(8000);
    holding_pattern(&mut m, class, UnitHandle::from_u64(plane), sim_world);
    assert_eq!(m.circle_random.seed(), after_one);
    assert_eq!(m.u(plane).cx.current_physics_order, 1);
    m.u(plane).waypoints.clear();
    m.u(plane).cx.is_commandable = true;
    m.u(plane).cx.height = 5.;
    m.finish_holding(class, plane, CircleSide::Left, sim_world);
    assert_eq!(m.u(plane).cx.current_physics_order, 0);
    assert!(!m.u(plane).cx.is_commandable);
    assert_eq!(m.u(plane).cx.height, 5.);
}

#[test]
fn deck_update_never_moves_a_reused_goal_slot() {
    use crate::units::{location::EeUnitsLocationGoal, step::UnitStep};
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let kind = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
    let id = world.goals_mut().alloc(kind, false, 0);
    world.units_mut().get_mut(key).unwrap().complex.goal_state = Some(id);
    world.goals_mut().set_kind_state(id, crate::world::GoalKind::Location(EeUnitsLocationGoal::default()));
    let deck = Ge3DPoint { x: 3., y: 4., z: 5. };
    assert!(UnitStep::new(&mut world, unit, false).move_deck_goal(deck));
    assert_eq!(crate::units::location::movement_in(&world, id).location, [3., 4., 5.]);
    world.goals_mut().remove(id);
    let other = world.goals_mut().alloc(kind, false, 0);
    world.goals_mut().set_kind_state(other, crate::world::GoalKind::Location(EeUnitsLocationGoal::default()));
    assert!(!UnitStep::new(&mut world, unit, false).move_deck_goal(deck));
    assert_eq!(crate::units::location::movement_in(&world, other).location, EeUnitsLocationGoal::default().location);
}

#[test]
fn braking_installs_the_stop_and_heading_before_requesting_a_new_goal() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (id, _) = map.take_next_tile(1.).unwrap();
    map.set_grid_slot(1, 1, Some(id));
    world.install_map(map);
    let (key, plane) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().waypoints = Some(Box::default());
    let deck = at(1.25, 1.75, 3.);
    let mut center = GeTransformation::default();
    center.m[0][0] = 1.;
    center.m[1][1] = 1.;
    center.m[0][1] = -1.;
    center.m[1][0] = 1.;
    center.m[2][2] = 1.;
    let landing = Landing { center, deck, descent: None };
    assert_eq!(landing.install(UnitStep::new(&mut world, plane, false)), Some(deck));
    let plane = world.units().get(key).unwrap();
    assert_eq!(plane.complex.orientation, center.orientation());
    assert_eq!(plane.waypoints.as_deref().unwrap().front().unwrap().location, [1.25, 1.75, 4.]);
}

#[test]
fn route_control_tracks_the_current_waypoint_and_plane_kind() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let (key, plane) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let mut step = UnitStep::for_tick(&mut world, plane);
    let plane = step.world.units_mut().get_mut(key).unwrap();
    plane.waypoints = Some(Box::default());
    plane.complex.current_physics_order = 9;
    plane.complex.is_commandable = true;
    let point = [1.5, 2.5, 7.];
    step.append_waypoint(point, true);
    assert!(!step.holding_route(None, Ge3DPoint::default(), None));
    assert_eq!(step.route_height_point(RouteHeight::Flight), Some(point));
    assert!(step.world.units().get(key).unwrap().complex.is_commandable);
    assert_eq!(step.route_height_point(RouteHeight::Spaceship), Some(point));
    let aircraft = step.world.units().get(key).unwrap();
    assert!(!aircraft.complex.is_commandable);
    assert_eq!(aircraft.complex.current_physics_order, 9);
    step.drop_path();
    step.world.units_mut().get_mut(key).unwrap().complex.is_commandable = true;
    assert_eq!(step.route_height_point(RouteHeight::Holding(CircleSide::Right)), None);
    let aircraft = step.world.units().get(key).unwrap();
    assert!(!aircraft.complex.is_commandable);
    assert_eq!(aircraft.complex.current_physics_order, 1);
}

#[test]
fn circle_checks_the_second_near_tile_even_when_left_is_reachable() {
    let mut probes = Vec::new();
    let side = CircleSide::reachable(GeTransformation::IDENTITY, (2., 1.), |tile| {
        probes.push(tile);
        probes.len() == 1
    });
    assert!(matches!(side, Some(CircleSide::Left)));
    assert_eq!(probes.len(), 2);
    assert_ne!(probes[0], probes[1]);
}

#[test]
fn holding_route_replaces_the_path_using_dispatch_altitude_and_live_airport_tile() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 4;
    map.reserve_tiles(1);
    map.reset_grid(16);
    let (id, _) = map.take_next_tile(0.5).unwrap();
    map.set_grid_slot(2, 3, Some(id));
    world.install_map(map);
    let mut class = crate::world::UnitClass::new();
    class.fields.cruise_altitude = 4.;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(2), class);
    let mut airport = Box::new(crate::world::Unit::new(true));
    airport.rts.tile_x = 1;
    airport.rts.tile_y = 2;
    let (_, home) = world.units_mut().insert(airport, false);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.waypoints = Some(Box::default());
    let (_, handle) = world.units_mut().insert(plane, true);
    let mut step = UnitStep::for_tick(&mut world, handle);
    step.append_waypoint([9., 8., 7.], true);
    assert!(step.holding_route(Some(class), Ge3DPoint::new(2.5, 3.5, 0.), Some(home)));
    assert_eq!(step.route_height_point(RouteHeight::Flight), Some([2.5, 3.5, 4.5]));
}

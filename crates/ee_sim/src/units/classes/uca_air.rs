//! Aircraft and spaceship paths, landings, weapons and carrier loading.
//! Flight operations use a typed host so no world borrow spans a goal or animation callback.
use crate::ids::{AtcId, ClassId, GoalId, PlayerId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::atc::ControllerSlot;
use crate::units::cls_air::runway_direction;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::unit_queries::UnitQueries;
use crate::world::unit_fields::EeUnitsRtsUnitFields;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{floor, sqrt, um_arccos, um_arctan2, um_cos};

/// the carrier's default aircraft class (no fighter tech)
const CARRIER_DEFAULT_CLASS: ClassId = ClassId::new(0x1f);
/// `1.5707964f`
const HALF_PI: f32 = 1.570_796_4;

/// A path may retain the original goal across a callback even if the
/// aircraft has already received another order.
#[derive(Default)]
pub struct FlightOrder {
    origin: [f32; 3],
    /// The target's tile, `None` off the map ((0, 0) without a target).
    target_tile: Option<[i32; 2]>,
    aircraft_tile: [i32; 2],
    targets_enemies: bool,
    cruise: f32,
    goal: Option<GoalId>,
    kind: Option<K>,
    flag: bool,
    target: Option<UnitHandle>,
    projectile: bool,
    point: [f32; 3],
}

impl FlightOrder {
    fn secondary_tile(&self) -> Option<Option<[i32; 2]>> {
        if self.goal.is_none() || self.kind != Some(K::kGoalAttackUnit) {
            return None;
        }
        Some(self.target.is_some().then_some(self.target_tile.unwrap_or(self.aircraft_tile)))
    }

    fn read(
        world: &crate::World,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        retained: Option<Option<GoalId>>,
    ) -> Self {
        let aircraft = crate::units::rec::unit_and_class_in(world, unit);
        let goal = retained.unwrap_or_else(|| aircraft?.0.complex.goal_state);
        let record = world.goals().get(goal);
        let kind = record.map(|g| g.kind);
        let state = world.goals().kind_state(goal);
        let target = match state {
            Some(crate::world::GoalKind::AttackUnit(attack)) => attack.target,
            Some(crate::world::GoalKind::Patrol(route)) => route.target_handle(),
            _ => None,
        };
        let destination = super::rec::unit_and_class_in(world, target);
        let point = if kind == Some(K::kGoalLocation) || kind == Some(K::kGoalHealUnit) {
            let p = crate::units::goal_calls::goal_location_point_any_in(world, goal);
            [p.x, p.y, p.z]
        } else if kind == Some(K::kGoalAttackGround) {
            match state {
                Some(crate::world::GoalKind::AttackGround(g)) => g.target.map(f32::from_bits),
                _ => [0.; 3],
            }
        } else if kind == Some(K::kGoalAttackUnit) {
            destination.map_or([0.; 3], |(u, c)| FlightTarget::read(world, u, c).point)
        } else {
            [0.; 3]
        };
        let origin = aircraft.map_or([0.; 3], |(u, _)| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        });
        let target_tile = destination.map_or(Some([0; 2]), |(u, _)| u.rts.tile_xy);
        let aircraft_tile = aircraft.map_or([0; 2], |(u, _)| u.rts.tile_or_far());
        let targets_enemies = aircraft
            .and_then(|(u, _)| crate::world::unit_fields::behavior_fields(world, u.complex.behavior))
            .is_some_and(|b| b.can_target_enemies);
        let cruise = world.unit_classes().by_handle(class).map_or(0., |c| c.fields.cruise_altitude);
        Self {
            origin,
            target_tile,
            aircraft_tile,
            targets_enemies,
            cruise,
            goal,
            kind,
            flag: record.is_some_and(|g| g.b1c),
            target,
            point,
            projectile: aircraft.and_then(|(_, class)| class).is_some_and(|c| c.links.projectile_class.is_some()),
        }
    }
}

/// Read the class, player's controller and home runway from one aircraft.
#[derive(Default)]
pub struct Airfield {
    transform: GeTransformation,
    control: Option<AtcId>,
    home: Option<UnitHandle>,
    facing: u32,
    traffic_type: i32,
}

pub(super) enum FlightRoute {
    Assign(Option<AtcId>),
    Carrier,
    Runway((i32, i32)),
}

impl Airfield {
    pub(super) fn route(&self, landing: bool) -> FlightRoute {
        if !landing && self.home.is_none() {
            FlightRoute::Assign(self.control)
        } else if matches!(self.traffic_type, 1 | 3) {
            FlightRoute::Runway(runway_direction(self.facing))
        } else {
            FlightRoute::Carrier
        }
    }

    #[cfg(not(test))]
    pub(super) fn route_in(world: &crate::World, unit: Option<UnitHandle>, landing: bool) -> FlightRoute {
        super::rec::unit_and_class_in(world, unit)
            .map(|(u, c)| Self::read(world, u, c))
            .unwrap_or_default()
            .route(landing)
    }

    fn read(world: &crate::World, u: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Self {
        let traffic_type = class.map_or(0, |c| c.fields.air_traffic_type);
        let control = crate::world::UnitView::from_world_handle(world, u.key())
            .and_then(|view| view.player_in(world))
            .and_then(|player| ControllerSlot::from_type(traffic_type)?.get(player.player()));
        let home = world.units().key_of_opt(u.complex.home_base);
        let facing = world.units().get_by_handle(home).map_or(0, |b| b.complex.facing);
        Self { transform: u.physical_model.location, control, home, facing, traffic_type }
    }
}

/// The target's position and speed must come from the same resolved
/// complex unit. A simple unit instead uses the centre of its footprint.
#[derive(Default)]
pub struct FlightTarget {
    point: [f32; 3],
    velocity: f32,
}

impl FlightTarget {
    fn read(world: &crate::World, u: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Self {
        if let Some(complex) = u.unit.complex_unit.and_then(|id| world.units().get(id)) {
            let m = &complex.physical_model.location.m;
            return Self { point: [m[0][3], m[1][3], m[2][3]], velocity: complex.complex.velocity };
        }
        let offset = class.map_or(0, |c| c.fields.tile_size) as f32 * 0.5;
        let [x, y] = u.rts.tile_or_far().map(|v| offset + v as f32);
        Self { point: [x, y, 0.], velocity: 0. }
    }
    fn moving(&self) -> bool {
        self.velocity.abs() > 0.0001
    }
}

/// The dispatch class supplies the projectile, while speed and scale
/// belong to the individual plane. Resolve these before the drop search.
pub struct BombLaunch {
    transform: GeTransformation,
    offset: [f32; 3],
    gravity: f32,
    speed: f32,
    scale: f32,
    attack: bool,
}

impl BombLaunch {
    pub(super) fn read(world: &crate::World, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Self {
        let aircraft = super::rec::unit_in(world, unit);
        let goal = aircraft.and_then(|u| u.complex.goal_state).and_then(|id| world.goals().get(id));
        let projectile = world.unit_classes().by_handle(class).and_then(|c| world.class(c.links.projectile_class?));
        let stats = aircraft.and_then(|u| world.upgrade(u.unit.stats));
        Self {
            transform: aircraft.map_or(GeTransformation::IDENTITY, |u| u.physical_model.location),
            offset: [0., 0., 0.5],
            gravity: projectile.map_or(0., |c| c.fields.acceleration),
            speed: stats.map_or(0., |s| s.fields.launch_speed),
            scale: stats.map_or(0., |s| s.fields.scale),
            attack: goal.is_some_and(|g| g.kind == K::kGoalAttackUnit),
        }
    }
}

#[derive(Clone, Copy)]
pub enum AirportChoice {
    Holding,
    Takeoff,
}

/// The first slot, even when no slot matches the plane's container,
/// permits a takeoff attempt. Only stop scanning for a home link change.
/// A destructor may have changed the controller or the current container
/// when the next call resumes.
struct AirportScan {
    choice: AirportChoice,
    index: u32,
    done: bool,
}

impl AirportScan {
    fn new(choice: AirportChoice) -> Self {
        Self { choice, index: 0, done: false }
    }
    fn select(
        &mut self,
        mut slot: impl FnMut(u32) -> Option<(Option<UnitHandle>, Option<UnitHandle>)>,
    ) -> Option<Option<UnitHandle>> {
        while !self.done {
            let Some((base, container)) = slot(self.index) else {
                self.done = true;
                return None;
            };
            self.index += 1;
            if matches!(self.choice, AirportChoice::Holding) || (self.index == 1 && container.is_none()) {
                self.done = true;
                return Some(base);
            }
            if container == base {
                return Some(base);
            }
        }
        None
    }
}

/// Snapshot taken after the drop-location callback has selected the actual target.
#[derive(Default)]
pub struct AttackProfile {
    range: f32,
    area: f32,
    moving: bool,
    ammunition: u32,
}

pub trait UcaRust: UcHost {
    fn flight_order(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        retained: Option<Option<GoalId>>,
        sim_world: &crate::World,
    ) -> FlightOrder;
    fn explore_center(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> [f32; 3];
    fn start_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World);
    fn step_goal(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn traffic_type(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
        self.airfield(unit, sim_world).traffic_type
    }
    fn goal_location(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> [f32; 3];
    fn destination(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        target: &mut [f32; 3],
        sim_world: &mut crate::World,
    );
    fn drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        target: &mut [f32; 3],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    #[cfg(test)]
    fn tile_xy(&mut self, unit: Option<UnitHandle>) -> [i32; 2];

    #[cfg(test)]
    fn landing_point(&mut self, unit: Option<UnitHandle>, target: &mut [f32; 3]);
    fn airfield(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Airfield;
    fn remove_plane(&mut self, field: Airfield, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn load_at_home(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn set_home(&mut self, unit: Option<UnitHandle>, airport: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn take_off_carrier(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>);
    fn nearest_airport(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle>;
    fn home(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.airfield(unit, sim_world).home
    }
    #[cfg(not(test))]
    fn secondary_target(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    ) -> Option<(Option<GoalId>, Option<Option<UnitHandle>>)>;
    #[cfg(test)]
    fn nearby_target(&mut self, unit: Option<UnitHandle>, tile: [i32; 2], radius: f32) -> Option<UnitHandle>;
    fn set_attack_target(&mut self, goal: Option<GoalId>, enemy: Option<UnitHandle>, sim_world: &mut crate::World);
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn new_location(&mut self, target: [f32; 3], flag: bool, sim_world: &mut crate::World) -> GoalId;
    fn set_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, sim_world: &mut crate::World);
    fn goal_action(&mut self, goal: GoalId, sim_world: &mut crate::World) -> EEUnitActionID;
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn assign_airport(
        &mut self,
        control: Option<AtcId>,
        unit: Option<UnitHandle>,
        choice: AirportChoice,
        sim_world: &mut crate::World,
    ) -> bool;
    fn kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn return_to_airport(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn take_off_runway(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, dir: (i32, i32));
    fn refuel(&mut self, unit: Option<UnitHandle>, class: Option<UnitClassHandle>, sim_world: &mut crate::World);
    fn takeoff_animation(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    fn update_flight_height(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn install_holding(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        position: [f32; 3],
        sim_world: &mut crate::World,
    );
    fn queue_landing(&mut self, field: Airfield, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> i32;
    fn attack_ground(&mut self, unit: Option<UnitHandle>, target: [f32; 3], flag: bool, sim_world: &mut crate::World);
    fn attack_profile(
        &mut self,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> AttackProfile;
    fn hit_distance_squared(
        &mut self,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> f32;
    #[cfg(test)]
    fn drop_path(&mut self, unit: Option<UnitHandle>);
    fn install_return(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<([f32; 3], FlightOrder)>;
    fn spin_on_death(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        animal: bool,
        sim_world: &mut crate::World,
    );
    /// `ee_units_mv_path_toward(unit, from, to, snap)`
    fn path_toward(
        &mut self,
        unit: Option<UnitHandle>,
        from: [f32; 3],
        to: [f32; 3],
        snap: bool,
        sim_world: &mut crate::World,
    );
    /// `ee_units_mv_add_waypoint_at(unit, x, y, z, snap)`
    #[cfg(test)]
    fn add_waypoint_at(&mut self, unit: Option<UnitHandle>, p: [f32; 3], snap: bool);
    /// `ee_units_uu_aim_point(unit, target, out)`
    #[cfg(test)]
    fn aim_point(&mut self, unit: Option<UnitHandle>, target: [f32; 3]) -> [f32; 3];
}

/// `FlyToGoal(point, unit)`: a path from the point to the goal's location at cruising height (an explore goal
/// without a target picks a new area first), the landing point found first.
pub fn fly_to_goal<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    from: [f32; 3],
    sim_world: &mut crate::World,
) {
    let order = h.flight_order((class, unit), None, sim_world);
    follow_order(h, UnitQueries { unit, class }, from, order, sim_world);
}

fn follow_order<H: UcaRust + ?Sized>(
    h: &mut H,
    actor: UnitQueries,
    from: [f32; 3],
    order: FlightOrder,
    sim_world: &mut crate::World,
) {
    let UnitQueries { unit, class } = actor;
    let mut target = [0.; 3];
    let FlightOrder { goal, kind, projectile, point, target_tile, .. } = order;
    if kind == Some(K::kGoalLocation) || kind == Some(K::kGoalHealUnit) || kind == Some(K::kGoalAttackGround) {
        target = point;
    } else if kind == Some(K::kGoalPatrol) {
        let [x, y] = target_tile.unwrap_or([EeUnitsRtsUnitFields::OFF_MAP; 2]);
        target = [x as f32 + 0.5, y as f32 + 0.5, 0.];
    } else if kind == Some(K::kGoalExplore) {
        target = h.explore_center(goal, sim_world);
        if target[0] <= 0.5 && target[1] <= 0.5 {
            h.start_action(unit, EEUnitActionID::kActionFindUnexploredArea, sim_world);
            h.step_goal(goal, unit, sim_world);
            target = h.explore_center(goal, sim_world);
            let action = if matches!(h.traffic_type(unit, sim_world), 2 | 4) {
                EEUnitActionID::kActionContinueToTaxi
            } else {
                EEUnitActionID::kActionTakeoff
            };
            h.start_action(unit, action, sim_world);
        }
    } else if kind == Some(K::kGoalUnloadTransport) {
        target = h.goal_location(goal, sim_world);
    } else {
        if projectile {
            h.drop_location(unit, &mut target, sim_world);
        } else if kind == Some(K::kGoalAttackUnit) {
            target = point;
        }
    }
    #[cfg(not(test))]
    super::cls_move_host::RoutePlan::Approach {
        class,
        altitude: super::landing::Altitude::Cruise,
        from,
        target,
        snap: true,
    }
    .apply(h.action_owner(), unit, sim_world);
    #[cfg(test)]
    {
        target[2] = h.class_profile(class, sim_world).cruise;
        h.landing_point(unit, &mut target);
    }
    #[cfg(test)]
    h.path_toward(unit, from, target, true, sim_world);
}

#[cfg(not(test))]
pub(crate) fn approach_carrier<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    landing: bool,
    sim_world: &mut crate::World,
) {
    super::cls_move_host::RoutePlan::Airfield(class, super::ucn_noted::Flight::CarrierApproach(landing)).apply(
        h.action_owner(),
        unit,
        sim_world,
    );
}
pub(crate) fn board_carrier<H: UcaRust + ?Sized>(
    h: &mut H,
    (_, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    let field = h.airfield(unit, sim_world);
    h.remove_plane(field, unit, sim_world);
    h.load_at_home(unit, sim_world);
    h.set_home(unit, None, sim_world);
    #[cfg(not(test))]
    super::dop_records::RecordUpdate::commit_in(super::goals::OrdersAfterRefuel, h.action_owner(), unit, sim_world);
    h.edit_unit(unit, UnitEdit::Commandable(true), sim_world);
    h.edit_unit(unit, UnitEdit::FlightHeight(0.), sim_world);
}
#[cfg(not(test))]
pub(crate) fn take_off_from_carrier<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    super::cls_move_host::RoutePlan::Airfield(class, super::ucn_noted::Flight::CarrierTakeoff).apply(
        h.action_owner(),
        unit,
        sim_world,
    );
}
pub(crate) fn find_nearest_airport<H: UcaRust + ?Sized>(
    h: &mut H,
    (_, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &crate::World,
) -> Option<UnitHandle> {
    h.nearest_airport(unit, sim_world)
}
pub(crate) fn set_home_base_found<H: UcaRust + ?Sized>(
    h: &mut H,
    (_, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    airport: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.set_home(unit, airport, sim_world)
}
#[cfg(not(test))]
pub(crate) fn approach_landing<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    landing: bool,
    sim_world: &mut crate::World,
) {
    super::cls_move_host::RoutePlan::Airfield(class, super::ucn_noted::Flight::Approach(landing)).apply(
        h.action_owner(),
        unit,
        sim_world,
    );
}
pub(crate) fn choose_secondary_target<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    secondary_target(h, class, unit, sim_world);
}
pub(super) fn assign_takeoff<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    control: Option<AtcId>,
    sim_world: &mut crate::World,
) {
    if h.assign_airport(control, unit, AirportChoice::Takeoff, sim_world) {
        h.return_to_airport(class, unit, sim_world);
    } else {
        h.kill(unit, sim_world);
    }
}

pub(crate) fn takeoff<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::cls_move_host::RoutePlan::Airfield(class, super::ucn_noted::Flight::Takeoff).apply(
        h.action_owner(),
        unit,
        sim_world,
    );
    #[cfg(test)]
    match h.airfield(unit, sim_world).route(false) {
        FlightRoute::Assign(control) => assign_takeoff(h, (class, unit), control, sim_world),
        FlightRoute::Runway(dir) => h.take_off_runway(class, unit, dir),
        FlightRoute::Carrier => h.take_off_carrier(class, unit),
    }
    // The goal, assignment or kill may have replaced the home base.
    if h.home(unit, sim_world).is_none() {
        return;
    }
    h.refuel(unit, class, sim_world);
    h.takeoff_animation(unit, sim_world);
    h.update_flight_height(class, unit, sim_world);
}
#[cfg(not(test))]
pub(crate) fn queue_landing<H: UcaRust + ?Sized>(
    h: &mut H,
    (_, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) -> i32 {
    let field = h.airfield(unit, sim_world);
    h.queue_landing(field, unit, sim_world)
}
pub(crate) fn bomber_ground_goal<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    let goal = h.flight_order((class, unit), None, sim_world).goal;
    let mut target = [0.; 3];
    h.drop_location(unit, &mut target, sim_world);
    let flag = h.flight_order((class, unit), Some(goal), sim_world).flag;
    h.attack_ground(unit, target, flag, sim_world);
}
#[cfg(not(test))]
pub(crate) fn initial_attack_height<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    h.edit_unit(unit, UnitEdit::RaiseToCruise(class), sim_world)
}
#[cfg(not(test))]
pub(crate) fn contact_here<H: UcaRust + ?Sized>(
    h: &mut H,
    (_, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    h.edit_unit(unit, UnitEdit::StartContact, sim_world);
}
#[cfg(not(test))]
pub(crate) fn landable_path<H: UcaRust + ?Sized>(
    h: &mut H,
    (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    let FlightOrder { goal, kind, origin: position, .. } = h.flight_order((class, unit), None, sim_world);
    let mut target = [0.0f32; 3];
    if kind == Some(K::kGoalAttackUnit) {
        let enemy = h.drop_location(unit, &mut target, sim_world);
        let AttackProfile { range, moving, .. } = h.attack_profile(unit, enemy, sim_world);
        if moving && h.hit_distance_squared(unit, enemy, sim_world) > range * range {
            h.destination(unit, goal, &mut target, sim_world);
        }
    } else {
        h.destination(unit, goal, &mut target, sim_world);
        let after = h.flight_order((class, unit), Some(goal), sim_world);
        if after.kind == Some(K::kGoalExplore) {
            target[2] = after.cruise;
        }
    }
    h.path_toward(unit, position, target, true, sim_world);
}
pub(crate) fn death_roll<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    animal: bool,
    sim_world: &mut crate::World,
) {
    h.spin_on_death(class, unit, animal, sim_world);
}

/// Aircraft bank with their own turn speed. A helicopter uses formation
/// motion and can disable roll entirely.
fn death_spin(
    mut velocity: GeOrientation,
    model: Option<super::pm::Kind>,
    animal: bool,
    turn_speed: f32,
    motion: super::pm::MotionSample,
) -> UnitEdit {
    use super::{pm::Kind, pm_air};
    let bank = || pm_air::bank_for_turn(velocity.yaw, turn_speed, motion.max_roll);
    let roll = match model {
        Some(Kind::Airplane | Kind::AirAnimal) => Some(bank()),
        Some(Kind::SeaAnimal) if animal => Some(bank()),
        Some(Kind::Helicopter) if animal => Some(pm_air::heli_compute_roll(motion, velocity.yaw)),
        Some(_) if animal => Some(0.),
        _ => None,
    };
    velocity.roll = velocity.yaw;
    UnitEdit::DeathSpin { roll, velocity }
}

/// SECONDARY_TARGET: an enemy near the attack target (or the unit when the target is off the map) when the unit may
/// target enemies; else a move to the target's tile at cruising height, or no goal.
fn secondary_target<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    let Some((goal, enemy)) = h.secondary_target((class, unit), sim_world) else {
        return;
    };
    #[cfg(test)]
    let (goal, enemy) = {
        let order = h.flight_order((class, unit), None, sim_world);
        let Some(tile) = order.secondary_tile() else { return };
        (order.goal, tile.map(|tile| h.nearby_target(unit, tile, 3.)))
    };
    let Some(enemy) = enemy else {
        h.clear_goals(unit, sim_world);
        return;
    };
    // The search may change both the attack order and the aircraft's behavior.
    let FlightOrder { target_tile, flag, cruise, targets_enemies, .. } =
        h.flight_order((class, unit), Some(goal), sim_world);
    if enemy.is_some() && targets_enemies {
        h.set_attack_target(goal, enemy, sim_world);
        return;
    }
    let Some([tx, ty]) = target_tile else {
        h.clear_goals(unit, sim_world);
        return;
    };
    let moving = UcaRust::new_location(h, [tx as f32 + 0.5, ty as f32 + 0.5, cruise], flag, sim_world);
    h.set_goal(unit, moving, sim_world);
    let action = h.goal_action(moving, sim_world);
    h.start_action(unit, action, sim_world);
    h.action_changed(class, unit, sim_world);
}

/// `LandableUnitCreated(unit)`: the plane's weight on its air traffic control, on the ground.
#[cfg(not(test))]
pub(super) fn landable_created(
    h: &mut crate::units::uc_body::game::SessionGame<'_>,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    base_unit_created(&mut *h, class, unit, sim_world);
    use crate::units::eu_more::UnitRecords;
    h.records.records(
        |world| {
            if let Some(unit) = unit {
                crate::units::atc::register_plane_weight(world, unit);
            }
            let _ = UnitEdit::FlightHeight(0.).apply_in(world, unit);
        },
        sim_world,
    );
}

/// `AirAnimalUnitCreated(unit)`: on the ground (height 0).
pub fn air_animal_created<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    base_unit_created(&mut *h, class, unit, sim_world);
    h.edit_unit(unit, UnitEdit::FlightHeight(0.), sim_world);
}

/// `IsBombOnTarget(unit)`: whether a bomb dropped now lands within reach of the attack target along its ballistic
/// arc (reach: half the area effect for the last bomb on a moving target, else 0.25 for the last bomb or none).
pub(super) fn bomb_on_target<H: UcaRust + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    launch: BombLaunch,
    sim_world: &mut crate::World,
) -> bool {
    let BombLaunch { transform: mut t, mut offset, attack, gravity, speed, scale } = launch;
    if !attack {
        return false;
    }
    for v in &mut offset {
        *v *= scale;
    }
    let mut start = t.apply_point(Ge3DPoint { x: offset[0], y: offset[1], z: offset[2] });
    let mut target = [0.0f32; 3];
    let enemy = h.drop_location(unit, &mut target, sim_world);
    let target = Ge3DPoint { x: target[0], y: target[1], z: target[2] };
    let AttackProfile { area: mut reach, moving, ammunition, .. } = h.attack_profile(unit, enemy, sim_world);
    if moving && reach > 0.5 {
        if ammunition == 1 {
            reach *= 0.5;
        } else if reach == 0.0 {
            reach = 0.25;
        }
    } else if ammunition == 1 || reach == 0.0 {
        reach = 0.25;
    }
    let mut velocity = GeVector { x: 0.0, y: 1.0, z: 0.0 };
    let mut heading = t.apply_vector(velocity);
    if heading.z > 0.0 {
        heading.z = 0.0;
    }
    let b = -(heading.z * speed);
    let half = gravity * 0.5;
    let discriminant = b * b - (target.z - start.z) * half * 4.0;
    // the original's `if (theDiscriminant >= 0.0f)` (a NaN fails)
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(discriminant >= 0.0) {
        return false;
    }
    let root = sqrt(discriminant);
    let other = (-b - root) / (half + half);
    let mut time = (root - b) / (half + half);
    if other > time {
        time = other;
    }
    let yaw = um_arctan2(-heading.x, heading.y);
    let angle = um_arccos(-heading.z) - HALF_PI;
    velocity.y = um_cos(angle) * time * speed;
    velocity.z = heading.z * time * speed - time * time * gravity * 0.5;
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    let heading = t.apply_vector(velocity);
    start.x += heading.x;
    start.y += heading.y;
    start.z += heading.z;
    reach * reach >= start.distance_to_squared(target)
}

pub(crate) struct CarrierLoad {
    player: PlayerId,
    class: Option<UnitClassHandle>,
    cargo: i32,
    capacity: i32,
}
impl CarrierLoad {
    pub(super) fn read(world: &crate::World, unit: Option<UnitHandle>, player: Option<PlayerId>) -> Self {
        let target = (crate::units::unit_queries::UnitQueries { unit, class: None }).resolve(world);
        let player = player.or_else(|| target.owner().map(crate::world::Player::player_id)).unwrap_or(PlayerId::GAIA);
        let kind = crate::units::tech_cases::carrier_fighter(target.world, player).unwrap_or(CARRIER_DEFAULT_CLASS);
        let class = target.world.unit_classes().handle_at(kind.index());
        let cargo = target.unit().map_or(0, |u| u.complex.cargo.len() as i32);
        let capacity =
            target.unit().and_then(|u| world.class(u.unit.unit_class?)).map_or(0, |c| c.fields.transport_capacity);
        Self { player, class, cargo, capacity }
    }
}

/// Operations that may re-enter the simulation during aircraft creation.
pub(crate) trait Carrier {
    fn capacity(&self, carrier: Option<UnitHandle>, sim_world: &crate::World) -> i32;
    fn create_fighter(
        &mut self,
        carrier: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        at: GeTransformation,
        player: PlayerId,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn embark(&mut self, carrier: Option<UnitHandle>, aircraft: Option<UnitHandle>, sim_world: &mut crate::World);
}

/// Choose the highest-priority available fighter, falling back to the original class.
pub(crate) fn carrier_aircraft(
    h: &mut impl Carrier,
    unit: Option<UnitHandle>,
    plan: CarrierLoad,
    sim_world: &mut crate::World,
) {
    let CarrierLoad { player: id, class, cargo: mut i, mut capacity } = plan;
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = -10000.;
    t.m[1][3] = -10000.;
    while i < capacity {
        let aircraft = h.create_fighter(unit, class, t, id, sim_world);
        h.embark(unit, aircraft, sim_world);
        i = i.wrapping_add(1);
        capacity = h.capacity(unit, sim_world);
    }
}

/// The script, plane and tile lookup belong to the world before transfer.
/// Conversion can replace the original plane.
struct DeparturePlan {
    tile: [i32; 2],
}

impl DeparturePlan {
    fn project(position: [f32; 2], on_map: impl FnOnce([i32; 2]) -> bool) -> Self {
        let mut direction = GeVector { x: position[0], y: position[1], z: 0. };
        direction.normalize();
        let xy = [floor(direction.x * 1000.0) as i32, floor(direction.y * 1000.0) as i32];
        // (a map that reaches this far: further out still)
        Self { tile: if on_map(xy) { [EeUnitsRtsUnitFields::OFF_MAP; 2] } else { xy } }
    }

    #[cfg(not(test))]
    fn read(world: &crate::World, plane: &crate::world::Unit) -> Option<Self> {
        if crate::units::script::registered_command(world, plane.complex.command)
            != Some(EEUnitActionID::kActionSendParatrooperPlaneOffMap)
        {
            return None;
        }
        let location = &plane.physical_model.location.m;
        Some(Self::project([location[0][3], location[1][3]], |[x, y]| {
            let published = crate::world::WorldView::from_world(world).and_then(|v| v.map());
            // Departure accepts the active terrain when the map has
            // not yet been published, but rejects a different published map.
            world
                .map()
                .filter(|map| published.is_none_or(|v| v.key() == map.key()))
                .is_some_and(|map| map.tile(i64::from(x), i64::from(y)).is_some())
        }))
    }
}

/// `FlyOffMap(unit)`: the leaving plane handed to player 0, fuelled for 1000 s and flown out 1000 tiles along its
/// direction from the map origin.
fn fly_off_map<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    plane: Option<UnitHandle>,
    DeparturePlan { tile: [x, y] }: DeparturePlan,
    sim_world: &mut crate::World,
) {
    h.edit_unit(plane, UnitEdit::FlightTime(1_000_000), sim_world);
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let goal = UcaRust::new_location(h, [fx, fy, 0.], true, sim_world);
    #[cfg(not(test))]
    super::cls_move_host::RoutePlan::FlyOff { class, point: [fx, fy] }.apply(h.action_owner(), plane, sim_world);
    #[cfg(test)]
    {
        h.drop_path(plane);
        let cruise = h.class_profile(class, sim_world).cruise;
        h.add_waypoint_at(plane, [fx, fy, cruise], true);
    }
    h.set_goal(plane, goal, sim_world);
    h.start_unit_action(plane, EEUnitActionID::kActionFly, sim_world);
    h.unit_action_changed(plane, sim_world);
}

/// `AirAnimalReturnToAirport(unit)`: lands the animal like a plane, two waypoints ahead (on the ground, then at 3/4
/// of cruise altitude) and a flight there; true.
pub fn air_animal_return<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    if unit.is_none() {
        return true;
    }
    if let Some((from, order)) = h.install_return(class, unit, sim_world) {
        follow_order(h, UnitQueries { unit, class }, from, order, sim_world);
    }
    true
}

fn return_points(t: GeTransformation, ground: f32, cruise: f32) -> [[f32; 3]; 2] {
    let first = t.apply_point(Ge3DPoint::new(0., 3., 0.));
    let last = t.apply_point(Ge3DPoint::new(0., 7., 0.));
    let mut height = cruise * 0.75;
    if ground > height {
        height += ground;
    }
    [[first.x, first.y, ground], [last.x, last.y, height]]
}

/// `EEAirAnimalPathToGoal(class, unit)`: the path to the goal when preparing to move.
pub fn air_animal_path<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let mut target = [0.0f32; 3];
    let FlightOrder { goal, kind, origin: position, .. } = h.flight_order((class, unit), None, sim_world);
    if kind == Some(K::kGoalAttackUnit) {
        let enemy = h.drop_location(unit, &mut target, sim_world);
        let range = h.attack_profile(unit, enemy, sim_world).range;
        if h.hit_distance_squared(unit, enemy, sim_world) > range * range {
            h.destination(unit, goal, &mut target, sim_world);
        }
    } else {
        h.destination(unit, goal, &mut target, sim_world);
    }
    let after = h.flight_order((class, unit), Some(goal), sim_world);
    if after.kind == Some(K::kGoalExplore) {
        target[2] = after.cruise;
    }
    h.path_toward(unit, position, target, true, sim_world);
}

/// `EEAirAnimalDeathRoll(class, unit)`: the dying spin.
pub fn air_animal_death_roll<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    death_roll(h, class, unit, true, sim_world);
}

/// `EEPlanetSpaceshipHoldingPattern(class, unit)`: the holding pattern over the home airport (dies without one).
pub fn spaceship_holding<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let field = h.airfield(unit, sim_world);
    let atc = field.control;
    let m = &field.transform.m;
    let position = [m[0][3], m[1][3], m[2][3]];
    if field.home.is_none() && !h.assign_airport(atc, unit, AirportChoice::Holding, sim_world) {
        h.kill(unit, sim_world);
    }
    h.install_holding(class, unit, position, sim_world);
}

/// `EEHelicopterPathToGoal(class, unit)`: the path to the goal when preparing to move (an attack aims at the drop
/// location), the landing point found first.
pub fn helicopter_path<H: UcaRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    super::uc_rest::Helicopter::Gunship.approach(h, class, unit, sim_world);
    #[cfg(test)]
    let (position, target) = {
        let mut target = [0.0f32; 3];
        let FlightOrder { goal, kind, origin: position, .. } = h.flight_order((class, unit), None, sim_world);
        if kind == Some(K::kGoalAttackUnit) {
            let mut enemy = [0.0f32; 3];
            h.drop_location(unit, &mut enemy, sim_world);
            target = h.aim_point(unit, enemy);
        } else {
            h.destination(unit, goal, &mut target, sim_world);
        }
        let after = h.flight_order((class, unit), Some(goal), sim_world);
        if after.kind == Some(K::kGoalExplore) {
            target[2] = after.cruise;
        }
        h.landing_point(unit, &mut target);
        (position, target)
    };
    #[cfg(test)]
    h.path_toward(unit, position, target, false, sim_world);
}

/// Follow owned part IDs without releasing the arena between the read and write.
pub(super) fn set_opacity(units: &mut crate::world::unit::Units, unit: Option<UnitHandle>, value: f32) {
    let mut next = units.id_of_handle(unit);
    while let Some(part) = next.and_then(|id| units.get_mut(id)) {
        if part.complex.opacity == value {
            break;
        }
        part.complex.opacity = value;
        next = part.complex.next_part;
    }
}

#[cfg(not(test))]
#[path = "uca_flight.rs"]
mod flight;

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::uc_body::game::Game;
    impl Carrier for crate::units::uc_body::game::SessionGame<'_> {
        fn capacity(&self, carrier: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
            crate::units::rec::with_unit_class_in(
                self.records.owner,
                carrier,
                |_, class| class.fields.transport_capacity,
                sim_world,
            )
            .unwrap_or_default()
        }
        fn create_fighter(
            &mut self,
            carrier: Option<UnitHandle>,
            class: Option<UnitClassHandle>,
            at: GeTransformation,
            player: PlayerId,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            crate::units::uck_dispatch::game::create_unit_at(
                self.records.owner,
                class,
                carrier,
                Some(at.m),
                player,
                false,
                sim_world,
            )
        }
        fn embark(&mut self, carrier: Option<UnitHandle>, aircraft: Option<UnitHandle>, sim_world: &mut crate::World) {
            crate::units::cu_cargo::load_fighter(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                carrier,
                aircraft,
                sim_world,
            );
        }
    }

    /// Position and executable command come from the same live plane.
    pub(crate) fn depart(queries: crate::units::unit_queries::ActionQueries<'_>, sim_world: &mut crate::World) {
        if let Some(plan) = queries.inspect_link(|world, plane| DeparturePlan::read(world, plane?), sim_world) {
            let plane = crate::units::uu_body::game::convert(
                queries.owner,
                queries.unit,
                crate::ids::PlayerId::GAIA,
                false,
                sim_world,
            );
            fly_off_map(&mut Game::for_owner(queries.owner), queries.class, plane, plan, sim_world);
        }
    }
}

#[cfg(test)]
#[path = "uca_air_tests.rs"]
mod tests;

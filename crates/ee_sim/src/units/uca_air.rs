//! Aircraft and spaceship paths, landings, weapons and carrier loading.
//! Flight operations use a typed host so no world borrow spans a goal or animation callback.
use crate::ids::AtcId;
use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::actions::*;
use crate::units::cls_air::runway_direction;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation, GeVector};
use ee_base::math::um::{floor, sqrt, um_arccos, um_arctan2, um_cos};

const ACTION_TAKEOFF: i32 = 1000;
const ACTION_CONTINUE_TO_TAXI: i32 = 1003;
const ACTION_FLY: i64 = 1006;
const ACTION_FIND_UNEXPLORED_AREA: i32 = 11002;
/// "no tile" (`-10000`)
const NO_TILE: i32 = -10000;
/// the carrier's default aircraft class (no fighter tech)
const CARRIER_DEFAULT_CLASS: usize = 0x1f;
/// `1.5707964f`
const HALF_PI: f32 = 1.570_796_4;

/// The Rust a body calls (cls_move.rs's path and waypoint, the unit utilities' aim point).
pub trait UcaRust: UcHost {
    fn goal(&mut self, unit: u64) -> u64;
    fn goal_kind(&mut self, goal: u64) -> u8;
    fn patrol_tile(&mut self, goal: u64) -> [i32; 2];
    fn location_point(&mut self, goal: u64) -> [f32; 3];
    fn explore_center(&mut self, goal: u64) -> [f32; 3];
    fn start_action(&mut self, unit: u64, action: i32);
    fn step_goal(&mut self, goal: u64, unit: u64);
    fn traffic_type(&mut self, unit: u64) -> i32;
    fn ground_target(&mut self, goal: u64) -> [f32; 3];
    fn goal_location(&mut self, goal: u64) -> [f32; 3];
    fn destination(&mut self, unit: u64, goal: u64, target: &mut [f32; 3]);
    fn attack_target(&mut self, goal: u64) -> u64;
    fn complex(&mut self, unit: u64) -> u64;
    fn has_projectile(&mut self, unit: u64) -> bool;
    fn drop_location(&mut self, unit: u64, target: &mut [f32; 3]) -> u64;
    fn location(&mut self, unit: u64) -> [f32; 3];
    fn footprint(&mut self, unit: u64) -> ([i32; 2], i32);
    fn tile_xy(&mut self, unit: u64) -> [i32; 2];
    fn cruise(&mut self, class: u64) -> f32;
    fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]);
    fn map_tile(&mut self, xy: [i32; 2]) -> u64;
    fn closest_tile(&mut self, at: [f32; 3]) -> u64;
    fn tile_height(&mut self, tile: u64) -> f32;
    fn approach_carrier(&mut self, class: u64, unit: u64, steep: bool);
    fn traffic(&mut self, unit: u64) -> Option<AtcId>;
    fn remove_plane(&mut self, control: Option<AtcId>, unit: u64);
    fn load_at_home(&mut self, unit: u64);
    fn set_home(&mut self, unit: u64, airport: u64);
    fn take_off_carrier(&mut self, class: u64, unit: u64);
    fn nearest_airport(&mut self, control: Option<AtcId>, unit: u64) -> u64;
    fn home(&mut self, unit: u64) -> u64;
    fn home_facing(&mut self, unit: u64) -> u32;
    fn approach_runway(&mut self, class: u64, unit: u64, dir: (i32, i32));
    fn targets_enemies(&mut self, unit: u64) -> bool;
    fn nearby_target(&mut self, unit: u64, tile: [i32; 2], radius: f32) -> u64;
    fn set_attack_target(&mut self, goal: u64, enemy: u64);
    fn clear_goals(&mut self, unit: u64);
    fn goal_flag(&mut self, goal: u64) -> bool;
    fn new_location(&mut self, target: [f32; 3], flag: bool) -> u64;
    fn set_goal(&mut self, unit: u64, goal: u64);
    fn goal_action(&mut self, goal: u64) -> i32;
    fn action_changed(&mut self, class: u64, unit: u64);
    fn airport_slot(&mut self, control: Option<AtcId>, index: u32) -> Option<u64>;
    fn kill(&mut self, unit: u64);
    fn container(&mut self, unit: u64) -> u64;
    fn return_to_airport(&mut self, class: u64, unit: u64);
    fn take_off_runway(&mut self, class: u64, unit: u64, dir: (i32, i32));
    fn refuel(&mut self, unit: u64, class: u64);
    fn takeoff_animation(&mut self, unit: u64);
    fn waypoint(&mut self, unit: u64) -> Option<[f32; 3]>;
    fn height_at(&mut self, class: u64, unit: u64, point: [f32; 3]) -> f32;
    fn queue_landing(&mut self, control: Option<AtcId>, unit: u64) -> i32;
    fn attack_ground(&mut self, unit: u64, target: [f32; 3], flag: bool);
    fn velocity(&mut self, unit: u64) -> f32;
    fn range(&mut self, unit: u64) -> f32;
    fn hit_distance_squared(&mut self, unit: u64, enemy: u64) -> f32;
    fn add_weight(&mut self, unit: u64);
    fn transform(&mut self, unit: u64) -> GeTransformation;
    fn bomb_offset(&mut self, unit: u64) -> [f32; 3];
    fn gravity(&mut self, class: u64) -> f32;
    fn launch_speed(&mut self, unit: u64) -> f32;
    fn stats_scale(&mut self, unit: u64) -> f32;
    fn area_effect(&mut self, unit: u64) -> f32;
    fn ammunition(&mut self, unit: u64) -> u32;
    fn drop_path(&mut self, unit: u64);
    fn ground_under(&mut self, unit: u64) -> f32;

    fn physics_model(&self, class: u64) -> Option<i32>;
    fn angular_velocity(&self, unit: u64) -> GeOrientation;
    fn compute_roll(&mut self, model: i32, unit: u64, yaw: f32) -> f32;
    /// `ee_units_mv_path_toward(unit, from, to, snap)`
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool);
    /// `ee_units_mv_add_waypoint_at(unit, x, y, z, snap)`
    fn add_waypoint_at(&mut self, unit: u64, p: [f32; 3], snap: bool);
    /// `ee_units_uu_aim_point(unit, target, out)`
    fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3];
}

/// `FlyToGoal(point, unit)`: a path from the point to the goal's location at cruising height (an explore goal
/// without a target picks a new area first), the landing point found first.
pub fn fly_to_goal<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64, from: [f32; 3]) {
    let mut target = [0.; 3];
    let goal = h.goal(unit);
    let kind = h.goal_kind(goal);
    if kind == K::kGoalLocation as u8 || kind == K::kGoalHealUnit as u8 {
        target = h.location_point(goal);
    } else if kind == K::kGoalPatrol as u8 {
        let [x, y] = h.patrol_tile(goal);
        target = [x as f32 + 0.5, y as f32 + 0.5, 0.];
    } else if kind == K::kGoalExplore as u8 {
        target = h.explore_center(goal);
        if target[0] <= 0.5 && target[1] <= 0.5 {
            h.start_action(unit, ACTION_FIND_UNEXPLORED_AREA);
            h.step_goal(goal, unit);
            target = h.explore_center(goal);
            let action = if matches!(h.traffic_type(unit), 2 | 4) { ACTION_CONTINUE_TO_TAXI } else { ACTION_TAKEOFF };
            h.start_action(unit, action);
        }
    } else if kind == K::kGoalAttackGround as u8 {
        target = h.ground_target(goal);
    } else if kind == K::kGoalUnloadTransport as u8 {
        target = h.goal_location(goal);
    } else {
        let attack = if kind == K::kGoalAttackUnit as u8 { goal } else { 0 };
        let enemy = h.attack_target(attack);
        let complex = h.complex(enemy);
        if h.has_projectile(unit) {
            h.drop_location(unit, &mut target);
        } else if complex != 0 {
            target = h.location(complex);
        } else {
            let ([x, y], size) = h.footprint(enemy);
            target = [size as f32 * 0.5 + x as f32, size as f32 * 0.5 + y as f32, 0.];
        }
    }
    target[2] = h.cruise(class);
    h.landing_point(unit, &mut target);
    h.path_toward(unit, from, target, true);
}

/// `GetGroundHeight(point, out)`: the ground height under a point (the closest tile's off the map; 0 under water).
pub fn ground_height<H: UcaRust + ?Sized>(h: &mut H, _class: u64, p: [f32; 3]) -> f32 {
    let mut tile = h.map_tile([floor(p[0]) as i32, floor(p[1]) as i32]);
    if tile == 0 {
        tile = h.closest_tile(p);
    }
    let height = h.tile_height(tile);
    if height < 0.0 {
        0.0
    } else {
        height
    }
}

/// `EELandableActionOperation(op, class, unit, a, airport)`: the landing aircraft's `ActionChanged` operations that
/// are more than a call (`airport`: FIND_NEAREST_AIRPORT's result, for SET_HOME_BASE_FOUND).
pub fn landable_op<H: UcaRust + ?Sized>(h: &mut H, op: i32, class: u64, unit: u64, a: i64, airport: &mut u64) -> i64 {
    match op {
        EE_UNITS_ACT_APPROACH_CARRIER => h.approach_carrier(class, unit, a != 0),
        EE_UNITS_ACT_BOARD_CARRIER => {
            let control = h.traffic(unit);
            h.remove_plane(control, unit);
            h.load_at_home(unit);
            h.set_home(unit, 0);
            h.edit_unit(unit, UnitEdit::Commandable(true));
            h.edit_unit(unit, UnitEdit::FlightHeight(0.));
        }
        EE_UNITS_ACT_TAKE_OFF_FROM_CARRIER => h.take_off_carrier(class, unit),
        EE_UNITS_ACT_FIND_NEAREST_AIRPORT => {
            let control = h.traffic(unit);
            *airport = h.nearest_airport(control, unit);
            return i64::from(*airport != 0);
        }
        EE_UNITS_ACT_SET_HOME_BASE_FOUND => h.set_home(unit, *airport),
        EE_UNITS_ACT_APPROACH_LANDING => {
            if matches!(h.traffic_type(unit), 1 | 3) {
                let dir = runway_direction(h.home_facing(unit));
                h.approach_runway(class, unit, dir);
            } else {
                h.approach_carrier(class, unit, a != 0);
            }
        }
        EE_UNITS_ACT_SECONDARY_TARGET => {
            let goal = h.goal(unit);
            secondary_target(h, class, unit, goal);
        }
        EE_UNITS_ACT_TAKEOFF => {
            let control = h.traffic(unit);
            if h.home(unit) == 0 {
                if let Some(first) = h.airport_slot(control, 0) {
                    if h.container(unit) == 0 {
                        h.set_home(unit, first);
                    } else {
                        let mut index = 0;
                        while let Some(base) = h.airport_slot(control, index) {
                            if h.container(unit) == base {
                                h.set_home(unit, base);
                            }
                            index += 1;
                        }
                    }
                    h.return_to_airport(class, unit);
                } else {
                    h.kill(unit);
                }
            } else if matches!(h.traffic_type(unit), 1 | 3) {
                let dir = runway_direction(h.home_facing(unit));
                h.take_off_runway(class, unit, dir);
            } else {
                h.take_off_carrier(class, unit);
            }
            if h.home(unit) == 0 {
                return 0;
            }
            h.refuel(unit, class);
            h.takeoff_animation(unit);
            if let Some(p) = h.waypoint(unit) {
                let height = h.height_at(class, unit, p);
                h.edit_unit(unit, UnitEdit::FlightHeight(height));
            }
        }
        EE_UNITS_ACT_QUEUE_LANDING => {
            let control = h.traffic(unit);
            return i64::from(h.queue_landing(control, unit));
        }
        EE_UNITS_ACT_BOMBER_GROUND_GOAL => {
            let goal = h.goal(unit);
            let mut target = [0.; 3];
            h.drop_location(unit, &mut target);
            let flag = h.goal_flag(goal);
            h.attack_ground(unit, target, flag);
        }
        EE_UNITS_ACT_INITIAL_ATTACK_HEIGHT => h.edit_unit(unit, UnitEdit::RaiseToCruise(class)),
        EE_UNITS_ACT_CONTACT_HERE => {
            let position = h.location(unit);
            h.edit_unit(unit, UnitEdit::StartContact(position));
        }
        EE_UNITS_ACT_LANDABLE_PATH => {
            let position = h.location(unit);
            let goal = h.goal(unit);
            let mut target = [0.0f32; 3];
            if h.goal_kind(goal) == K::kGoalAttackUnit as u8 {
                let enemy = h.drop_location(unit, &mut target);
                let complex = h.complex(enemy);
                if complex != 0 {
                    let velocity = h.velocity(complex);
                    if velocity < -0.0001 || velocity > 0.0001 {
                        let range = h.range(unit);
                        if h.hit_distance_squared(unit, enemy) > range * range {
                            h.destination(unit, goal, &mut target);
                        }
                    }
                }
            } else {
                h.destination(unit, goal, &mut target);
                if h.goal_kind(goal) == K::kGoalExplore as u8 {
                    target[2] = h.cruise(class);
                }
            }
            h.path_toward(unit, position, target, true);
        }
        EE_UNITS_ACT_DEATH_ROLL => death_roll(h, class, unit, false),
        _ => {}
    }
    0
}

fn death_roll<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64, animal: bool) {
    if let Some(model) = h.physics_model(class).filter(|&m| animal || matches!(m, 1 | 10)) {
        let yaw = h.angular_velocity(unit).yaw;
        let roll = h.compute_roll(model, unit, yaw);
        h.edit_unit(unit, UnitEdit::Roll(roll));
    }
    let mut spin = h.angular_velocity(unit);
    spin.roll = spin.yaw;
    h.edit_unit(unit, UnitEdit::AngularVelocity(spin));
}

/// SECONDARY_TARGET: an enemy near the attack target (or the unit when the target is off the map) when the unit may
/// target enemies; else a move to the target's tile at cruising height, or no goal.
fn secondary_target<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64, goal: u64) {
    if goal == 0 || h.goal_kind(goal) != K::kGoalAttackUnit as u8 {
        return;
    }
    let target = h.attack_target(goal);
    if target == 0 {
        h.clear_goals(unit);
        return;
    }
    let mut tile = h.tile_xy(target);
    if tile[0] == NO_TILE {
        tile = h.tile_xy(unit);
    }
    let enemy = h.nearby_target(unit, tile, 3.);
    if enemy != 0 && h.targets_enemies(unit) {
        h.set_attack_target(goal, enemy);
        return;
    }
    // The search can change the attack target.
    let target = h.attack_target(goal);
    let [tx, ty] = h.tile_xy(target);
    if tx == NO_TILE {
        h.clear_goals(unit);
        return;
    }
    let cruise = h.cruise(class);
    let flag = h.goal_flag(goal);
    let moving = h.new_location([tx as f32 + 0.5, ty as f32 + 0.5, cruise], flag);
    h.set_goal(unit, moving);
    let action = h.goal_action(moving);
    h.start_action(unit, action);
    h.action_changed(class, unit);
}

/// `LandableUnitCreated(unit)`: the plane's weight on its air traffic control, on the ground.
pub fn landable_created<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    base_unit_created(&mut *h, class, unit);
    h.add_weight(unit);
    h.edit_unit(unit, UnitEdit::FlightHeight(0.));
}

/// `AirAnimalUnitCreated(unit)`: on the ground (height 0).
pub fn air_animal_created<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    base_unit_created(&mut *h, class, unit);
    h.edit_unit(unit, UnitEdit::FlightHeight(0.));
}

/// `IsBombOnTarget(unit)`: whether a bomb dropped now lands within reach of the attack target along its ballistic
/// arc (reach: half the area effect for the last bomb on a moving target, else 0.25 for the last bomb or none).
pub fn bomb_on_target<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut t = h.transform(unit);
    let mut offset = h.bomb_offset(unit);
    let goal = h.goal(unit);
    let attack = goal != 0 && h.goal_kind(goal) == K::kGoalAttackUnit as u8;
    let gravity = h.gravity(class);
    let speed = h.launch_speed(unit);
    if !attack {
        return false;
    }
    let scale = h.stats_scale(unit);
    for v in &mut offset {
        *v *= scale;
    }
    let mut start = t.apply_point(Ge3DPoint { x: offset[0], y: offset[1], z: offset[2] });
    let mut target = [0.0f32; 3];
    let enemy = h.drop_location(unit, &mut target);
    let target = Ge3DPoint { x: target[0], y: target[1], z: target[2] };
    let mut reach = h.area_effect(unit);
    let complex = if enemy != 0 { h.complex(enemy) } else { 0 };
    let moving = complex != 0 && {
        let v = h.velocity(complex);
        v < -0.0001 || v > 0.0001
    };
    if moving && reach > 0.5 {
        if h.ammunition(unit) == 1 {
            reach *= 0.5;
        } else if reach == 0.0 {
            reach = 0.25;
        }
    } else if h.ammunition(unit) == 1 || reach == 0.0 {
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

/// Operations that may re-enter the simulation during aircraft creation.
pub(crate) trait Carrier {
    fn owner(&self, carrier: u64) -> i32;
    fn fighter(&self, player: i32, priority: usize) -> Option<usize>;
    fn aircraft_class(&self, index: usize) -> u64;
    fn cargo_count(&self, carrier: u64) -> i32;
    fn capacity(&self, carrier: u64) -> i32;
    fn create_fighter(&mut self, carrier: u64, class: u64, at: GeTransformation, player: i32) -> u64;
    fn embark(&mut self, carrier: u64, aircraft: u64);
}

/// Choose the highest-priority available fighter, falling back to the original class.
pub(crate) fn carrier_aircraft(h: &mut impl Carrier, unit: u64, player: i32) {
    let id = if player == -1 { h.owner(unit) } else { player };
    let kind = (0..3).find_map(|priority| h.fighter(id, priority)).unwrap_or(CARRIER_DEFAULT_CLASS);
    let class = h.aircraft_class(kind);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = -10000.;
    t.m[1][3] = -10000.;
    let mut i = h.cargo_count(unit);
    while i < h.capacity(unit) {
        let aircraft = h.create_fighter(unit, class, t, id);
        h.embark(unit, aircraft);
        i = i.wrapping_add(1);
    }
}

/// `FlyOffMap(unit)`: the leaving plane handed to player 0, fuelled for 1000 s and flown out 1000 tiles along its
/// direction from the map origin.
fn fly_off_map<H: UcaRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    position: [f32; 2],
    instruction: crate::units::script::AircraftDeparture,
) {
    let mut direction = GeVector { x: position[0], y: position[1], z: 0.0 };
    direction.normalize();
    let mut x = floor(direction.x * instruction.distance) as i32;
    let mut y = floor(direction.y * instruction.distance) as i32;
    if h.map_tile([x, y]) != 0 {
        x = NO_TILE;
        y = NO_TILE;
    }
    let plane = (instruction.transfer_to_neutral)(unit);
    h.edit_unit(plane, UnitEdit::FlightTime(instruction.flight_time_ms as i32));
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let goal = h.new_location([fx, fy, 0.], true);
    h.drop_path(plane);
    let cruise = h.cruise(class);
    h.add_waypoint_at(plane, [fx, fy, cruise], true);
    let mut s = S { h, class, unit };
    s.ab(EE_UNITS_UC_SET_GOAL, plane, goal as i64);
    s.ab(EE_UNITS_UC_START_ACTION, plane, ACTION_FLY);
    s.a(EE_UNITS_UC_ACTION_CHANGED, plane);
}

/// `AirAnimalReturnToAirport(unit)`: lands the animal like a plane, two waypoints ahead (on the ground, then at 3/4
/// of cruise altitude) and a flight there; true.
pub fn air_animal_return<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let t = h.transform(unit);
    if unit == 0 || h.traffic(unit).is_none() {
        return true;
    }
    h.drop_path(unit);
    let p = t.apply_point(Ge3DPoint { x: 0.0, y: 3.0, z: 0.0 });
    let ground = h.ground_under(unit);
    h.add_waypoint_at(unit, [p.x, p.y, ground], true);
    let p = t.apply_point(Ge3DPoint { x: 0.0, y: 7.0, z: 0.0 });
    let mut height = h.cruise(class) * 0.75;
    let ground = h.ground_under(unit);
    if ground > height {
        height += ground;
    }
    h.add_waypoint_at(unit, [p.x, p.y, height], true);
    h.edit_unit(unit, UnitEdit::Orientation(t.orientation()));
    fly_to_goal(h, class, unit, [p.x, p.y, height]);
    true
}

/// `EEAirAnimalPathToGoal(class, unit)`: the path to the goal when preparing to move.
pub fn air_animal_path<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let position = h.location(unit);
    let mut target = [0.0f32; 3];
    let goal = h.goal(unit);
    if h.goal_kind(goal) == K::kGoalAttackUnit as u8 {
        let enemy = h.drop_location(unit, &mut target);
        let range = h.range(unit);
        if h.hit_distance_squared(unit, enemy) > range * range {
            h.destination(unit, goal, &mut target);
        }
    } else {
        h.destination(unit, goal, &mut target);
    }
    if h.goal_kind(goal) == K::kGoalExplore as u8 {
        target[2] = h.cruise(class);
    }
    h.path_toward(unit, position, target, true);
}

/// `EEAirAnimalDeathRoll(class, unit)`: the dying spin.
pub fn air_animal_death_roll<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    death_roll(h, class, unit, true);
}

/// `EEPlanetSpaceshipHoldingPattern(class, unit)`: the holding pattern over the home airport (dies without one).
pub fn spaceship_holding<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let atc = h.traffic(unit);
    let position = h.location(unit);
    if h.home(unit) == 0 {
        if let Some(base) = h.airport_slot(atc, 0) {
            h.set_home(unit, base);
        } else {
            h.kill(unit);
        }
    }
    let home = h.home(unit);
    if home == 0 {
        return;
    }
    h.drop_path(unit);
    let [x, y] = h.tile_xy(home);
    let z = h.cruise(class);
    h.path_toward(unit, position, [x as f32 + 1.5, y as f32 + 1.5, z], true);
    h.edit_unit(unit, UnitEdit::Commandable(false));
    if let Some(p) = h.waypoint(unit) {
        let height = h.height_at(class, unit, p);
        h.edit_unit(unit, UnitEdit::FlightHeight(height));
    }
}

/// `EEHelicopterPathToGoal(class, unit)`: the path to the goal when preparing to move (an attack aims at the drop
/// location), the landing point found first.
pub fn helicopter_path<H: UcaRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let position = h.location(unit);
    let mut target = [0.0f32; 3];
    let goal = h.goal(unit);
    if h.goal_kind(goal) == K::kGoalAttackUnit as u8 {
        let mut enemy = [0.0f32; 3];
        h.drop_location(unit, &mut enemy);
        target = h.aim_point(unit, enemy);
    } else {
        h.destination(unit, goal, &mut target);
    }
    if h.goal_kind(goal) == K::kGoalExplore as u8 {
        target[2] = h.cruise(class);
    }
    h.landing_point(unit, &mut target);
    h.path_toward(unit, position, target, false);
}

/// Follow owned part IDs without releasing the arena between the read and write.
fn set_opacity(units: &mut crate::world::unit::Units, unit: u64, value: f32) {
    let mut next = units.id_of_handle(unit);
    while let Some(part) = next.and_then(|id| units.get_mut(id)) {
        if part.complex.mOpacity == value {
            break;
        }
        part.complex.mOpacity = value;
        next = part.complex.mNextPart;
    }
}

#[cfg(not(test))]
pub(crate) fn opacity_chain(unit: u64, value: f32) {
    crate::units::rec::with_units_mut(|units| set_opacity(units, unit, value));
}

#[cfg(not(test))]
#[path = "uca_flight.rs"]
mod flight;

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::uc_body::game::Game;
    impl Carrier for Game {
        fn owner(&self, carrier: u64) -> i32 {
            crate::units::host_fwd::player_id_of(crate::units::rec::unit_player_handle(carrier)) as i32
        }
        fn fighter(&self, player: i32, priority: usize) -> Option<usize> {
            crate::units::tech_cases::carrier_fighter(player, priority)
        }
        fn aircraft_class(&self, index: usize) -> u64 {
            crate::units::host_fwd::class_at(index)
        }
        fn cargo_count(&self, carrier: u64) -> i32 {
            crate::units::rec::with_unit(carrier, |u| u.complex.mCargo.len() as i32).unwrap_or_default()
        }
        fn capacity(&self, carrier: u64) -> i32 {
            crate::units::rec::with_unit_class(carrier, |_, class| class.fields.mTransportCapacity as i32)
                .unwrap_or_default()
        }
        fn create_fighter(&mut self, carrier: u64, class: u64, at: GeTransformation, player: i32) -> u64 {
            let plane =
                crate::units::uck_dispatch::game::create_unit_at(class, carrier, Some(at.m), i64::from(player), 0);
            crate::units::rec::complex_handle(plane as u64)
        }
        fn embark(&mut self, carrier: u64, aircraft: u64) {
            crate::units::cu_body::game::ee_units_cu_body(
                crate::units::cu_cargo::EE_UNITS_CU_DO_LOAD_CARGO,
                crate::units::host_fwd::p(carrier),
                aircraft as i64,
                1,
                0,
            );
        }
    }

    /// Position and executable command come from the same live plane.
    pub(crate) fn depart(class: u64, unit: u64) {
        let flight = crate::units::rec::with_world_unit(unit, |world, plane| {
            let action = crate::ids::ActionHandle::opt_u64(plane.complex.mCommand);
            let location = &plane.physical_model.location.m;
            let instruction = crate::units::script::departure(&world.scripts, action)?;
            Some(([location[0][3], location[1][3]], instruction))
        })
        .flatten();
        if let Some((position, instruction)) = flight {
            fly_off_map(&mut Game::default(), class, unit, position, instruction);
        }
    }

    /// Safe internal entry for `EELandableActionOperation`.
    pub(crate) fn landable_op_call(objs: (u64, u64), mode: i32, c: i64, slot: &mut u64) -> i64 {
        landable_op(&mut Game::default(), mode, objs.0, objs.1, c, slot)
    }
}

#[cfg(test)]
#[path = "uca_air_tests.rs"]
mod tests;

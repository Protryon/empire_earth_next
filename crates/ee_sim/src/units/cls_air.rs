//! The flying kinds' heights of `EEUnitClass` (R5b.4, the thirty-third round): `GetHeightAt`, the height a unit
//! flies at towards a point, whose seven bodies (the helicopter's, the helicopter priest's and transport's, the
//! spaceship's and space transport's, the landable's and the air animal's: EEUnitClassAir.cpp,
//! EEUnitClassTransports.cpp, EEUnitClassPeople.cpp until this round) were one tile walk with three ways to clamp
//! it, and the dispatcher's kind tests deepest first.
//!
//! With them the landable's flight plans (`GetNextFlightState`, `ApproachRunway`, `TakeOffFromRunway`), the
//! landing kinds' arrivals (`LandableHasArrived`, `AirAnimalHasArrived`) and trigger answers
//! (`LandableEvaluateCondition`, `AirAnimalEvaluateCondition`) with borrowed landing checks.
//!
//! The walk: the highest corner of every tile on the way (the line from the unit to the point; for a landable or an
//! air animal circling, the tiles around the point ahead on its turning circle) plus a base, over the point's
//! height. The line, the tiles near a point and the terrain mesh are the host's (the C++ leaves keep their CBTL and
//! UUTL records).
//!
//! Determinism (RUST_PLAN 2.1): the C++'s float operations in order (the corners in the C++'s order, each compared
//! as it comes), `UMFloor` for the tiles.

// `c_long` is 32 bits on Windows and 64 on LP64 (the casts are needed there); the C++'s statements as written (its
// float constants' bits, `x = a + x`, a default point set field by field).
#![allow(
    clippy::unnecessary_cast,
    clippy::approx_constant,
    clippy::assign_op_pattern,
    clippy::field_reassign_with_default
)]

use crate::ids::{TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory, EEUnitTriggerID};
use crate::units::kinds::*;
use crate::units::unit_class_fields::EeUnitsUnitClassFields;
use crate::units::uu_tiles::Tile;
use crate::world::unit_fields::TurnOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::floor;
use ee_data::known;

pub(super) fn turn_speeds_in(w: &crate::World, unit: Option<&crate::world::Unit>) -> (f32, f32) {
    unit.filter(|u| u.rts.object_kind.is_complex())
        .and_then(|u| w.upgrade(u.unit.stats))
        .map_or((0., 0.), |s| (s.fields.max_velocity, s.fields.max_angular_velocity))
}

/// Height sampling is a single immutable pass over the origin, unit stats
/// and map. A circling unit samples a disc, all other flyers sample a line.
pub(super) trait HeightMap {
    fn flight_origin(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> (GeTransformation, crate::units::uu_line::CombatCapture);
    fn physics_order(&mut self, unit: Option<UnitHandle>) -> TurnOrder;
    fn circle_speeds(&mut self, unit: Option<UnitHandle>) -> (f32, f32);
    fn height_tile(&mut self, x: i32, y: i32, sim_world: &crate::World) -> Option<TileHandle>;
    fn ground_z(&mut self, tile: TileHandle) -> f32;
    fn mesh_z(&mut self, x: i32, y: i32, sim_world: &crate::World) -> f32;
    /// `EEGetTileLine(x1, y1, x2, y2, &out, 1, 0)`; `EEGetTilesNearPoint(point, distance, out)`
    fn tile_line(&mut self, capture: &crate::units::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile>;
    fn tiles_near_point(&mut self, point: Ge3DPoint, distance: f32) -> Vec<Tile>;
}

/// How a body clamps the walk's height (the ceiling is 12 in every body).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clamp {
    /// `if (h > 12) h = 12`
    Ceiling,
    /// the helicopter's: `if (h >= 12) h = 12; if (h <= base) h = base`
    CeilingAndBase,
    /// the spaceships': `h = min(h, 12); h = max(h, base)`
    MinMax,
}

const CEILING: f32 = 12.0;
/// the look-ahead beyond the turning circle (the landable's and the air animal's 2)
const AHEAD: f32 = 2.0;

/// `GetHeightAt`'s dispatch over the class's kinds (deepest first): the point's height for the kinds that do not fly.
pub(super) fn height_at<H: HeightMap + ?Sized>(
    h: &mut H,
    c: &EeUnitsUnitClassFields,
    unit: Option<UnitHandle>,
    location: Ge3DPoint,
    sim_world: &crate::World,
) -> f32 {
    let kinds = class_kinds_of(c.category);
    let cruise = c.cruise_altitude;
    if kinds.is(ClassKinds::AIR_ANIMAL) {
        // the air animal's body is the landable's twin
        return ground_height(h, unit, location, sim_world);
    }
    if kinds.is(ClassKinds::HELICOPTER_PRIEST | ClassKinds::HELICOPTER_TRANSPORT) {
        return line_height(h, unit, location, cruise, Clamp::Ceiling, sim_world);
    }
    if kinds.is(ClassKinds::SPACE_TRANSPORT) {
        return line_height(h, unit, location, cruise, Clamp::MinMax, sim_world);
    }
    if kinds.is(ClassKinds::HELICOPTER) {
        return line_height(h, unit, location, cruise, Clamp::CeilingAndBase, sim_world);
    }
    if kinds.is(ClassKinds::LANDABLE) {
        return ground_height(h, unit, location, sim_world);
    }
    if kinds.is(ClassKinds::SPACESHIP) {
        return line_height(h, unit, location, cruise, Clamp::MinMax, sim_world);
    }
    location.z
}

/// The walk: each tile on the map raises the height to its corners' plus `base`.
fn walk<H: HeightMap + ?Sized>(h: &mut H, tiles: &[Tile], base: f32, mut height: f32, sim_world: &crate::World) -> f32 {
    for t in tiles {
        let (x, y) = (t[0], t[1]);
        if h.height_tile(x, y, sim_world).is_none() {
            continue;
        }
        for (cx, cy) in [(x, y), (x.wrapping_add(1), y), (x, y.wrapping_add(1)), (x.wrapping_add(1), y.wrapping_add(1))]
        {
            let z = h.mesh_z(cx, cy, sim_world) + base;
            if z > height {
                height = z;
            }
        }
    }
    height
}

/// The line bodies (helicopters, the helicopter priest and transport, spaceships, the space transport): the
/// cruise altitude over the corners on the line to the point.
fn line_height<H: HeightMap + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    location: Ge3DPoint,
    base: f32,
    clamp: Clamp,
    sim_world: &crate::World,
) -> f32 {
    let (at, capture) = h.flight_origin(unit, sim_world);
    let from = [floor(at.m[0][3]), floor(at.m[1][3])];
    let tiles = h.tile_line(&capture, from, [floor(location.x), floor(location.y)]);
    let mut height = walk(h, &tiles, base, location.z, sim_world);
    match clamp {
        Clamp::Ceiling => {
            if height > CEILING {
                height = CEILING;
            }
        }
        Clamp::CeilingAndBase => {
            if height >= CEILING {
                height = CEILING;
            }
            if height <= base {
                height = base;
            }
        }
        Clamp::MinMax => {
            // the C++ min/max macros
            height = if height < CEILING { height } else { CEILING };
            height = if height > base { height } else { base };
        }
    }
    height
}

/// The landable's and the air animal's body: the point's height above its tile over the corners ahead (the turning
/// circle's tiles while circling, else the line to the point), at most 12.
fn ground_height<H: HeightMap + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    location: Ge3DPoint,
    sim_world: &crate::World,
) -> f32 {
    let (at, capture) = h.flight_origin(unit, sim_world);
    let mut position = Ge3DPoint { x: at.m[0][3], y: at.m[1][3], z: at.m[2][3] };
    let height = location.z;
    let ground = h.height_tile(floor(location.x), floor(location.y), sim_world).map(|tile| h.ground_z(tile));
    let base = ground.filter(|&z| z >= 0.0).map_or(height, |z| height - z);
    let state = h.physics_order(unit);
    let tiles = if state != TurnOrder::Ahead {
        let (velocity, angular) = h.circle_speeds(unit);
        let distance = velocity / angular;
        let step = GeVector { x: if state == TurnOrder::Right { -distance } else { distance }, y: 0.0, z: 0.0 };
        let offset = at.apply_vector(step);
        position.x += offset.x;
        position.y += offset.y;
        position.z += offset.z;
        h.tiles_near_point(position, AHEAD + distance)
    } else {
        h.tile_line(&capture, [floor(position.x), floor(position.y)], [floor(location.x), floor(location.y)])
    };
    let mut height = walk(h, &tiles, base, height, sim_world);
    if height > CEILING {
        height = CEILING;
    }
    height
}

/// The world the landable's flight plans ask and change (the game's: cls_host.rs).
pub trait FlightHost {
    /// Prefer the next waypoint, then fall back to the goal's current target.
    fn flight_turn(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<FlightTurn>;
    fn add_waypoint(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        point: Ge3DPoint,
        snap: bool,
        sim_world: &mut crate::World,
    );
    fn path_toward(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        from: Ge3DPoint,
        to: Ge3DPoint,
        snap: bool,
        sim_world: &mut crate::World,
    );
    fn fly_to_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        point: Ge3DPoint,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    /// the runway's move goal: a new location goal at the point set as the unit's goal, the queue cleared unless
    /// its goal explores (then kept behind it)
    fn runway_goal(&mut self, unit: Option<UnitHandle>, at: [f32; 2], sim_world: &mut crate::World);
}

/// the approach's 30 degrees (0x447040)
const APPROACH_ANGLE: f32 = 0.5235988;
/// the touch-down height (0x447048)
const TOUCH_DOWN: f32 = 0.1;

/// A home base's facing as a runway direction: 0 +y, 1 -y, 2 +x, any other -x.
pub fn runway_direction(facing: u32) -> (i32, i32) {
    match facing {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 0),
        _ => (-1, 0),
    }
}

pub struct FlightTurn {
    pub(super) speeds: (f32, f32),
    pub(super) target: Ge3DPoint,
    pub(super) location: GeTransformation,
}

/// `GetNextFlightState`: left or right when the next waypoint or goal lies inside the turning circle beside or
/// behind the plane, else ahead.
pub fn next_flight_state<H: FlightHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> TurnOrder {
    let Some(FlightTurn { speeds: (velocity, angular), target, location }) = h.flight_turn(unit, sim_world) else {
        return TurnOrder::Ahead;
    };
    let radius = velocity / angular;
    let radius2 = radius * radius;
    let inverse = location.inverse();
    let mut offset = inverse.apply_point(target);
    offset.z = 0.0;
    let left = Ge3DPoint { x: -radius, y: 0.0, z: 0.0 };
    let right = Ge3DPoint { x: radius, y: 0.0, z: 0.0 };
    let ahead = Ge3DPoint { x: 0.0, y: -radius, z: 0.0 };
    let near_left = left.distance_to_squared(offset) <= radius2;
    let near_right = right.distance_to_squared(offset) <= radius2;
    let near_ahead = ahead.distance_to_squared(offset) <= radius2;
    if near_left || near_right || near_ahead {
        if offset.x < 0.0 {
            TurnOrder::Left
        } else {
            TurnOrder::Right
        }
    } else {
        TurnOrder::Ahead
    }
}

/// Read the final runway height and queue policy after the last waypoint
/// callback. A carrier supplies its deck height and replaces the queue.
pub(super) struct FlightGoal {
    pub unit: Option<UnitHandle>,
    pub point: Ge3DPoint,
    pub runway: bool,
}
impl super::goal_obj::GoalMutation for FlightGoal {
    type Pending = (crate::ids::GoalId, bool);

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::uu::PlacementReader;
        let Ge3DPoint { x, y, mut z } = self.point;
        if self.runway {
            let mut view = super::uu_cases::View(world);
            let map = view.map_handle();
            let tile = view.tile_handle(map, [floor(x), floor(y)]);
            z = view.height(tile);
            if z < 0.0 {
                z = 0.0;
            }
        }
        let goal = super::goal_obj::GoalSeed::Location(super::location::EeUnitsLocationGoal {
            location: [x, y, z],
            forced_move: true,
            group_movement: false,
            ..Default::default()
        })
        .insert_in(world, false)
        .expect("a location needs no targets");
        let keep = self.runway
            && super::unit_queries::UnitQueries { unit: self.unit, class: None }
                .resolve(world)
                .current_goal()
                .is_kind(EEUnitGoalKind::kGoalExplore);
        (goal, keep)
    }
}

/// Read the origin and base before clearing the path, then sample approach speeds.
pub struct RunwayStart {
    speeds: (f32, f32),
    cruise: f32,
    position: Ge3DPoint,
    base: [f32; 2],
    navy_yard: bool,
}
impl RunwayStart {
    pub(super) fn begin(mut step: super::step::UnitStep<'_>, class: Option<UnitClassHandle>, landing: bool) -> Self {
        let mut start = Self::read(step.world, step.handle, class, landing);
        step.drop_path();
        if landing {
            start.speeds = turn_speeds_in(step.world, super::rec::unit_in(step.world, step.handle));
        }
        start
    }
    fn read(world: &crate::World, unit: Option<UnitHandle>, class: Option<UnitClassHandle>, landing: bool) -> Self {
        use super::uu::PlacementReader;
        let cruise = super::rec::ClassRef::Handle(class).resolve(world).map_or(0., |c| c.fields.cruise_altitude);
        let mut view = super::uu_cases::View(world);
        let at = view.transform(unit);
        let position = Ge3DPoint { x: at.m[0][3], y: at.m[1][3], z: at.m[2][3] };
        if !landing {
            return Self { speeds: (0., 0.), cruise, position, base: [0.; 2], navy_yard: false };
        }
        let base = world
            .units()
            .get_by_handle(unit)
            .filter(|u| u.rts.object_kind.is_complex())
            .and_then(|u| u.complex.home_base);
        let handle = world.units().key_of_opt(base);
        let at = view.transform(handle);
        let navy_yard = super::rec::unit_and_class_in(world, handle)
            .and_then(|(_, c)| c)
            .is_some_and(|c| c.fields.unit_type == known::unit::B_NAVY_YARD);
        Self { speeds: (0., 0.), cruise, position, base: [at.m[0][3], at.m[1][3]], navy_yard }
    }
}

/// `ApproachRunway`: a land plane's approach along (dx, dy): onto the line, the descent and the touch-down at its
/// airport (a navy yard: its pier), then the airport its move goal.
pub fn approach_runway<H: FlightHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    start: RunwayStart,
    unit: Option<UnitHandle>,
    dx: i32,
    dy: i32,
    sim_world: &mut crate::World,
) {
    let RunwayStart { speeds: (velocity, angular), cruise, mut position, base: [mut x, mut y], navy_yard } = start;
    let (far, ground, near, last, low, flare, snap) = if navy_yard {
        x = dx as f32 * 1.5 + x;
        y = dy as f32 * 1.5 + y;
        (3.0f32, 0.0f32, 2.0f32, 0.8f32, 0.3f32, 0.05f32, true)
    } else {
        (7.0, TOUCH_DOWN, 3.0, 1.0, 0.5, 0.15, false)
    };
    let count = crate::units::uu_tiles::ceil(velocity / angular);
    let (fdx, radius, fdy) = (dx as f32, count as f32, dy as f32);
    let start_x = fdx * far + x;
    let run = radius * 1.5;
    let start_y = fdy * far + y;
    let turn = run / ee_base::math::um::um_tan(APPROACH_ANGLE) + run;
    let (offset_y, offset_x) = (fdy * turn, fdx * turn);
    let dist_y = position.y - (start_y - offset_y);
    let dist_x = position.x - (start_x - offset_x);
    if dist_y * dist_y + dist_x * dist_x <= radius * 2.5 {
        let waypoint = Ge3DPoint { x: start_x, y: start_y, z: cruise };
        h.path_toward(class, unit, position, waypoint, true, sim_world);
        position = waypoint;
    }
    let waypoint = Ge3DPoint { x: offset_x + start_x, y: offset_y + start_y, z: cruise * last };
    h.path_toward(class, unit, position, waypoint, true, sim_world);
    h.add_waypoint(
        class,
        unit,
        Ge3DPoint { x: fdx * run + start_x, y: fdy * run + start_y, z: cruise * low },
        snap,
        sim_world,
    );
    h.add_waypoint(class, unit, Ge3DPoint { x: start_x, y: start_y, z: cruise * flare }, false, sim_world);
    h.add_waypoint(class, unit, Ge3DPoint { x: fdx * near + x, y: fdy * near + y, z: ground }, false, sim_world);
    h.add_waypoint(class, unit, Ge3DPoint { x: fdx + x, y: fdy + y, z: ground }, false, sim_world);
    h.add_waypoint(class, unit, Ge3DPoint { x, y, z: ground }, false, sim_world);
    h.runway_goal(unit, [x, y], sim_world);
}

/// `TakeOffFromRunway`: rolls 3 tiles low along (dx, dy), climbs to 3/4 of the cruise altitude 7 tiles out, then
/// flies to its goal.
pub fn take_off_from_runway<H: FlightHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    start: RunwayStart,
    unit: Option<UnitHandle>,
    dx: i32,
    dy: i32,
    sim_world: &mut crate::World,
) {
    let RunwayStart { cruise, position, .. } = start;
    let (x, y) = (position.x, position.y);
    h.add_waypoint(
        class,
        unit,
        Ge3DPoint { x: dx as f32 * 3.0 + x, y: dy as f32 * 3.0 + y, z: TOUCH_DOWN },
        false,
        sim_world,
    );
    let end_y = dy as f32 * 7.0 + y;
    let end_x = dx as f32 * 7.0 + x;
    h.add_waypoint(class, unit, Ge3DPoint { x: end_x, y: end_y, z: cruise * 0.75 }, false, sim_world);
    h.fly_to_goal(class, Ge3DPoint { x: end_x, y: end_y, z: cruise * 0.75 }, unit, sim_world);
}

/// The dispatch class can differ from the unit's own class. Read the
/// projectile link, capacity and remaining shots from a single simulation.
fn bomb_spent(
    world: &crate::World,
    source: &crate::world::UnitClass,
    unit: Option<&crate::world::unit::Unit>,
) -> Option<bool> {
    let projectile = world.class(source.links.projectile_class?)?;
    if projectile.fields.category != EEUnitCategory::kUnitCategoryBomb {
        return None;
    }
    let remaining = unit.map_or(0, |u| u.complex.ammunition as u32);
    Some(remaining < source.fields.ammunition as u32)
}

/// Animals use the physical transformation. Landable units use virtual
/// position and only consult the terrain for ground or air triggers.
#[derive(Clone, Copy)]
enum AltitudeCheck {
    Animal,
    Landable,
    Climb,
}

#[derive(Default)]
struct WaypointState {
    arrived: bool,
    traffic: i32,
    velocity: f32,
    count: i32,
    target: Option<Ge3DPoint>,
    climb: f32,
    ground: f32,
}

impl WaypointState {
    fn read(source: super::unit_queries::Target<'_>, check: AltitudeCheck, _sim_world: &crate::World) -> Self {
        let (world, unit) = (source.world, source.handle);
        use super::uu::PlacementReader;
        let z = match check {
            AltitudeCheck::Animal => super::uu_cases::View(world).transform(unit).m[2][3],
            _ => super::unit_geom::position_of_in(world, unit)[2],
        };
        let Some(u) = source.unit() else { return Self::default() };
        let class = u.unit.unit_class.and_then(|id| world.class(id));
        let path = u.waypoints.as_deref();
        let target = path.and_then(|p| p.front()).map(|w| {
            let [x, y, z] = w.location;
            Ge3DPoint { x, y, z }
        });
        let ground =
            target.filter(|_| !matches!(check, AltitudeCheck::Climb)).map_or(0., |t| waypoint_ground(world, t));
        Self {
            arrived: u.complex.has_arrived,
            traffic: class.map_or(0, |c| c.fields.air_traffic_type),
            velocity: u.complex.velocity,
            count: path.map_or(0, |l| l.len() as i32),
            target,
            climb: target.map_or(0., |t| t.z - z),
            ground,
        }
    }
}

/// Flight and landing use the same snapped tile. Water is at sea level.
fn waypoint_ground(world: &crate::World, point: Ge3DPoint) -> f32 {
    let height = super::cls_move::waypoint_height_in(world, point, true).unwrap_or(0.);
    if height < 0. {
        0.
    } else {
        height
    }
}

pub(super) fn air_control_in(
    world: &crate::World,
    u: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> Option<crate::ids::AtcId> {
    let index = usize::try_from(i64::from(class?.fields.air_traffic_type) - 1).ok()?;
    world.player(u.rts.player?)?.objects.air_traffic.get(index).copied().flatten()
}

/// Read the current flight goal and its target from one generation of the
/// arena. A missing attack target means no goal point.
pub(super) fn flight_target(world: &crate::World, unit: &crate::world::Unit) -> Option<[f32; 3]> {
    use crate::unit_ids::EEUnitGoalKind as K;
    use crate::world::{goal::GoalKind, UnitView};
    let goal = world.goals().get(unit.complex.goal_state?)?;
    match goal.kind {
        K::kGoalAttackGround | K::kGoalLocation => {
            // GetGroundTargetPoint also handles location goals using its
            // zero fallback for any record without an attack-ground state.
            Some(match &goal.state {
                GoalKind::AttackGround(g) => g.target.map(f32::from_bits),
                _ => [0.; 3],
            })
        }
        K::kGoalAttackUnit => {
            let GoalKind::AttackUnit(attack) = &goal.state else { return None };
            let target = attack.target?;
            let at = world.units().get_by_handle(target).and_then(|target| {
                if let Some(complex) = target.unit.complex_unit.and_then(|id| UnitView::from_world_id(world, id)) {
                    return Some(complex.location_in(world));
                }
                let tile = world.map()?.tile_at_pos(target.rts.tile?)?;
                let [x, y] = target.rts.tile_or_far().map(|v| v as f32 + 0.5);
                Some([x, y, tile.height()])
            });
            Some(at.unwrap_or_default())
        }
        K::kGoalPatrol => {
            let target = match &goal.state {
                GoalKind::Patrol(p) => p.target_handle(),
                _ => None,
            };
            Some(UnitView::from_world_handle(world, target).map(|u| u.location_in(world)).unwrap_or_default())
        }
        K::kGoalExplore => {
            let (x, y) = match &goal.state {
                GoalKind::Explore(e) => e.tile(),
                _ => (0, 0),
            };
            Some([x as f32 + 0.5, y as f32 + 0.5, 0.])
        }
        _ => None,
    }
}

pub(super) fn flight_command(world: &crate::World, handle: Option<UnitHandle>) -> EEUnitActionID {
    crate::world::UnitView::from_world_handle(world, handle)
        .filter(|u| u.is_complex())
        .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type())
}

/// All values used by HasArrived are read before any host call.
#[derive(Clone, Copy, Default)]
pub(super) struct Approach {
    traffic: i32,
    count: i32,
    position: Ge3DPoint,
    target: Ge3DPoint,
    command: EEUnitActionID,
}

impl Approach {
    pub(super) fn read(world: &crate::World, class: Option<UnitClassHandle>, unit: &crate::world::unit::Unit) -> Self {
        let traffic = world.unit_classes().by_handle(class).map_or(0, |c| c.fields.air_traffic_type as i32);
        let path = unit.waypoints.as_deref();
        let count = path.map_or(0, |p| p.len() as i32);
        let m = &unit.physical_model.location.m;
        let position = Ge3DPoint { x: m[0][3], y: m[1][3], z: 0.0 };
        let target = path.and_then(|p| p.front()).map_or_else(Ge3DPoint::default, |p| Ge3DPoint {
            x: p.location[0],
            y: p.location[1],
            z: 0.0,
        });
        let command = flight_command(world, unit.key());
        Self { traffic, count, position, target, command }
    }

    /// The horizontal threshold is half a tile. A braking non-carrier plane
    /// can also arrive by slowing down at its final waypoint.
    pub(super) fn arrived(self, value: f32, animal: bool) -> bool {
        let Self { traffic, count, position, target, command } = self;
        if animal {
            if command == EEUnitActionID::kActionBrake && count <= 1 && traffic != 2 {
                return value == 0.0;
            }
        } else if command == EEUnitActionID::kActionBrake && count <= 1 && traffic != 2 && traffic != 4 {
            return value <= 0.05;
        }
        target.distance_to_squared(position) <= 0.25
    }
}

/// Keep the two captured, potentially reentrant class calls outside
/// the borrow used to decide whether either call is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    Answer(bool),
    CheckBomb,
    CheckCarrier,
}

pub(super) fn landing_condition(
    source: super::unit_queries::Target<'_>,
    event: EEUnitTriggerID,
    animal: bool,
    sim_world: &crate::World,
) -> Option<Landing> {
    if animal {
        return air_animal_condition(WaypointState::read(source, AltitudeCheck::Animal, sim_world), event)
            .map(Landing::Answer);
    }
    let world = source.world;
    let plane = source.unit();
    let class = plane.and_then(|u| world.class(u.unit.unit_class?));
    let home =
        || plane.filter(|u| u.rts.object_kind.is_complex()).and_then(|u| world.units().get(u.complex.home_base?));
    let flag = match event {
        EEUnitTriggerID::kTriggerDyingAnimationFinished => {
            class.is_some_and(|c| c.fields.domains.has(Domains::SPACE))
                || plane.is_none_or(|u| u.complex.velocity == 0.)
        }
        EEUnitTriggerID::kTriggerMovePreparationComplete => {
            plane.and_then(|u| u.waypoints.as_deref()).is_some_and(|p| p.len() as i32 > 0)
        }
        EEUnitTriggerID::kTriggerWaypointOnGround
        | EEUnitTriggerID::kTriggerWaypointInAir
        | EEUnitTriggerID::kTriggerWaypointIsHigherElevation
        | EEUnitTriggerID::kTriggerWaypointIsSameElevation
        | EEUnitTriggerID::kTriggerWaypointIsLowerElevation => {
            // `GetNextFlightPoint`: the next waypoint and the climb to it
            let check = if matches!(
                event,
                EEUnitTriggerID::kTriggerWaypointOnGround | EEUnitTriggerID::kTriggerWaypointInAir
            ) {
                AltitudeCheck::Landable
            } else {
                AltitudeCheck::Climb
            };
            let WaypointState { arrived, traffic, target, count, climb, ground, .. } =
                WaypointState::read(source, check, sim_world);
            let Some(target) = target else { return Some(Landing::Answer(false)) };
            let arrived = arrived && count > 0;
            match event {
                EEUnitTriggerID::kTriggerWaypointOnGround => arrived && target.z == ground,
                EEUnitTriggerID::kTriggerWaypointInAir => arrived && target.z > ground,
                EEUnitTriggerID::kTriggerWaypointIsHigherElevation => arrived && climb > 0.,
                EEUnitTriggerID::kTriggerWaypointIsSameElevation if matches!(traffic, 2 | 4) => count <= 1,
                EEUnitTriggerID::kTriggerWaypointIsSameElevation => arrived && climb == 0.,
                _ if matches!(traffic, 2 | 4) => count > 0,
                _ => arrived && climb < 0.,
            }
        }
        EEUnitTriggerID::kTriggerUnitInWeaponRange => {
            let dispatch = source.dispatch()?;
            if !bomb_spent(world, dispatch.class, plane)? {
                return Some(Landing::CheckBomb);
            }
            true
        }
        EEUnitTriggerID::kTriggerFlightTimeAlarm => {
            use super::uu::PlacementReader;
            let tile = super::rec::tile_of(world, plane.and_then(|u| u.rts.tile));
            let z = super::uu_cases::View(world).transform(source.handle).m[2][3];
            z != super::rec::TileSource::Handle(tile).in_world(world).map_or(0., |t| t.height())
                && plane.is_none_or(|u| u.complex.flight_time == 0)
        }
        EEUnitTriggerID::kTriggerLandingClearanceGranted => plane.is_some_and(|u| u.complex.is_clearance_granted),
        EEUnitTriggerID::kTriggerHoldingPatternComputed => true,
        EEUnitTriggerID::kTriggerAirportDestroyed => home().is_none_or(|base| base.unit.hit_points == 0),
        EEUnitTriggerID::kTriggerSecondaryTargetFound => {
            let goal = source.current_goal();
            goal.is_kind(EEUnitGoalKind::kGoalAttackUnit)
                && matches!(
                    goal.record.map(|g|&g.state),
                    Some(crate::world::GoalKind::AttackUnit(attack))
                        if world.units().get_by_handle(attack.target).is_some_and(|u| u.unit.hit_points > 0)
                )
        }
        EEUnitTriggerID::kTriggerAirtrafficControllerMoved => {
            if home().and_then(|base| world.class(base.unit.unit_class?)).is_some_and(|base| {
                matches!(
                    base.fields.category,
                    EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding
                ) && base.fields.air_traffic_type != 0
            }) && source.current_goal().movement().is_some()
            {
                return Some(Landing::CheckCarrier);
            }
            false
        }
        EEUnitTriggerID::kTriggerRequestStillValid => plane.is_some_and(|u| {
            air_control_in(world, u, class)
                .zip(world.units().id_of_handle(u.key()))
                .is_some_and(|(control, plane)| super::atc::request_queued(world, control, plane))
        }),
        _ => return None,
    };
    Some(Landing::Answer(flag))
}

fn air_animal_condition(p: WaypointState, event: EEUnitTriggerID) -> Option<bool> {
    let WaypointState { count, target, climb: delta, ground, .. } = p;
    let target = target.unwrap_or_default();
    let flag = match event {
        EEUnitTriggerID::kTriggerWaypointIsLowerElevation => {
            if p.traffic != 2 {
                p.arrived && count > 0 && delta < 0.0
            } else {
                count > 0
            }
        }
        EEUnitTriggerID::kTriggerWaypointIsSameElevation => {
            if p.traffic != 2 {
                p.arrived && count > 0 && delta == 0.0
            } else {
                count <= 1
            }
        }
        EEUnitTriggerID::kTriggerWaypointIsHigherElevation => p.arrived && count > 0 && delta > 0.0,
        EEUnitTriggerID::kTriggerWaypointInAir => p.arrived && count > 0 && target.z > ground,
        EEUnitTriggerID::kTriggerWaypointOnGround => p.arrived && count > 0 && target.z == ground,
        EEUnitTriggerID::kTriggerMovePreparationComplete => count > 0,
        EEUnitTriggerID::kTriggerDyingAnimationFinished => p.velocity == 0.0,
        _ => return None,
    };
    Some(flag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::unit_fields::EeUnitsComplexUnitFields;

    #[test]
    fn flight_goal_distinguishes_unset_stale_and_missing_targets() {
        use crate::unit_ids::EEUnitGoalKind as K;
        use crate::world::{goal::GoalKind, Map, Unit};
        let mut world = crate::World::new();
        let mut flyer = Unit::new(true);
        let goal = world.goals_mut().alloc(K::kGoalAttackUnit, false, 0);
        flyer.complex.goal_state = Some(goal);
        assert_eq!(flight_target(&world, &flyer), None);
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (slot, _) = map.take_next_tile(3.5).unwrap();
        map.set_grid_slot(1, 0, Some(slot));
        world.install_map(map);
        let mut target = Box::new(Unit::new(false));
        target.rts.tile = Some(crate::ids::TilePos::new(1, 0));
        target.rts.tile_xy.get_or_insert_default()[0] = 1;
        let (id, handle) = world.units_mut().insert(target, false);
        world.goals_mut().get_mut(goal).unwrap().state =
            GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                target: Some(handle),
                ..Default::default()
            });
        assert_eq!(flight_target(&world, &flyer), Some([1.5, 0.5, 3.5]));
        world.units_mut().remove(id);
        assert_eq!(flight_target(&world, &flyer), Some([0.; 3]));
        world.goals_mut().get_mut(goal).unwrap().kind = K::kGoalExplore;
        assert_eq!(flight_target(&world, &flyer), Some([0.5, 0.5, 0.]));
        world.goals_mut().remove(goal);
        assert_eq!(flight_target(&world, &flyer), None);
    }

    #[test]
    fn projectile_category_uses_the_held_world_for_present_and_missing_links() {
        use crate::ids::ClassId;
        use crate::world::UnitClass;

        let mut aircraft = UnitClass::new();
        aircraft.links.projectile_class = Some(ClassId::new(1));
        let mut bomb = UnitClass::new();
        bomb.fields.category = EEUnitCategory::kUnitCategoryBomb;
        aircraft.fields.ammunition = 3;
        let mut missing = UnitClass::new();
        missing.links.projectile_class = Some(ClassId::new(3));
        let mut world = crate::World::new();
        world.unit_classes_mut().insert(ClassId::new(1), bomb);
        let mut unit = crate::world::unit::Unit::new(true);
        unit.complex.ammunition = 2;
        assert_eq!(bomb_spent(&world, &aircraft, Some(&unit)), Some(true));
        unit.complex.ammunition = 3;
        assert_eq!(bomb_spent(&world, &aircraft, Some(&unit)), Some(false));
        assert_eq!(bomb_spent(&world, &missing, Some(&unit)), None);
        assert_eq!(bomb_spent(&world, &UnitClass::new(), Some(&unit)), None);
    }

    struct Mock {
        cx: Box<EeUnitsComplexUnitFields>,
        at: GeTransformation,
        speeds: (f32, f32),
        /// corner heights z = x * 0.5 (a slope), the map 0..20 square, the tiles' heights 1
        near: Vec<(Ge3DPoint, f32)>,
        /// the flight plans' world: the waypoints, the goal's target, the home base's record and location, the log
        waypoints: Vec<Ge3DPoint>,
        target: Option<Ge3DPoint>,
        base_class: Box<EeUnitsUnitClassFields>,
        base_at: GeTransformation,
        log: Vec<String>,
    }

    impl FlightHost for Mock {
        fn flight_turn(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> Option<FlightTurn> {
            Some(FlightTurn {
                speeds: self.turn_speeds(UnitHandle::opt_u64(unit)),
                target: self.waypoints.first().copied().or(self.target)?,
                location: self.location(UnitHandle::opt_u64(unit)),
            })
        }
        fn add_waypoint(
            &mut self,
            _class: Option<UnitClassHandle>,
            _unit: Option<UnitHandle>,
            p: Ge3DPoint,
            snap: bool,
            _sim_world: &mut crate::World,
        ) {
            self.log.push(format!("add {} {} {} {}", p.x, p.y, p.z, snap));
        }
        fn path_toward(
            &mut self,
            _class: Option<UnitClassHandle>,
            _unit: Option<UnitHandle>,
            from: Ge3DPoint,
            to: Ge3DPoint,
            snap: bool,
            _sim_world: &mut crate::World,
        ) {
            self.log.push(format!("path {} {} -> {} {} {} {}", from.x, from.y, to.x, to.y, to.z, snap));
        }
        fn fly_to_goal(
            &mut self,
            _class: Option<UnitClassHandle>,
            p: Ge3DPoint,
            _unit: Option<UnitHandle>,
            _sim_world: &mut crate::World,
        ) {
            self.log.push(format!("fly {} {} {}", p.x, p.y, p.z));
        }
        fn runway_goal(&mut self, _unit: Option<UnitHandle>, [x, y]: [f32; 2], _sim_world: &mut crate::World) {
            self.log.push(format!("goal {x} {y}"));
        }
    }

    impl Mock {
        fn location(&mut self, unit: u64) -> GeTransformation {
            if unit == 2 {
                self.base_at
            } else {
                self.at
            }
        }
    }
    impl Mock {
        fn turn_speeds(&mut self, _unit: u64) -> (f32, f32) {
            self.speeds
        }
    }
    impl HeightMap for Mock {
        fn flight_origin(
            &mut self,
            unit: Option<UnitHandle>,
            _sim_world: &crate::World,
        ) -> (GeTransformation, crate::units::uu_line::CombatCapture) {
            (self.location(UnitHandle::opt_u64(unit)), Default::default())
        }
        fn physics_order(&mut self, _unit: Option<UnitHandle>) -> TurnOrder {
            self.cx.current_physics_order
        }
        fn circle_speeds(&mut self, unit: Option<UnitHandle>) -> (f32, f32) {
            self.turn_speeds(UnitHandle::opt_u64(unit))
        }
        fn height_tile(&mut self, x: i32, y: i32, _sim_world: &crate::World) -> Option<TileHandle> {
            ((0..20).contains(&x) && (0..20).contains(&y)).then(|| TileHandle::fixture(1))
        }
        fn ground_z(&mut self, _tile: TileHandle) -> f32 {
            1.0
        }
        fn mesh_z(&mut self, x: i32, _y: i32, _sim_world: &crate::World) -> f32 {
            x as f32 * 0.5
        }
        fn tile_line(&mut self, _capture: &crate::units::uu_line::CombatCapture, from: Tile, to: Tile) -> Vec<Tile> {
            let n = (to[0] - from[0]).abs();
            (0..=n).map(|i| [from[0] + (to[0] - from[0]).signum() * i, from[1]]).collect()
        }
        fn tiles_near_point(&mut self, point: Ge3DPoint, distance: f32) -> Vec<Tile> {
            self.near.push((point, distance));
            vec![[floor(point.x), floor(point.y)]]
        }
    }

    fn at(x: f32, y: f32, z: f32) -> GeTransformation {
        let mut t = GeTransformation::default();
        t.m = [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z], [0.0, 0.0, 0.0, 1.0]];
        t
    }

    fn mock(order: TurnOrder) -> Mock {
        let cx = EeUnitsComplexUnitFields { current_physics_order: order, ..Default::default() };
        Mock {
            cx: Box::new(cx),
            at: at(2.5, 3.5, 4.0),
            speeds: (2.0, 0.5),
            near: Vec::new(),
            waypoints: Vec::new(),
            target: None,
            base_class: class(EEUnitCategory::kUnitCategoryBuilding, 0.0),
            base_at: at(10.5, 10.5, 0.0),
            log: Vec::new(),
        }
    }

    fn class(category: EEUnitCategory, cruise: f32) -> Box<EeUnitsUnitClassFields> {
        Box::new(EeUnitsUnitClassFields { category, cruise_altitude: cruise, ..Default::default() })
    }

    #[test]
    fn a_helicopter_flies_its_cruise_altitude_over_the_highest_corner_on_the_line() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        // the helicopter (7): the line from x 2 to 6, the last corner x 7: 3.5 + 1.5
        let c = class(EEUnitCategory::kUnitCategoryHelicopter, 1.5);
        assert_eq!(
            height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 6.5, y: 3.5, z: 0.0 }, sim_world),
            5.0
        );
        // at most 12, at least the cruise altitude
        assert_eq!(
            height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 6.5, y: 3.5, z: 20.0 }, sim_world),
            12.0
        );
        let high = class(EEUnitCategory::kUnitCategoryHelicopter, 14.0);
        assert_eq!(
            height_at(&mut m, &high, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 0.0 }, sim_world),
            14.0
        );
    }

    #[test]
    fn the_priest_and_the_transport_helicopters_only_cap_it() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        let c = class(EEUnitCategory::kUnitCategoryHelicopterTransport, 14.0);
        assert_eq!(
            height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 0.0 }, sim_world),
            12.0
        );
        let low = class(EEUnitCategory::kUnitCategoryHelicopterTransport, 0.0);
        assert_eq!(
            height_at(&mut m, &low, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 0.0 }, sim_world),
            1.5
        );
    }

    #[test]
    fn a_landable_circling_looks_at_the_point_ahead_on_its_circle() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Right);
        // the airplane (3, a landable), the point 2 above its tile (height 1)
        let c = class(EEUnitCategory::kUnitCategoryAirplane, 3.0);
        let h = height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 3.0 }, sim_world);
        // the turning radius 4, to the right while circling left (order 1: -4): x -1.5, the tile -2 is off the map
        assert_eq!(m.near, vec![(Ge3DPoint { x: -1.5, y: 3.5, z: 4.0 }, 6.0)]);
        assert_eq!(h, 3.0);
        // in a straight line: the corners up to x 7 plus 2
        let mut m = mock(TurnOrder::Ahead);
        assert_eq!(
            height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 6.5, y: 3.5, z: 3.0 }, sim_world),
            5.5
        );
    }

    #[test]
    fn the_spaceships_take_the_min_and_max_and_others_the_point() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        let c = class(EEUnitCategory::kUnitCategorySpaceTransport, 13.0);
        assert_eq!(
            height_at(&mut m, &c, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 0.0 }, sim_world),
            13.0
        );
        let ground = class(EEUnitCategory::kUnitCategoryLand8, 1.0);
        assert_eq!(
            height_at(&mut m, &ground, Some(UnitHandle::fixture(1)), Ge3DPoint { x: 2.5, y: 3.5, z: 0.25 }, sim_world),
            0.25
        );
    }

    #[test]
    fn the_flight_state_turns_toward_a_point_inside_the_circle() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        // radius 4: a point 1 to the left of the plane is inside the left circle
        m.waypoints = vec![Ge3DPoint { x: 1.5, y: 3.5, z: 0.0 }];
        assert_eq!(next_flight_state(&mut m, Some(UnitHandle::fixture(1)), sim_world), TurnOrder::Left);
        m.waypoints = vec![Ge3DPoint { x: 3.5, y: 3.5, z: 0.0 }];
        assert_eq!(next_flight_state(&mut m, Some(UnitHandle::fixture(1)), sim_world), TurnOrder::Right);
        // far ahead: outside every circle
        m.waypoints = vec![Ge3DPoint { x: 2.5, y: 20.0, z: 0.0 }];
        assert_eq!(next_flight_state(&mut m, Some(UnitHandle::fixture(1)), sim_world), TurnOrder::Ahead);
        // no waypoints: the goal's target, none: 5
        m.waypoints.clear();
        assert_eq!(next_flight_state(&mut m, Some(UnitHandle::fixture(1)), sim_world), TurnOrder::Ahead);
        m.target = Some(Ge3DPoint { x: 2.5, y: 0.5, z: 0.0 });
        assert_eq!(next_flight_state(&mut m, Some(UnitHandle::fixture(1)), sim_world), TurnOrder::Right);
    }

    impl Mock {
        fn runway(&self, cruise: f32) -> RunwayStart {
            RunwayStart {
                speeds: self.speeds,
                cruise,
                position: Ge3DPoint { x: self.at.m[0][3], y: self.at.m[1][3], z: self.at.m[2][3] },
                base: [self.base_at.m[0][3], self.base_at.m[1][3]],
                navy_yard: self.base_class.unit_type == known::unit::B_NAVY_YARD,
            }
        }
    }

    #[test]
    fn runway_samples_current_terrain_and_preserves_exploration_but_carrier_uses_deck_height() {
        use crate::units::goal_obj::GoalMutation;
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        world.set_standalone_rate(2, 1.);
        let mut plane = Box::new(crate::world::Unit::new(true));
        plane.rts.object_kind = ObjectKind::ComplexUnit;
        plane.complex.goal_state =
            Some(world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalExplore, false, 0));
        let (_, unit) = world.units_mut().insert(plane, true);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (idx, _) = map.take_next_tile(4.5).unwrap();
        map.set_grid_slot(0, 0, Some(idx));
        world.install_map(map);
        let check = |world: &mut crate::World, runway, expected| {
            let point = Ge3DPoint { x: 0.25, y: 0.5, z: 6. };
            let (goal, keep) = FlightGoal { unit: Some(unit), point, runway }.prepare_in(world);
            assert_eq!(keep, runway);
            let crate::world::GoalKind::Location(location) = &world.goals().get(goal).unwrap().state else {
                panic!("expected a location")
            };
            assert_eq!(location.location, [0.25, 0.5, expected]);
            assert!(location.forced_move);
        };
        check(&mut world, true, 4.5);
        world.map_mut().unwrap().tile_mut(0, 0).unwrap().set_height(-3.);
        check(&mut world, true, 0.);
        check(&mut world, false, 6.);
    }

    #[test]
    fn a_runway_uses_the_dispatch_altitude_and_the_linked_base_type() {
        use crate::ids::ClassId;
        let mut world = crate::World::new();
        let mut dispatch = crate::world::UnitClass::new();
        dispatch.fields.cruise_altitude = 5.5;
        let class = world.unit_classes_mut().insert(ClassId::new(1), dispatch);
        let mut base_class = crate::world::UnitClass::new();
        base_class.fields.unit_type = known::unit::B_NAVY_YARD;
        world.unit_classes_mut().insert(ClassId::new(2), base_class);
        let mut base = Box::new(crate::world::Unit::new(true));
        base.rts.object_kind = ObjectKind::ComplexUnit;
        base.unit.unit_class = Some(ClassId::new(2));
        let (base, _) = world.units_mut().insert(base, false);
        let mut plane = Box::new(crate::world::Unit::new(true));
        plane.rts.object_kind = ObjectKind::ComplexUnit;
        plane.complex.home_base = Some(base);
        let (_, unit) = world.units_mut().insert(plane, false);
        let plane = world.units_mut().get_by_handle_mut(unit).unwrap();
        let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
        path.push_back(Default::default());
        plane.waypoints = Some(Box::new(path));
        let landing = RunwayStart::begin(crate::units::step::UnitStep::for_tick(&mut world, unit), Some(class), true);
        assert!(world.units().get_by_handle(unit).unwrap().waypoints.as_ref().unwrap().is_empty());
        assert_eq!(landing.cruise, 5.5);
        assert!(landing.navy_yard);
        assert!(!RunwayStart::read(&world, Some(unit), Some(class), false).navy_yard);
        world.units_mut().remove(base);
        assert!(!RunwayStart::read(&world, Some(unit), Some(class), true).navy_yard);
    }

    #[test]
    fn a_runway_approach_lines_up_descends_and_lands_at_the_airport() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        let start = m.runway(4.0);
        approach_runway(
            &mut m,
            Some(UnitClassHandle::fixture(9)),
            start,
            Some(UnitHandle::fixture(1)),
            0,
            1,
            sim_world,
        );
        // the turning radius ceil(4) = 4: run 6, the turn 6 / tan(30) + 6
        let turn = 6.0 / ee_base::math::um::um_tan(APPROACH_ANGLE) + 6.0;
        assert_eq!(m.log[0], format!("path 2.5 3.5 -> 10.5 {} 4 true", turn + 17.5));
        assert_eq!(
            m.log[1..].to_vec(),
            vec![
                "add 10.5 23.5 2 false".to_string(),
                "add 10.5 17.5 0.6 false".into(),
                "add 10.5 13.5 0.1 false".into(),
                "add 10.5 11.5 0.1 false".into(),
                "add 10.5 10.5 0.1 false".into(),
                "goal 10.5 10.5".into(),
            ]
        );
    }

    #[test]
    fn a_navy_yard_approach_ends_on_its_pier_and_snaps_the_low_point() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        m.base_class = class(EEUnitCategory::kUnitCategoryNavalBuilding, 0.0);
        m.base_class.unit_type = known::unit::B_NAVY_YARD;
        let start = m.runway(4.0);
        approach_runway(
            &mut m,
            Some(UnitClassHandle::fixture(9)),
            start,
            Some(UnitHandle::fixture(1)),
            1,
            0,
            sim_world,
        );
        assert!(m.log.contains(&"add 21 10.5 1.2 true".to_string()), "{:?}", m.log);
        assert_eq!(m.log.last().unwrap(), "goal 12 10.5");
    }

    #[test]
    fn a_runway_take_off_rolls_low_then_climbs() {
        let sim_world = &mut crate::World::new();
        let mut m = mock(TurnOrder::Ahead);
        let start = m.runway(4.0);
        take_off_from_runway(
            &mut m,
            Some(UnitClassHandle::fixture(9)),
            start,
            Some(UnitHandle::fixture(1)),
            -1,
            0,
            sim_world,
        );
        assert_eq!(m.log, vec!["add -0.5 3.5 0.1 false", "add -4.5 3.5 3 false", "fly -4.5 3.5 3"]);
        assert_eq!(runway_direction(0), (0, 1));
        assert_eq!(runway_direction(7), (-1, 0));
    }

    #[test]
    fn a_plane_arrives_within_half_a_tile_or_braking_when_slow() {
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::unit::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.physical_model.location.m = at(2.5, 3.5, 4.0).m;
        let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
        path.push_back(crate::units::waypoints::EeUnitsWaypoint { location: [2.9, 3.5, 9.], ..Default::default() });
        u.waypoints = Some(Box::new(path));
        let (id, _) = world.units_mut().insert(u, false);
        let mut approach = Approach::read(&world, None, world.units().get(id).unwrap());
        assert!(approach.arrived(1.0, false));
        approach.target.x = 3.1;
        assert!(!approach.arrived(1.0, false));
        approach.command = EEUnitActionID::kActionBrake;
        assert!(approach.arrived(0.05, false));
        assert!(!approach.arrived(0.05, true), "an animal stops at 0");
        assert!(approach.arrived(0.0, true));
        approach.traffic = 2;
        assert!(!approach.arrived(0.0, false));
    }

    #[test]
    fn landing_triggers_only_request_a_bomb_callback_for_a_loaded_bomber() {
        let sim_world = &mut crate::World::new();
        use crate::ids::ClassId;
        use crate::world::{Unit, UnitClass};
        let mut world = crate::World::new();
        let projectile = ClassId::new(1);
        let mut bomb = UnitClass::new();
        bomb.fields.category = EEUnitCategory::kUnitCategoryBomb;
        world.unit_classes_mut().insert(projectile, bomb);
        let mut dispatch = UnitClass::new();
        dispatch.links.projectile_class = Some(projectile);
        dispatch.fields.ammunition = 1;
        let class = world.unit_classes_mut().insert(ClassId::new(2), dispatch);
        let mut plane = Box::new(Unit::new(true));
        plane.complex.velocity = 1.;
        plane.complex.ammunition = 1;
        let (id, unit) = world.units_mut().insert(plane, true);
        let query = crate::units::unit_queries::UnitQueries { unit, class: Some(class) };
        let check = |world: &crate::World, event| landing_condition(query.resolve(world), event, false, sim_world);
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerUnitInWeaponRange), Some(Landing::CheckBomb));
        world.units_mut().get_mut(id).unwrap().complex.ammunition = 0;
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerUnitInWeaponRange), Some(Landing::Answer(true)));
        let other = crate::units::unit_queries::UnitQueries { unit, class: None };
        assert_eq!(
            landing_condition(other.resolve(&world), EEUnitTriggerID::kTriggerUnitInWeaponRange, false, sim_world),
            None
        );
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerDyingAnimationFinished), Some(Landing::Answer(false)));
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerHoldingPatternComputed), Some(Landing::Answer(true)));
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerInvalid), None);
    }

    #[test]
    fn standalone_aircraft_snap_to_the_same_ground_for_routes_and_landing() {
        use crate::units::cls_move::waypoint_height_in;
        let mut world = crate::World::new();
        world.set_standalone_rate(2, 1.);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.size = 12;
        map.terrain.create_flat_mesh(6, 6);
        let outside = Ge3DPoint::new(-2., 6., 1.);
        let (x, y) = map.terrain.closest_tile_to_point(outside);
        assert!(map.terrain.is_valid_tile(x as u32, y as u32));
        map.reserve_tiles(1);
        map.reset_grid(144);
        let (id, _) = map.take_next_tile(3.5).unwrap();
        map.set_grid_slot(x as usize, y as usize, Some(id));
        world.install_map(map);
        assert_eq!(waypoint_height_in(&world, outside, false), None);
        assert_eq!(waypoint_height_in(&world, outside, true), Some(3.5));
        assert_eq!(waypoint_ground(&world, outside), 3.5);
    }

    #[test]
    fn waypoint_ground_clamps_water_and_climb_does_not_need_a_map() {
        let sim_world = &mut crate::World::new();
        use crate::world::{Map, Unit};
        let mut world = crate::World::new();
        let mut plane = Box::new(Unit::new(true));
        plane.rts.object_kind = ObjectKind::ComplexUnit;
        plane.physical_model.location.m[2][3] = 4.;
        plane.complex.has_arrived = true;
        plane
            .waypoints
            .get_or_insert_with(Default::default)
            .push_back(super::super::waypoints::EeUnitsWaypoint { location: [1.5, 0.5, 3.], ..Default::default() });
        let (_, unit) = world.units_mut().insert(plane, true);
        let query = crate::units::unit_queries::UnitQueries { class: None, unit };
        let state = WaypointState::read(query.resolve(&world), AltitudeCheck::Climb, sim_world);
        assert_eq!(state.climb, -1.);
        assert_eq!(state.count, 1);
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (slot, _) = map.take_next_tile(-2.).unwrap();
        map.set_grid_slot(1, 0, Some(slot));
        world.install_map(map);
        let water = WaypointState::read(query.resolve(&world), AltitudeCheck::Landable, sim_world);
        assert_eq!(water.ground, 0.);
        assert_eq!(water.climb, -1.);
        let check = |event, animal| landing_condition(query.resolve(&world), event, animal, sim_world);
        for animal in [false, true] {
            assert_eq!(check(EEUnitTriggerID::kTriggerWaypointIsHigherElevation, animal), Some(Landing::Answer(false)));
            assert_eq!(check(EEUnitTriggerID::kTriggerWaypointIsLowerElevation, animal), Some(Landing::Answer(true)));
            assert_eq!(check(EEUnitTriggerID::kTriggerWaypointInAir, animal), Some(Landing::Answer(true)));
            assert_eq!(check(EEUnitTriggerID::kTriggerWaypointOnGround, animal), Some(Landing::Answer(false)));
        }
        assert_eq!(check(EEUnitTriggerID::kTriggerFlightTimeAlarm, true), None);
    }

    #[test]
    fn landing_only_checks_a_moving_carrier_while_the_link_and_movement_goal_are_live() {
        let sim_world = &mut crate::World::new();
        use crate::ids::ClassId;
        use crate::world::{Unit, UnitClass};
        let mut world = crate::World::new();
        let mut ship = UnitClass::new();
        ship.fields.category = EEUnitCategory::kUnitCategoryNavalBuilding;
        ship.fields.air_traffic_type = 2;
        let class = ClassId::new(1);
        world.unit_classes_mut().insert(class, ship);
        let mut base = Box::new(Unit::new(true));
        base.unit.unit_class = Some(class);
        base.unit.hit_points = 1;
        let (home, _) = world.units_mut().insert(base, true);
        let mut plane = Box::new(Unit::new(true));
        plane.rts.object_kind = ObjectKind::ComplexUnit;
        plane.complex.home_base = Some(home);
        let (plane, unit) = world.units_mut().insert(plane, true);
        let query = crate::units::unit_queries::UnitQueries { unit, class: None };
        let check = |world: &crate::World, event| landing_condition(query.resolve(world), event, false, sim_world);
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerAirtrafficControllerMoved), Some(Landing::Answer(false)));
        let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalLocation, false, 0);
        world.units_mut().get_mut(plane).unwrap().complex.goal_state = Some(goal);
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerAirtrafficControllerMoved), Some(Landing::CheckCarrier));
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerAirportDestroyed), Some(Landing::Answer(false)));
        world.units_mut().remove(home);
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerAirtrafficControllerMoved), Some(Landing::Answer(false)));
        assert_eq!(check(&world, EEUnitTriggerID::kTriggerAirportDestroyed), Some(Landing::Answer(true)));
    }
}

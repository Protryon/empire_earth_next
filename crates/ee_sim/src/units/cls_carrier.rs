//! The landing aircraft's flight plans of `EEUnitClass` (the unit classes cluster, round 1; EEUnitClassAir.cpp until
//! this round): the take-off from the ground (`LandableReturnToAirport`), the carrier's take-off point
//! (`RouteDockWaypoint`), the carrier approach and take-off (`ApproachCarrier`, `TakeOffFromCarrier`), whether the
//! carrier moved (`IsAwayFromGoal`), and the airplane's two `ActionChanged` operations (the circling side, the
//! holding pattern). The C++ members keep their UCBD notes around one call of the entry points in
//! cls_carrier_host.rs.
//!
//! The world is the [`CarrierHost`] (the movement bodies' [`MoveHost`] and the carrier's tag points, the plane's
//! orientation, scale and goal, the members with notes of their own). `AddWaypointAt` and `PathToward` are
//! cls_move.rs' bodies, called directly (they have no notes).
//!
//! Determinism (RUST_PLAN 2.1): the C++'s float operations in order (`Apply` as ee_base's `apply_point`, `UMCeil`,
//! `UMTan`, `UMSin`, `UMCos`, `UMArcTan2` as ee_base's), `(long)` of a float as a truncation, the random draws
//! where the C++ drew them.

// The C++'s negated float comparisons are kept as written; `c_long` casts are needed on LP64.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::unnecessary_cast)]

use crate::units::cls_move::{add_waypoint_at, MoveHost, RouteEdit};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};
use ee_base::math::um::{lrintf, um_arctan2, um_cos, um_sin, um_tan};
use ee_base::random::RandomStream;
use std::sync::Arc;

/// `kActionTakeoff`, `kActionBrake`, the Sp15 space fighter's unit type, the approach's angle (`kLandableAngle`)
/// cbindgen:ignore
mod k {
    pub const ACTION_TAKEOFF: i32 = 1000;
    pub const ACTION_BRAKE: i32 = 1014;
    pub const TYPE_SP15_SPACE_FIGHTER: u64 = 0x2f6;
    #[allow(clippy::approx_constant)] // the original's constant (0x447040)
    pub const LANDABLE_ANGLE: f32 = 0.523_598_8;
    pub const HALF_PI: f32 = 1.570_796_4;
}
use k::*;

/// Only a space map needs a physical turning distance. Every map may
/// require a draw once both directions have been tested.
pub struct CircleInput {
    pub turn_rates: Option<(f32, f32)>,
    pub random: Arc<RandomStream>,
}

/// The current plane type and action together with the dispatch class altitude.
pub struct FlightCommand {
    pub(super) cruise: f32,
    pub(super) command: i32,
    pub(super) unit_type: u64,
}

pub trait CarrierHost: MoveHost {
    /// the unit's `mStats` record
    fn stats(&mut self, unit: u64) -> EeUnitsUnitClassUpgradeFields;
    /// `mHomeBase`
    fn home_base(&mut self, unit: u64) -> u64;
    /// the carrier's tag point `index` of its animation at the plane's frame in the carrier's location scaled by its
    /// stats (`EETagPointList::Scale`, `GetPoint`); None when the carrier's model has no tag points there
    fn tag(&mut self, carrier: u64, plane: u64, index: i32) -> Option<Ge3DPoint>;
    /// The dispatch class supplies altitude, the live aircraft supplies type and command.
    fn flight_command(&mut self, class: u64, unit: u64) -> FlightCommand;
    /// `SetTransformation(its location at p, true)`; `mPhysicalModel.SetScale(s)`
    fn set_position(&mut self, unit: u64, p: Ge3DPoint);
    fn set_scale(&mut self, unit: u64, s: f32);
    /// the class's `RouteDockWaypoint(unit)` (its UCBD note) and `FlyToGoal(p, unit)`
    fn route_dock_waypoint(&mut self, class: u64, unit: u64);
    fn fly_to_goal(&mut self, class: u64, p: Ge3DPoint, unit: u64);
    /// Publish the waypoints, braking heading and goal for the same aircraft.
    fn land(&mut self, unit: u64, landing: Landing);
    /// `EELocationGoalPoint(unit->GetGoal())`
    fn location_goal_point(&mut self, unit: u64) -> Ge3DPoint;
    /// Keep the starting position before assigning the airport. The route
    /// uses its live tile after any home change or kill callback.
    fn start_holding(&mut self, class: u64, unit: u64) -> Option<Arc<RandomStream>>;
    /// Disable commands and take the height of the route left by path callbacks.
    fn finish_holding(&mut self, class: u64, unit: u64, side: CircleSide);
    /// `gWorld.mMap->mTerrainMesh.GetIsSpaceMap()`; `gContinentManager.CanGetTo(unit, x, y)`
    fn circling_map(&mut self, unit: u64) -> CircleInput;
    fn can_get_to(&mut self, unit: u64, x: i32, y: i32) -> bool;
}

fn stats<H: CarrierHost + ?Sized>(h: &mut H, unit: u64) -> EeUnitsUnitClassUpgradeFields {
    h.stats(unit)
}

fn at(x: f32, y: f32, z: f32) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

/// `UMCeil`: rounds to nearest, then steps up when that went down.
pub fn um_ceil(value: f32) -> i32 {
    let r = lrintf(value);
    if (r as f32) < value {
        r.wrapping_add(1)
    } else {
        r
    }
}

fn set_position(t: &mut GeTransformation, p: Ge3DPoint) {
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
}

impl crate::units::step::UnitStep<'_> {
    /// `LandableReturnToAirport` keeps the old path without traffic control.
    /// Install both legs before the flight callback. The callback receives
    /// the climb point without the terrain offset added to the waypoint.
    pub(super) fn return_to_airport(mut self, class: u64) -> Option<Ge3DPoint> {
        let (plane, kind) = super::rec::unit_and_class_in(self.world, self.handle)?;
        super::cls_air::air_control_in(self.world, plane, kind)?;
        let ground = plane.rts.mTile.and_then(|at| self.world.map()?.tile_at_pos(at)).map_or(0., |t| t.height());
        let t = plane.physical_model.location;
        self.drop_path();
        let mut roll = t.apply_point(at(0., 3., 0.));
        roll.z = ground;
        RouteEdit::Flight { from: None, to: roll, snap: true }.install(&mut self);
        let mut climb = t.apply_point(at(0., 7., 0.));
        climb.z = self.world.unit_classes().by_handle(class).map_or(0., |c| c.fields.mCruiseAltitude) * 0.75;
        if ground > climb.z {
            climb.z += ground;
        }
        RouteEdit::Flight { from: None, to: climb, snap: true }.install(&mut self);
        self.world.units_mut().get_mut(self.key?)?.complex.mOrientation = t.orientation();
        Some(climb)
    }
}

/// `EEUnitClass::RouteDockWaypoint(unit)`: drops the path and adds a waypoint at the home carrier's take-off point
/// (tag point 2; its centre without tags).
#[cfg(test)]
pub fn route_dock_waypoint<H: CarrierHost + ?Sized>(h: &mut H, unit: u64) {
    let carrier = h.home_base(unit);
    let c = h.location(carrier);
    h.drop_path(unit);
    let target = dock_point(&c, h.tag(carrier, unit, 2));
    add_waypoint_at(h, unit, target.x, target.y, target.z, true);
}

pub(super) fn dock_point(center: &GeTransformation, tag: Option<Ge3DPoint>) -> Ge3DPoint {
    tag.unwrap_or(at(center.x(), center.y(), 1.))
}

/// `EEUnitClass::ApproachCarrier(unit, steep)`: the turn, descent and touch-down onto the home carrier's deck (tag
/// point 0; `steep`: the full approach at any height), or the deck's stop point (tag 2) when braking; the deck
/// becomes the move goal.
pub fn approach_carrier<H: CarrierHost + ?Sized>(h: &mut H, cls: u64, unit: u64, steep: bool) {
    let carrier = h.home_base(unit);
    let position = h.path_input(unit).position;
    h.drop_path(unit);
    let Some(mut deck) = h.tag(carrier, unit, 0) else { return };
    let FlightCommand { cruise, command, .. } = h.flight_command(cls, unit);
    let descent = if command == ACTION_BRAKE {
        deck = h.tag(carrier, unit, 2).expect("tags");
        None
    } else {
        let s = stats(h, unit);
        Some(Descent { position, cruise, steep, length: s.mMaxVelocity / s.mMaxAngularVelocity })
    };
    let center = h.location(carrier);
    h.land(unit, Landing { center, deck, descent });
}

/// Braking uses the stop point and heading directly. A descent first
/// follows the turn and glide legs, then continues to the carrier center.
pub struct Landing {
    center: GeTransformation,
    deck: Ge3DPoint,
    descent: Option<Descent>,
}

struct Descent {
    position: Ge3DPoint,
    cruise: f32,
    steep: bool,
    length: f32,
}

impl Landing {
    fn route(self, mut install: impl FnMut(RouteEdit)) -> Option<GeOrientation> {
        let Self { center, deck, descent } = self;
        let mut flight = |from, to| install(RouteEdit::Flight { from, to, snap: true });
        let Some(Descent { mut position, cruise, steep, length }) = descent else {
            flight(None, deck);
            return Some(center.orientation());
        };
        let height = position.z;
        let mut t = center;
        set_position(&mut t, deck);
        let count = um_ceil(length);
        let run = count as f32 * 1.5;
        let far = run / um_tan(LANDABLE_ANGLE) + run;
        let dx = position.x - (deck.x - far);
        if dx * dx + (position.y - deck.y) * (position.y - deck.y) <= count as f32 * 2.5 {
            let waypoint = at(deck.x, deck.y, cruise * 0.7);
            flight(Some(position), waypoint);
            position = waypoint;
        }
        if steep || cruise <= height {
            let mut waypoint = t.apply_point(at(0.0, -far, 0.0));
            waypoint.z = cruise;
            flight(Some(position), waypoint);
        }
        if steep || deck.z + (cruise - deck.z) * 0.3 <= height {
            let mut waypoint = t.apply_point(at(0.0, -run, 0.0));
            waypoint.z = deck.z + (cruise - deck.z) * 0.3;
            flight(None, waypoint);
        }
        flight(None, deck);
        flight(None, at(center.x(), center.y(), center.z()));
        None
    }

    /// A missing or recycled movement goal requires queue callbacks after
    /// this edit. Never clear the queue with the world borrowed.
    pub(super) fn install(self, mut step: super::step::UnitStep<'_>) -> Option<Ge3DPoint> {
        let deck = self.deck;
        let orientation = self.route(|edit| edit.install(&mut step));
        if let Some(o) = orientation {
            if let Some(plane) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                plane.complex.mOrientation = o;
            }
        }
        (!step.move_deck_goal(deck)).then_some(deck)
    }
}

/// `EEUnitClass::TakeOffFromCarrier(unit)`: on take-off, sits at the deck start (tag point 0) scaled by its height
/// and heads for the take-off point; otherwise flies off the deck end (tag point 2) toward the goal.
pub fn take_off_from_carrier<H: CarrierHost + ?Sized>(h: &mut H, cls: u64, unit: u64) {
    let carrier = h.home_base(unit);
    let c = h.location(carrier);
    let (x, y) = (c.x(), c.y());
    h.drop_path(unit);
    let (start, end) = match h.tag(carrier, unit, 0) {
        Some(start) => (start, h.tag(carrier, unit, 2).expect("tags")),
        None => (at(x, y, 1.0), at(x, y, 1.0)),
    };
    let FlightCommand { cruise, command, unit_type } = h.flight_command(cls, unit);
    if command == ACTION_TAKEOFF {
        h.set_position(unit, start);
        let scale = stats(h, unit).mScale;
        if start.z >= cruise {
            h.set_scale(unit, scale);
        } else {
            let half = start.z / cruise * 0.5;
            h.set_scale(unit, scale * (half + 0.5));
        }
        h.route_dock_waypoint(cls, unit);
    } else {
        let mut t = h.location(carrier);
        set_position(&mut t, end);
        let ahead = if unit_type == TYPE_SP15_SPACE_FIGHTER { 3.0 } else { 10.0 };
        let target = t.apply_point(at(0.0, ahead, 0.0));
        add_waypoint_at(h, unit, target.x, target.y, cruise * 0.7, true);
        h.fly_to_goal(cls, target, unit);
    }
}

/// `EEUnitClass::IsAwayFromGoal(unit)`: the move goal is more than 1 from the home carrier's deck point (tag 0).
pub fn is_away_from_goal<H: CarrierHost + ?Sized>(h: &mut H, unit: u64) -> bool {
    let carrier = h.home_base(unit);
    let t = h.location(carrier);
    let deck = h.tag(carrier, unit, 0).unwrap_or(at(t.x(), t.y(), 1.0));
    let goal = h.location_goal_point(unit);
    !(deck.distance_to_squared(goal) <= 1.0)
}

/// Runs `f` mutably on `unit`'s `EeUnitsComplexUnitFields`.
fn with_cx_mut<H: CarrierHost + ?Sized>(
    h: &mut H,
    unit: u64,
    f: impl FnOnce(&mut crate::units::unit_fields::EeUnitsComplexUnitFields),
) {
    h.edit_cx(unit, f);
}

/// The side determines the aircraft physics order.
#[derive(Clone, Copy)]
pub enum CircleSide {
    Left = 0,
    Right = 1,
}

impl CircleSide {
    fn draw(random: &RandomStream) -> Self {
        if random.generate() < 0.5 {
            Self::Left
        } else {
            Self::Right
        }
    }

    pub(super) fn apply(self, cx: &mut crate::units::unit_fields::EeUnitsComplexUnitFields) {
        if cx.mCurrentPhysicsOrder != self as u32 {
            cx.mCurrentPhysicsOrder = self as u32;
        }
    }
}

fn set_order<H: CarrierHost + ?Sized>(h: &mut H, unit: u64, side: CircleSide) {
    with_cx_mut(h, unit, |cx| side.apply(cx));
}

/// `EEAirplaneCircleSide`: the circling side (physics order 0 left, 1 right); on space maps toward the side the
/// plane can reach (one turning circle out, then two), else at random.
pub fn circle_side<H: CarrierHost + ?Sized>(h: &mut H, unit: u64) {
    let CircleInput { turn_rates, random } = h.circling_map(unit);
    let Some((velocity, angular)) = turn_rates else {
        set_order(h, unit, CircleSide::draw(&random));
        return;
    };
    let distance = um_ceil(velocity / angular) as f32;
    let t = h.location(unit);
    let angle = um_arctan2(t.m[1][0], t.m[0][0]);
    let left = angle - HALF_PI;
    let right = angle + HALF_PI;
    let near = |h: &mut H, side: f32, d: f32| {
        let x = (t.x() - um_sin(side) * d) as i32;
        let y = (um_cos(side) * d + t.y()) as i32;
        h.can_get_to(unit, x, y)
    };
    let left_near = near(h, left, distance);
    let right_near = near(h, right, distance);
    if left_near && !right_near {
        set_order(h, unit, CircleSide::Left);
    } else if !left_near && right_near {
        set_order(h, unit, CircleSide::Right);
    } else {
        let left_near = near(h, left, distance * 2.0);
        let right_near = near(h, right, distance * 2.0);
        if left_near && !right_near {
            set_order(h, unit, CircleSide::Left);
        } else if !left_near && right_near {
            set_order(h, unit, CircleSide::Right);
        } else {
            set_order(h, unit, CircleSide::draw(&random));
        }
    }
}

/// `EEAirplaneHoldingPattern`: circles over its home airport at cruising height (a home base found first; killed
/// when there is none), not commandable.
pub fn holding_pattern<H: CarrierHost + ?Sized>(h: &mut H, cls: u64, unit: u64) {
    let Some(random) = h.start_holding(cls, unit) else { return };
    h.finish_holding(cls, unit, CircleSide::draw(&random));
}

impl crate::units::step::UnitStep<'_> {
    /// Update only the live movement goal. An absent or recycled link
    /// requires a new flight goal once the caller releases this borrow.
    pub(super) fn move_deck_goal(self, deck: Ge3DPoint) -> bool {
        let id = self.key.and_then(|key| self.world.units().get(key)).and_then(|u| u.complex.mGoalState);
        let goal = super::goal_obj::GoalLink::read(self.world, id);
        if goal.movement().is_none() {
            return false;
        }
        let handle = goal.handle;
        super::goal_calls::goal_set_location_point_any_in(self.world, handle, [deck.x, deck.y, deck.z]);
        true
    }
}

#[cfg(test)]
#[path = "cls_carrier_tests.rs"]
mod tests;

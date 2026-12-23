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

use crate::ids::{UnitClassHandle, UnitHandle};
use crate::units::cls_move::{add_waypoint_at, MoveHost, RouteEdit};
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};
use ee_base::math::um::{lrintf, um_arctan2, um_cos, um_sin, um_tan};

/// `kActionTakeoff`, `kActionBrake`, the Sp15 space fighter's unit type, the approach's angle (`kLandableAngle`)
/// cbindgen:ignore
mod k {
    pub const ACTION_TAKEOFF: i32 = 1000;
    pub const ACTION_BRAKE: i32 = 1014;
    pub const TYPE_SP15_SPACE_FIGHTER: u64 = ee_data::known::unit::SP15_SPACE_FIGHTER as u64;
    #[allow(clippy::approx_constant)] // the original's constant (0x447040)
    pub const LANDABLE_ANGLE: f32 = 0.523_598_8;
    pub const HALF_PI: f32 = 1.570_796_4;
}
use k::*;

/// The current plane type and action together with the dispatch class altitude.
pub struct FlightCommand {
    pub(super) cruise: f32,
    pub(super) command: i32,
    pub(super) unit_type: u64,
}

pub trait CarrierHost: MoveHost {
    /// the unit's `mStats` record
    fn stats(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsUnitClassUpgradeFields;
    /// `mHomeBase`
    #[cfg(test)]
    fn home_base(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    /// the carrier's tag point `index` of its animation at the plane's frame in the carrier's location scaled by its
    /// stats (`EETagPointList::Scale`, `GetPoint`); None when the carrier's model has no tag points there
    #[cfg(test)]
    fn tag(&mut self, carrier: Option<UnitHandle>, plane: Option<UnitHandle>, index: i32) -> Option<Ge3DPoint>;
    /// The dispatch class supplies altitude, the live aircraft supplies type and command.
    #[cfg(test)]
    fn flight_command(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> FlightCommand;
    /// `SetTransformation(its location at p, true)`; `mPhysicalModel.SetScale(s)`
    fn set_position(&mut self, unit: Option<UnitHandle>, p: Ge3DPoint, sim_world: &mut crate::World);
    fn set_scale(&mut self, unit: Option<UnitHandle>, s: f32, sim_world: &mut crate::World);
    /// the class's `RouteDockWaypoint(unit)` (its UCBD note) and `FlyToGoal(p, unit)`
    fn route_dock_waypoint(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn fly_to_goal(
        &mut self,
        class: Option<UnitClassHandle>,
        p: Ge3DPoint,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    /// Publish the waypoints, braking heading and goal for the same aircraft.
    fn land(&mut self, unit: Option<UnitHandle>, landing: Landing, sim_world: &mut crate::World);
    /// `EELocationGoalPoint(unit->GetGoal())`
    #[cfg(test)]
    fn location_goal_point(&mut self, unit: Option<UnitHandle>) -> Ge3DPoint;
    /// Keep the starting position before assigning the airport. The route
    /// uses its live tile after any home change or kill callback. Draw only after the route is installed.
    fn hold(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    /// Resolve both reachability pairs before any tie-break draw.
    fn circle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
}

fn stats<H: CarrierHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> EeUnitsUnitClassUpgradeFields {
    h.stats(unit, sim_world)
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

/// The airplane draws a turn direction after route publication. A spaceship
/// retains its current order and uses the flight-height store, including signed zero.
#[derive(Clone, Copy)]
pub(super) enum RouteHeight {
    Flight,
    Holding(CircleSide),
    Spaceship,
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn holding_route(
        &mut self,
        class: Option<UnitClassHandle>,
        from: Ge3DPoint,
        home: Option<UnitHandle>,
    ) -> bool {
        if home.is_none() {
            return false;
        }
        self.drop_path();
        let Some(base) = self.world.units().get_by_handle(home) else { return false };
        let cruise = self.world.unit_classes().by_handle(class).map_or(0., |c| c.fields.mCruiseAltitude);
        let to = Ge3DPoint::new(base.rts.mTileX as f32 + 1.5, base.rts.mTileY as f32 + 1.5, cruise);
        RouteEdit::Flight { from: Some(from), to, snap: true }.install(self);
        true
    }

    pub(super) fn route_height_point(&mut self, mode: RouteHeight) -> Option<[f32; 3]> {
        let plane = self.world.units_mut().get_mut(self.key?)?;
        if let RouteHeight::Holding(side) = mode {
            side.apply(&mut plane.complex);
        }
        if !matches!(mode, RouteHeight::Flight) {
            plane.complex.mIsCommandable = false;
        }
        plane.waypoints.as_deref()?.front().map(|wp| wp.location)
    }

    #[cfg(not(test))]
    pub(super) fn update_route_height(&mut self, class: Option<UnitClassHandle>, mode: RouteHeight) {
        use super::uc_body::UnitEdit;
        let Some(point) = self.route_height_point(mode) else { return };
        let value = super::ucn_noted::height_at_in(self.world, class, UnitHandle::opt_u64(self.handle), point);
        let edit = match mode {
            RouteHeight::Flight | RouteHeight::Spaceship => UnitEdit::FlightHeight(value),
            RouteHeight::Holding(_) => UnitEdit::Height(value),
        };
        edit.apply_in(self.world, self.handle);
    }
}

impl crate::units::step::UnitStep<'_> {
    /// `LandableReturnToAirport` keeps the old path without traffic control.
    /// Install both legs before the flight callback. The callback receives
    /// the climb point without the terrain offset added to the waypoint.
    pub(super) fn return_to_airport(mut self, class: Option<UnitClassHandle>) -> Option<Ge3DPoint> {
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
pub fn route_dock_waypoint<H: CarrierHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let carrier = h.home_base(unit);
    let c = h.location(carrier, sim_world);
    h.drop_path(unit);
    let target = dock_point(&c, h.tag(carrier, unit, 2));
    add_waypoint_at(h, unit, target.x, target.y, target.z, true, sim_world);
}

pub(super) fn dock_point(center: &GeTransformation, tag: Option<Ge3DPoint>) -> Ge3DPoint {
    tag.unwrap_or(at(center.x(), center.y(), 1.))
}

/// `EEUnitClass::ApproachCarrier(unit, steep)`: the turn, descent and touch-down onto the home carrier's deck (tag
/// point 0; `steep`: the full approach at any height), or the deck's stop point (tag 2) when braking; the deck
/// becomes the move goal.
#[cfg(test)]
pub fn approach_carrier<H: CarrierHost + ?Sized>(
    h: &mut H,
    cls: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    steep: bool,
    sim_world: &mut crate::World,
) {
    let carrier = h.home_base(unit);
    let position = h.path_input(unit, sim_world).position;
    h.drop_path(unit);
    let Some(deck) = h.tag(carrier, unit, 0) else { return };
    let flight = h.flight_command(cls, unit, sim_world);
    let center = h.location(carrier, sim_world);
    let landing = flight.landing(center, deck, position, steep, |braking| {
        if braking {
            DeckApproach::Brake(h.tag(carrier, unit, 2).expect("tags"))
        } else {
            let s = stats(h, unit, sim_world);
            DeckApproach::Glide(s.mMaxVelocity / s.mMaxAngularVelocity)
        }
    });
    h.land(unit, landing, sim_world);
}

pub(super) enum DeckApproach {
    Brake(Ge3DPoint),
    Glide(f32),
}

impl FlightCommand {
    pub(super) fn landing(
        self,
        center: GeTransformation,
        deck: Ge3DPoint,
        position: Ge3DPoint,
        steep: bool,
        approach: impl FnOnce(bool) -> DeckApproach,
    ) -> Landing {
        match approach(self.command == ACTION_BRAKE) {
            DeckApproach::Brake(stop) => Landing { center, deck: stop, descent: None },
            DeckApproach::Glide(length) => {
                Landing { center, deck, descent: Some(Descent { position, cruise: self.cruise, steep, length }) }
            }
        }
    }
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
#[cfg(test)]
pub fn take_off_from_carrier<H: CarrierHost + ?Sized>(
    h: &mut H,
    cls: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let carrier = h.home_base(unit);
    let c = h.location(carrier, sim_world);
    let (x, y) = (c.x(), c.y());
    h.drop_path(unit);
    let (start, end) = match h.tag(carrier, unit, 0) {
        Some(start) => (start, h.tag(carrier, unit, 2).expect("tags")),
        None => (at(x, y, 1.0), at(x, y, 1.0)),
    };
    let launch = DeckLaunch { center: c, start, end, flight: h.flight_command(cls, unit, sim_world) };
    launch.finish(h, cls, unit, sim_world);
}

pub(super) struct DeckLaunch {
    pub center: GeTransformation,
    pub start: Ge3DPoint,
    pub end: Ge3DPoint,
    pub flight: FlightCommand,
}

impl DeckLaunch {
    pub(super) fn finish(
        self,
        h: &mut (impl CarrierHost + ?Sized),
        cls: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let Self { center, start, end, flight: FlightCommand { cruise, command, unit_type } } = self;
        if command == ACTION_TAKEOFF {
            h.set_position(unit, start, sim_world);
            let scale = stats(h, unit, sim_world).mScale;
            if start.z >= cruise {
                h.set_scale(unit, scale, sim_world);
            } else {
                let half = start.z / cruise * 0.5;
                h.set_scale(unit, scale * (half + 0.5), sim_world);
            }
            h.route_dock_waypoint(cls, unit, sim_world);
        } else {
            let mut t = center;
            set_position(&mut t, end);
            let ahead = if unit_type == TYPE_SP15_SPACE_FIGHTER { 3.0 } else { 10.0 };
            let target = t.apply_point(at(0.0, ahead, 0.0));
            add_waypoint_at(h, unit, target.x, target.y, cruise * 0.7, true, sim_world);
            h.fly_to_goal(cls, target, unit, sim_world);
        }
    }
}

/// `EEUnitClass::IsAwayFromGoal(unit)`: the move goal is more than 1 from the home carrier's deck point (tag 0).
#[cfg(test)]
pub fn is_away_from_goal<H: CarrierHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    let carrier = h.home_base(unit);
    let t = h.location(carrier, sim_world);
    let deck = h.tag(carrier, unit, 0).unwrap_or(at(t.x(), t.y(), 1.0));
    let goal = h.location_goal_point(unit);
    away_from_deck(deck, goal)
}

pub(super) fn away_from_deck(deck: Ge3DPoint, goal: Ge3DPoint) -> bool {
    !(deck.distance_to_squared(goal) <= 1.0)
}

/// The side determines the aircraft physics order.
#[derive(Clone, Copy)]
pub enum CircleSide {
    Left = 0,
    Right = 1,
}

impl CircleSide {
    pub(super) fn from_draw(draw: f32) -> Self {
        if draw < 0.5 {
            Self::Left
        } else {
            Self::Right
        }
    }

    /// Check left then right at each radius. Each query can record a CNTQ
    /// observation or assign a planet, so always finish the pair in order.
    pub(super) fn reachable(
        t: GeTransformation,
        (velocity, angular): (f32, f32),
        mut can_reach: impl FnMut((i32, i32)) -> bool,
    ) -> Option<Self> {
        let distance = um_ceil(velocity / angular) as f32;
        let angle = um_arctan2(t.m[1][0], t.m[0][0]);
        for d in [distance, distance * 2.0] {
            let near = |side: f32| ((t.x() - um_sin(side) * d) as i32, (um_cos(side) * d + t.y()) as i32);
            let left = can_reach(near(angle - HALF_PI));
            let right = can_reach(near(angle + HALF_PI));
            if left != right {
                return Some(if left { Self::Left } else { Self::Right });
            }
        }
        None
    }

    pub(super) fn apply(self, cx: &mut crate::units::unit_fields::EeUnitsComplexUnitFields) {
        if cx.mCurrentPhysicsOrder != self as u32 {
            cx.mCurrentPhysicsOrder = self as u32;
        }
    }
}

/// `EEAirplaneCircleSide` rebinds the plane after the random observer.
pub fn circle_side<H: CarrierHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.circle(unit, sim_world);
}

/// `EEAirplaneHoldingPattern`: circles over its home airport at cruising height (a home base found first; killed
/// when there is none), not commandable.
pub fn holding_pattern<H: CarrierHost + ?Sized>(
    h: &mut H,
    cls: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.hold(cls, unit, sim_world);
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
        let handle = goal.id;
        super::goal_calls::goal_set_location_point_any_in(self.world, handle, [deck.x, deck.y, deck.z]);
        true
    }
}

#[cfg(test)]
#[path = "cls_carrier_tests.rs"]
mod tests;

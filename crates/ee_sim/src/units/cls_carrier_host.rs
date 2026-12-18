//! Carrier operations for live aircraft.

#![cfg(not(test))]

use ee_base::math::types::Ge3DPoint;

use crate::units::cls_carrier::{self as cr, CarrierHost};
use crate::units::cls_host::{self, ClsGame};

use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;

fn home_in(world: &crate::World, unit: Option<&crate::world::Unit>) -> u64 {
    unit.filter(|u| u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT)
        .map_or(0, |u| world.units().handle_of_opt(u.complex.mHomeBase))
}

impl CarrierHost for ClsGame<'_> {
    fn stats(&mut self, unit: u64) -> EeUnitsUnitClassUpgradeFields {
        super::unit_queries::UnitQueries { unit, class: 0 }
            .inspect_target_for(self.owner, |t| t.stats().copied().unwrap_or_default())
    }
    fn home_base(&mut self, unit: u64) -> u64 {
        super::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, home_in)
    }
    fn tag(&mut self, carrier: u64, plane: u64, index: i32) -> Option<Ge3DPoint> {
        super::unit_queries::UnitQueries { unit: carrier, class: 0 }
            .inspect_target_for(self.owner, |target| carrier_tag(target, plane, index))
    }
    fn flight_command(&mut self, class: u64, unit: u64) -> cr::FlightCommand {
        crate::units::unit_queries::UnitQueries { unit, class }.inspect_link_for(self.owner, |world, u| {
            let cruise = world.unit_classes().by_handle(class).map_or(0.0, |c| c.fields.mCruiseAltitude);
            let unit_type =
                u.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| u64::from(c.fields.mUnitType));
            cr::FlightCommand { cruise, command: crate::units::cls_air::flight_command(world, unit), unit_type }
        })
    }
    fn set_position(&mut self, unit: u64, p: Ge3DPoint) {
        // the location with the position p, then `SetTransformation(it, true)` (u12a_small.rs)
        let mut scratch =
            super::rec::with_unit_in(self.owner, unit, |u| u.physical_model.location).expect("a live unit");
        scratch.m[0][3] = p.x;
        scratch.m[1][3] = p.y;
        scratch.m[2][3] = p.z;
        crate::units::u12a_small::game::set_transformation_of(self.owner, unit, &scratch.m, true);
    }
    fn set_scale(&mut self, unit: u64, s: f32) {
        use crate::units::uc_body::{UcHost, UnitEdit};
        crate::units::uc_body::game::Game::for_owner(self.owner).edit_unit(unit, UnitEdit::ModelScale(s));
    }
    fn route_dock_waypoint(&mut self, class: u64, unit: u64) {
        super::cls_move_host::RoutePlan::Dock(class).apply(self.owner, unit);
    }
    fn fly_to_goal(&mut self, class: u64, p: Ge3DPoint, unit: u64) {
        #[cfg(not(test))]
        crate::units::uca_air::fly_to_goal(
            &mut crate::units::uc_body::game::Game::for_owner(self.owner),
            class,
            unit,
            [p.x, p.y, p.z],
        );
        #[cfg(test)]
        let _ = (class, unit, p);
    }
    fn land(&mut self, unit: u64, landing: cr::Landing) {
        super::cls_move_host::RoutePlan::Land(landing).apply(self.owner, unit);
    }
    fn location_goal_point(&mut self, unit: u64) -> Ge3DPoint {
        cls_host::movement_goal(self.owner, unit).map(|(_, point)| point).unwrap_or_default()
    }
    fn hold(&mut self, class: u64, unit: u64) {
        super::cls_move_host::RoutePlan::Holding(class, Holding::Begin).apply(self.owner, unit);
    }
    fn circle(&mut self, unit: u64) {
        super::cls_move_host::RoutePlan::Circle.apply(self.owner, unit);
    }
}

pub(super) enum Holding {
    Begin,
    Resume(Ge3DPoint, Option<super::cu_world::PendingLink>),
}

pub(super) enum HoldingPause {
    Kill(Ge3DPoint),
    Release(Ge3DPoint, super::cu_world::PendingLink, super::cu_records::FinalRelease),
    Draw(crate::world::game_hooks::PendingDraw),
}

impl Holding {
    /// Keep the pre-assignment origin. Re-resolve the home and the airport
    /// tile when a final release or a failed assignment called gameplay.
    pub(super) fn advance(self, mut step: super::step::UnitStep<'_>, class: u64) -> Option<HoldingPause> {
        use super::{
            cu_records::{Link, Query},
            cu_world::{LinkChange, PendingLink},
            step::UnitStep,
            uu::PlacementReader,
        };
        let unit = step.handle;
        let world = &mut *step.world;
        let from = match self {
            Self::Begin => {
                let t = super::uu_cases::View(world).transform(unit);
                let from = Ge3DPoint::new(t.x(), t.y(), t.z());
                let plane = super::rec::unit_in(world, unit);
                if home_in(world, plane) == 0 {
                    let airport = plane.and_then(|plane| {
                        let kind = plane.unit.mUnitClass.and_then(|id| world.class(id));
                        let control = super::cls_air::air_control_in(world, plane, kind)?;
                        world
                            .atcs()
                            .get(control)
                            .expect("live AtcId")
                            .slots
                            .first()
                            .map(|slot| slot.airport_ptr() as u64)
                    });
                    let Some(next) = airport else { return Some(HoldingPause::Kill(from)) };
                    let change =
                        LinkChange { previous: Query::HomeBase.get(world, unit) as u64, next, link: Link::HomeBase };
                    if let Some((pending, last)) = PendingLink::begin(UnitStep::for_tick(world, unit), change) {
                        return Some(HoldingPause::Release(from, pending, last));
                    }
                }
                from
            }
            Self::Resume(from, link) => {
                if let Some(link) = link {
                    link.finish(UnitStep::for_tick(world, unit));
                }
                from
            }
        };
        let home = home_in(world, super::rec::unit_in(world, unit));
        if !step.holding_route(class, from, home) {
            return None;
        }
        match step.world.try_gameplay_draw() {
            Ok(draw) => {
                step.update_route_height(class, cr::RouteHeight::Holding(cr::CircleSide::from_draw(draw)));
                None
            }
            Err(wait) => Some(HoldingPause::Draw(wait)),
        }
    }

    pub(super) fn resume(
        class: u64,
        pause: HoldingPause,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
    ) -> Option<super::cls_move_host::RoutePlan> {
        use super::cls_move_host::RoutePlan;
        Some(match pause {
            HoldingPause::Kill(from) => {
                let mut host = super::cu_body::game::Game::for_owner(owner);
                super::cu_body::kill(&mut host, unit, true, false, false);
                RoutePlan::Holding(class, Self::Resume(from, None))
            }
            HoldingPause::Release(from, pending, last) => {
                last.finish(owner);
                RoutePlan::Holding(class, Self::Resume(from, Some(pending)))
            }
            HoldingPause::Draw(wait) => {
                let draw = wait.finish(owner)?;
                RoutePlan::Height(class, cr::RouteHeight::Holding(cr::CircleSide::from_draw(draw)))
            }
        })
    }
}

impl super::step::UnitStep<'_> {
    /// Apply an unambiguous turn to the plane that was queried. A tie needs
    /// a draw after leaving the borrow, then a new lookup of the plane.
    pub(super) fn circle_if_reachable(&mut self) -> bool {
        use super::uu::PlacementReader;
        let world = &mut *self.world;
        let unit = self.handle;
        if !super::rec::MapSource::Order.select(world).is_some_and(|map| map.terrain.is_space_map()) {
            return false;
        }
        let rates = super::unit_queries::UnitQueries { unit, class: 0 }
            .resolve(world)
            .stats()
            .map_or((0., 0.), |s| (s.mMaxVelocity, s.mMaxAngularVelocity));
        let location = super::uu_cases::View(world).transform(unit);
        let Some(side) =
            cr::CircleSide::reachable(location, rates, |tile| crate::astar::cm_unit::can_get_to_in(world, unit, tile))
        else {
            return false;
        };
        if let Some(plane) = self.key.and_then(|key| world.units_mut().get_mut(key)) {
            side.apply(&mut plane.complex);
        }
        true
    }
}

/// `EEUnitClass::LandableReturnToAirport(unit)`.
pub fn ee_units_cr_return_to_airport(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> u8 {
    super::cls_move_host::RoutePlan::ReturnToAirport(class).apply(owner, unit);
    1
}

// The carrier supplies the animation and scaled transform, the plane supplies its frame.
fn carrier_tag(target: super::unit_queries::Target<'_>, plane: u64, index: i32) -> Option<Ge3DPoint> {
    let model = super::host_fwd::UnitModel::linked(target.world, target.unit());
    let location = target.unit().map(|u| u.physical_model.location);
    let scale = target.stats().map_or(0., |s| s.mScale);
    let frame = super::rec::unit_in(target.world, plane).map_or(0, |u| u.physical_model.frame);
    let mounts = model.graphics.weapons(model.handle, model.animation);
    let tag = mounts.chain(usize::try_from(index).ok()?, frame)?;
    let mut location = location.expect("a live carrier");
    crate::geom::graphic::scale(&mut location, scale);
    let offset = tag.offset();
    Some(location.apply_point(offset))
}

/// Read the carrier position before dropping the path, then resolve the deck tag.
pub(super) fn dock_target(step: &mut super::step::UnitStep<'_>) -> Ge3DPoint {
    use super::uu::PlacementReader;
    let carrier = home_in(step.world, super::rec::unit_in(step.world, step.handle));
    let at = super::uu_cases::View(step.world).transform(carrier);
    step.drop_path();
    let target = super::unit_queries::UnitQueries { unit: carrier, class: 0 }.resolve(step.world);
    cr::dock_point(&at, carrier_tag(target, step.handle, 2))
}

/// `EEUnitClass::ApproachCarrier(unit, steep)`.
pub fn ee_units_cr_approach_carrier(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64, steep: u8) {
    cr::approach_carrier(&mut ClsGame::new(owner), class, unit, steep != 0);
}

/// `EEUnitClass::TakeOffFromCarrier(unit)`.
pub fn ee_units_cr_take_off_from_carrier(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    cr::take_off_from_carrier(&mut ClsGame::new(owner), class, unit);
}

/// `EEUnitClass::IsAwayFromGoal(unit)`.
pub fn ee_units_cr_is_away_from_goal(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u8 {
    u8::from(cr::is_away_from_goal(&mut ClsGame::new(owner), unit))
}

/// `EEAirplaneCircleSide(class, unit)`.
pub fn ee_units_cr_circle_side(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) {
    cr::circle_side(&mut ClsGame::new(owner), unit);
}

/// `EEAirplaneHoldingPattern(class, unit)`.
pub fn ee_units_cr_holding_pattern(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    cr::holding_pattern(&mut ClsGame::new(owner), class, unit);
}

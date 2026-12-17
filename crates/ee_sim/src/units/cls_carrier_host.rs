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
    fn start_holding(&mut self, class: u64, unit: u64) -> Option<f32> {
        use super::{
            cls_move::RouteEdit,
            cu_records::{Link, Query},
            cu_world,
            step::UnitStep,
            uu::PlacementReader,
        };
        let mut from = Ge3DPoint::default();
        let mut kill = false;
        cu_world::replace_link(self.owner, unit, |world, unit| {
            let t = super::uu_cases::View(world).transform(unit);
            from = Ge3DPoint::new(t.x(), t.y(), t.z());
            let plane = super::rec::unit_in(world, unit);
            if home_in(world, plane) != 0 {
                return None;
            }
            let airport = plane.and_then(|plane| {
                let kind = plane.unit.mUnitClass.and_then(|id| world.class(id));
                let control = super::cls_air::air_control_in(world, plane, kind)?;
                world.atcs().get(control).expect("live AtcId").slots.first().map(|slot| slot.airport_ptr() as u64)
            });
            kill = airport.is_none();
            Some(cu_world::LinkChange {
                previous: Query::HomeBase.get(world, unit) as u64,
                next: airport?,
                link: Link::HomeBase,
            })
        });
        if kill {
            let mut host = super::cu_body::game::Game::for_owner(self.owner);
            super::cu_body::kill(&mut host, unit, true, false, false);
        }
        let installed = self.owner.tick_session().map(|s| s.random.as_ref());
        let pinned = UnitStep::for_owner(self.owner, unit, |mut step| {
            let home = home_in(step.world, super::rec::unit_in(step.world, unit));
            if home == 0 {
                return None;
            }
            step.drop_path();
            let base = super::rec::unit_in(step.world, home)?;
            let cruise = step.world.unit_classes().by_handle(class).map_or(0., |c| c.fields.mCruiseAltitude);
            let to = Ge3DPoint::new(base.rts.mTileX as f32 + 1.5, base.rts.mTileY as f32 + 1.5, cruise);
            let random = installed.is_none().then(|| step.world.shared.random.clone());
            RouteEdit::Flight { from: Some(from), to, snap: true }.install(&mut step);
            Some(random)
        })?;
        Some(installed.or(pinned.as_deref()).expect("holding stream").generate())
    }
    fn finish_holding(&mut self, class: u64, unit: u64, side: cr::CircleSide) {
        RouteHeight::Holding(side).apply(self.owner, class, unit);
    }
    fn circling_side(&mut self, unit: u64) -> cr::CircleSide {
        use super::uu::PlacementReader;
        let installed = self.owner.tick_session().map(|s| s.random.as_ref());
        let choice = super::step::UnitStep::for_owner(self.owner, unit, |step| {
            let world = step.world;
            let space = super::rec::MapSource::Order.select(world).is_some_and(|map| map.terrain.is_space_map());
            if space {
                let rates = super::unit_queries::UnitQueries { unit, class: 0 }
                    .resolve(world)
                    .stats()
                    .map_or((0., 0.), |s| (s.mMaxVelocity, s.mMaxAngularVelocity));
                let location = super::uu_cases::View(world).transform(unit);
                if let Some(side) = cr::CircleSide::reachable(location, rates, |tile| {
                    crate::astar::cm_unit::can_get_to_in(world, unit, tile)
                }) {
                    return Ok(side);
                }
            }
            Err(installed.is_none().then(|| world.shared.random.clone()))
        });
        choice.unwrap_or_else(|pinned| {
            let random = installed.or(pinned.as_deref()).expect("circling stream");
            cr::CircleSide::from_draw(random.generate())
        })
    }
}

/// Both flight transitions sample the first surviving waypoint. A holding
/// pattern also takes control of the plane after the random draw, even
/// when the route has since been cleared.
pub(super) enum RouteHeight {
    Flight,
    Holding(cr::CircleSide),
}

impl RouteHeight {
    pub(super) fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
        use super::uc_body::UnitEdit;
        super::step::UnitStep::for_owner(owner, unit, |step| {
            let Some(plane) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) else { return };
            if let Self::Holding(side) = self {
                side.apply(&mut plane.complex);
                plane.complex.mIsCommandable = false;
            }
            let Some(point) = plane.waypoints.as_deref().and_then(|path| path.front()).map(|wp| wp.location) else {
                return;
            };
            let value = super::ucn_noted::height_at_in(step.world, class, unit, point);
            let edit = match self {
                Self::Flight => UnitEdit::FlightHeight(value),
                Self::Holding(_) => UnitEdit::Height(value),
            };
            edit.apply_in(step.world, unit);
        });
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
    let mounts = model.assets.graphics.weapons(model.handle, model.animation);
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

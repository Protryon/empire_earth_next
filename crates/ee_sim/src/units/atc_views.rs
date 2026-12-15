//! The live units used by a player's air traffic controls.
//! Copy values out before changing a queue or invoking a unit action.
use super::{atc::*, rec};

const CATEGORY_AIRPLANE: u64 = 3;
const CATEGORY_PLANET_SPACESHIP: u64 = 0x22;

pub(super) struct Live;

fn read<R>(unit: Unit, query: impl FnOnce(&crate::world::UnitView<'_>) -> Option<R>) -> Option<R> {
    if !crate::world::game_hooks::is_installed() {
        return None;
    }
    rec::with_read(|t| {
        let u = rec::unit_view(t, unit as u64)?;
        if !u.is_complex() {
            return None;
        }
        query(&u)
    })
}

impl AtcHost for Live {
    fn weight(&mut self, unit: Unit) -> i32 {
        read(unit, |u| Some(u.class()?.unit_class().fields.mWeight as i32)).unwrap_or_default()
    }
    fn capacity(&mut self, unit: Unit) -> i32 {
        read(unit, |u| Some(u.class()?.unit_class().fields.mTransportCapacity as i32)).unwrap_or_default()
    }
    #[cfg(not(test))]
    fn reference(&mut self, unit: Unit) {
        super::cu_fwd_view::add_unit_ref(unit as u64);
    }
    #[cfg(not(test))]
    fn dereference(&mut self, unit: Unit) {
        super::cu_fwd_view::release_unit_ref(unit as u64);
    }
    // The live destruction path is not linked into unit tests. Retain and
    // release the arena's holder, leaving teardown to the fixture owner.
    #[cfg(test)]
    fn reference(&mut self, unit: Unit) {
        rec::with_units_mut(|units| {
            let id = units.id_of_handle(unit as u64).expect("registered unit");
            units.add_holder(id).expect("live unit");
        });
    }
    #[cfg(test)]
    fn dereference(&mut self, unit: Unit) {
        rec::with_units_mut(|units| {
            let id = units.id_of_handle(unit as u64).expect("registered unit");
            units.release_holder(id).expect("live unit");
        });
    }
    fn set_clearance(&mut self, unit: Unit, value: bool) {
        rec::with_unit_mut(unit as u64, |u| u.complex.mIsClearanceGranted = value);
    }
    fn clearance(&mut self, unit: Unit) -> bool {
        read(unit, |u| Some(u.complex_fields().mIsClearanceGranted)).unwrap_or_default()
    }
    fn hit_points(&mut self, unit: Unit) -> i32 {
        read(unit, |u| Some(u.hit_points() as i32)).unwrap_or_default()
    }
    fn cargo_room(&mut self, unit: Unit) -> i32 {
        read(unit, |u| Some(u.complex_fields().mCargoRoom as i32)).unwrap_or_default()
    }
    fn in_cargo(&mut self, airport: Unit, plane: Unit) -> bool {
        read(airport, |u| Some((0..u.cargo_len()).any(|i| u.cargo_handle(i) == plane as u64))).unwrap_or_default()
    }
    fn family(&mut self, unit: Unit) -> i64 {
        read(unit, |u| Some(u.class()?.family() as i64)).unwrap_or_default()
    }
    fn command_type(&mut self, unit: Unit) -> i64 {
        read(unit, |u| Some(i64::from(u.command_type()))).unwrap_or_default()
    }
    #[cfg(not(test))]
    fn release_exiting(&mut self, airport: Unit, plane: Unit) {
        let handle = airport as u64;
        let Some(exiting) = read(airport, |u| Some(u.complex_fields().mExitingUnitID as i64)) else {
            return;
        };
        if exiting == -1 {
            return;
        }
        let passenger =
            super::cu_world::find_passenger(&mut super::cu_body::game::Game::default(), handle, exiting as u32 as i64);
        if passenger == plane as u64 {
            rec::with_unit_mut(handle, |u| u.complex.mExitingUnitID = -1);
        }
    }
    fn tile(&mut self, unit: Unit) -> (i64, i64) {
        read(unit, |u| Some(u.tile_xy())).unwrap_or_default()
    }
    fn position(&mut self, unit: Unit) -> [f32; 3] {
        read(unit, |u| Some(u.location())).unwrap_or_default()
    }
    fn traffic_type(&mut self, unit: Unit) -> i64 {
        read(unit, |u| Some(u.class()?.unit_class().fields.mAirTrafficType as i64)).unwrap_or_default()
    }
    fn cruise_altitude(&mut self, unit: Unit) -> f32 {
        read(unit, |u| Some(u.class()?.unit_class().fields.mCruiseAltitude)).unwrap_or_default()
    }
    fn in_container(&mut self, unit: Unit) -> bool {
        read(unit, |u| Some(u.container_handle() != 0)).unwrap_or_default()
    }
    #[cfg(not(test))]
    fn kill(&mut self, unit: Unit) {
        super::unit_calls::game::kill(unit as u64, true, false, false);
    }
    #[cfg(not(test))]
    fn reroute(&mut self, plane: Unit, target: Unit) {
        const ACTION_REQUEST_LANDING: i64 = 1021;
        let u = plane as u64;
        super::cu_world::set_home_base(&mut super::cu_body::game::Game::default(), u, target as u64);
        super::cu_body::start_action(&mut super::cu_body::game::Game::default(), u, ACTION_REQUEST_LANDING);
        // The action change can enqueue the plane at its new airport.
        let class = rec::unit_class_handle(u);
        crate::units::uck_kinds::game::action_changed(class, u);
    }
    #[cfg(test)]
    fn release_exiting(&mut self, _: Unit, _: Unit) {
        unreachable!("use the ATC fixture for passenger actions")
    }
    #[cfg(test)]
    fn kill(&mut self, _: Unit) {
        unreachable!("use the ATC fixture for destruction")
    }
    #[cfg(test)]
    fn reroute(&mut self, _: Unit, _: Unit) {
        unreachable!("use the ATC fixture for rerouting")
    }
    fn is_aircraft(&mut self, unit: Unit) -> bool {
        read(unit, |u| Some(matches!(u.class()?.category(), CATEGORY_AIRPLANE | CATEGORY_PLANET_SPACESHIP)))
            .unwrap_or_default()
    }
    fn home_base(&mut self, unit: Unit) -> Unit {
        read(unit, |u| Some(u.home_base_handle())).unwrap_or_default() as usize as Unit
    }
    fn unit_id(&mut self, unit: Unit) -> u32 {
        read(unit, |u| Some(u.id() as u32)).unwrap_or_default()
    }
    fn resolve(&mut self, id: u32) -> Unit {
        crate::world::game_hooks::world_complex(id) as usize as Unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_unit_has_no_weight_or_clearance() {
        assert_eq!(Live.weight(std::ptr::null_mut()), 0);
        assert!(!Live.clearance(std::ptr::null_mut()));
    }

    #[test]
    fn every_traffic_type_gets_its_own_live_controller() {
        let mut world = crate::World::new();
        let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
        initialize_player(&mut world, player);
        let controls = world.player_by_handle(player).unwrap().objects.mAirTraffic;
        for (index, id) in controls.iter().enumerate() {
            assert!(!controls[..index].contains(id));
            assert_eq!(world.atcs().get(id.unwrap()).unwrap().slot_count(), 0);
        }
    }

    #[test]
    fn entry_points_retain_and_release_the_airport() {
        let (id, handle) =
            rec::with_units_mut(|units| units.insert(Box::new(crate::world::unit::Unit::new(true)), false));
        let airport = handle as usize as Unit;
        let holders = || rec::with_units(|units| units.holders(id));
        let p = alloc_atc(EeUnitsAtc::default());
        host_add_airport(p, airport);
        assert_eq!(holders(), Some(2));
        assert_eq!(with_atc(p, |a| a.slot_count()), Some(1));
        assert_eq!(with_atc(p, |a| a.slot_airport(0)), Some(airport));
        assert_eq!(host_queue_length(p, airport), 0);
        assert_eq!(with_atc(p, |a| a.used_cargo), Some(0));
        ee_units_atc_remove_airport(p, airport);
        assert_eq!(with_atc(p, |a| a.slot_count()), Some(0));
        delete(p);
        assert_eq!(with_atc(p, |a| a.slot_count()), None);
        // the airport's reference was taken and given back
        assert_eq!(holders(), Some(1));
        assert!(rec::with_units_mut(|units| units.remove(id)).is_some());
    }
}

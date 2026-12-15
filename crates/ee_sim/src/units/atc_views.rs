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

fn projected_room(world: &crate::World, airport: u64, slot: &Slot) -> i32 {
    let complex = |handle| {
        world
            .units()
            .get_by_handle(handle)
            .filter(|u| u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
    };
    let airport = complex(airport);
    slot.room(
        airport.map_or(0, |a| a.complex.mCargoRoom),
        |plane| {
            airport.is_some_and(|a| a.complex.mCargo.iter().any(|&id| world.units().handle_of_opt(id) == plane as u64))
        },
        |plane| {
            complex(plane as u64).and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |class| class.fields.mWeight)
        },
    )
}

fn update_clearance(plane: &mut crate::world::Unit, requested: bool) -> bool {
    if requested {
        if plane.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT || plane.unit.mHitPoints <= 0 {
            return false;
        }
        if plane.complex.mIsClearanceGranted {
            return true;
        }
    }
    plane.complex.mIsClearanceGranted = requested;
    requested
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
    fn set_clearance(&mut self, unit: Unit, requested: bool) -> bool {
        rec::with_unit_mut(unit as u64, |u| update_clearance(u, requested)).unwrap_or_default()
    }
    fn hit_points(&mut self, unit: Unit) -> i32 {
        read(unit, |u| Some(u.hit_points() as i32)).unwrap_or_default()
    }
    fn slot_room(&mut self, control: AtcRef, index: usize) -> i32 {
        let airport = control.with(|a| a.slots[index].airport_ptr());
        crate::units::player_units::UnitQuery::Unit(airport as u64)
            .read(|world, airport| {
                let slot = &world.atcs().get(control.id()).expect("live AtcId").slots[index];
                projected_room(world, airport, slot)
            })
            .unwrap_or_default()
    }
    fn family(&mut self, unit: Unit) -> i64 {
        read(unit, |u| Some(u.class()?.family() as i64)).unwrap_or_default()
    }
    fn command_type(&mut self, unit: Unit) -> i64 {
        read(unit, |u| Some(i64::from(u.command_type()))).unwrap_or_default()
    }
    #[cfg(not(test))]
    fn release_exiting(&mut self, airport: Unit, plane: Unit) {
        if crate::world::game_hooks::is_installed() {
            super::cu_records::Change::ReleaseExiting(plane as u64).commit(airport as u64);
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
        assert!(!Live.set_clearance(std::ptr::null_mut(), true));
    }

    #[test]
    fn room_and_clearance_follow_live_links_and_health() {
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(3);
        let mut plane_class = crate::world::UnitClass::new();
        plane_class.fields.mWeight = 7;
        world.unit_classes_mut().insert(class, plane_class);
        let mut insert = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mUnitClass = Some(class);
            world.units_mut().insert(unit, true)
        };
        let (a, airport) = insert();
        let (p, plane) = insert();
        let mut slot = Slot::new(airport as Unit);
        let unit = world.units_mut().get_mut(a).unwrap();
        unit.complex.mCargoRoom = 9;
        slot.landing.push_back(Item::new(plane as Unit, 1));
        assert_eq!(projected_room(&world, airport, &slot), 2);
        world.units_mut().get_mut(a).unwrap().complex.mCargo.push(Some(p));
        assert_eq!(projected_room(&world, airport, &slot), 9);
        slot.takeoff.push_back(Item::new(plane as Unit, 0));
        assert_eq!(projected_room(&world, airport, &slot), 16);
        let unit = world.units_mut().get_mut(p).unwrap();
        unit.unit.mHitPoints = 1;
        assert!(update_clearance(unit, true));
        unit.unit.mHitPoints = 0;
        assert!(!update_clearance(unit, true));
        assert!(unit.complex.mIsClearanceGranted);
        assert!(!update_clearance(unit, false));
        assert!(!unit.complex.mIsClearanceGranted);
        world.units_mut().remove(p);
        assert_eq!(projected_room(&world, airport, &slot), 9);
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
        let holders = || rec::with_world_unit(rec::UnitKey::Id(id), |world, id, _| world.units().holders(id)).flatten();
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

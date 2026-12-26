//! Shared placement rules for time warp and teleport.
use super::calamity_class::ClassSnapshot;
pub(super) use crate::units::player_lists::SpellDeparture;
use crate::{ids::UnitHandle, units::uc_produce::FindPlacement, world::game_hooks::GameWorld};
#[cfg(not(test))]
use ee_base::math::types::GeTransformation;

/// Both spells search from the requested tile, including its center and
/// corners. Use the returning unit's footprint and the spell's ring limit.
pub(super) fn search(
    world: &crate::World,
    class: &ClassSnapshot,
    unit: &crate::world::Unit,
    [x, y]: [u32; 2],
) -> Option<FindPlacement> {
    let size = world.class(unit.unit.unit_class?)?.fields.tile_size;
    Some(FindPlacement {
        point: [0.; 3],
        unit: unit.key(),
        class: None,
        footprint: crate::units::uu_tiles::TileSquare::new([x as i32, y as i32], size),
        rings: class.placement_range,
        corners: true,
        include_center: true,
        face_point: false,
        linked: false,
        target: None,
    })
}

#[cfg(not(test))]
pub(super) fn find_placement(
    owner: &dyn GameWorld,
    request: &FindPlacement,
    sim_world: &crate::World,
) -> Option<GeTransformation> {
    let mut transform = GeTransformation::IDENTITY;
    crate::units::uu_ffi::find_placement_of_in(owner, request, &mut transform.m, sim_world).then_some(transform)
}

#[cfg(not(test))]
pub(super) fn set_transformation(
    owner: &dyn GameWorld,
    unit: UnitHandle,
    transform: &GeTransformation,
    sim_world: &mut crate::World,
) {
    crate::units::u12a_small::game::set_transformation_of(owner, unit, &transform.m, true, sim_world);
}

/// Suspending the parts runs selection and action callbacks. Resolve the
/// player's off-map record only once those callbacks have finished.
pub(super) fn off_map(owner: &dyn GameWorld, unit: UnitHandle, reason: SpellDeparture, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    crate::units::cu_misc::suspend_for_spell(owner, Some(unit), reason, sim_world);
    #[cfg(test)]
    owner.update(|world| {
        crate::units::player_lists::set_reason_in(world, unit, reason as i32);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ids::{ClassId, PlayerId},
        units::{obj_fields::ImageLink, player_lists::EeUnitsOffMapInfo},
        world::{game_hooks::TestOwner, Player, Unit, UnitClass},
    };
    #[test]
    fn search_uses_live_footprint_and_keeps_wrapped_destination() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let id = ClassId::new(2);
        let unit = owner.update(|world| {
            let mut row = Box::new(Unit::new(true));
            row.unit.unit_class = Some(id);
            world.units_mut().insert(row, false).1
        });
        let class = ClassSnapshot { placement_range: 8, ..Default::default() };
        let tile = [u32::MAX, 7];
        let read = |world: &crate::World| search(world, &class, world.units().get_by_handle(unit).unwrap(), tile);
        assert!(owner.inspect(read).is_none());
        owner.update(|world| {
            let mut class = UnitClass::new();
            class.fields.tile_size = 3;
            world.unit_classes_mut().insert(id, class);
        });
        let request = owner.inspect(read).unwrap();
        assert_eq!((request.unit, request.footprint.side, request.rings), (Some(unit), 3, 8));
        assert_eq!(request.footprint.origin, tile.map(|v| v as i32));
        assert!(request.corners && request.include_center);
        assert!(!request.face_point && !request.linked);
        assert_eq!((request.class, request.target, request.point), (None, None, [0.; 3]));
    }

    #[test]
    fn departure_updates_only_the_reason_on_the_existing_record() {
        let sim_world = &mut crate::World::new();
        let owner: &dyn GameWorld = &TestOwner::default();
        let player = PlayerId::from_index(1).unwrap();
        let unit = owner.update(|world| {
            let mut row = Box::new(Unit::new(true));
            row.rts.player = Some(player);
            let unit = world.units_mut().insert(row, false).1;
            let mut p = Box::<Player>::default();
            p.lists.get_or_insert_with(Default::default).off_map.push(EeUnitsOffMapInfo {
                location: [7, 8],
                unit: ImageLink::Live(unit),
                time: 52,
                reason: 1,
            });
            world.set_player(player, p);
            unit
        });
        for (reason, number) in [(SpellDeparture::TimeWarp, 3), (SpellDeparture::Teleport, 4)] {
            off_map(owner, unit, reason, sim_world);
            owner.inspect(|world| {
                let rows = &world.player(player).unwrap().lists.as_ref().unwrap().off_map;
                assert_eq!(rows.len(), 1);
                assert_eq!((rows[0].location, rows[0].time, rows[0].reason), ([7, 8], 52, number));
            });
        }
    }
}

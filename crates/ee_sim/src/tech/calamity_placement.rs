//! Shared placement rules for time warp and teleport.
use super::calamity_class::ClassSnapshot;
use crate::{
    units::{player_lists, uc_produce::FindPlacement, unit_queries::UnitQueries},
    world::game_hooks::GameWorld,
};
use ee_base::math::types::GeTransformation;

/// Both spells search from the requested tile, including its center and
/// corners. Use the returning unit's footprint and the spell's ring limit.
fn search(owner: &dyn GameWorld, class: &ClassSnapshot, unit: u64, [x, y]: [u32; 2]) -> Option<FindPlacement> {
    UnitQueries { unit, class: 0 }.inspect_link_for(owner, |world, row| {
        let size = world.class(row?.unit.mUnitClass?)?.fields.mTileSize;
        Some(FindPlacement {
            point: [0.; 3],
            unit,
            class: 0,
            x,
            y,
            size,
            rings: class.placement_range,
            flags: [true, true, false, false],
            target: 0,
        })
    })
}

pub(super) fn find_placement(
    owner: &dyn GameWorld,
    class: &ClassSnapshot,
    unit: u64,
    tile: [u32; 2],
) -> Option<GeTransformation> {
    let request = search(owner, class, unit, tile)?;
    #[cfg(not(test))]
    {
        let mut transform = GeTransformation::IDENTITY;
        crate::units::uu_ffi::find_placement_of_in(owner, &request, &mut transform.m).then_some(transform)
    }
    // The live terrain search and movement hosts are absent in unit test builds.
    #[cfg(test)]
    {
        let _ = request;
        None
    }
}

pub(super) fn set_transformation(owner: &dyn GameWorld, unit: u64, transform: &GeTransformation) {
    #[cfg(not(test))]
    crate::units::u12a_small::game::set_transformation_of(owner, unit, &transform.m, true);
    #[cfg(test)]
    let _ = (owner, unit, transform);
}

/// Suspending the parts runs selection and action callbacks. Resolve the
/// player's off-map record only once those callbacks have finished.
pub(super) fn off_map(owner: &dyn GameWorld, unit: u64, reason: i32) {
    #[cfg(not(test))]
    crate::units::cu_misc::take_off_map(&mut crate::units::cu_body::game::Game::for_owner(owner), unit);
    owner.update(|world| {
        player_lists::set_reason_in(world, unit, reason);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ids::{ClassId, PlayerId},
        units::{player_lists::EeUnitsOffMapInfo, player_objects::RtsUnitHandle},
        world::{game_hooks::TestOwner, Player, Unit, UnitClass},
    };
    #[test]
    fn search_uses_live_footprint_and_keeps_wrapped_destination() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let id = ClassId::new(2);
        let unit = owner.update(|world| {
            let mut row = Box::new(Unit::new(true));
            row.unit.mUnitClass = Some(id);
            world.units_mut().insert(row, false).1
        });
        let class = ClassSnapshot { placement_range: 8, ..Default::default() };
        let tile = [u32::MAX, 7];
        assert!(search(owner, &class, unit, tile).is_none());
        owner.update(|world| {
            let mut class = UnitClass::new();
            class.fields.mTileSize = 3;
            world.unit_classes_mut().insert(id, class);
        });
        let request = search(owner, &class, unit, tile).unwrap();
        assert_eq!((request.unit, request.size, request.rings), (unit, 3, 8));
        assert_eq!([request.x, request.y], tile);
        assert_eq!(request.flags, [true, true, false, false]);
        assert_eq!((request.class, request.target, request.point), (0, 0, [0.; 3]));
    }

    #[test]
    fn departure_updates_only_the_reason_on_the_existing_record() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let player = PlayerId::from_index(1).unwrap();
        let unit = owner.update(|world| {
            let mut row = Box::new(Unit::new(true));
            row.rts.mPlayer = Some(player);
            let unit = world.units_mut().insert(row, false).1;
            let mut p = Box::<Player>::default();
            p.lists.get_or_insert_with(Default::default).off_map.push(EeUnitsOffMapInfo {
                mLocation: [7, 8],
                mUnit: RtsUnitHandle::from_raw(unit as usize),
                mTime: 52,
                mReason: 1,
            });
            world.set_player(player, p);
            unit
        });
        for reason in [3, 4] {
            off_map(owner, unit, reason);
            owner.inspect(|world| {
                let rows = &world.player(player).unwrap().lists.as_ref().unwrap().off_map;
                assert_eq!(rows.len(), 1);
                assert_eq!((rows[0].mLocation, rows[0].mTime, rows[0].mReason), ([7, 8], 52, reason));
            });
        }
    }
}

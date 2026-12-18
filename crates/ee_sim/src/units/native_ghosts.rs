//! A native reference first checks the installed roster. Dead targets
//! share a temporary hold until the same first-tick release as a game load.
//! They never join the roster, tile chains or the saved ID index.
use super::{made_ghost, GhostHandle, GhostInit, GhostRequest};
use crate::{
    ids::{PlayerId, SavedUnitId},
    units::{dop_records::RecordUpdate, eu_more, player_save},
    World,
};

#[cfg(not(test))]
pub(super) fn install(world: &mut World, roster: &super::NativeRoster) -> Result<(), &'static str> {
    if !world.world_save_ghosts.records.is_empty() || !world.world_save_ghosts.made.is_empty() {
        return Err("native ghost restore already staged");
    }
    super::install_ghost_records(world, roster.ghosts.clone());
    world.fixups.release_ghosts();
    Ok(())
}

/// Return a borrowed target. The caller adds its own reference only after
/// validating the rest of the order or contact.
pub(in crate::units) fn native_target(world: &mut World, id: SavedUnitId, complex: bool) -> Result<u64, &'static str> {
    if id.raw() == u32::MAX {
        return Err("missing native target ID");
    }
    if let Some(unit) = world.units().get_by_saved(id) {
        let live = GhostHandle::new(unit.as_handle(), unit);
        if !complex || live.complex != 0 {
            return Ok(live.unit);
        }
    }
    let ghost = match made_ghost(world, id.raw()) {
        Some(ghost) => ghost,
        None => restore(world, id, complex)?,
    };
    if complex && ghost.complex == 0 {
        return Err("expected complex native ghost");
    }
    Ok(ghost.unit)
}

fn restore(world: &mut World, id: SavedUnitId, complex: bool) -> Result<GhostHandle, &'static str> {
    let record =
        world.world_save_ghosts.records.iter().find(|r| r.id == id.raw()).copied().ok_or("missing native target")?;
    if complex && !record.is_complex {
        return Err("expected complex native ghost");
    }
    let owner = PlayerId::from_index(record.player as usize)
        .and_then(|slot| world.player(slot))
        .ok_or("missing native ghost owner")?;
    let class = world.unit_classes().at(record.unit_type as usize).ok_or("missing native ghost class")?;
    if class.fields.mUnitType != record.unit_type
        || !player_save::class_fits(Some((record.unit_type, class.fields.mIsComplex)), record.is_complex)
    {
        return Err("incompatible native ghost class");
    }
    let init = GhostInit::new(record, class.as_handle(), owner.as_handle()).ok_or("unbound native ghost")?;
    Ok(match init.begin(world) {
        GhostRequest::Ready(ghost) => ghost,
        GhostRequest::Create(init) => {
            // A fresh staging world has no linked actions to reset.
            let handle = eu_more::publish_complex(world);
            init.apply(world, handle)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ids::{ClassId, TilePos},
        units::{
            ffi::UnitLookup,
            world_save::{install_ghost_records, take_ghost_references, EeUnitsWorldGhost},
        },
        world::{Map, Player, Unit, UnitClass, UnitClassUpgrade},
    };

    fn fixture() -> (World, SavedUnitId, SavedUnitId) {
        let mut world = World::new();
        let owner = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.objects.upgrades.resize(5, 0);
        for (index, complex) in [(3, true), (4, false)] {
            let mut class = UnitClass::new();
            class.fields.mUnitType = index;
            class.fields.mIsComplex = i32::from(complex);
            let id = ClassId::new(index as u16);
            world.unit_classes_mut().insert(id, class);
            player.objects.upgrades[id.index()] = world.register_upgrade(UnitClassUpgrade::new(Some(id)));
        }
        world.set_player(owner, player);
        let attacker = SavedUnitId::from_parts(owner, 8);
        let resource = SavedUnitId::from_parts(owner, 9);
        let mut placement = ee_base::math::types::GeTransformation::IDENTITY.m;
        placement[1][3] = 2.75;
        let dead = EeUnitsWorldGhost {
            id: attacker.raw(),
            unit_type: 3,
            player: 1,
            is_complex: true,
            is_built: true,
            hit_points: -5,
            placement,
            model_scale: Some(1.25),
            ..Default::default()
        };
        let tree = EeUnitsWorldGhost {
            id: resource.raw(),
            unit_type: 4,
            player: 1,
            tile_x: 2,
            tile_y: 1,
            resource_type: 7,
            resource_amount: 12,
            ..Default::default()
        };
        install_ghost_records(&mut world, vec![dead, tree]);
        (world, attacker, resource)
    }

    #[test]
    fn first_reference_rebuilds_only_one_dead_attacker_and_one_temporary_hold() {
        let (mut world, attacker, _) = fixture();
        assert!(world.units().is_empty());
        let handle = native_target(&mut world, attacker, true).unwrap();
        assert_eq!(native_target(&mut world, attacker, false), Ok(handle));
        assert_eq!(UnitLookup::Live.resolve_in(&world, attacker.raw()), handle as usize);
        assert!(world.units().get_by_saved(attacker).is_none());
        let key = world.units().id_of_handle(handle).unwrap();
        let ghost = world.units().get(key).unwrap();
        assert_eq!(ghost.unit.mComplexUnit, Some(key));
        assert_eq!(ghost.rts.mPlayer, attacker.player());
        assert!(ghost.unit.mStats.is_some());
        assert!(!ghost.rts.mIsValid && ghost.complex.mIsBuilt);
        assert_eq!(ghost.unit.mHitPoints, -5);
        assert_eq!(ghost.physical_model.location.m[1][3], 2.75);
        assert_eq!(ghost.physical_model.scale, 1.25);
        assert_eq!(world.units_mut().add_holder(key), Some(2));
        assert_eq!(take_ghost_references(&mut world), [handle as usize]);
        assert_eq!(world.units_mut().release_holder(key), Some(1));
        assert!(take_ghost_references(&mut world).is_empty());
    }

    #[test]
    fn portable_roster_keeps_a_native_last_attacker_outside_the_live_population() {
        use crate::units::{
            kinds::EE_OBJECT_COMPLEX_UNIT, player_objects::UnitPtrHandle, tick_driver::offline::UnitArchive,
        };
        let (mut world, attacker, _) = fixture();
        let owner = attacker.player().unwrap();
        let victim = SavedUnitId::from_parts(owner, 7);
        let ghost = native_target(&mut world, attacker, true).unwrap();
        let key = world.units().id_of_handle(ghost).unwrap();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = victim.raw();
        unit.rts.mPlayer = Some(owner);
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mIsValid = true;
        unit.unit.mUnitClass = Some(ClassId::new(3));
        unit.complex.mLastAttacker = Some(key);
        let (live, h) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(live).unwrap().unit.mComplexUnit = Some(live);
        world.units_mut().register_saved_id(victim, live);
        let player = world.player_mut(owner).unwrap();
        player.objects.mFirstUnit = UnitPtrHandle::from_raw(h as usize);
        player.objects.mLastUnit = player.objects.mFirstUnit;
        player.buckets[7].first = h as usize;
        player.buckets[7].count = 1;
        player.rts.mUnitCount = 1;
        world.units_mut().add_holder(key);
        assert!(UnitArchive::capture_roster(&world).is_err());
        assert_eq!(take_ghost_references(&mut world), [ghost as usize]);
        world.units_mut().release_holder(key);
        let bytes = UnitArchive::capture_roster(&world).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let (mut replay, _, _) = fixture();
        archive.install(&mut replay).unwrap();
        archive.restore(&mut replay).unwrap();
        let dead = replay.units().get_by_saved(victim).unwrap().complex.mLastAttacker.unwrap();
        let unit = replay.units().get(dead).unwrap();
        assert_ne!(unit.as_handle(), ghost);
        assert_eq!(unit.rts.mUnitID, attacker.raw());
        assert_eq!(unit.reference_count, 1);
        assert!(!unit.rts.mIsValid && unit.tile_node == Some(Default::default()));
        assert_eq!(UnitLookup::Live.resolve_in(&replay, attacker.raw()), unit.as_handle() as usize);
        assert!(replay.units().first_placed().is_none());
        assert!(replay.units().get_by_saved(attacker).is_none());
        assert_eq!(replay.player(owner).unwrap().rts.mUnitCount, 1);
        assert_eq!(UnitArchive::capture_roster(&replay).unwrap().encode().unwrap(), bytes);
    }

    #[test]
    fn resource_ghost_keeps_the_tile_without_occupying_it_or_becoming_storage() {
        let (mut world, _, resource) = fixture();
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 4;
        map.reserve_tiles(1);
        map.reset_grid(16);
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(2, 1, Some(index));
        world.install_map(map);
        assert!(native_target(&mut world, resource, true).is_err());
        assert!(world.units().is_empty());
        let handle = native_target(&mut world, resource, false).unwrap();
        let tree = world.units().get_by_handle(handle).unwrap();
        assert_eq!(tree.rts.mTile, Some(TilePos::new(2, 1)));
        assert_eq!((tree.unit.mResourceType, tree.unit.mResourceAmount), (7, 12));
        assert!(world.map().unwrap().tile(2, 1).unwrap().is_units_empty());
        assert!(native_target(&mut world, resource, true).is_err());
        assert_eq!(take_ghost_references(&mut world), [handle as usize]);
    }

    #[test]
    fn live_matches_win_and_invalid_ghost_bindings_never_allocate() {
        let (mut world, attacker, resource) = fixture();
        world.world_save_ghosts.records[0].player = 77;
        world.world_save_ghosts.records[1].unit_type = 3;
        assert!(native_target(&mut world, attacker, true).is_err());
        assert!(native_target(&mut world, resource, false).is_err());
        assert!(native_target(&mut world, SavedUnitId::new(u32::MAX), false).is_err());
        assert!(world.units().is_empty());
        let mut live = Box::new(Unit::new(true));
        live.rts.mUnitID = attacker.raw();
        live.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (key, handle) = world.units_mut().insert(live, false);
        world.units_mut().register_saved_id(attacker, key);
        assert_eq!(native_target(&mut world, attacker, true), Ok(handle));
        assert!(take_ghost_references(&mut world).is_empty());
    }
}

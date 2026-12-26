//! A native reference first checks the installed roster. Dead targets
//! share a temporary hold until the same first-tick release as a game load.
//! They never join the roster, tile chains or the saved ID index.
use super::{made_ghost, GhostHandle, GhostInit, GhostRequest};
use crate::{
    ids::{PlayerId, SavedUnitId, UnitHandle},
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
pub(in crate::units) fn native_target(
    world: &mut World,
    id: SavedUnitId,
    complex: bool,
) -> Result<UnitHandle, &'static str> {
    if id.raw() == u32::MAX {
        return Err("missing native target ID");
    }
    if let Some((handle, unit)) = world.units().get_by_saved(id).and_then(|unit| Some((unit.key()?, unit))) {
        if !complex || GhostHandle::new(handle, unit).complex.is_some() {
            return Ok(handle);
        }
    }
    let ghost = match made_ghost(world, id.raw()) {
        Some(ghost) => ghost,
        None => restore(world, id, complex)?,
    };
    if complex && ghost.complex.is_none() {
        return Err("expected complex native ghost");
    }
    ghost.unit.ok_or("missing native ghost")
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
    let class = record.unit_type.and_then(|id| world.class(id)).ok_or("missing native ghost class")?;
    if Some(class.fields.unit_type) != record.unit_type
        || !player_save::class_fits(Some((class.fields.unit_type, class.fields.is_complex)), record.is_complex)
    {
        return Err("incompatible native ghost class");
    }
    let init = GhostInit::new(record, Some(class.as_handle()), Some(owner.handle())).ok_or("unbound native ghost")?;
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
        game_ids::ResourceType,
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
        player.rts.player_id = PlayerId::new(1).unwrap();
        player.objects.upgrades.resize(5, None);
        for (index, complex) in [(3, true), (4, false)] {
            let mut class = UnitClass::new();
            class.fields.unit_type = ClassId::new(index as u16);
            class.fields.is_complex = i32::from(complex);
            let id = ClassId::new(index as u16);
            world.unit_classes_mut().insert(id, class);
            player.objects.upgrades[id.index()] = Some(world.register_upgrade(UnitClassUpgrade::new(Some(id))));
        }
        world.set_player(owner, player);
        let attacker = SavedUnitId::from_parts(owner, 8);
        let resource = SavedUnitId::from_parts(owner, 9);
        let mut placement = ee_base::math::types::GeTransformation::IDENTITY.m;
        placement[1][3] = 2.75;
        let dead = EeUnitsWorldGhost {
            id: attacker.raw(),
            unit_type: Some(ClassId::new(3)),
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
            unit_type: Some(ClassId::new(4)),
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
        assert_eq!(UnitLookup::Live.resolve_in(&world, attacker.raw()), Some(handle));
        assert!(world.units().get_by_saved(attacker).is_none());
        let key = world.units().id_of_handle(handle).unwrap();
        let ghost = world.units().get(key).unwrap();
        assert_eq!(ghost.unit.complex_unit, Some(key));
        assert_eq!(ghost.rts.player, attacker.player());
        assert!(ghost.unit.stats.is_some());
        assert!(!ghost.rts.is_valid && ghost.complex.is_built);
        assert_eq!(ghost.unit.hit_points, -5);
        assert_eq!(ghost.physical_model.location.m[1][3], 2.75);
        assert_eq!(ghost.physical_model.scale, 1.25);
        assert_eq!(world.units_mut().add_holder(key), Some(2));
        assert_eq!(take_ghost_references(&mut world), [handle]);
        assert_eq!(world.units_mut().release_holder(key), Some(1));
        assert!(take_ghost_references(&mut world).is_empty());
    }

    #[test]
    fn resource_ghost_keeps_the_tile_without_occupying_it_or_becoming_storage() {
        let (mut world, _, resource) = fixture();
        let mut map = Box::new(Map::new(1.));
        map.rts.size = 4;
        map.reserve_tiles(1);
        map.reset_grid(16);
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(2, 1, Some(index));
        world.install_map(map);
        assert!(native_target(&mut world, resource, true).is_err());
        assert!(world.units().is_empty());
        let handle = native_target(&mut world, resource, false).unwrap();
        let tree = world.units().get_by_handle(handle).unwrap();
        assert_eq!(tree.rts.tile, Some(TilePos::new(2, 1)));
        assert_eq!((tree.unit.resource_type, tree.unit.resource_amount), (ResourceType::new(7), 12));
        assert!(world.map().unwrap().tile(2, 1).unwrap().is_units_empty());
        assert!(native_target(&mut world, resource, true).is_err());
        assert_eq!(take_ghost_references(&mut world), [handle]);
    }

    /// The drop site's bonus asks for the resource a citizen gathered from last, also after it was used up.
    #[test]
    fn a_citizen_keeps_the_exhausted_resource_whose_load_it_carries() {
        use crate::units::dop_repair::links::Resource;
        let (mut world, _, resource) = fixture();
        world.player_mut(resource.player().unwrap()).unwrap().rts.next_unique_id = 10;
        let mut citizen = Box::new(Unit::new(true));
        citizen.pending_load_refs_mut().last_resource = resource.raw();
        let (id, _) = world.units_mut().insert(citizen, false);
        Resource::Last.stage(&mut world, id).unwrap();
        let last = world.units().get(id).unwrap().complex.last_resource.expect("the exhausted resource");
        let tree = world.units().get(last).unwrap();
        assert_eq!((tree.rts.unit_id, tree.rts.tile_xy), (resource.raw(), Some([2, 1])));
        assert!(!tree.rts.is_valid);
        // The load's own reference goes at the first tick, the citizen's stays.
        assert_eq!(world.units().holders(last), Some(2));
        assert_eq!(take_ghost_references(&mut world).len(), 1);
    }

    #[test]
    fn live_matches_win_and_invalid_ghost_bindings_never_allocate() {
        let (mut world, attacker, resource) = fixture();
        world.world_save_ghosts.records[0].player = 77;
        world.world_save_ghosts.records[1].unit_type = Some(ClassId::new(3));
        assert!(native_target(&mut world, attacker, true).is_err());
        assert!(native_target(&mut world, resource, false).is_err());
        assert!(native_target(&mut world, SavedUnitId::new(u32::MAX), false).is_err());
        assert!(world.units().is_empty());
        let mut live = Box::new(Unit::new(true));
        live.rts.unit_id = attacker.raw();
        live.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        let (key, handle) = world.units_mut().insert(live, false);
        world.units_mut().register_saved_id(attacker, key);
        assert_eq!(native_target(&mut world, attacker, true), Ok(handle));
        assert!(take_ghost_references(&mut world).is_empty());
    }
}

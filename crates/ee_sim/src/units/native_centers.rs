//! Bind staged computer resource centers only after every seat's units
//! are registered. Resources may belong to other seats, including Gaia.
use super::NativeComputer;
use crate::{
    cp::lists::{CpCenter, EE_CP_LISTS_NONE},
    ids::{PlayerId, SavedUnitId, UnitId},
    units::{ffi::UnitLookup, kinds::EE_OBJECT_COMPLEX_UNIT},
    World,
};
use std::collections::{BTreeMap, BTreeSet};

fn resolve(world: &World, saved: SavedUnitId) -> Result<UnitId, &'static str> {
    let key = world.units().id_by_saved(saved).ok_or("missing native center unit")?;
    let unit = world.units().get(key).ok_or("stale native center unit")?;
    if unit.rts.mUnitID != saved.raw()
        || !unit.rts.mIsValid
        || UnitLookup::Live.resolve_in(world, saved.raw()) as u64 != unit.as_handle()
    {
        return Err("invalid native center unit");
    }
    Ok(key)
}

impl NativeComputer {
    /// Like resource_center::restore_all, deduplicate members within each
    /// center in file order. A main building holds a separate reference.
    /// Native staging rejects unresolved IDs before publishing any center.
    pub(super) fn stage_centers(&self, world: &mut World, player: PlayerId) -> Result<(), &'static str> {
        let lists = world
            .player(player)
            .and_then(|p| p.computer())
            .and_then(|cp| cp.fields.mLists.as_ref())
            .ok_or("missing native center owner")?;
        if !lists.centers.is_empty() {
            return Err("native centers already installed");
        }

        let mut holders = BTreeMap::new();
        let mut centers = Vec::with_capacity(self.centers.len());
        for source in &self.centers {
            let mut center = Box::new(CpCenter { main: source.main, active: source.active, ..Default::default() });
            let mut seen = BTreeSet::new();
            for &id in &source.units {
                let key = resolve(world, SavedUnitId::new(id))?;
                if seen.insert(key) {
                    center.units.push(id);
                    *holders.entry(key).or_insert(0usize) += 1;
                }
            }
            if source.main != EE_CP_LISTS_NONE {
                let key = resolve(world, SavedUnitId::new(source.main))?;
                let main = world.units().get(key).expect("resolved center unit");
                if !main.is_complex_alloc() || main.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT {
                    return Err("invalid native center main building");
                }
                *holders.entry(key).or_insert(0) += 1;
            }
            centers.push(center);
        }

        for (&key, &count) in &holders {
            let current = world.units().holders(key).expect("resolved center unit");
            if count > (u32::MAX - current) as usize {
                return Err("native center holder overflow");
            }
        }
        for (key, count) in holders {
            for _ in 0..count {
                world.units_mut().add_holder(key);
            }
        }
        world.player_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().centers.extend(centers);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Player, Unit};

    fn register(world: &mut World, id: u32, complex: bool) -> UnitId {
        let mut unit = Box::new(Unit::new(complex));
        unit.rts.mIsValid = true;
        unit.rts.mUnitID = id;
        if complex {
            unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        }
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(SavedUnitId::new(id), key);
        world.unit_ids.register(id, handle as usize);
        key
    }

    #[test]
    fn native_centers_validate_all_links_before_retaining_members_and_main() {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new_computer());
        player.computer_mut().unwrap().fields.mLists = Some(Box::default());
        world.set_player(seat, player);
        let resource = register(&mut world, 9, false);
        let building = SavedUnitId::from_parts(seat, 1).raw();
        let main = register(&mut world, building, true);
        let mut ai = NativeComputer {
            fields: Default::default(),
            town: [0; 2],
            centers: vec![
                CpCenter { units: vec![building, 9, building], main: building, active: true },
                CpCenter { units: vec![9], main: 9, active: false },
            ],
            running: Default::default(),
            engine: None,
            strategy: None,
            strategy_len: 0,
            units: None,
            own_difficulty: None,
        };
        assert!(ai.stage_centers(&mut world, seat).is_err());
        ai.centers[1].main = EE_CP_LISTS_NONE;
        ai.centers[1].units.push(77);
        assert!(ai.stage_centers(&mut world, seat).is_err());
        assert_eq!(world.units().holders(resource), Some(1));
        assert_eq!(world.units().holders(main), Some(1));
        assert!(world.player(seat).unwrap().computer().unwrap().fields.lists().centers.is_empty());

        ai.centers[1].units.pop();
        let handle = world.units().handle_of(main).unwrap() as usize;
        assert!(world.unit_ids.unregister(building, handle));
        assert!(ai.stage_centers(&mut world, seat).is_err());
        assert_eq!(world.units().holders(main), Some(1));
        world.unit_ids.register(building, handle);
        ai.stage_centers(&mut world, seat).unwrap();
        assert!(ai.stage_centers(&mut world, seat).is_err());
        let centers = &world.player(seat).unwrap().computer().unwrap().fields.lists().centers;
        assert_eq!(*centers[0], CpCenter { units: vec![building, 9], main: building, active: true });
        assert_eq!(*centers[1], ai.centers[1]);
        assert_eq!(world.units().holders(resource), Some(3));
        assert_eq!(world.units().holders(main), Some(3));
    }
}

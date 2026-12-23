//! Bind the player's saved patrols after its complete unit bucket chain is
//! available. A point retains its route, while the route borrows the point.
use crate::{
    ids::{ClassId, PlayerId, SavedUnitId},
    units::{
        patrol_group::PatrolSave, player_lists::PlayerList, player_units::player_unit_in,
        select::EE_UNIT_TYPE_PATH_POINT,
    },
    World,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(test))]
impl super::NativePlayerState {
    pub(super) fn stage_patrols(&self, world: &mut World) -> Result<(), &'static str> {
        let links = self.staged.units.iter().filter_map(|(unit, cx)| {
            let route = cx.as_ref()?.refs.patrol_group;
            (route != u32::MAX).then_some((unit.id.raw(), route))
        });
        install(world, self.staged.player.player, &self.patrols, links)
    }
}

fn install(
    world: &mut World,
    seat: PlayerId,
    routes: &[PatrolSave],
    mut links: impl Iterator<Item = (u32, u32)>,
) -> Result<(), &'static str> {
    let player = world.player(seat).ok_or("missing native patrol player")?;
    let lists = player.lists.as_deref().ok_or("missing native patrol lists")?;
    if !lists[PlayerList::Patrols].is_empty() {
        return Err("native patrols already installed");
    }

    let mut numbers = BTreeSet::new();
    let mut points = BTreeMap::new();
    let mut resolved = Vec::with_capacity(routes.len());
    let mut cursor = world.patrol_groups().cursor();
    for route in routes {
        cursor = cursor.checked_add(1).ok_or("native patrol number overflow")?.max(route.next_id);
        let id = route.fields.id;
        if id >= route.next_id || cursor == u32::MAX || !numbers.insert(id) || world.patrol_groups().by_id(id).is_some()
        {
            return Err("invalid native patrol number");
        }
        let mut handles = Vec::with_capacity(route.ids.len());
        for &raw in &route.ids {
            let saved = SavedUnitId::new(raw);
            let point = player_unit_in(world, player.handle(), raw).ok_or("missing native patrol point")?;
            if saved.player() != Some(seat)
                || point.rts.mPlayer != Some(seat)
                || !point.is_complex_alloc()
                || point.unit.mUnitClass != Some(ClassId::new(EE_UNIT_TYPE_PATH_POINT as u16))
                || world.units().get_by_saved(saved).map(|unit| unit.as_handle()) != Some(point.as_handle())
                || point.complex.mPatrolGroup.is_some()
                || points.insert(raw, id).is_some()
            {
                return Err("invalid native patrol point");
            }
            handles.push(point.key().expect("a live patrol point"));
        }
        resolved.push(handles);
    }
    // RepairPointers can supply a missing backlink from the route itself.
    // A competing route would require reentrant removal and is unsupported.
    if links.any(|(point, route)| points.get(&point) != Some(&route)) {
        return Err("inconsistent native patrol backlink");
    }

    for (route, handles) in routes.iter().zip(resolved) {
        let groups = world.patrol_groups_mut();
        groups.reserve_loaded_id(route.next_id);
        let group = groups.restore_listed(route.fields, handles);
        world.player_mut(seat).unwrap().lists.as_deref_mut().unwrap()[PlayerList::Patrols].push(group.to_raw());
        for &point in &route.ids {
            let key = world.units().id_by_saved(SavedUnitId::new(point)).unwrap();
            world.units_mut().get_mut(key).unwrap().complex.mPatrolGroup = Some(group);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        units::patrol_group::GroupFields,
        world::{Player, Unit},
    };

    fn point(world: &mut World, seat: PlayerId, sequence: u32) -> u32 {
        let mut unit = Box::new(Unit::new(true));
        let saved = SavedUnitId::from_parts(seat, sequence);
        unit.rts.mPlayer = Some(seat);
        unit.rts.mUnitID = saved.raw();
        unit.unit.mUnitClass = Some(ClassId::new(EE_UNIT_TYPE_PATH_POINT as u16));
        let (key, handle) = world.units_mut().insert_unit(unit, false);
        world.units_mut().register_saved_id(saved, key);
        let bucket = &mut world.player_mut(seat).unwrap().buckets[sequence as usize];
        bucket.first = Some(handle);
        bucket.count = 1;
        saved.raw()
    }

    #[test]
    fn native_routes_validate_before_linking_and_keep_native_counter_order() {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.lists = Some(Box::default());
        world.set_player(seat, player);
        let [a, b, c] = [1, 2, 3].map(|i| point(&mut world, seat, i));
        let mut routes = [
            PatrolSave {
                fields: GroupFields { id: 7, is_loop: true, is_town_patrol: false },
                ids: vec![b, a],
                next_id: 11,
            },
            PatrolSave {
                fields: GroupFields { id: 0, is_loop: false, is_town_patrol: true },
                ids: vec![c],
                next_id: 11,
            },
        ];
        let links = [(a, 7), (c, 0)];
        assert!(install(&mut world, seat, &routes, [(c, 7)].into_iter()).is_err());
        for bad in [a, b, c + 1] {
            routes[1].ids[0] = bad;
            assert!(install(&mut world, seat, &routes, std::iter::empty()).is_err());
        }
        routes[1].ids[0] = c;
        routes[1].fields.id = 7;
        assert!(install(&mut world, seat, &routes, std::iter::empty()).is_err());
        assert!(world.patrol_groups().is_empty());
        assert_eq!(world.patrol_groups().cursor(), 0);

        routes[1].fields.id = 0;
        install(&mut world, seat, &routes, links.into_iter()).unwrap();
        assert!(install(&mut world, seat, &routes, links.into_iter()).is_err());
        assert_eq!(world.patrol_groups().cursor(), 12);
        let groups = &world.player(seat).unwrap().lists.as_deref().unwrap()[PlayerList::Patrols];
        assert_eq!(groups.len(), 2);
        for (&raw, mut expected) in groups.iter().zip(routes) {
            let route = world.patrol_groups().get(crate::ids::PatrolGroupId::from_raw(raw).unwrap()).unwrap();
            expected.next_id = 12;
            assert_eq!(route.snapshot(&world), expected);
            assert_eq!(route.references(), 1 + expected.ids.len() as u64);
            for id in expected.ids {
                let key = world.units().id_by_saved(SavedUnitId::new(id)).unwrap();
                assert_eq!(world.units().get(key).unwrap().complex.mPatrolGroup.unwrap().to_raw(), raw);
                assert_eq!(world.units().holders(key), Some(1));
            }
        }
    }
}

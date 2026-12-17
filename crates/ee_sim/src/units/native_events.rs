//! Restore saved player alerts without replaying announcements. Active
//! attacks still need their sight contributions after map visibility setup.
use crate::{
    ids::{PlayerId, SavedUnitId},
    units::{
        player_events::{EeUnitsPlayerEvent, EeUnitsPlayerEvents},
        player_lists::EeUnitsOffMapInfo,
        player_objects::RtsUnitHandle,
        player_units::player_unit_in,
    },
    World,
};

#[cfg(not(test))]
impl super::NativePlayerState {
    pub(super) fn stage_events(&self, world: &mut World) -> Result<Vec<[i32; 2]>, &'static str> {
        install(world, self.staged.player.player, &self.events, &self.off_map)
    }
}

fn install(
    world: &mut World,
    seat: PlayerId,
    events: &[EeUnitsPlayerEvent],
    records: &[EeUnitsOffMapInfo],
) -> Result<Vec<[i32; 2]>, &'static str> {
    let player = world.player(seat).ok_or("missing native event player")?;
    let lists = player.lists.as_deref().ok_or("missing native player lists")?;
    if !lists.off_map.is_empty()
        || player.events.deferred.is_some()
        || player.events.events.as_deref() != Some(&EeUnitsPlayerEvents::default())
    {
        return Err("native events require fresh player lists");
    }

    let mut loaded = EeUnitsPlayerEvents::default();
    let mut sight = Vec::new();
    for &event in events {
        if !event.time.is_finite() || !(1..=3).contains(&event.kind) || (event.active && event.kind != 1) {
            return Err("invalid native player alert");
        }
        loaded.push_loaded(event);
        if event.active {
            sight.push([event.x, event.y]);
        }
    }

    // Like repair_off_map, resolve by the saved owner's bucket. A null
    // entry has no reference. Duplicate entries hold independent references.
    let mut repaired = Vec::with_capacity(records.len());
    for mut record in records.iter().rev().copied() {
        let raw = u32::try_from(record.mUnit.raw()).map_err(|_| "invalid native off-map ID")?;
        if raw == u32::MAX {
            continue;
        }
        let saved = SavedUnitId::new(raw);
        let owner = saved.player().ok_or("invalid native off-map owner")?;
        let key = world.units().id_by_saved(saved).ok_or("missing native off-map unit")?;
        let member = player_unit_in(world, world.player_handle(owner), raw).ok_or("missing native off-map member")?;
        if member.rts.mPlayer != Some(owner) || world.units().handle_of(key) != Some(member.as_handle()) {
            return Err("inconsistent native off-map member");
        }
        record.mUnit = RtsUnitHandle::from_raw(member.as_handle() as usize);
        repaired.push((key, record));
    }

    for &(key, _) in &repaired {
        world.units_mut().add_holder(key);
    }
    let player = world.player_mut(seat).unwrap();
    player.lists.as_deref_mut().unwrap().off_map.extend(repaired.into_iter().rev().map(|(_, record)| record));
    *player.events.events.as_deref_mut().unwrap() = loaded;
    Ok(sight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Player, Unit};

    #[test]
    fn native_alerts_preserve_serials_and_sight_order_without_folding() {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.events.events = Some(Box::default());
        player.lists = Some(Box::default());
        world.set_player(seat, player);
        let attack = EeUnitsPlayerEvent {
            kind: 1,
            source_x: 5,
            source_y: 6,
            x: 1,
            y: 2,
            active: true,
            time: 12800.,
            ..Default::default()
        };
        let rows = [attack, EeUnitsPlayerEvent { active: false, ..attack }, EeUnitsPlayerEvent { x: 3, ..attack }];
        assert!(install(&mut world, seat, &[EeUnitsPlayerEvent { time: f32::NAN, ..attack }], &[]).is_err());
        assert_eq!(install(&mut world, seat, &rows, &[]).unwrap(), [[1, 2], [3, 2]]);
        assert!(install(&mut world, seat, &rows, &[]).is_err());
        let list = world.player_mut(seat).unwrap().events.events.as_deref_mut().unwrap();
        assert_eq!(list.current, None);
        assert_eq!(list.ping, 0.);
        for (index, event) in rows.into_iter().enumerate() {
            assert_eq!(list.events[index], (index as u64 + 1, event));
            assert_eq!(list.next_event(), Some(event));
        }
    }

    #[test]
    fn native_off_map_holders_wait_for_all_records_and_preserve_duplicate_order() {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.events.events = Some(Box::default());
        player.lists = Some(Box::default());
        let saved = SavedUnitId::from_parts(seat, 7);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = saved.raw();
        unit.rts.mPlayer = Some(seat);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(saved, key);
        player.buckets[7].first = handle as usize;
        player.buckets[7].count = 1;
        world.set_player(seat, player);
        let record = |id, time| EeUnitsOffMapInfo {
            mUnit: RtsUnitHandle::from_raw(id as usize),
            mTime: time,
            mReason: 3,
            mLocation: [4, 5],
        };
        let a = record(saved.raw(), 10);
        let b = record(saved.raw(), 20);
        assert!(install(&mut world, seat, &[], &[record(saved.raw() + 1, 0), a]).is_err());
        assert_eq!(world.units().holders(key), Some(1));
        install(&mut world, seat, &[], &[a, record(u32::MAX, 0), b]).unwrap();
        let entries = &world.player(seat).unwrap().lists.as_ref().unwrap().off_map;
        let resolved = RtsUnitHandle::from_raw(handle as usize);
        assert_eq!(entries, &[EeUnitsOffMapInfo { mUnit: resolved, ..a }, EeUnitsOffMapInfo { mUnit: resolved, ..b }]);
        assert_eq!(world.units().holders(key), Some(3));
    }
}

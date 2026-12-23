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
        let member = world
            .player_key(owner)
            .and_then(|owner| player_unit_in(world, owner, raw))
            .ok_or("missing native off-map member")?;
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

/// Restore the owner and each sharing ally before the local terrain reference.
/// Repeated alerts contribute separate counts even on an already visible tile.
pub(super) fn restore_sight(
    world: &mut World,
    owner: PlayerId,
    local: PlayerId,
    tiles: &[[i32; 2]],
) -> Result<(), &'static str> {
    use crate::units::{dm_body::ShownTile, rec::MapSource, tile_sight, tile_sight_host};
    let player = world.player(owner).ok_or("missing native alert owner")?.handle();
    let viewer = world.player(local).ok_or("missing native alert viewer")?.handle();
    let display = tile_sight::shows(world, Some(viewer), Some(player));
    for &at in tiles {
        let [x, y] = at;
        let map = world.map().ok_or("missing native alert map")?;
        // Conversion alerts can point off the diamond. A missing tile
        // contributes neither visibility nor a terrain reference.
        let Some(tile) = map.tile(x.into(), y.into()) else { continue };
        if display && !map.terrain.is_valid_tile(x as u32, y as u32) {
            return Err("missing native alert terrain");
        }
        let mut change = tile_sight::Change::player(
            true,
            true,
            Some(player),
            Some(crate::ids::TileHandle::from_u64(tile.as_handle())),
            at,
        );
        while let Some((handle, recipient)) = change.restore_next(world) {
            if let Some(images) = ShownTile::prepare(
                world,
                handle.raw_u64(),
                crate::ids::PlayerHandle::opt_u64(recipient),
                (x.into(), y.into()),
            ) {
                images.retire_native(world)?;
            }
        }
        if display {
            tile_sight_host::terrain_sight(world, MapSource::Active(0), at, true);
        }
    }
    Ok(())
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
    fn native_attack_sight_counts_repeats_without_replaying_statistics_or_retiring_unrelated_images() {
        use crate::{
            ids::ClassId,
            units::{dop_more, player_diplomacy},
            world::{Map, UnitClass},
        };
        let mut world = World::new();
        let [owner, local, other] = [1, 2, 3].map(|index| PlayerId::new(index).unwrap());
        let seats = [owner, local, other].map(|id| {
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(id.raw());
            player.saved.mSharedLOS = id != other;
            player.lists = Some(Box::default());
            world.set_player(id, player);
            world.player_key(id).unwrap()
        });
        player_diplomacy::restore_shared_sight(&mut world, &seats);
        let mut map = Box::new(Map::new(1.));
        map.configure_dimensions(4, 4, 4);
        map.terrain.create_flat_mesh(4, 4);
        map.reserve_tiles(1);
        map.reset_grid(64);
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(4, 3, Some(index));
        map.terrain.set_tile_reference_count(4, 3, 5);
        map.tile_mut(4, 3).unwrap().visibility_words_mut()[1] = 3;
        world.install_map(map);

        let class = ClassId::new(1);
        let mut row = UnitClass::new();
        row.fields.mTileSize = 1;
        world.unit_classes_mut().insert(class, row);
        let mut source = Box::new(Unit::new(false));
        let saved = SavedUnitId::from_parts(owner, 9);
        source.rts.mUnitID = saved.raw();
        source.unit.mUnitClass = Some(class);
        let (key, _) = world.units_mut().insert(source, false);
        world.units_mut().register_saved_id(saved, key);
        let [seen, unseen] = [local, other]
            .map(|viewer| dop_more::install_native(&mut world, index, saved, viewer, None).unwrap().unwrap());
        assert_eq!(world.units().holders(key), Some(3));
        restore_sight(&mut world, owner, local, &[[4, 3], [-10000, 8], [4, 3]]).unwrap();
        let map = world.map().unwrap();
        let tile = map.tile(4, 3).unwrap();
        assert_eq!([1, 2, 3].map(|id| tile.visibility(id)), [3, 5, 0]);
        assert_eq!(map.terrain.tile(4, 3).reference_count, 7);
        assert_eq!(world.player(owner).unwrap().stats_store.last(0x18), 0);
        assert_eq!(tile.doppelgangers(), &[unseen]);
        assert!(world.doppelganger(seen).is_none());
        assert_eq!(world.units().holders(key), Some(2));
        restore_sight(&mut world, other, local, &[[4, 3]]).unwrap();
        assert_eq!(world.map().unwrap().terrain.tile(4, 3).reference_count, 7);
        assert_eq!(world.units().holders(key), Some(1));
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
        player.buckets[7].first = crate::ids::UnitHandle::from_u64(handle);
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
        let resolved = crate::units::player_objects::RtsUnitHandle::from_raw(handle as usize);
        assert_eq!(entries, &[EeUnitsOffMapInfo { mUnit: resolved, ..a }, EeUnitsOffMapInfo { mUnit: resolved, ..b }]);
        assert_eq!(world.units().holders(key), Some(3));
    }
}

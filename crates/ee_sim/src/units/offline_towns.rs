//! Stage player towns before the continent manager resolves (seat, town ID)
//! serial references. Unlike a native save, vacant town slots matter here.
use super::sections::{put_bytes, Reader};
use crate::{
    astar::cm_io,
    ids::PlayerId,
    units::{player_lists::PlayerList, town_save::SavedTown, town_split},
    World,
};
use std::collections::{BTreeMap, BTreeSet};

const MAGIC: &[u8; 5] = b"EETW\x01";

#[derive(Default)]
struct Seat {
    occupied: Vec<bool>,
    rows: Vec<SavedTown>,
}

#[derive(Default)]
struct Towns {
    counter: i32,
    seats: BTreeMap<PlayerId, Seat>,
}

pub(super) fn capture(world: &World) -> Result<Vec<u8>, &'static str> {
    let mut out = MAGIC.to_vec();
    out.extend(world.area_ids.town.to_le_bytes());
    for (seat, owner) in world.players() {
        let Some(lists) = owner.lists.as_deref() else { continue };
        let slots = &lists[PlayerList::Towns];
        if slots.is_empty() {
            continue;
        }
        out.push(seat.raw());
        out.extend(u32::try_from(slots.len()).map_err(|_| "oversized town list")?.to_le_bytes());
        for &handle in slots {
            if handle == 0 {
                out.extend(0i32.to_le_bytes());
                continue;
            }
            let town = &world.towns().get(handle).ok_or("missing town")?.town;
            // The full unit archive retains the patrol by this town's ID
            // and binds it after all player towns have been allocated.
            if town.mPlayer.raw() as u64 != owner.as_handle() || town.mTownID <= 0 {
                return Err("unsupported town binding");
            }
            // The geometry block already carries the ordered hull.
            let row = town_split::saved_town(town, Vec::new());
            out.extend(row.id.to_le_bytes());
            for value in row.counters {
                out.extend(value.to_le_bytes());
            }
            out.push(u8::from(row.near_water) | (u8::from(row.near_map_edge) << 1));
            out.extend(town.mContinent.to_le_bytes());
            put_bytes(&mut out, &cm_io::area_bytes(world, handle))?;
        }
    }
    if out.len() == MAGIC.len() + 4 && world.area_ids.town == 0 {
        return Ok(Vec::new());
    }
    validate(&out)?;
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<Towns, &'static str> {
    if bytes.is_empty() {
        return Ok(Towns::default());
    }
    let mut input = Reader(bytes.strip_prefix(MAGIC).ok_or("unknown town archive")?);
    let counter = i32::from_le_bytes(input.read()?);
    if counter < 0 || (counter == 0 && input.0.is_empty()) {
        return Err("invalid town counter");
    }
    let mut seats = BTreeMap::new();
    let mut identifiers = BTreeSet::new();
    let mut serials = BTreeSet::new();
    let mut scratch = World::new();
    while !input.0.is_empty() {
        let id = PlayerId::new(input.read::<1>()?[0]).ok_or("invalid town owner")?;
        let len = u32::from_le_bytes(input.read()?) as usize;
        if len == 0 || len > input.0.len() / 4 || seats.last_key_value().is_some_and(|(&last, _)| last >= id) {
            return Err("invalid town slots");
        }
        let mut seat = Seat::default();
        for _ in 0..len {
            let id = i32::from_le_bytes(input.read()?);
            seat.occupied.push(id != 0);
            if id == 0 {
                continue;
            }
            if !(1..=counter).contains(&id) || !identifiers.insert(id) {
                return Err("invalid town id");
            }
            let mut row = SavedTown { id, ..Default::default() };
            for value in &mut row.counters {
                *value = i32::from_le_bytes(input.read()?);
            }
            let [flags] = input.read()?;
            if flags > 3 {
                return Err("invalid town flags");
            }
            row.near_water = flags & 1 != 0;
            row.near_map_edge = flags & 2 != 0;
            row.continent = i32::from(u16::from_le_bytes(input.read()?));
            let block = input.bytes()?;
            let (_, handle) = scratch.towns_mut().alloc_town(None::<crate::ids::PlayerHandle>);
            if !cm_io::read_area_bytes_in(&mut scratch, handle, block) || cm_io::area_bytes(&scratch, handle) != block {
                return Err("invalid town geometry");
            }
            let area = scratch.towns_mut().remove_town(handle).unwrap().area.area;
            if area.area_type != 5 || !area.hull_area.is_finite() || (area.serial != 0 && !serials.insert(area.serial))
            {
                return Err("invalid town area");
            }
            row.area = block.to_vec();
            seat.rows.push(row);
        }
        seats.insert(id, seat);
    }
    Ok(Towns { counter, seats })
}

pub(super) fn validate(bytes: &[u8]) -> Result<(), &'static str> {
    decode(bytes).map(|_| ())
}

pub(super) fn install(world: &mut World, bytes: &[u8]) -> Result<(), &'static str> {
    let saved = decode(bytes)?;
    if world.players().any(|(_, p)| p.lists.as_ref().is_some_and(|lists| !lists[PlayerList::Towns].is_empty())) {
        return Err("occupied town destination");
    }
    for &id in saved.seats.keys() {
        if world.player(id).and_then(|owner| owner.lists.as_deref()).is_none() {
            return Err("missing town player list");
        }
    }
    for (id, seat) in saved.seats {
        let owner = world.player_key(id).ok_or("missing town player")?;
        town_split::stage_native(world, owner, &seat.rows)?;
        let slots = &mut world.player_mut(id).unwrap().lists.as_mut().unwrap()[PlayerList::Towns];
        let mut handles = std::mem::take(slots).into_iter();
        slots.extend(seat.occupied.into_iter().map(|live| if live { handles.next().unwrap() } else { 0 }));
    }
    world.area_ids.town = saved.counter;
    Ok(())
}

#[test]
fn towns_restore_slot_geometry_and_counter_before_region_links() {
    fn roster(id: PlayerId, first_handle: u32) -> World {
        let mut world = World::new();
        world.skip_handles(first_handle);
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.mPlayerID = id.raw().into();
        owner.lists = Some(Box::default());
        world.set_player(id, owner);
        world
    }
    let seat = PlayerId::new(2).unwrap();
    let mut source = roster(seat, 0);
    assert!(capture(&source).unwrap().is_empty());
    source.area_ids.town = 7;
    let owner = source.player_handle(seat);
    for id in [5, 2] {
        let (_, h) = source.towns_mut().alloc_town(owner);
        let town = source.towns_mut().get_mut(h).unwrap();
        town.town.mTownID = id;
        town.town.mNearMapEdge = true;
        town.town.mNumWalls = id + 7;
        town.town.mContinent = 4;
        town.area.area.serial = id as u32 + 4;
        town.area.area.area_type = 5;
        source.player_mut(seat).unwrap().lists.as_mut().unwrap()[PlayerList::Towns].extend([0, h.raw_u64()]);
    }
    let bytes = capture(&source).unwrap();
    let mut target = roster(seat, 9);
    assert!(install(&mut target, &bytes[..bytes.len() - 1]).is_err());
    assert!(capture(&target).unwrap().is_empty());
    assert!(install(&mut World::new(), &bytes).is_err());
    install(&mut target, &bytes).unwrap();
    assert_eq!(capture(&target).unwrap(), bytes);
    assert!(install(&mut target, &bytes).is_err());
    let slots = &target.player(seat).unwrap().lists.as_ref().unwrap()[PlayerList::Towns];
    assert_eq!([slots[0], slots[2]], [0, 0]);
    let town = target.towns().get(slots[1]).unwrap();
    assert_eq!(town.town.mPlayer.raw() as u64, target.player_handle(seat));
    assert_ne!(target.player_handle(seat), owner);
    assert_eq!(town.town.mTownID, 5);
    assert_eq!(town.area.area.serial, 9);
    let mut invalid = bytes.clone();
    invalid[5..9].copy_from_slice(&4i32.to_le_bytes());
    assert!(validate(&invalid).is_err());
    let last = slots[3];
    target.towns_mut().get_mut(last).unwrap().town.mTownID = 5;
    assert!(capture(&target).is_err());
}

//! A carrier retains each passenger, and each passenger retains its carrier.
//! The player's off-map list independently retains the passenger. Neither
//! list can be reconstructed by sorting the other. Preserve both orders.
use super::{Row, UnitArchive};
use crate::{
    ids::{PlayerId, SavedUnitId, UnitHandle},
    units::{player_lists::EeUnitsOffMapInfo, player_objects::RtsUnitHandle},
    world::unit::UnitsById,
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Hold {
    capacity: i32,
    room: i32,
    garrison_capacity: i32,
    count: i32,
    population: i32,
    passengers: Vec<(SavedUnitId, i32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Departure {
    unit: SavedUnitId,
    tile: [i32; 2],
    time: u32,
    reason: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Cargo {
    holds: BTreeMap<SavedUnitId, Hold>,
    away: Vec<Departure>,
}

impl Cargo {
    pub fn is_empty(&self) -> bool {
        self.holds.is_empty() && self.away.is_empty()
    }

    pub fn capture(
        world: &World,
        ids: &UnitsById,
        rows: &BTreeMap<SavedUnitId, Row>,
        player: Option<PlayerId>,
        extra: &mut BTreeMap<SavedUnitId, (u32, u32)>,
    ) -> Result<Self, &'static str> {
        let mut saved = Self::default();
        let mut consume = |id| {
            let (count, _) = extra.get_mut(&id).ok_or("missing cargo reference")?;
            *count = count.checked_sub(1).ok_or("missing cargo reference")?;
            Ok::<_, &'static str>(())
        };
        let mut aboard = BTreeSet::new();
        for (&carrier, row) in rows {
            if row.idle.is_none() {
                continue;
            }
            let key = ids.resolve(carrier).expect("validated carrier");
            let cx = &world.units().get(key).unwrap().complex;
            if cx.mCargo.is_empty() && cx.mCargoRoom == 0 && cx.mGarrisonCount == 0 && cx.mGarrisonPopulation == 0 {
                continue;
            }
            let class = &world
                .class(row.binding.class.as_ref().ok_or("classless carrier")?.id)
                .ok_or("missing carrier class")?
                .fields;
            let mut passengers = Vec::new();
            for slot in &cx.mCargo {
                let passenger = slot.ok_or("empty cargo slot")?;
                let unit = world.units().get(passenger).ok_or("stale passenger")?;
                if unit.complex.mContainer != Some(key) || !aboard.insert(passenger) {
                    return Err("inconsistent cargo links");
                }
                let id = ids.saved(world, unit.key()).map_err(|_| "unregistered passenger")?;
                let weight = world
                    .class(unit.unit.mUnitClass.ok_or("classless passenger")?)
                    .ok_or("missing passenger class")?
                    .fields
                    .mWeight;
                consume(carrier)?;
                consume(id)?;
                passengers.push((id, weight));
            }
            saved.holds.insert(
                carrier,
                Hold {
                    capacity: class.mTransportCapacity,
                    room: cx.mCargoRoom,
                    garrison_capacity: class.mGarrisonCapacity,
                    count: cx.mGarrisonCount,
                    population: cx.mGarrisonPopulation,
                    passengers,
                },
            );
        }
        for &id in rows.keys() {
            let key = ids.resolve(id).expect("validated unit");
            if world.units().get(key).unwrap().complex.mContainer.is_some() != aboard.contains(&key) {
                return Err("unaccounted passenger");
            }
        }
        for (seat, p) in world.players().filter(|(seat, _)| player.is_none_or(|slot| slot == *seat)) {
            let Some(lists) = p.lists.as_deref() else { continue };
            for rec in &lists.off_map {
                let unit =
                    ids.saved(world, UnitHandle::from_raw(rec.mUnit.raw())).map_err(|_| "unresolved off-map unit")?;
                if unit.player() != Some(seat) {
                    return Err("foreign off-map passenger");
                }
                consume(unit)?;
                saved.away.push(Departure { unit, tile: rec.mLocation, time: rec.mTime, reason: rec.mReason });
            }
        }
        Ok(saved)
    }

    pub fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if self.is_empty() {
            return Ok(());
        }
        if archive.player.is_some() {
            return Err("cargo requires a complete roster");
        }
        let complex = |id| archive.rows.get(&id).is_some_and(|r| r.idle.is_some() && r.binding.class.is_some());
        let mut passengers = BTreeSet::new();
        for (&id, hold) in &self.holds {
            if !complex(id)
                || hold.capacity < 0
                || hold.garrison_capacity < 0
                || !(0..=hold.garrison_capacity).contains(&hold.count)
                || hold.room > hold.capacity
            {
                return Err("invalid carrier state");
            }
            // Ignore-room loading may take the remaining room below zero.
            // Replacing a passenger may instead clamp it to zero.
            let mut room = hold.capacity;
            for &(unit, weight) in &hold.passengers {
                if weight < 0 || !complex(unit) || !passengers.insert(unit) {
                    return Err("invalid cargo passenger");
                }
                room = room.checked_sub(weight).ok_or("cargo weight overflow")?;
            }
            if !hold.passengers.is_empty() && hold.room != room && !(room < 0 && hold.room == 0) {
                return Err("inconsistent cargo room");
            }
        }
        // Every passenger has one parent. Walk down from the outermost
        // carriers, so no cycle can enter the work list. Unvisited holds
        // belong to a cycle or hang from one. Keep archive depth off the stack.
        let mut roots: Vec<_> =
            self.holds.iter().filter_map(|(id, hold)| (!passengers.contains(id)).then_some(hold)).collect();
        let mut remaining = self.holds.len();
        while let Some(hold) = roots.pop() {
            remaining -= 1;
            roots.extend(hold.passengers.iter().filter_map(|(unit, _)| self.holds.get(unit)));
        }
        if remaining != 0 {
            return Err("cyclic cargo links");
        }
        if archive.placement.as_ref().is_some_and(|grid| grid.contains_tiled(&passengers)) {
            return Err("passenger on terrain");
        }
        let mut last = None;
        for rec in &self.away {
            let seat = rec.unit.player().ok_or("invalid passenger owner")?.raw();
            if !passengers.remove(&rec.unit) || last.is_some_and(|prev| prev > seat) || !matches!(rec.reason, 1 | 5 | 6)
            {
                return Err("invalid off-map passenger");
            }
            last = Some(seat);
        }
        Ok(())
    }

    pub fn accepts(&self, prior: &Self) -> bool {
        prior.holds.iter().all(|(id, h)| {
            h.passengers.is_empty() || self.holds.get(id).is_some_and(|next| next.passengers == h.passengers)
        }) && (prior.away.is_empty() || prior.away.iter().map(|r| r.unit).eq(self.away.iter().map(|r| r.unit)))
    }

    pub fn check_content(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        let class = |unit| {
            let id = archive.rows[&unit].binding.class.as_ref().expect("validated cargo class").id;
            world.class(id).map(|c| &c.fields).ok_or("missing cargo class")
        };
        for (&id, h) in &self.holds {
            let carrier = class(id)?;
            if carrier.mTransportCapacity != h.capacity || carrier.mGarrisonCapacity != h.garrison_capacity {
                return Err("changed cargo capacity");
            }
            for &(passenger, weight) in &h.passengers {
                if class(passenger)?.mWeight != weight {
                    return Err("changed passenger weight");
                }
            }
        }
        Ok(())
    }

    /// Row application clears links but preserves existing arena retains.
    /// Do not run boarding logic or debit population again on restore.
    pub fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&id, h) in &self.holds {
            let carrier = ids.resolve(id).expect("installed carrier");
            let fresh = prior.and_then(|a| a.holds.get(&id)).is_none_or(|old| old.passengers.is_empty());
            let mut slots = Vec::with_capacity(h.passengers.len());
            for &(unit, _) in &h.passengers {
                let passenger = ids.resolve(unit).expect("installed passenger");
                if fresh {
                    world.units_mut().add_holder(carrier).unwrap();
                    world.units_mut().add_holder(passenger).unwrap();
                }
                world.units_mut().get_mut(passenger).unwrap().complex.mContainer = Some(carrier);
                slots.push(Some(passenger));
            }
            let cx = &mut world.units_mut().get_mut(carrier).unwrap().complex;
            cx.mCargo = slots;
            cx.mCargoRoom = h.room;
            cx.mGarrisonCount = h.count;
            cx.mGarrisonPopulation = h.population;
        }
        let fresh = prior.is_none_or(|a| a.away.is_empty());
        let mut previous = None;
        for rec in &self.away {
            let seat = rec.unit.player().expect("validated owner");
            let id = ids.resolve(rec.unit).expect("installed passenger");
            if fresh {
                world.units_mut().add_holder(id).unwrap();
            }
            let handle = world.units().key_of(id).unwrap();
            let records = &mut world.player_mut(seat).unwrap().lists.get_or_insert_with(Default::default).off_map;
            if previous != Some(seat) {
                records.clear();
                previous = Some(seat);
            }
            records.push(EeUnitsOffMapInfo {
                mLocation: rec.tile,
                mUnit: RtsUnitHandle::from_raw(handle.raw()),
                mTime: rec.time,
                mReason: rec.reason,
            });
        }
    }

    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        f.write_u32(self.holds.len() as u32)?;
        for (&id, h) in &self.holds {
            f.write_u32(id.raw())?;
            for n in [h.capacity, h.room, h.garrison_capacity, h.count, h.population] {
                f.write_i32(n)?;
            }
            f.write_u32(h.passengers.len() as u32)?;
            for &(passenger, weight) in &h.passengers {
                f.write_u32(passenger.raw())?;
                f.write_i32(weight)?;
            }
        }
        f.write_u32(self.away.len() as u32)?;
        for rec in &self.away {
            f.write_u32(rec.unit.raw())?;
            f.write_i32(rec.tile[0])?;
            f.write_i32(rec.tile[1])?;
            f.write_u32(rec.time)?;
            f.write_i32(rec.reason)?;
        }
        Ok(())
    }
    pub fn read(f: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let mut saved = Self::default();
        let count = f.read_u32()? as usize;
        if count == 0 || count > rows {
            return Err(Error::Failed);
        }
        let mut remaining = rows;
        for _ in 0..count {
            let unit = SavedUnitId::new(f.read_u32()?);
            if saved.holds.last_key_value().is_some_and(|(&prev, _)| prev >= unit) {
                return Err(Error::Failed);
            }
            let capacity = f.read_i32()?;
            let room = f.read_i32()?;
            let garrison_capacity = f.read_i32()?;
            let count = f.read_i32()?;
            let population = f.read_i32()?;
            let len = f.read_u32()? as usize;
            remaining = remaining.checked_sub(len).ok_or(Error::Failed)?;
            if len == 0 && room == 0 && count == 0 && population == 0 {
                return Err(Error::Failed);
            }
            let mut passengers = Vec::with_capacity(len);
            for _ in 0..len {
                passengers.push((SavedUnitId::new(f.read_u32()?), f.read_i32()?));
            }
            saved.holds.insert(unit, Hold { capacity, room, garrison_capacity, count, population, passengers });
        }
        let n = f.read_u32()? as usize;
        if n > rows - remaining {
            return Err(Error::Failed);
        }
        for _ in 0..n {
            saved.away.push(Departure {
                unit: SavedUnitId::new(f.read_u32()?),
                tile: [f.read_i32()?, f.read_i32()?],
                time: f.read_u32()?,
                reason: f.read_i32()?,
            });
        }
        Ok(saved)
    }
}

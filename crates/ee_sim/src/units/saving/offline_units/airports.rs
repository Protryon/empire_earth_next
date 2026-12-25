//! A controller owns its airport handles and every queued request separately.
//! The slot order and both FIFO orders affect which plane gets clearance.
use super::{BTreeMap, BTreeSet, FsFile, FsWrite, MemoryBuffer, PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use crate::{
    ids::AtcId,
    units::atc::{ControllerSlot, Item, Listed, RequestKind, Slot},
};
use ee_base::fs::{self, Error::Failed};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Airports(BTreeMap<(PlayerId, ControllerSlot), Vec<Airport>>);

#[derive(Clone, Debug, PartialEq)]
struct Airport {
    id: SavedUnitId,
    capacity: i32,
    landing: Vec<SavedUnitId>,
    takeoff: Vec<(SavedUnitId, RequestKind)>,
}

impl Airport {
    fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        std::iter::once(self.id).chain(self.landing.iter().copied()).chain(self.takeoff.iter().map(|&(id, _)| id))
    }
}

impl Airports {
    pub(super) fn capture(world: &World, ids: &UnitsById, player: Option<PlayerId>) -> Result<Self, &'static str> {
        let mut saved = Self::default();
        let id = |unit: Listed| {
            let handle = world.units().key_of_opt(unit.live());
            ids.saved(world, handle).map_err(|_| "unregistered air traffic unit")
        };
        for (seat, owner) in world.players() {
            if player.is_some_and(|p| p != seat) {
                continue;
            }
            for (index, key) in owner.objects.air_traffic.into_iter().enumerate() {
                let Some(key) = key else { continue };
                let control = world.atcs().get(key).ok_or("stale air traffic control")?;
                if control.slots.is_empty() {
                    if control.max_cargo != 0 {
                        return Err("air capacity without airports");
                    }
                    continue;
                }
                if player.is_some() {
                    return Err("airports require a full roster");
                }
                let mut slots = Vec::new();
                let mut capacity = 0i32;
                for slot in &control.slots {
                    let airport = slot.airport.live().and_then(|id| world.units().get(id)).ok_or("stale airport")?;
                    let class = airport.unit.unit_class.and_then(|id| world.class(id)).ok_or("classless airport")?;
                    let room = class.fields.transport_capacity;
                    capacity = capacity.checked_add(room).ok_or("airport capacity overflow")?;
                    if slot.landing.iter().any(|x| x.kind != RequestKind::LANDING) {
                        return Err("invalid landing request");
                    }
                    slots.push(Airport {
                        id: id(slot.airport)?,
                        capacity: room,
                        landing: slot.landing.iter().map(|x| id(x.unit)).collect::<Result<_, _>>()?,
                        takeoff: slot
                            .takeoff
                            .iter()
                            .map(|x| id(x.unit).map(|u| (u, x.kind)))
                            .collect::<Result<_, _>>()?,
                    });
                }
                if control.max_cargo != capacity {
                    return Err("airport capacity mismatch");
                }
                let slot = ControllerSlot::from_index(index).expect("player controller index");
                saved.0.insert((seat, slot), slots);
            }
        }
        Ok(saved)
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.values().flatten().flat_map(Airport::targets)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        let mut seen = BTreeSet::new();
        for (&(seat, controller), slots) in &self.0 {
            if archive.player.is_some() {
                return Err("invalid airport controller");
            }
            let mut capacity = 0i32;
            for slot in slots {
                if slot.capacity < 0 || slot.takeoff.iter().any(|&(_, kind)| kind == RequestKind::LANDING) {
                    return Err("invalid airport slot");
                }
                capacity = capacity.checked_add(slot.capacity).ok_or("airport capacity overflow")?;
                for id in slot.targets() {
                    let row = archive.rows.get(&id).ok_or("missing air traffic unit")?;
                    let idle = row.idle.as_ref().ok_or("noncomplex air traffic unit")?;
                    if row.binding.owner != seat || row.is_ghost() || !seen.insert(id) {
                        return Err("invalid air traffic member");
                    }
                    if id != slot.id
                        && (row.binding.class.as_ref().is_none_or(|class| !super::flight::landable(class.category))
                            || idle.flight.as_ref().is_none_or(|flight| flight.controller() != Some(controller)))
                    {
                        return Err("invalid queued aircraft");
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        prior.0.iter().all(|(key, slots)| self.0.get(key) == Some(slots))
    }

    pub(super) fn check_content(
        &self,
        world: &World,
        archive: &UnitArchive,
        totals: &mut BTreeMap<AtcId, i32>,
    ) -> Result<(), &'static str> {
        for (&(seat, controller), slots) in &self.0 {
            let key = world.player(seat).and_then(|p| controller.get(p)).ok_or("missing airport controller")?;
            totals.entry(key).or_default();
            for slot in slots {
                let class = archive.rows[&slot.id]
                    .binding
                    .class
                    .as_ref()
                    .and_then(|b| world.class(b.id))
                    .ok_or("missing airport class")?;
                let c = &class.fields;
                if !c.is_air_base()
                    || ControllerSlot::from_type(c.air_traffic_type) != Some(controller)
                    || c.transport_capacity != slot.capacity
                {
                    return Err("incompatible airport definition");
                }
            }
        }
        Ok(())
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&(seat, controller), rows) in &self.0 {
            if prior.is_some_and(|p| p.0.contains_key(&(seat, controller))) {
                continue;
            }
            let key = controller.get(world.player(seat).unwrap()).unwrap();
            let mut retain = |id| {
                let unit = ids.resolve(id).expect("installed air traffic member");
                world.units_mut().add_holder(unit).unwrap();
                Listed::Live(unit)
            };
            let slots = rows
                .iter()
                .map(|row| Slot {
                    airport: retain(row.id),
                    landing: row.landing.iter().map(|&id| Item::new(retain(id), RequestKind::LANDING)).collect(),
                    takeoff: row.takeoff.iter().map(|&(id, kind)| Item::new(retain(id), kind)).collect(),
                })
                .collect();
            let control = world.atcs_mut().get_mut(key).unwrap();
            control.slots = slots;
            control.max_cargo = rows.iter().map(|row| row.capacity).sum();
        }
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> fs::Result<()> {
        f.write_u32(self.0.len() as u32)?;
        for (&(seat, controller), slots) in &self.0 {
            f.write_u8(seat.raw())?;
            f.write_u8(controller.index())?;
            f.write_u32(slots.len() as u32)?;
            for row in slots {
                f.write_u32(row.id.raw())?;
                f.write_i32(row.capacity)?;
                f.write_u32(row.landing.len() as u32)?;
                for id in &row.landing {
                    f.write_u32(id.raw())?;
                }
                f.write_u32(row.takeoff.len() as u32)?;
                for &(id, kind) in &row.takeoff {
                    f.write_u32(id.raw())?;
                    f.write_u32(kind.saved())?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer, mut remaining: usize) -> fs::Result<Self> {
        let mut saved = Self::default();
        let count = f.read_u32()? as usize;
        if count == 0 || count > remaining {
            return Err(Failed);
        }
        for _ in 0..count {
            let key = (
                PlayerId::new(f.read_u8()?).ok_or(Failed)?,
                ControllerSlot::from_index(usize::from(f.read_u8()?)).ok_or(Failed)?,
            );
            let n = f.read_u32()? as usize;
            if n == 0 || saved.0.last_key_value().is_some_and(|(&last, _)| last >= key) {
                return Err(Failed);
            }
            remaining = remaining.checked_sub(n).ok_or(Failed)?;
            let mut slots = Vec::new();
            for _ in 0..n {
                let id = SavedUnitId::new(f.read_u32()?);
                let capacity = f.read_i32()?;
                let land = f.read_u32()? as usize;
                remaining = remaining.checked_sub(land).ok_or(Failed)?;
                let landing = (0..land).map(|_| f.read_u32().map(SavedUnitId::new)).collect::<fs::Result<_>>()?;
                let depart = f.read_u32()? as usize;
                remaining = remaining.checked_sub(depart).ok_or(Failed)?;
                let mut takeoff = Vec::new();
                for _ in 0..depart {
                    takeoff.push((SavedUnitId::new(f.read_u32()?), RequestKind::from_saved(f.read_u32()?)));
                }
                slots.push(Airport { id, capacity, landing, takeoff });
            }
            saved.0.insert(key, slots);
        }
        Ok(saved)
    }
}

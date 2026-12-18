//! Construction and repair targets, distinct from goals and production queues.
//! Saving the current build can prepend a target already in the queue. Each
//! occupied slot retains its own reference, even when a target repeats.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, SavedUnitId, UnitArchive, UnitId, UnitsById, World};
use ee_base::fs::Error::Failed;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Citizens(BTreeMap<SavedUnitId, Vec<Option<SavedUnitId>>>);

impl Citizens {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        owner: SavedUnitId,
        queue: &[Option<UnitId>],
    ) -> Result<(), &'static str> {
        if queue.is_empty() {
            return Ok(());
        }
        let saved = |key| {
            let handle = world.units().handle_of(key).ok_or("stale citizen target")?;
            ids.saved(world, handle).map_err(|_| "unregistered citizen target")
        };
        let targets = queue.iter().map(|slot| slot.map(saved).transpose()).collect::<Result<_, _>>()?;
        self.0.insert(owner, targets);
        Ok(())
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.values().flatten().filter_map(|slot| *slot)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        for (owner, queue) in &self.0 {
            if archive.player.is_some()
                || archive.rows.get(owner).is_none_or(|row| row.idle.is_none() || row.is_ghost())
            {
                return Err("invalid citizen queue owner");
            }
            // Build orders can name an allied site. No player or class
            // restriction is imposed by the native saved-unit lookup.
            for site in queue.iter().flatten() {
                if site == owner || archive.rows.get(site).is_none_or(|row| row.is_ghost()) {
                    return Err("invalid citizen target");
                }
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        prior.0.iter().all(|(owner, queue)| self.0.get(owner) == Some(queue))
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&owner, slots) in &self.0 {
            let key = ids.resolve(owner).expect("installed citizen");
            let targets: Vec<_> =
                slots.iter().map(|slot| slot.map(|id| ids.resolve(id).expect("installed build target"))).collect();
            let units = world.units_mut();
            // Row::apply cleared the aliases, but an existing queue's
            // holders survive the in-place restore.
            if prior.is_none_or(|old| !old.0.contains_key(&owner)) {
                for &target in targets.iter().flatten() {
                    units.add_holder(target).unwrap();
                }
            }
            units.get_mut(key).unwrap().complex.mCitizenBuildQueue = targets;
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u32(self.0.len() as u32)?;
        for (&owner, slots) in &self.0 {
            file.write_u32(owner.raw())?;
            file.write_u32(u32::try_from(slots.len()).map_err(|_| Failed)?)?;
            for &slot in slots {
                file.write_u32(slot.map_or(u32::MAX, SavedUnitId::raw))?;
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let count = file.read_u32()? as usize;
        if count == 0 || count > rows {
            return Err(Failed);
        }
        let mut queues = Self::default();
        for _ in 0..count {
            let owner = SavedUnitId::new(file.read_u32()?);
            let n = file.read_u32()? as usize;
            // Null and repeated slots mean the unit count is not a bound.
            let remaining = file.contents().len().saturating_sub(file.position() as usize);
            if n == 0 || n > remaining / 4 || queues.0.last_key_value().is_some_and(|(&last, _)| last >= owner) {
                return Err(Failed);
            }
            let mut slots = Vec::with_capacity(n);
            for _ in 0..n {
                let id = file.read_u32()?;
                slots.push((id != u32::MAX).then_some(SavedUnitId::new(id)));
            }
            queues.0.insert(owner, slots);
        }
        Ok(queues)
    }
}

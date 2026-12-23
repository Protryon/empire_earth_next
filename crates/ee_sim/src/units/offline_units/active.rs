//! Portable active lists store only registered complex unit IDs. Preserve
//! each list's insertion order. The update order is also the active set.
use super::UnitArchive;
use crate::{
    app::{active::StepList, active_ffi::active_list_in},
    ids::{PlayerId, SavedUnitId},
    units::{ffi::UnitLookup, world_save::StepRestore},
    World,
};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Activity([Vec<u32>; 3]);

impl Activity {
    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }

    pub(super) fn capture(world: &World, player: Option<PlayerId>) -> Result<Self, &'static str> {
        let lists = StepList::SAVE_ORDER.map(|list| active_list_in(world, list));
        if let Some(player) = player {
            // Other seats may be supplied by the caller. Neither copy nor
            // replace their queues when installing a single inactive seat.
            if lists
                .iter()
                .flatten()
                .chain(&world.active_lists.active)
                .any(|&id| SavedUnitId::new(id).player() == Some(player))
            {
                return Err("active seat requires a full unit archive");
            }
            return Ok(Self::default());
        }
        if world.active_lists.has_pending_handles() {
            return Err("drain pending unit handles before saving");
        }
        if world.active_lists.active.len() != lists[0].len()
            || lists[0].iter().any(|id| !world.active_lists.active.contains(id))
        {
            return Err("active set differs from update order");
        }
        for &id in lists.iter().flatten() {
            let live = UnitLookup::Live.resolve_in(world, id);
            if live.is_none() || UnitLookup::Held.resolve_in(world, id) != live {
                return Err("unresolved active unit");
            }
        }
        Ok(Self(lists))
    }

    pub(super) fn deactivating(&self, id: SavedUnitId) -> bool {
        self.0[2].contains(&id.raw())
    }

    pub(super) fn holders(&self) -> BTreeMap<SavedUnitId, u32> {
        let mut holders = BTreeMap::new();
        for (kind, list) in StepList::SAVE_ORDER.into_iter().zip(&self.0) {
            let count = if kind == StepList::Update { 2 } else { 1 };
            for &id in list {
                *holders.entry(SavedUnitId::new(id)).or_default() += count;
            }
        }
        holders
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if archive.player.is_some() && !self.is_empty() {
            return Err("partial archive contains unit activity");
        }
        for list in &self.0 {
            let mut seen = BTreeSet::new();
            for &id in list {
                let row = archive.rows.get(&SavedUnitId::new(id)).ok_or("unknown active unit")?;
                if !seen.insert(id)
                    || row.idle.is_none()
                    || !(row.binding.stored || row.retired)
                    || row
                        .binding
                        .class
                        .as_ref()
                        .is_none_or(|class| class.kind == crate::units::select::EE_UNIT_TYPE_PATH_POINT as u32)
                {
                    return Err("invalid active unit");
                }
            }
        }
        Ok(())
    }

    pub(super) fn restore(&self, world: &mut World) {
        // In-place restores keep retired actors in exactly the same lists.
        // Every other removed entry still has its roster reference.
        StepRestore::portable(world, &self.0);
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        for list in &self.0 {
            file.write_u32(list.len() as u32).map_err(|_| "cannot write active count")?;
            for &id in list {
                file.write_u32(id).map_err(|_| "cannot write active ID")?;
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> Result<Self, &'static str> {
        let mut activity = Self::default();
        for list in &mut activity.0 {
            let n = file.read_u32().map_err(|_| "missing active count")? as usize;
            if n > rows {
                return Err("oversized active list");
            }
            for _ in 0..n {
                list.push(file.read_u32().map_err(|_| "missing active ID")?);
            }
        }
        if activity.is_empty() {
            return Err("empty active section");
        }
        Ok(activity)
    }
}

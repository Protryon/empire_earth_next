//! Directed collision lists. Each edge owns a reference, independent of
//! attack and selection links. Only the order within each list matters.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, SavedUnitId, UnitArchive, UnitsById, World};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Contacts {
    peers: BTreeMap<SavedUnitId, Vec<SavedUnitId>>,
    // A blocked step retains its own obstacle, even if the same unit
    // appears in the actor's collision list.
    blockers: BTreeMap<SavedUnitId, SavedUnitId>,
}

impl Contacts {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        id: SavedUnitId,
        unit: &crate::world::Unit,
    ) -> Result<(), &'static str> {
        if let Some(key) = unit.complex.blocking_unit {
            let handle = world.units().key_of(key).ok_or("stale blocking unit")?;
            let target = ids.saved(world, handle).map_err(|_| "unregistered blocking unit")?;
            self.blockers.insert(id, target);
        }
        let peers = unit.contacts();
        if !peers.is_empty() {
            let targets = peers
                .iter()
                .map(|&handle| ids.saved(world, handle).map_err(|_| "unregistered contact"))
                .collect::<Result<_, _>>()?;
            self.peers.insert(id, targets);
        }
        Ok(())
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.peers.values().flatten().chain(self.blockers.values()).copied()
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        let eligible = |id| archive.rows.get(id).is_some_and(|row| row.idle.is_some() && !row.is_ghost());
        for (owner, blocker) in &self.blockers {
            if archive.player.is_some()
                || !eligible(owner)
                || owner == blocker
                || archive.rows.get(blocker).is_none_or(|row| row.is_ghost())
            {
                return Err("invalid blocking unit");
            }
        }
        for (owner, peers) in &self.peers {
            if archive.player.is_some() || !eligible(owner) {
                return Err("invalid contact owner");
            }
            let mut seen = BTreeSet::new();
            for peer in peers {
                if peer == owner || !eligible(peer) || !seen.insert(peer) {
                    return Err("invalid contact target");
                }
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        prior.peers.iter().all(|(owner, peers)| self.peers.get(owner) == Some(peers))
            && prior.blockers.iter().all(|(owner, blocker)| self.blockers.get(owner) == Some(blocker))
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&owner, &blocker) in &self.blockers {
            let actor = ids.resolve(owner).expect("installed actor");
            let target = ids.resolve(blocker).expect("installed blocker");
            if prior.is_none_or(|old| !old.blockers.contains_key(&owner)) {
                world.units_mut().add_holder(target).expect("retained blocking unit");
            }
            // Row::apply clears the link even on a repeated restore.
            world.units_mut().get_mut(actor).unwrap().complex.blocking_unit = Some(target);
        }
        for (&owner, peers) in &self.peers {
            if prior.is_some_and(|old| old.peers.contains_key(&owner)) {
                continue;
            }
            let handle = |world: &World, id| {
                world.units().key_of(ids.resolve(id).expect("validated contact")).expect("installed contact")
            };
            let unit = handle(world, owner);
            for &peer in peers.iter().rev() {
                let other = handle(world, peer);
                crate::units::cu_cargo::add_contact_in(world, Some(unit), Some(other));
            }
        }
    }

    pub(super) fn present(&self) -> bool {
        !self.peers.is_empty() || !self.blockers.is_empty()
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        // Both counts are bounded by the checked row count.
        let mut put = |value| file.write_u32(value).map_err(|_| "cannot write contacts");
        // A zero owner count was previously invalid. Only emit the
        // extension for a real obstacle, preserving contact-only records.
        if !self.blockers.is_empty() {
            put(0)?;
            put(self.blockers.len() as u32)?;
            for (actor, blocker) in &self.blockers {
                put(actor.raw())?;
                put(blocker.raw())?;
            }
        }
        put(self.peers.len() as u32)?;
        for (&id, peers) in &self.peers {
            put(id.raw())?;
            put(peers.len() as u32)?;
            for peer in peers {
                put(peer.raw())?;
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> Result<Self, &'static str> {
        let mut take = || file.read_u32().map_err(|_| "truncated contacts");
        let mut result = Self::default();
        let mut count = take()? as usize;
        if count == 0 {
            let links = take()? as usize;
            if links == 0 || links > rows {
                return Err("invalid blocker count");
            }
            for _ in 0..links {
                let actor = SavedUnitId::new(take()?);
                if result.blockers.last_key_value().is_some_and(|(&last, _)| last >= actor) {
                    return Err("invalid blocker order");
                }
                result.blockers.insert(actor, SavedUnitId::new(take()?));
            }
            count = take()? as usize;
        }
        if count > rows {
            return Err("invalid contact owner count");
        }
        for _ in 0..count {
            let owner = SavedUnitId::new(take()?);
            let n = take()? as usize;
            if n == 0 || n >= rows || result.peers.last_key_value().is_some_and(|(&last, _)| last >= owner) {
                return Err("invalid contact list");
            }
            let mut peers = Vec::new();
            for _ in 0..n {
                peers.push(SavedUnitId::new(take()?));
            }
            result.peers.insert(owner, peers);
        }
        Ok(result)
    }
}

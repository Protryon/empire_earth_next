//! Directed collision lists. Each edge owns a reference, independent of
//! attack and selection links. Only the order within each list matters.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, SavedUnitId, UnitArchive, UnitsById, World};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Contacts(BTreeMap<SavedUnitId, Vec<SavedUnitId>>);

impl Contacts {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        id: SavedUnitId,
        peers: &[u64],
    ) -> Result<(), &'static str> {
        if !peers.is_empty() {
            let targets = peers
                .iter()
                .map(|&handle| ids.saved(world, handle).map_err(|_| "unregistered contact"))
                .collect::<Result<_, _>>()?;
            self.0.insert(id, targets);
        }
        Ok(())
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.values().flatten().copied()
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        let eligible = |id| archive.rows.get(id).is_some_and(|row| row.idle.is_some() && !row.is_ghost());
        for (owner, peers) in &self.0 {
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
        prior.0.iter().all(|(owner, peers)| self.0.get(owner) == Some(peers))
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&owner, peers) in &self.0 {
            if prior.is_some_and(|old| old.0.contains_key(&owner)) {
                continue;
            }
            let handle = |world: &World, id| {
                world.units().handle_of(ids.resolve(id).expect("validated contact")).expect("installed contact")
            };
            let unit = handle(world, owner);
            for &peer in peers.iter().rev() {
                let other = handle(world, peer);
                crate::units::cu_cargo::add_contact_in(
                    world,
                    crate::ids::UnitHandle::from_u64(unit),
                    crate::ids::UnitHandle::from_u64(other),
                );
            }
        }
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        // Both counts are bounded by the checked row count.
        let mut put = |value| file.write_u32(value).map_err(|_| "cannot write contacts");
        put(self.0.len() as u32)?;
        for (&id, peers) in &self.0 {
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
        let count = take()? as usize;
        if count == 0 || count > rows {
            return Err("invalid contact owner count");
        }
        let mut result = Self::default();
        for _ in 0..count {
            let owner = SavedUnitId::new(take()?);
            let n = take()? as usize;
            if n == 0 || n >= rows || result.0.last_key_value().is_some_and(|(&last, _)| last >= owner) {
                return Err("invalid contact list");
            }
            let mut peers = Vec::new();
            for _ in 0..n {
                peers.push(SavedUnitId::new(take()?));
            }
            result.0.insert(owner, peers);
        }
        Ok(result)
    }
}

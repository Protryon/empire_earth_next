//! Gates and other compound units have a second, independent chain.
//! Encode each adjacent pair once, in saved source-ID order. Both ends
//! own references, including each side of a middle part.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, SavedUnitId, UnitArchive, UnitsById, World};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Parts(BTreeMap<SavedUnitId, SavedUnitId>);

impl Parts {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        id: SavedUnitId,
        key: crate::ids::UnitId,
        cx: &crate::world::unit_fields::EeUnitsComplexUnitFields,
    ) -> Result<(), &'static str> {
        let units = world.units();
        if let Some(previous) = cx.mPreviousPart {
            if units.get(previous).is_none_or(|p| p.complex.mNextPart != Some(key)) {
                return Err("nonreciprocal previous part");
            }
        }
        if let Some(next) = cx.mNextPart {
            let peer = units.get(next).ok_or("stale next part")?;
            if peer.complex.mPreviousPart != Some(key) {
                return Err("nonreciprocal next part");
            }
            let target = ids.saved(world, peer.as_handle()).map_err(|_| "unregistered next part")?;
            self.0.insert(id, target);
        }
        Ok(())
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.iter().flat_map(|(&a, &b)| [a, b])
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if self.present() && archive.player.is_some() {
            return Err("partial unit part chain");
        }
        let member = |id| archive.rows.get(&id).is_some_and(|row| row.valid && row.idle.is_some() && !row.is_ghost());
        let mut incoming = BTreeSet::new();
        for (&head, &tail) in &self.0 {
            if !member(head) || !member(tail) || head.player() != tail.player() || !incoming.insert(tail) {
                return Err("invalid unit part");
            }
        }
        // Each part has at most one predecessor. A cycle has no head
        // and can never be reached from a well-formed chain.
        let mut visited = 0;
        for head in self.0.keys().filter(|id| !incoming.contains(*id)) {
            let mut current = head;
            while let Some(next) = self.0.get(current) {
                visited += 1;
                current = next;
            }
        }
        if visited != self.0.len() {
            return Err("cycle in unit parts");
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        prior.0.iter().all(|(id, next)| self.0.get(id) == Some(next))
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&head, &tail) in &self.0 {
            let a = ids.resolve(head).expect("installed part");
            let b = ids.resolve(tail).expect("installed part");
            let units = world.units_mut();
            // Row::apply reset both aliases. In-place holders survive.
            units.get_mut(a).unwrap().complex.mNextPart = Some(b);
            units.get_mut(b).unwrap().complex.mPreviousPart = Some(a);
            if prior.is_none_or(|p| !p.0.contains_key(&head)) {
                units.add_holder(a).unwrap();
                units.add_holder(b).unwrap();
            }
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u32(self.0.len() as u32)?;
        for (&head, &tail) in &self.0 {
            file.write_u32(head.raw())?;
            file.write_u32(tail.raw())?;
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let n = file.read_u32()? as usize;
        if n == 0 || n >= rows {
            return Err(ee_base::fs::Error::Failed);
        }
        let mut parts = Self::default();
        for _ in 0..n {
            let head = SavedUnitId::new(file.read_u32()?);
            let tail = SavedUnitId::new(file.read_u32()?);
            if parts.0.last_key_value().is_some_and(|(&last, _)| last >= head) {
                return Err(ee_base::fs::Error::Failed);
            }
            parts.0.insert(head, tail);
        }
        Ok(parts)
    }
}

//! Growth links are independent of transport cargo. Reparenting replaces
//! mHolder but leaves a charged slot in the previous parent's mHeldUnits.
//! Repeated slots also count separately. Preserve the stored order because
//! growth can change between insertions.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, SavedUnitId, UnitArchive, UnitsById, World};
use ee_base::fs::Error::Failed;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Held(BTreeMap<SavedUnitId, Links>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Links {
    parent: Option<SavedUnitId>,
    children: Vec<SavedUnitId>,
}

impl Held {
    pub(super) fn capture(
        &mut self,
        world: &World,
        ids: &UnitsById,
        owner: SavedUnitId,
        cx: &crate::world::unit_fields::EeUnitsComplexUnitFields,
    ) -> Result<(), &'static str> {
        if cx.mHolder.is_none() && cx.mHeldUnits.is_empty() {
            return Ok(());
        }
        let saved = |key| {
            let handle = world.units().handle_of(key).ok_or("stale growth link")?;
            ids.saved(world, handle).map_err(|_| "unregistered growth link")
        };
        let parent = cx.mHolder.map(saved).transpose()?;
        let children =
            cx.mHeldUnits.iter().map(|slot| saved(slot.ok_or("empty held slot")?)).collect::<Result<_, _>>()?;
        self.0.insert(owner, Links { parent, children });
        Ok(())
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.values().flat_map(|links| links.parent.into_iter().chain(links.children.iter().copied()))
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        if self.present() && archive.player.is_some() {
            return Err("growth links require a full unit archive");
        }
        let member = |key: &SavedUnitId| archive.rows.get(key).is_some_and(|row| row.idle.is_some() && !row.is_ghost());
        // Only current parent edges describe ancestry. Old lists can point
        // to a child now held by someone else, or to a grown animal.
        let mut visited = BTreeMap::new();
        for (&owner, links) in &self.0 {
            if !member(&owner)
                || links.children.iter().any(|child| *child == owner || !member(child))
                || links.parent.as_ref().is_some_and(|parent| !member(parent))
            {
                return Err("invalid growth link");
            }
            let mut cursor = Some(owner);
            while let Some(key) = cursor {
                if let Some(&start) = visited.get(&key) {
                    if start == owner {
                        return Err("cyclic growth parent");
                    }
                    break;
                }
                visited.insert(key, owner);
                cursor = self.0.get(&key).and_then(|link| link.parent);
            }
        }
        Ok(())
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        let resolve = |id| ids.resolve(id).expect("installed growth unit");
        let units = world.units_mut();
        // Row::apply clears the links but not their charges. Both rosters
        // were checked before publication, and every endpoint retains its
        // base reference even after all old growth charges are removed.
        if prior != Some(self) {
            if let Some(old) = prior {
                for id in old.targets() {
                    units.release_holder(resolve(id)).unwrap();
                }
            }
            for id in self.targets() {
                units.add_holder(resolve(id)).unwrap();
            }
        }
        for (&owner, links) in &self.0 {
            let cx = &mut units.get_mut(resolve(owner)).unwrap().complex;
            cx.mHolder = links.parent.map(resolve);
            cx.mHeldUnits = links.children.iter().map(|&id| Some(resolve(id))).collect();
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u32(u32::try_from(self.0.len()).map_err(|_| Failed)?)?;
        for (&id, links) in &self.0 {
            file.write_u32(id.raw())?;
            file.write_u32(links.parent.map_or(u32::MAX, SavedUnitId::raw))?;
            file.write_u32(u32::try_from(links.children.len()).map_err(|_| Failed)?)?;
            for &child in &links.children {
                file.write_u32(child.raw())?;
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let count = file.read_u32()? as usize;
        if count == 0 || count > rows {
            return Err(Failed);
        }
        let mut held = Self::default();
        for _ in 0..count {
            let id = SavedUnitId::new(file.read_u32()?);
            let raw = file.read_u32()?;
            let parent = (raw != u32::MAX).then_some(SavedUnitId::new(raw));
            let n = file.read_u32()? as usize;
            let remaining = file.contents().len().saturating_sub(file.position() as usize);
            if (parent.is_none() && n == 0)
                || n > remaining / 4
                || held.0.last_key_value().is_some_and(|(&last, _)| last >= id)
            {
                return Err(Failed);
            }
            let mut children = Vec::with_capacity(n);
            for _ in 0..n {
                children.push(SavedUnitId::new(file.read_u32()?));
            }
            held.0.insert(id, Links { parent, children });
        }
        Ok(held)
    }
}

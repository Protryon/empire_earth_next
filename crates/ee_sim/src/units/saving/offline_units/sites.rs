//! The player retains unfinished walls separately from the citizens
//! assigned to build them. Site order breaks ties in the nearest-site search.
use super::{FsFile, FsWrite, MemoryBuffer, PlayerId, SavedUnitId, UnitArchive, UnitsById, World};
use ee_base::fs::Error::Failed;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sites(Vec<SavedUnitId>);

impl Sites {
    pub(super) fn capture(world: &World, ids: &UnitsById, player: Option<PlayerId>) -> Result<Self, &'static str> {
        let mut sites = Vec::new();
        for (owner, seat) in world.players().filter(|(id, _)| player.is_none_or(|seat| *id == seat)) {
            let Some(lists) = seat.lists.as_deref() else { continue };
            if !lists.site_ids.is_empty() {
                return Err("pending construction site repairs");
            }
            for &unit in &lists.sites {
                let id = ids.saved(world, unit).map_err(|_| "unknown construction site")?;
                if id.player() != Some(owner) {
                    return Err("wrong construction site owner");
                }
                sites.push(id);
            }
        }
        Ok(Self(sites))
    }

    pub(super) fn present(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.iter().copied()
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> Result<(), &'static str> {
        let mut seen = BTreeSet::new();
        let mut previous = None;
        for id in self.targets() {
            let row = archive.rows.get(&id).ok_or("missing construction site")?;
            let owner = row.binding.owner;
            if row.is_ghost()
                || row.binding.class.is_none()
                || row.idle.as_ref().is_none_or(|cx| cx.built)
                || id.player() != Some(owner)
                || previous.is_some_and(|prior| prior > owner)
                || !seen.insert(id)
            {
                return Err("invalid construction site");
            }
            previous = Some(owner);
        }
        Ok(())
    }

    pub(super) fn check_content(&self, world: &World, archive: &UnitArchive) -> Result<(), &'static str> {
        for id in self.targets() {
            let class = archive.rows[&id].binding.class.as_ref().ok_or("classless construction site")?;
            if world.class(class.id).is_none_or(|data| !data.fields.is_wall) {
                return Err("construction site requires a wall");
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, prior: &Self) -> bool {
        !prior.present() || self == prior
    }

    pub(super) fn restore(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        if prior.is_some_and(Self::present) {
            return;
        }
        for id in self.targets() {
            let key = ids.resolve(id).expect("installed site");
            let handle = world.units().key_of(key).expect("live site");
            world.player_mut(id.player().unwrap()).unwrap().lists.get_or_insert_with(Default::default);
            crate::units::player_lists::register_site(world, handle);
        }
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        file.write_u32(u32::try_from(self.0.len()).map_err(|_| Failed)?)?;
        for site in self.targets() {
            file.write_u32(site.raw())?;
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, rows: usize) -> ee_base::fs::Result<Self> {
        let count = file.read_u32()? as usize;
        if count == 0 || count > rows {
            return Err(Failed);
        }
        let mut sites = Vec::with_capacity(count);
        for _ in 0..count {
            sites.push(SavedUnitId::new(file.read_u32()?));
        }
        Ok(Self(sites))
    }
}

//! The gatherer retains the active and last resource separately from
//! queued goals. Only the active link reserves gathering capacity.
use super::{Row, UnitArchive};
use crate::{ids::SavedUnitId, world::unit::UnitsById, World};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::BTreeMap;

const CURRENT: u8 = 8;
const LAST: u8 = 16;
pub(super) const FLAGS: u8 = CURRENT | LAST;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) struct Resources {
    pub current: Option<SavedUnitId>,
    pub last: Option<SavedUnitId>,
}

impl Resources {
    pub fn flags(self) -> u8 {
        (u8::from(self.current.is_some()) * CURRENT) | (u8::from(self.last.is_some()) * LAST)
    }
    pub fn accepts(self, previous: Self) -> bool {
        (previous.current.is_none() || previous.current == self.current)
            && (previous.last.is_none() || previous.last == self.last)
    }
    pub fn validate(self, archive: &UnitArchive, id: SavedUnitId) -> Result<(), &'static str> {
        for target in [self.current, self.last].into_iter().flatten() {
            if archive.player.is_some()
                || archive.rows[&id].idle.is_none()
                || target == id
                || !archive.rows.contains_key(&target)
            {
                return Err("unsupported worker resource link");
            }
        }
        Ok(())
    }
    pub fn write(self, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        for target in [self.current, self.last].into_iter().flatten() {
            file.write_u32(target.raw())?;
        }
        Ok(())
    }
    pub fn read(flags: u8, file: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        Ok(Self {
            current: if flags & CURRENT != 0 { Some(SavedUnitId::new(file.read_u32()?)) } else { None },
            last: if flags & LAST != 0 { Some(SavedUnitId::new(file.read_u32()?)) } else { None },
        })
    }
}

pub(super) fn verify(
    world: &World,
    rows: &BTreeMap<SavedUnitId, Row>,
    extra: &mut BTreeMap<SavedUnitId, (u32, u32)>,
    full: bool,
) -> Result<(), &'static str> {
    let mut users = BTreeMap::new();
    for row in rows.values() {
        let links = row.resources;
        for target in [links.current, links.last].into_iter().flatten() {
            let (count, _) = extra.get_mut(&target).ok_or("missing worker resource reference")?;
            *count = count.checked_sub(1).ok_or("missing worker resource reference")?;
        }
        if let Some(active) = links.current {
            *users.entry(active.raw()).or_insert(0u32) += 1;
        }
    }
    if full && !world.units().active_resource_users().eq(users) {
        return Err("unaccounted gathering capacity");
    }
    Ok(())
}

impl UnitArchive {
    pub(super) fn restore_resources(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        for (&id, row) in &self.rows {
            let links = row.resources;
            if links == Resources::default() {
                continue;
            }
            let previous = prior.map(|a| a.rows[&id].resources).unwrap_or_default();
            let worker = ids.resolve(id).expect("installed worker");
            if let Some(saved) = links.current {
                let resource = ids.resolve(saved).expect("installed resource");
                if previous.current.is_some() {
                    // Row::apply zeroed the link. Its holder and claim are still live.
                    world.units_mut().get_mut(worker).unwrap().complex.mGatheredResource = Some(resource);
                } else {
                    let target = world.units().handle_of(resource).unwrap();
                    crate::units::step::UnitStep::retained(world, worker)
                        .acquire_resource(crate::ids::UnitHandle::from_u64(target));
                }
            }
            if let Some(saved) = links.last {
                let resource = ids.resolve(saved).expect("installed last resource");
                if previous.last.is_none() {
                    world.units_mut().add_holder(resource).expect("retained last resource");
                }
                world.units_mut().get_mut(worker).unwrap().complex.mLastResource = Some(resource);
            }
        }
    }
}

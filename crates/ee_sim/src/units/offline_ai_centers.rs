//! Each CP resource center owns one reference per listed resource and
//! another for its main building, even when it is also a listed resource.
//! Placement code resolves these numbers through the live unit index.
use super::{put_bytes, Reader};
use crate::{
    cp::lists::{CpCenter, EE_CP_LISTS_NONE},
    ids::{SavedUnitId, UnitId},
    units::{ffi::UnitLookup, kinds::EE_OBJECT_COMPLEX_UNIT},
    world::unit::UnitsById,
    World,
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Centers(Vec<CpCenter>);

impl Centers {
    pub(super) fn capture(cp: &crate::world::player::ComputerPlayer) -> Self {
        Self(cp.fields.mLists.iter().flat_map(|l| l.centers.iter().map(|c| (**c).clone())).collect())
    }

    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn holders(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.0.iter().flat_map(|c| {
            c.units.iter().copied().chain((c.main != EE_CP_LISTS_NONE).then_some(c.main)).map(SavedUnitId::new)
        })
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<(), &'static str> {
        out.extend(u32::try_from(self.0.len()).map_err(|_| "too many AI centers")?.to_le_bytes());
        for c in &self.0 {
            out.extend(c.main.to_le_bytes());
            out.push(c.active.into());
            put_bytes(out, &c.units.iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>())?;
        }
        Ok(())
    }

    pub(super) fn read(input: &mut Reader<'_>) -> Result<Self, &'static str> {
        let mut centers = Vec::new();
        for _ in 0..u32::from_le_bytes(input.read()?) {
            let main = u32::from_le_bytes(input.read()?);
            let active = match input.read()? {
                [0] => false,
                [1] => true,
                _ => return Err("invalid AI center flag"),
            };
            let mut members = Reader(input.bytes()?);
            let mut units = Vec::new();
            while !members.0.is_empty() {
                let id = u32::from_le_bytes(members.read()?);
                if id == EE_CP_LISTS_NONE {
                    return Err("missing AI center resource");
                }
                units.push(id);
            }
            centers.push(CpCenter { units, main, active });
        }
        Ok(Self(centers))
    }

    // Resolve the entire roster before taking any references. Native input
    // has already been deduplicated during staging. Preserve the exact live
    // lists, including repeated holds across seats and centers.
    pub(super) fn plan<'a>(
        world: &World,
        lists: impl Iterator<Item = &'a Self>,
    ) -> Result<BTreeMap<UnitId, u32>, &'static str> {
        let mut counts = BTreeMap::new();
        let mut ids = None;
        for center in lists.flat_map(|c| &c.0) {
            for &id in center.units.iter().chain((center.main != EE_CP_LISTS_NONE).then_some(&center.main)) {
                let saved = SavedUnitId::new(id);
                let key = ids
                    .get_or_insert_with(|| UnitsById::read(world))
                    .resolve(saved)
                    .map_err(|_| "missing AI center unit")?;
                let unit = world.units().get(key).ok_or("stale AI center unit")?;
                if !unit.rts.mIsValid
                    || UnitLookup::Live.resolve_in(world, id) as u64 != unit.as_handle()
                    || world.units().id_by_saved(saved) != Some(key)
                    || (id == center.main
                        && (!unit.is_complex_alloc() || unit.rts.mObjectKind.mValue != EE_OBJECT_COMPLEX_UNIT))
                {
                    return Err("invalid AI center unit");
                }
                let count = counts.entry(key).or_insert(0u32);
                *count = count.checked_add(1).ok_or("too many AI center references")?;
            }
        }
        Ok(counts)
    }

    pub(super) fn install(self, lists: &mut crate::cp::lists::EeCpLists) {
        lists.centers.extend(self.0.into_iter().map(Box::new));
    }
}

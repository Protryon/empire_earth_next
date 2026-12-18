//! Standalone area state between ticks. A cast can release its generated
//! reference before the manager's next pass. The ordinary save format's
//! owner-list indices cannot identify that effect, so this section assigns
//! slots in first-use order, including effects held solely by the manager.

use super::{ae, AreaEffectHandle, AreaMedia, AreaOwnerHandle};
use crate::ids::SavedUnitId;
use crate::tech::area_effect_save::EeAreaEffectSavedOwn;
use crate::world::{
    game_hooks::WorldStore,
    unit::{SavedUnitError, UnitsById},
};
use crate::World;
use ee_base::fs::{field_io::FileFieldIo, FsFile, FsWrite, MemoryBuffer};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
struct Effect {
    owner: SavedUnitId,
    template: u32,
    template_id: i32,
    kind: i32,
    player: i32,
    max: i32,
    state: EeAreaEffectSavedOwn,
}

#[derive(Clone, Debug, PartialEq)]
struct Links {
    generated: Vec<u32>,
    affecting: Vec<u32>,
}

/// The unit archive supplies gameplay flags and statistics. This checkpoint
/// owns the generated, affecting and active references plus the area timer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaCheckpoint {
    elapsed_ms: f32,
    effects: Vec<Effect>,
    units: BTreeMap<SavedUnitId, Links>,
    active: Vec<u32>,
}

/// Template loads in restored effect order. Deliver after releasing the world
/// so media observers can inspect the complete holder graph.
#[derive(Debug)]
#[must_use = "deliver restored template loads before the first area tick"]
pub struct AreaLoads {
    records: Arc<super::AreaRecords>,
    media: Vec<AreaMedia>,
}

impl AreaLoads {
    pub fn deliver(self, store: &WorldStore, sim_world: &mut crate::World) {
        assert!(Arc::ptr_eq(&self.records, &store.shared().areas), "area loads belong to another session");
        for asset in self.media {
            asset.apply(store, &self.records, sim_world);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaCheckpointError {
    Unit(SavedUnitError),
    InvalidReference,
    InvalidTemplate,
    InvalidBytes,
    HolderOverflow,
    DestinationOccupied,
    PendingRepair,
}

use AreaCheckpointError as Error;

impl From<SavedUnitError> for Error {
    fn from(value: SavedUnitError) -> Self {
        Self::Unit(value)
    }
}
impl From<ee_base::fs::Error> for Error {
    fn from(_: ee_base::fs::Error) -> Self {
        Self::InvalidBytes
    }
}

impl AreaCheckpoint {
    #[cfg(not(test))]
    pub(crate) fn elapsed_ms(&self) -> f32 {
        self.elapsed_ms
    }

    /// Each distinct generated effect retains its source once, regardless of
    /// how many generated, affecting and manager lists refer to it.
    #[cfg(not(test))]
    pub(crate) fn held_sources(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.effects.iter().map(|effect| effect.owner)
    }

    pub fn capture(world: &World) -> Result<Self, Error> {
        if !world.fixups.is_empty() {
            return Err(Error::PendingRepair);
        }
        let records = &world.area_effects;
        let ids = UnitsById::read(world);
        let mut units = BTreeMap::new();
        for (_, unit) in world.units().iter() {
            let c = &unit.complex;
            if !c.mAreaEffects.is_empty() || !c.mAffectingAreaEffects.is_empty() {
                units.insert(ids.saved(world, unit.as_handle())?, c);
            }
        }
        let mut checkpoint = Self { elapsed_ms: world.saved_physics().mAreaEffectsClock, ..Self::default() };
        let mut slots = BTreeMap::new();
        let mut collect = |items: &[AreaEffectHandle]| -> Result<Vec<u32>, Error> {
            items
                .iter()
                .map(|&handle| {
                    if let Some(&slot) = slots.get(&handle) {
                        return Ok(slot);
                    }
                    let record = records.effects.objects.get(&handle.raw()).ok_or(Error::InvalidReference)?;
                    let f = record.fields;
                    let template = record.template.as_ref().map(|t| t.read(Arc::clone));
                    let owner = ids.saved(world, f.mUnit.ok_or(Error::InvalidReference)?.raw_u64())?;
                    let template = template.ok_or(Error::InvalidTemplate)?;
                    let index = world
                        .area_templates
                        .iter()
                        .position(|slot| slot.as_ref().is_some_and(|t| Arc::ptr_eq(t, &template)))
                        .ok_or(Error::InvalidTemplate)?;
                    let template_id = template.fields.mID;
                    let slot = length(checkpoint.effects.len())?;
                    slots.insert(handle, slot);
                    checkpoint.effects.push(Effect {
                        owner,
                        template: length(index)?,
                        template_id,
                        kind: f.mKind,
                        player: f.mPlayer,
                        max: f.mMax,
                        state: EeAreaEffectSavedOwn::capture(&f),
                    });
                    Ok(slot)
                })
                .collect()
        };
        for (id, c) in units {
            checkpoint.units.insert(
                id,
                Links {
                    generated: collect(c.mAreaEffects.items())?,
                    affecting: collect(c.mAffectingAreaEffects.items())?,
                },
            );
        }
        checkpoint.active = collect(world.active_area_effects.items())?;
        if slots.len() != records.effects.objects.len() {
            return Err(Error::InvalidReference);
        }
        let refs = checkpoint.references()?;
        for (handle, slot) in slots {
            if records.effects.read(handle.raw(), |r| r.count.mReferenceCount) != refs[slot as usize] {
                return Err(Error::InvalidReference);
            }
        }
        Ok(checkpoint)
    }

    fn references(&self) -> Result<Vec<u32>, Error> {
        if !self.elapsed_ms.is_finite() || self.elapsed_ms < 0. {
            return Err(Error::InvalidBytes);
        }
        for e in &self.effects {
            if !ae::known_kind(e.kind)
                || e.state.mIsMorale != (e.kind == ae::EE_AREA_EFFECT_MORALE_FROM_BUILDINGS)
                || !e.state.mX.is_finite()
                || !e.state.mY.is_finite()
                || e.owner.raw() == u32::MAX
            {
                return Err(Error::InvalidReference);
            }
        }
        let mut refs = vec![0u32; self.effects.len()];
        let mut count = |items: &[u32], owner: Option<SavedUnitId>| -> Result<(), Error> {
            for &slot in items {
                let index = slot as usize;
                let n = refs.get_mut(index).ok_or(Error::InvalidReference)?;
                if owner.is_some_and(|id| id != self.effects[index].owner) {
                    return Err(Error::InvalidReference);
                }
                *n = n.checked_add(1).ok_or(Error::HolderOverflow)?;
            }
            Ok(())
        };
        for (&id, links) in &self.units {
            if id.raw() == u32::MAX || (links.generated.is_empty() && links.affecting.is_empty()) {
                return Err(Error::InvalidReference);
            }
            count(&links.generated, Some(id))?;
            count(&links.affecting, None)?;
        }
        count(&self.active, None)?;
        if refs.contains(&0) {
            return Err(Error::InvalidReference);
        }
        Ok(refs)
    }

    /// Use after restoring the unit arena and matching template catalog.
    /// Validate every destination before installing the first holder. Deliver
    /// media loads after releasing the borrow so later retirement is balanced.
    pub fn restore(&self, world: &mut World) -> Result<AreaLoads, Error> {
        let refs = self.references()?;
        if !world.fixups.is_empty() {
            return Err(Error::PendingRepair);
        }
        let records = world.shared.areas.clone();
        let occupied = !world.area_effects.effects.objects.is_empty();
        if occupied
            || !world.active_area_effects.is_empty()
            || world
                .units()
                .iter()
                .any(|(_, u)| !u.complex.mAreaEffects.is_empty() || !u.complex.mAffectingAreaEffects.is_empty())
        {
            return Err(Error::DestinationOccupied);
        }
        let ids = UnitsById::read(world);
        let resolve = |id| {
            let key = ids.resolve(id)?;
            if !world.units().get(key).is_some_and(|u| u.is_complex_alloc()) {
                return Err(Error::InvalidReference);
            }
            Ok(key)
        };
        let mut lists = Vec::new();
        for (&id, links) in &self.units {
            lists.push((resolve(id)?, links));
        }
        let mut counts = BTreeMap::new();
        let mut template_counts = BTreeMap::new();
        let mut owners = Vec::new();
        for e in &self.effects {
            let key = resolve(e.owner)?;
            let count = counts.entry(key).or_insert_with(|| world.units().holders(key).unwrap());
            *count = count.checked_add(1).ok_or(Error::HolderOverflow)?;
            owners.push(key);
            let template = world.area_template(e.template).ok_or(Error::InvalidTemplate)?;
            let fields = template.fields;
            let start = u32::try_from(Arc::strong_count(template)).map_err(|_| Error::HolderOverflow)?;
            if fields.mKind != e.kind || fields.mID != e.template_id || start == 0 {
                return Err(Error::InvalidTemplate);
            }
            let count = template_counts.entry(Arc::as_ptr(template)).or_insert(start);
            *count = count.checked_add(1).ok_or(Error::HolderOverflow)?;
        }
        let mut media = Vec::new();
        let mut handles = Vec::new();
        for ((e, owner), count) in self.effects.iter().zip(owners).zip(refs) {
            let template = world.area_template(e.template).cloned();
            let handle = world
                .area_effects
                .construct(template, || 0, |asset| media.push(asset))
                .expect("validated area template");
            world.units_mut().add_holder(owner).expect("validated owner");
            let unit = AreaOwnerHandle::from_u64(world.units().handle_of(owner).unwrap());
            world.area_effects.effects.update(handle.raw(), |r| {
                r.count.mReferenceCount = count;
                let f = &mut r.fields;
                f.mUnit = unit;
                f.mPlayer = e.player;
                f.mMax = e.max;
                f.mLocation.x = e.state.mX;
                f.mLocation.y = e.state.mY;
                f.mDirty = e.state.mDirty;
                f.mCount = e.state.mCount;
            });
            handles.push(handle);
        }
        let bind = |indices: &[u32]| indices.iter().map(|&i| handles[i as usize]).collect();
        for (key, links) in lists {
            let c = &mut world.units_mut().get_mut(key).unwrap().complex;
            c.mAreaEffects.items = bind(&links.generated);
            c.mAffectingAreaEffects.items = bind(&links.affecting);
        }
        world.restore_area_pass(bind(&self.active), self.elapsed_ms);
        Ok(AreaLoads { records, media })
    }
}

// AREA version 1 uses the game's location/morale fields for each distinct
// effect. Following lists index those records, never allocation addresses.
const MAGIC: u32 = u32::from_le_bytes(*b"ARE1");

fn length(n: usize) -> Result<u32, Error> {
    u32::try_from(n).map_err(|_| Error::HolderOverflow)
}

fn write_list(file: &mut MemoryBuffer, list: &[u32]) -> Result<(), Error> {
    file.write_u32(length(list.len())?)?;
    for &index in list {
        file.write_u32(index)?;
    }
    Ok(())
}

fn read_list(file: &mut MemoryBuffer) -> Result<Vec<u32>, Error> {
    let mut list = Vec::new();
    for _ in 0..file.read_u32()? {
        list.push(file.read_u32()?);
    }
    Ok(list)
}

impl AreaCheckpoint {
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut file = FileFieldIo(MemoryBuffer::new(256, true, 1));
        file.0.write_u32(MAGIC)?;
        file.0.write_f32(self.elapsed_ms)?;
        file.0.write_u32(length(self.effects.len())?)?;
        for e in &self.effects {
            file.0.write_u32(e.owner.raw())?;
            file.0.write_u32(e.template)?;
            file.0.write_i32(e.template_id)?;
            file.0.write_i32(e.kind)?;
            file.0.write_i32(e.player)?;
            file.0.write_i32(e.max)?;
            e.state.write(&mut file);
        }
        file.0.write_u32(length(self.units.len())?)?;
        for (&id, links) in &self.units {
            file.0.write_u32(id.raw())?;
            write_list(&mut file.0, &links.generated)?;
            write_list(&mut file.0, &links.affecting)?;
        }
        write_list(&mut file.0, &self.active)?;
        Ok(file.0.contents().to_vec())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let mut file = FileFieldIo(MemoryBuffer::over(bytes.into(), 256, true));
        if file.0.read_u32()? != MAGIC {
            return Err(Error::InvalidBytes);
        }
        let mut result = Self { elapsed_ms: file.0.read_f32()?, ..Self::default() };
        for _ in 0..file.0.read_u32()? {
            let mut effect = Effect {
                owner: SavedUnitId::new(file.0.read_u32()?),
                template: file.0.read_u32()?,
                template_id: file.0.read_i32()?,
                kind: file.0.read_i32()?,
                player: file.0.read_i32()?,
                max: file.0.read_i32()?,
                state: Default::default(),
            };
            if effect.state.read(&mut file) != 0 {
                return Err(Error::InvalidBytes);
            }
            result.effects.push(effect);
        }
        for _ in 0..file.0.read_u32()? {
            let id = SavedUnitId::new(file.0.read_u32()?);
            let links = Links { generated: read_list(&mut file.0)?, affecting: read_list(&mut file.0)? };
            if result.units.insert(id, links).is_some() {
                return Err(Error::InvalidReference);
            }
        }
        result.active = read_list(&mut file.0)?;
        if file.0.position() as usize != bytes.len() {
            return Err(Error::InvalidBytes);
        }
        result.references()?;
        Ok(result)
    }
}

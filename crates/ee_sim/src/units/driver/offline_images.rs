//! Only occupied physical tile lists are written. Number each distinct
//! image on first encounter, independent of its arena slot or generation.
//! Replaying the recorded lists preserves sparse footprints and ordering.
use super::{Reader, Result, UnitArchive, World};
use crate::{
    ids::{DoppelgangerId, GraphicObjectHandle, SavedUnitId},
    units::{
        dop_file::{read_image, write_tail, NativeImage},
        obj_fields::{DoppelgangerObj, EeUnitsComplexDopFields, EeUnitsDopFields, ImageLink},
    },
    world::unit::UnitsById,
};
use ee_base::fs::field_io::BufferIo;
use std::collections::{BTreeMap, BTreeSet};

fn source(world: &World, image: &DoppelgangerObj) -> Result<SavedUnitId> {
    let unit = world.units().get_by_handle(image.base.unit.live()).ok_or("missing terrain image source")?;
    Ok(SavedUnitId::new(unit.rts.unit_id))
}

pub(super) fn holders(world: &World) -> Result<Vec<SavedUnitId>> {
    world.images().map(|image| source(world, image)).collect()
}

fn validate(anchor: u32, fields: Option<&EeUnitsComplexDopFields>, limit: u32) -> Result<()> {
    if anchor != u32::MAX && anchor >= limit {
        return Err("invalid terrain image anchor");
    }
    if fields.is_some_and(|f| !f.scale.is_finite() || !f.transformation.m.as_flattened().iter().all(|v| v.is_finite()))
    {
        return Err("nonfinite terrain image scale or transform");
    }
    if fields.is_some_and(|f| f.parts.lists().into_iter().flatten().any(|v| !v.is_finite())) {
        return Err("nonfinite terrain image part angle");
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Writer {
    keys: BTreeMap<DoppelgangerId, u32>,
    bytes: Vec<u8>,
    // Identify the observed graphic by database slot and media ID. The source
    // unit may have upgraded since this observation.
    graphics: BTreeMap<GraphicObjectHandle, (u32, i32)>,
}

impl Writer {
    pub(super) fn has_graphics(&self) -> bool {
        !self.graphics.is_empty()
    }

    fn graphic(&mut self, world: &World, handle: GraphicObjectHandle) -> Result<(u32, i32)> {
        if let Some(&key) = self.graphics.get(&handle) {
            return Ok(key);
        }
        let slot = world
            .data()
            .media
            .iter()
            .position(|&h| h == handle.raw())
            .and_then(|i| u32::try_from(i).ok())
            .ok_or("unlisted terrain image graphic")?;
        let media = world.graphics().fields(handle).ok_or("missing terrain image graphic")?.media_index;
        if media == 0 {
            return Err("invalid terrain image graphic");
        }
        self.graphics.insert(handle, (slot, media));
        Ok((slot, media))
    }

    pub(super) fn tile(
        &mut self,
        world: &World,
        units: Option<&UnitArchive>,
        index: u32,
        ids: &[DoppelgangerId],
    ) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let units = units.ok_or("terrain images require a full unit archive")?;
        let limit = world.map().unwrap().fields.next_tile;
        if index >= limit {
            return Err("unused tile has images");
        }
        self.bytes.extend(index.to_le_bytes());
        self.bytes.extend(u32::try_from(ids.len()).map_err(|_| "too many tile images")?.to_le_bytes());
        let mut seen = BTreeSet::new();
        for &id in ids {
            if !seen.insert(id) {
                return Err("duplicate terrain image on tile");
            }
            let next = u32::try_from(self.keys.len()).map_err(|_| "too many terrain images")?;
            let key = *self.keys.entry(id).or_insert(next);
            self.bytes.extend(key.to_le_bytes());
            if key != next {
                continue;
            }
            let image = world.doppelganger(id).ok_or("stale terrain image")?;
            if image.base.tile == Some(u32::MAX) {
                return Err("invalid terrain image anchor");
            }
            let anchor = image.base.tile.unwrap_or(u32::MAX);
            let unit = source(world, image)?;
            if !units.includes_image_source(unit) {
                return Err("missing terrain image unit");
            }
            let (viewer, _) = world
                .players()
                .find(|(_, p)| image.base.player.live() == Some(p.handle()))
                .ok_or("missing terrain image viewer")?;
            validate(anchor, image.complex_fields(), limit)?;
            self.bytes.extend(anchor.to_le_bytes());
            // Keep the native image prefix and tail, including the media ID.
            self.bytes.push(u8::from(image.base.is_complex));
            self.bytes.extend(unit.raw().to_le_bytes());
            self.bytes.extend(u32::from(viewer.raw()).to_le_bytes());
            if let Some(fields) = image.complex_fields() {
                let (slot, media) = match fields.model.live() {
                    Some(model) => self.graphic(world, model)?,
                    None => (0, 0),
                };
                let mut output = BufferIo::writer();
                ee_data::value_codecs::transform_write(&fields.transformation, &mut output)
                    .and_then(|_| write_tail(&mut output, fields, media))
                    .map_err(|_| "could not save terrain image")?;
                self.bytes.extend(output.bytes);
                if media != 0 {
                    self.bytes.extend(slot.to_le_bytes());
                }
            }
        }
        Ok(())
    }

    pub(super) fn finish(self, world: &World, out: &mut Vec<u8>) -> Result<()> {
        if self.keys.len() != world.images().count() {
            return Err("unlinked terrain image");
        }
        super::super::sections::put_bytes(out, &self.bytes)
    }
}

#[derive(Default)]
pub(super) struct Images {
    records: Vec<NativeImage>,
    // Index in records -> destination media slot.
    graphics: BTreeMap<usize, u32>,
    tiles: Vec<(u32, Vec<u32>)>,
}

impl Images {
    pub(super) fn read(input: &mut Reader<'_>, limit: u32, units: &UnitArchive, graphics: bool) -> Result<Self> {
        let mut images = Self::default();
        while !input.0.is_empty() {
            let tile = u32::from_le_bytes(input.read()?);
            let count = u32::from_le_bytes(input.read()?) as usize;
            if tile >= limit
                || images.tiles.last().is_some_and(|(last, _)| tile <= *last)
                || count == 0
                || count > input.0.len() / 4
            {
                return Err("invalid terrain image list");
            }
            let mut keys = Vec::new();
            let mut seen = BTreeSet::new();
            for _ in 0..count {
                let key = u32::from_le_bytes(input.read()?);
                if !seen.insert(key) || key as usize > images.records.len() {
                    return Err("invalid terrain image alias");
                }
                if key as usize == images.records.len() {
                    let anchor = u32::from_le_bytes(input.read()?);
                    let row = read_image(&mut input.0, anchor, crate::save_versions::SaveVersion::CURRENT)?;
                    if !units.includes_image_source(row.unit) {
                        return Err("invalid terrain image source");
                    }
                    if row.appearance.as_ref().is_some_and(|(model, _)| *model != 0) {
                        if !graphics {
                            return Err("unexpected terrain image graphic");
                        }
                        images.graphics.insert(images.records.len(), u32::from_le_bytes(input.read()?));
                    }
                    validate(anchor, row.appearance.as_ref().map(|(_, f)| f), limit)?;
                    images.records.push(row);
                }
                keys.push(key);
            }
            images.tiles.push((tile, keys));
        }
        if images.records.is_empty() {
            return Err("empty terrain image section");
        }
        if graphics && images.graphics.is_empty() {
            return Err("missing terrain image graphics");
        }
        Ok(images)
    }

    // Resolve before installing the map. The media ID alone need not
    // equal the slot, and a handle only makes sense in the owning world.
    pub(super) fn bind_graphics(&mut self, world: &World) -> Result<()> {
        for (&index, &slot) in &self.graphics {
            let (media, fields) = self.records[index].appearance.as_mut().ok_or("missing terrain image appearance")?;
            let handle = GraphicObjectHandle::from_media_index(world.data(), slot);
            if world.graphics().fields(handle).map(|r| r.media_index as u32) != Some(*media) {
                return Err("terrain image graphic mismatch");
            }
            fields.model = ImageLink::to(handle);
        }
        Ok(())
    }

    pub(super) fn sources(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.records.iter().map(|image| image.unit)
    }

    pub(super) fn viewers(&self) -> impl Iterator<Item = crate::ids::PlayerId> + '_ {
        self.records.iter().map(|image| image.viewer)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub(super) fn install(self, world: &mut World) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        let ids = UnitsById::read(world);
        let mut counts = BTreeMap::new();
        let mut prepared = Vec::new();
        for row in self.records {
            let key = ids.resolve(row.unit).map_err(|_| "missing or ambiguous terrain image source")?;
            let unit = world.units().get(key).ok_or("missing terrain image source")?;
            let viewer = world.player(row.viewer).ok_or("missing terrain image viewer")?;
            let count = counts.entry(key).or_insert(unit.reference_count);
            *count = count.checked_add(1).ok_or("too many terrain image holders")?;
            let base = EeUnitsDopFields {
                tile: (row.tile != u32::MAX).then_some(row.tile),
                unit: ImageLink::to(unit.key()),
                player: ImageLink::Live(viewer.handle()),
                is_complex: row.appearance.is_some(),
            };
            let complex = row.appearance.map(|(_, fields)| fields).unwrap_or_default();
            prepared.push((key, DoppelgangerObj { base, complex }));
        }
        let mut handles = Vec::new();
        for (source, image) in prepared {
            world.units_mut().add_holder(source).expect("validated image source");
            handles.push(world.register_doppelganger(image));
        }
        let map = world.map_mut().expect("installed image terrain");
        for (index, keys) in self.tiles {
            for key in keys {
                map.link_restored_image(index, handles[key as usize]);
            }
        }
        Ok(())
    }
}

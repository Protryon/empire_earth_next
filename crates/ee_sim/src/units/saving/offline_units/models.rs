//! Of a unit's model only the first database row and slot naming the root cross the wire, never a catalog's id.
//! The digest checks the destination's decoded geometry once per used root.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, Row, SavedUnitId, World};
use crate::ids::GraphicObjectHandle;
use crate::{
    app::capture_record::Fnv,
    geom::catalog::{ModelCatalog, ModelId},
    world::{unit::UnitPhysicalModel, Unit},
};
use crate::{ids::StatsHandle, units::cu_life::GraphicComponents};
use ee_base::{fs, math::types::Ge3DPoint};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Key {
    index: u32,
    slot: u8, // main = 0, animation = index + 1
    digest: u64,
}

#[derive(Default)]
pub(super) struct Catalog {
    slots: Option<BTreeMap<ModelId, Key>>,
    verified: BTreeMap<ModelId, Key>,
}

impl Catalog {
    fn index(world: &World) -> BTreeMap<ModelId, Key> {
        let mut slots = BTreeMap::new();
        for index in 0..world.data().media.len() {
            let graphic = GraphicObjectHandle::from_media_index(world.data(), index as u32);
            let Some(row) = world.graphics().lookup(graphic) else { continue };
            let Some(models) = row.models() else { continue };
            let data = &row.definition;
            for (slot, model) in std::iter::once(models.shared).chain(models.models).enumerate() {
                let Some(model) = model else { continue };
                slots.entry(model).or_insert_with(|| {
                    let mut hash = Fnv::default();
                    hash.i32(data.fields.media_index);
                    name(&mut hash, &data.names[0]);
                    if slot != 0 {
                        name(&mut hash, &data.names[3 + 2 * (slot - 1)]);
                    }
                    Key { index: index as u32, slot: slot as u8, digest: hash.0 }
                });
            }
        }
        slots
    }

    fn identity(&mut self, world: &World, model: ModelId) -> Result<Key, &'static str> {
        if let Some(&key) = self.verified.get(&model) {
            return Ok(key);
        }
        let slots = self.slots.get_or_insert_with(|| Self::index(world));
        let mut key = *slots.get(&model).ok_or("unit model missing from graphics")?;
        let mut hash = Fnv(key.digest);
        geometry(&mut hash, world.graphics().models(), model).ok_or("incomplete unit geometry")?;
        key.digest = hash.0;
        self.verified.insert(model, key);
        Ok(key)
    }

    /// The displayed animation need not be the shared model whose children move.
    pub(super) fn parts(
        &mut self,
        world: &World,
        stats: Option<StatsHandle>,
    ) -> Result<(u64, GraphicComponents), &'static str> {
        let graphic = world.upgrade(stats).and_then(|u| u.links.model).ok_or("missing moving part graphic")?;
        let root = world.graphics().main(graphic).ok_or("missing shared model for moving parts")?;
        let digest = self.identity(world, root)?.digest;
        Ok((digest, world.graphics().components(graphic)))
    }

    pub(super) fn capture(
        &mut self,
        world: &World,
        placement: &UnitPhysicalModel,
    ) -> Result<Option<Key>, &'static str> {
        if placement.built.is_some() {
            return Err("unsupported unit model");
        }
        placement.model.map(|model| self.identity(world, model)).transpose()
    }
}

pub(super) struct Plan {
    bindings: BTreeMap<SavedUnitId, ModelId>,
    moving: BTreeMap<SavedUnitId, GraphicComponents>,
}

impl Plan {
    pub(super) fn resolve(world: &World, rows: &BTreeMap<SavedUnitId, Row>) -> Result<Self, &'static str> {
        let mut catalog = Catalog::default();
        let mut bindings = BTreeMap::new();
        let mut moving = BTreeMap::new();
        for (&id, row) in rows {
            if let Some(angles) = &row.angles {
                moving.insert(id, angles.resolve(&mut catalog, world, row.stats(world)?)?);
            }
            let Some(key) = row.model else { continue };
            let graphic = GraphicObjectHandle::from_media_index(world.data(), key.index);
            let graphic = graphic.ok_or("missing unit graphic")?;
            let model = match key.slot {
                0 => world.graphics().main(graphic),
                slot => world.graphics().model(graphic, usize::from(slot - 1)),
            }
            .ok_or("missing unit model")?;
            if catalog.identity(world, model)? != key {
                return Err("unit model mismatch");
            }
            bindings.insert(id, model);
        }
        Ok(Self { bindings, moving })
    }

    pub(super) fn apply(&mut self, id: SavedUnitId, unit: &mut Unit) {
        unit.physical_model.model = self.bindings.get(&id).copied();
        if let Some(parts) = self.moving.remove(&id) {
            let c = &mut unit.complex;
            c.num_orbitals = parts.orbitals.len() as u32;
            c.orbitals = parts.orbitals;
            c.num_wheels = parts.wheels.len() as u32;
            c.wheels = parts.wheels;
        }
    }
}

fn name(hash: &mut Fnv, bytes: &[u8]) {
    hash.u32(bytes.len() as u32);
    hash.bytes(bytes);
}

fn point(hash: &mut Fnv, p: Ge3DPoint) {
    hash.f32(p.x);
    hash.f32(p.y);
    hash.f32(p.z);
}

// ModelInfo supplies the transforms, bounds and tag points. Collision adds
// shared frame aliases and the actual mesh. Follow child slots in file order.
fn geometry(hash: &mut Fnv, models: &ModelCatalog, id: ModelId) -> Option<()> {
    let node = models.get(id)?;
    let info = &node.info;
    name(hash, &info.name);
    point(hash, info.center);
    hash.u32(info.polygon_count as u32);
    hash.u32(info.vertex_count as u32);
    hash.u32(info.lod_count as u32);
    hash.u32(info.tag_point_names.len() as u32);
    for tag in &info.tag_point_names {
        name(hash, tag);
    }
    hash.u32(info.frames.len() as u32);
    for (i, frame) in info.frames.iter().enumerate() {
        for value in frame.internal.m.into_iter().flatten() {
            hash.f32(value);
        }
        hash.f32(frame.radius);
        point(hash, frame.bbox.bottom_left_front);
        point(hash, frame.bbox.top_right_back);
        for tag in 0..info.tag_point_names.len() {
            let p = info.tag_point(tag, i);
            hash.u8(p.is_some() as u8);
            if let Some(p) = p {
                point(hash, p);
            }
        }
    }
    hash.u8(node.collision.is_some() as u8);
    let Some(mesh) = &node.collision else { return node.subs.is_empty().then_some(()) };
    hash.u32(mesh.materials.len() as u32);
    for material in mesh.materials.iter() {
        hash.u32(material.vertex_start);
        hash.u32(material.lod_ranges.len() as u32);
        for &(start, len) in &material.lod_ranges {
            hash.u32(start);
            hash.u32(len);
        }
    }
    hash.u32(mesh.frames.len() as u32);
    for frame in mesh.frames.iter() {
        hash.u32(frame.vertex_slot.map_or(u32::MAX, |s| s as u32));
    }
    hash.u32(mesh.lod_indices.len() as u32);
    for indices in mesh.lod_indices.iter() {
        hash.u32(indices.len() as u32);
        for &index in indices {
            hash.u16(index);
        }
    }
    hash.u32(mesh.vertex_arrays.len() as u32);
    for vertices in mesh.vertex_arrays.iter() {
        hash.u32(vertices.len() as u32);
        for &p in vertices {
            point(hash, p);
        }
    }
    hash.u32(node.subs.len() as u32);
    for &child in &node.subs {
        hash.u8(child.is_some() as u8);
        if let Some(child) = child {
            geometry(hash, models, child)?;
        }
    }
    Some(())
}

pub(super) fn write(rows: &BTreeMap<SavedUnitId, Row>, count: u32, file: &mut MemoryBuffer) -> fs::Result<()> {
    file.write_u32(count)?;
    for (&id, row) in rows {
        let Some(key) = row.model else { continue };
        file.write_u32(id.raw())?;
        file.write_u32(key.index)?;
        file.write_u8(key.slot)?;
        file.write_u32(key.digest as u32)?;
        file.write_u32((key.digest >> 32) as u32)?;
    }
    Ok(())
}

pub(super) fn read(rows: &mut BTreeMap<SavedUnitId, Row>, file: &mut MemoryBuffer) -> fs::Result<()> {
    let count = file.read_u32()? as usize;
    if count == 0 || count > rows.len() {
        return Err(fs::Error::Failed);
    }
    let mut previous = None;
    for _ in 0..count {
        let id = SavedUnitId::new(file.read_u32()?);
        let index = file.read_u32()?;
        let slot = file.read_u8()?;
        if previous.is_some_and(|prev| prev >= id) || index == u32::MAX || usize::from(slot) > EE_DATA_GRAPHIC_STATES {
            return Err(fs::Error::Failed);
        }
        let digest = u64::from(file.read_u32()?) | (u64::from(file.read_u32()?) << 32);
        rows.get_mut(&id).ok_or(fs::Error::Failed)?.model = Some(Key { index, slot, digest });
        previous = Some(id);
    }
    Ok(())
}

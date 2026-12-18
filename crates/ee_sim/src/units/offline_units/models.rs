//! A physical placement owns one model reference. Only the first database
//! row and slot naming the root cross the wire, never registry handles.
//! The digest checks the destination's decoded geometry once per used root.
use super::{BTreeMap, FsFile, FsWrite, MemoryBuffer, Row, SavedUnitId, World};
use crate::{
    app::capture_record::Fnv,
    geom::{
        collision::{CollisionModelId, CollisionStore},
        model_handle::ModelHandle,
        model_info::ModelInfo,
        model_library::ModelReader,
    },
    world::{unit::UnitPhysicalModel, Unit},
};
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
    slots: Option<BTreeMap<ModelHandle, Key>>,
    verified: BTreeMap<ModelHandle, (Key, CollisionModelId)>,
}

impl Catalog {
    fn index(world: &World) -> BTreeMap<ModelHandle, Key> {
        let mut slots = BTreeMap::new();
        for (index, &handle) in world.data().media.iter().enumerate() {
            let Some(row) = world.shared.graphics.lookup(handle) else { continue };
            if !row.collision.shares_storage(world.collision()) {
                continue;
            }
            let data = row.storage.lock().unwrap();
            let record = &data.record;
            for (slot, model) in std::iter::once(record.mModel).chain(record.mModels).enumerate() {
                let Some(model) = model else { continue };
                slots.entry(model).or_insert_with(|| {
                    let mut hash = Fnv::default();
                    hash.i32(record.fields.mMediaIndex);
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

    fn identity(&mut self, world: &World, model: ModelHandle) -> Result<(Key, CollisionModelId), &'static str> {
        if let Some(&pair) = self.verified.get(&model) {
            return Ok(pair);
        }
        let slots = self.slots.get_or_insert_with(|| Self::index(world));
        let mut key = *slots.get(&model).ok_or("unit model missing from graphics")?;
        let (info, collision) =
            world.shared.models.standalone_root(model, world.collision()).ok_or("unsupported unit model")?;
        let mut hash = Fnv(key.digest);
        geometry(&mut hash, &info, world.collision(), collision).ok_or("incomplete unit geometry")?;
        key.digest = hash.0;
        self.verified.insert(model, (key, collision));
        Ok((key, collision))
    }

    pub(super) fn capture(
        &mut self,
        world: &World,
        placement: &UnitPhysicalModel,
    ) -> Result<Option<Key>, &'static str> {
        if placement.built_volumes.is_some() {
            return Err("unsupported unit model");
        }
        let (key, collision) = match placement.model {
            Some(handle) => {
                let (key, collision) = self.identity(world, handle)?;
                (Some(key), collision)
            }
            None => (None, CollisionModelId::NULL),
        };
        if collision != placement.collision_model {
            return Err("unsupported unit model");
        }
        Ok(key)
    }
}

pub(super) struct Plan {
    reader: ModelReader,
    bindings: BTreeMap<SavedUnitId, ModelHandle>,
}

impl Plan {
    pub(super) fn resolve(world: &World, rows: &BTreeMap<SavedUnitId, Row>) -> Result<Self, &'static str> {
        let mut catalog = Catalog::default();
        let mut bindings = BTreeMap::new();
        for (&id, row) in rows {
            let Some(key) = row.model else { continue };
            let graphic = *world.data().media.get(key.index as usize).ok_or("missing unit graphic")? as u64;
            let model = match key.slot {
                0 => world.shared.graphics.main(graphic),
                slot => world.shared.graphics.model(graphic, usize::from(slot - 1)),
            }
            .ok_or("missing unit model")?;
            if catalog.identity(world, model)?.0 != key {
                return Err("unit model mismatch");
            }
            bindings.insert(id, model);
        }
        Ok(Self { reader: world.shared.models.clone(), bindings })
    }

    pub(super) fn apply(&self, id: SavedUnitId, unit: &mut Unit) {
        let placement = &mut unit.physical_model;
        let next = self.bindings.get(&id).copied();
        if placement.model != next {
            placement.collision_model = self.reader.set_placed_model(&mut placement.model, next);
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
fn geometry(hash: &mut Fnv, info: &ModelInfo, store: &CollisionStore, id: CollisionModelId) -> Option<()> {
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
    hash.u8(!id.is_null() as u8);
    if id.is_null() {
        return info.sub_models.is_empty().then_some(());
    }
    // Clone the shared arrays so recursive visits hold no registry lock.
    let mesh = store.with_model(id, Clone::clone)?;
    if mesh.sub_models.len() != info.sub_models.len() {
        return None;
    }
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
    hash.u32(info.sub_models.len() as u32);
    for (child, id) in info.sub_models.iter().zip(mesh.sub_models) {
        hash.u8(child.is_some() as u8);
        if let Some(child) = child {
            geometry(hash, child, store, id)?;
        } else if !id.is_null() {
            return None;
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

#[cfg(test)]
mod tests {
    use super::super::{UnitArchive, EE_OBJECT_UNIT};
    use super::*;
    use crate::{
        geom::{
            graphic_store::{GraphicAllocation, GraphicTable},
            model_library::{ModelLibrary, ModelTree},
            model_store::{CemFrame, CemModel, Counts},
        },
        ids::{PlayerId, UnitId},
        units::player_objects::UnitPtrHandle,
        world::Player,
    };

    fn seat() -> PlayerId {
        PlayerId::new(2).unwrap()
    }

    fn setup(x: f32, shift: bool) -> (World, ModelLibrary, ModelHandle) {
        let library = ModelLibrary::new();
        let mut world = World::with_models(library.reader());
        let mesh = CemModel {
            counts: Some(Counts { vertex: 1, frame: 1, ..Default::default() }),
            frames: vec![CemFrame { points: vec![Ge3DPoint::new(x, 2., 3.)], ..Default::default() }],
            ..Default::default()
        };
        let tree = ModelTree::from_cem(&mesh, &[]);
        if shift {
            tree.install(&mut world);
        }
        let root = tree.install(&mut world);
        let mut graphic =
            GraphicAllocation { record: Default::default(), names: Box::default(), parts: Default::default() };
        graphic.record.fields.mMediaIndex = 4;
        graphic.record.mModels[3] = Some(root);
        graphic.record.mModels[4] = Some(root);
        let mut table = GraphicTable::default();
        let handle = table.push(graphic, world.collision());
        drop(world.shared.graphics.replace(table, |_| {}));
        let mut data = (**world.data()).clone();
        data.media = vec![handle];
        world.install_data(data.into());
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 2;
        world.set_player(seat(), player);
        (world, library, root)
    }

    fn populate(world: &mut World, model: Option<ModelHandle>) -> UnitId {
        let mut unit = Box::new(Unit::new(false));
        unit.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        let id = SavedUnitId::from_parts(seat(), 1);
        unit.rts.mUnitID = id.raw();
        unit.rts.mPlayer = Some(seat());
        unit.physical_model.model = model;
        if let Some(root) = model {
            unit.physical_model.collision_model = world.shared.models.reference(root);
        }
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(id, key);
        let player = world.player_mut(seat()).unwrap();
        player.buckets[1].first = handle as usize;
        player.buckets[1].count = 1;
        player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
        player.objects.mLastUnit = UnitPtrHandle::from_raw(handle as usize);
        player.rts.mUnitCount = 1;
        key
    }

    fn archive() -> Vec<u8> {
        let (mut world, _, root) = setup(1., false);
        populate(&mut world, Some(root));
        UnitArchive::capture(&world).unwrap().encode().unwrap()
    }

    #[test]
    fn physical_models_rebind_to_matching_local_graphics() {
        let bytes = archive();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let (mut world, library, root) = setup(1., true);
        archive.install(&mut world).unwrap();
        let id = SavedUnitId::from_parts(seat(), 1);
        let unit = world.units().get(world.units().id_by_saved(id).unwrap()).unwrap();
        assert_eq!(unit.physical_model.model, Some(root));
        assert_eq!(unit.physical_model.collision_model, world.shared.models.collision_id(root));
        assert!(!unit.physical_model.collision_model.is_null());
        assert_eq!(UnitArchive::capture(&world).unwrap().encode().unwrap(), bytes);
        archive.restore(&mut world).unwrap();
        assert_eq!(library.read().get(root).unwrap().references, 2);

        let (mut empty, _, _) = setup(1., false);
        populate(&mut empty, None);
        let cleared = UnitArchive::capture(&empty).unwrap();
        cleared.restore(&mut world).unwrap();
        assert_eq!(library.read().get(root).unwrap().references, 1);
        assert_eq!(UnitArchive::capture(&world).unwrap(), cleared);
        archive.restore(&mut world).unwrap();
        assert_eq!(library.read().get(root).unwrap().references, 2);
    }

    #[test]
    fn physical_models_reject_geometry_changes_before_publication() {
        let archive = UnitArchive::decode(&archive()).unwrap();
        let (mut world, library, root) = setup(9., false);
        assert!(archive.install(&mut world).is_err());
        assert_eq!(world.player(seat()).unwrap().rts.mUnitCount, 0);
        let key = populate(&mut world, None);
        world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 77;
        assert!(archive.restore(&mut world).is_err());
        assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 77);
        assert_eq!(library.read().get(root).unwrap().references, 1);
        world.units_mut().get_mut(key).unwrap().physical_model.model = Some(root);
        assert!(UnitArchive::capture(&world).is_err());
    }

    #[test]
    fn physical_models_reject_generated_and_unbound_placements() {
        let (mut world, _, root) = setup(1., false);
        let key = populate(&mut world, None);
        let collision = world.shared.models.collision_id(root);
        world.units_mut().get_mut(key).unwrap().physical_model.built_volumes = Some(crate::world::unit::ModelVolumes {
            collision_model: collision,
            center: Default::default(),
            radius: 1.,
            bbox: Default::default(),
        });
        assert!(UnitArchive::capture(&world).is_err());
        let placement = &mut world.units_mut().get_mut(key).unwrap().physical_model;
        placement.built_volumes = None;
        placement.collision_model = collision;
        assert!(UnitArchive::capture(&world).is_err());
        world.units_mut().get_mut(key).unwrap().physical_model.model = Some(root);
        let mut data = (**world.data()).clone();
        data.media.clear();
        world.install_data(data.into());
        assert!(UnitArchive::capture(&world).is_err());
    }

    #[test]
    fn physical_models_reject_invalid_sparse_records_and_aliases() {
        let bytes = archive();
        let tail = bytes.len() - 21;
        for (offset, value) in [(0, 0), (0, 2), (4, u32::MAX), (8, u32::MAX)] {
            let mut bad = bytes.clone();
            bad[tail + offset..tail + offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(UnitArchive::decode(&bad).is_err());
        }
        assert!(UnitArchive::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut bad = bytes;
        bad[tail + 12] = u8::MAX;
        assert!(UnitArchive::decode(&bad).is_err());
        bad[tail + 12] = 5; // Same local root as slot 4, but not its canonical slot.
        let (mut world, _, _) = setup(1., false);
        assert!(UnitArchive::decode(&bad).unwrap().install(&mut world).is_err());
    }
}

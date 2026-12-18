//! Native animation definitions must precede both effect and class linking.
//! Only the owning world's table provides handles. No texture or device is needed.
use super::super::save_prim::NativeFields;
use crate::{
    app::capture_record::{fnv, FNV_BASIS},
    geom::{
        graphic::GraphicGeometry,
        graphic_store::{EeGameGraphicObject, GraphicAllocation, GraphicTable, GRAPHIC_NAMES},
        model_library::ModelTree,
    },
    World,
};
use ee_data::tables::{
    graphic_object_fields, DbGraphicObject, DbSound, EeDataGraphicObjectFields, EE_DATA_GRAPHIC_STATES as PARTS,
};

type Names = [Box<[u8]>; GRAPHIC_NAMES];

// Compiled database strings are length-delimited (including zero-length
// holes). UString exposes the bytes before the first NUL.
fn name<'a>(file: &mut NativeFields<'a>) -> Result<&'a [u8], &'static str> {
    let len = file.number()? as usize;
    let (bytes, rest) = file.0.split_at_checked(len).ok_or("truncated graphic name")?;
    file.0 = rest;
    Ok(bytes.split(|&b| b == 0).next().unwrap_or_default())
}

// Preload creates an entry for every dbsounds slot, including empty names.
// FireOnAttackFrame uses sound markers to launch shots even without audio.
fn sound_slots(sound_rows: &[u8]) -> Result<u32, &'static str> {
    let mut file = NativeFields(sound_rows);
    let count = file.number()?;
    for _ in 0..count {
        name(&mut file)?;
        file.0 = file.0.get(DbSound::SIZE..).ok_or("truncated native sound record")?;
    }
    if !file.0.is_empty() {
        return Err("extra native sound bytes");
    }
    Ok(count)
}

/// Immutable model facts from the input data. Incomplete models can
/// supply a launch radius but cannot participate in triangle collisions.
pub enum NativeModel {
    Mesh(ModelTree),
    Radius(f32),
}

struct Definition {
    names: Box<Names>,
    fields: EeDataGraphicObjectFields,
    geometry: GraphicGeometry,
    shared: Option<usize>,
    animations: [Option<usize>; PARTS],
}

/// Shared by independent matches. Only indices survive compilation.
/// Each installation creates a separate collision registry and media handles.
pub struct NativeGraphics {
    models: Vec<ModelTree>,
    rows: Vec<Option<Definition>>,
}

impl NativeGraphics {
    pub fn read(
        graphics: &[u8],
        sound_rows: &[u8],
        mut decode: impl FnMut(&[u8], &[(u32, i32)]) -> Option<NativeModel>,
    ) -> Result<Self, &'static str> {
        use std::collections::BTreeMap;
        let mut models = Vec::new();
        let mut cache = BTreeMap::new();
        let slots = sound_slots(sound_rows)?;
        let mut file = NativeFields(graphics);
        let count = file.number()? as usize;
        if count == 0 || count > file.0.len() / (4 * (1 + GRAPHIC_NAMES) + DbGraphicObject::SIZE) {
            return Err("invalid native graphic count");
        }
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            name(&mut file)?; // unused row label
            let mut names: Box<Names> = Box::new(std::array::from_fn(|_| Box::default()));
            for field in names.iter_mut() {
                *field = name(&mut file)?.into();
            }
            let (bytes, rest) = file.0.split_at_checked(DbGraphicObject::SIZE).ok_or("truncated graphic record")?;
            file.0 = rest;
            let mut record = EeGameGraphicObject::default();
            let sounds = graphic_object_fields(&DbGraphicObject::from_bytes(bytes), &mut record.fields);
            for k in 0..sounds.sound1.len() {
                if sounds.sound1[k] >= slots {
                    record.fields.mSound1Frames[k] = u32::MAX;
                }
                if sounds.sound2[k] >= slots {
                    record.fields.mSound2Frames[k] = u32::MAX;
                }
            }
            let fields = record.fields;
            if fields.mMediaIndex == 0 {
                rows.push(None);
                continue;
            }
            let parts = std::array::from_fn(|i| names[3 + 2 * i].as_ref());
            let mut selected = BTreeMap::new();
            let geometry = GraphicGeometry::assemble(&names[0], parts, &fields, |name, frames| {
                if name.is_empty() {
                    return GraphicGeometry::default();
                }
                let (index, geometry) =
                    cache.entry((name.to_vec(), frames.to_vec())).or_insert_with(|| match decode(name, frames) {
                        Some(NativeModel::Mesh(tree)) => {
                            let geometry = GraphicGeometry::from_model(tree.info());
                            let index = models.len();
                            models.push(tree);
                            (Some(index), geometry)
                        }
                        Some(NativeModel::Radius(radius)) => {
                            (None, GraphicGeometry { initial_radius: Some(radius), ..Default::default() })
                        }
                        None => (None, GraphicGeometry::default()),
                    });
                selected.insert(name.to_vec(), *index);
                geometry.clone()
            });
            let shared = selected.get(names[0].as_ref()).copied().flatten();
            let animations = parts.map(|part| if part.is_empty() { shared } else { selected[part] });
            rows.push(Some(Definition { names, fields, geometry, shared, animations }));
        }
        if !file.0.is_empty() {
            return Err("extra native graphic bytes");
        }
        Ok(Self { models, rows })
    }

    pub fn model_count(&self) -> usize {
        self.models.len()
    }
}

impl World {
    pub fn install_native_graphics(&mut self, graphics: &NativeGraphics) -> Result<(), &'static str> {
        if !self.data().media.is_empty() || !self.unit_classes().is_empty() || self.shared.graphic_effects.count() != 0
        {
            return Err("graphics must precede native class and effect links");
        }
        let models: Vec<_> = graphics.models.iter().map(|tree| tree.install(self)).collect();
        let mut table = GraphicTable::default();
        let mut handles = Vec::with_capacity(graphics.rows.len());
        for row in &graphics.rows {
            let mut allocation = GraphicAllocation {
                record: Default::default(),
                names: Box::new(Default::default()),
                parts: Default::default(),
            };
            let geometry = if let Some(row) = row {
                allocation.names = row.names.clone();
                let record = &mut allocation.record;
                record.file_name_hash = fnv(FNV_BASIS, &row.names[0]) as u32;
                record.fields = row.fields;
                record.mModel = row.shared.map(|i| models[i]);
                record.mModels = row.animations.map(|index| index.map(|i| models[i]));
                allocation.collect_model_tags(&self.shared.models);
                row.geometry.clone()
            } else {
                allocation.record.fields.mMediaIndex = 0;
                GraphicGeometry::default()
            };
            handles.push(table.push_with_geometry(allocation, &self.shared.collision, geometry));
        }
        let mut data = (**self.data()).clone();
        data.media = handles;
        drop(self.shared.graphics.replace(table, |_| {}));
        self.install_data(data.into());
        Ok(())
    }
}

#[test]
fn native_graphics_link_by_position_and_keep_animation_timing() {
    let mut row = DbGraphicObject::zeroed();
    let mut bytes = 2u32.to_le_bytes().to_vec();
    bytes.extend([0; (GRAPHIC_NAMES + 1) * 4]);
    bytes.extend(row.to_bytes());
    row.mMediaIndex = 37;
    row.mFirstFrame13 = 8;
    row.mLastFrame13 = 15;
    row.mFrameTime13 = 56;
    row.mHoldTime13 = 900;
    row.mSound1Index13 = 0;
    row.mSound1Frame13 = 11;
    row.mSound2Index13 = 1;
    row.mSound2Frame13 = 14;
    bytes.extend(0u32.to_le_bytes());
    bytes.extend(10u32.to_le_bytes());
    bytes.extend(b"ship\0trail");
    bytes.extend([0; (GRAPHIC_NAMES - 1) * 4]);
    bytes.extend(row.to_bytes());

    let mut sounds = 1u32.to_le_bytes().to_vec();
    sounds.extend(0u32.to_le_bytes());
    sounds.extend(DbSound::zeroed().to_bytes());
    let mut world = World::new();
    assert!(NativeGraphics::read(&bytes, &sounds[0..sounds.len() - 1], |_, _| panic!()).is_err());
    assert!(NativeGraphics::read(&bytes[..bytes.len() - 1], &sounds, |_, _| panic!()).is_err());
    assert!(world.data().media.is_empty());
    let mut requests = 0;
    let definitions = NativeGraphics::read(&bytes, &sounds, |name, _| {
        requests += 1;
        assert_eq!(name, b"ship");
        Some(NativeModel::Radius(1.5))
    })
    .unwrap();
    world.install_native_graphics(&definitions).unwrap();
    assert_eq!(requests, 1);
    assert_eq!(world.data().media_handle(0), 0);
    let handle = world.data().media_handle(1);
    assert_eq!(world.shared.graphics.initial_radius(handle as u64), Some(1.5));
    let fields = world.shared.graphics.fields(handle as u64).unwrap();
    assert_eq!(
        (fields.mStartFrames[13], fields.mFrameCounts[13], fields.mFrameTimes[13], fields.mHoldTimes[13]),
        (8, 8, 56, 900)
    );
    assert_eq!(fields.mSound1Frames[13], 11);
    assert_eq!(fields.mSound2Frames[13], u32::MAX);
    assert_eq!(world.shared.sounds.handle(0), 0);
    assert!(world.install_native_graphics(&definitions).is_err());
    assert_eq!(world.data().media_handle(1), handle);
}

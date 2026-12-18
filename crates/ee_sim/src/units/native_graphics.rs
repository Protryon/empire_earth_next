//! Native animation definitions must precede both effect and class linking.
//! Only the owning world's table provides handles. No texture or device is needed.
use super::super::save_prim::NativeFields;
use crate::{
    app::capture_record::{fnv, FNV_BASIS},
    geom::{
        graphic::GraphicGeometry,
        graphic_store::{EeGameGraphicObject, GraphicAllocation, GraphicTable, GRAPHIC_NAMES},
    },
    World,
};
use ee_data::tables::{graphic_object_fields, DbGraphicObject, DbSound, EeDataGraphicObjectFields};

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

impl World {
    /// Decode the compiled dbgraphics rows, resolving geometry only for
    /// populated rows. The lookup runs during setup and is never retained.
    pub fn install_native_graphics(
        &mut self,
        graphics: &[u8],
        sound_rows: &[u8],
        mut geometry: impl FnMut(&Names, &EeDataGraphicObjectFields) -> GraphicGeometry,
    ) -> Result<(), &'static str> {
        if !self.data().media.is_empty() || !self.unit_classes().is_empty() || self.shared.graphic_effects.count() != 0
        {
            return Err("graphics must precede native class and effect links");
        }
        let slots = sound_slots(sound_rows)?;
        let mut file = NativeFields(graphics);
        let count = file.number()? as usize;
        if count == 0 || count > file.0.len() / (4 * (1 + GRAPHIC_NAMES) + DbGraphicObject::SIZE) {
            return Err("invalid native graphic count");
        }
        let mut table = GraphicTable::default();
        let mut handles = Vec::with_capacity(count);
        for _ in 0..count {
            name(&mut file)?; // unused row label
            let mut names: Box<Names> = Box::new(std::array::from_fn(|_| Box::default()));
            for field in names.iter_mut() {
                *field = name(&mut file)?.into();
            }
            let (bytes, rest) = file.0.split_at_checked(DbGraphicObject::SIZE).ok_or("truncated graphic record")?;
            file.0 = rest;
            let mut record =
                EeGameGraphicObject { file_name_hash: fnv(FNV_BASIS, &names[0]) as u32, ..Default::default() };
            let sounds = graphic_object_fields(&DbGraphicObject::from_bytes(bytes), &mut record.fields);
            for k in 0..sounds.sound1.len() {
                if sounds.sound1[k] >= slots {
                    record.fields.mSound1Frames[k] = u32::MAX;
                }
                if sounds.sound2[k] >= slots {
                    record.fields.mSound2Frames[k] = u32::MAX;
                }
            }
            let definition = if record.fields.mMediaIndex == 0 {
                GraphicGeometry::default()
            } else {
                geometry(&names, &record.fields)
            };
            let allocation = GraphicAllocation { record, names, parts: Default::default() };
            handles.push(table.push_with_geometry(allocation, &self.shared.collision, definition));
        }
        if !file.0.is_empty() {
            return Err("extra native graphic bytes");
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
    assert!(world.install_native_graphics(&bytes, &sounds[0..sounds.len() - 1], |_, _| panic!()).is_err());
    assert!(world.install_native_graphics(&bytes[..bytes.len() - 1], &sounds, |_, _| panic!()).is_err());
    assert!(world.data().media.is_empty());
    let mut requests = 0;
    world
        .install_native_graphics(&bytes, &sounds, |names, fields| {
            requests += 1;
            assert_eq!(&*names[0], b"ship");
            assert_eq!(fields.mMediaIndex, 37);
            GraphicGeometry::default()
        })
        .unwrap();
    assert_eq!(requests, 1);
    assert_eq!(world.data().media_handle(0), 0);
    let handle = world.data().media_handle(1);
    let fields = world.shared.graphics.fields(handle as u64).unwrap();
    assert_eq!(
        (fields.mStartFrames[13], fields.mFrameCounts[13], fields.mFrameTimes[13], fields.mHoldTimes[13]),
        (8, 8, 56, 900)
    );
    assert_eq!(fields.mSound1Frames[13], 11);
    assert_eq!(fields.mSound2Frames[13], u32::MAX);
    assert_eq!(world.shared.sounds.handle(0), 0);
    assert!(world.install_native_graphics(&bytes, &sounds, |_, _| panic!()).is_err());
    assert_eq!(world.data().media_handle(1), handle);
}

//! The legacy environment chunk and the tile section of a rain or snow
//! effect. The effect number joins these chunks independently of load order.
//! A live path request is session-local. StormState::restore schedules a
//! fresh request once the matching effect supplies its footprint.
use super::{new_fields, StormState, STORM_UNKNOWN};
use crate::records::EeEnvironmentFields;
use crate::world::environment::StormRect;
use crate::world::graphic_effects::GraphicKind;
use ee_base::fs::{effect_file::EffectFile, FileIo, Result};
use ee_base::math::u2d::{point_io_long, rect_io_long};

/// Geometry saved separately from the environment manager in a native
/// weather effect. Supply only the effects belonging to this manager.
pub struct NativeFootprint<'a> {
    pub effect: u32,
    pub center: [i32; 2],
    pub tiles: &'a [[i32; 2]],
}

pub struct StormRecord {
    pub effect: u32,
    pub state: StormState,
}

fn rect(file: &mut impl FileIo, bounds: &mut StormRect, save: bool) {
    let mut fields = [bounds.bottom, bounds.left, bounds.right, bounds.top];
    let open = file.is_open();
    let _ = rect_io_long(file, open, &mut fields, save);
    [bounds.bottom, bounds.left, bounds.right, bounds.top] = fields;
}

impl StormRecord {
    pub(super) fn read(&mut self, file: &mut impl FileIo, path_limit: usize) -> Result<()> {
        let state = &mut self.state;
        let count = file.read_u32()?;
        if count as usize > path_limit {
            return Err(ee_base::fs::Error::Failed);
        }
        state.path.resize(count as usize, [0, 0]);
        for point in &mut state.path {
            point_io_long(file, point, false)?;
        }
        // Both copies are present on disk. These four calls historically
        // continue even on a short read and preserve partial field updates.
        let mut bounds = state.area.bounds();
        rect(file, &mut bounds, false);
        let _ = point_io_long(file, &mut state.route.start, false);
        let _ = point_io_long(file, &mut state.route.goal, false);
        rect(file, &mut bounds, false);
        state.area.set(bounds);
        let mut bytes = [0; 4];
        let result = file.read_bytes(&mut bytes);
        self.effect = u32::from_le_bytes(bytes);
        result?;
        let k = &mut state.fields;
        k.mTargetIntensity = file.read_f32()?;
        k.mIntensity = file.read_f32()?;
        k.mStep = file.read_f32()?;
        k.mType = file.read_i32()?;
        k.mState = file.read_i32()?;
        k.mNextMoveTime = file.read_u32()?;
        k.mIsSevere = file.read_bool()?;
        k.mEndTime = file.read_u32()?;
        Ok(())
    }

    pub(super) fn write(&self, file: &mut impl FileIo) -> Result<()> {
        let state = &self.state;
        file.write_u32(state.path.len() as u32)?;
        for mut point in state.path.iter().copied() {
            point_io_long(file, &mut point, true)?;
        }
        let mut route = state.route;
        rect(file, &mut state.area.bounds(), true);
        let _ = point_io_long(file, &mut route.start, true);
        let _ = point_io_long(file, &mut route.goal, true);
        rect(file, &mut state.area.bounds(), true);
        let k = state.fields;
        file.write_u32(self.effect)?;
        file.write_f32(k.mTargetIntensity)?;
        file.write_f32(k.mIntensity)?;
        file.write_f32(k.mStep)?;
        file.write_i32(k.mType)?;
        file.write_i32(k.mState)?;
        file.write_u32(k.mNextMoveTime)?;
        file.write_bool(k.mIsSevere)?;
        file.write_u32(k.mEndTime)
    }
}

/// Read the count before retiring the old list. The original manager
/// registers even a partially read storm before continuing with its fields.
pub fn load_storms(file: &mut impl FileIo) -> Result<impl Iterator<Item = StormRecord> + '_> {
    let count = file.read_u32()?;
    Ok((0..count).map(move |_| {
        let state = StormState { fields: new_fields(STORM_UNKNOWN), ..Default::default() };
        let mut record = StormRecord { state, effect: 0 };
        let _ = record.read(file, usize::MAX);
        record
    }))
}

/// Only the count and manager field failures propagate to the chunk owner.
pub fn save_storms(file: &mut impl FileIo, records: impl ExactSizeIterator<Item = StormRecord>) -> Result<()> {
    file.write_u32(records.len() as u32)?;
    for record in records {
        let _ = record.write(file);
    }
    Ok(())
}

impl EeEnvironmentFields {
    /// The manager's enabled state, storm limit and session owner come from
    /// setup. The legacy chunk leaves all three intact.
    pub fn load_weather_fields(&mut self, file: &mut impl FileIo) -> Result<()> {
        self.mState = file.read_i32()?;
        self.mWind = file.read_f32()?;
        self.mWindTarget = file.read_f32()?;
        self.mWindRate = file.read_f32()?;
        self.mNextStep = file.read_u32()?;
        self.mInterval = file.read_i32()?;
        for color in [&mut self.mC24, &mut self.mC18] {
            *color = ee_data::value_codecs::color_load(file)?;
        }
        self.mL50 = file.read_u32()?;
        Ok(())
    }
    pub fn save_weather_fields(&self, file: &mut impl FileIo) -> Result<()> {
        file.write_i32(self.mState)?;
        file.write_f32(self.mWind)?;
        file.write_f32(self.mWindTarget)?;
        file.write_f32(self.mWindRate)?;
        file.write_u32(self.mNextStep)?;
        file.write_i32(self.mInterval)?;
        for color in [&self.mC24, &self.mC18] {
            ee_data::value_codecs::color_save(color, file)?;
        }
        file.write_u32(self.mL50)
    }
}

/// The effect's elapsed time precedes this block. Its presentation
/// parameters follow. Only the tile list and center drive storm motion.
pub fn load_footprint(file: &mut impl EffectFile, tiles: &mut Vec<[i32; 2]>, x: &mut i32, y: &mut i32) -> i32 {
    let mut count = 0;
    let mut status = file.read_u32(&mut count);
    if status != 0 {
        return status;
    }
    for _ in 0..count {
        let mut tile = [0; 2];
        for value in &mut tile {
            status = file.read_i32(value);
            if status != 0 {
                return status;
            }
        }
        tiles.push(tile);
    }
    if !file.is_open() {
        return 4;
    }
    status = file.read_i32(x);
    if status != 0 {
        return status;
    }
    file.read_i32(y)
}

pub fn save_footprint(file: &mut impl EffectFile, tiles: &[[i32; 2]], center: [i32; 2]) -> i32 {
    let mut status = file.write_u32(tiles.len() as u32);
    if status != 0 {
        return status;
    }
    for &value in tiles.iter().flatten() {
        status = file.write_i32(value);
        if status != 0 {
            return status;
        }
    }
    if !file.is_open() {
        return 4;
    }
    status = file.write_i32(center[0]);
    if status != 0 {
        return status;
    }
    file.write_i32(center[1])
}

/// Geometry extracted from a saved rain or snow effect before matching
/// its handle to the separately saved environment manager.
pub struct SavedFootprint {
    effect: u32,
    center: [i32; 2],
    tiles: Vec<[i32; 2]>,
}

impl SavedFootprint {
    /// The effect manager has already read the base and 3D records. Limit
    /// the footprint reader to this record, leaving the following effect
    /// untouched even if the presentation tail is truncated.
    pub(crate) fn read(input: &mut &[u8], effect: u32, kind: GraphicKind) -> Result<Self, &'static str> {
        use crate::units::save_prim::NativeFields;
        use ee_base::fs::{field_io::FileFieldIo, MemoryBuffer};
        const RAIN: GraphicKind = GraphicKind(0x2a);
        const SNOW: GraphicKind = GraphicKind(0x3d);
        if !matches!(kind, RAIN | SNOW) || effect == 0 {
            return Err("invalid native weather effect");
        }
        let mut file = NativeFields(input);
        file.number()?; // elapsed
        let count = NativeFields(file.0).number()? as usize;
        let len = count.checked_mul(8).and_then(|n| n.checked_add(12)).ok_or("oversized native storm")?;
        let (bytes, rest) = file.0.split_at_checked(len).ok_or("truncated native storm")?;
        let mut buffer = MemoryBuffer::over(bytes.into(), 128, true);
        let mut tiles = Vec::new();
        let mut center = [0; 2];
        let [x, y] = &mut center;
        if load_footprint(&mut FileFieldIo(&mut buffer), &mut tiles, x, y) != 0 {
            return Err("invalid native storm geometry");
        }
        file.0 = rest;
        file.number()?; // intensity
        file.flag()?; // sustained
        file.number()?; // drop count
        if kind == RAIN {
            file.number()?; // rumble delay
        }
        file.take::<20>().ok_or("truncated native weather position, radius or drop list size")?;
        *input = file.0;
        Ok(Self { effect, center, tiles })
    }

    pub(crate) fn geometry(&self) -> NativeFootprint<'_> {
        NativeFootprint { effect: self.effect, center: self.center, tiles: &self.tiles }
    }
}

#[test]
fn saved_rain_and_snow_leave_the_next_effect_aligned() {
    use ee_base::fs::{field_io::FileFieldIo, MemoryBuffer};
    for kind in [GraphicKind(0x2a), GraphicKind(0x3d)] {
        let mut buffer = MemoryBuffer::new(128, true, 1);
        let tiles = [[3, 4], [8, 7]];
        assert_eq!(save_footprint(&mut FileFieldIo(&mut buffer), &tiles, [5, 6]), 0);
        let mut bytes = 1.5f32.to_le_bytes().to_vec();
        bytes.extend(buffer.contents());
        bytes.extend(0.7f32.to_le_bytes());
        bytes.push(1);
        bytes.extend(17u32.to_le_bytes());
        if kind == GraphicKind(0x2a) {
            bytes.extend(0.1f32.to_le_bytes());
        }
        bytes.extend([0; 20]);
        for end in 0..bytes.len() {
            let mut input = &bytes[..end];
            assert!(SavedFootprint::read(&mut input, 71, kind).is_err());
            assert_eq!(input.len(), end);
        }
        bytes.extend([20, 30, 40]);
        let mut input = bytes.as_slice();
        let saved = SavedFootprint::read(&mut input, 71, kind).unwrap();
        let geometry = saved.geometry();
        assert_eq!((geometry.effect, geometry.center), (71, [5, 6]));
        assert_eq!(geometry.tiles, tiles);
        assert_eq!(input, &[20, 30, 40]);
    }
}

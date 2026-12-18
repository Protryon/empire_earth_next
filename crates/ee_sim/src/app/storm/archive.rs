//! The legacy environment chunk and the tile section of a rain or snow
//! effect. The effect number joins these chunks independently of load order.
//! A live path request is session-local. StormState::restore schedules a
//! fresh request once the matching effect supplies its footprint.
use super::{new_fields, StormState, STORM_UNKNOWN};
use crate::records::EeEnvironmentFields;
use crate::world::environment::StormRect;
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

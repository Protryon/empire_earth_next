//! The legacy environment chunk and the tile section of a rain or snow
//! effect. The effect number joins these chunks independently of load order.
//! A live path request is session-local. StormState::restore schedules a
//! fresh request once the matching effect supplies its footprint.
use super::{new_fields, StormKind, StormSchedule, StormState};
use crate::records::EeEnvironmentFields;
use crate::world::environment::StormRect;
use crate::world::graphic_effects::GraphicKind;
use ee_base::fs::{Error, FileIo, Result};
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
        // (a tile is two numbers)
        let left = file.bytes_left().map_or(path_limit, |left| path_limit.min(left / 8));
        if count as usize > left {
            return Err(Error::Failed);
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
        k.target_intensity = file.read_f32()?;
        k.intensity = file.read_f32()?;
        k.step = file.read_f32()?;
        k.kind = StormKind::from_saved(file.read_i32()?);
        k.state = file.read_i32()?;
        k.next_move_time = file.read_u32()?;
        k.is_severe = file.read_bool()?;
        k.end_time = file.read_u32()?;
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
        file.write_f32(k.target_intensity)?;
        file.write_f32(k.intensity)?;
        file.write_f32(k.step)?;
        file.write_i32(StormKind::saved(k.kind))?;
        file.write_i32(k.state)?;
        file.write_u32(k.next_move_time)?;
        file.write_bool(k.is_severe)?;
        file.write_u32(k.end_time)
    }
}

/// Read the count before retiring the old list. The original manager
/// registers even a partially read storm before continuing with its fields.
pub fn load_storms(file: &mut impl FileIo) -> Result<impl Iterator<Item = StormRecord> + '_> {
    let count = file.read_u32()?;
    // (a storm has at least the count of its path)
    if file.bytes_left().is_some_and(|left| count as usize > left / 4) {
        return Err(Error::EndOfFile);
    }
    Ok((0..count).map(move |_| {
        let state = StormState { fields: new_fields(None), ..Default::default() };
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

/// The legacy manager writes a schedule followed by two presentation
/// colours and a final word. No environment, database or host is required.
#[derive(Default)]
pub(super) struct WeatherArchive {
    pub schedule: StormSchedule,
    pub colors: [ee_base::math::types::GeColor; 2],
    pub last_word: u32,
}

impl WeatherArchive {
    pub fn read(&mut self, file: &mut impl FileIo) -> Result<()> {
        self.schedule.state = file.read_i32()?;
        self.schedule.wind = file.read_f32()?;
        self.schedule.target = file.read_f32()?;
        self.schedule.rate = file.read_f32()?;
        self.schedule.next_step = file.read_u32()?;
        self.schedule.interval = file.read_i32()?;
        for color in &mut self.colors {
            *color = ee_data::value_codecs::color_load(file)?;
        }
        self.last_word = file.read_u32()?;
        Ok(())
    }

    pub fn write(&self, file: &mut impl FileIo) -> Result<()> {
        file.write_i32(self.schedule.state)?;
        file.write_f32(self.schedule.wind)?;
        file.write_f32(self.schedule.target)?;
        file.write_f32(self.schedule.rate)?;
        file.write_u32(self.schedule.next_step)?;
        file.write_i32(self.schedule.interval)?;
        for color in &self.colors {
            ee_data::value_codecs::color_save(color, file)?;
        }
        file.write_u32(self.last_word)
    }
}

impl EeEnvironmentFields {
    fn weather_archive(&self) -> WeatherArchive {
        WeatherArchive { schedule: StormSchedule::from(self), colors: [self.c24, self.c18], last_word: self.l50 }
    }

    /// A truncated live load keeps each successful field. The enabled
    /// state, storm limit and session owner always come from setup.
    pub fn load_weather_fields(&mut self, file: &mut impl FileIo) -> Result<()> {
        let mut archive = self.weather_archive();
        let result = archive.read(file);
        archive.schedule.publish(self);
        self.interval = archive.schedule.interval;
        [self.c24, self.c18] = archive.colors;
        self.l50 = archive.last_word;
        result
    }

    pub fn save_weather_fields(&self, file: &mut impl FileIo) -> Result<()> {
        self.weather_archive().write(file)
    }
}

/// The effect's elapsed time precedes this block. Its presentation
/// parameters follow. Only the tile list and center drive storm motion.
pub fn load_footprint(file: &mut impl FileIo, tiles: &mut Vec<[i32; 2]>, x: &mut i32, y: &mut i32) -> Result<()> {
    for _ in 0..file.read_u32()? {
        tiles.push([file.read_i32()?, file.read_i32()?]);
    }
    if !file.is_open() {
        return Err(Error::NotOpen);
    }
    *x = file.read_i32()?;
    *y = file.read_i32()?;
    Ok(())
}

pub fn save_footprint(file: &mut impl FileIo, tiles: &[[i32; 2]], center: [i32; 2]) -> Result<()> {
    file.write_u32(tiles.len() as u32)?;
    for &value in tiles.iter().flatten() {
        file.write_i32(value)?;
    }
    if !file.is_open() {
        return Err(Error::NotOpen);
    }
    file.write_i32(center[0])?;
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
        use ee_base::fs::MemoryBuffer;
        if !matches!(kind, GraphicKind::RAIN | GraphicKind::SNOW) || effect == 0 {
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
        if load_footprint(&mut buffer, &mut tiles, x, y).is_err() {
            return Err("invalid native storm geometry");
        }
        file.0 = rest;
        file.number()?; // intensity
        file.flag()?; // sustained
        file.number()?; // drop count
        if kind == GraphicKind::RAIN {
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
    use ee_base::fs::MemoryBuffer;
    for kind in [GraphicKind::RAIN, GraphicKind::SNOW] {
        let mut buffer = MemoryBuffer::new(128, true, 1);
        let tiles = [[3, 4], [8, 7]];
        assert_eq!(save_footprint(&mut buffer, &tiles, [5, 6]), Ok(()));
        let mut bytes = 1.5f32.to_le_bytes().to_vec();
        bytes.extend(buffer.contents());
        bytes.extend(0.7f32.to_le_bytes());
        bytes.push(1);
        bytes.extend(17u32.to_le_bytes());
        if kind == GraphicKind::RAIN {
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

#[test]
fn weather_archive_preserves_manager_tail_and_partial_loads() {
    use ee_base::fs::MemoryBuffer;
    let mut saved = WeatherArchive {
        schedule: StormSchedule { state: 7, interval: 153, ..Default::default() },
        last_word: 0x12345678,
        ..Default::default()
    };
    saved.colors[0].red = 0.5;
    saved.colors[1].blue = 0.25;
    let mut file = MemoryBuffer::new(128, true, 1);
    saved.write(&mut file).unwrap();
    let bytes = file.contents();
    assert_eq!(bytes.len(), 52);
    let mut manager = EeEnvironmentFields { max_storms: 17, l50: 22, ..Default::default() };
    let mut partial = MemoryBuffer::over((&bytes[..48]).into(), 128, true);
    assert!(manager.load_weather_fields(&mut partial).is_err());
    assert_eq!((manager.state, manager.interval, manager.max_storms, manager.l50), (7, 153, 17, 22));
    assert_eq!((manager.c24.red, manager.c18.blue), (0.5, 0.25));
    let mut full = MemoryBuffer::over(bytes.into(), 128, true);
    manager.load_weather_fields(&mut full).unwrap();
    let mut copy = MemoryBuffer::new(128, true, 1);
    manager.save_weather_fields(&mut copy).unwrap();
    assert_eq!(copy.contents(), bytes);
}

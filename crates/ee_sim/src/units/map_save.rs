//! The map's plain members as records and its Load and Save (RUST_PLAN R5b.4, the twenty-eighth round): `RTSMap`'s
//! block `f1955f4` (+0x1955f4 in the original) .. `b195620` and `EEMap`'s `map_characteristics` (+0x19564c) ..
//! `checksum_cursor` are [`EeUnitsRtsMapFields`] and [`EeUnitsMapFields`]. `RTSMap::Load`/`Save` (the size, the player
//! count, the tiles of the map's diamond row by row, the terrain mesh) and `EEMap::Load`/`Save` (the base terrain, the
//! re-typing of every tile, the characteristics and the cliff terrain; the original's two era bodies as one sequence)
//! are [`map_load`] and [`map_save`] over the save stream and the active map's tile, terrain and mesh
//! operations.

use crate::game_ids::TerrainType;
use crate::rmap::kinds::MapCharacteristics;
use crate::units::save_prim::SaveIo;

/// A map transfer holds its own terrain selection. A mesh load or save
/// reports file status, while loading an absent tile clears its grid slot.
pub trait MapIo: SaveIo {
    fn records(&self, sim_world: &crate::World) -> MapRecords;
    fn apply(&mut self, change: MapChange, sim_world: &mut crate::World);
    fn create_map(&mut self, grid: GridHeader, sim_world: &mut crate::World);
    fn load_tile(&mut self, at: [i32; 2], present: bool, sim_world: &mut crate::World);
    fn save_tile(&mut self, at: [i32; 2], sim_world: &crate::World) -> ee_base::fs::Result<()>;
    fn load_mesh(&mut self, _sim_world: &mut crate::World) -> ee_base::fs::Result<()>;
    fn save_mesh(&mut self, _sim_world: &crate::World) -> ee_base::fs::Result<()>;
    fn choose_default(&mut self, base_loaded: bool, _sim_world: &mut crate::World);
    fn valid_tile(&self, at: [i32; 2], _sim_world: &crate::World) -> bool;
    /// Select the tile's texture table for load_selected_terrain and return its type.
    fn select_terrain(&mut self, at: [i32; 2], _sim_world: &crate::World) -> Option<TerrainType>;
    fn space_tile(&self, at: [i32; 2], _sim_world: &crate::World) -> bool;
    fn set_terrain_type(&mut self, at: [i32; 2], terrain_type: TerrainType, _sim_world: &mut crate::World);
    fn load_selected_terrain(&mut self);
    fn apply_default(&mut self, at: [i32; 2], _sim_world: &mut crate::World);
    fn valid_cliff(&self, id: u32) -> bool;
    fn first_cliff(&self) -> u32;
    fn finish_load(&mut self, _sim_world: &mut crate::World);
}

pub use crate::world::map_fields::{EeUnitsMapFields, EeUnitsRtsMapFields};

const OK: i32 = 0;

/// Only the six serialized words and the derived grid size travel across file
/// and terrain callbacks. No map reference survives a call to the stream.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct GridHeader {
    pub width: i32,
    pub height: i32,
    pub players: u32,
}

impl GridHeader {
    /// A grid that is no wider than this takes little memory, whatever the file says.
    const SMALL: u64 = 1024;

    /// The least number of tiles: the diamond's rows hold a few more.
    fn tiles(self) -> u64 {
        2 * u64::from(self.width.unsigned_abs()) * u64::from(self.height.unsigned_abs())
    }

    /// Whether a file with this many bytes left can hold the map. A tile has had its height, a word for every two
    /// players and the number of its images in every version that can be loaded; those up to 0.46 have two words more.
    /// A long narrow map has few tiles in a large grid, which is therefore compared with the file as well.
    fn fits(self, bytes: usize) -> bool {
        let tile = 8 + 4 * u128::from(self.players.div_ceil(2));
        let size = u64::from(self.width.unsigned_abs()) + u64::from(self.height.unsigned_abs());
        let bytes = bytes as u128;
        self.width > 0
            && self.height > 0
            && u128::from(self.tiles()) * tile <= bytes
            && (size <= Self::SMALL || u128::from(size).pow(2) <= bytes)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct MapRecords {
    pub grid: GridHeader,
    size: i32,
    base: u32,
    characteristics: MapCharacteristics,
    cliff: u32,
}

impl MapRecords {
    pub fn capture(rts: &EeUnitsRtsMapFields, fields: &EeUnitsMapFields) -> Self {
        Self {
            grid: GridHeader { width: rts.l195614, height: rts.l195610, players: rts.u19561c },
            size: rts.size,
            base: fields.u195650,
            characteristics: fields.map_characteristics,
            cliff: fields.u19565c,
        }
    }
}

/// A short header read still installs the attempted prefix. The remainder
/// may have changed on the destination and must not be copied back.
pub enum MapChange {
    Grid { width: i32, height: Option<i32>, players: Option<u32> },
    Base(u32),
    Settings { characteristics: MapCharacteristics, cliff: Option<u32> },
    DefaultCliff(u32),
}

impl MapChange {
    pub fn apply(self, rts: &mut EeUnitsRtsMapFields, fields: &mut EeUnitsMapFields) {
        match self {
            Self::Grid { width, height, players } => {
                rts.l195614 = width;
                if let Some(value) = height {
                    rts.l195610 = value;
                }
                if let Some(value) = players {
                    rts.u19561c = value;
                }
            }
            Self::Base(value) => fields.u195650 = value,
            Self::Settings { characteristics, cliff } => {
                fields.map_characteristics = characteristics;
                if let Some(value) = cliff {
                    fields.u19565c = value;
                }
            }
            Self::DefaultCliff(value) => fields.u19565c = value,
        }
    }
}

/// The map's diamond, row by row: for each row `y` of a `size`-wide map of height `height`, the first and last
/// column that hold a tile (`left <= x < right + 1`). The left edge shrinks to 0 then grows; the right edge grows to
/// `size - 1`, then shrinks (`Create`'s and `Load`'s walk).
pub fn diamond_rows(size: i32, height: i32) -> Vec<(i32, i32)> {
    let mut rows = Vec::with_capacity(size.max(0) as usize);
    let mut left_shrinking = true;
    let mut right_growing = true;
    let mut right = height;
    let mut left = right.wrapping_sub(1);
    for _ in 0..size {
        rows.push((left, right));
        if left_shrinking {
            if left != 0 {
                left -= 1;
            } else {
                left_shrinking = false;
            }
        } else {
            left += 1;
        }
        if right_growing {
            right += 1;
            if right == size {
                right_growing = false;
                right = size - 1;
            }
        } else {
            right -= 1;
        }
    }
    rows
}

/// `RTSMap::Load`: the width, height and player count, the map made again, its diamond's tiles loaded row by row (the
/// rest NULL), the terrain mesh; the first read error.
fn rts_load(h: &mut impl MapIo, sim_world: &mut crate::World) -> i32 {
    let mut grid = h.records(sim_world).grid;
    let mut result = h.read_long(&mut grid.width);
    let height = (result == OK).then(|| {
        result = h.read_long(&mut grid.height);
        grid.height
    });
    let players = (result == OK).then(|| {
        result = h.read_ulong(&mut grid.players);
        grid.players
    });
    h.apply(MapChange::Grid { width: grid.width, height, players }, sim_world);
    if result != OK {
        return result;
    }
    if h.remaining_bytes().is_some_and(|bytes| !grid.fits(bytes)) {
        return ee_base::fs::Error::EndOfFile.code();
    }
    h.create_map(grid, sim_world);
    let records = h.records(sim_world);
    let (size, height) = (records.size, records.grid.height);
    for (y, (left, right)) in diamond_rows(size, height).into_iter().enumerate() {
        for x in 0..size {
            h.load_tile([x, y as i32], x >= left && x < right.wrapping_add(1), sim_world);
        }
    }
    // the mesh's result joins the stream's status numbers
    h.load_mesh(sim_world).err().map_or(OK, ee_base::fs::Error::code)
}

/// `RTSMap::Save`: the width, height and player count, every tile there is (row-major), the mesh; the first error.
fn rts_save(h: &mut impl MapIo, sim_world: &crate::World) -> i32 {
    let GridHeader { width, height, players } = h.records(sim_world).grid;
    let mut result = h.write_long(width);
    if result == OK {
        result = h.write_long(height);
    }
    if result == OK {
        result = h.write_ulong(players);
    }
    if result != OK {
        return result;
    }
    let size = h.records(sim_world).size;
    // the tiles' and the mesh's results join the stream's status numbers
    (0..size)
        .flat_map(|y| (0..size).map(move |x| [x, y]))
        .try_for_each(|at| h.save_tile(at, sim_world))
        .and_then(|()| h.save_mesh(sim_world))
        .err()
        .map_or(OK, ee_base::fs::Error::code)
}

/// `EEMap::Load`: the base's part and the base terrain (an unknown one becomes the default), every valid tile
/// re-typed by its terrain table (a cliff or no table: the default terrain; from 0.204 a space tile is space; a
/// table's media loaded), the characteristics, the cliff terrain (up to 0.203 not saved: the first; later an unusable
/// one becomes the first), the region tables and cliffs. The result: up to 0.203 the characteristics' read, later
/// the cliff terrain's.
pub fn map_load(h: &mut impl MapIo, major: u32, minor: u32, sim_world: &mut crate::World) -> i32 {
    let old = major == 0 && minor <= 0xcb;
    let loaded = if rts_load(h, sim_world) == OK {
        let mut base = h.records(sim_world).base;
        let result = h.read_ulong(&mut base);
        h.apply(MapChange::Base(base), sim_world);
        result == OK
    } else {
        false
    };
    h.choose_default(loaded, sim_world);
    let size = h.records(sim_world).size;
    for x in 0..size {
        for y in 0..size {
            let at = [x, y];
            if !h.valid_tile(at, sim_world) {
                continue;
            }
            match h.select_terrain(at, sim_world) {
                Some(kind) if kind != TerrainType::CLIFF => {
                    let kind = if !old && h.space_tile(at, sim_world) { TerrainType::SPACE } else { kind };
                    h.set_terrain_type(at, kind, sim_world);
                    h.load_selected_terrain();
                }
                _ => h.apply_default(at, sim_world),
            }
        }
    }
    let mut settings = h.records(sim_world);
    let mut characteristics = settings.characteristics.bits();
    let mut result = h.read_ulong(&mut characteristics);
    let cliff = (!old).then(|| {
        result = h.read_ulong(&mut settings.cliff);
        settings.cliff
    });
    h.apply(MapChange::Settings { characteristics: MapCharacteristics::from_bits(characteristics), cliff }, sim_world);
    if old || !h.valid_cliff(settings.cliff) {
        let default = h.first_cliff();
        h.apply(MapChange::DefaultCliff(default), sim_world);
    }
    h.finish_load(sim_world);
    result
}

/// `EEMap::Save`: the base's part, the base terrain, the characteristics and the cliff terrain; the first error.
pub fn map_save(h: &mut impl MapIo, sim_world: &crate::World) -> i32 {
    let mut result = rts_save(h, sim_world);
    if result != OK {
        return result;
    }
    let MapRecords { base: terrain, characteristics: flags, cliff, .. } = h.records(sim_world);
    result = h.write_ulong(terrain);
    if result != OK {
        return result;
    }
    result = h.write_ulong(flags.bits());
    if result == OK {
        result = h.write_ulong(cliff);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::save_prim::Primitive;
    use std::collections::BTreeMap;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Created,
        LoadMesh,
        SaveMesh,
        Choose(bool),
        Assign(i32, i32, TerrainType),
        Media,
        Default(i32, i32),
        Finished,
    }
    #[derive(Default)]
    struct Map {
        words: Vec<i64>,
        at: usize,
        fail_read: Option<usize>,
        reads: usize,
        tiles: BTreeMap<(i32, i32), bool>,
        terrain: BTreeMap<(i32, i32), TerrainType>,
        space: Vec<(i32, i32)>,
        fail_tile: Option<(i32, i32)>,
        log: Vec<Event>,
        rts: EeUnitsRtsMapFields,
        fields: EeUnitsMapFields,
        cliff_valid: bool,
    }

    impl SaveIo for Map {
        fn transfer(&mut self, field: Primitive<'_>) -> i32 {
            match field {
                Primitive::ReadU32(_) | Primitive::ReadI32(_) => {
                    self.reads += 1;
                    if self.fail_read == Some(self.reads) {
                        return 3;
                    }
                    let word = self.words[self.at];
                    self.at += 1;
                    match field {
                        Primitive::ReadU32(v) => *v = word as u32,
                        Primitive::ReadI32(v) => *v = word as i32,
                        _ => unreachable!(),
                    }
                }
                Primitive::WriteU32(v) => self.words.push(i64::from(v)),
                Primitive::WriteI32(v) => self.words.push(i64::from(v)),
                _ => panic!("unexpected map field"),
            }
            0
        }
    }
    impl MapIo for Map {
        fn records(&self, _sim_world: &crate::World) -> MapRecords {
            MapRecords::capture(&self.rts, &self.fields)
        }
        fn apply(&mut self, change: MapChange, _sim_world: &mut crate::World) {
            change.apply(&mut self.rts, &mut self.fields)
        }
        fn create_map(&mut self, grid: GridHeader, sim_world: &mut crate::World) {
            assert_eq!(self.records(sim_world).grid, grid);
            self.rts.size = grid.width + grid.height;
            self.log.push(Event::Created);
        }
        fn load_tile(&mut self, [x, y]: [i32; 2], present: bool, _sim_world: &mut crate::World) {
            self.tiles.insert((x, y), present);
        }
        fn save_tile(&mut self, [x, y]: [i32; 2], _sim_world: &crate::World) -> ee_base::fs::Result<()> {
            if self.fail_tile == Some((x, y)) {
                return ee_base::fs::Error::check(3);
            }
            if self.valid_tile([x, y], _sim_world) {
                self.words.push(i64::from(x) * 100 + i64::from(y));
            }
            Ok(())
        }
        fn load_mesh(&mut self, _sim_world: &mut crate::World) -> ee_base::fs::Result<()> {
            self.log.push(Event::LoadMesh);
            Ok(())
        }
        fn save_mesh(&mut self, _sim_world: &crate::World) -> ee_base::fs::Result<()> {
            self.log.push(Event::SaveMesh);
            Ok(())
        }
        fn choose_default(&mut self, loaded: bool, _sim_world: &mut crate::World) {
            self.log.push(Event::Choose(loaded));
        }
        fn valid_tile(&self, [x, y]: [i32; 2], _sim_world: &crate::World) -> bool {
            self.tiles.get(&(x, y)) == Some(&true)
        }
        fn select_terrain(&mut self, [x, y]: [i32; 2], _sim_world: &crate::World) -> Option<TerrainType> {
            self.terrain.get(&(x, y)).copied()
        }
        fn space_tile(&self, [x, y]: [i32; 2], _sim_world: &crate::World) -> bool {
            self.space.contains(&(x, y))
        }
        fn set_terrain_type(&mut self, [x, y]: [i32; 2], terrain_type: TerrainType, _sim_world: &mut crate::World) {
            self.log.push(Event::Assign(x, y, terrain_type));
        }
        fn load_selected_terrain(&mut self) {
            self.log.push(Event::Media);
        }
        fn apply_default(&mut self, [x, y]: [i32; 2], _sim_world: &mut crate::World) {
            self.log.push(Event::Default(x, y));
        }
        fn valid_cliff(&self, _: u32) -> bool {
            self.cliff_valid
        }
        fn first_cliff(&self) -> u32 {
            77
        }
        fn finish_load(&mut self, _sim_world: &mut crate::World) {
            self.log.push(Event::Finished);
        }
    }
    #[test]
    fn header_failure_commits_only_the_attempted_fields() {
        let sim_world = &mut crate::World::new();
        for (fail_at, width, height) in [(1, 8, 9), (2, 3, 9), (3, 3, 4)] {
            let mut h = Map {
                rts: EeUnitsRtsMapFields { l195614: 8, l195610: 9, u19561c: 7, size: 17, ..Default::default() },
                fail_read: Some(fail_at),
                words: vec![3, 4, 6],
                ..Default::default()
            };
            assert_eq!(rts_load(&mut h, sim_world), 3);
            assert_eq!(h.reads, fail_at);
            assert_eq!(h.records(sim_world).grid, GridHeader { width, height, players: 7 });
            assert_eq!(h.rts.size, 17);
            assert!(h.log.is_empty());
        }
    }

    #[test]
    fn saving_stops_at_the_first_bad_tile_before_the_mesh() {
        let sim_world = &mut crate::World::new();
        let mut h = Map {
            rts: EeUnitsRtsMapFields { size: 2, ..Default::default() },
            fail_tile: Some((1, 0)),
            ..Default::default()
        };
        h.tiles.insert((0, 0), true);
        h.tiles.insert((0, 1), true);
        assert_eq!(map_save(&mut h, sim_world), 3);
        assert_eq!(h.words.len(), 4);
        assert!(h.log.is_empty());
    }

    #[test]
    fn failed_cliff_read_validates_the_existing_value_and_finishes() {
        let sim_world = &mut crate::World::new();
        for (cliff_valid, expected) in [(true, 42), (false, 77)] {
            let mut h = Map {
                words: vec![0, 0, 0, 5, 6],
                fail_read: Some(6),
                cliff_valid,
                fields: EeUnitsMapFields { u19565c: 42, ..Default::default() },
                ..Default::default()
            };
            assert_eq!(map_load(&mut h, 0, 0xcc, sim_world), 3);
            assert_eq!(h.fields.u19565c, expected);
            assert_eq!(h.log.last(), Some(&Event::Finished));
        }
    }

    #[test]
    fn a_map_must_fit_into_its_file() {
        let grid = |width, height, players| GridHeader { width, height, players };
        // each tile with room for four players
        assert!(grid(2, 2, 4).fits(8 * 16));
        assert!(!grid(2, 2, 4).fits(8 * 16 - 1));
        for bad in [
            grid(i32::MAX, i32::MAX, 4),
            grid(i32::MAX, 1, 4),
            grid(1, 1 << 20, 4),
            grid(2, 2, u32::MAX),
            grid(0, 4, 4),
            grid(-2, 4, 4),
        ] {
            assert!(!bad.fits(1 << 30), "{bad:?}");
        }
    }

    #[test]
    fn an_intact_map_of_any_shape_fits() {
        for (width, height) in
            [(1, 1), (1, 2), (2, 1), (1, 600), (600, 1), (3, 2), (42, 42), (150, 50), (20, 200), (220, 220)]
        {
            let size = width + height;
            let rows = diamond_rows(size, height).into_iter();
            let tiles: i32 =
                rows.map(|(left, right)| (0..size).filter(|&x| x >= left && x < right + 1).count() as i32).sum();
            let grid = GridHeader { width, height, players: 0 };
            assert!(grid.tiles() <= tiles as u64, "{width} x {height}: {tiles}");
            assert!(grid.fits(tiles as usize * 8), "{width} x {height}");
        }
    }

    #[test]
    fn the_diamond() {
        // a 3 x 2 map: size 5, rows from the height
        assert_eq!(diamond_rows(5, 2), vec![(1, 2), (0, 3), (0, 4), (1, 4), (2, 3)]);
        assert_eq!(diamond_rows(0, 2), vec![]);
    }

    #[test]
    fn save_then_load() {
        let sim_world = &mut crate::World::new();
        let mut h = Map {
            rts: EeUnitsRtsMapFields { l195614: 3, l195610: 2, size: 5, u19561c: 4, ..Default::default() },
            fields: EeUnitsMapFields {
                u195650: 6,
                map_characteristics: MapCharacteristics::from_bits(0x11),
                u19565c: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        for (y, (l, r)) in diamond_rows(5, 2).into_iter().enumerate() {
            for x in 0..5 {
                h.tiles.insert((x, y as i32), x >= l && x <= r);
            }
        }
        assert_eq!(map_save(&mut h, sim_world), 0);
        // width, height, players, 17 tiles row-major, (mesh), base terrain, characteristics, cliff
        assert_eq!(&h.words[..4], &[3, 2, 4, 100]);
        assert_eq!(h.words.len(), 3 + 17 + 3);
        assert_eq!(h.log, vec![Event::SaveMesh]);
        let tiles = h.tiles.clone();
        // the file without the tiles' own words (the tile loads read nothing here)
        let words: Vec<i64> = [&h.words[..3], &h.words[20..]].concat();
        let mut l = Map { words, cliff_valid: true, ..Default::default() };
        l.terrain.insert((1, 0), TerrainType::MUD);
        l.terrain.insert((2, 1), TerrainType::CLIFF);
        l.space.push((1, 0));
        assert_eq!(map_load(&mut l, 0, 0x110, sim_world), 0);
        assert_eq!(l.tiles, tiles);
        let back_rts = &l.rts;
        let back_map = &l.fields;
        assert_eq!((back_rts.l195614, back_rts.l195610, back_rts.u19561c, back_rts.size), (3, 2, 4, 5));
        assert_eq!(
            *back_map,
            EeUnitsMapFields {
                u195650: 6,
                map_characteristics: MapCharacteristics::from_bits(0x11),
                u19565c: 2,
                ..Default::default()
            }
        );
        // the valid tiles by column: (1, 0) space; (2, 1) a cliff: the default; the others no table: the default
        assert!(l.log.starts_with(&[Event::Created, Event::LoadMesh, Event::Choose(true)]));
        assert!(l.log.windows(2).any(|w| w == [Event::Assign(1, 0, TerrainType::SPACE), Event::Media]));
        assert_eq!(l.log.iter().filter(|e| matches!(e, Event::Default(..))).count(), 16);
        assert!(l.log.contains(&Event::Default(2, 1)));
        assert_eq!(l.log.last(), Some(&Event::Finished));
    }

    #[test]
    fn the_old_saves_and_failures() {
        let sim_world = &mut crate::World::new();
        // up to 0.203: no space tiles, no cliff terrain saved (the first), the characteristics' result
        let mut h = Map {
            words: vec![1, 1, 2, 9, 0x22],
            fields: EeUnitsMapFields { u19565c: 5, ..Default::default() },
            ..Default::default()
        };
        // a 1 x 1 map: size 2, the diamond's tiles (0,0),(1,0)? rows (0, 1), (0, 1)
        h.space.push((0, 0));
        h.terrain.insert((0, 0), TerrainType::MUD);
        assert_eq!(map_load(&mut h, 0, 0xcb, sim_world), 0);
        assert_eq!((h.fields.u195650, h.fields.map_characteristics.bits(), h.fields.u19565c), (9, 0x22, 77));
        assert!(h.log.contains(&Event::Assign(0, 0, TerrainType::MUD)));
        // later: an unusable cliff terrain becomes the first; the cliff read's result is the load's
        let mut h = Map { words: vec![1, 1, 2, 9, 0x22, 40], ..Default::default() };
        assert_eq!(map_load(&mut h, 0, 0xcc, sim_world), 0);
        assert_eq!(h.fields.u19565c, 77);
        // a failed base read: the default picked as not loaded, the tiles still re-typed, the reads go on
        let mut h = Map { words: vec![1, 1, 2, 0x22, 3], fail_read: Some(4), cliff_valid: true, ..Default::default() };
        assert_eq!(map_load(&mut h, 0, 0x110, sim_world), 0);
        assert!(h.log.contains(&Event::Choose(false)));
        assert_eq!((h.fields.map_characteristics.bits(), h.fields.u19565c), (0x22, 3));
        // a failed width read: nothing made
        let mut h = Map { words: vec![], fail_read: Some(1), ..Default::default() };
        assert_eq!(rts_load(&mut h, sim_world), 3);
        assert!(h.log.is_empty());
    }
}

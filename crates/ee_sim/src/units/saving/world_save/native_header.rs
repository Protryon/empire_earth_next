//! Raw match options and chunk directory of current native saves. Engine
//! choices and resource levels are saved values, prior to any remapping
//! against the receiving game's content catalog.
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::{
    app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields},
    ids::PlayerId,
    units::save_prim::NativeFields,
};
use ee_data::saved_rows::Rows;

pub struct NativeHeader {
    pub version: SaveVersion,
    pub slots: [EeAppOptionsPlayerFields; 16],
    pub options: EeAppOptionsFields,
    pub maximum: usize,
    pub tags: Vec<i32>,
    pub checksum: u32,
    /// File ids for the numbered rows, empty in saves older than 0.294.
    pub rows: Rows,
}

impl NativeHeader {
    /// The standalone loader needs a terrain type for every tile. Later
    /// file layouts may add fields that it cannot skip.
    pub(super) fn supports(version: SaveVersion) -> bool {
        version.has(SaveFeature::TileTypes) && version <= SaveVersion::CURRENT
    }

    /// A saved id has to resolve to the same row in this game's tables.
    /// Extra rows are harmless. Check this before reconstructing any players.
    pub fn check_rows(&self, current: &Rows) -> Result<(), &'static str> {
        // As in the game, a missing mod can explain a row mismatch. The
        // names alone do not make an otherwise compatible table invalid.
        if self.rows.misplaced(current).is_empty() {
            Ok(())
        } else if self.rows.missing_mods(current).is_empty() {
            Err("incompatible native save rows")
        } else {
            Err("missing native save mods")
        }
    }

    /// Read after the outer file length. Advances to the first chunk only
    /// after every option, tag, media string and row id has been consumed.
    pub fn read(bytes: &mut &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        file.text()?; // name
        file.text()?; // description
        let version = SaveVersion::new(file.number()?, file.number()?);
        if !Self::supports(version) {
            return Err("unsupported native header version");
        }
        file.text()?; // player names
        file.text()?; // date
        file.number()?; // l4e4
        let mut slots = [EeAppOptionsPlayerFields::default(); 16];
        for slot in &mut slots {
            let kind = file.number()?;
            file.text()?;
            *slot = EeAppOptionsPlayerFields {
                kind,
                loaded_type: kind as i32,
                ping: f32::from_bits(file.number()?),
                slot: file.number()?,
                color: file.number()?,
                team: file.number()?,
                starting_citizens: file.number()?,
                is_local: file.flag()?,
                is_ready: file.flag()?,
                b36: file.flag()?,
                engine: crate::ai::seat::ComputerEngine::from_number(file.number()?),
                computer_difficulty: None,
            };
        }
        let mut options = EeAppOptionsFields {
            game_speed: file.number()?,
            load_type: file.number()?,
            variant: file.number()?,
            map_size: file.number()?,
            epoch_start: file.number()? as i32,
            epoch_end: file.number()? as i32,
            resources: file.number()?,
            unit_limit: file.number()?,
            wonders_for_victory: file.number()?,
            difficulty: file.number()?,
            victory: file.flag()?,
            lock_teams: file.flag()?,
            lock_speed: file.flag()?,
            reveal_map: file.flag()?,
            cheat_codes: file.flag()?,
            record_games: file.flag()?,
            allow_custom_civs: file.flag()?,
            is_multiplayer: file.flag()?,
            b407: true,
            ..Default::default()
        };
        file.text()?; // campaign
        file.text()?; // scenario
        options.campaign_checksum = file.number()?;
        options.is_scenario_game = file.flag()?;
        file.text()?; // map name
        if version.has(SaveFeature::LockDifficulty) {
            options.lock_difficulty = file.flag()?;
        }
        let maximum = file.number()? as usize;
        if !(1..=PlayerId::MAX_SLOTS).contains(&maximum) {
            return Err("invalid player limit");
        }
        let mut tags = Vec::new();
        for _ in 0..file.number()? {
            tags.push(file.number()? as i32);
        }
        if tags.contains(&0)
            || [1, 2, 3, 4, 5, 6, 7, 10, 11].iter().any(|tag| tags.iter().filter(|t| *t == tag).count() != 1)
        {
            return Err("invalid native chunk directory");
        }
        for _ in 0..7 {
            file.text()?;
        }
        let checksum = file.number()?;
        let rows = if version.has(SaveFeature::Rows) {
            let text = file.text()?;
            if text.contains(&0) {
                return Err("embedded zero in native save rows");
            }
            std::str::from_utf8(text).ok().and_then(Rows::from_text).ok_or("invalid native save rows")?
        } else {
            Rows::default()
        };
        *bytes = file.0;
        Ok(Self { version, slots, options, maximum, tags, checksum, rows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_native_layouts_with_a_complete_terrain_grid_are_supported() {
        for minor in 0..=SaveVersion::CURRENT.minor {
            assert_eq!(NativeHeader::supports(SaveVersion::minor(minor)), minor >= 283);
        }
        for version in [
            SaveVersion::minor(282),
            SaveVersion::minor(SaveVersion::CURRENT.minor + 1),
            SaveVersion::new(1, 0),
            SaveVersion::new(u32::MAX, u32::MAX),
        ] {
            let mut data = Vec::new();
            for _ in 0..2 {
                data.extend(1u32.to_le_bytes());
                data.push(0);
            }
            data.extend(version.major.to_le_bytes());
            data.extend(version.minor.to_le_bytes());
            let mut input = data.as_slice();
            assert_eq!(NativeHeader::read(&mut input).err(), Some("unsupported native header version"));
            assert_eq!(input, data);
        }
    }

    fn text(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend((bytes.len() as u32 + 1).to_le_bytes());
        out.extend(bytes);
        out.push(0);
    }

    fn sample() -> (Vec<u8>, usize, usize) {
        let mut data = Vec::new();
        // A possible chunk header inside text must not end the directory.
        text(&mut data, &[0, 0, 0, 0, 27, 1, 0, 0, 1, 0, 0, 0]);
        text(&mut data, b"description");
        let version_start = data.len();
        data.extend([0u32, 283].into_iter().flat_map(u32::to_le_bytes));
        text(&mut data, b"names");
        text(&mut data, b"date");
        data.extend(0u32.to_le_bytes());
        for slot in 0..16u32 {
            data.extend(2u32.to_le_bytes());
            text(&mut data, b"computer");
            data.extend([0, slot, 0, 0, 5].into_iter().flat_map(u32::to_le_bytes));
            data.extend([0, 1, 0]);
            data.extend(7u32.to_le_bytes());
        }
        data.extend([3u32, 0, 1, 2, 0, 14, 3, 1200, 0, 2].into_iter().flat_map(u32::to_le_bytes));
        data.extend([1, 0, 0, 0, 1, 0, 1, 0]);
        text(&mut data, b"");
        text(&mut data, b"");
        data.extend([0; 5]);
        text(&mut data, b"map");
        let after_map = data.len();
        data.extend([4u32, 9, 1, 2, 3, 4, 5, 6, 7, 10, 11].into_iter().flat_map(u32::to_le_bytes));
        for _ in 0..7 {
            text(&mut data, b"sound");
        }
        data.extend(77u32.to_le_bytes());
        (data, version_start, after_map)
    }

    fn with_rows(minor: u32, rows: &[u8]) -> Vec<u8> {
        let (mut data, start, map) = sample();
        data[start + 4..start + 8].copy_from_slice(&minor.to_le_bytes());
        data.insert(map, 1);
        if minor >= 294 {
            text(&mut data, rows);
        }
        data
    }

    #[test]
    fn rows_between_the_checksum_and_the_first_chunk_start_at_294() {
        let table = "+tools 1\ndbobjects\n 32 citizen\n";
        for minor in [293, 294, 303, 304] {
            let mut data = with_rows(minor, table.as_bytes());
            let first_chunk = [0u32.to_le_bytes(), minor.to_le_bytes(), 1u32.to_le_bytes()].concat();
            data.extend(&first_chunk);
            let mut input = data.as_slice();
            let header = NativeHeader::read(&mut input).unwrap();
            assert_eq!(input, first_chunk, "0.{minor}");
            assert_eq!(header.checksum, 77);
            let expected = if minor < 294 { "" } else { table };
            assert_eq!(header.rows.to_text(), expected);
            let more = Rows::from_text("+tools 1\ndbobjects\n 32 citizen\n 33 farm\n").unwrap();
            assert_eq!(header.check_rows(&more), Ok(()));
            let same_ids = Rows::from_text("dbobjects\n 32 citizen\n").unwrap();
            assert_eq!(header.check_rows(&same_ids), Ok(()));
            if minor >= 294 {
                let moved = Rows::from_text("+tools 1\ndbobjects\n 33 citizen\n").unwrap();
                assert_eq!(header.check_rows(&moved), Err("incompatible native save rows"));
                assert_eq!(header.check_rows(&Rows::default()), Err("missing native save mods"));
            }
        }
    }

    #[test]
    fn invalid_or_truncated_rows_leave_the_caller_at_the_header() {
        let good = with_rows(294, b"dbobjects\n 32 citizen\n");
        for len in with_rows(294, b"").len() - 5..good.len() {
            let mut input = &good[..len];
            assert!(NativeHeader::read(&mut input).is_err(), "length {len}");
            assert_eq!(input, &good[..len]);
        }
        for bad in [b" 1 unit\n".as_slice(), b"dbobjects\n x unit", b"db\0objects", b"dbobjects\n 1 \xff"] {
            let data = with_rows(294, bad);
            let mut input = data.as_slice();
            assert!(NativeHeader::read(&mut input).is_err());
            assert_eq!(input, data);
        }
        let empty = with_rows(294, b"");
        let mut input = empty.as_slice();
        assert_eq!(NativeHeader::read(&mut input).unwrap().rows, Rows::default());
        assert!(input.is_empty());
    }

    #[test]
    fn saved_options_and_media_determine_the_first_chunk_boundary() {
        let (mut data, version_start, after_map) = sample();
        let mut truncated = &data[..data.len() - 1];
        assert!(NativeHeader::read(&mut truncated).is_err());
        assert_eq!(truncated.len(), data.len() - 1);
        data.extend(b"chunks");
        let mut input = data.as_slice();
        let header = NativeHeader::read(&mut input).unwrap();
        assert_eq!(input, b"chunks");
        assert_eq!(header.version, SaveVersion::minor(283));
        assert_eq!(header.options.unit_limit, 1200);
        assert_eq!(header.slots[15].slot, 15);
        assert_eq!(header.slots[15].engine.number(), 7);
        assert_eq!(header.checksum, 77);
        assert!(!header.options.lock_difficulty);

        data[version_start + 4..version_start + 8].copy_from_slice(&287u32.to_le_bytes());
        data.insert(after_map, 1);
        let mut input = data.as_slice();
        let header = NativeHeader::read(&mut input).unwrap();
        assert!(header.options.lock_difficulty);
        assert_eq!(header.maximum, 4);
        assert_eq!(header.checksum, 77);
        assert_eq!(input, b"chunks");
    }
}

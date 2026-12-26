//! Raw match options and chunk directory of current native saves. Engine
//! choices and resource levels are saved values, prior to any remapping
//! against the receiving game's content catalog.
use crate::{
    app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields},
    ids::PlayerId,
    save_versions,
    units::save_prim::NativeFields,
};
use ee_data::saved_rows::Rows;

pub struct NativeHeader {
    pub version: (u32, u32),
    pub slots: [EeAppOptionsPlayerFields; 16],
    pub options: EeAppOptionsFields,
    pub maximum: usize,
    pub tags: Vec<i32>,
    pub checksum: u32,
    /// Row numbers in the file refer to these IDs. Earlier saves have no directory.
    pub rows: Rows,
}

impl NativeHeader {
    pub(super) fn check_rows(&self, installed: &Rows) -> Result<(), &'static str> {
        if !self.rows.missing_mods(installed).is_empty() {
            return Err("missing native save mod");
        }
        if !self.rows.misplaced(installed).is_empty() {
            return Err("native save row IDs do not match the installed tables");
        }
        Ok(())
    }

    /// Read after the outer file length. Advances to the first chunk only
    /// after every option, tag and media string has been consumed.
    pub fn read(bytes: &mut &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        file.text()?; // name
        file.text()?; // description
        let version = (file.number()?, file.number()?);
        if !((0, 283)..=save_versions::CURRENT).contains(&version) {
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
        if save_versions::EESaveHasLockDifficulty(version.0, version.1) {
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
        let rows = if save_versions::EESaveHasRows(version.0, version.1) {
            let text = std::str::from_utf8(file.text()?).map_err(|_| "invalid native row directory")?;
            Rows::from_text(text).ok_or("invalid native row directory")?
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
    fn saved_options_and_media_determine_the_first_chunk_boundary() {
        fn text(out: &mut Vec<u8>, bytes: &[u8]) {
            out.extend((bytes.len() as u32 + 1).to_le_bytes());
            out.extend(bytes);
            out.push(0);
        }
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
        let mut truncated = &data[..data.len() - 1];
        assert!(NativeHeader::read(&mut truncated).is_err());
        assert_eq!(truncated.len(), data.len() - 1);
        data.extend(b"chunks");
        let mut input = data.as_slice();
        let header = NativeHeader::read(&mut input).unwrap();
        assert_eq!(input, b"chunks");
        assert_eq!(header.version, (0, 283));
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
        assert!(header.check_rows(&Rows::default()).is_ok());

        data[version_start + 4..version_start + 8].copy_from_slice(&294u32.to_le_bytes());
        data.truncate(data.len() - b"chunks".len());
        let prefix = data.len();
        for bad in [&b" 32 citizen\n"[..], &[0xff]] {
            data.truncate(prefix);
            text(&mut data, bad);
            let mut input = data.as_slice();
            assert_eq!(NativeHeader::read(&mut input).err(), Some("invalid native row directory"));
            assert_eq!(input, data);
        }
        data.truncate(prefix);
        text(&mut data, b"dbobjects\n 32 citizen\n");
        data.extend(b"chunks");
        let mut input = data.as_slice();
        let header = NativeHeader::read(&mut input).unwrap();
        assert_eq!(input, b"chunks");
        let installed = Rows::from_text("dbobjects\n 32 citizen\n 33 other\n").unwrap();
        assert!(header.check_rows(&installed).is_ok());
        let shifted = Rows::from_text("dbobjects\n 33 citizen\n").unwrap();
        assert!(header.check_rows(&shifted).is_err());
    }
}

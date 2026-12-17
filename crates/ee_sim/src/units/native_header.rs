//! Raw match options and chunk directory of current native saves. Engine
//! choices and resource levels are saved values, prior to any remapping
//! against the receiving game's content catalog.
use crate::{
    app::options_fields::{EeAppOptionsFields, EeAppOptionsPlayerFields},
    ids::PlayerId,
    save_versions,
    units::save_prim::NativeFields,
};

pub struct NativeHeader {
    pub version: (u32, u32),
    pub slots: [EeAppOptionsPlayerFields; 16],
    pub options: EeAppOptionsFields,
    pub maximum: usize,
    pub tags: Vec<i32>,
    pub checksum: u32,
}

struct Header<'a> {
    fields: NativeFields<'a>,
}

impl Header<'_> {
    fn number(&mut self) -> Result<u32, &'static str> {
        self.fields.take().map(u32::from_le_bytes).ok_or("truncated native header")
    }
    fn flag(&mut self) -> Result<bool, &'static str> {
        match self.fields.take() {
            Some([0]) => Ok(false),
            Some([1]) => Ok(true),
            _ => Err("invalid option flag"),
        }
    }
    fn text(&mut self) -> Result<(), &'static str> {
        let len = self.number()? as usize;
        let (value, tail) = self.fields.0.split_at_checked(len).ok_or("truncated header string")?;
        if value.last() != Some(&0) {
            return Err("unterminated header string");
        }
        self.fields.0 = tail;
        Ok(())
    }
}

impl NativeHeader {
    /// Read after the outer file length. Advances to the first chunk only
    /// after every option, tag and media string has been consumed.
    pub fn read(bytes: &mut &[u8]) -> Result<Self, &'static str> {
        let mut file = Header { fields: NativeFields(*bytes) };
        file.text()?; // name
        file.text()?; // description
        let version = (file.number()?, file.number()?);
        if !((0, 283)..=save_versions::CURRENT).contains(&version) {
            return Err("unsupported native header version");
        }
        file.text()?; // player names
        file.text()?; // date
        file.number()?; // mL4E4
        let mut slots = [EeAppOptionsPlayerFields::default(); 16];
        for slot in &mut slots {
            let kind = file.number()?;
            file.text()?;
            *slot = EeAppOptionsPlayerFields {
                mType: kind,
                mLoadedType: kind as i32,
                mPing: f32::from_bits(file.number()?),
                mSlot: file.number()?,
                mColor: file.number()?,
                mTeam: file.number()?,
                mStartingCitizens: file.number()?,
                mIsLocal: file.flag()?,
                mIsReady: file.flag()?,
                mB36: file.flag()?,
                mEngine: file.number()?,
                mTransferID: 0,
            };
        }
        let mut options = EeAppOptionsFields {
            mGameSpeed: file.number()?,
            mLoadType: file.number()?,
            mVariant: file.number()?,
            mMapSize: file.number()?,
            mEpochStart: file.number()? as i32,
            mEpochEnd: file.number()? as i32,
            mResources: file.number()?,
            mUnitLimit: file.number()?,
            mWondersForVictory: file.number()?,
            mDifficulty: file.number()?,
            mVictory: file.flag()?,
            mLockTeams: file.flag()?,
            mLockSpeed: file.flag()?,
            mRevealMap: file.flag()?,
            mCheatCodes: file.flag()?,
            mRecordGames: file.flag()?,
            mAllowCustomCivs: file.flag()?,
            mIsMultiplayer: file.flag()?,
            mB407: true,
            ..Default::default()
        };
        file.text()?; // campaign
        file.text()?; // scenario
        options.mCampaignChecksum = file.number()?;
        options.mIsScenarioGame = file.flag()?;
        file.text()?; // map name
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
        *bytes = file.fields.0;
        Ok(Self { version, slots, options, maximum, tags, checksum })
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
        assert_eq!(header.options.mUnitLimit, 1200);
        assert_eq!(header.slots[15].mSlot, 15);
        assert_eq!(header.slots[15].mEngine, 7);
        assert_eq!(header.checksum, 77);
    }
}

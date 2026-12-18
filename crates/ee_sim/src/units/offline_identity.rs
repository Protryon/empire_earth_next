//! An unallocated name ignores future assignments. Encode allocation even
//! for empty strings. Live histories retain each series' own keep flag,
//! including changes that the native game's load codec discards.
use super::super::sections::put_bytes;
use super::{flag, Player, Reader};
use crate::{
    units::{
        player_objects::CivilizationFile,
        player_stats::{EeUnitsPlayerStats, EeUnitsStatPoint, EE_UNITS_STATS_SERIES},
    },
    wide_text::WideText,
};
use ee_base::math::types::GeColor;

#[derive(Clone, Debug, PartialEq)]
pub struct SeatIdentity {
    pub name: WideText,
    pub human_name: WideText,
    pub civilization_file: CivilizationFile,
    pub save_visibility: bool,
    pub color: GeColor,
    pub shade: GeColor,
    pub statistics_name: WideText,
    pub end_time: u32,
    pub statistics: EeUnitsPlayerStats,
}

impl Default for SeatIdentity {
    fn default() -> Self {
        let white = GeColor { red: 1., green: 1., blue: 1. };
        Self {
            name: WideText::null(),
            human_name: WideText::null(),
            civilization_file: CivilizationFile::default(),
            save_visibility: false,
            color: white,
            shade: white,
            statistics_name: WideText::null(),
            end_time: 0,
            statistics: EeUnitsPlayerStats::default(),
        }
    }
}

impl SeatIdentity {
    pub(super) fn capture(player: &Player) -> Self {
        Self {
            name: player.names.mName.clone(),
            human_name: player.names.mHumanName.clone(),
            civilization_file: player.names.mCivilizationFile.clone(),
            save_visibility: player.rts.mSaveVisMap,
            color: player.objects.mColor,
            shade: player.objects.mShadeColor,
            statistics_name: player.statistics.mName.clone(),
            end_time: player.statistics.mEndTime,
            statistics: player.stats_store.as_ref().clone(),
        }
    }

    pub(super) fn install(&self, player: &mut Player) {
        player.names.mName.clone_from(&self.name);
        player.names.mHumanName.clone_from(&self.human_name);
        player.names.mCivilizationFile.clone_from(&self.civilization_file);
        player.rts.mSaveVisMap = self.save_visibility;
        player.objects.mColor = self.color;
        player.objects.mShadeColor = self.shade;
        player.statistics.mName.clone_from(&self.statistics_name);
        player.statistics.mEndTime = self.end_time;
        player.stats_store.as_mut().clone_from(&self.statistics);
    }

    pub(super) fn validate(&self) -> Result<(), &'static str> {
        for c in [self.color, self.shade] {
            if ![c.red, c.green, c.blue].into_iter().all(f32::is_finite) {
                return Err("nonfinite seat color");
            }
        }
        if self.statistics.series.len() != EE_UNITS_STATS_SERIES {
            return Err("invalid seat statistics count");
        }
        Ok(())
    }

    pub(super) fn write(&self, out: &mut Vec<u8>, initial: &Self) -> Result<(), &'static str> {
        out.push(self.save_visibility.into());
        for c in [self.color, self.shade] {
            for channel in [c.red, c.green, c.blue] {
                out.extend(channel.to_le_bytes());
            }
        }
        for text in [&self.name, &self.human_name, &self.statistics_name] {
            out.push(u8::from(!text.is_null()));
            if !text.is_null() {
                put_bytes(out, text.bytes())?;
            }
        }
        let file = self.civilization_file.bytes();
        out.push(u8::from(file.is_some()));
        if let Some(bytes) = file {
            put_bytes(out, bytes)?;
        }
        out.extend(self.end_time.to_le_bytes());
        // A default seat has 31 one-point series. Omit unchanged series.
        let mut mask = 0u32;
        for (i, series) in self.statistics.series.iter().enumerate() {
            if series != &initial.statistics.series[i] {
                mask |= 1 << i;
            }
        }
        out.extend(mask.to_le_bytes());
        for (i, series) in self.statistics.series.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            out.extend(series.max.to_le_bytes());
            out.push(series.keep.into());
            let count = u32::try_from(series.points.len()).map_err(|_| "too many statistics points")?;
            out.extend(count.to_le_bytes());
            for point in &series.points {
                out.extend(point.value.to_le_bytes());
                out.extend(point.time.to_le_bytes());
            }
        }
        Ok(())
    }

    pub(super) fn read(input: &mut Reader<'_>) -> Result<Self, &'static str> {
        let mut saved = Self { save_visibility: flag(input)?, ..Self::default() };
        for c in [&mut saved.color, &mut saved.shade] {
            c.red = f32::from_le_bytes(input.read()?);
            c.green = f32::from_le_bytes(input.read()?);
            c.blue = f32::from_le_bytes(input.read()?);
        }
        for text in [&mut saved.name, &mut saved.human_name, &mut saved.statistics_name] {
            if flag(input)? {
                *text = WideText::from_bytes(name_bytes(input)?);
            }
        }
        if flag(input)? {
            saved.civilization_file = CivilizationFile::allocated();
            saved.civilization_file.assign_bytes(name_bytes(input)?);
        }
        saved.end_time = u32::from_le_bytes(input.read()?);
        let mask = u32::from_le_bytes(input.read()?);
        if mask >> EE_UNITS_STATS_SERIES != 0 {
            return Err("unknown seat statistics series");
        }
        for (i, series) in saved.statistics.series.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            series.max = u32::from_le_bytes(input.read()?);
            series.keep = flag(input)?;
            let count = u32::from_le_bytes(input.read()?) as usize;
            if count > input.0.len() / 8 {
                return Err("truncated seat statistics");
            }
            series.points.clear();
            for _ in 0..count {
                series.points.push(EeUnitsStatPoint {
                    value: u32::from_le_bytes(input.read()?),
                    time: u32::from_le_bytes(input.read()?),
                });
            }
        }
        Ok(saved)
    }
}

fn name_bytes<'a>(input: &mut Reader<'a>) -> Result<&'a [u8], &'static str> {
    let bytes = input.bytes()?;
    if bytes.contains(&0) {
        return Err("embedded NUL in seat text");
    }
    Ok(bytes)
}

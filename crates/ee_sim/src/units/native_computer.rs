//! Stage the computer extension of a native player without creating a VM,
//! binding saved unit IDs, rebasing timers or running any script. The
//! destination must still resolve the named engine against its manifest.
use crate::{
    ai::{manifest, next_save, next_value, units_state::UnitsState},
    cp::{
        fields::EeCpFields,
        file::{SaveFile, FAILED, OK},
        lists::CpCenter,
        resource_center,
        save::{self, EeCpLoaded, Sections},
    },
    units::save_prim::NativeFields,
};

pub struct NativeComputer {
    /// Only fields serialized by EEComputerPlayer should be applied during
    /// installation. Other fields come from the destination's AI definitions.
    pub fields: EeCpFields,
    pub town: [i32; 2],
    pub centers: Vec<CpCenter>,
    pub running: EeCpLoaded,
    /// None denotes the legacy classic controller, distinct from AI "none".
    pub engine: Option<Vec<u8>>,
    pub strategy: Option<next_save::NextSave>,
    pub strategy_len: usize,
    pub units: Option<UnitsState>,
}

struct Pending {
    minor: u32,
    town: [i32; 2],
    centers: Vec<CpCenter>,
}

impl Sections for Pending {
    fn load_placement(&mut self, file: &mut SaveFile) -> i32 {
        save::town_section(file, &mut self.town, true)
    }

    fn town_tile(&self) -> [i32; 2] {
        self.town
    }
    fn set_town_tile(&mut self, town: [i32; 2]) {
        self.town = town;
    }

    fn load_center(&mut self, file: &mut SaveFile) -> i32 {
        let mut center = CpCenter::default();
        let result = resource_center::load_into(file, self.minor, &mut center);
        if result == OK {
            self.centers.push(center);
        }
        result
    }

    fn save_placement(&mut self, file: &mut SaveFile) -> i32 {
        save::town_section(file, &mut self.town, false)
    }
    fn save_center(&mut self, _: &mut SaveFile, _: usize) -> i32 {
        // Saving centres requires resolved live units, unavailable in staging.
        FAILED
    }
}

fn block<'a>(file: &mut NativeFields<'a>, limit: usize) -> Result<&'a [u8], &'static str> {
    let len = file.number()? as usize;
    if len > limit {
        return Err("oversized AI block");
    }
    let (data, rest) = file.0.split_at_checked(len).ok_or("truncated AI block")?;
    file.0 = rest;
    Ok(data)
}

impl NativeComputer {
    /// Start immediately after NativePlayerState for a computer. On success
    /// the cursor is at the next player's controller or the end of the chunk.
    pub fn read(bytes: &mut &[u8], version: (u32, u32)) -> Result<Self, &'static str> {
        if !((0, 283)..=crate::save_versions::CURRENT).contains(&version) {
            return Err("unsupported computer version");
        }
        let mut file = NativeFields(bytes);
        let (major, minor) = version;
        let mut pending = Pending { minor, town: [0; 2], centers: Vec::new() };
        let mut fields = EeCpFields { mLists: Some(Default::default()), ..Default::default() };
        let mut running = EeCpLoaded::default();
        if save::load(&mut pending, &mut SaveFile::new(&mut file), &mut fields, major, minor, OK, &mut running) != OK {
            return Err("invalid computer player state");
        }
        let engine = if file.flag()? {
            let id = block(&mut file, 64)?;
            if !manifest::id_ok(id) {
                return Err("invalid saved AI identifier");
            }
            Some(id.to_vec())
        } else {
            None
        };
        const STATE_LIMIT: usize = 64 << 20;
        let strategy = block(&mut file, STATE_LIMIT)?;
        let strategy_len = strategy.len();
        let strategy = if strategy.is_empty() {
            None
        } else {
            Some(next_save::decode(strategy, next_value::MAX_ORDERS).ok_or("invalid saved AI strategy")?)
        };
        let units = block(&mut file, STATE_LIMIT)?;
        let units = if units.is_empty() {
            None
        } else {
            let mut state = UnitsState::default();
            if !state.load(units) {
                return Err("invalid saved AI unit state");
            }
            Some(state)
        };
        *bytes = file.0;
        Ok(Self {
            fields,
            town: pending.town,
            centers: pending.centers,
            running,
            engine,
            strategy,
            strategy_len,
            units,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cp::file::test_file;

    #[test]
    fn oversized_resource_count_is_rejected_before_iteration() {
        let bytes = u32::MAX.to_le_bytes();
        let mut pending = Pending { minor: 283, town: [0; 2], centers: vec![] };
        assert_ne!(pending.load_center(&mut SaveFile::new(&mut NativeFields(&bytes))), OK);
        assert!(pending.centers.is_empty());
    }

    #[test]
    fn controller_uses_live_timer_offsets_and_rejects_truncated_or_oversized_extensions() {
        let mut bytes = test_file::Bytes::default();
        let mut fields = EeCpFields {
            mLists: Some(Default::default()),
            mNextAttackTime: 250,
            mNextExpansionTime: 500,
            ..Default::default()
        };
        fields.lists_mut().history.push((42, 7));
        let mut pending = Pending { minor: 283, town: [32, -5], centers: vec![] };
        assert_eq!(save::save(&mut pending, &mut test_file::file(&mut bytes), &fields, 0, 283, 150, OK), OK);
        let mut data = bytes.data;
        data.extend([1, 4, 0, 0, 0]);
        data.extend(b"boom");
        let end = data.len();
        data.extend([0; 8]);
        data.push(99);
        let mut input = data.as_slice();
        let ai = NativeComputer::read(&mut input, (0, 283)).unwrap();
        assert_eq!(input, &[99]);
        assert_eq!(ai.fields.lists().history, [(42, 7)]);
        assert_eq!(ai.town, [32, -5]);
        assert_eq!(ai.engine.as_deref(), Some(b"boom".as_slice()));
        assert_eq!((ai.fields.mNextAttackTime, ai.fields.mNextExpansionTime), (100, 350));
        assert!(ai.strategy.is_none() && ai.units.is_none());
        for len in [3, u32::MAX] {
            data[end..end + 4].copy_from_slice(&len.to_le_bytes());
            let mut input = data.as_slice();
            assert!(NativeComputer::read(&mut input, (0, 283)).is_err());
            assert_eq!(input, data.as_slice());
        }
    }
}

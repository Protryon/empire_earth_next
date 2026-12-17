//! Validate current saved technology IDs and epoch counters before any
//! catalog is published. Each compiled epoch owns a row and a node list,
//! and every row in turn carries a class list.
use crate::{
    tech::nodes::{EeTechTreeRecord, EeTechTreeSaved},
    units::save_prim::NativeFields,
};
use std::collections::BTreeSet;

pub struct NativeTechnologies {
    epochs: i32,
    ids: BTreeSet<i32>,
}

fn read_id(file: &mut NativeFields<'_>) -> Result<i32, &'static str> {
    let bytes = file.take::<{ std::mem::size_of::<EeTechTreeRecord>() }>().ok_or("short technology record")?;
    let row = EeTechTreeRecord::from_db_bytes(&bytes);
    for _ in 0..file.number()? {
        file.number()?;
    }
    Ok(row.mID)
}

impl NativeTechnologies {
    /// Consume the dbtechtree stream compiled by the same content reader
    /// as dbobjects. IDs below 1000 are reserved for the epochs.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let mut ids = BTreeSet::new();
        let mut epochs = 0;
        while !file.0.is_empty() {
            let nodes = file.number()?;
            if epochs >= 1000 || read_id(&mut file)? != epochs {
                return Err("invalid technology epoch");
            }
            ids.insert(epochs);
            epochs += 1;
            for _ in 0..nodes {
                let id = read_id(&mut file)?;
                // The compiler emits unoccupied slots too. As in load_epoch
                // only node IDs starting at 1000 enter the technology index.
                if id >= 1000 && !ids.insert(id) {
                    return Err("duplicate technology node");
                }
            }
        }
        if epochs == 0 {
            return Err("missing technology epochs");
        }
        Ok(Self { epochs, ids })
    }

    pub fn epochs(&self) -> i32 {
        self.epochs
    }
}

/// Research flags and counters in the same pending form as tree_load.
/// They are not applied until the player's linked technology tree exists.
pub struct NativeResearch {
    pub before_wonders: i32,
    pub current: i32,
    pub start: i32,
    pub end: i32,
    pub saved: EeTechTreeSaved,
}

impl NativeResearch {
    pub fn read(bytes: &mut &[u8], catalog: &NativeTechnologies) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let epochs = file.number()? as i32;
        if epochs != catalog.epochs {
            return Err("technology epoch count mismatch");
        }
        let before_wonders = file.number()? as i32;
        let mut saved = EeTechTreeSaved::default();
        let mut seen = BTreeSet::new();
        for _ in 0..file.number()? {
            let id = file.number()? as i32;
            if !catalog.ids.contains(&id) || !seen.insert(id) {
                return Err("unknown or duplicate saved technology");
            }
            if file.flag()? {
                saved.researched.push(id)
            }
            if file.flag()? {
                saved.obsolete.push(id)
            }
            if file.flag()? {
                saved.editor_obsoleted.push(id)
            }
        }
        let current = file.number()? as i32;
        let start = file.number()? as i32;
        let end = file.number()? as i32;
        if start < 0 || current < start || current > end || end >= epochs {
            return Err("invalid saved epoch range");
        }
        for index in 0..epochs {
            saved.sols.push((index, file.number()? as i32));
        }
        // The live loader prepends the researched epochs even if the
        // current epoch also occurred in the saved ID list.
        saved.researched.splice(..0, 0..=current);
        *bytes = file.0;
        Ok(Self { before_wonders, current, start, end, saved })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(data: &mut Vec<u8>, id: i32) {
        let mut row = [0; std::mem::size_of::<EeTechTreeRecord>()];
        let at = std::mem::offset_of!(EeTechTreeRecord, mID);
        row[at..at + 4].copy_from_slice(&id.to_le_bytes());
        data.extend(row);
        data.extend(1u32.to_le_bytes());
        data.extend(88u32.to_le_bytes());
    }
    #[test]
    fn epochs_and_saved_flags_bind_to_the_matching_database_only() {
        let mut table = 1u32.to_le_bytes().to_vec();
        row(&mut table, 0);
        row(&mut table, 1055);
        assert!(NativeTechnologies::decode(&table[..table.len() - 1]).is_err());
        let catalog = NativeTechnologies::decode(&table).unwrap();
        let mut data: Vec<_> = [1u32, 1, 2, 1055].into_iter().flat_map(u32::to_le_bytes).collect();
        data.extend([1, 0, 1]);
        data.extend(0u32.to_le_bytes());
        data.extend([1, 0, 0]);
        data.extend([0u32, 0, 0, 29, 41].into_iter().flat_map(u32::to_le_bytes));
        let mut input = data.as_slice();
        let research = NativeResearch::read(&mut input, &catalog).unwrap();
        assert_eq!(research.saved.researched, [0, 1055, 0]);
        assert_eq!(research.saved.editor_obsoleted, [1055]);
        assert_eq!(research.saved.sols, [(0, 29)]);
        assert_eq!(input, &41u32.to_le_bytes());
        for (offset, value) in [(0, 2), (12, 1056), (19, 1055), (26, 1)] {
            let mut bad = data.clone();
            bad[offset..offset + 4].copy_from_slice(&u32::to_le_bytes(value));
            let mut input = bad.as_slice();
            assert!(NativeResearch::read(&mut input, &catalog).is_err());
            assert_eq!(input, bad);
        }
    }
}

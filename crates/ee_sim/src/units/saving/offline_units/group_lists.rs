//! The add pass temporarily aliases a pending prefix at the end of the
//! running list without retaining it. The finished list holds a separate
//! reference until removal and may have a different ordering from either.
use crate::units::group_obj::EeUnitsPlayerGroups;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct GroupLists {
    running: usize,
    promoted: usize,
    // Zero-based indices into the unique active groups, excluding selections.
    finished: Vec<u8>,
}

impl GroupLists {
    pub fn capture(
        lists: &EeUnitsPlayerGroups,
        keys: &mut Vec<Option<crate::ids::GroupId>>,
    ) -> Result<Self, &'static str> {
        let start = keys.len();
        let running = lists.running.len();
        // A promoted prefix is exactly a suffix of running. Duplicates
        // elsewhere are rejected by the caller's unique group scan.
        let promoted = lists
            .pending
            .first()
            .and_then(|first| lists.running.iter().position(|v| v == first))
            .map_or(0, |pos| running - pos);
        if !lists.pending.starts_with(&lists.running[running - promoted..]) {
            return Err("inconsistent pending group promotion");
        }
        keys.extend(lists.running.iter().copied().map(Some));
        keys.extend(lists.pending[promoted..].iter().copied().map(Some));
        let mut finished = Vec::new();
        for key in &lists.finished {
            let index = keys[start..]
                .iter()
                .position(|&k| k == Some(*key))
                .and_then(|i| u8::try_from(i).ok())
                .ok_or("unlisted finished group")?;
            if finished.contains(&index) {
                return Err("duplicate finished group");
            }
            finished.push(index);
        }
        Ok(Self { running, promoted, finished })
    }
    pub fn finished(&self, index: usize) -> bool {
        self.finished.contains(&(index as u8))
    }
    pub fn restore(&self, lists: &mut EeUnitsPlayerGroups, keys: &[Option<crate::ids::GroupId>]) {
        let keys: Vec<_> = keys.iter().map(|k| k.expect("restored group")).collect();
        lists.running.extend_from_slice(&keys[..self.running]);
        lists.pending.extend_from_slice(&keys[self.running - self.promoted..]);
        lists.finished.extend(self.finished.iter().map(|&i| keys[i as usize]));
    }

    /// No valid count can be 255 since the fixed selections also occupy
    /// slots. Keep the two-byte count pair for the original simple case.
    const EXTENDED: u8 = u8::MAX;
    pub fn extended(&self) -> bool {
        self.promoted != 0 || !self.finished.is_empty()
    }
    pub fn write(&self, f: &mut MemoryBuffer, total: usize, extended: bool) -> ee_base::fs::Result<()> {
        if extended {
            f.write_u8(Self::EXTENDED)?;
        }
        f.write_u8(self.running as u8)?;
        f.write_u8((total - self.running) as u8)?;
        if extended {
            f.write_u8(self.promoted as u8)?;
            f.write_u8(self.finished.len() as u8)?;
            for &i in &self.finished {
                f.write_u8(i)?;
            }
        }
        Ok(())
    }
    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<(Self, usize, bool)> {
        let first = f.read_u8()?;
        let extended = first == Self::EXTENDED;
        let running = if extended { f.read_u8()? } else { first } as usize;
        let total = running + f.read_u8()? as usize;
        let mut s = Self { running, ..Default::default() };
        if extended {
            s.promoted = f.read_u8()? as usize;
            if s.promoted > running {
                return Err(Error::Failed);
            }
            for _ in 0..f.read_u8()? {
                let i = f.read_u8()?;
                if i as usize >= total || s.finished.contains(&i) {
                    return Err(Error::Failed);
                }
                s.finished.push(i);
            }
        }
        Ok((s, total, extended))
    }
}

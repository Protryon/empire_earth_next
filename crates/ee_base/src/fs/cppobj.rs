//! Archive members and persistent chunk I/O.

use crate::fs::archive_obj::EeFsArchiveObj;
use crate::fs::chunk::EeFsChunk;
use crate::fs::error::{Error, Result};
use crate::fs::memfile::EeFsMemFile;
use crate::fs::persistent_list::PersistentList;
use crate::fs::spec::EeFsString;

impl EeFsChunk {
    /// Missing data (`AlreadyExists`, the C++ facade's code 2) leaves the output untouched. Once created, the object
    /// belongs to the caller even when its load reports an error.
    pub fn load_persistent<T>(
        &mut self,
        list: &PersistentList<T>,
        out: &mut Option<T>,
        load: impl FnOnce(&mut T, u32, u32, &mut EeFsMemFile) -> Result<()>,
    ) -> Result<()> {
        let (major, minor, tag) = (self.major, self.minor, self.tag);
        let Some(data) = self.payload_mut() else { return Err(Error::AlreadyExists) };
        *out = list.create(tag);
        let Some(item) = out.as_mut() else { return Err(Error::NotFound) };
        load(item, major, minor, data)
    }

    /// A successful save supplies its tag after writing the payload. A
    /// repeated save is a no-op, including after a failed first attempt.
    pub fn save_persistent(
        &mut self,
        major: u32,
        minor: u32,
        save: impl FnOnce(&mut EeFsMemFile) -> Result<i32>,
    ) -> Result<()> {
        let Some(data) = self.begin_save_mut() else { return Ok(()) };
        let tag = save(data)?;
        self.finish_save(major, minor, tag);
        Ok(())
    }
}

/// `FSArchive::FindFile`: the member of the lower-cased name, decompressed into a new `FSMemoryFile` named after
/// the archive, and whether the decompression succeeded (the file is made on any hit); `None` on a miss.
pub fn archive_find_file(
    a: &EeFsArchiveObj,
    name: &EeFsString,
) -> Option<(crate::fs::path_obj::FoundFile, Result<()>)> {
    let mut lower = crate::ustring::UString::from_bytes(name.bytes());
    lower.change_case(false);
    let (member, result) = a.find_member(lower.bytes())?;
    Some((crate::fs::path_obj::new_archive_member(a, &lower, member), result))
}

#[cfg(test)]
#[path = "cppobj_tests.rs"]
mod tests;

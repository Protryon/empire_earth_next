//! `FSPath`'s searches in Rust (LLE lane round 5): a search path of directories and archives. `FindFile` looks in
//! the directories first, in order, then in the archives; `ListFiles` lists the archives' members and the files
//! under each directory (relative to it).

use crate::ustring::UString;
use std::ffi::{CStr, CString};

use crate::fs::archive_obj::ArchiveFile;
use crate::fs::error::{Error, Result};
use crate::fs::spec::{startup_directory, startup_volume, FileSpec, TempSpec};
use crate::plat_core::utf8;

/// Search a private copy of each directory before trying the archives.
/// The returned file owns its name and any decompressed member bytes.
pub fn path_find(
    directories: &[TempSpec],
    archives: &[Box<ArchiveFile>],
    name: &[u8],
    out_directory: Option<&mut FileSpec>,
) -> Result<TempSpec> {
    let name = crate::ustring::until_nul(name);
    if !directories.is_empty() {
        let pattern = CString::new(name).map_err(|_| Error::NotFound)?;
        let mut found = TempSpec::startup();
        let volume = startup_volume();
        let root = startup_directory();
        for d in directories {
            let mut directory = TempSpec::clone_from(&d.0);
            if directory.0.first_file(&pattern, &mut found.0, &volume, &root).is_ok() {
                if let Some(out) = out_directory {
                    out.assign(&found.0);
                }
                directory.0.close_search();
                return Ok(found);
            }
        }
    }
    if !archives.is_empty() {
        let lowered = archive_key(name);
        for archive in archives {
            if let Some((member, Ok(()))) = archive.find_member(&lowered) {
                if let Some(out) = out_directory {
                    out.assign(archive.archive_file());
                }
                return Ok(super::path_obj::new_archive_member(archive, &lowered, member).into_spec());
            }
        }
    }
    Err(Error::NotFound)
}

/// Preserve the original fixed-width case conversion for legacy and invalid bytes.
pub(super) fn archive_key(name: &[u8]) -> Vec<u8> {
    let mut key = crate::ustring::until_nul(name).to_vec();
    utf8::map_in_place(&mut key, utf8::fold);
    key
}

/// `ListFiles`' walk of the directories: every match of `pattern` in each directory, named relative to it, handed
/// to `sink`. Returns the last search's result (the end-of-search code when there is a directory), or `previous`
/// (the archives' result) when there is none.
pub fn path_list_directories(
    directories: &[TempSpec],
    pattern: &CStr,
    previous: Result<()>,
    sink: &mut impl FnMut(&CStr),
    startup_volume: &UString,
    startup_directory: &UString,
) -> Result<()> {
    let mut result = previous;
    let mut file = TempSpec::new();
    file.0.basic_init();
    file.0.init(startup_volume, startup_directory);
    for root in directories {
        let root_length = (root.0.volume.length().wrapping_add(root.0.directory.length())) as usize;
        let mut directory = TempSpec::clone_from(&root.0);
        result = directory.0.first_file(pattern, &mut file.0, startup_volume, startup_directory);
        while result.is_ok() {
            let whole = file.0.full_path_bytes();
            let rel = whole.get(root_length..).unwrap_or(&[]);
            let capped = &rel[..rel.len().min(259)];
            if let Ok(c) = CString::new(capped) {
                sink(&c);
            }
            result = directory.0.next_file(&mut file.0);
        }
    }
    result
}

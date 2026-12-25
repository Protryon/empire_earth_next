//! The screens' file calls Rust answers itself (LLE/UI round 12): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= fs_direct::name` in game_cpp.rs, each a one-statement shim of
//! `UI Events/EEScreens.cpp` on a C++ `FSFileSpec`, `FSPath` or `FSArchive`: the classes are their Rust records
//! (ee_base fs spec.rs `FileSpec`, path_obj.rs `FsPath` behind the path's reference count, archive_obj.rs
//! `ArchiveFile`), so the member calls are ee_base's own functions on them. The archives the screens make and
//! delete are Rust-made (their file spec made and finished as `FSFileSpec`'s constructor and destructor do).

use ee_base::fs;
use ee_base::fs::spec::{FsFileMut, TempSpec};
use ee_base::ustring::until_nul;

use crate::ui_host::data_file::DataFile;
use crate::ui_host::game_cpp::EeScreensShimText;
use crate::ui_host::str_direct::{CAMPAIGNS, SCENARIOS};

// ---- the files the screens ask for

/// The file opened to be read.
pub(crate) fn data_file_open(file: &mut DataFile) -> fs::Result<()> {
    file.file().as_file_mut().open(ee_base::lle_enums::FileAccess::Read)
}

/// Whether the file `name` of `directory`, below the startup one, opens.
pub(crate) fn startup_file_opens(directory: EeScreensShimText, name: EeScreensShimText) -> bool {
    TempSpec::startup_file(until_nul(directory.bytes()), name.bytes())
        .0
        .as_file_mut()
        .open(ee_base::lle_enums::FileAccess::Read)
        .is_ok()
}

/// The media dump's file, open at its end: a new one with `replace`.
pub(crate) fn media_dump_open(replace: bool) -> fs::Result<DataFile> {
    let mut dump = TempSpec::startup_file(b"", b"Media Dump.txt");
    let mut file = dump.0.as_file_mut();
    if replace {
        let _ = file.delete();
    }
    let _ = file.create();
    file.fopen(c"a+")?;
    Ok(DataFile(dump))
}

use crate::gamecpp::persist_parts::Header;

pub(crate) fn header_new(sim_world: &ee_sim::World) -> Header {
    Header::new(sim_world)
}

/// The file on the data path.
pub(crate) fn data_find_file(file: EeScreensShimText) -> fs::Result<DataFile> {
    DataFile::find(file.bytes())
}

/// The archive `file` added to the data path.
pub(crate) fn data_add_archive(file: &DataFile) {
    file.add_to_data_path();
}

// ---- the campaign editor's and the custom campaigns' folders

/// Deletes the campaign file `name`; whether it did.
pub(crate) fn cem_delete(name: EeScreensShimText) -> bool {
    TempSpec::startup_file(CAMPAIGNS, name.bytes()).0.as_file_mut().delete().is_ok()
}

/// Checksum of the editor's selected scenario file.
pub(crate) fn cem_file_checksum(t: EeScreensShimText) -> u64 {
    let mut pattern = until_nul(t.bytes()).to_vec();
    pattern.extend_from_slice(crate::gamecpp::global_objects::SCENARIO_EXTENSION);
    let pattern = std::ffi::CString::new(pattern).expect("scenario pattern excludes NULs");
    let mut scenarios = TempSpec::startup_file(SCENARIOS, b"");
    u64::from(crate::gamecpp::entry::directory_checksum(FsFileMut::Spec(&mut scenarios.0), pattern.as_c_str()))
}

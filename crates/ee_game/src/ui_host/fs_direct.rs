//! The screens' file calls Rust answers itself (LLE/UI round 12): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= fs_direct::name` in game_cpp.rs, each a one-statement shim of
//! `UI Events/EEScreens.cpp` on a C++ `FSFileSpec`, `FSPath` or `FSArchive`: the classes are their Rust records
//! (ee_base fs spec.rs `FileSpec`, path_obj.rs `FsPath` behind the path's reference count, archive_obj.rs
//! `ArchiveFile`), so the member calls are ee_base's own functions on them. The archives the screens make and
//! delete are Rust-made (their file spec made and finished as `FSFileSpec`'s constructor and destructor do).

use crate::menu::file_archive;
use ee_base::fs;
use ee_base::fs::path_obj::FsPath;
use ee_base::fs::spec::{FsFileMut, TempSpec};
use ee_base::ustring::until_nul;

use crate::ui_host::data_file::DataFile;
use crate::ui_host::game_cpp::EeScreensShimText;
use crate::ui_host::scratch::values as slots;

// ---- the files the screens ask for

/// The file opened to be read.
pub(crate) fn data_file_open(file: &mut DataFile) -> fs::Result<()> {
    file.file().as_file_mut().open(1)
}

/// Whether the file `name` of `directory`, below the startup one, opens.
pub(crate) fn startup_file_opens(directory: EeScreensShimText, name: EeScreensShimText) -> bool {
    TempSpec::startup_file(until_nul(directory.bytes()), name.bytes()).0.as_file_mut().open(1).is_ok()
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

// ---- the search paths (an `FSPath`: the reference-counted object over its Rust path)

pub(crate) fn cem_path_new(index: u32) {
    slots::with_campaign_path(index, |path| *path = FsPath::default());
}

pub(crate) fn tt_cf_path_new() {
    slots::with_picker_path(|path| *path = FsPath::default());
}

pub(crate) fn cem_path_dereference(index: u32) {
    cem_path_new(index);
}

pub(crate) fn tt_cf_path_dereference() {
    tt_cf_path_new();
}

/// The editor's folder number `index`: the campaigns (0), else the scenarios.
pub(crate) fn cem_path_add(index: u32) {
    let folder: &[u8] = if index == 0 { CAMPAIGNS } else { SCENARIOS };
    slots::with_campaign_path(index, |path| path.add_directory(&TempSpec::startup_file(folder, b"").0, true));
}

pub(crate) fn tt_cf_path_add() {
    slots::with_picker_path(|path| path.add_directory(&TempSpec::startup_file(CAMPAIGNS, b"").0, true));
}

use crate::gamecpp::persist_parts::Header;

pub(crate) fn header_new(sim_world: &ee_sim::World) -> Header {
    Header::new(sim_world)
}

// The save chosen for the lobby: its header. Only the UI thread reads it.
thread_local! {
    static LOBBY_SAVE: std::cell::RefCell<Option<Header>> = const { std::cell::RefCell::new(None) };
}

/// Keeps `header` as the lobby's save, for its options and its slots.
pub(crate) fn lobby_keep_save(header: Header) {
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby's save");
    let replaced = LOBBY_SAVE.replace(Some(header));
    drop(replaced);
}

/// `f` on the lobby's save; `None` without one.
fn with_lobby_save<R>(f: impl FnOnce(&Header) -> R) -> Option<R> {
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby's save");
    LOBBY_SAVE.with_borrow(|save| save.as_ref().map(f))
}

/// The options in the lobby's save.
pub(crate) fn lobby_header_options() -> Option<usize> {
    with_lobby_save(|header| header.options())
}

/// The number of players in the lobby's save; 0 without one.
pub(crate) fn lobby_header_players() -> u32 {
    with_lobby_save(|header| header.read(|f| f.mNumPlayers)).unwrap_or(0)
}

#[test]
fn the_lobby_keeps_its_last_save() {
    assert_eq!((lobby_header_options(), lobby_header_players()), (None, 0));
    let world = &ee_sim::World::new();
    for players in [5, 3] {
        let header = header_new(world);
        let options = header.options();
        header.edit(|f| f.mNumPlayers = players);
        lobby_keep_save(header);
        assert_eq!((lobby_header_options(), lobby_header_players()), (Some(options), players));
    }
}

/// The file on the data path.
pub(crate) fn data_find_file(file: EeScreensShimText) -> fs::Result<DataFile> {
    DataFile::find(file.bytes())
}

/// The archive `file` added to the data path, before what is there.
pub(crate) fn data_add_archive(file: &DataFile, sim_world: &mut ee_sim::World) {
    let archive = file_archive::create(Some(&file.0 .0));
    crate::gamecpp::app_direct_ops::data_add_archive(archive, sim_world);
    file_archive::delete(archive);
}

// ---- the campaign editor's and the custom campaigns' folders

const CAMPAIGNS: &[u8] = b"data\\Campaigns\\";
const SCENARIOS: &[u8] = b"data\\Scenarios\\";

/// Deletes the campaign file `name`; whether it did.
pub(crate) fn cem_delete(name: EeScreensShimText) -> bool {
    TempSpec::startup_file(CAMPAIGNS, name.bytes()).0.as_file_mut().delete().is_ok()
}

/// Checksum of the editor's selected scenario file.
pub(crate) fn cem_file_checksum(t: EeScreensShimText) -> u64 {
    let mut pattern = until_nul(t.bytes()).to_vec();
    pattern.extend_from_slice(crate::gamecpp::global_objects::gScenarioExtension);
    let pattern = std::ffi::CString::new(pattern).expect("scenario pattern excludes NULs");
    let mut scenarios = TempSpec::startup_file(SCENARIOS, b"");
    u64::from(crate::gamecpp::entry::directory_checksum(FsFileMut::Spec(&mut scenarios.0), pattern.as_c_str()))
}

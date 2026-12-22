//! The screens' file calls Rust answers itself (LLE/UI round 12): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= fs_direct::name` in game_cpp.rs, each a one-statement shim of
//! `UI Events/EEScreens.cpp` on a C++ `FSFileSpec`, `FSPath` or `FSArchive`: the classes are their Rust records
//! (ee_base fs spec.rs `FileSpec`, path_obj.rs `FsPath` behind the path's reference count, archive_obj.rs
//! `ArchiveFile`), so the member calls are ee_base's own functions on them. The archives the screens make and
//! delete are Rust-made (their file spec made and finished as `FSFileSpec`'s constructor and destructor do); the
//! file specs the shims kept in scratch slots are made in place by [`make_spec`], as `FSFileSpec()`.

use crate::menu::file_archive::{self, ArchiveKey};
use ee_base::fs::path_obj::{self, FsPath};
use ee_base::fs::spec::TempSpec;
use ee_base::fs::{self, FileHandle, FsFile};
use ee_base::ustring::{startup_path, until_nul};

use crate::ui_host::game_cpp::{EeScreensShimFileOut, EeScreensShimOut, EeScreensShimText};
use crate::ui_host::scratch::{values as slots, SpecSlot as S};

// ---- the file specs

/// Each scratch file spec, made once with its startup volume and directory (and never freed).
pub(crate) fn spec_slot(slot: S) -> FileHandle {
    static SPECS: [std::sync::OnceLock<FileHandle>; S::COUNT] = [const { std::sync::OnceLock::new() }; S::COUNT];
    *SPECS[slot as usize].get_or_init(|| FileHandle::own(TempSpec::startup()))
}

/// `*spec = FSFileSpec()`: closed, the startup volume and directory, no file.
pub(crate) fn spec_reset(s: FileHandle) {
    s.with(|f| f.spec_mut().assign(&TempSpec::startup().0));
}

/// `spec->SetVolume(gStartupVolume)`.
pub(crate) fn set_volume_startup(s: FileHandle) {
    s.with(|f| f.spec_mut().volume = startup_path(false).clone());
}

/// `spec->SetDirectory(gStartupDirectory + tail)`.
pub(crate) fn set_directory_startup(s: FileHandle, tail: &[u8]) {
    let mut d = startup_path(true).bytes().to_vec();
    d.extend_from_slice(tail);
    s.with(|f| f.spec_mut().directory.assign_bytes(&d));
}

/// `spec->SetFile(text)`.
fn set_file(s: FileHandle, t: EeScreensShimText) {
    s.with(|f| f.spec_mut().file.assign_bytes(t.bytes()));
}

/// `EEShimOut(out, spec->GetFile())`.
pub(crate) fn spec_file(s: FileHandle, o: EeScreensShimOut) {
    o.0.extend_from_slice(&s.file_name());
}

pub(crate) fn spec_set_file(s: FileHandle, t: EeScreensShimText) {
    set_file(s, t)
}

pub(crate) fn spec_set_volume_startup(s: FileHandle) {
    set_volume_startup(s)
}

pub(crate) fn spec_set_directory_startup(s: FileHandle, t: EeScreensShimText) {
    set_directory_startup(s, until_nul(t.bytes()))
}

/// `spec->Open(kFileAccessRead)`.
pub(crate) fn spec_open_read(s: FileHandle) -> fs::Result<()> {
    s.open(1)
}

/// `spec->Close()`.
pub(crate) fn spec_close(s: FileHandle) {
    let _ = s.close();
}

/// `spec->Delete()`.
pub(crate) fn spec_delete_file(s: FileHandle) -> fs::Result<()> {
    s.delete()
}

/// `spec->Create()`.
pub(crate) fn spec_create(s: FileHandle) {
    let _ = s.create();
}

fn fopen(s: FileHandle, mode: &core::ffi::CStr) -> fs::Result<()> {
    s.with(|f| f.as_file_mut().fopen(mode))
}

/// `spec->FOpen("a+")`.
pub(crate) fn spec_fopen_append(s: FileHandle) -> fs::Result<()> {
    fopen(s, c"a+")
}

/// `spec->FOpen("r")`.
pub(crate) fn tt_spec_fopen_read(s: FileHandle) -> fs::Result<()> {
    fopen(s, c"r")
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

pub(crate) fn cem_path_add(index: u32) {
    let directory = spec_slot(S::kScratchCampaignEditorDirectory).with(|f| TempSpec::clone_from(f.spec()));
    slots::with_campaign_path(index, |path| path.add_directory(&directory.0, true));
}

pub(crate) fn tt_cf_path_add() {
    let directory = spec_slot(S::kScratchTextDirectory).with(|f| TempSpec::clone_from(f.spec()));
    slots::with_picker_path(|path| path.add_directory(&directory.0, true));
}

/// `new FSFileSpec` (made by the C++ calls table every path has: ee_base path_obj.rs `spec_object_new`).
pub(crate) fn spec_new() -> FileHandle {
    path_obj::spec_object_new()
}
/// `FSDeleteFile(spec)` (a memory file too; NULL: nothing).
pub(crate) fn spec_delete(s: FileHandle) {
    s.free();
}

use crate::gamecpp::persist_parts::Header;

pub(crate) fn header_new(sim_world: &ee_sim::World) -> Header {
    Header::new(sim_world)
}

// The save chosen for the lobby: its header, and its file once one was found. Only the UI thread reads it.
thread_local! {
    static LOBBY_SAVE: std::cell::RefCell<Option<(Header, FileHandle)>> = const { std::cell::RefCell::new(None) };
}

/// Keeps `header` and `file` as the lobby's save, for its options, its slots and the transfers to the clients. (The
/// file it replaces is not freed: a transfer still running may read it.)
pub(crate) fn lobby_keep_save(header: Header, file: FileHandle) {
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby's save");
    let replaced = LOBBY_SAVE.replace(Some((header, file)));
    drop(replaced);
}

/// `f` on the lobby's save; `None` without one.
pub(crate) fn with_lobby_save<R>(f: impl FnOnce(&Header, FileHandle) -> R) -> Option<R> {
    crate::ui_runtime::ui_objects::check_ui_thread("the lobby's save");
    LOBBY_SAVE.with_borrow(|save| save.as_ref().map(|(header, file)| f(header, *file)))
}

/// The options in the lobby's save.
pub(crate) fn lobby_header_options() -> Option<usize> {
    with_lobby_save(|header, _| header.options())
}

/// The number of players in the lobby's save; 0 without one.
pub(crate) fn lobby_header_players() -> u32 {
    with_lobby_save(|header, _| header.read(|f| f.mNumPlayers)).unwrap_or(0)
}

/// The lobby has a save whose file was found.
pub(crate) fn lobby_has_file() -> bool {
    with_lobby_save(|_, file| !file.is_null()).unwrap_or(false)
}

#[test]
fn the_lobby_keeps_its_last_save() {
    assert_eq!((lobby_header_options(), lobby_header_players(), lobby_has_file()), (None, 0, false));
    let world = &ee_sim::World::new();
    // no file was found: the header stays, for its options
    let header = header_new(world);
    let options = header.options();
    header.edit(|f| f.mNumPlayers = 5);
    lobby_keep_save(header, FileHandle::NULL);
    assert_eq!((lobby_header_options(), lobby_header_players(), lobby_has_file()), (Some(options), 5, false));
    let header = header_new(world);
    let options = header.options();
    lobby_keep_save(header, FileHandle::from_raw(7));
    assert_eq!((lobby_header_options(), lobby_header_players(), lobby_has_file()), (Some(options), 3, true));
}

// ---- the game's other objects the screens make and delete (the game host's makers, gamecpp)

/// `static_cast<EEAction*>(new EEARemovePlayer(slot))`.
pub(crate) fn remove_player_new(slot: u8) -> usize {
    crate::gamecpp::app_direct::remove_player_action(slot, false)
}
/// `gDataPath->FindFile(UString(file), spec)`: the file found on the data path (its name cut at its first NUL).
pub(crate) fn find_data_file(file: &[u8]) -> fs::Result<FileHandle> {
    let found =
        crate::gamecpp::startup::with_data_path(|path| path.find_owned(file)).unwrap_or(Err(fs::Error::NotFound))?;
    Ok(found.into_handle())
}

/// `gDataPath->FindFile(UString(file), *spec)` (`*spec` left as it was when the file is not found).
pub(crate) fn data_find_file(file: EeScreensShimText, out: EeScreensShimFileOut) -> fs::Result<()> {
    *out.0 = find_data_file(file.bytes())?;
    Ok(())
}

/// `gDataPath->AddArchive(*archive, true)`.
pub(crate) fn data_add_archive(archive: ArchiveKey, sim_world: &mut ee_sim::World) {
    crate::gamecpp::app_direct_ops::data_add_archive(archive, sim_world);
}

// ---- the archives (Rust-made: `new FSArchive`, `new FSArchive(spec)`, `delete archive`)

pub(crate) fn archive_new() -> ArchiveKey {
    file_archive::create(None)
}

pub(crate) fn archive_delete(archive: ArchiveKey) {
    file_archive::delete(archive);
}

/// `archive->SetArchive(*spec)`.
pub(crate) fn archive_set_file(archive: ArchiveKey, s: FileHandle) {
    s.with(|file| file_archive::with(archive, |a| a.set_archive(file.spec())));
}

pub(crate) fn cem_archive_new(campaign: FileHandle) -> ArchiveKey {
    campaign.with(|file| file_archive::create(Some(file.spec())))
}

pub(crate) fn cem_archive_open(archive: ArchiveKey) -> fs::Result<()> {
    file_archive::with(archive, |a| a.open())
}

pub(crate) fn cem_archive_close(archive: ArchiveKey) {
    file_archive::with(archive, |a| a.close());
}

pub(crate) use archive_delete as cem_archive_delete;

// ---- the campaign editor's and the custom campaigns' directories (scratch specs)

pub(crate) fn cem_delete_reset() {
    spec_reset(spec_slot(S::kScratchCEMDelete))
}

pub(crate) fn cem_delete_volume() {
    set_volume_startup(spec_slot(S::kScratchCEMDelete))
}

pub(crate) fn cem_delete_directory() {
    set_directory_startup(spec_slot(S::kScratchCEMDelete), b"data\\Campaigns\\")
}

pub(crate) fn cem_delete_file(t: EeScreensShimText) {
    set_file(spec_slot(S::kScratchCEMDelete), t)
}

/// `EEScratch<FSFileSpec>(kScratchCEMDelete).Delete() == kErrorOK`.
pub(crate) fn cem_delete() -> bool {
    spec_slot(S::kScratchCEMDelete).delete() == Ok(())
}

pub(crate) fn cem_directory_volume() {
    set_volume_startup(spec_slot(S::kScratchCampaignEditorDirectory))
}

pub(crate) fn cem_directory_scenarios() {
    set_directory_startup(spec_slot(S::kScratchCampaignEditorDirectory), b"data\\Scenarios\\")
}

pub(crate) fn cem_directory_campaigns() {
    set_directory_startup(spec_slot(S::kScratchCampaignEditorDirectory), b"data\\Campaigns\\")
}

pub(crate) fn tt_cf_directory_reset() {
    spec_reset(spec_slot(S::kScratchTextDirectory))
}

pub(crate) fn tt_cf_directory_volume() {
    set_volume_startup(spec_slot(S::kScratchTextDirectory))
}

pub(crate) fn tt_cf_directory_campaigns() {
    set_directory_startup(spec_slot(S::kScratchTextDirectory), b"data\\Campaigns\\")
}

// ---- the campaign editor's scenario file, in the campaign's archive

pub(crate) fn cem_file_open(file: FileHandle) -> fs::Result<()> {
    file.open(1)
}

pub(crate) fn cem_file_length(file: FileHandle) -> fs::Result<u32> {
    file.length()
}

pub(crate) fn cem_file_byte(mut file: FileHandle) -> fs::Result<u32> {
    file.read_u8().map(u32::from)
}

pub(crate) fn cem_file_close(file: FileHandle) {
    let _ = file.close();
}

/// Checksum of the editor's selected scenario file.
pub(crate) fn cem_file_checksum(t: EeScreensShimText) -> u64 {
    let mut pattern = until_nul(t.bytes()).to_vec();
    pattern.extend_from_slice(crate::gamecpp::global_objects::gScenarioExtension);
    let pattern = std::ffi::CString::new(pattern).expect("scenario pattern excludes NULs");
    spec_slot(S::kScratchCampaignEditorDirectory).with(|directory| {
        u64::from(crate::gamecpp::entry::directory_checksum(directory.as_file_mut(), pattern.as_c_str()))
    })
}

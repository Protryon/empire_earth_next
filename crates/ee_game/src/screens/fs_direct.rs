//! The screens' file calls Rust answers itself (LLE/UI round 12): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= fs_direct::name` in game_cpp.rs, each a one-statement shim of
//! `UI Events/EEScreens.cpp` on a C++ `FSFileSpec`, `FSPath` or `FSArchive`: the classes are their Rust records
//! (ee_base fs spec.rs `EeFsSpec`, path_obj.rs `FsPath` behind the path's reference count, archive_obj.rs
//! `EeFsArchiveObj`), so the member calls are ee_base's own functions on them. The archives the screens make and
//! delete are Rust-made (their file spec made and finished as `FSFileSpec`'s constructor and destructor do); the
//! file specs the shims kept in scratch slots are made in place by [`make_spec`], as `FSFileSpec()`.

use super::file_archive;
use ee_base::fs::path_obj::{self, FsPath};
use ee_base::fs::spec::TempSpec;
use ee_base::fs::{FileHandle, FsFile};
use ee_base::ustring::{startup_path, UString};

use crate::screens::game_cpp::{EeScreensShimOut, EeScreensShimPtrOut, EeScreensShimText};
use crate::screens::scratch::{values as slots, SpecSlot as S};
use ee_base::fs::ResultCode as _;

/// A shim's text cut at its first NUL, NUL-terminated (`UString(std::string(bytes).c_str())`'s).
fn c_text(t: EeScreensShimText) -> Vec<u8> {
    let bytes = t.bytes();
    bytes.iter().copied().take_while(|&b| b != 0).chain([0]).collect()
}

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
    s.with(|f| f.spec_mut().volume.assign(&startup_path(false)));
}

/// `spec->SetDirectory(gStartupDirectory + tail)`.
pub(crate) fn set_directory_startup(s: FileHandle, tail: &[u8]) {
    let mut d = startup_path(true).bytes().to_vec();
    d.extend_from_slice(tail);
    s.with(|f| f.spec_mut().directory.assign_bytes(&d));
}

/// `spec->SetFile(text)`.
fn set_file(s: FileHandle, t: EeScreensShimText) {
    s.with(|f| f.spec_mut().file.assign_bytes(&c_text(t)));
}

/// `EEShimOut(out, spec->GetFile())`.
pub(crate) fn spec_file(s: usize, o: EeScreensShimOut) {
    o.0.extend_from_slice(&FileHandle::from_raw(s).file_name());
}

pub(crate) fn spec_set_file(s: usize, t: EeScreensShimText) {
    set_file(FileHandle::from_raw(s), t)
}

pub(crate) fn spec_set_volume_startup(s: usize) {
    set_volume_startup(FileHandle::from_raw(s))
}

pub(crate) fn spec_set_directory_startup(s: usize, t: EeScreensShimText) {
    set_directory_startup(FileHandle::from_raw(s), &c_text(t))
}

/// `spec->Open(kFileAccessRead)`.
pub(crate) fn spec_open_read(s: usize) -> i32 {
    FileHandle::from_raw(s).open(1).code()
}

/// `spec->Close()`.
pub(crate) fn spec_close(s: usize) {
    let _ = FileHandle::from_raw(s).close();
}

/// `spec->Delete()`.
pub(crate) fn spec_delete_file(s: usize) -> i32 {
    FileHandle::from_raw(s).delete().code()
}

/// `spec->Create()`.
pub(crate) fn spec_create(s: usize) {
    let _ = FileHandle::from_raw(s).create();
}

fn fopen(s: usize, mode: &core::ffi::CStr) -> i32 {
    FileHandle::from_raw(s).with(|f| f.as_file_mut().fopen(mode)).code()
}

/// `spec->FOpen("a+")`.
pub(crate) fn spec_fopen_append(s: usize) -> i32 {
    fopen(s, c"a+")
}

/// `spec->FOpen("r")`.
pub(crate) fn tt_spec_fopen_read(s: usize) -> i32 {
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
pub(crate) fn spec_new() -> usize {
    path_obj::spec_object_new().raw()
}
/// `FSDeleteFile(spec)` (a memory file too; NULL: nothing).
pub(crate) fn spec_delete(s: usize) {
    FileHandle::from_raw(s).free();
}
/// `FSDeleteFile(EEScratch<FSFileSpec*>(kScratchCampaignEditorSpec))`.
pub(crate) fn cem_spec_delete() {
    spec_delete(slots::CAMPAIGN_EDITOR_SPEC.take());
}

// ---- the saved game headers (`new EEPSaveGameHeader`, `delete header`: the save/load host's, gamecpp persist)

/// `new EEPSaveGameHeader`.
pub(crate) fn header_new() -> usize {
    crate::gamecpp::persist_parts::hdr_new_usize()
}
/// `delete header`.
pub(crate) fn header_delete(header: usize) {
    crate::gamecpp::persist_parts::hdr_delete_usize(header);
}
/// `EEScratch<EEPSaveGameHeader*>(kScratchLobbyHeader) = new EEPSaveGameHeader`.
pub(crate) fn lobby_header_new() {
    slots::LOBBY_HEADER.set(header_new());
}
/// `delete EEScratch<EEPSaveGameHeader*>(kScratchLobbyHeader)`.
pub(crate) fn lobby_header_delete() {
    header_delete(slots::LOBBY_HEADER.take());
}

// ---- the game's other objects the screens make and delete (the game host's makers, gamecpp)

/// `static_cast<EEAction*>(new EEARemovePlayer(slot))`.
pub(crate) fn remove_player_new(slot: u8) -> usize {
    crate::gamecpp::app_direct::remove_player_action(slot, false)
}
pub(super) static TEXT_PROGRESS: std::sync::Mutex<Option<crate::campaign::EeCampaignProgress>> =
    std::sync::Mutex::new(None);

pub(crate) fn tt_cs_progress_new() {
    *TEXT_PROGRESS.lock().unwrap() = Some(crate::campaign::EeCampaignProgress::default());
}

pub(crate) fn tt_cs_progress_delete() {
    *TEXT_PROGRESS.lock().unwrap() = None;
}

/// `gDataPath->FindFile(UString(file), *spec)`.
pub(crate) fn data_find_file(file: EeScreensShimText, out: EeScreensShimPtrOut) -> i32 {
    let name = UString::from_bytes(file.bytes().split(|&b| b == 0).next().unwrap_or_default());
    let mut directory = TempSpec::startup();
    let found = crate::gamecpp::startup::with_data_path(|path| path.find_file(&name, &mut directory.0))
        .unwrap_or(Err(ee_base::fs::Error::NotFound));
    match found {
        Ok(file) => {
            *out.0 = file.into_handle().raw();
            0
        }
        Err(error) => error.code(),
    }
}

/// `gDataPath->AddArchive(*archive, true)`.
pub(crate) fn data_add_archive(archive: usize) {
    crate::gamecpp::app_direct_ops::data_add_archive(archive);
}

// ---- the archives (Rust-made: `new FSArchive`, `new FSArchive(spec)`, `delete archive`)

pub(crate) fn archive_new() -> usize {
    file_archive::create(None)
}

pub(crate) fn archive_delete(archive: usize) {
    file_archive::delete(archive);
}

pub(crate) fn archive_set(archive: usize, s: usize) {
    archive_set_file(archive, FileHandle::from_raw(s));
}

/// `archive->SetArchive(*spec)`.
pub(crate) fn archive_set_file(archive: usize, s: FileHandle) {
    s.with(|file| file_archive::with(archive, |a| a.set_archive(file.spec())));
}

pub(crate) fn cem_archive_new() -> usize {
    let spec = slots::CAMPAIGN_EDITOR_SPEC.get();
    if spec == 0 {
        return archive_new();
    }
    FileHandle::from_raw(spec).with(|file| file_archive::create(Some(file.spec())))
}

pub(crate) fn cem_archive_open(archive: usize) -> i64 {
    file_archive::with(archive, |a| i64::from(a.open().code()))
}

pub(crate) fn cem_archive_close(archive: usize) {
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

// ---- the campaign editor's scenario file (`EEScratch<FSMemoryFile*>(kScratchCampaignEditorFile)`: any C++ file)

fn cem_file() -> FileHandle {
    FileHandle::from_raw(slots::CAMPAIGN_EDITOR_FILE.get())
}

/// `file->Open(kFileAccessRead)`.
pub(crate) fn cem_file_open() -> i64 {
    i64::from(cem_file().open(1).code())
}

/// `file->GetLength(*length)`.
pub(crate) fn cem_file_length(length: crate::screens::game_cpp::EeScreensShimULongOut) -> i64 {
    i64::from(cem_file().length().store_in(length.0))
}

/// `file->Read(EEScratch<unsigned char>(kScratchCEMByte))`.
pub(crate) fn cem_file_read() {
    use std::sync::atomic::Ordering;
    let mut byte = slots::CEM_BYTE.load(Ordering::Relaxed);
    cem_file().read_u8().store_in(&mut byte);
    slots::CEM_BYTE.store(byte, Ordering::Relaxed);
}

/// `file->Close()`.
pub(crate) fn cem_file_close() {
    let _ = cem_file().close();
}

/// Checksum of the editor's selected scenario file.
pub(crate) fn cem_file_checksum(t: EeScreensShimText) -> u64 {
    let mut pattern: Vec<u8> = c_text(t);
    pattern.pop();
    crate::screens::str_direct::scenario_extension(EeScreensShimOut::of(&mut pattern));
    let pattern = UString::from_bytes(&pattern);
    spec_slot(S::kScratchCampaignEditorDirectory).with(|directory| {
        u64::from(crate::gamecpp::entry::directory_checksum(directory.as_file_mut(), pattern.as_cstr()))
    })
}

//! More of the civilization builder's and the civilization manager's host calls Rust answers itself (player/tech
//! lane, round 8): the calls of [`Cpp`](crate::screens::game_cpp::Cpp) marked `= civ_direct2::x` in game_cpp.rs,
//! which were one-statement C++ shims of EECivilizationBuilder.cpp: the class upgrades' range and speed (ee_sim's
//! own exports on their records), the game variant's factor, a player's selection areas, a unit's sight, and the
//! civilization manager's reads of its db file (any C++ file through ee_base's cppfile.rs).

use core::ffi::{c_long, c_ulong, c_void};
use std::ffi::CString;
use std::sync::{Mutex, OnceLock};

use ee_base::fs::cppfile::{self, CppFile};
use ee_base::fs::spec::{self, EeFsSpec};
use ee_base::ustring::{ee_ustring_assign, ee_ustring_assign_text, ee_ustring_startup_path};
use ee_data::tables::EeDataGameVariantFields;
use ee_sim::app::unit_sets::ee_unit_sets_contains;
use ee_sim::units::player_objects::objects_of;
use ee_sim::world::layout::layout;
use ee_sim::world::{StatsView, WorldRead, WorldView};

use crate::gamecpp::{rec, O};
use crate::screens::game_cpp::{
    Cpp as _, EeScreensShimOut, EeScreensShimPtrOut, EeScreensShimText, EeScreensShimULongOut, Ffi,
};

mod sys {
    extern "C" {
        // RTS Engine/Units/RTSUnit.cpp's (the unit's SightOnHere, SightOffHere; as rts/units.rs declares them)
        pub fn ee_rtsucpp_sight_on(unit: usize);
        pub fn ee_rtsucpp_sight_off(unit: usize);
    }
}

fn token() -> WorldRead {
    // SAFETY: these calls come from hosts that hold the world (the module's threads)
    unsafe { WorldRead::begin() }
}

/// `gWorld.mPlayers[index]` (0: none).
fn player_handle(index: i64) -> u64 {
    let t = token();
    usize::try_from(index).ok().and_then(|i| WorldView::global(&t).and_then(|w| w.player(i))).map_or(0, |p| p.handle())
}

/// An upgrade's record, its class's, and the class's projectile class's (0: none).
fn upgrade_records(up: usize) -> (usize, usize, usize) {
    let t = token();
    // SAFETY: a live class upgrade
    let class = unsafe { StatsView::of(&t, up as u64) }.map_or(0, |s| s.class_handle() as usize);
    let fields = up + layout().stats_fields as usize;
    if class == 0 {
        return (fields, 0, 0);
    }
    // SAFETY: a live class's pointer member (`mProjectileClass`)
    let projectile = unsafe { *((class + layout().class_projectile_class as usize) as *const usize) };
    let projectile_fields = if projectile == 0 { 0 } else { projectile + layout().unit_class_fields as usize };
    (fields, class + layout().unit_class_fields as usize, projectile_fields)
}

// ---- the simulation's host (civ_manager_calls.rs)

/// `upgrade->SetRange(v)` (EEUnitClass.cpp's: ee_units_upgrade_set_range on its records).
pub(crate) fn civh_put_range(up: usize, v: f32) {
    let (fields, class, projectile) = upgrade_records(up);
    // SAFETY: the live upgrade's, its class's and its projectile class's records
    unsafe {
        ee_sim::units::improve::ee_units_upgrade_set_range(
            fields as *mut _,
            class as *const _,
            projectile as *const _,
            v,
        )
    }
}

/// `upgrade->SetMaxVelocity(v)` (EEUnitClass.cpp's: ee_units_upgrade_set_max_velocity on its records).
pub(crate) fn civh_put_max_velocity(up: usize, v: f32) {
    let (fields, class, _) = upgrade_records(up);
    // SAFETY: the live upgrade's and its class's records
    unsafe { ee_sim::units::stats::ee_units_upgrade_set_max_velocity(fields as *mut _, class as *const _, v) }
}

/// `gWorld.GetGameVariant()->GetFactor(kind)`: the factor of the first (set, factor) pair whose unit set holds the
/// type, else 0.
pub(crate) fn civh_variant_factor(kind: i64) -> f32 {
    // SAFETY: the world's game variant record
    let v = unsafe { &*rec::<EeDataGameVariantFields>(O::TkVariant, 0) };
    for i in 0..10 {
        if v.mSets[i] > 0 && ee_unit_sets_contains(v.mSets[i] as usize, kind as c_long as u32) {
            return v.mFactors[i];
        }
    }
    0.0
}

/// `civh_variant_factor` for ee_sim's scenario events (event_native.rs: was EECivilizationBuilder.cpp's shim).
#[no_mangle]
pub extern "C" fn ee_screenscpp_civh_variant_factor(kind: i64) -> f32 {
    civh_variant_factor(kind)
}

/// `unit->SightOnHere()`.
pub(crate) fn civh_sight_on(unit: usize) {
    // SAFETY: a live unit
    unsafe { sys::ee_rtsucpp_sight_on(unit) }
}

/// `unit->SightOffHere()`.
pub(crate) fn civh_sight_off(unit: usize) {
    // SAFETY: a live unit
    unsafe { sys::ee_rtsucpp_sight_off(unit) }
}

/// `gWorld.mPlayers[player]->mSelectedGroup->ShowSelectionAreas()` (the group's op 7).
pub(crate) fn civh_show_selection_areas(player: i32) {
    let p = player_handle(player as i64);
    if p == 0 {
        return;
    }
    // SAFETY: the live player's objects record and its selected group
    unsafe {
        let group = (*objects_of(p)).mSelectedGroup;
        ee_sim::units::group_host::ee_units_group_do(group as *mut _, 7, core::ptr::null_mut());
    }
}

// ---- the civilization manager's db file (civ_manager_obj.rs)

struct Chunk {
    bytes: [u8; 0x1000],
    read: c_ulong,
    byte: u8,
}

static CHUNK: Mutex<Chunk> = Mutex::new(Chunk { bytes: [0; 0x1000], read: 0, byte: 0 });

fn chunk<R>(f: impl FnOnce(&mut Chunk) -> R) -> R {
    f(&mut CHUNK.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `file->Open(kFileAccessRead)`.
pub(crate) fn civm_file_open(file: usize) -> i32 {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_open(file as *mut c_void, 1) as i32 }
}

/// `file->Read(chunk, 0x1000, read)`.
pub(crate) fn civm_read_chunk(file: usize) -> i32 {
    chunk(|c| {
        // SAFETY: a live C++ file; the chunk's bytes and count
        unsafe { cppfile::file_read(file as *mut c_void, c.bytes.as_mut_ptr(), 0x1000, &mut c.read) }
    })
}

/// The chunk's 0x1000 bytes.
pub(crate) fn civm_chunk_bytes(o: EeScreensShimOut) {
    chunk(|c| {
        // SAFETY: an out text is a live Vec<u8> for the call
        unsafe { crate::screens::game_cpp::ee_screens_shim_out(o.0, c.bytes.as_ptr(), c.bytes.len()) }
    })
}

/// `file->Read(byte)`.
pub(crate) fn civm_read_byte(file: usize) -> i32 {
    chunk(|c| CppFile(file as *mut c_void).read_u8(&mut c.byte))
}

/// The byte `civm_read_byte` read.
pub(crate) fn civm_byte() -> u8 {
    chunk(|c| c.byte)
}

/// `file->Close()`.
pub(crate) fn civm_file_close(file: usize) {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_close(file as *mut c_void) };
}

// ---- the civilization file being saved or loaded (EECBCivilizationFiles.cpp's gU565518 0x565518): a C++
// `FSFileSpec` made at its first use and kept for the process, its members set and called through its record (the
// class's layout is ee_base fs spec.rs' `EeFsSpec`; `SetVolume`, `SetDirectory` and `SetFile` are plain member
// assignments)

static GLOBAL_SPEC: OnceLock<usize> = OnceLock::new();

fn global_spec() -> *mut EeFsSpec {
    *GLOBAL_SPEC.get_or_init(|| Ffi.spec_new()) as *mut EeFsSpec
}

/// A shim's text as a C string (up to a NUL: a file name or a directory).
fn c_text(t: EeScreensShimText) -> CString {
    let bytes = if t.len == 0 || t.ptr.is_null() {
        &[][..]
    } else {
        // SAFETY: a shim's text lives for the call it is handed to
        unsafe { core::slice::from_raw_parts(t.ptr, t.len) }
    };
    CString::new(bytes.iter().copied().take_while(|&b| b != 0).collect::<Vec<u8>>()).unwrap_or_default()
}

fn shim_out(o: EeScreensShimOut, bytes: &[u8]) {
    // SAFETY: an out text is a live Vec<u8> for the call
    unsafe { crate::screens::game_cpp::ee_screens_shim_out(o.0, bytes.as_ptr(), bytes.len()) }
}

/// `spec->SetVolume(gStartupVolume)`.
fn set_volume_startup(spec: *mut EeFsSpec) {
    // SAFETY: a live spec; the startup volume is Rust-owned for the process
    unsafe { ee_ustring_assign((*spec).volume.us(), (*ee_ustring_startup_path(false)).usc()) }
}

/// `spec->SetDirectory(text)`.
fn set_directory(spec: *mut EeFsSpec, t: EeScreensShimText) {
    let s = c_text(t);
    // SAFETY: a live spec
    unsafe { ee_ustring_assign_text((*spec).directory.us(), s.as_ptr()) }
}

/// `spec->SetFile(text)`.
fn set_file(spec: *mut EeFsSpec, t: EeScreensShimText) {
    let s = c_text(t);
    // SAFETY: a live spec
    unsafe { ee_ustring_assign_text((*spec).file.us(), s.as_ptr()) }
}

pub(crate) fn cbh_f_volume() {
    set_volume_startup(global_spec());
}

pub(crate) fn cbh_f_directory(t: EeScreensShimText) {
    set_directory(global_spec(), t);
}

pub(crate) fn cbh_f_name(t: EeScreensShimText) {
    set_file(global_spec(), t);
}

pub(crate) fn cbh_f_open_read() -> i32 {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_spec_open(global_spec(), 1) as i32 }
}

pub(crate) fn cbh_f_open_write() -> i32 {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_spec_open(global_spec(), 2) as i32 }
}

pub(crate) fn cbh_f_close() -> i32 {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_spec_close(global_spec()) as i32 }
}

pub(crate) fn cbh_f_delete() -> i32 {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_basic_delete(global_spec()) as i32 }
}

pub(crate) fn cbh_f_create() -> i32 {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_spec_create(global_spec()) as i32 }
}

/// `gU565518.Write(bytes, length, written)`.
pub(crate) fn cbh_f_write(t: EeScreensShimText) -> i32 {
    let mut written: c_ulong = 0;
    // SAFETY: the live global spec; the shim's bytes live for the call
    unsafe { spec::ee_fs_spec_write(global_spec(), t.ptr, t.len as c_ulong, &mut written) as i32 }
}

/// `gU565518.GetFile()`.
pub(crate) fn cbh_f_file(o: EeScreensShimOut) {
    // SAFETY: the live global spec
    shim_out(o, unsafe { (*global_spec()).file.bytes() });
}

/// `gStartupDirectory`.
pub(crate) fn cbh_startup_directory(o: EeScreensShimOut) {
    // SAFETY: the startup directory is Rust-owned for the process
    shim_out(o, unsafe { (*ee_ustring_startup_path(true)).bytes() });
}

pub(crate) fn civl_global_close() {
    // SAFETY: the live global spec
    unsafe { spec::ee_fs_spec_close(global_spec()) };
}

pub(crate) fn civl_global_volume() {
    set_volume_startup(global_spec());
}

pub(crate) fn civl_global_directory(t: EeScreensShimText) {
    set_directory(global_spec(), t);
}

pub(crate) fn civl_global_file(t: EeScreensShimText) {
    set_file(global_spec(), t);
}

/// `*spec = gU565518`.
pub(crate) fn civl_spec_assign_global(s: usize) {
    // SAFETY: two live specs
    unsafe { spec::ee_fs_spec_assign(s as *mut EeFsSpec, global_spec()) }
}

// ---- EELoadCivilization's file (civ_load.rs): a C++ spec of the data path's or the global's copy

static BYTES: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// `gDataPath->FindFile(path, *out)` (EEScreens.cpp's data_find_file).
pub(crate) fn civl_find(t: EeScreensShimText, out: EeScreensShimPtrOut) -> i32 {
    Ffi.data_find_file(t, out)
}

/// `new FSFileSpec` (EEScreens.cpp's spec_new).
pub(crate) fn civl_spec_new() -> usize {
    Ffi.spec_new()
}

pub(crate) fn civl_open(s: usize) -> i32 {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_open(s as *mut c_void, 1) as i32 }
}

/// `spec->GetLength(*out)`.
pub(crate) fn civl_length(s: usize, out: EeScreensShimULongOut) -> i32 {
    // SAFETY: a live C++ file; the out number is writable
    unsafe { cppfile::file_length(s as *mut c_void, out.0) as i32 }
}

pub(crate) fn civl_buffer_resize(size: u64) {
    BYTES.lock().unwrap_or_else(|e| e.into_inner()).resize(size as usize, 0);
}

/// `spec->Read(buffer, size, read)`.
pub(crate) fn civl_read(s: usize, size: u64) -> i32 {
    let mut b = BYTES.lock().unwrap_or_else(|e| e.into_inner());
    let mut got: c_ulong = 0;
    // SAFETY: a live C++ file; the buffer holds `size` bytes (civl_buffer_resize)
    unsafe { cppfile::file_read(s as *mut c_void, b.as_mut_ptr(), size as c_ulong, &mut got) }
}

pub(crate) fn civl_buffer(o: EeScreensShimOut) {
    let b = BYTES.lock().unwrap_or_else(|e| e.into_inner());
    shim_out(o, &b);
}

/// `PlatMessageShow("Empire Earth: civilization", text, PLAT_MESSAGE_ERROR)`.
pub(crate) fn civl_message(t: EeScreensShimText) {
    let s = c_text(t);
    // SAFETY: two C strings for the call
    unsafe { ee_base::plat_core::message::PlatMessageShow(c"Empire Earth: civilization".as_ptr(), s.as_ptr(), 0x10) }
}

pub(crate) fn civl_close(s: usize) {
    // SAFETY: a live C++ file
    unsafe { cppfile::file_close(s as *mut c_void) };
}

/// `delete spec` (EEScreens.cpp's spec_delete).
pub(crate) fn civl_delete(s: usize) {
    Ffi.spec_delete(s);
}

/// `civl_open` for ee_sim's scenario events (event_native.rs: was EECivilizationBuilder.cpp's shim).
#[no_mangle]
pub extern "C" fn ee_screenscpp_civl_open(s: usize) -> i32 {
    civl_open(s)
}

/// `civl_length` for ee_sim's scenario events (event_native.rs: was EECivilizationBuilder.cpp's shim).
#[no_mangle]
pub extern "C" fn ee_screenscpp_civl_length(s: usize, out: *mut c_ulong) -> i32 {
    // SAFETY: a live C++ file; the out number is writable
    unsafe { cppfile::file_length(s as *mut c_void, out) as i32 }
}

// ---- the builder's file list's search path (civ_host.rs): a C++ path and spec of the builder's

static LIST_SPEC: OnceLock<usize> = OnceLock::new();
static LIST_PATH: Mutex<usize> = Mutex::new(0);

fn list_spec() -> usize {
    *LIST_SPEC.get_or_init(|| Ffi.spec_new())
}

fn list_path() -> usize {
    *LIST_PATH.lock().unwrap_or_else(|e| e.into_inner())
}

/// `path = new FSPath` (EEScreens.cpp's path_new).
pub(crate) fn cbh_path_new() {
    *LIST_PATH.lock().unwrap_or_else(|e| e.into_inner()) = Ffi.path_new();
}

pub(crate) fn cbh_spec_volume() {
    set_volume_startup(list_spec() as *mut EeFsSpec);
}

/// `spec.SetDirectory(gStartupDirectory + "Users\\default\\Civilizations\\")`.
pub(crate) fn cbh_spec_directory() {
    Ffi.spec_set_directory_startup(list_spec(), EeScreensShimText::of(b"Users\\default\\Civilizations\\"));
}

/// `path->AddDirectory(spec, true)`.
pub(crate) fn cbh_path_add() {
    Ffi.path_add_directory(list_path(), list_spec());
}

/// `list->SetSearchPaths(path)`.
pub(crate) fn cbh_fl_set_paths(list: usize) {
    crate::screens::scr_direct::file_list_set_paths(list, list_path());
}

/// `path->Dereference()`.
pub(crate) fn cbh_path_release() {
    Ffi.path_dereference(list_path());
}

// ---- the builder's calls other hosts already make (EEScreens.cpp's shims)

pub(crate) fn cbh_screen_event(code: u32) -> usize {
    Ffi.screen_event_new(code)
}

pub(crate) fn cbh_event_release(event: usize) {
    Ffi.event_dereference(event);
}

pub(crate) fn cbh_send_server(message: usize) {
    Ffi.send_to_server(message);
}

pub(crate) fn cbh_message_execute(message: usize) {
    Ffi.message_execute(message);
}

pub(crate) fn cbh_message_release(message: usize) {
    Ffi.message_dereference(message);
}

/// `gUIManager->DisplayMessage(text, 1, NULL, NULL, true)`.
pub(crate) fn cbh_message(t: EeScreensShimText) {
    Ffi.display_message(t, true);
}

pub(crate) fn cbh_post_action(action: usize) {
    Ffi.post_action(action);
}

pub(crate) fn cbh_action_release(action: usize) {
    Ffi.action_dereference(action);
}

pub(crate) fn civf_execute(message: usize) {
    Ffi.message_execute(message);
}

pub(crate) fn civf_release(message: usize) {
    Ffi.message_dereference(message);
}

// ---- the civilizations' and the players' names (their Rust records)

/// A shim's text up to a NUL (as `strcmp` reads it).
fn text_bytes(t: EeScreensShimText) -> Vec<u8> {
    c_text(t).into_bytes()
}

/// The civilization record's name (`EECivilization::mName`, a UWideString handle).
fn civ_name(civ: usize) -> Vec<u8> {
    if civ == 0 {
        return Vec::new();
    }
    // SAFETY: a live civilization's record
    unsafe { (*(civ as *const ee_sim::units::player_civ::EeGameCivFields)).mName.bytes().to_vec() }
}

/// `EEShimOut(out, civ->mName)`.
pub(crate) fn cbh_civ_name(civ: usize, o: EeScreensShimOut) {
    shim_out(o, &civ_name(civ));
}

/// `EEShimOutC(out, (const char*)civ->mName)`.
pub(crate) fn civc_civ_name(civ: usize, o: EeScreensShimOut) {
    shim_out(o, &civ_name(civ));
}

/// `gWorld.mPlayers[player]->mCivilizationFile + ".civ" == file`.
pub(crate) fn cbh_player_civ_file_is(player: u32, file: EeScreensShimText) -> bool {
    let p = player_handle(player as i64);
    if p == 0 {
        return false;
    }
    // SAFETY: the live player's names record
    let mut name = unsafe { (*ee_sim::units::player_objects::names_of(p)).mCivilizationFile.bytes().to_vec() };
    name.extend_from_slice(b".civ");
    name == text_bytes(file)
}

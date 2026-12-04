//! The campaign host (sim round 2; was `Campaign/EECampaignProgress.cpp`, now deleted): answers every
//! [`EeCampaignCpp`] operation in Rust (except `std::vector<UWideString>` allocation/clear/push via the 6-line
//! `ee_campaign_vec_op` helper in `Empire Earth.cpp`).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_char, c_long, c_ulong, c_void, CStr};
use core::ptr::addr_of;

use ee_base::fs::archive_obj::{self, EeFsArchiveObj};
use ee_base::fs::cppfile;
use ee_base::fs::cppobj::ee_fs_arch_find_file;
use ee_base::fs::ffi::{ee_fs_archive_get_tag, ee_fs_archive_set_tag};
use ee_base::fs::path_obj::{self, EeFsPath};
use ee_base::fs::spec::{self, EeFsSpec, EeFsString, TempSpec};
use ee_base::ustring::{
    ee_ustring_assign, ee_ustring_assign_text, ee_ustring_init_text, ee_ustring_startup_path, ee_ustring_text,
    ee_uwstring_assign_text, ee_uwstring_insert, ee_uwstring_length, ee_uwstring_text, EeUStringObj, EeUWideString,
    EeUWideStringObj,
};
use ee_sim::scenario::elements::EESMMediaStrings;

use crate::campaign::{ee_campaign_text_push, EeCampaignCpp as O, EeCampaignText};
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::wstr;
use crate::screens::fs_direct;

/// cbindgen:ignore
mod sys {
    use core::ffi::{c_char, c_long, c_void};
    extern "C" {
        /// `std::vector<UWideString>` ops (Empire Earth.cpp): 0 new, 1 delete, 2 clear, 3 push_back(UWideString(text)).
        pub fn ee_campaign_vec_op(op: u32, p: usize, text: *const c_char) -> i64;
        pub fn ee_ustring_load_file(s: *mut c_void, file: *mut c_void) -> c_long;
        pub fn ee_ustring_save_file(s: *const c_void, file: *mut c_void) -> c_long;
    }
}

/// `EECampaign`'s member offsets (`mScenarios` a `std::vector<UWideString>`, then the 8 `UWideString` handles).
const CAMPAIGN_SCENARIOS: usize = 0;
const CAMPAIGN_AUTHOR_EMAIL: usize = 24;
const CAMPAIGN_AUTHOR_NAME: usize = 32;
const CAMPAIGN_BACKGROUND: usize = 40;
const CAMPAIGN_DESCRIPTION: usize = 48;
const CAMPAIGN_NAME: usize = 56;
const CAMPAIGN_DIRECTORY: usize = 64;
const CAMPAIGN_PASSWORD: usize = 72;
const CAMPAIGN_REQUIRED_CIV: usize = 80;

const IDS_FILE_COULDNT_BE_OPENED: i64 = 7152;
const IDS_THERE_WAS_ERROR_READING_TAG: i64 = 7164;

fn startup(directory: bool) -> *const EeFsString {
    ee_ustring_startup_path(directory) as *const EeFsString
}

fn push_bytes(sink: i64, bytes: &[u8]) {
    // SAFETY: `sink` is a live `EeCampaignText` from `campaign.rs::text`
    unsafe { ee_campaign_text_push(sink as *mut EeCampaignText, bytes.as_ptr(), bytes.len()) };
}

fn push_cstr(sink: i64, text: *const c_char) {
    if !text.is_null() {
        // SAFETY: a live NUL-terminated C string
        push_bytes(sink, unsafe { CStr::from_ptr(text) }.to_bytes());
    }
}

fn cbytes(addr: i64) -> &'static [u8] {
    let p = addr as usize as *const c_char;
    if p.is_null() {
        return b"";
    }
    // SAFETY: a live NUL-terminated C string from `campaign.rs`
    unsafe { CStr::from_ptr(p) }.to_bytes()
}

fn ustring_global_cstr(g: *const c_void) -> *const c_char {
    // SAFETY: a live global `UString` (first word is its `EeUString*`)
    unsafe { ee_ustring_text((*(g as *const EeUStringObj)).rec) }
}

fn wide_global_cstr(g: *const c_void) -> *const c_char {
    // SAFETY: a live global `UWideString` (first word is its `EeUWideString*`)
    unsafe { ee_uwstring_text((*(g as *const EeUWideStringObj)).rec) }
}

fn path_of(path: usize) -> *mut EeFsPath {
    // SAFETY: a live `FSPath*` (reference count head followed by `EeFsPath`)
    unsafe { ee_render::ge::cppobj::counted::<EeFsPath>(path) }
}

/// Temporary `EeFsString` (`UString`) freed on drop.
struct TempUStr(EeFsString);

impl TempUStr {
    fn from_cstr(c: *const c_char) -> Self {
        let mut s = EeFsString::blank();
        // SAFETY: a fresh record and live C string
        unsafe { ee_ustring_init_text(s.us(), c) };
        Self(s)
    }
}

impl Drop for TempUStr {
    fn drop(&mut self) {
        // SAFETY: this temporary's own record
        unsafe { self.0.free() };
    }
}

unsafe extern "C" fn assign_wide_tag(target: *mut c_void, text: *const c_char) {
    // SAFETY: `target` is a live `UWideString*`, `text` is a C string
    unsafe { ee_uwstring_assign_text(wstr::state(target as usize), text) };
}

/// `std::vector<UWideString>` slice (MSVC x64 layout: `{ begin, end, cap }`).
unsafe fn wide_vec_slice<'a>(vec: usize) -> &'a [EeUWideStringObj] {
    let ptrs = vec as *const *const EeUWideStringObj;
    // SAFETY: a live `std::vector<UWideString>`
    let (begin, end) = unsafe { (*ptrs, *ptrs.add(1)) };
    if begin.is_null() || end <= begin {
        return &[];
    }
    let len = unsafe { end.offset_from(begin) } as usize;
    unsafe { core::slice::from_raw_parts(begin, len) }
}

/// `sprintf(out, format, first, second)` where `format` has at most two `%s` specifiers.
fn format_two_s(format: &[u8], first: &[u8], second: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + first.len() + second.len());
    let mut i = 0;
    let mut arg = 0u8;
    while i < format.len() {
        if format[i] == b'%' && i + 1 < format.len() {
            match format[i + 1] {
                b's' => {
                    match arg {
                        0 => out.extend_from_slice(first),
                        1 => out.extend_from_slice(second),
                        _ => {}
                    }
                    arg += 1;
                    i += 2;
                    continue;
                }
                b'%' => {
                    out.push(b'%');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(format[i]);
        i += 1;
    }
    out
}

/// Answers one [`EeCampaignCpp`] operation.
pub(crate) fn answer(op: O, p: usize, a: &[i64; 4]) -> i64 {
    // SAFETY: each arm mirrors the original C++ statement on live objects owned by `campaign.rs`
    unsafe {
        match op {
            O::StartupVolume => {
                push_bytes(a[0], (*startup(false)).bytes());
                0
            }
            O::StartupDirectory => {
                push_bytes(a[0], (*startup(true)).bytes());
                0
            }
            O::ArchiveExtension => {
                push_cstr(a[0], ustring_global_cstr(addr_of!(gobj::gU530B88).cast()));
                0
            }
            O::PathNew => fs_direct::path_new() as i64,
            O::PathDereference => {
                crate::screens::obj_direct::ref_release(p);
                0
            }
            O::SelectForm => ee_ui::direct::form_by_id(
                (*addr_of!(g::gUIManager)).cast(),
                crate::screens::ui_ids::EEFormID::kFormCampaignScenarioSelect as c_ulong,
            ) as usize as i64,
            O::PathAddDirectory => {
                fs_direct::path_add_directory(p, a[0] as usize);
                0
            }
            O::PathFindFile => {
                let name = TempUStr::from_cstr(a[0] as usize as *const c_char);
                path_obj::ee_fs_path_find_file(
                    path_of(p),
                    &name.0,
                    a[1] as usize as *mut *mut EeFsSpec,
                    core::ptr::null_mut(),
                ) as i64
            }
            O::SpecDelete => {
                fs_direct::spec_delete(p);
                0
            }
            O::SpecRemove => cppfile::file_delete(p as *mut c_void) as i64,
            O::ArchiveNew => {
                let a_ptr: *mut EeFsArchiveObj =
                    Box::into_raw(Box::new(core::mem::MaybeUninit::<EeFsArchiveObj>::uninit())).cast();
                let f = core::ptr::addr_of_mut!((*a_ptr).archive_file);
                let fresh = core::mem::ManuallyDrop::new(TempSpec::new());
                core::ptr::copy_nonoverlapping(&fresh.0, f, 1);
                spec::ee_fs_basic_init(f);
                spec::ee_fs_spec_init(f, startup(false), startup(true));
                archive_obj::ee_fs_arch_init_file(a_ptr, p as *const EeFsSpec);
                a_ptr as usize as i64
            }
            O::ArchiveOpen => archive_obj::ee_fs_arch_open(p as *mut EeFsArchiveObj) as i64,
            O::ArchiveClose => {
                archive_obj::ee_fs_arch_close(p as *mut EeFsArchiveObj);
                0
            }
            O::ArchiveDelete => {
                fs_direct::archive_delete(p);
                0
            }
            O::ArchiveSetTag => {
                let arch = p as *mut EeFsArchiveObj;
                ee_fs_archive_set_tag((*arch).table, a[0] as usize as *const c_char, a[1] as usize as *const c_char)
                    as i64
            }
            O::ArchiveFindFile => {
                let name = TempUStr::from_cstr(a[0] as usize as *const c_char);
                ee_fs_arch_find_file(p as *mut EeFsArchiveObj, &name.0, a[1] as usize as *mut *mut c_void) as i64
            }
            O::ArchiveCreate => {
                let list = &*(a[1] as usize as *const Vec<TempUStr>);
                let raw: Vec<EeFsString> = list.iter().map(|s| EeFsString { rec: s.0.rec }).collect();
                archive_obj::ee_fs_arch_create_list(
                    p as *mut EeFsArchiveObj,
                    a[0] as usize as *const EeFsSpec,
                    raw.as_ptr(),
                    raw.len(),
                    0x1000,
                ) as i64
            }
            O::MemoryCopy => {
                cppfile::ee_fs_file_copy(p as *mut EeFsSpec, a[0] as usize as *const c_char, false, true) as i64
            }
            O::NamesNew => Box::into_raw(Box::new(Vec::<TempUStr>::new())) as usize as i64,
            O::NamesPush => {
                (*(p as *mut Vec<TempUStr>)).push(TempUStr::from_cstr(a[0] as usize as *const c_char));
                0
            }
            O::NamesDelete => {
                drop(Box::from_raw(p as *mut Vec<TempUStr>));
                0
            }
            O::WidePush => sys::ee_campaign_vec_op(3, p, a[0] as usize as *const c_char),
            O::WideClear => sys::ee_campaign_vec_op(2, p, core::ptr::null()),
            O::AvailablePoints => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                (*ee_sim::units::player_objects::civilization_of(pl as u64)).mAvailablePoints as i64
            }
            O::AddPoints => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                let civ = ee_sim::units::player_objects::civilization_of(pl as u64);
                crate::civilization::ee_gamecpp_civ_add_points(civ.cast(), a[0] as c_ulong as c_long);
                0
            }
            O::CivBuilderEdit => {
                crate::screens::civ_whole_ffi::ee_screens_cb_edit_current();
                0
            }
            O::CivBuilderSave => {
                let bytes = cbytes(a[0]);
                crate::screens::civ_whole_ffi::ee_screens_cb_save_civilization(bytes.as_ptr(), bytes.len(), true) as i64
            }
            O::CivBuilderFree => {
                crate::screens::civ_whole_ffi::ee_screens_cb_free_civilization();
                0
            }
            O::ApplyCivilization => {
                let text = ee_ustring_text(wstr::narrow::state(p));
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                crate::screens::civ_whole_ffi::ee_screens_civ_apply_file(text, pl as *mut c_void) as i64
            }
            O::MemberRequiredCiv => (p + CAMPAIGN_REQUIRED_CIV) as i64,
            O::MemberBackgroundImage => (p + CAMPAIGN_BACKGROUND) as i64,
            O::MemberCampaignName => (p + CAMPAIGN_NAME) as i64,
            O::MemberDescription => (p + CAMPAIGN_DESCRIPTION) as i64,
            O::MemberAuthorName => (p + CAMPAIGN_AUTHOR_NAME) as i64,
            O::MemberAuthorEmail => (p + CAMPAIGN_AUTHOR_EMAIL) as i64,
            O::MemberPassword => (p + CAMPAIGN_PASSWORD) as i64,
            O::MemberDirectory => (p + CAMPAIGN_DIRECTORY) as i64,
            O::MemberScenarios => (p + CAMPAIGN_SCENARIOS) as i64,
            O::WideAssign => {
                ee_uwstring_assign_text(wstr::state(p), a[0] as usize as *const c_char);
                0
            }
            O::DataPathFindFile => {
                let name = TempUStr::from_cstr(a[0] as usize as *const c_char);
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                path_obj::ee_fs_path_find_file(
                    path,
                    &name.0,
                    a[1] as usize as *mut *mut EeFsSpec,
                    core::ptr::null_mut(),
                ) as i64
            }
            O::DataPathExists => {
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                (path_obj::ee_fs_path_has_file(path, a[0] as usize as *const c_char) == 0) as i64
            }
            O::ArchiveGetTagInto => {
                let arch = p as *const EeFsArchiveObj;
                ee_fs_archive_get_tag(
                    (*arch).table,
                    a[0] as usize as *const c_char,
                    assign_wide_tag,
                    a[1] as usize as *mut c_void,
                ) as i64
            }
            O::LineNew => {
                let obj = Box::new(EeUStringObj {
                    rec: ee_base::ustring::ee_ustring_new_text(a[0] as usize as *const c_char),
                });
                Box::into_raw(obj) as usize as i64
            }
            O::LineLoad => {
                sys::ee_ustring_load_file(wstr::narrow::state(p).cast(), a[0] as usize as *mut c_void) as i64
            }
            O::LineText => {
                push_cstr(a[0], ee_ustring_text(wstr::narrow::state(p)));
                0
            }
            O::LineDelete => {
                let obj = Box::from_raw(p as *mut EeUStringObj);
                ee_base::ustring::ee_ustring_delete(obj.rec);
                0
            }
            O::MemoryDelete => {
                fs_direct::spec_delete(p);
                0
            }
            O::ScenariosClear => sys::ee_campaign_vec_op(2, p + CAMPAIGN_SCENARIOS, core::ptr::null()),
            O::ScenariosPushStripped => {
                let w = wstr::WStr::from_text(cbytes(a[0]));
                let rec = wstr::state(w.0);
                let len = ee_uwstring_length(rec);
                if len > 4 {
                    ee_uwstring_insert(rec, c"".as_ptr(), len - 4, true);
                }
                sys::ee_campaign_vec_op(3, p + CAMPAIGN_SCENARIOS, ee_uwstring_text(rec))
            }
            O::ErrorReadingTag => {
                wstr::resource(p, IDS_THERE_WAS_ERROR_READING_TAG);
                0
            }
            O::ErrorCouldntOpen => {
                wstr::resource(p, IDS_FILE_COULDNT_BE_OPENED);
                0
            }
            O::WideText => {
                push_cstr(a[0], ee_uwstring_text(wstr::state(p)));
                0
            }
            O::WideAppend => {
                wstr::append(p, cbytes(a[0]));
                0
            }
            O::WideNew => {
                Box::into_raw(Box::new(EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() })) as usize as i64
            }
            O::WideDelete => {
                let obj = Box::from_raw(p as *mut EeUWideStringObj);
                ee_base::ustring::ee_uwstring_delete(obj.rec);
                0
            }
            O::WideListNew => sys::ee_campaign_vec_op(0, 0, core::ptr::null()),
            O::WideListDelete => sys::ee_campaign_vec_op(1, p, core::ptr::null()),
            O::WideListLen => wide_vec_slice(p).len() as i64,
            O::WideListAt => {
                let slice = wide_vec_slice(p);
                push_cstr(a[0], ee_uwstring_text(slice[a[1] as usize].rec));
                0
            }
            O::WideListContains => {
                let needle = cbytes(a[0]);
                let found = wide_vec_slice(p).iter().any(|s| {
                    let t = ee_uwstring_text(s.rec);
                    !t.is_null() && CStr::from_ptr(t).to_bytes() == needle
                });
                found as i64
            }
            O::ScenarioExtension => {
                push_cstr(a[0], ustring_global_cstr(addr_of!(gobj::gScenarioExtension).cast()));
                0
            }
            O::CampaignExtension => {
                push_cstr(a[0], ustring_global_cstr(addr_of!(gobj::gCampaignExtension).cast()));
                0
            }
            O::ScenarioPrefix => {
                push_cstr(a[0], wide_global_cstr(addr_of!(gobj::gU52A280).cast()));
                0
            }
            O::ResourceString => {
                wstr::resource(p, a[0] as c_long as i64);
                0
            }
            O::Sprintf => {
                let fmt = wstr::bytes(a[0] as usize);
                let out = format_two_s(&fmt, cbytes(a[1]), cbytes(a[2]));
                wstr::assign(p, &out);
                0
            }
            O::SpecNew => fs_direct::spec_new() as i64,
            O::SpecSetStartupVolume => {
                let s = p as *mut EeFsSpec;
                ee_ustring_assign((*s).volume.us(), (*startup(false)).usc());
                0
            }
            O::SpecSetDirectory => {
                let s = p as *mut EeFsSpec;
                ee_ustring_assign_text((*s).directory.us(), a[0] as usize as *const c_char);
                0
            }
            O::SpecSetFile => {
                let s = p as *mut EeFsSpec;
                ee_ustring_assign_text((*s).file.us(), a[0] as usize as *const c_char);
                0
            }
            O::SpecCreate => cppfile::file_create(p as *mut c_void) as i64,
            O::SpecOpenWrite => cppfile::file_open(p as *mut c_void, 2) as i64,
            O::SpecClose => cppfile::file_close(p as *mut c_void) as i64,
            O::SpecCopy => {
                cppfile::ee_fs_file_copy(p as *mut EeFsSpec, a[0] as usize as *const c_char, false, false) as i64
            }
            O::SpecPathText => {
                let s = &*(p as *const EeFsSpec);
                let mut full = s.volume.bytes().to_vec();
                full.extend_from_slice(s.directory.bytes());
                full.extend_from_slice(s.file.bytes());
                push_bytes(a[0], &full);
                0
            }
            O::LineSave => {
                let line = TempUStr::from_cstr(a[0] as usize as *const c_char);
                sys::ee_ustring_save_file(line.0.usc().cast(), p as *mut c_void) as i64
            }
            O::ArchiveStatus => {
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                path_obj::ee_fs_path_archive_status(path, a[0] as usize as *const c_char, a[1] as usize as *mut bool);
                0
            }
            O::HeaderListMedia => {
                let src = crate::gamecpp::persist_parts::hdr_media(p) as *const [*mut EeUWideString; 7];
                let mut copy = core::mem::MaybeUninit::<EESMMediaStrings>::zeroed().assume_init();
                let dst = (&mut copy as *mut EESMMediaStrings).cast::<*mut EeUWideString>();
                for i in 0..7 {
                    *dst.add(i) = ee_base::ustring::ee_uwstring_new();
                    ee_base::ustring::ee_uwstring_assign(*dst.add(i), *(*src).get_unchecked(i));
                }
                let dir = wstr::WStr::from_text(cbytes(a[0]));
                let ok = ee_sim::scenario::entry::ee_scenario_en_media_files(
                    (&mut copy as *mut EESMMediaStrings).cast(),
                    dir.0 as *mut c_void,
                    a[1] as usize as *mut c_void,
                    a[2] as usize as *mut c_void,
                    a[3] != 0,
                );
                for i in 0..7 {
                    ee_base::ustring::ee_uwstring_delete(*dst.add(i));
                }
                ok as i64
            }
            O::PersistentLoad => {
                let file = TempUStr::from_cstr(a[0] as usize as *const c_char);
                crate::gamecpp::persist_save::ee_gamecpp_ps_load_persistent(
                    (&file.0 as *const EeFsString).cast(),
                    6,
                    a[1] as usize as *mut *mut c_void,
                ) as i64
            }
            O::FileChecksum => {
                let pattern = TempUStr::from_cstr(a[0] as usize as *const c_char);
                crate::gamecpp::entry::ee_gamecpp_entry_file_checksum(
                    p as *mut c_void,
                    (&pattern.0 as *const EeFsString).cast(),
                    0,
                ) as i64
            }
            O::BuiltInName => {
                let ptrs: [*const c_void; 5] = [
                    addr_of!(gobj::gCampaignAOCRoman).cast(),
                    addr_of!(gobj::gCampaignAOCPacific).cast(),
                    addr_of!(gobj::gCampaignAOCAsian).cast(),
                    addr_of!(gobj::gCampaignEEDemo).cast(),
                    addr_of!(gobj::gCampaignEELearning).cast(),
                ];
                push_cstr(a[0], wide_global_cstr(ptrs[a[1] as usize]));
                0
            }
            O::BuiltInChecksum => {
                let vals: [c_long; 5] = [
                    *addr_of!(g::gAOCRomanChecksum),
                    *addr_of!(g::gAOCPacificChecksum),
                    *addr_of!(g::gAOCAsianChecksum),
                    *addr_of!(g::gEEDemoChecksum),
                    *addr_of!(g::gEELearningChecksum),
                ];
                vals[a[0] as usize] as i64
            }
        }
    }
}

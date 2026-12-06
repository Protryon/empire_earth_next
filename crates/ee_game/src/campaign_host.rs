//! The campaign host (sim round 2; was `Campaign/EECampaignProgress.cpp`, now deleted): answers every
//! [`EeCampaignCpp`] operation in pure Rust, plus `EECampaign` creation/deletion and `ee_campaign_vec_op`.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::{c_char, c_void, CStr};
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

    pub(crate) use ee_base::ustring::fileio::ee_ustring_load_file;
    pub(crate) use ee_base::ustring::fileio::ee_ustring_save_file;
}

/// `EECampaign`'s member offsets (`mScenarios` a `std::vector<UWideString>`, then the 8 `UWideString` handles).
const CAMPAIGN_SCENARIOS: usize = 0;

/// 3-pointer `std::vector<UWideString>` layout (`begin`, `end`, `cap`), compatible with `CppWideVec` and
/// zero-initialized scratch slots.
#[repr(C)]
struct WideVec {
    first: *mut EeUWideStringObj,
    last: *mut EeUWideStringObj,
    end: *mut EeUWideStringObj,
}

/// `EECampaign` layout (`sizeof == 88`, `author_email` at 24, `required_civ` at 80).
#[repr(C)]
struct EeCampaignObj {
    scenarios: WideVec,
    author_email: EeUWideStringObj,
    author_name: EeUWideStringObj,
    background_image: EeUWideStringObj,
    description: EeUWideStringObj,
    campaign_name: EeUWideStringObj,
    directory: EeUWideStringObj,
    password: EeUWideStringObj,
    required_civ: EeUWideStringObj,
}

const _: () = {
    assert!(core::mem::size_of::<EeCampaignObj>() == 88);
    assert!(core::mem::offset_of!(EeCampaignObj, author_email) == 24);
    assert!(core::mem::offset_of!(EeCampaignObj, required_civ) == 80);
};

unsafe fn wide_vec_clear(v: *mut WideVec) {
    let v = &mut *v;
    if !v.first.is_null() && v.last > v.first {
        let len = v.last.offset_from(v.first) as usize;
        for i in 0..len {
            ee_base::ustring::ee_uwstring_delete((*v.first.add(i)).rec);
        }
        v.last = v.first;
    }
}

unsafe fn wide_vec_free(v: *mut WideVec) {
    wide_vec_clear(v);
    let v = &mut *v;
    if !v.first.is_null() {
        let cap = v.end.offset_from(v.first) as usize;
        if cap > 0 {
            let layout = std::alloc::Layout::array::<EeUWideStringObj>(cap).unwrap();
            std::alloc::dealloc(v.first.cast(), layout);
        }
        v.first = core::ptr::null_mut();
        v.last = core::ptr::null_mut();
        v.end = core::ptr::null_mut();
    }
}

unsafe fn wide_vec_push(v: *mut WideVec, text: *const c_char) {
    let v = &mut *v;
    let len = if v.first.is_null() { 0 } else { v.last.offset_from(v.first) as usize };
    let cap = if v.first.is_null() { 0 } else { v.end.offset_from(v.first) as usize };
    if len == cap {
        let new_cap = if cap == 0 { 4 } else { cap * 2 };
        let new_layout = std::alloc::Layout::array::<EeUWideStringObj>(new_cap).unwrap();
        let new_ptr = if cap == 0 {
            std::alloc::alloc(new_layout) as *mut EeUWideStringObj
        } else {
            let old_layout = std::alloc::Layout::array::<EeUWideStringObj>(cap).unwrap();
            std::alloc::realloc(v.first.cast(), old_layout, new_layout.size()) as *mut EeUWideStringObj
        };
        assert!(!new_ptr.is_null(), "wide_vec_push allocation failed");
        v.first = new_ptr;
        v.last = new_ptr.add(len);
        v.end = new_ptr.add(new_cap);
    }
    let rec = ee_base::ustring::ee_uwstring_new();
    if !text.is_null() {
        ee_uwstring_assign_text(rec, text);
    }
    v.last.write(EeUWideStringObj { rec });
    v.last = v.last.add(1);
}

/// `std::vector<UWideString>` ops (pure Rust; was `Empire Earth.cpp`):
/// 0 = new, 1 = delete, 2 = clear, 3 = push_back(UWideString(text)).
///
/// # Safety
/// `p` is a live `WideVec*` for ops 1..=3; `text` is a C string (or null) for op 3.
pub unsafe fn ee_campaign_vec_op(op: u32, p: usize, text: *const c_char) -> i64 {
    match op {
        0 => Box::into_raw(Box::new(WideVec {
            first: core::ptr::null_mut(),
            last: core::ptr::null_mut(),
            end: core::ptr::null_mut(),
        })) as usize as i64,
        1 => {
            if p != 0 {
                wide_vec_free(p as *mut WideVec);
                drop(Box::from_raw(p as *mut WideVec));
            }
            0
        }
        2 => {
            wide_vec_clear(p as *mut WideVec);
            0
        }
        _ => {
            wide_vec_push(p as *mut WideVec, text);
            0
        }
    }
}

/// `new EECampaign` in pure Rust (`mDirectory = gStartupDirectory + "data\\"`, `mRequiredCiv = ""`,
/// `mBackgroundImage = ""`).
pub(crate) unsafe fn campaign_new() -> usize {
    let dir = ee_base::ustring::ee_uwstring_new();
    let startup_dir = ee_ustring_text((*ee_ustring_startup_path(true)).rec);
    let mut bytes = if startup_dir.is_null() { Vec::new() } else { CStr::from_ptr(startup_dir).to_bytes().to_vec() };
    bytes.extend_from_slice(b"data\\\0");
    ee_uwstring_assign_text(dir, bytes.as_ptr().cast());
    let bg = ee_base::ustring::ee_uwstring_new();
    ee_uwstring_assign_text(bg, c"".as_ptr());
    let civ = ee_base::ustring::ee_uwstring_new();
    ee_uwstring_assign_text(civ, c"".as_ptr());
    let obj = EeCampaignObj {
        scenarios: WideVec { first: core::ptr::null_mut(), last: core::ptr::null_mut(), end: core::ptr::null_mut() },
        author_email: EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() },
        author_name: EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() },
        background_image: EeUWideStringObj { rec: bg },
        description: EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() },
        campaign_name: EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() },
        directory: EeUWideStringObj { rec: dir },
        password: EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() },
        required_civ: EeUWideStringObj { rec: civ },
    };
    Box::into_raw(Box::new(obj)) as usize
}

/// `delete (EECampaign*)p` in pure Rust.
pub(crate) unsafe fn campaign_delete(p: usize) {
    if p == 0 {
        return;
    }
    let mut obj = Box::from_raw(p as *mut EeCampaignObj);
    wide_vec_free(&mut obj.scenarios);
    for s in [
        obj.author_email,
        obj.author_name,
        obj.background_image,
        obj.description,
        obj.campaign_name,
        obj.directory,
        obj.password,
        obj.required_civ,
    ] {
        ee_base::ustring::ee_uwstring_delete(s.rec);
    }
}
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
    let p = core::ptr::with_exposed_provenance::<c_char>(addr as usize);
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
                g::get!(gUIManager).cast(),
                crate::screens::ui_ids::EEFormID::kFormCampaignScenarioSelect as u32,
            ) as usize as i64,
            O::PathAddDirectory => {
                fs_direct::path_add_directory(p, a[0] as usize);
                0
            }
            O::PathFindFile => {
                let name = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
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
                ee_fs_archive_set_tag(
                    (*arch).table,
                    core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                    core::ptr::with_exposed_provenance::<c_char>(a[1] as usize),
                ) as i64
            }
            O::ArchiveFindFile => {
                let name = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                ee_fs_arch_find_file(p as *mut EeFsArchiveObj, &name.0, a[1] as usize as *mut *mut c_void) as i64
            }
            O::ArchiveCreate => {
                let list = &*(a[1] as usize as *const Vec<TempUStr>);
                let raw: Vec<EeFsString> = list.iter().map(|s| EeFsString { rec: s.0.rec }).collect();
                archive_obj::ee_fs_arch_create_list(
                    p as *mut EeFsArchiveObj,
                    core::ptr::with_exposed_provenance::<EeFsSpec>(a[0] as usize),
                    raw.as_ptr(),
                    raw.len(),
                    0x1000,
                ) as i64
            }
            O::MemoryCopy => cppfile::ee_fs_file_copy(
                p as *mut EeFsSpec,
                core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                false,
                true,
            ) as i64,
            O::NamesNew => Box::into_raw(Box::new(Vec::<TempUStr>::new())) as usize as i64,
            O::NamesPush => {
                (*(p as *mut Vec<TempUStr>))
                    .push(TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize)));
                0
            }
            O::NamesDelete => {
                drop(Box::from_raw(p as *mut Vec<TempUStr>));
                0
            }
            O::WidePush => ee_campaign_vec_op(3, p, core::ptr::with_exposed_provenance::<c_char>(a[0] as usize)),
            O::WideClear => ee_campaign_vec_op(2, p, core::ptr::null()),
            O::AvailablePoints => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                (*ee_sim::units::player_objects::civilization_of(pl as u64)).mAvailablePoints as i64
            }
            O::AddPoints => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                let civ = ee_sim::units::player_objects::civilization_of(pl as u64);
                crate::civilization::ee_gamecpp_civ_add_points(civ.cast(), a[0] as u32 as i32);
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
                ee_uwstring_assign_text(wstr::state(p), core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                0
            }
            O::DataPathFindFile => {
                let name = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                let path = path_of(g::get!(gDataPath) as usize);
                path_obj::ee_fs_path_find_file(
                    path,
                    &name.0,
                    a[1] as usize as *mut *mut EeFsSpec,
                    core::ptr::null_mut(),
                ) as i64
            }
            O::DataPathExists => {
                let path = path_of(g::get!(gDataPath) as usize);
                (path_obj::ee_fs_path_has_file(path, core::ptr::with_exposed_provenance::<c_char>(a[0] as usize)) == 0)
                    as i64
            }
            O::ArchiveGetTagInto => {
                let arch = p as *const EeFsArchiveObj;
                ee_fs_archive_get_tag(
                    (*arch).table,
                    core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                    assign_wide_tag,
                    core::ptr::with_exposed_provenance_mut::<c_void>(a[1] as usize),
                ) as i64
            }
            O::LineNew => {
                let obj = Box::new(EeUStringObj {
                    rec: ee_base::ustring::ee_ustring_new_text(core::ptr::with_exposed_provenance::<c_char>(
                        a[0] as usize,
                    )),
                });
                Box::into_raw(obj) as usize as i64
            }
            O::LineLoad => sys::ee_ustring_load_file(
                wstr::narrow::state(p).cast(),
                core::ptr::with_exposed_provenance_mut::<c_void>(a[0] as usize),
            ) as i64,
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
            O::ScenariosClear => ee_campaign_vec_op(2, p + CAMPAIGN_SCENARIOS, core::ptr::null()),
            O::ScenariosPushStripped => {
                let w = wstr::WStr::from_text(cbytes(a[0]));
                let rec = wstr::state(w.0);
                let len = ee_uwstring_length(rec);
                if len > 4 {
                    ee_uwstring_insert(rec, c"".as_ptr(), len - 4, true);
                }
                ee_campaign_vec_op(3, p + CAMPAIGN_SCENARIOS, ee_uwstring_text(rec))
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
            O::WideListNew => ee_campaign_vec_op(0, 0, core::ptr::null()),
            O::WideListDelete => ee_campaign_vec_op(1, p, core::ptr::null()),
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
                wstr::resource(p, a[0] as i32 as i64);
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
                ee_ustring_assign_text(
                    (*s).directory.us(),
                    core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                );
                0
            }
            O::SpecSetFile => {
                let s = p as *mut EeFsSpec;
                ee_ustring_assign_text((*s).file.us(), core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                0
            }
            O::SpecCreate => cppfile::file_create(p as *mut c_void) as i64,
            O::SpecOpenWrite => cppfile::file_open(p as *mut c_void, 2) as i64,
            O::SpecClose => cppfile::file_close(p as *mut c_void) as i64,
            O::SpecCopy => cppfile::ee_fs_file_copy(
                p as *mut EeFsSpec,
                core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                false,
                false,
            ) as i64,
            O::SpecPathText => {
                let s = &*(p as *const EeFsSpec);
                let mut full = s.volume.bytes().to_vec();
                full.extend_from_slice(s.directory.bytes());
                full.extend_from_slice(s.file.bytes());
                push_bytes(a[0], &full);
                0
            }
            O::LineSave => {
                let line = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                sys::ee_ustring_save_file(line.0.usc().cast(), p as *mut c_void) as i64
            }
            O::ArchiveStatus => {
                let path = path_of(g::get!(gDataPath) as usize);
                path_obj::ee_fs_path_archive_status(
                    path,
                    core::ptr::with_exposed_provenance::<c_char>(a[0] as usize),
                    core::ptr::with_exposed_provenance_mut::<bool>(a[1] as usize),
                );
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
                    core::ptr::from_mut(&mut copy).cast(),
                    dir.0 as *mut c_void,
                    core::ptr::with_exposed_provenance_mut::<c_void>(a[1] as usize),
                    core::ptr::with_exposed_provenance_mut::<c_void>(a[2] as usize),
                    a[3] != 0,
                );
                for i in 0..7 {
                    ee_base::ustring::ee_uwstring_delete(*dst.add(i));
                }
                ok as i64
            }
            O::PersistentLoad => {
                let file = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                crate::gamecpp::persist_save::ee_gamecpp_ps_load_persistent(
                    core::ptr::from_ref(&file.0).cast(),
                    6,
                    a[1] as usize as *mut *mut c_void,
                ) as i64
            }
            O::FileChecksum => {
                let pattern = TempUStr::from_cstr(core::ptr::with_exposed_provenance::<c_char>(a[0] as usize));
                crate::gamecpp::entry::ee_gamecpp_entry_file_checksum(
                    p as *mut c_void,
                    core::ptr::from_ref(&pattern.0).cast(),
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
                let vals: [i32; 5] = [
                    g::get!(gAOCRomanChecksum),
                    g::get!(gAOCPacificChecksum),
                    g::get!(gAOCAsianChecksum),
                    g::get!(gEEDemoChecksum),
                    g::get!(gEELearningChecksum),
                ];
                vals[a[0] as usize] as i64
            }
        }
    }
}

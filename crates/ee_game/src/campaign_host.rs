//! The campaign host (sim round 2; was `Campaign/EECampaignProgress.cpp`, now deleted): answers every
//! [`EeCampaignCpp`] operation in pure Rust, plus `EECampaign` creation/deletion.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ptr::addr_of;

use crate::screens::file_archive;
use ee_base::fs::path_obj::EeFsPath;
use ee_base::fs::spec::EeFsSpec;
use ee_base::fs::{status, CppFile};
use ee_base::ustring::{startup_path, EeUWideStringObj, OwnedUString};

use crate::campaign::{path_find_file, EeCampaignCpp as O};
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::wstr;
use crate::screens::fs_direct;

/// `EECampaign` layout (`sizeof == 88`, `author_email` at 24, `required_civ` at 80).
#[repr(C)]
struct EeCampaignObj {
    // Rust owns the list. Other readers only use the following string offsets.
    scenarios: Vec<Vec<u8>>,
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

/// `new EECampaign` in pure Rust (`mDirectory = gStartupDirectory + "data\\"`, `mRequiredCiv = ""`,
/// `mBackgroundImage = ""`).
pub(crate) fn campaign_new() -> usize {
    let mut dir = EeUWideStringObj::new();
    let mut bytes = ee_base::ustring::startup_path(true).bytes().to_vec();
    bytes.extend_from_slice(b"data\\");
    dir.assign_bytes(&bytes);
    let mut bg = EeUWideStringObj::new();
    bg.assign_str("");
    let mut civ = EeUWideStringObj::new();
    civ.assign_str("");
    let obj = EeCampaignObj {
        scenarios: Vec::new(),
        author_email: EeUWideStringObj::new(),
        author_name: EeUWideStringObj::new(),
        background_image: bg,
        description: EeUWideStringObj::new(),
        campaign_name: EeUWideStringObj::new(),
        directory: dir,
        password: EeUWideStringObj::new(),
        required_civ: civ,
    };
    Box::into_raw(Box::new(obj)) as usize
}

/// The campaign editor keeps a single campaign for the lifetime of the process.
/// The UI thread owns its contents, including the scenario list used by load/save.
pub(crate) fn editor_campaign() -> usize {
    static EDITOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *EDITOR.get_or_init(campaign_new)
}

pub(crate) enum EditorField {
    AuthorEmail,
    AuthorName,
    Background,
    Description,
    Name,
    Directory,
    Password,
    RequiredCiv,
}

pub(crate) fn editor_string(field: EditorField) -> *mut ee_base::ustring::EeUWideString {
    // SAFETY: the editor owns this allocation permanently. Copy only the
    // requested string handle, without borrowing across any screen callback.
    let campaign = unsafe { &*(editor_campaign() as *const EeCampaignObj) };
    match field {
        EditorField::AuthorEmail => campaign.author_email.rec,
        EditorField::AuthorName => campaign.author_name.rec,
        EditorField::Background => campaign.background_image.rec,
        EditorField::Description => campaign.description.rec,
        EditorField::Name => campaign.campaign_name.rec,
        EditorField::Directory => campaign.directory.rec,
        EditorField::Password => campaign.password.rec,
        EditorField::RequiredCiv => campaign.required_civ.rec,
    }
}

/// `delete (EECampaign*)p` in pure Rust.
pub(crate) unsafe fn campaign_delete(p: usize) {
    if p == 0 {
        return;
    }
    let obj = Box::from_raw(p as *mut EeCampaignObj);
    for mut s in [
        obj.author_email,
        obj.author_name,
        obj.background_image,
        obj.description,
        obj.campaign_name,
        obj.directory,
        obj.password,
        obj.required_civ,
    ] {
        s.free();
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
pub(crate) fn answer(op: O<'_>, p: usize, output: &mut Vec<u8>) -> i64 {
    // SAFETY: each arm mirrors the original C++ statement on live objects owned by `campaign.rs`
    unsafe {
        let path_of = |path: usize| -> *mut EeFsPath { ee_render::ge::cppobj::counted::<EeFsPath>(path) };
        match op {
            O::StartupVolume => {
                output.extend_from_slice(startup_path(false).bytes());
                0
            }
            O::StartupDirectory => {
                output.extend_from_slice(startup_path(true).bytes());
                0
            }
            O::ArchiveExtension => {
                output.extend_from_slice(wstr::narrow::obj(addr_of!(gobj::gU530B88) as usize).bytes());
                0
            }
            O::SpecDelete => {
                fs_direct::spec_delete(p);
                0
            }
            O::SpecRemove => CppFile(p as *mut _).delete() as i64,
            O::ArchiveNew => file_archive::create(Some(CppFile(p as *mut _).as_file().as_spec())) as i64,
            O::ArchiveOpen => fs_direct::cem_archive_open(p),
            O::ArchiveClose => {
                fs_direct::cem_archive_close(p);
                0
            }
            O::ArchiveDelete => {
                fs_direct::archive_delete(p);
                0
            }
            O::ArchiveSetTag(key, value) => {
                file_archive::with(p, |archive| archive.set_tag(key.to_bytes(), value.to_bytes()));
                status::OK as i64
            }
            O::AvailablePoints => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                (*ee_sim::units::player_objects::civilization_of(pl as u64)).mAvailablePoints as i64
            }
            O::AddPoints(points) => {
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                let civ = ee_sim::units::player_objects::civilization_of(pl as u64);
                crate::civilization::ee_gamecpp_civ_add_points(civ.cast(), points as i32);
                0
            }
            O::CivBuilderEdit => {
                crate::screens::civ_whole_ffi::ee_screens_cb_edit_current();
                0
            }
            O::CivBuilderSave(value) => {
                let bytes = value.to_bytes();
                crate::screens::civ_whole_ffi::ee_screens_cb_save_civilization(bytes, true) as i64
            }
            O::ApplyCivilization(value) => {
                let text = value.to_bytes();
                let pl = crate::gamecpp::records::world_current_player(crate::gamecpp::records::g_world());
                crate::screens::civ_whole_ffi::apply_civilization_file(text, pl) as i64
            }
            O::MemberRequiredCiv => (p + CAMPAIGN_REQUIRED_CIV) as i64,
            O::MemberBackgroundImage => (p + CAMPAIGN_BACKGROUND) as i64,
            O::MemberCampaignName => (p + CAMPAIGN_NAME) as i64,
            O::MemberDescription => (p + CAMPAIGN_DESCRIPTION) as i64,
            O::MemberAuthorName => (p + CAMPAIGN_AUTHOR_NAME) as i64,
            O::MemberAuthorEmail => (p + CAMPAIGN_AUTHOR_EMAIL) as i64,
            O::MemberPassword => (p + CAMPAIGN_PASSWORD) as i64,
            O::MemberDirectory => (p + CAMPAIGN_DIRECTORY) as i64,
            O::WideAssign(value) => {
                wstr::assign(p, value.to_bytes());
                0
            }
            O::DataPathFindFile(name, out) => {
                let path = &*path_of(g::get!(gDataPath) as usize);
                i64::from(path_find_file(path, name, out))
            }
            O::DataPathExists(value) => {
                let path = &*path_of(g::get!(gDataPath) as usize);
                (path.has_file_bytes(value.to_bytes()) == 0) as i64
            }
            O::ArchiveGetTagInto(key, member) => {
                file_archive::with(p, |archive| match archive.get_tag(key.to_bytes()) {
                    Some(value) => {
                        wstr::obj_mut(member).assign_bytes(value);
                        status::OK as i64
                    }
                    None => status::NOT_FOUND as i64,
                })
            }
            O::ScenariosClear => {
                let campaign = &mut *(p as *mut EeCampaignObj);
                campaign.scenarios.clear();
                0
            }
            O::ScenariosPush(value) => {
                let campaign = &mut *(p as *mut EeCampaignObj);
                campaign.scenarios.push(value.to_bytes().to_vec());
                0
            }
            O::ScenarioCount => {
                let campaign = &*(p as *const EeCampaignObj);
                campaign.scenarios.len() as i64
            }
            O::ScenarioAt(index) => {
                let campaign = &*(p as *const EeCampaignObj);
                output.extend_from_slice(&campaign.scenarios[index]);
                0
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
                output.extend_from_slice(wstr::obj(p).bytes());
                0
            }
            O::WideAppend(value) => {
                wstr::append(p, value.to_bytes());
                0
            }
            O::WideNew => Box::into_raw(Box::new(EeUWideStringObj::new())) as usize as i64,
            O::WideDelete => {
                let mut obj = Box::from_raw(p as *mut EeUWideStringObj);
                obj.free();
                0
            }
            O::ScenarioExtension => {
                output.extend_from_slice(wstr::narrow::obj(addr_of!(gobj::gScenarioExtension) as usize).bytes());
                0
            }
            O::CampaignExtension => {
                output.extend_from_slice(wstr::narrow::obj(addr_of!(gobj::gCampaignExtension) as usize).bytes());
                0
            }
            O::ScenarioPrefix => {
                output.extend_from_slice(wstr::obj(addr_of!(gobj::gU52A280) as usize).bytes());
                0
            }
            O::ResourceString(id) => {
                wstr::resource(p, id as i32 as i64);
                0
            }
            O::Sprintf(format, first, second) => {
                let fmt = wstr::bytes(format);
                let out = format_two_s(&fmt, first.to_bytes(), second.to_bytes());
                wstr::assign(p, &out);
                0
            }
            O::SpecNew => fs_direct::spec_new() as i64,
            O::SpecSetStartupVolume => {
                fs_direct::set_volume_startup(p as *mut EeFsSpec);
                0
            }
            O::SpecSetDirectory(value) => {
                CppFile(p as *mut _).as_file_mut().as_spec_mut().directory.assign_bytes(value.to_bytes());
                0
            }
            O::SpecSetFile(value) => {
                CppFile(p as *mut _).as_file_mut().as_spec_mut().file.assign_bytes(value.to_bytes());
                0
            }
            O::SpecCreate => CppFile(p as *mut _).create() as i64,
            O::SpecOpenWrite => CppFile(p as *mut _).open(2) as i64,
            O::SpecClose => CppFile(p as *mut _).close() as i64,
            O::SpecCopy(value) => CppFile(p as *mut _).as_file_mut().copy(value, false, false) as i64,
            O::SpecPathText => {
                let file = CppFile(p as *mut _);
                let s = file.as_file().as_spec();
                let mut full = s.volume.bytes().to_vec();
                full.extend_from_slice(s.directory.bytes());
                full.extend_from_slice(s.file.bytes());
                output.extend_from_slice(&full);
                0
            }
            O::ArchiveStatus(name, archived) => {
                let path = &*path_of(g::get!(gDataPath) as usize);
                let name = OwnedUString::from_bytes(name.to_bytes());
                path.archive_status(&name, archived);
                0
            }
            O::BuiltInName(index) => {
                let ptrs: [usize; 5] = [
                    addr_of!(gobj::gCampaignAOCRoman) as usize,
                    addr_of!(gobj::gCampaignAOCPacific) as usize,
                    addr_of!(gobj::gCampaignAOCAsian) as usize,
                    addr_of!(gobj::gCampaignEEDemo) as usize,
                    addr_of!(gobj::gCampaignEELearning) as usize,
                ];
                output.extend_from_slice(wstr::obj(ptrs[index]).bytes());
                0
            }
            O::BuiltInChecksum(index) => {
                let vals: [i32; 5] = [
                    g::get!(gAOCRomanChecksum),
                    g::get!(gAOCPacificChecksum),
                    g::get!(gAOCAsianChecksum),
                    g::get!(gEEDemoChecksum),
                    g::get!(gEELearningChecksum),
                ];
                vals[index] as i64
            }
        }
    }
}

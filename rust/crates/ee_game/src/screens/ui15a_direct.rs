//! `EEScreens.cpp`'s and `EEUserInterface.cpp`'s one-statement shims answered in Rust (UI round 15, Fork A): the
//! calls of [`Cpp`](crate::screens::game_cpp::Cpp) marked `= ui15a_direct::name` in `game_cpp.rs`. Each was a C++
//! shim whose statement called a Rust export, read or wrote a Rust record or global, or manipulated a Rust-owned
//! toolkit/render/net/file/sim object. The logic over `Cpp` and its tests on the recording fake are unchanged.
//!
//! As the other direct modules do, a NULL object the C++ would have crashed on is the caller's contract.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use core::ffi::{c_char, c_long, c_ulong, c_void};
use core::ptr::addr_of_mut;

use ee_base::fs::archive_obj::EeFsArchiveObj;
use ee_base::fs::cppobj::ee_fs_arch_find_file;
use ee_base::fs::path_obj::{ee_fs_path_find_file, EeFsPath};
use ee_base::fs::spec::{ee_fs_spec_assign, EeFsSpec, EeFsString};
use ee_base::input::ffi::{
    ee_input_entity_normalized_value, ee_input_entity_value, ee_input_mouse_entity, EeInputEntity,
};
use ee_base::input::system::system_mouse;
use ee_base::lle_enums::ISMouseEntity;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint};
use ee_base::ustring::{
    ee_ustring_assign_text, ee_ustring_init_text, ee_ustring_text, ee_uwstring_assign, ee_uwstring_delete,
    ee_uwstring_new, ee_uwstring_text, EeUStringObj, EeUWideStringObj,
};
use ee_net::net::ffi_protocol::{ee_net_pr_get, ee_net_pr_reset, ee_net_pr_send_single, EeNetProtocol};
use ee_net::net::ffi_server::{ee_net_sv_protocol, ee_net_sv_server, ee_net_sv_xfer_file_to_client};
use ee_render::ge::cppobj;
use ee_render::ge::rastobj::{ee_ge_rast_screen, EeGeRasterizer};
use ee_render::ge::smallobj::{ee_ge_win_size, EeGeWin};
use ee_render::ge::texobj::{ee_ge_texman_load, EeGeTextureDescription, EeGeTextureManager};
use ee_render::geval::viewport::GeViewport;
use ee_sim::units::group_obj::EeUnitsGroup;
use ee_sim::units::player_civ::{ee_civ_upgrades_clear, EeGameCivFields};
use ee_ui::direct::{self, Cpp};
use ee_ui::listobj::EeUiListCall;
use ee_ui::managerobj::EeUiManagerCall as M;
use ee_ui::obj::EeUiOp;

use crate::gamecpp::global_objects::{self as gobj, GameOptionsM};
use crate::gamecpp::globals::get;
use crate::gamecpp::{cheats, net, options, persist_parts, persist_save, records as r, server_direct, startup, wstr};
use crate::preload_media::{ee_preload_sound_load_media, EeGameSound};
use crate::screens::es_direct;
use crate::screens::form_managers::{EeScreensCampaignForm, EeScreensSciForm};
use crate::screens::fs_direct;
use crate::screens::game_actions::{EE_SCREENS_GA_PAUSE, EE_SCREENS_GA_PLAYER_EVENT};
use crate::screens::game_cpp::{EeScreensShimLongOut, EeScreensShimOut, EeScreensShimText, EeScreensShimULongOut};
use crate::screens::hud_direct::{EeScreensFormCallObjects, FormCallHead};
use crate::screens::hud_fields::EeScreensManagerCallObjects;
use crate::screens::main_form_ffi;
use crate::screens::main_form_fields::EeScreensMainFormObjects as MfO;
use crate::screens::main_group::EE_SCREENS_MGR_DO_SELECTED_UNIT;
use crate::screens::main_group_ffi::ee_screens_main_group_member;
use crate::screens::scratch::{ee_screens_scratch, EeScreensScratch as S};
use crate::screens::str_direct;
use crate::screens::ui_ids::EEFormID;
use crate::screens::uit_direct::{rec, with_rec, Rec};

/// cbindgen:ignore
mod sys {
    use crate::screens::game_cpp::EeScreensShimText;
    use core::ffi::{c_ulong, c_void};

    extern "C" {
        /// `new EEARust(kind)` as its `EEAction*` (EESEARust.cpp).
        pub fn ee_screenscpp_ga_new(kind: u32) -> *mut c_void;
        /// `EEScratchMake<EECampaign>(at)` (EEScreens.cpp).
        pub fn ee_screenscpp_cem_make(at: *mut c_void);
        /// `EEOpenSaveGameFile(name, directory, *spec)` (EEScreens.cpp).
        pub fn ee_screenscpp_open_save_game_file(
            name: EeScreensShimText,
            directory: EeScreensShimText,
            spec: *mut usize,
        ) -> i32;
        /// `GXGameSize` (`ee_render::gx::ffi::gx_game_size`).
        pub fn gx_game_size(percent: c_ulong, windowed: bool, out_width: *mut c_ulong, out_height: *mut c_ulong);
    }
}

/// `EEScratch<T>(slot)` of a plain type (zeros until written).
fn plain<T>(slot: S) -> *mut T {
    // SAFETY: a plain slot sized and aligned for `T`
    unsafe { ee_screens_scratch(slot, core::mem::size_of::<T>(), core::mem::align_of::<T>(), None) as *mut T }
}

/// `EEScratch<T*>(slot)` read as an address.
fn ptr_slot(slot: S) -> usize {
    // SAFETY: a plain pointer slot
    unsafe { *plain::<usize>(slot) }
}

/// `gUserInterface->Post(message, p1, p2)`.
fn ui_post(message: u32, p1: usize, p2: usize) {
    let ui = get!(gUserInterface) as *const _;
    // SAFETY: the live UI object
    unsafe {
        crate::screens::ui_objects_ffi::ee_screens_ui_post(ui, message, p1 as *mut c_void, p2 as *mut c_void);
    }
}

/// A shim's text slice (empty for NULL/len 0).
fn shim_bytes(t: EeScreensShimText) -> &'static [u8] {
    if t.ptr.is_null() || t.len == 0 {
        &[]
    } else {
        // SAFETY: a shim's text lives for the call
        unsafe { core::slice::from_raw_parts(t.ptr, t.len) }
    }
}

/// A temporary `UString` (EeFsString) of bytes cut at the first NUL; freed on drop.
struct TempStr(EeFsString);

impl TempStr {
    fn of(bytes: &[u8]) -> Self {
        let mut z: Vec<u8> = bytes.iter().copied().take_while(|&b| b != 0).collect();
        z.push(0);
        let mut s = EeFsString::blank();
        // SAFETY: a blank string record and a NUL-terminated C string
        unsafe { ee_ustring_init_text(s.us(), z.as_ptr() as *const c_char) };
        TempStr(s)
    }
}

impl Drop for TempStr {
    fn drop(&mut self) {
        // SAFETY: this temporary's own record
        unsafe { self.0.free() };
    }
}

/// `gViewport` (`gU4E8F08`): the main 3D viewport's center.
fn viewport_center() -> Ge2DPoint {
    let vp = core::ptr::addr_of!(gobj::gViewport) as *const GeViewport;
    // SAFETY: `gViewport` is static process storage holding a `GeViewport`
    unsafe { Ge2DPoint { x: (*vp).x_center, y: (*vp).y_center } }
}

/// `gRasterizer->mRust` from a C++ `GERasterizer*`.
fn rast_rust(r: usize) -> *mut EeGeRasterizer {
    // SAFETY: `GERasterizer` begins with `mRust` (`GERasterizer.h` static_assert)
    unsafe { *(r as *const *mut EeGeRasterizer) }
}

/// `EECampaign` in `kScratchCampaignEditorCampaign` (matching `es_direct.rs`).
const CAMPAIGN_SIZE: usize = 3 * 8 + 8 * 8;
const CAMPAIGN_NAME: usize = 56;

fn cem_campaign() -> *mut c_void {
    // SAFETY: the slot holds `EECampaign`, constructed in place at first use
    unsafe {
        ee_screens_scratch(S::kScratchCampaignEditorCampaign, CAMPAIGN_SIZE, 8, Some(sys::ee_screenscpp_cem_make))
    }
}

// ---- hot keys (EEScreens.cpp)

/// `ee_gamecpp_mx_location_at(gWorld.mMap, (gU4E8F08.GetXCenter(), GetYCenter()), kScratchHotKeyTarget, true) != NULL`.
pub(crate) fn hk_location_at() -> bool {
    let center = viewport_center();
    let map = r::world_rts(r::g_world()).mMap.cast();
    let out = plain::<Ge3DPoint>(S::kScratchHotKeyTarget);
    !crate::gamecpp::map_more::ee_gamecpp_mx_location_at(map, &center, out, true).is_null()
}

/// `ee_gamecpp_map_tile_at(gWorld.mMap, (gU4E8F08.GetXCenter(), GetYCenter()), inX, inY)`.
pub(crate) fn hk_tile_at(x: EeScreensShimLongOut, y: EeScreensShimLongOut) {
    let center = viewport_center();
    let map = r::world_rts(r::g_world()).mMap.cast();
    crate::gamecpp::map::ee_gamecpp_map_tile_at(map, &center, x.0, y.0);
}

// ---- campaign editor (EEScreens.cpp)

/// `CEC.Load(EEShimText(file), kScratchCampaignEditorKept, true)`.
pub(crate) fn cem_load(file: EeScreensShimText) -> u32 {
    let c = str_direct::shim_c_text(file);
    let err = str_direct::scratch_handle(S::kScratchCampaignEditorKept).cast();
    // SAFETY: live campaign, NUL-terminated path, live UWideString error handle
    unsafe { crate::campaign::ee_campaign_load(cem_campaign(), c.as_ptr() as *const c_char, err, true) as u32 }
}

/// `CEC.Save(kScratchCampaignEditorKept)`.
pub(crate) fn cem_save() -> u32 {
    let err = str_direct::scratch_handle(S::kScratchCampaignEditorKept).cast();
    // SAFETY: live campaign and live UWideString error handle
    unsafe { crate::campaign::ee_campaign_save(cem_campaign(), err) as u32 }
}

/// `EEScratch<FSPath*[2]>(kScratchCampaignEditorPaths)[0]->FindFile(CEC.GetCampaignName() + gCampaignExtension, kScratchCampaignEditorSpec)`.
pub(crate) fn cem_find_campaign() -> i64 {
    let paths = plain::<[usize; 2]>(S::kScratchCampaignEditorPaths);
    // SAFETY: live scratch paths slot; `FSPath` begins with `UReferenceCounter` (16 bytes) then `EeFsPath`
    let path0 = unsafe { ((*paths)[0] + 16) as *mut EeFsPath };
    let name_w = str_direct::wide_at((cem_campaign() as usize + CAMPAIGN_NAME) as *const c_void);
    let ext_s = str_direct::g_ustring(addr_of_mut!(gobj::gCampaignExtension).cast());
    let mut joined = Vec::new();
    // SAFETY: live string handles
    unsafe {
        let nt = ee_uwstring_text(name_w);
        if !nt.is_null() {
            joined.extend_from_slice(core::ffi::CStr::from_ptr(nt).to_bytes());
        }
        let et = ee_ustring_text(ext_s);
        if !et.is_null() {
            joined.extend_from_slice(core::ffi::CStr::from_ptr(et).to_bytes());
        }
    }
    let name = TempStr::of(&joined);
    let out = plain::<*mut EeFsSpec>(S::kScratchCampaignEditorSpec);
    // SAFETY: live path, temporary string, scratch spec pointer slot
    unsafe { ee_fs_path_find_file(path0, &name.0, out, core::ptr::null_mut()) as i64 }
}

/// `archive->FindFile("Scenarios\\" + gU52A280 + EEShimText(text) + gScenarioExtension, kScratchCampaignEditorFile)`.
pub(crate) fn cem_archive_find(archive: usize, text: EeScreensShimText) -> i64 {
    let prefix_w = str_direct::g_wide(addr_of_mut!(gobj::gU52A280).cast());
    let ext_s = str_direct::g_ustring(addr_of_mut!(gobj::gScenarioExtension).cast());
    let mut joined = Vec::from(&b"Scenarios\\"[..]);
    // SAFETY: live global strings
    unsafe {
        let pt = ee_uwstring_text(prefix_w);
        if !pt.is_null() {
            joined.extend_from_slice(core::ffi::CStr::from_ptr(pt).to_bytes());
        }
    }
    let t = shim_bytes(text);
    let t_cut = &t[..t.iter().position(|&b| b == 0).unwrap_or(t.len())];
    joined.extend_from_slice(t_cut);
    // SAFETY: live global extension string
    unsafe {
        let et = ee_ustring_text(ext_s);
        if !et.is_null() {
            joined.extend_from_slice(core::ffi::CStr::from_ptr(et).to_bytes());
        }
    }
    let name = TempStr::of(&joined);
    let out = plain::<*mut c_void>(S::kScratchCampaignEditorFile);
    // SAFETY: live archive (`FSArchive` is an `EeFsArchiveObj`), temporary string, scratch file pointer slot
    unsafe { ee_fs_arch_find_file(archive as *mut EeFsArchiveObj, &name.0, out) as i64 }
}

/// `delete EEScratch<FSMemoryFile*>(kScratchCampaignEditorFile)`.
pub(crate) fn cem_file_delete() {
    fs_direct::spec_delete(ptr_slot(S::kScratchCampaignEditorFile));
}

// ---- sounds (EEScreens.cpp)

/// `EESoundObject::Get(id)`.
pub(crate) fn sound_object(id: u32) -> usize {
    ee_data::db_tables::sounds().at(id as usize) as usize
}

/// `sound->LoadMedia()`.
pub(crate) fn sound_load_media(sound: usize) {
    // SAFETY: live `EESoundObject` (`EeGameSound`)
    unsafe { ee_preload_sound_load_media(sound as *mut c_void) };
}

/// `gSoundManager->Play(sound->GetSampleID(), 1.0f, 0.0f, 1.0f, false, NULL)`.
pub(crate) fn sound_play(sound: usize) {
    let sm = get!(gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
    // SAFETY: live `EESoundObject` (`EeGameSound`) and live sound manager
    unsafe {
        let sample = (*(sound as *const EeGameSound)).members.mSampleID as u32;
        ee_audio::sound::managerobj::ee_sound_manager_play(sm, sample, 1.0, 0.0, 1.0, false);
    }
}

/// `EESoundObject::Get(kSoundHotKeyAlarm)`.
pub(crate) fn sound_hot_key_alarm() -> usize {
    sound_object(ee_sim::game_ids::EESoundID::kSoundHotKeyAlarm as u32)
}

// ---- civilization builder scratch (`EEScratch<EECivilization>(kScratchCivilization)`)

unsafe extern "C" fn make_civ(at: *mut c_void) {
    crate::civilization::ee_gamecpp_civ_init(at);
}

fn civ_slot() -> *mut EeGameCivFields {
    // SAFETY: `EECivilization` derives solely from `EeGameCivFields`
    unsafe {
        ee_screens_scratch(
            S::kScratchCivilization,
            core::mem::size_of::<EeGameCivFields>(),
            core::mem::align_of::<EeGameCivFields>(),
            Some(make_civ),
        ) as *mut EeGameCivFields
    }
}

pub(crate) fn civ_clear_upgrades() {
    // SAFETY: live scratch civilization
    unsafe { ee_civ_upgrades_clear(&mut (*civ_slot()).mPurchasedUpgrades) };
}

pub(crate) fn civ_reset_points() {
    // SAFETY: live scratch civilization
    unsafe {
        let c = &mut *civ_slot();
        c.mAvailablePoints = c.mMaxPoints;
    }
}

pub(crate) fn civ_set_points_and_max(points: i32) {
    // SAFETY: live scratch civilization
    unsafe {
        let c = &mut *civ_slot();
        c.mMaxPoints = points as c_ulong;
        c.mAvailablePoints = points as c_ulong;
    }
}

pub(crate) fn open_civ_builder() {
    ui_post(0x420, civ_slot() as usize, 0);
}

// ---- options, sound load, communications, actions, media, cheats, campaign, network

/// `gWorld.mLobbyOptions = gGamePreferences.GetLastGameOptions()`.
pub(crate) fn options_from_last_game() {
    let dst = r::lobby_options_ptr() as *mut c_void;
    let src = (gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_OPTIONS) as *const c_void;
    options::ee_gamecpp_options_assign(dst, src);
}

/// `EELoadSound(EEShimString(file), 0x31, *sample, *id, 0)`.
pub(crate) fn load_sound(file: EeScreensShimText, sample: EeScreensShimULongOut, id: EeScreensShimULongOut) {
    let c = str_direct::shim_c_text(file);
    let mut s = EeUStringObj::with_capacity(0);
    // SAFETY: temporary UString, C string, caller's out pointers
    unsafe {
        ee_ustring_assign_text(s.us(), c.as_ptr() as *const c_char);
        startup::ee_gamecpp_startup_load_sound(&s as *const EeUStringObj as *const c_void, 0x31, sample.0, id.0, 0);
        s.free();
    }
}

/// `EEDeleteCommunications(gCommunications)`.
pub(crate) fn delete_communications() {
    crate::gamecpp::h(crate::gamecpp::O::CommDelete, 0, &[]);
}

/// `static_cast<EEServer*>(gCommunications)->ResetXfer()`.
pub(crate) fn server_reset_xfer() {
    let sv = net::global().server;
    // SAFETY: live server communications object
    unsafe { ee_net_pr_reset(ee_net_sv_protocol(sv) as *const EeNetProtocol, ee_net_sv_server(sv), true, 0) };
}

/// `static_cast<NESynchronousServer*>(gCommunications)->XferFileToClient(*lobby_file, lobby_header->mChecksum, send_to, *id, false)`.
pub(crate) fn server_xfer_lobby_file(slot: u8, id: EeScreensShimULongOut) {
    let sv = net::global().server;
    let file = es_direct::lobby_file();
    let header = es_direct::lobby_header();
    // SAFETY: live server, file spec, save header, and caller's out id
    let checksum = unsafe { (*(header as *const persist_parts::EeGameSaveHeaderFields)).mChecksum } as u32;
    let send_to = crate::gamecpp::session_objs::ee_gamecpp_server_send_to_slot(slot);
    // SAFETY: live server, file spec, and out id
    unsafe { ee_net_sv_xfer_file_to_client(sv, file as *mut c_void, checksum, send_to, id.0) };
}

/// `static_cast<EEAction*>(new EEAUserPauseGame)`.
pub(crate) fn user_pause_new() -> usize {
    // SAFETY: plain C++ maker for `EEARust(kind)`
    unsafe { sys::ee_screenscpp_ga_new(EE_SCREENS_GA_PAUSE) as usize }
}

/// `static_cast<EEAction*>(new EEAPlayerEvent)`.
pub(crate) fn player_event_new() -> usize {
    // SAFETY: plain C++ maker for `EEARust(kind)`
    unsafe { sys::ee_screenscpp_ga_new(EE_SCREENS_GA_PLAYER_EVENT) as usize }
}

/// Copies the seven `UWideString`s of `EESMMediaStrings` from `src` into the scenario intro manager's `mMediaStrings`.
pub(crate) fn copy_intro_media(src: *const [EeUWideStringObj; 7]) {
    let dst = crate::screens::sci_calls::ffi::ee_screens_sci_get() as *mut EeScreensSciForm;
    // SAFETY: live scenario intro manager and live source media strings
    unsafe {
        for i in 0..7 {
            ee_uwstring_assign((*dst).mMediaStrings[i].rec, (*src)[i].rec);
        }
    }
}

/// `sci->mMediaStrings = header->mMediaStrings`.
pub(crate) fn intro_media_from_header(header: usize) {
    copy_intro_media(persist_parts::hdr_media(header) as *const [EeUWideStringObj; 7]);
}

/// `gCheatCodes->ParseCheatCode(EEShimText(text), *code, *parameter)`.
pub(crate) fn parse_cheat(text: EeScreensShimText, code: EeScreensShimLongOut, parameter: EeScreensShimLongOut) {
    let c = str_direct::shim_c_text(text);
    // SAFETY: live cheats table, C string, caller's out longs
    unsafe { cheats::ee_gamecpp_cheats_parse(cheats::game_cheats(), c.as_ptr() as *const c_char, code.0, parameter.0) };
}

/// `gUserInterface->PostLoadSavedGame(*spec)`.
pub(crate) fn post_load_saved_game(spec: usize) {
    let copy = ee_base::fs::path_obj::spec_object_new();
    // SAFETY: fresh C++ `FSFileSpec` and caller's live spec
    unsafe { ee_fs_spec_assign(copy, spec as *const EeFsSpec) };
    ui_post(0x408, copy as usize, 0);
}

/// `gUserInterface->PostLoadSavedGame(EEScreensScenario())`.
pub(crate) fn rc_si_post_load() {
    post_load_saved_game(fs_direct::spec_slot(S::kScratchScenario) as usize);
}

/// `EECampaignOf(EECampaignForm()).Load(EEShimText(file), kScratchCampaignError, false)`.
pub(crate) fn campaign_load(file: EeScreensShimText) -> bool {
    let m = crate::campaign::ee_campaign_form_manager() as *const EeScreensCampaignForm;
    let c = str_direct::shim_c_text(file);
    let err = str_direct::scratch_handle(S::kScratchCampaignError).cast();
    // SAFETY: live campaign manager, C string, live scratch error handle
    unsafe { crate::campaign::ee_campaign_load((*m).mCampaign, c.as_ptr() as *const c_char, err, false) }
}

/// `gCommunications->ProcessLocalUserInput(EENewNEMRecord(kNetMessageClientConnectionRequest, {false, gBinaryChecksum}, {gGameVersion, EEShimText(name)}), kSlotNone)`.
pub(crate) fn send_connection_request(name: EeScreensShimText) {
    let values = [0u32, get!(gBinaryChecksum)];
    let m = crate::lle::nemsg::make_fixed(
        ee_net::msgid::NEMessageID::kNetMessageClientConnectionRequest as u8,
        values.as_ptr(),
        values.len(),
    );
    wstr::assign(server_direct::record_string(m, 2), &server_direct::game_version());
    let bytes = shim_bytes(name);
    let cut = &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())];
    wstr::assign(server_direct::record_string(m, 3), cut);
    es_direct::send_local(m as *mut c_void);
}

/// `EEScratch<NEProtocol*>(kScratchPgsProtocol)->SendSingle(EEShimString(host), port, payload.ptr, payload.len)`.
pub(crate) fn pgs_send(host: EeScreensShimText, port: u32, payload: EeScreensShimText) {
    let proto = ptr_slot(S::kScratchPgsProtocol) as *const EeNetProtocol;
    let h = str_direct::shim_c_text(host);
    // SAFETY: live protocol, host bytes (without trailing NUL), payload bytes
    unsafe { ee_net_pr_send_single(proto, h.as_ptr(), h.len() - 1, port as u16, payload.ptr, payload.len as u32) };
}

fn load_protocol(slot: S) {
    // SAFETY: plain pointer scratch slot
    unsafe { ee_net_pr_get(0, plain::<*mut EeNetProtocol>(slot)) };
}

pub(crate) fn protocol_load() {
    load_protocol(S::kScratchShimProtocol);
}

pub(crate) fn sc_pgs_protocol() {
    load_protocol(S::kScratchPgsProtocol);
}

pub(crate) fn tt_adapters_protocol() {
    load_protocol(S::kScratchAdaptersProtocol);
}

/// `ee_gamecpp_world_move_to_slot(0xfe, gWorld.GetCurrentPlayer()->GetSlot(), 1, &protocol->GetLocalAddress(gNetworkAdapter))`.
pub(crate) fn world_move_player_to_editor() {
    let p = es_direct::current_player() as u64;
    // SAFETY: live current player
    let slot = unsafe { (*ee_sim::world::player_fields::rts_of(p)).mSlot };
    let addr = server_direct::local_address(ptr_slot(S::kScratchShimProtocol));
    crate::gamecpp::world::ee_gamecpp_world_move_to_slot(0xfe, slot, 1, addr as *mut c_void);
}

/// `TMGetTimeOfDay(*inTime)`.
pub(crate) fn time_of_day(time: usize) {
    // SAFETY: caller's live `TMTime` (`EeTimeOfDay`)
    unsafe { ee_base::time::ee_time_of_day(time as *mut ee_base::time::EeTimeOfDay) };
}

/// `ee_screens_main_group_member(gUIManager->GetMainGameForm()->mMainGroup, EE_SCREENS_MGR_DO_SELECTED_UNIT, NULL, 0)`.
pub(crate) fn main_group_selected_unit() -> usize {
    let mg = with_rec!(r::ui_manager().mMainGameForm as usize, MainFormObjects, MfO, |o| o.mMainGroup);
    ee_screens_main_group_member(mg.cast(), EE_SCREENS_MGR_DO_SELECTED_UNIT, core::ptr::null_mut(), 0) as usize
}

/// `ee_units_group_set_formation(gWorld.mPlayers[gWorld.mCurrentPlayer]->mSelectedGroup, formation)`.
pub(crate) fn selected_group_set_formation(formation: usize) {
    let g = crate::gamecpp::message::selected_group(es_direct::current_player() as _) as usize;
    let group = rec::<EeUnitsGroup>(g, Rec::SelectedGroup);
    // SAFETY: live selected group and formation
    unsafe { ee_sim::units::group_host::ee_units_group_set_formation(group, formation as *mut c_void) };
}

/// `gTextureManager->LoadTexture(EEShimString(name), *description)`.
pub(crate) fn texture_load(name: EeScreensShimText, description: usize) -> usize {
    let c = str_direct::shim_c_text(name);
    let tm_ptr = get!(gTextureManager) as *const *mut EeGeTextureManager;
    // SAFETY: live `gTextureManager` (its first member is `mRust`), C string, live description
    unsafe {
        ee_ge_texman_load(*tm_ptr, c.as_ptr() as *const c_char, description as *const EeGeTextureDescription) as usize
    }
}

// ---- lobby options scratch (`kScratchLobbyCopy`, `kScratchLLOptions`, `kScratchLLCurrent`)

unsafe extern "C" fn make_options(at: *mut c_void) {
    options::construct_in_place(at as usize);
}

fn options_slot(slot: S) -> usize {
    // SAFETY: `GameOptionsM` matches `EEGameOptions` (verified by `global_objects.rs` / `persist_parts.rs`)
    unsafe {
        ee_screens_scratch(
            slot,
            core::mem::size_of::<GameOptionsM>(),
            core::mem::align_of::<GameOptionsM>(),
            Some(make_options),
        ) as usize
    }
}

/// `EEScratch<EEGameOptions*>(kScratchLobbyCopy) = new EEGameOptions`.
pub(crate) fn lobby_copy_new() {
    let p = Box::into_raw(Box::new(core::mem::MaybeUninit::<GameOptionsM>::zeroed())) as usize;
    options::construct_in_place(p);
    // SAFETY: plain pointer slot
    unsafe { *plain::<usize>(S::kScratchLobbyCopy) = p };
}

pub(crate) fn lobby_copy_from_options() {
    options::ee_gamecpp_options_assign(es_direct::lobby_copy() as *mut c_void, r::lobby_options_ptr() as *const c_void);
}

pub(crate) fn lobby_copy_clear_load_type() {
    // SAFETY: live copied options (`EeAppOptionsFields` is its base)
    unsafe { (*(es_direct::lobby_copy() as *mut crate::app::game_options::EeAppOptionsFields)).mLoadType = 0 };
}

pub(crate) fn options_from_lobby_copy() {
    options::ee_gamecpp_options_assign(r::lobby_options_ptr() as *mut c_void, es_direct::lobby_copy() as *const c_void);
}

pub(crate) fn lobby_header_options(header: usize) -> usize {
    persist_parts::hdr_options(header)
}

pub(crate) fn ll_open_lobby(file: EeScreensShimText, directory: EeScreensShimText) -> i64 {
    // SAFETY: texts live for the call; scratch slot receives the spec
    unsafe { sys::ee_screenscpp_open_save_game_file(file, directory, plain::<usize>(S::kScratchLobbyFile)) as i64 }
}

pub(crate) fn ll_open_check(file: EeScreensShimText, directory: EeScreensShimText) -> i64 {
    // SAFETY: texts live for the call; scratch slot receives the spec
    unsafe { sys::ee_screenscpp_open_save_game_file(file, directory, plain::<usize>(S::kScratchLLCheck)) as i64 }
}

pub(crate) fn ll_options_from_header(header: usize) {
    options::ee_gamecpp_options_assign(
        options_slot(S::kScratchLLOptions) as *mut c_void,
        persist_parts::hdr_options(header) as *const c_void,
    );
}

fn header_max_players(header: usize) -> c_long {
    // SAFETY: live save game header
    unsafe { (*(header as *const persist_parts::EeGameSaveHeaderFields)).mNumPlayers.wrapping_sub(1) as c_long }
}

pub(crate) fn ll_check_start(header: usize) -> bool {
    persist_save::ee_gamecpp_ps_check_saved_options(
        options_slot(S::kScratchLLOptions) as *mut c_void,
        r::lobby_options_ptr() as *mut c_void,
        true,
        header_max_players(header),
    )
}

pub(crate) fn ll_current_from_game() {
    options::ee_gamecpp_options_assign(
        options_slot(S::kScratchLLCurrent) as *mut c_void,
        r::lobby_options_ptr() as *const c_void,
    );
}

pub(crate) fn ll_current_load_type(load_type: u32) {
    // SAFETY: live scratch options (`EeAppOptionsFields` is its base)
    unsafe {
        (*(options_slot(S::kScratchLLCurrent) as *mut crate::app::game_options::EeAppOptionsFields)).mLoadType =
            load_type as c_ulong;
    }
}

pub(crate) fn ll_check_load(header: usize) -> bool {
    persist_save::ee_gamecpp_ps_check_saved_options(
        options_slot(S::kScratchLLOptions) as *mut c_void,
        options_slot(S::kScratchLLCurrent) as *mut c_void,
        false,
        header_max_players(header),
    )
}

// ---- display, post-game window, screens calls, mouse entities, PDCS, debug sound, texts, editor start

/// `GXGameSize(percent, windowed, width, height)`.
pub(crate) fn disp_game_size(
    percent: u32,
    windowed: bool,
    width: EeScreensShimULongOut,
    height: EeScreensShimULongOut,
) {
    // SAFETY: caller's out pointers
    unsafe { sys::gx_game_size(percent as c_ulong, windowed, width.0, height.0) };
}

fn form_window_size(form: usize, height: bool) -> u32 {
    let mgr = direct::manager_of(form as Cpp);
    let rast = direct::manager_call(mgr, M::Rasterizer, 0, 0, 0) as usize;
    let screen = direct::manager_call(mgr, M::Screen, 0, 0, 0) as c_ulong;
    // SAFETY: live rasterizer and screen's window (`GEWindow` holds `mRust` at offset 0)
    unsafe {
        let win = (*ee_ge_rast_screen(rast_rust(rast), screen)).window as usize;
        let rust_win = cppobj::plain::<EeGeWin>(win);
        if rust_win.is_null() {
            0
        } else {
            ee_ge_win_size(rust_win, height) as u32
        }
    }
}

pub(crate) fn pgs_window_width(form: usize) -> u32 {
    form_window_size(form, false)
}

pub(crate) fn pgs_window_height(form: usize) -> u32 {
    form_window_size(form, true)
}

/// `gWorld.GetCurrentPlayer()->mSavedGroups.Reset(0x14, true)`.
pub(crate) fn sc_hk_reset_saved() {
    // SAFETY: live current player
    unsafe { ee_sim::units::player_stats::player_record(es_direct::current_player() as u64, 1, 0x14, 1) };
}

/// `MGF(form)->SetUIState(state)`.
pub(crate) fn sc_mg_set_ui_state(form: usize, state: i32) {
    main_form_ffi::set_ui_state_of(form as *mut c_void, state as c_long as i64);
}

/// `MGF(form)->SetEntityGroup(group)`.
pub(crate) fn sc_mg_entity_group(form: usize, group: u32) {
    let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
    // SAFETY: all zero pointers/numbers except `mForm`
    let mut o: EeScreensFormCallObjects = unsafe { core::mem::zeroed() };
    o.mForm = form as *mut c_void;
    let mut call = FormCallHead { o, text: wide(), name: wide(), chat: wide() };
    main_form_ffi::ee_screens_main_form_entity_group(
        &mut call as *mut FormCallHead as *mut c_void,
        group as c_long as i64,
    );
    // SAFETY: temporary strings made above
    unsafe {
        ee_uwstring_delete(call.text.rec);
        ee_uwstring_delete(call.name.rec);
        ee_uwstring_delete(call.chat.rec);
    }
}

/// `static_cast<EEUnit*>(unit->mTileNode->mNext)`.
pub(crate) fn sc_unit_next(unit: usize) -> usize {
    r::unit_tile_next(unit)
}

const SCREENS_AXES: [c_ulong; 4] = [
    ISMouseEntity::kMouseXAxis as c_ulong,
    ISMouseEntity::kMouseYAxis as c_ulong,
    ISMouseEntity::kMouseMiddleButton as c_ulong,
    ISMouseEntity::kMouseZAxis as c_ulong,
];

/// `gISMouse->GetEntity(kScreensAxes[axis & 3], kScratchScreensMouse)`.
pub(crate) fn sc_mouse_entity_load(axis: u32) {
    // SAFETY: system mouse and plain pointer scratch slot
    unsafe {
        ee_input_mouse_entity(
            system_mouse(),
            SCREENS_AXES[(axis & 3) as usize],
            plain::<*const EeInputEntity>(S::kScratchScreensMouse),
        )
    };
}

pub(crate) fn sc_mouse_entity_value() -> i64 {
    ee_input_entity_value(ptr_slot(S::kScratchScreensMouse) as *const EeInputEntity) as i64
}

pub(crate) fn sc_mouse_entity_normalized() -> i64 {
    ee_input_entity_normalized_value(ptr_slot(S::kScratchScreensMouse) as *const EeInputEntity) as i64
}

fn pdcs_control(index: c_ulong) -> Cpp {
    let mgr = direct::manager_of(core::ptr::null_mut());
    let form = direct::form_by_id(mgr, EEFormID::kFormPredefinedCiv as c_ulong);
    direct::control(form, index)
}

/// `EEScreensPdcsControl(4)->DeleteAllEntries()`.
pub(crate) fn sc_pdcs_clear_stats() {
    direct::list_op(pdcs_control(4), EeUiOp::ListDeleteAll, 0, 0, 0);
}

/// `EEScreensPdcsControl(3)->ResetSelection()`.
pub(crate) fn sc_pdcs_reset() {
    direct::list_call(pdcs_control(3), EeUiListCall::ChangeSelectionIndex, 0, 0);
}

fn dsu_model_sound(second: bool, index: usize) {
    // SAFETY: live debug-sound unit, its complex unit, class links, and graphic object model
    unsafe {
        let unit = ptr_slot(S::kScratchDsuUnit);
        let complex = (*((unit + ee_sim::world::heads::UNIT_FIELDS)
            as *const ee_sim::world::unit_fields::EeUnitsUnitFields))
            .mComplexUnit as usize;
        let class = (*((complex + ee_sim::world::heads::UNIT_FIELDS)
            as *const ee_sim::world::unit_fields::EeUnitsUnitFields))
            .mUnitClass as usize;
        let links = (class + ee_sim::world::layout::layout().class_links as usize)
            as *const ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks;
        let model = (*links).mModel as usize;
        let gfx = ee_render::gfx::effect_reads::layout();
        let off = if second { gfx.gobj_sounds2 } else { gfx.gobj_sounds1 } as usize;
        let sound = *((model + off + index * core::mem::size_of::<usize>()) as *const usize);
        *plain::<usize>(S::kScratchDebugSound) = sound;
    }
}

pub(crate) fn sc_dsu_sound7() {
    dsu_model_sound(false, 0);
}
pub(crate) fn sc_dsu_sound8() {
    dsu_model_sound(true, 0);
}
pub(crate) fn sc_dsu_sound9() {
    dsu_model_sound(false, 13);
}
pub(crate) fn sc_dsu_sound10() {
    dsu_model_sound(true, 13);
}

/// `EEScratch<EESoundObject*>(kScratchDebugSound)->SetVolume(volume)`.
pub(crate) fn sc_dsu_volume(volume: f32) {
    let sound = ptr_slot(S::kScratchDebugSound) as *mut EeGameSound;
    // SAFETY: live `EESoundObject` (`EeGameSound`)
    unsafe { (*sound).fields.mVolume = volume };
}

/// `EECampaignOf(kScratchPgsCampaign).Load(kScratchPgsFileName, kScratchPgsError, false)`.
pub(crate) fn tp_pgs_campaign_load() -> u32 {
    let m = ptr_slot(S::kScratchPgsCampaign) as *const EeScreensCampaignForm;
    let file_w = str_direct::scratch(S::kScratchPgsFileName);
    let err = str_direct::scratch_handle(S::kScratchPgsError).cast();
    // SAFETY: live campaign manager, live filename string, live error handle
    unsafe { crate::campaign::ee_campaign_load((*m).mCampaign, ee_uwstring_text(file_w), err, false) as u32 }
}

/// `kScratchTextProgress->Load(UWideString("default"), EECampaignForm()->mCampaignName, EECampaignForm()->mChecksum, false)`.
pub(crate) fn tt_cs_progress_load() -> i64 {
    let prog_cxx = ptr_slot(S::kScratchTextProgress) as *const *mut crate::campaign::EeCampaignProgress;
    let cfm = crate::campaign::ee_campaign_form_manager() as *const EeScreensCampaignForm;
    // SAFETY: live `EECampaignProgress` (first member `mRust`) and live campaign form manager
    unsafe {
        let name = ee_uwstring_text((*cfm).mCampaignName.rec);
        crate::campaign::ee_campaign_progress_load(*prog_cxx, c"default".as_ptr(), name, (*cfm).mChecksum, false) as i64
    }
}

/// `EEShimOut(out, UWideString(EECPAIText(ai->name, ai->name_len).c_str()))`.
pub(crate) fn tt_engine_ai_name(ai: usize, out: EeScreensShimOut) {
    // SAFETY: caller's live `EeCpAiEntry`
    let e = unsafe { &*(ai as *const crate::cp_engine::EeCpAiEntry) };
    let bytes = if e.name.is_null() || e.name_len == 0 {
        &[][..]
    } else {
        // SAFETY: `name` holds `name_len` bytes
        unsafe { core::slice::from_raw_parts(e.name, e.name_len) }
    };
    let mut z: Vec<u8> = bytes.iter().copied().take_while(|&b| b != 0).collect();
    z.push(0);
    str_direct::out_wide_of_text(out, z.as_ptr() as *const c_char);
}

#[repr(C)]
struct ManagerCallHead {
    o: EeScreensManagerCallObjects,
    names: [EeUWideStringObj; 2],
}

/// `manager->StartScenarioEditor()`.
pub(crate) fn rc_start_editor(manager: usize) {
    let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
    let mut call = ManagerCallHead {
        o: EeScreensManagerCallObjects { mManager: manager as *mut c_void, mMouse: core::ptr::null() },
        names: [wide(), wide()],
    };
    crate::screens::ui_manager_ffi::ee_screens_ui_manager_start_editor(
        &mut call as *mut ManagerCallHead as *mut c_void,
    );
    // SAFETY: temporary strings made above
    unsafe {
        ee_uwstring_delete(call.names[0].rec);
        ee_uwstring_delete(call.names[1].rec);
    }
}

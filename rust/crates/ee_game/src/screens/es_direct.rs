//! The screens' calls answered in Rust that were one-statement `ee_screenscpp_*` shims of EEScreens.cpp (LLE/UI
//! round 10): the calls of [`Cpp`](crate::screens::game_cpp::Cpp) marked `= es_direct::name` in game_cpp.rs. Each
//! C++ statement only called what is already Rust (a lock's, the WON object's, the user interface thread's posts, the
//! physics' post, the clock, the window's platform calls, the texture manager's), read or wrote a global Rust stores,
//! or kept a plain value in a scratch slot; Rust now makes that call itself.
// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]

use core::ffi::{c_long, c_ulong, c_void};
use core::sync::atomic::{AtomicUsize, Ordering};

use ee_base::ts::{
    ee_ts_lock_read, ee_ts_lock_read_unlock, ee_ts_lock_write, ee_ts_lock_write_unlock, ee_ts_section_enter,
    ee_ts_section_leave, EeTsLock, EeTsSection,
};
use ee_won_lobby::wonnet::{ee_won_wonnet_call, EeWonNet, EeWonNetCall};

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals::{get, set};
use crate::gamecpp::records;
use crate::screens::scratch::{ee_screens_scratch, EeScreensScratch as S};

// ---- the helpers

/// `gWorld.mLobbyOptions.mLock` (`GetLock()`).
fn options_lock() -> *const EeTsLock {
    // SAFETY: the world's options live for the process; their lock member holds the Rust lock
    unsafe { *((records::lobby_options_ptr() + gobj::OPT_LOCK) as *const *const EeTsLock) }
}

/// `gWonNet` (a WON object Rust made).
fn won() -> *const EeWonNet {
    get!(gWonNet) as *const EeWonNet
}

/// `EEScratch<T>(slot)` of a plain type (its zeros are its value: no constructor runs).
fn plain<T>(slot: S) -> *mut T {
    // SAFETY: a plain slot, sized and aligned for T
    unsafe { ee_screens_scratch(slot, core::mem::size_of::<T>(), core::mem::align_of::<T>(), None) as *mut T }
}

/// `gUserInterface->Post(message, p1, p2)`.
fn ui_post(message: u32, p1: usize, p2: usize) -> c_long {
    let ui = get!(gUserInterface) as *const _;
    // SAFETY: the live UI object (its record heads it)
    unsafe {
        crate::screens::ui_objects_ffi::ee_screens_ui_post(
            ui,
            message,
            p1 as *mut c_void,
            p2 as *mut c_void,
        )
    }
}

/// A global reference's storage (`gobj::gX.0`: the member it names).
fn long_at(r: &gobj::EeRef) -> *mut c_long {
    r.0 as *mut c_long
}

// ---- the lobby options' lock (`gWorld.mLobbyOptions.mLock` / `gWorld.GetLobbyOptions().mLock`)

/// `->WriteLock()`.
pub fn options_write_lock() {
    // SAFETY: the options' live lock
    unsafe { ee_ts_lock_write(options_lock()) }
}

/// `->WriteUnlock()`.
pub fn options_write_unlock() {
    // SAFETY: as options_write_lock
    unsafe { ee_ts_lock_write_unlock(options_lock()) }
}

/// `->ReadLock()`.
pub fn options_read_lock() {
    // SAFETY: as options_write_lock
    unsafe { ee_ts_lock_read(options_lock()) }
}

/// `->ReadUnlock()`.
pub fn options_read_unlock() {
    // SAFETY: as options_write_lock
    unsafe { ee_ts_lock_read_unlock(options_lock()) }
}

pub fn lobby_options_write_lock() {
    options_write_lock()
}

pub fn lobby_options_write_unlock() {
    options_write_unlock()
}

pub fn lobby_options_read_lock() {
    options_read_lock()
}

pub fn lobby_options_read_unlock() {
    options_read_unlock()
}

/// `ee_gamecpp_options_set_defaults(&gWorld.mLobbyOptions)`.
pub fn options_set_defaults() {
    crate::gamecpp::options::ee_gamecpp_options_set_defaults(records::lobby_options_ptr() as *mut c_void)
}

pub fn lobby_options_set_defaults() {
    options_set_defaults()
}

/// `gWorld.GetLobbyOptions().SetLoadType(type)`.
pub fn lobby_options_set_load_type(load_type: i32) {
    records::lobby_options().mLoadType = load_type as u32 as c_ulong;
}

/// `&gWorld.mLobbyOptions`.
pub fn game_options_ptr() -> usize {
    records::lobby_options_ptr()
}

/// `gWorld.mGhostUnitsLock->Enter()`.
pub fn ghosts_lock_enter() {
    // SAFETY: the world's live section
    unsafe { ee_ts_section_enter(records::g_fields().mGhostUnitsLock as *const EeTsSection) }
}

/// `gWorld.mGhostUnitsLock->Leave()`.
pub fn ghosts_lock_leave() {
    // SAFETY: as ghosts_lock_enter
    unsafe { ee_ts_section_leave(records::g_fields().mGhostUnitsLock as *const EeTsSection) }
}

// ---- plain globals

/// `gLocalPlayerOut = value`.
pub fn set_local_player_out(value: bool) {
    set!(gLocalPlayerOut, value);
}

/// `gCameraFollowing = following`.
pub fn set_camera_following(following: bool) {
    set!(gCameraFollowing, following);
}

/// `gFreeCamera`.
pub fn gv_free_camera() -> bool {
    get!(gFreeCamera)
}

/// `gCameraMaxZoom`.
pub fn gv_max_zoom() -> f32 {
    get!(gCameraMaxZoom)
}

/// `gDifficultyLevel = level` (the settings' computer player difficulty).
pub fn set_difficulty_level(level: i32) {
    // SAFETY: the reference's member of gGamePreferences
    unsafe { *long_at(&gobj::gDifficultyLevel) = level as c_long }
}

/// `gDifficultyLevel2 = level` (the last game options' difficulty).
pub fn set_difficulty_level2(level: i32) {
    // SAFETY: as set_difficulty_level
    unsafe { *long_at(&gobj::gDifficultyLevel2) = level as c_long }
}

/// `gDifficultyLevel`.
pub fn gv_difficulty() -> i32 {
    // SAFETY: as set_difficulty_level
    unsafe { *long_at(&gobj::gDifficultyLevel) as i32 }
}

/// `gHiddenUnitsMode = mode`.
pub fn sc_mg_set_hidden_mode(mode: u32) {
    // SAFETY: as set_difficulty_level
    unsafe { *long_at(&gobj::gHiddenUnitsMode) = mode as c_long }
}

/// `gHiddenUnitsMode`.
pub fn gv_hidden_mode() -> i32 {
    // SAFETY: as set_difficulty_level
    unsafe { *long_at(&gobj::gHiddenUnitsMode) as i32 }
}

/// `gZoomEnabled`.
pub fn gv_zoom_enabled() -> bool {
    // SAFETY: the reference's member of gGamePreferences (a bool)
    unsafe { *(gobj::gZoomEnabled.0 as *const bool) }
}

/// `gGameStateLoadType = type`.
pub fn set_game_state_load_type(load_type: i32) {
    // SAFETY: the reference's member of gGameState
    unsafe { *long_at(&gobj::gGameStateLoadType) = load_type as c_long }
}

/// `gGameState.mGameOptions.SetIsMultiplayer(false)`.
pub fn game_state_single() {
    // SAFETY: the reference's member of gGameState (a bool)
    unsafe { *(gobj::gGameStateIsMultiplayer.0 as *mut bool) = false }
}

/// `gSoundManager`.
pub fn gv_sound_manager() -> usize {
    get!(gSoundManager) as usize
}

/// `gConductor != NULL`.
pub fn gv_has_conductor() -> bool {
    !get!(gConductor).is_null()
}

/// `gCommunications != NULL`.
pub fn gv_comms() -> bool {
    !get!(gCommunications).is_null()
}

/// `EEScratch<unsigned long>(kScratchLobbyStartTime) = TMGetTime()`.
pub fn lobby_start_time_now() {
    // SAFETY: the plain slot
    unsafe { *plain::<c_ulong>(S::kScratchLobbyStartTime) = ee_base::time::ee_time_get() as c_ulong }
}

// ---- the saved main game form (0x563144, gSavedMainGameForm: only the screens read it)

static SAVED_MAIN_FORM: AtomicUsize = AtomicUsize::new(0);

/// `gSavedMainGameForm = gUIManager->GetMainGameForm()`.
pub fn save_main_game_form() {
    SAVED_MAIN_FORM.store(records::ui_manager().mMainGameForm as usize, Ordering::Relaxed);
}

/// `gSavedMainGameForm = NULL`.
pub fn rc_forget_main_form() {
    SAVED_MAIN_FORM.store(0, Ordering::Relaxed);
}

/// `gSavedMainGameForm != NULL`.
pub fn gv_saved_main_form() -> bool {
    SAVED_MAIN_FORM.load(Ordering::Relaxed) != 0
}

/// `gUserInterface->OpenForm(gSavedMainGameForm)`.
pub fn rc_open_saved_main_form() {
    ui_post(0x40d, SAVED_MAIN_FORM.load(Ordering::Relaxed), 0);
}

// ---- the WON object (`gWonNet`)

/// `gWonNet`.
pub fn won_net() -> usize {
    won() as usize
}

/// `gWonNet = NULL`.
pub fn sc_won_net_clear() {
    set!(gWonNet, core::ptr::null_mut());
}

/// `gWonNet->ClearGameList()`.
pub fn won_clear_game_list() {
    // SAFETY: the live WON object
    unsafe { ee_won_wonnet_call(won(), EeWonNetCall::ClearGameList, 0, 0, 0) };
}

/// `gWonNet->RejoinRoom(flag)`.
pub fn won_rejoin_room(flag: bool) -> bool {
    // SAFETY: as won_clear_game_list
    unsafe { ee_won_wonnet_call(won(), EeWonNetCall::RejoinRoom, flag as isize, 0, 0) != 0 }
}

/// `gWonNet->LeaveRoom()`.
pub fn won_leave_room() {
    // SAFETY: as won_clear_game_list
    unsafe { ee_won_wonnet_call(won(), EeWonNetCall::LeaveRoom, 0, 0, 0) };
}

// ---- the window's platform calls (platform/PlatWindow.h: ee_base's)

/// cbindgen:ignore
mod plat {
    extern "C" {
        pub fn srand(seed: core::ffi::c_uint);
        pub fn rand() -> core::ffi::c_int;
        pub fn PlatWindowSetFixedSize(window: *mut core::ffi::c_void, fixed: i32);
        pub fn PlatWindowSetFullscreen(window: *mut core::ffi::c_void, fullscreen: i32) -> i32;
        pub fn PlatWindowSetSize(window: *mut core::ffi::c_void, width: i32, height: i32);
        pub fn PlatWindowGetDisplayLogicalSize(window: *mut core::ffi::c_void, width: *mut i32, height: *mut i32) -> i32;
    }
}

/// `PlatWindowSetFixedSize(window, fixed)`.
pub fn window_set_fixed_size(window: usize, fixed: i32) {
    // SAFETY: the game's live window
    unsafe { plat::PlatWindowSetFixedSize(window as *mut _, fixed) }
}

/// `PlatWindowSetFullscreen(window, full)`.
pub fn window_set_fullscreen(window: usize, full: i32) {
    // SAFETY: as window_set_fixed_size
    unsafe { plat::PlatWindowSetFullscreen(window as *mut _, full) };
}

/// `PlatWindowSetSize(window, width, height)`.
pub fn window_set_size(window: usize, width: i32, height: i32) {
    // SAFETY: as window_set_fixed_size
    unsafe { plat::PlatWindowSetSize(window as *mut _, width, height) }
}

/// `PlatWindowGetDisplayLogicalSize(NULL, width, height)`.
pub fn display_logical_size(
    width: crate::screens::game_cpp::EeScreensShimI32Out,
    height: crate::screens::game_cpp::EeScreensShimI32Out,
) -> i32 {
    // SAFETY: the out arguments are the caller's live numbers
    unsafe { plat::PlatWindowGetDisplayLogicalSize(core::ptr::null_mut(), width.0, height.0) }
}

// ---- the user interface thread's posts (ee/EEUserInterface.h: Rust's)

/// `gUserInterface->PostEvent(event, NULL)`.
pub fn post_event(event: usize) {
    let ui = get!(gUserInterface) as *const _;
    // SAFETY: the live UI object; the event a live C++ event
    unsafe {
        crate::screens::ui_objects_ffi::ee_screens_ui_post_event(
            ui,
            event as *mut c_void,
            core::ptr::null_mut(),
        )
    };
}

/// `gUserInterface->PostPauseInformation(paused)`.
pub fn post_pause_information(paused: bool) {
    ui_post(0x427, paused as usize, 0);
}

/// `gUserInterface->SwitchToForm(form)`.
pub fn uh_switch_to_form(form: usize) {
    ui_post(0x414, form, 0);
}

/// `gUserInterface->PostAction(action)`.
pub fn post_action(action: usize) {
    crate::screens::actions_ffi::ee_screens_actions_post(action as *mut c_void)
}

/// `gUserInterface->ResizeGameScreen(EEMenuWidth(), EEMenuHeight(), true, false)`.
pub fn rc_resize_menu() {
    let s = records::settings();
    let width = crate::gamecpp::posix_main::ee_gamecpp_menu_width(s.mGameWindowWidth, s.mGameWindowHeight);
    crate::screens::ui_calls_ffi::ee_screens_ui_resize_game_screen(
        width as u32,
        crate::gamecpp::posix_main::menu_height() as u32,
        true,
        false,
    );
}

// ---- other Rust calls

/// `gPhysics->mThread->Post(message, NULL, NULL, true)`.
pub fn physics_post(message: u32) {
    crate::physics::ee_physics_post(get!(gPhysics), message);
}

/// `ee_ge_texman_update_mip_filter(gTextureManager->mRust, mode)`.
pub fn rc_mip_filter(mode: u32) {
    let texture_manager = get!(gTextureManager) as *const *mut ee_render::ge::texobj::EeGeTextureManager;
    // SAFETY: the live texture manager (its one member is its Rust object)
    unsafe {
        let manager = *texture_manager;
        ee_render::ge::texobj::ee_ge_texman_update_mip_filter(manager, mode as c_ulong)
    }
}

/// `srand(TMGetTime())`.
pub fn rc_srand_time() {
    // SAFETY: the C library's generator
    unsafe { plat::srand(ee_base::time::ee_time_get()) }
}

/// `rand()`.
pub fn rc_rand() -> u32 {
    // SAFETY: as rc_srand_time
    unsafe { plat::rand() as u32 }
}

// ---- the communications (`gCommunications`: its members are ee_net's, NESynchronousCommunications.h)

use crate::gamecpp::net;
use ee_net::net::ffi_comms::EeNetCommsField;

/// `kSlotNone`, `kSlotServer` (rust/net/msgid.h).
const SLOT_NONE: u8 = 255;
const SLOT_SERVER: u8 = 254;

/// `gCommunications->IsServer()`.
pub fn gv_is_server() -> bool {
    !net::global().server.is_null()
}

/// `gCommunications->IsClient()`.
pub fn gv_is_client() -> bool {
    net::global().is_client()
}

/// `gCommunications->GetIsMultiplayerSession()`.
pub fn gv_multiplayer_session() -> bool {
    net::global().get(EeNetCommsField::IsMultiplayerSession) != 0
}

pub fn comms_multiplayer() -> bool {
    gv_multiplayer_session()
}

pub fn uh_comms_multiplayer() -> bool {
    gv_multiplayer_session()
}

/// `gCommunications->GetNumberOfCTsProcessedInPhysics()`.
pub fn gv_cts_processed() -> u32 {
    net::global().get(EeNetCommsField::CtsProcessed)
}

/// `gCommunications->GetNumberOfCTsProcessedInPhysics() > 0`.
pub fn uh_comms_started() -> bool {
    gv_cts_processed() > 0
}

/// `gCommunications->GetNumHumanPlayers()`.
pub fn gv_humans() -> u32 {
    net::global().get(EeNetCommsField::NumHumanPlayers) as u8 as u32
}

/// `gCommunications->ProcessLocalUserInput(message, kSlotServer)`.
pub fn send_to_server(message: usize) {
    net::global().local_input(message as *mut c_void, SLOT_SERVER);
}

/// `gCommunications->ProcessGuaranteedLocalUserInput(message, kSlotNone)`.
fn guaranteed_local(message: *mut c_void) {
    let n = net::global();
    if n.server.is_null() {
        ee_net::net::ffi_client::ee_net_cl_process_user_input(n.client, message, SLOT_NONE, true);
    } else {
        ee_net::net::ffi_server::ee_net_sv_process_local_user_input(n.server, message, SLOT_NONE);
    }
}

/// `ProcessGuaranteedLocalUserInput(ee_gamecpp_new_full_player(&slot, &slot.mName), kSlotNone)` of the lobby
/// options' slot `index`.
pub fn send_full_player(index: u32) {
    let slot = gobj::opt_slot(records::lobby_options_ptr(), index);
    // SAFETY: the lobby options' live slot and its name
    let message = unsafe {
        crate::gamecpp::mrecord::ee_gamecpp_new_full_player(slot as *const _, gobj::opt_slot_name(records::lobby_options_ptr(), index) as *const c_void)
    };
    guaranteed_local(message);
}

/// `ProcessGuaranteedLocalUserInput(ee_gamecpp_new_full_options(&gWorld.mLobbyOptions, &...mMapType), kSlotNone)`.
pub fn send_full_options() {
    let o = records::lobby_options_ptr();
    // SAFETY: the lobby options and their map type
    let message =
        unsafe { crate::gamecpp::mrecord::ee_gamecpp_new_full_options(o as *const _, (o + gobj::OPT_MAP_TYPE) as *const c_void) };
    guaranteed_local(message);
}

/// The server of `gCommunications` (the game's only server class is EEServer).
fn server() -> *const ee_net::net::ffi_server::EeNetServer {
    net::global().server
}

/// `dynamic_cast<EEServer*>(gCommunications)`: the object when it is a server, else NULL.
pub fn server_dynamic() -> usize {
    if server().is_null() {
        0
    } else {
        get!(gCommunications) as usize
    }
}

/// `server->GetIsGamePaused()`.
pub fn server_paused(server: usize) -> bool {
    net::net(server as *const c_void).get(EeNetCommsField::IsGamePaused) != 0
}

/// `server->PauseGame()`.
pub fn server_pause(server: usize) {
    ee_net::net::ffi_server::ee_net_sv_pause_game(net::net(server as *const c_void).server, true)
}

/// `static_cast<EEServer*>(gCommunications)->StartThreads()`.
pub fn server_start_threads() {
    ee_net::net::ffi_server::ee_net_sv_start_threads(server())
}

/// `->StopPing()`.
pub fn server_stop_ping() {
    net::global().sv_set(ee_net::net::ffi_server::EeNetSvSet::Ping, 0)
}

/// `->StartPing()`.
pub fn rc_le_start_ping() {
    net::global().sv_set(ee_net::net::ffi_server::EeNetSvSet::Ping, 1)
}

/// `->AllowNewPlayers(allow)`.
pub fn server_allow_new_players(allow: bool) {
    ee_net::net::ffi_server::ee_net_sv_allow_new_players(server(), allow)
}

/// `->SetGameState(state)` (an unsigned char).
pub fn server_set_game_state(state: u32) {
    net::global().sv_set(ee_net::net::ffi_server::EeNetSvSet::GameState, state as u8 as u32)
}

/// `->AbortXfer(id)`.
pub fn server_abort_xfer(id: u32) {
    ee_net::net::ffi_server::ee_net_sv_abort_xfer(server(), id)
}

// ---- the scenario intro's manager (`EEUISCIFormManager::Get()`: its record's flags and Rust members)

use crate::screens::hud_fields::EeScreensSciFormFields as SciF;
use crate::screens::sci_calls::ffi as sci;
use crate::screens::uit_direct::with_rec;

/// `EEUISCIFormManager::Get()`'s record over `f`.
fn with_intro<R>(f: impl FnOnce(&mut SciF) -> R) -> R {
    let m = sci::ee_screens_sci_get();
    with_rec!(m, SciForm, SciF, |r| f(r))
}

/// `->mIsInGame`.
pub fn gv_intro_in_game() -> bool {
    with_intro(|r| r.mIsInGame)
}

/// `->mIsLoadingFromGame`.
pub fn gv_intro_loading() -> bool {
    with_intro(|r| r.mIsLoadingFromGame)
}

/// `->mIsCampaign`.
pub fn gv_intro_campaign() -> bool {
    with_intro(|r| r.mIsCampaign)
}

/// `->mScrollBriefingToEnd`.
pub fn gv_intro_scroll() -> bool {
    with_intro(|r| r.mScrollBriefingToEnd)
}

/// `->mIsLoadingFromGame = value`.
pub fn uh_intro_set_loading_from_game(value: bool) {
    with_intro(|r| r.mIsLoadingFromGame = value)
}

/// `->mIsInGame = value`.
pub fn uh_intro_set_in_game(value: bool) {
    with_intro(|r| r.mIsInGame = value)
}

/// `(&->mIsInGame)[which] = value`: mIsInGame, mIsLoadingFromGame, mIsCampaign, mScrollBriefingToEnd.
pub fn intro_set_flag(which: u32, value: bool) {
    with_intro(|r| match which {
        0 => r.mIsInGame = value,
        1 => r.mIsLoadingFromGame = value,
        2 => r.mIsCampaign = value,
        3 => r.mScrollBriefingToEnd = value,
        _ => {}
    })
}

/// `ee_screens_sci_get_map(Get(), spec)`.
pub fn intro_get_map(spec: usize) {
    sci::ee_screens_sci_get_map(sci::ee_screens_sci_get(), spec);
}

/// `ee_screens_sci_get_sound(Get(), spec)`.
pub fn intro_get_sound(spec: usize) {
    sci::ee_screens_sci_get_sound(sci::ee_screens_sci_get(), spec);
}

/// `ee_screens_sci_open_map(Get())`.
pub fn intro_open_map() -> bool {
    sci::ee_screens_sci_open_map(sci::ee_screens_sci_get())
}

/// `ee_screens_sci_has_media(Get())`.
pub fn uh_intro_has_media() -> bool {
    sci::ee_screens_sci_has_media(sci::ee_screens_sci_get())
}

// ---- the chat log's system lines (`gUserInterface->AddChatLogEntry(text, y)`: EEUserInterface.h, Rust's)

/// `AddChatLogEntry(GEColor(1, 1, 1), " > ", text, kWorldChatLogDisplayTime * 3, 2)`: posted as message 0x418.
fn chat_log_line(t: crate::screens::game_cpp::EeScreensShimText) {
    let text = str_direct::shim_c_text(t);
    let time = ee_data::tables::ee_data_world_entry(ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as u32)
        .mLongValue
        .wrapping_mul(3);
    let head = crate::screens::chat_log_ffi::EeScreensChatLogHead { colour: [1.0, 1.0, 1.0], kind: 2, time: time as u32 };
    let entry = crate::screens::chat_log_ffi::ee_screens_chat_entry_new(
        head,
        c" > ".as_ptr(),
        text.as_ptr() as *const core::ffi::c_char,
    );
    ui_post(0x418, entry as usize, 0);
}

/// `gUserInterface->AddChatLogEntry(EEShimText(text), value)`.
pub fn add_chat_log(text: crate::screens::game_cpp::EeScreensShimText, _value: i32) {
    chat_log_line(text)
}

/// `gUserInterface->AddChatLogEntry(EEShimText(text), 0)`.
pub fn tp_mg_chat_log(text: crate::screens::game_cpp::EeScreensShimText) {
    chat_log_line(text)
}

/// `gUserInterface->PostEnterScenarioEditor(gUIManager->GetInScenarioEditor())`.
pub fn post_enter_scenario_editor() -> i32 {
    ui_post(0x411, records::ui_manager().mInScenarioEditor as usize, 0) as i32
}

// ---- the lobby options' strings (UWideString handles: str_direct's record calls)

use crate::screens::game_cpp::{EeScreensShimOut, EeScreensShimText};
use crate::screens::str_direct;

/// `gWorld.mLobbyOptions.mMapType = EEShimText(text)`.
pub fn tp_le_map_type(text: EeScreensShimText) {
    let w = str_direct::wide_at((records::lobby_options_ptr() + gobj::OPT_MAP_TYPE) as *const c_void);
    str_direct::assign_shim_text(w, text);
}

/// A slot's name (`GOP(p)->mName`).
fn slot_name(p: usize) -> *mut ee_base::ustring::EeUWideString {
    let o = records::lobby_options_ptr();
    str_direct::wide_at((p + gobj::opt_slot_name(o, 0) - gobj::opt_slot(o, 0)) as *const c_void)
}

/// `GOP(p)->mName = EEShimText(name)`.
pub fn lp_set_name(p: usize, name: EeScreensShimText) {
    str_direct::assign_shim_text(slot_name(p), name);
}

/// `EEShimOut(out, GOP(p)->mName)`.
pub fn lp_name(p: usize, out: EeScreensShimOut) {
    str_direct::out_wide(out, slot_name(p));
}

/// `gWorld.GetLobbyOptions().mPlayers[slot].mName = EEShimText(name)`.
pub fn lobby_player_set_name(slot: u32, name: EeScreensShimText) {
    lp_set_name(gobj::opt_slot(records::lobby_options_ptr(), slot), name);
}

/// `&GOPT(options)->mPlayers[index]`.
pub fn options_player(options: usize, index: u32) -> usize {
    gobj::opt_slot(options, index)
}

/// `gGamePreferences.mSettings.mLastQuickSave = EEShimText(name)`.
pub fn settings_set_last_quick_save(name: EeScreensShimText) {
    let w = str_direct::wide_at((gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_LAST_QUICK_SAVE) as *const c_void);
    str_direct::assign_shim_text(w, name);
}

// ---- the scratch slots of plain values (pointers and numbers: their zeros are their value)

/// `EEScratch<T*>(slot)`'s pointer.
fn ptr_slot(slot: S) -> usize {
    // SAFETY: the plain slot
    unsafe { *plain::<usize>(slot) }
}

/// `EEScratch<T*>(slot) = NULL`.
fn clear_slot(slot: S) {
    // SAFETY: the plain slot
    unsafe { *plain::<usize>(slot) = 0 }
}

/// `EEScratch<EEGameOptionsPlayer*>(kScratchLobbyBoot)`.
pub fn lobby_boot() -> usize {
    ptr_slot(S::kScratchLobbyBoot)
}

pub fn lobby_boot_clear() {
    clear_slot(S::kScratchLobbyBoot)
}

pub fn lobby_file_clear() {
    clear_slot(S::kScratchLobbyFile)
}

pub fn lobby_file() -> usize {
    ptr_slot(S::kScratchLobbyFile)
}

pub fn lobby_header() -> usize {
    ptr_slot(S::kScratchLobbyHeader)
}

/// `EEScratch<EEPSaveGameHeader*>(kScratchLobbyHeader) != NULL`.
pub fn gv_has_header() -> bool {
    lobby_header() != 0
}

/// `EEScratch<EEPSaveGameHeader*>(kScratchLobbyHeader) && EEScratch<FSFileSpec*>(kScratchLobbyFile)`.
pub fn lobby_has_file() -> bool {
    lobby_header() != 0 && lobby_file() != 0
}

pub fn lobby_copy() -> usize {
    ptr_slot(S::kScratchLobbyCopy)
}

pub fn lobby_copy_exists() -> bool {
    lobby_copy() != 0
}

pub fn cem_spec_clear() {
    clear_slot(S::kScratchCampaignEditorSpec)
}

pub fn cem_file_clear() {
    clear_slot(S::kScratchCampaignEditorFile)
}

pub fn protocol_clear() {
    clear_slot(S::kScratchShimProtocol)
}

pub fn ll_check_clear() {
    clear_slot(S::kScratchLLCheck)
}

pub fn ll_check_file() -> usize {
    ptr_slot(S::kScratchLLCheck)
}

pub fn tt_adapters_protocol_clear() {
    clear_slot(S::kScratchAdaptersProtocol)
}

pub fn tt_adapters_has_protocol() -> bool {
    ptr_slot(S::kScratchAdaptersProtocol) != 0
}

pub fn sc_mouse_entity_clear() {
    clear_slot(S::kScratchScreensMouse)
}

pub fn sc_mouse_entity_present() -> bool {
    ptr_slot(S::kScratchScreensMouse) != 0
}

pub fn sc_dsu_clear() {
    clear_slot(S::kScratchDebugSound)
}

pub fn sc_dsu_unit_clear() {
    clear_slot(S::kScratchDsuUnit)
}

pub fn sc_dsu_has_sound() -> bool {
    ptr_slot(S::kScratchDebugSound) != 0
}

/// `EEScratch<EECampaignFormManager*>(kScratchPgsCampaign) = EECampaignFormManager::Get()`.
pub fn tp_pgs_campaign_get() {
    // SAFETY: the plain slot
    unsafe { *plain::<usize>(S::kScratchPgsCampaign) = crate::campaign::ee_campaign_form_manager() as usize }
}

/// `EEScratch<unsigned char>(kScratchCEMByte)`.
pub fn cem_file_byte() -> u32 {
    // SAFETY: the plain slot
    unsafe { *plain::<u8>(S::kScratchCEMByte) as u32 }
}

// ---- the chat log's colour (`EEScratch<GEColor>(kScratchChatLogColour)`, made white as GEColor() makes it)

/// `EEScratchMake<GEColor>`: `GEColor()`, white.
unsafe extern "C" fn make_colour(at: *mut c_void) {
    // SAFETY: the slot's fresh memory, sized and aligned for three floats
    unsafe { *(at as *mut [f32; 3]) = [1.0; 3] };
}

/// The colour's red, green and blue.
fn colour() -> *mut [f32; 3] {
    // SAFETY: the colour's slot (three floats), made white
    unsafe { ee_screens_scratch(S::kScratchChatLogColour, 12, 4, Some(make_colour)) as *mut [f32; 3] }
}

pub fn cl_red() -> f32 {
    // SAFETY: the live slot
    unsafe { (*colour())[0] }
}

pub fn cl_green() -> f32 {
    // SAFETY: the live slot
    unsafe { (*colour())[1] }
}

pub fn cl_blue() -> f32 {
    // SAFETY: the live slot
    unsafe { (*colour())[2] }
}

pub fn cl_set_red(v: f32) {
    // SAFETY: the live slot
    unsafe { (*colour())[0] = v }
}

pub fn cl_set_green(v: f32) {
    // SAFETY: the live slot
    unsafe { (*colour())[1] = v }
}

pub fn cl_set_blue(v: f32) {
    // SAFETY: the live slot
    unsafe { (*colour())[2] = v }
}

// ---- the world, the settings, the tables, the campaign manager, the rasterizers, the sound manager

/// `gWorld.GetCurrentPlayer()`.
pub fn current_player() -> usize {
    records::world_current_player(records::g_world())
}

/// `gWorld.GetUnit(id)`.
pub fn world_unit(id: u64) -> usize {
    crate::rts::world::g_world_unit(id as c_ulong)
}

/// `gGamePreferences.GetSettings().mWindowMode`.
pub fn settings_window_mode() -> u32 {
    records::settings().mWindowMode as u32
}

/// `gWorldTable.GetLongValue(kWorldCivilizationBuilderPoints)`.
pub fn civ_builder_points() -> i32 {
    ee_data::tables::ee_data_world_entry(ee_data::world_constants::EEWorldConstant::kWorldCivilizationBuilderPoints as u32)
        .mLongValue
}

/// `ee_campaign_update_checksum(EECampaignFormManager::Get())`.
pub fn campaign_update_checksum() {
    // SAFETY: the live manager
    unsafe { crate::campaign::ee_campaign_update_checksum(crate::campaign::ee_campaign_form_manager()) }
}

pub fn rc_campaign_update_checksum() {
    campaign_update_checksum()
}

/// `EECampaignFormManager::GetBuiltInCampaign(EEShimText(text))`.
pub fn cem_built_in(text: EeScreensShimText) -> u32 {
    let name = str_direct::shim_c_text(text);
    // SAFETY: a C string
    unsafe { crate::campaign::ee_campaign_built_in(name.as_ptr() as *const core::ffi::c_char) as u32 }
}

pub fn tp_campaign_built_in(text: EeScreensShimText) -> u32 {
    cem_built_in(text)
}

/// `GERasterizer::GetRasterizerCount()`.
pub fn rasterizer_count() -> u32 {
    ee_render::ge::rastobj::ee_ge_rast_list(2, core::ptr::null_mut(), 0) as usize as u32
}

pub fn gv_rasterizer_count() -> u32 {
    rasterizer_count()
}

/// `gSoundManager->SetLatency(milliseconds)`.
pub fn sound_set_latency(milliseconds: u32) {
    let manager = get!(gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
    // SAFETY: the live sound manager (the C++ object is its Rust object)
    unsafe { ee_audio::sound::managerobj::ee_sound_manager_set_latency(manager, milliseconds) };
}

/// `gSoundManager->RegisterOneShotSound(sample, id)`.
pub fn sound_register_one_shot(sample: u32, id: u32) {
    let manager = get!(gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
    // SAFETY: as sound_set_latency
    unsafe { ee_audio::sound::managerobj::ee_sound_manager_register_one_shot(manager, sample, id) };
}

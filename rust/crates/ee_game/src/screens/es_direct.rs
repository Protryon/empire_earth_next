//! The screens' calls answered in Rust that were one-statement `ee_screenscpp_*` shims of EEScreens.cpp (LLE/UI
//! round 10): the calls of [`Cpp`](crate::screens::game_cpp::Cpp) marked `= es_direct::name` in game_cpp.rs. Each
//! C++ statement only called what is already Rust (a lock's, the WON object's, the user interface thread's posts, the
//! physics' post, the clock, the window's platform calls, the texture manager's), read or wrote a global Rust stores,
//! or kept a plain value in a scratch slot; Rust now makes that call itself.
// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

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
    // SAFETY: the live UI object (its record heads it)
    unsafe {
        crate::screens::ui_objects_ffi::ee_screens_ui_post(
            get!(gUserInterface) as *const _,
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
    // SAFETY: the live UI object; the event a live C++ event
    unsafe {
        crate::screens::ui_objects_ffi::ee_screens_ui_post_event(
            get!(gUserInterface) as *const _,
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
    // SAFETY: the live texture manager (its one member is its Rust object)
    unsafe {
        let manager = *(get!(gTextureManager) as *const *mut ee_render::ge::texobj::EeGeTextureManager);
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

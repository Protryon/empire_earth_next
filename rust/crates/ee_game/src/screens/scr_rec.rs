//! EEScreens.cpp's member shims Rust answers itself (LLE/UI lane, round 4, the data records pass): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= scr_rec::name` in game_cpp.rs. Each was a one-statement C++
//! shim that read or wrote one member of a Rust `#[repr(C)]` record a C++ class derives from: the game options'
//! and their players' (`EeAppOptionsFields`, `EeAppOptionsPlayerFields`, each its class's first base), the
//! settings', the camera's, the mouse's, the units', the scenario intro manager's and the main game form's. The
//! reaches are uit_direct.rs' helpers.
//!
//! The C++ casts are kept (`long` sign-extends, `unsigned long` zero-extends); where the C++ would have crashed on
//! a NULL object, the Rust answers 0 or does nothing.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use core::ffi::{c_long, c_ulong};

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::screens::uit_direct::with_options;

// ---- the game options (`GOPT(o)`: the lobby's or the game's; `gWorld.mLobbyOptions`; gGameState's)

/// `GOPT(o)`'s record (its first base, at the object's start) over `f` (`default` for NULL).
fn with_opt<R>(o: usize, default: R, f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    if o == 0 {
        return default;
    }
    // SAFETY: the shim's contract: a live EEGameOptions, whose plain members are its first base
    f(unsafe { &mut *(o as *mut EeAppOptionsFields) })
}

/// `gWorld.mLobbyOptions`' record over `f`.
fn with_lobby<R>(f: impl FnOnce(&mut EeAppOptionsFields) -> R) -> R {
    use crate::gamecpp::{rec, O};
    // SAFETY: the world's lobby options (a member of the static gWorld), its first base
    f(unsafe { &mut *rec::<EeAppOptionsFields>(O::LobbyOptions, 0) })
}

pub(crate) fn options_set_load_type(load_type: i32) {
    with_lobby(|o| o.mLoadType = load_type as c_ulong)
}
pub(crate) fn options_set_multiplayer(multiplayer: bool) {
    with_lobby(|o| o.mIsMultiplayer = multiplayer)
}
pub(crate) fn options_set_difficulty(level: i32) {
    with_lobby(|o| o.mDifficulty = level as c_ulong)
}
/// `gWorld.GetLobbyOptions().mIsMultiplayer = false`.
pub(crate) fn world_lobby_single() {
    with_lobby(|o| o.mIsMultiplayer = false)
}
/// `gGameState.mGameOptions.mIsMultiplayer = multiplayer` (gGameStateIsMultiplayer is its address).
pub(crate) fn sc_game_state_multiplayer(multiplayer: bool) {
    // SAFETY: the reference global's constant address of gGameState's bool member
    unsafe { *crate::gamecpp::global_objects::gGameStateIsMultiplayer.0 = multiplayer as u8 }
}

/// `(int64_t)mLoadType` and the other `unsigned long`s (zero-extended); `mEpochStart`, `mEpochEnd` are `long`s.
pub(crate) fn lo_load_type(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mLoadType as i64)
}
pub(crate) fn lo_map_size(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mMapSize as i64)
}
pub(crate) fn lo_resources(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mResources as i64)
}
pub(crate) fn lo_epoch_start(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mEpochStart as i64)
}
pub(crate) fn lo_epoch_end(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mEpochEnd as i64)
}
pub(crate) fn lo_unit_limit(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mUnitLimit as i64)
}
pub(crate) fn lo_wonders(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mWondersForVictory as i64)
}
pub(crate) fn lo_variant(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mVariant as i64)
}
pub(crate) fn lo_difficulty(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mDifficulty as i64)
}
pub(crate) fn lo_speed(o: usize) -> i64 {
    with_opt(o, 0, |o| o.mGameSpeed as i64)
}
pub(crate) fn lo_multiplayer(o: usize) -> bool {
    with_opt(o, false, |o| o.mIsMultiplayer)
}
pub(crate) fn lo_record_games(o: usize) -> bool {
    with_opt(o, false, |o| o.mRecordGames)
}
pub(crate) fn lo_custom_civs(o: usize) -> bool {
    with_opt(o, false, |o| o.mAllowCustomCivs)
}
pub(crate) fn lo_reveal_map(o: usize) -> bool {
    with_opt(o, false, |o| o.mRevealMap)
}
pub(crate) fn lo_lock_teams(o: usize) -> bool {
    with_opt(o, false, |o| o.mLockTeams)
}
pub(crate) fn lo_lock_speed(o: usize) -> bool {
    with_opt(o, false, |o| o.mLockSpeed)
}
pub(crate) fn lo_cheat_codes(o: usize) -> bool {
    with_opt(o, false, |o| o.mCheatCodes)
}
pub(crate) fn lo_victory(o: usize) -> bool {
    with_opt(o, false, |o| o.mVictory)
}

/// `(uint32_t)EEGetResourceLevel(gWorld.mGameOptions.mResources)->mAmounts[index]` (0 for no level or an index
/// past the five).
pub(crate) fn pgs_level(index: u32) -> u32 {
    let level = with_options(0, |o| o.mResources as c_long as isize as usize);
    let r = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::StartingResources, level)
        as *const ee_data::tables::EeDataStartingResourcesFields;
    if r.is_null() {
        return 0;
    }
    // SAFETY: the list's live record
    unsafe { (*r).mAmounts.get(index as usize).map_or(0, |&a| a as u32) }
}

// ---- the game options' players (`GOP(p)`)

/// `GOP(p)`'s record (its first base) over `f` (`default` for NULL).
fn with_player<R>(p: usize, default: R, f: impl FnOnce(&mut EeAppOptionsPlayerFields) -> R) -> R {
    if p == 0 {
        return default;
    }
    // SAFETY: the shim's contract: a live EEGameOptionsPlayer, whose plain members are its first base
    f(unsafe { &mut *(p as *mut EeAppOptionsPlayerFields) })
}

pub(crate) fn lp_kind(p: usize) -> u64 {
    with_player(p, 0, |p| p.mType as u64)
}
pub(crate) fn lp_loaded_type(p: usize) -> i64 {
    with_player(p, 0, |p| p.mLoadedType as i64)
}
pub(crate) fn lp_ping(p: usize) -> f32 {
    with_player(p, 0.0, |p| p.mPing)
}
pub(crate) fn lp_slot(p: usize) -> u64 {
    with_player(p, 0, |p| p.mSlot as u64)
}
pub(crate) fn lp_color(p: usize) -> u64 {
    with_player(p, 0, |p| p.mColor as u64)
}
pub(crate) fn lp_team(p: usize) -> u64 {
    with_player(p, 0, |p| p.mTeam as u64)
}
pub(crate) fn lp_citizens(p: usize) -> u64 {
    with_player(p, 0, |p| p.mStartingCitizens as u64)
}
pub(crate) fn lp_transfer(p: usize) -> u64 {
    with_player(p, 0, |p| p.mTransferID as u64)
}
pub(crate) fn lp_is_local(p: usize) -> bool {
    with_player(p, false, |p| p.mIsLocal)
}
pub(crate) fn lp_is_ready(p: usize) -> bool {
    with_player(p, false, |p| p.mIsReady)
}
pub(crate) fn lp_b36(p: usize) -> bool {
    with_player(p, false, |p| p.mB36)
}
pub(crate) fn lp_engine(p: usize) -> u64 {
    with_player(p, 0, |p| p.mEngine as u64)
}
/// `mType = (decltype(mType))v` and the other `unsigned long`s (truncated to the member's width).
pub(crate) fn lp_set_kind(p: usize, v: u64) {
    with_player(p, (), |p| p.mType = v as c_ulong)
}
pub(crate) fn lp_set_loaded_type(p: usize, v: i64) {
    with_player(p, (), |p| p.mLoadedType = v as c_long)
}
pub(crate) fn lp_set_slot(p: usize, v: u64) {
    with_player(p, (), |p| p.mSlot = v as c_ulong)
}
pub(crate) fn lp_set_color(p: usize, v: u64) {
    with_player(p, (), |p| p.mColor = v as c_ulong)
}
pub(crate) fn lp_set_team(p: usize, v: u64) {
    with_player(p, (), |p| p.mTeam = v as c_ulong)
}
pub(crate) fn lp_set_citizens(p: usize, v: u64) {
    with_player(p, (), |p| p.mStartingCitizens = v as c_ulong)
}
pub(crate) fn lp_set_transfer(p: usize, v: u64) {
    with_player(p, (), |p| p.mTransferID = v as c_ulong)
}
pub(crate) fn lp_set_engine(p: usize, v: u64) {
    with_player(p, (), |p| p.mEngine = v as c_ulong)
}
pub(crate) fn lp_set_ping(p: usize, v: f32) {
    with_player(p, (), |p| p.mPing = v)
}
pub(crate) fn lp_set_is_local(p: usize, v: bool) {
    with_player(p, (), |p| p.mIsLocal = v)
}
pub(crate) fn lp_set_is_ready(p: usize, v: bool) {
    with_player(p, (), |p| p.mIsReady = v)
}
pub(crate) fn lp_set_b36(p: usize, v: bool) {
    with_player(p, (), |p| p.mB36 = v)
}

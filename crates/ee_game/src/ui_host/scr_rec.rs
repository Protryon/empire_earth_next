//! EEScreens.cpp's member shims Rust answers itself (LLE/UI lane, round 4, the data records pass): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= scr_rec::name` in game_cpp.rs. Each was a one-statement C++
//! shim that read or wrote one member of a Rust C-layout record a C++ class derives from: the game options'
//! and their players' (`EeAppOptionsFields`, `EeAppOptionsPlayerFields`, each its class's first base), the
//! settings', the camera's, the mouse's, the units', the scenario intro manager's and the main game form's. The
//! reaches are uit_direct.rs' helpers.
//!
//! The C++ casts are kept (`long` sign-extends, `unsigned long` zero-extends); where the C++ would have crashed on
//! a NULL object, the Rust answers 0 or does nothing.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::gamecpp::{global_objects, records};
use crate::menu::form_managers::with_sci_fields;
use crate::ui_runtime::uit_direct::sbt_game_resources;
use ee_base::fs::FileHandle;

// ---- the game options (`GOPT(o)`: the lobby's or the game's; `gWorld.mLobbyOptions`; gGameState's)

/// `GOPT(o)`'s record (its first base, at the object's start) over `f` (`default` for NULL).
fn with_opt<R>(o: usize, default: R, f: impl FnOnce(&EeAppOptionsFields) -> R) -> R {
    if o == 0 {
        return default;
    }
    records::with_options(o, f)
}

/// `gWorld.mLobbyOptions`' record over `f`.
fn with_lobby<R>(f: impl FnOnce(&mut EeAppOptionsFields) -> R, sim_world: &ee_sim::World) -> R {
    crate::gamecpp::records::edit_lobby_options(&sim_world.shared, f)
}

pub(crate) fn options_set_load_type(load_type: i32, sim_world: &ee_sim::World) {
    with_lobby(|o| o.mLoadType = load_type as u32, sim_world)
}
pub(crate) fn options_set_multiplayer(multiplayer: bool, sim_world: &ee_sim::World) {
    with_lobby(|o| o.mIsMultiplayer = multiplayer, sim_world)
}
pub(crate) fn options_set_difficulty(level: i32, sim_world: &ee_sim::World) {
    with_lobby(|o| o.mDifficulty = level as u32, sim_world)
}
/// `gWorld.GetLobbyOptions().mIsMultiplayer = false`.
pub(crate) fn world_lobby_single(sim_world: &ee_sim::World) {
    with_lobby(|o| o.mIsMultiplayer = false, sim_world)
}
/// `gGameState.mGameOptions.mIsMultiplayer = multiplayer`.
pub(crate) fn sc_game_state_multiplayer(multiplayer: bool) {
    crate::gamecpp::records::edit_g_state_options(|r| r.mIsMultiplayer = multiplayer);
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
pub(crate) fn pgs_level(index: u32, sim_world: &ee_sim::World) -> u32 {
    let level = sbt_game_resources(sim_world) as i32 as isize as usize;
    crate::gamecpp::app_direct::resource_level_amount(level, index as usize) as u32
}

// ---- the game options' players (`GOP(p)`)

/// `GOP(p)`'s record (its first base) over `f` (`default` for NULL).
fn with_player<R>(p: usize, default: R, f: impl FnOnce(&mut EeAppOptionsPlayerFields) -> R) -> R {
    if p == 0 {
        return default;
    }
    records::edit_options_player(p, f)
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
    with_player(p, (), |p| p.mType = v as u32)
}
pub(crate) fn lp_set_loaded_type(p: usize, v: i64) {
    with_player(p, (), |p| p.mLoadedType = v as i32)
}
pub(crate) fn lp_set_slot(p: usize, v: u64) {
    with_player(p, (), |p| p.mSlot = v as u32)
}
pub(crate) fn lp_set_color(p: usize, v: u64) {
    with_player(p, (), |p| p.mColor = v as u32)
}
pub(crate) fn lp_set_team(p: usize, v: u64) {
    with_player(p, (), |p| p.mTeam = v as u32)
}
pub(crate) fn lp_set_citizens(p: usize, v: u64) {
    with_player(p, (), |p| p.mStartingCitizens = v as u32)
}
pub(crate) fn lp_set_transfer(p: usize, v: u64) {
    with_player(p, (), |p| p.mTransferID = v as u32)
}
pub(crate) fn lp_set_engine(p: usize, v: u64) {
    with_player(p, (), |p| p.mEngine = v as u32)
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

// ---- the settings, the camera, the mouse

/// `gWorld.mCameraControl.mMode` (0 before the camera exists).
fn camera_mode(sim_world: &ee_sim::World) -> i32 {
    sim_world.shared.camera.snapshot().map_or(0, |s| s.mode)
}

pub(crate) fn gv_settings_zoom() -> bool {
    global_objects::with_settings(|s| s.mZoomEnabled)
}
/// `mZoomStyle = gWorld.mCameraControl.mMode`.
pub(crate) fn sc_mg_zoom_style(sim_world: &ee_sim::World) {
    let mode = camera_mode(sim_world);
    global_objects::with_settings_mut(|s| s.mZoomStyle = mode);
}
pub(crate) fn sc_pgs_set_page(page: i32) {
    global_objects::with_settings_mut(|s| s.mLastOpenPostGameStatsPage = page);
}
/// `(int32_t)gWorld.mCameraControl.mMode`.
pub(crate) fn gv_camera_mode(sim_world: &ee_sim::World) -> i32 {
    camera_mode(sim_world)
}
pub(crate) fn sc_cam_freeze(frozen: bool) {
    crate::rts::mouse::with(|m| m.set_frozen(frozen));
}
// the world's camera (were EEScreens.cpp's `gWorld.mCameraControl.X()` shims)
pub(crate) fn sc_mg_set_camera_mode(mode: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::camera_io::set_mode(mode as i32, sim_world, owner)
}
// ---- the units

pub(crate) fn unit_has_class(unit: usize, sim_world: &ee_sim::World) -> bool {
    records::try_with_unit_class_in(unit, |_| (), sim_world).is_some()
}
/// `(uint32_t)mUnitClass->mCommands[index]` (0 past the nine).
pub(crate) fn unit_class_command(unit: usize, index: u32, sim_world: &ee_sim::World) -> u32 {
    crate::ui_runtime::uit_direct::mg_class_command(unit, index, sim_world) as u32
}
pub(crate) fn sc_complex_can_be_hidden(complex: usize, sim_world: &ee_sim::World) -> bool {
    records::try_with_unit_in(complex, |c| c.complex.mCanBeHidden, sim_world).unwrap_or(false)
}
/// `hidden_flags |= kHiddenFlagMoved` (the complex unit's see-through flag).
pub(crate) fn sc_complex_mark_moved(complex: usize, sim_world: &ee_sim::World) {
    records::try_with_unit_in(
        complex,
        |c| c.hidden_flags.fetch_or(ee_sim::units::hidden::EE_UNITS_HIDDEN_MOVED, std::sync::atomic::Ordering::Relaxed),
        sim_world,
    );
}

// ---- the scenario intro manager's flags (`SCI(m)`), the main game form's

pub(crate) fn sci_set_info_blinking(form: usize, blinking: bool) {
    crate::hud::main_form_fields::with_fields(form, |r| r.mInfoBlinking = blinking);
}

// ---- the scenario intro manager's open files (its record's `FSFileSpec*`s) (LLE/UI round 4, fork D)

pub(crate) fn sci_map(m: usize) -> FileHandle {
    with_sci_fields(m, |f| f.mMap)
}
pub(crate) fn sci_file(m: usize) -> FileHandle {
    with_sci_fields(m, |f| f.mFile)
}
pub(crate) fn sci_sound(m: usize) -> FileHandle {
    with_sci_fields(m, |f| f.mSound)
}
pub(crate) fn sci_map_null(m: usize) {
    with_sci_fields(m, |f| f.mMap = FileHandle::NULL)
}
pub(crate) fn sci_file_null(m: usize) {
    with_sci_fields(m, |f| f.mFile = FileHandle::NULL)
}
pub(crate) fn sci_sound_null(m: usize) {
    with_sci_fields(m, |f| f.mSound = FileHandle::NULL)
}

// ---- the lead unit's (ee_sim's), called directly (LLE/UI round 4, fork D)

/// Resolve the current player and selected unit against the same published session.
pub(crate) fn current_lead_unit_id(sim_world: &ee_sim::World) -> u64 {
    if ee_sim::world::WorldView::from_world(sim_world).is_none() {
        return u64::MAX;
    }
    ee_sim::units::uu_reads::current_lead_unit_id(sim_world) as u64
}

// ---- the scenario intro manager's files, answered on its record (LLE/UI round 12: were EEScreens.cpp's shims)

/// `EEShimOut(out, static_cast<FSFileSpec*>(m->mFile)->GetFile())`.
#[cfg(not(test))]
pub(crate) fn sci_file_name(m: usize, o: crate::ui_host::game_cpp::EeScreensShimOut) {
    crate::ui_host::fs_direct::spec_file(sci_file(m), o)
}

/// `*spec = *static_cast<FSFileSpec*>(file)`.
fn spec_assign(dst: FileHandle, src: FileHandle) {
    if dst == src {
        // Assignment resets open/search state even for the same spec. Snapshot the name first.
        dst.with(|f| {
            let copy = ee_base::fs::spec::TempSpec::clone_from(f.spec());
            f.spec_mut().assign(&copy.0);
        });
    } else {
        dst.with(|d| src.with(|s| d.spec_mut().assign(s.spec())));
    }
}

#[cfg(not(test))]
pub(crate) fn sci_spec_from_map(m: usize, spec: FileHandle) {
    spec_assign(spec, sci_map(m))
}
#[cfg(not(test))]
pub(crate) fn sci_spec_from_file(m: usize, spec: FileHandle) {
    spec_assign(spec, sci_file(m))
}
#[cfg(not(test))]
pub(crate) fn sci_spec_from_sound(m: usize, spec: FileHandle) {
    spec_assign(spec, sci_sound(m))
}

/// `gDataPath->FindFile(UString(name), (FSFileSpec*&)m->mFile)`.
#[cfg(not(test))]
pub(crate) fn sci_find_file(m: usize, name: crate::ui_host::game_cpp::EeScreensShimText) -> ee_base::fs::Result<()> {
    let file = crate::ui_host::fs_direct::find_data_file(name.bytes())?;
    with_sci_fields(m, |f| f.mFile = file);
    Ok(())
}

// ---- a save header's record (player/tech round 10: gamecpp persist_parts.rs)

/// `header->SetMajorVersion(kSaveGameMajorVersion)`.
#[cfg(not(test))]
pub(crate) fn header_set_major(header: usize) {
    crate::gamecpp::persist_parts::edit_header(header, |f| f.mMajorVersion = global_objects::kSaveGameMajorVersion);
}

/// `header->SetMinorVersion(kSaveGameMinorVersion)`.
#[cfg(not(test))]
pub(crate) fn header_set_minor(header: usize) {
    crate::gamecpp::persist_parts::edit_header(header, |f| f.mMinorVersion = global_objects::kSaveGameMinorVersion);
}

/// `EEScratch<EEPSaveGameHeader*>(kScratchLobbyHeader)->mNumPlayers`.
#[cfg(not(test))]
pub(crate) fn gv_header_players() -> u32 {
    let h = crate::editor::es_direct::lobby_header();
    crate::gamecpp::persist_parts::with_header(h, |f| f.mNumPlayers)
}

#[test]
fn option_and_player_shims_preserve_widths_and_null_defaults() {
    let mut options = EeAppOptionsFields { mEpochStart: -2, mLoadType: u32::MAX, ..Default::default() };
    let o = core::ptr::from_mut(&mut options) as usize;
    assert_eq!(lo_epoch_start(o), -2);
    assert_eq!(lo_load_type(o), i64::from(u32::MAX));
    assert_eq!(lo_epoch_start(0), 0);
    assert!(!lo_multiplayer(0));

    let mut player = EeAppOptionsPlayerFields::default();
    let p = core::ptr::from_mut(&mut player) as usize;
    lp_set_kind(p, (1_u64 << 32) + 3);
    lp_set_loaded_type(p, -1);
    lp_set_is_ready(p, true);
    assert_eq!(lp_kind(p), 3);
    assert_eq!(lp_loaded_type(p), -1);
    assert!(lp_is_ready(p));
    lp_set_is_ready(0, true);
    assert!(!lp_is_ready(0));
}

#[test]
fn intro_spec_assignment_preserves_names_on_self_assignment_and_resets_access() {
    use ee_base::fs::spec::TempSpec;

    let mut source = TempSpec::new();
    source.0.volume.assign_bytes(b"disk");
    source.0.directory.assign_bytes(b"scenarios/");
    source.0.file.assign_bytes(b"test.scn");
    let target = TempSpec::new();
    let read_access = target.0.file_access;
    let dst = ee_base::fs::FileHandle::own(target);
    let src = ee_base::fs::FileHandle::own(source);
    spec_assign(dst, src);
    src.with(|f| f.spec_mut().file.assign_bytes(b"other.scn"));
    src.free();
    dst.with(|f| f.spec_mut().file_access = 2);
    spec_assign(dst, dst);
    let target = dst.release().expect("an owned spec");
    assert_eq!(target.0.volume.bytes(), b"disk");
    assert_eq!(target.0.directory.bytes(), b"scenarios/");
    assert_eq!(target.0.file.bytes(), b"test.scn");
    assert_eq!(target.0.file_access, read_access);
}

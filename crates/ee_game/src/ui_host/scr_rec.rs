//! EEScreens.cpp's member shims Rust answers itself (LLE/UI lane, round 4, the data records pass): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= scr_rec::name` in game_cpp.rs. Each was a one-statement C++
//! shim that read or wrote one member of a Rust C-layout record a C++ class derives from: the game options'
//! and their players' (`EeAppOptionsFields`, `EeAppOptionsPlayerFields`, each its class's first base), the
//! settings', the camera's, the mouse's, the units' and the main game form's. The
//! reaches are uit_direct.rs' helpers.
//!
//! The C++ casts are kept (`long` sign-extends, `unsigned long` zero-extends); where the C++ would have crashed on
//! a NULL object, the Rust answers 0 or does nothing.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::app::game_options::{EeAppOptionsFields, EeAppOptionsPlayerFields};
use crate::gamecpp::{global_objects, records};
use ee_sim::ids::UnitHandle;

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
    crate::gamecpp::records::edit_state_options(|r| r.mIsMultiplayer = multiplayer);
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

pub(crate) fn gv_settings_zoom() -> bool {
    global_objects::with_settings(|s| s.mZoomEnabled)
}
/// `mZoomStyle = gWorld.mCameraControl.mMode` (0 before the camera exists).
pub(crate) fn sc_mg_zoom_style(owner: &crate::sim_world::WorldCell) {
    let mode = owner.camera.snapshot().map_or(0, |s| s.mode);
    global_objects::with_settings_mut(|s| s.mZoomStyle = mode);
}
pub(crate) fn sc_pgs_set_page(page: i32) {
    global_objects::with_settings_mut(|s| s.mLastOpenPostGameStatsPage = page);
}
pub(crate) fn sc_cam_freeze(frozen: bool) {
    crate::rts::mouse::with(|m| m.set_frozen(frozen));
}
// the world's camera (were EEScreens.cpp's `gWorld.mCameraControl.X()` shims)
pub(crate) fn sc_mg_set_camera_mode(mode: u32, sim_world: &mut ee_sim::World, owner: &crate::sim_world::WorldCell) {
    crate::gamecpp::camera_io::set_mode(mode as i32, sim_world, owner)
}
// ---- the units

/// `(uint32_t)mUnitClass->mCommands[index]` (0 past the nine).
pub(crate) fn unit_class_command(unit: UnitHandle, index: u32, sim_world: &ee_sim::World) -> u32 {
    crate::ui_runtime::uit_direct::mg_class_command(unit, index, sim_world)
}

/// Every unit on the map that can hide (a complex one) is marked moved: its see-through flag.
pub(crate) fn mark_hidden_moved(sim_world: &ee_sim::World) {
    let units = sim_world.units();
    let next = |unit: &&ee_sim::world::unit::Unit| units.get_by_handle(unit.tile_node.as_ref()?.next);
    for unit in std::iter::successors(units.first_placed(), next) {
        if let Some(complex) = unit.unit.mComplexUnit.and_then(|id| units.get(id)).filter(|c| c.complex.mCanBeHidden) {
            complex
                .hidden_flags
                .fetch_or(ee_sim::units::hidden::EE_UNITS_HIDDEN_MOVED, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

// ---- the main game form's flags

pub(crate) fn sci_set_info_blinking(form: usize, blinking: bool) {
    crate::hud::main_form_fields::with_fields(form, |r| r.mInfoBlinking = blinking);
}

// ---- the lead unit's (ee_sim's), called directly (LLE/UI round 4, fork D)

/// Resolve the current player and selected unit against the same published session.
pub(crate) fn current_lead_unit(sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let id = ee_sim::units::uu_reads::current_lead_unit_id(sim_world);
    UnitHandle::from_raw(crate::rts::world::g_world_unit(id as u32, sim_world))
}

#[test]
fn only_the_units_on_the_map_that_can_hide_are_marked_moved() {
    use ee_sim::units::hidden::EE_UNITS_HIDDEN_MOVED;
    use ee_sim::world::unit::Unit;
    let mut world = ee_sim::World::new();
    // on the map: one that can hide, one that cannot, a simple unit; off it: one that can hide
    let units = [(true, true), (true, false), (false, true), (true, true)].map(|(complex, hides)| {
        let mut unit = Box::new(Unit::new(true));
        unit.complex.mCanBeHidden = hides;
        let (id, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = complex.then_some(id);
        (id, handle)
    });
    let mut after = ee_sim::units::placement::HEAD;
    for &(_, unit) in &units[..3] {
        let unit = ee_sim::ids::UnitHandle::from_u64(unit).unwrap();
        ee_sim::units::placement::link_in(&mut world, unit, after);
        after = unit.raw();
    }
    mark_hidden_moved(&world);
    let flags = units.map(|(id, _)| {
        let flags = &world.units().get(id).unwrap().hidden_flags;
        flags.load(std::sync::atomic::Ordering::Relaxed) & EE_UNITS_HIDDEN_MOVED != 0
    });
    assert_eq!(flags, [true, false, false, false]);
}

#[test]
fn option_and_player_shims_preserve_widths_and_null_defaults() {
    let o = global_objects::new_options();
    global_objects::edit_options(o, |fields| {
        fields.mEpochStart = -2;
        fields.mLoadType = u32::MAX;
    });
    assert_eq!(lo_epoch_start(o), -2);
    assert_eq!(lo_load_type(o), i64::from(u32::MAX));
    assert_eq!(lo_epoch_start(0), 0);
    assert!(!lo_multiplayer(0));

    let p = global_objects::opt_slot(o, 0);
    lp_set_kind(p, (1_u64 << 32) + 3);
    lp_set_loaded_type(p, -1);
    lp_set_is_ready(p, true);
    assert_eq!(lp_kind(p), 3);
    assert_eq!(lp_loaded_type(p), -1);
    assert!(lp_is_ready(p));
    lp_set_is_ready(0, true);
    assert!(!lp_is_ready(0));
    global_objects::delete_game_options(o);
}

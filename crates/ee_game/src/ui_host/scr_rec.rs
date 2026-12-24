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

use crate::app::game_options::EeAppOptionsFields;
use crate::gamecpp::{global_objects, records};
use crate::lobby::lobby_form::{EeScreensLobbyOptionsRecord, EeScreensLobbyPlayerRecord, LobbyPlayer};
use crate::ui_host::game_cpp::{EeScreensShimOut, EeScreensShimText};
use crate::ui_runtime::world_form::FormKey;
use ee_sim::ids::UnitHandle;

// ---- the game options (`GOPT(o)`: the lobby's or the game's; `gWorld.mLobbyOptions`; gGameState's)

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

/// The options' values the lobby reads; the default without options.
pub(crate) fn read_options(o: usize) -> EeScreensLobbyOptionsRecord {
    if o == 0 {
        return EeScreensLobbyOptionsRecord::default();
    }
    records::with_options(o, |o| EeScreensLobbyOptionsRecord {
        load_type: o.mLoadType,
        map_size: o.mMapSize,
        resources: o.mResources,
        epoch_start: o.mEpochStart,
        epoch_end: o.mEpochEnd,
        unit_limit: o.mUnitLimit,
        wonders: o.mWondersForVictory,
        variant: o.mVariant,
        difficulty: o.mDifficulty,
        speed: o.mGameSpeed,
        multiplayer: o.mIsMultiplayer,
        record_games: o.mRecordGames,
        custom_civs: o.mAllowCustomCivs,
        reveal_map: o.mRevealMap,
        lock_teams: o.mLockTeams,
        lock_speed: o.mLockSpeed,
        cheat_codes: o.mCheatCodes,
        victory: o.mVictory,
    })
}

// ---- the game options' players

/// A slot of the options' players with its name; the default without a slot.
pub(crate) fn read_player(slot: usize) -> LobbyPlayer {
    if slot == 0 {
        return LobbyPlayer::default();
    }
    let p = global_objects::options_player(slot);
    let r = EeScreensLobbyPlayerRecord {
        kind: p.kind(),
        loaded_type: p.mLoadedType,
        ping: p.mPing,
        slot: p.mSlot,
        color: p.mColor,
        team: p.mTeam,
        citizens: p.mStartingCitizens,
        is_local: p.mIsLocal,
        is_ready: p.mIsReady,
        b36: p.mB36,
        engine: p.mEngine,
    };
    let mut name = Vec::new();
    crate::ui_host::str_direct::out_wide(EeScreensShimOut::of(&mut name), global_objects::opt_player_name(slot));
    LobbyPlayer { r, name }
}

/// Puts a record and a name into a slot; nothing without a slot.
pub(crate) fn write_player(slot: usize, player: &LobbyPlayer) {
    if slot == 0 {
        return;
    }
    let r = &player.r;
    records::edit_options_player(slot, |p| {
        p.set_kind(r.kind);
        p.mLoadedType = r.loaded_type;
        p.mPing = r.ping;
        p.mSlot = r.slot;
        p.mColor = r.color;
        p.mTeam = r.team;
        p.mStartingCitizens = r.citizens;
        p.mIsLocal = r.is_local;
        p.mIsReady = r.is_ready;
        p.mB36 = r.b36;
        p.mEngine = r.engine;
    });
    let name = global_objects::opt_player_name(slot);
    crate::ui_host::str_direct::assign_wide_text(name, EeScreensShimText::of(&player.name));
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

pub(crate) fn sci_set_info_blinking(form: Option<FormKey>, blinking: bool) {
    if form.is_some() {
        crate::ui_runtime::ui_objects::set_blinking(|state| state.set_info(blinking));
    }
}

// ---- the lead unit's (ee_sim's), called directly (LLE/UI round 4, fork D)

/// Resolve the current player and selected unit against the same published session.
pub(crate) fn current_lead_unit(sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let id = ee_sim::units::uu_reads::current_lead_unit_id(sim_world);
    crate::gamecpp::map::unit_by_id(id as u32, sim_world)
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
    let mut after = ee_sim::world::unit::Before::Head;
    for &(_, unit) in &units[..3] {
        let unit = ee_sim::ids::UnitHandle::from_u64(unit).unwrap();
        ee_sim::units::placement::link_in(&mut world, unit, after);
        after = ee_sim::world::unit::Before::Unit(unit);
    }
    mark_hidden_moved(&world);
    let flags = units.map(|(id, _)| {
        let flags = &world.units().get(id).unwrap().hidden_flags;
        flags.load(std::sync::atomic::Ordering::Relaxed) & EE_UNITS_HIDDEN_MOVED != 0
    });
    assert_eq!(flags, [true, false, false, false]);
}

#[test]
fn a_lobby_slot_and_the_options_are_read_and_written_whole() {
    let o = global_objects::new_options();
    global_objects::edit_options(o, |fields| {
        fields.mEpochStart = -2;
        fields.mLoadType = u32::MAX;
        fields.mIsMultiplayer = true;
    });
    let options = read_options(o);
    assert_eq!((options.epoch_start, options.load_type, options.multiplayer), (-2, u32::MAX, true));
    assert_eq!(read_options(0), EeScreensLobbyOptionsRecord::default());

    let r = EeScreensLobbyPlayerRecord {
        kind: ee_sim::app::options_fields::PlayerKind::Open,
        loaded_type: -1,
        ping: 0.25,
        slot: 4,
        color: 5,
        team: 6,
        citizens: 7,
        is_local: true,
        is_ready: true,
        b36: true,
        engine: 8,
    };
    let player = LobbyPlayer { r, name: "Zoé".into() };
    let slots = [0, 1].map(|index| global_objects::opt_slot(o, index));
    write_player(slots[1], &player);
    assert_eq!(read_player(slots[1]), player);
    assert_ne!(read_player(slots[0]), player);
    write_player(0, &player);
    assert_eq!(read_player(0), LobbyPlayer::default());
    global_objects::delete_game_options(o);
}

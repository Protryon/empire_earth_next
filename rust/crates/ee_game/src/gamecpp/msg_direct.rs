//! The messages' bodies' calls on the user interface, the mouse, the lobby's options, the communications' locks and
//! the threads, made directly on their Rust records and exports (were EEMessage.cpp's EEMessageOp cases, each one
//! C++ statement; game core round 24). A test binary has no game objects: these are only called by the bodies.
#![cfg_attr(test, allow(dead_code))]

use std::ffi::{c_long, c_ulong, c_void};

use ee_base::math::types::Ge2DPoint;
use ee_base::ts::{EeTsLock, EeTsSection, EeTsThread};

use super::globals::get;
use super::records;
use super::P;

// ---- the user interface (`gUserInterface`'s posts: ee/EEUserInterface.h)

/// `gUserInterface->PostEvent(event, NULL)`.
pub(crate) fn ui_post_event(event: P) {
    crate::screens::ui_objects::ui_post_event(event as *mut c_void);
}

fn post(message: u32, p1: usize, p2: usize) {
    crate::screens::ui_objects::ui_post(message, p1 as *mut c_void, p2 as *mut c_void);
}

/// `gUserInterface->SetLagStatus(lag, status)` (0x442: the lag, status 1).
pub(crate) fn ui_set_lag_status(lag: u16, status: u8) {
    post(0x442, lag as usize, (status == 1) as usize);
}

/// `gUserInterface->SetLoadPercent(player, percent)` (0x443).
pub(crate) fn ui_set_load_percent(player: i32, percent: u32) {
    post(0x443, player as c_long as isize as usize, percent as usize);
}

/// `gUserInterface->PostLobbyUpdateGameOptions()` (0x437).
pub(crate) fn ui_lobby_update_options() {
    post(0x437, 0, 0);
}

/// `gUserInterface->PostLobbyUpdatePlayer(x, y)` (0x436).
pub(crate) fn ui_lobby_update_player(x: i64, y: i64) {
    post(0x436, x as c_long as isize as usize, y as c_long as isize as usize);
}

/// `gUserInterface->CloseForm(NULL)` (0x419).
pub(crate) fn ui_close_form() {
    post(0x419, 0, 0);
}

/// `gUserInterface->UpdateJITManufacturing()` (0x416).
pub(crate) fn ui_update_jit() {
    post(0x416, 0, 0);
}

/// `gUIManager->DisplayMessage(gLoadSaveErrorMessage, 1, NULL, NULL, true)` (EEUserInterface.cpp's shim).
pub(crate) fn ui_show_load_save_error() {
    #[cfg(not(test))]
    {
        use crate::screens::game_cpp::{Cpp, Ffi};
        Ffi.ug_save_error();
    }
}

/// `gUIManager->SwapForm(form)`.
fn swap_form(form: *mut c_void) {
    ee_ui::direct::manager_call(
        get!(gUIManager) as *mut c_void,
        ee_ui::managerobj::EeUiManagerCall::SwapForm,
        form as isize,
        0,
        0,
    );
}

/// `gUIManager->SwapForm(gUIManager->GetMainGameForm())`.
pub(crate) fn ui_swap_to_main_game() {
    swap_form(crate::screens::ui_objects::main_game_form());
}

/// `gUIManager->SwapForm(gUIManager->GetFormByID(kFormSplash))` (the splash form, 23).
pub(crate) fn ui_swap_to_splash() {
    swap_form(super::server_direct::form_by_id(23) as *mut c_void);
}

/// `gUIManager->SwapForm(gUIManager->GetScenarioEditorForm())`.
pub(crate) fn ui_swap_to_scenario_editor() {
    swap_form(crate::screens::ui_objects::editor_form());
}

/// `gUIManager->GetMainGameForm()->SetUIState(state)`.
pub(crate) fn main_form_set_ui_state(state: i64) {
    #[cfg(not(test))]
    crate::screens::main_form_ffi::set_ui_state_of(crate::screens::ui_objects::main_game_form(), state);
    #[cfg(test)]
    let _ = state;
}

/// `gUIManager->GetMainGameForm()->UpdateHelpString()`.
pub(crate) fn main_form_update_help() {
    ee_ui::direct::form_call(
        crate::screens::ui_objects::main_game_form(),
        ee_ui::formobj::EeUiFormCall::UpdateHelpString,
        0,
        0,
    );
}

/// `group->Reset()` (the main group's `mReset`: the record at the object's address).
pub(crate) fn main_group_reset(group: P) {
    // SAFETY: a live EEUIFMGMainGroup, whose record is its base at its address
    unsafe { (*(group as *mut crate::screens::main_form_fields::EeScreensMainGroupFields)).mReset = true };
}

/// `gEEGameUI.mShowCommands(group, the group's shown unit)` (slot 1 of ee/EEGameUI.h's table).
pub(crate) fn game_ui_show_commands(group: P) {
    #[cfg(not(test))]
    {
        let unit = crate::screens::main_group_ffi::selected_unit(group as *mut c_void);
        let f = get!(gEEGameUI)[1];
        // SAFETY: the `void (*)(EEUIFMGMainGroup*, EEUnit*)` the UI's static initialization stored
        unsafe {
            core::mem::transmute::<*mut c_void, extern "C" fn(*mut c_void, *mut c_void)>(f)(group as *mut c_void, unit)
        };
    }
    #[cfg(test)]
    let _ = group;
}

// ---- the mouse (`gMouse`, ee/EEMouse.h; `gISMouse`, lle/ISMouse.h)

/// `gMouse->mPosition`.
pub(crate) fn mouse_position() -> Ge2DPoint {
    records::g_mouse_rts().mPosition
}

/// `gMouse->SetPosition(position)`: stored, then clamped to the bounds.
pub(crate) fn mouse_set_position(position: Ge2DPoint) {
    let m = records::g_mouse_rts();
    m.mPosition = position;
    // SAFETY: the mouse's own members
    unsafe { ee_render::gfx::ffi::ee_gfx_mouse_clamp(&mut m.mPosition, &m.mBounds) };
}

/// `gMouse->Update()`.
pub(crate) fn mouse_update() {
    #[cfg(not(test))]
    {
        let mouse = get!(gMouse) as *mut c_void;
        // SAFETY: the live mouse
        unsafe { crate::rts::mouse::ffi::ee_rts_mouse_update(mouse) };
    }
}

/// `gISMouse->SetUseBufferedMovement(used)`.
pub(crate) fn system_mouse_buffered(used: bool) {
    ee_base::input::ffi::ee_input_mouse_set_use_buffered_movement(ee_base::input::system::system_mouse(), used);
}

/// `gISMouse->Refresh()`.
pub(crate) fn system_mouse_refresh() {
    ee_base::input::system::ee_input_mouse_refresh_now(ee_base::input::system::system_mouse());
}

// ---- the lobby's options (`gWorld.mLobbyOptions`) and the communications' locks

/// `&gWorld.mLobbyOptions.mPlayers[i]`.
pub(crate) fn lobby_slot(i: i64) -> P {
    super::global_objects::opt_slot(records::lobby_options_ptr(), i as u32)
}

fn lobby_lock() -> *const EeTsLock {
    // SAFETY: the options' lock member (made by their constructor)
    unsafe { *((records::lobby_options_ptr() + super::global_objects::OPT_LOCK) as *const *const EeTsLock) }
}

/// `gWorld.mLobbyOptions.mLock->ReadLock()`.
pub(crate) fn lobby_read_lock() {
    // SAFETY: the options' live lock
    unsafe { ee_base::ts::ee_ts_lock_read(lobby_lock()) }
}

/// `gWorld.mLobbyOptions.mLock->ReadUnlock()`.
pub(crate) fn lobby_read_unlock() {
    // SAFETY: as above
    unsafe { ee_base::ts::ee_ts_lock_read_unlock(lobby_lock()) }
}

/// The communications' `mFastSelectionLock` (the server's or the client's) entered or left.
pub(crate) fn fast_selection_lock(server: bool, enter: bool) {
    let comms = get!(gCommunications) as P;
    let lock: *mut EeTsSection = if server {
        super::session_objs::server_fast_lock(comms)
    } else {
        super::session_objs::client_fast_lock(comms)
    };
    // SAFETY: the live communications' lock
    unsafe {
        if enter {
            ee_base::ts::ee_ts_section_enter(lock)
        } else {
            ee_base::ts::ee_ts_section_leave(lock)
        }
    }
}

// ---- the threads (the physics', the graphics', the data preloading's)

fn thread_post(thread: *mut EeTsThread, message: c_ulong, p1: usize, p2: usize) {
    // SAFETY: a live thread of the game
    unsafe { ee_base::ts::ee_ts_thread_post(thread, message, p1 as *mut c_void, p2 as *mut c_void, true) };
}

/// `gPhysics->mThread->Post(message, NULL, NULL, true)`.
pub(crate) fn physics_post(message: c_ulong) {
    thread_post(records::g_physics_rts().mThread.cast(), message, 0, 0);
}

/// `gPhysics->SetSlowPlayback(slow)`: stored, then the speed set again.
pub(crate) fn physics_set_slow_playback(slow: bool) {
    let p = records::g_physics_rts();
    p.mSlowPlayback = slow;
    let speed = p.mSpeed;
    #[cfg(not(test))]
    {
        let physics = get!(gPhysics) as *mut c_void;
        // SAFETY: the live physics
        unsafe { crate::rts::physics::ee_rts_physics_set_speed(physics, speed) };
    }
    #[cfg(test)]
    let _ = speed;
}

/// `gGraphics->PostSetFlag5B(flag)` (0x40a).
pub(crate) fn graphics_post_flag_5b(flag: bool) {
    thread_post(records::g_graphics_rts().mThread.cast(), 0x40a, flag as usize, 0);
}

/// `gDataPreLoading->PostUnloadUnitClass(player, class)` (0x409) or `PostLoadUnitClass` (0x404); the object's
/// `mThread` is at its address.
pub(crate) fn preload_post_class(load: bool, player: c_ulong, class: c_ulong) {
    let preloading = get!(gDataPreLoading) as *const *mut EeTsThread;
    // SAFETY: the live preloading object's first member
    let thread = unsafe { *preloading };
    thread_post(
        thread,
        if load { 0x404 } else { 0x409 },
        player as c_long as isize as usize,
        class as c_long as isize as usize,
    );
}

/// `gWorld.mVoting.Propose(edict, 15)` (ee_sim app voting.rs).
pub(crate) fn voting_propose(edict: u16) {
    let voting = records::g_world() + ee_sim::world::layout::layout().world_voting as usize;
    // SAFETY: the world's live vote (its record at the member's address)
    unsafe { ee_sim::app::voting::ee_app_voting_propose(voting as *mut ee_sim::app::voting::EeAppVoting, edict, 15) };
}

/// `gWorld.mScenarioManager->mLastChatText = text` (a live UWideString).
pub(crate) fn scenario_set_last_chat(text: P) {
    let manager = records::g_fields().mScenarioManager as P;
    super::wstr::assign_from(manager + ee_sim::world::layout::layout().scenario_last_chat as usize, text);
}

// ---- the players (their records; the economy's Rust: ee_sim units player_econ.rs)

/// `pl->mGroups[i]` (a hot-key group).
pub(crate) fn saved_group(pl: P, i: i64) -> P {
    super::pobj(pl).mGroups[i as usize] as P
}

/// `pl->mSavedGroups.Record(op, series, value)` (EEPlayerStatistics::Record, EEPlayer.cpp: op 0 Set, 1 raised, 2
/// lowered; nothing while shutting down, loading a saved game, or in the scenario editor outside the game screen;
/// at the physics' game time).
pub(crate) fn statistics_record(pl: P, op: u32, series: c_long, value: c_long) {
    use ee_sim::units::player_stats::{EE_UNITS_STATS_EDITOR, EE_UNITS_STATS_LOADING, EE_UNITS_STATS_SHUTDOWN};
    let time = if get!(gPhysics).is_null() { 0 } else { records::g_physics_saved().mGameTime as c_ulong };
    let w = records::g_fields();
    let flags = if ee_base::util::system::ee_util_shutdown_in_progress() {
        EE_UNITS_STATS_SHUTDOWN
    } else if w.mLoadingSavedGame {
        EE_UNITS_STATS_LOADING
    } else if crate::screens::ui_objects::in_scenario_editor() && !w.mGameScreenActive {
        EE_UNITS_STATS_EDITOR
    } else {
        0
    };
    // SAFETY: the live player's statistics series
    unsafe {
        let stats = (*ee_sim::units::player_objects::statistics_of(pl as u64)).mStats;
        ee_sim::units::player_stats::ee_units_stats_set(stats, op, series, value, time, flags)
    }
}

/// `pl->AddTribute(direction, resource, amount)`: the tribute statistics (direction 0 paid, 1 received).
pub(crate) fn add_tribute(pl: P, direction: c_long, resource: c_long, amount: c_long) {
    // SAFETY: the live player's saved record
    let saved = unsafe { &mut *records::pl_saved(pl) };
    let at = (direction * 5 + resource - 2) as usize;
    saved.mTributes[at] = saved.mTributes[at].wrapping_add(amount as c_ulong);
    statistics_record(pl, 1, (direction != 0) as c_long + 0x11, amount);
}

/// `ee_units_player_econ(EEPlayerRefs(pl), kind, object, a, b, c, d, e, f, text)` (EEPlayer.cpp's forwarders).
#[allow(clippy::too_many_arguments)]
pub(crate) fn player_econ(pl: P, kind: u32, object: P, a: i64, b: i64, c: i64, f: f32, text: P) -> i64 {
    #[cfg(not(test))]
    {
        let Some(refs) = ee_sim::units::player::refs_of(pl as u64) else { return 0 };
        // SAFETY: a live player's refs; the object and text the caller's live C++ objects
        unsafe {
            ee_sim::units::player_econ::game::ee_units_player_econ(
                &refs,
                kind,
                object as *mut c_void,
                a,
                b,
                c,
                0,
                0,
                f,
                text as *mut c_void,
            )
        }
    }
    #[cfg(test)]
    {
        let _ = (pl, kind, object, a, b, c, f, text);
        0
    }
}

/// `pl->RefundTechnology(technology, unit type, fraction)` (EEPlayer's; no player class overrides it).
pub(crate) fn refund_technology(pl: P, technology: P, unit_type: c_long, fraction: f32) {
    use ee_sim::units::player_econ::EE_UNITS_ECON_REFUND_TECHNOLOGY;
    player_econ(pl, EE_UNITS_ECON_REFUND_TECHNOLOGY, technology, unit_type as i64, 0, 0, fraction, 0);
}

/// `gWorld.mGameOptions` allows buying civilizations.
pub(crate) fn can_buy_civilization() -> bool {
    let options = records::g_world() + ee_sim::world::layout::layout().world_game_options as usize;
    super::options::ee_gamecpp_options_can_buy_civilization(options as *mut c_void)
}

/// `group->GetFormation()->mType` (the group's formation: its record EeFormationFields).
pub(crate) fn group_formation_type(group: P) -> c_long {
    // SAFETY: a live group's record (at its address)
    let formation = unsafe { (*(group as *const ee_sim::units::group_obj::EeUnitsGroup)).mFormation } as u64;
    // SAFETY: the group's live formation
    unsafe { ee_sim::formations::units::formation_fields(formation).mType }
}

/// `formation->mB5C = flag`.
pub(crate) fn formation_set_b5c(formation: P, flag: bool) {
    // SAFETY: a live formation
    unsafe { ee_sim::formations::units::formation_fields(formation as u64).mB5C = flag };
}

// ---- the goals (their head: the record EeUnitsGoalBase at the goal's address)

fn goal_kind(goal: P) -> u8 {
    if goal == 0 {
        return 0;
    }
    // SAFETY: a live goal's head
    unsafe { (*(goal as *const ee_sim::units::goal_obj::EeUnitsGoalBase)).kind }
}

/// `goal->GetCreationTime()`.
pub(crate) fn goal_creation_time(goal: P) -> c_ulong {
    // SAFETY: a live goal's head
    unsafe { (*(goal as *const ee_sim::units::goal_obj::EeUnitsGoalBase)).creation_time }
}

/// `goal != NULL && goal->mKind == kind` (ee/EEUGRust.h's casts).
pub(crate) fn goal_is(goal: P, kind: ee_sim::unit_ids::EEUnitGoalKind) -> bool {
    goal != 0 && goal_kind(goal) == kind as u8
}

/// `EEGoalHasLocation(goal)`: a location or heal goal.
pub(crate) fn goal_has_location(goal: P) -> bool {
    use ee_sim::unit_ids::EEUnitGoalKind::{kGoalHealUnit, kGoalLocation};
    goal_is(goal, kGoalLocation) || goal_is(goal, kGoalHealUnit)
}

/// `EEGetTradePrice(pl, resource, buy)` (EEComplexUnit.cpp): the market price from the world table's rate and the
/// player's trade balance in the resource.
pub(crate) fn trade_price(pl: P, resource: c_long, buy: u8) -> i64 {
    use ee_data::world_constants::EEWorldConstant::{kWorldTradeRateFoodWood, kWorldTradeRateStoneIron};
    let entry = |c: ee_data::world_constants::EEWorldConstant| ee_data::tables::ee_data_world_entry(c as u32);
    // SAFETY: the live player's saved record
    let trade = unsafe { (*records::pl_saved(pl)).mResourceTrade[(resource - 2) as usize] };
    let rate = match resource {
        2 => entry(kWorldTradeRateFoodWood).mFloatValue,
        3 => entry(kWorldTradeRateFoodWood).mFloatValue2,
        4 => entry(kWorldTradeRateStoneIron).mFloatValue,
        6 => entry(kWorldTradeRateStoneIron).mFloatValue2,
        _ => 1.0,
    };
    ee_sim::netmsg::execute::ffi::ee_netmsg_trade_price(rate, trade as i64, buy) as c_long as i64
}

/// `sound->Play()` (volume 1, pan 0, pitch 1: preload_media.rs).
pub(crate) fn sound_play(sound: P) {
    // SAFETY: a live sound object
    unsafe { crate::preload_media::ee_preload_play_sound(sound as *mut c_void, 1.0, 0.0, 1.0) };
}

/// `unit->mGoalQueues[queue].mGoals.back()` (the graphics host's queue reads: its size, then its last goal).
pub(crate) fn queue_back(unit: P, queue: i64) -> P {
    let size = super::h(super::O::FxQueueGoalCount, unit, &[queue]);
    super::hp(super::O::FxQueueGoalAt, unit, &[queue, size - 1])
}

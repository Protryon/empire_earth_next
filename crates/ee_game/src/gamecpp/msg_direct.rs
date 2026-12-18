//! The messages' bodies' calls on the user interface, the mouse, the lobby's options, the communications' locks and
//! the threads, made directly on their Rust records and exports (were EEMessage.cpp's EEMessageOp cases, each one
//! C++ statement; game core round 24). A test binary has no game objects: these are only called by the bodies.
#![cfg_attr(test, allow(dead_code))]

use std::ffi::c_void;

use ee_base::math::types::Ge2DPoint;

use super::globals::get;
use super::records;
use super::P;

// ---- the user interface (`gUserInterface`'s posts: ee/EEUserInterface.h)

/// `gUserInterface->PostEvent(event, NULL)`.
pub(crate) fn ui_post_event(event: P) {
    crate::ui_runtime::ui_objects::ui_post_event(event);
}

fn post(message: u32, p1: usize, p2: usize) {
    crate::ui_runtime::ui_objects::ui_post(message, p1 as *mut c_void, p2 as *mut c_void);
}

/// `gUserInterface->SetLagStatus(lag, status)` (0x442: the lag, status 1).
pub(crate) fn ui_set_lag_status(lag: u16, status: u8) {
    post(0x442, lag as usize, (status == 1) as usize);
}

/// `gUserInterface->SetLoadPercent(player, percent)` (0x443).
pub(crate) fn ui_set_load_percent(player: i32, percent: u32) {
    post(0x443, player as i32 as isize as usize, percent as usize);
}

/// `gUserInterface->PostLobbyUpdateGameOptions()` (0x437).
pub(crate) fn ui_lobby_update_options() {
    post(0x437, 0, 0);
}

/// `gUserInterface->PostLobbyUpdatePlayer(x, y)` (0x436).
pub(crate) fn ui_lobby_update_player(x: i64, y: i64) {
    post(0x436, x as i32 as isize as usize, y as i32 as isize as usize);
}

/// `gUserInterface->CloseForm(NULL)` (0x419).
pub(crate) fn ui_close_form() {
    post(0x419, 0, 0);
}

/// `gUserInterface->UpdateJITManufacturing()` (0x416).
pub(crate) fn ui_update_jit() {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ui.posts.refresh_group();
    }
}

/// `gUIManager->DisplayMessage(gLoadSaveErrorMessage, 1, NULL, NULL, true)` (EEUserInterface.cpp's shim).
pub(crate) fn ui_show_load_save_error() {
    #[cfg(not(test))]
    {
        use crate::ui_host::game_cpp::{Cpp, Ffi};
        Ffi.ug_save_error();
    }
}

/// `gUIManager->SwapForm(form)`.
fn swap_form(form: *mut c_void, sim_world: &mut ee_sim::World) {
    crate::iced_ui::swap_toolkit_form(form, sim_world);
}

/// `gUIManager->SwapForm(gUIManager->GetMainGameForm())`.
pub(crate) fn ui_swap_to_main_game(sim_world: &mut ee_sim::World) {
    swap_form(crate::ui_runtime::ui_objects::main_game_form(), sim_world);
}

/// `gUIManager->SwapForm(gUIManager->GetFormByID(kFormSplash))` (the splash form, 23).
pub(crate) fn ui_swap_to_splash(sim_world: &mut ee_sim::World) {
    use crate::hud::hud_views::{ui_message_by_id, ById};
    ui_message_by_id(ById::Swap(crate::iced_ui::FORM_SPLASH), sim_world);
}

/// `gUIManager->SwapForm(gUIManager->GetScenarioEditorForm())`.
pub(crate) fn ui_swap_to_scenario_editor(sim_world: &mut ee_sim::World) {
    swap_form(crate::ui_runtime::ui_objects::editor_form(), sim_world);
}

/// `gUIManager->GetMainGameForm()->SetUIState(state)`.
pub(crate) fn main_form_set_ui_state(state: i64, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::hud::main_form_ffi::set_ui_state_of(crate::ui_runtime::ui_objects::main_game_form(), state, sim_world);
    #[cfg(test)]
    let _ = state;
}

/// Reset the panel only if the command group is still current.
pub(crate) fn main_group_reset(group: P) {
    crate::hud::main_form_fields::with_group(group, |g| g.fields.mReset.set(true));
}

/// Show commands for the group's currently selected unit.
pub(crate) fn game_ui_show_commands(group: P, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::hud::main_group_ffi::show_selected_commands(group, sim_world);
    #[cfg(test)]
    let _ = group;
}

// ---- the mouse (`gMouse`, ee/EEMouse.h; `gISMouse`, lle/ISMouse.h)

/// `gMouse->mPosition`.
pub(crate) fn mouse_position() -> Ge2DPoint {
    crate::rts::mouse::position()
}

/// `gMouse->SetPosition(position)`: stored, then clamped to the bounds.
pub(crate) fn mouse_set_position(position: Ge2DPoint) {
    crate::rts::mouse::with(|m| m.set_position(position));
}

/// `gMouse->Update()`.
pub(crate) fn mouse_update() {
    #[cfg(not(test))]
    crate::rts::ge_direct::mouse_update();
}

/// `gISMouse->SetUseBufferedMovement(used)`.
pub(crate) fn system_mouse_buffered(used: bool) {
    if let Some(m) = ee_base::input::system::mouse() {
        m.set_use_buffered_movement(used);
    }
}

/// `gISMouse->Refresh()`.
pub(crate) fn system_mouse_refresh() {
    if let Some(m) = ee_base::input::system::mouse() {
        m.refresh();
    }
}

// ---- the lobby's options (`gWorld.mLobbyOptions`) and the communications' locks

/// `&gWorld.mLobbyOptions.mPlayers[i]`.
pub(crate) fn lobby_slot(i: i64, sim_world: &ee_sim::World) -> P {
    super::global_objects::opt_slot(records::lobby_options_ptr(&sim_world.shared), i as u32)
}

fn lobby_lock(sim_world: &ee_sim::World) -> P {
    super::global_objects::options_lock(records::lobby_options_ptr(&sim_world.shared))
}

/// `gWorld.mLobbyOptions.mLock->ReadLock()`.
pub(crate) fn lobby_read_lock(sim_world: &ee_sim::World) {
    super::ts_lock(lobby_lock(sim_world)).read_lock();
}

/// `gWorld.mLobbyOptions.mLock->ReadUnlock()`.
pub(crate) fn lobby_read_unlock(sim_world: &ee_sim::World) {
    super::ts_lock(lobby_lock(sim_world)).read_unlock();
}

/// The communications' `mFastSelectionLock` (the server's or the client's) entered or left.
pub(crate) fn fast_selection_lock(enter: bool) {
    super::session_objs::session_lock(get!(gCommunications) as P, super::session_objs::SessionLock::Fast, enter);
}

// ---- the threads (the physics', the graphics', the data preloading's)

/// `gPhysics->mThread->Post(message, NULL, NULL, true)`.
pub(crate) fn physics_post(message: u32) {
    if let Some(thread) = records::with_g_physics(|o| o.rts.mThread.get()) {
        thread.post(message, 0, 0, true);
    }
}

/// `gPhysics->SetSlowPlayback(slow)`: stored, then the speed set again.
pub(crate) fn physics_set_slow_playback(
    session: &ee_sim::world::game_hooks::SharedWorld,
    slow: bool,
    sim_world: &mut ee_sim::World,
) {
    let physics = get!(gPhysics) as usize;
    if physics == 0 {
        return;
    }
    let admitted = records::with_physics(physics, |worker| {
        admit_playback(worker, session, slow).then(|| (worker.owner, worker.rts.mSpeed.get()))
    });
    if let Some((owner, interval)) = admitted {
        #[cfg(not(test))]
        crate::physics::set_frame_rate(physics, owner, session, interval, sim_world);
        #[cfg(test)]
        let _ = (owner, interval);
    }
}

fn admit_playback(
    worker: &crate::physics::EePhysicsObject,
    session: &ee_sim::world::game_hooks::SharedWorld,
    slow: bool,
) -> bool {
    if !std::ptr::eq(worker.shared.as_ref(), session) {
        return false;
    }
    worker.rts.mSlowPlayback.set(slow);
    true
}

#[test]
fn playback_from_an_old_session_cannot_retime_its_replacement() {
    let worker = crate::physics::EePhysicsObject::default();
    let old = ee_sim::World::new();
    assert!(!admit_playback(&worker, &old.shared, true));
    assert!(!worker.rts.mSlowPlayback.get());
    let live = worker.shared.clone();
    assert!(admit_playback(&worker, &live, true));
    assert!(worker.rts.mSlowPlayback.get());
    assert!(admit_playback(&worker, &live, true), "refresh the rate even when unchanged");
}

/// `gGraphics->PostSetFlag5B(flag)` (0x40a).
pub(crate) fn graphics_post_flag_5b(flag: bool) {
    if let Some(graphics) = crate::rts::graphics::GraphicsId::current() {
        let _ = crate::rts::graphics::post_direct(graphics, 0x40a, (flag as usize, 0));
    }
}

/// Update the scenario with the received chat text.
pub(crate) fn scenario_set_last_chat(text: &[u8], sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    {
        if let Some(mid) = ee_sim::ids::ScenarioManagerId::from_raw(
            crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as usize as u64,
        ) {
            {
                let world = &mut *sim_world;
                if let Some(mgr) = world.scenario_mut().manager_mut(mid) {
                    mgr.data.mLastChatText.assign_bytes(text);
                }
            };
        }
    }
    #[cfg(test)]
    let _ = (sim_world, text);
}

// ---- the players (their records; the economy's Rust: ee_sim units player_econ.rs)

/// `gWorld.mGameOptions` allows buying civilizations.
pub(crate) fn can_buy_civilization(sim_world: &ee_sim::World) -> bool {
    let options =
        records::world_handle(&sim_world.shared) + core::mem::offset_of!(super::global_objects::WorldM, mGameOptions);
    super::options::can_buy_civilization(options)
}

/// `sound->Play()` (volume 1, pan 0, pitch 1: preload_media.rs).
pub(crate) fn sound_play(sound: P) {
    // SAFETY: a live sound object
    crate::preload_media::play_sound(sound, 1.0, 0.0, 1.0);
}

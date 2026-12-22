//! The UI thread's shims over the game's globals and Rust exports, answered in Rust (LLE/UI round 12):
//! `EEUserInterface.cpp`'s one-statement shims that read a session's value or call an
//! export of another Rust module (the ghosts, the tech tree, the button objects, the physics' clock, the computer
//! players). Each is the shim's statement; the logic over [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

use crate::ui_host::game_cpp::EeScreensShimULongOut;

// ---- the globals

pub(crate) fn communications() -> usize {
    crate::gamecpp::session_objs::current().map_or(0, |session| session.raw())
}
pub(crate) fn comms_present() -> bool {
    crate::gamecpp::net::present()
}
pub(crate) fn ug_has_communications() -> bool {
    crate::gamecpp::net::present()
}
pub(crate) fn conductor() -> usize {
    ee_audio::sound::mixerobj::active().map_or(0, |m| m.raw())
}
/// The current sound manager.
pub(crate) fn sound_manager() -> Option<ee_audio::sound::managerobj::SoundManagerId> {
    ee_audio::sound::managerobj::current()
}
pub(crate) fn uim_has_manager() -> bool {
    crate::ui_runtime::ui_objects::ready_manager().is_some()
}
pub(crate) fn sh_has_user_interface() -> bool {
    crate::ui_runtime::ui_objects::ui().is_some()
}
pub(crate) fn ug_sight_on(sim_world: &mut ee_sim::World) {
    let _guard = crate::gamecpp::WorldReadGuard::acquire();
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ee_sim::units::uu_cases::set_sight_updates_in(ui.owner, true, sim_world);
    }
}

// ---- other modules' exports

pub(crate) fn ghost_count(rec: &crate::hud::hud_direct::FormCallHead, sim_world: &ee_sim::World) -> u32 {
    rec.owner.map_or(0, |_owner| ee_sim::app::ghosts::count_in(sim_world) as u32)
}
pub(crate) fn pt_node_build_time(node: usize, sim_world: &ee_sim::World) -> i64 {
    let node = crate::tech_tree::objects::live(node);
    ({
        let world = sim_world;
        ee_sim::tech::tree_objects::build_time(world, node)
    }) as i64
}
pub(crate) fn sbt_node_hot_key(node: usize, sim_world: &ee_sim::World) -> Option<crate::input::hotkeyobj::HotKey> {
    use crate::tech_tree::objects::{live, nd};
    crate::input::hotkeyobj::database_key(nd(live(node), sim_world).mHotKey)
}
/// `order_at_cursor(&GE2DPoint(x, y), NULL)`.
pub(crate) fn md_order_at_none(x: f32, y: f32, sim_world: &mut ee_sim::World) {
    let Some(ui) = crate::ui_runtime::ui_objects::ui() else { return };
    let point = ee_base::math::types::Ge2DPoint { x, y };
    crate::gamecpp::utilities::order_at_cursor(ui.owner, &ui.session, &point, 0, sim_world);
}
/// Split the HUD timer into whole minutes and remaining seconds.
pub(crate) fn mg_minutes_seconds(
    time: u32,
    minutes: EeScreensShimULongOut,
    seconds: EeScreensShimULongOut,
    world: &ee_sim::World,
) {
    let time = if time == 0 { world.shared.clock.saved().mGameTime as u32 } else { time };
    (*minutes.0, *seconds.0) = crate::physics::minutes_and_seconds(time);
}
pub(crate) fn civ_builder_button_blinking(blinking: bool, sim_world: &mut ee_sim::World) {
    crate::civilization::civ_whole_ffi::ee_screens_cb_set_blinking(blinking, sim_world);
}

/// `gMusicManager->Start()`.
pub(crate) fn ug_music() {
    crate::gamecpp::music_io::request_start()
}
pub(crate) fn ug_is_client() -> bool {
    crate::gamecpp::net::global().is_client()
}
pub(crate) fn sbt_game_clock(world: &ee_sim::World) -> f32 {
    world.shared.clock.saved().mGameClock
}

use crate::menu::dialog::request::Answer;

pub(crate) fn uim_error_has_callback(data: usize) -> bool {
    crate::ui_runtime::ui_objects::ui().is_some_and(|ui| ui.has_answer(data))
}

pub(crate) fn uim_error_callback(data: usize, sim_world: &mut ee_sim::World) {
    // Remove the answer first. A callback can pop a nested dialog or destroy the UI.
    match crate::ui_runtime::ui_objects::ui().and_then(|ui| ui.take_answer(data)) {
        Some(Answer::RestartClient(owner)) => {
            crate::menu::single_player_ffi::ee_screens_join_restart_client(&[], owner)
        }
        Some(Answer::Handler(handler, text)) => handler(&text),
        Some(Answer::Question(question)) => crate::menu::question_answers_ffi::dispatch(question, sim_world),
        Some(Answer::Boot { player, accepted }) => {
            crate::lobby::lobby_form_ffi::answer_boot(player, accepted, sim_world)
        }
        Some(Answer::Localization(job)) => crate::editor::editor_selt_ffi::post_localization(job, sim_world),
        Some(Answer::Screen(action)) => crate::ui_host::scr_direct::screen_answer(action, sim_world),
        Some(Answer::Save(save)) => crate::menu::question_answers_ffi::submit_save(save, sim_world),
        Some(Answer::Delete(target)) => crate::menu::save_load_ffi::delete_answered(target),
        None => {}
    }
}

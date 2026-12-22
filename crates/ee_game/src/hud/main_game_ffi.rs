//! Bind a main game event to its originating form and borrowed world.

use crate::hud::main_game::*;
use crate::hud::{hud_direct, hud_sends};
use crate::iced_ui::{hud, hud_model};
use crate::lobby::lobby_form::EE_SCREENS_GAME_LE_IS_CLIENT;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::Form;
use crate::menu::save_load::{EE_SCREENS_GAME_CTS_PROCESSED, EE_SCREENS_GAME_MULTIPLAYER_SESSION};
use crate::menu::settings_form::EE_SCREENS_GAME_IS_SERVER;
use crate::ui_host::{game_calls, game_cpp::Ffi, sgvw};
use crate::ui_runtime::ui_objects;
use ee_sim::world::WorldView;

/// One of the main game form's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::hud::main_game::dispatch(host, event, sim_world)
}

/// A read of the screens' shared view, which the world trace records.
fn read(form: &mut Form, op: u32, a: u32, world: &ee_sim::World) -> u32 {
    form.view(op, a, 0, world).unwrap_or(0)
}

/// Resolve the active session only for actions that need its services.
fn event_owner() -> &'static crate::sim_world::WorldCell {
    crate::ui_runtime::ui_objects::ui().expect("active HUD interface").owner
}

impl MainGameHost for Form {
    fn is_server(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_IS_SERVER, 0, world) != 0
    }
    fn is_client(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_LE_IS_CLIENT, 0, world) != 0
    }
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_MULTIPLAYER_SESSION, 0, world) != 0
    }
    fn ticks_processed(&mut self, world: &ee_sim::World) -> u32 {
        read(self, EE_SCREENS_GAME_CTS_PROCESSED, 0, world)
    }
    fn in_editor(&mut self) -> bool {
        ui_objects::in_scenario_editor()
    }
    fn has_player(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_MG_HAS_PLAYER, 0, world) != 0
    }
    fn airport_selected(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_MG_AIRPORT_SELECTED, 0, world) != 0
    }
    fn hot_key_mode(&mut self, world: &ee_sim::World) -> u32 {
        read(self, EE_SCREENS_GAME_MG_HOT_KEY_MODE, 0, world)
    }
    fn hidden_mode(&mut self, world: &ee_sim::World) -> u32 {
        read(self, EE_SCREENS_GAME_MG_HIDDEN_MODE, 0, world)
    }
    fn camera_mode(&mut self, world: &ee_sim::World) -> u32 {
        read(self, EE_SCREENS_GAME_MG_CAMERA_MODE, 0, world)
    }
    fn speed_locked(&mut self, world: &ee_sim::World) -> bool {
        read(self, EE_SCREENS_GAME_MG_LOCK_SPEED, 0, world) != 0
    }
    fn game_speed(&mut self, world: &ee_sim::World) -> f32 {
        f32::from_bits(read(self, EE_SCREENS_GAME_MG_GAME_SPEED, 0, world))
    }
    fn speed_entry(&mut self, entry: SpeedEntry, world: &ee_sim::World) -> f32 {
        f32::from_bits(read(self, EE_SCREENS_GAME_MG_SPEED_TABLE, entry as u32, world))
    }
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, world)
    }
    fn ui_state(&mut self) -> i32 {
        hud_direct::ui_state(self.word())
    }
    fn ghosts(&mut self, world: &ee_sim::World) -> u32 {
        read(self, EE_SCREENS_GAME_MG_GHOSTS, 0, world)
    }
    fn unlock_cursor(&mut self) {
        hud_direct::lock_cursor(self.word(), false);
    }
    fn show_cancel(&mut self, shown: bool) {
        hud_model::record_visible(hud::CTL_CANCEL_UI_MODE, shown);
    }
    fn refresh_group(&mut self) {
        crate::hud::main_form_fields::with_fields(ui_objects::main_game_word(), |r| r.mRefreshGroup = true);
    }
    fn set_current_group(&mut self, group: u32) {
        hud_direct::set_current_group(self.word(), group);
    }
    fn clock_mode(&mut self) -> u32 {
        hud_model::clock_mode(None)
    }
    fn set_clock_mode(&mut self, mode: u32) {
        hud_model::clock_mode(Some(mode));
    }
    fn close_behaviors(&mut self) {
        // the behaviours' panel: entity group 9 and its background
        hud_model::record_group(9, false);
        hud_model::record_background(0x97, false);
    }
    fn copy_button_look(&mut self, slot: u32, source: u32) {
        hud_model::copy_command_sprites(slot, source);
    }
    fn switch_screen(&mut self, id: u32) {
        crate::ui_runtime::ui_objects_ffi::switch_to(id);
    }
    fn dialog_shown(&mut self, world: &ee_sim::World) -> bool {
        hud_model::dialog::shown() || WorldView::from_world(world).is_some_and(|w| w.in_cinematic())
    }
    fn open_civ_builder(&mut self) -> i32 {
        crate::ui_runtime::ui_objects_ffi::open_civ_builder();
        0
    }
    fn chat_log(&mut self, text: &[u8]) {
        use crate::ui_host::game_cpp::Cpp;
        Ffi.tp_mg_chat_log(crate::ui_host::game_cpp::EeScreensShimText::of(text));
    }
    fn send(&mut self, message: MainGameMessage, world: &mut ee_sim::World) -> i32 {
        let player = WorldView::from_world(world).map_or(0, |w| w.current_player_index());
        hud_sends::send(&hud_sends::main_game(message, player)) as i32
    }
    fn quick_load(&mut self, save: QuickSave, not_found: &[u8]) {
        crate::ui_host::game_texts::quick_load(&mut Ffi, save, not_found);
    }

    fn clear_ghosts(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_clear_ghosts(&mut Ffi, self.word(), world);
    }
    fn clear_gate_ghosts(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_clear_gate_ghosts(&mut Ffi, self.word(), world);
    }
    fn set_ui_state(&mut self, state: i32, world: &mut ee_sim::World) {
        game_calls::mg_set_ui_state(&mut Ffi, self.word(), state, world);
    }
    fn reset_pointer(&mut self, _world: &mut ee_sim::World) {
        game_calls::mg_pointer(&mut Ffi, 0);
    }
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32 {
        game_calls::mg_dump_media(&mut Ffi, replace, leaks, world, event_owner()) as i32
    }
    fn show_dialog(&mut self, _world: &mut ee_sim::World) -> i32 {
        game_calls::mg_show_dialog(&mut Ffi) as i32
    }
    fn set_entity_group(&mut self, group: u32, world: &mut ee_sim::World) {
        game_calls::mg_entity_group(&mut Ffi, self.word(), group, world);
    }
    fn set_shift(&mut self, pressed: bool, world: &mut ee_sim::World) {
        game_calls::mg_shift(&mut Ffi, pressed, world);
    }
    fn enter_editor(&mut self, world: &mut ee_sim::World) -> i32 {
        game_calls::mg_to_editor(&mut Ffi, self.word(), world, event_owner()) as i32
    }
    fn quick_save(&mut self, _world: &mut ee_sim::World) {
        game_calls::mg_quick_save(&mut Ffi);
    }
    fn set_hidden_mode(&mut self, mode: u32, _world: &mut ee_sim::World) {
        game_calls::mg_set_hidden_mode(&mut Ffi, mode);
    }
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_mark_hidden_moved(&mut Ffi, world);
    }
    fn follow_lead(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_follow_lead(&mut Ffi, false, world, event_owner());
    }
    fn set_camera_mode(&mut self, mode: u32, world: &mut ee_sim::World) {
        game_calls::mg_set_camera_mode(&mut Ffi, mode, world, event_owner());
    }
    fn save_zoom_style(&mut self, _: &mut ee_sim::World) {
        game_calls::mg_zoom_style(&mut Ffi, event_owner());
    }
    fn selected_command(&mut self, index: u32, world: &mut ee_sim::World) -> u32 {
        let begun = sgvw::begin();
        let command = game_calls::mg_selected_command(&mut Ffi, index, world);
        if let Some(read) = begun {
            sgvw::record(read, &selected_command_record(index, command));
        }
        command
    }
    fn set_formation(&mut self, formation: i32, world: &mut ee_sim::World) {
        game_calls::mg_set_formation(&mut Ffi, formation, world);
    }
    fn post_user_pause(&mut self, world: &mut ee_sim::World) {
        game_calls::go_user_pause(&mut Ffi, world);
    }
}

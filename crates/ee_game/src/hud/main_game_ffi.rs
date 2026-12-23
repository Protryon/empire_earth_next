//! Bind a main game event to its originating form and borrowed world.

use crate::hud::main_form::{ClockMode, ControlGroup, HotKeyMode, MainPanel, UnitMenu};
use crate::hud::main_game::*;
use crate::hud::{hud_direct, hud_sends};
use crate::iced_ui::{hud, hud_model};
use crate::input::mouse_modes::MouseMode;
use crate::menu::menus_ffi::Form;
use crate::ui_host::{game_calls, game_cpp::Ffi, game_view, sgvw};
use crate::ui_runtime::ui_objects;
use ee_sim::world::WorldView;

/// Runs one of the main game form's events: its result.
pub(crate) fn dispatch(host: &mut Form, event: MainGameEvent, sim_world: &mut ee_sim::World) -> i32 {
    crate::hud::main_game::dispatch(host, event, sim_world)
}

/// Resolve the active session only for actions that need its services.
fn event_owner() -> &'static crate::sim_world::WorldCell {
    crate::ui_runtime::ui_objects::ui().expect("active HUD interface").owner
}

impl MainGameHost for Form {
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        game_view::is_server(&mut Ffi)
    }
    fn is_client(&mut self, _: &ee_sim::World) -> bool {
        game_view::is_client(&mut Ffi)
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        game_view::is_multiplayer(&mut Ffi)
    }
    fn ticks_processed(&mut self, _: &ee_sim::World) -> u32 {
        game_view::ticks_processed(&mut Ffi)
    }
    fn in_editor(&mut self) -> bool {
        ui_objects::in_scenario_editor()
    }
    fn has_player(&mut self, world: &ee_sim::World) -> bool {
        game_view::has_player(world)
    }
    fn airport_selected(&mut self, world: &ee_sim::World) -> bool {
        game_view::current_airport_selected(world)
    }
    fn hot_key_mode(&mut self, _: &ee_sim::World) -> HotKeyMode {
        game_view::hot_key_mode(&mut Ffi)
    }
    fn hidden_mode(&mut self, _: &ee_sim::World) -> HiddenUnits {
        HiddenUnits::from_number(game_view::hidden_mode(&mut Ffi))
    }
    fn camera_mode(&mut self, _: &ee_sim::World) -> ZoomMode {
        ZoomMode::from_number(game_view::camera_mode())
    }
    fn speed_locked(&mut self, world: &ee_sim::World) -> bool {
        game_view::speed_locked(&mut Ffi, world)
    }
    fn game_speed(&mut self, world: &ee_sim::World) -> f32 {
        game_view::game_speed(world)
    }
    fn speed_entry(&mut self, entry: SpeedEntry, _: &ee_sim::World) -> f32 {
        game_view::speed_entry(&mut Ffi, entry)
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }
    fn ui_state(&mut self) -> MouseMode {
        hud_direct::ui_state(self.word())
    }
    fn ghosts(&mut self, world: &ee_sim::World) -> u32 {
        game_view::ghost_count(world)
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
    fn set_main_panel(&mut self, panel: MainPanel) {
        hud_direct::set_main_panel(self.word(), panel);
    }
    fn clock_mode(&mut self) -> ClockMode {
        hud_model::clock_mode(None)
    }
    fn set_clock_mode(&mut self, mode: ClockMode) {
        hud_model::clock_mode(Some(mode));
    }
    fn close_behaviors(&mut self) {
        hud_model::close_menu(UnitMenu::Behaviors);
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
    fn set_ui_state(&mut self, mode: MouseMode, world: &mut ee_sim::World) {
        game_calls::mg_set_ui_state(&mut Ffi, self.word(), mode, world);
    }
    fn reset_pointer(&mut self, _world: &mut ee_sim::World) {
        game_calls::mg_pointer(&mut Ffi, crate::rts::mouse::PointerShape::Normal);
    }
    fn dump_media(&mut self, replace: bool, leaks: bool, world: &mut ee_sim::World) -> i32 {
        game_calls::mg_dump_media(&mut Ffi, replace, leaks, world, event_owner()) as i32
    }
    fn show_dialog(&mut self, _world: &mut ee_sim::World) -> i32 {
        game_calls::mg_show_dialog(&mut Ffi) as i32
    }
    fn set_entity_group(&mut self, group: ControlGroup, world: &mut ee_sim::World) {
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
    fn set_hidden_mode(&mut self, mode: HiddenUnits, _world: &mut ee_sim::World) {
        game_calls::mg_set_hidden_mode(&mut Ffi, mode as u32);
    }
    fn mark_hidden_moved(&mut self, world: &mut ee_sim::World) {
        crate::ui_host::scr_rec::mark_hidden_moved(world);
    }
    fn follow_lead(&mut self, world: &mut ee_sim::World) {
        game_calls::mg_follow_lead(&mut Ffi, false, world, event_owner());
    }
    fn set_camera_mode(&mut self, mode: ZoomMode, world: &mut ee_sim::World) {
        game_calls::mg_set_camera_mode(&mut Ffi, mode as u32, world, event_owner());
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

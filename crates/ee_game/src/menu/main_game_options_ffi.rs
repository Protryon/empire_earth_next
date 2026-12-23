//! In-game options on the active iced navigation model. Game effects call the
//! session services directly. Only the posted Play Scenario flag is shared
//! across events, and no callback runs while it is borrowed.

use std::cell::RefCell;

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::nav::{HotKey, Trigger};
use crate::menu::main_game_options::*;
use crate::menu::menu_event::MenuEvent;
use crate::menu::menus_ffi::{on_model, Form};
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi},
    game_view,
};
use crate::ui_runtime::{
    ui_objects::{self, UiSignal},
    ui_objects_ffi,
};

thread_local! {
    /// The Play Scenario event's posted flag (the UI thread's; borrowed only around its own reads and writes).
    static MAIN_GAME_OPTIONS: RefCell<MainGameOptions> = const { RefCell::new(MainGameOptions::new()) };
}

/// One of the menu's events and its result.
pub(crate) fn dispatch(host: &mut Form, event: OptionsEvent, sim_world: &mut ee_sim::World) -> i32 {
    MAIN_GAME_OPTIONS.with(|state| crate::menu::main_game_options::dispatch(host, state, event, sim_world))
}

/// The menu's open event (`OptionsEvent::Open`, which its opener hangs on the form) run at its screen's push on the
/// formless host, whose control ops are the top screen's model's.
pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(&mut Form::model(), OptionsEvent::Open, sim_world);
}

impl OptionsHost for Form {
    fn pause(&mut self) {
        game_calls::pause(&mut Ffi);
    }
    fn return_to_editor(&mut self) {
        let owner = crate::ui_runtime::ui_objects::ui().expect("active menu interface").owner;
        game_calls::go_to_editor(&mut Ffi, owner);
    }
    fn toggle_user_pause(&mut self, world: &mut ee_sim::World) {
        game_calls::go_user_pause(&mut Ffi, world);
    }
    fn request_pause(&mut self) {
        game_calls::go_request_pause(&mut Ffi);
    }
    fn open_scenario_load(&mut self, world: &mut ee_sim::World) {
        game_calls::go_to_scenario_load(&mut Ffi, world);
    }
    fn show_briefing(&mut self, world: &mut ee_sim::World) {
        game_calls::go_briefing(&mut Ffi, world);
    }
    fn exit_game(&mut self, world: &mut ee_sim::World) {
        game_calls::go_exit(&mut Ffi, world);
    }
    fn post_event(&mut self, event: MenuEvent) {
        game_calls::post_event(&mut Ffi, event);
    }

    fn resign(&mut self) {
        hud_sends::send(&hud_sends::resign());
    }
    fn restart(&mut self) {
        UiSignal::Restart.post();
    }

    fn open_screen(&mut self, id: u32, world: &mut ee_sim::World) -> i32 {
        ui_objects_ffi::open_form(id, world) as i32
    }
    fn close_screen(&mut self, _world: &mut ee_sim::World) -> i32 {
        ui_objects_ffi::close_form() as i32
    }
    fn open_settings(&mut self, world: &mut ee_sim::World) -> i32 {
        crate::menu::settings_form_ffi::set_open_event(crate::menu::settings_form::SettingsEvent::OpenInGame);
        ui_objects_ffi::open_form(crate::menu::main_game_options::GO_FORM_SETTINGS, world) as i32
    }

    fn is_server(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_server(self, world)
    }
    fn is_multiplayer(&mut self, world: &ee_sim::World) -> bool {
        MainGameHost::is_multiplayer(self, world)
    }
    fn ticks_processed(&mut self, world: &ee_sim::World) -> u32 {
        MainGameHost::ticks_processed(self, world)
    }
    fn in_editor(&mut self) -> bool {
        ui_objects::in_scenario_editor()
    }
    fn user_paused(&mut self, world: &ee_sim::World) -> bool {
        game_view::user_paused(world)
    }
    fn resign_hidden(&mut self, world: &ee_sim::World) -> bool {
        game_view::resign_hidden(&mut Ffi, world)
    }
    fn cannot_exit(&mut self, _: &ee_sim::World) -> bool {
        game_view::cannot_exit(&mut Ffi)
    }
    fn has_briefing_screen(&mut self, _: &ee_sim::World) -> bool {
        game_view::form_available(crate::iced_ui::FORM_SCENARIO_INTRO)
    }

    fn stop_options_blinking(&mut self) {
        crate::ui_host::ui_direct::options_button_seen();
    }
    fn clear_hot_keys(&mut self) {
        self.on_top(|m| m.clear_hot_keys());
    }
    fn add_hot_key(&mut self, key: u32, event: OptionsEvent) {
        self.on_top(|m| m.add_hot_key(HotKey { key, modifier: HotKey::NO_MODIFIER, event: event.into() }));
    }
    fn set_button_event(&mut self, button: Button, event: OptionsEvent) {
        self.on_top(|m| m.set_trigger(button.control(), Trigger::ButtonUp, event));
    }
    fn show_button(&mut self, button: Button, shown: bool) {
        self.on_top(|m| m.set_display_mode(button.control(), shown.into()));
    }
    fn set_button_text(&mut self, button: Button, text: &[u8]) {
        // The pause menu owns its button captions even if the opener still has a toolkit form.
        on_model(crate::iced_ui::FORM_PAUSE_MENU, |m| m.set_label(button.control(), text));
    }
    fn set_button_help(&mut self, button: Button, id: u32) {
        self.on_top(|m| m.set_string_id(button.control(), id));
    }

    fn ask(&mut self, text: &[u8], yes: OptionsEvent) {
        crate::ui_host::scr_direct::ask_options(text, yes);
    }
    fn message(&mut self, text: &[u8]) {
        Ffi.tp_message(EeScreensShimText::of(text), true);
    }
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        game_calls::string(id)
    }
}

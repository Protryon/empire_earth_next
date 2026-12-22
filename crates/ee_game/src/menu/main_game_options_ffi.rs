//! In-game options on the active iced navigation model. Game effects call the
//! session services directly. Only the posted Play Scenario flag is shared
//! across events, and no callback runs while its mutex is held.

use std::sync::Mutex;

use crate::hud::{hud_sends, main_game::MainGameHost};
use crate::iced_ui::nav::{HotKey, Trigger};
use crate::menu::main_game_options::*;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::{control_call, ControlCall, Form};
use crate::ui_host::{
    game_calls,
    game_cpp::{Cpp, EeScreensShimText, Ffi},
};
use crate::ui_runtime::{
    ui_objects::{self, UiSignal},
    ui_objects_ffi,
};

/// The Play Scenario event's posted flag (the UI thread's; locked only around its own reads and writes).
static MAIN_GAME_OPTIONS: Mutex<MainGameOptions> = Mutex::new(MainGameOptions::new());

/// One of the menu's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::main_game_options::dispatch(host, &MAIN_GAME_OPTIONS, event, sim_world)
}

/// The menu's open event (`EE_SCREENS_GO_OPEN`, which its opener hangs on the form) run at its screen's push on the
/// formless host, whose control ops are the top screen's model's (`menus_ffi::Form::op`).
pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(&mut Form::model(), EE_SCREENS_GO_OPEN, sim_world);
}

/// A yes or no read of the screens' shared view, which the world trace records.
fn view(form: &mut Form, op: u32, a: u32, world: &ee_sim::World) -> bool {
    form.view(op, a, 0, world).is_some_and(|answer| answer != 0)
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
    fn post_event(&mut self, event: u32) {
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
    fn set_settings_open_event(&mut self, event: u32) {
        crate::menu::settings_form_ffi::set_open_event(event);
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
        view(self, EE_SCREENS_GAME_GO_USER_PAUSED, 0, world)
    }
    fn resign_hidden(&mut self, world: &ee_sim::World) -> bool {
        view(self, EE_SCREENS_GAME_GO_HIDE_RESIGN, 0, world)
    }
    fn cannot_exit(&mut self, world: &ee_sim::World) -> bool {
        view(self, EE_SCREENS_GAME_GO_CANNOT_EXIT, 0, world)
    }
    fn has_briefing_screen(&mut self, world: &ee_sim::World) -> bool {
        view(self, EE_SCREENS_GAME_GO_FORM_EXISTS, crate::iced_ui::FORM_SCENARIO_INTRO, world)
    }

    fn stop_options_blinking(&mut self) {
        crate::ui_host::ui_direct::options_button_seen();
    }
    fn clear_hot_keys(&mut self) {
        self.on_top(0, ControlCall::ClearHotKeys);
    }
    fn add_hot_key(&mut self, key: u32, event: u32) {
        self.on_top(0, ControlCall::HotKey(HotKey { key, modifier: HotKey::NO_MODIFIER, event }));
    }
    fn set_button_event(&mut self, button: Button, event: u32) {
        self.on_top(button.control(), ControlCall::Trigger(Trigger::ButtonUp, event));
    }
    fn show_button(&mut self, button: Button, shown: bool) {
        self.on_top(button.control(), ControlCall::DisplayMode(shown.into()));
    }
    fn set_button_text(&mut self, button: Button, text: &[u8]) {
        // The pause menu owns its button captions even if the opener still has a toolkit form.
        control_call(crate::iced_ui::FORM_PAUSE_MENU, button.control(), ControlCall::SetLabel(text));
    }
    fn set_button_help(&mut self, button: Button, id: u32) {
        self.on_top(button.control(), ControlCall::StringId(id));
    }

    fn ask(&mut self, text: &[u8], yes: u32) {
        Ffi.tp_go_question(yes, EeScreensShimText::of(text));
    }
    fn message(&mut self, text: &[u8]) {
        Ffi.tp_message(EeScreensShimText::of(text), true);
    }
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, sim_world)
    }
}

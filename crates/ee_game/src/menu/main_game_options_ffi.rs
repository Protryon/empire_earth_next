//! The in-game options menu's host over the C++ calls (`main_game_options.rs`; `UI Events/EEScreens.cpp`) and its
//! state. The menu (form 28) is model-backed (`iced_ui::nav`): its open writes its controls' state, its hot keys and
//! its buttons' events on its screen's model (the formless host's: `menus_ffi::Form::op`).

use std::sync::Mutex;

use crate::menu::main_game_options::*;
use crate::menu::menus::EE_SCREENS_TEXT_STRING;
use crate::menu::menus_ffi::Form;

/// The Play Scenario event's posted flag (the UI thread's; locked only around its own reads and writes).
static MAIN_GAME_OPTIONS: Mutex<MainGameOptions> = Mutex::new(MainGameOptions::new());

/// One of the menu's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::main_game_options::dispatch(host, &MAIN_GAME_OPTIONS, event, sim_world)
}

/// The menu's open event (`EE_SCREENS_GO_OPEN`, which its opener hangs on the form) run at its screen's push on the
/// formless host, whose control ops are the top screen's model's (`menus_ffi::Form::op`).
pub(crate) fn opened(sim_world: &mut ee_sim::World) {
    dispatch(&mut Form(core::ptr::null_mut(), core::ptr::null_mut()), EE_SCREENS_GO_OPEN, sim_world);
}

impl OptionsHost for Form {
    fn open_screen(&mut self, id: u32, world: &mut ee_sim::World) -> u32 {
        crate::ui_runtime::ui_objects_ffi::open_form(id, world)
    }
    fn close_screen(&mut self, _world: &mut ee_sim::World) -> u32 {
        crate::ui_runtime::ui_objects_ffi::close_form()
    }

    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, sim_world: &mut ee_sim::World) -> u32 {
        self.op(op, a, b, c, 0, sim_world)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World) {
        self.put(which, arg, text, sim_world);
    }
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, sim_world)
    }
}

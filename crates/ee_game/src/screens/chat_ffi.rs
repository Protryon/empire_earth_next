//! The chat forms' host over the C++ calls (`chat.rs`; `UI Events/EEScreens.cpp`).

use crate::screens::chat::ChatHost;
use crate::screens::menus::EE_SCREENS_TEXT_STRING;
use crate::screens::menus_ffi::Form;

/// One of the chat forms' events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::screens::chat::dispatch(host, event, sim_world)
}

impl ChatHost for Form {
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32, sim_world: &mut ee_sim::World) -> u32 {
        self.op(op, a, b, c, 0, sim_world)
    }
    fn text(&mut self, which: u32, arg: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(which, arg, sim_world)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8], sim_world: &mut ee_sim::World) {
        self.put(which, arg, text, sim_world);
    }
    fn string(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id, sim_world)
    }
}

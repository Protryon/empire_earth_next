//! The selected unit's debug sound panel.
use crate::iced_ui::debug_sound::Message;
use crate::menu::debug_sound;
use crate::menu::debug_sound_calls::Host;
use crate::ui_host::game_cpp::Ffi;

pub(crate) fn run(message: Message, sim_world: &mut ee_sim::World) {
    let Some(command) = message.command() else { return };
    debug_sound::execute(&mut Host(Ffi), command, sim_world);
}

pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    debug_sound::dispatch(&mut Host(Ffi), event, None, sim_world)
}

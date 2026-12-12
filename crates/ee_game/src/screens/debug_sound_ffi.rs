//! The debug sound panel's host over the C++ calls (`debug_sound.rs`; `UI Events/EEScreens.cpp`).

use crate::screens::debug_sound::{DebugSoundHost, EE_SCREENS_GAME_DSU_SOUND, EE_SCREENS_GAME_DSU_VOLUME};
use crate::screens::menus_ffi::Form;

/// One of the panel's events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32) -> Option<i32> {
    crate::screens::debug_sound::dispatch(host, event)
}

impl DebugSoundHost for Form {
    fn select_sound(&mut self, kind: u32) -> bool {
        self.op(EE_SCREENS_GAME_DSU_SOUND, kind, 0, 0, 0) == 2
    }
    fn slider_value(&mut self) -> Option<i32> {
        ee_ui::direct::slider_call(self.1, ee_ui::sliderobj::EeUiSliderCall::CurrentRangeValue, 0, 0).map(|v| v as i32)
    }
    fn set_volume(&mut self, volume: f32) {
        self.op(EE_SCREENS_GAME_DSU_VOLUME, volume.to_bits(), 0, 0, 0);
    }
    fn show_value(&mut self, id: u32, value: i32) {
        crate::screens::scr_direct::set_debug_sound_value(id, value);
    }
    fn close(&mut self) {
        self.op(crate::screens::menus::EE_SCREENS_OP_POP, 0, 0, 0, 0);
    }
}

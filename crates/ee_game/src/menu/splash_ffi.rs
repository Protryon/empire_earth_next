//! Bind loading rows to the lobby view and the iced splash model.

use crate::menu::menus::{EE_SCREENS_OP_SHOW, EE_SCREENS_TEXT_LABEL};
use crate::menu::menus_ffi::Form;
use crate::menu::splash::*;
use crate::ui_host::{game_calls, game_cpp::Ffi};

/// The loading screen's event and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    crate::menu::splash::dispatch(host, event, sim_world)
}

impl SplashHost for Form {
    fn lock_options(&mut self, world: &mut ee_sim::World) {
        game_calls::ss_lock(&mut Ffi, true, world);
    }
    fn unlock_options(&mut self, world: &mut ee_sim::World) {
        game_calls::ss_lock(&mut Ffi, false, world);
    }
    fn human_count(&mut self, world: &mut ee_sim::World) -> u32 {
        self.op(EE_SCREENS_GAME_SS_HUMANS, 0, 0, 0, 0, world)
    }
    fn slot(&mut self, index: u32, world: &mut ee_sim::World) -> SplashSlot {
        let value = self.op(EE_SCREENS_GAME_SS_PLAYER, index, 0, 0, 0, world);
        SplashSlot { kind: (value as u8).into(), local: value & 0x100 != 0 }
    }
    fn set_local_row(&mut self, row: u32, world: &mut ee_sim::World) {
        self.op(EE_SCREENS_GAME_SS_LOCAL, row, 0, 0, 0, world);
    }
    fn show(&mut self, control: u32, world: &mut ee_sim::World) {
        self.op(EE_SCREENS_OP_SHOW, control, 1, 0, 0, world);
    }
    fn init_bar(&mut self, bar: u32, player_slot: Option<u32>, sim_world: &mut ee_sim::World) {
        if let Some(slot) = player_slot {
            self.op(crate::menu::splash::EE_SCREENS_OP_SS_BAR_PLAYER_COLOUR, bar, slot, 0, 0, sim_world);
        }
        crate::iced_ui::with_nav_model(crate::iced_ui::FORM_SPLASH, |model| {
            if player_slot.is_none() {
                model.set_bar_colour(bar, [1.0; 3]);
            }
            model.set_bar_value(bar, 0);
        });
    }
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8> {
        let (which, arg) = match source {
            SplashText::Title => (EE_SCREENS_TEXT_SS_TITLE, 0),
            SplashText::Copyright => (EE_SCREENS_TEXT_SS_COPYRIGHT, 0),
            SplashText::RegisteredName => (EE_SCREENS_TEXT_SS_SUFFIX, 0),
            SplashText::SlotName(index) => (EE_SCREENS_TEXT_SS_NAME, index),
        };
        self.get(which, arg, world)
    }
    fn label(&mut self, control: u32, text: &[u8], world: &mut ee_sim::World) {
        self.put(EE_SCREENS_TEXT_LABEL, control, text, world);
    }
}

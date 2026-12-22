//! Bind loading rows to the lobby view and the iced splash model.

use std::sync::atomic::Ordering;

use crate::menu::menus_ffi::{ControlCall, Form};
use crate::menu::splash::*;
use crate::ui_host::{game_calls, game_cpp::Ffi, game_view, texts_calls};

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
    fn human_count(&mut self, _: &mut ee_sim::World) -> u32 {
        game_view::human_count(&mut Ffi)
    }
    fn slot(&mut self, index: u32, world: &mut ee_sim::World) -> SplashSlot {
        game_view::loading_slot(&mut Ffi, index, world)
    }
    fn set_local_row(&mut self, row: u32, _: &mut ee_sim::World) {
        if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
            ui.mLocalPlayer.store(row.cast_signed(), Ordering::Release);
        }
    }
    fn show(&mut self, control: u32, _: &mut ee_sim::World) {
        self.on_top(control, ControlCall::DisplayMode(1));
    }
    fn init_bar(&mut self, bar: u32, player_slot: Option<u32>, sim_world: &mut ee_sim::World) {
        let colour = player_slot.map_or([1.0; 3], |slot| game_view::slot_colour(&mut Ffi, slot, sim_world));
        crate::iced_ui::with_nav_model(crate::iced_ui::FORM_SPLASH, |model| {
            model.set_bar_colour(bar, colour);
            model.set_bar_value(bar, 0);
        });
    }
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8> {
        match source {
            SplashText::Title => texts_calls::registered_line(),
            SplashText::Copyright => texts_calls::copyright_line(),
            SplashText::RegisteredName => game_view::registered_name(&mut Ffi),
            SplashText::SlotName(index) => game_view::slot_name(&mut Ffi, index, world),
        }
    }
    fn label(&mut self, control: u32, text: &[u8], _: &mut ee_sim::World) {
        self.set_label(control, text);
    }
}

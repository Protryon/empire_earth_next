//! Bind loading rows to the lobby view and the iced splash model.

use std::sync::atomic::Ordering;

use crate::menu::menus_ffi::Form;
use crate::menu::splash::*;
use crate::ui_host::{game_cpp::Ffi, game_view, texts_calls};
use ee_sim::ids::LobbySeat;

impl SplashHost for Form {
    fn human_count(&mut self, _: &mut ee_sim::World) -> u32 {
        game_view::human_count(&mut Ffi)
    }
    fn slot(&mut self, seat: LobbySeat, world: &mut ee_sim::World) -> SplashSlot {
        game_view::loading_slot(&mut Ffi, seat, world)
    }
    fn set_local_row(&mut self, row: u32, _: &mut ee_sim::World) {
        if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
            ui.local_player.store(row.cast_signed(), Ordering::Release);
        }
    }
    fn show(&mut self, control: Control, _: &mut ee_sim::World) {
        self.on_top(|m| m.set_display_mode(control.number(), 1));
    }
    fn init_bar(&mut self, bar: Control, seat: Option<LobbySeat>, sim_world: &mut ee_sim::World) {
        let colour = seat.map_or([1.0; 3], |seat| game_view::slot_colour(&mut Ffi, seat, sim_world));
        crate::iced_ui::with_nav_model(crate::iced_ui::ScreenId::Splash, |model| {
            model.set_bar_colour(bar.number(), colour);
            model.set_bar_value(bar.number(), 0);
        });
    }
    fn text(&mut self, source: SplashText, world: &mut ee_sim::World) -> Vec<u8> {
        match source {
            SplashText::Title => texts_calls::registered_line(),
            SplashText::Copyright => texts_calls::copyright_line(),
            SplashText::RegisteredName => game_view::registered_name(&mut Ffi),
            SplashText::SeatName(seat) => game_view::slot_name(&mut Ffi, seat, world),
        }
    }
    fn label(&mut self, control: Control, text: &[u8], _: &mut ee_sim::World) {
        self.set_label(control.number(), text);
    }
}

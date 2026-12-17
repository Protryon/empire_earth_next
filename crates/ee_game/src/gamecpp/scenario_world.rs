//! Game services used by the active scenario run.
impl ee_sim::scenario::effect_bindings::ScenarioServices for super::scenario_host::Game {
    fn mark_options_out(slot: u32) {
        super::world::mark_options_out(slot);
    }
    fn local_player_out() {
        super::world::local_player_out();
    }
    fn tick_rate(_: &ee_sim::units::physics_save::SessionClock, _: f32) -> u32 {
        super::records::physics_rts(super::globals::get!(gPhysics) as super::P).mTicksPerSecond
    }
    fn redraw_minimap() {
        super::minimap::redraw_if_installed();
    }
    fn project_weather(change: ee_sim::world::environment::WeatherProjection) {
        super::weather::project_weather(change);
    }
    fn has_main_form() -> bool {
        !crate::screens::ui_objects::main_game_form().is_null()
    }
    fn refresh_group() {
        super::records::with_main_form(|r| r.mRefreshGroup = true);
    }
    fn blink_civilization() {
        crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking(true);
    }
    fn blink_scenario() {
        crate::screens::sci_calls::ffi::ee_screens_sci_set_blinking(true);
    }
    fn scenario_form() -> usize {
        crate::screens::sci_calls::ffi::ee_screens_sci_get() as usize
    }
}

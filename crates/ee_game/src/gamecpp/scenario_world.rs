//! Game-side consumers of scenario notifications.
pub(crate) fn present_notice(notice: ee_sim::world::outputs::ScenarioNotice, sim_world: &mut ee_sim::World) {
    use ee_sim::world::outputs::ScenarioNotice;
    match notice {
        ScenarioNotice::RedrawMinimap => super::minimap::ee_gamecpp_minimap_redraw(sim_world),
        ScenarioNotice::SeatOut(slot) => super::world::mark_options_out(slot, sim_world),
        ScenarioNotice::LocalPlayerOut => super::world::local_player_out(sim_world),
        ScenarioNotice::PrepareBriefing => {
            crate::screens::sci_calls::ffi::ee_screens_sci_get();
        }
        ScenarioNotice::BlinkBriefing => crate::screens::sci_calls::ffi::ee_screens_sci_set_blinking(true),
        ScenarioNotice::BlinkCivilization => {
            crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking(true, sim_world);
        }
    }
}

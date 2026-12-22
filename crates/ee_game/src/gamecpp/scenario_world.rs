//! Game-side consumers of scenario notifications.
pub(crate) fn present_notice(notice: ee_sim::world::outputs::ScenarioNotice, sim_world: &mut ee_sim::World) {
    use ee_sim::world::outputs::ScenarioNotice;
    match notice {
        ScenarioNotice::RedrawMinimap => super::minimap::ee_gamecpp_minimap_redraw(sim_world),
        ScenarioNotice::SeatOut(slot) => super::world::mark_options_out(slot, sim_world),
        ScenarioNotice::LocalPlayerOut => super::world::local_player_out(sim_world),
        // the introduction is made on its first use
        ScenarioNotice::PrepareBriefing => {}
        ScenarioNotice::BlinkBriefing => {
            crate::ui_host::game_calls::blink_briefing(&mut crate::ui_host::game_cpp::Ffi, true)
        }
        ScenarioNotice::BlinkCivilization => {
            crate::civilization::civ_whole_ffi::ee_screens_cb_set_blinking(true, sim_world);
        }
    }
}

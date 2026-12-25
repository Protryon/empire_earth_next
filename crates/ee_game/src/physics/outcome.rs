//! A game's end as the players see it: the campaign's texts, the victory check's outcome and the local result.

use super::*;

/// EndGame's won campaign scenario: the player's progress loaded, the scenario saved as completed.
#[cfg(not(test))]
fn campaign_win(sim_world: &mut ee_sim::World) {
    let options = &sim_world.game_options;
    let (campaign, scenario) = (options.campaign_name.bytes_vec(), options.scenario_name.bytes_vec());
    let checksum = options.fields.campaign_checksum;
    let mut progress = crate::campaign::CampaignProgress::default();
    if progress.load(&campaign, checksum, true).is_ok() {
        let player = crate::gamecpp::map::local(sim_world);
        let civ_points = crate::civilization::profile::points(player, sim_world).0 as i32;
        let save = |name: &[u8]| crate::civilization::civ_whole_ffi::save_player_civilization(name, sim_world);
        progress.save_completed_scenario(&campaign, &scenario, checksum, civ_points, save).ok();
    }
}

/// Deliver game and network notices only between simulation borrows.
pub(super) fn present_outcome(frame: PhysicsFrame<'_>, mut check: VictoryCheck, sim_world: &mut ee_sim::World) {
    loop {
        match check.advance(sim_world) {
            VictoryEvent::Departed { id, player } => gc::world::publish_departure(frame.owner, id, player, sim_world),
            VictoryEvent::Announcement { message, .. } => {
                let (won, name) = message.announcement();
                frame.owner.announce_result(won, name);
            }
            VictoryEvent::BeginEnd => {
                sim_world.shared.camera.set_counts_own_frames(true);
            }
            VictoryEvent::LocalResult => show_local_result(frame, sim_world),
            VictoryEvent::PauseServer => {
                if let Some(server) = gc::net::global().server {
                    server.pause_game(true).ok();
                }
            }
            VictoryEvent::Complete(_) => return,
        }
    }
}

fn show_local_result(frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    if sim_world.game_options.is_campaign() && frame.current_result(sim_world) == 1 {
        #[cfg(not(test))]
        campaign_win(sim_world);
    }
    if frame.current_result(sim_world) != 0 {
        sys::civ_builder_set_blinking(false, sim_world);
        sys::blink_game_options();
    }
}

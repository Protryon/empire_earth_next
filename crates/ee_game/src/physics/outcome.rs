//! A game's end as the players see it: the campaign's texts, the victory check's outcome and the local result.

use super::*;

/// The campaign texts as bytes: the campaign progress's user (`gCampaignUser`, "default"), the game's campaign (1) or
/// scenario (2) name.
fn campaign_text(which: i64, sim_world: &ee_sim::World) -> Vec<u8> {
    match which {
        0 => b"default".to_vec(),
        1 => sim_world.game_options.campaign_name.bytes_vec(),
        _ => sim_world.game_options.scenario_name.bytes_vec(),
    }
}

/// EndGame's won campaign scenario: the user's progress loaded, the scenario saved as completed.
fn campaign_win(sim_world: &mut ee_sim::World) {
    let (user, campaign, scenario) =
        (campaign_text(0, sim_world), campaign_text(1, sim_world), campaign_text(2, sim_world));
    let checksum = sim_world.game_options.fields.campaign_checksum;
    let mut progress = crate::campaign::EeCampaignProgress::default();
    if progress.load(&user, &campaign, checksum, true, sim_world) == 0 {
        progress.save_completed_scenario(&user, &campaign, &scenario, checksum, sim_world);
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
        campaign_win(sim_world);
    }
    if frame.current_result(sim_world) != 0 {
        sys::civ_builder_set_blinking(false, sim_world);
        sys::blink_game_options();
    }
}

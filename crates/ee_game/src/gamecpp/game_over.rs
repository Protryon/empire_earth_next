//! Present each match notification between simulation advances. The next
//! advance commits an announced result even when chat is disabled.
use ee_sim::units::game_over::{VictoryCheck, VictoryEvent};
use ee_sim::world::WorldView;

pub(crate) fn result(owner: &crate::sim_world::WorldCell, world: WorldView<'_>) -> i64 {
    let mut check = VictoryCheck::new(world.into());
    loop {
        match owner.update(std::panic::Location::caller(), |arena| check.advance(arena)) {
            VictoryEvent::Departed { slot, player } => super::world::publish_departure(slot, player),
            VictoryEvent::Announcement { message, .. } => message.post_chat(),
            VictoryEvent::Complete(result) => return result,
        }
    }
}

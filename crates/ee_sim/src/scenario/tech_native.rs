//! Scenario technology prerequisites, evaluated from the active player's records.
use crate::tech::nodes::ScenarioPrerequisite;
use crate::units::{player::PlayerQuery, player_units::Roster};

/// Epochs compare against progress. Later IDs use the prerequisite flags,
/// evaluated against the same technology database as the epoch boundary.
pub(super) fn technology_available_in(
    world: &crate::World,
    published: Option<crate::world::PlayerView<'_>>,
    player: i32,
    technology: i32,
) -> bool {
    if technology < world.tech().epoch_count() {
        let epoch = published
            .and_then(|p| p.player().objects.mTechnologies)
            .map_or(0, |id| i64::from(world.tech().tree_fields(id).mCurrentEpoch));
        return epoch >= i64::from(technology);
    }
    if !(0..17).contains(&player) {
        return false;
    }
    let handle = published.map(|p| p.handle()).unwrap_or_else(|| Roster::Slot(player as usize).resolve(world));
    ScenarioPrerequisite(technology).read(world, handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability_ignores_research_only_after_checking_the_prerequisite() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        let s = world.tech_mut();
        let tree = s.new_tree();
        player.objects.mTechnologies = Some(tree);
        let epoch = s.new_node(true);
        s.tree_fields_mut(tree).epochs_mut().push(epoch);
        let data = s.new_data();
        s.data_mut(data).unwrap().fields.mID = 0;
        s.fields_mut(epoch).mData = Some(data);
        s.fields_mut(epoch).mTree = Some(tree);
        world.set_player(slot, player);
        let handle = world.player_handle(slot);
        for makes_unit in [false, true] {
            world.tech_mut().data_mut(data).unwrap().fields.mMakesUnit = makes_unit;
            for researched in [false, true] {
                world.tech_mut().fields_mut(epoch).mIsResearched = researched;
                for allowed in [false, true] {
                    world.tech_mut().fields_mut(epoch).mIsAvailable = allowed;
                    let available = ScenarioPrerequisite(0).read(&world, handle);
                    assert_eq!(available, (makes_unit || researched) && allowed);
                    assert_eq!(world.tech().fields(epoch).mIsResearched, researched);
                }
            }
        }
        assert!(!ScenarioPrerequisite(1001).read(&world, handle));
        world.tech_mut().finish_database(tree, 15);
        world.tech_mut().tree_fields_mut(tree).mCurrentEpoch = 4;
        let published = || crate::world::PlayerView::from_world_handle(&world, handle);
        assert!(technology_available_in(&world, published(), 1, 4));
        assert!(!technology_available_in(&world, published(), 1, 5));
        assert!(!technology_available_in(&world, published(), 1, 15));
    }

    #[test]
    fn missing_player_has_no_tree() {
        let world = crate::World::new();
        assert!(!ScenarioPrerequisite(4).query_in(&world, Roster::Slot(1)));
    }
}

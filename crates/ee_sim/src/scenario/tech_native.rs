//! Scenario technology prerequisites, evaluated from the active player's records.
use crate::ids::TechnologyId;
use crate::tech::nodes::ScenarioPrerequisite;
use crate::units::player::PlayerQuery;

/// Epochs compare against progress. Later IDs use the prerequisite flags,
/// evaluated against the same technology database as the epoch boundary.
pub(super) fn technology_available_in(
    world: &crate::World,
    published: crate::world::PlayerView<'_>,
    technology: TechnologyId,
) -> bool {
    if technology.raw() < world.tech().epoch_count() {
        let epoch = published
            .player()
            .objects
            .technologies
            .map_or(0, |id| i64::from(world.tech().tree_fields(id).current_epoch));
        return epoch >= i64::from(technology.raw());
    }
    ScenarioPrerequisite(technology).read(world, Some(published.key()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::player_units::Roster;

    #[test]
    fn availability_ignores_research_only_after_checking_the_prerequisite() {
        let mut world = crate::World::new();
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        let s = world.tech_mut();
        let tree = s.new_tree();
        player.objects.technologies = Some(tree);
        let epoch = s.new_node(true);
        s.tree_fields_mut(tree).epochs_mut().push(epoch);
        let data = s.new_data();
        s.data_mut(data).unwrap().fields.id = TechnologyId::new(0);
        s.fields_mut(epoch).data = Some(data);
        s.fields_mut(epoch).tree = Some(tree);
        world.set_player(slot, player);
        let handle = world.player_key(slot);
        for makes_unit in [false, true] {
            world.tech_mut().data_mut(data).unwrap().fields.makes_unit = makes_unit;
            for researched in [false, true] {
                world.tech_mut().fields_mut(epoch).is_researched = researched;
                for allowed in [false, true] {
                    world.tech_mut().fields_mut(epoch).is_available = allowed;
                    let available = ScenarioPrerequisite(TechnologyId::new(0)).read(&world, handle);
                    assert_eq!(available, (makes_unit || researched) && allowed);
                    assert_eq!(world.tech().fields(epoch).is_researched, researched);
                }
            }
        }
        assert!(!ScenarioPrerequisite(TechnologyId::new(1001)).read(&world, handle));
        world.tech_mut().finish_database(tree, 15);
        world.tech_mut().tree_fields_mut(tree).current_epoch = 4;
        let published = || crate::world::PlayerView::from_world_handle(&world, handle).unwrap();
        assert!(technology_available_in(&world, published(), TechnologyId::new(4)));
        assert!(!technology_available_in(&world, published(), TechnologyId::new(5)));
        assert!(!technology_available_in(&world, published(), TechnologyId::new(15)));
    }

    #[test]
    fn missing_player_has_no_tree() {
        let world = crate::World::new();
        assert!(!ScenarioPrerequisite(TechnologyId::new(4))
            .query_in(&world, Roster::Slot(crate::ids::PlayerId::new(1).unwrap())));
    }
}

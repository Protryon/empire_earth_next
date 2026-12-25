use super::*;

#[test]
fn empty_group_retires_in_the_release_edit_unless_the_goal_still_needs_delivery() {
    let mut world = World::new();
    let group = new_active_group(&mut world, None);
    assert!(ReleaseGroup(group).apply_in(&mut world).is_none());
    assert!(world.groups().get(group).is_none());

    let pending = new_active_group(&mut world, None);
    live_group(&mut world, pending).goal = Some(GoalId::fixture(7));
    assert!(ReleaseGroup(pending).apply_in(&mut world).is_some());
    assert_eq!(group_in(&world, pending).goal, Some(GoalId::fixture(7)));
}

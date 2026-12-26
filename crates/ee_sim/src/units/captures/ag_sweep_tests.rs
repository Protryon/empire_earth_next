//! AGPL capture checks for goal sampling, publication order, reservations and the final random draw.

use super::*;
use crate::unit_ids::EEUnitActionID;

use std::sync::Arc;

#[test]
fn a_record_draws_once_after_the_pending_groups() {
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    player.group_lists = Some(crate::units::group_obj::EeUnitsPlayerGroups {
        pending: vec![1, 4, 9].into_iter().map(|n| crate::ids::GroupId::from_parts(n, 1)).collect(),
        ..Default::default()
    });
    world.set_player(id, player);
    let mut r = capture_record::Record::for_recording(TAG, world.shared.recording.clone());
    r.i32(5);
    let mut expected = ee_base::random::RandomStream::default();
    world.restore_gameplay_seed(37);
    expected.set_seed(37);
    let draw = expected.generate_int(0, 0x3fff_ffff);
    let mut pass = CapturePass::new(world.player_key(id).unwrap(), crate::ids::GroupId::from_parts(11, 1), &[], &[]);
    let CaptureStep::FinalDraw(sample) = pass.advance(&mut world, &mut r) else { panic!("missing draw") };
    assert!(sample.is_ok());
    let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
    assert!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|world| write_draw(&mut r, sample, &owner, world))
    );
    assert_eq!(&r.data[4..8], &2u32.to_le_bytes());
    let pending_end = r.data.len() - 4;
    assert_eq!(&r.data[pending_end - 4..pending_end], &3u32.to_le_bytes());
    assert_eq!(&r.data[pending_end..], &draw.to_le_bytes());
    assert_eq!(owner.0.lock().unwrap().gameplay_seed(), expected.seed());
}

#[test]
fn a_record_reads_new_queues_after_capturing_the_current_goal() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.group_lists = Some(Default::default());
    world.set_player(slot, player);
    let goal = moving([1., 2., 3.], true, 0.).insert_in(&mut world, true).unwrap();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.complex.goal_state = Some(goal);
    let (id, _) = world.units_mut().insert(unit, true);
    let members = [world.units().key_of(id).unwrap()];
    let mut pass =
        CapturePass::new(world.player_key(slot).unwrap(), crate::ids::GroupId::from_parts(0, 1), &members, &[]);
    let mut r = capture_record::Record::for_recording(TAG, Arc::default());
    let CaptureStep::Location(call) = pass.advance(&mut world, &mut r) else { panic!("missing goal") };
    let _ = call;
    let start = r.data.len();
    let base = world.goals().get(goal).unwrap();
    assert_eq!(&r.data[start - 8..start - 4], &(base.kind as i32).to_le_bytes());
    assert_eq!(&r.data[start - 4..], &base.id.to_le_bytes());
    write_location(&mut r, [3., 2., 1.]);
    assert_eq!(&r.data[start..], &[3.0f32, 2.0, 1.0].map(f32::to_le_bytes).concat());
    let queue_start = r.data.len();
    let unit = world.units_mut().get_mut(id).unwrap();
    crate::units::goals::grow_unit_goal_queues(unit, 1);
    unit.owned_goal_queue_mut(0).unwrap().goals.push(None);
    world.observe_draws(move |_, world| {
        assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0).unwrap().goals, [None]);
        world.restore_gameplay_seed(91);
    });
    let owner = Arc::new(crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)));
    let CaptureStep::FinalDraw(sample) = pass.advance(&mut owner.0.lock().unwrap(), &mut r) else {
        panic!("missing draw")
    };
    assert!(sample.is_err());
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|world| write_draw(
        &mut r,
        sample,
        owner.as_ref(),
        world
    )));
    assert_eq!(owner.0.lock().unwrap().gameplay_seed(), 91);
    assert_eq!(&r.data[queue_start..queue_start + 12], &[1i32, 1, -1].map(i32::to_le_bytes).concat());
}

#[test]
fn a_move_carries_its_yaw_and_together_flag() {
    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    for (location, together, yaw) in [([1., 2., 3.], true, 0.5), ([4., 5., 6.], false, 0.)] {
        let goal = moving(location, together, yaw).insert_in(&mut world, true).unwrap();
        let crate::world::GoalKind::Location(state) = &world.goals().get(goal).unwrap().state else {
            panic!("location goal")
        };
        assert_eq!(state.location, location);
        assert_eq!(state.group_movement, together);
        assert_eq!(state.should_face, yaw != 0.);
        assert_eq!(state.yaw, yaw);
        assert!(state.forced_move);
    }
}

#[test]
fn the_tag_is_agpl() {
    assert_eq!(TAG, (b'A' as u32) | (b'G' as u32) << 8 | (b'P' as u32) << 16 | (b'L' as u32) << 24);
}

#[test]
fn spread_skips_pending_and_attack_publishes_before_plan() {
    use crate::units::group_host::GameGroups;
    let mut world = crate::World::new();
    let id = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    player.group_lists = Some(Default::default());
    world.set_player(id, player);
    let owner = world.player_key(id);
    let group = go::new_active_group(&mut world, owner);
    let pending = |w: &crate::World| w.player_by_handle(owner).unwrap().group_lists.as_ref().unwrap().pending.clone();
    publish::<GameGroups>(
        &mut world,
        GroupOrder { group, goal: Some(None), queued: Some(false), ..GroupOrder::new(group) },
    );
    assert!(pending(&world).is_empty());
    publish::<GameGroups>(
        &mut world,
        GroupOrder {
            group,
            goal: Some(None),
            queued: Some(true),
            action: Some(EEUnitActionID::kActionAttackLocation),
            special_attack: true,
            ..GroupOrder::new(group)
        },
    );
    let fields = go::active_group_fields(&world, group);
    assert!(fields.is_queued && fields.is_special_attack && !fields.moves_together);
    assert_eq!(fields.action, EEUnitActionID::kActionAttackLocation);
    assert_eq!(pending(&world), [group]);
}

#[test]
fn reserves_all_members_in_id_order_but_probes_the_first_five_in_roster_order() {
    let mut world = crate::World::new();
    let group = go::new_active_group(&mut world, None);
    let mut members = Vec::new();
    for id in (1..=6).rev() {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.unit_id = id;
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.physical_model.location.m[0][3] = id as f32;
        let id = world.units_mut().insert(unit, false).0;
        members.push(world.units().key_of(id).unwrap());
    }
    let probes = reserve_positions(&mut world, group, &members);
    assert_eq!(probes.iter().map(|p| p[0]).collect::<Vec<_>>(), [6., 5., 4., 3., 2.]);
    let destinations = go::destinations(&world, group);
    assert_eq!(destinations.len(), 6);
    assert_eq!(destinations[0].0, 1);
    assert_eq!(destinations[0].1[0], 1.);
}

use super::*;

#[test]
fn distances_round_down_even_when_the_next_square_overflows() {
    for q in [i32::MIN, -1, 0, 1, 2, 8, 9, 10, 46_340 * 46_340 - 1, 46_340 * 46_340, i32::MAX] {
        let distance = i64::from(whole_tiles(q));
        let squared = i64::from(q.max(0));
        assert!(distance >= 0 && distance * distance <= squared);
        assert!((distance + 1) * (distance + 1) > squared);
    }
}

#[test]
fn a_unit_whose_goal_is_gone_is_not_idle() {
    assert_eq!(goal_word(None), c"idle");
    assert_eq!(goal_word(Some(Some(EEUnitGoalKind::kGoalPatrol))), c"patrol");
    assert_eq!(goal_word(Some(None)), c"other");
}

#[test]
fn nearby_carcasses_do_not_block_resource_sites() {
    // Two dead elephants at (42,51) blocked both gold mines on 507.
    assert!(!active_threat(0, 12.0, 0));
    assert!(!active_threat(-1, 12.0, 0));
    assert!(active_threat(1, 12.0, 0));
    assert!(active_threat(1, 5.0, 60_000));
    assert!(!active_threat(40, 12.0, 60_001));
    assert!(!active_threat(40, 0.0, 0));
}

#[test]
fn units_state_follows_player_placement_and_rejects_freed_keys() {
    let mut world = crate::World::new();
    let cp = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    assert!(cp.units_key(&world).is_none());
    let key = cp.ensure_units(&mut world);
    let old = crate::cp::objects::EeCpObjects { units_state: Some(key), ..Default::default() };
    assert!(old.units_state(&world).is_some());
    world.ai_units_states_mut().get_mut(key).unwrap().held.insert(42);
    assert!(!cp.held_for_reflex(&world, 42));
    world.ai_units_states_mut().get_mut(key).unwrap().reflex_held = true;
    world.install_player_from_handle(crate::ids::PlayerId::new(1).unwrap(), cp.0);
    assert!(cp.held_for_reflex(&world, 42));
    assert!(!cp.held_for_reflex(&world, 41));
    assert_eq!(cp.ensure_units(&mut world), key);
    assert!(cp.remove_units(&mut world).unwrap().held.contains(&42));
    assert!(cp.units_key(&world).is_none());
    assert!(cp.remove_units(&mut world).is_none());
    assert_ne!(cp.ensure_units(&mut world), key);
    assert!(world.ai_units_states().get(key).is_none());
    assert!(old.units_state(&world).is_none());
    assert!(!cp.held_for_reflex(&world, 42));
}

#[test]
fn scanning_keeps_the_same_script_generation_and_reuses_its_sort_buffer() {
    let mut world = crate::World::new();
    let cp = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = cp.ensure_units(&mut world);
    EditState(key, |st: &mut UnitsState| st.held.insert(42)).apply_in(&mut world);
    let count = ScanState(key, |w: &crate::World, st: &mut UnitsState| {
        assert!(w.player_by_handle(cp.0).is_some());
        st.sorted.extend(st.held.iter().map(|&id| EeAiUnitsSortEntry { key: 0, id }));
        st.sorted.len()
    })
    .apply_in(&mut world);
    assert_eq!(count, 1);
    assert_eq!(key.select_in(&world).unwrap().sorted[0].id, 42);
    cp.remove_units(&mut world);
    assert!(key.select_in(&world).is_none());
}

#[test]
fn command_selection_holds_after_add_and_refreshes_ids_without_extending_the_walk() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = player.ensure_units(&mut world);
    let mut first = Box::new(crate::world::Unit::new(true));
    first.rts.unit_id = 41;
    let (a, first) = world.units_mut().insert(first, false);
    let mut second = Box::new(crate::world::Unit::new(true));
    second.rts.unit_id = 42;
    let (b, second) = world.units_mut().insert(second, false);
    world.ai_units_states_mut().get_mut(key).unwrap().ids2 = vec![-1, 41, -1];
    let mut selection = CommandSelection::new(key, true);
    let resolve = |_: &crate::World, _: &UnitsState, id: i32| match id {
        41 => Some(a),
        42 => Some(b),
        _ => None,
    };
    assert_eq!(selection.next_in(&mut world, resolve), Some(first));
    assert!(player.units_in(&world).unwrap().held.is_empty());
    world.ai_units_states_mut().get_mut(key).unwrap().ids2 = vec![-1, 41, 42, 41];
    assert_eq!(selection.next_in(&mut world, resolve), Some(second));
    assert!(player.units_in(&world).unwrap().held.contains(&41));
    assert!(!player.units_in(&world).unwrap().held.contains(&42));
    assert_eq!(selection.next_in(&mut world, resolve), None);
    assert!(player.units_in(&world).unwrap().held.contains(&42));
}

#[test]
fn opening_installed_order_map_tracks_the_current_grid_without_marking_usage() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let mut map = Some(MapHandle::fixture(1));
    let (key, _) = BindingEntry { player, input: BindingInput::InstalledOrderMap(&mut map) }.apply_in(&mut world);
    assert_eq!(map, None);
    world.set_standalone_rate(1, 1.);
    for _ in 0..2 {
        let handle = world.install_map(Box::new(crate::world::Map::new(1.)));
        let (same, n) = BindingEntry { player, input: BindingInput::InstalledOrderMap(&mut map) }.apply_in(&mut world);
        assert_eq!((same, n), (key, 0));
        assert_eq!(map, Some(handle));
        assert!(!player.units_in(&world).unwrap().used);
    }
}

#[test]
fn only_admitted_direct_commands_replace_the_active_selection() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = player.ensure_units(&mut world);
    world.ai_units_states_mut().get_mut(key).unwrap().ids2.extend([21, 22]);
    for admitted in [false, true] {
        let input = BindingInput::DirectCommand { admitted };
        assert_eq!(BindingEntry { player, input }.apply_in(&mut world), (key, 0));
        let state = player.units_in(&world).unwrap();
        assert!(state.used);
        assert_eq!(state.ids2.as_slice(), if admitted { &[][..] } else { &[21, 22][..] });
    }
}

#[test]
fn refused_binding_marks_usage_without_consuming_the_next_chat_line() {
    use crate::ai::chat::{push, Poll};
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    push(&mut world, 4, b"hold");
    let refused = BindingQuery::<Poll> { player, query: None };
    assert_eq!(refused.apply_in(&mut world), None);
    let state = player.units_in(&world).unwrap();
    assert!(state.used);
    assert_eq!(state.orders_this_step, 0);
    let admitted = BindingQuery { player, query: Some(Poll) };
    assert_eq!(admitted.apply_in(&mut world), Some(Some((4, b"hold".to_vec()))));
    assert_eq!(Poll.apply_in(&mut world), None);
}

#[test]
fn binding_inputs_mark_usage_before_a_budget_error_without_admitting_an_order() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let (key, n) = BindingEntry { player, input: BindingInput::Call }.apply_in(&mut world);
    assert_eq!(n, 0);
    let (same, n) = BindingEntry { player, input: BindingInput::Ids(&[2, 2, 1]) }.apply_in(&mut world);
    assert_eq!((same, n), (key, 3));
    let st = player.units_in(&world).unwrap();
    assert!(st.used);
    assert_eq!(st.ids, [2, 2, 1]);
    assert_eq!(st.orders_this_step, 0);
    assert!(st.ids2.is_empty());
}

#[test]
fn reflex_entry_samples_defaults_before_a_failed_charge() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = player.ensure_units(&mut world);
    let state = world.ai_units_states_mut().get_mut(key).unwrap();
    state.reflex_naval_flee = true;
    state.reflex_danger = false;
    state.reflex_militia = false;
    state.reflex_held = true;
    let mut defaults = [false; 4];
    let (same, _) = BindingEntry { player, input: BindingInput::Reflex(&mut defaults) }.apply_in(&mut world);
    assert_eq!(same, key);
    assert!(player.units_in(&world).unwrap().used);
    assert_eq!(defaults, [true, false, false, true]);
}

#[test]
fn empty_id_query_replaces_input_but_preserves_admitted_selection() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let (key, _) = BindingEntry { player, input: BindingInput::Open }.apply_in(&mut world);
    let state = world.ai_units_states_mut().get_mut(key).unwrap();
    state.ids.push(41);
    state.ids2.push(42);
    state.used = false;
    let (same, count) = BindingEntry { player, input: BindingInput::Ids(&[]) }.apply_in(&mut world);
    assert_eq!((same, count), (key, 0));
    let state = player.units_in(&world).unwrap();
    assert!(state.used && state.ids.is_empty());
    assert_eq!(state.ids2, [42]);
}

#[test]
fn entering_events_keeps_the_live_queue_until_lua_succeeds() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let (key, n) = BindingEntry { player, input: BindingInput::Open }.apply_in(&mut world);
    assert_eq!(n, 0);
    let state = world.ai_units_states_mut().get_mut(key).unwrap();
    state.event_add(123, Happened::Idle(ClassId::new(0)), 100);
    let mut events = Vec::new();
    let (same, n) = BindingEntry { player, input: BindingInput::Events(&mut events) }.apply_in(&mut world);
    assert_eq!((same, n), (key, 1));
    let state = player.units_in(&world).unwrap();
    assert!(state.used);
    assert_eq!(state.to_save().events, events);
    assert_eq!(events[0].unit, 123);
}

#[test]
fn retiring_without_an_interpreter_finishes_immediately() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = player.ensure_units(&mut world);
    let reset = RetirePlayer::Detach(Retirement::Reset).advance(&mut world, player).unwrap().break_value().unwrap();
    assert!(reset.units.is_some() && reset.computer.is_none());
    assert!(world.ai_units_states().get(key).is_none());
    world.player_by_handle_mut(player.0).unwrap().kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    world.player_by_handle_mut(player.0).unwrap().computer_mut().unwrap().fields.lists = Some(Box::default());
    let mut delete = RetirePlayer::Delete;
    let destroy = delete.advance(&mut world, player).unwrap().break_value().unwrap();
    assert!(destroy.units.is_none() && destroy.computer.is_some());
    assert!(world.player_by_handle(player.0).unwrap().computer().is_none());
    assert!(!world.player_by_handle(player.0).unwrap().is_computer());
}

#[test]
fn deleting_drains_kills_backwards_then_centers_forward_after_callbacks() {
    let mut world = crate::World::new();
    let mut p = Box::new(crate::world::Player::new_computer());
    p.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    let f = &mut p.computer_mut().unwrap().fields;
    f.lists = Some(Box::default());
    f.lists_mut().kill.extend([1, 2, u32::MAX]);
    let player = crate::ai::CpHandle(world.register_unplaced_player(p));
    world.unit_ids.register(1, Some(UnitHandle::fixture(101)));
    world.unit_ids.register(2, Some(UnitHandle::fixture(202)));
    let mut cursor = RetirePlayer::Delete;
    let mut release = |world: &mut crate::World| match cursor.advance(world, player)?.continue_value()? {
        Pause::ReleaseUnit(unit) => Some(unit),
        Pause::Close(_) => panic!("no interpreter"),
    };
    assert_eq!(release(&mut world), Some(Some(UnitHandle::fixture(202))));
    world.unit_ids.unregister(1, Some(UnitHandle::fixture(101)));
    world.unit_ids.register(1, Some(UnitHandle::fixture(111)));
    let f = &mut world.player_by_handle_mut(player.0).unwrap().computer_mut().unwrap().fields;
    let mut center = crate::cp::lists::new_center();
    center.units.extend([2, 1]);
    f.lists_mut().centers.push(center);
    assert_eq!(release(&mut world), Some(Some(UnitHandle::fixture(111))));
    assert_eq!(release(&mut world), Some(Some(UnitHandle::fixture(202))));
    world.unit_ids.unregister(1, Some(UnitHandle::fixture(111)));
    world.unit_ids.register(1, Some(UnitHandle::fixture(121)));
    assert_eq!(release(&mut world), Some(Some(UnitHandle::fixture(121))));
    assert_eq!(release(&mut world), None);
    assert!(!world.player_by_handle(player.0).unwrap().is_computer());
}

#[test]
fn deleting_keeps_computer_identity_during_finalizers() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let vm = crate::ai::next_state::LiveNext::default();
    vm.apply(|state| state.epoch = 7);
    world.player_by_handle_mut(player.0).unwrap().computer_mut().unwrap().objects.strategy = Some(vm);
    let key = player.ensure_units(&mut world);
    world.player_by_handle_mut(player.0).unwrap().kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    world.player_by_handle_mut(player.0).unwrap().computer_mut().unwrap().fields.lists = Some(Box::default());
    let mut delete = RetirePlayer::Delete;
    assert!(world.ai_units_states().get(key).is_some());
    assert!(
        matches!(delete.advance(&mut world,player).unwrap().continue_value(),Some(Pause::Close(DetachedVm(state))) if state.apply(|s| s.epoch) == 7)
    );
    let live = world.player_by_handle(player.0).unwrap();
    assert!(live.is_computer());
    assert!(!live.computer().unwrap().objects.has_strategy());
    assert!(world.ai_units_states().get(key).is_none());
    assert!(delete.advance(&mut world, player).unwrap().break_value().unwrap().computer.is_some());
    assert!(!world.player_by_handle(player.0).unwrap().is_computer());
    assert!(RetirePlayer::Delete
        .advance(&mut world, crate::ai::CpHandle(crate::ids::PlayerHandle::fixture(0xdead_beef)))
        .is_none());
}

#[test]
fn a_replacement_strategy_starts_fresh_for_the_same_seat() {
    use crate::ai::next_state::LiveNext;
    let mut world = crate::World::new();
    let me = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    LiveNext::for_player(&mut world, me).1.apply(|s| s.epoch = 7);
    let detached = Retirement::Reset.detach(me, &mut world).unwrap();
    assert!(Retirement::Reset.detach(me, &mut world).is_none());
    LiveNext::for_player(&mut world, me).1.apply(|s| {
        assert_ne!(s.epoch, 7);
        s.epoch = 2;
    });
    assert_eq!(detached.0.apply(|s| s.epoch), 7);
    detached.close();
    assert_eq!(LiveNext::for_player(&mut world, me).1.apply(|s| s.epoch), 2);
}

#[test]
fn reset_preserves_units_until_lua_closes_but_destruction_drops_them_first() {
    let mut world = crate::World::new();
    let me = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = me.ensure_units(&mut world);
    let cp = world.player_by_handle_mut(me.0).unwrap().computer_mut().unwrap();
    cp.fields.lists = Some(Box::default());
    assert!(Retirement::Reset.detach(me, &mut world).is_none());
    assert_eq!(me.units_key(&world), Some(key));
    let cp = world.player_by_handle(me.0).unwrap().computer().unwrap();
    assert!(cp.fields.lists.is_some());
    assert!(Retirement::Destroy.detach(me, &mut world).is_none());
    assert!(me.units_key(&world).is_none());
    assert!(world.ai_units_states().get(key).is_none());
    assert!(world.player_by_handle(me.0).unwrap().computer().unwrap().fields.lists.is_none());
}

#[test]
fn wall_batches_keep_order_at_exact_and_partial_boundaries() {
    let mut st = UnitsState::default();
    let mut batch = [(0, 0); 64];
    assert_eq!(st.copy_tiles(0, &mut batch), (0, false));
    st.tiles.extend((0..64).map(|i| (i, -i)));
    assert_eq!(st.copy_tiles(0, &mut batch), (64, false));
    st.tiles.push((64, -64));
    assert_eq!(st.copy_tiles(0, &mut batch), (64, true));
    assert_eq!(batch, st.tiles[..64]);
    assert_eq!(st.copy_tiles(64, &mut batch), (1, false));
    assert_eq!(batch[0], (64, -64));
}

#[test]
fn missing_and_stale_route_requests_clear_old_tiles_without_losing_other_state() {
    let mut world = crate::World::new();
    let me = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = me.ensure_units(&mut world);
    let state = world.ai_units_states_mut().get_mut(key).unwrap();
    state.tiles.push((5, 6));
    state.routes.insert(10, PathRequestId::from_parts(0, 1));
    state.routes.insert(11, PathRequestId::from_parts(1, 1));
    state.held.insert(57);
    assert_eq!(me.units_in(&world).unwrap().route_length(&world, 12), -2);
    assert_eq!(me.units_in(&world).unwrap().route_length(&world, 10), -1);
    TakeRoute(key, 10).apply_in(&mut world);
    assert!(me.units_in(&world).unwrap().tiles.is_empty());
    assert_eq!(me.units_in(&world).unwrap().route_length(&world, 10), -2);
    key.clear_routes(&mut world);
    assert!(me.units_in(&world).unwrap().routes.is_empty());
    assert!(me.units_in(&world).unwrap().held.contains(&57));
}

#[test]
fn citizen_response_respects_held_militia_and_danger_switches() {
    let mut world = crate::World::new();
    let cp = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    assert_eq!(cp.danger_response(&world, Some(42)), Some(true));
    let key = cp.ensure_units(&mut world);
    let s = world.ai_units_states_mut().get_mut(key).unwrap();
    s.held.insert(42);
    s.reflex_militia = false;
    assert_eq!(cp.danger_response(&world, Some(42)), None);
    assert_eq!(cp.danger_response(&world, None), Some(false));
    world.ai_units_states_mut().get_mut(key).unwrap().reflex_held = true;
    assert_eq!(cp.danger_response(&world, Some(42)), Some(false));
    world.ai_units_states_mut().get_mut(key).unwrap().reflex_danger = false;
    assert_eq!(cp.danger_response(&world, Some(43)), None);
}

#[test]
fn holding_detaches_once_and_release_preserves_the_current_ai_state() {
    let mut world = crate::World::new();
    let cp = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = cp.ensure_units(&mut world);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 42;
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (id, _) = world.units_mut().insert(unit, false);
    let update = UpdateHeld {
        key,
        count: 3,
        take: true,
        select: |_: &crate::World, _: &UnitsState, index: usize| (index != 1).then_some(id),
    };
    assert_eq!(update.apply_in(&mut world), 2);
    assert!(cp.units_in(&world).unwrap().held.contains(&42));
    let unit = world.units_mut().get_mut(id).unwrap();
    assert!(unit.complex.is_detached_from_ai);
    assert_eq!(unit.complex.ai_state, 290008);
    unit.complex.ai_state = 17;
    key.set_held(&mut world, id, true);
    key.set_held(&mut world, id, false);
    assert!(!cp.units_in(&world).unwrap().held.contains(&42));
    let unit = world.units().get(id).unwrap();
    assert!(!unit.complex.is_detached_from_ai);
    assert_eq!(unit.complex.ai_state, 17);
    world.units_mut().remove(id);
    key.set_held(&mut world, id, true);
    assert!(cp.units_in(&world).unwrap().held.is_empty());
}

#[test]
fn micro_walk_checks_active_players_again_after_each_script() {
    use crate::ai::CpHandle;
    use crate::ids::PlayerId;
    let mut world = crate::World::new();
    let mut handles = Vec::new();
    for i in 1..=4 {
        let mut player = Box::new(crate::world::Player::new_computer());
        let cp = player.computer_mut().unwrap();
        cp.fields.active = i != 2;
        cp.objects.strategy = Some(Default::default());
        let handle = CpHandle(world.name_player(&mut player));
        world.set_player(PlayerId::new(i).unwrap(), player);
        handles.push((handle, handle.ensure_units(&mut world)));
    }
    let mut slots = 1..5;
    assert_eq!(next_seat(&world, &mut slots), Some(handles[0]));
    world.player_mut(PlayerId::new(2).unwrap()).unwrap().computer_mut().unwrap().fields.active = true;
    assert_eq!(next_seat(&world, &mut slots), Some(handles[1]));
    world.ai_units_states_mut().remove(handles[2].1);
    assert_eq!(next_seat(&world, &mut slots), Some(handles[3]));
    assert!(next_seat(&world, &mut slots).is_none());
}

#[test]
fn memory_refresh_distinguishes_expired_hidden_and_fresh_contacts() {
    let world = crate::World::new();
    let mut state = UnitsState { memory_ms: 100, ..Default::default() };
    for (id, x, seen, building) in
        [(1, 1, 0, 1), (2, 2, 0, 1), (3, 1, 100, 0), (4, 1, 99, 0), (5, 2, 200, 0), (6, 2, 199, 0)]
    {
        state.memory.insert(id, Remembered { x, seen, building, ..Default::default() });
    }
    state.forget(&world, 200, |x, _| x == 2);
    assert_eq!(state.memory.keys().copied().collect::<Vec<_>>(), [1, 3, 5]);
}

#[test]
fn sorted_ids_keep_ties_and_limits_across_lua_batches() {
    let mut state = UnitsState {
        sorted: (1..=140).rev().map(|id| EeAiUnitsSortEntry { key: i64::from(id % 2), id }).collect(),
        ..Default::default()
    };
    let expected: Vec<i32> = (2..=140).step_by(2).chain((1..=140).step_by(2)).collect();
    for (limit, count) in [(-1, 140), (0, 0), (63, 63), (64, 64), (65, 65), (131, 131), (200, 140)] {
        assert_eq!(state.sort_results(limit), count);
        let mut ids = vec![0; count];
        for (k, chunk) in ids.chunks_mut(64).enumerate() {
            state.copy_result_ids(k * 64, chunk);
        }
        assert_eq!(ids, expected[..count]);
    }
}

#[test]
fn micro_deadline_targets_the_state_after_restore_and_skips_an_absent_entry() {
    let mut world = crate::World::new();
    let player = crate::ai::CpHandle(world.register_unplaced_player(Box::new(crate::world::Player::new_computer())));
    let key = player.ensure_units(&mut world);
    let deadline = MicroDeadline { player, time: 1200, due: true };
    player.remove_units(&mut world);
    assert_ne!(key, player.ensure_units(&mut world));
    assert_eq!(deadline.apply(&mut world), Some(player));
    assert_eq!(player.units_in(&world).unwrap().micro_next, 1200);
    let disabled = MicroDeadline { player, time: MICRO_NONE, due: false };
    assert_eq!(disabled.apply(&mut world), None);
    assert_eq!(player.units_in(&world).unwrap().micro_next, MICRO_NONE);
}

#[test]
fn micro_clock_waits_for_first_deadline_and_keeps_the_original_phase() {
    assert_eq!(micro_step(-1, 17), Some((267, false)));
    assert_eq!(micro_step(267, 266), None);
    assert_eq!(micro_step(267, 267), Some((517, true)));
    assert_eq!(micro_step(517, 1031), Some((1267, true)));
    assert_eq!(micro_step(MICRO_NONE, 1031), None);
}

#[test]
fn micro_clock_resumes_on_the_saved_deadline() {
    let state = UnitsState { micro_next: 911, ..UnitsState::default() };
    let mut resumed = UnitsState::default();
    assert!(resumed.load(&state.save()));
    assert_eq!(micro_step(resumed.micro_next, 910), None);
    assert_eq!(micro_step(resumed.micro_next, 911), Some((1161, true)));
}

#[test]
fn swaps_transfer_held_ids_in_order_and_expire_even_without_notifications() {
    let mut s = UnitsState::default();
    s.held.insert(7);
    s.on_swaps(vec![(7, 8, true, ClassId::new(12)), (8, 9, true, ClassId::new(13))], 1);
    assert!(s.held.contains(&9));
    assert_eq!(s.forward_id(7), 9);
    assert_eq!(s.to_save().events.iter().map(|e| (e.unit, e.other)).collect::<Vec<_>>(), [(7, 8), (8, 9)]);
    s.on_swaps(vec![(9, 10, false, ClassId::new(14))], 2);
    assert!(s.held.is_empty());
    s.on_swaps(Vec::new(), FORWARD_MS + 2);
    assert_eq!(s.forward_id(7), 7);
    assert_eq!(s.forward_id(9), 10);
}

#[test]
fn forward_follows_eight_steps() {
    let mut s = UnitsState::default();
    for k in 1..20 {
        s.forward.insert(k, (k + 1, 0));
    }
    assert_eq!(s.forward_id(1), 9);
    assert_eq!(s.forward_id(100), 100);
}

#[test]
fn events_stop_at_the_cap_and_count_the_dropped() {
    let mut s = UnitsState::default();
    for k in 0..(MAX_EVENTS + 3) {
        s.event_add(k as i32, Happened::Created(ClassId::new(5)), 7);
    }
    assert_eq!(s.events.len(), MAX_EVENTS);
    assert_eq!(s.dropped, 3);
}

const FIRST_HIT: Hit =
    Hit { unit: 5, attacker_player: 2, amount: 10, lost: 10, attacker: Some(77), citizen: true, tile: Some([9, 9]) };

#[test]
fn a_second_hit_adds_to_the_pending_attacked_event() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    s.on_damage(FIRST_HIT, 1000);
    s.on_damage(Hit { attacker_player: 3, amount: 4, lost: 4, attacker: None, ..FIRST_HIT }, 1500);
    assert_eq!(s.events.len(), 1);
    let e = UnitsEvent::from(s.events[0]);
    assert_eq!((e.kind, e.unit, e.other, e.unit_type, e.amount, e.time), (UnitEventKind::Attacked, 5, 77, 3, 14, 1500));
    assert_eq!(s.hurt, vec![(9 + 9 * 65536, 1000)]);
    assert_eq!(s.trades.get(&(0, 2 * 10 + 2)), Some(&Trade { lost: 14, dealt: 0 }));
}

#[test]
fn an_off_map_hit_still_starts_a_report_but_only_mapped_damage_affects_the_grid() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    s.on_damage(Hit { tile: None, ..FIRST_HIT }, 59_999);
    s.trade(None, Trade { lost: 0, dealt: 4 }, 59_999);
    assert!(s.trades.is_empty());
    s.on_damage(Hit { tile: Some([5, 3]), attacker: Some(13), ..FIRST_HIT }, 60_000);
    s.trade(Some([4, 0]), Trade { lost: 0, dealt: 7 }, 60_009);
    assert_eq!(s.events.len(), 1);
    assert_eq!(s.events[0].what, Happened::Attacked { attacker: Some(13), player: 2, damage: 20 });
    assert!(s.hurt.is_empty());
    assert_eq!(s.trades, BTreeMap::from([((1, 1), Trade { lost: 10, dealt: 7 })]));
}

#[test]
fn a_full_event_queue_drops_reports_but_still_counts_damage() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    for _ in 0..MAX_EVENTS {
        s.event_add(1, Happened::Created(ClassId::new(3)), 0);
    }
    s.on_damage(FIRST_HIT, 0);
    s.on_damage(FIRST_HIT, 1);
    assert_eq!(s.dropped, 2);
    assert_eq!(s.events.len(), MAX_EVENTS);
    assert_eq!(s.trades[&(0, 22)], Trade { lost: 20, dealt: 0 });
    assert_eq!(s.hurt.len(), 2);
}

#[test]
fn signed_trade_words_survive_a_save_and_wrap_on_the_lost_layer() {
    let mut s = UnitsState::default();
    s.trades.insert((0, 1), Trade { lost: i32::MIN, dealt: 1 });
    let bytes = s.save();
    let mut t = UnitsState::default();
    assert!(t.load(&bytes));
    assert_eq!(t.trades, s.trades);
    assert_eq!(t.save(), bytes);
    t.danger_begin(12, 4);
    t.danger_spots_and_lost(0);
    assert_eq!(t.lost, [15_000, 30_000, 15_000]);
}

#[test]
fn trades_drop_the_oldest_minute_at_the_cap() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    for k in 0..(MAX_TRADES as i32 + 1) {
        s.trade(Some([0, 0]), Trade { lost: 1, dealt: 0 }, k * 60000);
    }
    assert_eq!(s.trades.len(), MAX_TRADES);
    assert!(!s.trades.contains_key(&(0, 0)));
}

#[test]
fn danger_scan_only_marks_a_populated_layer_used() {
    let mut s = UnitsState::default();
    let bounds = [0, 0, 39, 39].into();
    assert_eq!(s.scan_danger(Layer::Threat, bounds), None);
    assert!(!s.used);
    s.danger_begin(40, 40);
    assert_eq!(s.scan_danger(Layer::Threat, bounds), Some((0, 0, 100)));
    assert!(s.used);
}

#[test]
fn friendly_influence_saturates_before_the_enemies_are_applied_once_in_order() {
    let mut s = UnitsState { memory_ms: 100, ..UnitsState::default() };
    let tile = [2, 2];
    for (id, hp, seen, building) in [(5, 10, 1, 1), (2, 4, 150, 0), (3, 20, 100, 0), (4, 0, 0, 0)] {
        s.memory.insert(id, Remembered { x: 2, y: 2, hp, seen, building, ..Default::default() });
    }
    let saved = s.save();
    s.danger_begin(12, 4);
    let mut upgrades = Vec::new();
    s.danger_units(200, [(tile, 950_000_000), (tile, 900_000_000)], |r| {
        upgrades.push(r.hp);
        (r.hp > 0).then_some(EnemyAttack { attack: 20, range: 0 })
    });
    s.danger_spots_and_lost(200);
    assert_eq!(upgrades, [4, 20, 0, 10]);
    // Half the soldier, none of the expired one, all of the building.
    assert_eq!(s.threat, [30, 30, 0]);
    assert_eq!(s.influence[0], 1_000_000_000 - 240);
    assert_eq!(s.save(), saved);
    s.danger_begin(12, 4);
    s.danger_units(220, [], |_| None);
    assert_eq!((s.threat, s.influence), (vec![0; 3], vec![0; 3]));
}

#[test]
fn weak_fading_threat_can_still_have_influence() {
    let mut s = UnitsState { memory_ms: 100, ..UnitsState::default() };
    s.memory.insert(1, Remembered { x: 2, y: 2, hp: 60, seen: 150, ..Default::default() });
    s.danger_begin(4, 4);
    s.danger_units(200, [], |_| Some(EnemyAttack { attack: 1, range: 0 }));
    assert_eq!(s.threat, [0]);
    assert_eq!(s.influence, [-30]);
}

#[test]
fn danger_adds_saturate_and_cover_a_disc() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    s.danger_add([20, 20], 4, 20000);
    s.danger_add([20, 20], 4, 20000);
    assert_eq!(s.layer_at(Layer::Threat, [20, 20]), 30000);
    assert_eq!(s.layer_at(Layer::Threat, [0, 0]), 0);
    let (max, _, cells) = s.danger_box(Layer::Threat, [0, 0, 39, 39].into());
    assert_eq!((max, cells), (30000, 100));
}

#[test]
fn a_lua_box_divides_negative_corners_before_clipping() {
    let mut s = UnitsState::default();
    s.danger_begin(12, 8);
    s.threat.copy_from_slice(&[1, 2, 4, 8, 16, 32]);
    assert_eq!(s.layer_at(Layer::Threat, [-1, 2]), 0);
    assert_eq!(s.scan_danger(Layer::Threat, [11, -1, 3, 6].into()), Some((32, 63, 6)));
    assert_eq!(s.scan_danger(Layer::Threat, [-5, -8, -1, -1].into()), Some((1, 1, 1)));
    assert_eq!(s.scan_danger(Layer::Threat, [0, -4, 4, -9].into()), Some((0, 0, 0)));
    assert_eq!(s.scan_danger(Layer::Threat, [6, 6, 6, 6].into()), Some((16, 16, 1)));
}

#[test]
fn far_marks_keep_their_saved_words_and_expire_without_touching_the_map() {
    let mut s = UnitsState::default();
    s.danger_begin(12, 8);
    for x in [i32::MIN, i32::MAX] {
        s.mark(DangerMark { tile: [x, 2], radius: 5, value: 4, until: 20 });
    }
    assert_eq!(s.threat, [0; 6]);
    let saved = s.save();
    let mut t = UnitsState::default();
    assert!(t.load(&saved));
    assert_eq!(t.marks, s.marks);
    assert_eq!(t.save(), saved);
    t.danger_begin(12, 8);
    t.danger_spots_and_lost(19);
    assert_eq!(t.marks.len(), 2);
    t.danger_spots_and_lost(20);
    assert!(t.marks.is_empty());
    assert_eq!(t.threat, [0; 6]);
}

#[test]
fn route_costs_charge_the_target_but_never_ask_whether_it_is_open() {
    let mut s = UnitsState::default();
    s.danger_begin(8, 4);
    s.threat = vec![77, 5];
    s.lost = vec![44, 3];
    let costs = RouteCosts { threat: 2, lost: 7 };
    let start = [1, 3];
    let end = [7, 1];
    assert_eq!(s.cell_route(start, end, costs, |_, _| panic!()), (Some(41), 2));
    assert_eq!(s.cell_route(start, end, RouteCosts::default(), |_, _| panic!()), (Some(10), 2));
    assert_eq!(s.cell_route(start, start, costs, |_, _| panic!()), (Some(0), 1));
}

#[test]
fn a_failed_route_returns_its_work_and_preserves_the_last_path() {
    let mut s = UnitsState::default();
    s.danger_begin(12, 4);
    s.ids.push(77);
    assert_eq!(s.cell_route([0, 0], [10, 0], RouteCosts::default(), |_, _| false), (None, 1));
    assert_eq!(s.cell_route([0, 0], [12, 0], RouteCosts::default(), |_, _| panic!()), (None, 0));
    assert_eq!(s.ids, [77]);
}

#[test]
fn the_route_goes_round_a_closed_wall() {
    let mut s = UnitsState::default();
    s.danger_begin(40, 40);
    // a wall of closed cells at cx = 5 for cy 0..8
    let (cost, expanded) = s.cell_route([2, 20], [38, 20], RouteCosts::default(), |cx, cy| !(cx == 5 && cy < 9));
    assert_eq!(cost, Some(122));
    assert!(expanded > 0);
    assert_eq!(*s.ids.first().unwrap(), 5 * 10);
    assert_eq!(*s.ids.last().unwrap(), 5 * 10 + 9);
    assert!(s.ids.contains(&(9 * 10 + 5)));
    let (width, cells, n) = s.route_corners();
    assert_eq!(width, 10);
    assert!(n > 0);
    assert_eq!(s.ids2, cells[..n]);
}

#[test]
fn route_snapshot_stays_bounded_after_multiple_corner_reductions() {
    let mut s = UnitsState::default();
    s.danger_begin(160, 160);
    // Alternate east and south. All 32 interior cells change direction.
    s.ids = (0..34).map(|i| i / 2 * 41 + i % 2).collect();
    let (width, cells, n) = s.route_corners();
    assert_eq!(width, 40);
    assert_eq!(n, 8);
    assert_eq!(s.ids2, cells[..n]);
    s.ids2.clear();
    assert_eq!(cells[..n], [1, 83, 165, 247, 329, 411, 493, 575]);
    s.ids = vec![1, 2, 3];
    assert_eq!(s.route_corners().2, 0);
}

/// An ally's request or flare can wait for the script when the game is saved: the save must load again.
#[test]
fn every_kind_of_pending_event_loads_again() {
    for kind in (0..32).filter_map(UnitEventKind::from_id) {
        for (other, unit_type, amount) in [(4, 2, 10), (i32::MIN, i32::MAX, -1), (0, -2, 0), (256, 65536, 0)] {
            let mut raw = UnitsState::default().to_save();
            raw.events.push(UnitsEvent { kind, unit: 3, other, unit_type, amount, time: 500 });
            let bytes = units_save::encode(&raw);
            let mut loaded = UnitsState::default();
            assert!(loaded.load(&bytes), "event {kind:?}");
            assert_eq!(loaded.save(), bytes, "event {kind:?}");
        }
    }
}

#[test]
fn save_and_load_round_trip() {
    let mut s = UnitsState::default();
    s.held.insert(3);
    s.held.insert(9);
    s.event_add(3, Happened::Attacked { attacker: Some(4), player: 2, damage: 10 }, 500);
    s.event_add(9, Happened::Died { killer: None, unit_type: Some(ClassId::new(7)), tile: Some([23, 7]) }, 600);
    s.forward.insert(1, (2, 300));
    s.memory
        .insert(40, Remembered { player: 2, unit_type: ClassId::new(12), x: 5, y: 6, hp: 80, seen: 700, building: 1 });
    s.hurt.push((7, 800));
    s.marks.push(DangerMark { tile: [1, 2], radius: 3, value: 4, until: 5000 });
    s.trades.insert((1, 2), Trade { lost: 30, dealt: 4 });
    s.reflex_militia = false;
    let bytes = s.save();
    let mut t = UnitsState::default();
    assert!(t.load(&bytes));
    assert_eq!(t.save(), bytes);
    assert_eq!(t.attacked_at.get(&3), Some(&0));
    assert!(!t.reflex_militia);
    assert!(!UnitsState::default().load(b"nope"));
}

use super::*;
use crate::ids::ClassId;
use crate::unit_ids::EEUnitCategory;
use crate::units::player_kind::EeUnitsPlayerKindTag;
use crate::world::{Player, Unit};
use ee_data::known;

fn seat_id(number: u32) -> crate::ids::PlayerId {
    crate::ids::PlayerId::from_index(number as usize).unwrap()
}

fn input() -> VictoryInput {
    VictoryInput {
        enabled: true,
        cinematic: false,
        scenario: false,
        num_players: 3,
        local: None,
        wonders: 0,
        time_ms: 42_000,
    }
}

fn game() -> World {
    let mut world = World::new();
    let mut data = ee_data::tables::SimulationData::default();
    data.rules.game_options.defeat_without_recovery = false;
    let index = ee_data::world_constants::EEWorldConstant::kWorldWonderVictoryTime as usize;
    data.world_entries.resize(index + 1, Default::default());
    data.world_entries[index].long_value = 30;
    world.install_data(data.into());
    for slot in 1..=2 {
        let mut p = Box::new(Player::new());
        p.rts.player_id = crate::ids::PlayerId::from_index(slot as usize).unwrap();
        p.kind.kind = if slot == 1 { EeUnitsPlayerKindTag::Human } else { EeUnitsPlayerKindTag::Computer };
        p.saved.end_of_game_count = 3;
        world.set_player(PlayerId::from_index(slot as usize).unwrap(), p);
        teams_ffi::set_team_in(&mut world, slot as usize - 1, &[seat_id(slot)]);
    }
    world
}

fn id(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

fn seat(world: &mut World, slot: u8) -> &mut Player {
    world.player_mut(PlayerId::new(slot).unwrap()).unwrap()
}

fn finish(check: &mut VictoryCheck, world: &mut World) -> (i64, Vec<u8>) {
    let mut order = Vec::new();
    loop {
        match check.advance(world) {
            VictoryEvent::Complete(result) => return (result, order),
            VictoryEvent::BeginEnd | VictoryEvent::LocalResult | VictoryEvent::PauseServer => {}
            VictoryEvent::Departed { id, .. } => order.push(id.raw()),
            VictoryEvent::Announcement { id, .. } => assert_eq!(order.last(), Some(&id.raw())),
        }
    }
}

#[test]
fn resignation_publishes_departure_before_result_and_ignores_an_observer() {
    use crate::netmsg::bodies::AcceptedResignation;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld};
    let mut world = game();
    let mut header = FakeWorld::default();
    header.rts.num_players = 3;
    header.fields.current_player = 1;
    header.options.is_scenario_game = true;
    let player = seat(&mut world, 2);
    player.rts.slot = 7;
    let sender = player.handle();
    header.rts.players[2] = Some(sender);
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let pending = AcceptedResignation { slot: 7 }.begin(&mut world).unwrap();
    assert_eq!(pending.departed, Some((id(2), sender)));
    assert_eq!(teams_ffi::all_in(&world), &[vec![seat_id(1)]]);
    let p = seat(&mut world, 2);
    assert!(p.rts.observer_mode && !p.rts.sees_all);
    assert_eq!(p.saved.game_result, 0);
    pending.finish_offline(&mut world);
    assert_eq!(seat(&mut world, 2).saved.game_result, 2);
    assert!(AcceptedResignation { slot: 7 }.begin(&mut world).is_none());
}

#[test]
fn standalone_resignation_keeps_the_network_slot_and_respects_the_defeat_guard() {
    use crate::netmsg::bodies::AcceptedResignation;
    let mut world = game();
    seat(&mut world, 1).rts.slot = 8;
    let settings = VictoryInput { local: PlayerId::new(1), ..input() };
    world.defeat_guard.configure(true);
    AcceptedResignation { slot: 8 }.apply_offline(&mut world, settings);
    assert_eq!(seat(&mut world, 1).saved.game_result, 0);
    assert_eq!(teams_ffi::count_in(&world), 2);
    world.defeat_guard.configure(false);
    AcceptedResignation { slot: 8 }.apply_offline(&mut world, settings);
    let p = seat(&mut world, 1);
    assert!(p.rts.observer_mode && p.rts.sees_all);
    assert_eq!((p.saved.game_result, p.rts.slot, p.statistics.end_time), (2, 8, 42_000));
    assert_eq!(teams_ffi::all_in(&world), &[vec![seat_id(2)]]);
}

#[test]
fn defeat_precedes_chat_then_result_then_last_team_victory() {
    let mut a = game();
    let mut b = game();
    seat(&mut a, 2).saved.end_of_game_count = 0;
    let mut check = VictoryCheck::new(VictoryInput { scenario: true, ..input() });
    assert!(matches!(check.advance(&mut a), VictoryEvent::Departed { id: n, .. } if n == id(2)));
    assert_eq!(teams_ffi::all_in(&a), &[vec![seat_id(1)]]);
    let p = seat(&mut a, 2);
    assert!(p.rts.observer_mode && !p.rts.sees_all);
    assert_eq!(p.statistics.end_time, 42_000);
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut b), (0, vec![]));
    assert_eq!(teams_ffi::count_in(&b), 2);
    assert!(!seat(&mut b, 2).rts.observer_mode);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Announcement { id: n, .. } if n == id(2)));
    assert_eq!(seat(&mut a, 2).saved.game_result, 0);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Departed { id: n, .. } if n == id(1)));
    assert_eq!(seat(&mut a, 2).saved.game_result, 2);
    assert!(seat(&mut a, 1).rts.sees_all);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Announcement { id: n, .. } if n == id(1)));
    assert!(matches!(check.advance(&mut a), VictoryEvent::Complete(2)));
    assert_eq!(seat(&mut a, 1).saved.game_result, 1);
}

#[test]
fn alone_and_victory_disabled_follow_different_paths() {
    let mut world = game();
    seat(&mut world, 1).saved.end_of_game_count = 0;
    for settings in [VictoryInput { cinematic: true, ..input() }, VictoryInput { enabled: false, ..input() }] {
        assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (0, vec![]));
    }
    seat(&mut world, 1).kind.kind = EeUnitsPlayerKindTag::Computer;
    seat(&mut world, 1).saved.end_of_game_count = 1;
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut world), (1, vec![1, 2]));
    assert_eq!(seat(&mut world, 2).saved.game_result, 1);
}

#[test]
fn computer_match_uses_team_victory_and_allows_local_defeat() {
    let mut world = game();
    seat(&mut world, 1).kind.kind = EeUnitsPlayerKindTag::Computer;
    world.defeat_guard.computer_match = true;
    let settings = VictoryInput { local: PlayerId::new(1), ..input() };
    assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (0, vec![]));
    seat(&mut world, 1).saved.end_of_game_count = 0;
    assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (2, vec![1, 2]));
    assert_eq!(seat(&mut world, 1).saved.game_result, 2);
    assert_eq!(seat(&mut world, 2).saved.game_result, 1);
    world.defeat_guard.begin_report(&Default::default());
    assert!(!world.defeat_guard.computer_match);
}

#[test]
fn local_defeat_guard_preserves_the_seat_and_the_result() {
    let mut world = game();
    world.defeat_guard.configure(true);
    seat(&mut world, 1).saved.end_of_game_count = 0;
    let settings = VictoryInput { local: PlayerId::new(1), ..input() };
    assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (0, vec![]));
    assert_eq!(world.defeat_guard.hits(), 2);
    assert_eq!(seat(&mut world, 1).saved.game_result, 0);
    assert_eq!(teams_ffi::count_in(&world), 2);
}

#[test]
fn a_wonder_win_precedes_individual_defeats() {
    let mut world = game();
    let mut wonder = Box::new(Unit::new(true));
    wonder.complex.cloaked = 12_000;
    let (_, handle) = world.units_mut().insert(wonder, false);
    let winner = seat(&mut world, 2);
    winner.lists.get_or_insert_with(Default::default).wonders.push(handle);
    winner.saved.end_of_game_count = 0;
    assert!(wonder_countdowns(&world, 1, 41_999).eq([WonderCountdown {
        team_index: 1,
        player: seat_id(2),
        seconds: 1
    }]));
    assert!(wonder_countdowns(&world, 1, 42_000).eq([WonderCountdown {
        team_index: 1,
        player: seat_id(2),
        seconds: 0
    }]));
    assert!(wonder_countdowns(&world, 0, 42_000).next().is_none());
    let mut check = VictoryCheck::new(VictoryInput { wonders: 1, ..input() });
    assert_eq!(finish(&mut check, &mut world), (2, vec![2, 1]));
    assert_eq!(seat(&mut world, 2).saved.game_result, 1);
    assert_eq!(seat(&mut world, 1).saved.game_result, 2);
}

#[test]
fn recovery_requires_a_vital_non_fishing_unit_or_a_finished_training_site() {
    let mut world = game();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(0x23);
    class.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
    class.fields.is_vital = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.hit_points = 1;
    unit.unit.unit_class = Some(class_id);
    unit.complex.is_built = false;
    let (id, handle) = world.units_mut().insert(unit, true);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    seat(&mut world, 1).objects.first_unit = Some(handle);
    let recover = |w: &World| can_recover(w, player(w, PlayerId::new(1).unwrap()).unwrap());
    assert!(!recover(&world));
    world.units_mut().get_mut(id).unwrap().complex.is_built = true;
    assert!(recover(&world));
    world.unit_classes_mut().get_mut(class_id).unwrap().fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
    assert!(!recover(&world));
    world.unit_classes_mut().get_mut(class_id).unwrap().fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    assert!(recover(&world));
    world.units_mut().get_mut(id).unwrap().unit.hit_points = 0;
    assert!(!recover(&world));
    let mut data = world.data.as_ref().clone();
    data.rules.game_options.defeat_without_recovery = true;
    world.install_data(data.into());
    assert_eq!(finish(&mut VictoryCheck::new(VictoryInput { scenario: true, ..input() }), &mut world), (0, vec![]));
    // Removing the last member retains one empty team. The original
    // sole-team check ends the match even when no player can win.
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut world), (2, vec![1, 2]));
    assert_eq!(teams_ffi::all_in(&world), &[Vec::new()]);
    for slot in [1, 2] {
        assert_eq!(seat(&mut world, slot).saved.game_result, LOST as u32);
    }
}

#[test]
fn recovery_uses_the_citizen_price_without_spending_the_players_resources() {
    let mut world = game();
    let tech = world.tech_mut();
    let global = tech.global_tree();
    tech.grow_epochs(global, 1);
    let tree = tech.create_player_tree();
    tech.grow_epochs(tree, 1);
    let epoch = tech.tree_fields(tree).epochs()[0];
    let node = tech.new_node(false);
    let data = tech.new_data();
    tech.fields_mut(node).tree = Some(tree);
    tech.fields_mut(node).data = Some(data);
    let row = tech.data_mut(data).unwrap();
    row.fields.id = known::tech::CITIZEN;
    row.fields.costs = [0, 0, 0, 15, 0, 0, 0];
    tech.index_database_node(epoch, 0, node);
    let p = seat(&mut world, 1);
    p.objects.technologies = Some(tree);
    p.saved.resource_caps[3] = 14;
    assert!(!can_train(&world, player(&world, id(1)).unwrap()));
    seat(&mut world, 1).saved.resource_caps[3] = 15;
    assert!(can_train(&world, player(&world, id(1)).unwrap()));
    assert_eq!(seat(&mut world, 1).saved.resource_caps[3], 15);
}

#[test]
fn a_paid_citizen_in_training_keeps_a_player_without_food_in_the_game() {
    let mut world = game();
    let tech = world.tech_mut();
    let global = tech.global_tree();
    tech.grow_epochs(global, 1);
    let tree = tech.create_player_tree();
    tech.grow_epochs(tree, 1);
    let epoch = tech.tree_fields(tree).epochs()[0];
    let node = tech.new_node(false);
    let data = tech.new_data();
    tech.fields_mut(node).tree = Some(tree);
    tech.fields_mut(node).data = Some(data);
    let row = tech.data_mut(data).unwrap();
    row.fields.id = known::tech::CITIZEN;
    row.fields.costs = [0, 0, 0, 15, 0, 0, 0];
    tech.index_database_node(epoch, 0, node);
    let p = seat(&mut world, 1);
    p.objects.technologies = Some(tree);
    p.saved.resource_caps[3] = 14;
    let class_id = ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = known::unit::B_CAPITOL;
    class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    class.fields.is_vital = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.hit_points = 1;
    unit.unit.unit_class = Some(class_id);
    unit.complex.is_built = true;
    let (capitol, handle) = world.units_mut().insert(unit, true);
    world.units_mut().get_mut(capitol).unwrap().unit.complex_unit = Some(capitol);
    seat(&mut world, 1).objects.first_unit = Some(handle);
    let mut recovers = |current, queue: &[crate::ids::TechnologyId], is_built| {
        let complex = &mut world.units_mut().get_mut(capitol).unwrap().complex;
        complex.current_research = current;
        complex.build_queue = queue.iter().map(|&t| crate::units::cu_records::production_entry(t, 0)).collect();
        complex.is_built = is_built;
        can_recover(&world, player(&world, id(1)).unwrap())
    };
    let citizen = known::tech::CITIZEN;
    let other = crate::ids::TechnologyId::new(citizen.raw() + 1);
    assert!(!recovers(None, &[], true), "nothing paid for and no food for a citizen");
    assert!(recovers(Some(citizen), &[], true), "a citizen in production");
    assert!(!recovers(Some(other), &[other], true), "only another unit");
    assert!(recovers(Some(other), &[other, citizen], true), "a queued citizen");
    assert!(!recovers(Some(citizen), &[citizen], false), "an unfinished capitol trains nobody");
    assert!(recovers(Some(citizen), &[], true));
    let mut data = world.data.as_ref().clone();
    data.rules.game_options.defeat_without_recovery = true;
    world.install_data(data.into());
    finish(&mut VictoryCheck::new(input()), &mut world);
    assert_ne!(seat(&mut world, 1).saved.game_result, LOST as u32);
}

#[test]
fn the_winning_wonder_is_the_counts_by_time_then_player() {
    let mut world = game();
    teams_ffi::clear_in(&mut world);
    teams_ffi::set_team_in(&mut world, 1, &[seat_id(2), seat_id(1)]);
    for (slot, built) in [(2, 1_000), (1, 1_000), (1, 5_000)] {
        let mut wonder = Box::new(Unit::new(true));
        wonder.complex.cloaked = built;
        let (_, handle) = world.units_mut().insert(wonder, false);
        seat(&mut world, slot).lists.get_or_insert_with(Default::default).wonders.push(handle);
    }
    // The players appear in reverse slot order. An earlier team is empty.
    for (count, slot, seconds) in [(1, 1, 21), (2, 2, 21), (3, 1, 25)] {
        let entry = WonderCountdown { team_index: 1, player: seat_id(slot), seconds };
        assert!(wonder_countdowns(&world, count, 10_000).eq([entry]));
    }
    assert!(wonder_countdowns(&world, 4, 10_000).next().is_none());
}

#[test]
fn the_countdown_is_unsigned_and_stops_at_zero() {
    let wonder = |built_ms| teams_ffi::Wonder { built_ms, player: seat_id(1) };
    assert_eq!(wonder(10_000).seconds_left(600, 70_000), 540);
    assert_eq!(wonder(10_000).seconds_left(600, 700_000), 0);
    assert_eq!(wonder(1_000).seconds_left(0, 1_000), 0);
    let before_wrap = wonder(u32::MAX - 499);
    assert_eq!(before_wrap.seconds_left(2, 499), 2);
    assert_eq!(before_wrap.seconds_left(2, 500), 1);
    assert_eq!(before_wrap.seconds_left(2, 1_500), 0);
}

#[test]
fn a_new_scenario_result_starts_one_final_sweep_before_team_clear_and_pause() {
    let mut world = game();
    let manager = world.scenario_mut().new_manager();
    let before = BeforeScenario::read(&world, manager, false);
    world.scenario_mut().manager_mut(manager).unwrap().fields.game_result = 1;
    // An observer retains its individual result, even on a team victory.
    seat(&mut world, 2).saved.game_result = 2;
    seat(&mut world, 2).rts.observer_mode = true;
    let mut check = before.after(manager, input());
    assert!(matches!(check.advance(&mut world), VictoryEvent::BeginEnd));
    assert!(matches!(check.advance(&mut world), VictoryEvent::Departed { id: n, .. } if n == id(1)));
    assert!(matches!(check.advance(&mut world), VictoryEvent::Announcement { id: n, .. } if n == id(1)));
    assert!(matches!(check.advance(&mut world), VictoryEvent::LocalResult));
    assert_eq!(seat(&mut world, 1).saved.game_result, 1);
    assert_eq!(seat(&mut world, 2).saved.game_result, 2);
    assert_eq!(teams_ffi::all_in(&world), &[vec![seat_id(2)]]);
    assert!(matches!(check.advance(&mut world), VictoryEvent::PauseServer));
    assert_eq!(teams_ffi::count_in(&world), 0);
    assert!(!world.saved_physics().game_over);
    assert!(matches!(check.advance(&mut world), VictoryEvent::Complete(1)));
    assert!(world.saved_physics().game_over);
    let mut repeated = BeforeScenario::read(&world, manager, false).after(manager, input());
    assert!(matches!(repeated.advance(&mut world), VictoryEvent::Complete(1)));
}

#[test]
fn a_cinematic_hides_the_result_until_it_ends() {
    let mut world = game();
    let manager = world.scenario_mut().new_manager();
    let before = BeforeScenario::read(&world, manager, false);
    world.scenario_mut().manager_mut(manager).unwrap().fields.game_result = 2;
    let mut hidden = before.after(manager, VictoryInput { cinematic: true, ..input() });
    assert_eq!(finish(&mut hidden, &mut world), (0, vec![]));
    assert!(!world.saved_physics().game_over);
    let mut exposed = BeforeScenario::read(&world, manager, true).after(manager, input());
    assert_eq!(finish(&mut exposed, &mut world), (2, vec![1, 2]));
    assert_eq!(seat(&mut world, 1).saved.game_result, 2);
    assert!(world.saved_physics().game_over);
}

#[test]
fn a_replaced_manager_receives_the_result_after_the_last_winner_announcement() {
    let mut world = game();
    let old = world.scenario_mut().new_manager();
    let before = BeforeScenario::read(&world, old, false);
    world.scenario_mut().remove_manager(old);
    let manager = world.scenario_mut().new_manager();
    seat(&mut world, 2).saved.end_of_game_count = 0;
    let mut check = before.after(manager, input());
    for slot in [2, 1] {
        assert!(matches!(check.advance(&mut world), VictoryEvent::Departed { id: n, .. } if n == id(slot)));
        assert!(matches!(check.advance(&mut world), VictoryEvent::Announcement { id: n, .. } if n == id(slot)));
        assert_eq!(scenario_result(&world, manager), 0);
    }
    assert!(matches!(check.advance(&mut world), VictoryEvent::BeginEnd));
    assert_eq!(scenario_result(&world, manager), 2);
    assert_eq!(finish(&mut check, &mut world), (2, vec![]));
    assert!(world.saved_physics().game_over);
}

#[test]
fn a_forced_finish_bypasses_the_cinematic_and_leaves_the_scenario_result_alone() {
    let mut world = game();
    let manager = world.scenario_mut().new_manager();
    let mut check = VictoryCheck::forced(VictoryInput { cinematic: true, ..input() }, false);
    assert_eq!(finish(&mut check, &mut world), (2, vec![1, 2]));
    assert_eq!(scenario_result(&world, manager), 0);
    assert!(world.saved_physics().game_over);
}

#[test]
fn migration_only_loses_active_dropped_seats_and_releases_the_slot_after_chat() {
    let mut world = game();
    seat(&mut world, 1).rts.observer_mode = true;
    assert!(Migration { seat: id(1), slot: u8::MAX }.begin(&mut world).is_none());
    assert_eq!(seat(&mut world, 1).rts.slot, u8::MAX);
    assert_eq!(seat(&mut world, 1).saved.game_result, 0);
    assert!(Migration { seat: id(2), slot: 7 }.begin(&mut world).is_none());
    let loss = Migration { seat: id(2), slot: u8::MAX }.begin(&mut world).unwrap();
    let handle = seat(&mut world, 2).handle();
    assert!(input().departure(id(2), LOST).record(&mut world, handle, id(2)));
    let posted = loss.advance(&mut world).unwrap();
    let p = seat(&mut world, 2);
    assert_eq!((p.rts.slot, p.saved.game_result), (7, 0));
    assert!(matches!(
        world.take_outputs().unwrap().as_slice(),
        [crate::world::outputs::Output::ResultAnnouncement { won: false, .. }]
    ));
    assert!(posted.advance(&mut world).is_none());
    let p = seat(&mut world, 2);
    assert_eq!((p.rts.slot, p.saved.game_result), (u8::MAX, 2));
    assert!(world.take_outputs().is_none());
}

#[test]
fn migrated_local_seat_releases_its_slot_even_when_defeat_is_suppressed() {
    let mut world = game();
    world.defeat_guard.configure(true);
    seat(&mut world, 1).rts.slot = 9;
    let settings = VictoryInput { local: PlayerId::new(1), ..input() };
    Migration { seat: id(1), slot: u8::MAX }.replay(&mut world, settings);
    let p = seat(&mut world, 1);
    assert_eq!((p.rts.slot, p.saved.game_result), (u8::MAX, 0));
    assert!(!p.rts.observer_mode);
    assert_eq!(teams_ffi::count_in(&world), 2);
    assert_eq!(world.defeat_guard.hits(), 2);
}

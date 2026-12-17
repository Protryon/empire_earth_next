use super::*;
use crate::units::player_kind::EeUnitsPlayerKindTag;
use crate::world::{Player, Unit};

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
    data.world_entries[index].mLongValue = 30;
    world.install_data(data.into());
    for slot in 1..=2 {
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = slot;
        p.kind.mKind = if slot == 1 { EeUnitsPlayerKindTag::Human } else { EeUnitsPlayerKindTag::Computer };
        p.saved.mEndOfGameCount = 3;
        world.set_player(PlayerId::from_index(slot as usize).unwrap(), p);
        teams_ffi::set_team_in(&mut world, slot as usize - 1, &[slot]);
    }
    world
}

fn seat(world: &mut World, slot: u8) -> &mut Player {
    world.player_mut(PlayerId::new(slot).unwrap()).unwrap()
}

fn finish(check: &mut VictoryCheck, world: &mut World) -> (i64, Vec<u32>) {
    let mut order = Vec::new();
    loop {
        match check.advance(world) {
            VictoryEvent::Complete(result) => return (result, order),
            VictoryEvent::Departed { slot, .. } => order.push(slot),
            VictoryEvent::Announcement { slot, .. } => assert_eq!(order.last(), Some(&slot)),
        }
    }
}

#[test]
fn defeat_precedes_chat_then_result_then_last_team_victory() {
    let mut a = game();
    let mut b = game();
    seat(&mut a, 2).saved.mEndOfGameCount = 0;
    let mut check = VictoryCheck::new(VictoryInput { scenario: true, ..input() });
    assert!(matches!(check.advance(&mut a), VictoryEvent::Departed { slot: 2, .. }));
    assert_eq!(teams_ffi::all_in(&a), &[vec![1]]);
    let p = seat(&mut a, 2);
    assert!(p.rts.mObserverMode && !p.rts.mSeesAll);
    assert_eq!(p.statistics.mEndTime, 42_000);
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut b), (0, vec![]));
    assert_eq!(teams_ffi::count_in(&b), 2);
    assert!(!seat(&mut b, 2).rts.mObserverMode);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Announcement { slot: 2, .. }));
    assert_eq!(seat(&mut a, 2).saved.mGameResult, 0);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Departed { slot: 1, .. }));
    assert_eq!(seat(&mut a, 2).saved.mGameResult, 2);
    assert!(seat(&mut a, 1).rts.mSeesAll);
    assert!(matches!(check.advance(&mut a), VictoryEvent::Announcement { slot: 1, .. }));
    assert!(matches!(check.advance(&mut a), VictoryEvent::Complete(2)));
    assert_eq!(seat(&mut a, 1).saved.mGameResult, 1);
}

#[test]
fn alone_and_victory_disabled_follow_different_paths() {
    let mut world = game();
    seat(&mut world, 1).saved.mEndOfGameCount = 0;
    for settings in [VictoryInput { cinematic: true, ..input() }, VictoryInput { enabled: false, ..input() }] {
        assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (0, vec![]));
    }
    seat(&mut world, 1).kind.mKind = EeUnitsPlayerKindTag::Computer;
    seat(&mut world, 1).saved.mEndOfGameCount = 1;
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut world), (1, vec![1, 2]));
    assert_eq!(seat(&mut world, 2).saved.mGameResult, 1);
}

#[test]
fn local_defeat_guard_preserves_the_seat_and_the_result() {
    let mut world = game();
    world.shared.defeat_guard.configure(true);
    seat(&mut world, 1).saved.mEndOfGameCount = 0;
    let settings = VictoryInput { local: PlayerId::new(1), ..input() };
    assert_eq!(finish(&mut VictoryCheck::new(settings), &mut world), (0, vec![]));
    assert_eq!(world.shared.defeat_guard.hits(), 2);
    assert_eq!(seat(&mut world, 1).saved.mGameResult, 0);
    assert_eq!(teams_ffi::count_in(&world), 2);
}

#[test]
fn a_wonder_win_precedes_individual_defeats() {
    let mut world = game();
    let mut wonder = Box::new(Unit::new(true));
    wonder.complex.mCloaked = 12_000;
    let (_, handle) = world.units_mut().insert(wonder, false);
    let winner = seat(&mut world, 2);
    winner.lists.get_or_insert_with(Default::default)[crate::units::player_lists::PlayerList::Wonders].push(handle);
    winner.saved.mEndOfGameCount = 0;
    assert_eq!(wonder_countdowns(&world, 1, 41_999), [(1, 2, 1)]);
    let mut check = VictoryCheck::new(VictoryInput { wonders: 1, ..input() });
    assert_eq!(finish(&mut check, &mut world), (2, vec![2, 1]));
    assert_eq!(seat(&mut world, 2).saved.mGameResult, 1);
    assert_eq!(seat(&mut world, 1).saved.mGameResult, 2);
}

#[test]
fn recovery_requires_a_vital_non_fishing_unit_or_a_finished_training_site() {
    let mut world = game();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = 0x23;
    class.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding as u32;
    class.fields.mIsVital = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mHitPoints = 1;
    unit.unit.mUnitClass = Some(class_id);
    unit.complex.mIsBuilt = false;
    let (id, handle) = world.units_mut().insert(unit, true);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    seat(&mut world, 1).objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(handle as usize);
    let recover = |w: &World| can_recover(w, player(w, 1).unwrap());
    assert!(!recover(&world));
    world.units_mut().get_mut(id).unwrap().complex.mIsBuilt = true;
    assert!(recover(&world));
    world.unit_classes_mut().get_mut(class_id).unwrap().fields.mCategory = 0x16;
    assert!(!recover(&world));
    world.unit_classes_mut().get_mut(class_id).unwrap().fields.mCategory = 6;
    assert!(recover(&world));
    world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0;
    assert!(!recover(&world));
    let mut data = world.data.as_ref().clone();
    data.rules.game_options.defeat_without_recovery = true;
    world.install_data(data.into());
    assert_eq!(finish(&mut VictoryCheck::new(VictoryInput { scenario: true, ..input() }), &mut world), (0, vec![]));
    // Removing the last member retains one empty team. The original
    // sole-team check ends the match even when no player can win.
    assert_eq!(finish(&mut VictoryCheck::new(input()), &mut world), (2, vec![1, 2]));
    assert_eq!(teams_ffi::all_in(&world), &[Vec::<u32>::new()]);
    for slot in [1, 2] {
        assert_eq!(seat(&mut world, slot).saved.mGameResult, LOST as u32);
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
    tech.fields_mut(node).mTree = Some(tree);
    tech.fields_mut(node).mData = Some(data);
    let row = tech.data_mut(data).unwrap();
    row.fields.mID = crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
    row.fields.mCosts = [0, 0, 0, 15, 0, 0, 0];
    tech.index_database_node(epoch, 0, node);
    let p = seat(&mut world, 1);
    p.objects.mTechnologies = Some(tree);
    p.saved.mResourceCaps[3] = 14;
    assert!(!can_train(&world, player(&world, 1).unwrap()));
    seat(&mut world, 1).saved.mResourceCaps[3] = 15;
    assert!(can_train(&world, player(&world, 1).unwrap()));
    assert_eq!(seat(&mut world, 1).saved.mResourceCaps[3], 15);
}

#[test]
fn the_winning_wonder_is_the_counts_by_time_then_player() {
    let entries = vec![(5000, 3), (1000, 2), (1000, 1), (9000, 2)];
    assert_eq!(winning_entry(entries.clone(), 1), (1000, 1));
    assert_eq!(winning_entry(entries.clone(), 2), (1000, 2));
    assert_eq!(winning_entry(entries, 3), (5000, 3));
}

#[test]
fn the_countdown_is_unsigned_and_stops_at_zero() {
    assert_eq!(seconds_left(600, 70_000, 10_000), 540);
    assert_eq!(seconds_left(600, 700_000, 10_000), 0);
    assert_eq!(seconds_left(0, 1_000, 1_000), 0);
}

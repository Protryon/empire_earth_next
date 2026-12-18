//! Exercise production scenario scheduling without a renderer or game output sink.
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    app::options_fields::EeAppOptionsFields,
    ids::PlayerId,
    records::{EeRtsWorldFields, EeWorldFields},
    scenario::{
        entry::{begin_round, run_offline_round, Startup},
        lists::ScenarioElementKind::{Effects, Pending},
        manager::EeScenarioTimedEntry,
        round::{RoundAction, TRIGGER_INTERVAL},
    },
    units::player_kind::EeUnitsPlayerKindTag,
    world::{
        game_hooks::{GameSession, LoadQueue, WorldStore},
        view::{PublishedWorld, WorldRead, WorldRecords},
        Player,
    },
    World,
};

#[derive(Default)]
struct Header {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: EeAppOptionsFields,
    lobby: EeAppOptionsFields,
}

fn address<T>(record: &T) -> usize {
    std::ptr::from_ref(record).expose_provenance()
}

// The caller retains the boxed header until the store and read token drop.
fn publish(world: &mut World, header: &Header) -> PublishedWorld {
    let publication = PublishedWorld::new(
        WorldRecords {
            object: address(header),
            rts: address(&header.rts),
            fields: address(&header.fields),
            game_options: address(&header.options),
            lobby_options: address(&header.lobby),
        },
        &world.shared,
    );
    GameSession::publish(world, publication.clone());
    publication
}

#[test]
fn a_dialog_can_replace_the_manager_and_expose_a_previously_hidden_result() {
    use std::ops::ControlFlow::{Break, Continue};
    let mut header = Box::<Header>::default();
    let mut world = World::new();
    let store = world.scenario_mut();
    let original = store.new_manager();
    let replacement = store.new_manager();
    let manager = store.manager_mut(original).unwrap();
    manager.fields.mGameResult = 2;
    manager.messages.resize(1);
    store.manager_mut(replacement).unwrap().fields.mGameResult = 1;
    header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(original.to_raw() as usize);
    header.fields.mInCinematic = true;
    let publication = publish(&mut world, &header);
    let owner = WorldStore::new(world);
    let shared = owner.shared();
    let read = WorldRead::from_store(&owner, &publication);
    let view = read.view().unwrap();

    let mut round = begin_round(original, 1, view, &owner, &shared, 1., 0.1);
    assert!(matches!(owner.update(|sim_world| round.run(sim_world)), Continue(RoundAction::Dialog)));
    header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(replacement.to_raw() as usize);
    header.fields.mInCinematic = false;
    let Break(check) = owner.update(|sim_world| round.run(sim_world)) else {
        panic!("expected a result after the dialog")
    };
    assert!(!shared.clock.saved().mGameOver);
    assert_eq!(owner.update(|world| check.resolve_offline(world)), 1);
    assert!(shared.clock.saved().mGameOver);
}

#[test]
fn pending_and_timed_effects_advance_without_a_game_callback() {
    // Published records remain at stable addresses for the life of the store.
    let mut header = Box::<Header>::default();
    let mut world = World::new();
    let mut human = Box::<Player>::default();
    human.rts.mPlayerID = 1;
    human.rts.mObserverMode = false;
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = std::ptr::from_mut(human.as_mut()).cast();
    world.set_player(PlayerId::new(1).unwrap(), human);

    let store = world.scenario_mut();
    let id = store.new_manager();
    header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(id.to_raw() as usize);
    for (list, hour) in [(Pending, 0), (Effects, 12)] {
        let effect = store.new_element(list);
        let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
        fields.mType = 5;
        fields.mGameAction = 0;
        fields.mDaylightHour = hour;
        store.manager_mut(id).unwrap().lists.list_mut(list).push(effect);
    }
    // This published world has no legacy environment pointer. The pending
    // action targets the simulation manager installed below.
    let weather = store.new_element(Pending);
    let fields = &mut store.element_mut(weather).unwrap().as_effect_mut().unwrap().mFields;
    fields.mType = 5;
    fields.mGameAction = 6;
    fields.mIsOn = false;
    store.manager_mut(id).unwrap().lists.list_mut(Pending).push(weather);
    let manager = store.manager_mut(id).unwrap();
    manager.fields.mB234 = true;
    manager.fields.mIsMovingCamera = true;
    manager.messages.resize(2);
    manager.timed.entries.push(EeScenarioTimedEntry { mTime: 100, ..Default::default() });
    let publication = publish(&mut world, &header);
    let owner = WorldStore::new(world);
    let read = WorldRead::from_store(&owner, &publication);
    let view = read.view().unwrap();
    let shared = owner.shared();

    owner.update(|world| world.storms.install_manager(1));
    let mut startup = Startup::new(view, &owner, &shared);
    let mut release = startup.prepare_media();
    let first = owner.update(|world| {
        let store = world.scenario_mut();
        assert!(release.resume(store).is_none());
        let step = startup.resume(world).expect("empty media scan starts replay");
        assert_eq!(world.scenario().manager(id).unwrap().fields.mTriggerTimer, TRIGGER_INTERVAL);
        step
    });
    owner.update(|sim_world| startup.apply(first, sim_world));
    assert_eq!(owner.inspect(|world| world.storms.enabled_manager()), Some(1));
    // New slots belong to the next replay, even if the first action
    // changed the list before the second slot was read.
    owner.update(|world| {
        let store = world.scenario_mut();
        let appended = store.new_element(Pending);
        let fields = &mut store.element_mut(appended).unwrap().as_effect_mut().unwrap().mFields;
        fields.mType = 5;
        fields.mGameAction = 6;
        fields.mIsOn = true;
        store.manager_mut(id).unwrap().lists.list_mut(Pending).push(appended);
    });
    while let Some(step) = owner.update(|world| startup.resume(world)) {
        owner.update(|sim_world| startup.apply(step, sim_world));
    }
    assert_eq!(owner.inspect(|world| world.storms.enabled_manager()), None);
    assert_eq!(view.fields().get().mTimeOfDay, 0.75);
    owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert!(!manager.fields.mB234);
        assert_eq!(manager.fields.mTriggerTimer, TRIGGER_INTERVAL);
    });

    let tick = || owner.update(|sim_world| run_offline_round(id, 1, view, &owner, &shared, 1., 0.1, sim_world));
    tick();
    assert_eq!(view.fields().get().mTimeOfDay, 0.25);
    let first = owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (100., 0.));
        assert!(manager.timed.entries.is_empty());
        assert_eq!(manager.messages.items.len(), 1);
        manager.fields.mShowingDialog.unwrap()
    });
    tick();
    owner.update(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert_eq!(manager.messages.items.len(), 1);
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (200., 100.));
        assert!(first.complete(world, id));
    });
    tick();
    owner.inspect(|world| {
        let manager = world.scenario().manager(id).unwrap();
        assert!(manager.messages.items.is_empty());
        assert_ne!(manager.fields.mShowingDialog.unwrap(), first);
        assert_eq!((manager.fields.mTime, manager.fields.mTriggerTimer), (300., 200.));
    });
}

#[test]
fn a_scripted_win_and_a_last_team_win_finish_the_same_offline_seats() {
    use ee_sim::app::teams_ffi;

    for scripted in [false, true] {
        let mut header = Box::<Header>::default();
        let mut world = World::new();
        header.rts.mNumPlayers = 3;
        header.fields.mCurrentPlayer = 1;
        header.fields.mVictoryEnabled = true;
        header.options.mIsScenarioGame = true;
        let id = world.scenario_mut().new_manager();
        header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(id.to_raw() as usize);
        let publication = publish(&mut world, &header);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 200, ..world.shared.clock.saved() });
        world.publish_clock();
        for slot in 1..=2 {
            let mut player = Box::<Player>::default();
            player.rts.mPlayerID = slot;
            player.rts.mObserverMode = false;
            player.kind.mKind = EeUnitsPlayerKindTag::Human;
            player.saved.mEndOfGameCount = 1;
            header.rts.mPlayers[slot as usize] = std::ptr::from_mut(player.as_mut()).cast();
            world.set_player(PlayerId::new(slot as u8).unwrap(), player);
            teams_ffi::set_team_in(&mut world, slot as usize - 1, &[slot]);
        }
        let owner = WorldStore::new(world);
        let read = WorldRead::from_store(&owner, &publication);
        let view = read.view().unwrap();
        let shared = owner.shared();
        let tick = || owner.update(|sim_world| run_offline_round(id, 1, view, &owner, &shared, 1., 0.1, sim_world));
        assert_eq!(tick(), 0);
        assert!(!shared.clock.saved().mGameOver);
        owner.update(|world| {
            assert_eq!(teams_ffi::count_in(world), 2);
            if scripted {
                let store = world.scenario_mut();
                let win = store.new_element(Effects);
                let fields = &mut store.element_mut(win).unwrap().as_effect_mut().unwrap().mFields;
                fields.mType = 2;
                fields.mPlayer = 7; // specific player 1
                fields.mPlayerAction = 0;
                let manager = store.manager_mut(id).unwrap();
                manager.lists.list_mut(Effects).push(win);
                manager.fields.mTriggerTimer = TRIGGER_INTERVAL;
                manager.timed.entries.push(EeScenarioTimedEntry { mTime: 200, ..Default::default() });
            } else {
                world.player_mut(PlayerId::new(2).unwrap()).unwrap().saved.mEndOfGameCount = 0;
            }
        });
        assert_eq!(tick(), 2);
        owner.inspect(|world| {
            assert_eq!(world.scenario().manager(id).unwrap().fields.mGameResult, 2);
            assert_eq!(teams_ffi::count_in(world), 0);
            for slot in [1, 2] {
                let p = world.player(PlayerId::new(slot).unwrap()).unwrap();
                assert_eq!(p.saved.mGameResult, u32::from(slot));
                assert!(p.rts.mObserverMode);
                assert_eq!(p.statistics.mEndTime, 200);
                assert_eq!(p.rts.mSeesAll, slot == 1);
            }
        });
        assert!(shared.clock.saved().mGameOver);
    }
}

#[test]
fn explicit_area_uses_the_installed_roster_map_and_tick_without_publication() {
    use ee_sim::ids::SavedUnitId;
    use ee_sim::scenario::{area::AreaCache, area_fields::EeScenarioAreaRect, lists::ScenarioElementKind::Areas};
    use ee_sim::world::{Map, Unit};

    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 3;
    map.reserve_tiles(9);
    map.reset_grid(9);
    for y in 0..3 {
        for x in 0..3 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    world.install_map(map);
    let seat = PlayerId::new(2).unwrap();
    let id = SavedUnitId::from_parts(seat, 5);
    let mut unit = Box::new(Unit::new(false));
    unit.rts.mUnitID = id.raw();
    unit.rts.mPlayer = Some(seat);
    unit.rts.mTileX = 2;
    unit.rts.mTileY = 1;
    let (key, handle) = world.units_mut().insert(unit, false);
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    player.buckets[5].first = handle as usize;
    player.buckets[5].count = 1;
    world.set_player(seat, player);

    let store = world.scenario_mut();
    let active = store.new_manager();
    let empty = store.new_manager();
    let area = store.new_element(Areas);
    let fields = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
    fields.set_anchor(2, 2);
    fields.set_rectangle(EeScenarioAreaRect { mLeft: 1., mRight: 3., mTop: 1., mBottom: 3. });
    store.manager_mut(active).unwrap().lists.list_mut(Areas).push(area);
    assert!(AreaCache::for_manager(&mut world, empty, 0).is_none());
    world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 10, ..world.shared.clock.saved() });
    let mut cache = AreaCache::for_manager(&mut world, active, 0).unwrap();
    assert_eq!(cache.center(), (2, 2));
    assert!(cache.contains_tile((3, 3)));
    assert!(cache.contains_unit(id));
    assert!(!cache.contains_unit(SavedUnitId::from_parts(seat, 133)));
    let tiles = vec![(1, 1), (1, 2), (2, 1), (2, 2)];
    assert_eq!(cache.refresh_tiles(), (tiles.clone(), 10));

    // Membership is live. The list of valid tiles only refreshes after
    // 3000 unread ticks, even when a map slot disappears in the meantime.
    world.units_mut().get_mut(key).unwrap().rts.mTileX = 0;
    world.map_mut().unwrap().set_grid_slot(1, 2, None);
    world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 3009, ..world.shared.clock.saved() });
    let mut cache = AreaCache::for_manager(&mut world, active, 0).unwrap();
    assert!(!cache.contains_unit(id));
    assert_eq!(cache.refresh_tiles(), (tiles, 3009));
    world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 6009, ..world.shared.clock.saved() });
    let mut cache = AreaCache::for_manager(&mut world, active, 0).unwrap();
    assert_eq!(cache.refresh_tiles(), (vec![(1, 1), (2, 1), (2, 2)], 6009));
}

#[test]
fn first_tick_restores_the_destination_map_and_discard_is_session_local() {
    use ee_sim::units::world_save::{restore_terrain, terrain_runs};
    fn install(world: &mut World, initial: i32) -> u64 {
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        let handle = world.install_map(map);
        restore_terrain(world, handle, &[initial]);
        handle
    }

    let mut header = Box::<Header>::default();
    let mut live = World::new();
    let published = install(&mut live, 1);
    let staging = install(&mut live, 2);
    header.rts.mMap = std::ptr::with_exposed_provenance_mut(published as usize);
    let publication = PublishedWorld::new(
        WorldRecords {
            object: address(header.as_ref()),
            rts: address(&header.rts),
            fields: address(&header.fields),
            game_options: address(&header.options),
            lobby_options: address(&header.lobby),
        },
        &live.shared,
    );
    GameSession::publish(&mut live, publication);
    let live = WorldStore::new(live);
    let offline = WorldStore::default();
    let other = offline.update(|world| install(world, 3));
    let terrain = |owner: &WorldStore, map| owner.inspect(|w| terrain_runs(w, map).1);
    for store in [&live, &offline] {
        store.update(|world| world.fixups.restore_terrain(vec![7]));
    }
    offline.update(|world| world.fixups.discard());
    assert!(live.update(|sim_world| LoadQueue::records_for(&live, sim_world).next().is_none()));
    assert!(offline.update(|sim_world| LoadQueue::records_for(&offline, sim_world).next().is_none()));
    assert_eq!(terrain(&live, published), [(1, 7)]);
    assert_eq!(terrain(&live, staging), [(1, 2)]);
    assert_eq!(terrain(&offline, other), [(1, 3)]);
    offline.update(|world| world.fixups.restore_terrain(vec![9]));
    assert!(offline.update(|sim_world| LoadQueue::records_for(&offline, sim_world).next().is_none()));
    assert_eq!(terrain(&offline, other), [(1, 9)]);
    assert_eq!(terrain(&live, published), [(1, 7)]);
}

#[test]
fn headerless_trigger_uses_manager_time_and_reports_only_reached_external_conditions() {
    use ee_sim::scenario::condition::{EE_SCENARIO_CONDITION_GAME_ATTRIBUTE, EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE};
    use ee_sim::scenario::lists::ScenarioElementKind::{Conditions, Triggers};
    use ee_sim::scenario::trigger::EE_SCENARIO_OPERATOR_OR;
    use ee_sim::scenario::trigger_members::{OfflineTrigger, TriggerError, TriggerList};

    let mut world = World::new();
    world.shared.random.set_seed(17);
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let trigger = store.new_element(Triggers);
    let elapsed = store.new_element(Conditions);
    let limit = store.new_element(Conditions);
    let effects = [store.new_element(Effects), store.new_element(Effects)];
    let active = store.manager_mut(manager).unwrap();
    active.lists.list_mut(Triggers).push(trigger);
    active.lists.list_mut(Conditions).extend([elapsed, limit]);
    active.lists.list_mut(Effects).extend(effects);
    active.fields.mTime = 1000.;
    // A due round must remain due across a single trigger request, even
    // when a random effect choice suspends the evaluation.
    active.fields.mTriggerTimer = 750.;
    let condition = &mut store.element_mut(elapsed).unwrap().as_condition_mut().unwrap().mFields;
    condition.mType = EE_SCENARIO_CONDITION_GAME_ATTRIBUTE;
    condition.mUsesElapsedTime = true;
    condition.mMinTime = 1;
    condition.mMaxTime = 5;
    condition.mUsesDifficulty = true;
    condition.mDifficulty = 2;
    let cap = &mut store.element_mut(limit).unwrap().as_condition_mut().unwrap().mFields;
    cap.mType = EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE;
    cap.mAttribute = 8;
    store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields.mConditionDuration = 1;
    let mut entries = store.trigger_entries(trigger);
    entries.set_operator(TriggerList::Conditions, 0, EE_SCENARIO_OPERATOR_OR);
    entries.set_condition(1, false, 1);
    entries.set_operator(TriggerList::Effects, 0, EE_SCENARIO_OPERATOR_OR);
    entries.set_effect(0, 2, 0);
    entries.set_effect(1, 3, 1);

    let session = WorldStore::new(world);
    let input = OfflineTrigger { manager, difficulty: 2, cinematic: false, time_of_day: 0. };
    let fields = || session.inspect(|world| world.scenario().element(trigger).unwrap().as_trigger().unwrap().mFields);
    let time = |ms| session.update(|world| world.scenario_mut().manager_mut(manager).unwrap().fields.mTime = ms);
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 1, sim_world)), Err(TriggerError::MissingTrigger));
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(false));
    assert_eq!(fields().mConditionStartTime, 1000);
    // Selecting the wrong difficulty reaches the unsupported OR branch.
    // Do not reset the duration or spend the random group draw on error.
    time(1500.);
    assert_eq!(
        session.update(|sim_world| OfflineTrigger { difficulty: 1, ..input }.evaluate(&session, 0, sim_world)),
        Err(TriggerError::UnsupportedCondition { index: 1, kind: EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE })
    );
    assert_eq!(fields().mConditionStartTime, 1000);
    time(2000.);
    assert_eq!(
        session.update(|sim_world| OfflineTrigger { cinematic: true, ..input }.evaluate(&session, 0, sim_world)),
        Ok(false)
    );
    assert_eq!(session.shared().random.seed(), 17);
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(true));
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(false));
    assert!(fields().mHasFired);
    assert!(!fields().mIsOn);
    assert_eq!(fields().mConditionStartTime, 0);
    let mut draws = ee_base::random::URandom::new(17);
    let chosen = draws.generate_int(0, 1) as u32;
    assert_eq!(session.shared().random.seed(), draws.seed);
    session.inspect(|world| {
        let active = world.scenario().manager(manager).unwrap();
        assert_eq!(active.fields.mTime, 2000.);
        assert_eq!(active.fields.mTriggerTimer, 750.);
        let queued = &active.timed.entries;
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].mEffectIndex, chosen);
        assert_eq!(queued[0].mTime, 4000 + 1000 * chosen);
        assert!(!queued[0].mHasRun);
    });
}

#[test]
fn headerless_trigger_compares_roster_resources_and_filters_live_saved_units() {
    use ee_sim::ids::SavedUnitId;
    use ee_sim::scenario::condition::{EE_SCENARIO_CONDITION_OBJECT, EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE};
    use ee_sim::scenario::lists::ScenarioElementKind::{Conditions, Objects, Triggers};
    use ee_sim::scenario::trigger::EE_SCENARIO_OPERATOR_AND;
    use ee_sim::scenario::trigger_members::{OfflineTrigger, TriggerList};
    use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use ee_sim::world::Unit;

    let mut world = World::new();
    let first = PlayerId::new(1).unwrap();
    let second = PlayerId::new(2).unwrap();
    let id = SavedUnitId::from_parts(second, 5);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mUnitID = id.raw();
    unit.rts.mPlayer = Some(second);
    unit.unit.mHitPoints = 45;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    let mut buyer = Box::new(Player::new());
    buyer.rts.mPlayerID = 1;
    buyer.saved.mResourceCaps[5] = 20;
    world.set_player(first, buyer);
    let mut seller = Box::new(Player::new());
    seller.rts.mPlayerID = 2;
    seller.saved.mResourceCaps[5] = 21;
    seller.buckets[5].first = handle as usize;
    seller.buckets[5].count = 1;
    world.set_player(second, seller);
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let trigger = store.new_element(Triggers);
    let gold = store.new_element(Conditions);
    let target = store.new_element(Conditions);
    let object = store.new_element(Objects);
    let active = store.manager_mut(manager).unwrap();
    active.lists.list_mut(Triggers).push(trigger);
    active.lists.list_mut(Conditions).extend([gold, target]);
    active.lists.list_mut(Objects).push(object);
    let c = &mut store.element_mut(gold).unwrap().as_condition_mut().unwrap().mFields;
    c.mType = EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE;
    c.mPlayer = 7;
    c.mOtherPlayer = 8;
    c.mOperator = 4; // strictly greater
    c.mUsesPlayerAttribute = true;
    c.mAttribute = 3; // gold
    c.mOtherAttribute = 3;
    let c = &mut store.element_mut(target).unwrap().as_condition_mut().unwrap().mFields;
    c.mType = EE_SCENARIO_CONDITION_OBJECT;
    c.mObjectIndex = 0;
    let selection = store.element_mut(object).unwrap().as_object_mut().unwrap();
    selection.mFields.mIsSelectOnMap = true;
    selection.mFields.mHasAttributeCheck = 1;
    selection.mFields.mAttribute = 0; // hit points
    selection.mFields.mAttributeMin = 40;
    selection.mFields.mAttributeMax = 50;
    selection.mUnits.items.extend([SavedUnitId::from_parts(second, 133).raw(), id.raw()]);
    let mut entries = store.trigger_entries(trigger);
    entries.set_operator(TriggerList::Conditions, 0, EE_SCENARIO_OPERATOR_AND);
    entries.set_condition(1, false, 1);
    let owner = WorldStore::new(world);
    let input = OfflineTrigger { manager, difficulty: 1, time_of_day: 0., cinematic: false };
    assert_eq!(owner.update(|sim_world| input.evaluate(&owner, 0, sim_world)), Ok(false));
    owner.update(|w| {
        w.player_mut(first).unwrap().saved.mResourceCaps[5] = 22;
        w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 51;
    });
    assert_eq!(owner.update(|sim_world| input.evaluate(&owner, 0, sim_world)), Ok(false));
    owner.update(|w| w.units_mut().get_mut(key).unwrap().unit.mHitPoints = 50);
    assert_eq!(owner.update(|sim_world| input.evaluate(&owner, 0, sim_world)), Ok(true));
    assert_eq!(owner.update(|sim_world| input.evaluate(&owner, 0, sim_world)), Ok(false));
}

#[test]
fn headerless_object_requires_visibility_same_continent_and_a_nearby_unit() {
    use ee_sim::astar::cm::EeAStarCmRecord;
    use ee_sim::ids::SavedUnitId;
    use ee_sim::scenario::condition::EE_SCENARIO_CONDITION_OBJECT;
    use ee_sim::scenario::lists::ScenarioElementKind::{Areas, Conditions, Objects, Triggers};
    use ee_sim::scenario::trigger_members::{OfflineTrigger, TriggerError};
    use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use ee_sim::world::{Map, Unit};

    let mut world = World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    for y in 0..4 {
        for x in 0..4 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    map.tile_mut(1, 1).unwrap().resize_visibility(1);
    world.install_map(map);
    let seat = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    player.rts.mSaveVisMap = true;
    player.kind.mKind = EeUnitsPlayerKindTag::Human;
    let mut insert = |number: u32, x| {
        let mut unit = Box::new(Unit::new(true));
        let id = SavedUnitId::from_parts(seat, number);
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = id.raw();
        unit.rts.mPlayer = Some(seat);
        unit.rts.mTileX = x;
        unit.rts.mTileY = 1;
        unit.unit.mHitPoints = 20;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        player.buckets[number as usize].first = handle as usize;
        player.buckets[number as usize].count = 1;
        (id.raw(), key)
    };
    let (source, _) = insert(1, 1);
    let (target, key) = insert(2, 3);
    world.set_player(seat, player);

    let store = world.scenario_mut();
    let manager = store.new_manager();
    let trigger = store.new_element(Triggers);
    let condition = store.new_element(Conditions);
    let area = store.new_element(Areas);
    let a = store.new_element(Objects);
    let b = store.new_element(Objects);
    let active = store.manager_mut(manager).unwrap();
    active.lists.list_mut(Triggers).push(trigger);
    active.lists.list_mut(Conditions).push(condition);
    active.lists.list_mut(Areas).push(area);
    active.lists.list_mut(Objects).extend([a, b]);
    let effect = store.new_element(Effects);
    store.manager_mut(manager).unwrap().lists.list_mut(Effects).push(effect);
    let e = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
    e.mType = 5;
    e.mGameAction = 0;
    e.mDaylightHour = 9;
    let fields = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
    fields.mType = EE_SCENARIO_CONDITION_OBJECT;
    fields.mObjectIndex = 0;
    let region = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
    region.mSelectMode = 1;
    region.set_anchor(0, 0);
    let first = store.element_mut(a).unwrap().as_object_mut().unwrap();
    first.mUnits.items.push(source);
    first.mFields.mVisibleByCheck = 1;
    first.mFields.mVisibleByPlayer = 7;
    first.mFields.mInAreaCheck = 1;
    first.mFields.mArea = 0;
    first.mFields.mNearCheck = 1;
    first.mFields.mNearObject = 1;
    first.mFields.mNearMode = 2;
    let second = store.element_mut(b).unwrap().as_object_mut().unwrap();
    second.mUnits.items.push(target);
    second.mFields.mNearCheck = 1;
    second.mFields.mNearObject = 0;

    let session = WorldStore::new(world);
    let input = OfflineTrigger { manager, difficulty: 1, cinematic: false, time_of_day: 0. };
    let unavailable = Err(TriggerError::UnsupportedCondition { index: 0, kind: EE_SCENARIO_CONDITION_OBJECT });
    let mut islands = EeAStarCmRecord::new();
    islands.width = 4;
    islands.height = 4;
    islands.continent_ids = Some(vec![1; 16].into_boxed_slice());
    // Reject the dependency cycle before entering either scan.
    assert_eq!(
        session.update(|sim_world| input.evaluate_with_continents(&session, 0, &islands, sim_world)),
        unavailable
    );
    session.update(|w| w.scenario_mut().element_mut(b).unwrap().as_object_mut().unwrap().mFields.mNearCheck = 0);
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), unavailable);
    assert_eq!(session.update(|sim_world| input.evaluate_with_continents(&session, 0, &islands, sim_world)), Ok(false));
    session.update(|w| w.map_mut().unwrap().tile_mut(1, 1).unwrap().set_visibility_word(0, 2 << 16));
    // Two tiles apart fails the adjacency test even when visible.
    assert_eq!(session.update(|sim_world| input.evaluate_with_continents(&session, 0, &islands, sim_world)), Ok(false));
    session.update(|w| w.units_mut().get_mut(key).unwrap().rts.mTileX = 2);
    islands.continent_ids.as_mut().unwrap()[5] = 2;
    assert_eq!(session.update(|sim_world| input.evaluate_with_continents(&session, 0, &islands, sim_world)), Ok(false));
    islands.continent_ids.as_mut().unwrap()[5] = 1;
    session.update(|w| w.map_mut().unwrap().tile_mut(1, 1).unwrap().set_visibility_word(0, 1 << 16));
    assert_eq!(session.update(|sim_world| input.evaluate_with_continents(&session, 0, &islands, sim_world)), Ok(false));
    session.update(|w| w.map_mut().unwrap().tile_mut(1, 1).unwrap().set_visibility_word(0, 2 << 16));
    use ee_sim::scenario::round::{OfflineInputs, OfflineRound};
    use ee_sim::units::game_over::OfflineVictory;
    // A staged map must not opt into a standalone match merely because
    // the path manager has been installed. Its island excludes the source.
    session.update(|w| {
        w.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.5, ..w.shared.clock.saved() });
        let mut installed = EeAStarCmRecord::new();
        installed.width = 4;
        installed.height = 4;
        installed.continent_ids = Some(vec![1; 16].into());
        installed.continent_ids.as_mut().unwrap()[5] = 2;
        ee_sim::astar::pm::install_standalone(w, installed);
        assert!(ee_sim::scenario::area::AreaCache::for_manager(w, manager, 0).is_none());
    });
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), unavailable);
    session.update(|w| {
        w.set_standalone_rate(2, 1.);
        let cache = ee_sim::scenario::area::AreaCache::for_manager(w, manager, 0).unwrap();
        assert!(cache.contains_tile((0, 0)));
        assert!(!cache.contains_tile((1, 1)));
    });
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(false));
    // An explicit input still overrides installed terrain for the round.
    let victory =
        OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: Some(seat), wonders: 0 };
    let mut round = OfflineRound { victory, difficulty: 1, speed: 1., time_of_day: 0. };
    let inputs = OfflineInputs { continents: Some(&islands), ..Default::default() };
    assert_eq!(session.update(|sim_world| round.run_with_inputs(&session, inputs, sim_world)), Ok(0));
    assert!(session.inspect(|w| w.scenario().element(trigger).unwrap().as_trigger().unwrap().mFields.mHasFired));
    assert_eq!(round.time_of_day, 0.125);
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(false));
    // fired once, no borrowed grid retained
}

#[test]
fn population_limit_uses_the_staged_players_current_kind_and_accepts_an_active_zero_cap() {
    use ee_sim::cp::player_game::production_limit;
    use ee_sim::scenario::round::PopulationRules;

    let mut world = World::new();
    world.population_rules =
        Some(PopulationRules { player_limit: 100, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 0 });
    let mut staged = Box::new(Player::new_computer());
    staged.kind.mKind = EeUnitsPlayerKindTag::Human;
    staged.fields.mShareBonus = 2;
    staged.fields.mPopulationLimitBonus = 6;
    let fields = &mut staged.computer_mut().unwrap().fields;
    fields.mIgnoreOthers = false;
    fields.mActive = true;
    fields.mPopulationCap = 0;
    let handle = world.register_unplaced_player(staged);
    assert_eq!(production_limit(&mut world, handle), 108);
    world.player_by_handle_mut(handle).unwrap().kind.mKind = EeUnitsPlayerKindTag::Computer;
    assert_eq!(production_limit(&mut world, handle), 0);
    world.player_by_handle_mut(handle).unwrap().computer_mut().unwrap().fields.mPopulationCap = 70;
    assert_eq!(production_limit(&mut world, handle), 70);
}

#[test]
fn installed_population_uses_slot_bonuses_and_recounts_only_an_inactive_computer() {
    use ee_sim::scenario::{
        condition::EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE,
        lists::ScenarioElementKind::{Conditions, Triggers},
        round::{OfflineInputs, PopulationRules},
        trigger_members::{OfflineTrigger, TriggerError},
    };
    let mut world = World::new();
    let mut data = ee_data::tables::SimulationData::default();
    for difficulty in &mut data.rules.game_options.difficulties {
        difficulty.ai_cheats = 0;
    }
    data.cp_behaviors[92].mFloatValue = 1.;
    data.cp_behaviors[93].mFloatValue = 1.;
    let first = PlayerId::new(1).unwrap();
    let rival = PlayerId::new(5).unwrap();
    let mut human = Box::new(Player::new());
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    human.rts.mPlayerID = 1;
    human.fields.mPopulationLimitBonus = 6;
    human.fields.mShareBonus = 2;
    human.saved.mPopulationCount = 40;
    world.set_player(first, human);
    let mut computer = Box::new(Player::new_computer());
    computer.kind.mKind = EeUnitsPlayerKindTag::Computer;
    computer.rts.mPlayerID = 5;
    computer.fields.mShareBonus = 4;
    let cp = &mut computer.computer_mut().unwrap().fields;
    cp.mActive = false;
    cp.mIgnoreOthers = false;
    cp.mPopulationCap = 0;
    cp.mPopLimitAdjustmentEasy = 50;
    cp.mPopLimitAdjustmentMedium = 50;
    cp.mPopLimitAdjustmentHard = 50;
    world.set_player(rival, computer);
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let trigger = store.new_element(Triggers);
    let condition = store.new_element(Conditions);
    let active = store.manager_mut(manager).unwrap();
    active.lists.list_mut(Conditions).push(condition);
    active.lists.list_mut(Triggers).push(trigger);
    let c = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
    c.mType = EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE;
    c.mPlayer = 7;
    c.mAttribute = 8;
    c.mOperator = 2; // equal
    c.mAmount = 108;
    let session = WorldStore::new(world);
    let input = OfflineTrigger { manager, difficulty: 1, time_of_day: 0., cinematic: false };
    let rules = PopulationRules { player_limit: 100, deathmatch: false, lobby_difficulty: 0, wonders_to_win: 0 };
    let test = |rules| {
        session.update(|sim_world| {
            input.evaluate_with_inputs(
                &session,
                0,
                OfflineInputs { population: Some(rules), ..Default::default() },
                sim_world,
            )
        })
    };
    let cap = || session.inspect(|w| w.player(rival).unwrap().computer().unwrap().fields.mPopulationCap);
    assert_eq!(
        session.update(|sim_world| input.evaluate(&session, 0, sim_world)),
        Err(TriggerError::UnsupportedCondition { index: 0, kind: EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE })
    );
    assert_eq!(test(PopulationRules { player_limit: 99, ..rules }), Ok(false));
    session.update(|world| world.population_rules = Some(rules));
    assert_eq!(session.update(|sim_world| input.evaluate(&session, 0, sim_world)), Ok(true));
    assert_eq!(cap(), 0);
    session.update(|w| {
        let store = w.scenario_mut();
        store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields.mIsOn = true;
        let c = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
        c.mUsesPlayerAttribute = true;
        c.mOtherPlayer = 11;
        c.mOtherAttribute = 8;
    });
    // Missing census weights must not write a bogus cap or fire the trigger.
    assert_eq!(
        test(rules),
        Err(TriggerError::UnsupportedCondition { index: 0, kind: EE_SCENARIO_CONDITION_PLAYER_ATTRIBUTE })
    );
    assert_eq!(cap(), 0);
    session.update(|w| w.install_data(std::sync::Arc::new(data)));
    // No population-band cheat in these installed rules. The adjustment
    // halves the computer's own limit, including its share bonus.
    assert_eq!(test(rules), Ok(false));
    assert_eq!(cap(), 52);
    let deathmatch = PopulationRules { deathmatch: true, ..rules };
    assert_eq!(test(deathmatch), Ok(false));
    assert_eq!(cap(), 52);
    session.update(|w| {
        w.player_mut(rival).unwrap().computer_mut().unwrap().fields.mPopulationCap = 0;
        w.player_mut(first).unwrap().fields.mPopulationLimitBonus = 2;
    });
    assert_eq!(test(deathmatch), Ok(true));
    assert_eq!(cap(), 104);
}

#[test]
fn a_group_draw_can_replace_the_trigger_without_committing_to_its_successor() {
    use ee_sim::scenario::{
        lists::ScenarioElementKind::{Conditions, Triggers},
        round::{OfflineRound, RoundError},
        trigger::EE_SCENARIO_OPERATOR_OR,
        trigger_members::{OfflineTrigger, TriggerError, TriggerList},
    };
    use ee_sim::units::game_over::OfflineVictory;
    use std::sync::Arc;

    for whole_round in [false, true] {
        let mut world = World::new();
        let slot = PlayerId::new(1).unwrap();
        let mut human = Box::new(Player::new());
        human.rts.mPlayerID = 1;
        human.rts.mObserverMode = false;
        human.kind.mKind = EeUnitsPlayerKindTag::Human;
        world.set_player(slot, human);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.5, ..world.shared.clock.saved() });
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let original = store.new_element(Triggers);
        let replacement = store.new_element(Triggers);
        let condition = store.new_element(Conditions);
        store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields.mType =
            ee_sim::scenario::condition::EE_SCENARIO_CONDITION_ALWAYS_TRUE;
        let lists = &mut store.manager_mut(manager).unwrap().lists;
        lists.list_mut(Triggers).push(original);
        lists.list_mut(Conditions).push(condition);
        let mut entries = store.trigger_entries(original);
        entries.set_condition(0, false, 0);
        entries.set_operator(TriggerList::Effects, 0, EE_SCENARIO_OPERATOR_OR);
        let session = Arc::new(WorldStore::new(world));
        session.shared().random.set_trace_in(move |_, _, world: &mut World| {
            let slot = &mut world.scenario_mut().manager_mut(manager).unwrap().lists.list_mut(Triggers)[0];
            assert_eq!(*slot, original);
            *slot = replacement;
        });
        if whole_round {
            let victory = OfflineVictory {
                manager,
                enabled: false,
                cinematic: false,
                scenario: true,
                local: Some(slot),
                wonders: 0,
            };
            let mut round = OfflineRound { victory, difficulty: 1, speed: 1., time_of_day: 0. };
            assert_eq!(
                session.update(|sim_world| round.run(session.as_ref(), sim_world)),
                Err(RoundError::Trigger(TriggerError::MissingTrigger))
            );
        } else {
            let trigger = OfflineTrigger { manager, difficulty: 1, time_of_day: 0., cinematic: false };
            assert_eq!(
                session.update(|sim_world| trigger.evaluate(session.as_ref(), 0, sim_world)),
                Err(TriggerError::MissingTrigger)
            );
        }
        session.inspect(|world| {
            let store = world.scenario();
            let active = store.manager(manager).unwrap();
            assert_eq!(active.lists.list(Triggers).as_slice(), [replacement]);
            assert!(active.timed.entries.is_empty());
            for id in [original, replacement] {
                assert!(!store.element(id).unwrap().as_trigger().unwrap().mFields.mHasFired);
            }
        });
    }
}

#[test]
fn timed_ai_effects_use_the_session_clock_and_release_each_attack_draw() {
    use ee_sim::scenario::{
        effect::{apply_offline, apply_offline_with_inputs, EffectError},
        round::{OfflineInputs, OfflineRound},
    };
    use ee_sim::units::game_over::OfflineVictory;
    use std::sync::Arc;
    let mut world = World::new();
    world.set_standalone_rate(2, 1.);
    world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 12_345, ..world.shared.clock.saved() });
    world.shared.random.set_seed(17);
    let local = PlayerId::new(1).unwrap();
    let mut human = Box::new(Player::new());
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    human.rts.mPlayerID = 1;
    world.set_player(local, human);
    for slot in [2u8, 5] {
        let mut player = Box::new(Player::new_computer());
        player.kind.mKind = EeUnitsPlayerKindTag::Computer;
        player.rts.mPlayerID = u32::from(slot);
        let f = &mut player.computer_mut().unwrap().fields;
        f.mDifficulty = 1;
        f.mIsStarted = true;
        f.mAttackFrequencyFloor = 1;
        f.mAttackFrequencyCeiling = 50;
        f.mAttackFrequencyPerEpoch = 1.;
        f.mDMAttackFrequencyModifierMedium = 2.;
        f.mAttackFrequencyMin = 1;
        f.mAttackFrequencyMax = 1;
        world.set_player(PlayerId::new(slot).unwrap(), player);
    }
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let attack = store.new_element(Effects);
    let saved = store.new_element(Effects);
    let toggle = store.new_element(Effects);
    let active = store.manager_mut(manager).unwrap();
    active.lists.list_mut(Effects).extend([attack, saved, toggle]);
    active.fields.mB234 = false;
    for i in 0..3 {
        active.timed.add(i, 500, false);
    }
    for (id, attribute) in [(attack, 6), (saved, 30)] {
        let e = &mut store.element_mut(id).unwrap().as_effect_mut().unwrap().mFields;
        e.mType = 6;
        e.mAIAction = 5;
        e.mAIAttribute = attribute;
        e.mPlayer = 4; // every computer
        e.mIntValue1 = 5;
        e.mIntValue2 = 2;
        e.mFloatValue = 3.;
    }
    let e = &mut store.element_mut(toggle).unwrap().as_effect_mut().unwrap().mFields;
    e.mType = 6;
    e.mAIAction = 4;
    e.mAIToggle = 2;
    e.mIsOn = true;
    e.mPlayer = 4;
    let owner = Arc::new(WorldStore::new(world));
    let mut victory =
        OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: Some(local), wonders: 0 };
    assert_eq!(
        owner.update(|sim_world| apply_offline(owner.as_ref(), &mut victory, attack, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 6, action: 5 })
    );
    assert_eq!(owner.shared().random.seed(), 17);
    let slots = [PlayerId::new(2).unwrap(), PlayerId::new(5).unwrap()];
    owner.shared().random.set_trace_in(move |_, _, w: &mut World| {
        let mut clock = w.physics_snapshot(None);
        let slot = if clock.mGameTime == 12_345 { slots[0] } else { slots[1] };
        let f = &w.player(slot).unwrap().computer().unwrap().fields;
        assert_eq!((f.mAttackFrequencyMin, f.mAttackFrequencyMax), (2, 5));
        clock.mGameTime += 1_000;
        w.install_legacy_physics(clock);
    });
    let options = EeAppOptionsFields {
        mResources: 4,
        mIsScenarioGame: false,
        mEpochStart: 3,
        mEpochEnd: 5,
        ..Default::default()
    };
    owner.update(|world| world.standalone_options = Some(options));
    // Explicit effect inputs still take precedence over the installed rules.
    let invalid = EeAppOptionsFields { mEpochStart: 7, ..options };
    let inputs = OfflineInputs { game_options: Some(&invalid), ..Default::default() };
    assert_eq!(
        owner.update(|sim_world| apply_offline_with_inputs(
            owner.as_ref(),
            &mut victory,
            attack,
            false,
            &mut 0.,
            inputs,
            sim_world
        )),
        Err(EffectError::Unsupported { kind: 6, action: 5 })
    );
    assert_eq!(owner.shared().random.seed(), 17);
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    assert_eq!(owner.update(|sim_world| round.run(owner.as_ref(), sim_world)), Ok(0));
    owner.shared().random.set_trace(None);
    let mut expected = ee_base::random::URandom::new(17);
    owner.inspect(|w| {
        for (slot, time) in slots.into_iter().zip([12_345, 13_345]) {
            let f = &w.player(slot).unwrap().computer().unwrap().fields;
            let minutes = (expected.generate_int(2, 5) as u32 + 3) * 2;
            assert_eq!(f.mNextAttackTime, time + minutes * 60_000);
            assert!(f.mAttackStarted && f.mCanAttack);
            assert_eq!((f.mUnitsPerBarracks, f.mBarracksMax), (5, 3));
        }
        assert_eq!(w.shared.random.seed(), expected.seed);
        assert_eq!(w.shared.clock.saved().mGameTime, 14_345);
        let store = w.scenario();
        let queue = store.manager(manager).unwrap().lists.list(Pending);
        let choices: Vec<_> =
            queue.iter().map(|&id| store.element(id).unwrap().as_effect().unwrap().mFields.mPlayer).collect();
        assert_eq!(choices, [8, 11]);
    });
}

#[test]
fn scenario_diplomacy_resolves_seats_and_reconciles_reciprocal_teams_without_a_header() {
    use ee_sim::{
        app::teams_ffi,
        scenario::effect::{apply_offline, EffectError},
        units::game_over::OfflineVictory,
    };
    let mut world = World::new();
    for (slot, id, other) in [(7, 1, 2), (5, 2, 1)] {
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = id;
        p.rts.mSlot = slot;
        p.rts.mSaveVisMap = false;
        p.saved.mEnemies[other] = 1;
        world.set_player(PlayerId::from_index(id as usize).unwrap(), p);
        teams_ffi::set_team_in(&mut world, id as usize - 1, &[id]);
    }
    let manager = world.scenario_mut().new_manager();
    let id = world.scenario_mut().new_element(Effects);
    world.scenario_mut().manager_mut(manager).unwrap().lists.list_mut(Effects).push(id);
    let mut victory = OfflineVictory {
        manager,
        enabled: false,
        cinematic: false,
        scenario: true,
        local: PlayerId::new(1),
        wonders: 0,
    };
    let owner = WorldStore::new(world);
    let issue = |v: &mut OfflineVictory, source, target, stance| {
        owner.update(|w| {
            let e = &mut w.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().mFields;
            e.mType = 2;
            e.mPlayerAction = 3;
            e.mPlayer = source;
            e.mDiplomacyPlayer = target;
            e.mDiplomacy = stance;
        });
        owner.update(|sim_world| apply_offline(&owner, v, id, false, &mut 0., sim_world))
    };
    let seed = owner.shared().random.seed();
    assert_eq!(issue(&mut victory, 6, 6, 3), Err(EffectError::Unsupported { kind: 2, action: 3 }));
    assert_eq!(owner.shared().random.seed(), seed);
    for (source, target, stance, teams) in [(7, 8, 0, 2), (8, 7, 0, 1), (7, 8, 2, 2)] {
        issue(&mut victory, source, target, stance).unwrap();
        use ee_sim::world::outputs::{Output, ScenarioNotice};
        assert_eq!(
            owner.update(World::take_outputs),
            Some(vec![Output::ScenarioNotice(ScenarioNotice::RedrawMinimap)])
        );
        issue(&mut victory, source, target, stance).unwrap();
        assert_eq!(owner.update(World::take_outputs), None);
        owner.inspect(|w| {
            let p = w.player(PlayerId::new((source - 6) as u8).unwrap()).unwrap();
            assert_eq!(p.saved.mEnemies[(target - 6) as usize], stance);
            assert_eq!(teams_ffi::count_in(w), teams);
        });
    }
}

#[test]
fn campaign_dialogue_rearms_the_cinematic_exit_until_the_local_message_is_complete() {
    use ee_sim::{
        ids::SavedUnitId,
        scenario::{
            lists::ScenarioElementKind::{Conditions, Objects},
            round::{OfflineInputs, OfflineRound},
        },
        units::{game_over::OfflineVictory, kinds::EE_OBJECT_COMPLEX_UNIT},
        world::{Unit, WorldView},
    };
    let mut world = World::new();
    let slot = PlayerId::new(1).unwrap();
    let saved = SavedUnitId::from_parts(slot, 5).raw();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mUnitID = saved;
    unit.rts.mPlayer = Some(slot);
    unit.unit.mHitPoints = 20;
    let (key, handle) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    player.rts.mObserverMode = false;
    player.kind.mKind = EeUnitsPlayerKindTag::Human;
    player.buckets[5].first = handle as usize;
    player.buckets[5].count = 1;
    world.set_player(slot, player);
    world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.5, ..world.shared.clock.saved() });
    let store = world.scenario_mut();
    let id = store.new_manager();
    let speaker = store.new_element(Objects);
    let object = store.element_mut(speaker).unwrap().as_object_mut().unwrap();
    object.mFields.mL64 = 42;
    object.mUnits.items.push(saved);
    // The player-condition ID overlaps the object ID, but an object count
    // token does not require this condition's population settings.
    let condition = store.new_element(Conditions);
    let c = &mut store.element_mut(condition).unwrap().as_condition_mut().unwrap().mFields;
    c.mID = 42;
    c.mType = 2;
    c.mAttribute = 8;
    c.mPlayer = 7;
    let text = store.new_element(Effects);
    let edit = store.element_mut(text).unwrap().as_effect_mut().unwrap();
    edit.mFields.mType = 4;
    edit.mFields.mMediaAction = 1;
    edit.mFields.mTextObject = 0;
    edit.mFields.mIsClearText = false;
    edit.mDescription.assign_bytes(b"Guard the river.");
    let line = store.new_element(Effects);
    let dialogue = store.element_mut(line).unwrap().as_effect_mut().unwrap();
    dialogue.mFields.mType = 4;
    dialogue.mFields.mMediaAction = 2;
    dialogue.mFields.mMessagePlayer = 7;
    dialogue.mFields.mObject = 0;
    dialogue.mFields.mDuration = 3;
    dialogue.mFields.mIntValue1 = 4;
    dialogue.mMessage.assign_bytes(b"Scouts: /#OC0042.");
    dialogue.mFileName.assign_bytes(b"river.wav");
    let exit = store.new_element(Effects);
    let end = store.element_mut(exit).unwrap().as_effect_mut().unwrap();
    end.mFields.mType = 5;
    end.mFields.mGameAction = 5;
    let daylight = store.new_element(Effects);
    let day = store.element_mut(daylight).unwrap().as_effect_mut().unwrap();
    day.mFields.mType = 5;
    day.mFields.mGameAction = 0;
    day.mFields.mDaylightHour = 12;
    let manager = store.manager_mut(id).unwrap();
    manager.lists.list_mut(Objects).push(speaker);
    manager.lists.list_mut(Conditions).push(condition);
    manager.lists.list_mut(Effects).extend([text, line, exit, daylight]);
    for index in 0..3 {
        manager.timed.add(index, 500, true);
    }
    manager.timed.add(3, 500, false);
    let victory =
        OfflineVictory { manager: id, enabled: false, cinematic: true, scenario: true, local: Some(slot), wonders: 0 };
    let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. };
    let owner = WorldStore::new(world);
    let inputs = OfflineInputs { sound_prefix: b"mission_", ..Default::default() };
    assert_eq!(owner.update(|sim_world| round.run_with_inputs(&owner, inputs, sim_world)), Ok(0));
    assert!(round.victory.cinematic);
    owner.inspect(|w| {
        assert!(WorldView::from_world(w).is_none());
        let m = w.scenario().manager(id).unwrap();
        assert_eq!(m.media_strings.mHints.bytes(), b"\nGuard the river.");
        assert_eq!(m.messages.items.len(), 1);
        let msg = &m.messages.items[0];
        assert_eq!(msg.mText.bytes(), b"Scouts: 1.");
        assert_eq!(msg.mSound.bytes(), b"mission_river.wav");
        assert!(msg.mFields.mIsCinematic);
        assert_eq!((msg.mFields.mUnitID, msg.mFields.mScrollSpeed, msg.mFields.mDuration), (saved, 4, 3000));
        assert_eq!(m.timed.entries.len(), 2);
        assert!(!m.timed.entries[0].mHasRun);
    });
    assert_eq!(owner.update(|sim_world| round.run(&owner, sim_world)), Ok(0));
    assert!(round.victory.cinematic);
    owner.update(|w| {
        let dialog = w.scenario().manager(id).unwrap().fields.mShowingDialog.unwrap();
        assert!(round.complete_dialog(w, dialog, false));
    });
    assert_eq!(owner.update(|sim_world| round.run(&owner, sim_world)), Ok(0));
    assert!(!round.victory.cinematic);
    let outputs = owner.update(World::take_outputs).unwrap();
    use ee_sim::world::outputs::{
        CinematicCue::*,
        Output::{Cinematic, ScenarioFade, ScenarioNotice as Notice},
        ScenarioNotice::{BlinkBriefing, PrepareBriefing},
    };
    assert!(outputs.starts_with(&[Notice(PrepareBriefing), Notice(BlinkBriefing)]));
    assert!(outputs.ends_with(&[
        Cinematic(AudioLatency(100)),
        Cinematic(HideMessages),
        Cinematic(Letterbox { enabled: false, duration_ms: 3000 }),
        Cinematic(RestoreControls),
        ScenarioFade { visible: true, duration_ms: 0 },
        Cinematic(StopOneShots),
    ]));
    assert_eq!(round.time_of_day, 0.);
    owner.inspect(|w| {
        let m = w.scenario().manager(id).unwrap();
        assert_eq!(m.timed.entries.len(), 1);
        assert_eq!((m.timed.entries[0].mEffectIndex, m.timed.entries[0].mTime), (3, 5000));
    });
    for _ in 0..7 {
        assert_eq!(owner.update(|sim_world| round.run(&owner, sim_world)), Ok(0));
    }
    assert_eq!(round.time_of_day, 0.25);
}

#[test]
fn saved_startup_arms_empty_managers_and_replays_only_pending_effects_once() {
    use ee_sim::world::game_hooks::{Access, GameWorld};
    use ee_sim::{
        save_versions::LoadSource,
        scenario::{
            round::OfflineRound,
            stream::{manager_load_bytes, manager_save_bytes, new_offline_manager},
        },
        units::game_over::OfflineVictory,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Session {
        store: WorldStore,
        accesses: AtomicUsize,
    }
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            self.accesses.fetch_add(1, Ordering::Relaxed);
            Access::Standalone(&self.store)
        }
    }

    for (with_pending, weather) in [(false, false), (true, false), (true, true)] {
        let mut original = World::new();
        let store = original.scenario_mut();
        let id = new_offline_manager(store);
        for (kind, hour) in [(Effects, 12), (Pending, 0)] {
            if kind == Pending && !with_pending {
                continue;
            }
            let entry = store.new_element(kind);
            let fields = &mut store.element_mut(entry).unwrap().as_effect_mut().unwrap().mFields;
            fields.mType = 5;
            fields.mGameAction = 0;
            fields.mDaylightHour = hour;
            store.manager_mut(id).unwrap().lists.list_mut(kind).push(entry);
        }
        if weather {
            let entry = store.new_element(Pending);
            let fields = &mut store.element_mut(entry).unwrap().as_effect_mut().unwrap().mFields;
            fields.mType = 5;
            fields.mGameAction = 6;
            fields.mIsOn = false;
            store.manager_mut(id).unwrap().lists.list_mut(Pending).push(entry);
        }
        let saved = store.manager_mut(id).unwrap();
        saved.fields.mTime = 1234.;
        saved.fields.mTriggerTimer = 127.;
        saved.timed.add(1, 1500, false);
        let bytes = manager_save_bytes(store, id).unwrap();
        let mut restored = World::new();
        let manager = manager_load_bytes(restored.scenario_mut(), &bytes, LoadSource::SavedGame).unwrap();
        let victory =
            OfflineVictory { manager, enabled: true, cinematic: false, scenario: true, local: None, wonders: 1 };
        let mut round = OfflineRound { victory, difficulty: 1, speed: 1., time_of_day: 0.5 };
        restored.storms.install_manager(1);
        let owner = Session { store: WorldStore::new(restored), accesses: AtomicUsize::new(0) };
        support_session::update(&owner, |sim_world| round.start_saved(&owner, Default::default(), sim_world).unwrap());
        // One session admission and one edit, including both empty media
        // passes and any pending daylight change. A weather projection
        // releases the borrow before the replay cursor can finish.
        assert_eq!(owner.accesses.load(Ordering::Relaxed), 2 + usize::from(weather));
        assert_eq!(round.time_of_day, if with_pending { 0.75 } else { 0.5 });
        owner.store.update(|world| {
            assert_eq!(world.storms.enabled_manager(), (!weather).then_some(1));
            let state = world.scenario_mut().manager_mut(manager).unwrap();
            assert_eq!((state.fields.mTime, state.fields.mTriggerTimer), (1234., TRIGGER_INTERVAL));
            assert!(!state.fields.mB234);
            assert_eq!(state.lists.list(Pending).len(), usize::from(with_pending) + usize::from(weather));
            assert_eq!(state.timed.entries[0].mTime, 1500);
            state.fields.mTriggerTimer = 4.;
        });
        round.time_of_day = 0.125;
        support_session::update(&owner, |sim_world| round.start_saved(&owner, Default::default(), sim_world).unwrap());
        assert_eq!(round.time_of_day, 0.125);
        assert_eq!(owner.store.inspect(|w| w.scenario().manager(manager).unwrap().fields.mTriggerTimer), 4.);
    }
}

#[test]
fn a_weather_projection_can_replace_the_next_timed_cycle_change() {
    use ee_sim::world::{
        game_hooks::{Access, GameWorld, OutputBatch, OutputSink},
        outputs::Output,
    };

    struct Session {
        store: WorldStore,
        next: ee_sim::ids::ScenarioElementId,
    }

    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected { store: &self.store, sink: self }
        }
    }

    impl OutputSink for Session {
        fn deliver(&self, batch: OutputBatch<'_>) {
            self.store.update(|world| self.deliver_in(batch, world))
        }
        fn deliver_in(&self, batch: OutputBatch<'_>, world: &mut ee_sim::World) {
            let [Output::ScenarioWeather(change)] = batch.records() else { panic!("expected one weather change") };
            assert!(!change.enabled);
            {
                assert_eq!(world.storms.enabled_manager(), None);
                assert!(world.saved_physics().mTimeOfDayRuns);
                let next = world.scenario_mut().element_mut(self.next).unwrap().as_effect_mut().unwrap();
                next.mFields.mCycleTime = 1;
            }
        }
    }

    let mut header = Box::<Header>::default();
    let mut world = World::new();
    let mut human = Box::<Player>::default();
    human.rts.mPlayerID = 1;
    human.rts.mObserverMode = false;
    human.kind.mKind = EeUnitsPlayerKindTag::Human;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = std::ptr::from_mut(human.as_mut()).cast();
    world.set_player(PlayerId::new(1).unwrap(), human);
    world.storms.install_manager(1);
    world.publish_clock();
    let store = world.scenario_mut();
    let id = store.new_manager();
    header.fields.mScenarioManager = std::ptr::with_exposed_provenance_mut(id.to_raw() as usize);
    let [_, _, next] = [(1, 1), (6, 0), (1, 0)].map(|(action, cycle)| {
        let effect = store.new_element(Effects);
        let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
        fields.mType = 5;
        fields.mGameAction = action;
        fields.mIsOn = false;
        fields.mCycleTime = cycle;
        let manager = store.manager_mut(id).unwrap();
        let index = manager.lists.list(Effects).len();
        manager.lists.list_mut(Effects).push(effect);
        manager.timed.entries.push(EeScenarioTimedEntry {
            mEffectIndex: index as u32,
            mTime: 100,
            ..Default::default()
        });
        effect
    });
    store.manager_mut(id).unwrap().fields.mTriggerTimer = TRIGGER_INTERVAL;
    let publication = publish(&mut world, &header);
    let owner = Session { store: WorldStore::new(world), next };
    let read = WorldRead::from_store(&owner.store, &publication);
    let shared = owner.store.shared();
    support_session::update(&owner, |sim_world| {
        run_offline_round(id, 1, read.view().unwrap(), &owner, &shared, 1., 0.1, sim_world)
    });
    assert!(shared.clock.saved().mTimeOfDayRuns);
    owner.store.inspect(|world| {
        assert!(world.scenario().manager(id).unwrap().timed.entries.is_empty());
        let effect = world.scenario().element(next).unwrap().as_effect().unwrap();
        assert_eq!(effect.mFields.mCycleTime, 1);
    });
}

#[path = "support/session.rs"]
mod support_session;

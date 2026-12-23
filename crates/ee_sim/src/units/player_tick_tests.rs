use super::*;
use crate::ids::{PlayerHandle, PlayerId, UnitHandle, UnitId};
use crate::world::Player;
use crate::World;

fn install(world: &mut World, index: u8) -> u64 {
    let mut player = Box::new(Player::new());
    player.lists = Some(Box::default());
    let handle = world.name_player(&mut player);
    world.set_player(PlayerId::new(index).unwrap(), player);
    init_groups(world, handle.raw_u64());
    handle.raw_u64()
}

fn init_groups(world: &mut World, player: u64) {
    use crate::world::group::{Group, GroupKind};
    let mut group = |kind| {
        world.groups_mut().alloc(Group { player: PlayerHandle::from_u64(player), kind, ..Default::default() }).to_raw()
            as usize
    };
    let active = crate::ids::GroupId::from_raw(group(GroupKind::Selected) as u64);
    let selected = crate::ids::GroupId::from_raw(group(GroupKind::Selected) as u64);
    let hot_keys = std::array::from_fn(|_| crate::ids::GroupId::from_raw(group(GroupKind::Saved) as u64));
    let p = world.player_by_handle_mut(player).unwrap();
    p.objects.mActiveGroup = active;
    p.objects.mSelectedGroup = selected;
    p.objects.mGroups = hot_keys;
    p.group_lists = Some(Default::default());
    p.lists.get_or_insert_default();
}

#[test]
fn tick_keeps_the_original_group_list_but_observes_members_changed_during_removal() {
    use super::super::group_obj::{new_active_group, GroupAction};
    let mut world = World::new();
    let player = install(&mut world, 1);
    let first = new_active_group(&mut world, PlayerHandle::from_u64(player));
    let later = new_active_group(&mut world, PlayerHandle::from_u64(player));
    let added = new_active_group(&mut world, PlayerHandle::from_u64(player));
    let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.groups_mut().get_mut(first).unwrap().units.push(UnitHandle::from_u64(unit).unwrap());
    world.player_by_handle_mut(player).unwrap().group_lists.as_mut().unwrap().running = vec![first, later];
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    assert!(matches!(sweep.advance(&mut world,PlayerResume::Start),
        Some((_,PlayerAction::Group(GroupAction::Remove{group,unit:u}))) if group==first && u==UnitHandle::from_u64(unit).unwrap()));
    world.groups_mut().get_mut(first).unwrap().units.clear();
    world.player_by_handle_mut(player).unwrap().group_lists.as_mut().unwrap().running = vec![added];
    for expected in [first, later] {
        assert!(matches!(sweep.advance(&mut world,PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap())),
            Some((_,PlayerAction::Group(GroupAction::Finish{group,goal:None}))) if group==expected));
    }
    assert!(matches!(
        sweep.advance(&mut world, PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap())),
        Some((_, PlayerAction::Traffic(None)))
    ));
}

#[test]
fn selected_view_is_checked_again_after_unview() {
    use super::super::player_objects::RtsUnitHandle;
    let mut world = World::new();
    let player = install(&mut world, 1);
    let (_, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.player_by_handle_mut(player).unwrap().objects.mViewedUnit = RtsUnitHandle::from_raw(handle as usize);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    assert!(matches!(sweep.advance(&mut world, PlayerResume::Start), Some((_, PlayerAction::Unview))));
    let pl = world.player_by_handle_mut(player).unwrap();
    pl.objects.mViewedUnit = RtsUnitHandle::from_raw(0);
    pl.objects.mSelectedViewedUnit = RtsUnitHandle::from_raw(handle as usize);
    assert!(matches!(
        sweep.advance(&mut world, PlayerResume::Unviewed(PlayerHandle::from_u64(player).unwrap())),
        Some((_, PlayerAction::Unselect))
    ));
    assert!(matches!(
        sweep.advance(&mut world, PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap())),
        Some((_, PlayerAction::Traffic(None)))
    ));
}

#[test]
fn timers_finish_before_the_next_live_slot_is_captured() {
    let sim_world = &mut crate::World::new();
    let (mut world, player) = queued(&[(4, 0.0, vec![1])]);
    init_groups(&mut world, player);
    let old = install(&mut world, 3);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    assert!(
        matches!(sweep.advance(&mut world,PlayerResume::Start),Some((p,PlayerAction::Traffic(None))) if p==PlayerHandle::from_u64(player).unwrap())
    );
    // An earlier output may replace the following player before we
    // advance the queue. Only this boundary should suspend the walk.
    world.improvement_rejected(vec![1]);
    let Some((_, PlayerAction::Timer(timer @ TimerAction::Advance(4)))) =
        sweep.advance(&mut world, PlayerResume::Events(PlayerHandle::from_u64(player).unwrap()))
    else {
        panic!("expected output boundary")
    };
    assert_eq!(world.take_outputs().unwrap().len(), 1);
    let replacement = install(&mut world, 3);
    assert_ne!(old, replacement);
    let after = PlayerResume::Timers(
        PlayerHandle::from_u64(player).unwrap(),
        timer.deliver(
            &crate::world::game_hooks::TestOwner(Default::default()),
            PlayerHandle::from_u64(player).unwrap(),
            sim_world,
        ),
    );
    assert!(
        matches!(sweep.advance(&mut world,after),Some((p,PlayerAction::Traffic(None))) if p==PlayerHandle::from_u64(replacement).unwrap())
    );
    assert!(world.player_by_handle(player).unwrap().fields.mQueued.map.is_empty());
    assert!(sweep
        .advance(&mut world, PlayerResume::Timers(PlayerHandle::from_u64(replacement).unwrap(), Resume::Start))
        .is_none());
}

#[test]
fn herds_skip_missing_and_inactive_slots_and_recheck_after_update() {
    use super::super::player_lists::PlayerList;
    for (before, after) in [(0, 0xb), (0xb, 0)] {
        let mut world = World::new();
        let player = install(&mut world, 1);
        let mut herd = |next, active, state| {
            let (_, handle) = world.areas_mut().alloc_herd(9);
            let fields = world.areas_mut().herd_fields_mut(handle).unwrap();
            fields.mNextUpdateTime = next;
            fields.mIsActive = active;
            fields.mState = state;
            fields.mLists.units.push(17);
            handle
        };
        let due = herd(TICK.game_time, true, before);
        let ended = herd(TICK.game_time + 1, true, 0xb);
        let inactive = herd(0, false, 0);
        let replacement = herd(0, true, after);
        world.unit_ids.register(17, 91);
        world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Herds] =
            vec![due.raw_u64(), ended.raw_u64(), inactive.raw_u64(), 0];
        let mut sweep = PlayerSweep::new(TICK, None, &world);
        let Some((_, PlayerAction::KillHerd { index, members })) =
            sweep.advance(&mut world, PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap()))
        else {
            panic!("ended herd")
        };
        assert_eq!(index, 1);
        assert_eq!(members, [91]);
        let Some((_, PlayerAction::UpdateHerd { index, herd })) = sweep
            .advance(&mut world, PlayerResume::HerdKilled { player: PlayerHandle::from_u64(player).unwrap(), index })
        else {
            panic!("due herd")
        };
        assert_eq!(index, 0);
        let write = herd.tick(|handle, fields, _, _| {
            assert_eq!(handle, Some(due));
            fields.mBirthTimer = 4321;
            world.areas_mut().herd_fields_mut(due).unwrap().mNumYoung = 2;
        });
        assert_ne!(world.areas().herd_fields(due).unwrap().mBirthTimer, 4321);
        world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Herds][0] =
            replacement.raw_u64();
        let action = sweep
            .advance(
                &mut world,
                PlayerResume::HerdUpdated { player: PlayerHandle::from_u64(player).unwrap(), index, write },
            )
            .unwrap()
            .1;
        let fields = world.areas().herd_fields(due).unwrap();
        assert_eq!((fields.mBirthTimer, fields.mNumYoung), (4321, 2));
        assert_ne!(world.areas().herd_fields(replacement).unwrap().mBirthTimer, 4321);
        if after == 0xb {
            assert!(matches!(action, PlayerAction::KillHerd { index: 0, .. }));
        } else {
            assert!(matches!(action, PlayerAction::Traffic(None)));
        }
    }
}

const TICK: PlayerTick = PlayerTick { game_time: 500, tick_ms: 100, elapsed: 1.0 };

fn queued(entries: &[(u32, f32, Vec<u32>)]) -> (World, u64) {
    let mut world = World::new();
    let mut p = Box::new(Player::new());
    for (k, t, list) in entries {
        p.fields.mQueued.map.insert(*k, (*t, list.clone()));
    }
    let handle = world.name_player(&mut p);
    world.set_player(PlayerId::new(1).unwrap(), p);
    (world, handle.raw_u64())
}

#[test]
fn retained_standalone_outputs_do_not_restart_the_same_timer() {
    let sim_world = &mut crate::World::new();
    let (mut world, player) = queued(&[(1, 3., vec![1]), (2, 0., vec![]), (3, 0., vec![]), (4, 0.5, vec![7])]);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    world.improvement_rejected(vec![7]);
    let Some((_, PlayerAction::Timer(timer @ TimerAction::Advance(2)))) =
        sweep.advance(&mut world, PlayerResume::Timers(PlayerHandle::from_u64(player).unwrap(), Resume::Start))
    else {
        panic!("missing output boundary")
    };
    let next = timer.deliver(
        &crate::world::game_hooks::TestOwner(Default::default()),
        PlayerHandle::from_u64(player).unwrap(),
        sim_world,
    );
    let result = sweep.advance(&mut world, PlayerResume::Timers(PlayerHandle::from_u64(player).unwrap(), next));
    assert!(matches!(result, Some((_, PlayerAction::Timer(TimerAction::Apply { key: 4, improvement: 7 })))));
    assert_eq!(world.player_by_handle(player).unwrap().fields.mQueued.map[&1].0, 2.);
    assert_eq!(world.take_outputs().unwrap().len(), 1);
}

#[test]
fn advancement_drains_unstartable_entries_before_the_next_expired_order() {
    let (mut world, player) = queued(&[(1, 3., vec![1]), (2, 0., vec![]), (3, 0., vec![1]), (4, 0.5, vec![7])]);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    let result =
        sweep.advance(&mut world, PlayerResume::Timers(PlayerHandle::from_u64(player).unwrap(), Resume::Start));
    assert!(matches!(result, Some((_, PlayerAction::Timer(TimerAction::Apply { key: 4, improvement: 7 })))));
    let entries = &world.player_by_handle(player).unwrap().fields.mQueued.map;
    assert_eq!(entries[&1].0, 2.);
    assert!(!entries.contains_key(&2) && !entries.contains_key(&3));
    assert_eq!(entries[&4].0, -0.5);
}

#[test]
fn queued_timers_count_down_apply_and_erase() {
    let (mut w, p) = queued(&[(3, 2.0, vec![7, 8]), (5, 0.5, vec![9]), (6, 0.0, vec![]), (9, 0.0, vec![4])]);
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Start),
        Some(TimerAction::Apply { key: 5, improvement: 9 })
    ));
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Applied(5)),
        Some(TimerAction::Advance(5))
    ));
    assert_eq!(w.player_by_handle(p).unwrap().fields.mQueued.map[&5], (0.0, vec![]));
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Advanced { key: 5, remove: true }),
        Some(TimerAction::Advance(6))
    ));
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Advanced { key: 6, remove: true }),
        Some(TimerAction::Advance(9))
    ));
    w.player_by_handle_mut(p).unwrap().fields.mQueued.map.get_mut(&9).unwrap().0 = 30.0;
    assert!(TICK
        .timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Advanced { key: 9, remove: false })
        .is_none());
    let queue = &w.player_by_handle(p).unwrap().fields.mQueued.map;
    assert_eq!(queue.len(), 2);
    assert_eq!(queue[&3], (1.0, vec![7, 8]));
    assert_eq!(queue[&9], (30.0, vec![4]));
}

#[test]
fn queued_timers_resume_after_the_callback_with_current_keys_and_build_mode() {
    let (mut w, p) = queued(&[(1, 10.0, vec![1]), (2, 1.0, vec![2]), (4, 10.0, vec![4])]);
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Start),
        Some(TimerAction::Apply { key: 2, improvement: 2 })
    ));
    let fields = &mut w.player_by_handle_mut(p).unwrap().fields;
    fields.mQueued.map.insert(3, (1.0, vec![5]));
    fields.mInstantBuild = true;
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Applied(2)),
        Some(TimerAction::Advance(2))
    ));
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Advanced { key: 2, remove: true }),
        Some(TimerAction::Apply { key: 3, improvement: 5 })
    ));
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Applied(3)),
        Some(TimerAction::Advance(3))
    ));
    assert!(TICK
        .timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Advanced { key: 3, remove: true })
        .is_none());
    let queue = &w.player_by_handle(p).unwrap().fields.mQueued.map;
    assert_eq!(queue[&1].0, 9.0);
    assert_eq!(queue[&4].0, 1.0);
    assert!(matches!(
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Start),
        Some(TimerAction::Apply { key: 4, improvement: 4 })
    ));
}

fn healing(amount: i32) -> (World, u64, [UnitId; 4]) {
    use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
    use crate::ids::{ClassId, StatsHandle};
    use crate::units::player_objects::{UnitPtrHandle, UnitSetHandle};
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Unit, UnitClass};
    use ee_data::world_constants::EEWorldConstant as W;
    let (mut w, p) = queued(&[]);
    let mut data = ee_data::tables::SimulationData::default();
    let a = W::kWorldWonderHealAmount as usize;
    let step = W::kWorldWonderHealEpochStep as usize;
    let f = W::kWorldWonderHealEpochFactor as usize;
    data.world_entries.resize(a.max(step).max(f) + 1, Default::default());
    data.world_entries[a].mLongValue = amount;
    data.world_entries[step].mLongValue = 3;
    data.world_entries[f].mFloatValue = 0.5;
    w.install_data(data.into());
    ReplaceSets(&[DbUnitSet { mID: 1, mUnitTypes: [1, 0, 0, 0, 0, 0, 0, 0], ..Default::default() }]).apply_in(&mut w);
    for ty in [1u16, 2] {
        let mut class = UnitClass::new();
        class.fields.mUnitType = u32::from(ty);
        w.unit_classes_mut().insert(ClassId::new(ty), class);
    }
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 50;
    let stats = StatsHandle::from_u64(w.register_upgrade(stats));
    let ids = [(5, 1), (45, 1), (0, 1), (5, 2)].map(|(hp, ty)| {
        let mut u = Box::new(Unit::new(true));
        u.unit.mHitPoints = hp;
        u.unit.mUnitClass = Some(ClassId::new(ty));
        u.unit.mStats = stats;
        w.units_mut().insert(u, false).0
    });
    for pair in ids.windows(2) {
        w.units_mut().get_mut(pair[0]).unwrap().rts.mNext = Some(pair[1]);
    }
    let head = w.units().handle_of(ids[0]).unwrap();
    let player = w.player_by_handle_mut(p).unwrap();
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(head as usize);
    player.objects.mHealedUnitSet = UnitSetHandle::from_raw(1);
    player.fields.mHealsUnits = true;
    player.saved.mHealTimer = 50.0;
    (w, p, ids)
}

#[test]
fn healing_uses_the_issuing_world_and_caps_only_living_set_members() {
    let (mut w, p, ids) = healing(20);
    let (mut other, q, others) = healing(2);
    assert!(TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Start).is_none());
    assert_eq!(ids.map(|id| w.units().get(id).unwrap().unit.mHitPoints), [25, 50, 0, 5]);
    assert_eq!(w.player_by_handle(p).unwrap().saved.mHealTimer, EE_UNITS_PLAYER_HEAL_INTERVAL);
    assert_eq!(other.player_by_handle(q).unwrap().saved.mHealTimer, 50.0);
    assert!(TICK.timers(&mut other, PlayerHandle::from_u64(q).unwrap(), Resume::Start).is_none());
    assert_eq!(others.map(|id| other.units().get(id).unwrap().unit.mHitPoints), [7, 47, 0, 5]);
}

#[test]
fn selection_refresh_breaks_the_borrow_and_resumes_from_the_changed_link() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut header = FakeWorld::default();
    let (mut w, p, ids) = healing(20);
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = p as usize;
    GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let member = w.units().handle_of(ids[0]).unwrap();
    let group = w.groups_mut().alloc(Default::default());
    w.groups_mut().get_mut(group).unwrap().units.push(UnitHandle::from_u64(member).unwrap());
    w.player_by_handle_mut(p).unwrap().objects.mSelectedGroup = Some(group);
    let u = w.units_mut().get_mut(ids[0]).unwrap();
    u.rts.mPlayer = PlayerId::new(1);
    u.unit.mComplexUnit = Some(ids[0]);
    u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(1);
    let retained = std::sync::Arc::strong_count(&w.shared);
    let Some(TimerAction::Refresh { notice, unit, heal }) =
        TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Start)
    else {
        panic!("missing refresh")
    };
    assert_eq!(std::sync::Arc::strong_count(&w.shared), retained);
    notice.deliver(&mut w);
    assert!(matches!(
        w.take_outputs().unwrap()[..],
        [crate::world::outputs::Output::Ui(crate::world::ui_posts::UiPost::IconBar)]
    ));
    assert_eq!(w.player_by_handle(p).unwrap().saved.mHealTimer, 50.0);
    w.units_mut().get_mut(unit).unwrap().rts.mNext = Some(ids[2]);
    assert!(TICK.timers(&mut w, PlayerHandle::from_u64(p).unwrap(), Resume::Refreshed { unit, heal }).is_none());
    assert_eq!(ids.map(|id| w.units().get(id).unwrap().unit.mHitPoints), [25, 45, 0, 5]);
    assert_eq!(w.player_by_handle(p).unwrap().saved.mHealTimer, EE_UNITS_PLAYER_HEAL_INTERVAL);
}

#[test]
fn the_heal_amount_truncates_its_float_product() {
    assert_eq!(heal_amount(10, 7, 3, 0.5), 20);
    assert_eq!(heal_amount(10, 2, 3, 0.5), 10);
    assert_eq!(heal_amount(7, 5, 1, 0.33), 7 + 11);
    assert_eq!(truncate(f32::NAN), i32::MIN);
    assert_eq!(truncate(3e9), i32::MIN);
    assert_eq!(truncate(-2.9), -2);
}

#[test]
fn reset_sets_the_records_fields_in_two_parts() {
    let mut r = EeUnitsPlayerSaved {
        mResourceCaps: [9; 7],
        mTributes: [3; 10],
        mResourceTrade: [4; 5],
        mInsuranceRefunds: [5; 5],
        mNumVitalBuildings: 2,
        mChatType: 3,
        mFreeUnitInterval: 6,
        mHealTimer: 9.0,
        ..Default::default()
    };
    reset(&mut r, 2);
    assert_eq!(r.mResourceCaps, [0; 7], "all seven (0 and 1 too: the checksum sums them)");
    let mut enemies = [1; 17];
    enemies[2] = 0;
    assert_eq!(r.mEnemies, enemies);
    assert_eq!((r.mChatType, r.mFreeUnitInterval, r.mHealTimer), (1, 1, 0.0));
    assert!(r.mSharedLOS && r.mSendChatMessage.iter().all(|&s| s));
    assert_eq!(r.mTributes, [0; 10]);
    assert_eq!((r.mResourceTrade, r.mNumVitalBuildings), ([4; 5], 2));
    reset_trade_and_buildings(&mut r);
    assert_eq!((r.mResourceTrade, r.mInsuranceRefunds, r.mNumVitalBuildings), ([0; 5], [0; 5], 0));
}

#[test]
fn healing_starts_only_after_installing_the_player() {
    let mut world = World::new();
    let mut p = Box::new(Player::new());
    p.fields.mHealsUnits = true;
    p.saved.mHealTimer = 500.0;
    let handle = world.register_unplaced_player(p);
    assert!(TICK.timers(&mut world, handle, Resume::Start).is_none());
    let id = PlayerId::new(2).unwrap();
    world.install_player_from_handle(id, handle);
    assert_eq!(world.player(id).unwrap().saved.mHealTimer, 500.0);
    assert!(TICK.timers(&mut world, handle, Resume::Start).is_none());
    assert_eq!(world.player(id).unwrap().saved.mHealTimer, 400.0);
    let negative = PlayerTick { tick_ms: -100, ..TICK };
    assert!(negative.timers(&mut world, handle, Resume::Start).is_none());
    assert_eq!(world.player(id).unwrap().saved.mHealTimer, 400.0);
    world.player_mut(id).unwrap().fields.mHealsUnits = false;
    assert!(TICK.timers(&mut world, handle, Resume::Start).is_none());
    assert_eq!(world.player(id).unwrap().saved.mHealTimer, 400.0);
}

#[test]
fn scheduling_begins_even_without_a_player() {
    let mut world = World::new();
    world.collision_settings.set_unit(2);
    world.update_order.reset(&[1, 2, 3]);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    assert!(sweep.advance(&mut world, PlayerResume::Start).is_none());
    assert_eq!(world.collision_period, 2);
    assert_eq!(world.tick_count(), 1);
}

#[test]
fn expired_sight_precedes_the_live_improvement_queue() {
    let sim_world = &mut crate::World::new();
    use super::super::player_events::EeUnitsPlayerEvent;
    let (mut world, player) = queued(&[(4, 0.0, vec![1])]);
    let events = world.player_by_handle_mut(player).unwrap().events.events.get_or_insert_with(Default::default);
    events
        .events
        .push_back((1, EeUnitsPlayerEvent { kind: 1, time: 10000.5, x: 3, y: 4, active: true, ..Default::default() }));
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    let Some((_, PlayerAction::Event(boundary))) =
        sweep.advance(&mut world, PlayerResume::Events(PlayerHandle::from_u64(player).unwrap()))
    else {
        panic!("sight expiration must interrupt the tick");
    };
    let live = world.player_by_handle_mut(player).unwrap();
    assert!(live.events.deferred.is_some());
    live.fields.mQueued.map.insert(2, (0.5, vec![7]));
    boundary.deliver(&crate::world::game_hooks::TestOwner(Default::default()), sim_world);
    assert!(matches!(
        sweep.advance(&mut world, PlayerResume::Events(PlayerHandle::from_u64(player).unwrap())),
        Some((_, PlayerAction::Timer(TimerAction::Apply { key: 2, improvement: 7 })))
    ));
    let events = &world.player_by_handle(player).unwrap().events;
    assert!(events.deferred.is_none());
    let (_, event) = events.events.as_ref().unwrap().events[0];
    assert!(!event.active);
    assert_eq!(event.time, 9999.5);
}

#[test]
fn growth_releases_parent_before_reading_the_next_young_member() {
    use super::super::player_lists::PlayerList;
    use crate::world::Unit;
    let mut world = World::new();
    let player = install(&mut world, 1);
    let mut data = ee_data::tables::SimulationData::default();
    data.animals
        .push((ee_data::tables::EeDataAnimalFields { mGrowthStep: 0.25, mGrowInterval: 50, ..Default::default() }, 0));
    world.install_data(std::sync::Arc::new(data));
    let (_, handle) = world.areas_mut().alloc_herd(9);
    let fields = world.areas_mut().herd_fields_mut(handle).unwrap();
    fields.mIsActive = true;
    fields.mNextUpdateTime = 0;
    fields.mNumYoung = 2;
    fields.mAnimal = 1;
    fields.mLists.units = vec![7, 8];
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Herds] = vec![handle.raw_u64()];
    let (parent, p) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (other, b) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let (child, a) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    world.units_mut().set_holders(parent, 1);
    world.units_mut().set_holders(child, 2);
    world.units_mut().get_mut(parent).unwrap().complex.mHeldUnits.push(Some(child));
    let cx = &mut world.units_mut().get_mut(child).unwrap().complex;
    cx.mGrowth = 0.75;
    cx.mGrowTime = 0;
    cx.mHolder = Some(parent);
    let cx = &mut world.units_mut().get_mut(other).unwrap().complex;
    cx.mGrowth = 0.25;
    cx.mGrowTime = 0;
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, b), (8, a)], false);
    let mut sweep = PlayerSweep::new(TICK, None, &world);
    let Some((_, PlayerAction::ReleaseGrowth { index, herd, release })) =
        sweep.advance(&mut world, PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap()))
    else {
        panic!("release parent")
    };
    assert_eq!(release.unit, crate::ids::UnitHandle::from_u64(p));
    assert_eq!(world.units().get(child).unwrap().reference_count, 1);
    let cx = &world.units().get(child).unwrap().complex;
    assert!(cx.mHolder.is_none());
    assert_eq!((cx.mGrowth, cx.mGrowTime), (1., 49));
    assert_eq!(world.units().get(other).unwrap().complex.mGrowth, 0.25);
    world.units_mut().get_mut(other).unwrap().complex.mGrowth = 0.5;
    let Some((_, PlayerAction::UpdateHerd { herd, .. })) = sweep
        .advance(&mut world, PlayerResume::Growing { player: PlayerHandle::from_u64(player).unwrap(), index, herd })
    else {
        panic!("finish growth")
    };
    assert_eq!(world.units().get(other).unwrap().complex.mGrowth, 0.75);
    let _ = herd.tick(|_, fields, _, _| assert_eq!(fields.mNumYoung, 1));
}

#[test]
fn installed_herd_growth_waits_for_the_simulation_deadline() {
    use super::super::player_lists::PlayerList;
    let mut world = World::new();
    world.configure_rate(16, 1., true);
    let player = install(&mut world, 1);
    let mut data = ee_data::tables::SimulationData::default();
    data.animals.push((
        ee_data::tables::EeDataAnimalFields { mGrowthStep: 0.125, mGrowInterval: 2000, ..Default::default() },
        0,
    ));
    world.install_data(std::sync::Arc::new(data));
    let (_, handle) = world.areas_mut().alloc_herd(9);
    let fields = world.areas_mut().herd_fields_mut(handle).unwrap();
    fields.mIsActive = true;
    fields.mNextUpdateTime = 0;
    fields.mNumYoung = 1;
    fields.mAnimal = 1;
    fields.mLists.units = vec![7];
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap()[PlayerList::Herds] = vec![handle.raw_u64()];
    let (child, raw) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(7, raw)], false);
    let cx = &mut world.units_mut().get_mut(child).unwrap().complex;
    cx.mGrowth = 0.5;
    cx.mGrowTime = 0;

    for (game_time, growth, deadline) in [(10000, 0.625, 12000), (11000, 0.625, 12000), (12000, 0.75, 14000)] {
        world.update_physics(|clock| clock.mGameTime = game_time as i32);
        let mut sweep = PlayerSweep::new(PlayerTick { game_time, ..TICK }, None, &world);
        assert!(matches!(
            sweep.advance(&mut world, PlayerResume::Validate(PlayerHandle::from_u64(player).unwrap())),
            Some((_, PlayerAction::UpdateHerd { .. }))
        ));
        let cx = &world.units().get(child).unwrap().complex;
        assert_eq!((cx.mGrowth, cx.mGrowTime), (growth, deadline));
    }
}

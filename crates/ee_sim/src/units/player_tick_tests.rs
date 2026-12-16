use super::*;
use crate::ids::{PlayerId, UnitId};
use crate::world::Player;
use crate::World;

#[derive(Default)]
struct Mock {
    herds: Vec<(u32, bool, u32)>,
    state_after_update: Option<u32>,
    game_time: u32,
    log: Vec<String>,
    viewed: [bool; 2],
}

impl PlayerTickHost for Mock {
    type Herd = usize;
    fn selected_view_alone(&self) -> bool {
        self.viewed[1]
    }
    fn begin_tick(&self) -> (bool, bool) {
        self.viewed.into()
    }
    fn unview(&mut self) {
        self.log.push("unview".into());
        self.viewed[1] = true;
    }
    fn unselect_viewed(&mut self) {
        self.log.push("unselect".into());
    }
    fn validate_groups(&mut self) {
        self.log.push("validate".into());
    }
    fn herd_count(&self) -> i32 {
        self.herds.len() as i32
    }
    fn game_time(&self) -> u32 {
        self.game_time
    }
    fn herd(&self, index: usize, time: Option<u32>) -> Option<HerdTick<Self::Herd>> {
        let &(next, active, state) = self.herds.get(index)?;
        Some(HerdTick {
            due: time.is_some_and(|t| next <= t && active).then_some(index),
            ended_members: (state == 0xb).then(|| vec![index as u64]),
        })
    }
    fn update_herd(&mut self, index: usize, time: u32) {
        self.log.push(format!("herd {index} update {time}"));
        if let Some(state) = self.state_after_update {
            self.herds[index].2 = state;
        }
    }
    fn kill_herd(&mut self, members: &[u64]) {
        let index = members[0];
        self.log.push(format!("herd {index} kill"));
    }
    fn update_air_traffic(&mut self) {
        self.log.push("air".into());
    }
    fn tick_events(&mut self) {
        assert_eq!(self.log.pop().as_deref(), Some("air"));
        self.log.push("air events".into());
    }
}

#[test]
fn selected_view_is_checked_after_reentrant_unview() {
    let mut m = Mock { viewed: [true, false], ..Default::default() };
    tick_before_timers(&mut m);
    assert_eq!(m.log, ["unview", "unselect", "validate", "air events"]);
    m.log.clear();
    m.viewed = [false, true];
    tick_before_timers(&mut m);
    assert_eq!(m.log, ["unselect", "validate", "air events"]);
}

#[test]
fn herd_end_is_checked_after_the_update() {
    for (before, after, killed) in [(0, 0xb, true), (0xb, 0, false)] {
        let mut m = Mock { herds: vec![(0, true, before)], state_after_update: Some(after), ..Default::default() };
        tick_before_timers(&mut m);
        assert_eq!(m.log.iter().any(|s| s == "herd 0 kill"), killed);
    }
}

#[test]
fn herds_update_when_due_and_end_in_state_0xb() {
    let mut m =
        Mock { herds: vec![(100, true, 0), (200, true, 0xb), (50, false, 0)], game_time: 150, ..Default::default() };
    tick_before_timers(&mut m);
    assert_eq!(m.log, vec!["validate", "herd 1 kill", "herd 0 update 150", "air events"]);
}

const TICK: PlayerTick = PlayerTick { game_time: 500, tick_ms: 100, elapsed: 1.0 };

fn queued(entries: &[(u32, f32, Vec<u32>)]) -> (World, u64) {
    let mut world = World::new();
    let mut p = Box::new(Player::new());
    for (k, t, list) in entries {
        p.fields.mQueued.map.insert(*k, (*t, list.clone()));
    }
    let handle = p.as_handle();
    world.set_player(PlayerId::new(1).unwrap(), p);
    (world, handle)
}

#[test]
fn queued_timers_count_down_apply_and_erase() {
    let (mut w, p) = queued(&[(3, 2.0, vec![7, 8]), (5, 0.5, vec![9]), (6, 0.0, vec![]), (9, 0.0, vec![4])]);
    assert!(matches!(TICK.timers(&mut w, p, Resume::Start), Some(TimerAction::Apply { key: 5, improvement: 9 })));
    assert!(matches!(TICK.timers(&mut w, p, Resume::Applied(5)), Some(TimerAction::Advance(5))));
    assert_eq!(w.player_by_handle(p).unwrap().fields.mQueued.map[&5], (0.0, vec![]));
    assert!(matches!(TICK.timers(&mut w, p, Resume::Advanced { key: 5, remove: true }), Some(TimerAction::Advance(6))));
    assert!(matches!(TICK.timers(&mut w, p, Resume::Advanced { key: 6, remove: true }), Some(TimerAction::Advance(9))));
    w.player_by_handle_mut(p).unwrap().fields.mQueued.map.get_mut(&9).unwrap().0 = 30.0;
    assert!(TICK.timers(&mut w, p, Resume::Advanced { key: 9, remove: false }).is_none());
    let queue = &w.player_by_handle(p).unwrap().fields.mQueued.map;
    assert_eq!(queue.len(), 2);
    assert_eq!(queue[&3], (1.0, vec![7, 8]));
    assert_eq!(queue[&9], (30.0, vec![4]));
}

#[test]
fn queued_timers_resume_after_the_callback_with_current_keys_and_build_mode() {
    let (mut w, p) = queued(&[(1, 10.0, vec![1]), (2, 1.0, vec![2]), (4, 10.0, vec![4])]);
    assert!(matches!(TICK.timers(&mut w, p, Resume::Start), Some(TimerAction::Apply { key: 2, improvement: 2 })));
    let fields = &mut w.player_by_handle_mut(p).unwrap().fields;
    fields.mQueued.map.insert(3, (1.0, vec![5]));
    fields.mInstantBuild = true;
    assert!(matches!(TICK.timers(&mut w, p, Resume::Applied(2)), Some(TimerAction::Advance(2))));
    assert!(matches!(
        TICK.timers(&mut w, p, Resume::Advanced { key: 2, remove: true }),
        Some(TimerAction::Apply { key: 3, improvement: 5 })
    ));
    assert!(matches!(TICK.timers(&mut w, p, Resume::Applied(3)), Some(TimerAction::Advance(3))));
    assert!(TICK.timers(&mut w, p, Resume::Advanced { key: 3, remove: true }).is_none());
    let queue = &w.player_by_handle(p).unwrap().fields.mQueued.map;
    assert_eq!(queue[&1].0, 9.0);
    assert_eq!(queue[&4].0, 1.0);
    assert!(matches!(TICK.timers(&mut w, p, Resume::Start), Some(TimerAction::Apply { key: 4, improvement: 4 })));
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
    assert!(TICK.timers(&mut w, p, Resume::Start).is_none());
    assert_eq!(ids.map(|id| w.units().get(id).unwrap().unit.mHitPoints), [25, 50, 0, 5]);
    assert_eq!(w.player_by_handle(p).unwrap().saved.mHealTimer, EE_UNITS_PLAYER_HEAL_INTERVAL);
    assert_eq!(other.player_by_handle(q).unwrap().saved.mHealTimer, 50.0);
    assert!(TICK.timers(&mut other, q, Resume::Start).is_none());
    assert_eq!(others.map(|id| other.units().get(id).unwrap().unit.mHitPoints), [7, 47, 0, 5]);
}

#[test]
fn selection_refresh_breaks_the_borrow_and_resumes_from_the_changed_link() {
    use crate::units::player_objects::SelectedGroupHandle;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut header = FakeWorld::default();
    let (mut w, p, ids) = healing(20);
    header.fields.mCurrentPlayer = 1;
    header.rts.mNumPlayers = 2;
    header.rts.mPlayers[1] = p as *mut _;
    GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let member = w.units().handle_of(ids[0]).unwrap();
    let group = w.groups_mut().alloc(Default::default());
    w.groups_mut().get_mut(group).unwrap().units.push(member);
    w.player_by_handle_mut(p).unwrap().objects.mSelectedGroup = SelectedGroupHandle::from_raw(group.to_raw() as usize);
    let u = w.units_mut().get_mut(ids[0]).unwrap();
    u.rts.mPlayer = PlayerId::new(1);
    u.unit.mComplexUnit = Some(ids[0]);
    u.rts.mTileNode = crate::ids::TileNodeHandle::from_u64(1);
    let Some(TimerAction::Refresh { owner, unit, heal }) = TICK.timers(&mut w, p, Resume::Start) else {
        panic!("missing refresh")
    };
    assert!(std::sync::Arc::ptr_eq(&owner, &w.shared));
    assert_eq!(w.player_by_handle(p).unwrap().saved.mHealTimer, 50.0);
    w.units_mut().get_mut(unit).unwrap().rts.mNext = Some(ids[2]);
    assert!(TICK.timers(&mut w, p, Resume::Refreshed { unit, heal }).is_none());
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
fn scheduling_begins_even_without_a_player_and_samples_the_first_view_before_callbacks() {
    use super::super::player::PlayerQuery;
    use super::super::player_objects::RtsUnitHandle;
    let mut w = crate::World::new();
    w.update_order.reset(&[1, 2, 3]);
    let empty = BeginTick { detection_unit: 2, game_time: 0, first: None };
    assert_eq!(empty.prepare(&mut w), None);
    assert_eq!(w.collision_period, 2);
    let (id, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mut pl = Box::new(crate::world::Player::new());
    pl.objects.mViewedUnit = RtsUnitHandle::from_raw(handle as usize);
    let player = w.register_unplaced_player(pl);
    let first = BeginTick { detection_unit: 1, game_time: 55, first: Some(player) }.prepare(&mut w);
    assert_eq!(w.collision_period, 3);
    assert_eq!(first, Some((player, (true, false))));
    w.units_mut().add_holder(id);
    assert_eq!(ViewedUnits::Begin(55).read(&w, player), (false, false));
}

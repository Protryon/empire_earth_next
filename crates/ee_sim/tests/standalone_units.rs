//! A preinstalled match owns the roster and the units. Only supported unit
//! properties and stable identities cross the checkpoint boundary.
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, StatsHandle, UnitId},
    units::{
        kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT},
        player_objects::UnitPtrHandle,
        tick_driver::offline::UnitArchive,
    },
    world::{Player, Unit, UnitClass, UnitClassUpgrade},
    World,
};

fn seat() -> PlayerId {
    PlayerId::new(2).unwrap()
}

fn installed(reverse: bool) -> (World, [UnitId; 2]) {
    roster(reverse, false)
}

fn roster(reverse: bool, complex: bool) -> (World, [UnitId; 2]) {
    let mut world = World::new();
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 2;
    let class_id = ClassId::new(5);
    let mut class = UnitClass::new();
    class.fields.mUnitType = 91;
    class.fields.mIsComplex = i32::from(complex);
    world.unit_classes_mut().insert(class_id, class);
    let mut stats = UnitClassUpgrade::new(Some(class_id));
    stats.fields.mMaxHitPoints = 100_000_000;
    let upgrade = StatsHandle::from_u64(world.register_upgrade(stats));
    let mut order = [1, 2];
    if reverse {
        order.reverse();
    }
    let mut keys = order.map(|seq| {
        let idle = complex && seq == 2;
        let mut u = Box::new(Unit::new(idle));
        u.rts.mObjectKind.mValue = if idle { EE_OBJECT_COMPLEX_UNIT } else { EE_OBJECT_UNIT };
        let id = SavedUnitId::from_parts(seat(), seq);
        u.rts.mUnitID = id.raw();
        u.rts.mPlayer = Some(seat());
        u.unit.mHitPoints = 10;
        if seq == 2 {
            u.unit.mUnitClass = Some(class_id);
            u.unit.mStats = upgrade;
        }
        let (key, h) = world.units_mut().insert(u, false);
        if idle {
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        }
        player.buckets[seq as usize].first = h as usize;
        player.buckets[seq as usize].count = 1;
        if seq == 2 {
            world.units_mut().register_saved_id(id, key);
        }
        key
    });
    if reverse {
        keys.reverse();
    }
    let [a, b] = keys;
    world.units_mut().get_mut(a).unwrap().rts.mNext = Some(b);
    world.units_mut().get_mut(b).unwrap().rts.mPrevious = Some(a);
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(world.units().handle_of(a).unwrap() as usize);
    player.objects.mLastUnit = UnitPtrHandle::from_raw(world.units().handle_of(b).unwrap() as usize);
    player.rts.mUnitCount = 2;
    world.set_player(seat(), player);
    (world, keys)
}

#[test]
fn properties_rebind_by_saved_id_without_moving_the_destination_roster() {
    let (mut source, [first, second]) = installed(false);
    source.units_mut().get_mut(first).unwrap().unit.mHitPoints = 7;
    let actor = source.units_mut().get_mut(second).unwrap();
    actor.rts.mTileX = 37;
    actor.rts.mTileY = 12;
    actor.rts.mIsValid = true;
    actor.unit.mHitPoints = 67_108_865;
    actor.unit.mResourceType = 4;
    actor.unit.mResourceAmount = 19;
    actor.physical_model.location.m[0][3] = 37.25;
    actor.physical_model.location.m[1][3] = 12.5;
    actor.physical_model.location.m[2][3] = -3.;
    actor.physical_model.scale = 1.5;
    actor.physical_model.frame = 55;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU1");
    let saved = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [a, b]) = installed(true);
    assert_ne!(second, b);
    let handle = target.units().handle_of(b);
    let stats = target.units().get(b).unwrap().unit.mStats;
    assert_ne!(stats, source.units().get(second).unwrap().unit.mStats);
    saved.restore(&mut target).unwrap();
    assert_eq!(target.units().get(a).unwrap().unit.mHitPoints, 7);
    let restored = target.units().get(b).unwrap();
    assert_eq!(restored.unit.mHitPoints, 67_108_865);
    assert_eq!(restored.rts.mPrevious, Some(a));
    assert_eq!(restored.unit.mStats, stats);
    assert_eq!(target.units().handle_of(b), handle);
    assert_eq!(restored.physical_model.location.m[2][3], -3.);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
}

#[test]
fn a_complete_classless_opponent_seat_can_resume_in_a_mixed_match() {
    let (mut world, [a, b]) = installed(false);
    world.units_mut().remove(b).unwrap();
    world.units_mut().get_mut(a).unwrap().rts.mNext = None;
    let player = world.player_mut(seat()).unwrap();
    player.objects.mLastUnit = player.objects.mFirstUnit;
    player.buckets[2] = Default::default();
    player.rts.mUnitCount = 0;
    let mut other = Box::new(Unit::new(true));
    other.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    other.rts.mPlayer = PlayerId::new(1);
    other.rts.mUnitID = 0x0100_0001;
    let key = world.units_mut().insert(other, false).0;
    assert!(UnitArchive::capture(&world).is_err());
    let bytes = UnitArchive::capture_player(&world, seat()).unwrap().encode().unwrap();
    let saved = UnitArchive::decode(&bytes).unwrap();
    assert_eq!(saved.player(), Some(seat()));
    world.units_mut().get_mut(a).unwrap().unit.mHitPoints = 1;
    world.units_mut().get_mut(key).unwrap().unit.mHitPoints = 80;
    saved.restore(&mut world).unwrap();
    assert_eq!(world.units().get(a).unwrap().unit.mHitPoints, 10);
    assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 80);
}

#[test]
fn malformed_or_unmatched_units_never_apply_a_prefix() {
    let (source, _) = installed(false);
    let archive = UnitArchive::capture(&source).unwrap();
    let mut bytes = archive.encode().unwrap();
    for end in 0..bytes.len() {
        assert!(UnitArchive::decode(&bytes[..end]).is_err());
    }
    bytes.push(0);
    assert!(UnitArchive::decode(&bytes).is_err());
    let (mut target, [a, b]) = installed(false);
    target.units_mut().get_mut(a).unwrap().unit.mHitPoints = 3;
    target.class_mut(ClassId::new(5)).unwrap().fields.mUnitType = 93;
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(a).unwrap().unit.mHitPoints, 3);
    target.units_mut().get_mut(b).unwrap().rts.mPlayer = PlayerId::new(1);
    assert!(UnitArchive::capture_player(&target, seat()).is_err());
    target.units_mut().get_mut(b).unwrap().rts.mPlayer = Some(seat());
    target.units_mut().get_mut(b).unwrap().rts.mUnitID = 0x0200_0001;
    assert!(UnitArchive::capture(&target).is_err());
}

#[test]
fn unsupported_links_and_nonfinite_transforms_are_rejected() {
    let (mut world, [a, _]) = installed(false);
    world.units_mut().get_mut(a).unwrap().unit.mComplexUnit = Some(a);
    assert!(UnitArchive::capture(&world).is_err());
    let u = world.units_mut().get_mut(a).unwrap();
    u.unit.mComplexUnit = None;
    u.physical_model.location.m[2][3] = f32::NAN;
    assert!(UnitArchive::capture(&world).is_err());
    let u = world.units_mut().get_mut(a).unwrap();
    u.physical_model.location.m[2][3] = 0.;
    u.tile_node = Some(Default::default());
    assert!(UnitArchive::capture(&world).is_err());
}

#[test]
fn idle_timers_and_registration_resume_on_new_complex_handles() {
    use ee_sim::units::step::{countdown, heal_countdown};
    let (mut source, [_, old]) = roster(false, true);
    let u = source.units_mut().get_mut(old).unwrap();
    u.unit.mHitPoints = 67_108_865;
    u.complex.mLastHitPoints = 67_108_866;
    u.complex.mPower = 9;
    u.complex.mRegenerationTimer = 42;
    u.complex.mPowerRegenTimer = 43;
    u.complex.mReloadTimer = 120;
    u.complex.mTargetSearchTimer = 40;
    u.complex.mHealSearchTimer = 0.25;
    u.complex.mWakeTimer = -1;
    u.complex.mWorkTimer = 13;
    u.complex.mNextTriggerTime = u32::MAX;
    u.complex.mTimesUpdated = 92;
    u.complex.mIsBuilt = true;
    u.complex.mIsCommandable = true;
    u.complex.mIsPaidFor = true;
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    assert_eq!(&bytes[..4], b"EEU2");
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut target, [first, new]) = roster(true, true);
    assert_ne!(old, new);
    archive.restore(&mut target).unwrap();
    let unit = target.units().get(new).unwrap();
    assert_eq!(unit.unit.mComplexUnit, Some(new));
    assert_eq!(unit.rts.mPrevious, Some(first));
    assert_eq!(unit.rts.mPlayer, Some(seat()));
    assert_eq!(unit.unit.mHitPoints, 67_108_865);
    assert_eq!(target.units().id_by_saved(SavedUnitId::from_parts(seat(), 2)), Some(new));
    assert_eq!(unit.complex, source.units().get(old).unwrap().complex);
    assert_eq!(countdown(i64::from(unit.complex.mReloadTimer), 50), Some(70));
    assert_eq!(heal_countdown(unit.complex.mHealSearchTimer, 125.), Some(0.125));
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let mut damaged = bytes;
    *damaged.last_mut().unwrap() |= 0x80;
    assert!(UnitArchive::decode(&damaged).is_err());
    damaged.pop();
    assert!(UnitArchive::decode(&damaged).is_err());
}

#[test]
fn active_state_and_changed_registration_reject_the_whole_restore() {
    let (source, _) = roster(false, true);
    let archive = UnitArchive::capture_player(&source, seat()).unwrap();
    let (mut ordinary, _) = installed(false);
    assert!(archive.restore(&mut ordinary).is_err());
    let (mut target, [first, key]) = roster(true, true);
    target.units_mut().get_mut(first).unwrap().unit.mHitPoints = 3;
    let goal = target.goals_mut().alloc(4, true, 123);
    target.units_mut().get_mut(key).unwrap().complex.mActiveGoal = Some(goal);
    assert!(UnitArchive::capture(&target).is_err());
    assert!(archive.restore(&mut target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.mActiveGoal = None;
    cx.mNumPathRequests = 1;
    assert!(UnitArchive::capture(&target).is_err());
    let cx = &mut target.units_mut().get_mut(key).unwrap().complex;
    cx.mNumPathRequests = 0;
    cx.mHealSearchTimer = f32::INFINITY;
    assert!(UnitArchive::capture(&target).is_err());
    target.units_mut().get_mut(key).unwrap().complex.mHealSearchTimer = 0.;
    target.units_mut().unregister_saved_id(SavedUnitId::from_parts(seat(), 2), key);
    assert!(archive.restore(&mut target).is_err());
    assert_eq!(target.units().get(first).unwrap().unit.mHitPoints, 3);
}

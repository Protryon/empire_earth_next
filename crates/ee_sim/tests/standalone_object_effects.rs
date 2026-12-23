//! Actual timed object actions with an installed player, no published header
//! and no game-side handler for effect evaluation or unit mutations.
use ee_sim::ids::CalamityClassHandle;
use ee_sim::ids::UnitHandle;
use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
use ee_sim::{
    ids::{PlayerId, SavedUnitId, ScenarioElementId, UnitId},
    scenario::{
        effect::{apply_offline, EffectError},
        fields::EeScenarioEffectFields,
        lists::ScenarioElementKind::{Effects, Objects},
        round::OfflineRound,
    },
    units::{game_over::OfflineVictory, kinds::EE_OBJECT_COMPLEX_UNIT, player_kind::EeUnitsPlayerKindTag},
    world::{game_hooks::WorldStore, Player, Unit, WorldView},
    World,
};
use std::rc::Rc;

struct Session {
    owner: WorldStore,
    round: OfflineRound,
    object: ScenarioElementId,
    key: UnitId,
    saved: u32,
}

impl Session {
    fn new() -> Self {
        let mut world = World::new();
        let slot = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 1;
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        let saved = SavedUnitId::from_parts(slot, 5).raw();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = saved;
        unit.rts.mPlayer = Some(slot);
        unit.unit.mHitPoints = 42;
        unit.complex.mIsLocked = false;
        unit.complex.mUnitVariables = vec![1, 2, 3];
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        player.buckets[5].first = handle as usize;
        player.buckets[5].count = 1;
        world.set_player(slot, player);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mTickSeconds: 0.5, ..world.saved_physics() });
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let object = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(object);
        let list = store.element_mut(object).unwrap().as_object_mut().unwrap();
        list.mFields.mIsSelectOnMap = true;
        list.mUnits.items.extend([saved + 128, saved]);
        let victory =
            OfflineVictory { manager, enabled: false, cinematic: false, scenario: true, local: Some(slot), wonders: 0 };
        Self {
            owner: WorldStore::new(world),
            round: OfflineRound { victory, difficulty: 1, time_of_day: 0., speed: 1. },
            object,
            key,
            saved,
        }
    }

    fn schedule(&self, fields: EeScenarioEffectFields) -> ScenarioElementId {
        self.owner.update(|world| {
            let store = world.scenario_mut();
            let id = store.new_element(Effects);
            store.element_mut(id).unwrap().as_effect_mut().unwrap().mFields = fields;
            let manager = store.manager_mut(self.round.victory.manager).unwrap();
            let index = manager.lists.list(Effects).len();
            manager.lists.list_mut(Effects).push(id);
            manager.timed.add(index as i32, 500, false);
            id
        })
    }
}

#[test]
fn due_actions_evaluate_live_members_and_adjust_them_in_order() {
    let mut s = Session::new();
    let other = Session::new();
    let change = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 8,
        mAttributeUnit: u32::MAX,
        mAttribute: 17,
        mAttributeAmount: 11,
        mAttributeMode: 2,
        ..Default::default()
    };
    s.schedule(change);
    s.schedule(EeScenarioEffectFields { mAttributeAmount: 4, mAttributeMode: 1, ..change });
    s.schedule(EeScenarioEffectFields { mAttribute: 0, mAttributeAmount: 2, mAttributeMode: 1, ..change });
    s.schedule(EeScenarioEffectFields { mObjectAction: 7, mStance: 2, ..change });
    assert_eq!(s.owner.update(|sim_world| s.round.run(&s.owner, sim_world)), Ok(0));
    s.owner.inspect(|w| {
        let unit = w.units().get(s.key).unwrap();
        assert_eq!(unit.complex.mUnitVariables, [7, 2, 3]);
        assert_eq!(unit.unit.mHitPoints, 40);
        assert!(unit.complex.mIsLocked);
        assert!(w.scenario().manager(s.round.victory.manager).unwrap().timed.entries.is_empty());
        assert!(WorldView::from_world(w).is_none());
    });
    other.owner.inspect(|w| {
        let unit = w.units().get(other.key).unwrap();
        assert_eq!(unit.complex.mUnitVariables, [1, 2, 3]);
        assert!(!unit.complex.mIsLocked);
    });
}

#[test]
fn explicit_target_bypasses_the_unsupported_object_scan_and_unfreeze_resolves_the_saved_root() {
    let mut s = Session::new();
    s.owner.update(|w| {
        let unit = w.units_mut().get_mut(s.key).unwrap();
        unit.complex.mIsDisabled = true;
        unit.complex.mIsCommandable = false;
        let object = w.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mFields.mVisibleByCheck = 1;
    });
    let fields = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 8,
        mAttributeUnit: u32::MAX,
        mAttribute: 18,
        mAttributeAmount: 9,
        mAttributeMode: 2,
        ..Default::default()
    };
    let rejected = s.schedule(fields);
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(
            &s.owner,
            &mut s.round.victory,
            rejected,
            false,
            &mut s.round.time_of_day,
            sim_world
        )),
        Err(EffectError::UnsupportedObject(0))
    );
    s.owner.update(|w| {
        assert_eq!(w.units().get(s.key).unwrap().complex.mUnitVariables, [1, 2, 3]);
        w.scenario_mut().manager_mut(s.round.victory.manager).unwrap().timed.entries.clear();
    });
    s.schedule(EeScenarioEffectFields { mAttributeUnit: s.saved, ..fields });
    s.schedule(EeScenarioEffectFields { mObjectAction: 2, ..fields });
    assert_eq!(s.owner.update(|sim_world| s.round.run(&s.owner, sim_world)), Ok(0));
    s.owner.inspect(|w| {
        let root = &w.units().get(s.key).unwrap().complex;
        assert_eq!(root.mUnitVariables, [1, 9, 3]);
        assert!(root.mIsCommandable);
        assert!(!root.mIsDisabled);
    });
}

fn install_upgrades(session: &Session) -> u64 {
    use ee_sim::{
        ids::ClassId,
        world::{UnitClass, UnitClassUpgrade},
    };
    session
        .owner
        .update(|w| {
            let slot = PlayerId::new(1).unwrap();
            let class = ClassId::new(3);
            let mut kind = UnitClass::new();
            kind.fields.mUnitType = 3;
            kind.fields.mHitPoints = 100;
            kind.fields.mAttack = 12;
            kind.fields.mIsScenarioSelectable = true;
            w.unit_classes_mut().insert(class, kind);
            let mut upgrade = UnitClassUpgrade::new(Some(class));
            upgrade.fields.mMaxHitPoints = 120;
            upgrade.fields.mAttack = 15.;
            let stats = w.register_upgrade(upgrade);
            w.player_mut(slot).unwrap().objects.upgrades = vec![0, 0, 0, stats.raw_u64()];
            let unit = &mut w.units_mut().get_mut(session.key).unwrap().unit;
            unit.mUnitClass = Some(class);
            unit.mStats = Some(stats);
            w.scenario_mut().manager_mut(session.round.victory.manager).unwrap().fields.mB234 = false;
            stats
        })
        .raw_u64()
}

#[test]
fn member_upgrades_deduplicate_classes_and_save_a_replayable_explicit_target() {
    use ee_sim::scenario::lists::ScenarioElementKind::Pending;
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    s.owner.update(|w| {
        let obj = w.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        obj.mUnits.items.push(s.saved);
    });
    let change = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 12,
        mAttributeUnit: u32::MAX,
        mAttribute: 33,
        mAttributeAmount: 25,
        mUsesPercent: true,
        ..Default::default()
    };
    s.schedule(change);
    let name = s.schedule(EeScenarioEffectFields { mObjectAction: 10, ..change });
    s.owner
        .update(|w| w.scenario_mut().element_mut(name).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Lancer"));
    assert_eq!(s.owner.update(|sim_world| s.round.run(&s.owner, sim_world)), Ok(0));
    assert_eq!(s.owner.update(World::take_outputs), Some(vec![ee_sim::world::outputs::Output::RefreshGroup]));
    let replay = s.owner.inspect(|w| {
        let u = w.upgrade(stats).unwrap();
        assert_eq!(u.fields.mMaxHitPoints, 145);
        assert_eq!(u.name().bytes_vec(), b"Lancer");
        assert_eq!(w.units().get(s.key).unwrap().unit.mHitPoints, 42);
        let store = w.scenario();
        let list = store.manager(s.round.victory.manager).unwrap().lists.list(Pending);
        assert_eq!(list.len(), 1);
        let fields = store.element(list[0]).unwrap().as_effect().unwrap().mFields;
        assert_eq!((fields.mObjectAction, fields.mAttributeUnitType, fields.mAttributePlayer), (8, 3, 1));
        fields
    });
    let mut restored = Session::new();
    let restored_stats = install_upgrades(&restored);
    restored.owner.update(|w| {
        let m = w.scenario_mut().manager_mut(restored.round.victory.manager).unwrap();
        m.lists.list_mut(Objects).clear();
        m.fields.mB234 = true;
    });
    restored.schedule(replay);
    assert_eq!(restored.owner.update(|sim_world| restored.round.run(&restored.owner, sim_world)), Ok(0));
    restored.owner.inspect(|w| {
        assert_eq!(w.upgrade(restored_stats).unwrap().fields.mMaxHitPoints, 145);
        assert!(w.scenario().manager(restored.round.victory.manager).unwrap().lists.list(Pending).is_empty());
    });
}

#[test]
fn class_selection_validates_the_catalog_before_drawing_or_editing() {
    let mut s = Session::new();
    s.owner.update(|w| {
        let object = w.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mUnits.items.clear();
        object.mFields.mIsSelectOnMap = false;
        object.mFields.mOwner = 7;
        object.mFields.mClass = 0;
        object.mFields.mFamily = 0;
    });
    let change = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 8,
        mAttributeUnit: u32::MAX,
        mAttribute: 27,
        mAttributeAmount: 50,
        mUsesPercent: true,
        ..Default::default()
    };
    let id = s.schedule(change);
    s.owner.update(|world| world.restore_gameplay_seed(11));
    let apply = |s: &mut Session, id| {
        s.owner.update(|sim_world| {
            apply_offline(&s.owner, &mut s.round.victory, id, false, &mut s.round.time_of_day, sim_world)
        })
    };
    let rejected = Err(EffectError::Unsupported { kind: 1, action: 8 });
    assert_eq!(apply(&mut s, id), rejected);
    let stats = install_upgrades(&s);
    let sight = s.schedule(EeScenarioEffectFields { mAttribute: 37, ..change });
    assert_eq!(apply(&mut s, sight), rejected);
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), 11);
    assert_eq!(apply(&mut s, id), Ok(()));
    let mut rng = ee_base::random::URandom::new(11);
    rng.generate_int(0, 0);
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), rng.seed);
    s.owner.inspect(|w| assert_eq!(w.upgrade(stats).unwrap().fields.mAttack, 21.));
    let name = s.schedule(EeScenarioEffectFields { mObjectAction: 10, ..change });
    s.owner.update(|w| {
        let store = w.scenario_mut();
        store.element_mut(s.object).unwrap().as_object_mut().unwrap().mFields.mClass = 3;
        store.element_mut(name).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Dragoon");
    });
    assert_eq!(apply(&mut s, name), Ok(()));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), rng.seed);
    s.owner.inspect(|w| assert_eq!(w.upgrade(stats).unwrap().name().bytes_vec(), b"Dragoon"));
}

#[test]
fn dynamic_classes_validate_the_whole_roster_before_shuffle_and_rebuild_each_time() {
    use ee_sim::{
        ids::ClassId,
        units::player_objects::UnitPtrHandle,
        world::{UnitClass, UnitClassUpgrade},
    };
    let mut s = Session::new();
    let first = install_upgrades(&s);
    let slot = PlayerId::new(1).unwrap();
    let other = SavedUnitId::from_parts(slot, 6).raw();
    let class = ClassId::new(4);
    let second = s.owner.update(|world| {
        let mut kind = UnitClass::new();
        kind.fields.mUnitType = 4;
        kind.fields.mIsScenarioSelectable = true;
        world.unit_classes_mut().insert(class, kind);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mUnitID = other;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mPrevious = Some(s.key);
        unit.unit.mHitPoints = 44;
        unit.unit.mUnitClass = Some(class);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        world.units_mut().get_mut(s.key).unwrap().rts.mNext = Some(key);
        let first = world.units().handle_of(s.key).unwrap();
        let p = world.player_mut(slot).unwrap();
        p.rts.mUnitCount = 2;
        p.objects.mFirstUnit = UnitPtrHandle::from_raw(first as usize);
        p.objects.mLastUnit = UnitPtrHandle::from_raw(handle as usize);
        p.buckets[6].first = handle as usize;
        p.buckets[6].count = 1;
        let f = &mut world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mFields;
        f.mIsSelectOnMap = false;
        f.mIsDynamic = true;
        f.mOwner = 7;
        f.mClass = 0;
        f.mMinCount = 1;
        f.mMaxCount = 1;
        f.mHasAttributeCheck = 1;
        f.mAttribute = 0;
        f.mAttributeMin = 40;
        f.mAttributeMax = 50;
        key
    });
    let id = s.schedule(EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 12,
        mAttributeUnit: u32::MAX,
        mAttribute: 27,
        mAttributeAmount: 7,
        ..Default::default()
    });
    let apply = |s: &mut Session| {
        s.owner.update(|sim_world| {
            apply_offline(&s.owner, &mut s.round.victory, id, false, &mut s.round.time_of_day, sim_world)
        })
    };
    s.owner.update(|world| world.restore_gameplay_seed(123));
    assert_eq!(apply(&mut s), Err(EffectError::Unsupported { kind: 1, action: 12 }));
    let stats = s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 123);
        assert_eq!(world.upgrade(first).unwrap().fields.mAttack, 15.);
        let obj = world.scenario().element(s.object).unwrap().as_object().unwrap();
        assert_eq!(obj.mUnits.items, [s.saved + 128, s.saved]);
        let mut upgrade = UnitClassUpgrade::new(Some(class));
        upgrade.fields.mAttack = 30.;
        let stats = world.register_upgrade(upgrade);
        world.units_mut().get_mut(second).unwrap().unit.mStats = Some(stats);
        world.player_mut(slot).unwrap().objects.upgrades.push(stats.raw_u64());
        stats
    });
    assert_eq!(apply(&mut s), Ok(()));
    let mut rng = ee_base::random::URandom::new(123);
    let picked_first = rng.generate_int(0, 1) == 1;
    let (picked, remaining) = if picked_first { (s.saved, other) } else { (other, s.saved) };
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), rng.seed);
        let obj = world.scenario().element(s.object).unwrap().as_object().unwrap();
        assert_eq!(obj.mUnits.items, [picked]);
        assert!(!obj.mFields.mIsSelectOnMap);
        assert_eq!(world.upgrade(first).unwrap().fields.mAttack, if picked_first { 22. } else { 15. });
        assert_eq!(world.upgrade(stats).unwrap().fields.mAttack, if picked_first { 30. } else { 37. });
        world.units_mut().get_mut(if picked_first { s.key } else { second }).unwrap().unit.mHitPoints = 39;
    });
    assert_eq!(apply(&mut s), Ok(()));
    s.owner.inspect(|world| {
        let obj = world.scenario().element(s.object).unwrap().as_object().unwrap();
        assert_eq!(obj.mUnits.items, [remaining]);
        assert_eq!(world.upgrade(first).unwrap().fields.mAttack, 22.);
        assert_eq!(world.upgrade(stats).unwrap().fields.mAttack, 37.);
        assert_eq!(world.gameplay_seed(), rng.seed);
    });
}

#[test]
fn carrier_strike_unset_attribute_retains_one_pending_change_without_editing_health() {
    use ee_sim::scenario::lists::ScenarioElementKind::Pending;
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    s.owner.update(|w| {
        let object = w.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mUnits.items.push(s.saved);
    });
    s.schedule(EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 8,
        mAttributeUnit: u32::MAX,
        mAttributePlayer: -1,
        mAttribute: u32::MAX,
        mAttributeAmount: 200,
        mAttributeMode: 2,
        ..Default::default()
    });
    assert_eq!(s.owner.update(|sim_world| s.round.run(&s.owner, sim_world)), Ok(0));
    let replay = s.owner.inspect(|w| {
        assert_eq!(w.upgrade(stats).unwrap().fields.mMaxHitPoints, 120);
        assert_eq!(w.units().get(s.key).unwrap().unit.mHitPoints, 42);
        let store = w.scenario();
        let list = store.manager(s.round.victory.manager).unwrap().lists.list(Pending);
        assert_eq!(list.len(), 1);
        let fields = store.element(list[0]).unwrap().as_effect().unwrap().mFields;
        assert_eq!((fields.mAttributeUnitType, fields.mAttributePlayer), (3, 1));
        assert_eq!((fields.mAttribute, fields.mAttributeMode, fields.mAttributeAmount), (u32::MAX, 2, 200));
        fields
    });
    s.owner.update(|w| w.scenario_mut().manager_mut(s.round.victory.manager).unwrap().fields.mB234 = true);
    let id = s.schedule(replay);
    s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world).unwrap());
    s.owner.inspect(|w| {
        assert_eq!(w.upgrade(stats).unwrap().fields.mMaxHitPoints, 120);
        assert_eq!(w.scenario().manager(s.round.victory.manager).unwrap().lists.list(Pending).len(), 1);
    });
}

#[test]
fn dynamic_child_uses_the_installed_parent_for_members_and_empty_name_fallback() {
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    s.owner.update(|world| {
        let store = world.scenario_mut();
        let id = store.new_element(Objects);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Objects).push(id);
        let parent = store.element_mut(id).unwrap().as_object_mut().unwrap();
        parent.mFields.mIsSelectOnMap = true;
        parent.mUnits.items.push(s.saved);
        let f = &mut store.element_mut(s.object).unwrap().as_object_mut().unwrap().mFields;
        f.mIsSelectOnMap = false;
        f.mIsDynamic = true;
        f.mOwner = 7;
        f.mParent = 1;
        f.mClass = 3;
    });
    let change = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 8,
        mAttributeUnit: u32::MAX,
        mAttribute: 27,
        mAttributeAmount: 3,
        ..Default::default()
    };
    let id = s.schedule(change);
    s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world).unwrap());
    let name = s.schedule(EeScenarioEffectFields { mObjectAction: 10, ..change });
    s.owner.update(|world| {
        assert_eq!(world.upgrade(stats).unwrap().fields.mAttack, 18.);
        let store = world.scenario_mut();
        let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
        assert_eq!(obj.mUnits.items, [s.saved]);
        obj.mFields.mMinCount = 2;
        store.element_mut(name).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Parent guard");
    });
    s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, name, false, &mut 0., sim_world).unwrap());
    s.owner.inspect(|world| {
        assert!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items.is_empty());
        assert_eq!(world.upgrade(stats).unwrap().name().bytes_vec(), b"Parent guard");
    });
}

#[test]
fn rejected_members_need_no_class_upgrade_and_observer_choices_draw_exactly_once() {
    use ee_sim::{
        scenario::lists::ScenarioElementKind::{Areas, Pending},
        units::player_objects::UnitPtrHandle,
    };
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    let slot = PlayerId::new(1).unwrap();
    s.owner.update(|world| {
        let first = world.units().handle_of(s.key).unwrap();
        let p = world.player_mut(slot).unwrap();
        p.rts.mUnitCount = 1;
        p.objects.mFirstUnit = UnitPtrHandle::from_raw(first as usize);
        p.objects.mLastUnit = p.objects.mFirstUnit;
        p.objects.upgrades.clear();
        let unit = world.units_mut().get_mut(s.key).unwrap();
        unit.rts.mTileX = 3;
        unit.rts.mTileY = 4;
        let store = world.scenario_mut();
        let area = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(area);
        let region = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        region.mAnchor.mX = 3;
        region.mAnchor.mY = 4;
        region.mRect.mLeft = 3.;
        region.mRect.mRight = 3.;
        region.mRect.mBottom = 4.;
        region.mRect.mTop = 4.;
        let object = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
        let f = &mut object.mFields;
        f.mIsSelectOnMap = false;
        f.mIsDynamic = true;
        f.mOwner = 7;
        f.mClass = 3;
        f.mHasAttributeCheck = 1;
        f.mAttribute = 0;
        f.mAttributeMin = 40;
        f.mAttributeMax = 50;
        f.mInAreaCheck = 1;
        f.mArea = 0;
        // Every eligible unit runs this random observer choice, even when
        // the preceding hit-point or state comparison has already failed.
        f.mSelectedByCheck = 2;
        f.mSelectedByPlayer = 5;
    });
    let change = EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 12,
        mAttributeUnit: u32::MAX,
        mAttribute: 27,
        mAttributeAmount: 3,
        ..Default::default()
    };
    let id = s.schedule(change);
    let apply = |s: &mut Session, id| {
        s.owner.update(|sim_world| {
            apply_offline(&s.owner, &mut s.round.victory, id, false, &mut s.round.time_of_day, sim_world)
        })
    };
    s.owner.update(|world| world.restore_gameplay_seed(123));
    let mut rng = ee_base::random::URandom::new(123);
    for (hp, x) in [(39, 3), (42, 2)] {
        s.owner.update(|world| {
            let u = world.units_mut().get_mut(s.key).unwrap();
            u.unit.mHitPoints = hp;
            u.rts.mTileX = x;
        });
        assert_eq!(apply(&mut s, id), Ok(()));
        rng.generate_int(0, 1);
        s.owner.inspect(|world| {
            assert_eq!(world.gameplay_seed(), rng.seed);
            assert!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items.is_empty());
            assert!(world.scenario().manager(s.round.victory.manager).unwrap().lists.list(Pending).is_empty());
            assert_eq!(world.upgrade(stats).unwrap().fields.mAttack, 15.);
        });
    }
    s.owner.update(|world| world.units_mut().get_mut(s.key).unwrap().rts.mTileX = 3);
    assert_eq!(apply(&mut s, id), Err(EffectError::Unsupported { kind: 1, action: 12 }));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), rng.seed);
    // A guaranteed nonempty rename takes the member's stats directly.
    let name = s.schedule(EeScenarioEffectFields { mObjectAction: 10, ..change });
    s.owner.update(|world| {
        world.scenario_mut().element_mut(name).unwrap().as_effect_mut().unwrap().mNewName.assign_str("Shield")
    });
    assert_eq!(apply(&mut s, name), Ok(()));
    rng.generate_int(0, 1);
    s.owner.inspect(|world| {
        assert_eq!(world.gameplay_seed(), rng.seed);
        assert_eq!(world.upgrade(stats).unwrap().name().bytes_vec(), b"Shield");
        assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [s.saved]);
    });
}

fn install_task_map(world: &mut World) {
    install_square_map(world, 8);
}

fn install_square_map(world: &mut World, size: usize) {
    use ee_sim::world::Map;
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = size as i32;
    map.terrain.create_flat_mesh(size as i32 / 2, size as i32 / 2);
    map.reserve_tiles(size * size);
    map.reset_grid(size * size);
    for y in 0..size {
        for x in 0..size {
            let (index, _) = map.take_next_tile(2.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    world.install_map(map);
}

fn install_path_point(world: &mut World, slot: PlayerId) {
    use ee_sim::{
        ids::ClassId,
        unit_ids::{EEUnitCategory, EEUnitTypeID},
        world::{UnitClass, UnitClassUpgrade},
    };
    let id = ClassId::new(EEUnitTypeID::kUnitTypePathPoint as u16);
    let mut point = UnitClass::new();
    point.fields.mUnitType = id.index() as u32;
    point.fields.mCategory = EEUnitCategory::kUnitCategoryAmbient as u32;
    point.fields.mTileSize = 1;
    point.fields.mHitPoints = 1;
    point.fields.mTerrainTypes[0] = true;
    world.unit_classes_mut().insert(id, point);
    let mut stats = UnitClassUpgrade::new(Some(id));
    stats.fields.mMaxHitPoints = 1;
    stats.fields.mScale = 0.25;
    let upgrade = world.register_upgrade(stats);
    let player = world.player_mut(slot).unwrap();
    player.objects.upgrades.resize(id.index() + 1, 0);
    player.objects.upgrades[id.index()] = upgrade.raw_u64();
}

fn prepare_patrol_points(s: &mut Session, effect: ScenarioElementId, slot: PlayerId, action: u32) {
    s.owner.update(|world| world.set_standalone_rate(2, 1.));
    let rejected = |s: &mut Session| {
        assert_eq!(
            s.owner.update(|sim_world| apply_offline(
                &s.owner,
                &mut s.round.victory,
                effect,
                false,
                &mut 0.,
                sim_world
            )),
            Err(EffectError::Unsupported { kind: 1, action })
        );
        s.owner.inspect(|world| {
            assert_eq!(world.gameplay_seed(), 37);
            assert!(!world.units().get(s.key).unwrap().complex.mIsDetachedFromAI);
            assert!(world.patrol_groups().is_empty());
            assert_eq!(world.unit_count(), 2);
        });
    };
    rejected(s);
    s.owner.update(|world| {
        install_path_point(world, slot);
        let tree = world.tech_mut().new_tree();
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        let player = world.player_mut(slot).unwrap();
        player.objects.mTechnologies = Some(tree);
        player.lists = Some(Box::default());
        // Only one free ID left. Reject before the first point is created.
        player.rts.mNextUniqueID = 0xff_ffff;
    });
    rejected(s);
    s.owner.update(|world| {
        world.player_mut(slot).unwrap().rts.mNextUniqueID = 7;
        // The original mover has a grid tile outside the diamond mesh.
        assert!(!world.map().unwrap().terrain.is_valid_tile(1, 1));
    });
    rejected(s);
    s.owner.update(|world| {
        let mover = world.units_mut().get_mut(s.key).unwrap();
        mover.rts.mTile = Some(ee_sim::ids::TilePos::new(3, 2));
        mover.rts.mTileX = 3;
        mover.rts.mTileY = 2;
    });
}

fn prepare_task(action: u32, task: u32) -> (Session, ScenarioElementId, UnitId) {
    use ee_sim::{ids::TilePos, scenario::lists::ScenarioElementKind::Areas};
    let slot = PlayerId::new(1).unwrap();
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    let second = s.owner.update(|world| {
        install_task_map(world);
        world.upgrade_mut(stats).unwrap().fields.mMaxVelocity = 1.;
        let mover = world.units_mut().get_mut(s.key).unwrap();
        mover.complex.mIsCommandable = true;
        mover.rts.mIsValid = true;
        mover.rts.mTile = Some(TilePos::new(1, 1));
        mover.rts.mTileX = 1;
        mover.rts.mTileY = 1;
        let class = mover.unit.mUnitClass.unwrap();
        let fields = &mut world.unit_classes_mut().get_mut(class).unwrap().fields;
        fields.mMaxVelocity = 1.;
        fields.mDomains = 2;
        fields.mIsDeletable = true;
        fields.mCanPatrol = true;
        let target = SavedUnitId::from_parts(slot, 6).raw();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mUnitID = target;
        unit.rts.mTileX = 3;
        unit.rts.mTileY = 4;
        unit.rts.mTile = Some(TilePos::new(3, 4));
        unit.unit.mHitPoints = 1;
        unit.unit.mUnitClass = Some(class);
        unit.unit.mStats = ee_sim::ids::StatsHandle::from_u64(stats);
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        let bucket = &mut world.player_mut(slot).unwrap().buckets[6];
        bucket.count = 1;
        bucket.first = handle as usize;
        let store = world.scenario_mut();
        let object = store.new_element(Objects);
        let area = store.new_element(Areas);
        let lists = &mut store.manager_mut(s.round.victory.manager).unwrap().lists;
        lists.list_mut(Objects).push(object);
        lists.list_mut(Areas).push(area);
        let dest = store.element_mut(object).unwrap().as_object_mut().unwrap();
        dest.mFields.mIsSelectOnMap = true;
        dest.mUnits.items.push(target);
        let region = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        region.set_anchor(3, 4);
        region.mRect.mLeft = 3.;
        region.mRect.mRight = 3.;
        region.mRect.mTop = 4.;
        region.mRect.mBottom = 4.;
        key
    });
    let effect = s.schedule(EeScenarioEffectFields {
        mType: 1,
        mObjectAction: action,
        mTaskAction: task,
        mTaskObject: 1,
        ..Default::default()
    });
    s.owner.update(|world| world.restore_gameplay_seed(37));
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 1, action })
    );
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        assert!(!world.units().get(s.key).unwrap().complex.mIsDetachedFromAI);
        world.initialize_player_groups(slot);
    });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 1, action })
    );
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        let source = world.units_mut().get_mut(s.key).unwrap();
        assert!(!source.complex.mIsDetachedFromAI);
        ee_sim::units::goals::grow_unit_goal_queues(source, 1);
    });
    (s, effect, second)
}

#[test]
fn location_spell_on_object_prepares_group_without_casting() {
    use ee_sim::tech::calamity_class::ClassSnapshot;
    let (mut s, effect, _) = prepare_task(5, 26);
    let mut classes = vec![None; 21];
    for kind in [None, Some(17)] {
        classes[20] =
            kind.map(|kind| ClassSnapshot { handle: CalamityClassHandle::from_u64(117), kind, ..Default::default() });
        s.owner.update(|world| world.calamity_classes.replace_classes(classes.clone()));
        let result = s
            .owner
            .update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world));
        if kind.is_some() {
            result.unwrap();
        } else {
            assert_eq!(result, Err(EffectError::Unsupported { kind: 1, action: 5 }));
            assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), 37);
        }
        s.owner.inspect(|world| {
            let source = world.units().get(s.key).unwrap();
            assert_eq!(source.complex.mIsDetachedFromAI, kind.is_some());
            assert!(source.owned_goal_queue(0).unwrap().goal(0).is_none());
        });
    }
}

#[test]
fn load_object_validates_carrier_before_issuing_both_goals() {
    use ee_sim::{
        astar::{cm::EeAStarCmRecord, pm},
        ids::{ClassId, TilePos},
        unit_ids::EEUnitCategory,
        world::{UnitClass, UnitClassUpgrade},
    };
    let (mut s, effect, carrier) = prepare_task(5, 3);
    s.owner.update(|world| {
        world.set_standalone_rate(2, 1.);
        let mover = world.units_mut().get_mut(s.key).unwrap();
        mover.rts.mTile = Some(TilePos::new(3, 2));
        mover.rts.mTileX = 3;
        mover.rts.mTileY = 2;
        let class = mover.unit.mUnitClass.unwrap();
        world.unit_classes_mut().get_mut(class).unwrap().fields.mCanEnterLandTransports = true;
        let id = ClassId::new(4);
        let mut transport = UnitClass::new();
        transport.fields.mUnitType = 4;
        transport.fields.mCategory = EEUnitCategory::kUnitCategoryLandTransport as u32;
        transport.fields.mMaxVelocity = 1.;
        transport.fields.mTransportCapacity = 8;
        transport.fields.mDomains = 2;
        transport.fields.mLoadRange = 2.25;
        world.unit_classes_mut().insert(id, transport);
        let mut upgrade = UnitClassUpgrade::new(Some(id));
        upgrade.fields.mMaxVelocity = 1.;
        upgrade.fields.mMaxHitPoints = 1;
        let stats = world.register_upgrade(upgrade);
        let unit = world.units_mut().get_mut(carrier).unwrap();
        unit.unit.mUnitClass = Some(id);
        unit.unit.mStats = Some(stats);
        unit.rts.mIsValid = true;
        let mut terrain = EeAStarCmRecord::new();
        terrain.width = 8;
        terrain.height = 8;
        terrain.continent_ids = Some(vec![1; 64].into());
        pm::install_standalone(world, terrain);
    });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 1, action: 5 })
    );
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        assert!(!world.units().get(s.key).unwrap().complex.mIsDetachedFromAI);
        ee_sim::units::goals::grow_unit_goal_queues(world.units_mut().get_mut(carrier).unwrap(), 1);
    });
    s.owner
        .update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world).unwrap());
    s.owner.inspect(|world| {
        for id in [s.key, carrier] {
            let goal = world.units().get(id).unwrap().owned_goal_queue(0).unwrap().goal(0).expect("load order");
            assert_eq!(world.goals().get(goal).unwrap().kind, ee_sim::units::boarding::GOAL_LOAD_TRANSPORT);
        }
    });
}

#[test]
fn unload_orders_distinguish_connected_land_from_forced_movement() {
    use ee_sim::{
        astar::{cm::EeAStarCmRecord, pm},
        ids::TilePos,
        unit_ids::EEUnitCategory,
        world::GoalKind,
    };
    for connected in [true, false] {
        let (mut s, effect, cargo) = prepare_task(6, 4);
        s.owner.update(|world| {
            world.set_standalone_rate(2, 1.);
            let mover = world.units_mut().get_mut(s.key).unwrap();
            mover.rts.mTile = Some(TilePos::new(3, 2));
            mover.rts.mTileX = 3;
            mover.rts.mTileY = 2;
            mover.complex.mCargo.push(Some(cargo));
            let class = mover.unit.mUnitClass.unwrap();
            world.unit_classes_mut().get_mut(class).unwrap().fields.mCategory =
                EEUnitCategory::kUnitCategoryLandTransport as u32;
        });
        assert_eq!(
            s.owner.update(|sim_world| apply_offline(
                &s.owner,
                &mut s.round.victory,
                effect,
                false,
                &mut 0.,
                sim_world
            )),
            Err(EffectError::Unsupported { kind: 1, action: 6 })
        );
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), 37);
            assert!(!world.units().get(s.key).unwrap().complex.mIsDetachedFromAI);
            let mut terrain = EeAStarCmRecord::new();
            terrain.width = 8;
            terrain.height = 8;
            let mut ids = vec![1; 64];
            if !connected {
                ids[3 * 8 + 4] = 2;
            }
            terrain.continent_ids = Some(ids.into());
            pm::install_standalone(world, terrain);
        });
        s.owner.update(|sim_world| {
            apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world).unwrap()
        });
        s.owner.inspect(|world| {
            let source = world.units().get(s.key).unwrap();
            assert_eq!(source.complex.mCargo, [Some(cargo)]);
            let goal = source.owned_goal_queue(0).unwrap().goal(0).expect("unload or fallback");
            let order = &world.goals().get(goal).unwrap().state;
            if connected {
                assert!(matches!(order, GoalKind::Unload(_)));
            } else {
                let GoalKind::Location(goal) = order else { panic!("forced move") };
                assert!(goal.forced_move);
                assert_eq!(goal.location, [3., 4., 0.]);
            }
        });
    }
}

#[test]
fn task_orders_validate_before_drawing_then_move_the_installed_group() {
    use ee_sim::world::GoalKind;
    let slot = PlayerId::new(1).unwrap();
    for (action, task) in [(5, 0), (5, 1), (5, 2), (5, 3), (6, 0), (6, 1), (6, 2), (7, 0)] {
        let (mut s, effect, _) = prepare_task(action, task);
        if task == 1 {
            prepare_patrol_points(&mut s, effect, slot, action);
        }
        s.owner.update(|sim_world| {
            apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world).unwrap()
        });
        s.owner.inspect(|world| {
            assert!(WorldView::from_world(world).is_none());
            let source = world.units().get(s.key).unwrap();
            let queued = source.owned_goal_queue(0).unwrap().goal(0).expect("installed member order");
            let order = &world.goals().get(queued).unwrap().state;
            let groups = world.player(slot).unwrap().group_lists.as_ref().unwrap();
            assert_eq!(groups.pending.len(), 1);
            let group = world.groups().get(groups.pending[0]).unwrap();
            assert_eq!(group.units, [world.units().key_of(s.key).unwrap()]);
            let plan = &world.goals().get(group.goal).unwrap().state;
            if action == 7 {
                assert!(matches!(plan, GoalKind::Explore(_)));
                assert!(matches!(order, GoalKind::Explore(_)));
                return;
            }
            assert!(source.complex.mIsDetachedFromAI && source.complex.mIsDeletable);
            if task == 1 {
                use ee_sim::units::{patrol, player_lists::PlayerList};
                let route = patrol::group_in(world, group.goal);
                assert_eq!(patrol::group_in(world, queued), route);
                let owner = world.player(slot).unwrap();
                assert_eq!(owner.lists.as_deref().unwrap()[PlayerList::Patrols], [route.unwrap().to_raw()]);
                let points = world.patrol_groups().get(route.unwrap()).unwrap().points();
                let tiles: Vec<_> = points
                    .iter()
                    .map(|&p| {
                        let unit = world.units().get_by_handle(p).unwrap();
                        assert_eq!(unit.rts.mPlayer, Some(slot));
                        (unit.rts.mTileX, unit.rts.mTileY)
                    })
                    .collect();
                assert_eq!(tiles, [(3, 2), (3, 4)]);
                return;
            }
            assert!(matches!(order, GoalKind::Location(_)));
            let GoalKind::Location(goal) = plan else { panic!("move goal") };
            assert_eq!(goal.location, [3., 4., 0.]);
            assert_eq!(goal.forced_move, task == 0);
        });
    }
}

#[test]
fn instant_facing_uses_the_installed_mesh_without_allocating_a_goal() {
    use ee_sim::{ids::ClassId, unit_ids::EEUnitCategory::kUnitCategorySubmergedNaval};
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    s.owner.update(|world| {
        world.set_standalone_rate(2, 1.);
        world.upgrade_mut(stats).unwrap().fields.mMaxAngularVelocity = 1.;
        let class = world.class_mut(ClassId::new(3)).unwrap();
        class.fields.mCategory = kUnitCategorySubmergedNaval as u32;
        class.fields.mPitchesWithTerrain = true;
        let root = world.units_mut().get_mut(s.key).unwrap();
        root.rts.mTileX = 3;
        root.rts.mTileY = 4;
        let pose = &mut root.physical_model.location.m;
        *pose = ee_base::math::types::GeTransformation::IDENTITY.m;
        pose[0][3] = 3.5;
        pose[1][3] = 4.5;
        pose[2][3] = 7.;
    });
    let id = s.schedule(EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 11,
        mAttributeAmount: 90,
        mUsesPercent: true,
        ..Default::default()
    });
    let turn = |s: &mut Session| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world))
    };
    let rejected = Err(EffectError::Unsupported { kind: 1, action: 11 });
    assert_eq!(turn(&mut s), rejected);
    s.owner.update(|world| {
        install_task_map(world);
        let terrain = &mut world.map_mut().unwrap().terrain;
        for y in 4..=5 {
            for x in 2..=5 {
                terrain.set_z(x, y, 0.25 * x as f32);
            }
        }
        // Reject a stale position before the turn could move the unit.
        world.units_mut().get_mut(s.key).unwrap().rts.mTileX = 2;
    });
    assert_eq!(turn(&mut s), rejected);
    s.owner.update(|world| {
        let root = world.units_mut().get_mut(s.key).unwrap();
        assert_eq!(root.physical_model.location.m[0][0], 1.);
        assert_eq!(root.physical_model.location.m[2][3], 7.);
        root.rts.mTileX = 3;
    });
    turn(&mut s).unwrap();
    s.owner.inspect(|world| {
        assert!(WorldView::from_world(world).is_none());
        let unit = world.units().get(s.key).unwrap();
        assert!(unit.owned_goal_queue(0).is_none());
        assert!(unit.complex.mGoalState.is_none());
        let pose = &unit.physical_model.location.m;
        assert_eq!((pose[0][3], pose[1][3], pose[2][3]), (3.5, 4.5, 0.875));
        assert!(pose[0][0].abs() < 1e-5 && pose[1][0] > 0.99);
        assert!(pose[2][1].abs() > 0.1, "turn should pitch with the terrain");
    });
}

#[test]
fn gradual_facing_queues_a_turn_at_the_current_position() {
    let mut s = Session::new();
    let stats = install_upgrades(&s);
    s.owner.update(|world| {
        world.upgrade_mut(stats).unwrap().fields.mMaxAngularVelocity = 1.;
        let unit = world.units_mut().get_mut(s.key).unwrap();
        unit.physical_model.location.m[0][3] = 2.5;
        unit.physical_model.location.m[1][3] = 3.5;
        unit.physical_model.location.m[2][3] = 1.;
        ee_sim::units::goals::grow_unit_goal_queues(unit, 1);
    });
    let face =
        s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 11, mAttributeAmount: 90, ..Default::default() });
    s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, face, false, &mut 0., sim_world).unwrap());
    s.owner.inspect(|world| {
        let unit = world.units().get(s.key).unwrap();
        let goal = unit.owned_goal_queue(0).unwrap().goal(0).expect("turn");
        let ee_sim::world::GoalKind::Location(turn) = &world.goals().get(goal).unwrap().state else {
            panic!("turn location")
        };
        assert!(turn.forced_move && turn.should_face);
        assert_eq!(turn.location, [2.5, 3.5, 1.]);
        assert!((turn.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    });
    let stop = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 7, mStance: 1, ..Default::default() });
    s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, stop, false, &mut 0., sim_world).unwrap());
    s.owner.inspect(|world| {
        assert!(world.units().get(s.key).unwrap().owned_goal_queue(0).unwrap().is_empty());
    });
}

#[test]
fn creation_places_and_registers_the_new_unit_before_the_next_effect() {
    use ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand;
    assert_created_unit(31, kUnitCategoryLand);
}

#[test]
fn placement_registers_land_specialists_and_stationary_campaign_markers() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for (id, category) in [
        (32, kUnitCategoryLandCitizen),
        (1, kUnitCategoryLandPriest),
        (171, kUnitCategoryLandMilitaryHero),
        (237, kUnitCategoryBuilding),
        (476, kUnitCategoryBuilding),
    ] {
        assert_created_unit(id, category);
    }
}

#[test]
fn placement_registers_surface_ships_and_empty_campaign_transports() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for (id, category) in [
        (111, kUnitCategoryNavalTransport),
        (113, kUnitCategoryNavalTransport),
        (123, kUnitCategoryNaval),
        (234, kUnitCategoryNaval),
        (241, kUnitCategoryNaval),
        (324, kUnitCategoryNaval),
        (215, kUnitCategoryLandTransport),
    ] {
        assert_created_unit(id, category);
    }
}

#[test]
fn aircraft_face_the_installed_map_center_and_register_with_their_controller() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for id in [6, 7, 140, 168, 305, 522] {
        assert_created_unit(id, kUnitCategoryHelicopter);
    }
    assert_created_unit(847, kUnitCategoryHelicopterTransport);
    for id in [83, 89, 130, 380, 680, 782] {
        assert_created_unit(id, kUnitCategoryAirplane);
    }
}

#[test]
fn space_placement_registers_campaign_ships_transports_and_planet_fighters() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for id in [730, 757, 828] {
        assert_created_unit(id, kUnitCategorySpaceship);
    }
    assert_created_unit(756, kUnitCategorySpaceTransport);
    assert_created_unit(758, kUnitCategoryPlanetSpaceship);
}

#[test]
fn creation_handles_range_plus_nature_and_all_possible_human_owners() {
    use ee_sim::{
        ids::{ClassId, TilePos},
        scenario::lists::ScenarioElementKind::Areas,
        unit_ids::{EEUnitCategory::*, EEUnitFamily::*},
    };
    let slot = PlayerId::new(1).unwrap();
    for (id, category, owner) in
        [(104, kUnitCategoryLand, 7), (295, kUnitCategoryLand, 0), (477, kUnitCategoryBuilding, 1)]
    {
        let mut s = assert_created_unit(id, category);
        let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
        let seed = s.owner.inspect(|world| world.gameplay_seed());
        let destination = if owner == 0 { PlayerId::new(0).unwrap() } else { slot };
        s.owner.update(|world| {
            let upgrade = world.player(slot).unwrap().objects.upgrades[id as usize];
            world.upgrade_mut(upgrade).unwrap().fields.mRange = 6.;
            if owner == 0 {
                world.class_mut(ClassId::new(id)).unwrap().fields.mFamily = kUnitFamilyAnimal as u32;
            } else if owner == 1 {
                // Seat 1 is ready, but the shuffle could also choose seat 2.
                let mut other = Box::new(Player::new());
                other.rts.mPlayerID = 2;
                other.kind.mKind = EeUnitsPlayerKindTag::Human;
                world.set_player(PlayerId::new(2).unwrap(), other);
            }
            let store = world.scenario_mut();
            let area = store.manager(s.round.victory.manager).unwrap().lists.list(Areas)[0];
            let a = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
            a.set_anchor(4, 5);
            a.mRect.mLeft = 4.;
            a.mRect.mRight = 4.;
            a.mRect.mTop = 5.;
            a.mRect.mBottom = 5.;
            let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
            obj.mUnits.items.clear();
            obj.mFields.mOwner = owner;
            if owner == 7 {
                obj.mFields.mHasAttributeCheck = 1;
                obj.mFields.mAttribute = 36;
                obj.mFields.mAttributeMin = 10;
                obj.mFields.mAttributeMax = 11;
            }
            world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 4000, ..world.saved_physics() });
        });
        let apply = |s: &mut Session| {
            s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
        };
        assert_eq!(apply(&mut s), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            if owner == 7 {
                world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mFields.mAttributeMax = 10;
            } else if owner == 1 {
                world.player_mut(PlayerId::new(2).unwrap()).unwrap().kind.mKind = EeUnitsPlayerKindTag::Computer;
            } else {
                let mut nature = Box::new(Player::new());
                nature.rts.mPlayerID = 0;
                nature.rts.mNextUniqueID = 7;
                nature.lists = Some(Box::default());
                let source = world.player(slot).unwrap();
                nature.objects.mTechnologies = source.objects.mTechnologies;
                nature.objects.upgrades.clone_from(&source.objects.upgrades);
                world.set_player(destination, nature);
                world.initialize_player_groups(destination);
            }
        });
        apply(&mut s).unwrap();
        s.owner.inspect(|world| {
            let player = world.player(destination).unwrap();
            let saved = SavedUnitId::from_parts(destination, 7).raw();
            let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
            assert_eq!(unit.rts.mPlayer, Some(destination));
            assert_eq!(unit.rts.mTile, Some(TilePos::new(4, 5)));
            assert_eq!(world.upgrade(player.objects.upgrades[id as usize]).unwrap().fields.mRange, 6.);
            assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
        });
    }
}

#[test]
fn nature_creates_simple_blocking_mines_and_food_with_their_resource_amounts() {
    use ee_sim::{
        ids::{ClassId, TilePos},
        scenario::lists::ScenarioElementKind::Areas,
        unit_ids::EEUnitCategory::kUnitCategoryResource,
        world::{UnitClass, UnitClassUpgrade},
    };
    let slot = PlayerId::new(0).unwrap();
    for (id, resource, amount) in [(38, 4, 300_000), (50, 5, 300_000), (55, 2, 2500)] {
        let mut s = Session::new();
        let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
        let class_id = ClassId::new(id);
        s.owner.update(|world| {
            world.set_standalone_rate(2, 1.);
            install_square_map(world, 8);
            let mut class = UnitClass::new();
            let c = &mut class.fields;
            c.mUnitType = u32::from(id);
            c.mCategory = kUnitCategoryResource as u32;
            c.mFamily = 1;
            c.mBlocksTile = true;
            c.mIsDeletable = true;
            c.mTileSize = 1;
            c.mTechnology = 100_000;
            c.mHitPoints = 1;
            c.mResourceType = resource;
            c.mResourceAmount = amount;
            c.mTerrainTypes[0] = true;
            c.mBuildsOnElevation = true;
            world.unit_classes_mut().insert(class_id, class);
            let mut stats = UnitClassUpgrade::new(Some(class_id));
            stats.fields.mMaxHitPoints = 1;
            stats.fields.mScale = 1.;
            let upgrade = world.register_upgrade(stats);
            let mut nature = Box::new(Player::new());
            nature.rts.mPlayerID = 0;
            nature.rts.mNextUniqueID = 6;
            nature.lists = Some(Box::default());
            nature.objects.upgrades.resize(class_id.index() + 1, 0);
            nature.objects.upgrades[class_id.index()] = upgrade.raw_u64();
            let tree = world.tech_mut().new_tree();
            nature.objects.mTechnologies = Some(tree);
            let epoch = world.tech_mut().prepare_epoch(tree, 0);
            let citizen = world.tech_mut().prepare_node(epoch);
            world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
                ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
            world.tech_mut().index_database_node(epoch, 0, citizen);
            world.set_player(slot, nature);
            world.initialize_player_groups(slot);
            let store = world.scenario_mut();
            let area = store.new_element(Areas);
            store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(area);
            let a = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
            a.set_anchor(3, 4);
            a.mRect.mLeft = 3.;
            a.mRect.mRight = 3.;
            a.mRect.mTop = 4.;
            a.mRect.mBottom = 4.;
            let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
            obj.mUnits.items.clear();
            let f = &mut obj.mFields;
            f.mIsSelectOnMap = false;
            f.mOwner = 0;
            f.mClass = u32::from(id);
            f.mInAreaCheck = 1;
            f.mArea = 0;
            f.mHasAttributeCheck = 1;
            f.mAttribute = 2;
            f.mAttributeMin = 2000;
            f.mAttributeMax = 2001;
        });
        let seed = s.owner.inspect(|world| world.gameplay_seed());
        let apply = |s: &mut Session| {
            s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
        };
        assert_eq!(apply(&mut s), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 6);
            let f = &mut world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mFields;
            f.mHasAttributeCheck = u32::from(id == 38);
            f.mAttributeMax = 2000;
        });
        apply(&mut s).unwrap();
        s.owner.inspect(|world| {
            let player = world.player(slot).unwrap();
            let saved = SavedUnitId::from_parts(slot, 6).raw();
            let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
            assert_eq!(unit.rts.mPlayer, Some(slot));
            assert_eq!(unit.unit.mComplexUnit, None);
            assert_eq!(unit.rts.mTile, Some(TilePos::new(3, 4)));
            assert!(world.map().unwrap().tile(3, 4).unwrap().has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
            assert_eq!(unit.unit.mResourceType, resource as u32);
            assert_eq!(unit.unit.mResourceAmount, if id == 38 { 2000 } else { amount });
            assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
        });
    }
}

#[test]
fn stored_land_copies_keep_their_selection_and_skip_expired_and_dead_members() {
    use ee_sim::{ids::ClassId, scenario::lists::ScenarioElementKind::Areas};
    let slot = PlayerId::new(1).unwrap();
    let mut s = assert_created_unit(31, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand);
    let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    let saved = |seq| SavedUnitId::from_parts(slot, seq).raw();
    s.owner.update(|world| {
        world.units_mut().get_mut(s.key).unwrap().unit.mHitPoints = 0;
        let store = world.scenario_mut();
        let area = store.manager(s.round.victory.manager).unwrap().lists.list(Areas)[0];
        let a = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        a.mRect.mLeft = 2.;
        a.mRect.mRight = 5.;
        a.mRect.mBottom = 5.;
        let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
        obj.mFields.mOwner = 8; // the copy takes its owner from the source
        obj.mFields.mIsSelectOnMap = true;
        obj.mFields.mClass = 0;
        obj.mUnits.items = vec![saved(4), saved(5), saved(6), saved(7)];
        world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 4000, ..world.saved_physics() });
    });
    let apply = |s: &mut Session| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
    };
    // An unissued ID could otherwise resolve to the copy created just before it.
    assert_eq!(apply(&mut s), Err(EffectError::Unsupported { kind: 1, action: 0 }));
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), seed);
        assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 7);
        world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mUnits.items.pop();
    });
    apply(&mut s).unwrap();
    s.owner.update(|world| {
        assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 8);
        let obj = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        assert_eq!(obj.mUnits.items, [saved(4), saved(5), saved(6)]);
        obj.mUnits.items.push(saved(7));
    });
    apply(&mut s).unwrap();
    s.owner.inspect(|world| {
        let player = world.player(slot).unwrap();
        assert_eq!(player.rts.mNextUniqueID, 10);
        for seq in 7..10 {
            let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved(seq)).unwrap();
            assert_eq!(unit.rts.mPlayer, Some(slot));
            assert_eq!(unit.unit.mUnitClass, Some(ClassId::new(31)));
            assert!(unit.rts.mTile.is_some());
        }
        let obj = world.scenario().element(s.object).unwrap().as_object().unwrap();
        assert_eq!(obj.mUnits.items, [saved(4), saved(5), saved(6), saved(7)]);
    });
}

#[test]
fn loaded_creation_distinguishes_none_off_map_and_an_empty_placement_search() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    let slot = PlayerId::new(1).unwrap();
    for (id, category, off_map) in [(602, kUnitCategoryLand, true), (477, kUnitCategoryBuilding, false)] {
        let mut s = assert_created_unit(id, category);
        s.round.victory.manager = s.owner.update(|world| {
            let store = world.scenario_mut();
            let manager = ee_sim::scenario::stream::new_offline_manager(store);
            let object = store.new_element(Objects);
            store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(object);
            let f = &mut store.element_mut(object).unwrap().as_object_mut().unwrap().mFields;
            f.mIsSelectOnMap = false;
            f.mClass = u32::from(id);
            f.mOwner = 7;
            f.mMinCount = if off_map { 5 } else { 1 };
            f.mMaxCount = f.mMinCount;
            f.mInAreaCheck = u32::from(off_map);
            manager
        });
        let seed = s.owner.inspect(|world| world.gameplay_seed());
        let apply = |s: &mut Session, object| {
            let effect = s.schedule(EeScenarioEffectFields {
                mType: 1,
                mObjectAction: 0,
                mObject: object,
                ..Default::default()
            });
            s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
        };
        assert_eq!(apply(&mut s, 2), Err(EffectError::MissingObject(2)));
        apply(&mut s, 0).unwrap();
        assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
        apply(&mut s, 1).unwrap();
        s.owner.inspect(|world| {
            let store = world.scenario();
            let objects = store.manager(s.round.victory.manager).unwrap().lists.list(Objects);
            let created = &store.element(objects[1]).unwrap().as_object().unwrap().mUnits.items;
            let player = world.player(slot).unwrap();
            let count = if off_map { 5 } else { 0 };
            assert_eq!(player.rts.mNextUniqueID, 7 + count);
            assert_eq!(created.len(), count as usize);
            for &saved in created {
                let u = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
                assert_eq!((u.rts.mTileX, u.rts.mTileY), (-10000, -10000));
                assert!(u.rts.mTile.is_none());
                // Linked RTS units keep a chain node even without a map tile.
                assert!(u.rts.mTileNode.is_some() && u.tile_node.is_some());
                let map = world.map().unwrap();
                for x in 0..map.size() {
                    for y in 0..map.size() {
                        assert!(!map.tile(x, y).unwrap().has_unit(UnitHandle::from_u64(u.as_handle()).unwrap()));
                    }
                }
            }
        });
    }
}

#[test]
fn near_creation_reuses_stored_sight_or_rebuilds_an_adjacent_selection() {
    let slot = PlayerId::new(1).unwrap();
    let source = SavedUnitId::from_parts(slot, 6).raw();
    for (mode, stored) in [(0, true), (2, true), (2, false)] {
        let mut s = assert_created_unit(31, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand);
        let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
        let seed = s.owner.inspect(|world| world.gameplay_seed());
        let anchor = s.owner.update(|world| {
            let upgrade = world.player(slot).unwrap().objects.upgrades[31];
            world.upgrade_mut(upgrade).unwrap().fields.mLineOfSight = 1.25;
            let store = world.scenario_mut();
            let anchor = store.new_element(Objects);
            store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Objects).push(anchor);
            let obj = store.element_mut(anchor).unwrap().as_object_mut().unwrap();
            obj.mFields.mIsSelectOnMap = stored;
            obj.mFields.mIsDynamic = true;
            if stored {
                obj.mUnits.items.push(source);
            } else {
                obj.mFields.mInAreaCheck = 1;
                obj.mFields.mArea = 0;
                obj.mFields.mOwner = 7;
                obj.mFields.mClass = 31;
                obj.mFields.mMinCount = 1;
                obj.mFields.mMaxCount = 1;
            }
            let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
            obj.mUnits.items.clear();
            obj.mFields.mArea = u32::MAX;
            obj.mFields.mInAreaCheck = 0;
            obj.mFields.mNearCheck = 1;
            obj.mFields.mNearMode = mode;
            obj.mFields.mNearObject = 0; // self reference
            anchor
        });
        let apply = |s: &mut Session| {
            s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
        };
        assert_eq!(apply(&mut s), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 7);
            world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mFields.mNearObject = 1;
        });
        apply(&mut s).unwrap();
        s.owner.inspect(|world| {
            let player = world.player(slot).unwrap();
            let saved = SavedUnitId::from_parts(slot, 7).raw();
            let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
            let tile = unit.rts.mTile.unwrap();
            if mode == 2 {
                assert_eq!(tile.x.abs_diff(3).max(tile.y.abs_diff(4)), 1);
            } else {
                let mut tiles = Vec::new();
                ee_sim::units::uu_tiles::tiles_near_point(3., 4., 1.25, &mut tiles);
                assert!(tiles.contains(&[i32::from(tile.x), i32::from(tile.y)]));
            }
            assert_eq!(world.scenario().element(anchor).unwrap().as_object().unwrap().mUnits.items, [source]);
            assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
        });
    }
}

#[test]
fn continent_creation_requires_the_installed_sparse_area_before_drawing() {
    use ee_sim::{
        astar::{
            cm::{EeAStarCmRecord, EeAStarCmTable},
            cm_io,
            continent_grid::TilePoint,
        },
        ids::TilePos,
        scenario::{effect::apply_offline_with_inputs, lists::ScenarioElementKind::Areas, round::OfflineInputs},
        unit_ids::EEUnitCategory::kUnitCategoryLand,
    };
    let mut s = assert_created_unit(31, kUnitCategoryLand);
    let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
    let slot = PlayerId::new(1).unwrap();
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    let mut grid = EeAStarCmRecord::new();
    grid.width = 8;
    grid.height = 8;
    grid.continent_ids = Some(vec![1; 64].into());
    let handle = s.owner.update(|world| {
        let store = world.scenario_mut();
        let area = store.manager(s.round.victory.manager).unwrap().lists.list(Areas)[0];
        let f = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        f.set_anchor(4, 5);
        f.mSelectMode = 1;
        store.element_mut(s.object).unwrap().as_object_mut().unwrap().mUnits.items.clear();
        world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 4000, ..world.saved_physics() });
        world.areas_mut().alloc(EeAStarCmTable::Continents).1
    });
    let apply = |s: &mut Session, continents: Option<&EeAStarCmRecord>| {
        s.owner.update(|sim_world| {
            apply_offline_with_inputs(
                &s.owner,
                &mut s.round.victory,
                effect,
                false,
                &mut 0.,
                OfflineInputs { continents, ..Default::default() },
                sim_world,
            )
        })
    };
    let unsupported = Err(EffectError::Unsupported { kind: 1, action: 0 });
    assert_eq!(apply(&mut s, None), unsupported);
    assert_eq!(apply(&mut s, Some(&grid)), unsupported);
    grid.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(handle)];
    assert_eq!(apply(&mut s, Some(&grid)), unsupported);
    // Restore the continent through the same sparse area codec used by saves.
    let restore = |world: &mut World, points: &[TilePoint]| {
        let (_, source) = world.towns_mut().alloc_town(None::<ee_sim::ids::PlayerHandle>);
        world.towns_mut().get_mut(source).unwrap().area.tiles.set.create(points);
        let bytes = cm_io::area_bytes(world, source);
        world.towns_mut().remove_town(source);
        assert!(cm_io::read_area_bytes_in(world, handle, &bytes));
    };
    let anchor = TilePoint { x: 4, y: 5 };
    s.owner.update(|world| restore(world, &[anchor, TilePoint { x: 0, y: 0 }]));
    assert_eq!(apply(&mut s, Some(&grid)), unsupported);
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), seed);
        assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 7);
        restore(world, &[anchor]);
    });
    apply(&mut s, Some(&grid)).unwrap();
    s.owner.inspect(|world| {
        let player = world.player(slot).unwrap();
        let saved = SavedUnitId::from_parts(slot, 7).raw();
        let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
        assert_eq!(unit.rts.mTile, Some(TilePos::new(4, 5)));
        assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
    });
}

#[test]
fn blocking_creation_preserves_an_installed_path_graph_and_the_next_unit_id() {
    use ee_sim::{
        astar::{
            cm::{EeAStarCmRecord, EeAStarCmTable},
            pm,
        },
        unit_ids::EEUnitCategory::kUnitCategoryBuilding,
    };
    let mut s = assert_created_unit(34, kUnitCategoryBuilding);
    let effect = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
    let slot = PlayerId::new(1).unwrap();
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    s.owner.update(|world| {
        let object = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mUnits.items.clear();
        let (_, path) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);
        let mut grid = EeAStarCmRecord::new();
        grid.width = 8;
        grid.height = 8;
        grid.tables_mut().tables[EeAStarCmTable::PathAreas as usize] = vec![None, Some(path)];
        pm::install_standalone(world, grid);
    });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 1, action: 0 })
    );
    s.owner.inspect(|world| {
        assert_eq!(world.gameplay_seed(), seed);
        assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 7);
        assert_eq!(world.player(slot).unwrap().saved.mNumVitalBuildings, 1);
    });
}

#[test]
fn campaign_buildings_complete_and_occupy_the_whole_footprint() {
    for id in [34, 35, 36, 54, 62, 63, 64, 69, 245, 462, 830] {
        assert_created_unit(id, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryBuilding);
    }
}

fn assert_created_unit(id: u16, category: ee_sim::unit_ids::EEUnitCategory) -> Session {
    create_unit_in(Session::new(), id, category)
}

fn create_unit_in(mut s: Session, id: u16, category: ee_sim::unit_ids::EEUnitCategory) -> Session {
    use ee_sim::{
        ids::{ClassId, TilePos},
        scenario::lists::ScenarioElementKind::Areas,
        unit_ids::{EEUnitCategory, EEUnitMovementFlag},
        units::player_lists::PlayerList,
        world::{UnitClass, UnitClassUpgrade},
    };
    let slot = PlayerId::new(1).unwrap();
    let class_id = ClassId::new(id);
    let building = category == EEUnitCategory::kUnitCategoryBuilding;
    let marker = building && matches!(id, 237 | 476 | 477);
    let structure = building && !marker;
    // dbobjects class, footprint, technology, and full health.
    let (span, tech, hp) = match id {
        34 => (2, 1071, 1500),
        35 => (2, 1025, 4000),
        36 => (2, 2023, 2000),
        54 => (2, 2054, 1250),
        62 => (2, 3101, 1000),
        63 => (2, 4033, 1250),
        64 => (2, 3014, 1250),
        69 => (2, 13029, 6000),
        245 => (4, 3104, 3500),
        462 => (1, 4063, 1750),
        830 => (1, 100_000, 500),
        _ => (1, 0, 70),
    };
    let (left, top) = if span == 4 { (5, 6) } else { (3, 4) };
    let vital = structure && !matches!(id, 62 | 462 | 830);
    let ship = matches!(category, EEUnitCategory::kUnitCategoryNaval | EEUnitCategory::kUnitCategoryNavalTransport);
    let plane = category == EEUnitCategory::kUnitCategoryAirplane;
    let air = plane
        || matches!(
            category,
            EEUnitCategory::kUnitCategoryHelicopter | EEUnitCategory::kUnitCategoryHelicopterTransport
        );
    let fighter = category == EEUnitCategory::kUnitCategoryPlanetSpaceship;
    let space = fighter
        || matches!(category, EEUnitCategory::kUnitCategorySpaceship | EEUnitCategory::kUnitCategorySpaceTransport);
    let controller = match id {
        680 => 1,
        758 => 3,
        _ => 0,
    };
    let terrain = if ship || id == 36 {
        ee_sim::game_ids::EETerrainType::kTerrainDeepWater as usize
    } else if space {
        ee_sim::game_ids::EETerrainType::kTerrainSpace as usize
    } else if structure {
        3
    } else {
        0
    };
    let domain = if space {
        EEUnitMovementFlag::kMovementSpace
    } else if air {
        EEUnitMovementFlag::kMovementAir
    } else if ship {
        EEUnitMovementFlag::kMovementSea
    } else {
        EEUnitMovementFlag::kMovementLand
    };
    let area = s.owner.update(|world| {
        world.set_standalone_rate(2, 1.);
        install_square_map(world, if span == 4 { 16 } else { 8 });
        let mut class = UnitClass::new();
        let c = &mut class.fields;
        c.mUnitType = u32::from(id);
        c.mCategory = category as u32;
        c.mTileSize = span;
        c.mIsComplex = 1;
        c.mIsDeletable = true;
        if marker {
            c.mFamily = ee_sim::unit_ids::EEUnitFamily::kUnitFamilyAmbient as u32;
            c.mIsDecoration = matches!(id, 476 | 477);
            c.mBlocksTile = id == 237;
        } else if structure {
            use ee_sim::unit_ids::EEUnitFamily::*;
            c.mIsTower = id == 462;
            c.mFamily = if c.mIsTower { kUnitFamilyTowers } else { kUnitFamilyBuilding } as u32;
            c.mDomains = if c.mIsTower { EEUnitMovementFlag::kMovementLand as u8 } else { 0 };
            c.mIsLandBuildingClass = true;
            c.mBlocksTile = true;
            c.mIsCollidable = true;
            c.mIsVital = vital;
            c.mTechnology = tech;
            if id == 245 {
                c.mWonderBonus = 6;
                c.mWonderUnitSet = 54;
            }
            let map = world.map_mut().unwrap();
            for x in left..left + span {
                for y in top..top + span {
                    let tile = map.tile_mut(i64::from(x), i64::from(y)).unwrap();
                    tile.set_terrain_type(terrain as i32);
                    if id == 36 {
                        tile.set_height(-2.);
                        map.terrain.set_is_water(x as u32, y as u32, true);
                    }
                }
            }
            if id == 36 {
                for x in left..=left + span {
                    for y in top..=top + span {
                        map.terrain.set_z(x as u32, y as u32, -2.);
                    }
                }
            }
        } else if air || space {
            c.mDomains = domain as u8;
            c.mCruiseAltitude = if space && !fighter { 0.4 } else { 2. };
            if space {
                let map = world.map_mut().unwrap();
                map.tile_mut(3, 4).unwrap().set_terrain_type(terrain as i32);
                map.terrain.set_is_space(3, 4, true);
            }
            if plane || fighter {
                c.mAirTrafficType = controller as i32 + 1;
                c.mWeight = 3;
                c.mAmmunition = if matches!(id, 83 | 130 | 380) { 4 } else { 0 };
            }
        } else if ship {
            c.mDomains = EEUnitMovementFlag::kMovementSea as u8;
            c.mWaterKind = match id {
                234 => 2,
                123 | 241 | 324 => 1,
                _ => 0,
            };
            let map = world.map_mut().unwrap();
            let tile = map.tile_mut(3, 4).unwrap();
            tile.set_terrain_type(terrain as i32);
            tile.set_height(-2.);
            map.terrain.set_is_water(3, 4, true);
            for y in 4..=5 {
                for x in 3..=4 {
                    map.terrain.set_z(x, y, -2.);
                }
            }
        } else {
            c.mDomains = EEUnitMovementFlag::kMovementLand as u8;
        }
        c.mTransportCapacity = match id {
            111 => 12,
            113 => 14,
            313 => 10,
            215 => 4,
            756 => 30,
            _ => 0,
        };
        c.mTerrainTypes[terrain] = true;
        c.mBuildsOnElevation = !structure || matches!(id, 36 | 462 | 830);
        c.mHitPoints = hp;
        world.unit_classes_mut().insert(class_id, class);
        world.initialize_player_groups(slot);
        let player = world.player_mut(slot).unwrap();
        player.lists = Some(Box::default());
        player.rts.mNextUniqueID = 6;
        let store = world.scenario_mut();
        let area = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(area);
        let region = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        region.set_anchor(left, top);
        region.mRect.mLeft = left as f32;
        region.mRect.mRight = (left + span - 1) as f32;
        region.mRect.mTop = top as f32;
        region.mRect.mBottom = (top + span - 1) as f32;
        let obj = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
        obj.mUnits.items.clear();
        let f = &mut obj.mFields;
        f.mIsSelectOnMap = false;
        f.mIsDynamic = false;
        f.mOwner = 7;
        f.mClass = u32::from(id);
        f.mMinCount = 1;
        f.mMaxCount = 1;
        f.mInAreaCheck = 1;
        f.mArea = 0;
        area
    });
    let create = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 0, ..Default::default() });
    s.owner.update(|world| world.restore_gameplay_seed(37));
    let apply = |s: &mut Session, effect| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world))
    };
    assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        assert_eq!(world.unit_count(), 1);
        let mut stats = UnitClassUpgrade::new(Some(class_id));
        stats.fields.mMaxHitPoints = hp;
        if plane || fighter {
            stats.fields.mFlightTime = 125;
        }
        if ship || air || space || structure {
            stats.fields.mTerrainMask = 1 << terrain;
        }
        stats.fields.mScale = 1.;
        let upgrade = world.register_upgrade(stats);
        let upgrades = &mut world.player_mut(slot).unwrap().objects.upgrades;
        upgrades.resize(class_id.index() + 1, 0);
        upgrades[class_id.index()] = upgrade.raw_u64();
    });
    assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
    s.owner.update(|world| {
        let tree = world.tech_mut().new_tree();
        world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        world.player_mut(slot).unwrap().rts.mNextUniqueID = 5;
    });
    assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        assert_eq!(world.unit_count(), 1);
        world.player_mut(slot).unwrap().rts.mNextUniqueID = 6;
        world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mRect.mLeft = -1.;
    });
    assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
    s.owner.update(|world| {
        assert_eq!(world.gameplay_seed(), 37);
        world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mRect.mLeft = left as f32;
    });
    if structure && tech != 100_000 {
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            let tree = world.player(slot).unwrap().objects.mTechnologies.unwrap();
            let epoch = world.tech().tree_fields(tree).epochs()[0];
            let node = world.tech_mut().prepare_node(epoch);
            let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
            fields.mID = tech;
            fields.mKind = if id == 245 { 4 } else { 1 };
            world.tech_mut().index_database_node(epoch, 0, node);
        });
    }
    if id == 245 {
        use ee_sim::app::unit_sets::{DbUnitSet, ReplaceSets};
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            let mut sets = vec![DbUnitSet::default(); 55];
            sets[54].mID = 54;
            ReplaceSets(&sets).apply_in(world);
            world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 12345, ..world.saved_physics() });
        });
    }
    if span == 2 {
        // (5,6) is valid, but the allocated grid extends past the mesh
        // at its far corner. Reject before shuffling placement candidates.
        s.owner.update(|world| {
            let rect = &mut world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mRect;
            rect.mRight = 5.;
            rect.mBottom = 6.;
        });
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), 37);
            let rect = &mut world.scenario_mut().element_mut(area).unwrap().as_area_mut().unwrap().mFields.mRect;
            rect.mRight = 4.;
            rect.mBottom = 5.;
        });
    }
    if plane || fighter {
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            let atc = world.atcs_mut().insert(Default::default());
            world.player_mut(slot).unwrap().objects.mAirTraffic[controller] = Some(atc);
        });
    }
    if air {
        s.owner.update(|world| world.map_mut().unwrap().terrain.set_is_space(3, 4, true));
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| world.map_mut().unwrap().terrain.set_is_space(3, 4, false));
    }
    if ship || air || space {
        s.owner.update(|world| {
            world.class_mut(class_id).unwrap().fields.mDomains = EEUnitMovementFlag::kMovementLand as u8;
        });
        assert_eq!(apply(&mut s, create), Err(EffectError::Unsupported { kind: 1, action: 0 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), 37);
            assert_eq!(world.unit_count(), 1);
            assert_eq!(world.player(slot).unwrap().rts.mNextUniqueID, 6);
            world.class_mut(class_id).unwrap().fields.mDomains = domain as u8;
        });
    }
    apply(&mut s, create).unwrap();
    let saved = SavedUnitId::from_parts(slot, 6).raw();
    s.owner.inspect(|world| {
        assert!(WorldView::from_world(world).is_none());
        let player = world.player(slot).unwrap();
        assert_eq!(player.rts.mNextUniqueID, 7);
        assert!(player.lists.as_deref().unwrap()[PlayerList::Pending].is_empty());
        assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
        let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
        assert_eq!(unit.unit.mUnitClass, Some(class_id));
        if building {
            assert_eq!(unit.complex.mRegenerationTimer, 1000);
        }
        if structure {
            assert!(unit.complex.mIsBuilt);
            assert_eq!(player.saved.mNumVitalBuildings, i32::from(vital));
            let map = world.map().unwrap();
            for x in left..left + span {
                for y in top..top + span {
                    let tile = map.tile(i64::from(x), i64::from(y)).unwrap();
                    assert!(tile.has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
                    if span > 1 {
                        assert_eq!(tile.height(), if id == 36 { -2. } else { 0. });
                    }
                }
            }
            if id == 36 {
                assert_eq!(unit.physical_model.location.m[2][3], 0.);
            }
            if id == 245 {
                assert_eq!(unit.complex.mCloaked, 12345);
                assert!(player.fields.mHealsUnits);
                assert_eq!(player.objects.mHealedUnitSet, ee_sim::ids::UnitSetHandle::from_raw(55));
            }
        }
        if matches!(
            category,
            EEUnitCategory::kUnitCategoryLandTransport
                | EEUnitCategory::kUnitCategoryNavalTransport
                | EEUnitCategory::kUnitCategoryHelicopterTransport
                | EEUnitCategory::kUnitCategorySpaceTransport
        ) {
            assert!(unit.complex.mCargo.is_empty());
            assert_eq!(unit.complex.mCargoRoom, world.class(class_id).unwrap().fields.mTransportCapacity);
        }
        if air {
            let pose = &unit.physical_model.location.m;
            assert_eq!(unit.complex.mPlanetID, 1);
            // From (3, 4) toward the center (4, 4), local +Y points east.
            assert!(pose[0][1] > 0.99 && pose[1][1].abs() < 0.001);
            if plane {
                assert_eq!(unit.complex.mFlightTime, 125);
                assert_eq!(unit.complex.mAmmunition, if matches!(id, 83 | 130 | 380) { 4 } else { 0 });
            }
        }
        if plane || fighter {
            let atc = player.objects.mAirTraffic[controller].unwrap();
            assert_eq!(world.atcs().get(atc).unwrap().used_cargo, 3);
        }
        if space {
            assert_eq!(world.map().unwrap().tile(3, 4).unwrap().terrain_type(), terrain as i32);
        }
        if ship {
            let pose = &unit.physical_model.location.m;
            assert_eq!(world.map().unwrap().terrain.mesh_z(pose[0][3], pose[1][3]), -2.);
            assert_eq!(pose[2][3], 0.);
        }
        assert_eq!(unit.rts.mPlayer, Some(slot));
        assert_eq!(unit.rts.mTile, Some(TilePos::new(left as u16, top as u16)));
        assert!(world
            .map()
            .unwrap()
            .tile(i64::from(left), i64::from(top))
            .unwrap()
            .has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
    });
    let lock = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 7, mStance: 2, ..Default::default() });
    apply(&mut s, lock).unwrap();
    s.owner.inspect(|world| {
        let player = world.player(slot).unwrap();
        let unit = ee_sim::units::player_units::player_unit_in(world, player.handle(), saved).unwrap();
        assert!(unit.complex.mIsLocked);
    });
    s
}

#[test]
fn conversion_retargets_the_installed_scenario_at_physics_flush() {
    assert_transfer(31, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand, false);
}

#[test]
fn conversion_rebuilds_a_dynamic_selection_before_moving_the_unit() {
    assert_transfer(31, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand, true);
}

#[test]
fn conversion_retargets_both_campaign_flares_after_flush() {
    for id in [476, 477] {
        assert_transfer(id, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryBuilding, false);
    }
}

#[test]
fn conversion_keeps_campaign_land_specialists_and_their_scenario_variables() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for (id, category) in [
        (32, kUnitCategoryLandCitizen),
        (480, kUnitCategoryLandCitizen),
        (216, kUnitCategoryLandPriest),
        (303, kUnitCategoryLandPriest),
        (160, kUnitCategoryLandMilitaryHero),
        (685, kUnitCategoryLandMilitaryHero),
    ] {
        assert_transfer(id, category, false);
    }
}

#[test]
fn conversion_keeps_surface_fleets_and_empty_transports_on_water() {
    use ee_sim::unit_ids::EEUnitCategory::*;
    for id in [123, 241, 324] {
        assert_transfer(id, kUnitCategoryNaval, false);
    }
    for id in [111, 313] {
        assert_transfer(id, kUnitCategoryNavalTransport, false);
    }
}

#[test]
fn conversion_requires_a_complete_unoccupied_building_footprint() {
    for id in [34, 54, 62, 63, 64] {
        assert_transfer(id, ee_sim::unit_ids::EEUnitCategory::kUnitCategoryBuilding, false);
    }
}

fn assert_transfer(id: u16, category: ee_sim::unit_ids::EEUnitCategory, rebuild: bool) {
    use ee_sim::{
        ids::{ClassId, TilePos},
        unit_ids::EEUnitCategory,
        units::player_units::player_unit_in,
        world::UnitClassUpgrade,
    };
    let mut s = assert_created_unit(id, category);
    let class = ClassId::new(id);
    let building = s.owner.inspect(|world| world.class(class).unwrap().fields.mTileSize == 2);
    let ship = matches!(category, EEUnitCategory::kUnitCategoryNaval | EEUnitCategory::kUnitCategoryNavalTransport);
    let target = PlayerId::new(2).unwrap();
    let saved = SavedUnitId::from_parts(PlayerId::new(1).unwrap(), 6).raw();
    let convert = s.schedule(EeScenarioEffectFields { mType: 1, mObjectAction: 9, mNewOwner: 8, ..Default::default() });
    let run = |s: &mut Session| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, convert, false, &mut 0., sim_world))
    };
    assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
    let other = s.owner.update(|world| {
        let store = world.scenario_mut();
        let manager = store.new_manager();
        let other = store.new_element(Objects);
        store.manager_mut(manager).unwrap().lists.list_mut(Objects).push(other);
        store.element_mut(other).unwrap().as_object_mut().unwrap().mUnits.items.push(saved);
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = 2;
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.lists = Some(Box::default());
        player.rts.mNextUniqueID = 15;
        let tree = world.tech_mut().new_tree();
        player.objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        if building {
            let tech = world.class(class).unwrap().fields.mTechnology;
            let node = world.tech_mut().prepare_node(epoch);
            let fields = &mut world.tech_mut().node_data_mut(node).unwrap().fields;
            fields.mID = tech;
            fields.mKind = 1;
            world.tech_mut().index_database_node(epoch, 0, node);
        }
        let mut stats = UnitClassUpgrade::new(Some(class));
        stats.fields.mMaxHitPoints = 100;
        if ship {
            stats.fields.mTerrainMask = 1 << ee_sim::game_ids::EETerrainType::kTerrainDeepWater as usize;
        }
        stats.fields.mScale = 1.;
        player.objects.upgrades.resize(class.index() + 1, 0);
        player.objects.upgrades[class.index()] = world.register_upgrade(stats).raw_u64();
        world.set_player(target, player);
        world.initialize_player_groups(target);
        let from = world.player(PlayerId::new(1).unwrap()).unwrap();
        let handle = player_unit_in(world, from.handle(), saved).unwrap().as_handle();
        let health = world.class(class).unwrap().fields.mHitPoints;
        let source = world.units_mut().get_by_handle_mut(handle).unwrap();
        source.unit.mHitPoints = health / 2;
        source.complex.mUnitVariables = vec![3, 9, 12];
        other
    });
    s.owner.update(|world| {
        let object = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mFields.mNearCheck = 1;
        object.mFields.mNearObject = 0;
    });
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    assert_eq!(run(&mut s), Err(EffectError::UnsupportedObject(0)));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    s.owner.update(|world| {
        let object = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mFields.mNearCheck = 0;
        object.mFields.mIsDynamic = rebuild;
        if rebuild {
            object.mUnits.items.clear();
        }
    });
    if building {
        // The old owner's town lookup needs the session's continent data.
        assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(target).unwrap().rts.mNextUniqueID, 15);
            let mut terrain = ee_sim::astar::cm::EeAStarCmRecord::new();
            terrain.width = 8;
            terrain.height = 8;
            terrain.continent_ids = Some(vec![0; 64].into());
            ee_sim::astar::pm::install_standalone(world, terrain);
        });
        // Break only the last tile. The origin is still present and the
        // simulation must reject the entire transfer before consuming an ID.
        let handle = s.owner.update(|world| {
            let slot = PlayerId::new(1).unwrap();
            let handle = player_unit_in(world, world.player_key(slot).unwrap(), saved).unwrap().as_handle();
            assert!(world
                .map_mut()
                .unwrap()
                .tile_mut(4, 5)
                .unwrap()
                .remove_unit_raw(UnitHandle::from_u64(handle).unwrap()));
            handle
        });
        assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(target).unwrap().rts.mNextUniqueID, 15);
            world.map_mut().unwrap().tile_mut(4, 5).unwrap().add_unit_raw(UnitHandle::from_u64(handle).unwrap());
            world.units_mut().get_by_handle_mut(handle).unwrap().complex.mBuildQueue.push(Default::default());
        });
        assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(target).unwrap().rts.mNextUniqueID, 15);
            world.units_mut().get_by_handle_mut(handle).unwrap().complex.mBuildQueue.clear();
        });
    } else if category == EEUnitCategory::kUnitCategoryBuilding {
        // A blocking building cannot share this conversion path. Reject
        // before consuming the recipient's first free ID or touching the map.
        s.owner.update(|world| world.class_mut(class).unwrap().fields.mBlocksTile = true);
        assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(target).unwrap().rts.mNextUniqueID, 15);
            world.class_mut(class).unwrap().fields.mBlocksTile = false;
        });
    }
    if ship {
        s.owner.update(|world| world.map_mut().unwrap().terrain.set_is_water(3, 4, false));
        assert_eq!(run(&mut s), Err(EffectError::Unsupported { kind: 1, action: 9 }));
        s.owner.update(|world| {
            assert_eq!(world.gameplay_seed(), seed);
            assert_eq!(world.player(target).unwrap().rts.mNextUniqueID, 15);
            world.map_mut().unwrap().terrain.set_is_water(3, 4, true);
        });
    }
    run(&mut s).unwrap();
    s.owner.inspect(|world| {
        assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [saved]);
    });
    s.owner.update(|sim_world| ee_sim::app::active::flush_scenario(&s.owner, s.round.victory.manager, sim_world));
    s.owner.inspect(|world| {
        let replacement = SavedUnitId::from_parts(target, 15).raw();
        assert_eq!(world.scenario().element(other).unwrap().as_object().unwrap().mUnits.items, [saved]);
        assert_eq!(world.scenario().element(s.object).unwrap().as_object().unwrap().mUnits.items, [replacement]);
        let owner = world.player(target).unwrap();
        let unit = player_unit_in(world, owner.handle(), replacement).unwrap();
        assert_eq!(unit.rts.mPlayer, Some(target));
        assert_eq!(unit.unit.mUnitClass, Some(class));
        assert_eq!(unit.rts.mTile, Some(TilePos::new(3, 4)));
        assert_eq!(unit.unit.mHitPoints, 50);
        if building {
            assert!(unit.complex.mIsBuilt);
            assert!(unit.complex.mBuildQueue.is_empty());
            for (x, y) in [(3, 4), (3, 5), (4, 4), (4, 5)] {
                assert!(world
                    .map()
                    .unwrap()
                    .tile(x, y)
                    .unwrap()
                    .has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
            }
        }
        if ship {
            let pose = &unit.physical_model.location.m;
            assert_eq!(world.map().unwrap().terrain.mesh_z(pose[0][3], pose[1][3]), -2.);
            assert_eq!(pose[2][3], 0.);
            assert!(unit.complex.mCargo.is_empty());
            assert_eq!(unit.complex.mCargoRoom, world.class(class).unwrap().fields.mTransportCapacity);
        }
        assert_eq!(unit.complex.mUnitVariables, [3, 9, 12]);
        assert!(world.map().unwrap().tile(3, 4).unwrap().has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
    });
}

#[test]
fn chat_validates_tokens_before_drawing_then_publishes_only_local_lines_in_order() {
    use ee_sim::world::outputs::Output;
    let mut s = Session::new();
    let chat = s.schedule(EeScenarioEffectFields {
        mType: 4,
        mMediaAction: 3,
        mMessagePlayer: 5,
        mDuration: 3,
        // Chat has no speaker even when its text references an object.
        mObject: u32::MAX,
        ..Default::default()
    });
    s.owner.update(|world| {
        let store = world.scenario_mut();
        let object = store.element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mUnits.items = vec![s.saved];
        object.mFields.mL64 = 42;
        object.mFields.mNearCheck = 1;
        object.mFields.mNearObject = 0;
        store.element_mut(chat).unwrap().as_effect_mut().unwrap().mMessage.assign_bytes(b"Scouts: /#OC0042.");
    });
    let send = |s: &mut Session| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, chat, false, &mut 0., sim_world))
    };
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    assert_eq!(send(&mut s), Err(EffectError::UnsupportedObject(0)));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    s.owner.update(|world| {
        let object = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mFields.mNearCheck = 0;
    });
    for (recipient, seconds, text) in
        [(7, 3, b"Scouts: /#OC0042.".as_slice()), (8, 4, b"Remote only"), (7, 0, b"Enter town")]
    {
        s.owner.update(|world| {
            let e = world.scenario_mut().element_mut(chat).unwrap().as_effect_mut().unwrap();
            e.mFields.mMessagePlayer = recipient;
            e.mFields.mDuration = seconds;
            e.mMessage.assign_bytes(text);
        });
        send(&mut s).unwrap();
    }
    s.owner.update(|world| {
        let store = world.scenario_mut();
        store.element_mut(chat).unwrap().as_effect_mut().unwrap().mMessage.assign_bytes(b"Replaced");
        let scene = store.manager(s.round.victory.manager).unwrap();
        assert!(scene.messages.items.is_empty());
        assert!(scene.data.mLastChatText.bytes().is_empty());
        assert_eq!(
            world.take_outputs().unwrap(),
            [
                Output::ScenarioChatLog { text: b"Scouts: 1.".to_vec(), duration_ms: 3000 },
                Output::ScenarioDisplay(b"Enter town".to_vec()),
            ]
        );
    });
}

#[test]
fn flares_use_the_area_center_or_the_carrier_and_announce_only_to_the_selected_seat() {
    use ee_sim::{
        ids::TilePos,
        scenario::{area_fields::EeScenarioAreaRect, lists::ScenarioElementKind::Areas},
        units::player_events::{AlertSound, EeUnitsPlayerEventList},
        world::outputs::{Output, PlayerAlert},
    };
    let mut s = Session::new();
    let local = PlayerId::new(1).unwrap();
    let remote = PlayerId::new(2).unwrap();
    s.owner.update(|world| {
        install_task_map(world);
        let mut player = Box::new(Player::new());
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.rts.mPlayerID = 2;
        world.set_player(remote, player);
        let mut carrier = Box::new(Unit::new(true));
        carrier.rts.mTile = Some(TilePos::new(3, 5));
        carrier.rts.mTileX = 3;
        carrier.rts.mTileY = 5;
        let (key, _) = world.units_mut().insert(carrier, false);
        world.units_mut().get_mut(s.key).unwrap().complex.mContainer = Some(key);
        let store = world.scenario_mut();
        let area = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(area);
        let f = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        f.set_anchor(1, 1);
        f.set_rectangle(EeScenarioAreaRect { mLeft: 2., mTop: 2., mRight: 6., mBottom: 5. });
    });
    let flare = |player, area| {
        s.schedule(EeScenarioEffectFields {
            mType: 2,
            mPlayerAction: 11,
            mPlayer: player,
            mUsesLocationArea: area,
            mLocationArea: 0,
            mLocationObject: 0,
            ..Default::default()
        })
    };
    let any = flare(5, true);
    let center = flare(7, true);
    let object = flare(7, false);
    let away = flare(8, true);
    let send = |s: &mut Session, id| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world))
    };
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    assert_eq!(send(&mut s, any), Err(EffectError::Unsupported { kind: 2, action: 11 }));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    let channel = s.owner.update(|world| {
        for seat in [local, remote] {
            let events = EeUnitsPlayerEventList::new(world);
            world.player_mut(seat).unwrap().events = events;
        }
        let Output::PlayerAlert(PlayerAlert::Open(channel)) = world.take_outputs().unwrap().remove(0) else {
            panic!("local alerts")
        };
        channel
    });
    for id in [center, away, object] {
        send(&mut s, id).unwrap();
    }
    s.owner.update(|world| {
        let alerts = |seat| world.player(seat).unwrap().events.events.as_deref().unwrap();
        assert_eq!(alerts(remote).events.len(), 1);
        assert_eq!(alerts(remote).ping, 0.);
        assert_eq!(alerts(local).ping, 20000.);
        assert_eq!(
            alerts(local).events.iter().map(|(_, e)| (e.kind, e.source_x, e.source_y, e.time)).collect::<Vec<_>>(),
            [(3, 3, 5, 15000.), (3, 4, 3, 15000.)]
        );
        let expected = [(4, 3), (3, 5)]
            .into_iter()
            .flat_map(|(x, y)| {
                [
                    PlayerAlert::StopPing,
                    PlayerAlert::PlayIfIdle { channel, sound: AlertSound::Flare },
                    PlayerAlert::Ping { x, y },
                ]
            })
            .map(Output::PlayerAlert)
            .collect::<Vec<_>>();
        assert_eq!(world.take_outputs().unwrap(), expected);
    });
}

#[test]
fn camera_tracks_a_saved_unit_from_the_terrain_center_then_runs_a_key_path() {
    use ee_base::math::types::Ge3DPoint;
    use ee_sim::{
        ids::ClassId,
        scenario::{area_fields::EeScenarioAreaRect, lists::ScenarioElementKind::Areas},
        world::outputs::{Output, ScenarioCamera::*},
    };
    let mut s = Session::new();
    install_upgrades(&s);
    s.owner.update(|world| {
        let store = world.scenario_mut();
        let area = store.new_element(Areas);
        let target = store.new_element(Objects);
        let lists = &mut store.manager_mut(s.round.victory.manager).unwrap().lists;
        lists.list_mut(Areas).push(area);
        lists.list_mut(Objects).push(target);
        let f = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        f.set_anchor(1, 1);
        f.set_rectangle(EeScenarioAreaRect { mLeft: 2., mTop: 2., mRight: 6., mBottom: 5. });
        let obj = store.element_mut(target).unwrap().as_object_mut().unwrap();
        obj.mFields.mIsSelectOnMap = true;
        obj.mUnits.items = vec![s.saved];
    });
    let camera = EeScenarioEffectFields {
        mType: 2,
        mPlayerAction: 1,
        mPlayer: 7,
        mLocationObject: 1,
        mTargetArea: 0,
        mUsesTargetArea: true,
        mUsesLocationArea: false,
        mIsAttack: true,
        mUsesFavorites: false,
        mIntValue1: 4,
        mIntValue2: 101,
        ..Default::default()
    };
    let missing_map = s.schedule(EeScenarioEffectFields { mPlayer: 5, ..camera });
    let local = s.schedule(camera);
    let away = s.schedule(EeScenarioEffectFields { mPlayer: 8, ..camera });
    let path = s.schedule(EeScenarioEffectFields { mTargetObject: 1, mUsesTargetArea: false, ..camera });
    let send = |s: &mut Session, id| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world))
    };
    let seed = s.owner.inspect(|world| world.gameplay_seed());
    assert_eq!(send(&mut s, missing_map), Err(EffectError::Unsupported { kind: 2, action: 1 }));
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), seed);
    s.owner.update(install_task_map);
    send(&mut s, away).unwrap();
    assert_eq!(s.owner.update(World::take_outputs), None);
    send(&mut s, local).unwrap();
    let unit = SavedUnitId::new(s.saved);
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [
            Output::ScenarioCamera(ResetPath),
            Output::ScenarioCamera(CinematicMode),
            Output::ScenarioCamera(Move {
                units: [Some(unit), None],
                points: [Ge3DPoint { x: -10000., y: 0., z: 0. }, Ge3DPoint { x: 4.5, y: 3.5, z: 2. }],
                tracking: [true, false],
                duration: 4,
                zoom: 1.
            })
        ]
    );
    s.owner.update(|world| world.unit_classes_mut().get_mut(ClassId::new(3)).unwrap().fields.mUnitType = 0x167);
    send(&mut s, path).unwrap();
    assert_eq!(
        s.owner.update(World::take_outputs).unwrap(),
        [Output::ScenarioCamera(ResetPath), Output::ScenarioCamera(Path { zoom: Some(1.), keys: vec![(unit, 4)] }),]
    );
}

fn graphic_effect(row: u32, area: bool) -> EeScenarioEffectFields {
    EeScenarioEffectFields {
        mType: 5,
        mGameAction: 3,
        mPlacedEffect: row,
        mUsesPlaceArea: area,
        mPlaceArea: 0,
        mPlaceObject: 0,
        ..Default::default()
    }
}

fn install_graphics(s: &Session) {
    use ee_sim::world::graphic_effects::EffectRow;
    let row = |kind| {
        let mut row = EffectRow { fields: Default::default(), object: 0, linked: [0; 3] };
        row.fields.mKind = kind;
        Some(row)
    };
    s.owner.shared().graphic_effects.replace(vec![None, row(1), row(0x2a), row(0x21)]);
}

#[test]
fn area_graphics_use_the_same_draws_and_cache_with_or_without_presentation() {
    use ee_sim::scenario::{area_fields::EeScenarioAreaRect, lists::ScenarioElementKind::Areas};
    let mut s = Session::new();
    let area = s.owner.update(|world| {
        let store = world.scenario_mut();
        let id = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(id);
        let fields = &mut store.element_mut(id).unwrap().as_area_mut().unwrap().mFields;
        fields.set_anchor(1, 1);
        fields.set_rectangle(EeScenarioAreaRect { mLeft: 1., mTop: 2., mRight: 3., mBottom: 3. });
        id
    });
    let place = s.schedule(graphic_effect(1, true));
    let weather = s.schedule(graphic_effect(2, true));
    let gap = s.schedule(graphic_effect(0, true));
    let fire = |s: &mut Session, id| {
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, id, false, &mut 0., sim_world))
    };
    s.owner.update(|world| world.restore_gameplay_seed(91));
    let missing = Err(EffectError::Unsupported { kind: 5, action: 3 });
    assert_eq!(fire(&mut s, place), missing);
    install_graphics(&s);
    assert_eq!(fire(&mut s, place), missing);
    fire(&mut s, gap).unwrap();
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), 91);
    s.owner.update(|world| {
        install_task_map(world);
        world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 123, ..world.saved_physics() })
    });
    fire(&mut s, weather).unwrap();
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), 91);
    fire(&mut s, place).unwrap();

    let mut tiles = [[1, 2], [1, 3], [2, 2], [2, 3], [3, 2], [3, 3]];
    let mut expected = ee_base::random::RandomStream::default();
    expected.set_seed(91);
    for at in 1..tiles.len() {
        let pick = expected.generate_int(0, at as i32);
        tiles.swap(at, pick as usize);
    }
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), expected.seed());
    assert_eq!(s.owner.update(World::take_outputs), None);
    s.owner.inspect(|world| {
        let record = world.scenario().element(area).unwrap().as_area().unwrap();
        assert_eq!(record.mFields.mTilesTime, 123);
        assert_eq!(record.mTiles.items.len(), 6);
    });
    s.owner.update(|world| world.restore_gameplay_seed(91));
    let sink = Graphics::new(&s.owner, s.object);
    s.owner.update(|sim_world| apply_offline(&sink, &mut s.round.victory, weather, false, &mut 0., sim_world).unwrap());
    s.owner.update(|sim_world| apply_offline(&sink, &mut s.round.victory, place, false, &mut 0., sim_world).unwrap());
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), expected.seed());
    use GraphicEvent::*;
    let [x, y] = tiles[0];
    assert_eq!(
        *sink.seen.lock().unwrap(),
        [
            Load(2),
            Weather(2, vec![[1, 2], [1, 3], [2, 2], [2, 3], [3, 2], [3, 3]]),
            Unload(2),
            Load(1),
            Placed(1, [x as f32 + 0.5, y as f32 + 0.5, 2.]),
            Unload(1),
        ]
    );
}

#[test]
fn continent_graphics_refresh_the_area_from_the_explicit_round_input() {
    use ee_sim::scenario::{
        effect::apply_offline_with_inputs, lists::ScenarioElementKind::Areas, round::OfflineInputs,
    };
    let mut s = Session::new();
    install_graphics(&s);
    let area = s.owner.update(|world| {
        install_task_map(world);
        let store = world.scenario_mut();
        let id = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(id);
        let fields = &mut store.element_mut(id).unwrap().as_area_mut().unwrap().mFields;
        fields.set_anchor(3, 2);
        fields.mSelectMode = 1;
        id
    });
    let weather = s.schedule(graphic_effect(2, true));
    s.owner.update(|world| {
        world.install_legacy_physics(EeUnitsPhysicsSaved { mCurrentTick: 42, ..world.saved_physics() })
    });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, weather, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 5, action: 3 })
    );
    // An unknown continent returns no points. The cache still records
    // the query tick without registering the borrowed grid in the world.
    let mut terrain = ee_sim::astar::cm::EeAStarCmRecord::new();
    terrain.width = 8;
    terrain.height = 8;
    terrain.continent_ids = Some(vec![1; 64].into());
    let inputs = OfflineInputs { continents: Some(&terrain), ..Default::default() };
    s.owner.update(|sim_world| {
        apply_offline_with_inputs(&s.owner, &mut s.round.victory, weather, false, &mut 0., inputs, sim_world).unwrap()
    });
    s.owner.inspect(|world| {
        let cached = world.scenario().element(area).unwrap().as_area().unwrap();
        assert_eq!(cached.mFields.mTilesTime, 42);
        assert!(cached.mTiles.items.is_empty());
    });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, weather, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 5, action: 3 })
    );
}

#[derive(Debug, PartialEq)]
enum GraphicEvent {
    Load(u32),
    Unload(u32),
    Weather(u32, Vec<[i32; 2]>),
    Placed(u32, [f32; 3]),
    Between(u32, [u32; 2]),
    Unit(u32, u32),
}

struct Graphics<'a> {
    store: &'a WorldStore,
    object: ScenarioElementId,
    seen: std::sync::Mutex<Vec<GraphicEvent>>,
}

impl<'a> Graphics<'a> {
    fn new(store: &'a WorldStore, object: ScenarioElementId) -> Self {
        Self { store, object, seen: Default::default() }
    }
}

impl ee_sim::world::game_hooks::GameWorld for Graphics<'_> {
    fn access(&self, _: &'static std::panic::Location<'static>) -> ee_sim::world::game_hooks::Access<'_> {
        ee_sim::world::game_hooks::Access::Connected(self)
    }
}

impl ee_sim::world::game_hooks::LocalHost for Graphics<'_> {
    fn store(&self) -> &ee_sim::world::game_hooks::WorldStore {
        self.store
    }
    fn deliver_in(&self, batch: Vec<ee_sim::world::outputs::Output>, world: &mut ee_sim::World) {
        use ee_sim::world::outputs::{Output, ScenarioGraphic::*};
        for output in batch {
            let Output::ScenarioGraphic(request) = output else { panic!("unexpected output") };
            use ee_sim::world::graphic_effects::GraphicEffectId;
            let index = |id: GraphicEffectId| self.store.shared().graphic_effects.index_of(id.handle());
            let saved = |handle| world.units().get_by_handle(handle).unwrap().rts.mUnitID;
            let event = match request {
                Load(handle) => GraphicEvent::Load(index(handle)),
                Unload(handle) => GraphicEvent::Unload(index(handle)),
                Placed(handle, p) => GraphicEvent::Placed(index(handle), [p.x, p.y, p.z]),
                Weather(handle, tiles) => GraphicEvent::Weather(index(handle), tiles),
                Unit(handle, u) => GraphicEvent::Unit(index(handle), saved(u)),
                Between(handle, pair) => {
                    let ids = pair.map(saved);
                    // Reentry replaces the second member before it is visited again.
                    {
                        let obj = world.scenario_mut().element_mut(self.object).unwrap().as_object_mut().unwrap();
                        obj.mUnits.items[1] = ids[0];
                    }
                    GraphicEvent::Between(index(handle), ids)
                }
            };
            self.seen.lock().unwrap().push(event);
        }
    }
}

#[test]
fn graphic_pairs_recheck_the_selection_after_each_delivery() {
    let mut s = Session::new();
    install_graphics(&s);
    let pair = s.schedule(graphic_effect(3, false));
    let other = s.saved + 1;
    s.owner.update(|world| {
        let slot = PlayerId::new(1).unwrap();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mUnitID = other;
        unit.unit.mHitPoints = 10;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
        let bucket = &mut world.player_mut(slot).unwrap().buckets[6];
        bucket.first = handle as usize;
        bucket.count = 1;
        let object = world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap();
        object.mUnits.items = vec![s.saved, other];
        object.mFields.mNearCheck = 1;
        object.mFields.mNearObject = 0;
    });
    let sink = Graphics::new(&s.owner, s.object);
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&sink, &mut s.round.victory, pair, false, &mut 0., sim_world)),
        Err(EffectError::UnsupportedObject(0))
    );
    assert!(sink.seen.lock().unwrap().is_empty());
    s.owner.update(|world| {
        world.scenario_mut().element_mut(s.object).unwrap().as_object_mut().unwrap().mFields.mNearCheck = 0
    });
    s.owner.update(|sim_world| apply_offline(&sink, &mut s.round.victory, pair, false, &mut 0., sim_world).unwrap());
    use GraphicEvent::{Between, Load, Unload};
    assert_eq!(
        *sink.seen.lock().unwrap(),
        [Load(3), Between(3, [s.saved, other]), GraphicEvent::Unit(3, s.saved), Unload(3)]
    );
}

#[test]
fn immediate_disease_casts_use_installed_area_tiles_and_object_buckets() {
    use ee_sim::{
        app::unit_sets::{DbUnitSet, ReplaceSets},
        ids::ClassId,
        scenario::{area_fields::EeScenarioAreaRect, lists::ScenarioElementKind::Areas},
        tech::{
            calamity_class::{class_flags, ClassSnapshot, EeCalamityClassFields},
            calamity_record::CalamityTick,
        },
        world::UnitClass,
    };
    const PLAGUE: i32 = 7;
    const LEPROSY: i32 = 8;
    for (kind, area) in [(LEPROSY, true), (LEPROSY, false), (PLAGUE, false)] {
        let mut s = Session::new();
        let effect = s.schedule(EeScenarioEffectFields {
            mType: 5,
            mGameAction: 2,
            mPlacedEffect: kind as u32,
            mUsesPlaceArea: area,
            mPlaceArea: 0,
            mPlaceObject: 0,
            ..Default::default()
        });
        let shared = s.owner.shared();
        let db = &shared.environment.calamities;
        s.owner.update(|world| {
            world.set_standalone_rate(2, 1.);
            world.restore_gameplay_seed(37);
            install_task_map(world);
            let class = ClassId::new(1);
            let mut fields = UnitClass::new();
            fields.fields.mUnitType = 1;
            fields.fields.mTileSize = 1;
            fields.fields.mIsDeletable = true;
            world.unit_classes_mut().insert(class, fields);
            let unit = world.units_mut().get_mut(s.key).unwrap();
            unit.rts.mTileX = 3;
            unit.rts.mTileY = 3;
            unit.rts.mIsValid = true;
            unit.unit.mUnitClass = Some(class);
            unit.complex.mIsDeletable = true;
            let handle = unit.as_handle();
            let map = world.map_mut().unwrap();
            map.init_unit_regions(1, 8);
            map.unit_regions_mut().unwrap().add(0, 0, ee_sim::ids::UnitHandle::from_u64(handle));
            let store = world.scenario_mut();
            let id = store.new_element(Areas);
            store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(id);
            let fields = &mut store.element_mut(id).unwrap().as_area_mut().unwrap().mFields;
            fields.set_anchor(3, 3);
            fields.set_rectangle(EeScenarioAreaRect { mLeft: 3., mTop: 3., mRight: 4., mBottom: 4. });
        });
        let reject = |s: &mut Session| {
            assert_eq!(
                s.owner.update(|sim_world| apply_offline(
                    &s.owner,
                    &mut s.round.victory,
                    effect,
                    false,
                    &mut 0.,
                    sim_world
                )),
                Err(EffectError::Unsupported { kind: 5, action: 2 })
            );
            assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), 37);
            assert_eq!(s.owner.inspect(|w| w.active_casts.active_count()), 0);
        };
        reject(&mut s);
        let mut rows = vec![None; 9];
        rows[kind as usize] = Some(ClassSnapshot::read(
            CalamityClassHandle::from_u64(73),
            &EeCalamityClassFields {
                mClassEnum: kind,
                mClassFlags: class_flags(kind),
                mUnitSet: 1,
                mSpreadTime: 1000,
                mLifeTime: 12.,
                mEffect1Duration: 2,
                mRadiusTiles: 2,
                ..Default::default()
            },
        ));
        s.owner.update(|world| world.calamity_classes.replace_classes(rows));
        reject(&mut s);
        s.owner.update(|world| {
            ReplaceSets(&[DbUnitSet::default(), DbUnitSet { mID: 1, ..Default::default() }]).apply_in(world);
        });
        assert_eq!(s.owner.update(|sim_world| s.round.run(&s.owner, sim_world)), Ok(0));
        assert!(s.owner.inspect(|w| w.active_casts.is_active(kind)), "class {kind}, area {area}");
        assert_eq!(s.owner.inspect(|w| w.active_casts.active_count()), 1);
        let flags = || {
            s.owner.inspect(|world| {
                assert!(WorldView::from_world(world).is_none());
                world.units().get(s.key).unwrap().complex.mCalamityFlags
            })
        };
        if kind == LEPROSY {
            assert_ne!(s.owner.inspect(|world| world.gameplay_seed()), 37);
            assert_eq!(flags(), 0);
            s.owner.update(|sim_world| CalamityTick::begin(db, 2.).advance(&s.owner, sim_world));
        }
        assert_eq!(flags(), class_flags(kind));
        s.owner.update(|sim_world| CalamityTick::begin(db, 12.).advance(&s.owner, sim_world));
        assert_eq!(flags(), 0);
        assert_eq!(s.owner.inspect(|w| w.active_casts.active_count()), 0);
        assert_eq!(s.owner.inspect(|world| world.units().holders(s.key)), Some(1));
    }
}

#[test]
fn cinematic_entry_clears_both_live_selections_and_preserves_saved_groups() {
    use ee_sim::units::{group_host::GameGroups, group_obj, selection};
    let mut s = Session::new();
    install_upgrades(&s);
    let slot = PlayerId::new(1).unwrap();
    let (player, active, saved, member) = s.owner.update(|world| {
        world.initialize_player_groups(slot);
        world.units_mut().get_mut(s.key).unwrap().rts.mIsValid = true;
        let p = world.player(slot).unwrap();
        (p.handle(), p.objects.mActiveGroup, p.objects.mGroups[3], world.units().key_of(s.key).unwrap())
    });
    let mut groups = GameGroups::for_owner(&s.owner);
    s.owner.update(|sim_world| group_obj::add(&mut groups, active.unwrap(), member, sim_world));
    s.owner.update(|sim_world| group_obj::add(&mut groups, saved.unwrap(), member, sim_world));
    s.owner.update(|sim_world| selection::update_selection(&mut groups, player, Some(member), false, sim_world));
    s.owner.update(|sim_world| group_obj::copy_player_selection(&mut groups, player, sim_world));
    let verify = |empty| {
        s.owner.inspect(|world| {
            let objects = &world.player(slot).unwrap().objects;
            assert_eq!(objects.mViewedUnit.raw() == 0, empty);
            for selection in [objects.mActiveGroup, objects.mSelectedGroup] {
                let units = &world.groups().get(selection.unwrap()).unwrap().units;
                if empty {
                    assert!(units.is_empty())
                } else {
                    assert_eq!(units, &[member])
                }
            }
            assert_eq!(world.groups().get(saved.unwrap()).unwrap().units, [member]);
        })
    };
    verify(false);
    let effect =
        s.schedule(EeScenarioEffectFields { mType: 5, mGameAction: 4, mDaylightHour: 4, ..Default::default() });
    assert_eq!(
        s.owner.update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world)),
        Err(EffectError::Unsupported { kind: 5, action: 4 })
    );
    verify(false);
    s.owner.update(|world| world.set_standalone_rate(2, 1.));
    s.owner
        .update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world).unwrap());
    assert!(s.round.victory.cinematic);
    verify(true);
}

#[test]
fn checkpoint_installs_scenario_aircraft_and_charges_only_their_own_controller_once() {
    use ee_sim::{
        ids::ClassId,
        unit_ids::EEUnitCategory::*,
        units::{
            player_units::player_unit_in,
            tick_driver::offline::{Roster, Seat, UnitArchive},
        },
        world::{UnitClass, UnitClassUpgrade},
    };
    let slot = PlayerId::new(1).unwrap();
    let saved = SavedUnitId::from_parts(slot, 6).raw();
    for (id, category, controller) in [
        (6, kUnitCategoryHelicopter, None),
        (847, kUnitCategoryHelicopterTransport, None),
        (83, kUnitCategoryAirplane, Some(0)),
        (680, kUnitCategoryAirplane, Some(1)),
        (758, kUnitCategoryPlanetSpaceship, Some(3)),
    ] {
        // Exercise both allocation modes. Installation must carry the
        // source setting into a world configured for the opposite one.
        let heap = id == 6;
        let session = Session::new();
        session.owner.update(|w| w.units_mut().configure_diagnostics(heap, false));
        let s = create_unit_in(session, id, category);
        let class_id = ClassId::new(id);
        let (bytes, class, stats, expected, pose) = s.owner.update(|w| {
            // Remove the unrelated, unregistered sentinel used only to test
            // the creation effect's ID collision preflight.
            w.player_mut(slot).unwrap().buckets[5] = Default::default();
            w.units_mut().remove(s.key).unwrap();
            let actor = player_unit_in(w, w.player_key(slot).unwrap(), saved).unwrap().as_handle();
            if category == kUnitCategoryAirplane {
                let cx = &mut w.units_mut().get_by_handle_mut(actor).unwrap().complex;
                cx.mFlightTime -= 23;
                cx.mAmmunition = cx.mAmmunition.saturating_sub(1);
            }
            let unit = w.units().get_by_handle(actor).unwrap();
            let upgrade = unit.unit.mStats.unwrap();
            (
                UnitArchive::capture(w).unwrap().encode().unwrap(),
                w.class(class_id).unwrap().fields,
                w.upgrade(upgrade.raw_u64()).unwrap().fields,
                unit.complex.clone(),
                unit.physical_model.location,
            )
        });
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut dest = World::new();
        dest.units_mut().configure_diagnostics(!heap, false);
        let mut seat = Seat::human(slot);
        seat.next_unit = 7;
        Roster { seats: vec![seat], teams: vec![] }.install(&mut dest).unwrap();
        install_task_map(&mut dest);
        let mut model = UnitClass::new();
        model.fields = class;
        dest.unit_classes_mut().insert(class_id, model);
        let mut upgrade = UnitClassUpgrade::new(Some(class_id));
        upgrade.fields = stats;
        let key = dest.register_upgrade(upgrade);
        let upgrades = &mut dest.player_mut(slot).unwrap().objects.upgrades;
        upgrades.resize(class_id.index() + 1, 0);
        upgrades[class_id.index()] = key.raw_u64();
        let spare = dest.atcs_mut().insert(Default::default());
        let control = controller.map(|index| {
            assert!(archive.install(&mut dest).is_err());
            assert_eq!(dest.unit_count(), 0);
            let key = dest.atcs_mut().insert(Default::default());
            dest.player_mut(slot).unwrap().objects.mAirTraffic[index] = Some(key);
            dest.atcs_mut().get_mut(key).unwrap().used_cargo = 1;
            assert!(archive.install(&mut dest).is_err());
            assert_eq!(dest.unit_count(), 0);
            dest.atcs_mut().get_mut(key).unwrap().used_cargo = 0;
            key
        });
        archive.install(&mut dest).unwrap();
        archive.restore(&mut dest).unwrap();
        let unit = player_unit_in(&dest, dest.player_key(slot).unwrap(), saved).unwrap();
        assert_eq!(dest.units().pooled_handles().contains(&unit.as_handle()), !heap);
        assert_eq!(unit.complex, expected);
        assert_eq!(unit.physical_model.location, pose);
        assert!(dest.map().unwrap().tile(3, 4).unwrap().has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
        assert_eq!(dest.atcs().get(spare).unwrap().used_cargo, 0);
        if let Some(key) = control {
            assert_eq!(dest.atcs().get(key).unwrap().used_cargo, 3);
            dest.atcs_mut().get_mut(key).unwrap().used_cargo = 6;
            assert!(UnitArchive::capture(&dest).is_err());
            dest.atcs_mut().get_mut(key).unwrap().used_cargo = 3;
        }
        assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);
        let unit = player_unit_in(&dest, dest.player_key(slot).unwrap(), saved).unwrap().as_handle();
        let units = dest.units_mut();
        units.get_by_handle_mut(unit).unwrap().complex.mInitialContactLocation.x = 45.;
        units.remove_by_handle(unit).unwrap();
        let (next, _) = units.insert(Box::new(Unit::new(true)), true);
        assert_eq!(units.get(next).unwrap().complex.mInitialContactLocation.x, if heap { 0. } else { 45. });
    }
}

#[test]
fn town_patrol_retains_the_town_hold_and_checks_its_stable_id_before_install() {
    use ee_sim::{
        astar::hull::EeHullPoint,
        units::{
            player_kind::refresh_town_groups_in,
            player_lists::PlayerList,
            tick_driver::offline::{Roster, Seat, UnitArchive},
        },
    };
    let slot = PlayerId::new(1).unwrap();
    let make = |id| {
        let mut world = World::new();
        let mut seat = Seat::human(slot);
        seat.next_unit = 6;
        Roster { seats: vec![seat], teams: vec![] }.install(&mut world).unwrap();
        world.set_standalone_rate(2, 1.);
        install_task_map(&mut world);
        install_path_point(&mut world, slot);
        let player = world.player_handle(slot);
        let (_, handle) = world.towns_mut().alloc_town(player);
        let town = world.towns_mut().get_mut(handle).unwrap();
        town.town.mTownID = id;
        town.area.area.set_hull(&[EeHullPoint::new(3, 4), EeHullPoint::new(3, 2), EeHullPoint::new(5, 3)]);
        world.player_mut(slot).unwrap().lists.as_mut().unwrap()[PlayerList::Towns].extend([0, handle.raw_u64()]);
        (world, handle)
    };
    let (mut source, original) = make(3);
    let player = source.player_handle(slot);
    let manager = source.scenario_mut().new_manager();
    let owner = WorldStore::new(source);
    owner.update(|sim_world| {
        refresh_town_groups_in(&owner, ee_sim::ids::PlayerHandle::from_u64(player).unwrap(), sim_world)
    });
    owner.update(|sim_world| {
        ee_sim::units::player_units::add_pending_units(
            &owner,
            ee_sim::ids::PlayerHandle::from_u64(player).unwrap(),
            false,
            true,
            sim_world,
        )
    });
    owner.update(|sim_world| ee_sim::app::active::flush_scenario(&owner, manager, sim_world));
    owner.update(|sim_world| ee_sim::app::active::update_active_units(&owner, sim_world));
    let bytes = owner.inspect(|world| {
        let route = world.towns().get(original).unwrap().town.mPatrolGroup.unwrap();
        assert_eq!(world.patrol_groups().get(route).unwrap().points().len(), 3);
        UnitArchive::capture(world).unwrap().encode().unwrap()
    });
    let archive = UnitArchive::decode(&bytes).unwrap();
    let (mut destination, town) = make(4);
    assert_eq!(archive.install(&mut destination), Err("missing patrol town"));
    assert!(destination.units().is_empty() && destination.patrol_groups().is_empty());
    destination.towns_mut().get_mut(town).unwrap().town.mTownID = 3;
    archive.install(&mut destination).unwrap();
    let route = destination.towns().get(town).unwrap().town.mPatrolGroup.unwrap();
    assert_eq!(destination.player(slot).unwrap().lists.as_ref().unwrap()[PlayerList::Patrols], [route.to_raw()]);
    assert_eq!(UnitArchive::capture(&destination).unwrap().encode().unwrap(), bytes);
    // Dropping only the link must not turn the unmatched hold into a valid archive.
    destination.towns_mut().get_mut(town).unwrap().town.mPatrolGroup = None;
    assert_eq!(UnitArchive::capture(&destination).err(), Some("unaccounted patrol references"));
}

#[test]
fn scenario_patrol_keeps_shared_route_order_and_current_target_on_a_fresh_roster() {
    patrol_checkpoint(ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLand);
}

#[test]
fn ship_replays_outbound_and_return_patrol_legs_after_mid_motion_restore() {
    patrol_checkpoint(ee_sim::unit_ids::EEUnitCategory::kUnitCategoryNaval);
}

fn patrol_checkpoint(category: ee_sim::unit_ids::EEUnitCategory) {
    use ee_sim::{
        ids::ClassId,
        scenario::lists::ScenarioElementKind::Areas,
        unit_ids::{
            EEUnitActionID::{kActionGetNextPatrolPoint, kActionPrepareToMove},
            EEUnitCategory,
        },
        units::{
            cu_body::{game::Game, start_action},
            goal_obj::invoke_in,
            patrol,
            player_lists::PlayerList,
            pm,
            rust_goal::GoalAction,
            script,
            tick_driver::offline::{Roster, Seat, UnitArchive},
        },
        world::{UnitClass, UnitClassUpgrade},
    };
    let naval = category == EEUnitCategory::kUnitCategoryNaval;
    let slot = PlayerId::new(1).unwrap();
    let mover = SavedUnitId::from_parts(slot, 6);
    let install_course = |w: &mut World| {
        if naval {
            let ship = w.units().get_by_saved(mover).map(|unit| unit.as_handle());
            let map = w.map_mut().unwrap();
            // The ship was placed before the course was installed. During
            // restore the archive itself will populate the region index.
            map.init_unit_regions(2, 4);
            if let Some(ship) = ship {
                map.unit_regions_mut().unwrap().add(0, 1, ee_sim::ids::UnitHandle::from_u64(ship));
            }
            for x in 0..8 {
                for y in 0..8 {
                    let tile = map.tile_mut(x.into(), y.into()).unwrap();
                    tile.set_terrain_type(ee_sim::game_ids::EETerrainType::kTerrainDeepWater as i32);
                    tile.set_height(-2.);
                    if map.terrain.is_valid_tile(x, y) {
                        map.terrain.set_is_water(x, y, true);
                    }
                    if map.terrain.is_valid_point(x, y) {
                        map.terrain.set_z(x, y, -2.);
                    }
                }
            }
        }
    };
    let install_script = |w: &mut World, class: ClassId| {
        let mut movement = Box::<script::Script>::default();
        for (name, event, next, otherwise) in [
            (b"PrepareToMove".as_slice(), b"MovePreparationComplete".as_slice(), b"Advance".as_slice(), b"".as_slice()),
            (b"Advance", b"ArrivedAtMoveWaypoint", b"GetNextMoveWaypoint", b""),
            (b"GetNextMoveWaypoint", b"NextWaypointRetrieved", b"Advance", b"GetNextPatrolPoint"),
        ] {
            let id = script::action_id(name);
            let mut action = script::Action::new(id as u32);
            action.push_trigger(script::Trigger {
                conditions: vec![i64::from(script::trigger_id(event))],
                any_of: true,
                true_id: script::action_id(next),
                false_id: script::action_id(otherwise),
                ..Default::default()
            });
            movement.actions.insert(id, Box::new(action));
        }
        let point = kActionGetNextPatrolPoint as i32;
        movement.actions.insert(point, Box::new(script::Action::new(point as u32)));
        script::link(&mut movement);
        let installed = movement.install(w, b"scenario patrol");
        let links = &mut w.class_mut(class).unwrap().links;
        links.mAIScript = installed;
        let kind = if naval { pm::Kind::Naval } else { pm::Kind::Land };
        links.mPhysicsModel = Some(kind);
    };
    let class = ClassId::new(if naval { 123 } else { 31 });
    let mut s = assert_created_unit(class.raw(), category);
    let (model, stats) = s.owner.update(|w| {
        // Drop the creation fixture's unregistered ID collision sentinel.
        w.player_mut(slot).unwrap().buckets[5] = Default::default();
        w.units_mut().remove(s.key).unwrap();
        install_course(w);
        install_path_point(w, slot);
        install_script(w, class);
        let fields = &mut w.class_mut(class).unwrap().fields;
        fields.mCanPatrol = true;
        fields.mInnerCollisionSphere = 0.25;
        fields.mMaxVelocity = 1.;
        if naval {
            fields.mBobHeight = 0.12;
            fields.mBobPitch = 0.05;
        }
        let model = *fields;
        let key = w.units().id_by_saved(mover).unwrap();
        let unit = w.units_mut().get_mut(key).unwrap();
        unit.complex.mIsLocked = false;
        unit.complex.mIsCommandable = true;
        unit.complex.mCurrentPhysicsAction = 3;
        unit.waypoints = Some(Box::default());
        ee_sim::units::goals::grow_unit_goal_queues(unit, 1);
        let upgrade = unit.unit.mStats.unwrap().raw_u64();
        let stats = &mut w.upgrade_mut(upgrade).unwrap().fields;
        stats.mMaxVelocity = 1.;
        stats.mAcceleration = 2.;
        stats.mInverseAcceleration = 0.5;
        stats.mMaxAngularVelocity = 8.;
        stats.mAngularAcceleration = 8.;
        stats.mInverseAngularAcceleration = 0.125;
        stats.mTerrainMask = if naval { 2 } else { 1 };
        let stats = *stats;
        let store = w.scenario_mut();
        // The creation area caches its tiles until the next refresh.
        let area = store.new_element(Areas);
        store.manager_mut(s.round.victory.manager).unwrap().lists.list_mut(Areas).push(area);
        let region = &mut store.element_mut(area).unwrap().as_area_mut().unwrap().mFields;
        region.set_anchor(3, 2);
        region.mRect.mLeft = 3.;
        region.mRect.mRight = 3.;
        region.mRect.mTop = 2.;
        region.mRect.mBottom = 2.;
        store.element_mut(s.object).unwrap().as_object_mut().unwrap().mFields.mIsSelectOnMap = true;
        (model, stats)
    });
    let effect = s.schedule(EeScenarioEffectFields {
        mType: 1,
        mObjectAction: 6,
        mTaskAction: 1,
        mTaskArea: 1,
        ..Default::default()
    });
    s.owner
        .update(|sim_world| apply_offline(&s.owner, &mut s.round.victory, effect, false, &mut 0., sim_world).unwrap());
    // A third point makes direction observable at the middle marker.
    let route = s.owner.inspect(|w| w.player(slot).unwrap().lists.as_deref().unwrap()[PlayerList::Patrols][0]);
    let route = ee_sim::ids::PatrolGroupId::from_raw(route).unwrap();
    s.owner.update(|sim_world| {
        ee_sim::units::patrol_group::game_add_point(&s.owner, route, 5., 3., u32::from(slot.raw()), sim_world)
    });
    // Patrol creation queues the marker units. Finish the player pass to
    // assign saved IDs and release the pending holds before checkpointing.
    let player = s.owner.inspect(|w| w.player_handle(slot));
    s.owner.update(|sim_world| {
        ee_sim::units::player_units::add_pending_units(
            &s.owner,
            ee_sim::ids::PlayerHandle::from_u64(player).unwrap(),
            false,
            true,
            sim_world,
        )
    });
    s.owner.update(|sim_world| ee_sim::app::active::flush_scenario(&s.owner, s.round.victory.manager, sim_world));
    s.owner.update(|sim_world| ee_sim::app::active::update_active_units(&s.owner, sim_world));
    let inspect = |w: &World| {
        let unit = w.units().get_by_saved(mover).unwrap();
        let member = unit.owned_goal_queue(0).unwrap().goal(0).unwrap();
        let player = w.player(slot).unwrap();
        let groups = player.group_lists.as_ref().unwrap();
        assert!(groups.pending.is_empty());
        assert_eq!(groups.running.len(), 1);
        let group = w.groups().get(groups.running[0]).unwrap();
        assert_eq!(group.units, [unit.key().unwrap()]);
        let route = patrol::group_in(w, group.goal);
        assert_eq!(patrol::group_in(w, member), route);
        assert_eq!(player.lists.as_deref().unwrap()[PlayerList::Patrols], [route.unwrap().to_raw()]);
        let points = w.patrol_groups().get(route.unwrap()).unwrap().points();
        let actual: Vec<_> = points
            .iter()
            .map(|&h| {
                let p = w.units().get_by_handle(h).unwrap();
                (p.rts.mUnitID, p.rts.mTileX, p.rts.mTileY)
            })
            .collect();
        assert_eq!(actual, [(mover.raw() + 1, 3, 4), (mover.raw() + 2, 3, 2), (mover.raw() + 3, 5, 3)]);
        (member, unit.as_handle(), [points[0], points[1], points[2]].map(|point| point.raw_u64()))
    };
    let (member, actor, [first, _, _]) = s.owner.inspect(inspect);
    s.owner.update(|sim_world| {
        invoke_in(
            &s.owner,
            member,
            GoalAction::Start,
            ee_sim::units::rust_goal::GoalArgs::Unit(ee_sim::ids::UnitHandle::from_u64(actor)),
            sim_world,
        )
    });
    assert_eq!(
        s.owner.update(|sim_world| invoke_in(
            &s.owner,
            member,
            GoalAction::PatrolTarget,
            ee_sim::units::rust_goal::GoalArgs::None,
            sim_world
        )) as u64,
        first
    );
    let command = |w: &World| {
        let handle = w.units().get_by_saved(mover).unwrap().complex.mCommand;
        script::registered_command(w, handle)
    };
    assert_eq!(s.owner.inspect(command), Some(kActionPrepareToMove as u32));
    // On arrival at the first point the patrol step reads the active script
    // command to decide whether to advance. Save before that step runs.
    s.owner.update(|sim_world| {
        start_action(
            &mut Game::for_owner(&s.owner),
            ee_sim::ids::UnitHandle::from_u64(actor),
            kActionGetNextPatrolPoint as i64,
            sim_world,
        )
    });
    assert_eq!(s.owner.inspect(command), Some(kActionGetNextPatrolPoint as u32));
    let bytes = s.owner.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap());
    // Locate the member's serialized goal from its live fields. Keep the
    // route valid but substitute the mover, a real unit outside the route.
    let header = s.owner.inspect(|w| {
        let goal = w.goals().get(member).unwrap();
        let route = w.patrol_groups().get(patrol::group_in(w, member).unwrap()).unwrap();
        let target = w.units().get_by_handle(first).unwrap();
        [
            goal.id,
            goal.action,
            goal.start_time,
            goal.creation_time,
            goal.path_attempts as u32,
            route.id(),
            target.rts.mUnitID,
        ]
        .map(u32::to_le_bytes)
        .concat()
    });
    let mut malformed = bytes.clone();
    let mut matches = bytes.windows(header.len()).enumerate().filter(|(_, chunk)| *chunk == header);
    let end = matches.next().unwrap().0 + header.len();
    assert!(matches.next().is_none());
    let replacement = mover.raw().to_le_bytes();
    malformed[end - replacement.len()..end].copy_from_slice(&replacement);
    assert!(UnitArchive::decode(&malformed).is_err());
    let reload = |bytes: &[u8]| {
        let archive = UnitArchive::decode(bytes).unwrap();
        let mut dest = World::new();
        let mut seat = Seat::human(slot);
        seat.next_unit = 10;
        Roster { seats: vec![seat], teams: vec![] }.install(&mut dest).unwrap();
        dest.set_standalone_rate(2, 1.);
        install_task_map(&mut dest);
        install_course(&mut dest);
        install_path_point(&mut dest, slot);
        let mut unit_class = UnitClass::new();
        unit_class.fields = model;
        dest.unit_classes_mut().insert(class, unit_class);
        let mut upgrade = UnitClassUpgrade::new(Some(class));
        upgrade.fields = stats;
        let upgrade = dest.register_upgrade(upgrade);
        dest.player_mut(slot).unwrap().objects.upgrades[class.index()] = upgrade.raw_u64();
        assert_eq!(archive.install(&mut dest), Err("missing worker physics"));
        assert_eq!(dest.unit_count(), 0);
        assert!(dest.patrol_groups().is_empty());
        install_script(&mut dest, class);
        archive.install(&mut dest).unwrap();
        WorldStore::new(dest)
    };
    let restored = reload(&bytes);
    let (member, _, [target, _, _]) = restored.inspect(inspect);
    assert_ne!(target, first);
    assert_eq!(
        restored.update(|sim_world| invoke_in(
            &restored,
            member,
            GoalAction::PatrolTarget,
            ee_sim::units::rust_goal::GoalArgs::None,
            sim_world
        )) as u64,
        target
    );
    assert_eq!(restored.inspect(|w| UnitArchive::capture(w).unwrap().encode().unwrap()), bytes);

    for store in [&s.owner, &restored] {
        // PrepareToMove requests the path immediately on the action change.
        store.update(|world| {
            world.set_standalone_rate(10, 1.);
            world.restore_gameplay_seed(37);
            install_patrol_graph(world, naval);
        });
        let (member, actor, [_, second, _]) = store.inspect(inspect);
        assert_eq!(store.inspect(command), Some(kActionGetNextPatrolPoint as u32));
        store.update(|sim_world| {
            invoke_in(
                store,
                member,
                GoalAction::Step,
                ee_sim::units::rust_goal::GoalArgs::Unit(ee_sim::ids::UnitHandle::from_u64(actor)),
                sim_world,
            )
        });
        assert_eq!(
            store.update(|sim_world| invoke_in(
                store,
                member,
                GoalAction::PatrolTarget,
                ee_sim::units::rust_goal::GoalArgs::None,
                sim_world
            )) as u64,
            second
        );
        assert_eq!(store.inspect(command), Some(kActionPrepareToMove as u32));
    }
    assert_eq!(s.owner.inspect(|world| world.gameplay_seed()), restored.inspect(|world| world.gameplay_seed()));
    walk_patrol(s.owner, restored, mover, naval, reload);
}

#[path = "support/graph.rs"]
mod graph;

fn install_patrol_graph(w: &mut World, naval: bool) {
    let map = w.map_mut().unwrap();
    map.configure_dimensions(4, 4, map.rts.mU19561C);
    if naval {
        graph::install_surface(w, 8, true);
    } else {
        graph::install(w, 8);
    }
}

/// Run the return and outbound legs through the path manager, command
/// triggers and land or naval physics, reloading in motion in both directions.
fn walk_patrol(
    source: WorldStore,
    resumed: WorldStore,
    mover: SavedUnitId,
    naval: bool,
    reload: impl Fn(&[u8]) -> WorldStore,
) {
    use ee_sim::units::{
        goal_obj::invoke_in,
        rust_goal::GoalAction,
        script,
        tick_driver::offline::{advance, Inputs, Server, UnitArchive},
    };
    let source = Rc::new(source);
    let mut resumed = Rc::new(resumed);
    #[derive(Debug, PartialEq)]
    struct Sample {
        tile: (i32, i32),
        pose: [[u32; 4]; 4],
        bob_phase: u32,
        water_state: i32,
        speed: f32,
        command: Option<u32>,
        updates: u32,
        trigger: u32,
        requests: i32,
        points: Vec<[f32; 3]>,
        target: u32,
    }
    let tick = |store: &Rc<WorldStore>| {
        store.update(|world| {
            world.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 1, ..world.saved_physics() })
        });
        assert!(advance(store, Inputs::default()).unwrap().is_some());
        let goal = store.inspect(|w| {
            w.units().get_by_saved(mover).unwrap().owned_goal_queue(0).unwrap().goal(0).expect("live patrol")
        });
        let target = store.update(|sim_world| {
            invoke_in(
                store.as_ref(),
                goal,
                GoalAction::PatrolTarget,
                ee_sim::units::rust_goal::GoalArgs::None,
                sim_world,
            )
        }) as u64;
        store.inspect(|w| {
            let unit = w.units().get_by_saved(mover).unwrap();
            let tile = (unit.rts.mTileX, unit.rts.mTileY);
            assert!(w
                .map()
                .unwrap()
                .tile(tile.0.into(), tile.1.into())
                .unwrap()
                .has_unit(UnitHandle::from_u64(unit.as_handle()).unwrap()));
            Sample {
                tile,
                pose: unit.physical_model.location.m.map(|row| row.map(f32::to_bits)),
                bob_phase: unit.complex.mF220.to_bits(),
                water_state: unit.complex.mWaterState,
                speed: unit.complex.mVelocity,
                command: script::registered_command(w, unit.complex.mCommand),
                updates: unit.complex.mTimesUpdated,
                trigger: unit.complex.mNextTriggerTime,
                requests: unit.complex.mNumPathRequests,
                points: unit.waypoints.as_ref().unwrap().locations(),
                target: w.units().get_by_handle(target).unwrap().rts.mUnitID,
            }
        })
    };
    let capture = |w: &World| UnitArchive::capture(w).unwrap().encode().unwrap();
    // Markers are issued in order. On the return trip through the middle
    // marker, resetting direction on restore would choose 3 instead of 1.
    let markers = [(3, 4), (3, 2), (5, 3)];
    for [from, to, next] in [[0, 1, 2], [1, 2, 1], [2, 1, 0], [1, 0, 1]] {
        let mut reloaded = false;
        let mut bobbed = false;
        for n in 1..=90 {
            let sample = tick(&source);
            assert_eq!(sample, tick(&resumed), "leg {from}->{to}, tick {n}");
            assert_eq!(source.inspect(|world| world.gameplay_seed()), resumed.inspect(|world| world.gameplay_seed()));
            bobbed |= sample.speed > 0. && f32::from_bits(sample.pose[2][3]) < 0.;
            let marker = mover.raw() + 1;
            if sample.target != marker + to as u32 {
                assert_eq!(sample.target, marker + next as u32);
                assert_eq!(sample.tile, markers[to]);
                assert!(reloaded, "no movement checkpoint on leg {from}->{to}");
                assert!(!naval || bobbed, "no ship bob on leg {from}->{to}");
                break;
            }
            assert!(n < 90, "patrol stalled on leg {from}->{to}: {sample:?}");
            if reloaded || sample.speed <= 0. || sample.tile == markers[from] || sample.points.is_empty() {
                continue;
            }
            assert!(sample.requests > 0);
            let image = resumed.inspect(capture);
            assert_eq!(source.inspect(capture), image);
            let turn = Server::default().checkpoint_turn(&resumed).unwrap();
            let fresh = reload(&image);
            fresh.update(|w| install_patrol_graph(w, naval));
            let server = Server::restore_turn(&fresh, &turn, None).unwrap();
            assert_eq!(server.checkpoint_turn(&fresh).unwrap(), turn);
            assert_eq!(fresh.inspect(capture), image);
            resumed = Rc::new(fresh);
            reloaded = true;
        }
    }
}

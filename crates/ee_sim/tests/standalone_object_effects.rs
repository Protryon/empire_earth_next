//! Actual timed object actions with an installed player, no published header
//! and no game-side handler for effect evaluation or unit mutations.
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
        world.shared.clock.update(|clock| clock.mTickSeconds = 0.5);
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
    assert_eq!(s.round.run(&s.owner), Ok(0));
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
        apply_offline(&s.owner, &mut s.round.victory, rejected, false, &mut s.round.time_of_day),
        Err(EffectError::UnsupportedObject(0))
    );
    s.owner.update(|w| {
        assert_eq!(w.units().get(s.key).unwrap().complex.mUnitVariables, [1, 2, 3]);
        w.scenario_mut().manager_mut(s.round.victory.manager).unwrap().timed.entries.clear();
    });
    s.schedule(EeScenarioEffectFields { mAttributeUnit: s.saved, ..fields });
    s.schedule(EeScenarioEffectFields { mObjectAction: 2, ..fields });
    assert_eq!(s.round.run(&s.owner), Ok(0));
    s.owner.inspect(|w| {
        let root = &w.units().get(s.key).unwrap().complex;
        assert_eq!(root.mUnitVariables, [1, 9, 3]);
        assert!(root.mIsCommandable);
        assert!(!root.mIsDisabled);
    });
}

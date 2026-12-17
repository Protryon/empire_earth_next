use super::*;
use crate::units::player_kind::EeUnitsPlayerKindTag;
use crate::world::{game_hooks::WorldStore, Player};

fn fixture(fields: EeScenarioEffectFields) -> (WorldStore, OfflineVictory, ScenarioElementId) {
    let mut world = crate::World::new();
    for slot in [1, 5] {
        let mut player = Box::new(Player::new());
        player.rts.mPlayerID = u32::from(slot);
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.saved.mResourceCaps.fill(0);
        world.set_player(PlayerId::new(slot).unwrap(), player);
    }
    let manager = world.scenario_mut().new_manager();
    let effect = world.scenario_mut().new_element(Effects);
    world.scenario_mut().element_mut(effect).unwrap().as_effect_mut().unwrap().mFields = fields;
    world.scenario_mut().manager_mut(manager).unwrap().lists.list_mut(Effects).push(effect);
    let victory = OfflineVictory {
        manager,
        enabled: true,
        cinematic: false,
        scenario: true,
        local: PlayerId::new(1),
        wonders: 0,
    };
    (WorldStore::new(world), victory, effect)
}

#[test]
fn random_human_precedes_random_resource_and_rejected_attribute_draws_nothing() {
    let (owner, mut rules, id) = fixture(EeScenarioEffectFields {
        mType: 2,
        mPlayer: 1,
        mPlayerAction: 4,
        mPlayerAttribute: 8,
        mPlayerAttributeAmount: 33,
        ..Default::default()
    });
    let mut day = 0.;
    let random = &owner.shared().random;
    random.set_seed(73);
    assert_eq!(apply_offline(&owner, &mut rules, id, false, &mut day), Err(EffectError::UnsupportedAttribute(8)));
    assert_eq!(random.seed(), 73);
    owner.update(|w| w.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().mFields.mPlayerAttribute = 0);
    apply_offline(&owner, &mut rules, id, false, &mut day).unwrap();
    let mut draws = ee_base::random::URandom::new(73);
    let selected = if draws.generate_int(0, 1) == 0 { 5 } else { 1 };
    let resource = [4, 5, 3, 2, 6][draws.generate_int(2, 6) as usize - 2];
    assert_eq!(random.seed(), draws.seed);
    owner.inspect(|w| {
        for (slot, p) in w.players() {
            let mut expected = [0; 7];
            if slot.raw() == selected {
                expected[resource] = 33;
            }
            assert_eq!(p.saved.mResourceCaps, expected);
        }
    });
}

#[test]
fn all_resources_use_each_recipients_installed_seat_and_wrapping_arithmetic() {
    let (owner, mut rules, id) = fixture(EeScenarioEffectFields {
        mType: 2,
        mPlayer: 3,
        mPlayerAction: 4,
        mPlayerAttribute: 1,
        mPlayerAttributeMode: 2,
        mPlayerAttributeAmount: 1,
        ..Default::default()
    });
    owner.update(|world| world.player_mut(PlayerId::new(5).unwrap()).unwrap().saved.mResourceCaps[4] = i32::MIN);
    apply_offline(&owner, &mut rules, id, false, &mut 0.).unwrap();
    owner.inspect(|world| {
        for (slot, p) in world.players() {
            let stone = if slot.raw() == 5 { i32::MAX } else { -1 };
            assert_eq!(p.saved.mResourceCaps, [0, 0, -1, -1, stone, -1, -1]);
        }
    });
}

#[test]
fn resetting_a_trigger_uses_only_the_manager_that_owns_the_effect() {
    let (owner, mut rules, id) =
        fixture(EeScenarioEffectFields { mType: 3, mTrigger: 0, mTriggerState: 0, ..Default::default() });
    let trigger = owner.update(|w| {
        let store = w.scenario_mut();
        let trigger = store.new_element(Triggers);
        store.manager_mut(rules.manager).unwrap().lists.list_mut(Triggers).push(trigger);
        let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().mFields;
        fields.mIsOn = false;
        fields.mConditionStartTime = 27;
        trigger
    });
    let mut other = rules;
    other.manager = owner.update(|w| w.scenario_mut().new_manager());
    assert_eq!(apply_offline(&owner, &mut other, id, false, &mut 0.), Err(EffectError::MissingEffect));
    apply_offline(&owner, &mut rules, id, false, &mut 0.).unwrap();
    owner.inspect(|world| {
        let fields = &world.scenario().element(trigger).unwrap().as_trigger().unwrap().mFields;
        assert!(fields.mIsOn);
        assert_eq!(fields.mConditionStartTime, 0);
    });
}

#[test]
fn random_resource_rebinds_the_player_after_the_rng_observer_returns() {
    use std::sync::Arc;
    let (owner, mut rules, id) = fixture(EeScenarioEffectFields {
        mType: 2,
        mPlayer: 7,
        mPlayerAction: 4,
        mPlayerAttribute: 0,
        mPlayerAttributeMode: 1,
        mPlayerAttributeAmount: 3,
        ..Default::default()
    });
    let owner = Arc::new(owner);
    let weak = Arc::downgrade(&owner);
    let slot = PlayerId::new(1).unwrap();
    let random = &owner.shared().random;
    random.set_trace(Some(Arc::new(move |_, _| {
        weak.upgrade().unwrap().update(|w| {
            let mut replacement = Box::new(Player::new());
            replacement.rts.mPlayerID = 1;
            replacement.saved.mResourceCaps.fill(80);
            w.set_player(slot, replacement);
        });
    })));
    apply_offline(owner.as_ref(), &mut rules, id, false, &mut 0.).unwrap();
    random.set_trace(None);
    owner.inspect(|w| {
        let resources = &w.player(slot).unwrap().saved.mResourceCaps[2..];
        assert_eq!(resources.iter().sum::<i32>(), 403);
    });
}

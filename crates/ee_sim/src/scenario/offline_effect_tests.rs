use super::*;
use crate::scenario::lists::ScenarioElementKind::Triggers;
use crate::units::player_kind::EeUnitsPlayerKindTag;
use crate::units::player_stats::Statistic;
use crate::world::{game_hooks::WorldStore, unit_arrays::VecMember, Player};

fn fixture(fields: EeScenarioEffectFields) -> (WorldStore, OfflineVictory, ScenarioElementId) {
    let mut world = crate::World::new();
    for slot in [1, 5] {
        let mut player = Box::new(Player::new());
        player.rts.player_id = crate::ids::PlayerId::new(slot).unwrap();
        player.kind.kind = EeUnitsPlayerKindTag::Human;
        player.saved.resource_caps.fill(0);
        world.set_player(PlayerId::new(slot).unwrap(), player);
    }
    let manager = world.scenario_mut().new_manager();
    let effect = world.scenario_mut().new_element(Effects);
    world.scenario_mut().element_mut(effect).unwrap().as_effect_mut().unwrap().fields = fields;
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
        kind: 2,
        player: 1,
        player_action: 4,
        player_attribute: 8,
        player_attribute_amount: 33,
        ..Default::default()
    });
    let mut day = 0.;
    let seed = || owner.inspect(|world| world.gameplay_seed());
    owner.update(|world| world.restore_gameplay_seed(73));
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| apply_offline(&owner, &mut rules, id, false, &mut day, sim_world)),
        Err(EffectError::UnsupportedAttribute(8))
    );
    assert_eq!(seed(), 73);
    owner.update(|w| w.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().fields.player_attribute = 0);
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| apply_offline(&owner, &mut rules, id, false, &mut day, sim_world))
        .unwrap();
    let mut draws = ee_base::random::URandom::new(73);
    let selected = if draws.generate_int(0, 1) == 0 { 5 } else { 1 };
    let resource = [4, 5, 3, 2, 6][draws.generate_int(2, 6) as usize - 2];
    assert_eq!(seed(), draws.seed);
    owner.inspect(|w| {
        for (slot, p) in w.players() {
            let mut expected = [0; 7];
            if slot.raw() == selected {
                expected[resource] = 33;
            }
            assert_eq!(p.saved.resource_caps, expected);
        }
    });
}

#[test]
fn all_resources_use_each_recipients_installed_seat_and_wrapping_arithmetic() {
    let (owner, mut rules, id) = fixture(EeScenarioEffectFields {
        kind: 2,
        player: 3,
        player_action: 4,
        player_attribute: 1,
        player_attribute_mode: 2,
        player_attribute_amount: 1,
        ..Default::default()
    });
    owner.update(|world| world.player_mut(PlayerId::new(5).unwrap()).unwrap().saved.resource_caps[4] = i32::MIN);
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| apply_offline(&owner, &mut rules, id, false, &mut 0., sim_world))
        .unwrap();
    owner.inspect(|world| {
        for (slot, p) in world.players() {
            let stone = if slot.raw() == 5 { i32::MAX } else { -1 };
            assert_eq!(p.saved.resource_caps, [0, 0, -1, -1, stone, -1, -1]);
        }
    });
}

#[test]
fn resetting_a_trigger_uses_only_the_manager_that_owns_the_effect() {
    let (owner, mut rules, id) =
        fixture(EeScenarioEffectFields { kind: 3, trigger: 0, trigger_state: 0, ..Default::default() });
    let trigger = owner.update(|w| {
        let store = w.scenario_mut();
        let trigger = store.new_element(Triggers);
        store.manager_mut(rules.manager).unwrap().lists.list_mut(Triggers).push(trigger);
        let fields = &mut store.element_mut(trigger).unwrap().as_trigger_mut().unwrap().fields;
        fields.is_on = false;
        fields.condition_start_time = 27;
        trigger
    });
    let mut other = rules;
    other.manager = owner.update(|w| w.scenario_mut().new_manager());
    assert_eq!(
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| apply_offline(&owner, &mut other, id, false, &mut 0., sim_world)),
        Err(EffectError::MissingEffect)
    );
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| apply_offline(&owner, &mut rules, id, false, &mut 0., sim_world))
        .unwrap();
    owner.inspect(|world| {
        let fields = &world.scenario().element(trigger).unwrap().as_trigger().unwrap().fields;
        assert!(fields.is_on);
        assert_eq!(fields.condition_start_time, 0);
    });
}

#[test]
fn random_resource_rebinds_the_player_after_the_rng_observer_returns() {
    let (owner, mut rules, id) = fixture(EeScenarioEffectFields {
        kind: 2,
        player: 7,
        player_action: 4,
        player_attribute: 0,
        player_attribute_mode: 1,
        player_attribute_amount: 3,
        ..Default::default()
    });

    let slot = PlayerId::new(1).unwrap();
    owner.update(|world| {
        world.observe_draws(move |_, world| {
            let mut replacement = Box::new(Player::new());
            replacement.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            replacement.saved.resource_caps.fill(80);
            world.set_player(slot, replacement);
        });
    });
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| apply_offline(&owner, &mut rules, id, false, &mut 0., sim_world))
        .unwrap();
    owner.inspect(|w| {
        let resources = &w.player(slot).unwrap().saved.resource_caps[2..];
        assert_eq!(resources.iter().sum::<i32>(), 403);
    });
}

#[test]
fn population_updates_copy_the_source_for_each_seat_and_use_the_installed_limit() {
    use crate::scenario::lists::ScenarioElementKind::Pending;
    let (owner, mut victory, id) = fixture(EeScenarioEffectFields {
        kind: 2,
        player: 3,
        player_action: 4,
        player_attribute: 8,
        player_attribute_mode: 1,
        player_attribute_amount: 12,
        ..Default::default()
    });
    owner.update(|world| {
        world.population_rules =
            Some(PopulationRules { player_limit: 100, deathmatch: false, lobby_difficulty: 1, wonders_to_win: 0 });
        world.player_mut(PlayerId::new(5).unwrap()).unwrap().fields.share_bonus = 7;
        world.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().objects.push(42);
    });
    (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| apply_offline(&owner, &mut victory, id, false, &mut 0., sim_world))
        .unwrap();
    owner.inspect(|world| {
        let store = world.scenario();
        let pending = store.manager(victory.manager).unwrap().lists.list(Pending);
        assert_eq!(pending.len(), 2);
        let mut edits = Vec::new();
        for &queued in pending {
            assert_ne!(queued, id);
            let effect = store.element(queued).unwrap().as_effect().unwrap();
            assert_eq!(effect.objects.as_slice(), [42]);
            let fields = effect.fields;
            assert_eq!(fields.player_attribute_mode, 0);
            edits.push((fields.player, fields.player_attribute_amount));
        }
        edits.sort_unstable();
        assert_eq!(edits, [(7, 112), (11, 119)]);
        assert_eq!(world.player(PlayerId::new(1).unwrap()).unwrap().fields.share_bonus, 12);
        assert_eq!(world.player(PlayerId::new(5).unwrap()).unwrap().fields.share_bonus, 19);
    });
}

#[test]
fn tribute_and_statistics_share_the_session_timeline() {
    let (owner, mut victory, id) =
        fixture(EeScenarioEffectFields { kind: 2, player: 7, player_action: 4, ..Default::default() });
    owner.update(|world| world.set_standalone_rate(16, 1.));
    for (attribute, mode, amount, time) in
        [(21, 0, 50, 200), (22, 1, 12, 300), (21, 2, 7, 400), (60, 0, 28, 500), (60, 1, 7, 600)]
    {
        owner.update(|world| {
            let mut saved = world.physics_snapshot(None);
            saved.game_time = time;
            world.install_legacy_physics(saved);
            let e = &mut world.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().fields;
            e.player_attribute = attribute;
            e.player_attribute_mode = mode;
            e.player_attribute_amount = amount;
        });
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| apply_offline(&owner, &mut victory, id, false, &mut 0., sim_world))
            .unwrap();
    }
    owner.inspect(|world| {
        let p = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!((p.saved.tributes[0], p.saved.tributes[5]), (43, 12));
        for (series, value, time) in [(17, 43, 400), (18, 12, 300), (30, 35, 600)] {
            let point = p.stats_store.series[series].points.last().unwrap();
            assert_eq!((point.value, point.time), (value, time));
        }
        assert_eq!(world.player(PlayerId::new(5).unwrap()).unwrap().stats_store.last(Statistic::TributeSent), 0);
    });
}

#[test]
fn daylight_switch_does_not_reset_the_phase_or_change_the_rate() {
    let (owner, mut victory, id) = fixture(EeScenarioEffectFields { kind: 5, game_action: 1, ..Default::default() });
    let mut phase = 0.25;
    owner.update(|world| {
        let mut saved = world.physics_snapshot(None);
        saved.time_of_day_step = 0.125;
        world.install_legacy_physics(saved);
    });
    for cycle in [3, 0, 1] {
        owner.update(|world| {
            world.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().fields.cycle_time = cycle
        });
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| apply_offline(&owner, &mut victory, id, false, &mut phase, sim_world))
            .unwrap();
        let clock = owner.inspect(|world| world.saved_physics());
        assert_eq!(clock.time_of_day_runs, cycle > 0);
        assert_eq!((phase, clock.time_of_day_step), (0.25, 0.125));
    }
}

#[test]
fn deterministic_effects_finish_in_the_schedule_borrow_and_random_edits_resume_by_seat() {
    let (owner, mut victory, id) =
        fixture(EeScenarioEffectFields { kind: 2, player: 3, player_action: 9, ..Default::default() });
    let mut day = 0.;
    let inputs = Default::default();
    let shared = owner.shared();
    let seed = || owner.inspect(|world| world.gameplay_seed());
    owner.update(|world| world.restore_gameplay_seed(41));
    let mut call = owner.update(|world| {
        let effect = TimedEffect::new(id, false);
        assert!(effect.advance(world, &mut victory, &mut day, inputs, None).unwrap().is_none());
        assert!(world.players().all(|(_, player)| player.rts.sees_all));
        let fields = &mut world.scenario_mut().element_mut(id).unwrap().as_effect_mut().unwrap().fields;
        fields.player_action = 4;
        fields.player_attribute = 0;
        fields.player_attribute_amount = 21;
        TimedEffect::new(id, false).advance(world, &mut victory, &mut day, inputs, None).unwrap().unwrap()
    });
    assert_eq!(seed(), 41);
    let mut rng = ee_base::random::URandom::new(41);
    for slot in [1, 5] {
        let resource = [4, 5, 3, 2, 6][rng.generate_int(2, 6) as usize - 2];
        let effect = owner.update(|world| call.run(&owner, &shared, inputs, world)).unwrap();
        assert_eq!(seed(), rng.seed);
        let next = owner.update(|world| {
            let next = effect.advance(world, &mut victory, &mut day, inputs, None).unwrap();
            let mut expected = [0; 7];
            expected[resource] = 21;
            assert_eq!(world.player(PlayerId::new(slot).unwrap()).unwrap().saved.resource_caps, expected);
            next
        });
        if slot == 5 {
            assert!(next.is_none());
            break;
        }
        call = next.unwrap();
    }
    assert_eq!(seed(), rng.seed);
}

#[test]
fn a_weak_script_link_cannot_admit_an_independent_effect() {
    let sim_world = &mut crate::World::new();
    let (owner, mut rules, id) = fixture(Default::default());
    let store = std::rc::Rc::new(owner);
    let weak = std::rc::Rc::downgrade(&store);
    let seed = store.inspect(|world| world.gameplay_seed());
    assert_eq!(apply_offline(&weak, &mut rules, id, false, &mut 0., sim_world), Err(EffectError::MissingSession));
    assert_eq!(store.inspect(|world| world.gameplay_seed()), seed);
}

//! A saved game's scenario (areas, objects, conditions, effects, triggers, timed effects, dialogs), loaded into a world
//! with two players' units, then played for some rounds.

use super::orders::{small_world, unit_id, CLASSES};
use ee_sim::ids::{PlayerId, ScenarioElementId};
use ee_sim::save_versions::LoadSource;
use ee_sim::scenario::kinds::{
    Comparison, ComputerAction, ConditionKind, EffectAction, GameAction, Join, MediaKind, ObjectAction, PlayerAction,
    TriggerState,
};
use ee_sim::scenario::lists::ScenarioElementKind::{self, Areas, Conditions, Effects, Objects, Triggers};
use ee_sim::scenario::round::OfflineRound;
use ee_sim::scenario::store::{ScenarioElement, ScenarioStore};
use ee_sim::scenario::stream::{manager_load_bytes, manager_save_bytes, new_offline_manager};
use ee_sim::scenario::trigger_members::{TriggerEffect, TriggerList};
use ee_sim::units::game_over::OfflineVictory;
use ee_sim::units::player_kind::EeUnitsPlayerKindTag;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::World;

/// Rounds of half a second: a trigger and the effects it leaves for later run, then the ones those wake.
const ROUNDS: usize = 6;

/// The small world, played by a human player: no trigger runs without one.
fn played_world() -> WorldStore {
    let store = small_world();
    store.update(|world| {
        let player = world.player_mut(PlayerId::new(1).expect("a seat")).expect("a player");
        player.kind.kind = EeUnitsPlayerKindTag::Human;
    });
    store
}

/// `[flags][the scenario]`: a cinematic plays from the start (1), and the players win and lose by the game's rules (2).
pub fn save_scenario(data: &[u8]) {
    let Some((&flags, record)) = data.split_first() else { return };
    let store = played_world();
    store.update(|world| {
        let Ok(manager) = manager_load_bytes(world.scenario_mut(), record, LoadSource::SavedGame) else { return };
        let victory = OfflineVictory {
            manager,
            enabled: flags & 2 != 0,
            cinematic: flags & 1 != 0,
            scenario: true,
            local: PlayerId::new(1),
            wonders: 0,
        };
        world.bind_offline_round(Some(victory));
        let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 12., speed: 1. };
        for _ in 0..ROUNDS {
            // An effect that this world has nothing for is an answer.
            let _ = round.run(&store, world);
        }
        manager_save_bytes(world.scenario_mut(), manager).expect("a loaded scenario is saved");
    });
}

/// Every action an effect can have.
fn actions() -> Vec<EffectAction> {
    let mut all: Vec<_> = ObjectAction::ALL.iter().copied().map(EffectAction::Object).collect();
    all.extend(PlayerAction::ALL.iter().copied().map(EffectAction::Player));
    all.extend(TriggerState::ALL.iter().copied().map(EffectAction::Trigger));
    all.extend(MediaKind::ALL.iter().copied().map(EffectAction::Media));
    all.extend(GameAction::ALL.iter().copied().map(EffectAction::Game));
    all.extend(ComputerAction::ALL.iter().copied().map(EffectAction::Computer));
    all
}

fn element(store: &mut ScenarioStore, id: ScenarioElementId) -> &mut ScenarioElement {
    store.element_mut(id).expect("a new element")
}

/// One trigger with this condition and this effect, both about the units of player 1 and the area around them.
fn scenario(condition: ConditionKind, action: EffectAction) -> Vec<u8> {
    let mut world = World::new();
    let store = world.scenario_mut();
    let manager = new_offline_manager(store);
    let mut add = |kind: ScenarioElementKind| {
        let id = store.new_element(kind);
        store.manager_mut(manager).expect("a new manager").lists.list_mut(kind).push(id);
        id
    };
    let [area, object, test, effect, trigger] = [Areas, Objects, Conditions, Effects, Triggers].map(&mut add);
    let index = |kind| store.manager(manager).expect("a manager").lists.list(kind).len() as u32 - 1;
    let [in_area, of_object, if_test, then_effect, of_trigger] =
        [Areas, Objects, Conditions, Effects, Triggers].map(index);

    let place = &mut element(store, area).as_area_mut().expect("an area").fields;
    let mut saved = place.save_record();
    (saved.left, saved.top, saved.right, saved.bottom, saved.has_rectangle) = (4., 4., 24., 24., true);
    place.store_save_record(&saved);
    let units = element(store, object).as_object_mut().expect("an object");
    (units.fields.owner, units.fields.max_count, units.fields.is_select_on_map) = (1, 9, true);
    units.units.items = (1..=CLASSES.len() as u32).map(|n| unit_id(PlayerId::new(1).expect("a seat"), n)).collect();
    let fields = &mut element(store, test).as_condition_mut().expect("a condition").fields;
    (fields.kind, fields.operator) = (condition.code(), Comparison::GreaterOrEqual.code());
    (fields.object_index, fields.trigger, fields.player, fields.other_player) = (of_object, of_trigger, 1, 2);
    let fields = &mut element(store, effect).as_effect_mut().expect("an effect").fields;
    fields.set_action(action);
    (fields.object, fields.target_object, fields.task_object, fields.place_object) = (of_object, 1, 1, 1);
    (fields.target_area, fields.task_area, fields.place_area, fields.location_area) =
        (in_area, in_area, in_area, in_area);
    (fields.player, fields.diplomacy_player, fields.new_owner, fields.trigger) = (1, 2, 2, of_trigger);
    (fields.uses_place_area, fields.uses_target_area, fields.uses_location_area) = (true, true, true);
    (fields.technology, fields.float_value, fields.int_value1, fields.int_value2) = (117, 1., 1, 2);
    (fields.attribute_unit_type, fields.attribute_unit, fields.attribute_amount) = (CLASSES[0].0.into(), 1, 5);
    element(store, effect).id_list_mut().expect("an effect's objects").items = vec![of_object];
    let fields = &mut element(store, trigger).as_trigger_mut().expect("a trigger").fields;
    (fields.is_on, fields.is_looping) = (true, true);
    let mut entries = store.trigger_entries(trigger);
    entries.set_condition(0, false, 0);
    entries.set_operator(TriggerList::Conditions, 0, Join::Or);
    entries.set_condition(1, false, if_test);
    entries.set_effect(0, TriggerEffect { delay: 0, effect: then_effect });
    entries.set_operator(TriggerList::Effects, 0, Join::And);
    entries.set_effect(1, TriggerEffect { delay: 1, effect: then_effect });
    manager_save_bytes(store, manager).expect("a new scenario is saved")
}

/// Every action behind a condition that always holds, and every kind of condition.
pub fn saved_scenarios() -> Vec<Vec<u8>> {
    let mut all: Vec<_> = actions().into_iter().map(|a| scenario(ConditionKind::AlwaysTrue, a)).collect();
    all.extend(ConditionKind::ALL.iter().map(|&c| scenario(c, EffectAction::Trigger(TriggerState::NotFired))));
    for (seed, flags) in all.iter_mut().zip([0, 1, 2, 3].into_iter().cycle()) {
        seed.insert(0, flags);
    }
    all
}

/// The seeds' triggers fire, and their effects find the units and seats they name.
#[test]
fn the_seeds_triggers_fire() {
    for action in [ObjectAction::Freeze, ObjectAction::Kill] {
        let record = scenario(ConditionKind::AlwaysTrue, EffectAction::Object(action));
        let store = played_world();
        store.update(|world| {
            let manager = manager_load_bytes(world.scenario_mut(), &record, LoadSource::SavedGame).expect("a seed");
            let victory = OfflineVictory {
                manager,
                enabled: false,
                cinematic: false,
                scenario: true,
                local: PlayerId::new(1),
                wonders: 0,
            };
            let mut round = OfflineRound { victory, difficulty: 1, time_of_day: 12., speed: 1. };
            for _ in 0..ROUNDS {
                round.run(&store, world).unwrap_or_else(|e| panic!("{action:?}: {e:?}"));
            }
            let trigger = world.scenario().manager(manager).expect("live").lists.list(Triggers)[0];
            let fired = world.scenario().element(trigger).and_then(|e| e.as_trigger()).expect("live").fields.has_fired;
            assert!(fired, "{action:?}");
        });
    }
}

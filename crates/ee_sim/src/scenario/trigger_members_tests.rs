use super::*;
use crate::scenario::host::ScenarioRead;
use crate::scenario::lists::ScenarioElementKind;

#[test]
fn construct_makes_one_entry_of_each_kind_and_destroy_frees_them() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let tr = s.trigger(t);
    assert!(tr.name.bytes_vec().is_empty() && tr.fields.is_on && !tr.fields.has_fired && tr.fields.id == 0);
    for k in [Conditions, Effects] {
        assert_eq!(s.entry_count(t, k), 1);
        assert_eq!(s.trigger_entry(t, k, 0), EeScenarioEntry::default());
    }
    let c = tr.conditions.items[0];
    let e = tr.effects.items[0];
    s.remove_element(t);
    assert!(s.cond_entry(c).is_none() && s.eff_entry(e).is_none());
}

#[test]
fn removing_a_stale_or_sole_clause_keeps_the_chain_and_its_wrappers() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let c = s.trigger(t).conditions.items[0];
    let e = s.trigger(t).effects.items[0];
    for list in [Conditions, Effects] {
        assert!(!s.trigger_entries(t).delete(list, 0));
        assert!(s.trigger_entries_at(t, list, 1).is_none());
        s.trigger_entries(t).set_operator(list, 0, Join::And);
        assert!(!s.trigger_entries(t).delete(list, usize::MAX));
        assert_eq!(s.entry_count(t, list), 2);
        assert!(s.trigger_entries(t).delete(list, 1));
        assert!(!s.trigger_entries(t).delete(list, 1));
        assert_eq!(s.trigger_entry(t, list, 0).op, 0);
    }
    assert_eq!(s.trigger(t).conditions.items, [c]);
    assert_eq!(s.trigger(t).effects.items, [e]);
    s.remove_element(t);
    assert!(s.cond_entry(c).is_none() && s.eff_entry(e).is_none());
}

#[test]
fn an_operator_on_the_last_entry_appends_one_and_deleting_the_last_ends_the_chain() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    s.trigger_entries(t).set_operator(Conditions, 0, Join::And);
    s.trigger_entries(t).set_condition(1, true, 7);
    s.trigger_entries(t).set_operator(Conditions, 1, Join::Or);
    s.trigger_entries(t).set_operator(Conditions, 2, Join::End);
    assert_eq!(s.entry_count(t, Conditions), 3);
    assert_eq!(s.trigger_entry(t, Conditions, 1), EeScenarioEntry { first: 1, value: 7, op: 2 });
    let tail = s.trigger(t).conditions.items[2];
    s.trigger_entries(t).delete(Conditions, 2);
    assert!(s.cond_entry(tail).is_none());
    assert_eq!(s.trigger_entry(t, Conditions, 1).op, 0);
    s.trigger_entries(t).delete(Conditions, 0);
    assert_eq!(s.trigger_entry(t, Conditions, 0), EeScenarioEntry { first: 1, value: 7, op: 0 });
    assert!(s.trigger(t).effects.items.get(1).is_none());
    s.remove_element(t);
}

#[test]
fn copy_takes_texts_entries_and_numbers_but_the_start_time() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let from = s.new_element(ScenarioElementKind::Triggers);
    s.trigger_entries(from).set_effect(0, TriggerEffect { delay: 30, effect: 4 });
    s.trigger_entries(from).set_operator(Effects, 0, Join::And);
    s.trigger_entries(from).set_effect(1, TriggerEffect { delay: 0, effect: 5 });
    s.trigger_entries(t).set_operator(Conditions, 0, Join::And);
    s.trigger_entries(t).set_operator(Conditions, 1, Join::And);
    s.trigger_mut(t).fields.condition_start_time = 21;
    let first = s.trigger(t).conditions.items[0];
    let src = s.trigger_mut(from);
    src.name.assign_str("src");
    src.text.assign_str("txt");
    src.fields = super::super::fields::EeScenarioTriggerFields {
        condition_duration: 6,
        condition_start_time: 77,
        id: 3,
        is_on: false,
        has_fired: true,
        is_looping: true,
        is_in_cinematic: true,
    };
    s.copy_trigger(t, from);
    let tr = s.trigger(t);
    assert_eq!(tr.name.bytes_vec(), b"src");
    assert_eq!(tr.text.bytes_vec(), b"txt");
    assert_eq!(tr.conditions.items, [first]);
    assert_eq!(s.trigger_entry(t, Conditions, 0), EeScenarioEntry::default());
    assert_eq!(s.trigger_entry(t, Effects, 0), EeScenarioEntry { first: 30, op: 1, value: 4 });
    assert_eq!(s.trigger_entry(t, Effects, 1), EeScenarioEntry { first: 0, op: 0, value: 5 });
    let f = tr.fields;
    assert_eq!((f.condition_duration, f.condition_start_time, f.id), (6, 21, 3));
    assert_eq!((f.is_on, f.has_fired, f.is_looping, f.is_in_cinematic), (false, true, true, true));
    s.remove_element(t);
    s.remove_element(from);
}

#[test]
fn entry_wire_values_keep_signed_operator_and_full_delay() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let entry = EeScenarioEntry { first: u32::MAX, op: -2, value: 9 };
    s.trigger_entries(t).put(Conditions, 0, entry);
    s.trigger_entries(t).put(Effects, 0, entry);
    assert_eq!(s.trigger_entry(t, Conditions, 0), EeScenarioEntry { first: 1, ..entry });
    assert_eq!(s.trigger_entry(t, Effects, 0), entry);
    s.remove_element(t);
}

fn evaluate(
    owner: &dyn crate::world::game_hooks::GameWorld,
    host: &mut impl Host,
    t: ScenarioElementId,
    time: f32,
    cinematic: bool,
    sim_world: &mut crate::World,
) -> Vec<trigger::EeScenarioTimedEffect> {
    let input = owner.inspect(|world| Evaluation::read(world.scenario(), t));
    let result = input.evaluate(host, time, cinematic, sim_world);
    let timed = result.timed.clone();
    owner.update(|world| result.commit(world.scenario_mut(), t, None));
    timed
}

#[test]
fn evaluate_snapshots_entries_before_callbacks_then_commits_state() {
    let sim_world = &mut crate::World::new();
    let owner = crate::scenario::world_views::fixture_scene(None).owner();
    struct Reader(ScenarioElementId);
    impl Host for Reader {
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            assert!(matches!(op, ScenarioRead::Condition(0)));
            crate::scenario::world_views::write_world(|world| {
                let s = world.scenario_mut();
                assert!(!s.trigger(self.0).fields.has_fired);
                s.trigger_entries(self.0).set_effect(0, TriggerEffect { delay: 0, effect: 99 });
            });
            1
        }
    }
    let t = owner.update(|world| world.scenario_mut().new_element(ScenarioElementKind::Triggers));
    crate::scenario::world_views::write_world(|world| {
        let s = world.scenario_mut();
        s.trigger_mut(t).fields.is_in_cinematic = true;
        s.trigger_entries(t).set_effect(0, TriggerEffect { delay: 2, effect: 8 });
    });
    let timed = evaluate(owner, &mut Reader(t), t, 10., true, sim_world);
    assert_eq!(timed, [trigger::EeScenarioTimedEffect { effect: 8, time: 2010 }]);
    crate::scenario::world_views::read_world(|world| {
        let s = world.scenario();
        assert!(s.trigger(t).fields.has_fired);
        assert_eq!(s.trigger_entry(t, Effects, 0).value, 99);
    });
    assert!(evaluate(owner, &mut Reader(t), t, 10., false, sim_world).is_empty());
    owner.update(|world| world.scenario_mut().remove_element(t));
}

#[test]
fn two_independent_worlds_isolate_identical_scenario_ids_and_reentrant_callbacks() {
    let sim_world = &mut crate::World::new();
    use crate::scenario::lists::{names_in, NameList};
    use crate::scenario::objeval;
    use crate::world::game_hooks::GameWorld;
    use std::sync::Mutex;

    struct TestOwner(Mutex<crate::World>);

    impl GameWorld for TestOwner {
        fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            f(&self.0.try_lock().expect("non-reentrant World read"));
        }
        fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            f(&mut self.0.try_lock().expect("non-reentrant World write"));
        }
    }

    struct ReentrantHost<'a> {
        owner: &'a dyn GameWorld,
        trigger: ScenarioElementId,
        object: ScenarioElementId,
        rewritten_effect: u32,
        units: Vec<i32>,
    }

    impl Host for ReentrantHost<'_> {
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            match op {
                ScenarioRead::Condition(0) => {
                    // Re-enter the same world mid-trigger-evaluation (as Pacific scenario
                    // callbacks do) without tripping a nested borrow or touching the other world.
                    self.owner.update(|world| {
                        let s = world.scenario_mut();
                        assert!(!s.trigger(self.trigger).fields.has_fired);
                        s.trigger_entries(self.trigger)
                            .set_effect(0, TriggerEffect { delay: 0, effect: self.rewritten_effect });
                    });
                    1
                }
                _ => 0,
            }
        }
    }

    impl objeval::ObjectHost for ReentrantHost<'_> {
        fn advance(
            &mut self,
            scan: &mut objeval::Scan,
            resume: objeval::Resume,
            _sim_world: &crate::World,
        ) -> objeval::Boundary {
            scan.advance(self, resume)
        }
        fn shuffle(&mut self, _: &mut [u32], _: &mut crate::World) {
            self.owner.update(|world| {
                let obj = world.scenario_mut().element_mut(self.object).unwrap().as_object_mut().unwrap();
                obj.fields.max_count = 1;
            });
        }
    }

    impl objeval::Members for ReentrantHost<'_> {
        fn units(&self) -> Vec<u32> {
            self.units.iter().map(|&id| id as u32).collect()
        }
        fn selected(&self, _: crate::ids::PlayerId, _: i32) -> bool {
            unreachable!()
        }
        fn visible(&self, _: crate::ids::PlayerId, _: i32) -> bool {
            unreachable!()
        }
        fn selection(&mut self, member: Option<objeval::MemberCheck>) -> objeval::Selection {
            let fields =
                self.owner.inspect(|world| world.scenario().element(self.object).unwrap().as_object().unwrap().fields);
            let candidate =
                member.and_then(|check| self.units.get(check.index)).map(|&id| objeval::Candidate { id, passed: true });
            objeval::Selection { fields, count: self.units.len(), candidate }
        }
        fn edit_object(&mut self, edit: objeval::ObjectEdit<'_>) {
            match edit {
                objeval::ObjectEdit::Clear => self.units.clear(),
                objeval::ObjectEdit::Rebuild(..) => {
                    self.units = vec![101, 202];
                }
                objeval::ObjectEdit::FinishRebuild(items) => self.owner.update(|world| {
                    self.units = items.into_iter().map(|id| id as i32).collect();
                    let obj = world.scenario_mut().element_mut(self.object).unwrap().as_object_mut().unwrap();
                    objeval::finish_rebuild(&mut obj.fields, &mut self.units);
                }),
                _ => panic!("unexpected object edit"),
            }
        }
    }

    let cell_a = TestOwner(Mutex::new(crate::World::new()));
    let cell_b = TestOwner(Mutex::new(crate::World::new()));
    let world_a: &dyn GameWorld = &cell_a;
    let world_b: &dyn GameWorld = &cell_b;

    let setup = |owner: &dyn GameWorld, trig_name: &str, obj_name: &str, delay: u32, effect_id: u32| {
        owner.update(|w| {
            let s = w.scenario_mut();
            let mgr = s.new_manager();
            let trig = s.new_element(ScenarioElementKind::Triggers);
            let obj = s.new_element(ScenarioElementKind::Objects);
            let cond = s.new_element(ScenarioElementKind::Conditions);
            s.trigger_mut(trig).name.assign_str(trig_name);
            s.trigger_mut(trig).fields.is_in_cinematic = true;
            s.trigger_entries(trig).set_effect(0, TriggerEffect { delay, effect: effect_id });
            {
                let o = s.element_mut(obj).unwrap().as_object_mut().unwrap();
                o.name.assign_str(obj_name);
                o.fields.is_select_on_map = false;
                o.fields.is_dynamic = true;
                o.fields.max_count = 2;
            }
            {
                let c = s.element_mut(cond).unwrap().as_condition_mut().unwrap();
                c.fields.kind = 1;
                c.fields.object_index = 0;
            }
            let m = s.manager_mut(mgr).unwrap();
            m.lists.list_mut(ScenarioElementKind::Triggers).push(trig);
            m.lists.list_mut(ScenarioElementKind::Objects).push(obj);
            m.lists.list_mut(ScenarioElementKind::Conditions).push(cond);
            (mgr, trig, obj, cond)
        })
    };

    let (mgr_a, trig_a, obj_a, cond_a) = setup(world_a, "MeatGrinder", "CarrierA", 2, 11);
    let (mgr_b, trig_b, obj_b, cond_b) = setup(world_b, "CarrierStrike", "CarrierB", 5, 22);

    // Identical generational IDs in both worlds.
    assert_eq!((mgr_a, trig_a, obj_a, cond_a), (mgr_b, trig_b, obj_b, cond_b));

    // Name resolution stays isolated across identical manager/element IDs.
    assert_eq!(world_a.update(|w| names_in(w.scenario_mut(), mgr_a, NameList::Triggers)), [b"MeatGrinder".to_vec()]);
    assert_eq!(world_b.update(|w| names_in(w.scenario_mut(), mgr_b, NameList::Triggers)), [b"CarrierStrike".to_vec()]);
    assert_eq!(
        world_a.update(|w| names_in(w.scenario_mut(), mgr_a, NameList::Conditions)),
        [b"<CarrierA Exists>".to_vec()],
    );
    assert_eq!(
        world_b.update(|w| names_in(w.scenario_mut(), mgr_b, NameList::Conditions)),
        [b"<CarrierB Exists>".to_vec()],
    );

    // Re-entrant object evaluation on world_a updates max_count -> 1 and truncates only world_a's list.
    let mut object_host =
        ReentrantHost { owner: world_a, trigger: trig_a, object: obj_a, rewritten_effect: 77, units: Vec::new() };
    assert!(objeval::evaluate(&mut object_host, false, sim_world));
    assert_eq!(object_host.units, [101]);
    assert_eq!(world_b.inspect(|w| w.scenario().element(obj_b).unwrap().as_object().unwrap().fields.max_count), 2,);

    // Interleaved re-entrant trigger evaluation across world_a and world_b.
    let timed_a = evaluate(
        world_a,
        &mut ReentrantHost { owner: world_a, trigger: trig_a, object: obj_a, rewritten_effect: 77, units: Vec::new() },
        trig_a,
        10.0,
        true,
        sim_world,
    );
    assert_eq!(timed_a, [trigger::EeScenarioTimedEffect { effect: 11, time: 2010 }]);

    // world_b's identical trigger ID has NOT fired yet and still holds its own effect (22).
    world_b.inspect(|w| {
        assert!(!w.scenario().trigger(trig_b).fields.has_fired);
        assert_eq!(w.scenario().trigger_entry(trig_b, Effects, 0).value, 22);
    });

    let timed_b = evaluate(
        world_b,
        &mut ReentrantHost { owner: world_b, trigger: trig_b, object: obj_b, rewritten_effect: 88, units: Vec::new() },
        trig_b,
        20.0,
        true,
        sim_world,
    );
    assert_eq!(timed_b, [trigger::EeScenarioTimedEffect { effect: 22, time: 5020 }]);

    world_a.inspect(|w| {
        assert!(w.scenario().trigger(trig_a).fields.has_fired);
        assert_eq!(w.scenario().trigger_entry(trig_a, Effects, 0).value, 77);
    });
    world_b.inspect(|w| {
        assert!(w.scenario().trigger(trig_b).fields.has_fired);
        assert_eq!(w.scenario().trigger_entry(trig_b, Effects, 0).value, 88);
    });
}

#[test]
fn fixed_player_conditions_finish_inside_the_trigger_borrow_but_draws_and_caps_suspend() {
    use crate::scenario::world_views::ScenarioContext;
    use std::ops::ControlFlow::{Break, Continue};

    let mut world = crate::World::new();
    let mut first = Box::new(crate::world::Player::new());
    first.saved.resource_caps[2..=6].copy_from_slice(&[2, 3, 4, 5, 6]);
    first.saved.enemies[3] = 2;
    let mut second = Box::new(crate::world::Player::new());
    second.saved.scenario_variables[0] = 20;
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), first);
    world.set_player(crate::ids::PlayerId::new(3).unwrap(), second);
    let store = world.scenario_mut();
    let manager = store.new_manager();
    let id = store.new_element(ScenarioElementKind::Conditions);
    store.manager_mut(manager).unwrap().lists.list_mut(ScenarioElementKind::Conditions).push(id);
    let trigger = OfflineTrigger { manager, difficulty: 0, time_of_day: 0., cinematic: false };
    // No owner is available for a second player or manager lookup.
    let scene = ScenarioContext { offline: Some(trigger), ..Default::default() };
    let mut evaluate = |kind: ConditionKind, player, other_player, attribute| {
        let fields = &mut world.scenario_mut().element_mut(id).unwrap().as_condition_mut().unwrap().fields;
        fields.kind = kind.code();
        fields.player = player;
        fields.other_player = other_player;
        fields.attribute = attribute;
        fields.other_attribute = 11;
        fields.uses_player_attribute = true;
        fields.operator = 2;
        fields.diplomacy = 2;
        let input = Evaluation {
            state: EeScenarioTriggerState { is_on: true, ..Default::default() },
            conditions: vec![EeScenarioConditionEntry::default()],
            effects: vec![],
        };
        TriggerCheck::new(input, 100., false).advance(&mut world, scene, 0).unwrap()
    };
    let Break(sum) = evaluate(ConditionKind::PlayerAttribute, 7, 9, 1) else { panic!("sum") };
    assert!(sum.state.has_fired);
    let Break(missing) = evaluate(ConditionKind::PlayerAttribute, 7, 8, 1) else { panic!("empty seat") };
    assert!(!missing.state.has_fired);
    let Break(stance) = evaluate(ConditionKind::PlayerDiplomacy, 7, 9, 0) else { panic!("stance") };
    assert!(stance.state.has_fired);
    for (player, other, attribute) in [(5, 9, 1), (7, 2, 1), (7, 9, 0), (7, 9, 8)] {
        assert!(matches!(
            evaluate(ConditionKind::PlayerAttribute, player, other, attribute),
            Continue(TriggerCall::Condition { id: saved, .. }) if saved == id
        ));
    }
}

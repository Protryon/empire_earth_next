use super::*;
use crate::scenario::host::ScenarioRead;
use crate::scenario::lists::ScenarioElementKind;

#[test]
fn construct_makes_one_entry_of_each_kind_and_destroy_frees_them() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let tr = s.trigger(t);
    assert!(tr.mName.bytes_vec().is_empty() && tr.mFields.mIsOn && !tr.mFields.mHasFired && tr.mFields.mID == 0);
    for k in [Conditions, Effects] {
        assert_eq!(s.entry_count(t, k), 1);
        assert_eq!(s.trigger_entry(t, k, 0), EeScenarioEntry::default());
    }
    let c = tr.mConditions.items[0];
    let e = tr.mEffects.items[0];
    s.remove_element(t);
    assert!(s.cond_entry(c).is_none() && s.eff_entry(e).is_none());
}

#[test]
fn an_operator_on_the_last_entry_appends_one_and_deleting_the_last_ends_the_chain() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    s.trigger_entries(t).set_operator(Conditions, 0, 1);
    s.trigger_entries(t).set_condition(1, true, 7);
    s.trigger_entries(t).set_operator(Conditions, 1, 2);
    s.trigger_entries(t).set_operator(Conditions, 2, 0);
    assert_eq!(s.entry_count(t, Conditions), 3);
    assert_eq!(s.trigger_entry(t, Conditions, 1), EeScenarioEntry { first: 1, value: 7, op: 2 });
    let tail = s.trigger(t).mConditions.items[2];
    s.trigger_entries(t).delete(Conditions, 2);
    assert!(s.cond_entry(tail).is_none());
    assert_eq!(s.trigger_entry(t, Conditions, 1).op, 0);
    s.trigger_entries(t).delete(Conditions, 0);
    assert_eq!(s.trigger_entry(t, Conditions, 0), EeScenarioEntry { first: 1, value: 7, op: 0 });
    assert!(s.trigger(t).mEffects.items.get(1).is_none());
    s.remove_element(t);
}

#[test]
fn copy_takes_texts_entries_and_numbers_but_the_start_time() {
    let mut s = ScenarioStore::new();
    let t = s.new_element(ScenarioElementKind::Triggers);
    let from = s.new_element(ScenarioElementKind::Triggers);
    s.trigger_entries(from).set_effect(0, 30, 4);
    s.trigger_entries(from).set_operator(Effects, 0, 1);
    s.trigger_entries(from).set_effect(1, 0, 5);
    s.trigger_entries(t).set_operator(Conditions, 0, 1);
    s.trigger_entries(t).set_operator(Conditions, 1, 1);
    s.trigger_mut(t).mFields.mConditionStartTime = 21;
    let first = s.trigger(t).mConditions.items[0];
    let src = s.trigger_mut(from);
    src.mName.assign_str("src");
    src.mText.assign_str("txt");
    src.mFields = super::super::fields::EeScenarioTriggerFields {
        mConditionDuration: 6,
        mConditionStartTime: 77,
        mID: 3,
        mIsOn: false,
        mHasFired: true,
        mIsLooping: true,
        mIsInCinematic: true,
    };
    s.copy_trigger(t, from);
    let tr = s.trigger(t);
    assert_eq!(tr.mName.bytes_vec(), b"src");
    assert_eq!(tr.mText.bytes_vec(), b"txt");
    assert_eq!(tr.mConditions.items, [first]);
    assert_eq!(s.trigger_entry(t, Conditions, 0), EeScenarioEntry::default());
    assert_eq!(s.trigger_entry(t, Effects, 0), EeScenarioEntry { first: 30, op: 1, value: 4 });
    assert_eq!(s.trigger_entry(t, Effects, 1), EeScenarioEntry { first: 0, op: 0, value: 5 });
    let f = tr.mFields;
    assert_eq!((f.mConditionDuration, f.mConditionStartTime, f.mID), (6, 21, 3));
    assert_eq!((f.mIsOn, f.mHasFired, f.mIsLooping, f.mIsInCinematic), (false, true, true, true));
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

#[test]
fn evaluate_snapshots_entries_before_callbacks_then_commits_state() {
    struct Reader(ScenarioElementId);
    impl Host for Reader {
        fn read(&mut self, op: ScenarioRead) -> i64 {
            assert!(matches!(op, ScenarioRead::Condition(0)));
            crate::scenario::world_views::write_world(|world| {
                let s = world.scenario_mut();
                assert!(!s.trigger(self.0).mFields.mHasFired);
                s.trigger_entries(self.0).set_effect(0, 0, 99);
            });
            1
        }
    }
    let t = store::new_element(ScenarioElementKind::Triggers);
    crate::scenario::world_views::write_world(|world| {
        let s = world.scenario_mut();
        s.trigger_mut(t).mFields.mIsInCinematic = true;
        s.trigger_entries(t).set_effect(0, 2, 8);
    });
    let timed = evaluate(crate::scenario::world_views::fixture_scene(None).owner(), &mut Reader(t), t, 10., || true);
    assert_eq!(timed, [trigger::EeScenarioTimedEffect { effect: 8, time: 2010 }]);
    crate::scenario::world_views::read_world(|world| {
        let s = world.scenario();
        assert!(s.trigger(t).mFields.mHasFired);
        assert_eq!(s.trigger_entry(t, Effects, 0).value, 99);
    });
    assert!(evaluate(crate::scenario::world_views::fixture_scene(None).owner(), &mut Reader(t), t, 10., || false)
        .is_empty());
    store::remove_element(t);
}

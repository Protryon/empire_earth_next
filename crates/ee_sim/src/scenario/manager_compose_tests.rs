use super::*;
use crate::scenario::{manager::EeScenarioTimedEntry, store::ScenarioManager};

#[test]
fn teardown_releases_the_manager_and_its_elements_only() {
    use crate::scenario::{lists::ScenarioElementKind, store::ScenarioStore};
    let mut store = ScenarioStore::new();
    let active = store.new_manager();
    let other = store.new_manager();
    let mut ids = Vec::new();
    for kind in ScenarioElementKind::EDITABLE.into_iter().chain([ScenarioElementKind::Pending]) {
        let id = store.new_element(kind);
        ids.push(id);
        store.manager_mut(active).unwrap().lists.list_mut(kind).push(id);
    }
    store.manager_mut(active).unwrap().timed.add(1, 10, false);
    retire(&mut store, active);
    assert!(store.manager(active).is_none());
    assert!(ids.iter().all(|&id| store.element(id).is_none()));
    assert!(store.manager(other).is_some());
}

#[test]
fn a_pending_copy_unless_blocked() {
    use crate::scenario::{lists::ScenarioElementKind, store::ScenarioStore};
    let mut store = ScenarioStore::new();
    let manager = store.new_manager();
    let source = store.new_element(ScenarioElementKind::Effects);
    store.manager_mut(manager).unwrap().fields.b234 = true;
    store.add_pending_copy(manager, Some(source));
    assert!(store.manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).is_empty());
    store.manager_mut(manager).unwrap().fields.b234 = false;
    let change = |store: &mut ScenarioStore, value: u32| {
        let effect = store.element_mut(source).unwrap().as_effect_mut().unwrap();
        effect.fields.player = value;
        effect.objects.items.push(value);
    };
    change(&mut store, 3);
    store.add_pending_copy(manager, Some(source));
    change(&mut store, 7);
    store.add_pending_copy(manager, Some(source));
    let pending = store.manager(manager).unwrap().lists.list(ScenarioElementKind::Pending);
    assert_eq!(pending.len(), 2);
    assert_ne!(pending[0], source);
    assert_ne!(pending[1], pending[0]);
    let first = store.element(pending[0]).unwrap().as_effect().unwrap();
    assert_eq!(first.fields.player, 3);
    assert_eq!(first.objects.items.as_slice(), &[3]);
    let second = store.element(pending[1]).unwrap().as_effect().unwrap();
    assert_eq!(second.fields.player, 7);
    assert_eq!(second.objects.items.as_slice(), &[3, 7]);
}

#[test]
fn the_timed_flag_by_the_effects_index() {
    let id = |n| crate::ids::ScenarioElementId::from_raw((1u64 << 32) + n);
    let fixture = || {
        let mut m = ScenarioManager::new();
        m.lists
            .list_mut(crate::scenario::lists::ScenarioElementKind::Effects)
            .extend([10, 20, 30].into_iter().filter_map(id));
        m
    };
    let mut m = fixture();
    m.timed.add(1, 100, false);
    m.timed.add(2, 200, false);
    set_timed_has_run(&mut m, id(20), true);
    let runs: Vec<bool> = (0..2).map(|i| m.timed.entries[i].has_run).collect();
    assert_eq!(runs, vec![true, false]);
    // not in the list, and null: nothing found
    let mut m = fixture();
    m.timed.add(1, 100, false);
    set_timed_has_run(&mut m, id(99), true);
    set_timed_has_run(&mut m, None, true);
    let e: EeScenarioTimedEntry = m.timed.entries[0];
    assert!(!e.has_run);
}

#[test]
fn the_camera_moves_one_step_or_stops() {
    let mut m = ScenarioManager::new();
    m.fields.start_x = 10.;
    m.fields.start_y = 20.;
    m.fields.is_moving_camera = true;
    let moved = move_camera_to_start(&mut m.fields, [13., 24.], 4.5, 1.);
    assert_eq!(moved, Some([13.0 - 3.0 * 5.0 / 7.0, 24.0 - 4.0 * 5.0 / 7.0]));
    assert!(m.fields.is_moving_camera);
    assert_eq!(move_camera_to_start(&mut m.fields, [10., 20.], 4.5, 1.), None);
    assert!(!m.fields.is_moving_camera);
}

#[test]
fn pending_replay_reads_the_next_live_slot_and_arms_the_timer_once() {
    use crate::scenario::lists::ScenarioElementKind::Pending;
    let mut store = ScenarioStore::new();
    let id = store.new_manager();
    let [first, second, replacement] = std::array::from_fn(|_| store.new_element(Pending));
    let manager = store.manager_mut(id).unwrap();
    manager.fields.b234 = true;
    manager.lists.list_mut(Pending).extend([first, second]);
    let mut replay = PendingReplay::new(id);
    let detached = replay.resume(&mut store).unwrap();
    assert_eq!(detached.id, first);
    let manager = store.manager_mut(id).unwrap();
    assert_eq!(manager.fields.trigger_timer, super::super::round::TRIGGER_INTERVAL);
    assert!(manager.fields.b234);
    manager.fields.trigger_timer = 17.;
    let list = manager.lists.list_mut(Pending);
    list[1] = replacement;
    list.push(first);
    store.element_mut(replacement).unwrap().as_effect_mut().unwrap().fields.player = 7;
    let effect = replay.resume(&mut store).unwrap();
    assert_eq!(effect.id, replacement);
    assert!(matches!(effect.action, crate::scenario::effect::Action::Gameplay(f) if f.player == 7));
    assert!(replay.resume(&mut store).is_none());
    let fields = store.manager(id).unwrap().fields;
    assert_eq!((fields.trigger_timer, fields.b234), (17., false));
}

#[test]
fn retiring_a_stale_generation_leaves_the_replacement_intact() {
    let mut store = ScenarioStore::new();
    let id = store.new_manager();
    store.remove_manager(id);
    let replacement = store.new_manager();
    retire(&mut store, id);
    assert!(store.manager(replacement).is_some());
}

#[test]
fn pending_media_reads_only_the_text_needed_for_each_execution() {
    use crate::scenario::lists::ScenarioElementKind::Pending;
    let mut store = ScenarioStore::new();
    let manager = store.new_manager();
    let id = store.new_element(Pending);
    let effect = store.element_mut(id).unwrap().as_effect_mut().unwrap();
    effect.fields.kind = 4;
    effect.fields.media_action = 0;
    effect.message.assign_bytes(b"old");
    effect.file_name.assign_bytes(b"alert.wav");
    store.manager_mut(manager).unwrap().lists.list_mut(Pending).extend([id; 3]);
    let mut replay = PendingReplay::new(manager);
    let sound = replay.resume(&mut store).unwrap();
    let effect = store.element_mut(id).unwrap().as_effect_mut().unwrap();
    effect.fields.media_action = 2;
    effect.message.assign_bytes(b"changed");
    effect.file_name.assign_bytes(b"replaced.wav");
    let dialogue = replay.resume(&mut store).unwrap();
    let effect = store.element_mut(id).unwrap().as_effect_mut().unwrap();
    effect.fields.media_action = 1;
    effect.message.assign_bytes(b"newer");
    let description = replay.resume(&mut store).unwrap();
    use crate::scenario::{effect::Action::Media, media_effects::MediaAction};
    assert_eq!(sound.action, Media(MediaAction::PlaySound(b"alert.wav".to_vec())));
    assert!(matches!(dialogue.action, Media(MediaAction::Dialogue { message, .. }) if message == b"changed"));
    assert!(matches!(description.action, Media(MediaAction::ChangeText { .. })));
}

#[test]
fn chat_detaches_only_the_initial_message_and_routing_decision() {
    use crate::scenario::{effect::Action, lists::ScenarioElementKind, media_effects::MediaAction};
    let mut store = ScenarioStore::new();
    let id = store.new_element(ScenarioElementKind::Effects);
    let e = store.element_mut(id).unwrap().as_effect_mut().unwrap();
    e.fields.kind = 4;
    e.fields.media_action = 3;
    e.fields.message_player = 6;
    e.fields.duration = 12;
    e.message.assign_bytes(b"first");
    let selected = ScheduledEffect::read(&store, id);
    let e = store.element_mut(id).unwrap().as_effect_mut().unwrap();
    e.fields.duration = 0;
    e.message.assign_bytes(b"second");
    assert_eq!(
        selected.action,
        Action::Media(MediaAction::Chat { recipients: 6, log: true, message: b"first".to_vec() })
    );
    assert_eq!(
        ScheduledEffect::read(&store, id).action,
        Action::Media(MediaAction::Chat { recipients: 6, log: false, message: b"second".to_vec() })
    );
}

#[test]
fn pending_replay_stops_if_the_callback_retires_the_manager() {
    use crate::scenario::lists::ScenarioElementKind::Pending;
    let mut store = ScenarioStore::new();
    let manager = store.new_manager();
    let first = store.new_element(Pending);
    store.manager_mut(manager).unwrap().lists.list_mut(Pending).extend([first; 2]);
    let mut replay = PendingReplay::new(manager);
    assert_eq!(replay.resume(&mut store).unwrap().id, first);
    store.remove_manager(manager);
    let replacement = store.new_manager();
    store.manager_mut(replacement).unwrap().fields.b234 = true;
    assert!(replay.resume(&mut store).is_none());
    assert!(store.manager(replacement).unwrap().fields.b234);
}

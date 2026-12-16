use super::*;
use crate::scenario::{manager::EeScenarioTimedEntry, store::ScenarioManager};

#[derive(Default)]
struct Mock {
    manager: ScenarioManager,
    start: [f32; 2],
    moved: Option<[f32; 2]>,
}
impl ManagerOps for Mock {
    fn line_start(&mut self) -> [f32; 2] {
        self.start
    }
    fn camera_zoom(&mut self) -> f32 {
        4.5
    }
    fn side_scroll_speed(&mut self) -> f32 {
        1.0
    }
    fn camera_set_start(&mut self, at: [f32; 2]) {
        self.moved = Some(at)
    }
}
impl crate::scenario::round::ManagerState for Mock {
    fn edit_manager<R>(&mut self, edit: impl FnOnce(&mut ScenarioManager) -> R) -> R {
        edit(&mut self.manager)
    }
}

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
    destroy(&mut store, active);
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
    store.manager_mut(manager).unwrap().fields.mB234 = true;
    store.add_pending_copy(manager, Some(source));
    assert!(store.manager(manager).unwrap().lists.list(ScenarioElementKind::Pending).is_empty());
    store.manager_mut(manager).unwrap().fields.mB234 = false;
    let change = |store: &mut ScenarioStore, value: u32| {
        let effect = store.element_mut(source).unwrap().as_effect_mut().unwrap();
        effect.mFields.mPlayer = value;
        effect.mObjects.items.push(value);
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
    assert_eq!(first.mFields.mPlayer, 3);
    assert_eq!(first.mObjects.items.as_slice(), &[3]);
    let second = store.element(pending[1]).unwrap().as_effect().unwrap();
    assert_eq!(second.mFields.mPlayer, 7);
    assert_eq!(second.mObjects.items.as_slice(), &[3, 7]);
}

#[test]
fn the_timed_flag_by_the_effects_index() {
    let id = |n| crate::ids::ScenarioElementId::from_raw((1u64 << 32) + n);
    let fixture = || {
        let mut m = Mock::default();
        m.manager
            .lists
            .list_mut(crate::scenario::lists::ScenarioElementKind::Effects)
            .extend([10, 20, 30].into_iter().filter_map(id));
        m
    };
    let mut m = fixture();
    m.manager.timed.add(1, 100, false);
    m.manager.timed.add(2, 200, false);
    set_timed_has_run(&mut m, id(20), true);
    let runs: Vec<bool> = (0..2).map(|i| m.manager.timed.entries[i].mHasRun).collect();
    assert_eq!(runs, vec![true, false]);
    // not in the list, and null: nothing found
    let mut m = fixture();
    m.manager.timed.add(1, 100, false);
    set_timed_has_run(&mut m, id(99), true);
    set_timed_has_run(&mut m, None, true);
    let e: EeScenarioTimedEntry = m.manager.timed.entries[0];
    assert!(!e.mHasRun);
}

#[test]
fn the_camera_moves_one_step_or_stops() {
    let mut m = Mock { start: [13., 24.], ..Default::default() };
    m.manager.fields.mStartX = 10.0;
    m.manager.fields.mStartY = 20.0;
    m.manager.fields.mIsMovingCamera = true;
    move_camera_to_start(&mut m);
    assert_eq!(m.moved, Some([13.0 - 3.0 * 5.0 / 7.0, 24.0 - 4.0 * 5.0 / 7.0]));
    let mut m = Mock { start: [10., 20.], ..Default::default() };
    m.manager.fields.mStartX = 10.0;
    m.manager.fields.mStartY = 20.0;
    move_camera_to_start(&mut m);
    assert!(m.moved.is_none());
}

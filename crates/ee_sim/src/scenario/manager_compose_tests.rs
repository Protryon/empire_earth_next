use super::*;
use crate::scenario::manager::{EeScenarioManagerFields, EeScenarioTimedEntry, EeScenarioTimedQueue};

#[derive(Default)]
struct Mock {
    f: EeScenarioManagerFields,
    q: EeScenarioTimedQueue,
    deleted: Vec<(u32, usize)>,
    effects: Vec<crate::ids::ScenarioElementId>,
    start: [f32; 2],
    moved: Option<[f32; 2]>,
    unloaded: bool,
}
impl crate::scenario::cinematic::Media for Mock {
    fn media_count(&mut self) -> usize {
        1
    }
    fn media_unload(&mut self, _index: usize) {
        assert!(self.deleted.is_empty());
        self.unloaded = true;
    }
    fn media_clear(&mut self) {
        panic!("destructor should not clear media")
    }
}
impl ManagerOps for Mock {
    fn delete_list(&mut self, kind: u32) {
        self.deleted.push((kind, self.q.entries.len()))
    }
    fn effect_index(&mut self, effect: crate::ids::ScenarioElementId) -> Option<u32> {
        self.effects.iter().position(|id| *id == effect).map(|i| i as u32)
    }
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
    fn fields<R>(&mut self, f: impl FnOnce(&mut EeScenarioManagerFields) -> R) -> R {
        f(&mut self.f)
    }
    fn queue<R>(&mut self, f: impl FnOnce(&mut EeScenarioTimedQueue) -> R) -> R {
        f(&mut self.q)
    }
}

#[test]
fn the_destructor_unloads_then_deletes_in_order() {
    let mut m = Mock::default();
    m.q.add(1, 10, false);
    destroy(&mut m);
    assert!(m.unloaded);
    assert_eq!(m.deleted, [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 0)]);
}
#[test]
fn a_pending_copy_unless_blocked() {
    use crate::scenario::{
        lists::{EE_SCENARIO_LIST_EFFECTS, EE_SCENARIO_LIST_PENDING},
        store::ScenarioStore,
    };
    let mut store = ScenarioStore::new();
    let manager = store.new_manager();
    let source = store.new_element(EE_SCENARIO_LIST_EFFECTS).unwrap();
    store.manager_mut(manager).unwrap().fields.mB234 = true;
    store.add_pending_copy(manager, Some(source));
    assert!(store.manager(manager).unwrap().lists.list(EE_SCENARIO_LIST_PENDING).is_empty());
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
    let pending = store.manager(manager).unwrap().lists.list(EE_SCENARIO_LIST_PENDING);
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
    let fixture = || Mock { effects: [10, 20, 30].into_iter().filter_map(id).collect(), ..Default::default() };
    let mut m = fixture();
    m.q.add(1, 100, false);
    m.q.add(2, 200, false);
    set_timed_has_run(&mut m, id(20), true);
    let runs: Vec<bool> = (0..2).map(|i| m.q.entries[i].mHasRun).collect();
    assert_eq!(runs, vec![true, false]);
    // not in the list, and null: nothing found
    let mut m = fixture();
    m.q.add(1, 100, false);
    set_timed_has_run(&mut m, id(99), true);
    set_timed_has_run(&mut m, None, true);
    let e: EeScenarioTimedEntry = m.q.entries[0];
    assert!(!e.mHasRun);
}

#[test]
fn the_camera_moves_one_step_or_stops() {
    let mut m = Mock { start: [13., 24.], ..Default::default() };
    m.f.mStartX = 10.0;
    m.f.mStartY = 20.0;
    m.f.mIsMovingCamera = true;
    move_camera_to_start(&mut m);
    assert_eq!(m.moved, Some([13.0 - 3.0 * 5.0 / 7.0, 24.0 - 4.0 * 5.0 / 7.0]));
    let mut m = Mock { start: [10., 20.], ..Default::default() };
    m.f.mStartX = 10.0;
    m.f.mStartY = 20.0;
    move_camera_to_start(&mut m);
    assert!(m.moved.is_none());
}
/// A stream recording its ops: elements are handles 1000 + n; `fail` makes every Load fail.
struct File {
    ops: Vec<(u32, u32, u32)>,
    count: u32,
    fail_at: Option<u32>,
    object_zero: bool,
    loading_scenario: bool,
}

impl File {
    fn io(&mut self, op: u32, slot: u32, index: u32, value: crate::scenario::stream::StreamArg<'_>) -> i32 {
        use crate::scenario::stream::StreamArg;
        self.ops.push((op, slot, index));
        match op {
            EE_SCENARIO_IO_ELEMENT_NEW => {
                if let StreamArg::PtrRef(p) = value {
                    *p = 1000 as *mut c_void;
                }
                0
            }
            EE_SCENARIO_IO_ELEMENT_READ => self.fail_at.map_or(0, |_| 9),
            EE_SCENARIO_IO_CONDITION_OBJECT_ZERO => self.object_zero as i32,
            EE_SCENARIO_IO_LOADING_SCENARIO => self.loading_scenario as i32,
            EE_SCENARIO_IO_READ_ULONG | EE_SCENARIO_IO_MESSAGES_COUNT => {
                if let StreamArg::U32Ref(v) = value {
                    *v = self.count;
                }
                0
            }
            EE_SCENARIO_IO_MESSAGE_LOAD | EE_SCENARIO_IO_MESSAGE_SAVE if self.fail_at == Some(index) => 9,
            _ => 0,
        }
    }
}

fn file() -> File {
    File { ops: Vec::new(), count: 0, fail_at: None, object_zero: false, loading_scenario: false }
}

fn kept(f: &File) -> bool {
    f.ops.iter().any(|o| o.0 == EE_SCENARIO_IO_ELEMENT_KEEP)
}

#[test]
fn elements_are_kept_or_freed_as_the_original() {
    let mut f = file();
    assert_eq!(element_load(&mut |a, b, c, d| f.io(a, b, c, d), EE_SCENARIO_ELEMENT_TRIGGERS), 0);
    assert!(kept(&f));
    // a failed load: freed, its result
    let mut f = file();
    f.fail_at = Some(0);
    assert_eq!(element_load(&mut |a, b, c, d| f.io(a, b, c, d), EE_SCENARIO_ELEMENT_EFFECTS), 9);
    assert!(!kept(&f));
    assert_eq!(f.ops.last().unwrap().0, EE_SCENARIO_IO_ELEMENT_FREE);
    // an "object 0" condition is dropped
    let mut f = file();
    f.object_zero = true;
    element_load(&mut |a, b, c, d| f.io(a, b, c, d), EE_SCENARIO_ELEMENT_CONDITIONS);
    assert!(!kept(&f));
    // a pending effect only while a saved game loads
    let mut f = file();
    f.loading_scenario = true;
    element_load(&mut |a, b, c, d| f.io(a, b, c, d), EE_SCENARIO_ELEMENT_PENDING);
    assert!(!kept(&f));
    let mut f = file();
    element_load(&mut |a, b, c, d| f.io(a, b, c, d), EE_SCENARIO_ELEMENT_PENDING);
    assert!(kept(&f));
    // the other lists never ask
    assert!(!f.ops.iter().any(|o| o.0 == EE_SCENARIO_IO_CONDITION_OBJECT_ZERO));
}

#[test]
fn messages_stop_at_the_first_error() {
    let mut f = file();
    f.count = 3;
    f.fail_at = Some(1);
    assert_eq!(messages(&mut |a, b, c, d| f.io(a, b, c, d), false), 9);
    let got: Vec<(u32, u32)> = f.ops.iter().map(|o| (o.0, o.2)).collect();
    assert_eq!(
        got,
        vec![
            (EE_SCENARIO_IO_READ_ULONG, 0),
            (EE_SCENARIO_IO_MESSAGES_RESIZE, 0),
            (EE_SCENARIO_IO_MESSAGE_LOAD, 0),
            (EE_SCENARIO_IO_MESSAGE_LOAD, 1)
        ]
    );
    let mut f = file();
    f.count = 2;
    assert_eq!(messages(&mut |a, b, c, d| f.io(a, b, c, d), true), 0);
    let got: Vec<u32> = f.ops.iter().map(|o| o.0).collect();
    assert_eq!(
        got,
        vec![
            EE_SCENARIO_IO_MESSAGES_COUNT,
            EE_SCENARIO_IO_WRITE_ULONG,
            EE_SCENARIO_IO_MESSAGE_SAVE,
            EE_SCENARIO_IO_MESSAGE_SAVE
        ]
    );
}

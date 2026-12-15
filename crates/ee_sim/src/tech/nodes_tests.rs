use super::*;
use std::collections::{BTreeMap, VecDeque};

/// A node's two records copied out of the world's tech store; changes are written back when it drops.
struct RecMut {
    id: TechNodeId,
    f: EeTechNodeFields,
    d: EeTechNodeDataFields,
    was: (EeTechNodeFields, EeTechNodeDataFields),
}

impl Drop for RecMut {
    fn drop(&mut self) {
        if (self.f, self.d) != self.was {
            let (f, d) = (self.f, self.d);
            store::with_mut(|s| {
                *s.fields_mut(self.id) = f;
                s.node_data_mut(self.id).unwrap().fields = d;
            });
        }
    }
}

/// A node (or an epoch) in the world's tech store with its data.
fn make(id: i32, prerequisites: [i32; 4], epoch: bool) -> TechNodeId {
    let mut f = node_fields_new();
    let d = EeTechNodeDataFields {
        mID: id,
        mPrerequisite1: prerequisites[0],
        mPrerequisite2: prerequisites[1],
        mPrerequisite3: prerequisites[2],
        mPrerequisite4: prerequisites[3],
        ..Default::default()
    };
    f.mPrerequisiteFlags = tree::initial_prerequisite_flags(&prerequisites);
    store::test_node(f, Some(d), epoch)
}

/// The C++ side: the tree's containers, the captured entry points back into the bodies, a log of the rest.
pub(in crate::tech) struct World {
    tree: TechTreeId,
    epochs: Vec<TechNodeId>,
    nodes: Vec<BTreeMap<i32, TechNodeId>>,
    pub(in crate::tech) log: Vec<String>,
    file: VecDeque<i32>,
    fail_read: Option<usize>,
    unresearch_after_count: Option<i32>,
    reads: usize,
    effects: BTreeMap<i32, Vec<[i32; 3]>>,
    local: bool,
    pub(in crate::tech) media_effects: Vec<crate::scenario::event::EeScenarioEvEffect>,
    pub(in crate::tech) media_log: Vec<(Media, i32, bool)>,
}

impl World {
    /// Epochs 0..3 with required counts; nodes by epoch: (id, prerequisites).
    pub(in crate::tech) fn new(nodes: &[(i32, i32, [i32; 4])]) -> World {
        let tree = store::new_tree();
        store::with_tree_mut(tree, |tf| {
            tf.mEndEpoch = 2;
            tf.mEpochsBeforeWonders = 1;
        });
        let mut w = World {
            tree,
            epochs: Vec::new(),
            nodes: (0..3).map(|_| BTreeMap::new()).collect(),
            log: Vec::new(),
            file: VecDeque::new(),
            fail_read: None,
            unresearch_after_count: None,
            reads: 0,
            effects: BTreeMap::new(),
            local: false,
            media_effects: Vec::new(),
            media_log: Vec::new(),
        };
        for e in 0..3 {
            let p = make(e, [0; 4], true);
            store::with_mut(|s| {
                s.fields_mut(p).mEpoch = e;
                s.fields_mut(p).mRequiredSOL = 1;
                s.node_data_mut(p).unwrap().fields.mResearchedEvent = 100 + e;
            });
            w.epochs.push(p);
        }
        for &(epoch, id, prerequisites) in nodes {
            let p = make(id, prerequisites, false);
            let e = w.epochs[epoch as usize];
            store::with_mut(|s| {
                s.fields_mut(p).mEpoch = epoch;
                let d = &mut s.node_data_mut(p).unwrap().fields;
                d.mResearchedEvent = id + 5;
                d.mObsoleteEvent = id + 6;
                s.lists_mut(e).unwrap().nodes.insert(id, p);
            });
            w.nodes[epoch as usize].insert(id, p);
        }
        w
    }
    fn publish(&self) {
        // Publish the same epoch and node IDs used by this fixture's walk host.
        for (epoch, nodes) in self.nodes.iter().enumerate() {
            for &id in nodes.keys() {
                store::with_mut(|s| s.register_node_epoch(id, epoch as i32));
            }
        }
        store::with_tree_mut(self.tree, |t| t.epochs_mut().clone_from(&self.epochs));
    }
    fn checksum(&self) -> TreeChecksum {
        self.publish();
        store::with(|s, _| s.tree_checksum(self.tree))
    }
    fn t(&self) -> Tree {
        Tree(self.tree)
    }
    fn find(&self, id: i32) -> TechNodeId {
        if id < 3 {
            self.epochs[id as usize]
        } else {
            *self.nodes.iter().find_map(|m| m.get(&id)).unwrap()
        }
    }
    fn rec(&mut self, id: i32) -> RecMut {
        let n = self.find(id);
        let (f, d) = (rd(n), data(n));
        RecMut { id: n, f, d, was: (f, d) }
    }
    fn with_tree<R>(&self, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        store::with_tree(self.tree, f)
    }
    fn with_tree_mut<R>(&mut self, f: impl FnOnce(&mut EeTechTreeFields) -> R) -> R {
        store::with_tree_mut(self.tree, f)
    }
    fn epoch_index(&self, n: TechNodeId) -> Option<usize> {
        self.epochs.iter().position(|&e| e == n)
    }
    fn logged(&self, prefix: &str) -> Vec<String> {
        self.log.iter().filter(|l| l.starts_with(prefix)).cloned().collect()
    }
}

impl TreeRecords for World {
    fn tree(&self) -> Tree {
        self.t()
    }
    fn verify_failed(&mut self, line: i32) {
        self.log.push(format!("verify {line}"))
    }

    fn epochs(&mut self) -> i32 {
        self.epochs.len() as i32
    }
    fn epoch_count(&mut self) -> i32 {
        3
    }
    fn epoch(&mut self, index: i32) -> TechNodeId {
        self.epochs[index as usize]
    }
    fn node(&mut self, id: i32) -> Option<TechNodeId> {
        if (0..3).contains(&id) {
            Some(self.epochs[id as usize])
        } else {
            self.nodes.iter().find_map(|m| m.get(&id).copied())
        }
    }
    fn epoch_of(&mut self, id: i32) -> i32 {
        if (0..3).contains(&id) {
            id
        } else {
            self.nodes.iter().position(|m| m.contains_key(&id)).map_or(-1, |e| e as i32)
        }
    }
}
impl TechHost for World {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>> {
        None
    }
    fn player_index(&mut self) -> i32 {
        self.log.push("player index".into());
        2
    }
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>) -> i32 {
        self.log.push(format!("research {}", id_of(n)));
        if self.epoch_index(n).is_some() {
            epoch_research(self, self.t(), n, id_of(n), unit)
        } else {
            node_research(self, n, unit)
        }
    }
    fn research_epoch(&mut self, e: TechNodeId, id: i32, unit: Option<crate::ids::UnitId>) -> i32 {
        epoch_research(self, self.t(), e, id, unit)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32) {
        node_set_prerequisite(self, n, id)
    }
    fn add_sol(&mut self, e: TechNodeId) {
        epoch_add_sol(self, self.t(), e)
    }
    fn update_availability(&mut self, e: TechNodeId) {
        epoch_update_availability(self, self.t(), e)
    }
    fn walk_begin(&mut self) {
        self.log.push("begin".into())
    }
    fn walk_step(&mut self, id: i32, action: i32) {
        self.log.push(format!("step {id} {action}"))
    }
    fn walk(&mut self, kind: i32, with_tree: bool, node: Option<TechNodeId>, a: i32, b: i32, result: i32) {
        self.log.push(format!("walk {kind} {a} {b} {result} {} {}", i32::from(with_tree), node.map_or(-1, id_of)))
    }
    fn capture_epochs(&mut self, change: EpochChange) {
        self.log.push(format!("epochs {change:?}"))
    }
    fn with_epoch_steps(&mut self, run: impl FnOnce(&mut Self, i32)) {
        self.log.push("events false".into());
        self.log.push("begin epochs".into());
        let slots = self.epochs();
        run(self, slots);
        self.log.push("events true".into());
    }
    fn epoch_step(&mut self, step: i32, epoch: i32) {
        self.log.push(format!("epoch step {step} {epoch}"))
    }
    fn capture_research(&mut self, epoch: i32, local: bool) {
        self.log.push(format!("capture research {epoch} {local}"))
    }
    fn effect_count(&mut self, n: TechNodeId) -> i32 {
        if !self.media_effects.is_empty() {
            return self.media_effects.len() as i32;
        }
        self.effects.get(&id_of(n)).map_or(0, |v| v.len() as i32)
    }
    fn effect(&mut self, n: TechNodeId, index: i32) -> crate::scenario::event::EeScenarioEvEffect {
        if !self.media_effects.is_empty() {
            return self.media_effects[index as usize];
        }
        let [mKind, mUnitClass, mTechnology] = self.effects[&id_of(n)][index as usize];
        crate::scenario::event::EeScenarioEvEffect { mKind, mUnitClass, mTechnology, ..Default::default() }
    }
    fn trigger(&mut self, event: i32, id: i32, _unit: Option<crate::ids::UnitId>) {
        self.log.push(format!("trigger {event} {id}"))
    }
    fn update_interface(&mut self, changed: bool) {
        self.log.push(format!("ui {}", i32::from(changed)))
    }
    fn on_researched(&mut self, id: i32) {
        self.log.push(format!("researched {id}"))
    }
    fn count_research(&mut self) {
        self.log.push("research count".into())
    }
    fn count_epoch(&mut self) {
        self.log.push("epoch count".into())
    }
    fn set_epoch_stat(&mut self, epoch: i32) {
        self.log.push(format!("epoch stat {epoch}"))
    }
    fn unload_unit_media(&mut self, class: i32) {
        self.log.push(format!("unload {class}"))
    }
    fn is_local(&mut self) -> bool {
        self.local
    }
    fn show_epoch_name(&mut self, id: i32) {
        self.log.push(format!("show epoch {id}"))
    }
    fn needs_unit_media(&mut self, node: TechNodeId) -> bool {
        data(node).mUnitClass == 77
    }
    fn media(&mut self, _: &crate::tech::area_records::AreaRecords, _player: usize, kind: Media, id: i32, load: bool) {
        self.media_log.push((kind, id, load));
    }
}
impl TechFile for World {
    fn read_long(&mut self, value: &mut i32) -> i32 {
        self.reads += 1;
        if self.fail_read == Some(self.reads) {
            return 1;
        }
        let Some(x) = self.file.pop_front() else { return 1 };
        *value = x;
        0
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        let mut v = i32::from(*value);
        let r = self.read_long(&mut v);
        *value = v != 0;
        r
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.file.push_back(value);
        if let (3, Some(id)) = (self.file.len(), self.unresearch_after_count) {
            self.unresearch_after_count = None;
            self.rec(id).f.mIsResearched = false;
        }
        0
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.write_long(i32::from(value))
    }
}
/// The game's epoch 1 tree: 1000 (comes with epoch 0), 1001 (needs 1000; counts toward the next epoch), 2000 in
/// epoch 1.
fn game() -> World {
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [1000, 0, 0, 0]), (1, 2000, [0; 4])]);
    w.rec(1000).d.mAvailableWithEpoch = true;
    w.rec(1001).d.mCountsTowardEpoch = true;
    w
}

#[test]
fn the_start_unlocks_and_researches_the_first_epoch() {
    let mut w = game();
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2);
    // the captures and the steps in the original's order
    assert_eq!(w.log[0], "epochs Range { start: 0, end: 2 }");
    assert_eq!(w.log[1], "epochs ResearchTo(0)");
    assert_eq!(w.log[2], "events false");
    assert!(w.log.last().unwrap() == "events true");
    let e0 = w.rec(0);
    assert!(e0.f.mIsAvailable && e0.f.mIsResearched && e0.f.mCurrentSOL == 1);
    assert!(w.rec(1000).f.mIsAvailable);
    assert_eq!(w.rec(1000).f.mPrerequisiteFlags, tree::PREREQUISITE_ALL);
    // 1001 has the epoch, waits for 1000
    assert!(!w.rec(1001).f.mIsAvailable);
    assert_eq!(w.rec(1001).f.mPrerequisiteFlags, 0x1d);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 0);
    assert!(w.log.contains(&"trigger 100 0".to_string()));
    assert!(w.log.contains(&"researched 0".to_string()));
    // the unlock's walk: its steps (1000 made available, 1001 given the epoch), then the record
    let unlock = w.log.iter().position(|l| l.starts_with("walk 0 ")).unwrap();
    assert_eq!(w.log[unlock], "walk 0 0 0 0 1 0");
    assert_eq!(&w.logged("step 100")[..2], &["step 1000 1", "step 1001 2"]);
}

#[test]
fn research_counts_toward_the_next_epoch() {
    let mut w = game();
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2);
    w.rec(1).f.mIsCountingSOL = true;
    w.log.clear();
    tree_research(&mut w, t, 1000, None);
    assert!(w.rec(1000).f.mIsResearched);
    assert_eq!(w.log, vec!["research 1000", "trigger 1005 1000", "ui 0", "researched 1000"]);
    // not available yet: refused, nothing counted
    w.log.clear();
    tree_research(&mut w, t, 1001, None);
    assert_eq!(w.log, vec!["research 1001"]);
    tree_set_prerequisite(&mut w, 1001, 1000);
    assert!(w.rec(1001).f.mIsAvailable);
    assert!(w.log.contains(&format!("trigger {} 1001", EVENT_HOOK_TECH_RESEARCHED)));
    assert!(w.log.contains(&"research count".to_string()));
    w.log.clear();
    tree_research(&mut w, t, 1001, None);
    assert_eq!(w.rec(1).f.mCurrentSOL, 1);
    assert!(w.rec(1).f.mIsAvailable);
    assert!(w.log.contains(&format!("trigger {} 1", EVENT_HOOK_EPOCH_AVAILABLE)));
    // the epoch's research: the statistics series, the tree's epoch
    w.log.clear();
    tree_research(&mut w, t, 1, None);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    assert!(w.log.contains(&"epoch count".to_string()));
    assert_eq!(w.rec(2000).f.mPrerequisiteFlags, 0x1f);
    // a refused id outside every epoch: nothing at all
    w.log.clear();
    tree_research(&mut w, t, 9999, None);
    assert!(w.log.is_empty());
}

#[test]
fn availability_and_obsolescence_by_kind() {
    let mut w = game();
    let t = w.t();
    let n = w.epochs[0];
    w.rec(0).f.mIsAvailable = true;
    assert!(store::with(|s, _| available_in(s, t, n, s.epochs.count)));
    w.rec(0).f.mObsoleteEpoch = -5;
    // an epoch's obsolescence is its flag alone
    assert!(!store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    let n = w.nodes[0][&1000];
    w.rec(1000).f.mObsoleteEpoch = -1;
    assert!(store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    w.rec(1000).f.mIsAvailable = true;
    assert!(!store::with(|s, _| available_in(s, t, n, s.epochs.count)));
}

#[test]
fn obsolete_nodes_unload_their_media_unless_kept() {
    let mut w = game();
    let t = w.t();
    w.rec(1001).d.mUnitClass = 77;
    w.rec(1001).f.mIsUnitMediaLoaded = true;
    tree_make_obsolete(&mut w, t, 1001);
    assert!(w.rec(1001).f.mIsObsolete && !w.rec(1001).f.mIsUnitMediaLoaded);
    assert!(w.log.contains(&"unload 77".to_string()));
    assert!(w.log.contains(&"walk 5 1 0 3 1 1001".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 4 1001 0 1 1 0");
    // again: already obsolete, nothing fires
    w.log.clear();
    let n = w.nodes[0][&1001];
    node_set_obsolete(&mut w, n, true, false);
    assert_eq!(w.log, vec!["begin", "walk 5 1 0 0 1 1001"]);
    // kept media
    w.rec(1000).d.mUnitClass = 77;
    w.rec(1000).f.mIsUnitMediaLoaded = true;
    let n = w.nodes[0][&1000];
    node_set_obsolete(&mut w, n, true, true);
    assert!(w.rec(1000).f.mIsUnitMediaLoaded);
    // the epoch itself while ahead: its obsolete event; once reached: nothing
    w.log.clear();
    tree_make_obsolete(&mut w, t, 2);
    assert!(w.rec(2).f.mIsObsolete);
    assert_eq!(w.log[1], "trigger 0 2");
    w.with_tree_mut(|t| t.mCurrentEpoch = 1);
    w.log.clear();
    tree_make_obsolete(&mut w, t, 1);
    assert_eq!(w.log, vec!["begin", "walk 4 1 0 3 1 1"]);
    // outdated nodes of the epochs up to the current one
    w.rec(2000).f.mObsoleteEpoch = 0;
    tree_obsolete_outdated(&mut w, t);
    assert!(w.rec(2000).f.mIsObsolete);
}

#[test]
fn the_editor_flag_recurses_both_ways() {
    let mut w =
        World::new(&[(0, 1000, [0; 4]), (0, 1001, [1000, 0, 0, 0]), (0, 1002, [0, 0, 0, 1001]), (1, 2000, [0; 4])]);
    let a = w.nodes[0][&1000];
    node_set_editor_obsoleted(&mut w, a, true, true);
    assert!(
        w.rec(1000).f.mScenEditorObsoleted && w.rec(1001).f.mScenEditorObsoleted && w.rec(1002).f.mScenEditorObsoleted
    );
    assert!(!w.rec(2000).f.mScenEditorObsoleted);
    let c = w.nodes[0][&1002];
    node_set_editor_obsoleted(&mut w, c, false, true);
    assert!(!w.rec(1000).f.mScenEditorObsoleted && !w.rec(1001).f.mScenEditorObsoleted);
    // without recursion only the node
    node_set_editor_obsoleted(&mut w, a, true, false);
    assert!(w.rec(1000).f.mScenEditorObsoleted && !w.rec(1001).f.mScenEditorObsoleted);
    w.publish();
    store::with(|store, _| {
        assert!(store.node_depends_on(w.tree, c, 1000));
        assert!(!store.node_depends_on(w.tree, c, 2000));
    });
}

#[test]
fn a_saved_tree_loads_and_applies_back() {
    let mut w = game();
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2);
    tree_research(&mut w, t, 1000, None);
    w.rec(2000).f.mScenEditorObsoleted = true;
    w.rec(1001).f.mIsObsolete = true;
    w.rec(1).f.mCurrentSOL = 1;
    w.publish();
    assert_eq!(tree_save(&mut w, t), 0);
    // epochs, wonders, 4 ids (1000 researched, 1001 obsolete, 2000 editor, epoch 0 researched)
    let words: Vec<i32> = w.file.iter().copied().collect();
    assert_eq!(&words[..3], &[3, 1, 4]);
    assert_eq!(&words[3..19], &[1000, 1, 0, 0, 1001, 0, 1, 0, 2000, 0, 0, 1, 0, 1, 0, 0]);
    assert_eq!(&words[19..], &[0, 0, 2, 1, 1, 0]);
    let file = w.file.clone();

    let mut b = game();
    b.file = file;
    let bt = b.t();
    assert_eq!(tree_load(&mut b, bt, 0, 0x118), 0);
    assert!(b.with_tree(|t| t.mIsLoaded));
    let saved = bt.saved_copy();
    assert_eq!(saved.researched, vec![0, 1000, 0]);
    assert_eq!(saved.obsolete, vec![1001]);
    assert_eq!(saved.editor_obsoleted, vec![2000]);
    assert_eq!(saved.sols, vec![(0, 1), (1, 1), (2, 0)]);
    assert!(!b.rec(1).f.mIsCountingSOL);
    tree_apply_saved_state(&mut b, bt, true, true);
    for id in [0, 1000, 1001, 2000] {
        assert_eq!(b.rec(id).f.mIsResearched, w.rec(id).f.mIsResearched, "{id}");
        assert_eq!(b.rec(id).f.mIsObsolete, w.rec(id).f.mIsObsolete, "{id}");
        assert_eq!(b.rec(id).f.mScenEditorObsoleted, w.rec(id).f.mScenEditorObsoleted, "{id}");
    }
    assert!(b.rec(1).f.mIsCountingSOL && b.rec(1).f.mIsAvailable);
    assert_eq!(b.log.last().unwrap(), "ui 1");
    assert_eq!(b.checksum().verified(), w.checksum().verified());
}

#[test]
fn saving_keeps_selected_ids_but_rereads_flags_after_file_callbacks() {
    let mut w = game();
    let tree = w.t();
    w.rec(1000).f.mIsResearched = true;
    w.unresearch_after_count = Some(1000);
    w.publish();
    assert_eq!(tree_save(&mut w, tree), 0);
    let header: Vec<_> = w.file.iter().take(7).copied().collect();
    assert_eq!(header, [3, 1, 1, 1000, 0, 0, 0]);
    assert!(!w.rec(1000).f.mIsResearched);
}

#[test]
fn old_saves_read_fourteen_epochs_and_a_failed_read_stops() {
    let mut w = game();
    let t = w.t();
    w.file = VecDeque::from(vec![3, 1, 0, 2, 0, 2, 7, 8, 9]);
    // 0.0xe9: 14 epochs asked, the tree's three read
    assert_eq!(tree_load(&mut w, t, 0, 0xe9), 0);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 2);
    assert_eq!(w.rec(2).f.mCurrentSOL, 9);
    assert_eq!(w.t().saved_copy().researched, vec![0, 1, 2]);
    // the wonders' read fails: nothing more
    let mut b = game();
    b.file = VecDeque::from(vec![3, 1, 0]);
    b.fail_read = Some(2);
    let bt = b.t();
    assert_eq!(tree_load(&mut b, bt, 0, 0x118), 1);
    assert!(!b.with_tree(|t| t.mIsLoaded));
}

#[test]
fn checksum_matches_the_weighted_sum() {
    let mut w = game();
    w.rec(1000).f.mIsResearched = true;
    w.rec(2000).f.mIsObsolete = true;
    let ids = [1000, 1001, 2000, 0, 1, 2];
    let entries: Vec<_> = ids
        .iter()
        .map(|&id| tree::EeTechChecksumEntry { id, researched: id == 1000, obsolete: id == 2000, pad: [0; 2] })
        .collect();
    assert_eq!(w.checksum().verified(), tree::checksum(&entries));
    // The map key still exists, but the record now names an unknown id.
    w.rec(1001).d.mID = 99999;
    let invalid = w.checksum();
    assert_eq!(invalid.missing, 1);
    assert_eq!(invalid.sum, tree::checksum(&entries).wrapping_add(99999 * 16));
}

#[test]
fn epochs_set_advance_and_nodes_wait_for_their_delay() {
    let mut w = game();
    let t = w.t();
    w.local = true;
    tree_set_epoch(&mut w, t, 1);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    assert!(w.log.contains(&"epoch stat 1".to_string()));
    assert!(w.log.contains(&"show epoch 1".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 7 1 0 1 1 -1");
    // never back
    w.log.clear();
    tree_set_epoch(&mut w, t, 0);
    assert_eq!(w.log.last().unwrap(), "walk 7 0 0 0 1 -1");
    tree_advance_epoch(&mut w, t);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 2);
    w.log.clear();
    tree_advance_epoch(&mut w, t);
    assert_eq!(w.log, vec!["begin", "walk 8 3 2 0 1 -1"]);
    tree_reset_epoch_range(&mut w, t, 1, 2);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    w.rec(2000).f.mResearchDelay = 2;
    tree_set_node_available(&mut w, 2000, false);
    assert!(w.rec(2000).f.mIsAvailable);
    w.rec(2000).f.mResearchDelay = 0;
    tree_set_node_available(&mut w, 2000, false);
    assert!(!w.rec(2000).f.mIsAvailable);
    assert_eq!(w.log.last().unwrap(), "walk 9 2000 0 1 1 2000");
}

#[test]
fn a_research_delay_counts_down_and_kinds_research_with_their_epoch() {
    let mut w = game();
    let n = w.nodes[0][&1000];
    w.rec(1000).f.mResearchDelay = 2;
    w.rec(1000).f.mIsAvailable = true;
    assert_eq!(node_research(&mut w, n, None), tree::RESULT_REFUSED);
    assert_eq!(w.rec(1000).f.mResearchDelay, 1);
    w.rec(1001).d.mKind = 7;
    w.rec(1001).d.mResearchedWithEpoch = true;
    let e = w.epochs[0];
    w.log.clear();
    epoch_research_kind(&mut w, e, 7, true);
    assert_eq!(w.log, vec!["begin", "step 1000 0", "step 1001 1", "research 1001", "walk 2 7 1 0 1 0"]);
}

#[test]
fn the_record_fills_the_node_and_the_epoch() {
    let r = EeTechTreeRecord {
        mID: 1203,
        mEpoch: 4,
        mObsoleteEpoch: 9,
        mCost2: 50,
        mCost3: 30,
        mCost4: 40,
        mCost5: 60,
        mCost6: 70,
        mPrerequisite2: 1100,
        mMakesUnit: 1,
        mObsoletedByDefault: 1,
        mRequiredSOL: 6,
        mCalamity: -1,
        ..Default::default()
    };
    let mut n = node_fields_new();
    let mut d = EeTechNodeDataFields { mCosts: [9; 7], ..Default::default() };
    fill_from_record(&mut n, &mut d, &r, false);
    assert_eq!(d.mCosts, [0, 0, 50, 30, 40, 60, 70]);
    assert!(d.mMakesUnit && d.mObsoletedByDefault && !d.mCountsTowardEpoch);
    assert_eq!(d.mCalamity, 0xffff_ffff);
    assert_eq!(n.mPrerequisiteFlags, 2 | 8 | 0x10);
    assert!(n.mScenEditorObsoleted && n.mIsAllowed);
    assert_eq!((n.mEpoch, n.mObsoleteEpoch, n.mRequiredSOL), (0, 9, 0));
    let mut e = node_fields_new();
    fill_from_record(&mut e, &mut d, &r, true);
    assert_eq!((e.mEpoch, e.mObsoleteEpoch, e.mRequiredSOL, e.mPrerequisiteFlags), (4, 9, 6, 0));
    assert!(!e.mScenEditorObsoleted);
}

#[test]
fn missing_player_cannot_receive_a_scenario_tree_effect() {
    use crate::units::player::PlayerQuery;
    let world = crate::World::new();
    assert_eq!(PlayerTechnology(1001).read(&world, 0), None);
    assert!(!LatestEffect { id: 1000, unit_type: 50, kind: 6 }.read(&world, 0));
}

#[test]
fn the_media_table_files_effects_by_unit_type() {
    let mut w = game();
    use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable};
    let mut world = crate::World::new();
    for (slot, unit_type) in [(5, 50), (6, 60)] {
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = unit_type;
        world.unit_classes_mut().insert(crate::ids::ClassId::new(slot), class);
    }
    let epochs = w.epochs.clone();
    w.with_tree_mut(|t| {
        t.mStartEpoch = 1;
        t.epochs_mut().extend(epochs);
    });
    let catalog = store::with_mut(|s| std::mem::take(&mut s.epochs));
    for (id, epoch) in [(1000, 0), (1001, 0), (2000, 1)] {
        store::with_mut(|s| s.register_node_epoch(id, epoch));
    }
    w.rec(2000).d.mUnitClass = 6;
    w.rec(1000).d.mResearchedEvent = 1;
    w.rec(1001).d.mResearchedEvent = 2;
    // Include a missing class, an invalid effect index and a truncated event.
    let events = EvTable::from_records(
        vec![
            EeScenarioEvent::default(),
            EeScenarioEvent { effects: vec![0, 1, 2, 3, -1], mNumEffects: 6, mID: 1 },
            EeScenarioEvent { effects: vec![0], mNumEffects: 1, mID: 2 },
        ],
        [[6, 5, 0], [0x11, 5, 0], [9, 0, 2000], [6, 9, 0]]
            .map(|[kind, class, technology]| EeScenarioEvEffect {
                mKind: kind,
                mUnitClass: class,
                mTechnology: technology,
                ..Default::default()
            })
            .to_vec(),
    );
    let effects = |t| store::with(|s, _| class_effects(s, t, world.unit_classes(), &events));
    let mut table = UnitClassTable::new();
    apply_class_effects(&mut table, effects(w.tree));
    assert_eq!(table[&50].techs[0], vec![1000, 1001]);
    assert_eq!(table[&50].techs[3], vec![1000]);
    assert_eq!(table[&60].technology, 1000);
    assert_eq!(table[&50].technology, tree::TECH_NONE);
    // 1001 comes later and is used (its epoch 0 before the start): 1000's model is not the latest
    let latest = |w: &mut World, id, unit_type| {
        store::with(|s, _| LatestEffect { id, unit_type, kind: 6 }.in_tree(s, w.tree, &table))
    };
    assert!(!latest(&mut w, 1000, 50));
    assert!(latest(&mut w, 1001, 50));
    w.rec(1001).f.mScenEditorObsoleted = true;
    assert!(latest(&mut w, 1000, 50));
    assert!(latest(&mut w, 1000, 51));
    assert!(later_effects(&table, 1000, 50, 0).is_none());
    // Rebuilding appends to existing media lists without clearing unrelated upgrades.
    table.get_mut(&50).unwrap().technology = 999;
    apply_class_effects(&mut table, effects(w.tree));
    store::with_mut(|s| s.epochs = catalog);
    assert_eq!(table[&50].techs[0], [1000, 1001, 1000, 1001]);
    assert_eq!(table[&50].technology, 999);
}

#[test]
fn assignment_copies_each_kinds_fields() {
    let src = EeTechNodeFields {
        mIsResearched: true,
        mIsObsolete: true,
        mIsAvailable: true,
        mPrerequisiteFlags: 6,
        mIsAllowed: false,
        mScenEditorObsoleted: true,
        mIsUnitMediaLoaded: true,
        mIsCountingSOL: true,
        mEpoch: 3,
        mObsoleteEpoch: 9,
        mResearchDelay: 2,
        mRequiredSOL: 4,
        mFirstNodeID: 3001,
        mCurrentSOL: 1,
        mNextEpoch: 4,
        mTitleID: 77,
        ..Default::default()
    };
    let base = EeTechNodeFields { mIsAllowed: true, mIsCountingSOL: true, mTitleID: 5, ..Default::default() };
    let mut node = base;
    assign(&mut node, &src, false);
    assert_eq!((node.mEpoch, node.mObsoleteEpoch, node.mResearchDelay, node.mPrerequisiteFlags), (3, 9, 2, 6));
    assert!(node.mIsResearched && node.mIsObsolete && node.mIsAvailable && !node.mIsAllowed);
    assert!(node.mScenEditorObsoleted && node.mIsUnitMediaLoaded && node.mIsCountingSOL);
    assert_eq!(
        (node.mRequiredSOL, node.mFirstNodeID, node.mCurrentSOL, node.mNextEpoch, node.mTitleID),
        (0, 0, 0, 0, 5)
    );
    let mut epoch = base;
    assign(&mut epoch, &src, true);
    assert_eq!((epoch.mRequiredSOL, epoch.mFirstNodeID, epoch.mCurrentSOL, epoch.mNextEpoch), (4, 3001, 1, 4));
    assert!(!epoch.mIsCountingSOL && !epoch.mScenEditorObsoleted && !epoch.mIsUnitMediaLoaded);
    assert_eq!((epoch.mResearchDelay, epoch.mTitleID), (0, 5));
}

#[test]
fn memory_file_round_trip_needs_only_the_selected_tree() {
    use crate::units::player_save::SaveCtx;
    use ee_base::fs::{spec::EeFsMemFileObj, EeFsMemFile};
    let id = store::new_tree();
    store::with_tree_mut(id, |tree| {
        tree.mCurrentEpoch = 2;
        tree.mStartEpoch = 1;
        tree.mEndEpoch = 4;
        tree.mEpochsBeforeWonders = 3;
    });
    let mut file = EeFsMemFileObj::new(EeFsMemFile::new(1000, true, 1));
    assert_eq!(save_player_tree(id, SaveCtx::from_ptr(&mut file)), 0);
    assert_eq!(file.state().position(), 24);
    file.state_mut().set_position(0, 0);
    let loaded = store::new_tree();
    assert_eq!(load_player_tree(loaded, SaveCtx::from_ptr(&mut file), crate::save_versions::CURRENT), 0);
    let result = store::remove_tree(loaded).unwrap();
    assert!(result.mIsLoaded);
    assert_eq!((result.mCurrentEpoch, result.mStartEpoch, result.mEndEpoch, result.mEpochsBeforeWonders), (2, 1, 4, 3));
    assert_eq!(result.mSaved.unwrap().researched, vec![0, 1, 2]);
    store::remove_tree(id);
}

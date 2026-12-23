use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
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
    replace_on_range_read: bool,
    unresearch_after_count: Option<i32>,
    delay_on_trigger: Option<(TechNodeId, i32)>,
    clear_media_on_trigger: Option<TechNodeId>,
    grant_on_research: Option<TechNodeId>,
    obsolete_on_trigger: Option<TechNodeId>,
    grant_after_verify: Option<TechNodeId>,
    replace_after_availability: Option<TechNodeId>,
    store_reads: std::cell::Cell<usize>,
    reads: usize,
    local: bool,
}

impl World {
    /// Epochs 0..3 with required counts; nodes by epoch: (id, prerequisites).
    pub(in crate::tech) fn new(nodes: &[(i32, i32, [i32; 4])]) -> World {
        let tree = store::new_tree();
        store::with_tree_mut(tree, |tf| {
            tf.mEndEpoch = 2;
            tf.mEpochsBeforeWonders = 1;
        });
        store::with_mut(|s| s.epochs.count = 3);
        let mut w = World {
            tree,
            epochs: Vec::new(),
            nodes: (0..3).map(|_| BTreeMap::new()).collect(),
            log: Vec::new(),
            file: VecDeque::new(),
            fail_read: None,
            replace_on_range_read: false,
            unresearch_after_count: None,
            delay_on_trigger: None,
            clear_media_on_trigger: None,
            grant_on_research: None,
            obsolete_on_trigger: None,
            grant_after_verify: None,
            replace_after_availability: None,
            store_reads: Default::default(),
            reads: 0,
            local: false,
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
        w.publish();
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
    fn rec(&mut self, id: i32, sim_world: &crate::World) -> RecMut {
        let n = self.find(id);
        let (f, d) = (self.node_fields(n, sim_world), self.node_data(n, sim_world));
        RecMut { id: n, f, d, was: (f, d) }
    }
    fn with_tree<R>(&self, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        store::with_tree(self.tree, f)
    }
    fn with_tree_mut<R>(&mut self, f: impl FnOnce(&mut EeTechTreeFields) -> R) -> R {
        store::with_tree_mut(self.tree, f)
    }
    fn saved_copy(&self) -> EeTechTreeSaved {
        self.with_tree(|t| t.mSaved.as_deref().cloned().unwrap_or_default())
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
    fn verify_failed(&mut self, line: i32, sim_world: &mut crate::World) {
        if let Some(node) = self.grant_after_verify.take() {
            self.with_tree_mut(|tree| tree.mStartEpoch = 2);
            self.update_node(node, |f| f.mIsResearched = true, sim_world);
        }
        self.log.push(format!("verify {line}"))
    }
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, _sim_world: &crate::World) -> R {
        self.store_reads.set(self.store_reads.get() + 1);
        store::with(f)
    }
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, _sim_world: &mut crate::World) -> R {
        store::with_mut(f)
    }
}
impl TechHost for World {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>> {
        None
    }
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>, sim_world: &mut crate::World) -> i32 {
        let id = self.node_id(n, sim_world);
        self.log.push(format!("research {id}"));
        if self.epoch_index(n).is_some() {
            epoch_research(self, self.t(), n, id, unit, sim_world)
        } else {
            node_research(self, n, unit, sim_world)
        }
    }
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: i32,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> i32 {
        epoch_research(self, self.t(), e, id, unit, sim_world)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32, sim_world: &mut crate::World) {
        node_set_prerequisite(self, n, id, sim_world)
    }
    fn add_sol(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        epoch_add_sol(self, self.t(), e, sim_world)
    }
    fn update_availability(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        epoch_update_availability(self, self.t(), e, sim_world);
        if let Some(next) = self.replace_after_availability.take() {
            self.with_tree_mut(|tree| tree.epochs_mut()[1] = next);
        }
    }
    fn walk_begin(&mut self) {
        self.log.push("begin".into())
    }
    fn walk_step(&mut self, id: i32, action: i32) {
        self.log.push(format!("step {id} {action}"))
    }
    fn walk(
        &mut self,
        kind: i32,
        with_tree: bool,
        node: Option<TechNodeId>,
        a: i32,
        b: i32,
        result: i32,
        sim_world: &crate::World,
    ) {
        let node_id = node.map_or(-1, |n| self.node_id(n, sim_world));
        self.log.push(format!("walk {kind} {a} {b} {result} {} {node_id}", i32::from(with_tree)))
    }
    fn capture_epochs(&mut self, change: EpochChange, _sim_world: &crate::World) {
        self.log.push(format!("epochs {change:?}"))
    }
    fn begin_epoch_steps(&mut self, epoch: i32, sim_world: &crate::World) -> EpochWalk {
        self.log.push("events false".into());
        self.log.push("begin epochs".into());
        let slots = self.epochs(sim_world);
        EpochWalk {
            _suppression: store::with(|s, _| s.events.suppress()),
            slots,
            local: self.local && (0..slots).contains(&epoch),
        }
    }
    fn epoch_step(&mut self, step: i32, epoch: i32) {
        self.log.push(format!("epoch step {step} {epoch}"))
    }
    fn capture_research(&mut self, epoch: i32, walk: EpochWalk, _sim_world: &crate::World) {
        self.log.push(format!("capture research {epoch} {}", walk.local));
        drop(walk);
        self.log.push("events true".into());
    }
    fn commit_node<R>(
        &mut self,
        change: impl FnOnce(&mut store::TechStore) -> (R, NodeNotice),
        sim_world: &mut crate::World,
    ) -> R {
        let (result, notice) = self.write_store(change, sim_world);
        let (event, id) = match notice {
            NodeNotice::None => return result,
            NodeNotice::EpochStatistic(change) => {
                match change {
                    EpochProgress::Researched => self.log.push("epoch count".into()),
                    EpochProgress::Set(0) => (),
                    EpochProgress::Set(epoch) | EpochProgress::Reset { start: epoch, .. } => {
                        self.log.push(format!("epoch stat {epoch}"))
                    }
                }
                return result;
            }
            NodeNotice::Refresh(refresh) => {
                self.refresh(refresh, sim_world);
                return result;
            }
            NodeNotice::Event { event, id, .. } => (event, id),
        };
        if let Some(next) = self.obsolete_on_trigger.take() {
            self.with_tree_mut(|t| t.mCurrentEpoch = 0);
            self.update_node(next, |f| f.mObsoleteEpoch = 0, sim_world);
        }
        if let Some(next) = self.grant_on_research.take() {
            self.write_store(|s| s.node_data_mut(next).unwrap().fields.mResearchedWithEpoch = true, sim_world);
        }
        if let Some((node, delay)) = self.delay_on_trigger.take() {
            self.update_node(
                node,
                |fields| {
                    assert!(fields.mIsResearched);
                    fields.mResearchDelay = delay;
                },
                sim_world,
            );
        }
        if let Some(node) = self.clear_media_on_trigger.take() {
            self.update_node(
                node,
                |fields| {
                    assert!(fields.mIsObsolete);
                    fields.mIsUnitMediaLoaded = false;
                },
                sim_world,
            );
        }
        self.log.push(format!("trigger {event} {id}"));
        result
    }
    fn refresh(&mut self, change: TechRefresh, _sim_world: &mut crate::World) {
        if let TechRefresh::Title(id) = change {
            self.log.push(format!("show epoch {id}"));
            return;
        }
        if change == TechRefresh::Prerequisite {
            self.log.push("research count".into());
        }
        self.log.push(format!("ui {}", i32::from(change == TechRefresh::CurrentEpoch)))
    }
    fn finish_research(&mut self, id: i32, node: Option<TechNodeId>, sim_world: &mut crate::World) {
        self.refresh(if node.is_some() { TechRefresh::Group } else { TechRefresh::CurrentEpoch }, sim_world);
        self.log.push(format!("researched {id}"));
        if let Some(node) = node {
            self.update_node(node, |f| f.mResearchDelay = tree::research_delay_after(f.mResearchDelay), sim_world);
        }
    }
    fn finish_obsolete(&mut self, node: TechNodeId, check_media: bool, sim_world: &mut crate::World) -> bool {
        self.refresh(TechRefresh::Group, sim_world);
        if !check_media {
            return false;
        }
        let class = self.node_data(node, sim_world).mUnitClass;
        if class != 77 || !self.node_fields(node, sim_world).mIsUnitMediaLoaded {
            return false;
        }
        self.log.push(format!("unload {class}"));
        self.update_node(node, |f| f.mIsUnitMediaLoaded = false, sim_world);
        true
    }
}
impl TechFile for World {
    fn read_long(&mut self, value: &mut i32, sim_world: &crate::World) -> i32 {
        self.reads += 1;
        if self.replace_on_range_read {
            match self.reads {
                4 => self.with_tree_mut(|t| t.mStartEpoch = 27),
                6 => self.rec(1, sim_world).f.mCurrentSOL = 33,
                _ => {}
            }
        }
        if self.fail_read == Some(self.reads) {
            return 1;
        }
        let Some(x) = self.file.pop_front() else { return 1 };
        *value = x;
        0
    }
    fn read_bool(&mut self, value: &mut bool, sim_world: &crate::World) -> i32 {
        let mut v = i32::from(*value);
        let r = self.read_long(&mut v, sim_world);
        *value = v != 0;
        r
    }
    fn write_long(&mut self, value: i32, sim_world: &crate::World) -> i32 {
        self.file.push_back(value);
        if let (3, Some(id)) = (self.file.len(), self.unresearch_after_count) {
            self.unresearch_after_count = None;
            self.rec(id, sim_world).f.mIsResearched = false;
        }
        0
    }
    fn write_bool(&mut self, value: bool, sim_world: &crate::World) -> i32 {
        self.write_long(i32::from(value), sim_world)
    }
}
/// The game's epoch 1 tree: 1000 (comes with epoch 0), 1001 (needs 1000; counts toward the next epoch), 2000 in
/// epoch 1.
fn game(sim_world: &crate::World) -> World {
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [1000, 0, 0, 0]), (1, 2000, [0; 4])]);
    w.rec(1000, sim_world).d.mAvailableWithEpoch = true;
    w.rec(1001, sim_world).d.mCountsTowardEpoch = true;
    w
}

#[test]
fn the_start_unlocks_and_researches_the_first_epoch() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2, sim_world);
    // the captures and the steps in the original's order
    assert_eq!(w.log[0], "epochs Range { start: 0, end: 2 }");
    assert_eq!(w.log[1], "epochs ResearchTo(0)");
    assert_eq!(w.log[2], "events false");
    assert!(w.log.last().unwrap() == "events true");
    let e0 = w.rec(0, sim_world);
    assert!(e0.f.mIsAvailable && e0.f.mIsResearched && e0.f.mCurrentSOL == 1);
    assert!(w.rec(1000, sim_world).f.mIsAvailable);
    assert_eq!(w.rec(1000, sim_world).f.mPrerequisiteFlags, tree::PREREQUISITE_ALL);
    // 1001 has the epoch, waits for 1000
    assert!(!w.rec(1001, sim_world).f.mIsAvailable);
    assert_eq!(w.rec(1001, sim_world).f.mPrerequisiteFlags, 0x1d);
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
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2, sim_world);
    w.rec(1, sim_world).f.mIsCountingSOL = true;
    w.log.clear();
    tree_research(&mut w, t, 1000, None, sim_world);
    assert!(w.rec(1000, sim_world).f.mIsResearched);
    assert_eq!(w.log, vec!["research 1000", "trigger 1005 1000", "ui 0", "researched 1000"]);
    // not available yet: refused, nothing counted
    w.log.clear();
    tree_research(&mut w, t, 1001, None, sim_world);
    assert_eq!(w.log, vec!["research 1001"]);
    tree_set_prerequisite(&mut w, 1001, 1000, sim_world);
    assert!(w.rec(1001, sim_world).f.mIsAvailable);
    assert!(w.log.contains(&format!("trigger {} 1001", EVENT_HOOK_TECH_RESEARCHED)));
    assert!(w.log.contains(&"research count".to_string()));
    w.log.clear();
    tree_research(&mut w, t, 1001, None, sim_world);
    assert_eq!(w.rec(1, sim_world).f.mCurrentSOL, 1);
    assert!(w.rec(1, sim_world).f.mIsAvailable);
    assert!(w.log.contains(&format!("trigger {} 1", EVENT_HOOK_EPOCH_AVAILABLE)));
    // the epoch's research: the statistics series, the tree's epoch
    w.log.clear();
    tree_research(&mut w, t, 1, None, sim_world);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    assert!(w.log.contains(&"epoch count".to_string()));
    assert_eq!(w.rec(2000, sim_world).f.mPrerequisiteFlags, 0x1f);
    // a refused id outside every epoch: nothing at all
    w.log.clear();
    tree_research(&mut w, t, 9999, None, sim_world);
    assert!(w.log.is_empty());
}

#[test]
fn availability_and_obsolescence_by_kind() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    let n = w.epochs[0];
    w.rec(0, sim_world).f.mIsAvailable = true;
    assert!(store::with(|s, _| available_in(s, t, n, s.epochs.count)));
    w.rec(0, sim_world).f.mObsoleteEpoch = -5;
    // an epoch's obsolescence is its flag alone
    assert!(!store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    let n = w.nodes[0][&1000];
    w.rec(1000, sim_world).f.mObsoleteEpoch = -1;
    assert!(store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    w.rec(1000, sim_world).f.mIsAvailable = true;
    assert!(!store::with(|s, _| available_in(s, t, n, s.epochs.count)));
}

#[test]
fn epoch_walk_batches_skips_but_resamples_members_after_an_obsolete_event() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [0; 4]), (0, 1002, [0; 4]), (0, 1003, [0; 4])]);
    let tree = w.t();
    let epoch = w.epochs[0];
    w.with_tree_mut(|t| t.mCurrentEpoch = 1);
    w.store_reads.set(0);
    epoch_obsolete_outdated(&mut w, tree, epoch, sim_world);
    // One read for the four members and one for the fixture's final walk record.
    assert_eq!(w.store_reads.get(), 2);
    assert_eq!(w.logged("step"), ["step 1000 0", "step 1001 0", "step 1002 0", "step 1003 0"]);
    w.log.clear();
    w.rec(1001, sim_world).f.mObsoleteEpoch = 0;
    w.obsolete_on_trigger = Some(w.find(1003));
    epoch_obsolete_outdated(&mut w, tree, epoch, sim_world);
    assert_eq!(w.logged("step"), ["step 1000 0", "step 1001 1", "step 1002 0", "step 1003 1"]);
    assert_eq!(w.logged("trigger"), ["trigger 1007 1001", "trigger 1009 1003"]);
    assert_eq!(w.log.last().unwrap(), "walk 3 1 0 0 1 0");
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 0);
    assert!(w.rec(1003, sim_world).f.mIsObsolete);
}

#[test]
fn obsolete_nodes_unload_their_media_unless_kept() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    w.rec(1001, sim_world).d.mUnitClass = 77;
    w.rec(1001, sim_world).f.mIsUnitMediaLoaded = true;
    tree_make_obsolete(&mut w, t, 1001, sim_world);
    assert!(w.rec(1001, sim_world).f.mIsObsolete && !w.rec(1001, sim_world).f.mIsUnitMediaLoaded);
    assert!(w.log.contains(&"unload 77".to_string()));
    assert!(w.log.contains(&"walk 5 1 0 3 1 1001".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 4 1001 0 1 1 0");
    // again: already obsolete, nothing fires
    w.log.clear();
    let n = w.nodes[0][&1001];
    node_set_obsolete(&mut w, n, true, false, sim_world);
    assert_eq!(w.log, vec!["begin", "walk 5 1 0 0 1 1001"]);
    // kept media
    w.rec(1000, sim_world).d.mUnitClass = 77;
    w.rec(1000, sim_world).f.mIsUnitMediaLoaded = true;
    let n = w.nodes[0][&1000];
    node_set_obsolete(&mut w, n, true, true, sim_world);
    assert!(w.rec(1000, sim_world).f.mIsUnitMediaLoaded);
    // the epoch itself while ahead: its obsolete event; once reached: nothing
    w.log.clear();
    tree_make_obsolete(&mut w, t, 2, sim_world);
    assert!(w.rec(2, sim_world).f.mIsObsolete);
    assert_eq!(w.log[1], "trigger 0 2");
    w.with_tree_mut(|t| t.mCurrentEpoch = 1);
    w.log.clear();
    tree_make_obsolete(&mut w, t, 1, sim_world);
    assert_eq!(w.log, vec!["begin", "walk 4 1 0 3 1 1"]);
    // outdated nodes of the epochs up to the current one
    w.rec(2000, sim_world).f.mObsoleteEpoch = 0;
    tree_obsolete_outdated(&mut w, t, sim_world);
    assert!(w.rec(2000, sim_world).f.mIsObsolete);
}

#[test]
fn restoring_editor_flags_and_counters_respects_duplicates_and_missing_epochs() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    w.rec(1000, sim_world).d.mObsoletedByDefault = true;
    w.rec(1000, sim_world).f.mScenEditorObsoleted = true;
    w.with_tree_mut(|tree| {
        tree.mSaved = Some(Box::new(EeTechTreeSaved {
            editor_obsoleted: vec![2000, 9999],
            sols: vec![(-1, 42), (1, 5), (3, 42), (1, 9), (2, 7)],
            ..Default::default()
        }))
    });
    let t = w.t();
    w.write_store(|s| s.restore_editor_flags(t.0), sim_world);
    assert!(!w.rec(1000, sim_world).f.mScenEditorObsoleted);
    assert!(w.rec(2000, sim_world).f.mScenEditorObsoleted);
    assert_eq!(w.write_store(|s| s.restore_counters(t.0), sim_world), 3);
    assert_eq!(w.rec(0, sim_world).f.mCurrentSOL, 0);
    assert_eq!(w.rec(1, sim_world).f.mCurrentSOL, 9);
    assert_eq!(w.rec(2, sim_world).f.mCurrentSOL, 7);
    assert!(w.log.is_empty());
}

#[test]
fn cyclic_editor_prerequisites_are_visited_once_per_change() {
    let sim_world = &mut crate::World::new();
    let mut host = World::new(&[(0, 1000, [1001, 0, 0, 0]), (1, 1001, [1000, 0, 0, 0]), (1, 2000, [0; 4])]);
    let first = host.find(1000);
    let second = host.find(1001);
    for value in [true, false] {
        node_set_editor_obsoleted(&mut host, first, value, true, sim_world);
        assert_eq!(host.node_fields(first, sim_world).mScenEditorObsoleted, value);
        assert_eq!(host.node_fields(second, sim_world).mScenEditorObsoleted, value);
        assert!(!host.node_fields(host.find(2000), sim_world).mScenEditorObsoleted);
    }
}

#[test]
fn the_editor_flag_recurses_both_ways() {
    let sim_world = &mut crate::World::new();
    let mut w =
        World::new(&[(0, 1000, [0; 4]), (0, 1001, [1000, 0, 0, 0]), (0, 1002, [0, 0, 0, 1001]), (1, 2000, [0; 4])]);
    let a = w.nodes[0][&1000];
    node_set_editor_obsoleted(&mut w, a, true, true, sim_world);
    assert!(
        w.rec(1000, sim_world).f.mScenEditorObsoleted
            && w.rec(1001, sim_world).f.mScenEditorObsoleted
            && w.rec(1002, sim_world).f.mScenEditorObsoleted
    );
    assert!(!w.rec(2000, sim_world).f.mScenEditorObsoleted);
    let c = w.nodes[0][&1002];
    node_set_editor_obsoleted(&mut w, c, false, true, sim_world);
    assert!(!w.rec(1000, sim_world).f.mScenEditorObsoleted && !w.rec(1001, sim_world).f.mScenEditorObsoleted);
    // without recursion only the node
    node_set_editor_obsoleted(&mut w, a, true, false, sim_world);
    assert!(w.rec(1000, sim_world).f.mScenEditorObsoleted && !w.rec(1001, sim_world).f.mScenEditorObsoleted);
    store::with(|store, _| {
        assert!(store.node_depends_on(w.tree, c, 1000));
        assert!(!store.node_depends_on(w.tree, c, 2000));
    });
}

#[test]
fn a_saved_tree_loads_and_applies_back() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2, sim_world);
    tree_research(&mut w, t, 1000, None, sim_world);
    w.rec(2000, sim_world).f.mScenEditorObsoleted = true;
    w.rec(1001, sim_world).f.mIsObsolete = true;
    w.rec(1, sim_world).f.mCurrentSOL = 1;
    assert_eq!(tree_save(&mut w, t, sim_world), 0);
    // epochs, wonders, 4 ids (1000 researched, 1001 obsolete, 2000 editor, epoch 0 researched)
    let words: Vec<i32> = w.file.iter().copied().collect();
    assert_eq!(&words[..3], &[3, 1, 4]);
    assert_eq!(&words[3..19], &[1000, 1, 0, 0, 1001, 0, 1, 0, 2000, 0, 0, 1, 0, 1, 0, 0]);
    assert_eq!(&words[19..], &[0, 0, 2, 1, 1, 0]);
    let file = w.file.clone();

    let mut b = game(sim_world);
    b.file = file;
    let bt = b.t();
    assert_eq!(tree_load(&mut b, bt, 0, 0x118, sim_world), 0);
    assert!(b.with_tree(|t| t.mIsLoaded));
    let saved = b.saved_copy();
    assert_eq!(saved.researched, vec![0, 1000, 0]);
    assert_eq!(saved.obsolete, vec![1001]);
    assert_eq!(saved.editor_obsoleted, vec![2000]);
    assert_eq!(saved.sols, vec![(0, 1), (1, 1), (2, 0)]);
    assert!(!b.rec(1, sim_world).f.mIsCountingSOL);
    tree_apply_saved_state(&mut b, bt, true, true, sim_world);
    for id in [0, 1000, 1001, 2000] {
        assert_eq!(b.rec(id, sim_world).f.mIsResearched, w.rec(id, sim_world).f.mIsResearched, "{id}");
        assert_eq!(b.rec(id, sim_world).f.mIsObsolete, w.rec(id, sim_world).f.mIsObsolete, "{id}");
        assert_eq!(b.rec(id, sim_world).f.mScenEditorObsoleted, w.rec(id, sim_world).f.mScenEditorObsoleted, "{id}");
    }
    assert!(b.rec(1, sim_world).f.mIsCountingSOL && b.rec(1, sim_world).f.mIsAvailable);
    assert_eq!(b.log.last().unwrap(), "ui 1");
    assert_eq!(b.checksum().verified(), w.checksum().verified());
}

#[test]
fn saving_keeps_selected_ids_but_rereads_flags_after_file_callbacks() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.rec(1000, sim_world).f.mIsResearched = true;
    w.unresearch_after_count = Some(1000);
    assert_eq!(tree_save(&mut w, tree, sim_world), 0);
    let header: Vec<_> = w.file.iter().take(7).copied().collect();
    assert_eq!(header, [3, 1, 1, 1000, 0, 0, 0]);
    assert!(!w.rec(1000, sim_world).f.mIsResearched);
}

#[test]
fn save_filter_keeps_the_original_start_and_reads_remaining_flags_after_verification() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.rec(1000, sim_world).d.mID = 99999;
    w.grant_after_verify = Some(w.find(1001));
    assert_eq!(tree_save(&mut w, tree, sim_world), OK);
    assert_eq!(w.logged("verify"), ["verify 1319"]);
    let header: Vec<_> = w.file.iter().take(10).copied().collect();
    assert_eq!(header, [3, 1, 1, 1001, 1, 0, 0, 0, 2, 2]);
}

#[test]
fn restored_counters_follow_the_epoch_installed_by_the_previous_availability_event() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    let replacement = make(1, [0; 4], true);
    w.replace_after_availability = Some(replacement);
    tree_apply_saved_state(&mut w, tree, false, false, sim_world);
    assert!(!w.rec(1, sim_world).f.mIsCountingSOL);
    assert!(w.node_fields(replacement, sim_world).mIsCountingSOL);
    assert!(w.rec(0, sim_world).f.mIsCountingSOL);
    assert!(w.rec(2, sim_world).f.mIsCountingSOL);
    assert_eq!(w.log.last().unwrap(), "ui 1");
}

#[test]
fn saved_research_skips_unknown_ids_and_preserves_duplicate_order() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.with_tree_mut(|fields| {
        fields.mSaved = Some(Box::new(EeTechTreeSaved {
            obsolete: vec![998, 1000, 999],
            researched: vec![997, 1001, 1001, 996],
            ..Default::default()
        }))
    });
    tree_apply_saved_research(&mut w, tree, sim_world);
    assert!(w.rec(1000, sim_world).f.mIsObsolete);
    assert!(w.rec(1001, sim_world).f.mIsResearched);
    assert_eq!(w.logged("research "), ["research 1001", "research 1001"]);
    assert_eq!(w.logged("trigger "), ["trigger 1006 1000", "trigger 1006 1001"]);
}

#[test]
fn old_saves_read_fourteen_epochs_and_a_failed_read_stops() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    w.file = VecDeque::from(vec![3, 1, 0, 2, 0, 2, 7, 8, 9]);
    // 0.0xe9: 14 epochs asked, the tree's three read
    assert_eq!(tree_load(&mut w, t, 0, 0xe9, sim_world), 0);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 2);
    assert_eq!(w.rec(2, sim_world).f.mCurrentSOL, 9);
    assert_eq!(w.saved_copy().researched, vec![0, 1, 2]);
    // the wonders' read fails: nothing more
    let mut b = game(sim_world);
    b.file = VecDeque::from(vec![3, 1, 0]);
    b.fail_read = Some(2);
    let bt = b.t();
    assert_eq!(tree_load(&mut b, bt, 0, 0x118, sim_world), 1);
    assert!(!b.with_tree(|t| t.mIsLoaded));
}

#[test]
fn failed_range_read_keeps_the_live_seed_and_still_loads_epoch_counters() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    w.replace_on_range_read = true;
    w.file = VecDeque::from([2, 1, 0, 1, 44]);
    w.fail_read = Some(5);
    assert_eq!(tree_load(&mut w, t, 0, 0x118, sim_world), 1);
    assert_eq!(w.with_tree(|t| (t.mCurrentEpoch, t.mStartEpoch, t.mEndEpoch)), (1, 27, 2));
    assert_eq!(w.saved_copy().sols, [(0, 44), (1, 33)]);
    assert_eq!(w.saved_copy().researched, [0, 1]);
    assert_eq!(w.reads, 7);
}

#[test]
fn checksum_matches_the_weighted_sum() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    w.rec(1000, sim_world).f.mIsResearched = true;
    w.rec(2000, sim_world).f.mIsObsolete = true;
    let ids = [1000, 1001, 2000, 0, 1, 2];
    let entries: Vec<_> = ids
        .iter()
        .map(|&id| tree::EeTechChecksumEntry { id, researched: id == 1000, obsolete: id == 2000, pad: [0; 2] })
        .collect();
    assert_eq!(w.checksum().verified(), tree::checksum(&entries));
    // The map key still exists, but the record now names an unknown id.
    w.rec(1001, sim_world).d.mID = 99999;
    let invalid = w.checksum();
    assert_eq!(invalid.missing, 1);
    assert_eq!(invalid.sum, tree::checksum(&entries).wrapping_add(99999 * 16));
}

#[test]
fn epochs_set_advance_and_nodes_wait_for_their_delay() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    w.local = true;
    tree_set_epoch(&mut w, t, 1, sim_world);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    assert!(w.log.contains(&"epoch stat 1".to_string()));
    assert!(w.log.contains(&"show epoch 1".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 7 1 0 1 1 -1");
    // never back
    w.log.clear();
    tree_set_epoch(&mut w, t, 0, sim_world);
    assert_eq!(w.log.last().unwrap(), "walk 7 0 0 0 1 -1");
    tree_advance_epoch(&mut w, t, sim_world);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 2);
    w.log.clear();
    tree_advance_epoch(&mut w, t, sim_world);
    assert_eq!(w.log, vec!["begin", "walk 8 3 2 0 1 -1"]);
    tree_reset_epoch_range(&mut w, t, 1, 2, sim_world);
    assert_eq!(w.with_tree(|t| t.mCurrentEpoch), 1);
    w.rec(2000, sim_world).f.mResearchDelay = 2;
    tree_set_node_available(&mut w, 2000, false, sim_world);
    assert!(w.rec(2000, sim_world).f.mIsAvailable);
    w.rec(2000, sim_world).f.mResearchDelay = 0;
    tree_set_node_available(&mut w, 2000, false, sim_world);
    assert!(!w.rec(2000, sim_world).f.mIsAvailable);
    assert_eq!(w.log.last().unwrap(), "walk 9 2000 0 1 1 2000");
}

#[test]
fn obsolete_event_observes_the_commit_and_can_release_media_before_refresh() {
    let sim_world = &mut crate::World::new();
    let mut host = game(sim_world);
    let node = host.find(1000);
    host.rec(1000, sim_world).d.mUnitClass = 77;
    host.rec(1000, sim_world).f.mIsUnitMediaLoaded = true;
    host.clear_media_on_trigger = Some(node);
    host.log.clear();
    node_set_obsolete(&mut host, node, true, false, sim_world);
    assert!(!host.node_fields(node, sim_world).mIsUnitMediaLoaded);
    assert_eq!(host.log, ["begin", "trigger 1006 1000", "ui 0", "walk 5 1 0 1 1 1000"]);
}

#[test]
fn research_commits_before_events_and_counts_down_the_delay_left_by_the_event() {
    let sim_world = &mut crate::World::new();
    let mut host = game(sim_world);
    let node = host.find(1000);
    host.update_node(node, |fields| fields.mIsAvailable = true, sim_world);
    host.delay_on_trigger = Some((node, 6));
    assert_eq!(node_research(&mut host, node, None, sim_world), tree::RESULT_RESEARCHED);
    assert_eq!(host.node_fields(node, sim_world).mResearchDelay, 5);
    assert_eq!(node_research(&mut host, node, None, sim_world), tree::RESULT_REFUSED);
    assert_eq!(host.node_fields(node, sim_world).mResearchDelay, 4);
    assert_eq!(host.logged("trigger"), ["trigger 1005 1000"]);
}

#[test]
fn epoch_research_resamples_eligibility_after_each_research_callback() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [0; 4]), (0, 1002, [0; 4]), (0, 1003, [0; 4])]);
    let epoch = w.epochs[0];
    for id in [1001, 1003] {
        w.rec(id, sim_world).d.mKind = 7;
    }
    w.rec(1001, sim_world).d.mResearchedWithEpoch = true;
    w.rec(1001, sim_world).f.mIsAvailable = true;
    w.grant_on_research = Some(w.find(1003));
    epoch_research_kind(&mut w, epoch, 7, true, sim_world);
    assert_eq!(w.logged("step "), ["step 1000 0", "step 1001 1", "step 1002 0", "step 1003 1"]);
    assert_eq!(w.logged("research "), ["research 1001", "research 1003"]);
}

#[test]
fn a_research_delay_counts_down_and_kinds_research_with_their_epoch() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let n = w.nodes[0][&1000];
    w.rec(1000, sim_world).f.mResearchDelay = 2;
    w.rec(1000, sim_world).f.mIsAvailable = true;
    assert_eq!(node_research(&mut w, n, None, sim_world), tree::RESULT_REFUSED);
    assert_eq!(w.rec(1000, sim_world).f.mResearchDelay, 1);
    w.rec(1001, sim_world).d.mKind = 7;
    w.rec(1001, sim_world).d.mResearchedWithEpoch = true;
    let e = w.epochs[0];
    w.log.clear();
    epoch_research_kind(&mut w, e, 7, true, sim_world);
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
    assert_eq!(PlayerTechnology(1001).read(&world, None), None);
    assert!(!LatestEffect { id: 1000, unit_type: 50, kind: 6 }.read(&world, None));
}

#[test]
fn the_media_table_files_effects_by_unit_type() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable};
    let mut world = crate::World::new();
    for (slot, unit_type) in [(5, 50), (6, 60)] {
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = unit_type;
        world.unit_classes_mut().insert(crate::ids::ClassId::new(slot), class);
    }
    w.with_tree_mut(|t| t.mStartEpoch = 1);
    w.rec(2000, sim_world).d.mUnitClass = 6;
    w.rec(1000, sim_world).d.mResearchedEvent = 1;
    w.rec(1001, sim_world).d.mResearchedEvent = 2;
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
    w.rec(1001, sim_world).f.mScenEditorObsoleted = true;
    assert!(latest(&mut w, 1000, 50));
    assert!(latest(&mut w, 1000, 51));
    assert!(later_effects(&table, 1000, 50, 0).is_none());
    // Rebuilding appends to existing media lists without clearing unrelated upgrades.
    table.get_mut(&50).unwrap().technology = 999;
    apply_class_effects(&mut table, effects(w.tree));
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
    use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
    let mut world = crate::World::new();
    let id = {
        let id = world.tech_mut().new_tree();
        let tree = world.tech_mut().tree_fields_mut(id);
        tree.mCurrentEpoch = 2;
        tree.mStartEpoch = 1;
        tree.mEndEpoch = 4;
        tree.mEpochsBeforeWonders = 3;
        id
    };
    let mut file = MemoryFile::new(MemoryBuffer::new(1000, true, 1));
    assert_eq!(
        ee_base::fs::FileHandle::lend_memory(&mut file, |h| save_player_tree_in(&mut world, id, SaveCtx::of(h))),
        0
    );
    assert_eq!(file.state().position(), 24);
    let _ = file.state_mut().set_position(0, 0);
    let loaded = world.tech_mut().new_tree();
    assert_eq!(
        ee_base::fs::FileHandle::lend_memory(&mut file, |h| load_player_tree_in(
            &mut world,
            loaded,
            SaveCtx::of(h),
            crate::save_versions::CURRENT
        )),
        0
    );
    let result = world.tech_mut().remove_tree(loaded).unwrap();
    assert!(result.mIsLoaded);
    assert_eq!((result.mCurrentEpoch, result.mStartEpoch, result.mEndEpoch, result.mEpochsBeforeWonders), (2, 1, 4, 3));
    assert_eq!(result.mSaved.unwrap().researched, vec![0, 1, 2]);
}

#[test]
fn two_worlds_keep_staged_players_reloaded_catalogs_tree_walks_and_tech_costs_isolated() {
    use crate::ids::{ClassId, PlayerId};
    use crate::tech::civ::{EeTechCivCategory, EeTechCivLevel, UpgradePlan};
    use crate::tech::civilization::UpgradeBudget;
    use crate::tech::pricing::PreparedCost;
    use crate::tech::tech_ids::DatabaseEntry;
    use crate::units::player_objects::HumanPlayerHandle;
    use crate::units::player_save::SaveCtx;
    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use crate::world::unit_class_fields::ButtonHandle;
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
    use std::sync::Mutex;

    struct TestOwner(Mutex<WorldAccess>);
    impl TestOwner {
        fn new() -> Self {
            Self(Mutex::new(WorldAccess::new(crate::World::new())))
        }
    }
    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.lock().unwrap().read(caller, f);
        }
        fn write(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.0.lock().unwrap().write(caller, f);
        }
    }

    fn install_catalog(world: &mut crate::World, base_food: i32, civ_base_cost: i32, title: i32) {
        world.unload_technology_database();
        let store = world.tech_mut();
        let global = store.global_tree();
        store.begin_database();
        for epoch_id in [0, 1] {
            let epoch = store.prepare_epoch(global, epoch_id as usize);
            store.load_database_epoch(
                epoch,
                DatabaseEntry {
                    record: EeTechTreeRecord {
                        mID: epoch_id,
                        mEpoch: epoch_id,
                        mObsoleteEpoch: 14,
                        mRequiredSOL: 1,
                        mTitleID: title + epoch_id,
                        mCost2: 500 + base_food,
                        ..Default::default()
                    },
                    classes: Vec::new(),
                    button: ButtonHandle::NONE,
                },
            );
            if epoch_id == 0 {
                let node = store.prepare_node(epoch);
                store.load_database_node(
                    node,
                    DatabaseEntry {
                        record: EeTechTreeRecord {
                            mID: 1074,
                            mObsoleteEpoch: 14,
                            mCost2: base_food,
                            mFactor1: 0.5,
                            mUnitClass: 1,
                            mMakesUnit: 1,
                            mCountsTowardEpoch: 1,
                            mAvailableWithEpoch: 1,
                            mKind: 2,
                            mPrerequisite1: 0,
                            mPrerequisite2: -1,
                            mPrerequisite3: -1,
                            mPrerequisite4: -1,
                            ..Default::default()
                        },
                        classes: vec![1, 2],
                        button: ButtonHandle::NONE,
                    },
                );
                store.index_database_node(epoch, 0, node);
            }
        }
        store.finish_database(global, 2);
        let civ = store.civ_mut();
        civ.categories = vec![EeTechCivCategory { mNameID: title, mCost: 10, mUnitSet: 0, ..Default::default() }];
        civ.levels = vec![vec![EeTechCivLevel { mValue: 0.25, mBonus: civ_base_cost as f32 / 100.0 }]];
    }

    fn setup_players(
        world: &mut crate::World,
        live_scale: f32,
        staged_scale: f32,
    ) -> (crate::ids::PlayerHandle, TechTreeId, crate::ids::PlayerHandle, TechTreeId) {
        let mut building = UnitClass::new();
        building.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding as u32;
        building.fields.mDomains = 1;
        building.fields.mCanSetRallyPoint = true;
        world.unit_classes_mut().insert(ClassId::new(1), building);

        let make_player = |world: &mut crate::World, scale: f32, points: u32| {
            let mut up = UnitClassUpgrade::new(Some(ClassId::new(1)));
            up.fields.mCostScale = scale;
            let up_handle = world.register_upgrade(up);
            let tree = world.tech_mut().create_player_tree();
            assert!(world.tech_mut().begin_copy(tree).is_none());
            let mut pl = Box::new(Player::new());
            pl.rts.mPlayerID = 1;
            pl.fields.mJITManufacturing = false;
            pl.civilization.mAvailablePoints = points;
            pl.objects.upgrades = vec![0, up_handle.raw_u64()];
            pl.objects.mTechnologies = Some(tree);
            (pl, tree)
        };

        let slot = PlayerId::new(1).unwrap();
        let (mut live_box, live_tree) = make_player(world, live_scale, 40);
        let live_handle = world.name_player(&mut live_box);
        world.set_player(slot, live_box);
        world.tech_mut().tree_fields_mut(live_tree).mPlayerIndex = 1;

        let (staged_box, staged_tree) = make_player(world, staged_scale, 40);
        let staged_handle = world.register_unplaced_player(staged_box);
        let tf = world.tech_mut().tree_fields_mut(staged_tree);
        tf.mPlayerIndex = 1;
        tf.mPlayer = HumanPlayerHandle::from_raw(staged_handle.raw());

        let key = |handle| crate::ids::PlayerHandle::from_u64(handle).unwrap();
        (key(live_handle.raw_u64()), live_tree, key(staged_handle.raw_u64()), staged_tree)
    }

    let first = TestOwner::new();
    let second = TestOwner::new();
    let first_owner: &dyn GameWorld = &first;
    let second_owner: &dyn GameWorld = &second;

    // Load an initial catalog into `first`, then reload a different catalog with the same IDs.
    first_owner.update(|w| install_catalog(w, 60, 15, 41000));
    first_owner.update(|w| install_catalog(w, 100, 35, 42000));
    second_owner.update(|w| install_catalog(w, 240, 25, 43000));

    let (first_live, first_live_tree, first_staged, first_staged_tree) =
        first_owner.update(|w| setup_players(w, 1.5, 2.0));
    let (second_live, second_live_tree, second_staged, second_staged_tree) =
        second_owner.update(|w| setup_players(w, 0.5, 3.0));
    // Identical arena indices in independent worlds must stay strictly isolated.
    assert_eq!(first_live_tree, second_live_tree);
    assert_eq!(first_staged_tree, second_staged_tree);

    // Interleave tree walks across the two independent worlds without touching any global world.
    let first_tree = first_owner.inspect(|w| BoundTree::resolve(w, first_live_tree).unwrap());
    let second_tree = second_owner.inspect(|w| BoundTree::resolve(w, second_live_tree).unwrap());
    first_owner.update(|sim_world| first_tree.walk_in(first_owner).set_epoch(0, sim_world));
    second_owner.update(|sim_world| second_tree.walk_in(second_owner).set_epoch(0, sim_world));
    first_owner.update(|sim_world| first_tree.walk_in(first_owner).research(1074, None, sim_world));

    first_owner.inspect(|w| {
        let live_node = w.tech().tree_get(first_live_tree, 1074).unwrap();
        let staged_node = w.tech().tree_get(first_staged_tree, 1074).unwrap();
        assert!(w.tech().fields(live_node).mIsResearched);
        assert!(!w.tech().fields(staged_node).mIsResearched);
        assert_eq!(w.tech().epoch_title_id(0), 42000);
        // Live player scales reloaded food cost 100 by 1.5 (= 150) for class 1, and class-2 table 50 by 1.5 (= 75).
        assert_eq!(PreparedCost::in_world(w, live_node, 1).resource(w, 2, 1.0), 150);
        assert_eq!(PreparedCost::in_world(w, live_node, 2).resource(w, 2, 1.0), 75);
        // Staged player in the same slot index uses its own upgrade scale (2.0 -> 200), not the live player's.
        assert_eq!(PreparedCost::in_world(w, staged_node, 1).resource(w, 2, 1.0), 200);
        assert_eq!(UpgradeBudget::snapshot_in(w, first_live).unwrap().quote(1, true), (true, 35));
        assert_eq!(UpgradeBudget::snapshot_in(w, first_staged).unwrap().quote(1, true), (true, 35));
        assert!(UpgradePlan::in_world(w, 1).targets.is_some());
    });

    second_owner.inspect(|w| {
        let live_node = w.tech().tree_get(second_live_tree, 1074).unwrap();
        let staged_node = w.tech().tree_get(second_staged_tree, 1074).unwrap();
        // Researching 1074 in `first` must not affect `second`, even though tree/node IDs match.
        assert!(!w.tech().fields(live_node).mIsResearched);
        assert!(!w.tech().fields(staged_node).mIsResearched);
        assert_eq!(w.tech().epoch_title_id(0), 43000);
        // `second` uses its own catalog (240) and its own live (0.5 -> 120) vs staged (3.0 -> 720) scales.
        assert_eq!(PreparedCost::in_world(w, live_node, 1).resource(w, 2, 1.0), 120);
        assert_eq!(PreparedCost::in_world(w, staged_node, 1).resource(w, 2, 1.0), 720);
        assert_eq!(UpgradeBudget::snapshot_in(w, second_live).unwrap().quote(1, true), (true, 25));
        assert_eq!(UpgradeBudget::snapshot_in(w, second_staged).unwrap().quote(1, true), (true, 25));
    });

    // Transfer directly through each session borrow. A nested acquisition
    // here would reenter the owning test session.
    let mut file = MemoryFile::new(MemoryBuffer::new(1000, true, 1));
    assert_eq!(
        first_owner.update(|world| ee_base::fs::FileHandle::lend_memory(&mut file, |h| save_player_tree_in(
            world,
            first_live_tree,
            SaveCtx::of(h)
        ))),
        0
    );
    let _ = file.state_mut().set_position(0, 0);
    assert_eq!(
        second_owner.update(|world| ee_base::fs::FileHandle::lend_memory(&mut file, |h| load_player_tree_in(
            world,
            second_staged_tree,
            SaveCtx::of(h),
            crate::save_versions::CURRENT
        ))),
        0
    );
    let staged = second_owner.inspect(|w| BoundTree::resolve(w, second_staged_tree).unwrap());
    second_owner.update(|sim_world| staged.walk_in(second_owner).apply_saved_state(false, true, sim_world));
    second_owner.inspect(|w| {
        let live_node = w.tech().tree_get(second_live_tree, 1074).unwrap();
        let staged_node = w.tech().tree_get(second_staged_tree, 1074).unwrap();
        assert!(!w.tech().fields(live_node).mIsResearched);
        assert!(w.tech().fields(staged_node).mIsResearched);
    });
}

#[test]
fn bound_walks_scenario_tech_mutations_tech_ids_and_civ_tables_stay_isolated_across_worlds() {
    use crate::ids::{ClassId, PlayerId};
    use crate::tech::civ::{EeTechCivCategory, EeTechCivEntry, EeTechCivLevel, UpgradePlan};
    use crate::tech::tech_ids::DatabaseEntry;
    use crate::units::tech_cases::{technology_available, Completion};
    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use crate::world::unit_class_fields::ButtonHandle;
    use crate::world::{Player, PlayerView, Unit, UnitClass};
    use std::sync::Mutex;

    struct TestOwner(Mutex<WorldAccess>);
    impl TestOwner {
        fn new() -> Self {
            Self(Mutex::new(WorldAccess::new(crate::World::new())))
        }
    }
    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.lock().unwrap().read(caller, f);
        }
        fn write(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.0.lock().unwrap().write(caller, f);
        }
    }

    fn build_world(
        world: &mut crate::World,
        published_epoch_count: i32,
        late_epoch: i32,
        title_base: i32,
        civ_cost: i32,
        civ_value: f32,
    ) -> (u64, u64, TechTreeId, TechNodeId, TechNodeId) {
        let epoch_slots = 4usize;
        let store = world.tech_mut();
        let global = store.global_tree();
        store.begin_database();
        for epoch_id in 0..epoch_slots {
            let epoch = store.prepare_epoch(global, epoch_id);
            store.load_database_epoch(
                epoch,
                DatabaseEntry {
                    record: EeTechTreeRecord {
                        mID: epoch_id as i32,
                        mEpoch: epoch_id as i32,
                        mObsoleteEpoch: published_epoch_count - 1,
                        mRequiredSOL: 1,
                        mTitleID: title_base + epoch_id as i32,
                        ..Default::default()
                    },
                    classes: Vec::new(),
                    button: ButtonHandle::NONE,
                },
            );
            if epoch_id == 0 {
                for (id, prereq1, with_epoch) in [(1074, 0, 1), (2080, 9999, 0)] {
                    let node = store.prepare_node(epoch);
                    store.load_database_node(
                        node,
                        DatabaseEntry {
                            record: EeTechTreeRecord {
                                mID: id,
                                mObsoleteEpoch: published_epoch_count - 1,
                                mUnitClass: 1,
                                mAvailableWithEpoch: with_epoch,
                                mKind: 2,
                                mPrerequisite1: prereq1,
                                ..Default::default()
                            },
                            classes: vec![1],
                            button: ButtonHandle::NONE,
                        },
                    );
                    store.index_database_node(epoch, 0, node);
                }
            } else if epoch_id == epoch_slots - 1 {
                let late = store.prepare_node(epoch);
                store.load_database_node(
                    late,
                    DatabaseEntry {
                        record: EeTechTreeRecord {
                            mID: 9090,
                            mObsoleteEpoch: published_epoch_count - 1,
                            mUnitClass: 1,
                            mAvailableWithEpoch: 1,
                            mKind: 2,
                            mPrerequisite1: -1,
                            mPrerequisite2: -1,
                            mPrerequisite3: -1,
                            mPrerequisite4: -1,
                            ..Default::default()
                        },
                        classes: vec![1],
                        button: ButtonHandle::NONE,
                    },
                );
                store.index_database_node(epoch, epoch_id as i32, late);
            }
        }
        store.register_node_epoch(9090, late_epoch);
        store.finish_database(global, epoch_slots as i32);
        {
            let civ = store.civ_mut();
            civ.categories =
                vec![EeTechCivCategory { mNameID: title_base, mCost: civ_cost, mUnitSet: 0, ..Default::default() }];
            civ.levels = vec![vec![EeTechCivLevel { mValue: civ_value, mBonus: 0.1 }]];
            civ.civilizations = vec![EeTechCivEntry { mNameID: title_base + 99, ..Default::default() }];
        }

        let mut cls = UnitClass::new();
        cls.fields.mTechnology = 2080;
        world.unit_classes_mut().insert(ClassId::new(1), cls);

        let tree = world.tech_mut().create_player_tree();
        assert!(world.tech_mut().begin_copy(tree).is_none());
        world.tech_mut().epochs.count = published_epoch_count;
        let slot = PlayerId::new(1).unwrap();
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = 1;
        pl.objects.mTechnologies = Some(tree);
        let player_handle = world.name_player(&mut pl);
        world.set_player(slot, pl);
        world.tech_mut().tree_fields_mut(tree).mPlayerIndex = 1;

        let mut unit = Unit::new(true);
        unit.rts.mUnitID = 77;
        unit.rts.mPlayer = Some(slot);
        unit.unit.mUnitClass = Some(ClassId::new(1));
        unit.complex.mCurrentResearch = 1074;
        let (_, unit_handle) = world.units_mut().insert(Box::new(unit), true);

        let n1074 = world.tech().tree_get(tree, 1074).unwrap();
        let n2080 = world.tech().tree_get(tree, 2080).unwrap();
        (player_handle.raw_u64(), unit_handle, tree, n1074, n2080)
    }

    let first = TestOwner::new();
    let second = TestOwner::new();
    let first_owner: &dyn GameWorld = &first;
    let second_owner: &dyn GameWorld = &second;

    let (p1, u1, t1, n1_1074, n1_2080) = first_owner.update(|w| build_world(w, 4, 3, 51000, 15, 0.25));
    let (p2, u2, t2, n2_1074, n2_2080) = second_owner.update(|w| build_world(w, 6, 5, 61000, 45, 0.75));
    // Identical arena IDs across independent worlds.
    assert_eq!(t1, t2);
    assert_eq!(n1_1074, n2_1074);
    assert_eq!(n1_2080, n2_2080);

    // 1. Verify per-world tech_ids & civ catalog isolation and ai::units_tech::player_node_in.
    first_owner.inspect(|w| {
        let s = w.tech();
        assert_eq!(s.epoch_count(), 4);
        assert!(s.is_epoch_id(3) && !s.is_epoch_id(4));
        assert_eq!(s.epoch_of(9090), 3);
        assert_eq!(s.epoch_title_id(0), 51000);
        let info = s.civ_tables().upgrade_info(0, 1).unwrap();
        assert_eq!((info.name_id, info.step, info.level.mValue), (51000, 15, 0.25));
        assert_eq!(s.civ_tables().premade_civilizations()[0].mNameID, 51099);
        assert!(UpgradePlan::in_world(w, 1).targets.is_some());
        let pv = PlayerView::from_world(w, PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(pv.tech_tree_in(w).unwrap().node(1074).map(|n| n.node_id()), Some(n1_1074));
    });
    second_owner.inspect(|w| {
        let s = w.tech();
        assert_eq!(s.epoch_count(), 6);
        assert!(s.is_epoch_id(5) && !s.is_epoch_id(6));
        assert_eq!(s.epoch_of(9090), 5);
        assert_eq!(s.epoch_title_id(0), 61000);
        let info = s.civ_tables().upgrade_info(0, 1).unwrap();
        assert_eq!((info.name_id, info.step, info.level.mValue), (61000, 45, 0.75));
        assert_eq!(s.civ_tables().premade_civilizations()[0].mNameID, 61099);
        assert!(UpgradePlan::in_world(w, 1).targets.is_some());
        let pv = PlayerView::from_world(w, PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(pv.tech_tree_in(w).unwrap().node(1074).map(|n| n.node_id()), Some(n2_1074));
    });

    // 2. Exercise BoundTree::walk_in across scenario event / technology effect paths on `first` only.
    let bound_first = first_owner.inspect(|w| BoundTree::resolve(w, t1).unwrap());
    let bound_second = second_owner.inspect(|w| BoundTree::resolve(w, t2).unwrap());
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).set_epoch(0, sim_world));
    second_owner.update(|sim_world| bound_second.walk_in(second_owner).set_epoch(0, sim_world));

    // Scenario technology-effect sequence on `first` (epoch range, editor-obsoleted, obsolete, prerequisite, research).
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).reset_epoch_range(0, 3, sim_world));
    first_owner
        .update(|sim_world| bound_first.walk_in(first_owner).set_editor_obsoleted(n1_1074, true, false, sim_world));
    assert!(first_owner.inspect(|w| w.tech().fields(n1_1074).mScenEditorObsoleted));
    assert!(!second_owner.inspect(|w| w.tech().fields(n2_1074).mScenEditorObsoleted));

    first_owner.update(|w| {
        let count = w.tech().epoch_count();
        let f = w.tech_mut().fields_mut(n1_1074);
        f.mEpoch = 0;
        f.mObsoleteEpoch = count;
    });
    first_owner
        .update(|sim_world| bound_first.walk_in(first_owner).set_editor_obsoleted(n1_1074, false, false, sim_world));
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).set_obsolete(n1_1074, false, sim_world));
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).make_available(n1_1074, sim_world));
    assert_eq!(
        first_owner.update(|sim_world| bound_first.walk_in(first_owner).research_node_now(n1_1074, sim_world)),
        tree::RESULT_RESEARCHED
    );

    // Satisfy scenario prerequisite 9999 for 2080 in `first` only; `second` keeps 2080 unavailable.
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).require(2080, 9999, sim_world));
    assert!(first_owner.inspect(|w| technology_available(w, PlayerHandle::from_u64(p1), 2080)));
    assert!(!second_owner.inspect(|w| technology_available(w, PlayerHandle::from_u64(p2), 2080)));
    assert!(second_owner.inspect(|w| technology_available(w, PlayerHandle::from_u64(p2), 1074)));

    // The selected upgrade belongs to this world's event table. Class 1
    // requires 2080, which only the first world has unlocked.
    for (owner, unit, id, available) in [(first_owner, u1, n1_1074, true), (second_owner, u2, n2_1074, false)] {
        use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable};
        use crate::units::tech_cases::{garrison_upgrade, node_info};
        owner.update(|w| {
            let store = w.tech_mut();
            let fields = &mut store.node_data_mut(id).unwrap().fields;
            fields.mResearchedEvent = 1;
            fields.mBuildTime = 37;
            store.events = EvTable::from_records(
                vec![EeScenarioEvent::default(), EeScenarioEvent { mID: 1, mNumEffects: 1, effects: vec![0] }],
                vec![EeScenarioEvEffect { mNewUnitClass: 1, ..Default::default() }],
            );
            assert_eq!(node_info(w, id), (1074, 2, 37));
            assert_eq!(garrison_upgrade(w, UnitHandle::from_u64(unit).unwrap(), 1074), Some((1, available)));
            assert_eq!(garrison_upgrade(w, UnitHandle::from_u64(unit).unwrap(), 9999), None);
            w.tech_mut().node_data_mut(id).unwrap().fields.mResearchedEvent = 0;
            w.tech_mut().events = Default::default();
        });
    }

    // Obsoleting 1074 and 2080 in `second` refuses research there while `first` researches 2080.
    second_owner.update(|sim_world| bound_second.walk_in(second_owner).make_obsolete(1074, sim_world));
    second_owner.update(|sim_world| bound_second.walk_in(second_owner).make_obsolete(2080, sim_world));
    second_owner.update(|sim_world| {
        let w = &*sim_world;
        Completion::Explicit(2080).plan(w, UnitHandle::from_u64(u2).unwrap()).unwrap().finish(second_owner, sim_world)
    });
    assert!(!second_owner.inspect(|w| w.tech().fields(n2_2080).mIsResearched));
    assert_eq!(
        first_owner
            .update(|sim_world| {
                let w = &*sim_world;
                Completion::Building(UnitHandle::from_u64(u1).unwrap())
                    .plan(w, UnitHandle::from_u64(u1).unwrap())
                    .unwrap()
                    .finish(first_owner, sim_world)
            })
            .player,
        PlayerHandle::from_u64(p1)
    );

    first_owner.inspect(|w| {
        assert_eq!(w.tech().fields(n1_1074).mObsoleteEpoch, 4);
        assert!(w.tech().fields(n1_1074).mIsResearched);
        assert!(!w.tech().fields(n1_1074).mIsObsolete);
        assert!(w.tech().fields(n1_2080).mIsResearched);
    });
    second_owner.inspect(|w| {
        assert_eq!(w.tech().fields(n2_1074).mObsoleteEpoch, 5);
        assert!(!w.tech().fields(n2_1074).mIsResearched);
        assert!(w.tech().fields(n2_1074).mIsObsolete);
        assert!(!w.tech().fields(n2_2080).mIsResearched);
    });
    fn research_events(owner: &dyn GameWorld) -> Vec<i32> {
        owner
            .update(|world| world.take_outputs())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|event| match event {
                crate::world::outputs::Output::Researched(id) => Some(id),
                _ => None,
            })
            .collect()
    }
    assert_eq!(research_events(first_owner), vec![0, 1074, 2080]);
    assert_eq!(research_events(second_owner), vec![0]);
}

#[test]
fn a_walk_updates_its_epoch_title_before_publishing_media_in_order() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use crate::world::outputs::Output;
    let cell = TestOwner::default();
    let owner: &dyn GameWorld = &cell;
    let tree = owner.update(|world| world.tech_mut().new_tree());
    let mut walk = owner.inspect(|w| BoundTree::resolve(w, tree).unwrap()).walk_in(owner);
    owner.update(|sim_world| UpgradeRequest::slot(7, 14, Request::Load(0x7f)).submit(owner, sim_world));
    owner.update(|sim_world| walk.refresh(TechRefresh::Title(2), sim_world));
    owner.update(|sim_world| UpgradeRequest::slot(7, 14, Request::UnloadButtons).submit(owner, sim_world));
    owner.update(|world| {
        assert_eq!(world.tech().tree_fields(tree).mEpochNameID, world.tech().epoch_title_id(2));
        world.tech_mut().remove_tree(tree).unwrap();
        assert_eq!(
            world.take_outputs().unwrap(),
            vec![
                Output::UpgradeMedia(UpgradeRequest::slot(7, 14, Request::Load(0x7f))),
                Output::ShowEpochName,
                Output::UpgradeMedia(UpgradeRequest::slot(7, 14, Request::UnloadButtons)),
            ]
        );
    });
}

#[test]
fn obsolete_media_rechecks_the_live_tree_after_the_event_and_before_clearing_the_flag() {
    use crate::world::game_hooks::{Access, GameWorld, LocalHost, WorldStore};
    use crate::world::outputs::Output;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        node: TechNodeId,
        unloads: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                {
                    let world = &mut *sim_world;
                    {
                        let fields = world.tech_mut().fields_mut(self.node);
                        assert!(fields.mIsUnitMediaLoaded);
                        if output == Output::ShowEpochName {
                            fields.mIsUnitMediaLoaded = false;
                        } else {
                            assert_eq!(output, Output::UpgradeMedia(UpgradeRequest::slot(0, 1, Request::Unload)));
                            self.unloads.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                };
            }
        }
    }
    let session = WorldStore::default();
    let (tree, node) = session.update(|world| {
        let mut class = crate::world::UnitClass::new();
        class.fields.mFamily = 3;
        world.unit_classes_mut().insert(crate::ids::ClassId::new(1), class);
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let node = store.prepare_node(epoch);
        store.node_data_mut(node).unwrap().fields.mUnitClass = 1;
        store.fields_mut(node).mObsoleteEpoch = 4;
        store.fields_mut(node).mIsUnitMediaLoaded = true;
        store.fields_mut(node).mScenEditorObsoleted = false;
        (tree, node)
    });
    let bound = session.inspect(|world| BoundTree::resolve(world, tree).unwrap());
    let owner = Probe { store: session, node, unloads: Default::default() };
    let mut walk = bound.walk_in(&owner);
    let _event = (&owner as &dyn GameWorld).update(|world| TreeMutation::new(world, tree).event(0, 1000, None));
    assert!((&owner as &dyn GameWorld)
        .update(|sim_world| walk.progress(EpochProgress::Reset { start: 5, end: 6 }, sim_world)));
    assert!(!(&owner as &dyn GameWorld).update(|sim_world| walk.finish_obsolete(node, true, sim_world)));
    assert!((&owner as &dyn GameWorld)
        .update(|sim_world| walk.progress(EpochProgress::Reset { start: 1, end: 6 }, sim_world)));
    assert!(!(&owner as &dyn GameWorld).update(|sim_world| walk.finish_obsolete(node, false, sim_world)));
    owner.store.update(|world| world.show_epoch_name(tree, 1));
    assert!(!(&owner as &dyn GameWorld).update(|sim_world| walk.finish_obsolete(node, true, sim_world)));
    assert_eq!(owner.unloads.load(Ordering::SeqCst), 0);
    owner.store.update(|world| world.tech_mut().fields_mut(node).mIsUnitMediaLoaded = true);
    assert!((&owner as &dyn GameWorld).update(|sim_world| walk.finish_obsolete(node, true, sim_world)));
    assert_eq!(owner.unloads.load(Ordering::SeqCst), 1);
    assert!(!owner.store.inspect(|world| world.tech().fields(node).mIsUnitMediaLoaded));
    assert!(!(&owner as &dyn GameWorld).update(|sim_world| walk.finish_obsolete(node, true, sim_world)));
}

#[test]
fn research_delay_follows_the_reentrant_recipient_and_a_quiet_refresh_shares_the_edit() {
    use crate::world::{
        game_hooks::{Access, GameWorld, LocalHost, WorldStore},
        outputs::Output,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        node: TechNodeId,
        edits: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            self.edits.fetch_add(1, Ordering::SeqCst);
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            assert_eq!(batch, [Output::Researched(1000)]);
            {
                let w = &mut *sim_world;
                {
                    let f = w.tech_mut().fields_mut(self.node);
                    assert_eq!(f.mResearchDelay, 2);
                    f.mResearchDelay = 8;
                }
            };
        }
    }
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.prepare_epoch(tree, 0);
    let node = store.prepare_node(epoch);
    store.fields_mut(node).mResearchDelay = 2;
    let bound = BoundTree::resolve(&world, tree).unwrap();
    let owner = Probe { store: WorldStore::new(world), node, edits: Default::default() };
    (&owner as &dyn GameWorld).update(|sim_world| bound.walk_in(&owner).finish_research(1000, Some(node), sim_world));
    assert_eq!(owner.edits.load(Ordering::SeqCst), 2);
    assert_eq!(owner.store.inspect(|w| w.tech().fields(node).mResearchDelay), 7);
}

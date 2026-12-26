use super::*;
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::unit_ids::Domains;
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
        id: TechnologyId::new(id),
        prerequisites: prerequisites.map(TechnologyId::new),
        ..Default::default()
    };
    f.prerequisite_flags = tree::initial_prerequisite_flags(&d.prerequisites);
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
            tf.end_epoch = 2;
            tf.epochs_before_wonders = 1;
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
                s.fields_mut(p).epoch = e;
                s.fields_mut(p).required_sol = 1;
                s.node_data_mut(p).unwrap().fields.researched_event = 100 + e;
            });
            w.epochs.push(p);
        }
        for &(epoch, id, prerequisites) in nodes {
            let p = make(id, prerequisites, false);
            let e = w.epochs[epoch as usize];
            store::with_mut(|s| {
                s.fields_mut(p).epoch = epoch;
                let d = &mut s.node_data_mut(p).unwrap().fields;
                d.researched_event = id + 5;
                d.obsolete_event = id + 6;
                s.lists_mut(e).unwrap().nodes.insert(TechnologyId::new(id), p);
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
                store::with_mut(|s| s.register_node_epoch(TechnologyId::new(id), epoch as i32));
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
        self.with_tree(|t| t.saved.as_deref().cloned().unwrap_or_default())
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
            self.with_tree_mut(|tree| tree.start_epoch = 2);
            self.update_node(node, |f| f.is_researched = true, sim_world);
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
    fn research_node(
        &mut self,
        n: TechNodeId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult {
        let id = self.node_id(n, sim_world);
        self.log.push(format!("research {}", id.raw()));
        if self.epoch_index(n).is_some() {
            epoch_research(self, self.t(), n, id, unit, sim_world)
        } else {
            node_research(self, n, unit, sim_world)
        }
    }
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: TechnologyId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult {
        epoch_research(self, self.t(), e, id, unit, sim_world)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: TechnologyId, sim_world: &mut crate::World) {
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
    fn walk_step(&mut self, id: TechnologyId, action: i32) {
        self.log.push(format!("step {} {action}", id.raw()))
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
        let node_id = node.map_or(-1, |n| self.node_id(n, sim_world).raw());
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
            self.with_tree_mut(|t| t.current_epoch = 0);
            self.update_node(next, |f| f.obsolete_epoch = 0, sim_world);
        }
        if let Some(next) = self.grant_on_research.take() {
            self.write_store(|s| s.node_data_mut(next).unwrap().fields.researched_with_epoch = true, sim_world);
        }
        if let Some((node, delay)) = self.delay_on_trigger.take() {
            self.update_node(
                node,
                |fields| {
                    assert!(fields.is_researched);
                    fields.research_delay = delay;
                },
                sim_world,
            );
        }
        self.log.push(format!("trigger {event} {}", id.raw()));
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
    fn finish_research(&mut self, id: TechnologyId, node: Option<TechNodeId>, sim_world: &mut crate::World) {
        self.refresh(if node.is_some() { TechRefresh::Group } else { TechRefresh::CurrentEpoch }, sim_world);
        self.log.push(format!("researched {}", id.raw()));
        if let Some(node) = node {
            self.update_node(node, |f| f.research_delay = tree::research_delay_after(f.research_delay), sim_world);
        }
    }
    fn finish_obsolete(&mut self, sim_world: &mut crate::World) {
        self.refresh(TechRefresh::Group, sim_world);
    }
}
impl TechFile for World {
    fn read_long(&mut self, value: &mut i32, sim_world: &crate::World) -> i32 {
        self.reads += 1;
        if self.replace_on_range_read {
            match self.reads {
                4 => self.with_tree_mut(|t| t.start_epoch = 27),
                6 => self.rec(1, sim_world).f.current_sol = 33,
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
            self.rec(id, sim_world).f.is_researched = false;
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
    w.rec(1000, sim_world).d.available_with_epoch = true;
    w.rec(1001, sim_world).d.counts_toward_epoch = true;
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
    assert!(e0.f.is_available && e0.f.is_researched && e0.f.current_sol == 1);
    assert!(w.rec(1000, sim_world).f.is_available);
    assert_eq!(w.rec(1000, sim_world).f.prerequisite_flags, tree::PREREQUISITE_ALL);
    // 1001 has the epoch, waits for 1000
    assert!(!w.rec(1001, sim_world).f.is_available);
    assert_eq!(w.rec(1001, sim_world).f.prerequisite_flags, 0x1d);
    assert_eq!(w.with_tree(|t| t.current_epoch), 0);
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
    w.rec(1, sim_world).f.is_counting_sol = true;
    w.log.clear();
    tree_research(&mut w, t, TechnologyId::new(1000), None, sim_world);
    assert!(w.rec(1000, sim_world).f.is_researched);
    assert_eq!(w.log, vec!["research 1000", "trigger 1005 1000", "ui 0", "researched 1000"]);
    // not available yet: refused, nothing counted
    w.log.clear();
    tree_research(&mut w, t, TechnologyId::new(1001), None, sim_world);
    assert_eq!(w.log, vec!["research 1001"]);
    tree_set_prerequisite(&mut w, TechnologyId::new(1001), TechnologyId::new(1000), sim_world);
    assert!(w.rec(1001, sim_world).f.is_available);
    assert!(w.log.contains(&format!("trigger {} 1001", EVENT_HOOK_TECH_RESEARCHED)));
    assert!(w.log.contains(&"research count".to_string()));
    w.log.clear();
    tree_research(&mut w, t, TechnologyId::new(1001), None, sim_world);
    assert_eq!(w.rec(1, sim_world).f.current_sol, 1);
    assert!(w.rec(1, sim_world).f.is_available);
    assert!(w.log.contains(&format!("trigger {} 1", EVENT_HOOK_EPOCH_AVAILABLE)));
    // the epoch's research: the statistics series, the tree's epoch
    w.log.clear();
    tree_research(&mut w, t, TechnologyId::new(1), None, sim_world);
    assert_eq!(w.with_tree(|t| t.current_epoch), 1);
    assert!(w.log.contains(&"epoch count".to_string()));
    assert_eq!(w.rec(2000, sim_world).f.prerequisite_flags, 0x1f);
    // a refused id outside every epoch: nothing at all
    w.log.clear();
    tree_research(&mut w, t, TechnologyId::new(9999), None, sim_world);
    assert!(w.log.is_empty());
}

#[test]
fn availability_and_obsolescence_by_kind() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    let n = w.epochs[0];
    w.rec(0, sim_world).f.is_available = true;
    assert!(store::with(|s, _| available_in(s, t, n, s.epochs.count)));
    w.rec(0, sim_world).f.obsolete_epoch = -5;
    // an epoch's obsolescence is its flag alone
    assert!(!store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    let n = w.nodes[0][&1000];
    w.rec(1000, sim_world).f.obsolete_epoch = -1;
    assert!(store::with(|s, _| obsolete_in(s, t, n, s.epochs.count)));
    w.rec(1000, sim_world).f.is_available = true;
    assert!(!store::with(|s, _| available_in(s, t, n, s.epochs.count)));
}

#[test]
fn epoch_walk_batches_skips_but_resamples_members_after_an_obsolete_event() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [0; 4]), (0, 1002, [0; 4]), (0, 1003, [0; 4])]);
    let tree = w.t();
    let epoch = w.epochs[0];
    w.with_tree_mut(|t| t.current_epoch = 1);
    w.store_reads.set(0);
    epoch_obsolete_outdated(&mut w, tree, epoch, sim_world);
    // One read for the four members and one for the fixture's final walk record.
    assert_eq!(w.store_reads.get(), 2);
    assert_eq!(w.logged("step"), ["step 1000 0", "step 1001 0", "step 1002 0", "step 1003 0"]);
    w.log.clear();
    w.rec(1001, sim_world).f.obsolete_epoch = 0;
    w.obsolete_on_trigger = Some(w.find(1003));
    epoch_obsolete_outdated(&mut w, tree, epoch, sim_world);
    assert_eq!(w.logged("step"), ["step 1000 0", "step 1001 1", "step 1002 0", "step 1003 1"]);
    assert_eq!(w.logged("trigger"), ["trigger 1007 1001", "trigger 1009 1003"]);
    assert_eq!(w.log.last().unwrap(), "walk 3 1 0 0 1 0");
    assert_eq!(w.with_tree(|t| t.current_epoch), 0);
    assert!(w.rec(1003, sim_world).f.is_obsolete);
}

#[test]
fn an_obsolete_node_fires_its_event_once() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    tree_make_obsolete(&mut w, t, TechnologyId::new(1001), sim_world);
    assert!(w.rec(1001, sim_world).f.is_obsolete);
    assert!(w.log.contains(&"walk 5 1 0 1 1 1001".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 4 1001 0 1 1 0");
    // again: already obsolete, nothing fires
    w.log.clear();
    let n = w.nodes[0][&1001];
    node_set_obsolete(&mut w, n, true, sim_world);
    assert_eq!(w.log, vec!["begin", "walk 5 1 0 0 1 1001"]);
    // the epoch itself while ahead: its obsolete event; once reached: nothing
    w.log.clear();
    tree_make_obsolete(&mut w, t, TechnologyId::new(2), sim_world);
    assert!(w.rec(2, sim_world).f.is_obsolete);
    assert_eq!(w.log[1], "trigger 0 2");
    w.with_tree_mut(|t| t.current_epoch = 1);
    w.log.clear();
    tree_make_obsolete(&mut w, t, TechnologyId::new(1), sim_world);
    assert_eq!(w.log, vec!["begin", "walk 4 1 0 3 1 1"]);
    // outdated nodes of the epochs up to the current one
    w.rec(2000, sim_world).f.obsolete_epoch = 0;
    tree_obsolete_outdated(&mut w, t, sim_world);
    assert!(w.rec(2000, sim_world).f.is_obsolete);
}

#[test]
fn restoring_editor_flags_and_counters_respects_duplicates_and_missing_epochs() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    w.rec(1000, sim_world).d.obsoleted_by_default = true;
    w.rec(1000, sim_world).f.scen_editor_obsoleted = true;
    w.with_tree_mut(|tree| {
        tree.saved = Some(Box::new(EeTechTreeSaved {
            editor_obsoleted: [2000, 9999].map(TechnologyId::new).to_vec(),
            sols: vec![
                (TechnologyId::new(-1), 42),
                (TechnologyId::new(1), 5),
                (TechnologyId::new(3), 42),
                (TechnologyId::new(1), 9),
                (TechnologyId::new(2), 7),
            ],
            ..Default::default()
        }))
    });
    let t = w.t();
    w.write_store(|s| s.restore_editor_flags(t.0), sim_world);
    assert!(!w.rec(1000, sim_world).f.scen_editor_obsoleted);
    assert!(w.rec(2000, sim_world).f.scen_editor_obsoleted);
    assert_eq!(w.write_store(|s| s.restore_counters(t.0), sim_world), 3);
    assert_eq!(w.rec(0, sim_world).f.current_sol, 0);
    assert_eq!(w.rec(1, sim_world).f.current_sol, 9);
    assert_eq!(w.rec(2, sim_world).f.current_sol, 7);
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
        assert_eq!(host.node_fields(first, sim_world).scen_editor_obsoleted, value);
        assert_eq!(host.node_fields(second, sim_world).scen_editor_obsoleted, value);
        assert!(!host.node_fields(host.find(2000), sim_world).scen_editor_obsoleted);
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
        w.rec(1000, sim_world).f.scen_editor_obsoleted
            && w.rec(1001, sim_world).f.scen_editor_obsoleted
            && w.rec(1002, sim_world).f.scen_editor_obsoleted
    );
    assert!(!w.rec(2000, sim_world).f.scen_editor_obsoleted);
    let c = w.nodes[0][&1002];
    node_set_editor_obsoleted(&mut w, c, false, true, sim_world);
    assert!(!w.rec(1000, sim_world).f.scen_editor_obsoleted && !w.rec(1001, sim_world).f.scen_editor_obsoleted);
    // without recursion only the node
    node_set_editor_obsoleted(&mut w, a, true, false, sim_world);
    assert!(w.rec(1000, sim_world).f.scen_editor_obsoleted && !w.rec(1001, sim_world).f.scen_editor_obsoleted);
    store::with(|store, _| {
        assert!(store.node_depends_on(w.tree, c, TechnologyId::new(1000)));
        assert!(!store.node_depends_on(w.tree, c, TechnologyId::new(2000)));
    });
}

#[test]
fn a_saved_tree_loads_and_applies_back() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    tree_set_epoch_range(&mut w, t, 0, 2, sim_world);
    tree_research(&mut w, t, TechnologyId::new(1000), None, sim_world);
    w.rec(2000, sim_world).f.scen_editor_obsoleted = true;
    w.rec(1001, sim_world).f.is_obsolete = true;
    w.rec(1, sim_world).f.current_sol = 1;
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
    assert_eq!(tree_load(&mut b, bt, SaveVersion::minor(280), sim_world), 0);
    assert!(b.with_tree(|t| t.is_loaded));
    let saved = b.saved_copy();
    assert_eq!(saved.researched, [0, 1000, 0].map(TechnologyId::new));
    assert_eq!(saved.obsolete, [1001].map(TechnologyId::new));
    assert_eq!(saved.editor_obsoleted, [2000].map(TechnologyId::new));
    assert_eq!(saved.sols, [(0, 1), (1, 1), (2, 0)].map(|(id, sol)| (TechnologyId::new(id), sol)));
    assert!(!b.rec(1, sim_world).f.is_counting_sol);
    tree_apply_saved_state(&mut b, bt, true, true, sim_world);
    for id in [0, 1000, 1001, 2000] {
        assert_eq!(b.rec(id, sim_world).f.is_researched, w.rec(id, sim_world).f.is_researched, "{id}");
        assert_eq!(b.rec(id, sim_world).f.is_obsolete, w.rec(id, sim_world).f.is_obsolete, "{id}");
        assert_eq!(b.rec(id, sim_world).f.scen_editor_obsoleted, w.rec(id, sim_world).f.scen_editor_obsoleted, "{id}");
    }
    assert!(b.rec(1, sim_world).f.is_counting_sol && b.rec(1, sim_world).f.is_available);
    assert_eq!(b.log.last().unwrap(), "ui 1");
    assert_eq!(b.checksum().verified(), w.checksum().verified());
}

#[test]
fn saving_keeps_selected_ids_but_rereads_flags_after_file_callbacks() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.rec(1000, sim_world).f.is_researched = true;
    w.unresearch_after_count = Some(1000);
    assert_eq!(tree_save(&mut w, tree, sim_world), 0);
    let header: Vec<_> = w.file.iter().take(7).copied().collect();
    assert_eq!(header, [3, 1, 1, 1000, 0, 0, 0]);
    assert!(!w.rec(1000, sim_world).f.is_researched);
}

#[test]
fn save_filter_keeps_the_original_start_and_reads_remaining_flags_after_verification() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.rec(1000, sim_world).d.id = TechnologyId::new(99999);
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
    assert!(!w.rec(1, sim_world).f.is_counting_sol);
    assert!(w.node_fields(replacement, sim_world).is_counting_sol);
    assert!(w.rec(0, sim_world).f.is_counting_sol);
    assert!(w.rec(2, sim_world).f.is_counting_sol);
    assert_eq!(w.log.last().unwrap(), "ui 1");
}

#[test]
fn saved_research_skips_unknown_ids_and_preserves_duplicate_order() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let tree = w.t();
    w.with_tree_mut(|fields| {
        fields.saved = Some(Box::new(EeTechTreeSaved {
            obsolete: [998, 1000, 999].map(TechnologyId::new).to_vec(),
            researched: [997, 1001, 1001, 996].map(TechnologyId::new).to_vec(),
            ..Default::default()
        }))
    });
    tree_apply_saved_research(&mut w, tree, sim_world);
    assert!(w.rec(1000, sim_world).f.is_obsolete);
    assert!(w.rec(1001, sim_world).f.is_researched);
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
    assert_eq!(tree_load(&mut w, t, SaveVersion::minor(233), sim_world), 0);
    assert_eq!(w.with_tree(|t| t.current_epoch), 2);
    assert_eq!(w.rec(2, sim_world).f.current_sol, 9);
    assert_eq!(w.saved_copy().researched, [0, 1, 2].map(TechnologyId::new));
    // the wonders' read fails: nothing more
    let mut b = game(sim_world);
    b.file = VecDeque::from(vec![3, 1, 0]);
    b.fail_read = Some(2);
    let bt = b.t();
    assert_eq!(tree_load(&mut b, bt, SaveVersion::minor(280), sim_world), 1);
    assert!(!b.with_tree(|t| t.is_loaded));
}

#[test]
fn failed_range_read_keeps_the_live_seed_and_still_loads_epoch_counters() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let t = w.t();
    w.replace_on_range_read = true;
    w.file = VecDeque::from([2, 1, 0, 1, 44]);
    w.fail_read = Some(5);
    assert_eq!(tree_load(&mut w, t, SaveVersion::minor(280), sim_world), 1);
    assert_eq!(w.with_tree(|t| (t.current_epoch, t.start_epoch, t.end_epoch)), (1, 27, 2));
    assert_eq!(w.saved_copy().sols, [(0, 44), (1, 33)].map(|(id, sol)| (TechnologyId::new(id), sol)));
    assert_eq!(w.saved_copy().researched, [0, 1].map(TechnologyId::new));
    assert_eq!(w.reads, 7);
}

#[test]
fn numbers_the_file_cannot_hold_are_an_error() {
    let sim_world = &mut crate::World::new();
    // more ids than there are
    let mut w = game(sim_world);
    let t = w.t();
    w.file = VecDeque::from([3, 1, i32::MAX, 1000, 1, 0, 0]);
    assert_eq!(tree_load(&mut w, t, SaveVersion::minor(280), sim_world), 1);
    assert_eq!(w.saved_copy().researched, [TechnologyId::new(1000)]);
    // more epochs than the tree has
    let mut w = game(sim_world);
    let t = w.t();
    w.file = VecDeque::from([4, 1, 0, 1, 0, 2, 7, 8, 9, 10]);
    assert_ne!(tree_load(&mut w, t, SaveVersion::minor(280), sim_world), 0);
    // a current epoch that is no epoch's id
    let mut w = game(sim_world);
    let t = w.t();
    w.file = VecDeque::from([3, 1, 0, i32::MAX, 0, 2, 7, 8, 9]);
    assert_ne!(tree_load(&mut w, t, SaveVersion::minor(280), sim_world), 0);
}

#[test]
fn checksum_matches_the_weighted_sum() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    w.rec(1000, sim_world).f.is_researched = true;
    w.rec(2000, sim_world).f.is_obsolete = true;
    let ids = [1000, 1001, 2000, 0, 1, 2];
    let entries: Vec<_> = ids
        .iter()
        .map(|&id| tree::EeTechChecksumEntry {
            id: TechnologyId::new(id),
            researched: id == 1000,
            obsolete: id == 2000,
            pad: [0; 2],
        })
        .collect();
    assert_eq!(w.checksum().verified(), tree::checksum(&entries));
    // The map key still exists, but the record now names an unknown id.
    w.rec(1001, sim_world).d.id = TechnologyId::new(99999);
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
    assert_eq!(w.with_tree(|t| t.current_epoch), 1);
    assert!(w.log.contains(&"epoch stat 1".to_string()));
    assert!(w.log.contains(&"show epoch 1".to_string()));
    assert_eq!(w.log.last().unwrap(), "walk 7 1 0 1 1 -1");
    // never back
    w.log.clear();
    tree_set_epoch(&mut w, t, 0, sim_world);
    assert_eq!(w.log.last().unwrap(), "walk 7 0 0 0 1 -1");
    tree_advance_epoch(&mut w, t, sim_world);
    assert_eq!(w.with_tree(|t| t.current_epoch), 2);
    w.log.clear();
    tree_advance_epoch(&mut w, t, sim_world);
    assert_eq!(w.log, vec!["begin", "walk 8 3 2 0 1 -1"]);
    tree_reset_epoch_range(&mut w, t, 1, 2, sim_world);
    assert_eq!(w.with_tree(|t| t.current_epoch), 1);
    w.rec(2000, sim_world).f.research_delay = 2;
    tree_set_node_available(&mut w, TechnologyId::new(2000), false, sim_world);
    assert!(w.rec(2000, sim_world).f.is_available);
    w.rec(2000, sim_world).f.research_delay = 0;
    tree_set_node_available(&mut w, TechnologyId::new(2000), false, sim_world);
    assert!(!w.rec(2000, sim_world).f.is_available);
    assert_eq!(w.log.last().unwrap(), "walk 9 2000 0 1 1 2000");
}

#[test]
fn research_commits_before_events_and_counts_down_the_delay_left_by_the_event() {
    let sim_world = &mut crate::World::new();
    let mut host = game(sim_world);
    let node = host.find(1000);
    host.update_node(node, |fields| fields.is_available = true, sim_world);
    host.delay_on_trigger = Some((node, 6));
    assert_eq!(node_research(&mut host, node, None, sim_world), ResearchResult::Researched);
    assert_eq!(host.node_fields(node, sim_world).research_delay, 5);
    assert_eq!(node_research(&mut host, node, None, sim_world), ResearchResult::Refused);
    assert_eq!(host.node_fields(node, sim_world).research_delay, 4);
    assert_eq!(host.logged("trigger"), ["trigger 1005 1000"]);
}

#[test]
fn epoch_research_resamples_eligibility_after_each_research_callback() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new(&[(0, 1000, [0; 4]), (0, 1001, [0; 4]), (0, 1002, [0; 4]), (0, 1003, [0; 4])]);
    let epoch = w.epochs[0];
    for id in [1001, 1003] {
        w.rec(id, sim_world).d.kind = 7;
    }
    w.rec(1001, sim_world).d.researched_with_epoch = true;
    w.rec(1001, sim_world).f.is_available = true;
    w.grant_on_research = Some(w.find(1003));
    epoch_research_kind(&mut w, epoch, EETechKind::kTechKindUpgrade, true, sim_world);
    assert_eq!(w.logged("step "), ["step 1000 0", "step 1001 1", "step 1002 0", "step 1003 1"]);
    assert_eq!(w.logged("research "), ["research 1001", "research 1003"]);
}

#[test]
fn a_research_delay_counts_down_and_kinds_research_with_their_epoch() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    let n = w.nodes[0][&1000];
    w.rec(1000, sim_world).f.research_delay = 2;
    w.rec(1000, sim_world).f.is_available = true;
    assert_eq!(node_research(&mut w, n, None, sim_world), ResearchResult::Refused);
    assert_eq!(w.rec(1000, sim_world).f.research_delay, 1);
    w.rec(1001, sim_world).d.kind = 7;
    w.rec(1001, sim_world).d.researched_with_epoch = true;
    let e = w.epochs[0];
    w.log.clear();
    epoch_research_kind(&mut w, e, EETechKind::kTechKindUpgrade, true, sim_world);
    assert_eq!(w.log, vec!["begin", "step 1000 0", "step 1001 1", "research 1001", "walk 2 7 1 0 1 0"]);
}

#[test]
fn the_record_fills_the_node_and_the_epoch() {
    let r = EeTechTreeRecord {
        id: 1203,
        epoch: 4,
        obsolete_epoch: 9,
        cost2: 50,
        cost3: 30,
        cost4: 40,
        cost5: 60,
        cost6: 70,
        prerequisite2: 1100,
        makes_unit: 1,
        obsoleted_by_default: 1,
        required_sol: 6,
        calamity: -1,
        ..Default::default()
    };
    let mut n = node_fields_new();
    let mut d = EeTechNodeDataFields { costs: [9; 7], ..Default::default() };
    fill_from_record(&mut n, &mut d, &r, false);
    assert_eq!(d.costs, [0, 0, 50, 30, 40, 60, 70]);
    assert!(d.makes_unit && d.obsoleted_by_default && !d.counts_toward_epoch);
    assert_eq!(d.calamity, None);
    assert_eq!(n.prerequisite_flags, 2 | 8 | 0x10);
    assert!(n.scen_editor_obsoleted && n.is_allowed);
    assert_eq!((n.epoch, n.obsolete_epoch, n.required_sol), (0, 9, 0));
    let mut e = node_fields_new();
    fill_from_record(&mut e, &mut d, &r, true);
    assert_eq!((e.epoch, e.obsolete_epoch, e.required_sol, e.prerequisite_flags), (4, 9, 6, 0));
    assert!(!e.scen_editor_obsoleted);
}

#[test]
fn missing_player_cannot_receive_a_scenario_tree_effect() {
    use crate::units::player::PlayerQuery;
    let world = crate::World::new();
    assert_eq!(PlayerTechnology(TechnologyId::new(1001)).read(&world, None), None);
    assert!(!LatestEffect {
        id: TechnologyId::new(1000),
        unit_type: ClassId::new(50),
        kind: Some(EETechEffectKind::kTechEffectUnitModel)
    }
    .read(&world, None));
}

#[test]
fn the_media_table_files_effects_by_unit_type() {
    let sim_world = &mut crate::World::new();
    let mut w = game(sim_world);
    use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable};
    let mut world = crate::World::new();
    for (slot, unit_type) in [(5, 50), (6, 60)] {
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = ClassId::new(unit_type as u16);
        world.unit_classes_mut().insert(crate::ids::ClassId::new(slot), class);
    }
    w.with_tree_mut(|t| t.start_epoch = 1);
    w.rec(2000, sim_world).d.unit_class = Some(ClassId::new(6));
    w.rec(1000, sim_world).d.researched_event = 1;
    w.rec(1001, sim_world).d.researched_event = 2;
    // Include a missing class, an invalid effect index and a truncated event.
    let events = EvTable::from_records(
        vec![
            EeScenarioEvent::default(),
            EeScenarioEvent { effects: vec![0, 1, 2, 3, -1], num_effects: 6, id: 1 },
            EeScenarioEvent { effects: vec![0], num_effects: 1, id: 2 },
        ],
        [[6, 5, 0], [0x11, 5, 0], [9, 0, 2000], [6, 9, 0]]
            .map(|[kind, class, technology]| EeScenarioEvEffect {
                kind,
                unit_class: ClassId::from_record(class),
                technology,
                ..Default::default()
            })
            .to_vec(),
    );
    let effects = |t| store::with(|s, _| class_effects(s, t, world.unit_classes(), &events));
    let mut table = UnitClassTable::new();
    let soldier = ClassId::new(50);
    apply_class_effects(&mut table, effects(w.tree));
    assert_eq!(table[&soldier].techs[0], [1000, 1001].map(TechnologyId::new));
    assert_eq!(table[&soldier].techs[3], [1000].map(TechnologyId::new));
    assert_eq!(table[&ClassId::new(60)].technology, Some(TechnologyId::new(1000)));
    assert_eq!(table[&soldier].technology, None);
    // 1001 comes later and is used (its epoch 0 before the start): 1000's model is not the latest
    let latest = |w: &mut World, id, unit_type| {
        store::with(|s, _| {
            LatestEffect { id, unit_type, kind: Some(EETechEffectKind::kTechEffectUnitModel) }
                .in_tree(s, w.tree, &table)
        })
    };
    assert!(!latest(&mut w, TechnologyId::new(1000), soldier));
    assert!(latest(&mut w, TechnologyId::new(1001), soldier));
    w.rec(1001, sim_world).f.scen_editor_obsoleted = true;
    assert!(latest(&mut w, TechnologyId::new(1000), soldier));
    assert!(latest(&mut w, TechnologyId::new(1000), ClassId::new(51)));
    assert!(later_effects(&table, TechnologyId::new(1000), soldier, EETechEffectKind::kTechEffectButton).is_none());
    // Rebuilding appends to existing media lists without clearing unrelated upgrades.
    table.get_mut(&soldier).unwrap().technology = Some(TechnologyId::new(999));
    apply_class_effects(&mut table, effects(w.tree));
    assert_eq!(table[&soldier].techs[0], [1000, 1001, 1000, 1001].map(TechnologyId::new));
    assert_eq!(table[&soldier].technology, Some(TechnologyId::new(999)));
}

#[test]
fn assignment_copies_each_kinds_fields() {
    let src = EeTechNodeFields {
        is_researched: true,
        is_obsolete: true,
        is_available: true,
        prerequisite_flags: 6,
        is_allowed: false,
        scen_editor_obsoleted: true,
        is_counting_sol: true,
        epoch: 3,
        obsolete_epoch: 9,
        research_delay: 2,
        required_sol: 4,
        first_node_id: 3001,
        current_sol: 1,
        next_epoch: 4,
        title_id: 77,
        ..Default::default()
    };
    let base = EeTechNodeFields { is_allowed: true, is_counting_sol: true, title_id: 5, ..Default::default() };
    let mut node = base;
    assign(&mut node, &src, false);
    assert_eq!((node.epoch, node.obsolete_epoch, node.research_delay, node.prerequisite_flags), (3, 9, 2, 6));
    assert!(node.is_researched && node.is_obsolete && node.is_available && !node.is_allowed);
    assert!(node.scen_editor_obsoleted && node.is_counting_sol);
    assert_eq!(
        (node.required_sol, node.first_node_id, node.current_sol, node.next_epoch, node.title_id),
        (0, 0, 0, 0, 5)
    );
    let mut epoch = base;
    assign(&mut epoch, &src, true);
    assert_eq!((epoch.required_sol, epoch.first_node_id, epoch.current_sol, epoch.next_epoch), (4, 3001, 1, 4));
    assert!(!epoch.is_counting_sol && !epoch.scen_editor_obsoleted);
    assert_eq!((epoch.research_delay, epoch.title_id), (0, 5));
}

#[test]
fn memory_file_round_trip_needs_only_the_selected_tree() {
    use ee_base::fs::GameFile;
    use ee_base::fs::{spec::MemoryFile, MemoryBuffer};
    let mut world = crate::World::new();
    let id = {
        let id = world.tech_mut().new_tree();
        let tree = world.tech_mut().tree_fields_mut(id);
        tree.current_epoch = 2;
        tree.start_epoch = 1;
        tree.end_epoch = 4;
        tree.epochs_before_wonders = 3;
        id
    };
    let mut file = MemoryFile::new(MemoryBuffer::new(1000, true, 1));
    assert_eq!(save_player_tree_in(&mut world, id, GameFile::of_memory(&mut file)), 0);
    assert_eq!(file.state().position(), 24);
    let _ = file.state_mut().set_position(0, 0);
    let loaded = world.tech_mut().new_tree();
    assert_eq!(load_player_tree_in(&mut world, loaded, GameFile::of_memory(&mut file), SaveVersion::CURRENT), 0);
    let result = world.tech_mut().remove_tree(loaded).unwrap();
    assert!(result.is_loaded);
    assert_eq!(
        (result.current_epoch, result.start_epoch, result.end_epoch, result.epochs_before_wonders),
        (2, 1, 4, 3)
    );
    assert_eq!(result.saved.unwrap().researched, [0, 1, 2].map(TechnologyId::new));
}

#[test]
fn two_worlds_keep_staged_players_reloaded_catalogs_tree_walks_and_tech_costs_isolated() {
    use crate::ids::{CivUpgrade, ClassId, PlayerId};
    use crate::tech::civ::{EeTechCivCategory, EeTechCivLevel, UpgradePlan};
    use crate::tech::civilization::UpgradeBudget;
    use crate::tech::pricing::PreparedCost;
    use crate::tech::tech_ids::DatabaseEntry;
    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    use ee_base::fs::GameFile;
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
                        id: epoch_id,
                        epoch: epoch_id,
                        obsolete_epoch: 14,
                        required_sol: 1,
                        title_id: title + epoch_id,
                        cost2: 500 + base_food,
                        ..Default::default()
                    },
                    classes: Vec::new(),
                    button: None,
                },
            );
            if epoch_id == 0 {
                let node = store.prepare_node(epoch);
                store.load_database_node(
                    node,
                    DatabaseEntry {
                        record: EeTechTreeRecord {
                            id: 1074,
                            obsolete_epoch: 14,
                            cost2: base_food,
                            factor1: 0.5,
                            unit_class: 1,
                            makes_unit: 1,
                            counts_toward_epoch: 1,
                            available_with_epoch: 1,
                            kind: 2,
                            prerequisite1: 0,
                            prerequisite2: -1,
                            prerequisite3: -1,
                            prerequisite4: -1,
                            ..Default::default()
                        },
                        classes: vec![ClassId::new(1), ClassId::new(2)],
                        button: None,
                    },
                );
                store.index_database_node(epoch, 0, node);
            }
        }
        store.finish_database(global, 2);
        let civ = store.civ_mut();
        civ.categories = vec![EeTechCivCategory { name_id: title, cost: 10, unit_set: 0, ..Default::default() }];
        civ.levels = vec![vec![EeTechCivLevel { value: 0.25, bonus: civ_base_cost as f32 / 100.0 }]];
    }

    fn setup_players(
        world: &mut crate::World,
        live_scale: f32,
        staged_scale: f32,
    ) -> (crate::ids::PlayerHandle, TechTreeId, crate::ids::PlayerHandle, TechTreeId) {
        let mut building = UnitClass::new();
        building.fields.category = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding;
        building.fields.domains = Domains::AIR;
        building.fields.can_set_rally_point = true;
        world.unit_classes_mut().insert(ClassId::new(1), building);

        let make_player = |world: &mut crate::World, scale: f32, points: u32| {
            let mut up = UnitClassUpgrade::new(Some(ClassId::new(1)));
            up.fields.cost_scale = scale;
            let up_handle = world.register_upgrade(up);
            let tree = world.tech_mut().create_player_tree();
            assert!(world.tech_mut().begin_copy(tree).is_none());
            let mut pl = Box::new(Player::new());
            pl.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            pl.fields.jit_manufacturing = false;
            pl.civilization.available_points = points;
            pl.objects.upgrades = vec![None, Some(up_handle)];
            pl.objects.technologies = Some(tree);
            (pl, tree)
        };

        let slot = PlayerId::new(1).unwrap();
        let (mut live_box, live_tree) = make_player(world, live_scale, 40);
        let live_handle = world.name_player(&mut live_box);
        world.set_player(slot, live_box);
        world.tech_mut().tree_fields_mut(live_tree).player_index = 1;

        let (staged_box, staged_tree) = make_player(world, staged_scale, 40);
        let staged_handle = world.register_unplaced_player(staged_box);
        let tf = world.tech_mut().tree_fields_mut(staged_tree);
        tf.player_index = 1;
        tf.player = Some(staged_handle);

        (live_handle, live_tree, staged_handle, staged_tree)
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
    first_owner.update(|sim_world| first_tree.walk_in(first_owner).research(TechnologyId::new(1074), None, sim_world));

    first_owner.inspect(|w| {
        let live_node = w.tech().tree_get(first_live_tree, TechnologyId::new(1074)).unwrap();
        let staged_node = w.tech().tree_get(first_staged_tree, TechnologyId::new(1074)).unwrap();
        assert!(w.tech().fields(live_node).is_researched);
        assert!(!w.tech().fields(staged_node).is_researched);
        assert_eq!(w.tech().epoch_title_id(0), 42000);
        // Live player scales reloaded food cost 100 by 1.5 (= 150) for class 1, and class-2 table 50 by 1.5 (= 75).
        assert_eq!(
            PreparedCost::in_world(w, live_node, Some(ClassId::new(1))).resource(w, ResourceType::FOOD, 1.0),
            150
        );
        assert_eq!(
            PreparedCost::in_world(w, live_node, Some(ClassId::new(2))).resource(w, ResourceType::FOOD, 1.0),
            75
        );
        // Staged player in the same slot index uses its own upgrade scale (2.0 -> 200), not the live player's.
        assert_eq!(
            PreparedCost::in_world(w, staged_node, Some(ClassId::new(1))).resource(w, ResourceType::FOOD, 1.0),
            200
        );
        assert_eq!(UpgradeBudget::snapshot_in(w, first_live).unwrap().quote(CivUpgrade::new(0, 1), true), (true, 35));
        assert_eq!(UpgradeBudget::snapshot_in(w, first_staged).unwrap().quote(CivUpgrade::new(0, 1), true), (true, 35));
        assert!(UpgradePlan::in_world(w, CivUpgrade::new(0, 1)).targets.is_some());
    });

    second_owner.inspect(|w| {
        let live_node = w.tech().tree_get(second_live_tree, TechnologyId::new(1074)).unwrap();
        let staged_node = w.tech().tree_get(second_staged_tree, TechnologyId::new(1074)).unwrap();
        // Researching 1074 in `first` must not affect `second`, even though tree/node IDs match.
        assert!(!w.tech().fields(live_node).is_researched);
        assert!(!w.tech().fields(staged_node).is_researched);
        assert_eq!(w.tech().epoch_title_id(0), 43000);
        // `second` uses its own catalog (240) and its own live (0.5 -> 120) vs staged (3.0 -> 720) scales.
        assert_eq!(
            PreparedCost::in_world(w, live_node, Some(ClassId::new(1))).resource(w, ResourceType::FOOD, 1.0),
            120
        );
        assert_eq!(
            PreparedCost::in_world(w, staged_node, Some(ClassId::new(1))).resource(w, ResourceType::FOOD, 1.0),
            720
        );
        assert_eq!(UpgradeBudget::snapshot_in(w, second_live).unwrap().quote(CivUpgrade::new(0, 1), true), (true, 25));
        assert_eq!(
            UpgradeBudget::snapshot_in(w, second_staged).unwrap().quote(CivUpgrade::new(0, 1), true),
            (true, 25)
        );
    });

    // Transfer directly through each session borrow. A nested acquisition
    // here would reenter the owning test session.
    let mut file = MemoryFile::new(MemoryBuffer::new(1000, true, 1));
    assert_eq!(
        first_owner.update(|world| save_player_tree_in(world, first_live_tree, GameFile::of_memory(&mut file))),
        0
    );
    let _ = file.state_mut().set_position(0, 0);
    assert_eq!(
        second_owner.update(|world| load_player_tree_in(
            world,
            second_staged_tree,
            GameFile::of_memory(&mut file),
            SaveVersion::CURRENT
        )),
        0
    );
    let staged = second_owner.inspect(|w| BoundTree::resolve(w, second_staged_tree).unwrap());
    second_owner.update(|sim_world| staged.walk_in(second_owner).apply_saved_state(false, true, sim_world));
    second_owner.inspect(|w| {
        let live_node = w.tech().tree_get(second_live_tree, TechnologyId::new(1074)).unwrap();
        let staged_node = w.tech().tree_get(second_staged_tree, TechnologyId::new(1074)).unwrap();
        assert!(!w.tech().fields(live_node).is_researched);
        assert!(w.tech().fields(staged_node).is_researched);
    });
}

#[test]
fn bound_walks_scenario_tech_mutations_tech_ids_and_civ_tables_stay_isolated_across_worlds() {
    use crate::ids::{CivUpgrade, ClassId, PlayerId};
    use crate::tech::civ::{EeTechCivCategory, EeTechCivEntry, EeTechCivLevel, UpgradePlan};
    use crate::tech::tech_ids::DatabaseEntry;
    use crate::units::tech_cases::{technology_available, Completion};
    use crate::world::game_hooks::{GameWorld, WorldAccess};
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
    ) -> (PlayerHandle, UnitHandle, TechTreeId, TechNodeId, TechNodeId) {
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
                        id: epoch_id as i32,
                        epoch: epoch_id as i32,
                        obsolete_epoch: published_epoch_count - 1,
                        required_sol: 1,
                        title_id: title_base + epoch_id as i32,
                        ..Default::default()
                    },
                    classes: Vec::new(),
                    button: None,
                },
            );
            if epoch_id == 0 {
                for (id, prereq1, with_epoch) in [(1074, 0, 1), (2080, 9999, 0)] {
                    let node = store.prepare_node(epoch);
                    store.load_database_node(
                        node,
                        DatabaseEntry {
                            record: EeTechTreeRecord {
                                id,
                                obsolete_epoch: published_epoch_count - 1,
                                unit_class: 1,
                                available_with_epoch: with_epoch,
                                kind: 2,
                                prerequisite1: prereq1,
                                ..Default::default()
                            },
                            classes: vec![ClassId::new(1)],
                            button: None,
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
                            id: 9090,
                            obsolete_epoch: published_epoch_count - 1,
                            unit_class: 1,
                            available_with_epoch: 1,
                            kind: 2,
                            prerequisite1: -1,
                            prerequisite2: -1,
                            prerequisite3: -1,
                            prerequisite4: -1,
                            ..Default::default()
                        },
                        classes: vec![ClassId::new(1)],
                        button: None,
                    },
                );
                store.index_database_node(epoch, epoch_id as i32, late);
            }
        }
        store.register_node_epoch(TechnologyId::new(9090), late_epoch);
        store.finish_database(global, epoch_slots as i32);
        {
            let civ = store.civ_mut();
            civ.categories =
                vec![EeTechCivCategory { name_id: title_base, cost: civ_cost, unit_set: 0, ..Default::default() }];
            civ.levels = vec![vec![EeTechCivLevel { value: civ_value, bonus: 0.1 }]];
            civ.civilizations = vec![EeTechCivEntry { name_id: title_base + 99, ..Default::default() }];
        }

        let mut cls = UnitClass::new();
        cls.fields.technology = Some(TechnologyId::new(2080));
        world.unit_classes_mut().insert(ClassId::new(1), cls);

        let tree = world.tech_mut().create_player_tree();
        assert!(world.tech_mut().begin_copy(tree).is_none());
        world.tech_mut().epochs.count = published_epoch_count;
        let slot = PlayerId::new(1).unwrap();
        let mut pl = Box::new(Player::new());
        pl.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        pl.objects.technologies = Some(tree);
        let player_handle = world.name_player(&mut pl);
        world.set_player(slot, pl);
        world.tech_mut().tree_fields_mut(tree).player_index = 1;

        let mut unit = Unit::new(true);
        unit.rts.unit_id = 77;
        unit.rts.player = Some(slot);
        unit.unit.unit_class = Some(ClassId::new(1));
        unit.complex.current_research = Some(TechnologyId::new(1074));
        let (_, unit_handle) = world.units_mut().insert(Box::new(unit), true);

        let n1074 = world.tech().tree_get(tree, TechnologyId::new(1074)).unwrap();
        let n2080 = world.tech().tree_get(tree, TechnologyId::new(2080)).unwrap();
        (player_handle, unit_handle, tree, n1074, n2080)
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
        assert!(s.is_epoch_id(TechnologyId::new(3)) && !s.is_epoch_id(TechnologyId::new(4)));
        assert_eq!(s.epoch_of(TechnologyId::new(9090)), 3);
        assert_eq!(s.epoch_title_id(0), 51000);
        let info = s.civ_tables().upgrade_info(0, 1).unwrap();
        assert_eq!((info.name_id, info.step, info.level.value), (51000, 15, 0.25));
        assert_eq!(s.civ_tables().premade_civilizations()[0].name_id, 51099);
        assert!(UpgradePlan::in_world(w, CivUpgrade::new(0, 1)).targets.is_some());
        let pv = PlayerView::from_world(w, PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(pv.tech_tree_in(w).unwrap().node(TechnologyId::new(1074)).map(|n| n.node_id()), Some(n1_1074));
    });
    second_owner.inspect(|w| {
        let s = w.tech();
        assert_eq!(s.epoch_count(), 6);
        assert!(s.is_epoch_id(TechnologyId::new(5)) && !s.is_epoch_id(TechnologyId::new(6)));
        assert_eq!(s.epoch_of(TechnologyId::new(9090)), 5);
        assert_eq!(s.epoch_title_id(0), 61000);
        let info = s.civ_tables().upgrade_info(0, 1).unwrap();
        assert_eq!((info.name_id, info.step, info.level.value), (61000, 45, 0.75));
        assert_eq!(s.civ_tables().premade_civilizations()[0].name_id, 61099);
        assert!(UpgradePlan::in_world(w, CivUpgrade::new(0, 1)).targets.is_some());
        let pv = PlayerView::from_world(w, PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(pv.tech_tree_in(w).unwrap().node(TechnologyId::new(1074)).map(|n| n.node_id()), Some(n2_1074));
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
    assert!(first_owner.inspect(|w| w.tech().fields(n1_1074).scen_editor_obsoleted));
    assert!(!second_owner.inspect(|w| w.tech().fields(n2_1074).scen_editor_obsoleted));

    first_owner.update(|w| {
        let count = w.tech().epoch_count();
        let f = w.tech_mut().fields_mut(n1_1074);
        f.epoch = 0;
        f.obsolete_epoch = count;
    });
    first_owner
        .update(|sim_world| bound_first.walk_in(first_owner).set_editor_obsoleted(n1_1074, false, false, sim_world));
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).set_obsolete(n1_1074, false, sim_world));
    first_owner.update(|sim_world| bound_first.walk_in(first_owner).make_available(n1_1074, sim_world));
    assert_eq!(
        first_owner.update(|sim_world| bound_first.walk_in(first_owner).research_node_now(n1_1074, sim_world)),
        ResearchResult::Researched
    );

    // Satisfy scenario prerequisite 9999 for 2080 in `first` only; `second` keeps 2080 unavailable.
    first_owner.update(|sim_world| {
        bound_first.walk_in(first_owner).require(TechnologyId::new(2080), TechnologyId::new(9999), sim_world)
    });
    assert!(first_owner.inspect(|w| technology_available(w, Some(p1), TechnologyId::new(2080))));
    assert!(!second_owner.inspect(|w| technology_available(w, Some(p2), TechnologyId::new(2080))));
    assert!(second_owner.inspect(|w| technology_available(w, Some(p2), TechnologyId::new(1074))));

    // The selected upgrade belongs to this world's event table. Class 1
    // requires 2080, which only the first world has unlocked.
    for (owner, unit, id, available) in [(first_owner, u1, n1_1074, true), (second_owner, u2, n2_1074, false)] {
        use crate::scenario::event::{EeScenarioEvEffect, EeScenarioEvent, EvTable};
        use crate::units::tech_cases::{garrison_upgrade, node_info};
        owner.update(|w| {
            let store = w.tech_mut();
            let fields = &mut store.node_data_mut(id).unwrap().fields;
            fields.researched_event = 1;
            fields.build_time = 37;
            store.events = EvTable::from_records(
                vec![EeScenarioEvent::default(), EeScenarioEvent { id: 1, num_effects: 1, effects: vec![0] }],
                vec![EeScenarioEvEffect { new_unit_class: Some(ClassId::new(1)), ..Default::default() }],
            );
            assert_eq!(node_info(w, id), (TechnologyId::new(1074), 2, 37));
            assert_eq!(garrison_upgrade(w, unit, TechnologyId::new(1074)), Some((Some(ClassId::new(1)), available)));
            assert_eq!(garrison_upgrade(w, unit, TechnologyId::new(9999)), None);
            w.tech_mut().node_data_mut(id).unwrap().fields.researched_event = 0;
            w.tech_mut().events = Default::default();
        });
    }

    // Obsoleting 1074 and 2080 in `second` refuses research there while `first` researches 2080.
    second_owner
        .update(|sim_world| bound_second.walk_in(second_owner).make_obsolete(TechnologyId::new(1074), sim_world));
    second_owner
        .update(|sim_world| bound_second.walk_in(second_owner).make_obsolete(TechnologyId::new(2080), sim_world));
    second_owner.update(|sim_world| {
        let w = &*sim_world;
        Completion::Explicit(TechnologyId::new(2080)).plan(w, u2).unwrap().finish(second_owner, sim_world)
    });
    assert!(!second_owner.inspect(|w| w.tech().fields(n2_2080).is_researched));
    assert_eq!(
        first_owner
            .update(|sim_world| {
                let w = &*sim_world;
                Completion::Building(u1).plan(w, u1).unwrap().finish(first_owner, sim_world)
            })
            .player,
        Some(p1)
    );

    first_owner.inspect(|w| {
        assert_eq!(w.tech().fields(n1_1074).obsolete_epoch, 4);
        assert!(w.tech().fields(n1_1074).is_researched);
        assert!(!w.tech().fields(n1_1074).is_obsolete);
        assert!(w.tech().fields(n1_2080).is_researched);
    });
    second_owner.inspect(|w| {
        assert_eq!(w.tech().fields(n2_1074).obsolete_epoch, 5);
        assert!(!w.tech().fields(n2_1074).is_researched);
        assert!(w.tech().fields(n2_1074).is_obsolete);
        assert!(!w.tech().fields(n2_2080).is_researched);
    });
    fn research_events(owner: &dyn GameWorld) -> Vec<i32> {
        owner
            .update(|world| world.take_outputs())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|event| match event {
                crate::world::outputs::Output::Researched(id) => Some(id.raw()),
                _ => None,
            })
            .collect()
    }
    assert_eq!(research_events(first_owner), vec![0, 1074, 2080]);
    assert_eq!(research_events(second_owner), vec![0]);
}

#[test]
fn a_walk_updates_its_epoch_title_before_publishing_it() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use crate::world::outputs::Output;
    let cell = TestOwner::default();
    let owner: &dyn GameWorld = &cell;
    let tree = owner.update(|world| world.tech_mut().new_tree());
    let mut walk = owner.inspect(|w| BoundTree::resolve(w, tree).unwrap()).walk_in(owner);
    owner.update(|sim_world| walk.refresh(TechRefresh::Title(2), sim_world));
    owner.update(|world| {
        assert_eq!(world.tech().tree_fields(tree).epoch_name_id, world.tech().epoch_title_id(2));
        world.tech_mut().remove_tree(tree).unwrap();
        assert_eq!(world.take_outputs().unwrap(), vec![Output::ShowEpochName]);
    });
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
            assert_eq!(batch, [Output::Researched(TechnologyId::new(1000))]);
            {
                let w = &mut *sim_world;
                {
                    let f = w.tech_mut().fields_mut(self.node);
                    assert_eq!(f.research_delay, 2);
                    f.research_delay = 8;
                }
            };
        }
    }
    let mut world = crate::World::new();
    let store = world.tech_mut();
    let tree = store.new_tree();
    let epoch = store.prepare_epoch(tree, 0);
    let node = store.prepare_node(epoch);
    store.fields_mut(node).research_delay = 2;
    let bound = BoundTree::resolve(&world, tree).unwrap();
    let owner = Probe { store: WorldStore::new(world), node, edits: Default::default() };
    (&owner as &dyn GameWorld)
        .update(|sim_world| bound.walk_in(&owner).finish_research(TechnologyId::new(1000), Some(node), sim_world));
    assert_eq!(owner.edits.load(Ordering::SeqCst), 2);
    assert_eq!(owner.store.inspect(|w| w.tech().fields(node).research_delay), 7);
}

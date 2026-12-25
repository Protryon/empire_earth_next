//! TEST ONLY: the tech tree's capture records written where its walks run (were the C++ wrappers of
//! EETechTreeNode.cpp, EETechTreeEpoch.cpp, EETechTree.cpp and EETechCapture.cpp's TNWK and TRTE records;
//! ee/EETechCapture.h has their layouts): TNRS (a node's or an epoch's research), TNPR (a node's prerequisite),
//! TSOL (an epoch's counter and availability), TTRS (the tree's research), TEPO (the epoch setters), TRTE
//! (ResearchToEpoch's steps) and TNWK / TNMT (a walk's steps). Each record is the C++'s byte for byte: the state
//! before, the body, the state after; without a capture each is the body alone.
//!
//! Both top-level tree mutations and nested research operations enter these
//! capture routines, preserving the order of records.

#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 elsewhere

use crate::ids::TechNodeId;
use crate::ids::TechnologyId;
use crate::tech::store::TechStore;
use crate::tech::tree::ResearchResult;

use crate::app::capture;
use crate::tech::capture_rec::{self, node_bytes, tag, tree_bytes, Bytes};
use crate::tech::nodes::{
    apply_prerequisite, apply_research, research_with_trace, update_counter, EeTechNodeDataFields, EeTechNodeFields,
    EeTechTreeFields, ResearchTarget, TechHost, Tree,
};

/// `EETechCaptureNode`: the node's state with its tree's.
fn node_state(store: &TechStore, r: &mut Bytes, t: Tree, n: TechNodeId) -> EeTechNodeFields {
    let nf = store.fields(n);
    let df = store.node_data(n).map(|data| &data.fields);
    r.0.extend_from_slice(&node_bytes(nf, df, Some(store.tree_fields(t.0)), store.epoch_count()).0);
    *nf
}

/// `EETechCaptureEpoch`: the node's state, then the epoch's counters.
fn epoch_state(store: &TechStore, r: &mut Bytes, t: Tree, e: TechNodeId) {
    let f = node_state(store, r, t, e);
    r.i32(f.required_sol as i64).i32(f.current_sol as i64).u32(f.is_counting_sol as u32);
}

#[derive(Default)]
pub(super) struct TargetTrace {
    epoch: bool,
    bytes: Bytes,
}

impl TargetTrace {
    pub(super) fn begin(&mut self, s: &TechStore, t: Tree, n: TechNodeId, epoch: Option<TechnologyId>) {
        self.epoch = epoch.is_some();
        self.bytes.u32(u32::from(self.epoch)).i32(s.tree_fields(t.0).player_index.into());
        if let Some(id) = epoch {
            self.bytes.i32(id.raw().into());
        }
        self.state(s, t, n);
    }

    fn state(&mut self, s: &TechStore, t: Tree, n: TechNodeId) {
        if self.epoch {
            epoch_state(s, &mut self.bytes, t, n);
        } else {
            node_state(s, &mut self.bytes, t, n);
        }
    }
}

fn research_target<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    n: TechNodeId,
    target: ResearchTarget,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    let recording = h.active_recording();
    let mut trace = recording.as_ref().map(|_| TargetTrace::default());
    let result = apply_research(h, t, n, target, unit, trace.as_mut(), sim_world);
    if let Some((owner, mut trace)) = recording.zip(trace) {
        trace.bytes.i32(result as i64);
        h.read_store(|s, _| trace.state(s, t, n), sim_world);
        owner.commit(tag(b"TNRS"), &trace.bytes.0);
    }
    result
}

pub fn research_node<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    n: TechNodeId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    research_target(h, t, n, ResearchTarget::Virtual, unit, sim_world)
}

pub fn research_epoch<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: TechnologyId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    research_target(h, t, e, ResearchTarget::Epoch(id), unit, sim_world)
}

/// The prefix is sampled under the edit that changes the node. The
/// suffix must observe any event, interface refresh and nested research.
pub(super) struct NodeTrace {
    tree: Tree,
    bytes: Bytes,
}

impl NodeTrace {
    pub(super) fn prerequisite(&mut self, store: &TechStore, node: TechNodeId, id: TechnologyId) {
        self.bytes.i32(store.tree_fields(self.tree.0).player_index.into());
        node_state(store, &mut self.bytes, self.tree, node);
        self.bytes.i32(id.raw().into());
    }
    pub(super) fn counter(&mut self, store: &TechStore, epoch: TechNodeId, add: bool) {
        self.bytes.u32(u32::from(!add)).i32(store.tree_fields(self.tree.0).player_index.into());
        epoch_state(store, &mut self.bytes, self.tree, epoch);
    }
}

/// `EETechTreeNode::SetPrerequisite(id)` (TNPR).
pub fn set_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    n: TechNodeId,
    id: TechnologyId,
    sim_world: &mut crate::World,
) {
    let owner = h.active_recording();
    let mut trace = owner.as_ref().map(|_| NodeTrace { tree: t, bytes: Bytes::default() });
    apply_prerequisite(h, n, id, trace.as_mut(), sim_world);
    if let Some((owner, mut trace)) = owner.zip(trace) {
        h.read_store(|s, _| node_state(s, &mut trace.bytes, t, n), sim_world);
        owner.commit(tag(b"TNPR"), &trace.bytes.0);
    }
}

fn counter_step<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, add: bool, sim_world: &mut crate::World) {
    let owner = h.active_recording();
    let mut trace = owner.as_ref().map(|_| NodeTrace { tree: t, bytes: Bytes::default() });
    update_counter(h, t, e, add, trace.as_mut(), sim_world);
    if let Some((owner, mut trace)) = owner.zip(trace) {
        h.read_store(|s, _| epoch_state(s, &mut trace.bytes, t, e), sim_world);
        owner.commit(tag(b"TSOL"), &trace.bytes.0);
    }
}

/// `EETechTreeEpoch::AddSOL` (TSOL 0).
pub fn add_sol<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, sim_world: &mut crate::World) {
    counter_step(h, t, e, true, sim_world);
}

/// `EETechTreeEpoch::UpdateAvailability` (TSOL 1).
pub fn update_availability<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, sim_world: &mut crate::World) {
    counter_step(h, t, e, false, sim_world);
}

// The capture distinguishes the absence of a unit from a stale arena key.
fn research_unit(world: &crate::World, unit: Option<crate::ids::UnitId>) -> i32 {
    unit.map_or(-1, |id| world.units().get(id).map_or(0, |u| u.rts.unit_id as i32))
}

/// The player and next epoch stay fixed across research. Their counters
/// come from the live tree on either side of the callbacks.
pub(super) struct ResearchTrace {
    tree: Tree,
    bytes: Bytes,
    player: i32,
    next: i32,
}

impl ResearchTrace {
    pub(super) fn begin(
        tree: Tree,
        store: &TechStore,
        world: &crate::World,
        id: TechnologyId,
        unit: Option<crate::ids::UnitId>,
        next: i32,
    ) -> Self {
        let player = store.tree_fields(tree.0).player_index;
        let mut bytes = Bytes::default();
        bytes.i32(id.raw().into()).i32(research_unit(world, unit).into());
        let mut trace = Self { tree, player, bytes, next };
        trace.append(store);
        trace
    }

    fn append(&mut self, store: &TechStore) {
        let fields = store.tree_fields(self.tree.0);
        self.bytes.0.extend_from_slice(&tree_bytes(fields, self.player).0);
        let sol = fields.epoch(self.next.into()).map_or(-1, |epoch| store.fields(epoch).current_sol);
        self.bytes.i32(sol.into());
    }
}

pub fn research<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    id: TechnologyId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) {
    let owner = h.active_recording();
    let trace = research_with_trace(h, id, unit, owner.as_ref().map(|_| t), sim_world);
    if let Some((owner, mut trace)) = owner.zip(trace) {
        h.read_store(|store, _| trace.append(store), sim_world);
        owner.commit(tag(b"TTRS"), &trace.bytes.0);
    }
}

/// TEPO: `SetEpoch` (`what` 0), `ResearchToEpoch` (1), `SetEpochRange` (2, with `end`), before their walk.
pub fn epochs_record<H: TechHost + ?Sized>(
    h: &mut H,
    _t: Tree,
    change: crate::tech::nodes::EpochChange,
    sim_world: &crate::World,
) {
    let Some(owner) = h.active_recording() else {
        return;
    };
    let mut r = Bytes::default();
    use crate::tech::nodes::EpochChange;
    match change {
        EpochChange::Set(epoch) => {
            r.u32(0).i32(epoch as i64);
        }
        EpochChange::ResearchTo(epoch) => {
            r.u32(1).i32(epoch as i64);
        }
        EpochChange::Range { start, end } => {
            r.u32(2).i32(start as i64).i32(end as i64);
        }
    }
    h.tree_fields(|f| r.0.extend_from_slice(&tree_bytes(f, f.player_index).0), sim_world);
    owner.commit(tag(b"TEPO"), &r.0);
}

/// TRTE: the record of the ResearchToEpoch whose steps were collected: their head, the tree, every epoch.
pub fn research_to_epoch_record<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    epoch: i32,
    local: bool,
    steps: &[[i32; 2]],
    sim_world: &crate::World,
) {
    let Some(owner) = h.active_recording() else {
        return;
    };
    let bytes = h.read_store(|store, _| epoch_record(store, t, epoch, local, steps), sim_world);
    owner.commit(tag(b"TRTE"), &bytes);
}

/// Capture the tree and every epoch from the same post-research generation.
fn epoch_record(store: &TechStore, t: Tree, epoch: i32, local: bool, steps: &[[i32; 2]]) -> Vec<u8> {
    let fields = store.tree_fields(t.0);
    let mut r = Bytes(capture_rec::research_to_epoch_bytes(epoch, fields.epochs().len() as i32, local, steps));
    r.0.extend_from_slice(&tree_bytes(fields, fields.player_index).0);
    for &e in fields.epochs() {
        epoch_state(store, &mut r, t, e);
    }
    r.0
}

/// TNWK / TNMT: the walk's record (its head with the steps taken off, the node's state, the tree's).
#[allow(clippy::too_many_arguments)]
fn walk_record(
    owner: &capture::Recording,
    kind: i32,
    player: i32,
    epoch_count: i32,
    tree: Option<&EeTechTreeFields>,
    node: Option<(&EeTechNodeFields, Option<&EeTechNodeDataFields>, Option<&EeTechTreeFields>)>,
    a: i32,
    b: i32,
    result: i32,
    steps: &[[i32; 2]],
) {
    let mut r = Bytes(capture_rec::capture_walk(
        kind as i32,
        if tree.is_some() { player as i32 } else { -1 },
        a as i32,
        b as i32,
        result as i32,
        steps,
    ));
    if let Some((n, d, nt)) = node {
        r.0.extend_from_slice(&node_bytes(n, d, nt, epoch_count as i32).0);
    }
    if let Some(t) = tree {
        r.0.extend_from_slice(&tree_bytes(t, player as i32).0);
    }
    owner.commit(capture_rec::capture_walk_tag(kind as i32), &r.0);
}

pub(super) struct Walk {
    pub kind: i32,
    pub with_tree: bool,
    pub node: Option<TechNodeId>,
    pub a: i32,
    pub b: i32,
    pub result: i32,
}

/// The host's TNWK walk record (`node` may be empty; the tree's state when `with_tree`).
pub(super) fn walk<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    record: Walk,
    steps: &[[i32; 2]],
    sim_world: &crate::World,
) {
    let Some(owner) = h.active_recording() else {
        return;
    };
    h.read_store(|s, _| walk_in(&owner, s, t, record, steps), sim_world);
}

pub(super) fn walk_in(
    owner: &capture::Recording,
    store: &crate::tech::store::TechStore,
    tree: Tree,
    record: Walk,
    steps: &[[i32; 2]],
) {
    let Walk { kind, a, b, result, with_tree, node } = record;
    let fields = store.tree_fields(tree.0);
    let player = fields.player_index;
    let count = store.epoch_count();
    let tree = with_tree.then_some(fields);
    let node = node.map(|id| (store.fields(id), store.node_data(id).map(|d| &d.fields), Some(fields)));
    walk_record(owner, kind, player, count, tree, node, a, b, result, steps);
}

/// TNMT has no steps or tree trailer. Record the same world and node that
/// supplied the result, even when there is no game host installed.
pub(super) fn node_walk(world: &crate::World, kind: i32, node: Option<TechNodeId>, a: i32, b: i32, result: i32) {
    if !world.shared.recording.active() {
        return;
    }
    let s = world.tech();
    let snapshot = node.map(|id| {
        let n = s.fields(id);
        (n, s.node_data(id).map(|d| &d.fields), n.tree.map(|tree| s.tree_fields(tree)))
    });
    walk_record(&world.shared.recording, kind, -1, s.epochs.count, None, snapshot, a, b, result, &[]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::nodes::tests::World;
    use crate::tech::nodes::TreeRecords;
    use crate::tech::tree;
    #[test]
    fn research_keeps_absent_live_and_stale_units_distinct() {
        let mut world = crate::World::new();
        let mut unit = crate::world::Unit::new(true);
        unit.rts.unit_id = 51;
        let (id, _) = world.units_mut().insert(Box::new(unit), true);
        assert_eq!(research_unit(&world, None), -1);
        assert_eq!(research_unit(&world, Some(id)), 51);
        world.units_mut().remove(id);
        let mut next = crate::world::Unit::new(true);
        next.rts.unit_id = 52;
        let (next_id, _) = world.units_mut().insert(Box::new(next), true);
        assert_eq!(research_unit(&world, Some(id)), 0);
        assert_eq!(research_unit(&world, Some(next_id)), 52);
    }

    // without a capture (tests never set EE_SIM_CAPTURE) each wrapper is its body alone
    #[test]
    fn uncaptured_is_the_body() {
        let sim_world = &mut crate::World::new();
        let mut node = crate::tech::nodes::node_fields_new();
        node.is_available = true;
        let data = EeTechNodeDataFields { id: TechnologyId::new(1000), kind: 3, ..Default::default() };
        let n = crate::tech::store::test_node(node, Some(data), false);
        let tree_id = crate::tech::store::new_tree();
        let t = Tree(tree_id);
        let mut h = World::new(&[]);
        assert_eq!(research_node(&mut h, t, n, None, sim_world), ResearchResult::Researched);
        assert!(h.node_fields(n, sim_world).is_researched);
        let before = h.log.clone();
        epochs_record(&mut h, t, crate::tech::nodes::EpochChange::Range { start: 1, end: 4 }, sim_world);
        research_to_epoch_record(&mut h, t, 1, false, &[], sim_world);
        assert_eq!(h.log, before);
    }

    #[test]
    fn epoch_record_uses_stored_player_and_list_order() {
        let sim_world = &mut crate::World::new();
        let h = World::new(&[]);
        let t = h.tree();
        crate::tech::store::with_tree_mut(t.0, |tree| tree.player_index = 17);
        let steps = [[1, 0], [3, 1]];
        let bytes = h.read_store(|s, _| epoch_record(s, t, 1, true, &steps), sim_world);
        let mut expected = Bytes(capture_rec::research_to_epoch_bytes(1, 3, true, &steps));
        h.tree_fields(|f| expected.0.extend_from_slice(&tree_bytes(f, 17).0), sim_world);
        for e in h.tree_fields(|f| f.epochs().to_vec(), sim_world) {
            let fields = h.node_fields(e, sim_world);
            let data = h.node_data(e, sim_world);
            h.tree_fields(|t| expected.0.extend_from_slice(&node_bytes(&fields, Some(&data), Some(t), 3).0), sim_world);
            expected.i32(fields.required_sol.into()).i32(fields.current_sol.into()).u32(fields.is_counting_sol.into());
        }
        assert_eq!(bytes, expected.0);
    }

    #[test]
    fn recording_a_missing_technology_uses_the_same_wrapped_epoch_as_gameplay() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::tech::nodes::BoundTree;
        use crate::world::game_hooks::WorldStore;
        let mut world = crate::World::new();
        let tree = world.tech_mut().new_tree();
        let fields = world.tech_mut().tree_fields_mut(tree);
        fields.player_index = 3;
        fields.current_epoch = i32::MAX;
        let mut expected = Bytes::default();
        expected.i32(9876).i32(-1);
        for _ in 0..2 {
            expected.0.extend_from_slice(&tree_bytes(fields, 3).0);
            expected.i32(-1);
        }
        let recording = world.shared.recording.clone();
        let bound = BoundTree::resolve(&world, tree).unwrap();
        let owner = WorldStore::new(world);
        owner.update(|sim_world| bound.walk_in(&owner).research(TechnologyId::new(9876), None, sim_world));
        let bytes = recorded_on("missing technology", recording, |_| {
            owner.update(|sim_world| bound.walk_in(&owner).research(TechnologyId::new(9876), None, sim_world))
        });
        assert_eq!(bytes, record_bytes(tag(b"TTRS"), &expected.0));
        assert_eq!(owner.inspect(|w| w.tech().tree_fields(tree).current_epoch), i32::MAX);
    }

    #[test]
    fn counter_prefix_precedes_mutation_and_the_nested_prerequisite_record_commits_first() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::tech::nodes::BoundTree;
        use crate::world::game_hooks::WorldStore;
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = Tree(store.new_tree());
        store.tree_fields_mut(tree.0).player_index = 6;
        let epoch = store.prepare_epoch(tree.0, 0);
        store.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
        store.fields_mut(epoch).required_sol = 1;
        store.fields_mut(epoch).is_counting_sol = true;
        let node = store.prepare_node(epoch);
        store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1000);
        store.lists_mut(epoch).unwrap().nodes.insert(TechnologyId::new(1000), node);
        let mut add = Bytes::default();
        add.u32(0).i32(6);
        epoch_state(store, &mut add, tree, epoch);
        let mut prereq = Bytes::default();
        prereq.i32(6);
        node_state(store, &mut prereq, tree, node);
        prereq.i32(0);
        let recording = world.shared.recording.clone();
        let bound = BoundTree::resolve(&world, tree.0).unwrap();
        let owner = WorldStore::new(world);
        let bytes = recorded_on("counter", recording, |_| {
            let mut walk = bound.walk_in(&owner);
            owner.update(|sim_world| add_sol(&mut walk, tree, epoch, sim_world));
            owner.update(|sim_world| update_availability(&mut walk, tree, epoch, sim_world));
        });
        let mut available = Bytes::default();
        available.u32(1).i32(6);
        owner.inspect(|w| {
            let store = w.tech();
            assert_eq!(store.fields(epoch).current_sol, 1);
            assert!(store.fields(epoch).is_available);
            assert_eq!(store.fields(node).prerequisite_flags, tree::PREREQUISITE_EPOCH);
            epoch_state(store, &mut add, tree, epoch);
            node_state(store, &mut prereq, tree, node);
            epoch_state(store, &mut available, tree, epoch);
            epoch_state(store, &mut available, tree, epoch);
        });
        assert_eq!(
            bytes,
            [
                record_bytes(tag(b"TSOL"), &add.0),
                record_bytes(tag(b"TNPR"), &prereq.0),
                record_bytes(tag(b"TSOL"), &available.0),
            ]
            .concat()
        );
    }

    #[test]
    fn virtual_research_records_the_selected_node_or_epoch_in_original_order() {
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::tech::nodes::BoundTree;
        use crate::world::game_hooks::WorldStore;
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        store.tree_fields_mut(tree).player_index = 2;
        let epoch = store.prepare_epoch(tree, 0);
        store.node_data_mut(epoch).unwrap().fields.id = TechnologyId::new(0);
        let node = store.prepare_node(epoch);
        store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1000);
        store.lists_mut(epoch).unwrap().nodes.insert(TechnologyId::new(1000), node);
        let mut expected = Vec::new();
        // Directing the epoch to research its member nests the member
        // record inside an epoch request carrying the member's ID.
        for (n, request) in [(node, None), (epoch, Some(0)), (node, None), (epoch, Some(1000))] {
            let fields = store.fields(n);
            let data = &store.node_data(n).unwrap().fields;
            let mut state = node_bytes(fields, Some(data), Some(store.tree_fields(tree)), store.epoch_count());
            let mut row = Bytes::default();
            row.u32(u32::from(request.is_some())).i32(2);
            if let Some(id) = request {
                row.i32(id.into());
                state
                    .i32(fields.required_sol.into())
                    .i32(fields.current_sol.into())
                    .u32(u32::from(fields.is_counting_sol));
            }
            row.0.extend_from_slice(&state.0);
            row.i32(ResearchResult::Refused as i64);
            row.0.extend_from_slice(&state.0);
            expected.extend_from_slice(&record_bytes(tag(b"TNRS"), &row.0));
        }
        let recording = world.shared.recording.clone();
        let bound = BoundTree::resolve(&world, tree).unwrap();
        let owner = WorldStore::new(world);
        let bytes = recorded_on("virtual research", recording, |_| {
            for n in [node, epoch] {
                assert_eq!(
                    owner.update(|sim_world| bound.walk_in(&owner).research_node_now(n, sim_world)),
                    ResearchResult::Refused
                );
            }
            let mut walk = bound.walk_in(&owner);
            assert_eq!(
                owner.update(|sim_world| research_epoch(
                    &mut walk,
                    Tree(tree),
                    epoch,
                    TechnologyId::new(1000),
                    None,
                    sim_world
                )),
                ResearchResult::Refused
            );
        });
        assert_eq!(bytes, expected);
    }

    #[test]
    fn epoch_ids_research_as_epochs() {
        let sim_world = &mut crate::World::new();
        let node = crate::tech::nodes::node_fields_new();
        let h = World::new(&[]);
        let data = EeTechNodeDataFields { id: TechnologyId::new(1), ..Default::default() };
        let n = crate::tech::store::test_node(node, Some(data), false);
        assert_eq!(h.read_store(|s, _| ResearchTarget::Virtual.epoch_id(s, n), sim_world), Some(TechnologyId::new(1)));
        let data = EeTechNodeDataFields { id: TechnologyId::new(1001), ..Default::default() };
        let n = crate::tech::store::test_node(node, Some(data), false);
        assert!(h.read_store(|s, _| ResearchTarget::Virtual.epoch_id(s, n), sim_world).is_none());
    }
}

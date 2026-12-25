//! The epochs' walks: the research counter, availability, unlock, research of their nodes and obsolescence.

use super::*;

// ---- an epoch

pub(super) fn counter(f: &EeTechNodeFields) -> EeTechEpochCounter {
    EeTechEpochCounter {
        required: f.required_sol as i32,
        current: f.current_sol as i32,
        counting: f.is_counting_sol,
        available: f.is_available,
        pad: [0; 2],
    }
}

/// Commit the counter and availability together, then release the store before
/// firing the event. An availability refresh also propagates the epoch prerequisite.
pub(in crate::tech) fn update_counter<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    add: bool,
    trace: Option<&mut cap::NodeTrace>,
    sim_world: &mut crate::World,
) {
    let update = h.commit_node(
        |s| {
            if let Some(trace) = trace {
                trace.counter(s, e, add);
            }
            let id = s.node_data(e).expect("a loaded epoch's data").fields.id;
            let before = counter(s.fields(e));
            let tree = state(s, t, s.epoch_count());
            let update =
                if add { tree::add_sol(id, &before, &tree) } else { tree::update_availability(id, &before, &tree) };
            let fields = s.fields_mut(e);
            if add {
                fields.current_sol = update.current;
            }
            let notice = if update.becomes_available {
                fields.is_available = true;
                NodeNotice::Event { event: EVENT_HOOK_EPOCH_AVAILABLE, id, unit: None }
            } else {
                NodeNotice::None
            };
            (update, notice)
        },
        sim_world,
    );
    if update.becomes_available {
        h.refresh(TechRefresh::Group, sim_world);
    }
    if !add && update.considered {
        let (id, nodes) = h
            .read_store(|s, _| (s.node_data(e).expect("a loaded epoch's data").fields.id, s.epoch_nodes(e)), sim_world);
        for n in nodes {
            h.set_prerequisite(n, id, sim_world);
        }
    }
}

/// One more technology counts toward the next epoch.
pub fn epoch_add_sol<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, sim_world: &mut crate::World) {
    update_counter(h, t, e, true, None, sim_world);
}

pub fn epoch_update_availability<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    sim_world: &mut crate::World,
) {
    update_counter(h, t, e, false, None, sim_world);
}

impl store::TechStore {
    /// The epoch walk compares the ID in the data record, which can
    /// differ from the lookup key. Preserve first match in map order.
    pub(super) fn epoch_member(&self, epoch: TechNodeId, id: TechnologyId) -> Option<TechNodeId> {
        self.lists(epoch)?
            .nodes
            .values()
            .copied()
            .find(|&n| self.node_data(n).expect("loaded technology").fields.id == id)
    }

    pub(super) fn epoch_for(&self, tree: TechTreeId, id: TechnologyId) -> Option<TechNodeId> {
        self.tree_fields(tree).epoch(self.epoch_of(id).into())
    }
}

/// `EETechTreeEpoch::MakeObsolete`: a node of the epoch, or the epoch itself while it is still ahead.
pub fn epoch_make_obsolete<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: TechnologyId,
    sim_world: &mut crate::World,
) {
    enum Change {
        Node(Option<TechNodeId>),
        Epoch,
        Nothing,
    }
    h.walk_begin();
    let change = h.commit_node(
        |s| {
            let d = &s.node_data(e).expect("loaded epoch").fields;
            match tree::epoch_make_obsolete(d.id, id, s.fields(e).is_obsolete, s.tree_fields(t.0).current_epoch) {
                EeTechMakeObsolete::Node => (Change::Node(s.epoch_member(e, id)), NodeNotice::None),
                EeTechMakeObsolete::Epoch => {
                    let event = d.obsolete_event;
                    s.fields_mut(e).is_obsolete = true;
                    (Change::Epoch, NodeNotice::Event { event, id, unit: None })
                }
                EeTechMakeObsolete::Nothing => (Change::Nothing, NodeNotice::None),
            }
        },
        sim_world,
    );
    let action = match change {
        Change::Node(None) => 0,
        Change::Node(Some(node)) => {
            node_set_obsolete(h, node, true, sim_world);
            1
        }
        Change::Epoch => {
            h.refresh(TechRefresh::Group, sim_world);
            2
        }
        Change::Nothing => 3,
    };
    h.walk(4, true, Some(e), id.raw(), 0, action, sim_world);
}

enum EpochPass {
    Obsolete(Tree),
    Unlock(Tree),
    ResearchAll { all_nodes: bool },
    ResearchKind { kind: EETechKind, epoch_only: bool },
}

enum MemberAction {
    Obsolete,
    MakeAvailable,
    SetPrerequisite,
    Research,
}

impl MemberAction {
    fn trace(&self) -> i32 {
        match self {
            Self::Obsolete | Self::Research => 1,
            Self::MakeAvailable => EeTechUnlockAction::MakeAvailable as i32,
            Self::SetPrerequisite => EeTechUnlockAction::SetPrerequisite as i32,
        }
    }
}

impl EpochPass {
    fn action(
        &self,
        s: &store::TechStore,
        n: TechNodeId,
        d: &EeTechNodeDataFields,
        epoch: i32,
    ) -> Option<MemberAction> {
        match *self {
            Self::Obsolete(_) => {
                let f = s.fields(n);
                tree::node_is_outdated(f.is_obsolete, f.obsolete_epoch, epoch).then_some(MemberAction::Obsolete)
            }
            Self::Unlock(t) => {
                match tree::unlock_action(&view(s, n), &state(s, t, s.epoch_count()), d.available_with_epoch) {
                    EeTechUnlockAction::Nothing => None,
                    EeTechUnlockAction::MakeAvailable => Some(MemberAction::MakeAvailable),
                    EeTechUnlockAction::SetPrerequisite => Some(MemberAction::SetPrerequisite),
                }
            }
            Self::ResearchAll { all_nodes } => {
                tree::research_all_takes(d.researched_with_epoch, all_nodes).then_some(MemberAction::Research)
            }
            Self::ResearchKind { kind, epoch_only } => {
                tree::research_kind_takes(d.kind(), kind, epoch_only, d.researched_with_epoch)
                    .then_some(MemberAction::Research)
            }
        }
    }

    /// Freeze the member order and the walk's epoch on first entry. Read
    /// through skipped members in one borrow, stopping at every action that
    /// can change eligibility or start a nested capture walk.
    fn run<H: TechHost + ?Sized>(self, h: &mut H, e: TechNodeId, sim_world: &mut crate::World) -> i32 {
        let mut remaining = None;
        let mut skipped = Vec::new();
        let mut epoch = 0;
        loop {
            let next = h.read_store(
                |s, _| {
                    let nodes = remaining.get_or_insert_with(|| {
                        epoch = match self {
                            Self::Obsolete(t) => s.tree_fields(t.0).current_epoch,
                            Self::Unlock(_) => s.node_data(e).expect("loaded epoch").fields.id.raw(),
                            Self::ResearchAll { .. } | Self::ResearchKind { .. } => 0,
                        };
                        s.epoch_nodes(e).into_iter()
                    });
                    for n in nodes {
                        let d = &s.node_data(n).expect("loaded technology").fields;
                        if let Some(action) = self.action(s, n, d, epoch) {
                            return Some((n, d.id, action));
                        }
                        skipped.push(d.id);
                    }
                    None
                },
                sim_world,
            );
            for id in skipped.drain(..) {
                h.walk_step(id, 0);
            }
            let Some((n, id, action)) = next else { break };
            h.walk_step(id, action.trace());
            match action {
                MemberAction::Obsolete => node_set_obsolete(h, n, true, sim_world),
                MemberAction::MakeAvailable => node_make_available(h, n, sim_world),
                MemberAction::SetPrerequisite => h.set_prerequisite(n, TechnologyId::of_epoch(epoch), sim_world),
                MemberAction::Research => {
                    h.research_node(n, None, sim_world);
                }
            }
            if remaining.as_ref().is_some_and(|nodes| nodes.as_slice().is_empty()) {
                break;
            }
        }
        epoch
    }
}

/// `EETechTreeEpoch::ObsoleteOutdatedNodes`: the nodes past their obsolete epoch become obsolete.
pub fn epoch_obsolete_outdated<H: TechHost + ?Sized>(h: &mut H, _t: Tree, e: TechNodeId, sim_world: &mut crate::World) {
    let t = h.tree();
    h.walk_begin();
    let epoch = EpochPass::Obsolete(t).run(h, e, sim_world);
    h.walk(3, true, Some(e), epoch, 0, 0, sim_world);
}

/// `EETechTreeEpoch::Unlock`: available with its count complete; its nodes available or given the epoch.
pub fn epoch_unlock<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, sim_world: &mut crate::World) {
    h.walk_begin();
    h.commit_node(
        |s| {
            let f = s.fields_mut(e);
            f.is_obsolete = false;
            f.current_sol = f.required_sol;
            f.is_available = true;
            ((), NodeNotice::Refresh(TechRefresh::Group))
        },
        sim_world,
    );
    let id = EpochPass::Unlock(t).run(h, e, sim_world);
    h.walk(0, true, Some(e), id, 0, 0, sim_world);
}

/// `EETechTreeEpoch::ResearchSelf`: available, then researched.
pub fn epoch_research_self<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId, sim_world: &mut crate::World) {
    let id = h.write_store(
        |s| {
            s.fields_mut(e).is_available = true;
            s.node_data(e).expect("loaded epoch").fields.id
        },
        sim_world,
    );
    h.research_epoch(e, id, None, sim_world);
}

/// `EETechTreeEpoch::ResearchAll`: the epoch, then its nodes researched with it (every node when asked).
pub fn epoch_research_all<H: TechHost + ?Sized>(
    h: &mut H,
    e: TechNodeId,
    all_nodes: bool,
    sim_world: &mut crate::World,
) {
    h.walk_begin();
    epoch_research_self(h, e, sim_world);
    EpochPass::ResearchAll { all_nodes }.run(h, e, sim_world);
    let epoch_id = h.node_id(e, sim_world);
    h.walk(1, true, Some(e), epoch_id.raw(), i32::from(all_nodes), 0, sim_world);
}

/// `EETechTreeEpoch::ResearchKind`: the epoch's nodes of one kind (only those researched with it when asked).
pub fn epoch_research_kind<H: TechHost + ?Sized>(
    h: &mut H,
    e: TechNodeId,
    kind: EETechKind,
    epoch_only: bool,
    sim_world: &mut crate::World,
) {
    h.walk_begin();
    EpochPass::ResearchKind { kind, epoch_only }.run(h, e, sim_world);
    h.walk(2, true, Some(e), kind as i32, i32::from(epoch_only), 0, sim_world);
}

/// `EETechTreeEpoch::Research`'s body: a node of the epoch (9 without one) or the epoch itself (its nodes get the
/// epoch, its event, the tree's epoch, the outdated nodes obsolete, the interface, the player).
pub fn epoch_research<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: TechnologyId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    apply_research(h, t, e, ResearchTarget::Epoch(id), unit, None, sim_world)
}

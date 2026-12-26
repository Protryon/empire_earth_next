//! The tree's walks: research, the epochs it reaches and may reach, and its checksum.

use super::*;

// ---- the tree

/// `EETechTree::ObsoleteOutdatedNodes`: every epoch up to the current one.
pub fn tree_obsolete_outdated<H: TechHost + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) {
    let mut i = 0;
    while let Some(e) =
        h.tree_fields(|f| (i <= f.current_epoch).then(|| f.epoch(i.into()).expect("an epoch on the list")), sim_world)
    {
        epoch_obsolete_outdated(h, t, e, sim_world);
        i += 1;
    }
}

/// `EETechTree::MakeObsolete`: in the id's epoch.
pub fn tree_make_obsolete<H: TechHost + ?Sized>(h: &mut H, t: Tree, id: TechnologyId, sim_world: &mut crate::World) {
    if let Some(e) = h.read_store(|s, _| s.epoch_for(t.0, id), sim_world) {
        epoch_make_obsolete(h, t, e, id, sim_world);
    }
}

/// `EETechTree::SetPrerequisite`: the id's node in its epoch gets the prerequisite.
pub fn tree_set_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    id: TechnologyId,
    prerequisite: TechnologyId,
    sim_world: &mut crate::World,
) {
    let tree = h.tree();
    if let Some(n) = h.read_store(|s, _| s.epoch_member(s.epoch_for(tree.0, id)?, id), sim_world) {
        h.set_prerequisite(n, prerequisite, sim_world);
    }
}

/// `EETechTree::Research`'s body: in the id's epoch; an epoch updates statistics series 0xc, a node counting toward
/// the next epoch adds to its count.
pub fn tree_research<H: TechHost + ?Sized>(
    h: &mut H,
    _t: Tree,
    id: TechnologyId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) {
    let _ = research_with_trace(h, id, unit, None, sim_world);
}

pub(in crate::tech) fn research_with_trace<H: TechHost + ?Sized>(
    h: &mut H,
    id: TechnologyId,
    unit: Option<crate::ids::UnitId>,
    trace_tree: Option<Tree>,
    sim_world: &mut crate::World,
) -> Option<cap::ResearchTrace> {
    let tree = h.tree();
    // The next epoch is fixed before research. Its contents and the technology's
    // contribution are read after any scenario events have run.
    let (epoch, next, trace) = h.read_store(
        |s, world| {
            let fields = s.tree_fields(tree.0);
            let next = fields.current_epoch.wrapping_add(1);
            let trace = trace_tree.map(|t| cap::ResearchTrace::begin(t, s, world, id, unit, next));
            (fields.epoch(s.epoch_of(id).into()), next, trace)
        },
        sim_world,
    );
    let Some(epoch) = epoch else {
        return trace;
    };
    let result = h.research_epoch(epoch, id, unit, sim_world);
    if result == ResearchResult::Refused {
        return trace;
    }
    // Decide the contribution and record epoch statistics in the same generation.
    // A SOL update can trigger events and runs after the commit.
    let counter = h.commit_node(
        |s| {
            let counts = if !s.is_epoch_id(id) {
                s.tree_get(tree.0, id)
                    .map(|node| s.node_data(node).expect("loaded technology").fields.counts_toward_epoch)
            } else {
                None
            };
            let fields = s.tree_fields(tree.0);
            let after =
                tree::tree_research_after(id, result, s.epoch_count(), counts, next, fields.epochs().len() as i32);
            match after {
                tree::EeTechTreeResearchAfter::EpochStatistics => {
                    (None, NodeNotice::EpochStatistic(EpochProgress::Researched))
                }
                tree::EeTechTreeResearchAfter::CountTowardNextEpoch => {
                    (Some(fields.epoch(next.into()).expect("an epoch on the list")), NodeNotice::None)
                }
                tree::EeTechTreeResearchAfter::Nothing => (None, NodeNotice::None),
            }
        },
        sim_world,
    );
    if let Some(counter) = counter {
        h.add_sol(counter, sim_world);
    }
    trace
}

/// `EETechTree::ResearchToEpoch`: every epoch up to `epoch` unlocked and researched with events off, its kind-7
/// nodes, the epoch's name for the local player.
pub fn tree_research_to_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, epoch: i32, sim_world: &mut crate::World) {
    h.capture_epochs(EpochChange::ResearchTo(epoch), sim_world);
    let walk = h.begin_epoch_steps(epoch, sim_world);
    for step in tree::research_to_epoch_steps(epoch, walk.slots, walk.local) {
        let e = h.epoch(step.epoch, sim_world);
        h.epoch_step(step.step as i32, step.epoch);
        match step.step {
            tree::EeTechEpochStepKind::Unlock => epoch_unlock(h, t, e, sim_world),
            tree::EeTechEpochStepKind::ResearchAll => epoch_research_all(h, e, false, sim_world),
            tree::EeTechEpochStepKind::ResearchSelf => epoch_research_self(h, e, sim_world),
            tree::EeTechEpochStepKind::ResearchKind7 => {
                epoch_research_kind(h, e, EETechKind::kTechKindUpgrade, true, sim_world)
            }
            tree::EeTechEpochStepKind::ShowName => {
                h.commit_node(
                    |s| {
                        let epoch_id = s.node_data(e).expect("loaded epoch").fields.id;
                        ((), NodeNotice::Refresh(TechRefresh::Title(epoch_id.raw())))
                    },
                    sim_world,
                );
            }
        }
    }
    h.capture_research(epoch, walk, sim_world);
}

/// `EETechTree::SetEpoch`: forward only, statistics series 0xc, research up to it.
pub fn tree_set_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, epoch: i32, sim_world: &mut crate::World) {
    h.capture_epochs(EpochChange::Set(epoch), sim_world);
    h.walk_begin();
    let changed = h.progress(EpochProgress::Set(epoch), sim_world);
    if changed {
        tree_research_to_epoch(h, t, epoch, sim_world);
    }
    h.walk(TechVisit::SetEpoch { epoch, changed }, sim_world);
}

/// `EETechTree::AdvanceEpoch`: the next epoch unless past the end.
pub fn tree_advance_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) {
    h.walk_begin();
    let view = tree_view(h, sim_world);
    finish_advance(h, t, view, sim_world);
}

pub(super) fn finish_advance<H: TechHost + ?Sized>(h: &mut H, t: Tree, v: TreeView, sim_world: &mut crate::World) {
    let advance = tree::advance_epoch(v.current, v.end);
    if let Some(epoch) = advance {
        tree_set_epoch(h, t, epoch, sim_world);
    }
    h.walk(
        TechVisit::AdvanceEpoch {
            next: v.current.wrapping_add(1),
            end: tree_view(h, sim_world).end,
            advanced: advance.is_some(),
        },
        sim_world,
    );
}

/// `EETechTree::SetEpochRange`: the range, research up to its start.
pub fn tree_set_epoch_range<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    start: i32,
    end: i32,
    sim_world: &mut crate::World,
) {
    h.capture_epochs(EpochChange::Range { start, end }, sim_world);
    h.update_tree(
        |f| {
            f.start_epoch = start;
            f.end_epoch = end;
        },
        sim_world,
    );
    tree_research_to_epoch(h, t, start, sim_world);
}

/// `EETechTree::ResetEpochRange`: the range and the current epoch, no research.
pub fn tree_reset_epoch_range<H: TechHost + ?Sized>(
    h: &mut H,
    _t: Tree,
    start: i32,
    end: i32,
    sim_world: &mut crate::World,
) {
    h.progress(EpochProgress::Reset { start, end }, sim_world);
}

/// `EETechTree::SetNodeAvailable`: only without a research delay.
pub fn tree_set_node_available<H: TechHost + ?Sized>(
    h: &mut H,
    id: TechnologyId,
    value: bool,
    sim_world: &mut crate::World,
) {
    h.walk_begin();
    let tree = h.tree();
    let change = h.write_store(
        |s| {
            let Some(n) = s.tree_get(tree.0, id) else { return AvailabilityChange::Missing };
            let fields = s.fields_mut(n);
            if tree::node_availability_settable(fields.research_delay) {
                fields.is_available = value;
                AvailabilityChange::Set(n)
            } else {
                AvailabilityChange::Delayed(n)
            }
        },
        sim_world,
    );
    h.walk(TechVisit::SetAvailable { id, value, change }, sim_world);
}

/// Keep verification out of the store borrow. Every unresolved id still
/// contributes the previous state with its own position and weight.
#[derive(Default)]
pub struct TreeChecksum {
    pub(super) sum: u32,
    pub(super) missing: usize,
}

impl TreeChecksum {
    pub fn verified(self) -> u32 {
        for _ in 0..self.missing {
            ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", 512, "false");
        }
        self.sum
    }
}

impl store::TechStore {
    /// Visit node records in epoch/map order, then the epochs themselves.
    /// The file uses the IDs recorded on the nodes, not their map keys.
    /// The ids of a tree's technologies, then of its epochs.
    pub(crate) fn tree_ids(&self, tree: TechTreeId) -> impl Iterator<Item = TechnologyId> + '_ {
        let epochs = self.tree_fields(tree).epochs();
        let nodes = epochs.iter().filter_map(move |&e| self.lists(e)).flat_map(|l| l.nodes.values());
        nodes.chain(epochs).map(move |&record| self.node_data(record).expect("loaded technology").fields.id)
    }

    pub(super) fn id_state(&self, tree: TechTreeId, id: TechnologyId) -> Option<(bool, bool, bool)> {
        let n = self.tree_get(tree, id)?;
        let fields = self.fields(n);
        Some((fields.is_researched, obsolete_in(self, Tree(tree), n, self.epochs.count), fields.scen_editor_obsoleted))
    }

    /// Resolve each data ID through the catalog just as saved-state reads do.
    pub fn tree_checksum(&self, tree: TechTreeId) -> TreeChecksum {
        let mut last = (false, false);
        let mut missing = 0;
        let entries = self.tree_ids(tree).map(|id| {
            if let Some((researched, obsolete, _)) = self.id_state(tree, id) {
                last = (researched, obsolete);
            } else {
                missing += 1;
            }
            tree::EeTechChecksumEntry { id, researched: last.0, obsolete: last.1, pad: [0; 2] }
        });
        TreeChecksum { sum: tree::checksum_entries(entries), missing }
    }
}

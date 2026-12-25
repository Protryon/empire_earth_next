//! The tech tree's state as Rust records and its walks over them (RUST_PLAN R5b.2/R5b.4, the twenty-ninth round of
//! the world lane).
//!
//! The records:
//! - [`EeTechNodeFields`]: `RTSTechTreeNode`'s, `EETechTreeNode`'s and `EETechTreeEpoch`'s plain members (an epoch is
//!   a node; a node's epoch counters stay 0);
//! - [`EeTechNodeDataFields`]: `RTSTechTreeNodeData`'s plain members (without the class cost tables and the unit class
//!   list);
//! - [`EeTechTreeFields`]: `EETechTree`'s plain members and the saved game's research lists (Rust-owned, behind
//!   `saved`).
//!
//! The walks are the C++ bodies in their order: a node's prerequisite, research, availability, obsolescence and
//! editor flag; an epoch's research counter, availability, unlock, research of its nodes, obsolescence; the tree's
//! research, epochs, saved game (`Load`/`Save` and the applied state) and checksum.
//! Epochs, nodes and capture data stay in the simulation. Each game operation runs after
//! releasing the store borrow, so research and media callbacks can reenter the tree.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod class_effects;
mod epochs;
mod game_walk;
mod records;
mod saved;
mod trees;

use crate::ids::TechnologyId;
use crate::ids::{CalamityId, ClassId};
use crate::ids::{PlayerHandle, TechDataId, TechNodeId, TechTreeId};
use crate::tech::store;
use crate::tech::tree::{
    self, EeTechEpochCounter, EeTechMakeObsolete, EeTechNode, EeTechTreeState, EeTechUnlockAction, ResearchResult,
};
use crate::tech_tree_ids::{EETechEffectKind, EETechKind};
#[cfg(not(test))]
use crate::units::player_stats::Statistic;
use ee_data::mod_events::{ScriptValue, SimEvent};

pub(crate) use class_effects::build_class_info;
pub use class_effects::UnitClassInfo;
#[cfg(test)]
use class_effects::{apply_class_effects, class_effects};
use class_effects::{later_effects, UnitClassTable};
pub(super) use epochs::update_counter;
pub use epochs::{
    epoch_add_sol, epoch_make_obsolete, epoch_obsolete_outdated, epoch_research, epoch_research_all,
    epoch_research_kind, epoch_research_self, epoch_unlock, epoch_update_availability,
};
pub use game_walk::TreeWalk;
use game_walk::{Archive, TreeMutation};
pub use records::{fill_data, fill_epoch, fill_node, node_fields_new, EeTechTreeRecord};
pub use saved::{tree_apply_saved_research, tree_apply_saved_state, tree_load, tree_save};
use trees::finish_advance;
pub(super) use trees::research_with_trace;
pub use trees::{
    tree_advance_epoch, tree_make_obsolete, tree_obsolete_outdated, tree_research, tree_research_to_epoch,
    tree_reset_epoch_range, tree_set_epoch, tree_set_epoch_range, tree_set_node_available, tree_set_prerequisite,
    TreeChecksum,
};

/// `RTSTechTreeNodeData`'s plain members (ee/EEPlayer.h), copied from the tech tree file's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechNodeDataFields {
    /// the costs by resource (`Load` zeroes all seven, then copies five)
    pub costs: [i32; 7],
    pub cost_resource: i32,
    pub required_statistic: i32,
    /// past the end of the unit classes (`GetUnitClass`)
    pub default_unit_class: Option<ClassId>,
    /// the calamity that it casts (the cast-calamity goal)
    pub calamity: Option<CalamityId>,
    /// an [`EETechKind`]'s number ([`Self::kind`])
    pub kind: i32,
    /// an epoch's: its position; a node's: from 1000
    pub id: TechnologyId,
    pub researched_event: i32,
    pub obsolete_event: i32,
    pub build_time: i32,
    /// 0 for none: the first epoch, which every player has.
    pub prerequisites: [TechnologyId; 4],
    /// what it builds; `None` for a -1 in the table. A node that builds nothing may hold a 0, which no row has.
    pub unit_class: Option<ClassId>,
    pub required_statistic_value: i32,
    pub name_id: i32,
    pub hot_key: i32,
    pub makes_unit: bool,
    pub counts_toward_epoch: bool,
    pub show_in_editor: bool,
    pub obsoleted_by_default: bool,
    pub available_with_epoch: bool,
    pub researched_with_epoch: bool,
}

impl EeTechNodeDataFields {
    /// What the technology is; `None` for a number that names no kind.
    pub fn kind(&self) -> Option<EETechKind> {
        EETechKind::from_id(self.kind as u32)
    }
}

/// A node's and an epoch's members (made and freed in tree_objects.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechNodeFields {
    pub is_researched: bool,
    /// the flag (`GetIsObsolete` adds the obsolete epoch for a node)
    pub is_obsolete: bool,
    pub is_available: bool,
    /// 1 the epoch, 2/4/8/0x10 the four prerequisites (never set for an epoch)
    pub prerequisite_flags: u8,
    pub is_allowed: bool,
    pub scen_editor_obsoleted: bool,
    /// an epoch's: off between a saved game's load and its applied state
    pub is_counting_sol: bool,
    /// the epoch it belongs to
    pub epoch: i32,
    pub obsolete_epoch: i32,
    /// `ResearchNode` counts it down
    pub research_delay: i32,
    // an epoch's
    pub required_sol: i32,
    pub first_node_id: i32,
    pub current_sol: i32,
    pub next_epoch: i32,
    /// the title string (epochs.yaml; 0: 30145 + the epoch)
    pub title_id: i32,
    /// the node data (shared by a tree's copies; made by the load, freed by `Unload`)
    pub data: Option<TechDataId>,
    /// the tree it belongs to
    pub tree: Option<crate::ids::TechTreeId>,
    /// `EEButtonObject::Get` of the record's button
    pub button: Option<crate::ids::ButtonHandle>,
}

/// The saved game's lists of a tree (`EETechTree`'s `mResearchedIDs`, `mObsoleteIDs`, `mScenEditorObsoletedIDs`,
/// `mSavedSOLs`), applied by `ApplySavedState`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeTechTreeSaved {
    pub researched: Vec<TechnologyId>,
    pub obsolete: Vec<TechnologyId>,
    pub editor_obsoleted: Vec<TechnologyId>,
    /// each epoch's `{id, current_sol}` as read
    pub sols: Vec<(TechnologyId, i32)>,
}

/// `EETechTree`'s plain members.
#[derive(Debug, Default)]
pub struct EeTechTreeFields {
    pub current_epoch: i32,
    pub start_epoch: i32,
    pub end_epoch: i32,
    pub epochs_before_wonders: i32,
    pub media_id: i32,
    /// the epoch name the interface shows (a string id)
    pub epoch_name_id: i32,
    pub is_loaded: bool,
    /// the saved game's lists (None until a load; pointer-sized, None when zeroed)
    pub saved: Option<Box<EeTechTreeSaved>>,
    /// the player's index (`SetPlayerIndex`; the original RTSTechTree's +0x04)
    pub player_index: i32,
    /// the player (`SetPlayer`; null: `GetPlayer` finds it by index)
    pub player: Option<PlayerHandle>,
    /// the epochs, one per epoch of the tech tree file (ids into the world's tech store; None before the first;
    /// pointer-sized, None when zeroed: `gTechTree`'s storage)
    pub epochs: Option<Box<Vec<TechNodeId>>>,
}

/// The event hooks the walks fire (`kEventHookTechResearched`, `kEventHookEpochAvailable`, ee/EEEvent.h).
pub const EVENT_HOOK_TECH_RESEARCHED: i32 = -0x7d1;
pub const EVENT_HOOK_EPOCH_AVAILABLE: i32 = -0x7d2;

const OK: i32 = 0;

use crate::tech::nodes_capture as cap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpochChange {
    Set(i32),
    ResearchTo(i32),
    Range { start: i32, end: i32 },
}

/// What completion of this step means for the local tech UI.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TechRefresh {
    Prerequisite,
    Group,
    CurrentEpoch,
    Title(i32),
}

impl TechRefresh {
    fn apply(self, world: &mut crate::World, tree: TechTreeId) {
        if let Self::Title(id) = self {
            world.show_epoch_name(tree, id);
            return;
        }
        #[cfg(not(test))]
        if self == Self::Prerequisite {
            let player = crate::tech::tree_objects::tree_owner_in(world, tree);
            crate::units::player_stats::series(player, Statistic::ResearchAvailable).raise_in(world, 1);
        }
        world.update_tech_interface(tree, self == Self::CurrentEpoch);
    }
}

/// Research increments the series. Explicit epoch changes replace its value.
#[derive(Clone, Copy)]
pub enum EpochProgress {
    Researched,
    Set(i32),
    Reset { start: i32, end: i32 },
}
impl EpochProgress {
    fn apply(self, tree: &mut EeTechTreeFields) -> bool {
        match self {
            Self::Researched => (),
            Self::Set(epoch) => {
                if !tree::set_epoch_allowed(epoch, tree.epochs().len() as i32, tree.current_epoch) {
                    return false;
                }
                tree.current_epoch = epoch;
            }
            Self::Reset { start, end } => {
                tree.start_epoch = start;
                tree.end_epoch = end;
                tree.current_epoch = start;
            }
        }
        true
    }
}

pub trait TechFile {
    fn read_long(&mut self, value: &mut i32, sim_world: &crate::World) -> i32;
    fn read_bool(&mut self, value: &mut bool, sim_world: &crate::World) -> i32;
    fn write_long(&mut self, value: i32, sim_world: &crate::World) -> i32;
    fn write_bool(&mut self, value: bool, sim_world: &crate::World) -> i32;
}

/// Node lookup shared by the archive and the simulation walk.
pub trait TreeRecords {
    fn tree(&self) -> Tree;
    fn verify_failed(&mut self, line: i32, sim_world: &mut crate::World);
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, sim_world: &crate::World) -> R;
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, sim_world: &mut crate::World) -> R;
    fn node_fields(&self, n: TechNodeId, sim_world: &crate::World) -> EeTechNodeFields {
        self.read_store(|s, _| *s.fields(n), sim_world)
    }
    #[cfg(test)]
    fn update_node<R>(
        &mut self,
        n: TechNodeId,
        f: impl FnOnce(&mut EeTechNodeFields) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        self.write_store(|s| f(s.fields_mut(n)), sim_world)
    }
    fn node_data(&self, n: TechNodeId, sim_world: &crate::World) -> EeTechNodeDataFields {
        self.read_store(|s, _| s.node_data(n).expect("a loaded tech node's data").fields, sim_world)
    }
    fn node_id(&self, n: TechNodeId, sim_world: &crate::World) -> TechnologyId {
        self.node_data(n, sim_world).id
    }
    fn tree_fields<R>(&self, f: impl FnOnce(&EeTechTreeFields) -> R, sim_world: &crate::World) -> R {
        let id = self.tree().0;
        self.read_store(|s, _| f(s.tree_fields(id)), sim_world)
    }
    fn update_tree<R>(&mut self, f: impl FnOnce(&mut EeTechTreeFields) -> R, sim_world: &mut crate::World) -> R {
        let id = self.tree().0;
        self.write_store(|s| f(s.tree_fields_mut(id)), sim_world)
    }
    fn epochs(&mut self, sim_world: &crate::World) -> i32 {
        self.tree_fields(|t| t.epochs().len() as i32, sim_world)
    }
    fn epoch(&mut self, index: i32, sim_world: &crate::World) -> TechNodeId {
        self.tree_fields(|t| t.epoch(index.into()).expect("an epoch on the list"), sim_world)
    }
    #[cfg(test)]
    fn node(&mut self, id: TechnologyId, sim_world: &crate::World) -> Option<TechNodeId> {
        let tree = self.tree().0;
        self.read_store(|s, _| s.tree_get(tree, id), sim_world)
    }
}

/// Keep the event gate closed through the capture write, including nested
/// research walks. Resolve each epoch itself after preceding callbacks.
pub struct EpochWalk {
    _suppression: crate::scenario::event::EventSuppression,
    slots: i32,
    local: bool,
}

/// Immediate result of editing a node. Snapshot the first event slot or
/// publish the refresh while the edit still owns the tree generation.
pub enum NodeNotice {
    None,
    Event { event: i32, id: TechnologyId, unit: Option<crate::ids::UnitId> },
    Refresh(TechRefresh),
    EpochStatistic(EpochProgress),
}

pub trait TechHost: TreeRecords {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>>;
    fn research_node(
        &mut self,
        n: TechNodeId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult;
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: TechnologyId,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> ResearchResult;
    fn set_prerequisite(&mut self, n: TechNodeId, id: TechnologyId, sim_world: &mut crate::World);
    /// What the player's civilization looks like in the epoch it has reached (`traits`).
    fn show_epoch(&mut self, _epoch: i32, _sim_world: &mut crate::World) {}
    fn add_sol(&mut self, e: TechNodeId, sim_world: &mut crate::World);
    fn update_availability(&mut self, e: TechNodeId, sim_world: &mut crate::World);
    fn walk_begin(&mut self);
    fn walk_step(&mut self, id: TechnologyId, action: i32);
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        kind: i32,
        with_tree: bool,
        node: Option<TechNodeId>,
        a: i32,
        b: i32,
        result: i32,
        sim_world: &crate::World,
    );
    fn capture_epochs(&mut self, change: EpochChange, sim_world: &crate::World);
    /// Suppress event execution only for the duration of this epoch walk.
    fn begin_epoch_steps(&mut self, epoch: i32, sim_world: &crate::World) -> EpochWalk;
    fn epoch_step(&mut self, step: i32, epoch: i32);
    fn capture_research(&mut self, epoch: i32, walk: EpochWalk, sim_world: &crate::World);
    fn commit_node<R>(
        &mut self,
        change: impl FnOnce(&mut store::TechStore) -> (R, NodeNotice),
        sim_world: &mut crate::World,
    ) -> R;
    fn refresh(&mut self, change: TechRefresh, sim_world: &mut crate::World);
    /// Refresh the interface, notify the player, then count down the
    /// technology's live delay after any reentrant notifications.
    fn finish_research(&mut self, id: TechnologyId, node: Option<TechNodeId>, sim_world: &mut crate::World);
    fn progress(&mut self, change: EpochProgress, sim_world: &mut crate::World) -> bool {
        let tree = self.tree();
        self.commit_node(
            |s| {
                if change.apply(s.tree_fields_mut(tree.0)) {
                    (true, NodeNotice::EpochStatistic(change))
                } else {
                    (false, NodeNotice::None)
                }
            },
            sim_world,
        )
    }
    /// Refresh the interface after a node's obsolete event.
    fn finish_obsolete(&mut self, sim_world: &mut crate::World);
}

/// The tree's id in the world's tech store.
#[derive(Clone, Copy)]
pub struct Tree(pub TechTreeId);

#[derive(Clone, Copy)]
struct TreeView {
    current: i32,
    start: i32,
    end: i32,
    before_wonders: i32,
}

impl TreeView {
    fn of(t: &EeTechTreeFields) -> Self {
        Self {
            current: t.current_epoch as i32,
            start: t.start_epoch as i32,
            end: t.end_epoch as i32,
            before_wonders: t.epochs_before_wonders as i32,
        }
    }
}

fn tree_view<H: TreeRecords + ?Sized>(h: &H, sim_world: &crate::World) -> TreeView {
    h.tree_fields(TreeView::of, sim_world)
}

fn tree_saved<H: TreeRecords + ?Sized>(h: &mut H, f: impl FnOnce(&mut EeTechTreeSaved), sim_world: &mut crate::World) {
    h.update_tree(|t| f(t.saved.get_or_insert_with(Box::default)), sim_world)
}

fn state(s: &store::TechStore, t: Tree, epoch_count: i32) -> EeTechTreeState {
    let v = s.tree_fields(t.0);
    EeTechTreeState {
        current_epoch: v.current_epoch as i32,
        start_epoch: v.start_epoch as i32,
        end_epoch: v.end_epoch as i32,
        epochs_before_wonders: v.epochs_before_wonders as i32,
        epoch_count,
    }
}

/// The decision view of tree.rs from the records.
fn view(s: &store::TechStore, n: TechNodeId) -> EeTechNode {
    let f = s.fields(n);
    let d = &s.node_data(n).expect("a loaded tech node's data").fields;
    EeTechNode {
        id: d.id,
        kind: d.kind(),
        epoch: f.epoch as i32,
        obsolete_epoch: f.obsolete_epoch as i32,
        research_delay: f.research_delay as i32,
        prerequisites: d.prerequisites,
        prerequisite_flags: f.prerequisite_flags,
        researched: f.is_researched,
        obsolete: f.is_obsolete,
        available: f.is_available,
        editor_obsoleted: f.scen_editor_obsoleted,
        makes_unit: d.makes_unit,
        counts_toward_epoch: d.counts_toward_epoch,
        pad: 0,
    }
}

// ---- a node

/// The virtual `GetIsAvailable`: an epoch's (available, not obsolete by flag, not researched) or a node's.
pub(super) fn available_in(s: &store::TechStore, t: Tree, n: TechNodeId, count: i32) -> bool {
    available_view(s, t, view(s, n), count)
}

fn available_view(s: &store::TechStore, t: Tree, node: EeTechNode, count: i32) -> bool {
    if tree::is_epoch_id(node.id, count) {
        tree::epoch_is_available(&node)
    } else {
        tree::node_is_available(&node, &state(s, t, count))
    }
}

impl crate::World {
    /// Those of a technology's prerequisites that its player has researched.
    #[cfg(not(test))]
    pub(crate) fn researched_prerequisites(&self, tree: TechTreeId, node: TechNodeId) -> Vec<TechnologyId> {
        let store = self.tech();
        let listed = store.node_data(node).map_or_else(Default::default, |d| d.fields.prerequisites);
        let researched = |id: &TechnologyId| store.tree_get(tree, *id).is_some_and(|n| store.fields(n).is_researched);
        listed.into_iter().filter(|&id| id != TechnologyId::of_epoch(0)).filter(researched).collect()
    }

    /// Whether a player can research the technology now, by the rules or because a mod lifted its age.
    pub fn tech_available(&self, node: TechNodeId) -> bool {
        self.tech().is_available(node) || self.hears(SimEvent::AgeGate) && self.available_in_time(node)
    }

    fn available_in_time(&self, id: TechNodeId) -> bool {
        let store = self.tech();
        let Some(tree) = store.fields(id).tree else { return false };
        let node = view(store, id);
        let state = state(store, Tree(tree), store.epoch_count());
        let reached = EeTechNode { available: true, epoch: node.epoch.min(state.current_epoch), ..node };
        tree::node_is_available(&reached, &state) && self.age_lifted(id)
    }

    /// Whether the age is all that keeps the technology and the mods say that it does not. An epoch's own is never
    /// lifted.
    fn age_lifted(&self, id: TechNodeId) -> bool {
        if !self.hears(SimEvent::AgeGate) {
            return false;
        }
        let store = self.tech();
        let Some(tree) = store.node(id).and_then(|node| node.fields.tree) else { return false };
        let (node, tree) = (view(store, id), store.tree_fields(tree));
        let listed = tree::PREREQUISITE_BITS.iter().fold(0, |all, bit| all | bit);
        if tree::is_epoch_id(node.id, store.epoch_count())
            || node.epoch <= tree.current_epoch
            || node.prerequisite_flags & listed != listed
        {
            return false;
        }
        let args = [tree.player_index, node.id.raw()].map(|n| ScriptValue::Whole(n.into()));
        !self.inquire_yes(SimEvent::AgeGate, &args, true)
    }
}

/// The virtual `GetIsObsolete`: an epoch's flag, a node's flag or its passed obsolete epoch.
pub(super) fn obsolete_in(s: &store::TechStore, t: Tree, n: TechNodeId, count: i32) -> bool {
    let node = view(s, n);
    if tree::is_epoch_id(node.id, count) {
        node.obsolete
    } else {
        tree::node_is_obsolete(&node, &state(s, t, count))
    }
}

/// `EETechTreeNode::SetPrerequisite`'s body.
pub fn node_set_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    id: TechnologyId,
    sim_world: &mut crate::World,
) {
    apply_prerequisite(h, n, id, None, sim_world);
}

pub(super) fn apply_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    id: TechnologyId,
    trace: Option<&mut cap::NodeTrace>,
    sim_world: &mut crate::World,
) {
    let available = h.commit_node(
        |s| {
            if let Some(trace) = trace {
                trace.prerequisite(s, n, id);
            }
            let node = view(s, n);
            let outcome = tree::set_prerequisite(&node, id, s.epoch_count());
            let fields = s.fields_mut(n);
            fields.prerequisite_flags = outcome.flags;
            if !outcome.becomes_available {
                return (false, NodeNotice::None);
            }
            fields.is_available = true;
            (true, NodeNotice::Event { event: EVENT_HOOK_TECH_RESEARCHED, id: node.id, unit: None })
        },
        sim_world,
    );
    if available {
        h.refresh(TechRefresh::Prerequisite, sim_world);
    }
}

fn mark_available(fields: &mut EeTechNodeFields) {
    fields.is_obsolete = false;
    fields.prerequisite_flags = tree::PREREQUISITE_ALL;
    fields.is_available = true;
}

/// `EETechTreeNode::MakeAvailable`: every prerequisite met.
pub fn node_make_available<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, sim_world: &mut crate::World) {
    h.commit_node(
        |s| {
            mark_available(s.fields_mut(n));
            ((), NodeNotice::Refresh(TechRefresh::Group))
        },
        sim_world,
    );
}

/// Scenario grants only clear obsolescence. Clearing never fires an event or
/// unloads media, and the interface refresh queues an output. Keep these edits
/// together and emit the empty TNWK walk before the media decision (TNMT).
pub(crate) fn grant_scenario_node(world: &mut crate::World, node: TechNodeId, research: bool) {
    let tree = world.tech().fields(node).tree.filter(|&id| world.tech().tree(id).is_some());
    if let Some(id) = tree {
        mark_available(world.tech_mut().fields_mut(node));
        TechRefresh::Group.apply(world, id);
    }
    if !research {
        return;
    }
    let count = world.tech().epoch_count();
    let store = world.tech_mut();
    let fields = store.fields_mut(node);
    fields.epoch = 0;
    fields.obsolete_epoch = count;
    let Some(id) = tree else { return };
    store.mark_editor_nodes(id, node, false, false);
    if world.shared.recording.active() {
        let walk = cap::Walk { kind: 5, with_tree: true, node: Some(node), a: 0, b: 0, result: 4 };
        cap::walk_in(&world.shared.recording, world.tech(), Tree(id), walk, &[]);
    }
}

/// `EETechTreeNode::ResearchNode`'s body: 0 researched (its event, the interface, the player), 2 already, 9 refused;
/// the research delay counts down as the event left it.
pub fn node_research<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    let tree = h.tree();
    apply_research(h, tree, n, ResearchTarget::Node, unit, None, sim_world)
}

impl store::TechStore {
    fn node_ids(&self, tree: TechTreeId) -> Vec<TechnologyId> {
        self.tree_fields(tree)
            .epochs()
            .iter()
            .filter_map(|&epoch| self.lists(epoch))
            .flat_map(|list| list.nodes.values())
            .map(|&node| self.node_data(node).expect("loaded technology").fields.id)
            .collect()
    }

    /// The editor only changes flags. The catalog and its prerequisite edges
    /// remain fixed until the complete traversal has finished.
    fn mark_editor_nodes(&mut self, tree: TechTreeId, start: TechNodeId, value: bool, recurse: bool) {
        if self.fields(start).scen_editor_obsoleted == value {
            return;
        }
        self.fields_mut(start).scen_editor_obsoleted = value;
        if !recurse || self.node_data(start).expect("loaded technology").fields.id == TechnologyId::of_epoch(0) {
            return;
        }
        let ids = self.node_ids(tree);
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            let own = self.node_data(node).expect("loaded technology").fields;
            if own.id == TechnologyId::of_epoch(0) {
                continue;
            }
            for &id in &ids {
                let Some(other) = self.tree_get(tree, id) else {
                    continue;
                };
                if self.fields(other).scen_editor_obsoleted == value {
                    continue;
                }
                let theirs = &self.node_data(other).expect("loaded technology").fields;
                let related =
                    if value { theirs.prerequisites.contains(&own.id) } else { own.prerequisites.contains(&theirs.id) };
                if related && theirs.id != own.id {
                    self.fields_mut(other).scen_editor_obsoleted = value;
                    pending.push(other);
                }
            }
        }
    }
}

/// `EETechTreeNode::SetScenEditorObsoleted`: obsoleting recurses into the nodes that list this one as a
/// prerequisite; clearing recurses into this one's prerequisites.
pub fn node_set_editor_obsoleted<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    value: bool,
    recurse: bool,
    sim_world: &mut crate::World,
) {
    let tree = h.tree();
    h.write_store(|s| s.mark_editor_nodes(tree.0, n, value, recurse), sim_world);
}

/// `EETechTreeNode::SetObsolete`: obsoleting fires the obsolete event and refreshes the interface; clearing only clears the flag.
pub fn node_set_obsolete<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, value: bool, sim_world: &mut crate::World) {
    h.walk_begin();
    let mut action = if value { 0 } else { 4 };
    let fires = h.commit_node(
        |s| {
            let fields = s.fields_mut(n);
            let fires = value && !fields.is_obsolete;
            fields.is_obsolete = value;
            if !fires {
                return (false, NodeNotice::None);
            }
            let data = &s.node_data(n).expect("loaded technology").fields;
            (true, NodeNotice::Event { event: data.obsolete_event, id: data.id, unit: None })
        },
        sim_world,
    );
    if fires {
        action |= 1;
        h.finish_obsolete(sim_world);
    }
    h.walk(5, true, Some(n), i32::from(value), 0, action, sim_world);
}

struct Prerequisites<'a> {
    store: &'a store::TechStore,
    tree: TechTreeId,
}

impl tree::PrerequisiteView for Prerequisites<'_> {
    fn prerequisites(&self, id: TechnologyId) -> Option<[TechnologyId; 4]> {
        let n = self.store.tree_get(self.tree, id)?;
        Some(self.store.node_data(n).expect("loaded prerequisite").fields.prerequisites)
    }
}

impl store::TechStore {
    /// Evaluate the entire prerequisite chain against one borrowed catalog.
    pub fn node_depends_on(&self, tree: TechTreeId, node: TechNodeId, id: TechnologyId) -> bool {
        let d = &self.node_data(node).expect("loaded node").fields;
        let view = Prerequisites { store: self, tree };
        tree::depends_on(&view, d.id, &d.prerequisites, id)
    }
}

pub(super) enum ResearchTarget {
    Node,
    Epoch(TechnologyId),
    Virtual,
}

impl ResearchTarget {
    pub(super) fn epoch_id(self, store: &store::TechStore, n: TechNodeId) -> Option<TechnologyId> {
        match self {
            Self::Node => None,
            Self::Epoch(id) => Some(id),
            Self::Virtual => {
                let id = store.node_data(n).expect("loaded technology").fields.id;
                store.is_epoch_id(id).then_some(id)
            }
        }
    }
}

/// Select the concrete operation, record its prefix and commit the decision
/// against one version of the node. Member research has its own nested record.
pub(super) fn apply_research<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    target_node: TechNodeId,
    target: ResearchTarget,
    unit: Option<crate::ids::UnitId>,
    trace: Option<&mut cap::TargetTrace>,
    sim_world: &mut crate::World,
) -> ResearchResult {
    enum Research {
        Member(TechNodeId),
        Result(ResearchResult),
        Node(TechnologyId),
        Epoch(TechnologyId, Vec<TechNodeId>),
    }
    let lifted = sim_world.age_lifted(target_node);
    let research = h.commit_node(
        |s| {
            let epoch = target.epoch_id(s, target_node);
            if let Some(trace) = trace {
                trace.begin(s, t, target_node, epoch);
            }
            let Some(id) = epoch else {
                let mut node = view(s, target_node);
                node.available |= lifted;
                let decision = tree::research_node(&node);
                if !decision.research {
                    let fields = s.fields_mut(target_node);
                    fields.research_delay = tree::research_delay_after(fields.research_delay);
                    return (Research::Result(decision.result), NodeNotice::None);
                }
                s.fields_mut(target_node).is_researched = true;
                let event = s.node_data(target_node).expect("loaded technology").fields.researched_event;
                return (Research::Node(node.id), NodeNotice::Event { event, id: node.id, unit });
            };
            if s.node_data(target_node).expect("loaded epoch").fields.id != id {
                return (
                    s.epoch_member(target_node, id).map_or(Research::Result(ResearchResult::Refused), Research::Member),
                    NodeNotice::None,
                );
            }
            let decision = tree::research_epoch(&view(s, target_node), &state(s, t, s.epoch_count()));
            if !decision.research {
                return (Research::Result(decision.result), NodeNotice::None);
            }
            s.fields_mut(target_node).is_researched = true;
            (Research::Epoch(id, s.epoch_nodes(target_node)), NodeNotice::None)
        },
        sim_world,
    );
    let (id, nodes) = match research {
        Research::Result(result) => return result,
        Research::Member(node) => return h.research_node(node, unit, sim_world),
        Research::Node(id) => {
            h.finish_research(id, Some(target_node), sim_world);
            return ResearchResult::Researched;
        }
        Research::Epoch(id, nodes) => (id, nodes),
    };
    for n in nodes {
        h.set_prerequisite(n, id, sim_world);
    }
    h.commit_node(
        |s| {
            let event = s.node_data(target_node).expect("loaded epoch").fields.researched_event;
            ((), NodeNotice::Event { event, id, unit })
        },
        sim_world,
    );
    h.update_tree(|f| f.current_epoch = id.raw(), sim_world);
    tree_obsolete_outdated(h, t, sim_world);
    h.finish_research(id, None, sim_world);
    h.show_epoch(id.raw(), sim_world);
    ResearchResult::Researched
}

/// This lookup uses only players in the active table. A staged player
/// is not an eligible recipient of scenario technology effects.
pub fn active_tree(world: &crate::World, player: impl crate::ids::PlayerKey) -> Option<TechTreeId> {
    let slot = world.player_id_of_addr(player)?;
    world.player(slot)?.objects.technologies
}

pub(crate) struct PlayerTechnology(pub TechnologyId);
impl crate::units::player::PlayerQuery for PlayerTechnology {
    type Output = Option<TechNodeId>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        world.tech().tree_get(active_tree(world, player)?, self.0)
    }
}

/// Scenario prerequisites require research unless the node produces a unit.
/// Only the availability calculation sees the research flag cleared.
pub(crate) struct ScenarioPrerequisite(pub TechnologyId);

impl crate::units::player::PlayerQuery for ScenarioPrerequisite {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        let Some(n) = PlayerTechnology(self.0).read(world, player) else { return false };
        let store = world.tech();
        let Some(tree) = store.fields(n).tree else { return false };
        let mut node = view(store, n);
        if !node.makes_unit && !node.researched {
            return false;
        }
        node.researched = false;
        available_view(store, Tree(tree), node, store.epochs.count)
    }
}

pub(crate) struct LatestEffect {
    pub id: TechnologyId,
    pub unit_type: ClassId,
    /// `None`: an effect whose number names no kind.
    pub kind: Option<EETechEffectKind>,
}

impl crate::units::player::PlayerQuery for LatestEffect {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        let Some(tree) = active_tree(world, player) else { return false };
        self.in_tree(world.tech(), tree, &world.tech_class_info)
    }
}

impl LatestEffect {
    /// A later effect takes precedence if it predates the start epoch
    /// and isn't obsoleted in the editor. Unlisted effects always apply.
    fn in_tree(self, store: &store::TechStore, tree: TechTreeId, table: &UnitClassTable) -> bool {
        let later = self.kind.and_then(|kind| later_effects(table, self.id, self.unit_type, kind));
        let Some(ids) = later else { return true };
        let start = store.tree_fields(tree).start_epoch;
        for &later in ids {
            if let Some(node) = store.tree_get(tree, later) {
                let fields = store.fields(node);
                if (fields.epoch as i32) < start && !fields.scen_editor_obsoleted {
                    return false;
                }
            }
        }
        true
    }
}

pub fn load_player_tree_in(
    world: &mut crate::World,
    id: TechTreeId,
    file: &mut ee_base::fs::GameFile,
    (major, minor): (u32, u32),
) -> i32 {
    let tree = Tree(id);
    tree_load(&mut Archive { tree, file }, tree, major, minor, world)
}

pub fn save_player_tree_in(world: &mut crate::World, id: TechTreeId, file: &mut ee_base::fs::GameFile) -> i32 {
    let tree = Tree(id);
    tree_save(&mut Archive { tree, file }, tree, world)
}

/// `EETechTreeNode::Load`'s and `EETechTreeEpoch::Load`'s copies from the file's record (`epoch`: the epoch's).
pub fn fill_from_record(n: &mut EeTechNodeFields, d: &mut EeTechNodeDataFields, r: &EeTechTreeRecord, epoch: bool) {
    fill_data(d, r);
    if epoch {
        fill_epoch(n, r);
    } else {
        fill_node(n, r);
    }
}

/// Retain the tree generation and recording across reentrant world updates.
pub struct BoundTree {
    recording: std::sync::Arc<crate::app::capture::Recording>,
    id: TechTreeId,
}

/// Sample the current epoch and limit while resolving the command sender.
/// Epoch research releases the store and can change the limit before capture.
#[must_use]
pub struct EpochAdvance {
    tree: BoundTree,
    view: TreeView,
}

impl EpochAdvance {
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let mut walk = self.tree.walk_in(owner);
        let tree = walk.t;
        walk.walk_begin();
        finish_advance(&mut walk, tree, self.view, sim_world);
    }
}

impl BoundTree {
    pub(crate) fn initialize_range(&self, world: &mut crate::World, start: i32, end: i32) {
        if !world.tech().tree_fields(self.id).is_loaded {
            let reset = EpochProgress::Reset { start, end };
            reset.apply(world.tech_mut().tree_fields_mut(self.id));
            TreeMutation::new(world, self.id).record_progress(reset);
        }
    }

    pub(crate) fn prepare_advance(self, world: &crate::World) -> EpochAdvance {
        let view = TreeView::of(world.tech().tree_fields(self.id));
        EpochAdvance { tree: self, view }
    }

    /// A known live tree needs only its session's recording, even when no
    /// game state is currently borrowed.
    pub fn live(session: &crate::world::game_hooks::SharedWorld, id: TechTreeId) -> Self {
        Self { id, recording: session.recording.clone() }
    }

    pub fn resolve(world: &crate::World, id: TechTreeId) -> Option<Self> {
        world.tech().tree(id)?;
        Some(Self::live(&world.shared, id))
    }

    pub(crate) fn of_node(world: &crate::World, node: TechNodeId) -> Option<Self> {
        Self::resolve(world, world.tech().fields(node).tree?)
    }

    pub fn walk_in<'a>(&self, owner: &'a dyn crate::world::game_hooks::GameWorld) -> TreeWalk<'a> {
        TreeWalk::bind(owner, self.id, self.recording.clone())
    }
}

/// Published player lookup. Staged players must supply their own tree ID.
pub(crate) struct ActiveTree;
impl crate::units::player::PlayerQuery for ActiveTree {
    type Output = Option<BoundTree>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        BoundTree::resolve(world, active_tree(world, player)?)
    }
}

/// `EETechTreeNode::operator=` (0x5cfde2, `epoch` false) and `EETechTreeEpoch::operator=` (0x5ceb26, `epoch` true):
/// the record fields each copies (a node its flags, epochs, prerequisites, editor flag and delay; an epoch
/// its flags, epochs, counters and prerequisites, its counting off). The C++ copies the pointers (the shared data, the
/// button) and an epoch's nodes.
pub fn assign(dst: &mut EeTechNodeFields, src: &EeTechNodeFields, epoch: bool) {
    dst.epoch = src.epoch;
    dst.obsolete_epoch = src.obsolete_epoch;
    dst.prerequisite_flags = src.prerequisite_flags;
    dst.is_researched = src.is_researched;
    dst.is_obsolete = src.is_obsolete;
    dst.is_available = src.is_available;
    dst.is_allowed = src.is_allowed;
    if epoch {
        dst.first_node_id = src.first_node_id;
        dst.required_sol = src.required_sol;
        dst.current_sol = src.current_sol;
        dst.next_epoch = src.next_epoch;
        dst.is_counting_sol = false;
    } else {
        dst.scen_editor_obsoleted = src.scen_editor_obsoleted;
        dst.research_delay = src.research_delay;
    }
}

#[cfg(test)]
#[path = "nodes_tests.rs"]
pub(super) mod tests;

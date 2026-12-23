//! The tech tree's state as Rust records and its walks over them (RUST_PLAN R5b.2/R5b.4, the twenty-ninth round of
//! the world lane).
//!
//! The C++ classes derive from the records, so the members keep their names, C++ types and order:
//! - [`EeTechNodeFields`]: `RTSTechTreeNode`'s, `EETechTreeNode`'s and `EETechTreeEpoch`'s plain members (an epoch is
//!   a node; a node's epoch counters stay 0);
//! - [`EeTechNodeDataFields`]: `RTSTechTreeNodeData`'s plain members (the class cost tables and the unit class list
//!   stay C++ containers);
//! - [`EeTechTreeFields`]: `EETechTree`'s plain members and the saved game's research lists (Rust-owned, behind
//!   `mSaved`).
//!
//! The walks are the C++ bodies in their order: a node's prerequisite, research, availability, obsolescence and
//! editor flag; an epoch's research counter, availability, unlock, research of its nodes, obsolescence; the tree's
//! research, epochs, saved game (`Load`/`Save` and the applied state) and checksum.
//! Epochs, nodes and capture data stay in the simulation. Each game operation runs after
//! releasing the store borrow, so research and media callbacks can reenter the tree.

#![allow(non_snake_case)]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, TechDataId, TechNodeId, TechTreeId};
use crate::tech::store;
use crate::tech::tree::{
    self, EeTechEpochCounter, EeTechMakeObsolete, EeTechNode, EeTechTreeState, EeTechUnlockAction,
};
use ee_data::mod_events::{ScriptValue, SimEvent};

/// `RTSTechTreeNodeData`'s plain members (ee/EEPlayer.h), copied from the tech tree file's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechNodeDataFields {
    /// the costs by resource (`Load` zeroes all seven, then copies five)
    pub mCosts: [i32; 7],
    pub mCostResource: i32,
    pub mRequiredStatistic: i32,
    /// past the end of the unit classes (`GetUnitClass`)
    pub mDefaultUnitClass: i32,
    /// a calamity's `EECalamityEnum` (the cast-calamity goal)
    pub mCalamity: u32,
    /// 3 repeatable, 4 a wonder, 5 never researched
    pub mKind: i32,
    /// an epoch's: its position; a node's: from 1000
    pub mID: i32,
    pub mResearchedEvent: i32,
    pub mObsoleteEvent: i32,
    pub mBuildTime: i32,
    pub mPrerequisite1: i32,
    pub mPrerequisite2: i32,
    pub mPrerequisite3: i32,
    pub mPrerequisite4: i32,
    /// the `gUnitClassTable` index of what it builds
    pub mUnitClass: i32,
    pub mRequiredStatisticValue: i32,
    pub mNameID: i32,
    pub mHotKey: i32,
    pub mMakesUnit: bool,
    pub mCountsTowardEpoch: bool,
    pub mShowInEditor: bool,
    pub mObsoletedByDefault: bool,
    pub mAvailableWithEpoch: bool,
    pub mResearchedWithEpoch: bool,
}

/// A node's and an epoch's members (ee/EEPlayer.h: `EETechTreeNode` derives from it and adds none; the nodes and
/// epochs are made and freed by Rust: tree_objects.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeTechNodeFields {
    pub mIsResearched: bool,
    /// the flag (`GetIsObsolete` adds the obsolete epoch for a node)
    pub mIsObsolete: bool,
    pub mIsAvailable: bool,
    /// 1 the epoch, 2/4/8/0x10 the four prerequisites (never set for an epoch)
    pub mPrerequisiteFlags: u8,
    pub mIsAllowed: bool,
    pub mScenEditorObsoleted: bool,
    pub mIsUnitMediaLoaded: bool,
    /// an epoch's: off between a saved game's load and its applied state
    pub mIsCountingSOL: bool,
    /// the epoch it belongs to
    pub mEpoch: i32,
    pub mObsoleteEpoch: i32,
    /// `ResearchNode` counts it down
    pub mResearchDelay: i32,
    // an epoch's
    pub mRequiredSOL: i32,
    pub mFirstNodeID: i32,
    pub mCurrentSOL: i32,
    pub mNextEpoch: i32,
    /// the title string (epochs.yaml; 0: 30145 + the epoch)
    pub mTitleID: i32,
    /// the node data (shared by a tree's copies; made by the load, freed by `Unload`)
    pub mData: Option<TechDataId>,
    /// the tree it belongs to
    pub mTree: Option<crate::ids::TechTreeId>,
    /// `EEButtonObject::Get` of the record's button
    pub mButton: crate::world::unit_class_fields::ButtonHandle,
}

impl Default for EeTechNodeFields {
    fn default() -> Self {
        Self {
            mIsResearched: false,
            mIsObsolete: false,
            mIsAvailable: false,
            mPrerequisiteFlags: 0,
            mIsAllowed: false,
            mScenEditorObsoleted: false,
            mIsUnitMediaLoaded: false,
            mIsCountingSOL: false,
            mEpoch: 0,
            mObsoleteEpoch: 0,
            mResearchDelay: 0,
            mRequiredSOL: 0,
            mFirstNodeID: 0,
            mCurrentSOL: 0,
            mNextEpoch: 0,
            mTitleID: 0,
            mData: None,
            mTree: None,
            mButton: crate::world::unit_class_fields::ButtonHandle::NONE,
        }
    }
}

/// The saved game's lists of a tree (`EETechTree`'s `mResearchedIDs`, `mObsoleteIDs`, `mScenEditorObsoletedIDs`,
/// `mSavedSOLs`), applied by `ApplySavedState`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeTechTreeSaved {
    pub researched: Vec<i32>,
    pub obsolete: Vec<i32>,
    pub editor_obsoleted: Vec<i32>,
    /// each epoch's `{id, mCurrentSOL}` as read
    pub sols: Vec<(i32, i32)>,
}

/// `EETechTree`'s plain members (ee/EEPlayer.h: `EETechTree` derives from it).
#[derive(Debug)]
pub struct EeTechTreeFields {
    pub mCurrentEpoch: i32,
    pub mStartEpoch: i32,
    pub mEndEpoch: i32,
    pub mEpochsBeforeWonders: i32,
    pub mMediaID: i32,
    /// the epoch name the interface shows (a string id)
    pub mEpochNameID: i32,
    pub mIsLoaded: bool,
    /// the saved game's lists (None until a load; pointer-sized, None when zeroed)
    pub mSaved: Option<Box<EeTechTreeSaved>>,
    /// the player's index (`SetPlayerIndex`; the original RTSTechTree's +0x04)
    pub mPlayerIndex: i32,
    /// the player (`SetPlayer`; null: `GetPlayer` finds it by index)
    pub mPlayer: crate::units::player_objects::HumanPlayerHandle,
    /// the epochs, one per epoch of the tech tree file (ids into the world's tech store; None before the first;
    /// pointer-sized, None when zeroed: `gTechTree`'s storage)
    pub mEpochs: Option<Box<Vec<TechNodeId>>>,
}

impl Default for EeTechTreeFields {
    fn default() -> Self {
        EeTechTreeFields {
            mCurrentEpoch: 0,
            mStartEpoch: 0,
            mEndEpoch: 0,
            mEpochsBeforeWonders: 0,
            mMediaID: 0,
            mEpochNameID: 0,
            mIsLoaded: false,
            mSaved: None,
            mPlayerIndex: 0,
            mPlayer: crate::units::player_objects::HumanPlayerHandle::NONE,
            mEpochs: None,
        }
    }
}

/// The event hooks the walks fire (`kEventHookTechResearched`, `kEventHookEpochAvailable`, ee/EEEvent.h).
pub const EVENT_HOOK_TECH_RESEARCHED: i32 = -0x7d1;
pub const EVENT_HOOK_EPOCH_AVAILABLE: i32 = -0x7d2;

const OK: i32 = 0;

use crate::tech::nodes_capture as cap;
use crate::units::upgrade_media::{Request, UpgradeRequest};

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
            crate::units::player_stats::series(PlayerHandle::opt_u64(player), 0x16).raise_in(world, 1);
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
                if !tree::set_epoch_allowed(epoch, tree.epochs().len() as i32, tree.mCurrentEpoch) {
                    return false;
                }
                tree.mCurrentEpoch = epoch;
            }
            Self::Reset { start, end } => {
                tree.mStartEpoch = start;
                tree.mEndEpoch = end;
                tree.mCurrentEpoch = start;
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
    fn node_id(&self, n: TechNodeId, sim_world: &crate::World) -> i32 {
        self.node_data(n, sim_world).mID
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
    fn node(&mut self, id: i32, sim_world: &crate::World) -> Option<TechNodeId> {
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
    Event { event: i32, id: i32, unit: Option<crate::ids::UnitId> },
    Refresh(TechRefresh),
    EpochStatistic(EpochProgress),
}

pub trait TechHost: TreeRecords {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>>;
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>, sim_world: &mut crate::World) -> i32;
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: i32,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> i32;
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32, sim_world: &mut crate::World);
    /// What the player's civilization looks like in the epoch it has reached (`traits`).
    fn show_epoch(&mut self, _epoch: i32, _sim_world: &mut crate::World) {}
    fn add_sol(&mut self, e: TechNodeId, sim_world: &mut crate::World);
    fn update_availability(&mut self, e: TechNodeId, sim_world: &mut crate::World);
    fn walk_begin(&mut self);
    fn walk_step(&mut self, id: i32, action: i32);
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
    fn finish_research(&mut self, id: i32, node: Option<TechNodeId>, sim_world: &mut crate::World);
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
    /// Refresh, then recheck the live media flag. Clear it only after unload.
    fn finish_obsolete(&mut self, node: TechNodeId, check_media: bool, sim_world: &mut crate::World) -> bool;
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
            current: t.mCurrentEpoch as i32,
            start: t.mStartEpoch as i32,
            end: t.mEndEpoch as i32,
            before_wonders: t.mEpochsBeforeWonders as i32,
        }
    }
}

fn tree_view<H: TreeRecords + ?Sized>(h: &H, sim_world: &crate::World) -> TreeView {
    h.tree_fields(TreeView::of, sim_world)
}

fn tree_saved<H: TreeRecords + ?Sized>(h: &mut H, f: impl FnOnce(&mut EeTechTreeSaved), sim_world: &mut crate::World) {
    h.update_tree(|t| f(t.mSaved.get_or_insert_with(Box::default)), sim_world)
}

fn state(s: &store::TechStore, t: Tree, epoch_count: i32) -> EeTechTreeState {
    let v = s.tree_fields(t.0);
    EeTechTreeState {
        current_epoch: v.mCurrentEpoch as i32,
        start_epoch: v.mStartEpoch as i32,
        end_epoch: v.mEndEpoch as i32,
        epochs_before_wonders: v.mEpochsBeforeWonders as i32,
        epoch_count,
    }
}

/// The decision view of tree.rs from the records.
fn view(s: &store::TechStore, n: TechNodeId) -> EeTechNode {
    let f = s.fields(n);
    let d = &s.node_data(n).expect("a loaded tech node's data").fields;
    EeTechNode {
        id: d.mID as i32,
        kind: d.mKind as i32,
        epoch: f.mEpoch as i32,
        obsolete_epoch: f.mObsoleteEpoch as i32,
        research_delay: f.mResearchDelay as i32,
        prerequisites: [
            d.mPrerequisite1 as i32,
            d.mPrerequisite2 as i32,
            d.mPrerequisite3 as i32,
            d.mPrerequisite4 as i32,
        ],
        prerequisite_flags: f.mPrerequisiteFlags,
        researched: f.mIsResearched,
        obsolete: f.mIsObsolete,
        available: f.mIsAvailable,
        editor_obsoleted: f.mScenEditorObsoleted,
        makes_unit: d.mMakesUnit,
        counts_toward_epoch: d.mCountsTowardEpoch,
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
    pub(crate) fn researched_prerequisites(&self, tree: TechTreeId, node: TechNodeId) -> Vec<i32> {
        let store = self.tech();
        let listed = store.node_data(node).map_or([0; 4], |d| prerequisites(&d.fields));
        let researched = |id: &i32| store.tree_get(tree, *id).is_some_and(|n| store.fields(n).mIsResearched);
        listed.into_iter().filter(|&id| id != 0 && researched(&id)).collect()
    }

    /// Whether a player can research the technology now, by the rules or because a mod lifted its age.
    pub fn tech_available(&self, node: TechNodeId) -> bool {
        self.tech().is_available(node) || self.hears(SimEvent::AgeGate) && self.available_in_time(node)
    }

    fn available_in_time(&self, id: TechNodeId) -> bool {
        let store = self.tech();
        let Some(tree) = store.fields(id).mTree else { return false };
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
        let Some(tree) = store.node(id).and_then(|node| node.fields.mTree) else { return false };
        let (node, tree) = (view(store, id), store.tree_fields(tree));
        let listed = tree::PREREQUISITE_BITS.iter().fold(0, |all, bit| all | bit);
        if tree::is_epoch_id(node.id, store.epoch_count())
            || node.epoch <= tree.mCurrentEpoch
            || node.prerequisite_flags & listed != listed
        {
            return false;
        }
        let args = [tree.mPlayerIndex, node.id].map(|n| ScriptValue::Whole(n.into()));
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
pub fn node_set_prerequisite<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, id: i32, sim_world: &mut crate::World) {
    apply_prerequisite(h, n, id, None, sim_world);
}

pub(super) fn apply_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    id: i32,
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
            fields.mPrerequisiteFlags = outcome.flags;
            if !outcome.becomes_available {
                return (false, NodeNotice::None);
            }
            fields.mIsAvailable = true;
            (true, NodeNotice::Event { event: EVENT_HOOK_TECH_RESEARCHED, id: node.id, unit: None })
        },
        sim_world,
    );
    if available {
        h.refresh(TechRefresh::Prerequisite, sim_world);
    }
}

fn mark_available(fields: &mut EeTechNodeFields) {
    fields.mIsObsolete = false;
    fields.mPrerequisiteFlags = tree::PREREQUISITE_ALL;
    fields.mIsAvailable = true;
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
    let tree = world.tech().fields(node).mTree.filter(|&id| world.tech().tree(id).is_some());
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
    fields.mEpoch = 0;
    fields.mObsoleteEpoch = count;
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
) -> i32 {
    let tree = h.tree();
    apply_research(h, tree, n, ResearchTarget::Node, unit, None, sim_world)
}

impl store::TechStore {
    fn node_ids(&self, tree: TechTreeId) -> Vec<i32> {
        self.tree_fields(tree)
            .epochs()
            .iter()
            .filter_map(|&epoch| self.lists(epoch))
            .flat_map(|list| list.nodes.values())
            .map(|&node| self.node_data(node).expect("loaded technology").fields.mID)
            .collect()
    }

    /// The editor only changes flags. The catalog and its prerequisite edges
    /// remain fixed until the complete traversal has finished.
    fn mark_editor_nodes(&mut self, tree: TechTreeId, start: TechNodeId, value: bool, recurse: bool) {
        if self.fields(start).mScenEditorObsoleted == value {
            return;
        }
        self.fields_mut(start).mScenEditorObsoleted = value;
        if !recurse || self.node_data(start).expect("loaded technology").fields.mID == 0 {
            return;
        }
        let ids = self.node_ids(tree);
        let mut pending = vec![start];
        while let Some(node) = pending.pop() {
            let own = self.node_data(node).expect("loaded technology").fields;
            if own.mID == 0 {
                continue;
            }
            for &id in &ids {
                let Some(other) = self.tree_get(tree, id) else {
                    continue;
                };
                if self.fields(other).mScenEditorObsoleted == value {
                    continue;
                }
                let theirs = &self.node_data(other).expect("loaded technology").fields;
                let related = if value {
                    prerequisites(theirs).contains(&own.mID)
                } else {
                    prerequisites(&own).contains(&theirs.mID)
                };
                if related && theirs.mID != own.mID {
                    self.fields_mut(other).mScenEditorObsoleted = value;
                    pending.push(other);
                }
            }
        }
    }
}

fn prerequisites(d: &EeTechNodeDataFields) -> [i32; 4] {
    [d.mPrerequisite1 as i32, d.mPrerequisite2 as i32, d.mPrerequisite3 as i32, d.mPrerequisite4 as i32]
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

/// `EETechTreeNode::SetObsolete`: obsoleting fires the obsolete event, refreshes the interface and (unless the media
/// are kept) unloads the unit media it loaded; clearing only clears the flag.
pub fn node_set_obsolete<H: TechHost + ?Sized>(
    h: &mut H,
    n: TechNodeId,
    value: bool,
    keep_media: bool,
    sim_world: &mut crate::World,
) {
    h.walk_begin();
    let mut action = if value { 0 } else { 4 };
    let unload = h.commit_node(
        |s| {
            let fields = s.fields_mut(n);
            let decision = tree::set_obsolete(value, keep_media, fields.mIsObsolete);
            fields.mIsObsolete = decision.obsolete;
            if !decision.fires {
                return (None, NodeNotice::None);
            }
            let data = &s.node_data(n).expect("loaded technology").fields;
            (Some(decision.check_media), NodeNotice::Event { event: data.mObsoleteEvent, id: data.mID, unit: None })
        },
        sim_world,
    );
    if let Some(check_media) = unload {
        action |= 1;
        if h.finish_obsolete(n, check_media, sim_world) {
            action |= 2;
        }
    }
    h.walk(5, true, Some(n), i32::from(value), i32::from(keep_media), action, sim_world);
}

struct Prerequisites<'a> {
    store: &'a store::TechStore,
    tree: TechTreeId,
}

impl tree::PrerequisiteView for Prerequisites<'_> {
    fn prerequisites(&self, id: i32) -> Option<[i32; 4]> {
        let n = self.store.tree_get(self.tree, id)?;
        Some(prerequisites(&self.store.node_data(n).expect("loaded prerequisite").fields))
    }
}

impl store::TechStore {
    /// Evaluate the entire prerequisite chain against one borrowed catalog.
    pub fn node_depends_on(&self, tree: TechTreeId, node: TechNodeId, id: i32) -> bool {
        let d = &self.node_data(node).expect("loaded node").fields;
        let view = Prerequisites { store: self, tree };
        tree::depends_on(&view, d.mID, &prerequisites(d), id)
    }
}

// ---- an epoch

fn counter(f: &EeTechNodeFields) -> EeTechEpochCounter {
    EeTechEpochCounter {
        required: f.mRequiredSOL as i32,
        current: f.mCurrentSOL as i32,
        counting: f.mIsCountingSOL,
        available: f.mIsAvailable,
        pad: [0; 2],
    }
}

/// Commit the counter and availability together, then release the store before
/// firing the event. An availability refresh also propagates the epoch prerequisite.
pub(super) fn update_counter<H: TechHost + ?Sized>(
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
            let id = s.node_data(e).expect("a loaded epoch's data").fields.mID;
            let before = counter(s.fields(e));
            let tree = state(s, t, s.epoch_count());
            let update =
                if add { tree::add_sol(id, &before, &tree) } else { tree::update_availability(id, &before, &tree) };
            let fields = s.fields_mut(e);
            if add {
                fields.mCurrentSOL = update.current;
            }
            let notice = if update.becomes_available {
                fields.mIsAvailable = true;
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
        let (id, nodes) = h.read_store(
            |s, _| (s.node_data(e).expect("a loaded epoch's data").fields.mID, s.epoch_nodes(e)),
            sim_world,
        );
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
    fn epoch_member(&self, epoch: TechNodeId, id: i32) -> Option<TechNodeId> {
        self.lists(epoch)?
            .nodes
            .values()
            .copied()
            .find(|&n| self.node_data(n).expect("loaded technology").fields.mID == id)
    }

    fn epoch_for(&self, tree: TechTreeId, id: i32) -> Option<TechNodeId> {
        self.tree_fields(tree).epoch(self.epoch_of(id).into())
    }
}

/// `EETechTreeEpoch::MakeObsolete`: a node of the epoch, or the epoch itself while it is still ahead.
pub fn epoch_make_obsolete<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: i32,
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
            match tree::epoch_make_obsolete(d.mID, id, s.fields(e).mIsObsolete, s.tree_fields(t.0).mCurrentEpoch) {
                EeTechMakeObsolete::Node => (Change::Node(s.epoch_member(e, id)), NodeNotice::None),
                EeTechMakeObsolete::Epoch => {
                    let event = d.mObsoleteEvent;
                    s.fields_mut(e).mIsObsolete = true;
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
            node_set_obsolete(h, node, true, false, sim_world);
            1
        }
        Change::Epoch => {
            h.refresh(TechRefresh::Group, sim_world);
            2
        }
        Change::Nothing => 3,
    };
    h.walk(4, true, Some(e), id, 0, action, sim_world);
}

enum EpochPass {
    Obsolete(Tree),
    Unlock(Tree),
    ResearchAll { all_nodes: bool },
    ResearchKind { kind: i32, epoch_only: bool },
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
                tree::node_is_outdated(f.mIsObsolete, f.mObsoleteEpoch, epoch).then_some(MemberAction::Obsolete)
            }
            Self::Unlock(t) => {
                match tree::unlock_action(&view(s, n), &state(s, t, s.epoch_count()), d.mAvailableWithEpoch) {
                    EeTechUnlockAction::Nothing => None,
                    EeTechUnlockAction::MakeAvailable => Some(MemberAction::MakeAvailable),
                    EeTechUnlockAction::SetPrerequisite => Some(MemberAction::SetPrerequisite),
                }
            }
            Self::ResearchAll { all_nodes } => {
                tree::research_all_takes(d.mResearchedWithEpoch, all_nodes).then_some(MemberAction::Research)
            }
            Self::ResearchKind { kind, epoch_only } => {
                tree::research_kind_takes(d.mKind, kind, epoch_only, d.mResearchedWithEpoch)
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
                            Self::Obsolete(t) => s.tree_fields(t.0).mCurrentEpoch,
                            Self::Unlock(_) => s.node_data(e).expect("loaded epoch").fields.mID,
                            Self::ResearchAll { .. } | Self::ResearchKind { .. } => 0,
                        };
                        s.epoch_nodes(e).into_iter()
                    });
                    for n in nodes {
                        let d = &s.node_data(n).expect("loaded technology").fields;
                        if let Some(action) = self.action(s, n, d, epoch) {
                            return Some((n, d.mID, action));
                        }
                        skipped.push(d.mID);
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
                MemberAction::Obsolete => node_set_obsolete(h, n, true, false, sim_world),
                MemberAction::MakeAvailable => node_make_available(h, n, sim_world),
                MemberAction::SetPrerequisite => h.set_prerequisite(n, epoch, sim_world),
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
            f.mIsObsolete = false;
            f.mCurrentSOL = f.mRequiredSOL;
            f.mIsAvailable = true;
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
            s.fields_mut(e).mIsAvailable = true;
            s.node_data(e).expect("loaded epoch").fields.mID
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
    h.walk(1, true, Some(e), epoch_id, i32::from(all_nodes), 0, sim_world);
}

/// `EETechTreeEpoch::ResearchKind`: the epoch's nodes of one kind (only those researched with it when asked).
pub fn epoch_research_kind<H: TechHost + ?Sized>(
    h: &mut H,
    e: TechNodeId,
    kind: i32,
    epoch_only: bool,
    sim_world: &mut crate::World,
) {
    h.walk_begin();
    EpochPass::ResearchKind { kind, epoch_only }.run(h, e, sim_world);
    h.walk(2, true, Some(e), kind, i32::from(epoch_only), 0, sim_world);
}

/// `EETechTreeEpoch::Research`'s body: a node of the epoch (9 without one) or the epoch itself (its nodes get the
/// epoch, its event, the tree's epoch, the outdated nodes obsolete, the interface, the player).
pub fn epoch_research<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: i32,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) -> i32 {
    apply_research(h, t, e, ResearchTarget::Epoch(id), unit, None, sim_world)
}

pub(super) enum ResearchTarget {
    Node,
    Epoch(i32),
    Virtual,
}

impl ResearchTarget {
    pub(super) fn epoch_id(self, store: &store::TechStore, n: TechNodeId) -> Option<i32> {
        match self {
            Self::Node => None,
            Self::Epoch(id) => Some(id),
            Self::Virtual => {
                let id = store.node_data(n).expect("loaded technology").fields.mID;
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
) -> i32 {
    enum Research {
        Member(TechNodeId),
        Result(i32),
        Node(i32),
        Epoch(i32, Vec<TechNodeId>),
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
                    fields.mResearchDelay = tree::research_delay_after(fields.mResearchDelay);
                    return (Research::Result(decision.result), NodeNotice::None);
                }
                s.fields_mut(target_node).mIsResearched = true;
                let event = s.node_data(target_node).expect("loaded technology").fields.mResearchedEvent;
                return (Research::Node(node.id), NodeNotice::Event { event, id: node.id, unit });
            };
            if s.node_data(target_node).expect("loaded epoch").fields.mID != id {
                return (
                    s.epoch_member(target_node, id).map_or(Research::Result(tree::RESULT_REFUSED), Research::Member),
                    NodeNotice::None,
                );
            }
            let decision = tree::research_epoch(&view(s, target_node), &state(s, t, s.epoch_count()));
            if !decision.research {
                return (Research::Result(decision.result), NodeNotice::None);
            }
            s.fields_mut(target_node).mIsResearched = true;
            (Research::Epoch(id, s.epoch_nodes(target_node)), NodeNotice::None)
        },
        sim_world,
    );
    let (id, nodes) = match research {
        Research::Result(result) => return result,
        Research::Member(node) => return h.research_node(node, unit, sim_world),
        Research::Node(id) => {
            h.finish_research(id, Some(target_node), sim_world);
            return tree::RESULT_RESEARCHED;
        }
        Research::Epoch(id, nodes) => (id, nodes),
    };
    for n in nodes {
        h.set_prerequisite(n, id, sim_world);
    }
    h.commit_node(
        |s| {
            let event = s.node_data(target_node).expect("loaded epoch").fields.mResearchedEvent;
            ((), NodeNotice::Event { event, id, unit })
        },
        sim_world,
    );
    h.update_tree(|f| f.mCurrentEpoch = id, sim_world);
    tree_obsolete_outdated(h, t, sim_world);
    h.finish_research(id, None, sim_world);
    h.show_epoch(id, sim_world);
    tree::RESULT_RESEARCHED
}

// ---- the tree

/// `EETechTree::ObsoleteOutdatedNodes`: every epoch up to the current one.
pub fn tree_obsolete_outdated<H: TechHost + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) {
    let mut i = 0;
    while let Some(e) =
        h.tree_fields(|f| (i <= f.mCurrentEpoch).then(|| f.epoch(i.into()).expect("an epoch on the list")), sim_world)
    {
        epoch_obsolete_outdated(h, t, e, sim_world);
        i += 1;
    }
}

/// `EETechTree::MakeObsolete`: in the id's epoch.
pub fn tree_make_obsolete<H: TechHost + ?Sized>(h: &mut H, t: Tree, id: i32, sim_world: &mut crate::World) {
    if let Some(e) = h.read_store(|s, _| s.epoch_for(t.0, id), sim_world) {
        epoch_make_obsolete(h, t, e, id, sim_world);
    }
}

/// `EETechTree::SetPrerequisite`: the id's node in its epoch gets the prerequisite.
pub fn tree_set_prerequisite<H: TechHost + ?Sized>(
    h: &mut H,
    id: i32,
    prerequisite: i32,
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
    id: i32,
    unit: Option<crate::ids::UnitId>,
    sim_world: &mut crate::World,
) {
    let _ = research_with_trace(h, id, unit, None, sim_world);
}

pub(super) fn research_with_trace<H: TechHost + ?Sized>(
    h: &mut H,
    id: i32,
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
            let next = fields.mCurrentEpoch.wrapping_add(1);
            let trace = trace_tree.map(|t| cap::ResearchTrace::begin(t, s, world, id, unit, next));
            (fields.epoch(s.epoch_of(id).into()), next, trace)
        },
        sim_world,
    );
    let Some(epoch) = epoch else {
        return trace;
    };
    let result = h.research_epoch(epoch, id, unit, sim_world);
    if !matches!(result, tree::RESULT_ALREADY | tree::RESULT_RESEARCHED) {
        return trace;
    }
    // Decide the contribution and record epoch statistics in the same generation.
    // A SOL update can trigger events and runs after the commit.
    let counter = h.commit_node(
        |s| {
            let counts = if !s.is_epoch_id(id) {
                s.tree_get(tree.0, id)
                    .map(|node| s.node_data(node).expect("loaded technology").fields.mCountsTowardEpoch)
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
            tree::EeTechEpochStepKind::ResearchKind7 => epoch_research_kind(h, e, 7, true, sim_world),
            tree::EeTechEpochStepKind::ShowName => {
                h.commit_node(
                    |s| {
                        let epoch_id = s.node_data(e).expect("loaded epoch").fields.mID;
                        ((), NodeNotice::Refresh(TechRefresh::Title(epoch_id)))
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
    if !h.progress(EpochProgress::Set(epoch), sim_world) {
        h.walk(7, true, None, epoch, 0, 0, sim_world);
        return;
    }
    tree_research_to_epoch(h, t, epoch, sim_world);
    h.walk(7, true, None, epoch, 0, 1, sim_world);
}

/// `EETechTree::AdvanceEpoch`: the next epoch unless past the end.
pub fn tree_advance_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) {
    h.walk_begin();
    let view = tree_view(h, sim_world);
    finish_advance(h, t, view, sim_world);
}

fn finish_advance<H: TechHost + ?Sized>(h: &mut H, t: Tree, v: TreeView, sim_world: &mut crate::World) {
    let advance = tree::advance_epoch(v.current, v.end);
    if let Some(epoch) = advance {
        tree_set_epoch(h, t, epoch, sim_world);
    }
    h.walk(
        8,
        true,
        None,
        v.current.wrapping_add(1),
        tree_view(h, sim_world).end,
        i32::from(advance.is_some()),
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
            f.mStartEpoch = start as i32;
            f.mEndEpoch = end as i32;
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
pub fn tree_set_node_available<H: TechHost + ?Sized>(h: &mut H, id: i32, value: bool, sim_world: &mut crate::World) {
    h.walk_begin();
    let tree = h.tree();
    let (n, action) = h.write_store(
        |s| {
            let Some(n) = s.tree_get(tree.0, id) else { return (None, 0) };
            let fields = s.fields_mut(n);
            if tree::node_availability_settable(fields.mResearchDelay) {
                fields.mIsAvailable = value;
                (Some(n), 1)
            } else {
                (Some(n), 2)
            }
        },
        sim_world,
    );
    h.walk(9, true, n, id, i32::from(value), action, sim_world);
}

/// Keep verification out of the store borrow. Every unresolved id still
/// contributes the previous state with its own position and weight.
#[derive(Default)]
pub struct TreeChecksum {
    sum: u32,
    missing: usize,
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
    pub(crate) fn tree_ids(&self, tree: TechTreeId) -> impl Iterator<Item = i32> + '_ {
        let epochs = self.tree_fields(tree).epochs();
        let nodes = epochs.iter().filter_map(move |&e| self.lists(e)).flat_map(|l| l.nodes.values());
        nodes.chain(epochs).map(move |&record| self.node_data(record).expect("loaded technology").fields.mID)
    }

    fn id_state(&self, tree: TechTreeId, id: i32) -> Option<(bool, bool, bool)> {
        let n = self.tree_get(tree, id)?;
        let fields = self.fields(n);
        Some((fields.mIsResearched, obsolete_in(self, Tree(tree), n, self.epochs.count), fields.mScenEditorObsoleted))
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

/// `EETechTree::Load` from a saved game: the research lists for `ApplySavedState`, the epochs, each epoch's counter
/// (14 epochs before 0.0xea); every epoch up to the current one researched. The read status.
pub fn tree_load<H: TreeRecords + TechFile + ?Sized>(
    h: &mut H,
    _t: Tree,
    major: u32,
    minor: u32,
    sim_world: &mut crate::World,
) -> i32 {
    let mut num_epochs = 0;
    let mut num_ids = 0;
    let mut id = 0;
    let mut researched = false;
    let mut obsolete = false;
    let mut editor = false;
    tree_saved(h, |s| *s = EeTechTreeSaved::default(), sim_world);
    let mut result = h.read_long(&mut num_epochs, sim_world);
    if result != OK {
        return result;
    }
    let mut v = tree_view(h, sim_world).before_wonders;
    result = h.read_long(&mut v, sim_world);
    let slots = h.update_tree(
        |f| {
            f.mEpochsBeforeWonders = v;
            if result == OK {
                f.mIsLoaded = true;
            }
            f.epochs().len() as i32
        },
        sim_world,
    );
    if result != OK {
        return result;
    }
    if num_epochs > slots {
        h.verify_failed(926, sim_world);
    }
    result = h.read_long(&mut num_ids, sim_world);
    if result != OK {
        return result;
    }
    for _ in 0..num_ids.max(0) {
        if h.read_long(&mut id, sim_world) != OK
            || h.read_bool(&mut researched, sim_world) != OK
            || h.read_bool(&mut obsolete, sim_world) != OK
        {
            continue;
        }
        if researched || obsolete {
            tree_saved(
                h,
                |s| {
                    if researched {
                        s.researched.push(id);
                    }
                    if obsolete {
                        s.obsolete.push(id);
                    }
                },
                sim_world,
            );
        }
        if h.read_bool(&mut editor, sim_world) == OK && editor {
            tree_saved(h, |s| s.editor_obsoleted.push(id), sim_world);
        }
    }
    // A short read still updates its destination. Each resumed edit
    // seeds the next field from the record left by the file callback.
    let mut current = h.tree_fields(|f| f.mCurrentEpoch, sim_world);
    result = h.read_long(&mut current, sim_world);
    let mut start = h.update_tree(
        |f| {
            f.mCurrentEpoch = current;
            f.mStartEpoch
        },
        sim_world,
    );
    if result == OK {
        result = h.read_long(&mut start, sim_world);
        let mut end = h.update_tree(
            |f| {
                f.mStartEpoch = start;
                f.mEndEpoch
            },
            sim_world,
        );
        if result == OK {
            result = h.read_long(&mut end, sim_world);
            h.update_tree(|f| f.mEndEpoch = end, sim_world);
        }
    }

    // The counter section runs even after a failed range read. Its own
    // reads never replace the range result. Commit each counter before
    // selecting the next live epoch, including after a failed read.
    let epochs = if major == 0 && minor < 0xea { 14 } else { num_epochs };
    let tree = h.tree().0;
    let mut previous = None;
    for index in 0..=epochs.max(0) {
        let next = h.write_store(
            |s| {
                if let Some((epoch, sol)) = previous.take() {
                    let f = s.fields_mut(epoch);
                    f.mCurrentSOL = sol;
                    f.mIsCountingSOL = false;
                    let id = s.node_data(epoch).expect("loaded epoch").fields.mID;
                    s.tree_fields_mut(tree).mSaved.get_or_insert_with(Box::default).sols.push((id, sol));
                }
                if let Some(epoch) = s.tree_fields(tree).epoch(index.into()).filter(|_| index < epochs) {
                    return Some((epoch, s.fields(epoch).mCurrentSOL));
                }
                let fields = s.tree_fields_mut(tree);
                let saved = fields.mSaved.get_or_insert_with(Box::default);
                for e in (0..=fields.mCurrentEpoch).rev() {
                    saved.researched.insert(0, e);
                }
                None
            },
            sim_world,
        );
        let Some((epoch, mut sol)) = next else { break };
        h.read_long(&mut sol, sim_world);
        previous = Some((epoch, sol));
    }
    result
}

/// `EETechTree::Save`: the researched (from the start epoch), obsolete or editor-obsoleted ids with their flags,
/// the epochs, each epoch's counter; the last epoch's write result.
pub fn tree_save<H: TreeRecords + TechFile + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) -> i32 {
    let slots = h.epochs(sim_world);
    let mut result = h.write_long(slots, sim_world);
    if result == OK {
        result = h.write_long(tree_view(h, sim_world).before_wonders, sim_world);
        if result == OK {
            // Keep the ID list fixed, but release the borrow before verification
            // and read any remaining records after its callback returns.
            let mut selection = None;
            let mut kept = Vec::new();
            while !h.read_store(
                |s, _| {
                    let (start, ids) = selection.get_or_insert_with(|| {
                        (s.tree_fields(t.0).mStartEpoch, s.tree_ids(t.0).collect::<Vec<_>>().into_iter())
                    });
                    for id in ids {
                        let Some((researched, obsolete, editor)) = s.id_state(t.0, id) else { return false };
                        if obsolete || editor || (researched && s.epochs.epoch_of(id) >= *start) {
                            kept.push(id);
                        }
                    }
                    true
                },
                sim_world,
            ) {
                h.verify_failed(1319, sim_world);
            }
            result = h.write_long(kept.len() as i32, sim_world);
            if result == OK {
                for id in kept {
                    if result != OK {
                        break;
                    }
                    // File writes can re-enter the simulation. Emit the current
                    // flags for the selected ID, even if they changed since filtering.
                    let (researched, obsolete, editor) =
                        h.read_store(|s, _| s.id_state(t.0, id), sim_world).unwrap_or_default();
                    result = h.write_long(id, sim_world);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(researched, sim_world);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(obsolete, sim_world);
                    if result == OK {
                        result = h.write_bool(editor, sim_world);
                    }
                }
                if result == OK {
                    let v = tree_view(h, sim_world);
                    result = h.write_long(v.current, sim_world);
                    if result == OK {
                        result = h.write_long(v.start, sim_world);
                        if result == OK {
                            result = h.write_long(v.end, sim_world);
                        }
                    }
                }
            }
        }
    }
    for i in 0..slots {
        let sol = h.read_store(
            |s, _| {
                let e = s.tree_fields(t.0).epoch(i.into()).expect("an epoch on the list");
                s.fields(e).mCurrentSOL
            },
            sim_world,
        );
        result = h.write_long(sol, sim_world);
        if result != OK {
            h.verify_failed(1381, sim_world);
        }
    }
    result
}

/// `EETechTree::ApplySavedResearch`: the saved obsolete ids obsoleted (media kept), the researched ones made
/// available and researched.
pub fn tree_apply_saved_research<H: TechHost + ?Sized>(h: &mut H, _t: Tree, sim_world: &mut crate::World) {
    let tree = h.tree();
    // Freeze both lists together before the first event. Only keep IDs
    // across callbacks so each later lookup uses the current catalog.
    let mut obsolete = None;
    let mut researched = Vec::new();
    loop {
        let next = h.read_store(
            |s, _| {
                let ids = obsolete.get_or_insert_with(|| {
                    let Some(saved) = s.tree_fields(tree.0).mSaved.as_ref() else { return Vec::new().into_iter() };
                    researched = saved.researched.clone();
                    saved.obsolete.clone().into_iter()
                });
                ids.find_map(|id| s.tree_get(tree.0, id))
            },
            sim_world,
        );
        let Some(node) = next else { break };
        node_set_obsolete(h, node, true, true, sim_world);
        if obsolete.as_ref().is_some_and(|ids| ids.as_slice().is_empty()) {
            break;
        }
    }
    let mut ids = researched.into_iter();
    while !ids.as_slice().is_empty() {
        let ready = h.write_store(
            |s| {
                let node = ids.find_map(|id| s.tree_get(tree.0, id))?;
                s.fields_mut(node).mIsAvailable = true;
                Some(node)
            },
            sim_world,
        );
        let Some(node) = ready else { break };
        h.research_node(node, None, sim_world);
    }
}

impl store::TechStore {
    /// Both walks only modify editor flags. Resolve membership before
    /// changing any flags, then undo defaults in the original forward order.
    fn restore_editor_flags(&mut self, tree: TechTreeId) {
        let listed = self.tree_fields(tree).mSaved.as_ref().map(|s| s.editor_obsoleted.clone()).unwrap_or_default();
        let cleared = self
            .node_ids(tree)
            .into_iter()
            .filter(|&id| {
                let Some(n) = self.tree_get(tree, id) else { return false };
                let d = &self.node_data(n).expect("loaded technology").fields;
                d.mObsoletedByDefault && !listed.contains(&d.mID)
            })
            .collect::<Vec<_>>();
        for (ids, value) in [(listed, true), (cleared, false)] {
            for id in ids {
                if let Some(n) = self.tree_get(tree, id) {
                    self.mark_editor_nodes(tree, n, value, true);
                }
            }
        }
    }
}

/// `EETechTree::ApplySavedState`: the editor flags, the epoch range, the research, each epoch's saved counter, then
/// every epoch's availability with its counting on, the interface.
pub fn tree_apply_saved_state<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    apply_obsoleted: bool,
    apply_research: bool,
    sim_world: &mut crate::World,
) {
    let v = if apply_obsoleted {
        h.write_store(
            |s| {
                s.restore_editor_flags(t.0);
                TreeView::of(s.tree_fields(t.0))
            },
            sim_world,
        )
    } else {
        tree_view(h, sim_world)
    };
    tree_set_epoch_range(h, t, v.start, v.end, sim_world);
    if apply_research {
        tree_apply_saved_research(h, t, sim_world);
    }
    // Keep the count fixed but allow each availability callback to replace
    // subsequent entries. Enable counting before resolving the next slot.
    let mut count = None;
    let mut previous = None;
    let mut index = 0;
    while let Some(epoch) = h.commit_node(
        |s| {
            let count = *count.get_or_insert_with(|| s.restore_counters(t.0));
            if let Some(epoch) = previous {
                s.fields_mut(epoch).mIsCountingSOL = true;
            }
            if index >= count {
                return (None, NodeNotice::Refresh(TechRefresh::CurrentEpoch));
            }
            let epoch = s.tree_fields(t.0).epoch(i64::from(index)).expect("an epoch on the list");
            (Some(epoch), NodeNotice::None)
        },
        sim_world,
    ) {
        h.update_availability(epoch, sim_world);
        previous = Some(epoch);
        index += 1;
    }
}

// ---- the tech tree file's record and the nodes' fill from it

/// One 0x10c-byte record of the tech tree file (`EETechTreeEpoch::Load` 0x1ce10e and `EETechTreeNode::Load`
/// 0x1cf370 read it into a local; was ee/EETechTreeRecord.h). Fields by offset, named after the members they fill.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeTechTreeRecord {
    /// +0x00 (not read: the name?)
    pub mLabel: [u8; 0x68],
    /// +0x68 -> mU08->mU4C
    pub mID: i32,
    /// +0x6c -> the epoch's mL14
    pub mEpoch: i32,
    /// +0x70 -> mL18
    pub mObsoleteEpoch: i32,
    /// +0x74 -> mU08->mResearchedEvent
    pub mResearchedEvent: i32,
    /// +0x78 -> mU08->mObsoleteEvent
    pub mObsoleteEvent: i32,
    /// +0x7c the cost of resource 3 (wood)
    pub mCost3: i32,
    /// +0x80 stone
    pub mCost4: i32,
    /// +0x84
    pub mUnused1: i32,
    /// +0x88 gold
    pub mCost5: i32,
    /// +0x8c
    pub mUnused2: i32,
    /// +0x90 iron
    pub mCost6: i32,
    /// +0x94 food
    pub mCost2: i32,
    /// +0x98 -> mU08->mU58
    pub mBuildTime: i32,
    /// +0x9c -> mU08->mU5C
    pub mPrerequisite1: i32,
    /// +0xa0 -> mU08->mU60
    pub mPrerequisite2: i32,
    /// +0xa4 -> mU08->mU64
    pub mPrerequisite3: i32,
    /// +0xa8 -> mU08->mSelectedObjects
    pub mPrerequisite4: i32,
    /// +0xac -> mU08->mUnitClass
    pub mUnitClass: i32,
    /// +0xb0 `EEButtonObject::Get` -> the node's `mButton`
    pub mButton: i32,
    /// +0xb4 -> mU08->mB7C
    pub mMakesUnit: u8,
    /// +0xb5 -> mU08->mB7D
    pub mCountsTowardEpoch: u8,
    /// +0xb6
    pub mUnused3: u8,
    /// +0xb7
    pub mUnused4: u8,
    /// +0xb8 -> mU08->mU74
    pub mNameID: i32,
    /// +0xbc -> mU08->mU48
    pub mKind: i32,
    /// +0xc0 -> mU08->mU38
    pub mCostResource: i32,
    /// +0xc4 -> mU08->mU3C
    pub mRequiredStatistic: i32,
    /// +0xc8 -> mU08->mRequiredStatisticValue
    pub mRequiredStatisticValue: i32,
    /// +0xcc -> mU08->mFirstNodeID
    pub mCalamity: i32,
    /// +0xd0 -> mU08->mHotKey
    pub mHotKey: i32,
    /// +0xd4 an epoch's title string (0: 30145 + the epoch)
    pub mTitleID: i32,
    /// +0xd8
    pub mUnused6: i32,
    /// +0xdc
    pub mUnused7: i32,
    /// +0xe0
    pub mUnused8: i32,
    /// +0xe4 the node's cost factors of its second .. fifth unit class (the others 1.0f)
    pub mFactor1: f32,
    /// +0xe8 (third)
    pub mFactor2: f32,
    /// +0xec (fourth)
    pub mFactor3: f32,
    /// +0xf0 (fifth; the others: 1.0f)
    pub mFactor4: f32,
    /// +0xf4 -> mU08->mB7E
    pub mShowInEditor: u8,
    /// +0xf5 -> mU08->mB7F
    pub mObsoletedByDefault: u8,
    /// +0xf6 -> mU08->mHasParentalVengeance
    pub mAvailableWithEpoch: u8,
    /// +0xf7 -> mU08->mHasGroupAttack
    pub mResearchedWithEpoch: u8,
    /// +0xf8
    pub mUnused9: i32,
    /// +0xfc -> the epoch's mU4C
    pub mNextEpoch: i32,
    /// +0x100 -> the epoch's mU40
    pub mRequiredSOL: i32,
    /// +0x104 -> the epoch's mFirstNodeID
    pub mFirstNodeID: i32,
    /// +0x108 -> mU08->mU40
    pub mDefaultUnitClass: i32,
}

const _: () = assert!(std::mem::size_of::<EeTechTreeRecord>() == 268);

impl EeTechTreeRecord {
    /// Decode a little-endian database record without copying padding or
    /// constructing an invalid Rust boolean from a noncanonical flag.
    pub fn from_db_bytes(bytes: &[u8; std::mem::size_of::<Self>()]) -> Self {
        use std::mem::offset_of;
        let word = |at: usize| bytes[at..at + 4].try_into().unwrap();
        Self {
            mLabel: std::array::from_fn(|i| bytes[offset_of!(Self, mLabel) + i]),
            mID: i32::from_le_bytes(word(offset_of!(Self, mID))),
            mEpoch: i32::from_le_bytes(word(offset_of!(Self, mEpoch))),
            mObsoleteEpoch: i32::from_le_bytes(word(offset_of!(Self, mObsoleteEpoch))),
            mResearchedEvent: i32::from_le_bytes(word(offset_of!(Self, mResearchedEvent))),
            mObsoleteEvent: i32::from_le_bytes(word(offset_of!(Self, mObsoleteEvent))),
            mCost3: i32::from_le_bytes(word(offset_of!(Self, mCost3))),
            mCost4: i32::from_le_bytes(word(offset_of!(Self, mCost4))),
            mUnused1: i32::from_le_bytes(word(offset_of!(Self, mUnused1))),
            mCost5: i32::from_le_bytes(word(offset_of!(Self, mCost5))),
            mUnused2: i32::from_le_bytes(word(offset_of!(Self, mUnused2))),
            mCost6: i32::from_le_bytes(word(offset_of!(Self, mCost6))),
            mCost2: i32::from_le_bytes(word(offset_of!(Self, mCost2))),
            mBuildTime: i32::from_le_bytes(word(offset_of!(Self, mBuildTime))),
            mPrerequisite1: i32::from_le_bytes(word(offset_of!(Self, mPrerequisite1))),
            mPrerequisite2: i32::from_le_bytes(word(offset_of!(Self, mPrerequisite2))),
            mPrerequisite3: i32::from_le_bytes(word(offset_of!(Self, mPrerequisite3))),
            mPrerequisite4: i32::from_le_bytes(word(offset_of!(Self, mPrerequisite4))),
            mUnitClass: i32::from_le_bytes(word(offset_of!(Self, mUnitClass))),
            mButton: i32::from_le_bytes(word(offset_of!(Self, mButton))),
            mMakesUnit: bytes[offset_of!(Self, mMakesUnit)],
            mCountsTowardEpoch: bytes[offset_of!(Self, mCountsTowardEpoch)],
            mUnused3: bytes[offset_of!(Self, mUnused3)],
            mUnused4: bytes[offset_of!(Self, mUnused4)],
            mNameID: i32::from_le_bytes(word(offset_of!(Self, mNameID))),
            mKind: i32::from_le_bytes(word(offset_of!(Self, mKind))),
            mCostResource: i32::from_le_bytes(word(offset_of!(Self, mCostResource))),
            mRequiredStatistic: i32::from_le_bytes(word(offset_of!(Self, mRequiredStatistic))),
            mRequiredStatisticValue: i32::from_le_bytes(word(offset_of!(Self, mRequiredStatisticValue))),
            mCalamity: i32::from_le_bytes(word(offset_of!(Self, mCalamity))),
            mHotKey: i32::from_le_bytes(word(offset_of!(Self, mHotKey))),
            mTitleID: i32::from_le_bytes(word(offset_of!(Self, mTitleID))),
            mUnused6: i32::from_le_bytes(word(offset_of!(Self, mUnused6))),
            mUnused7: i32::from_le_bytes(word(offset_of!(Self, mUnused7))),
            mUnused8: i32::from_le_bytes(word(offset_of!(Self, mUnused8))),
            mFactor1: f32::from_le_bytes(word(offset_of!(Self, mFactor1))),
            mFactor2: f32::from_le_bytes(word(offset_of!(Self, mFactor2))),
            mFactor3: f32::from_le_bytes(word(offset_of!(Self, mFactor3))),
            mFactor4: f32::from_le_bytes(word(offset_of!(Self, mFactor4))),
            mShowInEditor: bytes[offset_of!(Self, mShowInEditor)],
            mObsoletedByDefault: bytes[offset_of!(Self, mObsoletedByDefault)],
            mAvailableWithEpoch: bytes[offset_of!(Self, mAvailableWithEpoch)],
            mResearchedWithEpoch: bytes[offset_of!(Self, mResearchedWithEpoch)],
            mUnused9: i32::from_le_bytes(word(offset_of!(Self, mUnused9))),
            mNextEpoch: i32::from_le_bytes(word(offset_of!(Self, mNextEpoch))),
            mRequiredSOL: i32::from_le_bytes(word(offset_of!(Self, mRequiredSOL))),
            mFirstNodeID: i32::from_le_bytes(word(offset_of!(Self, mFirstNodeID))),
            mDefaultUnitClass: i32::from_le_bytes(word(offset_of!(Self, mDefaultUnitClass))),
        }
    }
}

impl Default for EeTechTreeRecord {
    fn default() -> Self {
        Self {
            mLabel: [0; 0x68],
            mID: 0,
            mEpoch: 0,
            mObsoleteEpoch: 0,
            mResearchedEvent: 0,
            mObsoleteEvent: 0,
            mCost3: 0,
            mCost4: 0,
            mUnused1: 0,
            mCost5: 0,
            mUnused2: 0,
            mCost6: 0,
            mCost2: 0,
            mBuildTime: 0,
            mPrerequisite1: 0,
            mPrerequisite2: 0,
            mPrerequisite3: 0,
            mPrerequisite4: 0,
            mUnitClass: 0,
            mButton: 0,
            mMakesUnit: 0,
            mCountsTowardEpoch: 0,
            mUnused3: 0,
            mUnused4: 0,
            mNameID: 0,
            mKind: 0,
            mCostResource: 0,
            mRequiredStatistic: 0,
            mRequiredStatisticValue: 0,
            mCalamity: 0,
            mHotKey: 0,
            mTitleID: 0,
            mUnused6: 0,
            mUnused7: 0,
            mUnused8: 0,
            mFactor1: 0.0,
            mFactor2: 0.0,
            mFactor3: 0.0,
            mFactor4: 0.0,
            mShowInEditor: 0,
            mObsoletedByDefault: 0,
            mAvailableWithEpoch: 0,
            mResearchedWithEpoch: 0,
            mUnused9: 0,
            mNextEpoch: 0,
            mRequiredSOL: 0,
            mFirstNodeID: 0,
            mDefaultUnitClass: 0,
        }
    }
}

/// The data both loads copy (the costs zeroed, then five of them; a flag true for a byte other than 0).
pub fn fill_data(d: &mut EeTechNodeDataFields, r: &EeTechTreeRecord) {
    d.mCosts = [0; 7];
    d.mCosts[4] = r.mCost4 as i32;
    d.mCosts[5] = r.mCost5 as i32;
    d.mCosts[3] = r.mCost3 as i32;
    d.mCosts[2] = r.mCost2 as i32;
    d.mCosts[6] = r.mCost6 as i32;
    d.mID = r.mID as i32;
    d.mResearchedEvent = r.mResearchedEvent as i32;
    d.mObsoleteEvent = r.mObsoleteEvent as i32;
    d.mBuildTime = r.mBuildTime as i32;
    d.mPrerequisite1 = r.mPrerequisite1 as i32;
    d.mPrerequisite2 = r.mPrerequisite2 as i32;
    d.mPrerequisite3 = r.mPrerequisite3 as i32;
    d.mPrerequisite4 = r.mPrerequisite4 as i32;
    d.mUnitClass = r.mUnitClass as i32;
    d.mMakesUnit = r.mMakesUnit != 0;
    d.mDefaultUnitClass = r.mDefaultUnitClass as i32;
    d.mCountsTowardEpoch = r.mCountsTowardEpoch != 0;
    d.mNameID = r.mNameID as i32;
    d.mKind = r.mKind as i32;
    d.mCostResource = r.mCostResource as i32;
    d.mRequiredStatistic = r.mRequiredStatistic as i32;
    d.mRequiredStatisticValue = r.mRequiredStatisticValue as i32;
    d.mCalamity = r.mCalamity as u32 as u32;
    d.mHotKey = r.mHotKey as i32;
    d.mObsoletedByDefault = r.mObsoletedByDefault != 0;
    d.mShowInEditor = r.mShowInEditor != 0;
    d.mAvailableWithEpoch = r.mAvailableWithEpoch != 0;
    d.mResearchedWithEpoch = r.mResearchedWithEpoch != 0;
}

/// `EETechTreeNode::Load`'s own members (its epoch and button stay the C++'s): the obsolete epoch, the editor flag
/// of a node obsoleted by default, the flags of its empty prerequisites, no research delay.
pub fn fill_node(n: &mut EeTechNodeFields, r: &EeTechTreeRecord) {
    n.mObsoleteEpoch = r.mObsoleteEpoch as i32;
    if r.mObsoletedByDefault != 0 {
        n.mScenEditorObsoleted = true;
    }
    n.mPrerequisiteFlags =
        tree::initial_prerequisite_flags(&[r.mPrerequisite1, r.mPrerequisite2, r.mPrerequisite3, r.mPrerequisite4]);
    n.mResearchDelay = 0;
}

/// `EETechTreeEpoch::Load`'s own members: its epoch, obsolete epoch, the counter's target, the first node and the
/// next epoch, its title, the counter at 0 and off.
pub fn fill_epoch(n: &mut EeTechNodeFields, r: &EeTechTreeRecord) {
    n.mEpoch = r.mEpoch as i32;
    n.mObsoleteEpoch = r.mObsoleteEpoch as i32;
    n.mRequiredSOL = r.mRequiredSOL as i32;
    n.mFirstNodeID = r.mFirstNodeID as i32;
    n.mNextEpoch = r.mNextEpoch as i32;
    n.mTitleID = r.mTitleID as i32;
    n.mCurrentSOL = 0;
    n.mIsCountingSOL = false;
}

/// The constructors' values (`EETechTreeNode` 0x1cedce, `EETechTreeEpoch` 0x1cdf68): allowed, obsolete after the
/// space epoch (14), the rest 0.
pub fn node_fields_new() -> EeTechNodeFields {
    EeTechNodeFields { mIsAllowed: true, mObsoleteEpoch: 14, ..Default::default() }
}

// ---- gTechTree's event effects by unit type (was sUnitClassInfo, EETechTree.cpp)

/// The effect kinds the table keeps a list for: the model (6), the sounds (0xf .. 0x15 but 0x13).
const MEDIA_KINDS: [i32; 7] = [6, 0xf, 0x10, 0x11, 0x12, 0x14, 0x15];
/// The kind whose technology upgrades a class into another.
const KIND_UPGRADE: i32 = 9;

/// One unit type's entry: per media kind the techs whose research event changes it, the kind-9 technology.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitClassInfo {
    pub techs: [Vec<i32>; 7],
    pub technology: i32,
}

impl Default for UnitClassInfo {
    fn default() -> Self {
        UnitClassInfo { techs: Default::default(), technology: tree::TECH_NONE }
    }
}

type UnitClassTable = std::collections::BTreeMap<i32, UnitClassInfo>;

/// Preserve event order while gathering changes outside the World borrow.
enum ClassEffect {
    Upgrade { unit_type: i32, technology: i32 },
    Media { unit_type: i32, kind: usize, technology: i32 },
}

fn apply_class_effects(table: &mut UnitClassTable, effects: Vec<ClassEffect>) {
    for effect in effects {
        match effect {
            ClassEffect::Upgrade { unit_type, technology } => {
                table.entry(unit_type).or_default().technology = technology
            }
            ClassEffect::Media { unit_type, kind, technology } => {
                table.entry(unit_type).or_default().techs[kind].push(technology);
            }
        }
    }
}

/// `EETechTree::BuildUnitClassInfo`. The epoch list supplies traversal order.
/// Look up each ID again through the catalog, as in the original tree walk.
fn class_effects(
    store: &store::TechStore,
    tree: TechTreeId,
    classes: &crate::world::UnitClassTable,
    events: &crate::scenario::event::EvTable,
) -> Vec<ClassEffect> {
    let data = |n| &store.node_data(n).expect("a loaded tech node's data").fields;
    let class_type = |index| {
        let id = crate::ids::ClassId::new(u16::try_from(index).ok()?);
        classes.get(id).map(|class| class.fields.mUnitType as i32)
    };
    let mut changes = Vec::new();
    for epoch in 0..store.epochs.count {
        let nodes = store.tree_fields(tree).epoch(epoch.into()).and_then(|e| store.lists(e));
        let ids = nodes.into_iter().flat_map(|l| l.nodes.values()).map(|&node| data(node).mID);
        for id in ids.chain(std::iter::once(epoch)) {
            let Some(n) = store.tree_get(tree, id) else { continue };
            let event = data(n).mResearchedEvent;
            if event <= 0 {
                continue;
            }
            let Some(row) = events.event_by_id(event) else { continue };
            for j in 0..row.mNumEffects as i32 {
                let Some(effect) = events.event_step(event, Some(j as usize), Some(100000)).1.and_then(|s| s.effect)
                else {
                    continue;
                };
                if effect.mKind == KIND_UPGRADE {
                    let built = store.tree_get(tree, effect.mTechnology).map(|t| data(t).mUnitClass as i32);
                    if let Some(unit_type) = built.and_then(class_type) {
                        changes.push(ClassEffect::Upgrade { unit_type, technology: id });
                    }
                } else if effect.mUnitClass > 0 {
                    if let (Some(unit_type), Some(kind)) =
                        (class_type(effect.mUnitClass), MEDIA_KINDS.iter().position(|m| *m == effect.mKind))
                    {
                        changes.push(ClassEffect::Media { unit_type, kind, technology: id });
                    }
                }
            }
        }
    }
    changes
}

/// Run after class links have settled, under the same borrow. No media or
/// scenario callbacks run while the class index is being populated.
#[cfg(not(test))]
pub(crate) fn build_class_info(world: &mut crate::World) {
    let tree = world.tech_mut().global_tree();
    let changes = class_effects(world.tech(), tree, world.unit_classes(), &world.tech().events);
    apply_class_effects(&mut world.tech_class_info, changes);
}

/// Later effects of the same media kind and unit type, after the first matching event.
fn later_effects(table: &UnitClassTable, id: i32, unit_type: i32, kind: i32) -> Option<&[i32]> {
    let k = MEDIA_KINDS.iter().position(|m| *m == kind)?;
    let list = &table.get(&unit_type)?.techs[k];
    let at = list.iter().position(|x| *x == id)?;
    Some(&list[at + 1..])
}

/// This lookup uses only players in the active table. A staged player
/// is not an eligible recipient of scenario technology effects.
pub fn active_tree(world: &crate::World, player: impl crate::ids::PlayerKey) -> Option<TechTreeId> {
    let slot = world.player_id_of_addr(player)?;
    world.player(slot)?.objects.mTechnologies
}

pub(crate) struct PlayerTechnology(pub i32);
impl crate::units::player::PlayerQuery for PlayerTechnology {
    type Output = Option<TechNodeId>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        world.tech().tree_get(active_tree(world, player)?, self.0)
    }
}

/// Scenario prerequisites require research unless the node produces a unit.
/// Only the availability calculation sees the research flag cleared.
pub(crate) struct ScenarioPrerequisite(pub i32);

impl crate::units::player::PlayerQuery for ScenarioPrerequisite {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        let Some(n) = PlayerTechnology(self.0).read(world, player) else { return false };
        let store = world.tech();
        let Some(tree) = store.fields(n).mTree else { return false };
        let mut node = view(store, n);
        if !node.makes_unit && !node.researched {
            return false;
        }
        node.researched = false;
        available_view(store, Tree(tree), node, store.epochs.count)
    }
}

pub(crate) struct LatestEffect {
    pub id: i32,
    pub unit_type: i32,
    pub kind: i32,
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
        let Some(ids) = later_effects(table, self.id, self.unit_type, self.kind) else { return true };
        let start = store.tree_fields(tree).mStartEpoch;
        for &later in ids {
            if let Some(node) = store.tree_get(tree, later) {
                let fields = store.fields(node);
                if (fields.mEpoch as i32) < start && !fields.mScenEditorObsoleted {
                    return false;
                }
            }
        }
        true
    }
}

/// A tree operation borrows the installed generation. The walk retains
/// only the tree ID when an event, interface or media callback can reenter.
struct TreeMutation<'a> {
    world: &'a mut crate::World,
    id: TechTreeId,
}

impl<'a> TreeMutation<'a> {
    fn new(world: &'a mut crate::World, id: TechTreeId) -> Self {
        Self { world, id }
    }

    fn event(self, event: i32, id: i32, unit: Option<crate::ids::UnitId>) -> crate::scenario::event::PendingEvent {
        crate::scenario::event::PendingEvent::prepare(self.world, self.id, event, id, unit)
    }

    fn refresh(self, change: TechRefresh) {
        change.apply(self.world, self.id)
    }

    /// Computer players must receive the epoch callback before the stat
    /// changes. Other players can finish the update in this borrow.
    #[cfg(not(test))]
    fn research_recipient(&mut self, id: i32) -> Option<crate::cp::player_game::EpochReached> {
        let player = crate::tech::tree_objects::tree_owner_in(self.world, self.id)?;
        if let Some(event) = crate::cp::player_game::EpochReached::begin(self.world, player, id) {
            return Some(event);
        }
        self.record_research(player);
        None
    }

    #[cfg(not(test))]
    fn record_research(&mut self, player: PlayerHandle) {
        crate::units::player_stats::series(player.raw_u64(), 0x13).raise_in(self.world, 1);
    }

    fn record_progress(self, change: EpochProgress) {
        #[cfg(test)]
        let _ = change;
        #[cfg(not(test))]
        {
            let world = self.world;
            // A published roster slot alone cannot receive a staged tree's statistics.
            let player = crate::tech::tree_objects::attached_player_in(world, self.id);
            let series = crate::units::player_stats::series(PlayerHandle::opt_u64(player), 0xc);
            match change {
                EpochProgress::Researched => series.raise_in(world, 1),
                EpochProgress::Set(0) => (),
                EpochProgress::Set(epoch) | EpochProgress::Reset { start: epoch, .. } => series.set_in(world, epoch),
            }
        }
    }

    /// Re-read the media flag and owner after the obsolete event and
    /// interface refresh. The caller clears the flag after delivery.
    fn unload_obsolete_media(self, node: TechNodeId) -> Option<UpgradeRequest> {
        let world = self.world;
        let class = crate::tech::tree_objects::needed_unit_media(world, node)?;
        if !world.tech().fields(node).mIsUnitMediaLoaded {
            return None;
        }
        let player = crate::tech::tree_objects::tree_owner_in(world, self.id);
        Some(UpgradeRequest::slot(PlayerHandle::opt_u64(player), class as u32 as usize, Request::Unload))
    }
}

pub struct TreeWalk<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    recording: std::sync::Arc<crate::app::capture::Recording>,
    t: Tree,
    walks: crate::tech::capture_rec::Walks,
    epoch_steps: Vec<[i32; 2]>,
}
impl<'a> TreeWalk<'a> {
    fn bind(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        id: TechTreeId,
        recording: std::sync::Arc<crate::app::capture::Recording>,
    ) -> Self {
        Self { owner, recording, t: Tree(id), walks: Default::default(), epoch_steps: Vec::new() }
    }
}
impl TreeRecords for TreeWalk<'_> {
    fn tree(&self) -> Tree {
        self.t
    }
    fn verify_failed(&mut self, line: i32, _sim_world: &mut crate::World) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line as u32, "false");
    }
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, sim_world: &crate::World) -> R {
        f(sim_world.tech(), sim_world)
    }
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, sim_world: &mut crate::World) -> R {
        self.commit_node(|store| (f(store), NodeNotice::None), sim_world)
    }
}
impl TechHost for TreeWalk<'_> {
    fn active_recording(&self) -> Option<std::sync::Arc<crate::app::capture::Recording>> {
        self.recording.active().then(|| self.recording.clone())
    }
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>, sim_world: &mut crate::World) -> i32 {
        cap::research_node(self, self.t, n, unit, sim_world)
    }
    fn research_epoch(
        &mut self,
        e: TechNodeId,
        id: i32,
        unit: Option<crate::ids::UnitId>,
        sim_world: &mut crate::World,
    ) -> i32 {
        cap::research_epoch(self, self.t, e, id, unit, sim_world)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32, sim_world: &mut crate::World) {
        cap::set_prerequisite(self, self.t, n, id, sim_world)
    }
    fn add_sol(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        cap::add_sol(self, self.t, e, sim_world)
    }
    fn update_availability(&mut self, e: TechNodeId, sim_world: &mut crate::World) {
        cap::update_availability(self, self.t, e, sim_world)
    }
    fn walk_begin(&mut self) {
        if self.recording.active() {
            self.walks.begin();
        }
    }
    fn walk_step(&mut self, id: i32, action: i32) {
        self.walks.step(id, action);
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
        let steps = self.walks.finish();
        cap::walk(self, self.t, cap::Walk { kind, with_tree, node, a, b, result }, &steps, sim_world);
    }
    fn capture_epochs(&mut self, change: EpochChange, sim_world: &crate::World) {
        cap::epochs_record(self, self.t, change, sim_world)
    }
    fn begin_epoch_steps(&mut self, epoch: i32, sim_world: &crate::World) -> EpochWalk {
        let walk = self.read_store(
            |store, world| {
                let suppression = store.events.suppress();
                let fields = store.tree_fields(self.t.0);
                let slots = fields.epochs().len() as i32;
                // Compare published handles, including the two null slots before publication.
                let local = (0..slots).contains(&epoch)
                    && crate::world::WorldView::from_world(world).is_none_or(|view| {
                        view.player(fields.mPlayerIndex as usize).map(|p| p.handle())
                            == view.current_player().map(|p| p.handle())
                    });
                EpochWalk { _suppression: suppression, slots, local }
            },
            sim_world,
        );
        self.epoch_steps.clear();
        walk
    }
    fn epoch_step(&mut self, step: i32, epoch: i32) {
        if self.recording.active() {
            self.epoch_steps.push([step, epoch]);
        }
    }
    fn capture_research(&mut self, epoch: i32, walk: EpochWalk, sim_world: &crate::World) {
        let steps = std::mem::take(&mut self.epoch_steps);
        cap::research_to_epoch_record(self, self.t, epoch, walk.local, &steps, sim_world)
    }
    fn commit_node<R>(
        &mut self,
        change: impl FnOnce(&mut store::TechStore) -> (R, NodeNotice),
        sim_world: &mut crate::World,
    ) -> R {
        let (result, pending) = self.owner.update_in(sim_world, |world| {
            let tree = TreeMutation::new(world, self.t.0);
            let (result, notice) = change(tree.world.tech_mut());
            let pending = match notice {
                NodeNotice::None => None,
                NodeNotice::EpochStatistic(change) => {
                    tree.record_progress(change);
                    None
                }
                NodeNotice::Refresh(change) => {
                    tree.refresh(change);
                    None
                }
                #[cfg(not(test))]
                NodeNotice::Event { event, id, unit } => Some(tree.event(event, id, unit)),
                #[cfg(test)]
                NodeNotice::Event { .. } => None::<crate::scenario::event::PendingEvent>,
            };
            (result, pending)
        });
        #[cfg(not(test))]
        if let Some(event) = pending {
            event.dispatch(self.owner, sim_world);
        }
        #[cfg(test)]
        let _ = pending;
        result
    }
    #[cfg(not(test))]
    fn show_epoch(&mut self, epoch: i32, sim_world: &mut crate::World) {
        if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, self.t.0) {
            crate::tech::traits::show_epoch(self.owner, player, epoch, sim_world);
            let args = [sim_world.script_player(player), ScriptValue::Whole(epoch.into())];
            sim_world.announce(SimEvent::EpochAdvanced, &args);
        }
    }
    fn refresh(&mut self, change: TechRefresh, sim_world: &mut crate::World) {
        self.commit_node(|_| ((), NodeNotice::Refresh(change)), sim_world);
    }
    fn finish_research(&mut self, id: i32, node: Option<TechNodeId>, sim_world: &mut crate::World) {
        enum Pause {
            Outputs,
            #[cfg(not(test))]
            Enter(crate::cp::player_game::EpochReached),
        }
        let mut refresh = Some(if node.is_some() { TechRefresh::Group } else { TechRefresh::CurrentEpoch });
        let mut recipient = Some(id);
        #[cfg(not(test))]
        let mut completed: Option<crate::cp::player_game::EpochComplete> = None;
        while let Some(pause) = (|world: &mut crate::World| {
            let tree = &mut TreeMutation::new(world, self.t.0);
            if let Some(change) = refresh.take() {
                change.apply(tree.world, tree.id);
                if tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            if let Some(id) = recipient.take() {
                #[cfg(not(test))]
                if let Some(event) = tree.research_recipient(id) {
                    return Some(Pause::Enter(event));
                }
                #[cfg(test)]
                tree.world.researched(id);
                if node.is_some() && tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            #[cfg(not(test))]
            if let Some(event) = completed.take() {
                let player = event.finish(tree.world);
                tree.record_research(player);
                if node.is_some() && tree.world.has_outputs() {
                    return Some(Pause::Outputs);
                }
            }
            if let Some(node) = node {
                let f = tree.world.tech_mut().fields_mut(node);
                f.mResearchDelay = tree::research_delay_after(f.mResearchDelay);
            }
            None
        })(sim_world)
        {
            match pause {
                Pause::Outputs => self.owner.flush_outputs_in(sim_world),
                #[cfg(not(test))]
                Pause::Enter(event) => completed = Some(event.enter(self.owner, sim_world)),
            }
        }
        #[cfg(not(test))]
        if sim_world.hears(SimEvent::ResearchCompleted) {
            if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, self.t.0) {
                let args = [sim_world.script_player(player), ScriptValue::Whole(id.into())];
                sim_world.announce(SimEvent::ResearchCompleted, &args);
            }
        }
    }
    fn finish_obsolete(&mut self, node: TechNodeId, check_media: bool, sim_world: &mut crate::World) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        enum Phase {
            Refresh,
            Check,
            Clear,
        }
        let mut phase = Phase::Refresh;
        loop {
            let next = (|world: &mut crate::World| {
                let tree = TreeMutation::new(world, self.t.0);
                match phase {
                    Phase::Refresh => {
                        TechRefresh::Group.apply(tree.world, tree.id);
                        if !check_media {
                            return Break(false);
                        }
                        if tree.world.has_outputs() {
                            return Continue(None);
                        }
                    }
                    Phase::Check => {}
                    Phase::Clear => {
                        tree.world.tech_mut().fields_mut(node).mIsUnitMediaLoaded = false;
                        return Break(true);
                    }
                }
                tree.unload_obsolete_media(node).map_or(Break(false), |request| Continue(Some(request)))
            })(sim_world);
            self.owner.flush_outputs_in(sim_world);
            phase = match next {
                Break(unloaded) => return unloaded,
                Continue(None) => Phase::Check,
                Continue(Some(request)) => {
                    request.submit(self.owner, sim_world);
                    self.owner.flush_outputs_in(sim_world);
                    Phase::Clear
                }
            }
        }
    }
}
/// The concrete player archive transfers only file primitives through
/// SaveCtx. Its memory and disk backends never invoke simulation callbacks.
/// Generic TechFile users can still reacquire their records between fields.
struct Archive {
    tree: Tree,
    file: crate::units::player_save::SaveCtx,
}
impl TreeRecords for Archive {
    fn tree(&self) -> Tree {
        self.tree
    }
    fn verify_failed(&mut self, line: i32, _sim_world: &mut crate::World) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line as u32, "false");
    }
    fn read_store<R>(&self, f: impl FnOnce(&store::TechStore, &crate::World) -> R, sim_world: &crate::World) -> R {
        f(sim_world.tech(), sim_world)
    }
    fn write_store<R>(&mut self, f: impl FnOnce(&mut store::TechStore) -> R, sim_world: &mut crate::World) -> R {
        f(sim_world.tech_mut())
    }
}
impl TechFile for Archive {
    fn read_long(&mut self, value: &mut i32, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::read_long(&mut self.file, value)
    }
    fn read_bool(&mut self, value: &mut bool, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::read_bool(&mut self.file, value)
    }
    fn write_long(&mut self, value: i32, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::write_long(&mut self.file, value)
    }
    fn write_bool(&mut self, value: bool, _sim_world: &crate::World) -> i32 {
        crate::units::save_prim::SaveIo::write_bool(&mut self.file, value)
    }
}

pub fn load_player_tree_in(
    world: &mut crate::World,
    id: TechTreeId,
    file: crate::units::player_save::SaveCtx,
    (major, minor): (u32, u32),
) -> i32 {
    let tree = Tree(id);
    tree_load(&mut Archive { tree, file }, tree, major, minor, world)
}

pub fn save_player_tree_in(world: &mut crate::World, id: TechTreeId, file: crate::units::player_save::SaveCtx) -> i32 {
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
        if !world.tech().tree_fields(self.id).mIsLoaded {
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
        Self::resolve(world, world.tech().fields(node).mTree?)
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

// Each top-level mutation starts with empty capture state. Nested operations
// keep using that same host so capture depth and callbacks stay ordered.
impl TreeWalk<'_> {
    pub fn research_node_now(mut self, node: TechNodeId, sim_world: &mut crate::World) -> i32 {
        let t = self.t;
        cap::research_node(&mut self, t, node, None, sim_world)
    }
    pub fn set_editor_obsoleted(mut self, node: TechNodeId, value: bool, recurse: bool, sim_world: &mut crate::World) {
        node_set_editor_obsoleted(&mut self, node, value, recurse, sim_world);
    }
    pub fn set_obsolete(mut self, node: TechNodeId, value: bool, sim_world: &mut crate::World) {
        node_set_obsolete(&mut self, node, value, false, sim_world);
    }
    pub(crate) fn make_available(mut self, node: TechNodeId, sim_world: &mut crate::World) {
        node_make_available(&mut self, node, sim_world);
    }
    #[cfg(not(test))]
    pub(crate) fn research_epoch_kind(mut self, epoch: TechNodeId, kind: i32, sim_world: &mut crate::World) {
        epoch_research_kind(&mut self, epoch, kind, true, sim_world);
    }
    pub fn research(mut self, id: i32, researcher: Option<crate::ids::UnitId>, sim_world: &mut crate::World) {
        let t = self.t;
        cap::research(&mut self, t, id, researcher, sim_world);
    }
    pub fn set_epoch(mut self, epoch: i32, sim_world: &mut crate::World) {
        let t = self.t;
        tree_set_epoch(&mut self, t, epoch, sim_world);
    }
    pub fn advance_epoch(mut self, sim_world: &mut crate::World) {
        let t = self.t;
        tree_advance_epoch(&mut self, t, sim_world);
    }
    pub fn reset_epoch_range(mut self, start: i32, end: i32, sim_world: &mut crate::World) {
        let t = self.t;
        tree_reset_epoch_range(&mut self, t, start, end, sim_world);
    }
    pub fn apply_saved_state(mut self, apply_obsoleted: bool, apply_research: bool, sim_world: &mut crate::World) {
        let t = self.t;
        #[cfg(not(test))]
        {
            if let Some(player) = crate::tech::tree_objects::attached_player_in(sim_world, t.0) {
                crate::tech::traits::restore(self.owner, player, sim_world);
            }
        }
        tree_apply_saved_state(&mut self, t, apply_obsoleted, apply_research, sim_world);
    }
    #[cfg(not(test))]
    pub(crate) fn set_node_available(mut self, id: i32, on: bool, sim_world: &mut crate::World) {
        tree_set_node_available(&mut self, id, on, sim_world);
    }
    pub(crate) fn make_obsolete(mut self, id: i32, sim_world: &mut crate::World) {
        let t = self.t;
        tree_make_obsolete(&mut self, t, id, sim_world);
    }
    pub(crate) fn require(mut self, id: i32, prerequisite: i32, sim_world: &mut crate::World) {
        tree_set_prerequisite(&mut self, id, prerequisite, sim_world);
    }
}

/// `EETechTreeNode::operator=` (0x5cfde2, `epoch` false) and `EETechTreeEpoch::operator=` (0x5ceb26, `epoch` true):
/// the record fields each copies (a node its flags, epochs, prerequisites, media flag, editor flag and delay; an epoch
/// its flags, epochs, counters and prerequisites, its counting off). The C++ copies the pointers (the shared data, the
/// button) and an epoch's nodes.
pub fn assign(dst: &mut EeTechNodeFields, src: &EeTechNodeFields, epoch: bool) {
    dst.mEpoch = src.mEpoch;
    dst.mObsoleteEpoch = src.mObsoleteEpoch;
    dst.mPrerequisiteFlags = src.mPrerequisiteFlags;
    dst.mIsResearched = src.mIsResearched;
    dst.mIsObsolete = src.mIsObsolete;
    dst.mIsAvailable = src.mIsAvailable;
    dst.mIsAllowed = src.mIsAllowed;
    if epoch {
        dst.mFirstNodeID = src.mFirstNodeID;
        dst.mRequiredSOL = src.mRequiredSOL;
        dst.mCurrentSOL = src.mCurrentSOL;
        dst.mNextEpoch = src.mNextEpoch;
        dst.mIsCountingSOL = false;
    } else {
        dst.mIsUnitMediaLoaded = src.mIsUnitMediaLoaded;
        dst.mScenEditorObsoleted = src.mScenEditorObsoleted;
        dst.mResearchDelay = src.mResearchDelay;
    }
}

#[cfg(test)]
#[path = "nodes_tests.rs"]
pub(super) mod tests;

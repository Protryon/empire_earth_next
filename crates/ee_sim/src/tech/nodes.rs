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

use crate::ids::{TechDataId, TechNodeId, TechTreeId};
use crate::tech::store;
use crate::tech::tech_ids;
use crate::tech::tree::{
    self, EeTechEpochCounter, EeTechMakeObsolete, EeTechNode, EeTechTreeState, EeTechUnlockAction,
};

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
    /// Reentrant game services bound to this specific tree. Never copied
    /// from the database or serialized as part of saved technology state.
    pub(crate) game: Option<std::sync::Arc<dyn TechGame>>,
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
            game: None,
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

use crate::tech::node_media::Media;
use crate::tech::nodes_capture as cap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpochChange {
    Set(i32),
    ResearchTo(i32),
    Range { start: i32, end: i32 },
}

/// Game operations that may reenter the simulation. All arguments are copied out of the store.
pub trait TechGame: Send + Sync + std::fmt::Debug {
    fn trigger(&self, tree: TechTreeId, event: i32, id: i32, unit: Option<crate::ids::UnitId>);
    fn update_interface(&self, tree: TechTreeId, changed: bool);
    fn on_researched(&self, tree: TechTreeId, id: i32);
    fn count_research(&self, tree: TechTreeId);
    fn count_epoch(&self, tree: TechTreeId);
    fn set_epoch_stat(&self, tree: TechTreeId, epoch: i32);
    fn unload_unit_media(&self, tree: TechTreeId, class: i32);
    fn is_local(&self, tree: TechTreeId) -> bool;
    fn show_epoch_name(&self, tree: TechTreeId, id: i32);
    fn verify_failed(&self, line: i32);
    fn needs_unit_media(&self, node: TechNodeId) -> bool;
    fn media(&self, areas: &crate::tech::area_records::AreaRecords, player: usize, kind: Media, id: i32, load: bool);
}

pub trait TechFile {
    fn read_long(&mut self, value: &mut i32) -> i32;
    fn read_bool(&mut self, value: &mut bool) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
}

/// Node lookup shared by the archive and the simulation walk.
pub trait TreeRecords {
    fn tree(&self) -> Tree;
    fn verify_failed(&mut self, line: i32);
    fn epoch_nodes(&mut self, epoch: TechNodeId) -> Vec<TechNodeId> {
        store::epoch_nodes(epoch)
    }
    fn epochs(&mut self) -> i32 {
        self.tree().with_ref(|t| t.epochs().len() as i32)
    }
    fn epoch_count(&mut self) -> i32 {
        tech_ids::epoch_count()
    }
    fn epoch(&mut self, index: i32) -> TechNodeId {
        self.tree().with_ref(|t| t.epoch(index.into()).expect("an epoch on the list"))
    }
    fn node(&mut self, id: i32) -> Option<TechNodeId> {
        store::tree_get(self.tree().0, id)
    }
    fn epoch_of(&mut self, id: i32) -> i32 {
        tech_ids::epoch_of(id)
    }
}

pub trait TechHost: TreeRecords {
    fn player_index(&mut self) -> i32;
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>) -> i32;
    fn research_epoch(&mut self, e: TechNodeId, id: i32, unit: Option<crate::ids::UnitId>) -> i32;
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32);
    fn add_sol(&mut self, e: TechNodeId);
    fn update_availability(&mut self, e: TechNodeId);
    fn walk_begin(&mut self);
    fn walk_step(&mut self, id: i32, action: i32);
    fn walk(&mut self, kind: i32, with_tree: bool, node: Option<TechNodeId>, a: i32, b: i32, result: i32);
    fn capture_epochs(&mut self, change: EpochChange);
    /// Suppress event execution only for the duration of this epoch walk.
    fn with_epoch_steps(&mut self, run: impl FnOnce(&mut Self, i32));
    fn epoch_step(&mut self, step: i32, epoch: i32);
    fn capture_research(&mut self, epoch: i32, local: bool);
    fn effect_count(&mut self, n: TechNodeId) -> i32;
    fn effect(&mut self, n: TechNodeId, index: i32) -> crate::scenario::event::EeScenarioEvEffect;
    fn trigger(&mut self, event: i32, id: i32, unit: Option<crate::ids::UnitId>);
    fn update_interface(&mut self, changed: bool);
    fn on_researched(&mut self, id: i32);
    fn count_research(&mut self);
    fn count_epoch(&mut self);
    fn set_epoch_stat(&mut self, epoch: i32);
    fn unload_unit_media(&mut self, class: i32);
    fn is_local(&mut self) -> bool;
    fn show_epoch_name(&mut self, id: i32);
    fn needs_unit_media(&mut self, node: TechNodeId) -> bool;
    fn media(
        &mut self,
        areas: &crate::tech::area_records::AreaRecords,
        player: usize,
        kind: Media,
        id: i32,
        load: bool,
    );
}

// ---- the records in the world's tech store (copied in and out: no borrow lives across a host call)

pub(crate) fn rd(n: TechNodeId) -> EeTechNodeFields {
    store::fields(n)
}

fn wr<R>(n: TechNodeId, f: impl FnOnce(&mut EeTechNodeFields) -> R) -> R {
    store::update(n, f)
}

/// The node's data (a node of the walks has data: the load made it).
pub(crate) fn data(n: TechNodeId) -> EeTechNodeDataFields {
    store::data_fields(n).expect("a loaded tech node's data")
}

fn id_of(n: TechNodeId) -> i32 {
    data(n).mID as i32
}

/// The tree's id in the world's tech store.
#[derive(Clone, Copy)]
pub struct Tree(pub TechTreeId);

impl Tree {
    pub(crate) fn with_ref<R>(self, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        store::with_tree(self.0, f)
    }
    fn get(self) -> TreeView {
        self.with_ref(|t| TreeView {
            current: t.mCurrentEpoch as i32,
            start: t.mStartEpoch as i32,
            end: t.mEndEpoch as i32,
            before_wonders: t.mEpochsBeforeWonders as i32,
        })
    }
    fn set(self, f: impl FnOnce(&mut EeTechTreeFields)) {
        store::with_tree_mut(self.0, f)
    }
    /// The saved lists, made on first use.
    fn saved(self, f: impl FnOnce(&mut EeTechTreeSaved)) {
        self.set(|t| f(t.mSaved.get_or_insert_with(Box::default)))
    }
    fn saved_copy(self) -> EeTechTreeSaved {
        self.with_ref(|t| t.mSaved.as_deref().cloned().unwrap_or_default())
    }
}

#[derive(Clone, Copy)]
struct TreeView {
    current: i32,
    start: i32,
    end: i32,
    before_wonders: i32,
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
pub fn is_available<H: TechHost + ?Sized>(h: &mut H, t: Tree, n: TechNodeId) -> bool {
    let count = h.epoch_count();
    store::with(|s, _| available_in(s, t, n, count))
}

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

/// The virtual `GetIsObsolete`: an epoch's flag, a node's flag or its passed obsolete epoch.
pub fn is_obsolete<H: TreeRecords + ?Sized>(h: &mut H, t: Tree, n: TechNodeId) -> bool {
    let count = h.epoch_count();
    store::with(|s, _| obsolete_in(s, t, n, count))
}

pub(super) fn obsolete_in(s: &store::TechStore, t: Tree, n: TechNodeId, count: i32) -> bool {
    let node = view(s, n);
    if tree::is_epoch_id(node.id, count) {
        node.obsolete
    } else {
        tree::node_is_obsolete(&node, &state(s, t, count))
    }
}

/// `EETechTreeNode::SetPrerequisite`'s body.
pub fn node_set_prerequisite<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, id: i32) {
    let count = h.epoch_count();
    let outcome = store::with(|s, _| tree::set_prerequisite(&view(s, n), id, count));
    wr(n, |f| f.mPrerequisiteFlags = outcome.flags);
    if !outcome.becomes_available {
        return;
    }
    wr(n, |f| f.mIsAvailable = true);
    h.trigger(EVENT_HOOK_TECH_RESEARCHED, id_of(n), None);
    h.count_research();
    h.update_interface(false);
}

/// `EETechTreeNode::MakeAvailable`: every prerequisite met.
pub fn node_make_available<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId) {
    wr(n, |f| {
        f.mIsObsolete = false;
        f.mPrerequisiteFlags = tree::PREREQUISITE_ALL;
        f.mIsAvailable = true;
    });
    h.update_interface(false);
}

/// `EETechTreeNode::ResearchNode`'s body: 0 researched (its event, the interface, the player), 2 already, 9 refused;
/// the research delay counts down as the event left it.
pub fn node_research<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, unit: Option<crate::ids::UnitId>) -> i32 {
    let decision = store::with(|s, _| tree::research_node(&view(s, n)));
    if decision.research {
        wr(n, |f| f.mIsResearched = true);
        let d = data(n);
        h.trigger(d.mResearchedEvent as i32, d.mID as i32, unit);
        h.update_interface(false);
        h.on_researched(d.mID as i32);
    }
    let delay = tree::research_delay_after(rd(n).mResearchDelay as i32);
    wr(n, |f| f.mResearchDelay = delay as i32);
    decision.result
}

/// Every node id of the tree, epoch by epoch (`GetNodeIDs`).
pub fn node_ids<H: TreeRecords + ?Sized>(h: &mut H) -> Vec<i32> {
    let mut ids = Vec::new();
    for e in 0..h.epochs() {
        let epoch = h.epoch(e);
        ids.extend(h.epoch_nodes(epoch).into_iter().map(id_of));
    }
    ids
}

fn prerequisites(d: &EeTechNodeDataFields) -> [i32; 4] {
    [d.mPrerequisite1 as i32, d.mPrerequisite2 as i32, d.mPrerequisite3 as i32, d.mPrerequisite4 as i32]
}

/// `EETechTreeNode::SetScenEditorObsoleted`: obsoleting recurses into the nodes that list this one as a
/// prerequisite; clearing recurses into this one's prerequisites.
pub fn node_set_editor_obsoleted<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, value: bool, recurse: bool) {
    if value == rd(n).mScenEditorObsoleted {
        return;
    }
    let own = data(n);
    if recurse && own.mID != 0 {
        let ids = node_ids(h);
        for id in ids {
            let Some(other) = h.node(id) else { continue };
            let theirs = data(other);
            let related = if value {
                theirs.mID != own.mID && prerequisites(&theirs).contains(&(own.mID as i32))
            } else {
                theirs.mID != own.mID && prerequisites(&own).contains(&(theirs.mID as i32))
            };
            if related {
                node_set_editor_obsoleted(h, other, value, true);
            }
        }
    }
    wr(n, |f| f.mScenEditorObsoleted = value);
}

/// `EETechTreeNode::SetObsolete`: obsoleting fires the obsolete event, refreshes the interface and (unless the media
/// are kept) unloads the unit media it loaded; clearing only clears the flag.
pub fn node_set_obsolete<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, value: bool, keep_media: bool) {
    h.walk_begin();
    let mut action = if value { 0 } else { 4 };
    let decision = tree::set_obsolete(value, keep_media, rd(n).mIsObsolete);
    wr(n, |f| f.mIsObsolete = decision.obsolete);
    if decision.fires {
        action |= 1;
        let d = data(n);
        h.trigger(d.mObsoleteEvent as i32, d.mID as i32, None);
        h.update_interface(false);
        if decision.check_media && h.needs_unit_media(n) && rd(n).mIsUnitMediaLoaded {
            action |= 2;
            h.unload_unit_media(data(n).mUnitClass as i32);
            wr(n, |f| f.mIsUnitMediaLoaded = false);
        }
    }
    h.walk(5, true, Some(n), i32::from(value), i32::from(keep_media), action);
}

struct HostPrerequisites<'a, H: TechHost + ?Sized>(std::cell::RefCell<&'a mut H>);

impl<H: TechHost + ?Sized> tree::PrerequisiteView for HostPrerequisites<'_, H> {
    fn prerequisites(&self, id: i32) -> Option<[i32; 4]> {
        let n = self.0.borrow_mut().node(id)?;
        Some(prerequisites(&data(n)))
    }
}

/// `EETechTreeNode::DependsOn` over the tree's nodes.
pub fn node_depends_on<H: TechHost + ?Sized>(h: &mut H, n: TechNodeId, id: i32) -> bool {
    let d = data(n);
    let view = HostPrerequisites(std::cell::RefCell::new(h));
    tree::depends_on(&view, d.mID as i32, &prerequisites(&d), id)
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

fn epoch_becomes_available<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId) {
    wr(e, |f| f.mIsAvailable = true);
    h.trigger(EVENT_HOOK_EPOCH_AVAILABLE, id_of(e), None);
    h.update_interface(false);
}

/// `EETechTreeEpoch::AddSOL`'s body: one more tech toward the epoch; enough make it available.
pub fn epoch_add_sol<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId) {
    let count = h.epoch_count();
    let update = store::with(|s, _| {
        let id = s.node_data(e).expect("a loaded epoch's data").fields.mID as i32;
        tree::add_sol(id, &counter(s.fields(e)), &state(s, t, count))
    });
    wr(e, |f| f.mCurrentSOL = update.current as i32);
    if update.becomes_available {
        epoch_becomes_available(h, e);
    }
}

/// `EETechTreeEpoch::UpdateAvailability`'s body: with the count reached the epoch becomes available (if it was not)
/// and its nodes get the epoch prerequisite.
pub fn epoch_update_availability<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId) {
    let count = h.epoch_count();
    let update = store::with(|s, _| {
        let id = s.node_data(e).expect("a loaded epoch's data").fields.mID as i32;
        tree::update_availability(id, &counter(s.fields(e)), &state(s, t, count))
    });
    if !update.considered {
        return;
    }
    if update.becomes_available {
        epoch_becomes_available(h, e);
    }
    let id = id_of(e);
    for n in h.epoch_nodes(e) {
        h.set_prerequisite(n, id);
    }
}

fn find<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId, id: i32) -> Option<TechNodeId> {
    h.epoch_nodes(e).into_iter().find(|n| id_of(*n) == id)
}

/// `EETechTreeEpoch::MakeObsolete`: a node of the epoch, or the epoch itself while it is still ahead.
pub fn epoch_make_obsolete<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId, id: i32) {
    h.walk_begin();
    let mut action = 0;
    match tree::epoch_make_obsolete(id_of(e), id, rd(e).mIsObsolete, t.get().current) {
        EeTechMakeObsolete::Node => {
            if let Some(n) = find(h, e, id) {
                action = 1;
                node_set_obsolete(h, n, true, false);
            }
        }
        EeTechMakeObsolete::Epoch => {
            action = 2;
            wr(e, |f| f.mIsObsolete = true);
            let d = data(e);
            h.trigger(d.mObsoleteEvent as i32, d.mID as i32, None);
            h.update_interface(false);
        }
        EeTechMakeObsolete::Nothing => action = 3,
    }
    h.walk(4, true, Some(e), id, 0, action);
}

/// `EETechTreeEpoch::ObsoleteOutdatedNodes`: the nodes past their obsolete epoch become obsolete.
pub fn epoch_obsolete_outdated<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId) {
    let epoch = t.get().current;
    h.walk_begin();
    for n in h.epoch_nodes(e) {
        let f = rd(n);
        let outdated = tree::node_is_outdated(f.mIsObsolete, f.mObsoleteEpoch as i32, epoch);
        h.walk_step(id_of(n), i32::from(outdated));
        if outdated {
            node_set_obsolete(h, n, true, false);
        }
    }
    h.walk(3, true, Some(e), epoch, 0, 0);
}

/// `EETechTreeEpoch::Unlock`: available with its count complete; its nodes available or given the epoch.
pub fn epoch_unlock<H: TechHost + ?Sized>(h: &mut H, t: Tree, e: TechNodeId) {
    h.walk_begin();
    wr(e, |f| {
        f.mIsObsolete = false;
        f.mCurrentSOL = f.mRequiredSOL;
        f.mIsAvailable = true;
    });
    h.update_interface(false);
    let id = id_of(e);
    for n in h.epoch_nodes(e) {
        let count = h.epoch_count();
        let (node_id, action) = store::with(|s, _| {
            let node = view(s, n);
            let available = s.node_data(n).expect("a loaded tech node's data").fields.mAvailableWithEpoch;
            (node.id, tree::unlock_action(&node, &state(s, t, count), available))
        });
        h.walk_step(node_id, action as i32);
        match action {
            EeTechUnlockAction::MakeAvailable => node_make_available(h, n),
            EeTechUnlockAction::SetPrerequisite => {
                h.set_prerequisite(n, id);
            }
            EeTechUnlockAction::Nothing => {}
        }
    }
    h.walk(0, true, Some(e), id, 0, 0);
}

/// `EETechTreeEpoch::ResearchSelf`: available, then researched.
pub fn epoch_research_self<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId) {
    if !rd(e).mIsAvailable {
        wr(e, |f| f.mIsAvailable = true);
    }
    let id = id_of(e);
    h.research_epoch(e, id, None);
}

/// `EETechTreeEpoch::ResearchAll`: the epoch, then its nodes researched with it (every node when asked).
pub fn epoch_research_all<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId, all_nodes: bool) {
    h.walk_begin();
    epoch_research_self(h, e);
    for n in h.epoch_nodes(e) {
        let d = data(n);
        let takes = tree::research_all_takes(d.mResearchedWithEpoch, all_nodes);
        h.walk_step(d.mID as i32, i32::from(takes));
        if takes {
            h.research_node(n, None);
        }
    }
    h.walk(1, true, Some(e), id_of(e), i32::from(all_nodes), 0);
}

/// `EETechTreeEpoch::ResearchKind`: the epoch's nodes of one kind (only those researched with it when asked).
pub fn epoch_research_kind<H: TechHost + ?Sized>(h: &mut H, e: TechNodeId, kind: i32, epoch_only: bool) {
    h.walk_begin();
    for n in h.epoch_nodes(e) {
        let d = data(n);
        let takes = tree::research_kind_takes(d.mKind as i32, kind, epoch_only, d.mResearchedWithEpoch);
        h.walk_step(d.mID as i32, i32::from(takes));
        if takes {
            h.research_node(n, None);
        }
    }
    h.walk(2, true, Some(e), kind, i32::from(epoch_only), 0);
}

/// `EETechTreeEpoch::Research`'s body: a node of the epoch (9 without one) or the epoch itself (its nodes get the
/// epoch, its event, the tree's epoch, the outdated nodes obsolete, the interface, the player).
pub fn epoch_research<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    e: TechNodeId,
    id: i32,
    unit: Option<crate::ids::UnitId>,
) -> i32 {
    let own = id_of(e);
    if id != own {
        return match find(h, e, id) {
            Some(n) => h.research_node(n, unit),
            None => tree::RESULT_REFUSED,
        };
    }
    let count = h.epoch_count();
    let decision = store::with(|s, _| tree::research_epoch(&view(s, e), &state(s, t, count)));
    if !decision.research {
        return decision.result;
    }
    wr(e, |f| f.mIsResearched = true);
    for n in h.epoch_nodes(e) {
        h.set_prerequisite(n, own);
    }
    h.trigger(data(e).mResearchedEvent as i32, own, unit);
    t.set(|f| f.mCurrentEpoch = own as i32);
    tree_obsolete_outdated(h, t);
    h.update_interface(true);
    h.on_researched(own);
    tree::RESULT_RESEARCHED
}

// ---- the tree

fn epoch_in_range<H: TechHost + ?Sized>(h: &mut H, epoch: i32) -> bool {
    epoch >= 0 && epoch < h.epochs()
}

/// `EETechTree::ObsoleteOutdatedNodes`: every epoch up to the current one.
pub fn tree_obsolete_outdated<H: TechHost + ?Sized>(h: &mut H, t: Tree) {
    let mut i = 0;
    while i <= t.get().current {
        let e = h.epoch(i);
        epoch_obsolete_outdated(h, t, e);
        i += 1;
    }
}

/// `EETechTree::MakeObsolete`: in the id's epoch.
pub fn tree_make_obsolete<H: TechHost + ?Sized>(h: &mut H, t: Tree, id: i32) {
    let epoch = h.epoch_of(id);
    if epoch_in_range(h, epoch) {
        let e = h.epoch(epoch);
        epoch_make_obsolete(h, t, e, id);
    }
}

/// `EETechTree::SetPrerequisite`: the id's node in its epoch gets the prerequisite.
pub fn tree_set_prerequisite<H: TechHost + ?Sized>(h: &mut H, id: i32, prerequisite: i32) {
    let epoch = h.epoch_of(id);
    if epoch_in_range(h, epoch) {
        let e = h.epoch(epoch);
        if let Some(n) = find(h, e, id) {
            h.set_prerequisite(n, prerequisite);
        }
    }
}

/// `EETechTree::Research`'s body: in the id's epoch; an epoch updates statistics series 0xc, a node counting toward
/// the next epoch adds to its count.
pub fn tree_research<H: TechHost + ?Sized>(h: &mut H, t: Tree, id: i32, unit: Option<crate::ids::UnitId>) {
    let epoch = h.epoch_of(id);
    let next = t.get().current.wrapping_add(1);
    if !epoch_in_range(h, epoch) {
        return;
    }
    let e = h.epoch(epoch);
    let result = h.research_epoch(e, id, unit);
    let count = h.epoch_count();
    let mut counts = None;
    if (result == tree::RESULT_ALREADY || result == tree::RESULT_RESEARCHED) && !tree::is_epoch_id(id, count) {
        counts = h.node(id).map(|n| data(n).mCountsTowardEpoch);
    }
    let slots = h.epochs();
    match tree::tree_research_after(id, result, count, counts, next, slots) {
        tree::EeTechTreeResearchAfter::EpochStatistics => {
            h.count_epoch();
        }
        tree::EeTechTreeResearchAfter::CountTowardNextEpoch => {
            let e = h.epoch(next);
            h.add_sol(e);
        }
        tree::EeTechTreeResearchAfter::Nothing => {}
    }
}

/// `EETechTree::ResearchToEpoch`: every epoch up to `epoch` unlocked and researched with events off, its kind-7
/// nodes, the epoch's name for the local player.
pub fn tree_research_to_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, epoch: i32) {
    h.capture_epochs(EpochChange::ResearchTo(epoch));
    h.with_epoch_steps(|h, slots| {
        let (local, slots) = if epoch >= 0 && epoch < slots {
            // The local-player query calls out to the game. Refresh the epoch
            // count afterward, as the original walk did.
            (h.is_local(), h.epochs())
        } else {
            (false, slots)
        };
        for step in tree::research_to_epoch_steps(epoch, slots, local) {
            let e = h.epoch(step.epoch);
            h.epoch_step(step.step as i32, step.epoch);
            match step.step {
                tree::EeTechEpochStepKind::Unlock => epoch_unlock(h, t, e),
                tree::EeTechEpochStepKind::ResearchAll => epoch_research_all(h, e, false),
                tree::EeTechEpochStepKind::ResearchSelf => epoch_research_self(h, e),
                tree::EeTechEpochStepKind::ResearchKind7 => epoch_research_kind(h, e, 7, true),
                tree::EeTechEpochStepKind::ShowName => {
                    h.show_epoch_name(id_of(e));
                }
            }
        }
        h.capture_research(epoch, local);
    });
}

/// `EETechTree::SetEpoch`: forward only, statistics series 0xc, research up to it.
pub fn tree_set_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree, epoch: i32) {
    h.capture_epochs(EpochChange::Set(epoch));
    h.walk_begin();
    let slots = h.epochs();
    if !tree::set_epoch_allowed(epoch, slots, t.get().current) {
        h.walk(7, true, None, epoch, 0, 0);
        return;
    }
    t.set(|f| f.mCurrentEpoch = epoch as i32);
    if epoch != 0 {
        h.set_epoch_stat(epoch);
    }
    tree_research_to_epoch(h, t, epoch);
    h.walk(7, true, None, epoch, 0, 1);
}

/// `EETechTree::AdvanceEpoch`: the next epoch unless past the end.
pub fn tree_advance_epoch<H: TechHost + ?Sized>(h: &mut H, t: Tree) {
    h.walk_begin();
    let v = t.get();
    let advance = tree::advance_epoch(v.current, v.end);
    if let Some(epoch) = advance {
        tree_set_epoch(h, t, epoch);
    }
    h.walk(8, true, None, v.current.wrapping_add(1), t.get().end, i32::from(advance.is_some()));
}

/// `EETechTree::SetEpochRange`: the range, research up to its start.
pub fn tree_set_epoch_range<H: TechHost + ?Sized>(h: &mut H, t: Tree, start: i32, end: i32) {
    h.capture_epochs(EpochChange::Range { start, end });
    t.set(|f| {
        f.mStartEpoch = start as i32;
        f.mEndEpoch = end as i32;
    });
    tree_research_to_epoch(h, t, start);
}

/// `EETechTree::ResetEpochRange`: the range and the current epoch, no research.
pub fn tree_reset_epoch_range<H: TechHost + ?Sized>(h: &mut H, t: Tree, start: i32, end: i32) {
    t.set(|f| {
        f.mStartEpoch = start as i32;
        f.mEndEpoch = end as i32;
        f.mCurrentEpoch = start as i32;
    });
    h.set_epoch_stat(start);
}

/// `EETechTree::SetNodeAvailable`: only without a research delay.
pub fn tree_set_node_available<H: TechHost + ?Sized>(h: &mut H, id: i32, value: bool) {
    let n = h.node(id);
    h.walk_begin();
    let action = match n {
        None => 0,
        Some(n) if rd(n).mResearchDelay == 0 => 1,
        Some(_) => 2,
    };
    if let Some(n) = n {
        if tree::node_availability_settable(rd(n).mResearchDelay as i32) {
            wr(n, |f| f.mIsAvailable = value);
        }
    }
    h.walk(9, true, n, id, i32::from(value), action);
}

/// `GetTechIDState` for the saves and the checksum: (researched, obsolete, editor-obsoleted).
fn id_state<H: TreeRecords + ?Sized>(h: &mut H, t: Tree, id: i32) -> Option<(bool, bool, bool)> {
    let n = h.node(id)?;
    let obsolete = is_obsolete(h, t, n);
    let f = rd(n);
    Some((f.mIsResearched, obsolete, f.mScenEditorObsoleted))
}

/// The nodes' ids then the epochs' (`GetNodeIDs` and the epochs' `mData->mID`).
fn all_ids<H: TreeRecords + ?Sized>(h: &mut H) -> Vec<i32> {
    let mut ids = node_ids(h);
    for i in 0..h.epochs() {
        let e = h.epoch(i);
        ids.push(id_of(e));
    }
    ids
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
    /// Resolve each data ID through the catalog just as saved-state reads do.
    pub fn tree_checksum(&self, tree: TechTreeId) -> TreeChecksum {
        let epochs = self.tree_fields(tree).epochs();
        let nodes = epochs.iter().filter_map(|&e| self.lists(e)).flat_map(|l| l.nodes.values());
        let mut last = (false, false);
        let mut missing = 0;
        let entries = nodes.chain(epochs).map(|&record| {
            let id = self.node_data(record).expect("loaded technology").fields.mID;
            if let Some(n) = self.tree_get(tree, id) {
                last = (self.fields(n).mIsResearched, obsolete_in(self, Tree(tree), n, self.epochs.count));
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
pub fn tree_load<H: TreeRecords + TechFile + ?Sized>(h: &mut H, t: Tree, major: u32, minor: u32) -> i32 {
    let mut num_epochs = 0;
    let mut num_ids = 0;
    let mut id = 0;
    let mut researched = false;
    let mut obsolete = false;
    let mut editor = false;
    t.saved(|s| *s = EeTechTreeSaved::default());
    let mut result = h.read_long(&mut num_epochs);
    if result != OK {
        return result;
    }
    let mut v = t.get().before_wonders;
    result = h.read_long(&mut v);
    t.set(|f| f.mEpochsBeforeWonders = v as i32);
    if result != OK {
        return result;
    }
    t.set(|f| f.mIsLoaded = true);
    if num_epochs > h.epochs() {
        h.verify_failed(926);
    }
    result = h.read_long(&mut num_ids);
    if result != OK {
        return result;
    }
    for _ in 0..num_ids.max(0) {
        if h.read_long(&mut id) != OK || h.read_bool(&mut researched) != OK || h.read_bool(&mut obsolete) != OK {
            continue;
        }
        if researched {
            t.saved(|s| s.researched.push(id));
        }
        if obsolete {
            t.saved(|s| s.obsolete.push(id));
        }
        if h.read_bool(&mut editor) == OK && editor {
            t.saved(|s| s.editor_obsoleted.push(id));
        }
    }
    let mut v = t.get().current;
    result = h.read_long(&mut v);
    t.set(|f| f.mCurrentEpoch = v as i32);
    if result == OK {
        let mut v = t.get().start;
        result = h.read_long(&mut v);
        t.set(|f| f.mStartEpoch = v as i32);
        if result == OK {
            let mut v = t.get().end;
            result = h.read_long(&mut v);
            t.set(|f| f.mEndEpoch = v as i32);
        }
    }
    let epochs = if major == 0 && minor < 0xea { 14 } else { num_epochs };
    let mut e = 0;
    while e < epochs && e < h.epochs() {
        let epoch = h.epoch(e);
        let mut sol = rd(epoch).mCurrentSOL as i32;
        h.read_long(&mut sol);
        wr(epoch, |f| {
            f.mCurrentSOL = sol as i32;
            f.mIsCountingSOL = false;
        });
        let entry = (id_of(epoch), sol);
        t.saved(|s| s.sols.push(entry));
        e += 1;
    }
    let current = t.get().current;
    t.saved(|s| {
        let mut e = current;
        while e >= 0 {
            s.researched.insert(0, e);
            e -= 1;
        }
    });
    result
}

/// `EETechTree::Save`: the researched (from the start epoch), obsolete or editor-obsoleted ids with their flags,
/// the epochs, each epoch's counter; the last epoch's write result.
pub fn tree_save<H: TreeRecords + TechFile + ?Sized>(h: &mut H, t: Tree) -> i32 {
    let slots = h.epochs();
    let mut result = h.write_long(slots);
    if result == OK {
        result = h.write_long(t.get().before_wonders);
        if result == OK {
            let start = t.get().start;
            let mut kept = Vec::new();
            for id in all_ids(h) {
                let (researched, obsolete, editor) = id_state(h, t, id).unwrap_or_else(|| {
                    h.verify_failed(1319);
                    (false, false, false)
                });
                let early = h.epoch_of(id) < start;
                if !((!researched || early) && !obsolete && !editor) {
                    kept.push(id);
                }
            }
            result = h.write_long(kept.len() as i32);
            if result == OK {
                for id in kept {
                    if result != OK {
                        break;
                    }
                    let (researched, obsolete, editor) = id_state(h, t, id).unwrap_or((false, false, false));
                    result = h.write_long(id);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(researched);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(obsolete);
                    if result == OK {
                        result = h.write_bool(editor);
                    }
                }
                if result == OK {
                    let v = t.get();
                    result = h.write_long(v.current);
                    if result == OK {
                        result = h.write_long(v.start);
                        if result == OK {
                            result = h.write_long(v.end);
                        }
                    }
                }
            }
        }
    }
    for i in 0..slots {
        let e = h.epoch(i);
        result = h.write_long(rd(e).mCurrentSOL as i32);
        if result != OK {
            h.verify_failed(1381);
        }
    }
    result
}

/// `EETechTree::ApplySavedResearch`: the saved obsolete ids obsoleted (media kept), the researched ones made
/// available and researched.
pub fn tree_apply_saved_research<H: TechHost + ?Sized>(h: &mut H, t: Tree) {
    let saved = t.saved_copy();
    for id in saved.obsolete {
        if let Some(n) = h.node(id) {
            node_set_obsolete(h, n, true, true);
        }
    }
    for id in saved.researched {
        if let Some(n) = h.node(id) {
            wr(n, |f| f.mIsAvailable = true);
            h.research_node(n, None);
        }
    }
}

/// `EETechTree::ApplySavedScenEditorObsoleted`: the saved editor-obsoleted ids set; the nodes obsoleted by default
/// but not in the list cleared (both walks from the last).
pub fn tree_apply_saved_editor_obsoleted<H: TechHost + ?Sized>(h: &mut H, t: Tree) {
    let listed = t.saved_copy().editor_obsoleted;
    let mut cleared = Vec::new();
    for id in node_ids(h).into_iter().rev() {
        let Some(n) = h.node(id) else { continue };
        let d = data(n);
        if !d.mObsoletedByDefault {
            continue;
        }
        if !listed.contains(&(d.mID as i32)) {
            cleared.push(id);
        }
    }
    for id in listed {
        if let Some(n) = h.node(id) {
            node_set_editor_obsoleted(h, n, true, true);
        }
    }
    // the original walks its list from the last entry (the list holds them first to last in reverse id order)
    for id in cleared.into_iter().rev() {
        if let Some(n) = h.node(id) {
            node_set_editor_obsoleted(h, n, false, true);
        }
    }
}

/// `EETechTree::ApplySavedState`: the editor flags, the epoch range, the research, each epoch's saved counter, then
/// every epoch's availability with its counting on, the interface.
pub fn tree_apply_saved_state<H: TechHost + ?Sized>(h: &mut H, t: Tree, apply_obsoleted: bool, apply_research: bool) {
    if apply_obsoleted {
        tree_apply_saved_editor_obsoleted(h, t);
    }
    let v = t.get();
    tree_set_epoch_range(h, t, v.start, v.end);
    if apply_research {
        tree_apply_saved_research(h, t);
    }
    for (epoch, sol) in t.saved_copy().sols {
        if epoch_in_range(h, epoch) {
            let e = h.epoch(epoch);
            wr(e, |f| f.mCurrentSOL = sol as i32);
        }
    }
    for i in 0..h.epochs() {
        let e = h.epoch(i);
        h.update_availability(e);
        wr(e, |f| f.mIsCountingSOL = true);
    }
    h.update_interface(true);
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
pub(crate) fn active_tree(world: &crate::World, player: u64) -> Option<TechTreeId> {
    let slot = world.player_id_of_addr(player as usize)?;
    world.player(slot)?.objects.mTechnologies
}

pub(crate) struct PlayerTechnology(pub i32);
impl crate::units::player::PlayerQuery for PlayerTechnology {
    type Output = Option<TechNodeId>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        world.tech().tree_get(active_tree(world, player)?, self.0)
    }
}

/// Scenario prerequisites require research unless the node produces a unit.
/// Only the availability calculation sees the research flag cleared.
pub(crate) struct ScenarioPrerequisite(pub i32);

impl crate::units::player::PlayerQuery for ScenarioPrerequisite {
    type Output = bool;
    fn read(self, world: &crate::World, player: u64) -> bool {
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
    fn read(self, world: &crate::World, player: u64) -> bool {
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

pub struct TreeWalk<'a> {
    game: &'a dyn TechGame,
    t: Tree,
    walks: crate::tech::capture_rec::Walks,
    epoch_steps: Vec<[i32; 2]>,
}
impl<'a> TreeWalk<'a> {
    pub fn new(game: &'a dyn TechGame, id: TechTreeId) -> Self {
        Self { game, t: Tree(id), walks: Default::default(), epoch_steps: Vec::new() }
    }
}
impl TreeRecords for TreeWalk<'_> {
    fn tree(&self) -> Tree {
        self.t
    }
    fn verify_failed(&mut self, line: i32) {
        self.game.verify_failed(line)
    }
}
impl TechHost for TreeWalk<'_> {
    fn player_index(&mut self) -> i32 {
        self.t.with_ref(|t| t.mPlayerIndex)
    }
    fn research_node(&mut self, n: TechNodeId, unit: Option<crate::ids::UnitId>) -> i32 {
        cap::research_node(self, self.t, n, unit)
    }
    fn research_epoch(&mut self, e: TechNodeId, id: i32, unit: Option<crate::ids::UnitId>) -> i32 {
        cap::research_epoch(self, self.t, e, id, unit)
    }
    fn set_prerequisite(&mut self, n: TechNodeId, id: i32) {
        cap::set_prerequisite(self, self.t, n, id)
    }
    fn add_sol(&mut self, e: TechNodeId) {
        cap::add_sol(self, self.t, e)
    }
    fn update_availability(&mut self, e: TechNodeId) {
        cap::update_availability(self, self.t, e)
    }
    fn walk_begin(&mut self) {
        if crate::app::capture::ee_app_capture_active() {
            self.walks.begin();
        }
    }
    fn walk_step(&mut self, id: i32, action: i32) {
        self.walks.step(id, action);
    }
    fn walk(&mut self, kind: i32, with_tree: bool, node: Option<TechNodeId>, a: i32, b: i32, result: i32) {
        let steps = self.walks.finish();
        cap::walk(self, self.t, cap::Walk { kind, with_tree, node, a, b, result }, &steps);
    }
    fn capture_epochs(&mut self, change: EpochChange) {
        cap::epochs_record(self, self.t, change)
    }
    fn with_epoch_steps(&mut self, run: impl FnOnce(&mut Self, i32)) {
        let (_suppression, slots) =
            store::with(|store, _| (store.events.suppress(), store.tree_fields(self.t.0).epochs().len() as i32));
        self.epoch_steps.clear();
        run(self, slots);
    }
    fn epoch_step(&mut self, step: i32, epoch: i32) {
        if crate::app::capture::ee_app_capture_active() {
            self.epoch_steps.push([step, epoch]);
        }
    }
    fn capture_research(&mut self, epoch: i32, local: bool) {
        let steps = std::mem::take(&mut self.epoch_steps);
        cap::research_to_epoch_record(self, self.t, epoch, local, &steps)
    }
    fn effect_count(&mut self, n: TechNodeId) -> i32 {
        store::with(|store, _| store.research_step(n, None, None).0 as i32)
    }
    fn effect(&mut self, n: TechNodeId, index: i32) -> crate::scenario::event::EeScenarioEvEffect {
        store::with(|store, _| {
            store.research_step(n, Some(index as usize), Some(100000)).1.and_then(|step| step.effect)
        })
        .unwrap_or_default()
    }
    fn trigger(&mut self, event: i32, id: i32, unit: Option<crate::ids::UnitId>) {
        self.game.trigger(self.t.0, event, id, unit)
    }
    fn update_interface(&mut self, changed: bool) {
        self.game.update_interface(self.t.0, changed)
    }
    fn on_researched(&mut self, id: i32) {
        self.game.on_researched(self.t.0, id)
    }
    fn count_research(&mut self) {
        self.game.count_research(self.t.0)
    }
    fn count_epoch(&mut self) {
        self.game.count_epoch(self.t.0)
    }
    fn set_epoch_stat(&mut self, epoch: i32) {
        self.game.set_epoch_stat(self.t.0, epoch)
    }
    fn unload_unit_media(&mut self, class: i32) {
        self.game.unload_unit_media(self.t.0, class)
    }
    fn is_local(&mut self) -> bool {
        self.game.is_local(self.t.0)
    }
    fn show_epoch_name(&mut self, id: i32) {
        self.game.show_epoch_name(self.t.0, id)
    }
    fn needs_unit_media(&mut self, node: TechNodeId) -> bool {
        self.game.needs_unit_media(node)
    }
    fn media(
        &mut self,
        areas: &crate::tech::area_records::AreaRecords,
        player: usize,
        kind: Media,
        id: i32,
        load: bool,
    ) {
        self.game.media(areas, player, kind, id, load)
    }
}
/// Save streams need the tree's own records and a file, never gameplay callbacks.
struct Archive {
    tree: Tree,
    file: crate::units::player_save::SaveCtx,
}
impl TreeRecords for Archive {
    fn tree(&self) -> Tree {
        self.tree
    }
    fn verify_failed(&mut self, line: i32) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line as u32, "false");
    }
}
impl TechFile for Archive {
    fn read_long(&mut self, value: &mut i32) -> i32 {
        crate::units::save_prim::SaveIo::read_long(&mut self.file, value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        crate::units::save_prim::SaveIo::read_bool(&mut self.file, value)
    }
    fn write_long(&mut self, value: i32) -> i32 {
        crate::units::save_prim::SaveIo::write_long(&mut self.file, value)
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        crate::units::save_prim::SaveIo::write_bool(&mut self.file, value)
    }
}

pub(crate) fn load_player_tree(
    id: TechTreeId,
    file: crate::units::player_save::SaveCtx,
    (major, minor): (u32, u32),
) -> i32 {
    let tree = Tree(id);
    tree_load(&mut Archive { tree, file }, tree, major, minor)
}

pub(crate) fn save_player_tree(id: TechTreeId, file: crate::units::player_save::SaveCtx) -> i32 {
    let tree = Tree(id);
    tree_save(&mut Archive { tree, file }, tree)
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

/// The node operations of [`ee_tech_walk_node`] (`a`, `b`: the C++ arguments).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechNodeOp {
    /// `SetPrerequisite(a)`'s body
    SetPrerequisite = 2,
    MakeAvailable = 3,
    /// `ResearchNode(unit)`'s body: its result
    Research = 4,
    /// `SetScenEditorObsoleted(a, b)`
    SetEditorObsoleted = 5,
    /// `SetObsolete(a, b)`
    SetObsolete = 6,
    /// `DependsOn(a)` (0/1)
    DependsOn = 7,
    /// `LoadMedia(unit)` (`a` 1) or `UnloadMedia(unit)` (`a` 0); `unit` is the player (node_media.rs)
    Media = 8,
}

/// Arguments resolved before a tree walk can invoke gameplay callbacks.
/// Research keeps the arena generation. Media operations use the player directly.
pub struct WalkActor {
    pub researcher: Option<crate::ids::UnitId>,
    pub player: usize,
}

/// A node's (or an epoch's) operation of the tree `t` (`ctx`); its answer, else 0.
#[allow(clippy::too_many_arguments)]
pub fn ee_tech_walk_node(
    game: &dyn TechGame,
    op: EeTechNodeOp,
    t: TechTreeId,
    n: TechNodeId,
    a: i32,
    b: bool,
    actor: WalkActor,
) -> i32 {
    let t = Tree(t);
    let h = &mut TreeWalk::new(game, t.0);
    match op {
        EeTechNodeOp::SetPrerequisite => crate::tech::nodes_capture::set_prerequisite(h, t, n, a),
        EeTechNodeOp::MakeAvailable => node_make_available(h, n),
        EeTechNodeOp::Research => return crate::tech::nodes_capture::research_node(h, t, n, actor.researcher),
        EeTechNodeOp::SetEditorObsoleted => node_set_editor_obsoleted(h, n, a != 0, b),
        EeTechNodeOp::SetObsolete => node_set_obsolete(h, n, a != 0, b),
        EeTechNodeOp::DependsOn => return i32::from(node_depends_on(h, n, a)),
        EeTechNodeOp::Media => crate::tech::node_media::node_media(h, n, actor.player, a != 0),
    }
    0
}

/// The epoch operations of [`ee_tech_walk_epoch`].
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechEpochOp {
    /// `AddSOL`'s body
    AddSol = 0,
    /// `UpdateAvailability`'s body
    UpdateAvailability = 1,
    /// `MakeObsolete(a)`
    MakeObsolete = 2,
    ObsoleteOutdated = 3,
    Unlock = 4,
    ResearchSelf = 5,
    /// `ResearchAll(b)`
    ResearchAll = 6,
    /// `ResearchKind(a, b)`
    ResearchKind = 7,
    /// `Research(a, unit)`'s body: its result
    Research = 8,
    /// `LoadMediaOfKind(a)` (`b` true) or `UnloadMediaOfKind(a)`; `unit` is the tree's player (node_media.rs)
    MediaOfKind = 9,
}

/// An epoch's operation; `Research`'s result, else 0.
#[allow(clippy::too_many_arguments)]
pub fn ee_tech_walk_epoch(
    game: &dyn TechGame,
    op: EeTechEpochOp,
    t: TechTreeId,
    e: TechNodeId,
    a: i32,
    b: bool,
    actor: WalkActor,
) -> i32 {
    let t = Tree(t);
    let h = &mut TreeWalk::new(game, t.0);
    match op {
        EeTechEpochOp::AddSol => crate::tech::nodes_capture::add_sol(h, t, e),
        EeTechEpochOp::UpdateAvailability => crate::tech::nodes_capture::update_availability(h, t, e),
        EeTechEpochOp::MakeObsolete => epoch_make_obsolete(h, t, e, a),
        EeTechEpochOp::ObsoleteOutdated => epoch_obsolete_outdated(h, t, e),
        EeTechEpochOp::Unlock => epoch_unlock(h, t, e),
        EeTechEpochOp::ResearchSelf => epoch_research_self(h, e),
        EeTechEpochOp::ResearchAll => epoch_research_all(h, e, b),
        EeTechEpochOp::ResearchKind => epoch_research_kind(h, e, a, b),
        EeTechEpochOp::Research => return crate::tech::nodes_capture::research_epoch(h, t, e, a, actor.researcher),
        EeTechEpochOp::MediaOfKind => crate::tech::node_media::epoch_media_of_kind(h, e, a, b, actor.player),
    }
    0
}

/// Resolve the adapter at the same time as the player tree. The tree's
/// generation remains part of the binding when the world borrow ends.
pub(crate) struct BoundTree {
    id: TechTreeId,
    game: std::sync::Arc<dyn TechGame>,
}

impl BoundTree {
    pub(crate) fn resolve(store: &store::TechStore, id: TechTreeId) -> Option<Self> {
        Some(Self { id, game: store.tree(id)?.game.clone()? })
    }

    pub(crate) fn walk(&self) -> TreeWalk<'_> {
        TreeWalk::new(self.game.as_ref(), self.id)
    }
}

/// Published player lookup. Staged players must supply their own tree ID.
pub(crate) struct ActiveTree;
impl crate::units::player::PlayerQuery for ActiveTree {
    type Output = Option<BoundTree>;
    fn read(self, world: &crate::World, player: u64) -> Self::Output {
        BoundTree::resolve(world.tech(), active_tree(world, player)?)
    }
}

// Each top-level mutation starts with empty capture state. Nested operations
// keep using that same host so capture depth and callbacks stay ordered.
impl TreeWalk<'_> {
    pub fn research(mut self, id: i32, researcher: Option<crate::ids::UnitId>) {
        let t = self.t;
        cap::research(&mut self, t, id, researcher);
    }
    pub fn set_epoch(mut self, epoch: i32) {
        let t = self.t;
        tree_set_epoch(&mut self, t, epoch);
    }
    pub fn advance_epoch(mut self) {
        let t = self.t;
        tree_advance_epoch(&mut self, t);
    }
    pub fn reset_epoch_range(mut self, start: i32, end: i32) {
        let t = self.t;
        tree_reset_epoch_range(&mut self, t, start, end);
    }
    pub fn apply_saved_state(mut self, apply_obsoleted: bool, apply_research: bool) {
        let t = self.t;
        tree_apply_saved_state(&mut self, t, apply_obsoleted, apply_research);
    }
    pub(crate) fn set_node_available(mut self, id: i32, on: bool) {
        tree_set_node_available(&mut self, id, on);
    }
    #[cfg(not(test))]
    pub(crate) fn make_obsolete(mut self, id: i32) {
        let t = self.t;
        tree_make_obsolete(&mut self, t, id);
    }
    #[cfg(not(test))]
    pub(crate) fn require(mut self, id: i32, prerequisite: i32) {
        tree_set_prerequisite(&mut self, id, prerequisite);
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

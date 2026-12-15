//! The tech tree's objects read and changed (player/tech lane, round 3; sim-records lane): a tree is its Rust record
//! (an address, for now), a node or an epoch is a [`TechNodeId`] into the world's tech store (ee_sim tech store.rs,
//! made and freed by tree_objects.rs); the virtual members the original dispatched on the class (an epoch's
//! GetIsObsolete, GetCost, GetBuildTime, LoadMedia and UnloadMedia, its destructor) dispatch here on whether the node
//! has an epoch's lists.

use std::ffi::c_void;

use ee_sim::ids::{TechNodeId, TechTreeId};
use ee_sim::tech::nodes::{
    ee_tech_walk_node, ee_tech_walk_tree, EeTechNodeDataFields, EeTechNodeFields, EeTechNodeOp, EeTechTreeFields,
    EeTechTreeOp,
};
use ee_sim::tech::store;
use ee_sim::tech::tree_objects as to;

use crate::gamecpp::P;

/// The tree a host handle names ([`TechTreeId::to_raw`]; None for 0).
pub(crate) fn tree_id(tree: P) -> Option<TechTreeId> {
    TechTreeId::from_raw(tree as u64)
}

/// The live tree a host handle names.
pub(crate) fn live_tree(tree: P) -> TechTreeId {
    tree_id(tree).expect("a live tech tree")
}

/// Reads a live tree's fields in a short window (no host calls inside `f`).
pub(crate) fn with_tree<R>(tree: P, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
    store::with_tree(live_tree(tree), f)
}

/// Mutates a live tree's fields in a short window (no host calls inside `f`).
pub(crate) fn with_tree_mut<R>(tree: P, f: impl FnOnce(&mut EeTechTreeFields) -> R) -> R {
    store::with_tree_mut(live_tree(tree), f)
}

/// The node a UI or host handle names ([`TechNodeId::to_raw`]; None for 0).
pub(crate) fn node_of_handle(handle: usize) -> Option<TechNodeId> {
    TechNodeId::from_raw(handle as u64)
}

/// A node's UI or host handle (0: none).
pub(crate) fn handle_of(node: Option<TechNodeId>) -> usize {
    node.map_or(0, |n| n.to_raw() as usize)
}

/// The node a UI or host handle names (the callers pass a live one).
#[cfg(not(test))]
pub(crate) fn live(handle: usize) -> TechNodeId {
    node_of_handle(handle).expect("a live tech node")
}

/// The node's record (a copy).
pub(crate) fn nf(node: TechNodeId) -> EeTechNodeFields {
    store::fields(node)
}

/// Changes the node's record.
pub(crate) fn update<R>(node: TechNodeId, f: impl FnOnce(&mut EeTechNodeFields) -> R) -> R {
    store::update(node, f)
}

/// Whether the node has data.
pub(crate) fn has_data(node: TechNodeId) -> bool {
    nf(node).mData.is_some()
}

/// The node's data's record (a copy; the node has data: the load made it).
pub(crate) fn nd(node: TechNodeId) -> EeTechNodeDataFields {
    store::data_fields(node).expect("a loaded tech node's data")
}

/// Changes the node's data (with its unit classes; the node has data).
pub(crate) fn update_data<R>(node: TechNodeId, f: impl FnOnce(&mut store::TechNodeData) -> R) -> R {
    store::with_mut(|s| f(s.node_data_mut(node).expect("a loaded tech node's data")))
}

/// The node's tree (`mTree`).
pub(crate) fn tree_of(node: TechNodeId) -> P {
    to::tree_raw(nf(node).mTree)
}

pub(crate) fn set_tree(node: TechNodeId, tree: P) {
    update(node, |n| n.mTree = tree_id(tree));
}

/// The research command's icon.
#[cfg(not(test))]
pub(crate) fn button(node: TechNodeId) -> P {
    nf(node).mButton.raw()
}

/// `mButton = EEButtonObject::Get(id)`.
pub(crate) fn set_button_id(node: TechNodeId, id: i32) {
    let button = ee_sim::world::unit_class_fields::ButtonHandle::from_index(id);
    update(node, |n| n.mButton = button);
}

/// `mData = new RTSTechTreeNodeData()`.
pub(crate) fn data_new(node: TechNodeId) {
    to::data_new(node);
}

/// `delete std::exchange(mData, nullptr)` (its data the load made: not shared with a live copy, Unload's contract).
pub(crate) fn data_delete(node: TechNodeId) {
    to::data_delete(node);
}

/// `new EETechTreeNode`.
pub(crate) fn node_new() -> TechNodeId {
    to::node_new(false)
}

pub(crate) fn is_epoch(node: TechNodeId) -> bool {
    to::is_epoch(node)
}

/// `mEpochs.size()`.
pub(crate) fn epoch_count(tree: P) -> i64 {
    with_tree(tree, |t| t.epochs().len() as i64)
}

/// `&mEpochs[i]` (an index on the list).
pub(crate) fn epoch_at(tree: P, i: i64) -> TechNodeId {
    with_tree(tree, |t| t.epoch(i).expect("an epoch on the tree's list"))
}

/// `mEpochs.Resize(n)`: new epochs until there are `n`.
pub(crate) fn epochs_resize(tree: P, n: i64) {
    let tid = live_tree(tree);
    store::with_mut(|s| s.grow_epochs(tid, n.max(0) as usize));
}

/// `Get(id)`.
pub(crate) fn get(tree: P, id: i32) -> Option<TechNodeId> {
    store::tree_get(tree_id(tree)?, id)
}

/// `tree->Get(id)->mData` (a copy; the callers ask for the tree's own node, which has data).
#[cfg_attr(test, allow(dead_code))] // the screens' (not built for the tests)
pub(crate) fn tree_data(tree: P, id: i32) -> EeTechNodeDataFields {
    nd(get(tree, id).expect("the tree's tech node"))
}

/// The player's tree (`mTechnologies`; 0 without one).
pub(crate) fn player_tree(player: P) -> P {
    to::player_tree(player)
}

/// `EETechTreeNode::Walk`: a node's (or an epoch's) operation over its tree.
pub(crate) fn walk(node: TechNodeId, op: EeTechNodeOp, a: i32, b: bool, unit: P) -> i32 {
    let tree = tree_of(node);
    let actor = ee_sim::tech::nodes::WalkActor { researcher: None, player: unit };
    ee_tech_walk_node(&super::host::Game, op, live_tree(tree), node, a, b, actor)
}

/// `EETechTree::Walk`.
pub(crate) fn tree_walk(tree: P, op: EeTechTreeOp, a: i32, b: i32) -> i32 {
    ee_tech_walk_tree(&super::host::Game, op, live_tree(tree), a, b, None)
}

/// The virtual `GetIsAvailable` (an epoch's answer is the walk's too).
pub(crate) fn is_available(node: TechNodeId) -> bool {
    walk(node, EeTechNodeOp::IsAvailable, 0, false, 0) != 0
}

/// The virtual `GetIsObsolete`: an epoch's flag, a node's walk.
pub fn ee_gamecpp_tech_obj_obsolete(node: TechNodeId) -> bool {
    if is_epoch(node) {
        return nf(node).mIsObsolete;
    }
    walk(node, EeTechNodeOp::IsObsolete, 0, false, 0) != 0
}

/// The virtual `GetCost`: an epoch's or a node's.
pub fn ee_gamecpp_tech_obj_cost(node: TechNodeId, resource: i32, unit_class: i32, scale: f32) -> i32 {
    store::with(|_, world| ee_sim::tech::pricing::PreparedCost::in_world(world, node, unit_class))
        .resource(resource, scale)
}

/// The virtual `LoadMedia` (`load`) and `UnloadMedia`: an epoch's (its buildings' unit classes, then its own), a
/// node's walk.
pub fn ee_gamecpp_tech_obj_media(node: TechNodeId, player: *mut c_void, load: bool) {
    match (is_epoch(node), load) {
        (true, true) => super::host::ee_gamecpp_tech_epoch_load_media(node, player),
        (_, false) => to::unload_media(node, player as P),
        _ => {
            walk(node, EeTechNodeOp::Media, load as i32, false, player as P);
        }
    }
}

/// `GetUnitClass(i)`: the node data's unit class `i`, its default class past the end.
pub(crate) fn unit_class(node: TechNodeId, i: usize) -> i32 {
    to::unit_class(node, i)
}

/// The database's global tech tree (`gTechTree`, owned by the world's tech store).
pub(crate) fn global_tree() -> P {
    store::global_tree().to_raw() as P
}

/// The saved game's version.
#[cfg(not(test))]
pub(crate) fn save_version() -> (u32, u32) {
    use crate::gamecpp::global_objects::{kSaveGameMajorVersion, kSaveGameMinorVersion};
    (kSaveGameMajorVersion, kSaveGameMinorVersion)
}

// ---- the world's reads the tree's bodies make (were EETechTree.cpp's host cases), through the world views

/// `EEUnitClassCount()`.
pub(crate) fn class_count() -> i64 {
    ee_sim::world::unit_class::class_table_len() as i64
}

/// `gUnitClassTable[i]` (0: none).
pub(crate) fn class_at(i: i64) -> P {
    usize::try_from(i).map_or(0, crate::gamecpp::records::uc_at)
}

#[cfg(not(test))]
pub(crate) fn class_type(class: P) -> i64 {
    crate::gamecpp::records::try_with_class(class, |c| i64::from(c.fields.mUnitType)).unwrap_or(0)
}

/// Class `i`'s `mTechnology` (`kTechNone` without the class).
pub(crate) fn class_technology(i: i64) -> i64 {
    usize::try_from(i)
        .ok()
        .and_then(|index| crate::gamecpp::records::with_class_at(index, |class| class.technology()))
        .unwrap_or(100000)
}

/// `gWorld.GetPlayer(i)` (0: none).
pub fn world_player(i: i64) -> P {
    crate::gamecpp::records::PublishedWorld::capture().at(i)
}

/// A player's `mPlayerID`.
pub(crate) fn player_id(player: P) -> i64 {
    ee_sim::units::player::with_player(player as u64, |p| i64::from(p.raw_id())).unwrap_or_default()
}

/// The tree's `mCurrentEpoch`.
pub(crate) fn current_epoch(tree: P) -> i64 {
    with_tree(tree, |t| t.mCurrentEpoch as i64)
}

/// The tree's `mIsLoaded`.
pub(crate) fn is_loaded(tree: P) -> bool {
    with_tree(tree, |t| t.mIsLoaded)
}

/// The node data's `mKind`.
pub(crate) fn data_kind(node: TechNodeId) -> i64 {
    nd(node).mKind as i64
}

/// The node's `mIsAllowed`.
pub(crate) fn allowed(node: TechNodeId) -> bool {
    nf(node).mIsAllowed
}

pub(crate) fn set_allowed(node: TechNodeId, value: bool) {
    update(node, |n| n.mIsAllowed = value);
}

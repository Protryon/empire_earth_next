//! Store-backed views of a player’s tech tree, epochs, nodes and computer-player fields.
#![allow(clippy::unnecessary_cast)]

use std::marker::PhantomData;

use crate::cp::fields::EeCpFields;
use crate::ids::{TechNodeId, TechTreeId};
use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeFields};
use crate::tech::store;
use crate::world::view::{PlayerView, Record, RecordRead};

/// A player's tech tree: its id in the world's tech store.
#[derive(Clone, Copy)]
pub struct TechTreeView<'t> {
    id: TechTreeId,
    _t: PhantomData<&'t RecordRead>,
}

/// A node of a tech tree (an `EETechTreeNode*`; an epoch is one too): its id in the world's tech store, read
/// there on each call (copies: no borrow of the store lives).
#[derive(Clone, Copy)]
pub struct NodeView<'t> {
    id: TechNodeId,
    _t: PhantomData<&'t RecordRead>,
}

impl<'t> PlayerView<'t> {
    /// `mTechnologies` (None: the player has no tree yet)
    pub fn tech_tree(&self) -> Option<TechTreeView<'t>> {
        let id = self.player().objects.mTechnologies?;
        Some(TechTreeView { id, _t: PhantomData })
    }
    /// The computer player's record (`EeCpFields`), when this player object is a computer player.
    pub fn computer_fields(&self) -> Record<'t, EeCpFields> {
        let cp = self.player().computer.as_ref().expect("ee_sim::world: player is not a computer player");
        Record::from_ref(&cp.fields)
    }
}

impl<'t> TechTreeView<'t> {
    /// The view of the tree `id`.
    pub fn of_id(token: &'t RecordRead, id: TechTreeId) -> Self {
        let _ = token;
        TechTreeView { id, _t: PhantomData }
    }
    /// The view of the tree `handle` ([`TechTreeId::to_raw`]; None for 0).
    pub fn of(token: &'t RecordRead, handle: u64) -> Option<Self> {
        TechTreeId::from_raw(handle).map(|id| Self::of_id(token, id))
    }
    /// The tree's id in the world's tech store.
    pub fn tree_id(&self) -> TechTreeId {
        self.id
    }
    pub fn handle(&self) -> u64 {
        self.id.to_raw()
    }
    /// Reads the tree's record (`EeTechTreeFields`) in a short window.
    pub fn with_fields<R>(&self, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        store::with_tree(self.id, f)
    }
    /// Changes the tree's record (a write through a view: the scenario hosts' statements).
    pub fn update<R>(&self, f: impl FnOnce(&mut EeTechTreeFields) -> R) -> R {
        store::with_tree_mut(self.id, f)
    }
    /// `mCurrentEpoch`
    pub fn current_epoch(&self) -> i64 {
        store::with_tree(self.id, |t| t.mCurrentEpoch as i64)
    }

    fn node_of(r: Option<TechNodeId>) -> Option<NodeView<'t>> {
        r.map(|id| NodeView { id, _t: PhantomData })
    }

    /// `mEpochs.size()`
    pub fn epochs(&self) -> i64 {
        self.with_fields(|tree| tree.epochs().len() as i64)
    }
    pub fn epoch(&self, index: i64) -> Option<NodeView<'t>> {
        Self::node_of(self.with_fields(|tree| tree.epoch(index)))
    }
    pub fn node(&self, id: i64) -> Option<NodeView<'t>> {
        Self::node_of(store::tree_get(self.id, id as i32))
    }
    /// `GetEpochNodeIDs(epoch, out)`: the epoch's node ids (its map's keys, in order) appended to `out`; nothing for
    /// an epoch off the list (`kTechEpochPrehistoric` is 0)
    pub fn epoch_node_ids(&self, epoch: i64, out: &mut Vec<i32>) {
        let Some(e) = self.epoch(epoch) else { return };
        // a node's key is its data's id (EETechTreeEpoch::Load inserts it so)
        out.extend(store::epoch_node_ids(e.id));
    }
}

impl<'t> NodeView<'t> {
    /// The view of the node `id`.
    pub fn of_id(token: &'t RecordRead, id: TechNodeId) -> Self {
        let _ = token;
        NodeView { id, _t: PhantomData }
    }
    /// The view of the node a host call names by its handle ([`TechNodeId::to_raw`]; None for 0).
    pub fn of(token: &'t RecordRead, handle: u64) -> Option<Self> {
        TechNodeId::from_raw(handle).map(|id| Self::of_id(token, id))
    }
    /// The node's id in the world's tech store.
    pub fn node_id(&self) -> TechNodeId {
        self.id
    }
    /// The node's handle for a host call ([`TechNodeId::to_raw`]).
    pub fn handle(&self) -> u64 {
        self.id.to_raw()
    }
    /// The node's record (`EeTechNodeFields`, a copy)
    pub fn fields(&self) -> EeTechNodeFields {
        store::fields(self.id)
    }
    /// Changes the node's record (a write through a view: the scenario hosts' statements).
    pub fn update<R>(&self, f: impl FnOnce(&mut EeTechNodeFields) -> R) -> R {
        store::update(self.id, f)
    }
    /// `mData`'s record (`EeTechNodeDataFields`, a copy; None while the node has no data)
    pub fn data(&self) -> Option<EeTechNodeDataFields> {
        store::data_fields(self.id)
    }
    /// `mData->mID` (-1 without data)
    pub fn id(&self) -> i64 {
        self.data().map_or(-1, |d| d.mID as i64)
    }
    /// `mIsResearched`
    pub fn researched(&self) -> bool {
        self.fields().mIsResearched
    }
    /// `mEpoch`, `mObsoleteEpoch`
    pub fn epoch(&self) -> i64 {
        self.fields().mEpoch as i64
    }
    pub fn obsolete_epoch(&self) -> i64 {
        self.fields().mObsoleteEpoch as i64
    }
    /// an epoch's `GetRequiredSOL()`, `GetCurrentSOL()` (plain members)
    pub fn required_sol(&self) -> i64 {
        self.fields().mRequiredSOL as i64
    }
    pub fn current_sol(&self) -> i64 {
        self.fields().mCurrentSOL as i64
    }
    /// `GetNumUnitClasses()`: `mData->mUnitClasses.size()` (0 without data)
    pub fn unit_classes_len(&self) -> usize {
        store::with(|s, _| s.node_data(self.id).map_or(0, |d| d.unit_classes().len()))
    }
    /// `mData->Contains(class)` (false without data)
    pub fn contains_class(&self, class: i32) -> bool {
        store::with(|s, _| s.node_data(self.id).is_some_and(|d| d.contains_class(class)))
    }
    /// `GetUnitClass(i)`: `mData->mUnitClasses[i]`, `mData->mDefaultUnitClass` past the end (0 without data)
    pub fn unit_class(&self, i: usize) -> i64 {
        store::with(|s, _| s.node_data(self.id).map_or(0, |d| d.unit_class(i) as i64))
    }
}

#[cfg(test)]
#[path = "tech_view_tests.rs"]
mod tests;

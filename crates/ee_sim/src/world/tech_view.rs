//! Store-backed views of a player’s tech tree, epochs, nodes and computer-player fields.
#![allow(clippy::unnecessary_cast)]

use crate::cp::fields::EeCpFields;
use crate::ids::{TechNodeId, TechTreeId};
use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeFields};
use crate::tech::store;
use crate::world::view::{PlayerView, Record};

/// A player's tech tree: its id in the world's tech store.
#[derive(Clone, Copy)]
pub struct TechTreeView<'t> {
    id: TechTreeId,
    store: &'t store::TechStore,
}

/// A node of a tech tree (an `EETechTreeNode*`; an epoch is one too): its id in the world's tech store, read
/// there on each call (copies: no borrow of the store lives).
#[derive(Clone, Copy)]
pub struct NodeView<'t> {
    id: TechNodeId,
    store: &'t store::TechStore,
}

impl<'t> PlayerView<'t> {
    /// The player record stores the ID; resolving it requires the corresponding arena.
    pub fn tech_tree_id(&self) -> Option<TechTreeId> {
        self.player().objects.mTechnologies
    }

    pub fn tech_tree_in<'w>(&self, world: &'w crate::World) -> Option<TechTreeView<'w>> {
        self.tech_tree_id().map(|id| TechTreeView::from_world(world, id))
    }

    pub fn epoch_for(&self, owner: &dyn crate::world::game_hooks::GameWorld) -> Option<i32> {
        let id = self.tech_tree_id()?;
        Some(owner.inspect(|world| world.tech().tree_fields(id).mCurrentEpoch))
    }

    /// The computer player's record (`EeCpFields`), when this player object is a computer player.
    pub fn computer_fields(&self) -> Record<'t, EeCpFields> {
        let cp = self.player().computer.as_ref().expect("ee_sim::world: player is not a computer player");
        Record::from_ref(&cp.fields)
    }
}

impl<'t> TechTreeView<'t> {
    /// The view of the tree `id` in `store`.
    pub fn from_store(store: &'t store::TechStore, id: TechTreeId) -> Self {
        TechTreeView { id, store }
    }
    /// The view of the tree `id` in `world`.
    pub fn from_world(world: &'t crate::World, id: TechTreeId) -> Self {
        Self::from_store(world.tech(), id)
    }
    /// The tree's id in the world's tech store.
    pub fn tree_id(&self) -> TechTreeId {
        self.id
    }
    pub fn handle(&self) -> u64 {
        self.id.to_raw()
    }
    /// Reads the tree's record (`EeTechTreeFields`) from `world`.
    pub fn with_fields_in<R>(&self, world: &crate::World, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        f(world.tech().tree_fields(self.id))
    }
    /// Reads the tree's record (`EeTechTreeFields`) in a short window.
    pub fn with_fields<R>(&self, f: impl FnOnce(&EeTechTreeFields) -> R) -> R {
        f(self.store.tree_fields(self.id))
    }
    /// `mCurrentEpoch` in `world`.
    pub fn current_epoch_in(&self, world: &crate::World) -> i64 {
        world.tech().tree_fields(self.id).mCurrentEpoch as i64
    }
    /// `mCurrentEpoch`
    pub fn current_epoch(&self) -> i64 {
        self.with_fields(|t| t.mCurrentEpoch as i64)
    }

    pub fn node_in(&self, world: &'t crate::World, id: i64) -> Option<NodeView<'t>> {
        world.tech().tree_get(self.id, id as i32).map(|id| NodeView::from_world(world, id))
    }

    pub fn node(&self, id: i64) -> Option<NodeView<'t>> {
        self.store.tree_get(self.id, id as i32).map(|id| NodeView::from_store(self.store, id))
    }
}

impl<'t> NodeView<'t> {
    /// The view of the node `id` in `store`.
    pub fn from_store(store: &'t store::TechStore, id: TechNodeId) -> Self {
        NodeView { id, store }
    }
    /// The view of the node `id` in `world`.
    pub fn from_world(world: &'t crate::World, id: TechNodeId) -> Self {
        Self::from_store(world.tech(), id)
    }
    /// The node's id in the world's tech store.
    pub fn node_id(&self) -> TechNodeId {
        self.id
    }
    /// The node's handle for a host call ([`TechNodeId::to_raw`]).
    pub fn handle(&self) -> u64 {
        self.id.to_raw()
    }
    /// The node's record (`EeTechNodeFields`, a copy) in `world`.
    pub fn fields_in(&self, world: &crate::World) -> EeTechNodeFields {
        *world.tech().fields(self.id)
    }
    /// The node's record (`EeTechNodeFields`, a copy)
    pub fn fields(&self) -> EeTechNodeFields {
        *self.store.fields(self.id)
    }
    /// `mData`'s record (`EeTechNodeDataFields`, a copy) in `world`.
    pub fn data_in(&self, world: &crate::World) -> Option<EeTechNodeDataFields> {
        world.tech().node_data(self.id).map(|d| d.fields)
    }
    /// `mData`'s record (`EeTechNodeDataFields`, a copy; None while the node has no data)
    pub fn data(&self) -> Option<EeTechNodeDataFields> {
        self.store.node_data(self.id).map(|d| d.fields)
    }
    /// `mData->mID` (-1 without data)
    pub fn id(&self) -> i64 {
        self.data().map_or(-1, |d| d.mID as i64)
    }
    /// `mIsResearched`
    pub fn researched(&self) -> bool {
        self.fields().mIsResearched
    }
}

#[cfg(test)]
#[path = "tech_view_tests.rs"]
mod tests;

//! Player trees own epoch and node records, but share class data and buttons
//! with the database. Never hold the tech store over a media callback.
use super::*;
use crate::tech::store::TechStore;
use ee_base::string_ids::IDS_PREHISTORIC_AGE;

impl TechStore {
    /// Database and player trees start with the current catalog's epoch count.
    pub fn initialize_tree(&mut self, tree: TechTreeId) {
        let count = self.epochs.count;
        *self.tree_fields_mut(tree) = EeTechTreeFields {
            end_epoch: count - 1,
            epoch_name_id: IDS_PREHISTORIC_AGE as i32,
            epochs_before_wonders: 1,
            ..Default::default()
        };
        self.grow_epochs(tree, count.max(0) as usize);
    }

    pub fn grow_epochs(&mut self, tree: TechTreeId, count: usize) {
        while self.tree_fields(tree).epochs().len() < count {
            let e = self.new_node(true);
            self.tree_fields_mut(tree).epochs_mut().push(e);
        }
    }

    pub(crate) fn create_player_tree(&mut self) -> TechTreeId {
        let id = self.new_tree();
        self.initialize_tree(id);
        id
    }

    pub(crate) fn begin_copy(&mut self, tree: TechTreeId) -> Option<ReplaceEpoch> {
        let source = self.global_tree();
        assert_ne!(tree, source);
        let src = self.tree_fields(source);
        let (cur, start, end, idx, player, n) =
            (src.current_epoch, src.start_epoch, src.end_epoch, src.player_index, src.player, src.epochs().len());
        let dst = self.tree_fields_mut(tree);
        dst.current_epoch = cur;
        dst.start_epoch = start;
        dst.end_epoch = end;
        dst.player_index = idx;
        dst.player = player;
        self.grow_epochs(tree, n);
        self.copy_epochs(tree, source, 0..n)
    }

    /// A fresh tree has no children to destroy, so the whole copy stays
    /// under one borrow. A reset pauses at each populated epoch, after
    /// assigning its fields but before replacing the old node list.
    fn copy_epochs(
        &mut self,
        tree: TechTreeId,
        source: TechTreeId,
        mut remaining: std::ops::Range<usize>,
    ) -> Option<ReplaceEpoch> {
        while let Some(index) = remaining.next() {
            let dst = self.tree_fields(tree).epochs()[index];
            let src = self.tree_fields(source).epochs()[index];
            self.copy_fields(tree, dst, src, true);
            let nodes = &self.lists(dst).expect("epoch").nodes;
            if !nodes.is_empty() {
                return Some(ReplaceEpoch { source, remaining, dst, src, old: nodes.values().copied().collect() });
            }
            self.copy_children(tree, dst, src);
        }
        self.tree_fields_mut(tree).is_loaded = false;
        None
    }

    fn copy_fields(&mut self, tree: TechTreeId, dst: TechNodeId, source: TechNodeId, epoch: bool) {
        let fields = *self.fields(source);
        let target = self.fields_mut(dst);
        target.tree = Some(tree);
        target.data = fields.data;
        target.button = fields.button;
        crate::tech::nodes::assign(target, &fields, epoch);
    }

    fn copy_children(&mut self, tree: TechTreeId, epoch: TechNodeId, source: TechNodeId) {
        self.lists_mut(epoch).expect("epoch").nodes.clear();
        let nodes: Vec<_> = self.lists(source).expect("source epoch").nodes.values().copied().collect();
        for node in nodes {
            let copy = self.new_node(false);
            self.copy_fields(tree, copy, node, false);
            let id = self.node_data(copy).expect("source technology").fields.id;
            self.lists_mut(epoch).expect("epoch").nodes.entry(id).or_insert(copy);
        }
    }

    fn retire_node(&mut self, id: TechNodeId) {
        if self.node_data(id).is_some_and(|data| data.own) {
            let data = self.fields(id).data.expect("node data");
            self.remove_data(data);
        } else if let Some(data) = self.node_data_mut(id) {
            // ClearClassCosts also clears the table shared with the master tree.
            data.classes.costs.clear();
        }
        self.remove_node(id);
    }
}

impl crate::World {
    /// Database entries own their data.
    pub fn discard_database_node(&mut self, node: TechNodeId) {
        self.tech_mut().delete_data(node);
        self.tech_mut().remove_node(node);
    }

    pub fn unload_technology_database(&mut self) {
        let tree = self.tech_mut().global_tree();
        let count = self.tech().tree_fields(tree).epochs().len();
        for index in 0..count {
            let epoch = self.tech().tree_fields(tree).epochs()[index];
            let nodes = std::mem::take(&mut self.tech_mut().lists_mut(epoch).expect("epoch").nodes);
            for node in nodes.into_values() {
                self.discard_database_node(node);
            }
            self.tech_mut().delete_data(epoch);
        }
    }
}

pub(crate) struct ReplaceEpoch {
    source: TechTreeId,
    remaining: std::ops::Range<usize>,
    dst: TechNodeId,
    src: TechNodeId,
    old: Vec<TechNodeId>,
}

impl ReplaceEpoch {
    fn resume(self, s: &mut TechStore, tree: TechTreeId) -> Option<Self> {
        s.copy_children(tree, self.dst, self.src);
        s.copy_epochs(tree, self.source, self.remaining)
    }
}

/// Only external media calls interrupt a player tree copy or destruction.
/// Keep IDs and class cursors across a pause, never borrowed tree records.
struct TreeLifecycle {
    tree: TechTreeId,
    work: Vec<Step>,
}

enum Step {
    Copy,
    Replace(ReplaceEpoch),
    Delete,
    RemoveTree,
    Visit(TechNodeId),
    Release(TechNodeId),
}

impl TreeLifecycle {
    fn new(tree: TechTreeId, first: Step) -> Self {
        Self { tree, work: vec![first] }
    }

    /// Reverse only when pushing: each child is retired in the original
    /// iteration order before its parent.
    fn visit(&mut self, children: Vec<TechNodeId>) {
        self.work.extend(children.into_iter().rev().map(Step::Visit));
    }

    fn replace(&mut self, pending: Option<ReplaceEpoch>) {
        if let Some(mut epoch) = pending {
            let children = std::mem::take(&mut epoch.old);
            self.work.push(Step::Replace(epoch));
            self.visit(children);
        }
    }

    fn run(mut self, world: &mut crate::World) {
        while let Some(step) = self.work.pop() {
            match step {
                Step::Copy => self.replace(world.tech_mut().begin_copy(self.tree)),
                Step::Replace(epoch) => self.replace(epoch.resume(world.tech_mut(), self.tree)),
                Step::Delete => {
                    let tree = world.tech_mut().tree_fields_mut(self.tree);
                    tree.saved = None;
                    self.work.push(Step::RemoveTree);
                    self.visit(tree.take_epochs());
                }
                Step::RemoveTree => {
                    world.tech_mut().remove_tree(self.tree);
                }
                Step::Visit(id) => {
                    self.work.push(Step::Release(id));
                    if world.tech().node(id).is_some_and(store::TechNode::is_epoch) {
                        self.visit(world.tech().epoch_nodes(id));
                    }
                }
                Step::Release(id) => {
                    if let Some(lists) = world.tech_mut().lists_mut(id) {
                        lists.nodes.clear();
                    }
                    world.tech_mut().retire_node(id);
                }
            }
        }
    }
}

pub fn copy_database(world: &mut crate::World, tree: TechTreeId) {
    TreeLifecycle::new(tree, Step::Copy).run(world);
}

pub fn delete_tree(world: &mut crate::World, tree: TechTreeId) {
    TreeLifecycle::new(tree, Step::Delete).run(world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, TechnologyId};

    #[test]
    fn deleting_a_tree_retires_its_nodes_and_epochs() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let nodes = [1, 2].map(TechnologyId::new).map(|index| {
            let node = store.prepare_node(epoch);
            store.lists_mut(epoch).unwrap().nodes.insert(index, node);
            node
        });
        delete_tree(&mut world, tree);
        assert!(world.tech().tree(tree).is_none());
        assert!(nodes.into_iter().chain([epoch]).all(|id| world.tech().node(id).is_none()));
    }

    #[test]
    fn copying_the_database_replaces_every_epoch_s_nodes() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let master = store.global_tree();
        store.finish_database(master, 2);
        for index in 0..2 {
            let epoch = store.prepare_epoch(master, index);
            let node = store.prepare_node(epoch);
            let id = TechnologyId::new(1000 + index as i32);
            store.node_data_mut(node).unwrap().fields.id = id;
            store.lists_mut(epoch).unwrap().nodes.insert(id, node);
        }
        let tree = store.create_player_tree();
        assert!(store.begin_copy(tree).is_none());
        let epochs = store.tree_fields(tree).epochs().to_vec();
        let original: Vec<_> = epochs.iter().map(|&epoch| store.epoch_nodes(epoch)[0]).collect();
        copy_database(&mut world, tree);
        for (index, old) in original.into_iter().enumerate() {
            assert!(world.tech().node(old).is_none());
            let node = world.tech().epoch_nodes(epochs[index])[0];
            assert_eq!(world.tech().node_data(node).unwrap().fields.id, TechnologyId::new(1000 + index as i32));
        }
    }

    #[test]
    fn unloading_removes_database_records_but_preserves_the_epoch_slots() {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.global_tree();
        let epoch = store.prepare_epoch(tree, 0);
        let indexed = store.prepare_node(epoch);
        store.lists_mut(epoch).unwrap().nodes.insert(TechnologyId::new(1000), indexed);
        let rejected = store.prepare_node(epoch);
        assert_eq!(store.data_count(), 3);
        world.discard_database_node(rejected);
        assert_eq!(world.tech().data_count(), 2);
        assert!(world.tech().node(rejected).is_none());
        assert!(world.tech().node(indexed).is_some());

        world.unload_technology_database();
        world.unload_technology_database();
        let store = world.tech_mut();
        assert_eq!(store.tree_fields(tree).epochs(), &[epoch]);
        assert!(store.lists(epoch).unwrap().nodes.is_empty());
        assert!(store.node(indexed).is_none());
        assert_eq!(store.node_count(), 1);
        assert_eq!(store.data_count(), 0);
        assert_eq!(store.prepare_epoch(tree, 0), epoch);
        assert_eq!(store.data_count(), 1);
    }

    #[test]
    fn player_epochs_own_copies_but_share_data_and_class_costs() {
        let mut s = TechStore::default();
        s.epochs.count = 2;
        let source = s.global_tree();
        s.initialize_tree(source);
        let original = s.tree_fields(source).epochs()[0];
        s.tree_fields_mut(source).current_epoch = 1;
        s.tree_fields_mut(source).player_index = 5;
        s.fields_mut(original).current_sol = 9;
        let id = s.new_node(false);
        let data = s.new_data();
        s.data_mut(data).unwrap().fields.id = TechnologyId::new(1000);
        s.data_mut(data).unwrap().classes.costs.push((ClassId::new(17), [3; 7]));
        s.fields_mut(id).data = Some(data);
        s.fields_mut(id).is_researched = true;
        s.lists_mut(original).unwrap().nodes.insert(TechnologyId::new(1000), id);

        let player = s.create_player_tree();
        assert_eq!(s.tree_fields(player).epoch_name_id, IDS_PREHISTORIC_AGE as i32);
        assert_eq!(s.tree_fields(player).end_epoch, 1);
        assert!(s.begin_copy(player).is_none());
        let dst = s.tree_fields(player).epochs()[0];
        assert_ne!(original, dst);
        assert_eq!(s.fields(dst).current_sol, 9);
        assert_eq!(s.tree_fields(player).current_epoch, 1);
        assert_eq!(s.tree_fields(player).player_index, 5);
        let copy = s.lists(dst).unwrap().nodes[&TechnologyId::new(1000)];
        assert_ne!(copy, id);
        assert_eq!(s.fields(copy).tree, Some(player));
        assert_eq!(s.fields(copy).data, Some(data));
        assert!(s.fields(copy).is_researched);
        s.fields_mut(copy).is_researched = false;
        assert!(s.fields(id).is_researched);
        s.tree_fields_mut(player).is_loaded = true;
        let pending = s.begin_copy(player).unwrap();
        assert_eq!(pending.old, [copy]);
        assert!(s.tree_fields(player).is_loaded);
        assert_eq!(s.lists(dst).unwrap().nodes[&TechnologyId::new(1000)], copy);
        s.retire_node(copy);
        assert!(pending.resume(&mut s, player).is_none());
        assert!(!s.tree_fields(player).is_loaded);
        let replacement = s.lists(dst).unwrap().nodes[&TechnologyId::new(1000)];
        assert_ne!(replacement, copy);
        assert!(s.fields(replacement).is_researched);
        assert!(s.node(copy).is_none());
        assert!(s.node_data(id).unwrap().classes.costs.is_empty());
        assert_eq!(s.data_count(), 1);
    }

    #[test]
    fn a_node_s_own_data_goes_with_it_and_leaves_the_shared_costs() {
        let mut s = TechStore::default();
        let shared = s.new_data();
        s.data_mut(shared).unwrap().classes.costs.push((ClassId::new(17), [3; 7]));
        let node = s.new_node(false);
        s.fields_mut(node).data = Some(shared);
        s.own_data(node).fields.unit_class = Some(ClassId::new(5));
        let own = s.fields(node).data.unwrap();
        assert_ne!(own, shared);
        s.own_data(node).fields.name_id = 6;
        assert_eq!((s.fields(node).data, s.data_count()), (Some(own), 2));
        s.retire_node(node);
        assert!(s.data(own).is_none());
        let shared = s.data(shared).unwrap();
        assert_eq!((shared.fields.unit_class, shared.classes.costs.len()), (None, 1));
    }
}

//! The nodes of the model cache: a model's facts, its place in its tree and its references. A handle carries its slot's
//! generation, so one that outlives its model finds nothing.
use crate::openformats::model_info::ModelInfo;
use ee_sim::geom::graphic::ModelKey;
use ee_sim::geom::model_handle::ModelHandle;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;

pub(crate) struct ModelNode {
    pub info: Arc<ModelInfo>,
    pub parent: Option<ModelHandle>,
    pub subs: Vec<Option<ModelHandle>>,
    pub references: u32,
}

struct Slot {
    generation: NonZeroU32,
    node: Option<ModelNode>,
}

#[derive(Default)]
pub(crate) struct ModelTable {
    nodes: Vec<Slot>,
    free: Vec<u32>,
    pub roots: BTreeMap<ModelKey, ModelHandle>,
}

impl ModelTable {
    pub const fn new() -> Self {
        Self { nodes: Vec::new(), free: Vec::new(), roots: BTreeMap::new() }
    }

    fn insert(&mut self, node: ModelNode) -> ModelHandle {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.nodes[index as usize];
            slot.generation = slot.generation.checked_add(1).unwrap_or(NonZeroU32::MIN);
            slot.node = Some(node);
            ModelHandle::new(index, slot.generation)
        } else {
            let index = self.nodes.len() as u32;
            self.nodes.push(Slot { generation: NonZeroU32::MIN, node: Some(node) });
            ModelHandle::new(index, NonZeroU32::MIN)
        }
    }

    /// A model and its sub-models under `parent`: their handles in file order, a parent before its children. An empty
    /// sub-model slot stays empty and takes no handle.
    pub fn insert_tree(&mut self, info: &Arc<ModelInfo>, parent: Option<ModelHandle>) -> Vec<ModelHandle> {
        let node = ModelNode { info: info.clone(), parent, subs: Vec::new(), references: 1 };
        let root = self.insert(node);
        let mut handles = vec![root];
        let mut subs = Vec::with_capacity(info.sub_models.len());
        for sub in &info.sub_models {
            let inserted = sub.as_ref().map_or_else(Vec::new, |sub| self.insert_tree(sub, Some(root)));
            subs.push(inserted.first().copied());
            handles.extend(inserted);
        }
        self.get_mut(root).expect("a node just inserted").subs = subs;
        handles
    }

    pub fn get(&self, h: ModelHandle) -> Option<&ModelNode> {
        self.nodes.get(h.index() as usize).filter(|s| s.generation == h.generation())?.node.as_ref()
    }
    pub fn get_mut(&mut self, h: ModelHandle) -> Option<&mut ModelNode> {
        self.nodes.get_mut(h.index() as usize).filter(|s| s.generation == h.generation())?.node.as_mut()
    }

    fn release(&mut self, h: ModelHandle, released: &mut Vec<ModelHandle>) {
        let Some(node) = self.get_mut(h) else { return };
        node.references = node.references.saturating_sub(1);
        if node.references > 0 {
            return;
        }
        let node = self.nodes[h.index() as usize].node.take().expect("a live node");
        self.free.push(h.index());
        released.push(h);
        for sub in node.subs.into_iter().flatten() {
            if let Some(child) = self.get_mut(sub) {
                child.parent = None;
            }
            self.release(sub, released);
        }
    }

    /// Whether the root `h`, cached as `key`, went: only the cache still held it. The nodes that went with it are added
    /// to `released`, a parent before its children.
    pub fn remove_entry(&mut self, key: &ModelKey, h: ModelHandle, released: &mut Vec<ModelHandle>) -> bool {
        if self.get(h).is_none_or(|node| node.references != 1) {
            return false;
        }
        self.release(h, released);
        self.roots.remove(key);
        true
    }

    /// The same by the handle (None: no cached root has it).
    pub fn remove_root(&mut self, h: ModelHandle, released: &mut Vec<ModelHandle>) -> Option<bool> {
        let key = self.roots.iter().find(|&(_, &c)| c == h).map(|(key, _)| key.clone())?;
        Some(self.remove_entry(&key, h, released))
    }

    pub fn reference(&mut self, h: ModelHandle) {
        if let Some(node) = self.get_mut(h) {
            node.references = node.references.wrapping_add(1);
        }
    }

    /// One reference given back while others remain; a cached root goes with the last one besides the cache's own.
    pub fn dereference(&mut self, h: ModelHandle) -> Vec<ModelHandle> {
        let mut released = Vec::new();
        let Some(node) = self.get_mut(h) else { return released };
        if node.references > 1 {
            node.references -= 1;
        }
        if node.references == 1 {
            self.remove_root(h, &mut released);
        }
        released
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cached(table: &mut ModelTable, name: &[u8], info: &Arc<ModelInfo>) -> Vec<ModelHandle> {
        let handles = table.insert_tree(info, None);
        table.roots.insert(ModelKey::unshared(name), handles[0]);
        handles
    }

    #[test]
    fn a_tree_goes_with_its_last_reference_a_parent_before_its_children() {
        let mut table = ModelTable::new();
        let with_subs = |subs| {
            let mut info = ModelInfo::default();
            info.sub_models = subs;
            Arc::new(info)
        };
        let child = with_subs(vec![Some(ModelInfo::constructed())]);
        let handles = cached(&mut table, b"root", &with_subs(vec![None, Some(child)]));
        let [h, child, grandchild] = handles[..] else { panic!("three nodes") };
        assert_eq!(table.get(h).unwrap().subs, [None, Some(child)]);
        assert_eq!((table.get(child).unwrap().parent, table.get(grandchild).unwrap().parent), (Some(h), Some(child)));
        table.reference(h);
        table.reference(h);
        assert_eq!(table.dereference(h), []);
        assert_eq!(table.dereference(h), handles);
        assert!(table.roots.is_empty() && handles.iter().all(|&h| table.get(h).is_none()));
    }

    #[test]
    fn an_old_handle_does_not_reach_the_model_that_took_its_slot() {
        let mut table = ModelTable::new();
        let original = ModelInfo::constructed();
        let old = cached(&mut table, b"one", &original)[0];
        assert_eq!(table.dereference(old), [old]);
        assert_eq!(table.dereference(old), []);
        let new = cached(&mut table, b"two", &ModelInfo::constructed())[0];
        assert_eq!(new.index(), old.index());
        assert_ne!(old, new);
        assert_eq!(table.dereference(old), []);
        assert!(table.get(old).is_none());
        assert!(!Arc::ptr_eq(&original, &table.get(new).unwrap().info));
        assert_ne!(cached(&mut table, b"three", &original)[0].index(), old.index());
    }
}

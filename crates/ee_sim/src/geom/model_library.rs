//! Shared model identities, immutable geometry, placement references and collision IDs.
//! A release removes geometry synchronously. The cache owner receives generational
//! handles so it can recycle its own resources without running any of its code here.
use super::collision::{CollisionModelId, CollisionStore};
use super::graphic::{ModelFrame, Tag};
use super::model_handle::ModelHandle;
use super::model_info::ModelInfo;
use crate::units::uc_create::TagChain;
use ee_base::math::types::GeTransformation;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

#[path = "model_tree.rs"]
mod model_tree;
pub use model_tree::{cem_to_collision_model, ModelTree, PreparedModel};

/// Geometry must be removed from the same registry that issued its ID.
pub struct ModelCollision {
    store: CollisionStore,
    id: CollisionModelId,
}

impl ModelCollision {
    pub fn insert(store: &CollisionStore, model: super::collision::CollisionModel) -> Self {
        Self { store: store.shared(), id: store.insert(model) }
    }
    pub fn id(&self) -> CollisionModelId {
        self.id
    }
}

impl Drop for ModelCollision {
    fn drop(&mut self) {
        self.store.remove(self.id);
    }
}

pub struct ModelNode {
    pub info: Arc<ModelInfo>,
    pub parent: Option<ModelHandle>,
    pub subs: Vec<Option<ModelHandle>>,
    pub references: u32,
    pub collision: Option<ModelCollision>,
}

impl ModelNode {
    pub fn collision_id(&self) -> CollisionModelId {
        self.collision.as_ref().map_or(CollisionModelId::NULL, ModelCollision::id)
    }
}

struct Slot {
    generation: NonZeroU32,
    node: Option<ModelNode>,
}

#[derive(Default)]
pub struct ModelTable {
    nodes: Vec<Slot>,
    free: Vec<u32>,
    pub by_name: BTreeMap<Vec<u8>, ModelHandle>,
}

impl ModelTable {
    pub fn insert(&mut self, node: ModelNode) -> ModelHandle {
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
    pub fn get(&self, h: ModelHandle) -> Option<&ModelNode> {
        self.nodes.get(h.index() as usize).filter(|s| s.generation == h.generation())?.node.as_ref()
    }
    pub fn get_mut(&mut self, h: ModelHandle) -> Option<&mut ModelNode> {
        self.nodes.get_mut(h.index() as usize).filter(|s| s.generation == h.generation())?.node.as_mut()
    }

    fn release(&mut self, h: ModelHandle, released: &mut Retired) {
        let Some(node) = self.get_mut(h) else { return };
        node.references = node.references.saturating_sub(1);
        if node.references > 0 {
            return;
        }
        let node = self.nodes[h.index() as usize].node.take().expect("a live node");
        self.free.push(h.index());
        released.collisions.extend(node.collision);
        released.handles.push(h);
        for sub in node.subs.into_iter().flatten() {
            if let Some(child) = self.get_mut(sub) {
                child.parent = None;
            }
            self.release(sub, released);
        }
    }

    fn remove_entry(&mut self, name: &[u8], h: ModelHandle, released: &mut Retired) -> bool {
        if self.get(h).is_none_or(|node| node.references != 1) {
            return false;
        }
        self.release(h, released);
        self.by_name.remove(name);
        true
    }

    fn remove_root(&mut self, h: ModelHandle, released: &mut Retired) -> Option<bool> {
        let name = self.by_name.iter().find(|&(_, &c)| c == h).map(|(name, _)| name.clone())?;
        Some(self.remove_entry(&name, h, released))
    }
}

#[derive(Default)]
struct Retired {
    collisions: Vec<ModelCollision>,
    handles: Vec<ModelHandle>,
}

#[derive(Default)]
pub struct ModelLibrary {
    table: OnceLock<ModelReader>,
}

#[derive(Clone, Default)]
pub struct ModelReader(Arc<Registry>);

#[derive(Default)]
struct Registry {
    table: RwLock<ModelTable>,
    retired: Mutex<Vec<ModelHandle>>,
}

impl ModelLibrary {
    pub const fn new() -> Self {
        Self { table: OnceLock::new() }
    }
    pub fn reader(&self) -> ModelReader {
        self.owner().clone()
    }
    pub fn owner(&self) -> &ModelReader {
        self.table.get_or_init(Default::default)
    }
    pub fn read(&self) -> RwLockReadGuard<'_, ModelTable> {
        self.owner().0.table.read().unwrap()
    }
    pub fn write(&self) -> RwLockWriteGuard<'_, ModelTable> {
        self.owner().0.table.write().unwrap()
    }

    /// Completed evictions, parent before children. These include the original
    /// generations, since a freed slot may already hold a new model.
    pub fn take_retired(&self) -> Vec<ModelHandle> {
        std::mem::take(&mut *self.owner().0.retired.lock().unwrap())
    }

    pub fn remove(&self, h: ModelHandle) -> Option<bool> {
        let mut retired = Retired::default();
        let result = self.write().remove_root(h, &mut retired);
        self.owner().finish_release(retired);
        result
    }
    pub fn remove_all(&self) -> bool {
        let mut retired = Retired::default();
        let mut removed = true;
        {
            let mut table = self.write();
            let entries: Vec<_> = table.by_name.iter().map(|(name, &h)| (name.clone(), h)).collect();
            for (name, h) in entries {
                removed &= table.remove_entry(&name, h, &mut retired);
            }
        }
        self.owner().finish_release(retired);
        removed
    }
}

impl std::fmt::Debug for ModelReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelReader").finish_non_exhaustive()
    }
}

impl ModelReader {
    fn finish_release(&self, retired: Retired) {
        // Release collision geometry outside the model lock and before
        // notifying the cache. Never hold both locks at once.
        drop(retired.collisions);
        if !retired.handles.is_empty() {
            self.0.retired.lock().unwrap().extend(retired.handles);
        }
    }

    /// Only standalone roots stay registered across changes of placement.
    /// Check store identity before treating a registry-local collision ID as ours.
    #[cfg(not(test))]
    pub(crate) fn standalone_root(
        &self,
        handle: ModelHandle,
        store: &CollisionStore,
    ) -> Option<(Arc<ModelInfo>, CollisionModelId)> {
        let table = self.0.table.read().unwrap();
        let node = table.get(handle)?;
        if node.parent.is_some()
            || table.by_name.values().any(|&named| named == handle)
            || node.collision.as_ref().is_some_and(|c| !c.store.shares_storage(store))
        {
            return None;
        }
        Some((node.info.clone(), node.collision_id()))
    }

    pub fn info(&self, handle: ModelHandle) -> Option<Arc<ModelInfo>> {
        self.0.table.read().unwrap().get(handle).map(|n| Arc::clone(&n.info))
    }

    /// `GetParentModel()`.
    pub fn parent(&self, h: ModelHandle) -> Option<ModelHandle> {
        self.0.table.read().unwrap().get(h).and_then(|n| n.parent)
    }

    /// `mSubModels`: the sub-model slots (none for an empty one).
    pub fn sub_models(&self, h: ModelHandle) -> Vec<Option<ModelHandle>> {
        self.0.table.read().unwrap().get(h).map(|n| n.subs.clone()).unwrap_or_default()
    }

    /// `GetSubModel(i)`.
    pub fn sub_model(&self, h: ModelHandle, i: u32) -> Option<ModelHandle> {
        self.0.table.read().unwrap().get(h).and_then(|n| n.subs.get(i as usize).copied().flatten())
    }

    /// The node's collision geometry in the world's store (NULL for none or a stale handle).
    pub fn collision_id(&self, h: ModelHandle) -> CollisionModelId {
        self.0.table.read().unwrap().get(h).map_or(CollisionModelId::NULL, ModelNode::collision_id)
    }

    pub fn reference(&self, h: ModelHandle) -> CollisionModelId {
        let mut table = self.0.table.write().unwrap();
        let Some(node) = table.get_mut(h) else { return CollisionModelId::NULL };
        node.references = node.references.wrapping_add(1);
        node.collision_id()
    }

    pub fn dereference(&self, h: ModelHandle) {
        let mut retired = Retired::default();
        {
            let mut table = self.0.table.write().unwrap();
            let Some(node) = table.get_mut(h) else { return };
            if node.references > 1 {
                node.references -= 1;
            }
            if node.references == 1 {
                let _ = table.remove_root(h, &mut retired);
            }
        }
        self.finish_release(retired);
    }

    /// The original releases first, even when both handles are equal: the last user's model is gone then. With other
    /// users left, placing the same model again changes no count.
    pub fn set_placed_model(&self, slot: &mut Option<ModelHandle>, model: Option<ModelHandle>) -> CollisionModelId {
        if let Some(placed) = model.filter(|_| *slot == model) {
            let table = self.0.table.read().unwrap();
            if let Some(node) = table.get(placed).filter(|node| node.references > 2) {
                return node.collision_id();
            }
        }
        if let Some(old) = slot.take() {
            self.dereference(old);
        }
        *slot = model;
        model.map_or(CollisionModelId::NULL, |h| self.reference(h))
    }

    pub fn frame(&self, model: Option<ModelHandle>, frame: u32) -> ModelFrame {
        let info = model.and_then(|h| self.info(h));
        ModelFrame {
            bounds: info.as_ref().and_then(|i| i.bounding_box(frame as usize)).unwrap_or_default(),
            internal: info.as_ref().and_then(|i| i.internal(frame as usize)).unwrap_or(GeTransformation::IDENTITY),
            count: info.map_or(0, |i| i.frame_count()),
        }
    }

    pub fn tag_chain(&self, (model, index): Tag, frame: u32) -> TagChain {
        let info = self.info(model).unwrap_or_else(ModelInfo::constructed);
        let point = info.tag_point(index as usize, frame as usize).unwrap_or_default();
        let transforms = info
            .chain_at(frame as usize)
            .into_iter()
            .map(|step| std::array::from_fn(|i| step.m[i / 4][i % 4]))
            .collect();
        TagChain { point: [point.x, point.y, point.z], transforms }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retained_ai_session_shares_diagnostics_but_releases_the_world_and_gameplay_stream() {
        let models = ModelLibrary::new();
        let mut world = crate::World::with_models(models.reader());
        assert!(Arc::ptr_eq(&models.owner().0, &world.shared.models.0));
        let ai = world.ai_session().clone();
        let session = Arc::downgrade(&world.shared);
        let stream = Arc::downgrade(&world.shared.random);
        let recording = Arc::downgrade(&world.shared.recording);
        let log = Arc::downgrade(&world.shared.log);
        world.clear();
        assert!(Arc::ptr_eq(&models.owner().0, &world.shared.models.0));
        drop(world);
        assert!(session.upgrade().is_none());
        assert!(stream.upgrade().is_none());
        assert!(Arc::ptr_eq(&recording.upgrade().unwrap(), &ai.recording));
        assert!(Arc::ptr_eq(&log.upgrade().unwrap(), &ai.log));
    }

    #[test]
    fn eviction_publishes_the_released_generations_once_in_tree_order() {
        let library = ModelLibrary::new();
        let reader = library.reader();
        let node =
            |parent| ModelNode { info: ModelInfo::constructed(), parent, subs: vec![], references: 1, collision: None };
        let (h, child) = {
            let mut table = library.write();
            let h = table.insert(node(None));
            let child = table.insert(node(Some(h)));
            table.get_mut(h).unwrap().subs.push(Some(child));
            table.by_name.insert(b"root".to_vec(), h);
            (h, child)
        };
        let mut slot = None;
        reader.set_placed_model(&mut slot, Some(h));
        assert_eq!(library.read().get(h).unwrap().references, 2);
        assert!(library.take_retired().is_empty());
        // Releasing the sole outstanding reference must evict before the
        // identical (now stale) handle is assigned again.
        assert!(reader.set_placed_model(&mut slot, Some(h)).is_null());
        assert_eq!(slot, Some(h));
        assert!(reader.info(h).is_none());
        assert!(reader.info(child).is_none());
        assert!(library.read().by_name.is_empty());
        assert_eq!(library.take_retired(), [h, child]);
        assert!(library.take_retired().is_empty());
    }

    #[test]
    fn held_record_survives_release_but_stale_handles_do_not_alias_a_replacement() {
        let models = ModelLibrary::default();
        let insert = |name: &[u8], info| {
            let mut table = models.write();
            let h = table.insert(ModelNode { info, parent: None, subs: vec![], references: 1, collision: None });
            table.by_name.insert(name.to_vec(), h);
            h
        };
        let reader = models.reader();
        let original = ModelInfo::constructed();
        let old = insert(b"one", original.clone());
        let held = reader.info(old).unwrap();
        reader.dereference(old);
        reader.dereference(old);
        let new = insert(b"two", ModelInfo::constructed());
        assert_eq!(new.index(), old.index());
        assert_ne!(old, new);
        reader.dereference(old);
        assert!(reader.info(old).is_none());
        assert!(Arc::ptr_eq(&held, &original));
        assert!(!Arc::ptr_eq(&held, &reader.info(new).unwrap()));
        assert_eq!(reader.frame(Some(old), 0).internal, GeTransformation::IDENTITY);
        assert_ne!(insert(b"three", ModelInfo::constructed()).index(), old.index());
    }
}

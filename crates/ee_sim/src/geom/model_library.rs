//! Generational model slots shared by the loader, renderer and simulation.
//! Only the loader allocates and retires handles. Readers take a reference
//! to an immutable node and release the slot lock before walking its parents.

use super::graphic::{ModelFrame, Tag};
use super::model_handle::ModelHandle;
use super::model_info::ModelInfo;
use crate::units::uc_create::TagChain;
use ee_base::math::types::GeTransformation;
use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock, RwLock};

struct Slot {
    generation: NonZeroU32,
    info: Option<Arc<ModelInfo>>,
}

#[derive(Default)]
struct Slots {
    nodes: Vec<Slot>,
    free: Vec<u32>,
}

/// The cache's write capability. Every independent cache has its own slots.
#[derive(Default)]
pub struct ModelLibrary {
    slots: OnceLock<Arc<RwLock<Slots>>>,
}

#[derive(Clone, Default)]
pub struct ModelReader(Arc<RwLock<Slots>>);

impl ModelLibrary {
    pub const fn new() -> Self {
        Self { slots: OnceLock::new() }
    }

    fn slots(&self) -> &Arc<RwLock<Slots>> {
        self.slots.get_or_init(Default::default)
    }

    pub fn reader(&self) -> ModelReader {
        ModelReader(Arc::clone(self.slots()))
    }

    pub fn insert(&mut self, info: Arc<ModelInfo>) -> ModelHandle {
        let mut slots = self.slots().write().unwrap();
        if let Some(index) = slots.free.pop() {
            let slot = &mut slots.nodes[index as usize];
            slot.generation = slot.generation.checked_add(1).unwrap_or(NonZeroU32::MIN);
            slot.info = Some(info);
            ModelHandle::new(index, slot.generation)
        } else {
            let index = slots.nodes.len() as u32;
            slots.nodes.push(Slot { generation: NonZeroU32::MIN, info: Some(info) });
            ModelHandle::new(index, NonZeroU32::MIN)
        }
    }

    pub fn remove(&mut self, handle: ModelHandle) {
        let mut slots = self.slots().write().unwrap();
        let Some(slot) = slots.nodes.get_mut(handle.index() as usize) else { return };
        if slot.generation == handle.generation() && slot.info.take().is_some() {
            slots.free.push(handle.index());
        }
    }
}

impl std::fmt::Debug for ModelReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelReader").finish_non_exhaustive()
    }
}

impl ModelReader {
    pub fn info(&self, handle: ModelHandle) -> Option<Arc<ModelInfo>> {
        let slots = self.0.read().unwrap();
        let slot = slots.nodes.get(handle.index() as usize)?;
        if slot.generation != handle.generation() {
            return None;
        }
        slot.info.clone()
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
    fn held_record_survives_release_but_stale_handles_do_not_alias_a_replacement() {
        let mut models = ModelLibrary::default();
        let reader = models.reader();
        let original = ModelInfo::constructed();
        let old = models.insert(original.clone());
        let held = reader.info(old).unwrap();
        models.remove(old);
        models.remove(old);
        let new = models.insert(ModelInfo::constructed());
        assert_eq!(new.index(), old.index());
        assert_ne!(old, new);
        models.remove(old);
        assert!(reader.info(old).is_none());
        assert!(Arc::ptr_eq(&held, &original));
        assert!(!Arc::ptr_eq(&held, &reader.info(new).unwrap()));
        assert_eq!(reader.frame(Some(old), 0).internal, GeTransformation::IDENTITY);
        assert_ne!(models.insert(ModelInfo::constructed()).index(), old.index());
    }
}

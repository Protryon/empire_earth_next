//! Prepare model metadata and collision geometry once. Only generational
//! identities and the references connecting them are local to a session.
use super::{ModelCollision, ModelHandle, ModelInfo, ModelNode, ModelTable};
use crate::geom::collision::{CollisionFrame, CollisionMaterial, CollisionModel, CollisionModelId, CollisionStore};
use crate::geom::model_store::CemModel;
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use std::sync::Arc;

/// Converts a decoded [`CemModel`] node into sim-owned [`CollisionModel`] data matching the original's
/// `GEModel::AllocateInternalData` + `StoreLoaded` (the model cache's store) bit-for-bit (vertex/triangle ordering, shared frames, materials, transforms, radii, boxes).
pub fn cem_to_collision_model(
    model: &CemModel,
    shared: &[(u32, i32)],
    has_parent: bool,
    sub_models: Vec<CollisionModelId>,
) -> Option<CollisionModel> {
    let counts = model.counts?;
    let center = model.center;

    let lod_indices = (0..counts.lod)
        .map(|i| {
            let lod = model.lods.get(i);
            let polygons = match lod.and_then(|lod| lod.created) {
                Some(count) => count,
                None if i == 0 => counts.polygon,
                None => 0,
            };
            let mut indices = vec![0u16; polygons * 3];
            for (dst, &index) in indices.iter_mut().zip(lod.map_or(&[][..], |lod| &lod.indices)) {
                *dst = index as u16;
            }
            indices
        })
        .collect();

    let materials = (0..counts.material)
        .map(|i| {
            let mut mat = CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 0); counts.lod] };
            if let Some(src) = model.materials.get(i) {
                for (range, &value) in mat.lod_ranges.iter_mut().zip(&src.lod_ranges) {
                    *range = value;
                }
                mat.vertex_start = src.vertex_start;
            }
            mat
        })
        .collect();

    let mut sorted = shared.to_vec();
    sorted.sort_by_key(|e| e.0);
    sorted.dedup_by_key(|e| e.0);

    let mut vertex_arrays: Vec<Vec<Ge3DPoint>> = Vec::new();
    let mut frame_slots: Vec<Option<usize>> = vec![None; counts.frame];
    for (i, slot) in frame_slots.iter_mut().enumerate() {
        if crate::order::search_by_key(&sorted, &(i as u32), |e| e.0).is_err() {
            *slot = Some(vertex_arrays.len());
            vertex_arrays.push(vec![Ge3DPoint::default(); counts.vertex]);
        }
    }
    for &(i, offset) in &sorted {
        if i as usize >= counts.frame {
            continue;
        }
        let source = (offset as u32).wrapping_add(i);
        frame_slots[i as usize] = frame_slots.get(source as usize).copied().flatten();
    }

    let unit_box = GeBoundingBox::new(Ge3DPoint::default(), Ge3DPoint::new(1.0, 1.0, 1.0));
    let mut frames: Vec<CollisionFrame> = frame_slots
        .iter()
        .map(|&vertex_slot| CollisionFrame {
            internal_transform: GeTransformation::IDENTITY,
            radius: 0.0,
            bbox: unit_box,
            vertex_slot,
        })
        .collect();

    for (i, frame) in model.frames.iter().enumerate().take(counts.frame) {
        if let Some(Some(slot)) = frame_slots.get(frame.target).copied() {
            for (dst, point) in vertex_arrays[slot].iter_mut().zip(&frame.points) {
                *dst = *point;
            }
        }
        frames[i] = CollisionFrame {
            internal_transform: frame.transform,
            radius: frame.radius,
            bbox: frame.bounding_box(),
            vertex_slot: frames[i].vertex_slot,
        };
    }

    // the collision store keeps the GE's 32-bit level count
    let lod_count = counts.lod as u32;
    Some(CollisionModel {
        has_parent,
        center,
        lod_count,
        materials,
        lod_indices,
        vertex_arrays: vertex_arrays.into(),
        frames: frames.into(),
        sub_models,
    })
}

/// Reusable decoded facts. No model handle or collision ID from a live
/// registry is retained here.
#[derive(Clone, Debug)]
pub struct ModelTree {
    info: Arc<ModelInfo>,
    collision: Option<CollisionModel>,
    children: Vec<ModelTree>,
}

impl ModelTree {
    pub fn from_cem(model: &CemModel, shared: &[(u32, i32)]) -> Self {
        Self::build(model, shared, ModelInfo::from_cem(model, shared), false)
    }

    fn build(model: &CemModel, shared: &[(u32, i32)], info: Arc<ModelInfo>, has_parent: bool) -> Self {
        let collision = cem_to_collision_model(model, shared, has_parent, Vec::new());
        let children = model
            .sub_models
            .iter()
            .zip(&info.sub_models)
            .map(|(child, facts)| {
                Self::build(child, shared, facts.clone().expect("decoded child has a model record"), true)
            })
            .collect();
        Self { info, collision, children }
    }

    pub fn info(&self) -> &Arc<ModelInfo> {
        &self.info
    }

    /// The facts, the triangles (their child IDs unset) and the sub-models in file order.
    pub(in crate::geom) fn into_parts(self) -> (Arc<ModelInfo>, Option<CollisionModel>, Vec<ModelTree>) {
        (self.info, self.collision, self.children)
    }

    /// Install once per model in a standalone world. An unnamed root is
    /// pinned for the registry's lifetime, including between placements.
    pub fn install(&self, world: &mut crate::World) -> ModelHandle {
        let prepared = self.prepare(world.collision());
        let mut table = world.shared.models.0.table.write().unwrap();
        prepared.insert(&mut table)[0]
    }

    /// Register collisions children first, before taking a model table
    /// lock. Dropping the result without publishing releases all IDs.
    pub fn prepare(&self, store: &CollisionStore) -> PreparedModel {
        let children: Vec<_> = self.children.iter().map(|child| child.prepare(store)).collect();
        let collision = self.collision.as_ref().map(|template| {
            let mut model = template.clone();
            model.sub_models.resize(self.info.sub_models.len(), CollisionModelId::NULL);
            for (slot, child) in model.sub_models.iter_mut().zip(&children) {
                if let Some(collision) = &child.collision {
                    *slot = collision.id();
                }
            }
            ModelCollision::insert(store, model)
        });
        PreparedModel { info: self.info.clone(), children, collision }
    }
}

/// A collision tree registered in one store, ready to publish to the
/// corresponding model table alongside any renderer resources.
pub struct PreparedModel {
    info: Arc<ModelInfo>,
    collision: Option<ModelCollision>,
    children: Vec<PreparedModel>,
}

impl PreparedModel {
    /// Return the assigned handles in file order, parent before children.
    /// Missing child slots remain empty and do not consume a handle.
    pub fn insert(self, table: &mut ModelTable) -> Vec<ModelHandle> {
        let mut handles = Vec::new();
        self.publish(table, None, &mut handles);
        handles
    }

    fn publish(
        self,
        table: &mut ModelTable,
        parent: Option<ModelHandle>,
        handles: &mut Vec<ModelHandle>,
    ) -> ModelHandle {
        let subs = vec![None; self.info.sub_models.len()];
        let root = table.insert(ModelNode { info: self.info, parent, subs, references: 1, collision: self.collision });
        handles.push(root);
        for (i, child) in self.children.into_iter().enumerate() {
            let handle = child.publish(table, Some(root), handles);
            table.get_mut(root).expect("new model node").subs[i] = Some(handle);
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        geom::model_store::{CemFrame, Counts},
        World,
    };

    fn tree() -> ModelTree {
        let child = CemModel {
            counts: Some(Counts { vertex: 1, frame: 2, ..Default::default() }),
            frames: vec![CemFrame { points: vec![Ge3DPoint::new(1., 2., 3.)], ..Default::default() }],
            ..Default::default()
        };
        let root = CemModel {
            counts: Some(Counts { sub_model: 3, ..Default::default() }),
            sub_models: vec![child, CemModel::refused()],
            ..Default::default()
        };
        ModelTree::from_cem(&root, &[(1, -1)])
    }

    #[test]
    fn two_worlds_share_meshes_but_install_distinct_child_links_and_release_independently() {
        let tree = tree();
        let mut a = World::new();
        let mut b = World::new();
        // Offset both registries so accidentally copying either kind of ID
        // would resolve to a different node in the second world.
        tree.install(&mut b);
        let inspect = |world: &mut World| {
            let root = tree.install(world);
            let models = &world.shared.models;
            let child = models.sub_model(root, 0).unwrap();
            let refused = models.sub_model(root, 1).unwrap();
            assert_eq!(models.parent(child), Some(root));
            assert_eq!(models.sub_models(root), [Some(child), Some(refused), None]);
            assert!(models.collision_id(refused).is_null());
            assert!(Arc::ptr_eq(tree.info(), &models.info(root).unwrap()));
            assert!(Arc::ptr_eq(tree.info(), &models.info(child).unwrap().parent().unwrap()));
            let id = models.collision_id(child);
            let root_id = models.collision_id(root);
            world
                .collision()
                .with_model(root_id, |node| {
                    assert_eq!(node.sub_models, [id, CollisionModelId::NULL, CollisionModelId::NULL]);
                })
                .unwrap();
            let vertices = world
                .collision()
                .with_model(id, |node| {
                    assert!(node.has_parent);
                    assert_eq!(node.frames[1].vertex_slot, Some(0));
                    assert_eq!(node.vertex_arrays[0], [Ge3DPoint::new(1., 2., 3.)]);
                    Arc::clone(&node.vertex_arrays)
                })
                .unwrap();
            let mut slot = None;
            assert_eq!(models.set_placed_model(&mut slot, Some(root)), root_id);
            models.set_placed_model(&mut slot, None);
            assert_eq!(models.collision_id(root), root_id);
            (root, id, vertices)
        };
        let (first, first_child, first_mesh) = inspect(&mut a);
        let (second, second_child, second_mesh) = inspect(&mut b);
        assert_ne!(first, second);
        assert_ne!(first_child, second_child);
        assert!(Arc::ptr_eq(&first_mesh, &second_mesh));
        let registry = a.collision().shared();
        drop(a);
        assert!(registry.is_empty());
        assert!(b.collision().contains(second_child));
    }
}

//! A decoded model as the simulation keeps it: its facts and its triangles, node by node.
use super::collision::{CollisionFrame, CollisionMaterial, CollisionModel};
use super::model_info::ModelInfo;
use super::model_store::CemModel;
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use std::sync::Arc;

/// Converts a decoded [`CemModel`] node into sim-owned [`CollisionModel`] data matching the original's
/// `GEModel::AllocateInternalData` + `StoreLoaded` bit-for-bit (vertex/triangle ordering, shared frames, materials, transforms, radii, boxes).
pub fn cem_to_collision_model(model: &CemModel, shared: &[(u32, i32)], has_parent: bool) -> Option<CollisionModel> {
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
    })
}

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
        let collision = cem_to_collision_model(model, shared, has_parent);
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

    /// The facts, the triangles and the sub-models in file order.
    pub(in crate::geom) fn into_parts(self) -> (Arc<ModelInfo>, Option<CollisionModel>, Vec<ModelTree>) {
        (self.info, self.collision, self.children)
    }
}

//! Sim-owned collision geometry store (`CollisionStore` / `CollisionModel`) implementing [`Models`].
//!
//! Plain, safe simulation data populated once at model load from the decoded glTF/`CemModel` hierarchy so
//! `ee_sim` hit-tests (`line_walk`, `scaled_walk`, `model_walk`) never read `ee_render`'s live `GEModel`
//! objects at runtime.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeBoundingBox, GeTransformation, GeVector};

use crate::geom::physical_walk::{line_walk, scaled_walk, GePhysicalMaterial, Models, Placed, TriangleKey};
use crate::world::unit::Unit;

/// Opaque model handle key in [`CollisionStore`] (`0` = null / no model).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CollisionModelId(pub usize);

impl CollisionModelId {
    pub const NULL: Self = Self(0);
}

/// One material's collision ranges: vertex offset and per-LOD `(polygon_start, polygon_length)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollisionMaterial {
    pub vertex_start: u32,
    pub lod_ranges: Vec<(u32, u32)>,
}

/// One animation frame's collision metadata and vertex-array slot.
#[derive(Clone, Debug, PartialEq)]
pub struct CollisionFrame {
    pub internal_transform: GeTransformation,
    pub radius: f32,
    pub bbox: GeBoundingBox,
    /// Index into [`CollisionModel::vertex_arrays`]; shared frames alias their source frame's slot.
    pub vertex_slot: Option<usize>,
}

/// Plain, sim-owned collision geometry for one model node (root or sub-model).
#[derive(Clone, Debug, PartialEq)]
pub struct CollisionModel {
    pub has_parent: bool,
    pub center: Ge3DPoint,
    pub lod_count: u32,
    pub materials: Vec<CollisionMaterial>,
    /// Per-LOD triangle vertex indices (3 `u16` indices per polygon, matching `GEPolygonArray`).
    pub lod_indices: Vec<Vec<u16>>,
    /// Unique vertex-position arrays (one per non-shared frame).
    pub vertex_arrays: Vec<Vec<Ge3DPoint>>,
    pub frames: Vec<CollisionFrame>,
    pub sub_models: Vec<CollisionModelId>,
}

/// Sim-owned registry of loaded [`CollisionModel`]s indexed by [`CollisionModelId`].
#[derive(Clone, Debug, Default)]
pub struct CollisionStore {
    models: HashMap<usize, CollisionModel>,
}

impl CollisionStore {
    pub fn new() -> Self {
        Self { models: HashMap::new() }
    }

    pub fn register(&mut self, id: CollisionModelId, model: CollisionModel) {
        if id.0 != 0 {
            self.models.insert(id.0, model);
        }
    }

    pub fn unregister(&mut self, id: CollisionModelId) {
        if id.0 != 0 {
            self.models.remove(&id.0);
        }
    }

    pub fn contains(&self, id: CollisionModelId) -> bool {
        id.0 != 0 && self.models.contains_key(&id.0)
    }

    pub fn get(&self, id: CollisionModelId) -> Option<&CollisionModel> {
        (id.0 != 0).then(|| self.models.get(&id.0)).flatten()
    }

    pub fn clear(&mut self) {
        self.models.clear();
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }
}

impl Models for CollisionStore {
    type M = CollisionModelId;

    fn is_null(&self, m: Self::M) -> bool {
        m.0 == 0 || !self.models.contains_key(&m.0)
    }

    fn has_parent(&self, m: Self::M) -> bool {
        self.models.get(&m.0).is_some_and(|cm| cm.has_parent)
    }

    fn internal_transform(&self, m: Self::M, frame: u32) -> GeTransformation {
        self.models
            .get(&m.0)
            .and_then(|cm| cm.frames.get(frame as usize))
            .map_or(GeTransformation::IDENTITY, |f| f.internal_transform)
    }

    fn center(&self, m: Self::M) -> Ge3DPoint {
        self.models.get(&m.0).map_or(Ge3DPoint::default(), |cm| cm.center)
    }

    fn radius(&self, m: Self::M, frame: u32) -> f32 {
        self.models.get(&m.0).and_then(|cm| cm.frames.get(frame as usize)).map_or(0.0, |f| f.radius)
    }

    fn bbox(&self, m: Self::M, frame: u32) -> GeBoundingBox {
        self.models
            .get(&m.0)
            .and_then(|cm| cm.frames.get(frame as usize))
            .map_or_else(GeBoundingBox::default, |f| f.bbox)
    }

    fn material_count(&self, m: Self::M) -> u32 {
        self.models.get(&m.0).map_or(0, |cm| cm.materials.len() as u32)
    }

    fn material(&self, m: Self::M, index: u32, lod: u32) -> GePhysicalMaterial {
        let Some(mat) = self.models.get(&m.0).and_then(|cm| cm.materials.get(index as usize)) else {
            return GePhysicalMaterial::default();
        };
        let (polygon_start, polygon_length) = mat.lod_ranges.get(lod as usize).copied().unwrap_or((0, 0));
        GePhysicalMaterial { vertex_start: mat.vertex_start, polygon_start, polygon_length }
    }

    fn triangle(&self, m: Self::M, key: TriangleKey) -> [Ge3DPoint; 3] {
        let Some(cm) = self.models.get(&m.0) else {
            return [Ge3DPoint::default(); 3];
        };
        let Some(slot) = cm.frames.get(key.frame as usize).and_then(|f| f.vertex_slot) else {
            return [Ge3DPoint::default(); 3];
        };
        let Some(verts) = cm.vertex_arrays.get(slot) else {
            return [Ge3DPoint::default(); 3];
        };
        let Some(indices) = cm.lod_indices.get(key.lod as usize) else {
            return [Ge3DPoint::default(); 3];
        };
        let base = key.polygon as usize * 3;
        let corner = |c: usize| -> Ge3DPoint {
            let idx = u32::from(indices.get(base + c).copied().unwrap_or(0)).wrapping_add(key.vertex_start);
            verts.get(idx as usize).copied().unwrap_or_default()
        };
        [corner(0), corner(1), corner(2)]
    }

    fn sub_model_count(&self, m: Self::M) -> u32 {
        self.models.get(&m.0).map_or(0, |cm| cm.sub_models.len() as u32)
    }

    fn sub_model(&self, m: Self::M, index: u32) -> Self::M {
        self.models
            .get(&m.0)
            .and_then(|cm| cm.sub_models.get(index as usize))
            .copied()
            .unwrap_or(CollisionModelId::NULL)
    }

    fn lod_count(&self, m: Self::M) -> u32 {
        self.models.get(&m.0).map_or(0, |cm| cm.lod_count)
    }

    fn polygon_count(&self, m: Self::M, lod: u32) -> u32 {
        let Some(cm) = self.models.get(&m.0) else {
            return 0;
        };
        cm.materials.iter().fold(0u32, |acc, mat| acc.wrapping_add(mat.lod_ranges.get(lod as usize).map_or(0, |r| r.1)))
    }

    fn retry_line(
        &self,
        location: &GeTransformation,
        model: Self::M,
        frame: u32,
        scale: f32,
        line: &Ge3DLine,
        lod: u32,
    ) -> bool {
        let mut distance = 0.0f32;
        line_walk(self, scale, location, model, frame, line, lod, &mut distance, true)
    }
}

fn global_store() -> &'static RwLock<CollisionStore> {
    static STORE: OnceLock<RwLock<CollisionStore>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(CollisionStore::new()))
}

/// Registers a loaded model's collision geometry in the global sim-owned [`CollisionStore`].
pub fn register_model(id: CollisionModelId, model: CollisionModel) {
    let mut store = global_store().write().unwrap_or_else(|e| e.into_inner());
    store.register(id, model);
}

/// Removes a destroyed model from the global sim-owned [`CollisionStore`].
pub fn unregister_model(id: CollisionModelId) {
    let mut store = global_store().write().unwrap_or_else(|e| e.into_inner());
    store.unregister(id);
}

/// Returns whether `id` is currently registered in the global sim-owned [`CollisionStore`].
pub fn has_model(id: CollisionModelId) -> bool {
    let store = global_store().read().unwrap_or_else(|e| e.into_inner());
    store.contains(id)
}

/// Runs a read-only closure against the global sim-owned [`CollisionStore`].
pub fn with_collision_store<R>(f: impl FnOnce(&CollisionStore) -> R) -> R {
    let store = global_store().read().unwrap_or_else(|e| e.into_inner());
    f(&store)
}

/// Line intersection walk over the global sim-owned [`CollisionStore`].
#[allow(clippy::too_many_arguments)]
pub fn sim_line_walk(
    scale: f32,
    location: &GeTransformation,
    model: CollisionModelId,
    frame: u32,
    line: &Ge3DLine,
    lod: u32,
    distance: &mut f32,
    exact: bool,
) -> bool {
    with_collision_store(|store| line_walk(store, scale, location, model, frame, line, lod, distance, exact))
}

/// Scaled model-vs-model intersection walk over the global sim-owned [`CollisionStore`].
#[allow(clippy::too_many_arguments)]
pub fn sim_scaled_walk(
    this: &Placed<CollisionModelId>,
    location: &GeTransformation,
    model: CollisionModelId,
    frame: u32,
    line: &Ge3DLine,
    exact: bool,
    lod: u32,
    x: f32,
    y: f32,
    z: f32,
) -> bool {
    with_collision_store(|store| scaled_walk(store, this, location, model, frame, line, exact, lod, x, y, z))
}

/// Combat unit-vs-unit physical intersection test (`EEComplexUnit::mPhysicalModel.Intersects(...)`)
/// backed directly by the sim-owned [`CollisionStore`].
pub fn units_scaled_walk(a_unit: &Unit, b_unit: &Unit, line: Option<&[f32; 6]>, lod: u32, scale: f32) -> bool {
    let a = &a_unit.physical_model;
    let b = &b_unit.physical_model;
    let l = line.map_or(
        Ge3DLine { start: Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 }, direction: GeVector { x: 0.0, y: 0.0, z: 0.0 } },
        |f| Ge3DLine {
            start: Ge3DPoint { x: f[0], y: f[1], z: f[2] },
            direction: GeVector { x: f[3], y: f[4], z: f[5] },
        },
    );
    let this =
        Placed { location: a.location, model: CollisionModelId(a.model as usize), scale: a.scale, frame: a.frame };
    sim_scaled_walk(
        &this,
        &b.location,
        CollisionModelId(b.model as usize),
        b.frame,
        &l,
        line.is_some(),
        lod,
        b.scale,
        b.scale,
        b.scale * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::physical_walk::model_walk;

    fn unit_cube_model(has_parent: bool, sub_models: Vec<CollisionModelId>) -> CollisionModel {
        // Two triangles forming the z = 0 face of a [-1, 1] x [-1, 1] x [-1, 1] box.
        let verts = vec![
            Ge3DPoint::new(-1.0, -1.0, 0.0),
            Ge3DPoint::new(1.0, -1.0, 0.0),
            Ge3DPoint::new(1.0, 1.0, 0.0),
            Ge3DPoint::new(-1.0, 1.0, 0.0),
        ];
        let bbox = GeBoundingBox::new(Ge3DPoint::new(-1.0, -1.0, -1.0), Ge3DPoint::new(1.0, 1.0, 1.0));
        CollisionModel {
            has_parent,
            center: Ge3DPoint::new(0.0, 0.0, 0.0),
            lod_count: 1,
            materials: vec![CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 2)] }],
            lod_indices: vec![vec![0, 1, 2, 0, 2, 3]],
            vertex_arrays: vec![verts],
            frames: vec![
                CollisionFrame {
                    internal_transform: GeTransformation::IDENTITY,
                    radius: 1.75,
                    bbox,
                    vertex_slot: Some(0),
                },
                // Shared frame aliasing slot 0 with a shifted internal transform.
                CollisionFrame {
                    internal_transform: {
                        let mut t = GeTransformation::IDENTITY;
                        t.m[0][3] = 5.0;
                        t
                    },
                    radius: 1.75,
                    bbox,
                    vertex_slot: Some(0),
                },
            ],
            sub_models,
        }
    }

    #[test]
    fn line_walk_hits_and_misses_triangles_and_shared_frames() {
        let mut store = CollisionStore::new();
        let id = CollisionModelId(101);
        store.register(id, unit_cube_model(false, vec![]));

        // Ray straight through origin from z = 2 to z = -2 (length 4 -> hit at t = 0.5).
        let ray = Ge3DLine { start: Ge3DPoint::new(0.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut dist = 0.0f32;
        assert!(line_walk(&store, 1.0, &GeTransformation::IDENTITY, id, 0, &ray, 2, &mut dist, true));
        assert!((dist - 0.5).abs() < 1e-5, "expected t=0.5, got {dist}");

        // Ray outside the quad misses at LOD 2.
        let miss_ray = Ge3DLine { start: Ge3DPoint::new(3.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut miss_dist = 0.0f32;
        assert!(!line_walk(&store, 1.0, &GeTransformation::IDENTITY, id, 0, &miss_ray, 2, &mut miss_dist, true));

        // Frame 1 shares vertex slot 0 and shifts x by +5.0.
        let shifted_ray = Ge3DLine { start: Ge3DPoint::new(5.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut shifted_dist = 0.0f32;
        assert!(line_walk(&store, 1.0, &GeTransformation::IDENTITY, id, 1, &shifted_ray, 2, &mut shifted_dist, true));
        assert!((shifted_dist - 0.5).abs() < 1e-5, "expected t=0.5, got {shifted_dist}");
    }

    #[test]
    fn line_walk_traverses_sub_models() {
        let mut store = CollisionStore::new();
        let child_id = CollisionModelId(202);
        let parent_id = CollisionModelId(201);

        let mut child = unit_cube_model(true, vec![]);
        child.frames[0].internal_transform.m[0][3] = 10.0;
        store.register(child_id, child);
        store.register(parent_id, unit_cube_model(false, vec![child_id]));

        // Ray misses parent at x=0, hits child at x=10.
        let ray = Ge3DLine { start: Ge3DPoint::new(10.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut dist = 0.0f32;
        assert!(line_walk(&store, 1.0, &GeTransformation::IDENTITY, parent_id, 0, &ray, 2, &mut dist, true));
        assert!((dist - 0.5).abs() < 1e-5);
    }

    #[test]
    fn scaled_walk_and_model_walk_match_overlap_and_retry_line() {
        let mut store = CollisionStore::new();
        let a_id = CollisionModelId(301);
        let b_id = CollisionModelId(302);
        store.register(a_id, unit_cube_model(false, vec![]));
        store.register(b_id, unit_cube_model(false, vec![]));

        let this = Placed { location: GeTransformation::IDENTITY, model: a_id, scale: 1.0, frame: 0 };
        let zero_line = Ge3DLine::default();

        // Overlapping at origin -> hit.
        assert!(scaled_walk(&store, &this, &GeTransformation::IDENTITY, b_id, 0, &zero_line, false, 2, 1.0, 1.0, 1.0));
        assert!(model_walk(
            &store,
            &this,
            &GeTransformation::IDENTITY,
            a_id,
            &GeTransformation::IDENTITY,
            &GeTransformation::IDENTITY,
            1.0,
            b_id,
            0,
            2,
        ));

        // Separated by x=20 -> miss without retry line.
        let mut far = GeTransformation::IDENTITY;
        far.m[0][3] = 20.0;
        assert!(!scaled_walk(&store, &this, &far, b_id, 0, &zero_line, false, 2, 1.0, 1.0, 1.0));

        // Separated by x=20, but exact=true with a line passing through b at x=20 -> retry_line hits!
        let hit_b_line = Ge3DLine { start: Ge3DPoint::new(20.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        assert!(scaled_walk(&store, &this, &far, b_id, 0, &hit_b_line, true, 2, 1.0, 1.0, 1.0));
    }

    #[test]
    fn null_and_unregistered_models_are_safe() {
        let mut store = CollisionStore::new();
        let id = CollisionModelId(401);
        store.register(id, unit_cube_model(false, vec![]));
        assert!(store.contains(id));
        assert!(!store.is_null(id));
        store.unregister(id);
        assert!(!store.contains(id));
        assert!(store.is_null(id));

        let ray = Ge3DLine { start: Ge3DPoint::new(0.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut dist = 0.0f32;
        assert!(!line_walk(&store, 1.0, &GeTransformation::IDENTITY, id, 0, &ray, 2, &mut dist, true));
        assert!(!line_walk(
            &store,
            1.0,
            &GeTransformation::IDENTITY,
            CollisionModelId::NULL,
            0,
            &ray,
            2,
            &mut dist,
            true,
        ));
    }
}

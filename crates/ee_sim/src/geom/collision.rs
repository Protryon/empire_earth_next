//! The triangles the simulation hits: plain data decoded with each model ([`crate::geom::catalog::ModelCatalog`] holds
//! them), so hit tests (`line_walk`, `scaled_walk`, `model_walk`) and the UI's picking read no model of the renderer.
//!
//! - A farm's ground and crops are not in the catalog: its unit holds them until the farm ends
//!   ([`crate::geom::farm::FieldMesh`]). Other generated meshes are visual only.
//! - What the renderer changes on a model it draws does not reach these triangles.

use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeBoundingBox, GeTransformation, GeVector};

use crate::geom::catalog::{ModelCatalog, ModelId};
use crate::geom::farm::FieldMesh;
use crate::geom::physical_walk::{line_walk, scaled_walk, GePhysicalMaterial, Models, Placed, TriangleKey};
use crate::world::unit::Unit;
use std::sync::Arc;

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

#[derive(Clone, Debug, PartialEq)]
pub struct CollisionModel {
    pub has_parent: bool,
    pub center: Ge3DPoint,
    pub lod_count: u32,
    pub materials: Arc<[CollisionMaterial]>,
    /// Per-LOD triangle vertex indices (3 `u16` indices per polygon, matching `GEPolygonArray`).
    pub lod_indices: Arc<[Vec<u16>]>,
    /// Unique vertex-position arrays (one per non-shared frame).
    pub vertex_arrays: Arc<[Vec<Ge3DPoint>]>,
    pub frames: Arc<[CollisionFrame]>,
}

/// Where a walk finds its collision models. Every fact of a model that is gone is empty.
pub trait ModelSource {
    type Id: Copy;
    fn with_model<R>(&self, id: Self::Id, f: impl FnOnce(&CollisionModel) -> R) -> Option<R>;
    fn child_count(&self, id: Self::Id) -> u32;
    fn child(&self, id: Self::Id, index: u32) -> Self::Id;
}

/// A model of a walk that can meet a farm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkModel {
    Loaded(Option<ModelId>),
    Ground,
    Crops,
}

/// The loaded models and the one farm field a walk meets (none once its farm ended).
pub struct WalkModels<'a> {
    pub loaded: &'a ModelCatalog,
    pub field: Option<&'a FieldMesh>,
}

impl ModelSource for WalkModels<'_> {
    type Id = WalkModel;

    fn with_model<R>(&self, id: WalkModel, f: impl FnOnce(&CollisionModel) -> R) -> Option<R> {
        match id {
            WalkModel::Loaded(id) => self.loaded.with_model(id, f),
            WalkModel::Ground => self.field.map(|field| f(&field.ground)),
            WalkModel::Crops => self.field.map(|field| f(&field.crops)),
        }
    }

    fn child_count(&self, id: WalkModel) -> u32 {
        match id {
            WalkModel::Loaded(id) => self.loaded.child_count(id),
            WalkModel::Ground => u32::from(self.field.is_some()),
            WalkModel::Crops => 0,
        }
    }

    fn child(&self, id: WalkModel, index: u32) -> WalkModel {
        match id {
            WalkModel::Loaded(id) => WalkModel::Loaded(self.loaded.child(id, index)),
            WalkModel::Ground if index == 0 && self.field.is_some() => WalkModel::Crops,
            _ => WalkModel::Loaded(None),
        }
    }
}

impl<S: ModelSource> Models for S {
    type M = S::Id;

    fn is_null(&self, m: Self::M) -> bool {
        self.with_model(m, |_| ()).is_none()
    }

    fn has_parent(&self, m: Self::M) -> bool {
        self.with_model(m, |cm| cm.has_parent).unwrap_or(false)
    }

    fn internal_transform(&self, m: Self::M, frame: u32) -> GeTransformation {
        self.with_model(m, |cm| cm.frames.get(frame as usize).map(|f| f.internal_transform))
            .flatten()
            .unwrap_or(GeTransformation::IDENTITY)
    }

    fn center(&self, m: Self::M) -> Ge3DPoint {
        self.with_model(m, |cm| cm.center).unwrap_or_default()
    }

    fn radius(&self, m: Self::M, frame: u32) -> f32 {
        self.with_model(m, |cm| cm.frames.get(frame as usize).map(|f| f.radius)).flatten().unwrap_or(0.0)
    }

    fn bbox(&self, m: Self::M, frame: u32) -> GeBoundingBox {
        self.with_model(m, |cm| cm.frames.get(frame as usize).map(|f| f.bbox)).flatten().unwrap_or_default()
    }

    fn material_count(&self, m: Self::M) -> u32 {
        self.with_model(m, |cm| cm.materials.len() as u32).unwrap_or(0)
    }

    fn material(&self, m: Self::M, index: u32, lod: u32) -> GePhysicalMaterial {
        self.with_model(m, |cm| {
            let mat = cm.materials.get(index as usize)?;
            let (polygon_start, polygon_length) = mat.lod_ranges.get(lod as usize).copied().unwrap_or((0, 0));
            Some(GePhysicalMaterial { vertex_start: mat.vertex_start, polygon_start, polygon_length })
        })
        .flatten()
        .unwrap_or_default()
    }

    fn triangle(&self, m: Self::M, key: TriangleKey) -> [Ge3DPoint; 3] {
        self.with_model(m, |cm| {
            let slot = cm.frames.get(key.frame as usize)?.vertex_slot?;
            let verts = cm.vertex_arrays.get(slot)?;
            let indices = cm.lod_indices.get(key.lod as usize)?;
            let base = key.polygon as usize * 3;
            let corner = |c: usize| -> Ge3DPoint {
                let idx = u32::from(indices.get(base + c).copied().unwrap_or(0)).wrapping_add(key.vertex_start);
                verts.get(idx as usize).copied().unwrap_or_default()
            };
            Some([corner(0), corner(1), corner(2)])
        })
        .flatten()
        .unwrap_or_default()
    }

    fn sub_model_count(&self, m: Self::M) -> u32 {
        self.child_count(m)
    }

    fn sub_model(&self, m: Self::M, index: u32) -> Self::M {
        self.child(m, index)
    }

    fn lod_count(&self, m: Self::M) -> u32 {
        self.with_model(m, |cm| cm.lod_count).unwrap_or(0)
    }

    fn polygon_count(&self, m: Self::M, lod: u32) -> u32 {
        self.with_model(m, |cm| {
            cm.materials
                .iter()
                .fold(0u32, |acc, mat| acc.wrapping_add(mat.lod_ranges.get(lod as usize).map_or(0, |r| r.1)))
        })
        .unwrap_or(0)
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

/// Combat unit-vs-unit physical intersection test (`EEComplexUnit::mPhysicalModel.Intersects(...)`)
/// over the models of the graphic table.
pub fn units_scaled_walk(
    models: &ModelCatalog,
    a_unit: &Unit,
    b_unit: &Unit,
    line: Option<&[f32; 6]>,
    lod: u32,
    scale: f32,
) -> bool {
    let a = &a_unit.physical_model;
    let b = &b_unit.physical_model;
    let l = line.map_or(
        Ge3DLine { start: Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 }, direction: GeVector { x: 0.0, y: 0.0, z: 0.0 } },
        |f| Ge3DLine {
            start: Ge3DPoint { x: f[0], y: f[1], z: f[2] },
            direction: GeVector { x: f[3], y: f[4], z: f[5] },
        },
    );
    let this = Placed { location: a.location, model: WalkModel::Loaded(a.model), scale: a.scale, frame: a.frame };
    let field = b.built.as_ref().and_then(|built| built.mesh.as_deref());
    let (model, frame) = if b.built.is_some() { (WalkModel::Ground, 0) } else { (WalkModel::Loaded(b.model), b.frame) };
    scaled_walk(
        &WalkModels { loaded: models, field },
        &this,
        &b.location,
        model,
        frame,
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

    fn unit_cube_model(has_parent: bool) -> CollisionModel {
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
            materials: vec![CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 2)] }].into(),
            lod_indices: vec![vec![0, 1, 2, 0, 2, 3]].into(),
            vertex_arrays: vec![verts].into(),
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
            ]
            .into(),
        }
    }

    #[test]
    fn projectile_tests_the_generated_farm_mesh_at_its_tile_scale() {
        let store = ModelCatalog::of_nodes(vec![(None, unit_cube_model(false))]);
        let mut projectile = Unit::new(true);
        projectile.physical_model.model = ModelId::from_raw(1);
        projectile.physical_model.location.m[2][3] = 4.0;
        let mut farm = Unit::new(true);
        farm.physical_model.scale = 2.0;
        // Start outside the scaled sphere and cross the triangle plane.
        let shot = [0.0, 0.0, 4.0, 0.0, 0.0, -8.0];
        assert!(!units_scaled_walk(&store, &projectile, &farm, Some(&shot), 2, 1.0));
        let mesh = unit_cube_model(false);
        let volumes = crate::world::unit::ModelVolumes {
            center: mesh.center,
            radius: mesh.frames[0].radius,
            bbox: mesh.frames[0].bbox,
        };
        let mut crops = unit_cube_model(true);
        Arc::make_mut(&mut crops.frames)[0].internal_transform.m[1][3] = 3.0;
        let field = Arc::new(FieldMesh { ground: mesh, crops });
        farm.physical_model.built = Some(crate::world::unit::BuiltModel { volumes, mesh: Some(field) });
        assert!(units_scaled_walk(&store, &projectile, &farm, Some(&shot), 2, 1.0));
        // The crops stand three units along y, six at the tile's scale.
        projectile.physical_model.location.m[1][3] = 6.0;
        let at_crops = [0.0, 6.0, 4.0, 0.0, 0.0, -8.0];
        assert!(units_scaled_walk(&store, &projectile, &farm, Some(&at_crops), 2, 1.0));
        projectile.physical_model.location.m[1][3] = 0.0;
        farm.physical_model.location.m[0][3] = 10.0;
        assert!(!units_scaled_walk(&store, &projectile, &farm, Some(&shot), 2, 1.0));
        // Once the farm ended, the unit has no triangles left to hit.
        farm.physical_model.location.m[0][3] = 0.0;
        farm.physical_model.built.as_mut().unwrap().mesh = None;
        assert!(!units_scaled_walk(&store, &projectile, &farm, Some(&shot), 2, 1.0));
    }

    #[test]
    fn line_walk_hits_and_misses_triangles_and_shared_frames() {
        let store = ModelCatalog::of_nodes(vec![(None, unit_cube_model(false))]);
        let id = ModelId::from_raw(1);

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
        let mut child = unit_cube_model(true);
        Arc::make_mut(&mut child.frames)[0].internal_transform.m[0][3] = 10.0;
        let parent_id = ModelId::from_raw(1);
        let store = ModelCatalog::of_nodes(vec![(None, unit_cube_model(false)), (parent_id, child)]);

        // Ray misses parent at x=0, hits child at x=10.
        let ray = Ge3DLine { start: Ge3DPoint::new(10.0, 0.0, 2.0), direction: GeVector::new(0.0, 0.0, -4.0) };
        let mut dist = 0.0f32;
        assert!(line_walk(&store, 1.0, &GeTransformation::IDENTITY, parent_id, 0, &ray, 2, &mut dist, true));
        assert!((dist - 0.5).abs() < 1e-5);
    }

    #[test]
    fn scaled_walk_and_model_walk_match_overlap_and_retry_line() {
        let store = ModelCatalog::of_nodes(vec![(None, unit_cube_model(false)), (None, unit_cube_model(false))]);
        let (a_id, b_id) = (ModelId::from_raw(1), ModelId::from_raw(2));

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
}

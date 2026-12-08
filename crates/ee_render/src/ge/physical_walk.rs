//! Classic `GEModel*` adapter over `ee_sim::geom::physical_walk`'s model-triangle hit tests and physical walks.
//!
//! The pure walks (`line_walk`, `scaled_walk`, `model_walk`) and traits (`Models`, `Placed`, `GePhysicalMaterial`,
//! `TriangleKey`) live in `ee_sim::geom::physical_walk` and are re-exported here for classic callers.

use std::ffi::c_void;

use crate::ge::cppobj;
use crate::ge::modobj::{ee_ge_mod_get, ee_ge_mod_ptr, EeGeModPtr, EeGeModVal, EeGeModel};
use crate::ge::smallobj::{ee_ge_mat_get, EeGeMat, EeGeMatField};
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeBoundingBox, GeTransformation};
pub use ee_sim::geom::physical_walk::{
    line_walk, model_walk, scaled_walk, GePhysicalMaterial, Models, Placed, TriangleKey,
};

// ---- the game's models: read in place over `GEModel*` handles ----

/// Opaque marker passed by callers that still hold `*const EeGePhysicalModels` from [`ee_ge_physical_table`].
#[derive(Clone, Copy)]
pub struct EeGePhysicalModels {
    _private: u8,
}

/// The model's Rust object (`GEModel*` handles: `cppobj.rs`).
///
/// # Safety
/// `model` is a live `GEModel`.
unsafe fn model_obj(model: *const c_void) -> *mut EeGeModel {
    cppobj::counted(model as usize)
}

/// Element `i` of one of the model's arrays (the header's inline indexing).
///
/// # Safety
/// `model` is live and its array holds an `i`.
unsafe fn element<T: Copy>(model: *const c_void, which: EeGeModPtr, i: u32) -> T {
    *(ee_ge_mod_ptr(model_obj(model), which) as *const T).add(i as usize)
}

/// Direct [`Models`] implementation over live `GEModel*` handles in Rust.
pub(crate) struct GameModels;

// SAFETY (every method): the callers pass live `GEModel*` handles.
impl Models for GameModels {
    type M = *const c_void;
    fn is_null(&self, m: Self::M) -> bool {
        m.is_null()
    }
    fn has_parent(&self, m: Self::M) -> bool {
        unsafe { ee_ge_mod_get(model_obj(m), EeGeModVal::Parent) != 0 }
    }
    fn internal_transform(&self, m: Self::M, frame: u32) -> GeTransformation {
        unsafe { element(m, EeGeModPtr::InternalTransforms, frame) }
    }
    fn center(&self, m: Self::M) -> Ge3DPoint {
        unsafe { element(m, EeGeModPtr::Center, 0) }
    }
    fn radius(&self, m: Self::M, frame: u32) -> f32 {
        unsafe { element(m, EeGeModPtr::BoundingRadii, frame) }
    }
    fn bbox(&self, m: Self::M, frame: u32) -> GeBoundingBox {
        unsafe { element(m, EeGeModPtr::BoundingBoxes, frame) }
    }
    fn material_count(&self, m: Self::M) -> u32 {
        unsafe { ee_ge_mod_get(model_obj(m), EeGeModVal::MaterialCount) as u32 }
    }
    fn material(&self, m: Self::M, index: u32, lod: u32) -> GePhysicalMaterial {
        unsafe {
            let mat: *mut EeGeMat = cppobj::counted(element::<usize>(m, EeGeModPtr::Materials, index));
            GePhysicalMaterial {
                vertex_start: ee_ge_mat_get(mat, EeGeMatField::VertexStart, 0),
                polygon_start: ee_ge_mat_get(mat, EeGeMatField::PolygonStart, lod),
                polygon_length: ee_ge_mat_get(mat, EeGeMatField::PolygonLength, lod),
            }
        }
    }
    fn triangle(&self, m: Self::M, key: TriangleKey) -> [Ge3DPoint; 3] {
        let mut out = [Ge3DPoint::default(); 3];
        unsafe {
            crate::ge::modobj::ee_ge_mod_triangle(
                m,
                key.frame,
                key.lod,
                key.polygon,
                key.vertex_start,
                out.as_mut_ptr(),
            );
        }
        out
    }
    fn sub_model_count(&self, m: Self::M) -> u32 {
        unsafe { ee_ge_mod_get(model_obj(m), EeGeModVal::SubModelCount) as u32 }
    }
    fn sub_model(&self, m: Self::M, index: u32) -> Self::M {
        unsafe { element::<usize>(m, EeGeModPtr::SubModels, index) as *const c_void }
    }
    fn lod_count(&self, m: Self::M) -> u32 {
        unsafe { ee_ge_mod_get(model_obj(m), EeGeModVal::LodCount) as u32 }
    }
    fn polygon_count(&self, m: Self::M, lod: u32) -> u32 {
        unsafe { (*model_obj(m)).polygon_count_at(lod) }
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
        use crate::ge::modobj::ee_ge_pm_set_model;
        let mut placed: *mut c_void = std::ptr::null_mut();
        let mut distance = 0.0f32;
        unsafe {
            ee_ge_pm_set_model(&mut placed, model as *mut c_void);
            let hit = line_walk(&GameModels, scale, location, placed, frame, line, lod, &mut distance, true);
            ee_ge_pm_set_model(&mut placed, std::ptr::null_mut());
            hit
        }
    }
}

/// `GEPhysicalModel::Intersects(location, model, frame, line, lod, distance, exact)`; `scale` is the placed model's.
///
/// # Safety
/// `model` is a live `GEModel*` or null; the other pointers are valid.
#[allow(clippy::too_many_arguments)]
pub unsafe fn ee_ge_physical_line_walk(
    _table: *const EeGePhysicalModels,
    scale: f32,
    location: *const GeTransformation,
    model: *const c_void,
    frame: u32,
    line: *const Ge3DLine,
    lod: u32,
    distance: *mut f32,
    exact: bool,
) -> bool {
    let location = *location;
    let line = *line;
    let mut d = *distance;
    let id = ee_sim::geom::collision::CollisionModelId(model as usize);
    let hit = if ee_sim::geom::collision::has_model(id) {
        ee_sim::geom::collision::sim_line_walk(scale, &location, id, frame, &line, lod, &mut d, exact)
    } else {
        line_walk(&GameModels, scale, &location, model, frame, &line, lod, &mut d, exact)
    };
    *distance = d;
    hit
}

/// `GEPhysicalModel::Intersects(location, model, frame, line, exact, lod, x, y, z)` on the placed model
/// (`this_location`, `this_model`, `this_scale`, `this_frame`).
///
/// # Safety
/// As `ee_ge_physical_line_walk`; `model` and `this_model` are live `GEModel*`.
#[allow(clippy::too_many_arguments)]
pub unsafe fn ee_ge_physical_scaled_walk(
    _table: *const EeGePhysicalModels,
    this_location: *const GeTransformation,
    this_model: *const c_void,
    this_scale: f32,
    this_frame: u32,
    location: *const GeTransformation,
    model: *const c_void,
    frame: u32,
    line: *const Ge3DLine,
    exact: bool,
    lod: u32,
    x: f32,
    y: f32,
    z: f32,
) -> bool {
    let (location, line) = (*location, *line);
    let this_id = ee_sim::geom::collision::CollisionModelId(this_model as usize);
    let other_id = ee_sim::geom::collision::CollisionModelId(model as usize);
    if ee_sim::geom::collision::has_model(this_id) && ee_sim::geom::collision::has_model(other_id) {
        let this = Placed { location: *this_location, model: this_id, scale: this_scale, frame: this_frame };
        return ee_sim::geom::collision::sim_scaled_walk(&this, &location, other_id, frame, &line, exact, lod, x, y, z);
    }
    let this = Placed { location: *this_location, model: this_model, scale: this_scale, frame: this_frame };
    scaled_walk(&GameModels, &this, &location, model, frame, &line, exact, lod, x, y, z)
}

static GAME_TABLE: EeGePhysicalModels = EeGePhysicalModels { _private: 0 };

/// The game's table of the walks over C++ models (`GEPhysicalModel`'s walks, the unit picker's: ee_gfx
/// pick_walk.rs).
pub fn ee_ge_physical_table() -> *const EeGePhysicalModels {
    &GAME_TABLE
}

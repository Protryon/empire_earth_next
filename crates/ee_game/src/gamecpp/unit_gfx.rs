//! `EEGraphicObject` (`EEModel`) and `GEModel` helpers for the unit hosts (sim round 2).
//!
//! `ee_sim`'s unit hosts answer `EEGraphicObject` member reads and `GEModel` queries through these exports
//! instead of calling back into C++.

use crate::preload_media;
use ee_base::math::types::GeTransformation;
use ee_render::gfx::effect_reads;
use ee_sim::geom::model_handle::ModelHandle;

/// Copy the selected model's transforms, in child-to-root order.
pub fn tag_chain(model: ModelHandle, frame: u32) -> Vec<[[f32; 4]; 4]> {
    effect_reads::model_info(Some(model)).chain_at(frame as usize).into_iter().map(|t| t.m).collect()
}

/// `EEGraphicObject::mTopPoint` (`top`) / `mDefaultPoint` (`!top`).
pub fn ee_units_gobj_point(gobj: u64, top: bool) -> [f32; 3] {
    preload_media::with_graphic(gobj as usize, |r| {
        let point = if top { r.mTopPoint } else { r.mDefaultPoint };
        [point.x, point.y, point.z]
    })
    .unwrap_or_default()
}

/// `GEModel::GetBoundingBox(frame).GetTopRightBack()`.
pub fn ee_units_gemod_box_top(model: Option<ModelHandle>, frame: u32) -> [f32; 3] {
    let top = effect_reads::model_box(model, frame as usize).top_right_back;
    [top.x, top.y, top.z]
}

/// `GEModel::GetBoundingBox(frame).Transform(t).GetTopRightBack().GetZ()`.
pub fn ee_units_gemod_box_transform_top_z(model: Option<ModelHandle>, frame: u32, t: &[[f32; 4]; 4]) -> f32 {
    let b = effect_reads::model_box(model, frame as usize);
    b.transform(&GeTransformation { m: *t }).top_right_back.z
}

/// `GEModel::GetInternalTransform(frame)`.
pub fn ee_units_gemod_internal_transform(model: Option<ModelHandle>, frame: u32) -> [[f32; 4]; 4] {
    effect_reads::model_info(model).internal(frame as usize).unwrap_or(GeTransformation::IDENTITY).m
}

/// `GEModel::GetFrameCount()`.
pub fn ee_units_gemod_frame_count(model: Option<ModelHandle>) -> u32 {
    effect_reads::model_info(model).frame_count()
}

/// `GEModel::GetTagPoint(idx, frame)`.
pub fn ee_units_gemod_tag_point(model: Option<ModelHandle>, idx_frame: [u32; 2]) -> [f32; 3] {
    let [idx, frame] = idx_frame;
    let pt = effect_reads::model_tag_point(model, idx as usize, frame as usize);
    [pt.x, pt.y, pt.z]
}

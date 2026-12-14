//! `EEGraphicObject` (`EEModel`) and `GEModel` helpers for the unit hosts (sim round 2).
//!
//! `ee_sim`'s unit hosts answer `EEGraphicObject` member reads and `GEModel` queries through these exports
//! instead of calling back into C++.

use crate::preload_media;
use ee_base::math::types::GeTransformation;
use ee_render::gfx::effect_reads;
use ee_sim::geom::graphic::{FrameSource, ModelFrame};

/// The local point and its child-to-root transforms share one model record.
pub fn tag_chain((model, index): ee_sim::geom::graphic::Tag, frame: u32) -> ee_sim::units::uc_create::TagChain {
    let info = effect_reads::model_info(Some(model));
    let point = info.tag_point(index as usize, frame as usize).unwrap_or_default();
    let transforms =
        info.chain_at(frame as usize).into_iter().map(|step| std::array::from_fn(|i| step.m[i / 4][i % 4])).collect();
    ee_sim::units::uc_create::TagChain { point: [point.x, point.y, point.z], transforms }
}

/// `EEGraphicObject::mTopPoint` (`top`) / `mDefaultPoint` (`!top`).
pub fn ee_units_gobj_point(gobj: u64, top: bool) -> [f32; 3] {
    preload_media::with_graphic(gobj as usize, |r| {
        let point = if top { r.mTopPoint } else { r.mDefaultPoint };
        [point.x, point.y, point.z]
    })
    .unwrap_or_default()
}

/// Resolve the requested animation under the graphic lock. Release it before
/// reading the renderer cache, whose record owns both the bounds and the transform.
pub fn model_frame(source: FrameSource, frame: u32) -> ModelFrame {
    let model = match source {
        FrameSource::Physical(model) => model,
        FrameSource::Animation { graphic, slot } => {
            preload_media::with_graphic(graphic as usize, |r| r.mModels.get(slot).copied().flatten()).flatten()
        }
        FrameSource::Main(graphic) => preload_media::with_graphic(graphic as usize, |r| r.mModel).flatten(),
    };
    let info = effect_reads::model_info(model);
    ModelFrame {
        bounds: info.bounding_box(frame as usize).unwrap_or_default(),
        internal: info.internal(frame as usize).unwrap_or(GeTransformation::IDENTITY),
        count: info.frame_count(),
    }
}

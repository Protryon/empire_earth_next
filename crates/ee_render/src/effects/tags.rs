//! A graphic's tag points as the effects read them: from the model catalog, so they are there whether or not the
//! renderer has loaded the graphic.
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::geom::catalog::{ModelCatalog, ModelId};
pub use ee_sim::geom::tags::scale;
use ee_sim::geom::tags::{offset, point_at, EeGfxTagList, TagModels};
use std::sync::Arc;

/// One list of a graphic's tag points, with the models they are on.
#[derive(Clone, Debug)]
pub struct TagPoints {
    models: Arc<ModelCatalog>,
    list: EeGfxTagList<ModelId>,
}

impl TagPoints {
    pub fn new(models: &Arc<ModelCatalog>, list: &EeGfxTagList<ModelId>) -> Self {
        Self { models: models.clone(), list: list.clone() }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The model point `i` is on.
    pub fn model(&self, i: usize) -> ModelId {
        self.list.point(i).model
    }

    pub fn name(&self, i: usize) -> Vec<u8> {
        let point = self.list.point(i);
        self.models.tag_name(point.model, point.index as usize)
    }

    /// Point `i` at `frame` in the graphic's own space.
    pub fn offset(&self, i: usize, frame: usize) -> Ge3DPoint {
        offset(&*self.models, self.list.point(i), frame, None)
    }

    /// Point `i` at `frame` under `t`, turned by the turret `part` first when one is given.
    pub fn at(&self, i: usize, frame: u32, t: &GeTransformation, part: Option<&GeTransformation>) -> Ge3DPoint {
        point_at(&*self.models, self.list.point(i), frame as usize, t, part)
    }
}

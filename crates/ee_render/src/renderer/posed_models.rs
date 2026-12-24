//! A loaded model's draw as one value: the pose it is drawn in, whole, with its detail and the states. A pose is made
//! from nothing ([`Pose::of`]), so a draw shows what it says and nothing that an earlier draw of the same model left.

use std::sync::Arc;

use ee_base::math::types::GeTransformation;
use ee_sim::geom::model_handle::ModelHandle;

use super::model_store::ModelDrawState;
use super::models::ModelState;
use super::system::System;
use super::textures::MaterialTexture;
use crate::gfx::raster::EeGfxModel;
use crate::model_cache::ModelCache;
use crate::openformats::model_info::ModelInfo;

/// One draw of a loaded model.
#[derive(Clone, Debug, PartialEq)]
pub struct PosedModel {
    pub model: ModelHandle,
    pub pose: ModelDrawState,
    /// how much of the model's detail is asked for (1: all)
    pub detail: f32,
    pub state: ModelState,
}

/// The pose of a loaded model in the making.
pub struct Pose<'a> {
    models: &'a ModelCache,
    model: ModelHandle,
    info: Arc<ModelInfo>,
    /// Where the model as a whole is, its scale, opacity and frames.
    pub draw: ModelDrawState,
}

impl<'a> Pose<'a> {
    /// The root `model` as loaded.
    pub fn of(models: &'a ModelCache, model: ModelHandle) -> Self {
        let info = models.info(model).unwrap_or_else(ModelInfo::constructed);
        Pose { models, model, info, draw: ModelDrawState::default() }
    }

    /// The model at `place`, `scale` times its size.
    pub fn place(&mut self, place: &GeTransformation, scale: f32) {
        self.draw.set_post(&[], place.m);
        self.draw.set_scale(&[], scale);
    }

    /// The model at `frame`, `fraction` of the way to `next`.
    pub fn frames(&mut self, frame: u32, next: u32, fraction: f32) {
        self.draw.set_frame(&[], frame);
        self.draw.set_tween(&[], next, fraction);
    }

    /// `texture` on every material of the model and its sub-models.
    pub fn texture(&mut self, texture: Option<MaterialTexture>) {
        for (path, count) in material_counts(&self.info, Vec::new()) {
            for i in 0..count {
                self.draw.set_material_texture(&path, i, texture);
            }
        }
    }

    /// The materials after the first with the frame of `texture` that each names (past its `count` frames the first
    /// one), and the sub-models' materials with theirs, when it has one. A model of one material keeps what it has.
    pub fn texture_frames(&mut self, texture: MaterialTexture, count: u32) {
        let frame = |index| if index == 0 { texture } else { MaterialTexture { frame: Some(index), ..texture } };
        let node = Arc::clone(&self.info);
        if node.materials.len() <= 1 {
            return;
        }
        for (i, material) in node.materials.iter().enumerate().skip(1) {
            let shown = if material.texture_index < count { material.texture_index } else { 0 };
            self.draw.set_material_texture(&[], i, (count > 0).then(|| frame(shown)));
        }
        for (s, sub) in node.sub_models.iter().enumerate() {
            let Some(sub) = sub else { continue };
            for (j, material) in sub.materials.iter().enumerate().filter(|(_, m)| m.texture_index < count) {
                self.draw.set_material_texture(&[s as u32], j, Some(frame(material.texture_index)));
            }
        }
    }

    /// Material `material` of `part`, a node of this model, in `color`. A part of another model is left out.
    pub fn color(&mut self, part: ModelHandle, material: usize, color: [f32; 3]) {
        if let Some(path) = self.models.path_in(self.model, part) {
            self.draw.set_material_color(&path, material, color);
        }
    }

    /// `part`, a node of this model, turned by `turn` before its own place in it. A part of another model is left out.
    pub fn turn(&mut self, part: ModelHandle, turn: &GeTransformation) {
        if let Some(path) = self.models.path_in(self.model, part) {
            self.draw.set_pre(&path, turn.m);
        }
    }

    /// A gate's side: the first sub-model moved back by `part` of its place in the model. The move is the answer; none
    /// without a sub-model.
    pub fn slide(&mut self, part: f32) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        if self.info.sub_models.is_empty() {
            return t;
        }
        let place = self.info.sub_model(0).and_then(|sub| sub.internal(0)).unwrap_or(GeTransformation::IDENTITY);
        t.m[0][3] = -(place.x() * part);
        t.m[1][3] = -(place.y() * part);
        t.m[2][3] = -(place.z() * part);
        self.draw.set_post(&[0], t.m);
        t
    }

    /// The draw of the pose.
    pub fn drawn(self, detail: f32, state: ModelState) -> PosedModel {
        PosedModel { model: self.model, pose: self.draw, detail, state }
    }
}

/// The paths of `node` (at `path`) and of all sub-models below it, each with its material count.
pub(crate) fn material_counts(node: &Arc<ModelInfo>, path: Vec<u32>) -> Vec<(Vec<u32>, usize)> {
    let mut counts = Vec::new();
    let mut queue = vec![(Arc::clone(node), path)];
    while let Some((node, path)) = queue.pop() {
        for (j, sub) in node.sub_models.iter().enumerate() {
            let mut sub_path = path.clone();
            sub_path.push(j as u32);
            // (an empty slot: the original called through it)
            queue.push((sub.clone().unwrap_or_else(ModelInfo::constructed), sub_path));
        }
        counts.push((path, node.materials.len()));
    }
    counts
}

impl System {
    /// `draw` recorded into the block in progress, else drawn now by itself. The model keeps the pose until its next
    /// draw: an effect that draws a unit's own model once more (the additive pass) shows it as the unit had it.
    pub fn draw_posed(&mut self, draw: PosedModel) {
        self.renderer().media().models.set_draw(draw.model, draw.pose);
        self.draw_model(EeGfxModel::Loaded(draw.model), draw.detail, draw.state);
    }
}

#[cfg(test)]
#[path = "posed_models_tests.rs"]
mod tests;

//! A model's draw as one value: the pose it is drawn in, whole, with its detail and the states. A pose is made from
//! nothing ([`Pose::of`], or a draw list's own of the model), so a draw shows what it says and nothing that an earlier
//! draw of the same model left.

use std::sync::Arc;

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::geom::model_handle::ModelHandle;

use super::model_store::ModelDrawState;
use super::models::ModelState;
use super::textures::MaterialTexture;
use crate::effects::beam_stretch::{self, EeGfxBeamVertex};
use crate::model_cache::ModelCache;
use crate::openformats::model_info::ModelInfo;
use crate::scene::draw_names::EeGfxModel;
use crate::scene::quads::EeGfxTexCoord;

/// One draw of a model.
#[derive(Clone, Debug, PartialEq)]
pub struct PosedModel {
    /// a loaded model (its root) or one built in Rust
    pub model: EeGfxModel,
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
        PosedModel { model: EeGfxModel::Loaded(self.model), pose: self.draw, detail, state }
    }
}

/// The points and the texture coordinates of a mesh.
type PointsAndCoords = (Vec<[f32; 3]>, Vec<[f32; 2]>);

/// A node of a model in the pose that a draw list makes of the model.
pub(crate) struct PosedPart<'a> {
    pub models: &'a ModelCache,
    /// the node: the model itself or a sub-model
    pub model: EeGfxModel,
    /// its place in the model
    pub path: &'a [u32],
    pub pose: &'a mut ModelDrawState,
}

impl PosedPart<'_> {
    fn info(&self, model: ModelHandle) -> Arc<ModelInfo> {
        self.models.info(model).unwrap_or_else(ModelInfo::constructed)
    }

    /// `texture` on every material of the node and its sub-models.
    pub fn texture(&mut self, texture: Option<MaterialTexture>) {
        let counts = match self.model {
            EeGfxModel::None => return,
            EeGfxModel::Loaded(h) => material_counts(&self.info(h), self.path.to_vec()),
            EeGfxModel::Built(_) => vec![(Vec::new(), 1)],
        };
        for (path, count) in counts {
            for i in 0..count {
                self.pose.set_material_texture(&path, i, texture);
            }
        }
    }

    /// The node's frame-0 points and texture coordinates as the pose shows them. None but for a loaded model: only
    /// these are edited.
    fn vertices(&self) -> Option<PointsAndCoords> {
        let EeGfxModel::Loaded(h) = self.model else { return None };
        let (mut points, mut uvs) = self.models.mesh(h).map(|mesh| mesh.frame0_vertices()).unwrap_or_default();
        if let Some(edit) = self.pose.vertex_edit(self.path) {
            points = edit.shown.points.clone().unwrap_or(points);
            uvs = edit.shown.uvs.clone().unwrap_or(uvs);
        }
        Some((points, uvs))
    }

    /// The node's texture moved over it by `by` in u and v.
    pub fn scroll(&mut self, by: [f32; 2]) {
        let Some((_, mut uvs)) = self.vertices() else { return };
        for uv in &mut uvs {
            *uv = [uv[0] + by[0], uv[1] + by[1]];
        }
        self.pose.edit_vertices(self.path, None, uvs);
    }

    /// A tracer beam's stretch (EEE3DTracerBeam::DrawPass6): the vertices as beam.rs stretches them, the
    /// sub-models moved along with them.
    pub fn stretch(&mut self, length: f32, width: f32, scroll: f32) {
        let (EeGfxModel::Loaded(h), Some((points, uvs))) = (self.model, self.vertices()) else { return };
        let mut stretched: Vec<EeGfxBeamVertex> = points
            .iter()
            .zip(&uvs)
            .map(|(&[x, y, z], &[u, v])| EeGfxBeamVertex {
                point: Ge3DPoint { x, y, z },
                coord: EeGfxTexCoord { u, v },
            })
            .collect();
        beam_stretch::stretch(&mut stretched, length, width, scroll);
        let points = stretched.iter().map(|v| [v.point.x, v.point.y, v.point.z]).collect();
        let uvs = stretched.iter().map(|v| [v.coord.u, v.coord.v]).collect();
        self.pose.edit_vertices(self.path, Some(points), uvs);
        let info = self.info(h);
        for j in 0..info.sub_models.len() {
            let mut t = info.sub_model(j).and_then(|sub| sub.internal(0)).unwrap_or(GeTransformation::IDENTITY);
            t.m[1][3] = beam_stretch::stretch_y(t.y(), length);
            let path = [self.path, &[j as u32]].concat();
            self.pose.set_internal_frame0(&path, t.m);
        }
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

#[cfg(test)]
#[path = "posed_models_tests.rs"]
mod tests;

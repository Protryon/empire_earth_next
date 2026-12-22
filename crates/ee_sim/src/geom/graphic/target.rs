//! Immutable shot targets. The scan visits every animation in order, even
//! when two animations reuse the same model. Only the root supplies bounds.
use super::{Ge3DPoint, GeTransformation, ModelInfo};
use ee_data::tables::EE_DATA_GRAPHIC_STATES;
use std::sync::Arc;

#[derive(Default)]
struct Part {
    box_tops: Vec<Ge3DPoint>,
    attacks: Vec<Vec<Ge3DPoint>>,
}

impl Part {
    fn scan(&mut self, model: &ModelInfo, parent: GeTransformation) {
        // CollectTagPoints always composes frame zero, even when sampling
        // the top point at the last frame of animation five.
        let transform = parent.compose(&model.internal(0).unwrap_or(GeTransformation::IDENTITY));
        for (i, name) in model.tag_point_names.iter().enumerate() {
            if name.starts_with(b"attack") {
                self.attacks.push(
                    (0..model.frames.len())
                        .map(|frame| transform.apply_point(model.tag_point(i, frame).unwrap_or_default()))
                        .collect(),
                );
            }
        }
        for child in model.sub_models.iter().flatten() {
            self.scan(child, transform);
        }
    }
}

#[derive(Clone, Default)]
pub struct TargetGeometry {
    parts: [Option<Arc<Part>>; EE_DATA_GRAPHIC_STATES],
    shared: bool,
}

impl TargetGeometry {
    pub(super) fn from_model(model: &ModelInfo) -> Self {
        let mut part = Part {
            box_tops: (0..model.frames.len())
                .map(|frame| model.bounding_box(frame).unwrap_or_default().top_right_back)
                .collect(),
            ..Part::default()
        };
        part.scan(model, GeTransformation::IDENTITY);
        let part = Arc::new(part);
        Self { parts: std::array::from_fn(|_| Some(part.clone())), shared: true }
    }

    pub fn replace_part(&mut self, animation: usize, named: &Self) {
        self.parts[animation] = named.parts[0].clone();
    }

    pub fn box_top(&self, animation: usize, frame: u32) -> Ge3DPoint {
        self.parts
            .get(animation)
            .and_then(Option::as_ref)
            .and_then(|part| part.box_tops.get(frame as usize))
            .copied()
            .unwrap_or_default()
    }

    pub(in crate::geom) fn points(&self, row: &crate::geom::graphic_store::EeGameGraphicObject) -> TargetPoints {
        let mut points = TargetPoints {
            shared: self.shared || row.mModel.is_some(),
            default: row.mDefaultPoint,
            top: row.mTopPoint,
            attacks: row.mTags.as_ref().map_or_else(Vec::new, |tags| tags.attacks().to_vec()),
        };
        let last = row.fields.mLastFrames[5] as usize;
        for part in self.parts.iter().flatten() {
            for frames in &part.attacks {
                points.default = frames.first().copied().unwrap_or_default();
                points.attacks.push(points.default);
                if let Some(top) = frames.get(last) {
                    points.top = *top;
                }
            }
        }
        points
    }
}

pub(in crate::geom) struct TargetPoints {
    pub shared: bool,
    pub default: Ge3DPoint,
    pub top: Ge3DPoint,
    attacks: Vec<Ge3DPoint>,
}

impl TargetPoints {
    pub fn pick(&self, time: i32) -> Ge3DPoint {
        crate::geom::tags::pick_attack(&self.attacks, time).copied().unwrap_or(self.default)
    }
}

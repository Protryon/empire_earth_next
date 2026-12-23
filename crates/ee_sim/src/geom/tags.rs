//! The graphic objects' tag points whole in Rust (the Graphics + LLE cluster, round 1): what `EEGraphicObject`
//! kept in `mTagPointMaps` (the lists by point kind, then by root model), `mTagPoints` (the "weapon_mount" lists by
//! model part), `mColorGroups` (the "player color" materials by part) and `mPoints` (the "attack" points), the
//! part scan that fills them (`CollectTagPoints`, 0xd8bb2), the lookups (`GetTagPoints` 0xd84ec, `PickPoint`
//! 0xd8546), the colour setter (`SetGroupColor` 0xd9008), the lists' release (`EETagPointList::Clear` 0xdab52), the
//! points' geometry (`EETagPoint::GetOffset` 0xdab97 / 0xdac22, `GetPoint` 0xdaccd / 0xdad54) and
//! `EETagPointList::Scale` (0xe1814).
//!
//! A list is a vector of points, each the model it was tagged on (its handle, referenced) and the index of its tag
//! point (`EETagPointList`, `EETagPoint`); the lists are made and freed here only.
//!
//! The models are read through [`TagModels`]: the simulation's are the catalog's ([`crate::geom::catalog`]), the
//! renderer's the model cache's nodes (`CacheModels`), the tests' are fakes. The
//! point arithmetic is the C++'s (`GETransformation::Apply`'s sums in its order): the simulation reads these points (a
//! unit's weapon point, a carrier's deck).

use std::collections::BTreeMap;

use crate::geom::model_handle::ModelHandle;
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};

/// A graphic's model parts (`EEGraphicObject`'s 14 states).
const PARTS: usize = 14;

/// One tag point: the model it is tagged on and the index of the tag point in
/// that model's per-frame arrays (`EETagPoint`).
#[derive(Clone, Debug)]
pub struct EeGfxTagPoint<I = ModelHandle> {
    pub model: I,
    pub index: u32,
}

/// The tag points of one kind (`EETagPointList`).
#[derive(Clone, Debug)]
pub struct EeGfxTagList<I = ModelHandle> {
    points: Vec<EeGfxTagPoint<I>>,
}

impl<I> Default for EeGfxTagList<I> {
    fn default() -> Self {
        Self { points: Vec::new() }
    }
}

impl<I: Copy + Ord> EeGfxTagList<I> {
    /// Number of points in the list.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether the list is empty.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The points (`mPoints`).
    pub fn points(&self) -> &[EeGfxTagPoint<I>] {
        &self.points
    }

    /// Point `i`.
    pub fn point(&self, i: usize) -> &EeGfxTagPoint<I> {
        &self.points[i]
    }

    /// `Add` (0xd9a5d): a new point for tag point `index` of `model`.
    pub fn push(&mut self, model: I, index: u32) {
        self.points.push(EeGfxTagPoint { model, index });
    }
}

/// What the part scan and the points read of a model.
pub trait TagModels<I = ModelHandle> {
    fn tag_count(&self, model: I) -> usize;
    fn tag_name(&self, model: I, i: usize) -> Vec<u8>;
    /// `GetTagPoint(i, frame)` (the frame's array).
    fn tag_point(&self, model: I, i: usize, frame: usize) -> Ge3DPoint;
    fn internal(&self, model: I, frame: usize) -> GeTransformation;
    /// The internal transforms at `frame` of the model, then of each parent up to its root (a point's chain).
    fn chain(&self, model: I, frame: usize) -> Vec<GeTransformation>;
    /// The root of the model's hierarchy (itself for a root).
    fn root(&self, model: I) -> I;
    /// The sub-models (the empty slots left out).
    fn sub_models(&self, model: I) -> Vec<I>;
    fn frame_count(&self, model: I) -> u32;
    /// `GetBoundingBox(0)`.
    fn bounding_box(&self, model: I) -> GeBoundingBox;
}

/// A graphic object's tag points and attack points.
#[derive(Debug)]
pub struct EeGfxGraphicTags<I = ModelHandle> {
    /// `mTagPointMaps`: by kind, then by root model (both in key order, as the `std::map`s).
    kinds: BTreeMap<i32, BTreeMap<I, Box<EeGfxTagList<I>>>>,
    /// `mTagPoints`: the "weapon_mount" points by part.
    weapons: [Option<Box<EeGfxTagList<I>>>; PARTS],
    /// `mPoints`: every "attack" point
    points: Vec<Ge3DPoint>,
}

impl<I> Default for EeGfxGraphicTags<I> {
    fn default() -> Self {
        Self { kinds: BTreeMap::new(), weapons: Default::default(), points: Vec::new() }
    }
}

/// The graphic object's points the scan writes (`mDefaultPoint`, `mTopPoint`, `mBar`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScanPoints {
    pub default_point: Ge3DPoint,
    pub top: Ge3DPoint,
    pub bar: Ge3DPoint,
}

fn starts(name: &[u8], prefix: &[u8]) -> bool {
    name.starts_with(prefix)
}

pub use ee_models::is_weapon_mount;

pub(super) fn pick_attack(points: &[Ge3DPoint], time: i32) -> Option<&Ge3DPoint> {
    if points.is_empty() {
        return None;
    }
    // The original long was converted to the vector's size_t.
    let i = (time as i64 as u64) % (points.len() as u64);
    points.get(i as usize)
}

impl<I: Copy + Ord> EeGfxGraphicTags<I> {
    /// `CollectTagPoints(part, model, parent)` (0xd8bb2): `model`'s tag points (and its sub-models', under the
    /// combined transformation) into the kinds' lists for its root model (not for part 0's model's own when `part`
    /// is not 0), "weapon_mount" into the part's list, "attack" the default point (and the top point at frame
    /// `last5`, `mLastFrames[5]`), "status bar" the bar (else the box's top raises it). `part0` is `mModels[0]`.
    #[allow(clippy::too_many_arguments)]
    pub fn collect<M: TagModels<I>>(
        &mut self,
        models: &M,
        part: usize,
        model: I,
        parent: &GeTransformation,
        part0: Option<I>,
        last5: u32,
        out: &mut ScanPoints,
    ) {
        let transformation = parent.compose(&models.internal(model, 0));
        let root = models.root(model);
        let mut found = false;
        for i in 0..models.tag_count(model) {
            let name = models.tag_name(model, i);
            if Some(root) != part0 || part == 0 {
                for kind in ee_data::tables::tag_point_kinds(&name) {
                    let lists = self.kinds.entry(kind).or_default();
                    lists.entry(root).or_default().push(model, i as u32);
                }
            }
            if is_weapon_mount(&name) {
                self.weapons[part].get_or_insert_default().push(model, i as u32);
            }
            if starts(&name, b"attack") {
                out.default_point = transformation.apply_point(models.tag_point(model, i, 0));
                self.points.push(out.default_point);
                if last5 < models.frame_count(model) {
                    out.top = transformation.apply_point(models.tag_point(model, i, last5 as usize));
                }
            }
            if starts(&name, b"status bar") {
                out.bar = transformation.apply_point(models.tag_point(model, i, 0));
                found = true;
            }
        }
        if !found {
            let top = Ge3DPoint { x: 0.0, y: 0.0, z: models.bounding_box(model).top_right_back.z };
            let bar = transformation.apply_point(top);
            out.bar.z = if bar.z < out.bar.z { out.bar.z } else { bar.z };
        }
        for sub in models.sub_models(model) {
            self.collect(models, part, sub, &transformation, part0, last5, out);
        }
    }

    /// `GetTagPoints(part, kind)`'s lookup: the list of `kind` for the part's model `model` (None without one).
    pub fn find(&self, model: I, kind: i32) -> Option<&EeGfxTagList<I>> {
        self.kinds.get(&kind).and_then(|lists| lists.get(&model)).map(|b| &**b)
    }

    /// The part's "weapon_mount" list (`mTagPoints[part]`).
    pub fn weapon(&self, part: usize) -> Option<&EeGfxTagList<I>> {
        self.weapons.get(part).and_then(|w| w.as_deref())
    }

    /// `PickPoint` (0xd8546): attack point `time % count`, None without one (the default point then).
    pub fn pick(&self, time: i32) -> Option<&Ge3DPoint> {
        pick_attack(&self.points, time)
    }

    #[cfg(test)]
    pub(super) fn attacks(&self) -> &[Ge3DPoint] {
        &self.points
    }
}

/// `GetOffset(frame[, part])`: the tag point at `frame` (through `part` first when given), carried through its
/// model's and every parent model's internal transformation at that frame.
pub fn offset<I: Copy>(
    models: &impl TagModels<I>,
    point: &EeGfxTagPoint<I>,
    frame: usize,
    part: Option<&GeTransformation>,
) -> Ge3DPoint {
    let local = models.tag_point(point.model, point.index as usize, frame);
    let p = match part {
        Some(t) => t.apply_point(local),
        None => local,
    };
    models.chain(point.model, frame).iter().fold(p, |p, t| t.apply_point(p))
}

/// `GetPoint(frame, transformation[, part])`: the offset through `transformation`.
pub fn point_at<I: Copy>(
    models: &impl TagModels<I>,
    point: &EeGfxTagPoint<I>,
    frame: usize,
    transformation: &GeTransformation,
    part: Option<&GeTransformation>,
) -> Ge3DPoint {
    transformation.apply_point(offset(models, point, frame, part))
}

/// `EETagPointList::Scale` (0xe1814): the rotation rows scaled, the translation kept.
pub use crate::geom::graphic::scale;

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tests;

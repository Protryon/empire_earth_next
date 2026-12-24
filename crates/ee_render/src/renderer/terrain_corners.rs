//! The corners of a visible plan's polygons in the order they are drawn, kept from frame to frame: while the camera
//! stands still a frame draws the last one's corners, and the terrain pass keeps their buffer on the device.

use std::marker::PhantomData;
use std::ops::Range;
use std::sync::{Arc, Weak};

use super::terrain::{MaterialDraw, PlannedPolygon, TerrainCorner, WindowUpload, POLYGON_CAPACITY};
use super::terrain_visible::VisiblePlan;
use super::textures::TextureId;

/// A list of the plan's polygons (the terrain's or the water's) as the corners are made from it.
pub trait PlanPolygons {
    /// How many there are.
    fn count(plan: &VisiblePlan) -> usize;
    /// The material of one.
    fn material(plan: &VisiblePlan, index: usize) -> u32;
    /// One of them on the map's points.
    fn polygon(plan: &VisiblePlan, index: usize) -> PlannedPolygon;
}

/// The corners of one polygon list, as last made. They depend on
/// - the plan: a new one is made whenever the camera moves or the terrain, its textures or its water change, never one
///   edited in place, so its allocation tells it from others (the weak reference keeps the address from being used
///   again);
/// - the order of the materials;
/// - the fog of war, but only for the polygons without any alpha of their own: they are left out where all is seen.
#[derive(Default)]
pub struct PlanCorners<P> {
    polygons: PhantomData<P>,
    plan: Weak<VisiblePlan>,
    order: Vec<u32>,
    made: OrderedCorners,
    corners: Arc<Vec<TerrainCorner>>,
}

impl<P: PlanPolygons> PlanCorners<P> {
    /// The corners of the plan's polygons, material by material in `order`, and each material's draw.
    pub fn refresh(
        &mut self,
        plan: &Arc<VisiblePlan>,
        order: &[(Option<TextureId>, u32)],
        window: &WindowUpload,
    ) -> (Arc<Vec<TerrainCorner>>, Vec<MaterialDraw>) {
        let same = std::ptr::eq(self.plan.as_ptr(), Arc::as_ptr(plan))
            && self.order.iter().eq(order.iter().map(|(_, material)| material))
            && self.made.fogged.iter().all(|f| f.shown == f.any_unseen(window));
        if !same {
            // (the storage of the last ones, unless a frame still holds them)
            let storage = Arc::try_unwrap(std::mem::take(&mut self.corners)).unwrap_or_default();
            self.plan = Arc::downgrade(plan);
            self.order.clear();
            self.order.extend(order.iter().map(|&(_, material)| material));
            let count = P::count(plan).min(POLYGON_CAPACITY);
            let materials = (0..count).map(|i| P::material(plan, i));
            let corners;
            (corners, self.made) =
                corners_by_material(materials, |i| P::polygon(plan, i), &self.order, window, storage);
            self.corners = Arc::new(corners);
        }
        (self.corners.clone(), self.made.draws(order))
    }
}

/// What [`corners_by_material`] says of the corners it made.
#[derive(Default)]
pub struct OrderedCorners {
    /// a material of the order (its place there) and its corners, where it has any
    pub runs: Vec<(usize, Range<u32>)>,
    /// the polygons whose drawing depends on the fog of war, in their order
    fogged: Vec<Fogged>,
}

impl OrderedCorners {
    /// The draws, with the textures `order` shows now.
    pub fn draws(&self, order: &[(Option<TextureId>, u32)]) -> Vec<MaterialDraw> {
        let draw = |(place, corners): &(usize, Range<u32>)| MaterialDraw {
            texture: order[*place].0,
            corners: corners.clone(),
            point_sample: false,
        };
        self.runs.iter().map(draw).collect()
    }
}

/// A polygon without any alpha of its own.
struct Fogged {
    points: [Option<(u32, u32)>; 3],
    /// drawn: some corner is not fully seen
    shown: bool,
}

impl Fogged {
    fn any_unseen(&self, window: &WindowUpload) -> bool {
        self.points.iter().flatten().any(|&(x, y)| window.visibility(x, y) < 1.0)
    }
}

/// The polygons into corners (in `corners`, emptied first), material by material in `order` and in their own order
/// within one, minus those the classic skipped: every corner fully seen and transparent.
pub fn corners_by_material(
    materials: impl Iterator<Item = u32> + Clone,
    polygon: impl Fn(usize) -> PlannedPolygon,
    order: &[u32],
    window: &WindowUpload,
    mut corners: Vec<TerrainCorner>,
) -> (Vec<TerrainCorner>, OrderedCorners) {
    corners.clear();
    let mut made = OrderedCorners::default();
    // the polygons' numbers sorted by material (a counting sort: `ends` are the ends of the materials before, then
    // move to each material's own as its polygons are placed)
    let known = order.iter().max().map_or(0, |&m| m as usize + 1);
    let mut ends = vec![0usize; known + 1];
    for m in materials.clone() {
        if let Some(count) = ends.get_mut(m as usize + 1) {
            *count += 1;
        }
    }
    for m in 0..known {
        ends[m + 1] += ends[m];
    }
    let mut sorted = vec![0usize; ends[known]];
    for (i, m) in materials.enumerate().filter(|&(_, m)| (m as usize) < known) {
        let at = &mut ends[m as usize];
        sorted[*at] = i;
        *at += 1;
    }
    corners.reserve(sorted.len() * 3);
    for (place, &material) in order.iter().enumerate() {
        let start = corners.len() as u32;
        let first = if material == 0 { 0 } else { ends[material as usize - 1] };
        for &i in &sorted[first..ends[material as usize]] {
            let p = polygon(i);
            // (a negative alpha is the fog's own: 0 where the corner is fully seen)
            if !p.alpha.iter().any(|&alpha| alpha > 0.0) {
                let mut fogged = Fogged { points: p.visibility, shown: false };
                fogged.shown = fogged.any_unseen(window);
                let shown = fogged.shown;
                made.fogged.push(fogged);
                if !shown {
                    continue;
                }
            }
            corners.extend((0..3).map(|c| TerrainCorner {
                at: p.corners[c],
                color: p.color[c],
                visibility: p.visibility[c],
                alpha: (p.alpha[c] >= 0.0).then_some(p.alpha[c]),
                uv: p.uv[c],
            }));
        }
        let end = corners.len() as u32;
        if end > start {
            made.runs.push((place, start..end));
        }
    }
    (corners, made)
}

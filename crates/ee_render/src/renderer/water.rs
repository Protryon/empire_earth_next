//! The water pass's description (R3.3): what the classic `DrawWater(GETerrainMesh&)` drew, as data built on the CPU.
//!
//! - **The polygons** are the visible plan's water polygons (`renderer/terrain_visible.rs`): each water tile's two
//!   triangles over the water's surface points, the shore's corners at alpha 0 and the open water's at 0.5, the
//!   texture coordinates 0..1 a tile; drawn material by material in the water material list's order, each material
//!   showing its frame of the water's animation (`UpdateWaterAnimation`: material i the frame after i).
//! - **The surface's height** is the wave `TransformToCamera` gives each water point
//!   ([`super::terrain::water_height`]), in the terrain's window texture beside the point's visibility, so the water
//!   reads the frame's fog of war and wave where the terrain reads them.
//! - **The colour** is the mesh's water colour lit by the ambient and the lights from above (`Light`'s water arm),
//!   one colour for the frame; each corner is darkened by its point's visibility, as the terrain's.
//!
//! No render state here: the pass ([`super::terrain_pass`]'s water draw) knows its few: alpha blending, depth
//! LESS_EQUAL without writes, no culling, the texture modulating the corner colour, the scene's linear fog.

use std::sync::Arc;

use glam::Vec3;

use super::terrain::{CornerAt, CornerColor, MaterialDraw, PlannedPolygon, TerrainCorner, WindowUpload};
use super::terrain_corners::{PlanCorners, PlanPolygons};
use super::textures::TextureId;
use crate::renderer::terrain_visible::{VisiblePlan, WATER_POLYGON_CAPACITY};

/// The frame's water.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaterDraw {
    /// the water's lit colour (the mesh's water colour times the water's light), 0..1
    pub color: [f32; 3],
    pub corners: Arc<Vec<TerrainCorner>>,
    pub draws: Vec<MaterialDraw>,
}

/// The plan's water polygons on the map's points: a corner is the water over its point of the window,
/// coloured by the water and darkened by that point's visibility. The first
/// [`WATER_POLYGON_CAPACITY`] only (the classic arrays' size).
#[derive(Default)]
pub struct WaterPolygons;

impl PlanPolygons for WaterPolygons {
    fn count(plan: &VisiblePlan) -> usize {
        plan.water_polygons.len().min(WATER_POLYGON_CAPACITY)
    }

    fn material(plan: &VisiblePlan, index: usize) -> u32 {
        plan.water_polygons[index].material
    }

    fn polygon(plan: &VisiblePlan, index: usize) -> PlannedPolygon {
        let p = &plan.water_polygons[index];
        let points = p.vertices.map(|[a, b]| (plan.bottom_left_x.wrapping_add(a), plan.bottom_left_y.wrapping_add(b)));
        PlannedPolygon {
            corners: points.map(|(x, y)| CornerAt::Water(x, y)),
            visibility: points.map(Some),
            color: [CornerColor::Water; 3],
            alpha: p.alpha,
            uv: p.uv.unwrap_or_default(),
            material: p.material,
        }
    }
}

/// The water's light on its colour: (colour x light), per channel.
pub fn water_color(color: [f32; 3], light: [f32; 3]) -> [f32; 3] {
    (Vec3::from(color) * Vec3::from(light)).to_array()
}

/// The frame's water from the plan (its corners kept in `kept`), the water materials' textures (material i's, in list order: None where a
/// texture is not known to the renderer, drawn untextured) and the frame's window (the visibility the classic
/// skipped invisible polygons by); None without a visible tile row (the classic draws no water then).
pub fn water_draw(
    kept: &mut PlanCorners<WaterPolygons>,
    plan: &Arc<VisiblePlan>,
    textures: &[Option<TextureId>],
    window: &WindowUpload,
    color: [f32; 3],
) -> Option<WaterDraw> {
    if plan.rows.is_empty() {
        return None;
    }
    let order: Vec<(Option<TextureId>, u32)> =
        textures.iter().enumerate().map(|(i, &texture)| (texture, i as u32)).collect();
    let (corners, draws) = kept.refresh(plan, &order, window);
    Some(WaterDraw { color, corners, draws })
}

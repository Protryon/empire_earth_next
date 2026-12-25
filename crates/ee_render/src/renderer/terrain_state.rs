//! The terrain's render state (R4 step 2; it was `GETerrainMesh`'s drawing half, `ge/tmobj.rs`, behind the GE
//! object): the registered texture sets, the colour table, the water animation and the last visible frame (the
//! plan, the materials it references, the fog of war's point visibility). Each map owns one (`ee_game` keeps it in
//! the map's render slot); the terrain itself, the height field the simulation reads, is `ee_sim::terrain::TerrainField`,
//! passed in.
//!
//! The textures are the renderer's animated textures (`AnimatedTextureId`, loaded by the renderer: R4.5b step 5
//! part 2). The visible plan orders them by their id where the classic compared the `GETexture*` addresses (a tile's
//! base layer, the material map's draw order): the allocation order either way. The renderer keeps its textures for the
//! session: the state holds no reference to them.

use std::collections::HashMap;
use std::sync::Arc;

use crate::renderer::terrain::{PointFacts, PointRect, Ripple, TerrainPoints, WindowUpload};
use crate::renderer::terrain_visible::{self, GeVisibleInput, TextureOrder, VisiblePlan};
use crate::renderer::terrain_volume::TileRow;
use crate::renderer::terrain_water::{self, WATER_GRID};
use crate::renderer::textures::AnimatedTextureId;
use ee_sim::geom::viewport::GeViewport;
use ee_sim::terrain::mesh::{self as terrain_mesh, GeTerrainFog};
use ee_sim::terrain::{PointsRevision, TerrainField};

/// `GETM_VISIBLE_POINTS`: the side of the visible point arrays.
pub const VISIBLE_SIDE: usize = 257;
const SIDE: usize = VISIBLE_SIDE;
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// A registered texture set's id (`RegisterTextureSet`'s: the order of registration).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureSetId(pub u32);

/// `GETextureSet`: a width x height grid of a terrain's textures.
#[derive(Debug)]
pub struct TerrainTextureSet {
    /// `textures[x][y]` (`x * height + y`).
    textures: Vec<Option<AnimatedTextureId>>,
    width: u32,
    height: u32,
    coverage: u32,
}

impl TerrainTextureSet {
    /// `GETextureSet(width, height, coverage)`: every slot empty.
    pub fn new([width, height]: [u32; 2], coverage: u32) -> Self {
        let textures = vec![None; width as usize * height as usize];
        TerrainTextureSet { textures, width, height, coverage }
    }

    /// Tile coordinates repeat over the grid. An empty set or zero
    /// coverage has no texture for either terrain or water.
    fn slot(&self, [x, y]: [u32; 2]) -> Option<[u32; 2]> {
        let column = x.checked_div(self.coverage)?.checked_rem(self.width)?;
        let row = y.checked_div(self.coverage)?.checked_rem(self.height)?;
        Some([column, row])
    }

    fn index(&self, [column, row]: [u32; 2]) -> Option<usize> {
        (column < self.width && row < self.height).then(|| column as usize * self.height as usize + row as usize)
    }

    /// Files arrive by row. The visible mesh reads mirrored columns.
    /// Replace the whole set in one borrow, clearing any missing entries.
    pub fn attach_rows(&mut self, rows: &[Option<AnimatedTextureId>]) {
        if self.textures.is_empty() {
            return;
        }
        for (x, column) in self.textures.chunks_exact_mut(self.height as usize).rev().enumerate() {
            for (y, slot) in column.iter_mut().enumerate() {
                *slot = rows.get(y * self.width as usize + x).copied().flatten();
            }
        }
    }

    pub fn clear(&mut self) {
        self.textures.fill(None);
    }

    #[cfg(test)]
    fn set(&mut self, column: u32, row: u32, texture: Option<AnimatedTextureId>) {
        if let Some(index) = self.index([column, row]) {
            self.textures[index] = texture;
        }
    }

    pub(super) fn texture(&self, tile: [u32; 2]) -> Option<AnimatedTextureId> {
        let [column, row] = self.slot(tile)?;
        self.texture_at(column, row)
    }

    /// Read an absolute grid slot without wrapping it to another row.
    pub fn texture_at(&self, column: u32, row: u32) -> Option<AnimatedTextureId> {
        self.textures[self.index([column, row])?]
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub(super) fn columns(&self) -> &[Option<AnimatedTextureId>] {
        &self.textures
    }

    #[cfg(test)]
    pub(super) fn from_columns(
        [width, height]: [u32; 2],
        coverage: u32,
        textures: Vec<Option<AnimatedTextureId>>,
    ) -> Self {
        assert_eq!(textures.len(), width as usize * height as usize);
        Self { textures, width, height, coverage }
    }
}

/// `sWaterLastTime`: the last water step's time, shared by every map's terrain as the original's file static (the
/// scene keeps it: [`crate::renderer::scene_state::SceneView::terrain_water`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterClock {
    /// The last step's time (0 at the start).
    At(u32),
    /// TEST ONLY (the renderer's reference scenes): restarted, so the next step runs from time 0 and frame 0.
    Restarted,
}

impl Default for WaterClock {
    fn default() -> Self {
        WaterClock::At(0)
    }
}

/// The terrain's render state.
pub struct TerrainRender {
    /// `mRegisteredTextureSets` (None: a NULL registered for a missing terrain).
    texture_sets: Vec<Option<TerrainTextureSet>>,
    water_color: [f32; 3],
    /// The fog of war's visibility of each visible point (`[a][b]` at `a * SIDE + b`).
    terrain_visibility: Vec<f32>,
    /// `SetGlobalWaterState`'s 33 x 33 water texture grid (`[i][j]` at `i * WATER_GRID + j`).
    water_texture_indices: Vec<u32>,
    /// `mTerrainMaterialMap` (texture -> first list index) in its order, and the textures.
    terrain_map: Vec<(Option<AnimatedTextureId>, u32)>,
    terrain_materials: Vec<Option<AnimatedTextureId>>,
    /// `mWaterAnimationMaterialList`'s textures (one per water frame) and `mWaterMaterialList`'s.
    water_animation: Vec<Option<AnimatedTextureId>>,
    water_materials: Vec<Option<AnimatedTextureId>>,
    space_cliff_textures: Vec<Option<AnimatedTextureId>>,
    visible_water_percentage: f32,
    visible_space_percentage: f32,
    water_animation_frame: u32,
    global_water_set: TextureSetId,
    water_animation_period: u32,
    /// TEST ONLY (`EE_SIM_CAPTURE` set, as the colour fractal's seed): the textures ordered by rank, not id
    /// ([`TextureOrder::Ranked`]), so a tile's base layer and the materials' draw order are the same every run.
    pinned_texture_order: bool,
    /// The last frame's plan (its rows, window, visible points, polygons and materials). Never edited: another plan is
    /// another allocation, which is how [`crate::renderer::terrain_corners`] tells them apart.
    plan: Arc<VisiblePlan>,
}

impl TerrainRender {
    /// `GETerrainMesh()`'s drawing half: no texture set, a white colour table, no frame, the default water animation
    /// (period 80).
    pub fn new() -> Self {
        TerrainRender {
            texture_sets: Vec::new(),
            water_color: WHITE,
            terrain_visibility: vec![0.0; SIDE * SIDE],
            water_texture_indices: vec![0; WATER_GRID * WATER_GRID],
            terrain_map: Vec::new(),
            terrain_materials: Vec::new(),
            water_animation: Vec::new(),
            water_materials: Vec::new(),
            space_cliff_textures: Vec::new(),
            visible_water_percentage: 0.0,
            visible_space_percentage: 0.0,
            water_animation_frame: 0,
            global_water_set: TextureSetId(0),
            water_animation_period: 80,
            pinned_texture_order: !cfg!(test) && std::env::var_os("EE_SIM_CAPTURE").is_some(),
            plan: Arc::default(),
        }
    }

    // ---- the texture sets

    /// `RegisterTextureSet(set)`: the new set's id (the state owns the set; None registers a missing terrain's NULL).
    pub fn register_texture_set(&mut self, set: Option<TerrainTextureSet>) -> TextureSetId {
        self.texture_sets.push(set);
        TextureSetId((self.texture_sets.len() - 1) as u32)
    }

    /// `GetRegisteredTextureSet(id)` (None past the registered ones, or for a NULL).
    pub fn texture_set(&self, id: TextureSetId) -> Option<&TerrainTextureSet> {
        self.texture_sets.get(id.0 as usize).and_then(Option::as_ref)
    }

    /// `GetRegisteredTextureSet(id)`, to change its textures.
    pub fn texture_set_mut(&mut self, id: TextureSetId) -> Option<&mut TerrainTextureSet> {
        self.texture_sets.get_mut(id.0 as usize).and_then(Option::as_mut)
    }

    /// The registered texture sets as `TerrainField::load` checks a tile's set id: 1 for a registered, non-NULL
    /// set.
    pub fn valid_texture_sets(&self) -> [u8; 256] {
        let mut valid = [0u8; 256];
        for (i, v) in valid.iter_mut().enumerate() {
            *v = u8::from(self.texture_sets.get(i).is_some_and(Option::is_some));
        }
        valid
    }

    /// `SetSpaceCliffTextures(textures)`.
    pub fn set_space_cliff_textures(&mut self, textures: &[Option<AnimatedTextureId>]) {
        self.space_cliff_textures = textures.to_vec();
    }

    /// `NumSpaceCliffTextures`.
    pub fn space_cliff_texture_count(&self) -> usize {
        self.space_cliff_textures.len()
    }

    // ---- the colours

    pub fn vertex_color(&self, terrain: &TerrainField, x: u32, y: u32) -> [f32; 3] {
        terrain.vertex_color(x, y)
    }

    /// `GetWaterColor`: the water colour (white: nothing sets it).
    pub fn water_color(&self) -> [f32; 3] {
        self.water_color
    }

    // ---- the water

    /// `SetGlobalWaterState(set, colors, period, scale)`: the water's texture set (its textures the animation
    /// frames) and period, the 33 x 33 texture grid; the terrain's water colours (every underwater point
    /// recoloured).
    pub fn set_global_water_state(
        &mut self,
        terrain: &mut TerrainField,
        set_id: TextureSetId,
        color_id: u32,
        period: u32,
        scale: f32,
    ) {
        self.global_water_set = set_id;
        self.water_animation_period = period;
        self.water_animation.clear();
        let set = self.texture_sets.get(set_id.0 as usize).and_then(Option::as_ref);
        let (width, height) = set.map_or((0, 0), TerrainTextureSet::size);
        if let Some(set) = set {
            for i in 0..width {
                for j in 0..height {
                    self.water_animation.push(set.texture([i, j]));
                }
            }
        }
        let grid = terrain_water::water_texture_indices(height.wrapping_mul(width) as i32);
        for (dst, src) in self.water_texture_indices.chunks_mut(WATER_GRID).zip(grid.iter()) {
            dst.copy_from_slice(src);
        }
        terrain.set_water_colors(ee_sim::terrain::ColorSetId(color_id), scale);
    }

    /// `GetGlobalWaterSetID`: the water's texture set.
    pub fn global_water_set(&self) -> TextureSetId {
        self.global_water_set
    }

    /// `UpdateWaterAnimation()` at the clock's `now` (`TMGetTime`): the whole periods elapsed since the last step
    /// advance the water frame, and every water material shows its new frame.
    pub fn update_water_animation(&mut self, clock: &mut WaterClock, now: u32) {
        let frames = self.water_animation.len() as u32;
        let (last, from) = match *clock {
            WaterClock::At(last) => (last, self.water_animation_frame),
            WaterClock::Restarted => (0, 0),
        };
        let Some((frame, new_last)) =
            terrain_water::water_animation_step(now, last, self.water_animation_period, from, frames)
        else {
            return;
        };
        self.water_animation_frame = frame;
        *clock = WaterClock::At(new_last);
        let set = self.texture_sets.get(self.global_water_set.0 as usize).and_then(Option::as_ref);
        for i in 0..frames {
            let index = frame.wrapping_add(i) % frames;
            let texture = set.and_then(|s| s.texture([index, 1]));
            if let Some(slot) = self.water_materials.get_mut(i as usize) {
                *slot = texture;
            }
            self.water_animation[i as usize] = texture;
        }
    }

    /// The water materials' textures, in list order (material i shows the water animation's frame after i).
    pub fn water_textures(&self) -> &[Option<AnimatedTextureId>] {
        &self.water_materials
    }

    // ---- the frame

    /// `UpdateVisibleTerrain(camera, viewport, ...)`: the frame planned for the viewport over the map's terrain
    /// (`terrain_visible.rs`), the last frame's materials released and the material lists rebuilt from the plan's
    /// textures (each referenced).
    pub fn update_visible_terrain(&mut self, terrain: &TerrainField, viewport: &GeViewport, orthographic: bool) {
        let ranks = if self.pinned_texture_order {
            terrain_visible::texture_ranks(&self.texture_sets, &self.space_cliff_textures)
        } else {
            HashMap::new()
        };
        let order = if self.pinned_texture_order { TextureOrder::Ranked(&ranks) } else { TextureOrder::Id };
        let edges = terrain.edges();
        let input = GeVisibleInput {
            view: terrain.view(),
            left_edge: edges[0],
            top_edge: edges[1],
            right_edge: edges[2],
            bottom_edge: edges[3],
            space_tile_count: terrain.space_tile_count(),
            texture_sets: &self.texture_sets,
            space_cliff_textures: &self.space_cliff_textures,
            water_texture_indices: &self.water_texture_indices,
            side: SIDE as u32,
            order,
        };
        let plan = terrain_visible::update_visible_terrain(&input, viewport, orthographic);
        terrain.set_visible_tile_count(plan.num_visible_tiles);
        // the lists rebuilt (the water list from the animation frames)
        self.water_materials = self.water_animation.clone();
        // the terrain materials: the plan's textures in order (the map keeps a repeated texture's first index); the map
        // runs in the draw order: by id, or by rank when the order is pinned
        self.terrain_materials.clone_from(&plan.materials);
        let mut first = HashMap::new();
        for (k, &texture) in plan.materials.iter().enumerate() {
            first.entry(texture).or_insert(k as u32);
        }
        self.terrain_map = first.into_iter().collect();
        self.terrain_map.sort_by_key(|&(texture, _)| (order.key(texture), TextureOrder::Id.key(texture)));
        self.plan = Arc::new(plan);
        terrain.set_visible_window(ee_sim::terrain::field::VisibleWindow {
            origin: self.visible_bottom_left(),
            size: self.visible_tile_size(),
            rows: self.visible_rows().len() as u32,
        });
    }

    /// The last frame's plan.
    pub fn plan(&self) -> &Arc<VisiblePlan> {
        &self.plan
    }

    /// `GetVisibleTileRow`s: the last frame's visible tile rows.
    pub fn visible_rows(&self) -> &[TileRow] {
        &self.plan.rows
    }

    /// `GetTerrainVisibleBottomLeftIndices`: the visible window's bottom-left point.
    pub fn visible_bottom_left(&self) -> (u32, u32) {
        (self.plan.bottom_left_x, self.plan.bottom_left_y)
    }

    /// `GetTerrainVisibleTileDimensions`: the visible window's width and height in tiles.
    pub fn visible_tile_size(&self) -> (u32, u32) {
        (self.plan.tile_width, self.plan.tile_height)
    }

    /// `GetVisibleWaterPercentage`: the visible water's share, as the last fog of war counted it.
    pub fn visible_water_percentage(&self) -> f32 {
        self.visible_water_percentage
    }

    /// `UpdateFogOfWar(all)`: each visible point's visibility from the terrain's tile viewer counts, and the
    /// visible water and space shares.
    pub fn update_fog_of_war(&mut self, terrain: &TerrainField, all_visible: bool) {
        let plan = &self.plan;
        let fog = GeTerrainFog {
            visible_row_count: plan.rows.len(),
            bottom_left_x: plan.bottom_left_x,
            bottom_left_y: plan.bottom_left_y,
            tile_width: plan.tile_width,
            tile_height: plan.tile_height,
            num_visible_tiles: plan.num_visible_tiles,
            all_visible,
        };
        let view = terrain.view();
        let terrain_visibility = &mut self.terrain_visibility;
        if let Some((water, space)) = terrain_mesh::fog_of_war(
            &view,
            &fog,
            |i, j| plan.terrain_visible[i * SIDE + j],
            |i, j| plan.water_visible[i * SIDE + j],
            |i, j, v| terrain_visibility[i * SIDE + j] = v,
            |_i, _j, _v| {},
        ) {
            self.visible_water_percentage = water;
            self.visible_space_percentage = space;
            terrain.set_visible_percentages(water, space);
        }
    }

    /// The fog of war's visibility of the visible window's terrain point `[a][b]` (None: not a visible point).
    pub fn point_visibility(&self, a: u32, b: u32) -> Option<f32> {
        let (a, b) = (a as usize, b as usize);
        let i = a * SIDE + b;
        (a < SIDE && b < SIDE && self.plan.terrain_visible.get(i) == Some(&true)).then(|| self.terrain_visibility[i])
    }

    /// `mTerrainMaterialMap` in its order (the draw order): (texture, first material index), by id, or by rank
    /// when the order is pinned.
    pub fn material_map_in_order(&self) -> &[(Option<AnimatedTextureId>, u32)] {
        &self.terrain_map
    }

    /// The map's points as the new renderer's terrain reads them.
    pub fn points<'a>(&'a self, terrain: &'a TerrainField) -> RenderPoints<'a> {
        let rows = &terrain.view().point_rows;
        let width = rows.iter().map(|r| r.start + r.count).max().unwrap_or(0);
        RenderPoints { render: self, terrain, size: (width, rows.len() as u32) }
    }

    /// The new renderer's window over the last frame's visible points (`rect`): each point's fog of war visibility
    /// (0 where it is not a visible point), under water its height with the water's ripple, and the water's surface
    /// height over it, at the water clock `time` (as `TransformToCamera` moves them).
    pub fn terrain_window(&self, terrain: &TerrainField, rect: PointRect, ripple: Ripple, time: f32) -> WindowUpload {
        use crate::renderer::terrain::{terrain_ripple, water_height, water_texel, window_texel};
        let (x0, y0) = (self.plan.bottom_left_x, self.plan.bottom_left_y);
        let mut texels = Vec::with_capacity((rect.w * rect.h) as usize);
        for y in rect.y..rect.y + rect.h {
            for x in rect.x..rect.x + rect.w {
                let texel = match self.point_visibility(x.wrapping_sub(x0), y.wrapping_sub(y0)) {
                    Some(v) => {
                        let z = terrain.z(x, y);
                        water_texel(v, terrain_ripple((x, y), z, time, ripple), water_height((x, y), z, time, ripple))
                    }
                    None => window_texel(0.0, None),
                };
                texels.push(texel);
            }
        }
        WindowUpload { rect, texels }
    }
}

impl Default for TerrainRender {
    fn default() -> Self {
        Self::new()
    }
}

/// The map's points as the new renderer's terrain reads them (`renderer::terrain`): the terrain's heights and
/// normals, the state's colour table.
pub struct RenderPoints<'a> {
    render: &'a TerrainRender,
    terrain: &'a TerrainField,
    size: (u32, u32),
}

impl TerrainPoints for RenderPoints<'_> {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn revision(&self) -> Option<&PointsRevision> {
        Some(self.terrain.points_revision())
    }

    fn point(&self, x: u32, y: u32) -> Option<PointFacts> {
        let view = self.terrain.view();
        let row = view.point_rows.get(y as usize)?;
        if x.wrapping_sub(row.start) >= row.count {
            return None;
        }
        let p = view.point(x, y);
        let n = p.normal?;
        Some(PointFacts { z: p.z, normal: [n.x, n.y, n.z], color: self.render.vertex_color(self.terrain, x, y) })
    }
}

#[cfg(test)]
#[path = "terrain_state_tests.rs"]
mod tests;

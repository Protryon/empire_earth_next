//! The effect manager schedules the farm's simulation steps and projects each
//! field onto the draw list. The simulation builds the ground and crop triangles,
//! moves the stalks and attaches collision to the farm independently of draw state.
//! The draw copies retain the unit opacity and visibility behavior.

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{identity, load_point, save_point, EeGfxEffectRecord, EffectFile, SaveVersion};
use crate::gfx::effect_volcano::{load_area, save_area};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, Mesh};
use crate::gfx::raster::EeGfxModel;
use crate::gfx::volcano::EeGfxVolcanoArea;
use crate::renderer::built_models::ModelCounts;
use ee_sim::geom::farm::{self, EeGfxFarmField};

/// `kEffect3DFarm`
pub const EE_GFX_EFFECT_KIND_FARM: EffectKind = EffectKind(0x29);

const OK: i32 = 0;
/// `GetTileX()` of a unit off the map
const OFF_MAP: i32 = -10000;

/// 0x4bd920: the crop variant of a tile by (x / 2 % 4, y / 2 % 4).
const TILE_VARIANT: [[i32; 4]; 4] = [[0, 1, 2, 4], [4, 3, 0, 2], [1, 2, 4, 0], [2, 0, 3, 1]];
/// 0x4bd960: the ground texture by variant (`GetCropKind`).
const CROP_KIND: [u32; 5] = [0, 10, 6, 3, 1];
/// 0x4bd974: the crop texture by variant (`GetCropFrame`).
const CROP_FRAME: [u32; 5] = [13, 7, 8, 11, 9];

/// The farm's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectFarm {
    /// `mArea` (the farm's tiles) and `mCenter` (saved)
    pub area: EeGfxVolcanoArea,
    /// `mGroundModel` ("farm ground model"; its sub-model 0: the crops), referenced
    pub ground: EeGfxModel,
    /// `mGroundCopy`, `mCropsCopy`: the draw copies, referenced
    pub ground_copy: EeGfxModel,
    pub crops_copy: EeGfxModel,
    pub sway: farm::Sway,
    /// The sway frame the crops' model shows (`None`: upright). The queue brings it up to the simulation's.
    pub drawn_sway: Option<u8>,
    /// Retained only between file loading and attachment to the unit.
    pub pending_heights: Option<Box<farm::FarmHeights>>,
    /// `mRowLength`: the farm's tile size + 1
    pub row_length: i32,
    /// `mBB4` (saved; cleared by Load)
    pub bb4: bool,
    /// `mRebuild`: the crops are due (saved)
    pub rebuild: bool,
    /// `mHasCrops`: the farm is built
    pub has_crops: bool,
    /// `mDrawCrops`, `mDoppelganger`: what the queue decided for the draw
    pub draw_crops: bool,
    pub doppelganger: bool,
    /// the port's (R5a.3): the unit's draw opacity and whether the field is drawn, taken by the queue
    pub draw_opacity: f32,
    pub draw_shown: bool,
    /// The draw copies preview a move that has not yet reached a simulation step.
    pub preview: Option<(i32, i32, bool)>,
}

impl Default for EeGfxEffectFarm {
    fn default() -> EeGfxEffectFarm {
        EeGfxEffectFarm {
            area: EeGfxVolcanoArea::default(),
            ground: EeGfxModel::NULL,
            ground_copy: EeGfxModel::NULL,
            crops_copy: EeGfxModel::NULL,
            sway: Default::default(),
            drawn_sway: None,
            pending_heights: None,
            row_length: 0,
            bb4: false,
            rebuild: false,
            has_crops: false,
            draw_crops: false,
            doppelganger: false,
            draw_opacity: 1.0,
            draw_shown: false,
            preview: None,
        }
    }
}

/// What the farm reads of its unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxFarmUnit {
    /// `GetTileX()`, `GetTileY()`
    pub tile_x: i32,
    pub tile_y: i32,
    /// `GetClass()->GetTileSize()`
    pub tile_size: i32,
    /// the complex unit's `mIsBuilt`
    pub built: bool,
    /// the complex unit's `mCloaked`: the crop variant (0..4)
    pub cloaked: i32,
}

/// A flat terrain for hosts that answer no farm (the tests').
pub(crate) struct FlatTerrain;

impl crate::gfx::farm::FarmTerrain for FlatTerrain {
    fn z(&self, _: u32, _: u32) -> f32 {
        0.0
    }
    fn normal(&self, _: u32, _: u32) -> GeVector {
        GeVector { x: 0.0, y: 0.0, z: 1.0 }
    }
    fn mesh_z(&self, _: f32, _: f32) -> f32 {
        0.0
    }
}

/// The record's farm.
///
/// # Safety
/// `r` is a live record; no other reference to it lives during the use.
fn f(r: &mut EeGfxEffectRecord) -> &mut EeGfxEffectFarm {
    &mut r.farm
}

/// The crop frame of the unit's variant (`GetCropFrame`; its `mCloaked`, 0..4 as the farm sets it: the original read
/// past its table for another value, the first entry here).
fn crop_frame(u: &EeGfxFarmUnit) -> u32 {
    usize::try_from(u.cloaked).ok().and_then(|i| CROP_FRAME.get(i)).copied().unwrap_or(CROP_FRAME[0])
}

/// `PlaceArea` (0x4f0247): the tile rectangle, centre and vertex row length from the unit's tile and size.
fn place_area(a: &mut EeGfxEffectFarm, u: &EeGfxFarmUnit) {
    let x = u.tile_x as f32;
    let y = u.tile_y as f32;
    let size = u.tile_size as f32;
    a.area.left = x;
    a.area.top = y;
    a.area.right = size + x - 1.0;
    a.area.bottom = size + y - 1.0;
    let half = u.tile_size.wrapping_add(1) / 2;
    a.area.center.x = half as f32 + u.tile_x as f32;
    a.area.center.y = half as f32 + u.tile_y as f32;
    a.row_length = u.tile_size.wrapping_add(1);
}

/// `HasMoved` (0x4f0aa1): the unit's centre tile is not the field's centre.
fn has_moved(a: &EeGfxEffectFarm, u: &EeGfxFarmUnit) -> bool {
    let half = u.tile_size.wrapping_add(1) / 2;
    um::floor(a.area.center.x) != half.wrapping_add(u.tile_x)
        || um::floor(a.area.center.y) != half.wrapping_add(u.tile_y)
}

/// The field `farm.rs` builds over.
fn field(a: &EeGfxEffectFarm, u: &EeGfxFarmUnit) -> EeGfxFarmField {
    EeGfxFarmField {
        left: a.area.left,
        top: a.area.top,
        right: a.area.right,
        bottom: a.area.bottom,
        row_length: a.row_length,
        tile_size: u.tile_size as f32,
    }
}

/// An identity transformation at `p` (`SetPosition`).
fn at(p: Ge3DPoint) -> GeTransformation {
    let mut t = identity();
    t.m[0][3] = p.x;
    t.m[1][3] = p.y;
    t.m[2][3] = p.z;
    t
}

/// A copy filled with invisible placeholder triangles: polygon 0 holds the last triple's indices (the original set
/// polygon 0 every time); each triple's points and opacities within the `count` vertices (the original wrote past
/// the end when `count` is not a multiple of 3: `EEFarmPlaceholder`'s bounds).
fn placeholders(count: i32, polygons: u32) -> (Vec<EeGfxMeshVertex>, Vec<EeGfxMeshTriangle>) {
    let mut vertices = vec![EeGfxMeshVertex::default(); count.max(0) as usize];
    let mut triangles = vec![EeGfxMeshTriangle::default(); polygons as usize];
    let mut mesh = Mesh::new(&mut vertices, &mut triangles);
    let points = [
        Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
        Ge3DPoint { x: 0.0001, y: 0.0, z: 0.0 },
        Ge3DPoint { x: 0.0, y: 0.0001, z: 0.0 },
    ];
    let mut i: i32 = 0;
    while i < count {
        let first = i as i64;
        mesh.triangle(0, [first, first + 1, first + 2]);
        for (k, p) in points.iter().enumerate() {
            if i.wrapping_add(k as i32) < count {
                mesh.point(first + k as i64, *p);
                mesh.opacity(first + k as i64, 0.0);
            }
        }
        i = i.wrapping_add(3);
    }
    (vertices, triangles)
}

/// `BuildGroundModels` (0x4f04ee): the ground and crop draw copies, sized for the field, filled with placeholders.
fn build_copies(a: &mut EeGfxEffectFarm, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let width = a.area.right - a.area.left;
    let rl = a.row_length;
    let polygons = um::floor((width + 1.0) * um::floor(width + 1.0) as f32).wrapping_mul(2) as u32;
    let vertices = rl.wrapping_mul(rl);
    a.ground_copy = x.create_model(
        ModelCounts { polygons, vertices: vertices as u32, sub_models: 0 },
        "graphics farm ground model",
        1,
    );
    x.model_reference(a.ground_copy);
    let (v, t) = placeholders(vertices, polygons);
    x.store_mesh(a.ground_copy, &v, &t);
    x.material_ranges(a.ground_copy, polygons, vertices as u32);
    x.model_bounds(a.ground_copy);
    let w = um::floor(width + 1.0);
    let rows = g.int_param1;
    let polygons = w.wrapping_mul(w).wrapping_mul(rows).wrapping_mul(2) as u32;
    let vertices = rows.wrapping_mul(rl).wrapping_mul(w).wrapping_mul(2);
    a.crops_copy = x.create_model(
        ModelCounts { polygons, vertices: vertices as u32, sub_models: 0 },
        "graphics farm stalk model",
        1,
    );
    x.model_reference(a.crops_copy);
    let (v, t) = placeholders(vertices, polygons);
    x.store_mesh(a.crops_copy, &v, &t);
    x.material_ranges(a.crops_copy, polygons, vertices as u32);
    x.model_bounds(a.crops_copy);
}

/// `BuildGroundModel` (0x4ee7cd): the ground mesh over the field's tiles (also into the draw copy), placed; the farm's
/// crop variant from its first drop site's tile; the ground texture.
fn build_ground<H: Effect3DHost>(
    r: &mut EeGfxEffectRecord,
    h: &mut H,
    x: &mut DrawList,
    saved_variant: Option<i32>,
) -> i32 {
    let u = h.farm_unit();
    // SAFETY: the caller's contract; no reference to the record is kept across a host call
    let a = f(r);
    let size = u.tile_size as f32;
    let (polygons, vertices) = field(a, &u).ground_counts();
    if !a.ground.is_null() {
        x.model_dereference(a.ground);
    }
    a.preview = None;
    a.ground = x.create_model(ModelCounts { polygons, vertices, sub_models: 1 }, "farm ground model", 0);
    x.model_reference(a.ground);
    let dummy = x.create_sub_model(1, 3, a.ground);
    x.model_reference(dummy);
    let (v, t) = placeholders(3, 1);
    x.store_mesh(dummy, &v, &t);
    x.material_ranges(dummy, 1, 3);
    x.material_ranges(a.ground, polygons, vertices);
    x.material_ranges(a.ground_copy, polygons, vertices);
    let mut v = vec![EeGfxMeshVertex::default(); vertices as usize];
    let mut t = vec![EeGfxMeshTriangle::default(); polygons as usize];
    let mut mesh = Mesh::new(&mut v, &mut t);
    let (mut surface, mut place) = farm::Surface::ground(&field(a, &u), h.farm_terrain(), Some(&mut mesh));
    if let Some(heights) = &a.pending_heights {
        surface.restore_heights(&heights.ground, &mut place, &mut mesh);
    }
    let radius = surface.radius() * size;
    // The unit has no field from here until the next one is installed.
    h.end_farm();
    h.with_farm(|farm, _| *farm = Some(Box::new(farm::FarmGeometry::new(surface))));
    x.store_mesh(a.ground, &v, &t);
    x.store_mesh(a.ground_copy, &v, &t);
    x.model_dereference(dummy);
    x.model_bounds(a.ground);
    x.model_bounds(a.ground_copy);
    let transformation = at(place);
    x.model_transform(a.ground_copy, &transformation);
    x.model_scale(a.ground_copy, size);

    // SAFETY: as above
    r.transformation = transformation;
    h.move_to_transformation(r);

    // SAFETY: as above
    r.bounding_radius = radius;
    let kind = saved_variant.filter(|&k| (k as usize) < CROP_KIND.len()).unwrap_or_else(|| match h.farm_drop_site() {
        Some((tx, ty)) => TILE_VARIANT[((tx >> 1) & 3) as usize][((ty >> 1) & 3) as usize],
        None => 0,
    });
    h.farm_set_variant(kind);
    let texture = h.texture_at(CROP_KIND[kind as usize]);
    // SAFETY: as above
    let a = f(r);
    x.model_texture(a.ground, texture);
    x.model_texture(a.ground_copy, texture);
    OK
}

/// `BuildCrops` (0x4ef5fa): the crop rows as the ground's sub-model (as many rows a tile row as the effect's first int
/// parameter), also into the draw copy, textured with the variant's crop frame.
fn build_crops<H: Effect3DHost>(r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut H, x: &mut DrawList) {
    let u = h.farm_unit();
    // SAFETY: the caller's contract; no reference to the record is kept across a host call
    let a = f(r);
    let size = u.tile_size as f32;
    let rows = g.int_param1 as u32;
    let (polygons, vertices) = field(a, &u).crop_counts(rows);
    let model = x.create_sub_model(polygons, vertices, a.ground);
    x.material_ranges(model, polygons, vertices);
    x.material_ranges(a.crops_copy, polygons, vertices);
    let mut v = vec![EeGfxMeshVertex::default(); vertices as usize];
    let mut t = vec![EeGfxMeshTriangle::default(); polygons as usize];
    let mut mesh = Mesh::new(&mut v, &mut t);
    let (mut surface, mut place) = farm::Surface::crops(&field(a, &u), rows, g.size, h.farm_terrain(), Some(&mut mesh));
    if let Some(heights) = a.pending_heights.as_ref().and_then(|h| h.crops.as_ref()) {
        surface.restore_heights(heights, &mut place, &mut mesh);
    }
    // A failed media setup can leave no ground to attach this child to.
    h.with_farm(|farm, _| {
        if let Some(farm) = farm {
            farm.replace_crops(surface);
        }
    });
    a.drawn_sway = None;
    x.store_mesh(model, &v, &t);
    x.store_mesh(a.crops_copy, &v, &t);
    x.model_bounds(model);
    x.model_bounds(a.crops_copy);
    let transformation = at(place);
    x.model_transform(a.crops_copy, &transformation);
    x.model_scale(a.crops_copy, size);
    let crops_copy = a.crops_copy;
    let frame = crop_frame(&h.farm_unit());
    let texture = h.texture_at(frame);
    x.texture_wrap(texture);
    x.model_texture(model, texture);
    x.model_texture(crops_copy, texture);
}

/// `SetUp` (0x4f0c04): the graphic, the ground model, the sway reset; crops once the farm is built.
fn set_up<H: Effect3DHost>(r: &mut EeGfxEffectRecord, h: &mut H, x: &mut DrawList) -> i32 {
    let mut result = h.load_media();
    if result == OK {
        result = build_ground(r, h, x, None);
    }
    let built = h.farm_unit().built;
    // SAFETY: the caller's contract
    let a = f(r);
    a.has_crops = built;
    a.sway = Default::default();
    result
}

/// Reproject the two display meshes while the editor is paused. No variant write,
/// effect move, media selection or replacement of the collision geometry here.
fn preview_move(
    a: &mut EeGfxEffectFarm,
    u: &EeGfxFarmUnit,
    g: &EeGfxGraphicFacts,
    terrain: &dyn farm::FarmTerrain,
    x: &mut DrawList,
) {
    let tile = (u.tile_x, u.tile_y, a.has_crops);
    if a.preview == Some(tile) {
        return;
    }
    let mut moved = EeGfxEffectFarm::default();
    place_area(&mut moved, u);
    let field = field(&moved, u);
    let (polygons, vertices) = field.ground_counts();
    let mut v = vec![EeGfxMeshVertex::default(); vertices as usize];
    let mut t = vec![EeGfxMeshTriangle::default(); polygons as usize];
    let place = farm::ground(&field, terrain, &mut Mesh::new(&mut v, &mut t));
    x.store_mesh(a.ground_copy, &v, &t);
    x.model_bounds(a.ground_copy);
    if a.has_crops {
        let rows = g.int_param1 as u32;
        let (polygons, vertices) = field.crop_counts(rows);
        let mut v = vec![EeGfxMeshVertex::default(); vertices as usize];
        let mut t = vec![EeGfxMeshTriangle::default(); polygons as usize];
        farm::crops(&field, rows, g.size, terrain, &mut Mesh::new(&mut v, &mut t));
        x.store_mesh(a.crops_copy, &v, &t);
        x.model_bounds(a.crops_copy);
    }
    position_copies(x, a, &at(place), field.tile_size);
    a.preview = Some(tile);
}

fn position_copies(x: &mut DrawList, a: &EeGfxEffectFarm, position: &GeTransformation, size: f32) {
    for model in [a.ground_copy, a.crops_copy] {
        x.model_transform(model, position);
        x.model_scale(model, size);
    }
}

/// Take the crops' pose from the simulation. Steps move only the simulation's
/// geometry, so a field that is never drawn costs no model updates.
fn show_sway<H: Effect3DHost>(a: &mut EeGfxEffectFarm, crops: EeGfxModel, h: &mut H, x: &mut DrawList) {
    if a.drawn_sway == a.sway.frame {
        return;
    }
    h.with_farm(|geometry, _| {
        let Some(geometry) = geometry else { return };
        for (i, point) in geometry.crop_points().iter().enumerate() {
            x.set_vertex_point(crops, i as u32, point);
        }
        a.drawn_sway = a.sway.frame;
    });
}

/// `ElevationChanged` rebuilds the field and reloads its media.
fn rebuild<H: Effect3DHost>(r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut H, x: &mut DrawList) {
    let u = h.farm_unit();
    // SAFETY: the caller's contract
    place_area(f(r), &u);
    set_up(r, h, x);
    if h.farm_unit().built {
        build_crops(r, g, h, x);
    }
}

/// The farm's virtuals.
///
/// # Safety
/// As `effect_rising::effect3d`.
pub fn farm_effect<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> i32 {
    // SAFETY (every access below): the function's contract; no reference to the record is kept across a host call
    match op {
        // 0x4ee64c: the area, the flags, the draw copies
        EeGfxEffect3DOp::Create => {
            let u = h.farm_unit();
            let a = f(r);
            place_area(a, &u);
            a.ground = EeGfxModel::NULL;
            a.ground_copy = EeGfxModel::NULL;
            a.crops_copy = EeGfxModel::NULL;
            a.bb4 = false;
            a.rebuild = true;
            a.has_crops = false;
            a.draw_crops = false;
            a.doppelganger = false;
            a.draw_opacity = 1.0;
            a.draw_shown = false;
            a.preview = None;
            a.pending_heights = None;
            build_copies(a, g, x);
            OK
        }
        EeGfxEffect3DOp::SetUp => set_up(r, h, x),
        EeGfxEffect3DOp::Rebuild => {
            rebuild(r, g, h, x);
            OK
        }
        // 0x4f0f26: after the base's pointers, the area clamped to the farm's size, the models rebuilt
        EeGfxEffect3DOp::Repair => {
            let u = h.farm_unit();
            let a = f(r);
            let size = u.tile_size as f32;
            a.row_length = u.tile_size.wrapping_add(1);
            if a.area.right - a.area.left > size - 1.0 && a.area.bottom - a.area.top > size - 1.0 {
                a.area.right = a.area.left + size - 1.0;
                a.area.top = a.area.bottom - size + 1.0;
            }
            if let Some(heights) = &a.pending_heights {
                let layout = field(a, &u);
                if heights.ground.vertices.len() != layout.ground_counts().1 as usize
                    || heights
                        .crops
                        .as_ref()
                        .is_some_and(|c| c.vertices.len() != layout.crop_counts(g.int_param1 as u32).1 as usize)
                {
                    return ee_base::fs::Error::Failed.code();
                }
            }
            build_copies(a, g, x);
            // The first drop site can change after construction. Its current
            // tile can select a different crop animation and freeze a moving
            // collision mesh on reload. The unit already saved its variant.
            let result = build_ground(r, h, x, Some(u.cloaked));
            let built = h.farm_unit().built;
            f(r).has_crops = built;
            if built {
                build_crops(r, g, h, x);
                f(r).rebuild = false;
            } else {
                f(r).rebuild = true;
            }
            // The next shot can reach this field before the next sway step.
            // Restore the existing pose without advancing the clock.
            let a = f(r);
            a.pending_heights = None;
            let field_model = h.with_farm(|geometry, session| {
                let geometry = geometry.as_mut()?;
                if built && a.sway.frame.is_some() {
                    let circle = session.farm_sway.get_or_init(|| farm::SwayCircle::new(size, g.param3));
                    geometry.apply_sway(circle, &a.sway, &field(a, &u));
                }
                Some(geometry.model())
            });
            h.install_farm(field_model);
            result
        }
        // 0x4f02e7: the draw copies refreshed, queue 0, the draw's reads of the unit
        EeGfxEffect3DOp::Queue => {
            let result = h.base_queue(r);
            let a = f(r);
            if result != OK || a.ground_copy.is_null() || a.crops_copy.is_null() {
                return 10;
            }
            let built = h.farm_doppelganger();
            let a = f(r);
            if built >= 0 {
                a.draw_crops = built != 0;
                a.doppelganger = true;
            } else {
                a.doppelganger = false;
                a.draw_crops = a.has_crops;
            }
            let u = h.farm_unit();
            let placed = u.tile_x != OFF_MAP && u.tile_y != OFF_MAP;
            let position = r.transformation;
            let a = f(r);
            if g.free_camera && placed && has_moved(a, &u) {
                preview_move(a, &u, g, h.farm_terrain(), x);
            } else {
                if a.preview.take().is_some() {
                    position_copies(x, a, &position, u.tile_size as f32);
                }
                if a.has_crops {
                    let crops = x.sub_model(a.ground, 0);
                    show_sway(a, crops, h, x);
                    x.copy_vertices(crops, a.crops_copy, false);
                    x.model_bounds(a.crops_copy);
                }
                x.copy_vertices(a.ground, a.ground_copy, true);
                x.model_bounds(a.ground_copy);
            }
            h.queue(0);
            let opacity = h.farm_opacity(f(r).draw_opacity);
            f(r).draw_opacity = opacity;
            f(r).draw_shown = (g.unit_hit_points > 0 || !g.free_camera) && placed;
            OK
        }
        // 0x4f0ce2: the ground and the crops at the unit's opacity
        EeGfxEffect3DOp::DrawPass2 => {
            let a = &r.farm;
            if !a.draw_shown {
                return 0;
            }
            let (source, destination) = x.get_blending();
            let zbuffer = x.get_zbuffer();
            let alpha_ref = x.get_alpha_ref();
            x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
            x.set_zbuffer(ZBufferMode::TestAndWrite);
            x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
            x.set_shading_source(0);
            x.lighting(if a.doppelganger { EeGfxLighting::DimUnit } else { EeGfxLighting::Terrain });
            x.model_opacity(a.ground_copy, a.draw_opacity);
            x.model_opacity(a.crops_copy, a.draw_opacity);
            let mut result = x.model_draw(a.ground_copy, 1.0);
            if a.draw_crops {
                result = x.model_draw(a.crops_copy, 1.0);
            }
            x.set_alpha_ref(alpha_ref);
            x.set_zbuffer(zbuffer);
            x.set_blending(source, destination);
            x.set_shading_source(1);
            result
        }
        // 0x4f1043: a dead farm without a doppelganger ends. Otherwise build and sway
        // the crops before installing the current collision model on the unit.
        EeGfxEffect3DOp::Step => {
            let u = h.farm_unit();
            h.with_farm(|_, session| {
                session.farm_sway.get_or_init(|| farm::SwayCircle::new(u.tile_size as f32, g.param3));
            });
            if g.unit_hit_points <= 0 && !h.farm_doppelganger_any() {
                return 7;
            }
            // A moved farm keeps its existing media. Commit the new area, variant
            // and collision at the same tick even if the field was never visible.
            let u = if u.tile_x != OFF_MAP
                && u.tile_y != OFF_MAP
                && has_moved(&r.farm, &u)
                && h.with_farm(|geometry, _| geometry.is_some())
            {
                place_area(f(r), &u);
                build_ground(r, h, x, None);
                f(r).sway = Default::default();
                f(r).rebuild = true;
                h.farm_unit()
            } else {
                u
            };
            let a = f(r);
            if a.rebuild && u.built {
                build_crops(r, g, h, x);
                f(r).rebuild = false;
            }
            let a = f(r);
            a.has_crops = u.built;
            let animate = a.has_crops && !h.farm_loops(crop_frame(&u));
            let a = f(r);
            let field = field(a, &u);
            let field_model = h.with_farm(|geometry, session| {
                let geometry = geometry.as_mut()?;
                if animate {
                    let circle = session.farm_sway.get().expect("initialized on first step");
                    geometry.sway(circle, &mut a.sway, g.tick_time / g.param2, &field);
                }
                Some(geometry.model())
            });
            h.install_farm(field_model);
            OK
        }
        _ => 0,
    }
}

// A zero count denotes an absent mesh. Each present surface has a
// world-space origin followed by one local height per vertex.
fn read_surface(f: &mut impl EffectFile) -> Result<Option<farm::SurfaceHeights>, i32> {
    let mut count = 0;
    let status = f.read_u32(&mut count);
    if status != OK {
        return Err(status);
    }
    if count == 0 {
        return Ok(None);
    }
    if count > farm::MAX_SURFACE_VERTICES {
        return Err(ee_base::fs::Error::Failed.code());
    }
    let mut read = || {
        let mut value = 0.0;
        let status = f.read_f32(&mut value);
        if status != OK {
            return Err(status);
        }
        value.is_finite().then_some(value).ok_or(ee_base::fs::Error::Failed.code())
    };
    let base_z = read()?;
    let vertices = (0..count).map(|_| read()).collect::<Result<_, _>>()?;
    Ok(Some(farm::SurfaceHeights { base_z, vertices }))
}

fn write_surface(f: &mut impl EffectFile, surface: Option<&farm::SurfaceHeights>) -> i32 {
    let Some(surface) = surface else { return f.write_u32(0) };
    if surface.vertices.is_empty() || surface.vertices.len() > farm::MAX_SURFACE_VERTICES as usize {
        return ee_base::fs::Error::Failed.code();
    }
    let mut status = f.write_u32(surface.vertices.len() as u32);
    for z in std::iter::once(&surface.base_z).chain(&surface.vertices) {
        if status != OK {
            break;
        }
        if !z.is_finite() {
            return ee_base::fs::Error::Failed.code();
        }
        status = f.write_f32(*z);
    }
    status
}

/// `Load` (0x4f0c71; the graphic reloaded, the area, centre and flags; one flag cleared) or `Save` (0x4f0fe9) after
/// the base's, whose result both ignore.
pub fn farm_file<H: Effect3DHost, F: EffectFile>(
    load: bool,
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> i32 {
    let a = &mut r.farm;
    let has_sway = ee_sim::save_versions::EESaveHasFarmSway(version.major, version.minor);
    let has_heights = ee_sim::save_versions::EESaveHasFarmHeights(version.major, version.minor);
    if load {
        h.load_media();
        a.sway = farm::Sway::default();
        a.pending_heights = None;
        let mut res = load_area(f, &mut a.area);
        if res == OK {
            res = load_point(f, &mut a.area.center);
        }
        if res == OK {
            res = f.read_bool(&mut a.rebuild);
        }
        if res == OK {
            res = f.read_bool(&mut a.bb4);
            a.bb4 = false;
        }
        if res == OK && has_sway {
            let mut phase = 0.0;
            res = f.read_f32(&mut phase);
            if res == OK {
                let mut frame = -1;
                res = f.read_i32(&mut frame);
                if res == OK {
                    let Some(sway) = farm::Sway::from_saved(phase, frame) else {
                        return ee_base::fs::Error::Failed.code();
                    };
                    a.sway = sway;
                }
            }
        }
        if res == OK && has_heights {
            match read_surface(f) {
                Ok(Some(ground)) => match read_surface(f) {
                    Ok(crops) => a.pending_heights = Some(Box::new(farm::FarmHeights { ground, crops })),
                    Err(code) => return code,
                },
                Ok(None) => {}
                Err(code) => return code,
            }
        }
        res
    } else {
        let mut res = save_area(f, &a.area);
        if res == OK {
            res = save_point(f, &a.area.center);
        }
        if res == OK {
            res = f.write_bool(a.rebuild);
        }
        if res == OK {
            res = f.write_bool(a.bb4);
        }
        if res == OK && has_sway {
            res = f.write_f32(a.sway.phase);
            if res == OK {
                res = f.write_i32(a.sway.saved_frame());
            }
        }
        if res == OK && has_heights {
            let heights = h.with_farm(|geometry, _| geometry.as_ref().map(|g| g.heights()));
            let heights = a.pending_heights.as_deref().or(heights.as_ref());
            res = write_surface(f, heights.map(|h| &h.ground));
            if let Some(h) = heights.filter(|_| res == OK) {
                res = write_surface(f, h.crops.as_ref());
            }
        }
        res
    }
}

#[cfg(test)]
#[path = "effect_farm_tests.rs"]
mod tests;

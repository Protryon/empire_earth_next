//! The effect manager schedules the farm's simulation steps and projects each
//! field onto the draw list. The simulation builds the ground and crop triangles,
//! moves the stalks and attaches collision to the farm independently of draw state.
//! It keeps the same triangles for the display (`farm.mesh`), which the queue stores in the two drawn models.

use crate::gfx::effect_draw::{EffectQueue, Look, Shown};
use crate::gfx::effect_host::{EffectHost, MeshHost};
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_op::{EeGfxGraphicFacts, EffectOp, EffectStart};
use crate::gfx::effect_state::{identity, load_point, save_point, EffectOf, OpResult, SaveVersion, Stop};
use crate::gfx::effect_volcano::{load_area, save_area};
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{Mesh, MeshTriangle, MeshVertex};
use crate::gfx::raster::EeGfxModel;
use crate::gfx::volcano::EeGfxVolcanoArea;
use crate::renderer::built_models::ModelCounts;
use ee_sim::geom::farm::{self, EeGfxFarmField};

/// 0x4bd920: the crop variant of a tile by (x / 2 % 4, y / 2 % 4).
const TILE_VARIANT: [[i32; 4]; 4] = [[0, 1, 2, 4], [4, 3, 0, 2], [1, 2, 4, 0], [2, 0, 3, 1]];
/// 0x4bd960: the ground texture by variant (`GetCropKind`).
const CROP_KIND: [u32; 5] = [0, 10, 6, 3, 1];
/// 0x4bd974: the crop texture by variant (`GetCropFrame`).
const CROP_FRAME: [u32; 5] = [13, 7, 8, 11, 9];

/// The two surfaces of a field as they are drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxFarmMesh {
    ground: Layer,
    crops: Option<Layer>,
}

/// One surface: the triangles the simulation built and moves, and what the model needs besides them.
#[derive(Clone, Debug, PartialEq)]
struct Layer {
    vertices: Vec<MeshVertex>,
    triangles: Vec<MeshTriangle>,
    place: GeTransformation,
    size: f32,
    /// The graphic object's texture
    texture: u32,
    /// Whether the model has the vertices as they are
    stored: bool,
}

impl Layer {
    /// The surface that `build` writes, `(polygons, vertices)` big, in a field of `size` tiles.
    fn new(
        (polygons, vertices): (u32, u32),
        size: f32,
        texture: u32,
        build: impl FnOnce(&mut Mesh) -> Ge3DPoint,
    ) -> Self {
        let mut vertices = vec![MeshVertex::default(); vertices as usize];
        let mut triangles = vec![None; polygons as usize];
        let place = at(build(&mut Mesh::new(&mut vertices, &mut triangles)));
        Self { vertices, triangles, place, size, texture, stored: false }
    }

    /// Store the surface in `model`, which is made on first use.
    fn store<H: FarmHost>(&mut self, model: &mut EeGfxModel, name: &str, h: &mut H, x: &mut DrawList) {
        if self.stored {
            return;
        }
        if model.is_null() {
            let (polygons, vertices) = (self.triangles.len() as u32, self.vertices.len() as u32);
            *model = x.create_model(ModelCounts { polygons, vertices }, name, 1);
            x.model_reference(*model);
            x.material_ranges(*model, polygons, vertices);
        }
        x.store_mesh(*model, &self.vertices, &self.triangles);
        x.model_bounds(*model);
        x.model_transform(*model, &self.place);
        x.model_scale(*model, self.size);
        let texture = h.texture_at(self.texture);
        x.model_texture(*model, texture);
        x.keep_look(*model);
        self.stored = true;
    }
}

/// The farm's state.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectFarm {
    /// `area` (the farm's tiles) and `center` (saved)
    pub area: EeGfxVolcanoArea,
    /// `mGroundCopy`, `mCropsCopy`: the drawn models, referenced; made by the queue
    pub ground: EeGfxModel,
    pub crops: EeGfxModel,
    /// The field's display meshes (none before the first ground)
    pub mesh: Option<Box<EeGfxFarmMesh>>,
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
    /// The drawn models preview a move that has not yet reached a simulation step.
    pub preview: Option<(i32, i32, bool)>,
}

impl Default for EeGfxEffectFarm {
    fn default() -> EeGfxEffectFarm {
        EeGfxEffectFarm {
            area: EeGfxVolcanoArea::default(),
            ground: EeGfxModel::NULL,
            crops: EeGfxModel::NULL,
            mesh: None,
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
    /// The tile, `None` off the map
    pub tile: Option<[i32; 2]>,
    /// `GetClass()->GetTileSize()`
    pub tile_size: i32,
    /// the complex unit's `is_built`
    pub built: bool,
    /// the complex unit's `cloaked`: the crop variant (0..4)
    pub cloaked: i32,
}

impl EeGfxFarmUnit {
    /// The tile for the field's place, far from everything off the map.
    fn tile_or_far(&self) -> [i32; 2] {
        self.tile.unwrap_or([ee_sim::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP; 2])
    }
}

/// What the farm asks of its building and the ground.
pub trait FarmHost: EffectHost + MeshHost {
    fn farm_unit(&mut self) -> EeGfxFarmUnit;
    fn farm_terrain(&mut self) -> &dyn crate::gfx::farm::FarmTerrain;
    fn farm_drop_site(&mut self) -> Option<(i32, i32)>;
    fn farm_set_variant(&mut self, variant: i32);
    fn farm_loops(&mut self, index: u32) -> bool;
    fn farm_doppelganger_any(&mut self) -> bool;
    fn farm_doppelganger(&mut self) -> Option<bool>;
    fn farm_opacity(&mut self, opacity: f32) -> f32;
    fn with_farm<R>(
        &mut self,
        f: impl FnOnce(&mut Option<Box<ee_sim::geom::farm::FarmGeometry>>, &ee_sim::world::game_hooks::EffectResources) -> R,
    ) -> R
    where
        Self: Sized;
    fn install_farm(&mut self, built: Option<ee_sim::world::unit::BuiltModel>);
    /// The farm's geometry gone, and its mesh from the unit.
    fn end_farm(&mut self);
}

/// The record's farm.
fn f<'a>(r: &'a mut EffectOf<'_, EeGfxEffectFarm>) -> &'a mut EeGfxEffectFarm {
    r.own
}

/// The crop frame of the unit's variant (`GetCropFrame`; its `cloaked`, 0..4 as the farm sets it: the original read
/// past its table for another value, the first entry here).
fn crop_frame(u: &EeGfxFarmUnit) -> u32 {
    usize::try_from(u.cloaked).ok().and_then(|i| CROP_FRAME.get(i)).copied().unwrap_or(CROP_FRAME[0])
}

/// `PlaceArea` (0x4f0247): the tile rectangle, centre and vertex row length from the unit's tile and size.
fn place_area(a: &mut EeGfxEffectFarm, u: &EeGfxFarmUnit) {
    let [x, y] = u.tile_or_far().map(|v| v as f32);
    let size = u.tile_size as f32;
    a.area.left = x;
    a.area.top = y;
    a.area.right = size + x - 1.0;
    a.area.bottom = size + y - 1.0;
    let half = u.tile_size.wrapping_add(1) / 2;
    a.area.center.x = half as f32 + x;
    a.area.center.y = half as f32 + y;
    a.row_length = u.tile_size.wrapping_add(1);
}

/// `HasMoved` (0x4f0aa1): the unit's centre tile is not the field's centre.
fn has_moved(a: &EeGfxEffectFarm, u: &EeGfxFarmUnit) -> bool {
    let half = u.tile_size.wrapping_add(1) / 2;
    let [x, y] = u.tile_or_far();
    um::floor(a.area.center.x) != half.wrapping_add(x) || um::floor(a.area.center.y) != half.wrapping_add(y)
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

/// `BuildGroundModel` (0x4ee7cd): the ground mesh over the field's tiles, also for the display, placed; the farm's
/// crop variant from its first drop site's tile.
fn build_ground<H: FarmHost>(r: &mut EffectOf<'_, EeGfxEffectFarm>, h: &mut H, saved_variant: Option<i32>) -> OpResult {
    let u = h.farm_unit();
    let kind = saved_variant.filter(|&k| (k as usize) < CROP_KIND.len()).unwrap_or_else(|| match h.farm_drop_site() {
        Some((tx, ty)) => TILE_VARIANT[((tx >> 1) & 3) as usize][((ty >> 1) & 3) as usize],
        None => 0,
    });
    let a = f(r);
    let field = field(a, &u);
    a.preview = None;
    let mut built = None;
    let ground = Layer::new(field.ground_counts(), field.tile_size, CROP_KIND[kind as usize], |mesh| {
        let (mut surface, mut place) = farm::Surface::ground(&field, h.farm_terrain(), Some(mesh));
        if let Some(heights) = &a.pending_heights {
            surface.restore_heights(&heights.ground, &mut place, mesh);
        }
        built = Some(surface);
        place
    });
    let surface = built.expect("the ground was built");
    let radius = surface.radius() * field.tile_size;
    // The unit has no field from here until the next one is installed.
    h.end_farm();
    h.with_farm(|farm, _| *farm = Some(Box::new(farm::FarmGeometry::new(surface))));
    r.base.transformation = ground.place;
    f(r).mesh = Some(Box::new(EeGfxFarmMesh { ground, crops: None }));
    h.move_to_transformation(r.base);
    r.base.bounding_radius = radius;
    h.farm_set_variant(kind);
    Ok(())
}

/// `BuildCrops` (0x4ef5fa): the crop rows on the ground (as many rows a tile row as the effect's first int
/// parameter), also for the display, textured with the variant's crop frame.
fn build_crops<H: FarmHost>(r: &mut EffectOf<'_, EeGfxEffectFarm>, g: &EeGfxGraphicFacts, h: &mut H) {
    let &EeGfxGraphicFacts { int_param1: rows, .. } = g;
    let u = h.farm_unit();
    let a = f(r);
    let field = field(a, &u);
    let rows = rows as u32;
    let mut built = None;
    let crops = Layer::new(field.crop_counts(rows), field.tile_size, crop_frame(&u), |mesh| {
        let (mut surface, mut place) = farm::Surface::crops(&field, rows, g.size, h.farm_terrain(), Some(mesh));
        if let Some(heights) = a.pending_heights.as_ref().and_then(|h| h.crops.as_ref()) {
            surface.restore_heights(heights, &mut place, mesh);
        }
        built = Some(surface);
        place
    });
    // A failed media setup can leave no ground to attach the crops to.
    let Some(mesh) = &mut a.mesh else { return };
    mesh.crops = Some(crops);
    a.drawn_sway = None;
    h.with_farm(|farm, _| {
        if let (Some(farm), Some(surface)) = (farm, built) {
            farm.replace_crops(surface);
        }
    });
}

/// `SetUp` (0x4f0c04): the graphic, the ground, the sway reset; crops once the farm is built.
fn set_up<H: FarmHost>(r: &mut EffectOf<'_, EeGfxEffectFarm>, h: &mut H) -> OpResult {
    let made = h.load_media().map_err(Stop::from).and_then(|()| build_ground(r, h, None));
    let built = h.farm_unit().built;
    let a = f(r);
    a.has_crops = built;
    a.sway = Default::default();
    made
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
    let [tile_x, tile_y] = u.tile_or_far();
    let tile = (tile_x, tile_y, a.has_crops);
    if a.preview == Some(tile) {
        return;
    }
    let mut moved = EeGfxEffectFarm::default();
    place_area(&mut moved, u);
    let field = field(&moved, u);
    let ground = Layer::new(field.ground_counts(), field.tile_size, 0, |mesh| farm::ground(&field, terrain, mesh));
    x.store_mesh(a.ground, &ground.vertices, &ground.triangles);
    x.model_bounds(a.ground);
    if !a.crops.is_null() {
        let rows = g.int_param1 as u32;
        let crops = Layer::new(field.crop_counts(rows), field.tile_size, 0, |mesh| {
            farm::crops(&field, rows, g.size, terrain, mesh)
        });
        x.store_mesh(a.crops, &crops.vertices, &crops.triangles);
        x.model_bounds(a.crops);
    }
    for model in [a.ground, a.crops] {
        x.model_transform(model, &ground.place);
        x.model_scale(model, field.tile_size);
        x.keep_look(model);
    }
    a.preview = Some(tile);
}

/// Take the crops' pose from the simulation. Steps move only the simulation's
/// geometry, so a field that is never drawn costs no model updates.
fn show_sway<H: FarmHost>(a: &mut EeGfxEffectFarm, h: &mut H, x: &mut DrawList) {
    if a.drawn_sway == a.sway.frame {
        return;
    }
    let Some(crops) = a.mesh.as_mut().and_then(|mesh| mesh.crops.as_mut()) else { return };
    // The model of a previewed move is not the field's.
    crops.stored &= a.preview.is_none();
    h.with_farm(|geometry, _| {
        let Some(geometry) = geometry else { return };
        for (i, (vertex, point)) in crops.vertices.iter_mut().zip(geometry.crop_points()).enumerate() {
            vertex.point = Some(point);
            if crops.stored {
                x.set_vertex_point(a.crops, i as u32, &point);
            }
        }
        if crops.stored {
            x.model_bounds(a.crops);
        }
        a.drawn_sway = a.sway.frame;
    });
}

/// `ElevationChanged` rebuilds the field and reloads its media.
fn rebuild<H: FarmHost>(r: &mut EffectOf<'_, EeGfxEffectFarm>, g: &EeGfxGraphicFacts, h: &mut H) {
    let u = h.farm_unit();
    place_area(f(r), &u);
    let _ = set_up(r, h);
    if h.farm_unit().built {
        build_crops(r, g, h);
    }
}

/// The farm's virtuals.
pub fn farm_effect<H: FarmHost>(
    op: EffectOp,
    r: &mut EffectOf<'_, EeGfxEffectFarm>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
    x: &mut DrawList,
) -> OpResult {
    match op {
        // 0x4ee64c: the area, the flags
        EffectOp::Start(EffectStart::OnUnit(_)) => {
            let u = h.farm_unit();
            let a = f(r);
            place_area(a, &u);
            a.ground = EeGfxModel::NULL;
            a.crops = EeGfxModel::NULL;
            a.mesh = None;
            a.bb4 = false;
            a.rebuild = true;
            a.has_crops = false;
            a.draw_crops = false;
            a.doppelganger = false;
            a.draw_opacity = 1.0;
            a.draw_shown = false;
            a.preview = None;
            a.pending_heights = None;
            Ok(())
        }
        EffectOp::SetUp => set_up(r, h),
        EffectOp::Rebuild => {
            rebuild(r, g, h);
            Ok(())
        }
        // 0x4f0f26: after the base's pointers, the area clamped to the farm's size, the field rebuilt
        EffectOp::Repair => {
            let u = h.farm_unit();
            let a = f(r);
            let size = u.tile_size as f32;
            a.row_length = u.tile_size.wrapping_add(1);
            if a.area.right - a.area.left > size - 1.0 && a.area.bottom - a.area.top > size - 1.0 {
                a.area.right = a.area.left + size - 1.0;
                a.area.top = a.area.bottom - size + 1.0;
            }
            // `row_length` vertices a side
            if a.area.right - a.area.left > size - 0.5 || a.area.bottom - a.area.top > size - 0.5 {
                return Err(ee_base::fs::Error::Failed.into());
            }
            if let Some(heights) = &a.pending_heights {
                let layout = field(a, &u);
                if heights.ground.vertices.len() != layout.ground_counts().1 as usize
                    || heights
                        .crops
                        .as_ref()
                        .is_some_and(|c| c.vertices.len() != layout.crop_counts(g.int_param1 as u32).1 as usize)
                {
                    return Err(ee_base::fs::Error::Failed.into());
                }
            }
            // The first drop site can change after construction. Its current
            // tile can select a different crop animation and freeze a moving
            // collision mesh on reload. The unit already saved its variant.
            let result = build_ground(r, h, Some(u.cloaked));
            let built = h.farm_unit().built;
            f(r).has_crops = built;
            if built {
                build_crops(r, g, h);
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
        // 0x4f02e7: the drawn models refreshed, the ground's queue, the draw's reads of the unit
        EffectOp::Queue => {
            let seen = h.base_queue(r.base).is_ok();
            if !seen || f(r).mesh.is_none() || !h.media_loaded() {
                return Err(Stop::Unseen);
            }
            let remembered = h.farm_doppelganger();
            let a = f(r);
            a.doppelganger = remembered.is_some();
            a.draw_crops = remembered.unwrap_or(a.has_crops);
            let u = h.farm_unit();
            let placed = u.tile.is_some();
            let a = f(r);
            let moving = g.free_camera && placed && has_moved(a, &u);
            show_sway(a, h, x);
            if let Some(mesh) = &mut a.mesh {
                if !moving && a.preview.is_some() {
                    mesh.ground.stored = false;
                    mesh.crops.iter_mut().for_each(|crops| crops.stored = false);
                }
                if !mesh.ground.stored || mesh.crops.as_ref().is_some_and(|crops| !crops.stored) {
                    a.preview = None;
                }
                mesh.ground.store(&mut a.ground, "graphics farm ground model", h, x);
                if let Some(crops) = &mut mesh.crops {
                    if !crops.stored {
                        let texture = h.texture_at(crops.texture);
                        x.texture_wrap(texture);
                    }
                    crops.store(&mut a.crops, "graphics farm stalk model", h, x);
                }
            }
            if moving {
                preview_move(a, &u, g, h.farm_terrain(), x);
            }
            h.queue(EffectQueue::of(r.base.kind));
            let opacity = h.farm_opacity(f(r).draw_opacity);
            f(r).draw_opacity = opacity;
            f(r).draw_shown = (g.unit_hit_points > 0 || !g.free_camera) && placed;
            Ok(())
        }
        // 0x4f1043: a dead farm without a doppelganger ends. Otherwise build and sway
        // the crops before installing the current collision model on the unit.
        EffectOp::Step => {
            let u = h.farm_unit();
            h.with_farm(|_, session| {
                session.farm_sway.get_or_init(|| farm::SwayCircle::new(u.tile_size as f32, g.param3));
            });
            if g.unit_hit_points <= 0 && !h.farm_doppelganger_any() {
                return Err(Stop::Ended);
            }
            // A moved farm keeps its existing media. Commit the new area, variant
            // and collision at the same tick even if the field was never visible.
            let u = if u.tile.is_some() && has_moved(r.own, &u) && h.with_farm(|geometry, _| geometry.is_some()) {
                place_area(f(r), &u);
                let _ = build_ground(r, h, None);
                f(r).sway = Default::default();
                f(r).rebuild = true;
                h.farm_unit()
            } else {
                u
            };
            let a = f(r);
            if a.rebuild && u.built {
                build_crops(r, g, h);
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
            Ok(())
        }
        EffectOp::Start(_) => Ok(()),
    }
}

// A zero count denotes an absent mesh. Each present surface has a
// world-space origin followed by one local height per vertex.
fn read_surface(f: &mut impl FileIo) -> Result<Option<farm::SurfaceHeights>> {
    let count = f.read_u32()?;
    if count == 0 {
        return Ok(None);
    }
    if count > farm::MAX_SURFACE_VERTICES {
        return Err(Error::Failed);
    }
    let mut read = || Some(f.read_f32()?).filter(|value| value.is_finite()).ok_or(Error::Failed);
    let base_z = read()?;
    let vertices = (0..count).map(|_| read()).collect::<Result<_>>()?;
    Ok(Some(farm::SurfaceHeights { base_z, vertices }))
}

fn write_surface(f: &mut impl FileIo, surface: Option<&farm::SurfaceHeights>) -> Result<()> {
    let Some(surface) = surface else { return f.write_u32(0) };
    if surface.vertices.is_empty() || surface.vertices.len() > farm::MAX_SURFACE_VERTICES as usize {
        return Err(Error::Failed);
    }
    f.write_u32(surface.vertices.len() as u32)?;
    for z in std::iter::once(&surface.base_z).chain(&surface.vertices) {
        if !z.is_finite() {
            return Err(Error::Failed);
        }
        f.write_f32(*z)?;
    }
    Ok(())
}

/// The most tiles a side of a field whose vertices are numbered.
const MAX_SIDE: u32 = farm::MAX_SURFACE_VERTICES.isqrt() - 1;

/// `Load` (0x4f0c71; the graphic reloaded, the area, centre and flags; one flag cleared) or `Save` (0x4f0fe9) after
/// the base's, whose result both ignore.
pub fn farm_file<H: FarmHost, F: FileIo>(
    load: bool,
    r: &mut EffectOf<'_, EeGfxEffectFarm>,
    f: &mut F,
    version: SaveVersion,
    h: &mut H,
) -> Result<()> {
    let a = &mut *r.own;
    let has_sway = ee_sim::save_versions::EESaveHasFarmSway(version.major, version.minor);
    let has_heights = ee_sim::save_versions::EESaveHasFarmHeights(version.major, version.minor);
    if load {
        let _ = h.load_media();
        a.sway = farm::Sway::default();
        a.pending_heights = None;
        // one tile less than the farm's size
        load_area(f, &mut a.area, -1.0..=(MAX_SIDE - 1) as f32)?;
        a.area.center = load_point(f)?;
        a.rebuild = f.read_bool()?;
        a.bb4 = false;
        f.read_bool()?;
        if has_sway {
            a.sway = farm::Sway::from_saved(f.read_f32()?, f.read_i32()?).ok_or(Error::Failed)?;
        }
        if has_heights {
            if let Some(ground) = read_surface(f)? {
                let crops = read_surface(f)?;
                a.pending_heights = Some(Box::new(farm::FarmHeights { ground, crops }));
            }
        }
    } else {
        save_area(f, &a.area)?;
        save_point(f, &a.area.center)?;
        f.write_bool(a.rebuild)?;
        f.write_bool(a.bb4)?;
        if has_sway {
            f.write_f32(a.sway.phase)?;
            f.write_i32(a.sway.saved_frame())?;
        }
        if has_heights {
            let heights = h.with_farm(|geometry, _| geometry.as_ref().map(|g| g.heights()));
            let heights = a.pending_heights.as_deref().or(heights.as_ref());
            write_surface(f, heights.map(|h| &h.ground))?;
            if let Some(h) = heights {
                write_surface(f, h.crops.as_ref())?;
            }
        }
    }
    Ok(())
}

/// The ground and the crops at the unit's opacity (0x4f0ce2).
pub(crate) fn draw(r: Shown<'_, EeGfxEffectFarm>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let a = r.own;
    if !a.draw_shown {
        return;
    }
    let lighting = if a.doppelganger { EeGfxLighting::DimUnit } else { EeGfxLighting::Terrain };
    x.look(Look { lighting, ..Look::SOLID }, g);
    x.model_opacity(a.ground, a.draw_opacity);
    // A field that was never finished has no crops, though a player can remember it with them.
    let crops = !a.crops.is_null();
    if crops {
        x.model_opacity(a.crops, a.draw_opacity);
    }
    x.model_draw(a.ground, 1.0);
    if a.draw_crops && crops {
        x.model_draw(a.crops, 1.0);
    }
}

#[cfg(test)]
#[path = "effect_farm_tests.rs"]
mod tests;

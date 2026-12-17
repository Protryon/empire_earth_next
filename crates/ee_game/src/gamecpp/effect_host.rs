//! The effects' world host's C++ answers in Rust (game core lane, round 9; was EEEffectHost.cpp's `Ask`,
//! `EEGoalOps`, `EEStormHostOps`, `EEDamagedTick`, the world tables' multi-statement entries, the capture's records,
//! the volcano's build, the quad batches' arrays). Each C++ call or member is
//! a case of EEEffectHost.cpp's `EECore9OpB` ([`super::EeGameCpp`]'s lane B section); the C++ tables name these
//! functions (`ee_gamecpp_fx_*`).
//!
//! The effects run in EE-SIM (the oracle, the `effects` and `calamity` captures); the volcano's image and model, the
//! quad batches and the goal markers' drawing only in a game with a window.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_sim::world::game_hooks::GameWorld;
use std::ffi::c_void;

use ee_audio::sound::managerobj::Node;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um;
use ee_render::dx7::api::SurfaceDescription;
use ee_render::gfx::effect_confirm::EeGfxConfirmGoal;
use ee_render::gfx::effect_glow::EeGfxGlowArea;
use ee_render::gfx::effect_obj::{
    ee_gfx_effect_part_object, ee_gfx_effect_set_transformation, EeGfxEffectAsk, EeGfxEffectHead, EffectPtr,
};
use ee_render::gfx::effect_sprite::EeGfx2DPoint;
use ee_render::gfx::effect_state::EeGfxDamagedTick;
use ee_render::gfx::effect_weather::{EE_GFX_RAIN_FADE_SHARE, EE_GFX_RAIN_FADE_TIME};
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::ffi_mesh::EeGfxFarmTerrain;
use ee_render::gfx::goal_markers::{EeGfxGoalPlayer, EeGfxGoalStep, EeGfxGoalUnit};
use ee_render::gfx::mesh::Mesh;
use ee_render::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use ee_render::gfx::raster::{EeGfxModel, EeGfxTexture};
use ee_render::gfx::volcano::VolcanoTerrain;
use ee_sim::units::uu_ffi::{can_stand_on_in, tile_direction, tile_in_direction};
use ee_sim::world::unit_class_fields::EeUnitsUnitClassFields;

use super::{position, ptr, set_position, P};

// ---- the constants the C++ cases name (static_assert'd in EEEffectHost.cpp)

/// `kTerrainDeepWater`, `kTerrainShallowWater`.
const FX_TERRAIN_DEEP_WATER: i64 = 1;
const FX_TERRAIN_SHALLOW_WATER: i64 = 10;
/// `kUnitCategoryGate`.
const FX_CATEGORY_GATE: u32 = 0x19;
/// `kUnitTypeWallSpace`, `kUnitTypeGateSpace`, `kUnitTypeTownCenter`, `kUnitTypeCapitol`, `kUnitTypeResGiraffe`,
/// `kUnitTypeResHorse`.
const FX_TYPE_WALL_SPACE: u32 = 0x2fe;
const FX_TYPE_GATE_SPACE: u32 = 0x2ff;
const FX_TYPE_TOWN_CENTER: u32 = 0x23;
const FX_TYPE_CAPITOL: u32 = 0x29;
/// `kGoalLocation`, `kGoalAttackUnit`, `kGoalUnloadTransport`, `kGoalLoadGarrison`.
const FX_GOAL_LOCATION: i64 = 1;
const FX_GOAL_ATTACK_UNIT: i64 = 2;
const FX_GOAL_UNLOAD_TRANSPORT: i64 = 8;
const FX_GOAL_LOAD_GARRISON: i64 = 12;
/// `kTechEpochAtomicWW2`.
const FX_EPOCH_ATOMIC_WW2: i64 = 10;
/// `kPixelFormatA8R8G8B8`, `kSurfaceSystemMemory`.
const FX_PIXEL_FORMAT_A8R8G8B8: u32 = ee_render::gestate::PixelFormatId::A8R8G8B8 as u32;
const FX_SURFACE_SYSTEM_MEMORY: u32 = ee_render::gestate::SurfaceType::SystemMemory as u32;

// ---- reads

/// The effect's head, read or written in place (no C++ call while it is held).
fn head<'a>(e: EffectPtr) -> &'a mut EeGfxEffectHead {
    super::records::at_head_mut(e as P, 0)
}

/// The effect's record (`(*head(e).record)`).
fn rec<'a>(e: EffectPtr) -> &'a mut ee_render::gfx::effect_state::EeGfxEffectRecord {
    super::records::at_head_mut(head(e).record as P, 0)
}

use crate::gamecpp::records::{outer_part_with_id_in, read_unit_in, unit_id_in, with_unit_in, with_unit_mut_in};

use super::records::{complex_of_in, unit_class_in, unit_player_in};

fn class_fields<'a>(uc: P) -> &'a EeUnitsUnitClassFields {
    crate::gamecpp::records::uc(uc)
}

/// `GetPosition` of a unit.
fn unit_position(u: P) -> Ge3DPoint {
    let mut at = Ge3DPoint::default();
    crate::gamecpp::gameops_direct::un_position(u, &[ptr(&mut at)], &[]);
    at
}

/// A complex unit's physical model's location.
fn cx_location(cx: P) -> GeTransformation {
    crate::gamecpp::gameops_direct::cx_location(cx)
}

/// `gWorld.mMap->GetTile(UMFloor(x), UMFloor(y))`.
fn tile_under(x: f32, y: f32) -> P {
    crate::gamecpp::gameops_direct::map_tile(0, &[um::floor(x) as i64, um::floor(y) as i64], &[]) as usize
}

/// `gWorld.mMap->GetGroundPoint(at, out)`.
fn ground_point(at: &Ge3DPoint) -> Ge3DPoint {
    super::map::world_ground_point(at)
}

/// `PlayAnimationSound(at, object, 0, sound, frame, start)`: a referenced node.
fn play_animation_sound(at: &Ge3DPoint, object: P, sound: u64, frame: u32, start: bool) -> u64 {
    super::utilities::ee_gamecpp_play_animation_sound(
        (at as *const Ge3DPoint).cast(),
        core::ptr::with_exposed_provenance_mut(object),
        0,
        core::ptr::with_exposed_provenance_mut(sound as usize),
        frame as u32,
        start,
    ) as u64
}

/// The effect's sound slot replaced by a node (referenced), then the slot's reference dropped (`EESetEffectSound`,
/// `Ask::KeepSound`: the original's order).
fn set_sound(slot: &mut u64, sound: u64) {
    if sound != *slot {
        if *slot != 0 {
            crate::gamecpp::gameops_direct::node_dereference(*slot as P, &[], &[]);
        }
        *slot = sound;
        if sound != 0 {
            crate::gamecpp::gameops_direct::node_reference(sound as P, &[], &[]);
        }
    }
    if *slot != 0 {
        crate::gamecpp::gameops_direct::node_dereference(*slot as P, &[], &[]);
    }
}

/// The effect's own sound slot (`mSound`) replaced.
fn keep_sound(e: EffectPtr, sound: u64) {
    let mut slot = head(e).sound;
    set_sound(&mut slot, sound);
    head(e).sound = slot;
}

/// A rain sound's volume, pan and pitch from the camera's distance to the storm (range 5 times its radius), scaled by
/// `volume` and by 0.4 in the first 6.5 s (`EESetRainSoundLevel`, EEE3DRain::SetSoundLevel 0xf80e8).
fn rain_sound_level(e: EffectPtr, sound: u64, volume: f32) {
    if sound == 0 {
        return;
    }
    let r = rec(e);
    let at = position(&r.transformation);
    let out = super::compute_sound(1.0, [at.x, at.y, at.z]);
    let (mut v, pan, pitch) = (out[0], out[1], out[2]);
    v *= volume;
    if rec(e).storm.elapsed < EE_GFX_RAIN_FADE_TIME {
        v = EE_GFX_RAIN_FADE_SHARE * v;
    }
    if let (Some(sm), Some(n)) = (super::globals::sound_manager(), Node::from_raw(sound as usize)) {
        let _ = sm.node_set_parameters(n, v, pan, pitch);
    }
}

// ---- the weather storms' map (EeGfxStormHost)

/// The tile is deep or shallow water (false off the map).
pub fn ee_gamecpp_fx_storm_is_water(_: *mut c_void, x: i32, y: i32) -> bool {
    let t = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
    if t == 0 {
        return false;
    }
    let kind = super::map::tile_terrain_type(t) as i64;
    kind == FX_TERRAIN_DEEP_WATER || kind == FX_TERRAIN_SHALLOW_WATER
}

/// `EEGetNextTile(from, EEGetTileDirection(from, to), 1)` into `out`.
pub fn ee_gamecpp_fx_storm_step_toward(owner: &dyn GameWorld, from: [i32; 2], to: [i32; 2]) -> [i32; 2] {
    let recording = owner.inspect(|world| world.shared.recording.clone());
    let direction = tile_direction(&recording, (from[0], from[1]), (to[0], to[1]));
    tile_in_direction(&recording, from[0], from[1], direction, 1)
}

/// The world's terrain under a volcano (`gWorld.mMap`).
struct MapVolcanoTerrain;

impl VolcanoTerrain for MapVolcanoTerrain {
    fn z(&mut self, x: u32, y: u32) -> f32 {
        crate::gamecpp::gameops_direct::mesh_get_z_f(0, &[x as i64, y as i64], &[]) as f32
    }

    fn color(&mut self, x: u32, y: u32) -> EeGfxColor {
        let tc = super::db_media::terrain_color(crate::gamecpp::map::world_terrain().tile(x, y).texture_set_id as i32);
        EeGfxColor { red: tc.red, green: tc.green, blue: tc.blue }
    }

    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        crate::gamecpp::gameops_direct::mesh_valid_tile(0, &[x as i64, y as i64], &[]) != 0
    }

    /// `gWorld.mMap->GetVertexColor(x, y, corner)`: the terrain palette colour at the tile's corner (0 bottom-left,
    /// 1 bottom-right, 2 top-left, 3 top-right: its vertex one step right for 1 and 3, one step down for 0 and 1).
    fn light(&mut self, x: i32, y: i32, corner: i32) -> EeGfxColor {
        let vx = (x + i32::from(corner == 1 || corner == 3)) as u32;
        let vy = (y + i32::from(corner == 0 || corner == 1)) as u32;
        let idx = u32::from(crate::gamecpp::map::world_terrain().point(vx, vy).color_table_index);
        let [red, green, blue] =
            if super::db_media::terrain_color_exists(idx) { super::db_media::terrain_color_at(idx) } else { [1.0; 3] };
        EeGfxColor { red, green, blue }
    }
}

fn farm_z(_: *mut c_void, x: u32, y: u32) -> f32 {
    crate::gamecpp::gameops_direct::mesh_get_z_f(0, &[x as i64, y as i64], &[]) as f32
}

fn farm_normal(_: *mut c_void, x: u32, y: u32) -> GeVector {
    let n = *crate::gamecpp::map::world_terrain().point(x as u32, y as u32).normal.expect("a quantized normal");
    n
}

fn farm_mesh_z(_: *mut c_void, x: f32, y: f32) -> f32 {
    crate::gamecpp::gameops_direct::mesh_z_f(0, &[], &[x, y]) as f32
}

// ---- the 3D kinds' answers (EeGfxEffectAnswers3D)

/// The frame's sound at the unit, kept as the effect's (EEE3DDisease::Step and SetSound, 0xec6bd).
pub fn ee_gamecpp_fx_animation_sound(ask: &EeGfxEffectAsk, frame: u32, changed: bool) {
    let e = ask.effect;
    let cx = complex_of_in(ask.owner, head(e).unit as P);
    let at = position(&cx_location(cx));
    let (object, sound) = (head(e).graphic_object as P, head(e).sound);
    let node = play_animation_sound(&at, object, sound, frame, changed);
    keep_sound(e, node);
}

/// The energy wall's posts on a gate: its two end parts (EEE3DEnergyWall::Place, 0xed784).
pub fn ee_gamecpp_fx_wall_gate_posts(ask: &EeGfxEffectAsk, first: *mut Ge3DPoint, second: *mut Ge3DPoint) -> bool {
    let cx = complex_of_in(ask.owner, head(ask.effect).unit as P);
    let class = unit_class_in(ask.owner, cx);
    if class_fields(class).mCategory != FX_CATEGORY_GATE {
        return false;
    }
    let [a, b] = ask.owner.inspect(|world| {
        [0, 4].map(|index| ee_sim::units::ucn_noted::ee_units_ucn_gate_part(world, class as u64, cx as u64, index) as P)
    });
    let from = unit_position(a);
    let to = unit_position(b);
    *super::records::at_head_mut(first as P, 0) = from;
    *super::records::at_head_mut(second as P, 0) = to;
    true
}

/// The height of the last living, finished wall piece or gate side part of the wall's owner on a tile (0xee00c).
pub fn ee_gamecpp_fx_wall_piece(ask: &EeGfxEffectAsk, x: i32, y: i32, z: *mut f32) -> bool {
    let source = head(ask.effect).unit as P;
    let height = ask.owner.inspect(|world| {
        let units = world.units();
        let wall = units.get_by_handle(source as u64).and_then(|u| u.unit.mComplexUnit).and_then(|id| units.get(id));
        let owner = wall.and_then(|u| u.rts.mPlayer).and_then(|id| world.player(id)).map(|p| p.raw_id());
        let mut height = None;
        for handle in ee_sim::units::uu_ffi::units_on_tile_in(world, [x, y]) {
            let Some(other) = units.get_by_handle(handle) else { continue };
            if other.rts.mObjectKind.mValue != ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT
                || other.rts.mPlayer.and_then(|id| world.player(id)).map(|p| p.raw_id()) != owner
                || other.unit.mHitPoints <= 0
                || other.complex.mIsFoundation
            {
                continue;
            }
            let Some(class) = other.unit.mUnitClass.and_then(|id| world.class(id)) else { continue };
            let kind = class.fields.mUnitType;
            if kind == FX_TYPE_WALL_SPACE
                || (kind == FX_TYPE_GATE_SPACE && super::records::gate_is_side_part_in(world, other))
            {
                height = Some(other.physical_model.location.z());
            }
        }
        height
    });
    let Some(height) = height else { return false };
    *super::records::at_head_mut(z as P, 0) = height;
    true
}

/// The volcano's model over the record's mesh lists (EEE3DVolcano::BuildModel, 0xfe79d): each tile of its area split
/// 3x3, following the terrain, coloured by terrain and lighting and blended into textures\Volcano.png near the centre,
/// and the cone heights from the image's alpha (ee_gfx volcano.rs); the model made and referenced, placed at its
/// centre, the bounding radius to the cone's top, the texture. The model is built in Rust (the renderer's table).
pub fn ee_gamecpp_fx_volcano_build(
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    points_slice: &mut [Ge3DPoint],
    heights_slice: &mut [f32],
) -> i32 {
    let e = ask.effect;
    let record = head(e).record;
    let height_scale = token.graphic(head(e).graphic_effect as P).fields().mSize;
    // SAFETY: the effect's record
    let area =
        super::records::at_head_mut::<ee_render::gfx::effect_state::EeGfxEffectRecord>(record as P, 0).volcano.area;
    let sizes = ee_render::gfx::volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let mut description = SurfaceDescription {
        mWidth: 19,
        mHeight: 19,
        mIs3DRenderable: false,
        mIsTransparencyEnabled: false,
        mPixelFormat: FX_PIXEL_FORMAT_A8R8G8B8,
        mSurfaceVolatility: 0,
        m14: 0,
        mMipLevelCount: 0,
        mType: FX_SURFACE_SYSTEM_MEMORY,
        mPixelDepth: 32,
        mNoAlpha: false,
    };
    let mut surface_ptr: *mut c_void = std::ptr::null_mut();
    let created = super::gfxops_direct::create_surface(None, &mut description, &mut surface_ptr);
    let surface = surface_ptr as P;
    crate::gamecpp::gameops_direct::verify(0, &[(created == 0) as i64, 233], &[]);
    let loaded = super::gfxops_direct::load_texture(surface, c"textures\\Volcano.png");
    crate::gamecpp::gameops_direct::verify(0, &[loaded.is_ok() as i64, 238], &[]);
    crate::gamecpp::gameops_direct::verify(0, &[loaded.is_ok() as i64, 239], &[]);
    // BuildModel historically returns the lookup status even when decoding fails.
    let result = loaded.err().unwrap_or(0);
    crate::gamecpp::gameops_direct::verify(0, &[(result == 0) as i64, 241], &[]);
    super::gfxops_direct::surface_lock(surface, true);
    let pixels = super::surface_pixels(surface).unwrap_or_default();
    super::gfxops_direct::surface_lock(surface, false);
    let row = ee_render::gfx::volcano::EE_GFX_VOLCANO_IMAGE_SIDE;
    ee_render::gfx::volcano::image(height_scale, sizes.side, &pixels, row, &mut colors, heights_slice);
    super::release_counted(surface);
    let table = super::ro_raster::raster_table();
    let mut x = table.list(false);
    let (polygons, vertices) = (sizes.polygons as u32, sizes.vertices as u32);
    let model = x.create_model(
        ee_render::renderer::built_models::ModelCounts { polygons, vertices, sub_models: 0 },
        "volcano model",
        1,
    );
    // (the model of an earlier build, `Repair`'s: the original's leaked)
    if let old @ EeGfxModel::Built(_) = std::mem::replace(&mut head(e).volcano_model, model) {
        x.model_dereference(old);
    }
    x.model_reference(model);
    x.material_ranges(model, polygons, vertices);
    let mut vertices = vec![EeGfxMeshVertex::default(); sizes.vertices as u32 as usize];
    let mut triangles = vec![EeGfxMeshTriangle::default(); sizes.polygons as u32 as usize];
    let built = ee_render::gfx::volcano::build(
        &area,
        &colors,
        &mut MapVolcanoTerrain,
        points_slice,
        heights_slice,
        &mut Mesh::new(&mut vertices, &mut triangles),
    );
    x.store_mesh(model, &vertices, &triangles);
    // SAFETY: the effect's record (no C++ call between)
    super::records::at_head_mut::<ee_render::gfx::effect_state::EeGfxEffectRecord>(record as P, 0)
        .volcano
        .area
        .center
        .z = built.center_z;
    let maximum = built.maximum;
    let mut transformation = GeTransformation::IDENTITY;
    x.model_normals(model);
    x.model_bounds(model);
    x.model_transform(model, &transformation);
    let center = x.bounding_volumes(model).map(|v| v.center).unwrap_or_default();
    set_position(&mut transformation, center.x, center.y, center.z);
    ee_gfx_effect_set_transformation(e, transformation);
    let top = Ge3DPoint::new(center.x, center.y, height_scale + maximum);
    let mut radius = center.distance_to(top);
    let bound = x.bounding_radius(model);
    if radius <= bound {
        radius = bound;
    }
    // SAFETY: the effect's record
    super::records::at_head_mut::<ee_render::gfx::effect_state::EeGfxEffectRecord>(record as P, 0).bounding_radius =
        radius;
    if result == 0 {
        // `GetMaterial(0)->SetTexture(mGraphicObject's texture 0)`
        let texture = ee_render::gfx::effect_reads::Gobj(head(e).graphic_object as usize).texture(0);
        x.model_texture(model, EeGfxTexture::loaded(texture));
    }
    x.replay(table);
    result
}

/// The terrain under a farm field (the world's mesh).
pub fn ee_gamecpp_fx_farm_terrain(_: *mut c_void) -> EeGfxFarmTerrain {
    EeGfxFarmTerrain { context: std::ptr::null_mut(), z: farm_z, normal: farm_normal, mesh_z: farm_mesh_z }
}

/// The farm's drop site: the first drop site's tile.
pub fn ee_gamecpp_fx_farm_drop_site(ask: &EeGfxEffectAsk, x: *mut i32, y: *mut i32) -> bool {
    let source = head(ask.effect).unit as P;
    let tile = ask.owner.inspect(|world| {
        let units = world.units();
        let farm = units.handle_of_opt(units.get_by_handle(source as u64).and_then(|u| u.unit.mComplexUnit));
        let sites = ee_sim::units::uu_ffi::farm_drop_sites_in(world, farm);
        let first = units.get_by_handle(*sites.first()?)?;
        let site = units.get(first.unit.mComplexUnit?)?;
        Some((site.rts.mTileX, site.rts.mTileY))
    });
    let Some((tx, ty)) = tile else { return false };
    *super::records::at_head_mut::<i32>(x as P, 0) = tx;
    *super::records::at_head_mut::<i32>(y as P, 0) = ty;
    true
}

/// The current player's doppelganger of the farm: 1 built, 0 not, -1 none (or the free camera, or a player who sees
/// everything).
pub fn ee_gamecpp_fx_farm_doppelganger(ask: &EeGfxEffectAsk) -> i32 {
    let unit = head(ask.effect).unit as P;
    read_unit_in(ask.owner, super::records::UnitKey::Handle(unit), ee_sim::units::dm_body::remembered_built)
        .map_or(-1, i32::from)
}

/// The farm's draw opacity (Fn23CEE2).
pub fn ee_gamecpp_fx_farm_opacity(
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    opacity: f32,
) -> f32 {
    let mut o = opacity;
    let key = super::records::UnitKey::Handle(head(ask.effect).unit as P);
    let appearance = read_unit_in(ask.owner, key, |world, unit| {
        let cx = ee_sim::world::UnitView::from_world_id(world, unit.unit.mComplexUnit?)?;
        Some(ee_sim::units::uu_cloak::Appearance::read(world, cx, false))
    })
    .unwrap_or_default();
    appearance.apply(false, &mut o, || token.session.camera.free());
    o
}

/// The earthquake's ground under a point (EEE3DEarthquake, 0xec6e4..0xed606).
pub fn ee_gamecpp_fx_ground_point(_: *mut c_void, point: *const Ge3DPoint) -> Ge3DPoint {
    let g = *super::records::at_head_mut::<Ge3DPoint>(point as P, 0);
    super::map::world_ground_point(&g)
}

/// The rain's sounds (EEE3DRain::StartSounds, 0xf8195): the loop at the start or after a load, the thunder `rumble`
/// (1 or 2), both levels.
pub fn ee_gamecpp_fx_rain_sounds(ask: &EeGfxEffectAsk, start: bool, rumble: i32) {
    let e = ask.effect;
    // SAFETY: the effect's record
    let ids = rec(e).storm.sounds;
    if start {
        let sound = crate::gamecpp::gameops_direct::sound_object_get(0, &[ids[0] as i64], &[]) as usize;
        if let Some(row) = crate::preload_media::sound_obj(sound) {
            let node = {
                let sample = row.sample();
                let s = row.fields();
                super::globals::sound_manager()
                    .and_then(|sm| sm.play_node(sample, s.mVolume, 0.0, 1.0, s.mLooping))
                    .map_or(0, |n| n.0 as u64)
            };
            let mut slot = head(e).sound;
            set_sound(&mut slot, node);
            head(e).sound = slot;
        }
    }
    if rumble != 0 {
        let sound = crate::gamecpp::gameops_direct::sound_object_get(0, &[ids[rumble as usize] as i64], &[]) as usize;
        if let Some(row) = crate::preload_media::sound_obj(sound) {
            let node = {
                let sample = row.sample();
                let s = row.fields();
                super::globals::sound_manager()
                    .and_then(|sm| sm.play_node(sample, s.mVolume, 0.0, 1.0, s.mLooping))
                    .map_or(0, |n| n.0 as u64)
            };
            let mut slot = head(e).rumble;
            set_sound(&mut slot, node);
            head(e).rumble = slot;
        }
    }
    rain_sound_level(e, head(e).sound, 0.5);
    rain_sound_level(e, head(e).rumble, 1.0);
}

/// The emitter's animation sound at its place (its graphic effect's object, if any).
pub fn ee_gamecpp_fx_emitter_sound(
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    location: *const Ge3DPoint,
    first: bool,
) {
    let e = ask.effect;
    let object = token.graphic(head(e).graphic_effect as P).object().map_or(0, |g| g.0);
    if object != 0 {
        let at = *super::records::at_head_mut::<Ge3DPoint>(location as P, 0);
        let node = play_animation_sound(&at, object, head(e).sound, 0, first);
        keep_sound(e, node);
    }
}

// ---- the 2D kinds' answers (EeGfxEffectAnswers2D)

/// The goal a state-0 confirmation shows: the last goal of the unit's goal queue as a location goal (on the tile at
/// the effect: blocked when the unit cannot stand there and its player sees it; forced; a move), else whether its
/// active goal unloads a transport (EEE3DCommandConfirmation::SetUp).
pub fn ee_gamecpp_fx_confirm_goal(ask: &EeGfxEffectAsk, queue: u32, tx: i32, ty: i32) -> EeGfxConfirmGoal {
    let unit = head(ask.effect).unit as P;
    if unit == 0 {
        return EeGfxConfirmGoal::NoUnit;
    }
    let selection = read_unit_in(ask.owner, super::records::UnitKey::Handle(unit), |world, source| {
        let cx = world.units().get(source.unit.mComplexUnit?)?;
        let queue = cx.owned_goal_queue(queue as usize).expect("live unit goal queue");
        let goal = queue.goals.last().copied().unwrap_or(0);
        let location = world.goals().get_raw(goal).is_some_and(|g| i64::from(g.kind) == FX_GOAL_LOCATION);
        let unloading = cx
            .complex
            .mActiveGoal
            .and_then(|id| world.goals().get(id))
            .is_some_and(|g| i64::from(g.kind) == FX_GOAL_UNLOAD_TRANSPORT);
        Some((cx.as_handle(), location.then_some(goal), unloading))
    });
    let Some((cx, goal, unloading)) = selection else {
        return EeGfxConfirmGoal::NoUnit;
    };
    if let Some(goal) = goal {
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[tx as i64, ty as i64], &[]) as usize;
        if !can_stand_on_in(ask.owner, [tx, ty], cx)
            && tile != 0
            && super::map::tile_visible_to(tile, unit_player_in(ask.owner, unit))
        {
            return EeGfxConfirmGoal::Blocked;
        }
        // The placement query can reenter. Recheck the original goal generation.
        return if ask.owner.inspect(|world| ee_sim::units::goal_calls::location_goal_of_in(world, goal).forced_move) {
            EeGfxConfirmGoal::Forced
        } else {
            EeGfxConfirmGoal::Move
        };
    }
    if unloading {
        EeGfxConfirmGoal::Unloading
    } else {
        EeGfxConfirmGoal::Other
    }
}

/// The kept object's (`part0`: the first part's) animation sound for the frame at the location, kept as the effect's
/// (EEE2DImpact::Step and SetSound, 0xe166b / 0xe17ed).
pub fn ee_gamecpp_fx_part_sound(ask: &EeGfxEffectAsk, at: Ge3DPoint, frame: u32, changed: bool, part0: bool) {
    let e = ask.effect;
    let object = if part0 { ee_gfx_effect_part_object(e, 0) as P } else { head(e).graphic_object as P };
    let node = play_animation_sound(&at, object, head(e).sound, frame, changed);
    keep_sound(e, node);
}

/// The unit's area effects count set (`FnE123D` at 0).
pub fn ee_gamecpp_fx_set_area_effects(ask: &EeGfxEffectAsk, count: i32) {
    let owner = ask.owner;
    let cx = crate::gamecpp::records::complex_of_in(owner, head(ask.effect).unit as P);
    with_unit_mut_in(owner, cx, |unit| unit.complex.mNumAreaEffects = count as u32);
}

/// The unit's type is in its player's active group; a town centre or capitol also with 0x23 or 0x29 there.
pub fn ee_gamecpp_fx_icons_selected(ask: &EeGfxEffectAsk) -> bool {
    use super::records::{read_unit_in, UnitKey};
    let key = UnitKey::Handle(head(ask.effect).unit as P);
    read_unit_in(ask.owner, key, |world, unit| {
        let complex = world.units().get(unit.unit.mComplexUnit?)?;
        let kind = world.class(complex.unit.mUnitClass?)?.fields.mUnitType;
        let group = world.player(complex.rts.mPlayer?)?.objects.mActiveGroup.raw();
        if group == 0 {
            return None;
        }
        let has = |ty| ee_sim::units::group_obj::has_unit_type(world, group as *mut _, ty);
        Some(has(kind as i64) || ((kind == FX_TYPE_TOWN_CENTER || kind == FX_TYPE_CAPITOL) && (has(0x23) || has(0x29))))
    })
    .unwrap_or(false)
}

/// The ground point under `at` when its tile is on the map.
pub fn ee_gamecpp_fx_ground_at(_: *mut c_void, at: Ge3DPoint) -> EeGfx2DPoint {
    let mut p = EeGfx2DPoint::default();
    if tile_under(at.x, at.y) == 0 {
        return p;
    }
    p.point = ground_point(&at);
    p.has = true;
    p
}

/// The glow's area: the visible terrain's bottom left and size, the unit's tile.
pub fn ee_gamecpp_fx_glow_area(ask: &EeGfxEffectAsk) -> EeGfxGlowArea {
    let (x, y) = super::gfxops_direct::visible_rect(false);
    let (w, ht) = super::gfxops_direct::visible_rect(true);
    let unit = head(ask.effect).unit as P;
    let (tile_x, tile_y) = with_unit_in(ask.owner, unit, |u| (u.rts.mTileX as i32, u.rts.mTileY as i32));
    EeGfxGlowArea { x: x as u32, y: y as u32, width: w as u32, height: ht as u32, tile_x, tile_y }
}

// ---- the damage controller's tick facts (EeGfxManagerWorld::damaged_tick)

/// EEEDamagedEffect::Step's facts (0x10225c): its graphic effect's, then its unit's (the outer part on the map), the
/// damage tag points of linked effect 1's kind, its health, hidden when cloaked to the current player's enemy.
pub fn ee_gamecpp_fx_damaged_tick(
    owner: &dyn GameWorld,
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    e: EffectPtr,
) -> EeGfxDamagedTick {
    let mut tick = EeGfxDamagedTick::default();
    let geff = head(e).graphic_effect as P;
    tick.has_linked2 = token.graphic(geff).linked(1) != 0;
    tick.param2 = token.graphic(geff).fields().mParam2;
    let target = head(e).unit as P;
    if target != 0 && !rec(e).damaged.finished {
        tick.has_unit = true;
        // Follow a placed part to its carrier before sampling damage and animation.
        // Resolve graphics and alliances after the arena borrow ends.
        let (unit, animation, cloaked_owner) =
            read_unit_in(owner, super::records::UnitKey::Handle(target), |world, u| {
                let units = world.units();
                let (handle, damaged) = if u.rts.mTileNode.is_some() {
                    let id = unit_id_in(units, target as u64)?;
                    let (handle, outer) = outer_part_with_id_in(units, id, target);
                    (handle, units.get(outer)?)
                } else {
                    (target, u)
                };
                tick.hit_points = damaged.unit.mHitPoints;
                let stats = ee_sim::ids::StatsHandle::opt_raw(damaged.unit.mStats);
                tick.max_hit_points = world.upgrade(stats as u64)?.fields.mMaxHitPoints;
                if damaged.rts.mTileNode.is_none() {
                    return Some((handle, 0, None));
                }
                let complex = units.get(damaged.unit.mComplexUnit?)?;
                let owner = (complex.complex.mIsCloakable && complex.complex.mIsCloaked)
                    .then(|| complex.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P));
                Some((handle, complex.complex.mAnimation, owner))
            })
            .expect("live damaged unit");
        let model = crate::gamecpp::gameops_direct::unit_model_in(owner, unit);
        let kind = token.graphic(token.graphic(geff).linked(0) as usize).fields().mTagPointKind as i64;
        let list = ee_render::gfx::effect_reads::Gobj(model)
            .tag_points(animation as usize, kind as i32)
            .map_or(0, |t| t as *const ee_render::gfx::tags::EeGfxTagList as P);
        tick.tag_count = if list != 0 {
            super::records::at_head_mut::<ee_render::gfx::tags::EeGfxTagList>(list, 0).len() as u32
        } else {
            1
        };
        if let Some(owner) = cloaked_owner {
            let viewer = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize;
            tick.hidden = !super::map::player_is_ally(viewer, owner);
        }
    }
    tick
}

// ---- the goal markers' questions

/// Resolve the selected member again for each question. A location
/// callback can alter both its group membership and the queue.
fn goal_unit<R>(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
    read: impl FnOnce(&ee_sim::World, &ee_sim::world::Unit) -> Option<R>,
) -> Option<R> {
    owner.inspect(|world| {
        let handle = *world.groups().get(group?)?.units.get(unit as usize)?;
        read(world, world.units().get_by_handle(handle)?)
    })
}

pub fn ee_gamecpp_fx_goal_player(
    owner: &dyn GameWorld,
    player: u32,
) -> (Option<ee_sim::ids::GroupId>, EeGfxGoalPlayer) {
    owner.inspect(|world| {
        let player = ee_sim::world::WorldView::from_world(world)
            .and_then(|view| view.player_in(world, player as usize))
            .expect("live marker player");
        let group = ee_sim::ids::GroupId::from_raw(player.selected_group_handle());
        let epoch = player.tech_tree_in(world).map_or(0, |t| t.current_epoch());
        (
            group,
            EeGfxGoalPlayer {
                late_epoch: epoch >= FX_EPOCH_ATOMIC_WW2,
                shift_mode: player.player().fields.mShiftMode,
                unit_count: group.and_then(|id| world.group_len(id)).unwrap_or(0) as u32,
            },
        )
    })
}

pub fn ee_gamecpp_fx_goal_facts(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
) -> EeGfxGoalUnit {
    goal_unit(owner, group, unit, |world, unit| {
        let class = &world.class(unit.unit.mUnitClass?)?.fields;
        let on_tile = unit.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
        Some(EeGfxGoalUnit {
            category: class.mCategory as u32,
            unit_type: class.mUnitType as u32,
            air_traffic_type: class.mAirTrafficType as i32,
            on_tile,
            held: unit.complex.mContainer.is_some(),
            queue_count: if unit.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                unit.goal_queues().len() as u32
            } else {
                0
            },
        })
    })
    .expect("a live goal marker unit and class")
}

pub fn ee_gamecpp_fx_goal_count(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
    queue: u32,
) -> u32 {
    goal_unit(owner, group, unit, |_, u| Some(u.owned_goal_queue(queue as usize)?.len() as u32))
        .expect("live unit goal queue")
}

/// A goal's kind, automatic waypoint, garrison container or attack target, and location.
pub fn ee_gamecpp_fx_goal_step(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
    queue: u32,
    goal: u32,
) -> EeGfxGoalStep {
    let (g, kind, auto_waypoint) = goal_unit(owner, group, unit, |world, u| {
        let g = u.owned_goal_queue(queue as usize)?.goal(goal as usize).unwrap_or(0);
        let kind = world.goals().get_raw(g).map_or(0, |r| i64::from(r.kind));
        let auto = kind == FX_GOAL_LOCATION && ee_sim::units::goal_calls::location_goal_of_in(world, g).auto_waypoint;
        Some((g as P, kind, auto))
    })
    .expect("live unit goal queue");
    let mut step = EeGfxGoalStep { kind: kind as u32, auto_waypoint, ..Default::default() };
    if auto_waypoint {
        return step;
    }
    let to = super::goal_location(owner, g);
    step.to = to;
    let cast = if kind == FX_GOAL_LOAD_GARRISON {
        super::goal_cast(owner, g, 12)
    } else if kind == FX_GOAL_ATTACK_UNIT {
        super::goal_cast(owner, g, 2)
    } else {
        0
    };
    if cast != 0 {
        step.has_target = true;
        step.target = if kind == FX_GOAL_LOAD_GARRISON {
            ee_sim::units::goal_obj::invoke_in(
                owner,
                cast as u64,
                ee_sim::units::rust_goal::GoalAction::LoadFields,
                (0, 0),
            ) as P
        } else {
            ee_sim::combat::goal_attack::attack_of_for(owner, cast as u64).target as P
        } as *mut c_void;
    }
    step
}

pub fn ee_gamecpp_fx_goal_location(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
    queue: u32,
    goal: u32,
    out: *mut Ge3DPoint,
) -> bool {
    let previous = goal_unit(owner, group, unit, |_, u| {
        Some(u.owned_goal_queue(queue as usize)?.goal(goal as usize).unwrap_or(0) as P)
    })
    .expect("live unit goal queue");
    if previous == 0 {
        return false;
    }
    let from = super::goal_location(owner, previous);
    // SAFETY: the caller's point
    *super::records::at_head_mut(out as usize, 0) = from;
    true
}

pub fn ee_gamecpp_fx_goal_unit_location(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    unit: u32,
    on_tile: bool,
) -> Ge3DPoint {
    goal_unit(owner, group, unit, |world, unit| {
        let at = if on_tile { unit } else { world.units().get(unit.complex.mContainer?)? };
        Some(position(&at.physical_model.location))
    })
    .expect("live goal unit or its container")
}

/// A placed target's outer part; a land building's: the goal's point on its centre's tile corner.
pub fn ee_gamecpp_fx_goal_target(owner: &dyn GameWorld, target: *mut c_void, to: *mut Ge3DPoint) -> *mut c_void {
    let (t, class) = read_unit_in(owner, super::records::UnitKey::Handle(target as P), |world, u| {
        let units = world.units();
        let uid = unit_id_in(units, target as u64)?;
        let (outer, id) =
            if u.rts.mTileNode.is_some() { outer_part_with_id_in(units, uid, target as P) } else { (target as P, uid) };
        let class = units.get(id)?.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.as_handle() as P);
        Some((outer, class))
    })
    .expect("live effect target");
    if crate::gamecpp::gameops_direct::uc_is_land_building(class, &[], &[]) != 0 {
        let on_tile = crate::gamecpp::gameops_direct::un_tile_node(t, &[], &[]) as usize != 0;
        let at = on_tile.then(|| cx_location(complex_of_in(owner, t)));
        let size = class_fields(class).mTileSize as f32;
        let to = super::records::at_head_mut::<Ge3DPoint>(to as P, 0);
        if let Some(at) = at {
            to.x = at.x();
            to.y = at.y();
        }
        to.x = to.x + size * 0.5 - 0.25;
        to.y = to.y - size * 0.5 + 0.25;
    }
    t as *mut c_void
}

pub fn ee_gamecpp_fx_goal_ground(_: &dyn GameWorld, point: *const Ge3DPoint, out: *mut Ge3DPoint) -> bool {
    let at = *super::records::at_head_mut::<Ge3DPoint>(point as P, 0);
    if tile_under(at.x, at.y) == 0 {
        return false;
    }
    *super::records::at_head_mut::<Ge3DPoint>(out as P, 0) = ground_point(&at);
    true
}

// ---- the world tables' other entries

/// A sound node stopped and dereferenced.
pub fn ee_gamecpp_fx_sound_release(node: u64) {
    if let (Some(sm), Some(n)) = (super::globals::sound_manager(), Node::from_raw(node as usize)) {
        sm.stop_node(n, false);
    }
    crate::gamecpp::gameops_direct::node_dereference(node as P, &[], &[]);
}

pub fn ee_gamecpp_fx_sound_object_unload(id: u32) {
    let sound = crate::gamecpp::gameops_direct::sound_object_get(0, &[id as i64], &[]) as usize;
    if sound != 0 {
        super::media_load(sound, false);
    }
}

pub fn ee_gamecpp_fx_sound_object_load(id: u32) {
    let sound = crate::gamecpp::gameops_direct::sound_object_get(0, &[id as i64], &[]) as usize;
    if sound != 0 {
        super::media_load(sound, true);
    }
}

/// The map tile at (x, y): -1 none, else whether the current player sees it.
pub fn ee_gamecpp_fx_tile_seen(x: i64, y: i64) -> i32 {
    let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i32 as i64, y as i32 as i64], &[]) as usize;
    if tile == 0 {
        return -1;
    }
    super::map::tile_seen_by(tile, crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as usize) as i32
}

/// The current player's doppelganger of the unit (or its complex unit) on the tile at (x, y).
pub fn ee_gamecpp_fx_doppelganger(owner: &dyn GameWorld, x: i64, y: i64, unit: u64, complex: bool) -> bool {
    use ee_sim::units::dm_body::has_doppelganger_of;
    owner.inspect(|world| {
        let Some(view) = ee_sim::world::WorldView::from_world(world) else { return false };
        let Some(tile) = view.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))) else {
            return false;
        };
        let source = if complex {
            ee_sim::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.complex_unit_handle_in(world))
        } else {
            unit
        };
        has_doppelganger_of(world, tile.handle(), source, view.current_player_index())
    })
}

/// A shooter's weapon point (ee_combat's weapon_point with its CBEW capture): with the tag points at its animation
/// when `test_list` finds them, else assumed.
pub fn ee_gamecpp_fx_weapon_point(
    owner: &dyn GameWorld,
    unit: u64,
    site: i32,
    test_list: bool,
    tagged: *mut bool,
) -> Ge3DPoint {
    let u = unit as P;
    let model = crate::gamecpp::gameops_direct::unit_model_in(owner, u);
    let cx = complex_of_in(owner, u);
    let (anim, index) =
        with_unit_in(owner, cx, |unit| (unit.complex.mAnimation as usize, unit.complex.mWeaponTagPoint as usize));
    let (has, point) = crate::preload_media::with_graphic(model, |graphic| {
        let list = graphic.mTags.as_ref().and_then(|tags| tags.weapon(anim));
        let point = list.and_then(|list| list.points().get(index)).map(|point| (point.model, point.index));
        (list.is_some_and(|list| !list.is_empty()), point)
    })
    .unwrap_or_default();
    *super::records::at_head_mut(tagged as P, 0) = has;
    super::gfxops_direct::weapon_point(owner, cx, site, model, point, !test_list || has)
}

/// The initialized contents before the effects capture rewinds or frees its file.
pub fn ee_gamecpp_fx_memory_file_data(file: *mut c_void) -> Vec<u8> {
    super::with_mem_bytes(super::fx_world::handle(file), <[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surface_description_is_the_cpp_one() {
        let words = 8 * std::mem::size_of::<u32>();
        assert_eq!(std::mem::size_of::<SurfaceDescription>(), words + std::mem::size_of::<u32>());
    }
}

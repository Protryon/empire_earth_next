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
use ee_render::gfx::effect_icons::IconStep;
use ee_render::gfx::effect_obj::{set_transformation_for, EeGfxEffectAsk, EeGfxEffectHead};
use ee_render::gfx::effect_sprite::EeGfx2DPoint;
use ee_render::gfx::effect_state::{EeGfxDamagedTick, EeGfxEffectRecord};
use ee_render::gfx::effect_weather::{EE_GFX_RAIN_FADE_SHARE, EE_GFX_RAIN_FADE_TIME};
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::goal_markers::{EeGfxGoalPlayer, EeGfxGoalStep, EeGfxGoalUnit, GoalSegment};
use ee_render::gfx::mesh::Mesh;
use ee_render::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use ee_render::gfx::raster::{EeGfxModel, EeGfxTexture};
use ee_render::gfx::volcano::VolcanoTerrain;
use ee_sim::units::uu_ffi::can_stand_on_in;

use super::{position, set_position, P};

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

// ---- reads

/// The effect's head as its operation lends it (no answer of the same effect while it is held).
fn head(ask: &EeGfxEffectAsk) -> std::cell::RefMut<'_, EeGfxEffectHead> {
    ask.head()
}

use crate::gamecpp::records::{outer_part_with_id_in, read_unit_in, unit_id_in, with_unit_in};

use super::records::unit_player_in;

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
    super::utilities::play_animation_sound(at, object, 0, sound as usize, frame, start) as u64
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
fn keep_sound(e: &EeGfxEffectAsk, sound: u64) {
    let mut slot = head(e).sound;
    set_sound(&mut slot, sound);
    head(e).sound = slot;
}

/// A rain sound's volume, pan and pitch from the camera's distance to the storm (range 5 times its radius), scaled by
/// `volume` and by 0.4 in the first 6.5 s (`EESetRainSoundLevel`, EEE3DRain::SetSoundLevel 0xf80e8).
fn rain_sound_level(r: &EeGfxEffectRecord, sound: u64, volume: f32) {
    if sound == 0 {
        return;
    }
    let at = position(&r.transformation);
    let out = super::compute_sound(1.0, [at.x, at.y, at.z]);
    let (mut v, pan, pitch) = (out[0], out[1], out[2]);
    v *= volume;
    if r.storm.elapsed < EE_GFX_RAIN_FADE_TIME {
        v = EE_GFX_RAIN_FADE_SHARE * v;
    }
    if let (Some(sm), Some(n)) = (super::globals::sound_manager(), Node::from_raw(sound as usize)) {
        let _ = sm.node_set_parameters(n, v, pan, pitch);
    }
}

// ---- the weather storms' map (EeGfxStormHost)

/// The tile is deep or shallow water (false off the map).
pub fn ee_gamecpp_fx_storm_is_water(x: i32, y: i32) -> bool {
    let t = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
    if t == 0 {
        return false;
    }
    let kind = super::map::tile_terrain_type(t) as i64;
    kind == FX_TERRAIN_DEEP_WATER || kind == FX_TERRAIN_SHALLOW_WATER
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

/// The terrain under a farm field: the world's mesh.
pub struct FarmWorldTerrain;

impl ee_render::gfx::farm::FarmTerrain for FarmWorldTerrain {
    fn z(&self, x: u32, y: u32) -> f32 {
        crate::gamecpp::gameops_direct::mesh_get_z_f(0, &[x as i64, y as i64], &[]) as f32
    }
    fn normal(&self, x: u32, y: u32) -> GeVector {
        *crate::gamecpp::map::world_terrain().point(x, y).normal.expect("a quantized normal")
    }
    fn mesh_z(&self, x: f32, y: f32) -> f32 {
        crate::gamecpp::gameops_direct::mesh_z_f(0, &[], &[x, y]) as f32
    }
}

// ---- the 3D kinds' answers (EeGfxEffectAnswers3D)

/// The frame's sound at the unit, kept as the effect's (EEE3DDisease::Step and SetSound, 0xec6bd).
pub fn ee_gamecpp_fx_animation_sound(ask: &EeGfxEffectAsk, frame: u32, changed: bool) {
    let e = ask;
    let source = super::records::UnitKey::Handle(head(e).unit as P);
    let at = read_unit_in(ask.owner, source, |world, unit| {
        Some(position(&world.units().get(unit.unit.mComplexUnit?)?.physical_model.location))
    })
    .expect("live disease effect unit");
    let (object, sound) = {
        let effect = head(e);
        (effect.graphic_object as P, effect.sound)
    };
    let node = play_animation_sound(&at, object, sound, frame, changed);
    keep_sound(e, node);
}

/// The energy wall's posts on a gate: its two end parts (EEE3DEnergyWall::Place, 0xed784).
pub fn ee_gamecpp_fx_wall_gate_posts(ask: &EeGfxEffectAsk) -> Option<(Ge3DPoint, Ge3DPoint)> {
    let source = head(ask).unit;
    gate_posts(ask.owner, source)
}

fn gate_posts(owner: &dyn GameWorld, source: u64) -> Option<(Ge3DPoint, Ge3DPoint)> {
    read_unit_in(owner, super::records::UnitKey::Handle(source as P), |world, unit| {
        let gate = world.units().get(unit.unit.mComplexUnit?)?;
        let class = world.class(gate.unit.mUnitClass?)?;
        if class.fields.mCategory != FX_CATEGORY_GATE {
            return None;
        }
        // Record both gate-part queries in the original order before reading
        // either position. Never retain a part address across a callback.
        let posts = [0, 4].map(|index| {
            ee_sim::units::ucn_noted::ee_units_ucn_gate_part(world, class.as_handle(), gate.as_handle(), index)
        });
        let [left, right] = posts.map(|post| {
            let [x, y, z] = ee_sim::units::unit_geom::position_of_in(world, post);
            Ge3DPoint { x, y, z }
        });
        Some((left, right))
    })
}

/// The height of the last living, finished wall piece or gate side part of the wall's owner on a tile (0xee00c).
pub fn ee_gamecpp_fx_wall_piece(ask: &EeGfxEffectAsk, x: i32, y: i32) -> Option<f32> {
    let source = head(ask).unit as P;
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
    height
}

/// The volcano's model over the record's mesh lists (EEE3DVolcano::BuildModel, 0xfe79d): each tile of its area split
/// 3x3, following the terrain, coloured by terrain and lighting and blended into textures\Volcano.png near the centre,
/// and the cone heights from the image's alpha (ee_gfx volcano.rs); the model made and referenced, placed at its
/// centre, the bounding radius to the cone's top, the texture. The model is built in Rust (the renderer's table).
pub fn ee_gamecpp_fx_volcano_build(
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    record: &mut EeGfxEffectRecord,
    points_slice: &mut [Ge3DPoint],
    heights_slice: &mut [f32],
) -> i32 {
    let e = ask;
    let height_scale = token.graphic(head(e).graphic_effect).fields().mSize;
    let area = record.volcano.area;
    let sizes = ee_render::gfx::volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let mut description = SurfaceDescription {
        mWidth: 19,
        mHeight: 19,
        mIs3DRenderable: false,
        mIsTransparencyEnabled: false,
        mPixelFormat: ee_render::gestate::PixelFormatId::A8R8G8B8,
        mSurfaceVolatility: 0,
        m14: 0,
        mMipLevelCount: 0,
        mType: ee_render::gestate::SurfaceType::SystemMemory,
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
    record.volcano.area.center.z = built.center_z;
    let maximum = built.maximum;
    let mut transformation = GeTransformation::IDENTITY;
    x.model_normals(model);
    x.model_bounds(model);
    x.model_transform(model, &transformation);
    let center = x.bounding_volumes(model).map(|v| v.center).unwrap_or_default();
    set_position(&mut transformation, center.x, center.y, center.z);
    set_transformation_for(ask, record, transformation);
    let top = Ge3DPoint::new(center.x, center.y, height_scale + maximum);
    let mut radius = center.distance_to(top);
    let bound = x.bounding_radius(model);
    if radius <= bound {
        radius = bound;
    }
    record.bounding_radius = radius;
    if result == 0 {
        // `GetMaterial(0)->SetTexture(mGraphicObject's texture 0)`
        let texture = ee_render::gfx::effect_reads::Gobj(head(e).graphic_object as usize).texture(0);
        x.model_texture(model, EeGfxTexture::loaded(texture));
    }
    x.replay(table);
    result
}

/// The farm's drop site: the first drop site's tile.
pub fn ee_gamecpp_fx_farm_drop_site(ask: &EeGfxEffectAsk) -> Option<(i32, i32)> {
    let source = head(ask).unit as P;
    ask.owner.inspect(|world| {
        let units = world.units();
        let farm = units.handle_of_opt(units.get_by_handle(source as u64).and_then(|u| u.unit.mComplexUnit));
        let sites = ee_sim::units::uu_ffi::farm_drop_sites_in(world, farm);
        let first = units.get_by_handle(*sites.first()?)?;
        let site = units.get(first.unit.mComplexUnit?)?;
        Some((site.rts.mTileX, site.rts.mTileY))
    })
}

/// The current player's doppelganger of the farm: 1 built, 0 not, -1 none (or the free camera, or a player who sees
/// everything).
pub fn ee_gamecpp_fx_farm_doppelganger(ask: &EeGfxEffectAsk) -> i32 {
    let unit = head(ask).unit as P;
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
    let key = super::records::UnitKey::Handle(head(ask).unit as P);
    let appearance = read_unit_in(ask.owner, key, |world, unit| {
        let cx = ee_sim::world::UnitView::from_world_id(world, unit.unit.mComplexUnit?)?;
        Some(ee_sim::units::uu_cloak::Appearance::read(world, cx, false))
    })
    .unwrap_or_default();
    appearance.apply(false, &mut o, || token.session.camera.free());
    o
}

/// The earthquake's ground under a point (EEE3DEarthquake, 0xec6e4..0xed606).
pub fn ee_gamecpp_fx_ground_point(point: &Ge3DPoint) -> Ge3DPoint {
    super::map::world_ground_point(point)
}

/// The rain's sounds (EEE3DRain::StartSounds, 0xf8195): the loop at the start or after a load, the thunder `rumble`
/// (1 or 2), both levels.
pub fn ee_gamecpp_fx_rain_sounds(ask: &EeGfxEffectAsk, r: &EeGfxEffectRecord, start: bool, rumble: i32) {
    let e = ask;
    let ids = r.storm.sounds;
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
    rain_sound_level(r, head(e).sound, 0.5);
    rain_sound_level(r, head(e).rumble, 1.0);
}

/// The emitter's animation sound at its place (its graphic effect's object, if any).
pub fn ee_gamecpp_fx_emitter_sound(
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    location: &Ge3DPoint,
    first: bool,
) {
    let e = ask;
    let object = token.graphic(head(e).graphic_effect).object().map_or(0, |g| g.0);
    if object != 0 {
        let node = play_animation_sound(location, object, head(e).sound, 0, first);
        keep_sound(e, node);
    }
}

// ---- the 2D kinds' answers (EeGfxEffectAnswers2D)

/// The goal a state-0 confirmation shows: the last goal of the unit's goal queue as a location goal (on the tile at
/// the effect: blocked when the unit cannot stand there and its player sees it; forced; a move), else whether its
/// active goal unloads a transport (EEE3DCommandConfirmation::SetUp).
pub fn ee_gamecpp_fx_confirm_goal(ask: &EeGfxEffectAsk, queue: u32, tx: i32, ty: i32) -> EeGfxConfirmGoal {
    let unit = head(ask).unit as P;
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
    let e = ask;
    let object = if part0 { e.part_object(0) as P } else { head(e).graphic_object as P };
    let node = play_animation_sound(&at, object, head(e).sound, frame, changed);
    keep_sound(e, node);
}

/// Only living units reach this step. Commit a retirement before the
/// connected manager advances the next icon on the same unit.
pub fn ee_gamecpp_fx_icons_step(ask: &EeGfxEffectAsk) -> IconStep {
    let source = head(ask).unit;
    icons_step(ask.owner, source)
}

fn icons_step(owner: &dyn GameWorld, source: u64) -> IconStep {
    use ee_sim::units::cu_world::PendingAreaIcon;
    use std::ops::ControlFlow::{Break, Continue};

    fn selected(world: &ee_sim::World, complex: &ee_sim::world::Unit) -> Option<bool> {
        let kind = world.class(complex.unit.mUnitClass?)?.fields.mUnitType;
        let group = world.player(complex.rts.mPlayer?)?.objects.mActiveGroup.raw();
        let group = world.groups().get_raw(group as u64)?;
        let has = |ty: u32| group.type_counts.contains_key(&i64::from(ty));
        Some(has(kind) || ((kind == FX_TYPE_TOWN_CENTER || kind == FX_TYPE_CAPITOL) && (has(0x23) || has(0x29))))
    }

    let next = read_unit_in(owner, super::records::UnitKey::Handle(source as P), |world, unit| {
        let id = unit.unit.mComplexUnit?;
        if let Some(pending) = PendingAreaIcon::read(world, id) {
            return Some(Break(pending));
        }
        let complex = world.units().get(id)?;
        let viewer = ee_sim::world::WorldView::from_world(world).and_then(|view| view.current_player_in(world));
        let source = ee_sim::world::UnitView::from_world_handle(world, source);
        let visible = ee_render::gfx::effect_views::icons_owner(world, source, viewer)
            && (selected(world, complex).unwrap_or(false) || ee_sim::app::ghosts::count_in(world) != 0);
        Some(Continue(if visible { IconStep::Visible } else { IconStep::Hidden }))
    })
    .expect("live complex unit");
    match next {
        Break(pending) => {
            owner.update(|world| pending.consume(world));
            IconStep::Retire
        }
        Continue(step) => step,
    }
}

/// The ground point under `at` when its tile is on the map.
pub fn ee_gamecpp_fx_ground_at(at: Ge3DPoint) -> EeGfx2DPoint {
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
    let unit = head(ask).unit as P;
    let (tile_x, tile_y) = with_unit_in(ask.owner, unit, |u| (u.rts.mTileX as i32, u.rts.mTileY as i32));
    EeGfxGlowArea { x: x as u32, y: y as u32, width: w as u32, height: ht as u32, tile_x, tile_y }
}

// ---- the damage controller's tick facts (EeGfxManagerWorld::damaged_tick)

/// EEEDamagedEffect::Step's facts (0x10225c): its graphic effect's, then its unit's (the outer part on the map), the
/// damage tag points of linked effect 1's kind, its health, hidden when cloaked to the current player's enemy.
pub fn ee_gamecpp_fx_damaged_tick(
    owner: &dyn GameWorld,
    token: ee_render::gfx::effect_reads::EffectScope<'_>,
    geff: Option<ee_render::gfx::effect_reads::GraphicEffectId>,
    unit: u64,
    finished: bool,
) -> EeGfxDamagedTick {
    let mut tick = EeGfxDamagedTick {
        has_linked2: token.graphic(geff).linked(1).is_some(),
        param2: token.graphic(geff).fields().mParam2,
        ..Default::default()
    };
    let target = unit as P;
    if target != 0 && !finished {
        tick.has_unit = true;
        // Follow a placed part to its carrier before sampling damage and animation.
        // Resolve graphics and alliances after the arena borrow ends.
        let (model, animation, cloaked_owner) =
            read_unit_in(owner, super::records::UnitKey::Handle(target), |world, u| {
                let units = world.units();
                let damaged = if u.rts.mTileNode.is_some() {
                    let id = unit_id_in(units, target as u64)?;
                    let (_, outer) = outer_part_with_id_in(units, id, target);
                    units.get(outer)?
                } else {
                    u
                };
                tick.hit_points = damaged.unit.mHitPoints;
                let stats = world.upgrade(ee_sim::ids::StatsHandle::opt_u64(damaged.unit.mStats))?;
                tick.max_hit_points = stats.fields.mMaxHitPoints;
                let model = if damaged.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT
                    && damaged.complex.mIsFoundation
                {
                    let class = damaged.unit.mUnitClass.and_then(|id| world.class(id));
                    ee_sim::units::uu_body::foundation_graphic(world, damaged.rts.mPlayer, class)
                } else {
                    stats.links.mModel
                };
                if damaged.rts.mTileNode.is_none() {
                    return Some((model.raw(), 0, None));
                }
                let complex = units.get(damaged.unit.mComplexUnit?)?;
                let owner = (complex.complex.mIsCloakable && complex.complex.mIsCloaked)
                    .then(|| complex.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P));
                Some((model.raw(), complex.complex.mAnimation, owner))
            })
            .expect("live damaged unit");
        let kind = token.graphic(token.graphic(geff).linked(0)).fields().mTagPointKind as i64;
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

/// Resolve membership again after each marker creation. The selected
/// group and its queues can change while a marker is being created.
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

pub fn ee_gamecpp_fx_goal_player(owner: &dyn GameWorld) -> (u32, Option<ee_sim::ids::GroupId>, EeGfxGoalPlayer) {
    owner.inspect(|world| {
        let view = ee_sim::world::WorldView::from_world(world).expect("live marker world");
        let index = view.current_player_index() as u32;
        let player = view.player_in(world, index as usize).expect("live marker player");
        let group = ee_sim::ids::GroupId::from_raw(player.selected_group_handle());
        let epoch = player.tech_tree_in(world).map_or(0, |t| t.current_epoch());
        (
            index,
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

/// Visual locations, automatic waypoints and held targets are all pure
/// reads. Project the entire segment before creating any marker effects.
pub fn ee_gamecpp_fx_goal_step(
    owner: &dyn GameWorld,
    group: Option<ee_sim::ids::GroupId>,
    segment: GoalSegment,
) -> EeGfxGoalStep {
    use ee_sim::units::goal_calls;
    goal_unit(owner, group, segment.unit, |world, unit| {
        let queue = unit.owned_goal_queue(segment.queue as usize)?;
        let goal = queue.goal(segment.goal as usize).unwrap_or(0);
        let kind = world.goals().get_raw(goal).map_or(0, |r| i64::from(r.kind));
        let mut step = EeGfxGoalStep { kind: kind as u32, ..Default::default() };
        if kind == FX_GOAL_LOCATION && goal_calls::location_goal_of_in(world, goal).auto_waypoint {
            step.auto_waypoint = true;
            return Some(step);
        }
        let location = |g| {
            let [x, y, z] = goal_calls::visual_location_in(world, g);
            Ge3DPoint { x, y, z }
        };
        step.to = location(goal);
        if matches!(kind, FX_GOAL_LOAD_GARRISON | FX_GOAL_ATTACK_UNIT) {
            step.has_target = true;
            step.target = goal_calls::visual_target_in(world, goal);
        }
        let previous = segment.previous.and_then(|index| queue.goal(index as usize));
        step.from = match previous {
            Some(g) if g != 0 => location(g),
            _ => {
                let at = if segment.on_tile { unit } else { world.units().get(unit.complex.mContainer?)? };
                position(&at.physical_model.location)
            }
        };
        if let Some(target) = segment.target(&step) {
            step.target = Some(goal_target(world, target, &mut step.to)?);
        }
        Some(step)
    })
    .expect("live goal marker queue, endpoints and target")
}

/// A placed target's outer part; a land building's: the goal's point on its centre's tile corner.
fn goal_target(world: &ee_sim::World, target: ee_sim::ids::UnitId, to: &mut Ge3DPoint) -> Option<ee_sim::ids::UnitId> {
    let units = world.units();
    let unit = units.get(target)?;
    let outer = if unit.rts.mTileNode.is_some() {
        outer_part_with_id_in(units, target, unit.as_handle() as P).1
    } else {
        target
    };
    let part = units.get(outer)?;
    if let Some(class) = part
        .unit
        .mUnitClass
        .and_then(|id| world.class(id))
        .filter(|class| ee_sim::units::cls_dispatch::is_land_building(class.fields.mCategory as usize))
    {
        if part.rts.mTileNode.is_some() {
            let at = &units.get(part.unit.mComplexUnit?)?.physical_model.location;
            to.x = at.x();
            to.y = at.y();
        }
        let size = class.fields.mTileSize as f32;
        to.x = to.x + size * 0.5 - 0.25;
        to.y = to.y - size * 0.5 + 0.25;
    }
    Some(outer)
}

pub fn goal_ground(_: &dyn GameWorld, at: &Ge3DPoint) -> Option<Ge3DPoint> {
    (tile_under(at.x, at.y) != 0).then(|| ground_point(at))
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

/// The initialized contents before the effects capture rewinds or frees its file.
pub fn ee_gamecpp_fx_memory_file_data(file: ee_base::fs::FileHandle) -> Vec<u8> {
    super::with_mem_bytes(file, <[u8]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_retiring_icon_consumes_one_count_on_its_complex_unit() {
        let cell = crate::sim_world::WorldCell::isolated();
        let owner: &dyn GameWorld = &cell;
        let (id, part, source) = owner.update(|world| {
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.complex.mNumAreaEffects = 2;
            let (id, _) = world.units_mut().insert(unit, false);
            let (part, source) = world.units_mut().insert(Box::new(ee_sim::world::Unit::new(false)), false);
            world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(id);
            (id, part, source)
        });
        for remaining in [1, 0] {
            assert_eq!(icons_step(owner, source), IconStep::Retire);
            owner.inspect(|world| {
                assert_eq!(world.units().get(id).unwrap().complex.mNumAreaEffects, remaining);
                assert_eq!(world.units().get(part).unwrap().complex.mNumAreaEffects, 0);
            });
        }
    }

    #[test]
    fn a_wall_reads_both_gate_posts_in_its_issuing_world() {
        let cell = crate::sim_world::WorldCell::isolated();
        let owner: &dyn GameWorld = &cell;
        let source = owner.update(|world| {
            let id = ee_sim::ids::ClassId::new(1);
            let mut class = ee_sim::world::UnitClass::new();
            class.fields.mCategory = FX_CATEGORY_GATE;
            world.unit_classes_mut().insert(id, class);
            let links = [1, 2, 3, 4, 5].map(|x| {
                let mut unit = Box::new(ee_sim::world::Unit::new(true));
                unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                unit.unit.mUnitClass = Some(id);
                set_position(&mut unit.physical_model.location, x as f32, 8., 2.);
                world.units_mut().insert(unit, false)
            });
            for pair in links.windows(2) {
                world.units_mut().get_mut(pair[0].0).unwrap().complex.mNextPart = Some(pair[1].0);
                world.units_mut().get_mut(pair[1].0).unwrap().complex.mPreviousPart = Some(pair[0].0);
            }
            world.units_mut().get_mut(links[1].0).unwrap().unit.mComplexUnit = Some(links[0].0);
            links[1].1
        });
        assert_eq!(gate_posts(owner, source), Some((Ge3DPoint::new(4., 8., 2.), Ge3DPoint::new(5., 8., 2.))));
    }

    #[test]
    fn the_surface_description_is_the_cpp_one() {
        let words = 8 * std::mem::size_of::<u32>();
        assert_eq!(std::mem::size_of::<SurfaceDescription>(), words + std::mem::size_of::<u32>());
    }
}

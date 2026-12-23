//! Resolve per-effect queries from the borrowed simulation world. The renderer
//! receives only the typed services built here. Marker creation can change the
//! current selection, so every marker query resolves it again by group ID.

use ee_render::gfx::effect_common::EeGfxStormHost;
use ee_render::gfx::effect_obj::{EeGfxEffectAnswers2D, EeGfxEffectAnswers3D, EffectVisibility};
use ee_render::gfx::effect_reads::EffectScope;
use ee_sim::ids::UnitHandle;
use ee_sim::world::game_hooks::GameWorld;
use ee_sim::world::unit_class_fields::GraphicObjectHandle;

use ee_audio::sound::managerobj::Node;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;
use ee_render::gfx::effect_confirm::EeGfxConfirmGoal;
use ee_render::gfx::effect_glow::EeGfxGlowArea;
use ee_render::gfx::effect_obj::{set_transformation_for, EeGfxEffectAsk, SoundNode};
use ee_render::gfx::effect_sprite::EeGfx2DPoint;
use ee_render::gfx::effect_state::{EeGfxDamagedTick, EeGfxEffectRecord};
use ee_render::gfx::effect_weather::{EE_GFX_RAIN_FADE_SHARE, EE_GFX_RAIN_FADE_TIME};
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::goal_markers::{EeGfxGoalPlayer, EeGfxGoalStep, EeGfxGoalUnit, GoalKind, GoalSegment};
use ee_render::gfx::mesh::Mesh;
use ee_render::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use ee_render::gfx::raster::{EeGfxModel, EeGfxTexture};
use ee_render::gfx::volcano::VolcanoTerrain;
use ee_sim::units::uu_ffi::can_stand_on_in;

use super::fx_world::terrain;
use super::{position, set_position, P};

pub(super) fn effects_3d() -> EeGfxEffectAnswers3D {
    EeGfxEffectAnswers3D {
        animation_sound,
        wall_gate_posts,
        wall_piece,
        volcano_build,
        farm_drop_site,
        farm_set_variant,
        farm_doppelganger_any,
        farm_doppelganger,
        farm_opacity,
        ground_point: |world, point| ee_sim::terrain::ground::ground_point(terrain(world), point),
        rain_sounds,
        emitter_sound,
    }
}

pub(super) fn effects_2d() -> EeGfxEffectAnswers2D {
    EeGfxEffectAnswers2D {
        confirm_goal,
        animation_sound: part_sound,
        ground_point: sprite_ground,
        glow_area,
        effect_visibility: || {
            super::global_objects::with_settings(|settings| EffectVisibility {
                blood: settings.mShowBlood,
                battlefield: settings.mDisplayBattlefieldAmbients,
            })
        },
        tile_blocked: |world, x, y| tile(world, x, y).is_some_and(|tile| tile.height() < 0.0),
    }
}

pub(super) fn storms() -> EeGfxStormHost {
    EeGfxStormHost {
        is_water: |world, x, y| {
            tile(world, x, y)
                .is_some_and(|tile| matches!(tile.terrain_type(), FX_TERRAIN_DEEP_WATER | FX_TERRAIN_SHALLOW_WATER))
        },
        ground_z: |world, x, y| terrain(world).z(x as u32, y as u32),
    }
}

/// `kTerrainDeepWater`, `kTerrainShallowWater`.
const FX_TERRAIN_DEEP_WATER: i64 = 1;
const FX_TERRAIN_SHALLOW_WATER: i64 = 10;
/// `kUnitCategoryGate`.
const FX_CATEGORY_GATE: u32 = 0x19;
/// `kUnitTypeWallSpace`, `kUnitTypeGateSpace`.
const FX_TYPE_WALL_SPACE: u32 = ee_data::known::unit::B_WALL_SPACE as u32;
const FX_TYPE_GATE_SPACE: u32 = ee_data::known::unit::B_GATE_SPACE as u32;
/// `kGoalLocation`, `kGoalUnloadTransport`.
const FX_GOAL_LOCATION: i64 = 1;
const FX_GOAL_UNLOAD_TRANSPORT: i64 = 8;

// ---- reads

use crate::gamecpp::records::{outer_part_with_id_in, read_unit_in, with_unit_in};

fn tile(world: &ee_sim::World, x: i32, y: i32) -> Option<ee_sim::world::TileView<'_>> {
    ee_sim::world::WorldView::from_world(world)?.map()?.tile(i64::from(x as u32), i64::from(y as u32))
}

/// `PlayAnimationSound(at, object, 0, sound, frame, start)`: a referenced node.
fn play_animation_sound(
    at: &Ge3DPoint,
    object: GraphicObjectHandle,
    sound: Option<SoundNode>,
    frame: u32,
    start: bool,
    sim_world: &ee_sim::World,
) -> Option<SoundNode> {
    let held = sound.map_or(0, |node| node.0.get());
    let node = super::utilities::play_animation_sound(at, object.raw(), 0, held, frame, start, sim_world);
    std::num::NonZeroUsize::new(node).map(SoundNode)
}

/// The effect's sound slot replaced by a node (referenced), then the slot's reference dropped (`EESetEffectSound`,
/// `Ask::KeepSound`: the original's order).
fn set_sound(slot: &mut Option<SoundNode>, sound: Option<SoundNode>) {
    if sound != *slot {
        if let Some(old) = std::mem::replace(slot, sound) {
            Node(old.0.get()).dereference();
        }
        if let Some(new) = sound {
            Node(new.0.get()).reference();
        }
    }
    if let Some(node) = *slot {
        Node(node.0.get()).dereference();
    }
}

/// The effect's own sound slot (`mSound`) replaced.
fn keep_sound(e: &EeGfxEffectAsk, sound: Option<SoundNode>) {
    let mut slot = e.head().sound;
    set_sound(&mut slot, sound);
    e.edit_head(|head| head.sound = slot);
}

/// A rain sound's volume, pan and pitch from the camera's distance to the storm (range 5 times its radius), scaled by
/// `volume` and by 0.4 in the first 6.5 s (`EESetRainSoundLevel`, EEE3DRain::SetSoundLevel 0xf80e8).
fn rain_sound_level(r: &EeGfxEffectRecord, sound: Option<SoundNode>, volume: f32, sim_world: &ee_sim::World) {
    let Some(sound) = sound else { return };
    let at = position(&r.transformation);
    let out = super::compute_sound(1.0, [at.x, at.y, at.z], sim_world);
    let (mut v, pan, pitch) = (out[0], out[1], out[2]);
    v *= volume;
    if r.storm.elapsed < EE_GFX_RAIN_FADE_TIME {
        v = EE_GFX_RAIN_FADE_SHARE * v;
    }
    if let Some(sm) = ee_audio::sound::managerobj::current() {
        let _ = sm.node_set_parameters(Node(sound.0.get()), v, pan, pitch);
    }
}

/// The world's terrain under a volcano (`gWorld.mMap`).
struct MapVolcanoTerrain<'a>(&'a ee_sim::terrain::TerrainField);

impl VolcanoTerrain for MapVolcanoTerrain<'_> {
    fn z(&mut self, x: u32, y: u32) -> f32 {
        self.0.z(x, y)
    }

    fn color(&mut self, x: u32, y: u32) -> EeGfxColor {
        let tc = super::db_media::terrain_color(self.0.tile(x, y).texture_set_id as i32);
        EeGfxColor { red: tc.red, green: tc.green, blue: tc.blue }
    }

    fn valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.0.is_valid_tile(x, y)
    }

    /// `gWorld.mMap->GetVertexColor(x, y, corner)`: the terrain palette colour at the tile's corner (0 bottom-left,
    /// 1 bottom-right, 2 top-left, 3 top-right: its vertex one step right for 1 and 3, one step down for 0 and 1).
    fn light(&mut self, x: i32, y: i32, corner: ee_render::gfx::volcano::Corner) -> EeGfxColor {
        let (dx, dy) = corner.vertex_offset();
        let (vx, vy) = ((x + dx) as u32, (y + dy) as u32);
        let idx = u32::from(self.0.point(vx, vy).color_table_index);
        let [red, green, blue] =
            if super::db_media::terrain_color_exists(idx) { super::db_media::terrain_color_at(idx) } else { [1.0; 3] };
        EeGfxColor { red, green, blue }
    }
}

// ---- the 3D kinds' answers (EeGfxEffectAnswers3D)

/// The frame's sound at the unit, kept as the effect's (EEE3DDisease::Step and SetSound, 0xec6bd).
fn animation_sound(ask: &EeGfxEffectAsk, frame: u32, changed: bool, sim_world: &ee_sim::World) {
    let e = ask;
    let source = super::records::UnitKey::Handle(UnitHandle::opt_raw(e.head().unit.handle()));
    let at = read_unit_in(
        source,
        |world, unit| Some(position(&world.units().get(unit.unit.mComplexUnit?)?.physical_model.location)),
        sim_world,
    )
    .expect("live disease effect unit");
    let (object, sound) = {
        let effect = e.head();
        (effect.graphic_object, effect.sound)
    };
    let node = play_animation_sound(&at, object, sound, frame, changed, sim_world);
    keep_sound(e, node);
}

/// The energy wall's posts on a gate: its two end parts (EEE3DEnergyWall::Place, 0xed784).
fn wall_gate_posts(ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)> {
    gate_posts(UnitHandle::opt_u64(ask.head().unit.handle()), sim_world)
}

fn gate_posts(source: u64, sim_world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)> {
    read_unit_in(
        super::records::UnitKey::Handle(source as P),
        |world, unit| {
            let gate = world.units().get(unit.unit.mComplexUnit?)?;
            let class = world.class(gate.unit.mUnitClass?)?;
            if class.fields.mCategory != FX_CATEGORY_GATE {
                return None;
            }
            // Record both gate-part queries in the original order before reading
            // either position. Never retain a part address across a callback.
            let posts = ee_sim::units::ucn_noted::gate_posts(world, class, gate);
            let [left, right] = posts.map(|post| {
                let [x, y, z] = ee_sim::units::unit_geom::position_of_in(world, post);
                Ge3DPoint { x, y, z }
            });
            Some((left, right))
        },
        sim_world,
    )
}

/// The height of the last living, finished wall piece or gate side part of the wall's owner on a tile (0xee00c).
fn wall_piece(ask: &EeGfxEffectAsk, x: i32, y: i32, sim_world: &ee_sim::World) -> Option<f32> {
    let source = UnitHandle::opt_raw(ask.head().unit.handle());
    let height = {
        let world = sim_world;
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
    };
    height
}

/// The volcano's model over the record's mesh lists (EEE3DVolcano::BuildModel, 0xfe79d): each tile of its area split
/// 3x3, following the terrain, coloured by terrain and lighting and blended into textures\Volcano.png near the centre,
/// and the cone heights from the image's alpha (ee_gfx volcano.rs); the model made and referenced, placed at its
/// centre, the bounding radius to the cone's top, the texture. The model is built in Rust (the renderer's table).
fn volcano_build(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    record: &mut EeGfxEffectRecord,
    points_slice: &mut [Ge3DPoint],
    heights_slice: &mut [f32],
    x: &mut ee_render::gfx::draw_list::DrawList,
    world: &ee_sim::World,
) -> i32 {
    let e = ask;
    let height_scale = token.graphic(e.head().graphic_effect).fields().mSize;
    let area = record.volcano.area;
    let sizes = ee_render::gfx::volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let row = ee_render::gfx::volcano::EE_GFX_VOLCANO_IMAGE_SIDE;
    let loaded = super::db_media::data_picture("textures\\Volcano.png", row);
    // BuildModel returns the lookup's status, and none for a picture that does not decode (its volcano is black, flat)
    let not_found = ee_base::fs::Error::NotFound.code();
    let result = if loaded == Err(not_found) { not_found } else { 0 };
    crate::gamecpp::gameops_direct::verify(result == 0, 238);
    let pixels = loaded.unwrap_or_default();
    ee_render::gfx::volcano::image(height_scale, sizes.side, &pixels, row, &mut colors, heights_slice);
    let (polygons, vertices) = (sizes.polygons as u32, sizes.vertices as u32);
    let model = x.create_model(
        ee_render::renderer::built_models::ModelCounts { polygons, vertices, sub_models: 0 },
        "volcano model",
        1,
    );
    // (the model of an earlier build, `Repair`'s: the original's leaked)
    let old = e.head().volcano_model;
    e.edit_head(|head| head.volcano_model = model);
    if let EeGfxModel::Built(_) = old {
        x.model_dereference(old);
    }
    x.model_reference(model);
    x.material_ranges(model, polygons, vertices);
    let mut vertices = vec![EeGfxMeshVertex::default(); sizes.vertices as u32 as usize];
    let mut triangles = vec![EeGfxMeshTriangle::default(); sizes.polygons as u32 as usize];
    let built = ee_render::gfx::volcano::build(
        &area,
        &colors,
        &mut MapVolcanoTerrain(terrain(world)),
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
        let texture = ee_render::gfx::effect_reads::Gobj::of(token.session.graphics.active(), e.head().graphic_object)
            .as_ref()
            .and_then(|g| g.texture(0));
        x.model_texture(model, EeGfxTexture::loaded(texture));
    }
    result
}

/// The farm's drop site: the first drop site's tile.
fn farm_drop_site(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> Option<(i32, i32)> {
    let units = world.units();
    let source = units.get_by_handle(ask.head().unit.handle()?.raw_u64())?;
    let farm = units.handle_of(source.unit.mComplexUnit?)?;
    let sites = ee_sim::units::uu_ffi::farm_drop_sites_in(world, ee_sim::ids::UnitHandle::from_u64(farm));
    let first = units.get_by_handle(*sites.first()?)?;
    let site = units.get(first.unit.mComplexUnit?)?;
    Some((site.rts.mTileX, site.rts.mTileY))
}

fn farm_set_variant(ask: &EeGfxEffectAsk, variant: i32, world: &mut ee_sim::World) {
    let complex = ask.head().unit.id().and_then(|id| world.units().get(id)?.unit.mComplexUnit).expect("live farm");
    world.units_mut().get_mut(complex).expect("live complex unit").complex.mCloaked = variant as u32;
}

fn farm_doppelganger_any(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> bool {
    let id = ask.head().unit.id();
    let Some(unit) = id.and_then(|id| world.units().get(id)) else { return false };
    let Some(tile) = unit.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)) else { return false };
    ee_sim::units::dm_body::has_doppelganger(world, tile.as_handle(), unit.as_handle())
}

/// The current player's doppelganger of the farm: 1 built, 0 not, -1 none (or the free camera, or a player who sees
/// everything).
fn farm_doppelganger(ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> i32 {
    let Some(unit) = ask.head().unit.id() else { return -1 };
    read_unit_in(super::records::UnitKey::Id(unit), ee_sim::units::dm_body::remembered_built, sim_world)
        .map_or(-1, i32::from)
}

/// The farm's draw opacity (Fn23CEE2).
fn farm_opacity(token: EffectScope<'_>, ask: &EeGfxEffectAsk, opacity: f32, sim_world: &ee_sim::World) -> f32 {
    let mut o = opacity;
    let appearance = ask
        .head()
        .unit
        .id()
        .and_then(|id| {
            read_unit_in(
                super::records::UnitKey::Id(id),
                |world, unit| {
                    let cx = ee_sim::world::UnitView::from_world_id(world, unit.unit.mComplexUnit?)?;
                    Some(ee_sim::units::uu_cloak::Appearance::read(world, cx, false))
                },
                sim_world,
            )
        })
        .unwrap_or_default();
    appearance.apply(false, &mut o, || token.session.camera.free());
    o
}

/// Missing media leaves the old slot alone. A failed playback clears it.
fn storm_sample(id: u32) -> Option<Option<SoundNode>> {
    let row = crate::preload_media::sound_obj(crate::preload_media::sound_get(id))?;
    let sample = row.sample();
    let fields = row.fields();
    let node = ee_audio::sound::managerobj::current()
        .zip(sample)
        .and_then(|(sm, sample)| sm.play_node(sample, fields.mVolume, 0.0, 1.0, fields.mLooping));
    Some(node.and_then(|node| std::num::NonZeroUsize::new(node.0)).map(SoundNode))
}

/// The rain's sounds (EEE3DRain::StartSounds, 0xf8195): the loop at the start or after a load, the thunder `rumble`
/// (1 or 2), both levels.
fn rain_sounds(ask: &EeGfxEffectAsk, r: &EeGfxEffectRecord, start: bool, rumble: i32, sim_world: &ee_sim::World) {
    let e = ask;
    let ids = r.storm.sounds;
    if start {
        if let Some(node) = storm_sample(ids[0]) {
            keep_sound(e, node);
        }
    }
    if rumble != 0 {
        if let Some(node) = storm_sample(ids[rumble as usize]) {
            let mut slot = e.head().rumble;
            set_sound(&mut slot, node);
            e.edit_head(|head| head.rumble = slot);
        }
    }
    rain_sound_level(r, e.head().sound, 0.5, sim_world);
    rain_sound_level(r, e.head().rumble, 1.0, sim_world);
}

/// The emitter's animation sound at its place (its graphic effect's object, if any).
fn emitter_sound(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    location: &Ge3DPoint,
    first: bool,
    sim_world: &ee_sim::World,
) {
    let e = ask;
    if let Some(object) = token.graphic(e.head().graphic_effect).object() {
        let node = play_animation_sound(location, object.handle(), e.head().sound, 0, first, sim_world);
        keep_sound(e, node);
    }
}

// ---- the 2D kinds' answers (EeGfxEffectAnswers2D)

/// The goal a state-0 confirmation shows: the last goal of the unit's goal queue as a location goal (on the tile at
/// the effect: blocked when the unit cannot stand there and its player sees it; forced; a move), else whether its
/// active goal unloads a transport (EEE3DCommandConfirmation::SetUp).
fn confirm_goal(ask: &EeGfxEffectAsk, queue: u32, [tx, ty]: [i32; 2], sim_world: &ee_sim::World) -> EeGfxConfirmGoal {
    let unit = UnitHandle::opt_raw(ask.head().unit.handle());
    if unit == 0 {
        return EeGfxConfirmGoal::NoUnit;
    }
    let selection = read_unit_in(
        super::records::UnitKey::Handle(unit),
        |world, source| {
            let cx = world.units().get(source.unit.mComplexUnit?)?;
            let queue = cx.owned_goal_queue(queue as usize).expect("live unit goal queue");
            let goal = queue.goals.last().copied().flatten();
            let location = world.goals().get(goal).is_some_and(|g| i64::from(g.kind) == FX_GOAL_LOCATION);
            let unloading = cx
                .complex
                .mActiveGoal
                .and_then(|id| world.goals().get(id))
                .is_some_and(|g| i64::from(g.kind) == FX_GOAL_UNLOAD_TRANSPORT);
            Some((cx.as_handle(), location.then_some(goal), unloading))
        },
        sim_world,
    );
    let Some((cx, goal, unloading)) = selection else {
        return EeGfxConfirmGoal::NoUnit;
    };
    if let Some(goal) = goal {
        if !can_stand_on_in(ask.owner, [tx, ty], ee_sim::ids::UnitHandle::from_u64(cx), sim_world)
            && tile(sim_world, tx, ty).is_some_and(|tile| {
                ee_sim::world::UnitView::from_world_handle(sim_world, unit as u64)
                    .and_then(|u| u.player_in(sim_world))
                    .is_some_and(|owner| owner.sees_all() || tile.visibility(owner.id() as usize) > 0)
            })
        {
            return EeGfxConfirmGoal::Blocked;
        }
        // The placement query can reenter. Recheck the original goal generation.
        return if ee_sim::units::goal_calls::location_goal_of_in(sim_world, goal).forced_move {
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
fn part_sound(ask: &EeGfxEffectAsk, at: Ge3DPoint, frame: u32, changed: bool, part0: bool, sim_world: &ee_sim::World) {
    let e = ask;
    let object = if part0 { e.part_object(0) } else { e.head().graphic_object };
    let node = play_animation_sound(&at, object, e.head().sound, frame, changed, sim_world);
    keep_sound(e, node);
}

/// The ground point under `at` when its tile is on the map.
fn sprite_ground(world: &ee_sim::World, at: Ge3DPoint) -> EeGfx2DPoint {
    ground_at(world, &at).map_or_else(EeGfx2DPoint::default, |point| EeGfx2DPoint { point, has: true })
}

/// The glow's area: the visible terrain's bottom left and size, the unit's tile.
fn glow_area(ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> EeGfxGlowArea {
    let window = terrain(sim_world).visible_window();
    let (x, y) = window.origin;
    let (width, height) = window.size;
    let unit = UnitHandle::opt_raw(ask.head().unit.handle());
    let (tile_x, tile_y) = with_unit_in(unit, |u| (u.rts.mTileX as i32, u.rts.mTileY as i32), sim_world);
    EeGfxGlowArea { x, y, width, height, rows: window.rows, tile_x, tile_y }
}

// ---- the damage controller's tick facts (EeGfxManagerWorld::damaged_tick)

/// EEEDamagedEffect::Step's facts (0x10225c): its graphic effect's, then its unit's (the outer part on the map), the
/// damage tag points of linked effect 1's kind, its health, hidden when cloaked to the current player's enemy.
pub(super) fn damaged_tick(
    _owner: &dyn GameWorld,
    token: EffectScope<'_>,
    geff: Option<ee_render::gfx::effect_reads::GraphicEffectId>,
    unit: Option<ee_sim::ids::UnitId>,
    finished: bool,
    sim_world: &ee_sim::World,
) -> EeGfxDamagedTick {
    let mut tick = EeGfxDamagedTick {
        has_linked2: token.graphic(geff).linked(1).is_some(),
        param2: token.graphic(geff).fields().mParam2,
        ..Default::default()
    };
    if let (Some(id), false) = (unit, finished) {
        tick.has_unit = true;
        // Follow a placed part to its carrier before sampling damage and animation.
        // Resolve graphics and alliances after the arena borrow ends.
        let (model, animation, cloaked_owner) = read_unit_in(
            super::records::UnitKey::Id(id),
            |world, u| {
                let units = world.units();
                let damaged = if u.rts.mTileNode.is_some() {
                    let (_, outer) = outer_part_with_id_in(units, id, u.as_handle() as P);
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
                    return Some((model, 0, None));
                }
                let complex = units.get(damaged.unit.mComplexUnit?)?;
                let owner = (complex.complex.mIsCloakable && complex.complex.mIsCloaked)
                    .then(|| complex.rts.mPlayer.map_or(0, |id| world.player_handle(id) as P));
                Some((model, complex.complex.mAnimation, owner))
            },
            sim_world,
        )
        .expect("live damaged unit");
        let kind =
            ee_render::gfx::effect_reads::TagKind(token.graphic(token.graphic(geff).linked(0)).fields().mTagPointKind);
        tick.tag_count = ee_render::gfx::effect_reads::Gobj::of(token.session.graphics.active(), model)
            .and_then(|g| g.tag_points(animation as usize, kind))
            .map_or(1, |list| list.len() as u32);
        if let Some(owner) = cloaked_owner {
            let viewer = crate::gamecpp::map::local_player(sim_world);
            tick.hidden = !super::map::player_is_ally(viewer, owner, sim_world);
        }
    }
    tick
}

// ---- the goal markers' questions

/// Stateless projection of the selected group into renderable goal segments.
pub(super) struct Markers;

fn selected_unit(world: &ee_sim::World, group: ee_sim::ids::GroupId, index: u32) -> &ee_sim::world::Unit {
    let group = world.groups().get(group).expect("live marker selection");
    let handle = group.units[index as usize];
    world.units().get_by_handle(handle).expect("live selected unit")
}

impl ee_render::gfx::goal_markers::GoalQueries for Markers {
    fn player_count(&self, world: &ee_sim::World) -> u32 {
        ee_sim::world::WorldView::from_world(world).expect("live marker world").num_players() as u32
    }

    fn selection(&self, world: &ee_sim::World) -> ee_render::gfx::goal_markers::MarkerSelection {
        let view = ee_sim::world::WorldView::from_world(world).expect("live marker world");
        let index = view.current_player_index() as u32;
        let player = view.current_player().expect("live marker player");
        let group = ee_sim::ids::GroupId::from_raw(player.selected_group_handle());
        let epoch = player.tech_tree_in(world).map_or(0, |t| t.current_epoch());
        ee_render::gfx::goal_markers::MarkerSelection {
            player: index,
            group,
            facts: EeGfxGoalPlayer {
                late_epoch: world.tech().era(epoch as i32) >= Some(ee_data::era::Era::AtomicWw2),
                shift_mode: player.player().fields.mShiftMode,
                unit_count: group.and_then(|id| world.group_len(id)).unwrap_or(0) as u32,
            },
        }
    }

    fn unit(&self, group: ee_sim::ids::GroupId, index: u32, world: &ee_sim::World) -> EeGfxGoalUnit {
        let unit = selected_unit(world, group, index);
        let class = &world.class(unit.unit.mUnitClass.expect("marker class id")).expect("live marker class").fields;
        let on_tile = unit.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
        EeGfxGoalUnit {
            category: class.mCategory as u32,
            unit_type: class.mUnitType as u32,
            air_traffic_type: class.mAirTrafficType as i32,
            on_tile,
            held: unit.complex.mContainer.is_some(),
            queue_count: if unit.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
                unit.goal_queue_count() as u32
            } else {
                0
            },
        }
    }

    fn goal_count(&self, group: ee_sim::ids::GroupId, index: u32, queue: u32, world: &ee_sim::World) -> u32 {
        let unit = selected_unit(world, group, index);
        let goals = unit.owned_goal_queue(queue as usize).expect("live goal queue");
        let sites = if queue == 0 { queued_build_sites(world, unit).count() } else { 0 };
        (goals.len() + sites) as u32
    }

    fn goal(&self, group: ee_sim::ids::GroupId, segment: GoalSegment, world: &ee_sim::World) -> EeGfxGoalStep {
        let unit = selected_unit(world, group, segment.unit);
        goal_step(world, unit, segment).expect("live goal marker queue, endpoints and target")
    }

    fn ground(&self, world: &ee_sim::World, at: &Ge3DPoint) -> Option<Ge3DPoint> {
        ground_at(world, at)
    }
}

/// Shift builds become goals only when a worker starts the next site. Project
/// the remaining sites after the primary queue, in the same order as PopBuildTarget.
/// The renderer already gates a citizen's waypoints on Shift.
fn queued_build_sites<'a>(
    world: &'a ee_sim::World,
    unit: &'a ee_sim::world::Unit,
) -> impl Iterator<Item = Ge3DPoint> + 'a {
    unit.complex.mCitizenBuildQueue.iter().flatten().filter_map(|&id| {
        let site = world.units().get(id)?;
        if !site.rts.mIsValid || site.rts.mIsQueuedForDelete {
            return None;
        }
        let mut at = position(&site.physical_model.location);
        goal_target(world, id, &mut at)?;
        Some(at)
    })
}

/// Project the entire segment before creating any marker effects.
fn goal_step(world: &ee_sim::World, unit: &ee_sim::world::Unit, segment: GoalSegment) -> Option<EeGfxGoalStep> {
    use ee_sim::units::goal_calls;
    let queue = unit.owned_goal_queue(segment.queue as usize)?;
    let goal = queue.goal(segment.goal as usize).flatten();
    let kind = world.goals().get(goal).map_or(0, |r| i64::from(r.kind));
    let mut step = EeGfxGoalStep { kind: GoalKind::of(kind), ..Default::default() };
    if step.kind == GoalKind::Location && goal_calls::location_goal_of_in(world, goal).auto_waypoint {
        step.auto_waypoint = true;
        return Some(step);
    }
    let location = |index: u32| {
        let index = index as usize;
        if let Some(g) = queue.goal(index) {
            let [x, y, z] = goal_calls::visual_location_in(world, g);
            return Some(Ge3DPoint { x, y, z });
        }
        queued_build_sites(world, unit).nth(index.checked_sub(queue.len())?)
    };
    step.to = location(segment.goal)?;
    if matches!(step.kind, GoalKind::LoadGarrison | GoalKind::AttackUnit) {
        step.has_target = true;
        step.target = goal_calls::visual_target_in(world, goal);
    }
    step.from = match segment.previous {
        Some(index) if queue.goal(index as usize) != Some(None) => location(index)?,
        _ => {
            let at = if segment.on_tile { unit } else { world.units().get(unit.complex.mContainer?)? };
            position(&at.physical_model.location)
        }
    };
    if let Some(target) = segment.target(&step) {
        step.target = Some(goal_target(world, target, &mut step.to)?);
    }
    Some(step)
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

fn ground_at(world: &ee_sim::World, at: &Ge3DPoint) -> Option<Ge3DPoint> {
    tile(world, um::floor(at.x) as i32, um::floor(at.y) as i32)?;
    Some(ee_sim::terrain::ground::ground_point(terrain(world), at))
}

// ---- the world tables' other entries

/// A sound node stopped and dereferenced.
pub(super) fn sound_release(node: SoundNode) {
    let node = Node(node.0.get());
    if let Some(sm) = ee_audio::sound::managerobj::current() {
        sm.stop_node(node, false);
    }
    node.dereference();
}

pub(super) fn sound_media(id: u32, load: bool) {
    let sound = crate::preload_media::sound_get(id);
    if !sound.is_null() {
        crate::preload_media::sound_use(sound, load);
    }
}

/// A missing tile is distinct from a hidden tile when the camera is free.
pub(super) fn tile_seen([x, y]: [i64; 2], world: &ee_sim::World) -> Option<bool> {
    let view = ee_sim::world::WorldView::from_world(world)?;
    let tile = view.map()?.tile(i64::from(x as u32), i64::from(y as u32))?;
    let viewer = view.current_player()?;
    Some(viewer.sees_all() || tile.visibility(viewer.id() as usize) > 1)
}

pub(super) fn doppelganger(
    [x, y]: [i64; 2],
    source: ee_render::gfx::effect_obj::Silhouette,
    world: &ee_sim::World,
) -> bool {
    use ee_render::gfx::effect_obj::Silhouette;
    let Some(view) = ee_sim::world::WorldView::from_world(world) else { return false };
    let Some(tile) = view.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32))) else { return false };
    let source = match source {
        Silhouette::ComplexUnit(unit) => ee_sim::world::UnitView::from_world_handle(world, unit.raw_u64())
            .and_then(|u| u.complex_key_in(world))
            .map_or(0, UnitHandle::raw_u64),
        Silhouette::Unit(unit) => unit.raw_u64(),
    };
    ee_sim::units::dm_body::has_doppelganger_of(world, tile.handle(), source, view.current_player_index())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::UnitHandle;

    #[test]
    fn queued_builds_extend_only_the_primary_path_and_skip_dead_sites() {
        use ee_render::gfx::goal_markers::GoalQueries;
        use ee_sim::units::{goals::EeUnitsGoalQueue, location::EeUnitsLocationGoal};
        let mut world = ee_sim::World::new();
        let class_id = ee_sim::ids::ClassId::new(1);
        let mut class = ee_sim::world::UnitClass::new();
        class.fields.mCategory = 2;
        class.fields.mTileSize = 2;
        world.unit_classes_mut().insert(class_id, class);
        let [first, dead, last] = [6., 8., 10.].map(|x| {
            let mut site = Box::new(ee_sim::world::Unit::new(true));
            site.rts.mIsValid = true;
            site.unit.mUnitClass = Some(class_id);
            set_position(&mut site.physical_model.location, x, 5., 0.);
            world.units_mut().insert(site, false).0
        });
        world.units_mut().get_mut(dead).unwrap().rts.mIsValid = false;
        let active = world.goals_mut().alloc(1, false, 0);
        world.goals_mut().set_kind_state(
            active,
            ee_sim::world::GoalKind::Location(EeUnitsLocationGoal { location: [3., 4., 0.], ..Default::default() }),
        );
        let mut worker = Box::new(ee_sim::world::Unit::new(true));
        set_position(&mut worker.physical_model.location, 1., 2., 0.);
        worker.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(active)], ..Default::default() }));
        worker.push_owned_goal_queue(Box::default());
        worker.complex.mCitizenBuildQueue = vec![Some(first), None, Some(dead), Some(last)];
        let (key, handle) = world.units_mut().insert(worker, false);
        let group = world
            .groups_mut()
            .alloc(ee_sim::world::Group { units: vec![UnitHandle::from_u64(handle).unwrap()], ..Default::default() });
        let segment = |world: &ee_sim::World, goal: u32| {
            let step = Markers.goal(
                group,
                GoalSegment {
                    unit: 0,
                    queue: 0,
                    goal,
                    previous: goal.checked_sub(1),
                    on_tile: true,
                    previous_target: None,
                },
                world,
            );
            [step.from.x, step.from.y, step.to.x, step.to.y]
        };
        assert_eq!(Markers.goal_count(group, 0, 0, &world), 3);
        assert_eq!(Markers.goal_count(group, 0, 1, &world), 0);
        assert_eq!(segment(&world, 0), [1., 2., 3., 4.]);
        assert_eq!(segment(&world, 1), [3., 4., 6.75, 4.25]);
        assert_eq!(segment(&world, 2), [6.75, 4.25, 10.75, 4.25]);
        let worker = world.units_mut().get_mut(key).unwrap();
        assert_eq!(worker.complex.mCitizenBuildQueue.len(), 4);
        worker.owned_goal_queue_mut(0).unwrap().goals.clear();
        world.units_mut().get_mut(first).unwrap().rts.mIsQueuedForDelete = true;
        assert_eq!(Markers.goal_count(group, 0, 0, &world), 1);
        assert_eq!(segment(&world, 0), [1., 2., 10.75, 4.25]);
    }

    #[test]
    fn markers_resolve_the_current_selection_after_a_reorder() {
        use ee_render::gfx::goal_markers::GoalQueries;
        let mut world = ee_sim::World::new();
        let units = [1, 2].map(|index| {
            let key = ee_sim::ids::ClassId::new(index);
            let mut class = ee_sim::world::UnitClass::new();
            class.fields.mUnitType = index as u32;
            world.unit_classes_mut().insert(key, class);
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.unit.mUnitClass = Some(key);
            world.units_mut().insert(unit, false).1
        });
        let group = world.groups_mut().alloc(ee_sim::world::Group {
            units: units.map(|unit| ee_sim::ids::UnitHandle::from_u64(unit).unwrap()).to_vec(),
            ..Default::default()
        });
        assert_eq!(Markers.unit(group, 0, &world).unit_type, 1);
        world.groups_mut().get_mut(group).unwrap().units.swap(0, 1);
        assert_eq!(Markers.unit(group, 0, &world).unit_type, 2);
    }

    #[test]
    fn a_missing_map_has_no_visibility_even_at_the_origin() {
        let world = ee_sim::World::new();
        assert_eq!(tile_seen([0, 0], &world), None);
        assert_eq!(tile_seen([-1, 0], &world), None);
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
        assert_eq!(
            owner.update(|sim_world| gate_posts(source, sim_world)),
            Some((Ge3DPoint::new(4., 8., 2.), Ge3DPoint::new(5., 8., 2.)))
        );
    }

    /// An emitter's sound once read the head while an earlier read still held it, and the game stopped.
    #[test]
    fn an_emitters_sound_steps_through_the_games_answers() {
        step_through_the_games_answers(0x3a);
    }

    #[test]
    fn an_impact_steps_through_the_games_answers() {
        step_through_the_games_answers(6);
    }

    #[test]
    fn rains_sounds_step_through_the_games_answers() {
        step_through_the_games_answers(0x2a);
    }

    /// An effect of a kind that needs no unit, made and stepped twice by a manager with the game's own answers.
    fn step_through_the_games_answers(kind: i32) {
        use crate::gamecpp::fx_world::{self, EffectSite};
        use ee_data::tables::EeDataGraphicEffectFields;
        use ee_render::gfx::effect_reads::GraphicEffectId;
        use ee_render::gfx::gobj_media::{GraphicMedia, GraphicMediaLoader};
        use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicRow, GraphicTable};
        use ee_sim::world::{game_hooks::GameSession, view::PublishedWorld};

        struct NoFiles;
        impl GraphicMediaLoader for NoFiles {
            fn load(&self, _: &GraphicRow) -> i32 {
                0
            }
            fn unload(&self, _: &GraphicRow) -> bool {
                true
            }
        }
        let cell: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let session = cell.shared();
        let owner: &dyn GameWorld = cell;
        owner.update(|world| {
            let mut table = GraphicTable::default();
            let mut row = GraphicDefinition::default();
            row.fields.mMediaIndex = 1;
            let media = GraphicMedia::new(std::sync::Arc::new(NoFiles));
            let object = table.push_with_media(row, Default::default(), Some(Box::new(media)));
            world.install_graphics(table);
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.rts.mSize = 4;
            map.terrain.create_flat_mesh(2, 2); // the ground that the rain falls on
            let map = world.install_map(map);
            let player = world.register_unplaced_player(Box::new(ee_sim::world::Player::new()));
            world.install_player_from_handle(ee_sim::ids::PlayerId::new(1).unwrap(), player);
            let mut rts = ee_sim::records::EeRtsWorldFields { mMap: map as _, mNumPlayers: 2, ..Default::default() };
            rts.mPlayers[1] = player.raw_u64() as _;
            let fields = ee_sim::records::EeWorldFields { mCurrentPlayer: 1, ..Default::default() };
            GameSession::publish(
                world,
                PublishedWorld::standalone(rts, fields, Default::default(), Default::default()),
            );
            let slot = super::super::persistent::new_effect_manager(cell, &session);
            world.world_record.mEffectManager = slot as _;
            let fields = EeDataGraphicEffectFields { mKind: kind, mDuration: 5000, ..Default::default() };
            let graphic = GraphicEffectId::from_handle(session.graphic_effects.fixture(fields, object));
            let at = Ge3DPoint::new(1.5, 1.5, 0.0);
            let site = if kind == 0x2a { EffectSite::Weather(&[[1, 1]]) } else { EffectSite::Placed(at) };
            let made = fx_world::create(graphic, site, world).handle.expect("an effect");
            let manager = fx_world::current(world).unwrap();
            for _ in 0..2 {
                let tick = fx_world::with_display(world.effect_tick(), world);
                crate::sim_world::WorldScope::outputs(world).apply(|scope| manager.update(scope.token(), tick, world));
            }
            assert!(manager.find(made).is_some());
        });
    }
}

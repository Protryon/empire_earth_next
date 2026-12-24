//! Resolve per-effect queries from the borrowed simulation world. The renderer
//! receives only the typed services built here. Marker creation can change the
//! current selection, so every marker query resolves it again by group ID.

use ee_render::gfx::effect_common::EeGfxStormHost;
use ee_render::gfx::effect_obj::{EeGfxEffectAnswers2D, EeGfxEffectAnswers3D, EffectVisibility};
use ee_render::gfx::effect_reads::EffectScope;
use ee_sim::game_ids::EETerrainType;
use ee_sim::ids::{GraphicObjectHandle, UnitHandle};
use ee_sim::unit_ids::{EEUnitCategory, EEUnitGoalKind};
use ee_sim::world::game_hooks::GameWorld;

use ee_audio::sound::managerobj::Node;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;
use ee_render::gfx::effect_confirm::EeGfxConfirmGoal;
use ee_render::gfx::effect_glow::EeGfxGlowArea;
use ee_render::gfx::effect_obj::{set_transformation_for, EeGfxEffectAsk, SoundNode};
use ee_render::gfx::effect_sprite::EeGfx2DPoint;
use ee_render::gfx::effect_state::{EeGfxDamagedTick, EeGfxEffectRecord, OpResult};
use ee_render::gfx::effect_volcano::{EeGfxVolcanoMesh, EeGfxVolcanoShape};
use ee_render::gfx::effect_weather::{EE_GFX_RAIN_FADE_SHARE, EE_GFX_RAIN_FADE_TIME};
use ee_render::gfx::effects::EeGfxColor;
use ee_render::gfx::goal_markers::{EeGfxGoalPlayer, EeGfxGoalStep, EeGfxGoalUnit, GoalKind, GoalSegment};
use ee_render::gfx::mesh::Mesh;
use ee_render::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex};
use ee_render::gfx::volcano::VolcanoTerrain;
use ee_sim::geom::bounds;
use ee_sim::units::uu_ffi::can_stand_on_in;

use super::fx_world::terrain;
use super::{position, set_position};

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
                blood: settings.show_blood,
                battlefield: settings.display_battlefield_ambients,
            })
        },
        tile_blocked: |world, x, y| tile(world, x, y).is_some_and(|tile| tile.height() < 0.0),
    }
}

pub(super) fn storms() -> EeGfxStormHost {
    EeGfxStormHost {
        is_water: |world, x, y| {
            let water = [EETerrainType::kTerrainDeepWater, EETerrainType::kTerrainShallowWater];
            tile(world, x, y).is_some_and(|tile| water.iter().any(|&kind| tile.terrain_type() == kind as i64))
        },
        ground_z: |world, x, y| terrain(world).z(x as u32, y as u32),
    }
}

/// `kUnitTypeWallSpace`, `kUnitTypeGateSpace`.
const FX_TYPE_WALL_SPACE: u32 = ee_data::known::unit::B_WALL_SPACE as u32;
const FX_TYPE_GATE_SPACE: u32 = ee_data::known::unit::B_GATE_SPACE as u32;

// ---- reads

use crate::gamecpp::records::{outer_part, read_unit_in, with_unit_in};

fn tile(world: &ee_sim::World, x: i32, y: i32) -> Option<ee_sim::world::TileView<'_>> {
    ee_sim::world::WorldView::from_world(world)?.map()?.tile(i64::from(x as u32), i64::from(y as u32))
}

/// The sound engine's node an effect holds.
fn node_of(held: SoundNode) -> Node {
    Node::new(held.0)
}

/// The node as an effect's record holds it.
fn held_by_effect(node: Node) -> SoundNode {
    SoundNode(node.number())
}

/// `PlayAnimationSound(at, object, 0, sound, frame, start)`: a referenced node.
fn play_animation_sound(
    at: &Ge3DPoint,
    object: Option<GraphicObjectHandle>,
    sound: Option<SoundNode>,
    frame: u32,
    start: bool,
    sim_world: &ee_sim::World,
) -> Option<SoundNode> {
    let held = sound.map(node_of);
    super::utilities::play_animation_sound(at, object, 0, held, frame, start, sim_world).map(held_by_effect)
}

/// The effect's sound slot replaced by a node (referenced), then the slot's reference dropped (`EESetEffectSound`,
/// `Ask::KeepSound`: the original's order).
fn set_sound(slot: &mut Option<SoundNode>, sound: Option<SoundNode>) {
    if sound != *slot {
        if let Some(old) = std::mem::replace(slot, sound) {
            node_of(old).dereference();
        }
        if let Some(new) = sound {
            node_of(new).reference();
        }
    }
    if let Some(node) = *slot {
        node_of(node).dereference();
    }
}

/// The effect's own sound slot (`sound`) replaced.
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
        let _ = sm.node_set_parameters(node_of(sound), v, pan, pitch);
    }
}

/// The world's terrain under a volcano (`gWorld.map`).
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
    let source = super::records::UnitKey::Handle(e.head().unit.handle());
    let at = read_unit_in(
        source,
        |world, unit| Some(position(&world.units().get(unit.unit.complex_unit?)?.physical_model.location)),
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
    gate_posts(ask.head().unit.handle(), sim_world)
}

fn gate_posts(source: Option<UnitHandle>, sim_world: &ee_sim::World) -> Option<(Ge3DPoint, Ge3DPoint)> {
    read_unit_in(
        super::records::UnitKey::Handle(source),
        |world, unit| {
            let gate = world.units().get(unit.unit.complex_unit?)?;
            let class = world.class(gate.unit.unit_class?)?;
            if class.fields.category != EEUnitCategory::kUnitCategoryGate {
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
    let source = ask.head().unit.handle();
    let height = {
        let world = sim_world;
        let units = world.units();
        let wall = units.get_by_handle(source).and_then(|u| u.unit.complex_unit).and_then(|id| units.get(id));
        let owner = wall.and_then(|u| u.rts.player).and_then(|id| world.player(id)).map(|p| p.raw_id());
        let mut height = None;
        for handle in ee_sim::units::uu_ffi::units_on_tile_in(world, [x, y]) {
            let Some(other) = units.get_by_handle(handle) else { continue };
            if other.rts.object_kind.value != ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT
                || other.rts.player.and_then(|id| world.player(id)).map(|p| p.raw_id()) != owner
                || other.unit.hit_points <= 0
                || other.complex.is_foundation
            {
                continue;
            }
            let Some(class) = other.unit.unit_class.and_then(|id| world.class(id)) else { continue };
            let kind = class.fields.unit_type;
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

/// The volcano's mesh (EEE3DVolcano::BuildModel, 0xfe79d): each tile of its area split 3x3, following the terrain,
/// coloured by terrain and lighting and blended into textures\Volcano.png near the centre, and the cone heights from the
/// image's alpha (ee_gfx volcano.rs); the effect placed at its centre, the bounding radius to the cone's top.
fn volcano_build(
    token: EffectScope<'_>,
    ask: &EeGfxEffectAsk,
    record: &mut EeGfxEffectRecord,
    mesh: &mut EeGfxVolcanoMesh,
    world: &ee_sim::World,
) -> OpResult {
    let height_scale = token.graphic(ask.head().graphic_effect).fields().size;
    let area = record.volcano.area;
    let sizes = ee_render::gfx::volcano::sizes(area.right - area.left);
    let mut colors = vec![EeGfxColor::default(); sizes.vertices as usize];
    let row = ee_render::gfx::volcano::EE_GFX_VOLCANO_IMAGE_SIDE;
    let loaded = super::db_media::data_picture("textures\\Volcano.png", row);
    // BuildModel returns the lookup's status, and none for a picture that does not decode (its volcano is black, flat)
    let not_found = ee_base::fs::Error::NotFound;
    let result = if loaded == Err(not_found.code()) { Err(not_found.into()) } else { Ok(()) };
    crate::gamecpp::gameops_direct::verify(result.is_ok(), 238);
    let pixels = loaded.unwrap_or_default();
    ee_render::gfx::volcano::image(height_scale, sizes.side, &pixels, row, &mut colors, &mut mesh.heights);
    let mut vertices = vec![EeGfxMeshVertex::default(); sizes.vertices as u32 as usize];
    let mut triangles = vec![EeGfxMeshTriangle::default(); sizes.polygons as u32 as usize];
    let built = ee_render::gfx::volcano::build(
        &area,
        &colors,
        &mut MapVolcanoTerrain(terrain(world)),
        &mut mesh.points,
        &mut mesh.heights,
        &mut Mesh::new(&mut vertices, &mut triangles),
    );
    record.volcano.area.center.z = built.center_z;
    let points: Vec<Ge3DPoint> = vertices.iter().map(|v| v.point).collect();
    let center = bounds::center(&[bounds::frame_box(&points)]);
    let mut transformation = GeTransformation::IDENTITY;
    set_position(&mut transformation, center.x, center.y, center.z);
    set_transformation_for(ask, record, transformation);
    let top = Ge3DPoint::new(center.x, center.y, height_scale + built.maximum);
    let mut radius = center.distance_to(top);
    let bound = bounds::radius(center, &points);
    if radius <= bound {
        radius = bound;
    }
    record.bounding_radius = radius;
    mesh.due = Some(EeGfxVolcanoShape { vertices, triangles, textured: result.is_ok() });
    result
}

/// The farm's drop site: the first drop site's tile.
fn farm_drop_site(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> Option<(i32, i32)> {
    let units = world.units();
    let source = units.get_by_handle(ask.head().unit.handle()?)?;
    let farm = units.key_of(source.unit.complex_unit?)?;
    let sites = ee_sim::units::uu_ffi::farm_drop_sites_in(world, Some(farm));
    let first = units.get_by_handle(*sites.first()?)?;
    let site = units.get(first.unit.complex_unit?)?;
    Some((site.rts.tile_x, site.rts.tile_y))
}

fn farm_set_variant(ask: &EeGfxEffectAsk, variant: i32, world: &mut ee_sim::World) {
    let complex = ask.head().unit.id().and_then(|id| world.units().get(id)?.unit.complex_unit).expect("live farm");
    world.units_mut().get_mut(complex).expect("live complex unit").complex.cloaked = variant as u32;
}

fn farm_doppelganger_any(ask: &EeGfxEffectAsk, world: &ee_sim::World) -> bool {
    let id = ask.head().unit.id();
    let Some(unit) = id.and_then(|id| world.units().get(id)) else { return false };
    let Some(tile) = unit.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)) else { return false };
    ee_sim::units::dm_body::has_tile_image(world, tile, unit)
}

/// Whether the current player's doppelganger of the farm is built (none without one: the free camera, or a player who
/// sees everything).
fn farm_doppelganger(ask: &EeGfxEffectAsk, sim_world: &ee_sim::World) -> Option<bool> {
    let unit = ask.head().unit.id()?;
    read_unit_in(super::records::UnitKey::Id(unit), ee_sim::units::dm_body::remembered_built, sim_world)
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
                    let cx = ee_sim::world::UnitView::from_world_id(world, unit.unit.complex_unit?)?;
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
    let row = crate::preload_media::sound_obj(crate::preload_media::sound_get(id)?)?;
    let sample = row.sample();
    let fields = row.fields();
    let node = ee_audio::sound::managerobj::current()
        .zip(sample)
        .and_then(|(sm, sample)| sm.play_node(sample, fields.volume, 0.0, 1.0, fields.looping));
    Some(node.map(held_by_effect))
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
        let node = play_animation_sound(location, Some(object.handle()), e.head().sound, 0, first, sim_world);
        keep_sound(e, node);
    }
}

// ---- the 2D kinds' answers (EeGfxEffectAnswers2D)

/// The goal a state-0 confirmation shows: the last goal of the unit's goal queue as a location goal (on the tile at
/// the effect: blocked when the unit cannot stand there and its player sees it; forced; a move), else whether its
/// active goal unloads a transport (EEE3DCommandConfirmation::SetUp).
fn confirm_goal(ask: &EeGfxEffectAsk, queue: u32, [tx, ty]: [i32; 2], sim_world: &ee_sim::World) -> EeGfxConfirmGoal {
    let unit = ask.head().unit.handle();
    if unit.is_none() {
        return EeGfxConfirmGoal::NoUnit;
    }
    let selection = read_unit_in(
        super::records::UnitKey::Handle(unit),
        |world, source| {
            let cx = world.units().get(source.unit.complex_unit?)?;
            let queue = cx.owned_goal_queue(queue as usize).expect("live unit goal queue");
            let goal = queue.goals.last().copied().flatten();
            let location = world.goals().get(goal).is_some_and(|g| g.kind == EEUnitGoalKind::kGoalLocation as u8);
            let unloading = cx
                .complex
                .active_goal
                .and_then(|id| world.goals().get(id))
                .is_some_and(|g| g.kind == EEUnitGoalKind::kGoalUnloadTransport as u8);
            Some((cx.key(), location.then_some(goal), unloading))
        },
        sim_world,
    );
    let Some((cx, goal, unloading)) = selection else {
        return EeGfxConfirmGoal::NoUnit;
    };
    if let Some(goal) = goal {
        if !can_stand_on_in(ask.owner, [tx, ty], cx, sim_world)
            && tile(sim_world, tx, ty).is_some_and(|tile| {
                ee_sim::world::UnitView::from_world_handle(sim_world, unit)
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
    let unit = ask.head().unit.handle();
    let (tile_x, tile_y) = with_unit_in(unit, |u| (u.rts.tile_x as i32, u.rts.tile_y as i32), sim_world);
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
        param2: token.graphic(geff).fields().param2,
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
                let damaged = if u.rts.tile_node.is_some() { units.get(outer_part(units, id))? } else { u };
                tick.hit_points = damaged.unit.hit_points;
                let stats = world.upgrade(damaged.unit.stats)?;
                tick.max_hit_points = stats.fields.max_hit_points;
                let model = if damaged.rts.object_kind.value == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT
                    && damaged.complex.is_foundation
                {
                    let class = damaged.unit.unit_class.and_then(|id| world.class(id));
                    ee_sim::units::uu_body::foundation_graphic(world, damaged.rts.player, class)
                } else {
                    stats.links.model
                };
                if damaged.rts.tile_node.is_none() {
                    return Some((model, 0, None));
                }
                let complex = units.get(damaged.unit.complex_unit?)?;
                let owner = (complex.complex.is_cloakable && complex.complex.is_cloaked)
                    .then(|| complex.rts.player.and_then(|id| world.player_key(id)));
                Some((model, complex.complex.animation, owner))
            },
            sim_world,
        )
        .expect("live damaged unit");
        let kind =
            ee_render::gfx::effect_reads::TagKind(token.graphic(token.graphic(geff).linked(0)).fields().tag_point_kind);
        tick.tag_count = ee_render::gfx::effect_reads::Gobj::of(token.session.graphics.active(), model)
            .and_then(|g| g.tag_points(animation as usize, kind))
            .map_or(1, |list| list.len() as u32);
        if let Some(owner) = cloaked_owner {
            let viewer = crate::gamecpp::map::local(sim_world);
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
        let group = player.selected_group_id();
        let epoch = player.tech_tree_in(world).map_or(0, |t| t.current_epoch());
        ee_render::gfx::goal_markers::MarkerSelection {
            player: index,
            group,
            facts: EeGfxGoalPlayer {
                late_epoch: world.tech().era(epoch as i32) >= Some(ee_data::era::Era::AtomicWw2),
                shift_mode: player.player().fields.shift_mode,
                unit_count: group.and_then(|id| world.group_len(id)).unwrap_or(0) as u32,
            },
        }
    }

    fn unit(&self, group: ee_sim::ids::GroupId, index: u32, world: &ee_sim::World) -> EeGfxGoalUnit {
        let unit = selected_unit(world, group, index);
        let class = &world.class(unit.unit.unit_class.expect("marker class id")).expect("live marker class").fields;
        let on_tile = unit.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
        EeGfxGoalUnit {
            category: class.category,
            unit_type: class.unit_type as u32,
            air_traffic_type: class.air_traffic_type as i32,
            on_tile,
            held: unit.complex.container.is_some(),
            queue_count: if unit.rts.object_kind.value == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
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
    unit.complex.citizen_build_queue.iter().flatten().filter_map(|&id| {
        let site = world.units().get(id)?;
        if !site.rts.is_valid || site.rts.is_queued_for_delete {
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
            let at = if segment.on_tile { unit } else { world.units().get(unit.complex.container?)? };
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
    let outer = if unit.rts.tile_node.is_some() { outer_part(units, target) } else { target };
    let part = units.get(outer)?;
    if let Some(class) = part
        .unit
        .unit_class
        .and_then(|id| world.class(id))
        .filter(|class| ee_sim::units::cls_dispatch::is_land_building(class.fields.category))
    {
        if part.rts.tile_node.is_some() {
            let at = &units.get(part.unit.complex_unit?)?.physical_model.location;
            to.x = at.x();
            to.y = at.y();
        }
        let size = class.fields.tile_size as f32;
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
    let node = node_of(node);
    if let Some(sm) = ee_audio::sound::managerobj::current() {
        sm.stop_node(node, false);
    }
    node.dereference();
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
        Silhouette::ComplexUnit(unit) => {
            ee_sim::world::UnitView::from_world_handle(world, unit).and_then(|u| u.complex_key_in(world))
        }
        Silhouette::Unit(unit) => Some(unit),
    };
    let viewer = view.current_player_index();
    tile.as_tile()
        .key()
        .zip(source)
        .is_some_and(|(tile, unit)| ee_sim::units::dm_body::has_doppelganger_of(world, tile, unit, viewer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_render::gfx::effect_kinds::EffectKind;

    #[test]
    fn queued_builds_extend_only_the_primary_path_and_skip_dead_sites() {
        use ee_render::gfx::goal_markers::GoalQueries;
        use ee_sim::units::{goals::EeUnitsGoalQueue, location::EeUnitsLocationGoal};
        let mut world = ee_sim::World::new();
        let class_id = ee_sim::ids::ClassId::new(1);
        let mut class = ee_sim::world::UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
        class.fields.tile_size = 2;
        world.unit_classes_mut().insert(class_id, class);
        let [first, dead, last] = [6., 8., 10.].map(|x| {
            let mut site = Box::new(ee_sim::world::Unit::new(true));
            site.rts.is_valid = true;
            site.unit.unit_class = Some(class_id);
            set_position(&mut site.physical_model.location, x, 5., 0.);
            world.units_mut().insert(site, false).0
        });
        world.units_mut().get_mut(dead).unwrap().rts.is_valid = false;
        let active = world.goals_mut().alloc(1, false, 0);
        world.goals_mut().set_kind_state(
            active,
            ee_sim::world::GoalKind::Location(EeUnitsLocationGoal { location: [3., 4., 0.], ..Default::default() }),
        );
        let mut worker = Box::new(ee_sim::world::Unit::new(true));
        set_position(&mut worker.physical_model.location, 1., 2., 0.);
        worker.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { goals: vec![Some(active)], ..Default::default() }));
        worker.push_owned_goal_queue(Box::default());
        worker.complex.citizen_build_queue = vec![Some(first), None, Some(dead), Some(last)];
        let (key, handle) = world.units_mut().insert(worker, false);
        let group = world.groups_mut().alloc(ee_sim::world::Group { units: vec![handle], ..Default::default() });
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
        assert_eq!(worker.complex.citizen_build_queue.len(), 4);
        worker.owned_goal_queue_mut(0).unwrap().goals.clear();
        world.units_mut().get_mut(first).unwrap().rts.is_queued_for_delete = true;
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
            class.fields.unit_type = index as u32;
            world.unit_classes_mut().insert(key, class);
            let mut unit = Box::new(ee_sim::world::Unit::new(true));
            unit.unit.unit_class = Some(key);
            world.units_mut().insert(unit, false).1
        });
        let group = world
            .groups_mut()
            .alloc(ee_sim::world::Group { units: units.map(|unit| unit).to_vec(), ..Default::default() });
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
            class.fields.category = EEUnitCategory::kUnitCategoryGate;
            world.unit_classes_mut().insert(id, class);
            let links = [1, 2, 3, 4, 5].map(|x| {
                let mut unit = Box::new(ee_sim::world::Unit::new(true));
                unit.rts.object_kind.value = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                unit.unit.unit_class = Some(id);
                set_position(&mut unit.physical_model.location, x as f32, 8., 2.);
                world.units_mut().insert(unit, false)
            });
            for pair in links.windows(2) {
                world.units_mut().get_mut(pair[0].0).unwrap().complex.next_part = Some(pair[1].0);
                world.units_mut().get_mut(pair[1].0).unwrap().complex.previous_part = Some(pair[0].0);
            }
            world.units_mut().get_mut(links[1].0).unwrap().unit.complex_unit = Some(links[0].0);
            links[1].1
        });
        assert_eq!(
            owner.update(|sim_world| gate_posts(Some(source), sim_world)),
            Some((Ge3DPoint::new(4., 8., 2.), Ge3DPoint::new(5., 8., 2.)))
        );
    }

    /// An emitter's sound once read the head while an earlier read still held it, and the game stopped.
    #[test]
    fn an_emitters_sound_steps_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(0x3a));
    }

    #[test]
    fn an_impact_steps_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(6));
    }

    #[test]
    fn rains_sounds_step_through_the_games_answers() {
        step_through_the_games_answers(EffectKind(0x2a));
    }

    fn step_through_the_games_answers(kind: EffectKind) {
        use crate::gamecpp::fx_world;
        with_an_effect(kind, |cell, made, world| {
            let manager = fx_world::current(cell, world).unwrap();
            for _ in 0..2 {
                let tick = fx_world::with_display(world.effect_tick(), world);
                crate::sim_world::WorldScope::outputs(world).apply(|scope| manager.update(scope.token(), tick, world));
            }
            assert!(manager.find(made).is_some());
        });
    }

    /// A game loaded over one that is played: both managers are there until the new one is installed. An effect of the
    /// old one that a storm still holds goes when the storm lets go of it.
    #[test]
    fn a_loaded_games_manager_takes_the_place_of_the_played_ones() {
        use crate::gamecpp::fx_world;
        with_an_effect(EffectKind(6), |cell, made, world| {
            let session = cell.shared();
            let played = world.world_record.effect_manager.unwrap();
            let staged = fx_world::new_manager(cell, &session);
            let current = fx_world::current(cell, world).unwrap();
            let held = current.visual(made).expect("the old game's effect");
            held.get().reference();
            assert!(fx_world::manager(cell, staged).unwrap().find(made).is_none());
            drop(current);
            fx_world::install_manager(cell, Some(staged), world);
            assert!(fx_world::manager(cell, played).is_none());
            assert_eq!(world.world_record.effect_manager, Some(staged));
            assert!(fx_world::current(cell, world).is_some());
            assert!(held.get().is_live(), "the storm's reference");
            held.get().release(world);
            assert!(!held.get().is_live());
            fx_world::install_manager(cell, None, world);
            assert!(fx_world::manager(cell, staged).is_none());
        });
    }

    /// `test` of a game with the game's own answers and one effect, of a kind that needs no unit.
    fn with_an_effect(
        kind: EffectKind,
        test: impl FnOnce(&'static crate::sim_world::WorldCell, u32, &mut ee_sim::World),
    ) {
        use crate::gamecpp::fx_world::{self, EffectSite};
        use ee_data::tables::EeDataGraphicEffectFields;
        use ee_render::gfx::gobj_media::{GraphicMedia, GraphicMediaLoader, LoadedGraphic};
        use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicRow, GraphicTable};
        use ee_sim::world::{game_hooks::GameSession, view::PublishedWorld};

        struct NoFiles;
        impl GraphicMediaLoader for NoFiles {
            fn want(&self, _: std::sync::Arc<GraphicRow>) {}
            fn load(&self, _: &GraphicRow) -> LoadedGraphic {
                LoadedGraphic::default()
            }
            fn unload(&self, _: &GraphicRow, _: LoadedGraphic) {}
        }
        let cell: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let session = cell.shared();
        let owner: &dyn GameWorld = cell;
        owner.update(|world| {
            let mut table = GraphicTable::default();
            let mut row = GraphicDefinition::default();
            row.fields.media_index = 1;
            let media = GraphicMedia::new(std::sync::Arc::new(NoFiles));
            let object = table.push_with_media(row, Default::default(), Some(Box::new(media)));
            world.install_graphics(table);
            let mut map = Box::new(ee_sim::world::Map::new(1.0));
            map.rts.size = 4;
            map.terrain.create_flat_mesh(2, 2); // the ground that the rain falls on
            let map = world.install_map(map);
            let player = world.register_unplaced_player(Box::new(ee_sim::world::Player::new()));
            world.install_player_from_handle(ee_sim::ids::PlayerId::new(1).unwrap(), player);
            let mut rts = ee_sim::records::EeRtsWorldFields { map: Some(map), num_players: 2, ..Default::default() };
            rts.players[1] = Some(player);
            let fields = ee_sim::records::EeWorldFields { current_player: 1, ..Default::default() };
            GameSession::publish(
                world,
                PublishedWorld::standalone(rts, fields, Default::default(), Default::default()),
            );
            let manager = fx_world::new_manager(cell, &session);
            world.world_record.effect_manager = Some(manager);
            let fields = EeDataGraphicEffectFields { kind: kind.0, duration: 5000, ..Default::default() };
            let graphic = Some(session.graphic_effects.fixture(fields, object));
            let at = Ge3DPoint::new(1.5, 1.5, 0.0);
            let site = if kind == EffectKind(0x2a) { EffectSite::Weather(&[[1, 1]]) } else { EffectSite::Placed(at) };
            let made = fx_world::create(cell, graphic, site, world).expect("an effect");
            test(cell, made, world);
        });
    }
}

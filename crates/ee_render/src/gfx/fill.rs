//! The render fill over the world's views (`EERenderObject.cpp`'s `FillObjectFields` and `FillUnitFields`, the object
//! plan's Lane R): every read and field write of a filled entry, in the C++'s order, through `ee_sim::world`'s views;
//! what is not a view (the terrain mesh, the graphic objects, the physical model, virtual class members, the render
//! lists' vectors and names) through [`FillHost`]. The C++ keeps the calls into other objects (the media, the ambient
//! counters, the picker, the texture maps) around these functions (docs/progress/obj-lane-r.md).

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um;
use ee_sim::ids::UnitId;
use ee_sim::world::{ClassView, MapView, PlayerView, StatsView, TileView, UnitView};
use ee_sim::World;

use crate::gfx::capture::{object_place, object_scale, sway_fraction};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::rfil::EeGfxListUnit;
use crate::gfx::walk::{owned_food, waypoint_tint, EeGfxUnitFacts};

const EE_GFX_FILL_RESOURCE_FOOD: u64 = 2;
const EE_GFX_FILL_TECH_NONE: i32 = 100000;
const EE_GFX_FILL_CATEGORY_GATE: u64 = 0x19;
const EE_GFX_FILL_GOAL_ATTACK_UNIT: u8 = 2;
const EE_GFX_FILL_GOAL_ATTACK_GROUND: u8 = 3;
const EE_GFX_FILL_GOAL_CAST_CALAMITY: u8 = 11;
const EE_GFX_FILL_TYPE_PRIEST_TOWER: u64 = 0x2f0;
const EE_GFX_FILL_TYPE_SPACE_TURRET: u64 = 0x302;
const EE_GFX_FILL_TYPE_ORBITAL_SPACE_STATION: u64 = 0x31f;
const EE_GFX_FILL_TYPE_WAYPOINT: u64 = 0x104;
const EE_GFX_FILL_TYPE_PATH_POINT: u64 = 0xdf;
const EE_GFX_FILL_ACTION_DEAD: u32 = 6003;

/// `EERenderShadow` (ee/EERenderLists.h), field for field (the C++ static_asserts every offset).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxFillObject {
    pub location: [f32; 3],
    /// `EEGraphicObject*` (the C++ sets it before the fill)
    pub object: u64,
    pub model_scale: f32,
    pub selection_size: f32,
    pub scale: f32,
    pub f1c: f32,
    pub health: f32,
    pub opacity: f32,
    pub fraction: f32,
    pub model_index: u32,
    pub current_frame: u32,
    pub next_frame: u32,
    pub is_fogged: bool,
    pub gap: [u8; 3],
}

/// `EERenderUnit`'s head (ee/EERenderLists.h): every member but the vectors and the name, which follow it (the C++
/// static_asserts every offset).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxFillUnit {
    pub transformation: GeTransformation,
    pub player_color: [f32; 3],
    pub tint_color: [f32; 3],
    /// `EEUnitClass*`, `EEGraphicObject*` twice (the C++ sets `source` before the fill)
    pub info: u64,
    pub source: u64,
    pub source2: u64,
    pub scale: f32,
    pub selection_size: f32,
    pub shadow_scale: f32,
    pub ff4: f32,
    pub ground_z: f32,
    pub opacity: f32,
    pub health: f32,
    pub fraction: f32,
    pub sub_model_offset_scale: f32,
    pub fog_scale: f32,
    pub category: i32,
    pub unit_class_index: u32,
    pub l118: i32,
    pub command_type: i32,
    pub current_research: i32,
    pub animation: i32,
    pub grid_size: i32,
    pub current_frame: u32,
    pub next_frame: u32,
    pub l134: i32,
    pub unit_id: u32,
    pub player_id: i32,
    pub area_effect_strength: u32,
    pub can_place: bool,
    pub is_fogged: bool,
    pub is_tinted: bool,
    pub has_sub_model_offset: bool,
    pub second_full_opacity: bool,
}

/// The frame's values the fill reads (`EERenderFrameInfo` and the render globals).
#[derive(Clone, Debug)]
pub struct EeGfxFillFrame {
    /// `EERenderFrameInfo::mYaw`
    pub yaw: f32,
    /// `gFreeCamera`
    pub free_camera: bool,
    /// the objects' sway clock (`sSwayClock`)
    pub sway_clock: u32,
    /// the current player (`gWorld.GetCurrentPlayer()`), the world player (`gWorld.mPlayers[0]`) and the map
    pub player: u64,
    pub world_player: u64,
    pub map: u64,
    /// `gU4E9230`: the rectangle's picked unit ids
    pub picked: Vec<u32>,
    /// `EERenderFrameInfo::mPickedUnit` (the unit under the pointer, 0: none)
    pub pointed: u64,
    /// `gMusicFollowsBattle`, `gCollisionSphereMode`
    pub music_follows_battle: bool,
    pub collision_spheres: bool,
    /// `gRenderEnvironment.mSeaLevel`, `gSpaceTurretHeight`, `gSpaceStationHeight`
    pub sea_level: f32,
    pub space_turret_height: f32,
    pub space_station_height: f32,
}

/// `FillUnitFields`' answers from the frame: the fighting count it adds to and whether the priest tower's circle is
/// drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxFillUnitResult {
    pub fighting: f32,
    pub circle: bool,
}

/// What the fill asks of the C++ that is not a view.
pub trait FillHost {
    /// `theMap->mTerrainMesh.GetMeshZ(x, y)`
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
    /// `inObject->mModels[inIndex]->GetFrameCount()` of an `EEGraphicObject*`
    fn model_frames(&mut self, object: u64, index: u64) -> u64;
    /// `GetIsWaterTile(x, y)`, `GetIsValidTile(x, y)` of the mesh
    fn water_tile(&mut self, x: i32, y: i32) -> bool;
    fn valid_tile(&mut self, x: i32, y: i32) -> bool;
    /// `theMap->GetGroundPoint(point)`'s z
    fn ground_z(&mut self, point: [f32; 3]) -> f32;
    /// a complex unit's `mPhysicalModel.GetScale()` and `GetFrame()`
    fn physical_scale(&mut self, unit: UnitId) -> f32;
    fn physical_frame(&mut self, unit: UnitId) -> u32;
    /// a complex unit's `mColor`
    fn tint(&mut self, unit: UnitId) -> EeGfxColor;
    /// the gate class's `IsSidePart(unit)`, the class's `IsLandBuilding()`, `GroundLocation(point)`
    fn side_part(&mut self, unit: UnitId) -> bool;
    fn land_building(&mut self, class: u64) -> bool;
    fn ground_location(&mut self, class: u64, point: [f32; 3]) -> [f32; 3];
    /// the current player's `mSelectedGroup->Contains(unit)`
    fn group_contains(&mut self, player: u64, unit: UnitId) -> bool;
    /// the turning parts' angles and models of the render unit from the complex unit (not a foundation)
    fn parts(&mut self, out: &mut EeGfxListUnit, unit: UnitId);
    /// the complex unit's stats' name
    fn stats_name(&mut self, unit: UnitId) -> Vec<u8>;
    /// the render lists: a selected unit, the pointed-at unit; the debug label's unit and its owner's name
    fn select(&mut self, out: &EeGfxListUnit);
    fn point_at(&mut self, out: &EeGfxListUnit);
    fn label(&mut self, out: &EeGfxListUnit, player: u64);
    /// the strength of the first morale area effect on the complex unit (none: no such effect)
    fn morale(&mut self, unit: UnitId) -> Option<u32>;
    /// the scaffolding's model: `gWorld.mPlayers[player]->GetUpgrade(class->mScaffoldingClass's type)->mModel`, 0
    /// without a scaffolding class
    fn scaffolding(&mut self, player: i32, class: u64) -> u64;
    /// `gWorld.GetUnit(id)` (none: no such unit)
    fn unit(&mut self, world: &World, id: i32) -> Option<u64>;
    /// the carrier's `FindWaypointAtTile(x, y)`: the waypoint's location (none: no waypoint there)
    fn waypoint(&mut self, world: &World, carrier: u64, x: i32, y: i32) -> Option<[f32; 3]>;
}

/// `GetTileHasTree`: whether a unit on the tile (none off the map) is of a tree class.
pub fn tile_has_tree(world: &World, tile: Option<TileView<'_>>) -> bool {
    let mut result = false;
    if let Some(tile) = tile {
        for unit in tile.units_in(world) {
            if result {
                break;
            }
            // a node of no unit: the C++ would read through NULL; the game's nodes always hold a unit
            result = unit.and_then(|u| u.class_in(world)).is_some_and(|c| c.tree());
        }
    }
    result
}

fn picked(frame: &EeGfxFillFrame, id: u32) -> bool {
    frame.picked.contains(&id)
}

fn tile_size(class: ClassView<'_>) -> i32 {
    class.tile_size() as _
}

fn max_hit_points(stats: StatsView<'_>) -> i32 {
    stats.max_hit_points() as _
}

fn stats_power(stats: StatsView<'_>) -> i32 {
    stats.power() as _
}

/// `(float)a / b` of two C++ longs (the division in float)
fn ratio(a: i32, b: i32) -> f32 {
    a as f32 / b as f32
}

/// `FillObjectFields`: a map object's entry (its place in its tiles, its health, size jitter, shadow, selection ring
/// and sway) and the picker's transformation; returns whether the object is selected (the viewed unit, or in the free
/// camera an editor-selected or rectangle-picked one). `out.object` is set.
pub fn fill_object_fields<H: FillHost>(
    world: &World,
    unit: UnitView<'_>,
    out: &mut EeGfxFillObject,
    frame: &EeGfxFillFrame,
    transformation: &mut GeTransformation,
    host: &mut H,
) -> bool {
    let mut selected = false;
    let player = PlayerView::from_world_handle(world, frame.player).expect("a current player");
    let map = MapView::from_world_handle(world, frame.map).expect("a map");
    let id = unit.id();
    let class = unit.class_in(world).expect("a unit's class");
    let size = tile_size(class);
    let stats = unit.stats().expect("a unit's stats");
    let (tile_x, tile_y) = unit.tile_xy();
    let (x, y) = object_place(id as i32, size, tile_x as i32, tile_y as i32);
    out.location[0] = x;
    out.location[1] = y;
    out.location[2] = host.mesh_z(out.location[0], out.location[1]);
    transformation.set_orientation(RotationOrder::Ypr, frame.yaw, 0.0, 0.0);
    transformation.m[0][3] = out.location[0];
    transformation.m[1][3] = out.location[1];
    transformation.m[2][3] = out.location[2];
    transformation.m[3] = [0.0, 0.0, 0.0, 1.0];
    out.health = ratio(unit.hit_points() as i32, max_hit_points(stats));
    out.is_fogged = false;
    out.model_scale = stats.scale();
    out.model_scale *= object_scale(id as i32);
    if !tile_has_tree(world, map.tile(tile_x - 1, tile_y - 1))
        || !tile_has_tree(world, map.tile(tile_x + 1, tile_y + 1))
    {
        out.scale = class.unit_class().fields.mShadowScale;
        out.f1c = class.unit_class().fields.mL170;
    } else {
        out.scale = 0.0;
        out.f1c = 0.0;
    }
    let editor_selected = unit.rts_fields().mIsEditorSelected;
    if unit.handle() == player.viewed_unit_handle() || frame.free_camera && (editor_selected || picked(frame, id)) {
        out.selection_size = class.unit_class().fields.mSelectionSize;
        selected = true;
    }
    out.model_index = 0;
    out.current_frame = 0;
    out.next_frame = out.current_frame;
    if host.model_frames(out.object, out.model_index as u64) > 1 {
        out.current_frame += 1;
        out.fraction = sway_fraction(frame.sway_clock, id as i32);
    } else {
        out.fraction = 0.0;
    }
    selected
}

/// The complex unit's cargo's bars, the unit's own bar and its power's (a selected or pointed-at complex unit).
fn bars(world: &World, unit: UnitView<'_>, complex: UnitView<'_>, current: PlayerView<'_>, out: &mut EeGfxListUnit) {
    let owner = complex.player_in(world).expect("a unit's owner");
    let cargo = complex.cargo_len();
    if cargo > 0 && (owner.handle() == current.handle() || owner.enemy(current.id() as usize) == 0) {
        out.health_bars.resize(cargo + 1, 0.0);
        for j in 0..cargo {
            let c = complex.cargo_in(world, j).expect("a cargo unit");
            let max = max_hit_points(c.stats().expect("a cargo unit's stats"));
            out.health_bars[j + 1] = ratio(c.hit_points() as i32, max);
        }
    }
    let stats = unit.stats().expect("a unit's stats");
    out.health_bars[0] = ratio(unit.hit_points() as i32, max_hit_points(stats));
    let power = stats_power(stats);
    out.head.health = if power == 0 { -1.0 } else { ratio(complex.power() as i32, power) };
}

/// `FillUnitFields`: a unit's render entry (its class's fields, owner and fog; a complex unit's scale, tint, gate
/// offset, turning parts, bars, name, frames, orientation, command, morale ring, scaffolding and build height; a
/// placed object's place on its footprint or its carrier's waypoint) and its ground height. `out.source` is set. The
/// result's `circle`: the priest tower's range circle is drawn; `fighting`: what it adds to the frame's count.
pub fn fill_unit_fields<H: FillHost>(
    world: &World,
    unit: UnitView<'_>,
    out: &mut EeGfxListUnit,
    frame: &EeGfxFillFrame,
    host: &mut H,
) -> EeGfxFillUnitResult {
    let mut result = EeGfxFillUnitResult::default();
    let current = PlayerView::from_world_handle(world, frame.player).expect("a current player");
    let tile = unit.tile_in(world);
    let complex = unit.complex_unit_in(world);
    let class = unit.class_in(world).expect("a unit's class");
    let stats = unit.stats().expect("a unit's stats");
    let owner = unit.player_in(world).expect("a unit's owner");
    let (tile_x, tile_y) = unit.tile_xy();
    let category = class.category();
    let food = unit.resource_type() == EE_GFX_FILL_RESOURCE_FOOD && unit.resource_amount() > 0;
    let fogged = owned_food(food, complex.is_some(), category as u32 as i32, owner.id() as i32);
    out.head.info = class.handle();
    out.head.grid_size = tile_size(class);
    out.head.player_color = owner.color();
    out.head.category = category as i32;
    out.head.unit_class_index = class.unit_type() as u32;
    out.head.l118 = class.family() as i32;
    let alive = unit.hit_points() > 0;
    let class_fields = &class.unit_class().fields;
    out.head.shadow_scale = if alive { class_fields.mShadowScale } else { 0.0 };
    out.head.ff4 = if alive { class_fields.mL170 } else { 0.0 };
    out.head.selection_size = class_fields.mSelectionSize;
    out.head.player_id = owner.id() as i32;
    out.head.current_research = EE_GFX_FILL_TECH_NONE;
    out.head.unit_id = unit.id();
    out.head.source2 = 0;
    out.head.is_tinted = false;
    out.head.has_sub_model_offset = false;
    out.set_name(&[]);
    out.head.area_effect_strength = 0;
    if !frame.free_camera && fogged {
        let tile = tile.expect("a unit's tile");
        out.head.is_fogged = !(tile.visibility(current.id() as usize) > 1 || current.sees_all());
    } else {
        out.head.is_fogged = false;
    }
    let editor_selected = unit.rts_fields().mIsEditorSelected;
    if let Some(c) = complex {
        let ch = c.unit_id().expect("a complex unit's id");
        let c_class = c.class_in(world).expect("a unit's class");
        let cf = c.complex_fields();
        out.head.scale = host.physical_scale(ch);
        out.head.is_tinted = cf.mIsTinted;
        if out.head.is_tinted {
            let tint = host.tint(ch);
            out.head.tint_color = [tint.red, tint.green, tint.blue];
            out.head.fog_scale = 0.6;
        }
        if c_class.category() == EE_GFX_FILL_CATEGORY_GATE && c.hit_points() > 0 && host.side_part(ch) {
            out.head.sub_model_offset_scale = cf.mOpenFraction;
            out.head.has_sub_model_offset = true;
        }
        if frame.music_follows_battle
            && c.hit_points() != 0
            && c.active_goal_in(world).is_some_and(|(kind, _)| {
                kind == EE_GFX_FILL_GOAL_ATTACK_UNIT
                    || kind == EE_GFX_FILL_GOAL_ATTACK_GROUND
                    || kind == EE_GFX_FILL_GOAL_CAST_CALAMITY
            })
        {
            result.fighting += 1.0;
        }
        if c_class.unit_type() == EE_GFX_FILL_TYPE_PRIEST_TOWER
            && c.is_built()
            && host.group_contains(current.handle(), ch)
        {
            result.circle = true;
        }
        let foundation = cf.mIsFoundation;
        if !foundation {
            host.parts(out, ch);
        }
        let selected = (!frame.free_camera
            && (host.group_contains(current.handle(), ch) || current.selected_viewed_unit_handle() == unit.handle()))
            || (frame.free_camera && editor_selected)
            || picked(frame, unit.id());
        if selected {
            if !host.land_building(class.handle()) || unit.hit_points() != 0 {
                out.head.selection_size = class_fields.mSelectionSize;
                bars(world, unit, c, current, out);
                host.select(out);
            }
        } else if frame.pointed == unit.handle() {
            out.set_name(&host.stats_name(ch));
            bars(world, unit, c, current, out);
            host.point_at(out);
            let gaia = frame.world_player;
            if owner.handle() != gaia && owner.handle() != current.handle() {
                host.label(out, owner.handle());
            }
        } else if frame.collision_spheres {
            out.set_name(&host.stats_name(ch));
        }
        let research = cf.mCurrentResearch;
        let production = cf.mProductionTime;
        if research != EE_GFX_FILL_TECH_NONE && production > 0 {
            out.head.current_research = research;
        }
        if !foundation {
            out.head.current_frame = host.physical_frame(ch);
            out.head.next_frame = cf.mNextFrame as u32;
            out.head.fraction = cf.mAnimationFraction;
        } else {
            out.head.current_frame = 0;
            out.head.next_frame = 0;
            out.head.fraction = 0.0;
        }
        out.head.transformation = GeTransformation { m: c.transform() };
        if c_class.unit_class().fields.mFacesCamera {
            // Apply(up (0, 1, 0)): the vector's z, as GETransformation::Apply sums it
            let m = &out.head.transformation.m;
            let forward_z = 0.0 * m[2][0] + 0.0 * m[2][2] + 1.0 * m[2][1];
            out.head.transformation.set_orientation(
                RotationOrder::Ypr,
                frame.yaw,
                um::um_arccos(-forward_z) - 1.5707964,
                0.0,
            );
        }
        out.head.command_type = c.command_type() as i32;
        out.head.animation = cf.mAnimation as i32;
        if unit.hit_points() > 0 {
            if let Some(strength) = host.morale(ch) {
                out.head.area_effect_strength = strength;
            }
        }
        if !c.is_built() && !foundation {
            out.head.source2 = host.scaffolding(out.head.player_id, out.head.info);
            let z = out.head.transformation.m[2][3];
            out.head.transformation.m[2][3] = 0.0;
            out.head.transformation.scale(1.0, 1.0, ratio(unit.hit_points() as i32, max_hit_points(stats)));
            out.head.transformation.m[2][3] = z;
        } else if foundation {
            if c_class.unit_type() == EE_GFX_FILL_TYPE_SPACE_TURRET {
                out.head.transformation.m[2][3] -= frame.space_turret_height;
            } else if c_class.unit_type() == EE_GFX_FILL_TYPE_ORBITAL_SPACE_STATION {
                out.head.transformation.m[2][3] -= frame.space_station_height;
            }
        }
    } else {
        out.head.scale = stats.scale();
        if unit.handle() == current.selected_viewed_unit_handle()
            || (frame.free_camera && editor_selected)
            || picked(frame, unit.id())
        {
            out.head.health = -1.0;
            out.health_bars.clear();
            host.select(out);
        }
        let mut point = [
            out.head.grid_size as f32 * 0.5 + tile_x as i32 as f32,
            out.head.grid_size as f32 * 0.5 + tile_y as i32 as f32,
            0.0,
        ];
        point[2] = host.mesh_z(point[0], point[1]);
        let path_marker =
            class.unit_type() == EE_GFX_FILL_TYPE_WAYPOINT || class.unit_type() == EE_GFX_FILL_TYPE_PATH_POINT;
        let carrier_id = unit.hit_points() as i32;
        let carrier = if path_marker { host.unit(world, carrier_id) } else { None };
        if let Some(carrier) = carrier {
            let carrier = UnitView::from_world_handle(world, carrier).and_then(|u| u.complex_unit_in(world));
            if let Some(carrier) = carrier {
                if let Some(waypoint) = host.waypoint(world, carrier.handle(), tile_x as i32, tile_y as i32) {
                    point = waypoint;
                    if host.valid_tile(um_floor(point[0]), um_floor(point[1])) {
                        point[2] = host.mesh_z(point[0], point[1]);
                    }
                    let tint = waypoint_tint(carrier.id() as i32);
                    out.head.tint_color = [tint.red, tint.green, tint.blue];
                }
            }
        }
        point = host.ground_location(class.handle(), point);
        if path_marker && tile.expect("a unit's tile").height() < frame.sea_level {
            point[2] = frame.sea_level;
        }
        let faces = class_fields.mFacesCamera;
        out.head.transformation.set_orientation(RotationOrder::Ypr, if faces { frame.yaw } else { 0.0 }, 0.0, 0.0);
        out.head.transformation.m[0][3] = point[0];
        out.head.transformation.m[1][3] = point[1];
        out.head.transformation.m[2][3] = point[2];
        out.head.current_frame = 0;
        out.head.next_frame = 0;
        out.head.fraction = 0.0;
        out.head.command_type = 0;
        out.head.animation = 0;
    }
    let m = out.head.transformation.m;
    if host.water_tile(tile_x as i32, tile_y as i32) && m[2][3] >= 0.0 {
        out.head.ground_z = 0.0;
    } else {
        out.head.ground_z = host.ground_z([m[0][3], m[1][3], m[2][3]]);
    }
    result
}

/// `UMFloor`: rounded to nearest (as fld/fistp), then down when above.
fn um_floor(value: f32) -> i32 {
    let mut r = value.round_ties_even() as i32;
    if r as f32 > value {
        r -= 1;
    }
    r
}

/// `IsUnitDrawn`'s facts of a unit on a tile of the walk (walk.rs `unit_drawn` decides over them): its class's,
/// stats' and owner's, the tile's sight by the current player, the complex unit's command, class and foundation.
pub fn unit_drawn_facts(
    world: &World,
    unit: UnitView<'_>,
    tile: TileView<'_>,
    current: PlayerView<'_>,
    free_camera: bool,
    unit_count: u32,
    object_count: u32,
) -> EeGfxUnitFacts {
    let complex = unit.complex_unit_in(world);
    let class = unit.class_in(world).expect("a unit's class");
    let owner = unit.player_in(world).expect("a unit's owner");
    let (tile_x, tile_y) = unit.tile_xy();
    let mut f = EeGfxUnitFacts {
        food: unit.resource_type() == EE_GFX_FILL_RESOURCE_FOOD && unit.resource_amount() > 0,
        has_complex: complex.is_some(),
        category: class.category() as u32 as i32,
        owner_id: owner.id() as i32,
        seen: tile.visibility(current.id() as usize) > 1 || current.sees_all(),
        free_camera,
        scale: unit.stats().expect("a unit's stats").scale(),
        is_tree: class.tree(),
        unit_type: class.unit_type() as u32 as i32,
        unit_count,
        object_count,
        tile_size: tile_size(class),
        mine: owner.handle() == current.handle(),
        // EEUnit::Fn27C0B4: the original's ICF-folded `return false`
        marker_shown: false,
        path_marker: class.unit_type() == EE_GFX_FILL_TYPE_WAYPOINT || class.unit_type() == EE_GFX_FILL_TYPE_PATH_POINT,
        id: unit.id() as i32,
        tile_x: tile_x as i32,
        tile_y: tile_y as i32,
        ..EeGfxUnitFacts::default()
    };
    if let Some(c) = complex {
        let c_class = c.class_in(world).expect("a unit's class");
        f.dead = c.command_handle() != 0 && c.command_type() == EE_GFX_FILL_ACTION_DEAD;
        f.complex_gate = c_class.category() == EE_GFX_FILL_CATEGORY_GATE;
        f.complex_path_point = c_class.unit_type() == EE_GFX_FILL_TYPE_PATH_POINT;
        f.complex_flare = c_class.unit_class().fields.mIsFlare;
        f.foundation = c.complex_fields().mIsFoundation;
    }
    f
}

/// `GetUnitOpacity`'s calls that are not views.
pub trait OpacityHost {
    /// the unit's `GetModel()->mModels[index]`: its centre point and its bounding radius at `frame`
    fn model_center(&mut self, unit: UnitId, index: u32, sim_world: &ee_sim::World) -> ee_base::math::types::Ge3DPoint;
    fn model_radius(&mut self, unit: UnitId, index: u32, frame: u32, sim_world: &ee_sim::World) -> f32;
    /// The mesh's height.
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
}

/// `GETransformation::Apply(point)` (the C++ inline's sums in its order)
fn apply_point(m: &[[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    [
        p[2] * m[0][2] + p[1] * m[0][1] + p[0] * m[0][0] + m[0][3],
        p[0] * m[1][0] + p[2] * m[1][2] + p[1] * m[1][1] + m[1][3],
        p[0] * m[2][0] + p[2] * m[2][2] + p[1] * m[2][1] + m[2][3],
    ]
}

fn point3(p: ee_base::math::types::Ge3DPoint) -> [f32; 3] {
    [p.x, p.y, p.z]
}

const EE_GFX_FILL_HIDDEN_MOVED: u8 = 0x10;
const EE_GFX_FILL_SEE_THROUGH: f32 = 0.35;

/// Snapshot of the unit fields read by [`unit_opacity_from_facts`] under `&World` so the `World` borrow ends before
/// host callbacks run.
pub struct EeGfxUnitOpacityFacts {
    unit: UnitId,
    land_building: bool,
    translucent: bool,
    complex: Option<(ee_sim::units::uu_cloak::Appearance, u32, super::effect_reads::Physical)>,
    tile_xy: (i64, i64),
    stats_scale: f32,
}

impl EeGfxUnitOpacityFacts {
    pub fn of(world: &World, unit: &ee_sim::world::Unit, show_hidden: i32, stats_scale: f32) -> Self {
        let class = unit.unit.mUnitClass.and_then(|id| world.class(id)).expect("a unit's class");
        let obstacle = class.fields.mIsObstacle;
        let unit_handle = unit.as_handle();
        let translucent = match show_hidden {
            1 => {
                let flags = unit.hidden_flags.load(std::sync::atomic::Ordering::Relaxed);
                (obstacle || flags & EE_GFX_FILL_HIDDEN_MOVED == EE_GFX_FILL_HIDDEN_MOVED)
                    && ee_sim::units::hidden::update_hidden_in(world, unit_handle)
            }
            2 => obstacle,
            _ => false,
        };
        let complex = unit.unit.mComplexUnit.and_then(|id| UnitView::from_world_id(world, id)).map(|cx| {
            let appearance = ee_sim::units::uu_cloak::Appearance::read(world, cx, translucent);
            (appearance, cx.complex_fields().mAnimation, super::effect_reads::physical(&cx))
        });
        Self {
            unit: world.unit_id_of_handle(unit_handle).expect("a live unit"),
            land_building: ee_sim::units::cls_dispatch::is_land_building(class.fields.mCategory as usize),
            translucent,
            complex,
            tile_xy: (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY)),
            stats_scale,
        }
    }
}

/// A unit's opacity this frame and whether it is drawn translucent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitOpacity {
    pub opacity: f32,
    pub translucent: bool,
}

/// `GetUnitOpacity`: a unit's opacity this frame (the see-through modes, its own fade, a land building fading in
/// front of the near clipping plane) and whether it is drawn translucent.
pub fn unit_opacity_from_facts(
    facts: &EeGfxUnitOpacityFacts,
    free_camera: impl FnOnce() -> bool,
    in_cinematic: bool,
    orthographic: bool,
    viewport: &crate::ge::viewport::GeViewport,
    host: &mut impl OpacityHost,
    sim_world: &ee_sim::World,
) -> UnitOpacity {
    let mut result = facts.translucent;
    let mut opacity = if result { EE_GFX_FILL_SEE_THROUGH } else { 1.0 };
    if let Some((appearance, _, _)) = facts.complex {
        result = appearance.apply(result, &mut opacity, free_camera);
    }
    if facts.land_building && !in_cinematic && !orthographic {
        let (center, scale, frame, index);
        if let Some((_, anim, physical)) = facts.complex {
            index = anim;
            scale = physical.scale;
            frame = physical.frame;
            center = apply_point(&physical.location.m, point3(host.model_center(facts.unit, index, sim_world)));
        } else {
            let (x, y) = facts.tile_xy;
            let mut m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
            m[0][3] = x as i32 as f32 + 0.5;
            m[1][3] = y as i32 as f32 + 0.5;
            m[2][3] = host.mesh_z(m[0][3], m[1][3]);
            index = 0;
            frame = 0;
            scale = facts.stats_scale;
            center = apply_point(&m, point3(host.model_center(facts.unit, index, sim_world)));
        }
        let radius = host.model_radius(facts.unit, index, frame, sim_world);
        let point = ee_base::math::types::Ge3DPoint { x: center[0], y: center[1], z: center[2] };
        (result, opacity) = crate::gfx::view::near_fade(viewport, point, radius, scale, result, opacity);
    }
    UnitOpacity { opacity, translucent: result }
}

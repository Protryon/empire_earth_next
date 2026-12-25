//! The unit utilities, round 2 (the unit utilities lane): the bodies of `src/Empire Earth/User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp` (the original's "EEUnitUtilities.cpp") that read the units' frames and
//! write to the world: the submarines' depth, a unit's tiles, the selection bounds, the facing radius, the gather
//! reach, the escape point, the buildings' footprint and region registration, the site's step aside, the wall
//! builders' assignment and the wall plan, the walls on a line of fire, the path length, the sound parameters and the
//! deposit of a load.
//!
//! The world is the round-1 [`UuHost`] and the [`UuWorld`] questions and writes below (one C++ function each,
//! `ee_units_uu_host_world`). Determinism (RUST_PLAN 2.1): the C++'s statements and float operations in order, its
//! sorts as MSVC sorts them ([`super::msvc_sort`]), every C++ leaf with a record of its own (`EEGetTileLine`'s CBTL)
//! called as often and in the same order.

// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there. The C++'s negated float comparisons
// (`!(a > b)`) are kept as written: they differ from the flipped comparison for a NaN.
#![allow(clippy::unnecessary_cast, clippy::neg_cmp_op_on_partial_ord)]

mod clearance;
mod sound;
mod walls;

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{ClassId, GroupId, MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use ee_data::known;
use std::collections::BTreeMap;

use crate::units::msvc_sort;
use crate::units::uu::{
    extend_wall_line, install_junction, tile_unit_of_type_in, wall_junction, wall_line, wall_pieces_in, Overlap,
    PlacementRead, PlacementReader, UnitEdits, UuClassView, UuHost, UuView,
};
use crate::units::uu_place::{check_site, PlacementSite};
use crate::units::uu_tiles::{
    ceil, move_in_direction, tile_direction, tiles_near_point, trunc_long, turn_direction, wall_piece, Tile,
};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::{floor, floor_unsigned, lrintf, sqrt, um_arccos, um_arctan2, um_cos};
use std::f32::consts::{FRAC_2_PI, FRAC_PI_2, PI, TAU};

pub use clearance::SiteMove;
pub(crate) use clearance::{footprint_order, ClearanceSite};
pub(super) use clearance::{link_footprint, BuildingClearance, SiteClearance, SiteInputs};
pub use sound::{doppler_pitch, project_sound, sound_parameters, sound_view, SoundProjection};
pub use walls::{build_wall, shape_wall, WallCrew};
pub(super) use walls::{editor_can_place, WallAction, WallClass, WallPlan};

/// A path search window bounded by the map from which it was computed.
pub struct SearchWindow {
    pub map: Option<MapHandle>,
    pub bounds: [i32; 4],
}

/// Builders place paid foundations. The editor and scenario scripts finish
/// each piece immediately, before activating energy walls and marking it paid.
pub enum WallPlacement<'a> {
    Foundation,
    Complete(&'a mut dyn FnMut(Option<UnitHandle>, &mut crate::World)),
}

/// The sound falloff factors (`gF564520`, `gF56451C`, `gF564518`: the unit's dynamic initializers, unfolded).
const PAN_DEAD_ZONE: f32 = 0.25;
const EDGE_FALLOFF: f32 = 0.25;
const BEHIND_LIMIT: f32 = 4.0;

/// The camera's view of a sound's location: whether the current player
/// sees its tile, then (only then) `EEGetCameraPoint`'s screen point and depth, the camera's position
/// (`gWorld.transformation`), `gViewport.GetYClippingPlane()` and the camera control's zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsUuSoundView {
    pub seen: u8,
    pub screen: [f32; 3],
    pub depth: f32,
    pub camera: [f32; 3],
    pub y_clip: f32,
    pub zoom: f32,
}

/// A borrowed view for wall assignments, escape routes and editor spacing.
pub trait WorldSearch: super::uu::SearchTerrain {
    fn valid_ground(&mut self, at: Tile) -> bool;
    fn wall_crew(&mut self, group: GroupId, pieces: &[Option<UnitHandle>]) -> WallCrew;
    fn record_assignment(&mut self, builder: Option<UnitHandle>, piece: Option<UnitHandle>);
    fn group_unit(&mut self, group: GroupId, index: i32) -> Option<UnitHandle>;
    fn line_of_sight(&mut self, complex: Option<UnitHandle>) -> f32;
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<UnitHandle>;
    fn placement_position(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    /// the scenario editor's unit under the mouse, when it is the player's transport with room for a unit of the
    /// type that may enter it (`EEEditorCanPlace`'s first test)
    fn editor_transport_takes(&mut self, player: Option<PlayerHandle>, unit_type: ClassId) -> bool;
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<UnitHandle>;
}

/// The world's questions and writes of the round-2 bodies (the C++ in the game: `ee_units_uu_host_world`).
pub trait UuWorld: UnitEdits {
    fn read_search<R>(&mut self, read: impl FnOnce(&mut dyn WorldSearch) -> R, sim_world: &crate::World) -> R;
    /// `unit->AddBuildTarget(piece)`; a builder starting over (`ClearGoals(0)`, `StartAction(kActionIdle)`,
    /// `mUnitClass->ActionChanged(unit)`)
    fn add_build_target(&mut self, unit: Option<UnitHandle>, piece: Option<UnitHandle>, sim_world: &mut crate::World);
    fn restart_idle(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    /// a wall piece's rise above its tile (`EEIsTileTopAbove`: its model box's top in its frame, 1.2 for a gate,
    /// times its stats' scale, times its health while not built)
    fn wall_rise(&mut self, wall: Option<UnitHandle>, sim_world: &crate::World) -> f32;
    /// `gWorld.GetMap()->mSize`; `gPathManager.FindPath(unit, map, from, to, bounds, path, 0xb, limit, walls ?
    /// new EEAIBPGModifierWallsDoNotBlock : NULL, NULL)`: the path's first tile (None: an empty path)
    #[allow(clippy::too_many_arguments)]
    fn find_path(
        &mut self,
        unit: Option<UnitHandle>,
        from: Tile,
        to: Tile,
        window: SearchWindow,
        limit: u32,
        walls: bool,
        sim_world: &mut crate::World,
    ) -> Option<Tile>;
    /// `EEPlanWall`'s new piece at (x, y): `CreateUnit`, `EEShapeWall` with the tile's raised corners, then a paid
    /// foundation of one hit point (`foundation`) or a finished piece (with a space wall's energy wall); paid for
    #[allow(clippy::too_many_arguments)]
    fn make_wall_piece(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        x: i32,
        y: i32,
        corner: i32,
        placement: &mut WallPlacement<'_>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;

    #[cfg(test)]
    type DepositTarget;
    /// the deposit's bonus effect on the unit (`kGraphicEffectDisbandUnitEmitter`); the container's player's
    /// `AddResource(kind, amount)` (the trace of a computer player's deposit with it); its statistics'
    /// `Reset(series, amount)`
    #[cfg(test)]
    fn deposit_effect(&mut self, target: Self::DepositTarget);
    #[cfg(test)]
    fn credit_deposit(&mut self, container: Option<UnitHandle>, unit: Option<UnitHandle>, credit: DepositCredit);
}

fn vec3(p: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x: p[0], y: p[1], z: p[2] }
}

/// A zero test of each component within 0.0001, else the header's `Normalize` (EEGetDopplerPitch's two vectors).
fn zero_or_normalize(v: &mut GeVector) {
    if v.x >= -0.0001 && v.x <= 0.0001 && v.y >= -0.0001 && v.y <= 0.0001 && v.z >= -0.0001 && v.z <= 0.0001 {
        *v = GeVector::default();
    } else {
        v.normalize();
    }
}

// ---- the submarines' depth ----

/// Initial placement starts with the newly created parent. Subsequent
/// motion already has the complex part and takes a single depth step.
#[derive(Clone, Copy)]
pub(super) enum Dive {
    Placement(Option<UnitHandle>),
    Motion(Option<UnitHandle>),
}

impl Dive {
    pub(super) fn unit(self, world: &crate::World) -> Option<UnitHandle> {
        match self {
            Self::Placement(parent) => super::rec::complex_of(world, parent),
            Self::Motion(unit) => unit,
        }
    }
}

/// `EEGetSeabedUnder` (0x23efa1): the highest terrain under the unit's tiles (both rows of each tile, the far edge
/// of the last), 0 once a tile is off the mesh. An empty tile list (an unplaced unit) reads past the C++'s vector;
/// here it keeps the ground under the point.
pub fn seabed_under(
    h: &mut dyn WorldSearch,
    unit: Option<UnitHandle>,
    map: Option<MapHandle>,
    x: f32,
    y: f32,
    sim_world: &crate::World,
) -> f32 {
    let mut z = h.ground_at(x, y);
    let mut tiles = Vec::new();
    unit_tiles(h, unit, &mut tiles, 1.0, sim_world);
    let higher = |h: &mut dyn WorldSearch, z: f32, tx: i32, ty: i32| {
        let height = h.mesh_elevation(map, [tx, ty]);
        if z > height {
            z
        } else {
            height
        }
    };
    for t in &tiles {
        if h.valid_ground(*t) {
            z = higher(h, z, t[0], t[1]);
            z = higher(h, z, t[0], t[1] + 1);
        } else {
            z = 0.0;
        }
    }
    let Some(last) = tiles.last() else { return z };
    if h.valid_ground([last[0] + 1, last[1]]) {
        z = higher(h, z, last[0] + 1, last[1]);
        z = higher(h, z, last[0] + 1, last[1] + 1);
    } else {
        z = 0.0;
    }
    z
}

/// `EEGetSeabedDepth` (0x23f27e): the cruise depth, or the surface (-0.4) when the seabed is as high as the point.
pub fn seabed_depth(
    h: &mut dyn WorldSearch,
    unit: Option<UnitHandle>,
    map: Option<MapHandle>,
    at: [f32; 3],
    sim_world: &crate::World,
) -> f32 {
    let ground = seabed_under(h, unit, map, at[0], at[1], sim_world);
    let depth = h.record(unit).class().cruise_altitude();
    if ground >= at[2] {
        -0.4
    } else {
        -depth
    }
}

/// `EEAdjustDiveDepth` (0x23f2c0): one step of 0.005 up (to the surface at most) or down (to the cruise depth).
pub fn adjust_dive_depth(
    h: &mut dyn WorldSearch,
    unit: Option<UnitHandle>,
    map: Option<MapHandle>,
    at: [f32; 3],
    sim_world: &crate::World,
) -> f32 {
    let ground = seabed_under(h, unit, map, at[0], at[1], sim_world);
    let depth = -h.record(unit).class().cruise_altitude();
    if ground >= at[2] {
        let z = at[2] + 0.005;
        if z >= -0.4 {
            -0.4
        } else {
            z
        }
    } else {
        let z = at[2] + -0.005;
        if depth > z {
            depth
        } else {
            z
        }
    }
}

/// `EEGetUnitTiles` (0x248fe4): the tiles a unit covers widened by `margin`: a building's footprint, a ship's line
/// along its heading (`EEGetTileLine` with both ends), else the disc around its position (appended).
pub fn unit_tiles(
    h: &mut dyn WorldSearch,
    unit: Option<UnitHandle>,
    out: &mut Vec<Tile>,
    margin: f32,
    sim_world: &crate::World,
) {
    let u = h.record(unit);
    unit_tiles_from(h, unit, u, out, margin, sim_world);
}

pub(super) fn unit_tiles_from(
    h: &mut dyn WorldSearch,
    unit: Option<UnitHandle>,
    u: UuView,
    out: &mut Vec<Tile>,
    margin: f32,
    _sim_world: &crate::World,
) {
    if u.0.rts.tile_xy.is_none() {
        return;
    }
    let class = u.class();
    if class.tile_size() > 1 {
        crate::units::uu::footprint_from(h, u, out);
    } else if u.0.complex.is_some() && class.domains().has(Domains::SEA) {
        let mut direction = h.transform(u.0.complex).apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
        direction.normalize();
        let scale = margin + class.inner();
        let direction = GeVector { x: scale * direction.x, y: scale * direction.y, z: scale * direction.z };
        let p = h.placement_position(unit);
        let front = [direction.x * 0.5 + p[0], direction.y * 0.5 + p[1]];
        let back = [direction.x * -0.5 + p[0], direction.y * -0.5 + p[1]];
        *out = crate::units::uu_line::tile_line_recorded(
            crate::app::capture_record::Record::commit,
            &h.capture(),
            [floor(front[0]), floor(front[1])],
            [floor(back[0]), floor(back[1])],
            true,
            false,
        )
        .into_iter()
        .map(|(x, y)| [x, y])
        .collect();
    } else {
        let p = h.placement_position(unit);
        tiles_near_point(p[0], p[1], margin + class.inner(), out);
    }
}

// ---- the selection and the facing ----

/// `EEGetSelectionBounds` (0x241743): the rectangle (left, top, right, bottom) around the units' tiles: the first
/// unit's always, the others' through the terrain filter (1: units that cannot move on terrain 1, 2: those that
/// can, 3: those that can move on terrain 12). An empty list leaves the rectangle.
pub fn selection_bounds<H: UuHost + ?Sized>(
    h: &mut H,
    units: &[UnitHandle],
    bounds: &mut [f32; 4],
    filter: i32,
    sim_world: &crate::World,
) {
    let Some(&first) = units.first() else { return };
    let mut include_tile = |v: UuView, start: bool| {
        let (x, y) = (v.tile_x() as f32, v.tile_y() as f32);
        if start {
            *bounds = [x, y, x, y];
            return;
        }
        bounds[0] = if bounds[0] < x { bounds[0] } else { x };
        bounds[2] = if bounds[2] > x { bounds[2] } else { x };
        bounds[1] = if bounds[1] < y { bounds[1] } else { y };
        bounds[3] = if bounds[3] > y { bounds[3] } else { y };
    };
    h.read_placement(
        |reader| {
            include_tile(reader.record(Some(first)), true);
            for &unit in &units[1..] {
                let v = reader.record(Some(unit));
                let actor = super::unit_queries::UnitQueries { unit: Some(unit), class: v.0.class_obj };
                let include = match filter {
                    1 => !reader.moves_on(actor, TerrainType::DEEP_WATER),
                    2 => reader.moves_on(actor, TerrainType::DEEP_WATER),
                    3 => reader.moves_on(actor, TerrainType::SPACE),
                    _ => true,
                };
                if include {
                    include_tile(v, false);
                }
            }
        },
        sim_world,
    )
}

/// `EEGetUnitRadius` (0x248d05): the unit's collision radius seen from the other: whole ahead or behind, down to a
/// tenth from the side.
pub fn unit_radius(unit: &UuView, o: [f32; 3], transform: GeTransformation) -> f32 {
    let u = &unit.0;
    let heading = transform.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    let facing = um_arctan2(-heading.x, heading.y);
    let delta = facing - um_arctan2(o[0] - u.location[0], -(o[1] - u.location[1]));
    let mut angle = if delta < 0.0 { -delta } else { delta };
    if angle > PI {
        angle = TAU - angle;
    }
    if angle > FRAC_PI_2 {
        angle = PI - angle;
    }
    angle = 1.0 - angle * FRAC_2_PI;
    if angle <= 0.1 {
        angle = 0.1;
    }
    unit.class().inner() * angle
}

/// `EEGetHeadingBetween`: the ground heading from `from` to `to`, `UMArcTan2(-(dx), dy)` (0 north, a quarter turn
/// left for west).
pub fn heading_between(from: [f32; 3], to: [f32; 3]) -> f32 {
    ee_base::math::um::um_arctan2(-(to[0] - from[0]), to[1] - from[1])
}

/// `EEGetAngleFromNorth` (0x242345): the angle between north (an identity frame's forward, flattened) and the
/// direction from `to` to `from`.
#[allow(clippy::manual_clamp)] // the C++'s two tests (the same for a NaN)
pub fn angle_from_north(from: [f32; 3], to: [f32; 3]) -> f32 {
    let mut direction = GeVector { x: from[0] - to[0], y: from[1] - to[1], z: 0.0 };
    direction.normalize();
    let mut heading = GeTransformation::IDENTITY.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    heading.z = 0.0;
    heading.normalize();
    let mut cosine = heading.dot(direction);
    if cosine > 1.0 {
        cosine = 1.0;
    } else if cosine < -1.0 {
        cosine = -1.0;
    }
    let angle = um_arccos(cosine);
    if angle < 0.0 {
        -angle
    } else {
        angle
    }
}

// ---- the gather reach ----

/// `EEIsWithinReach` (0x24745d, `at` None: from the unit's position) and `EEIsWithinReachOf` (0x2475a0, from `at`):
/// the 2D distance to the target's point (a dead complex unit's model top, else its position; an unplaced target's
/// tile centre) against `EEIsInGatherReach`.
pub(super) fn gather_distance_squared(
    reader: &mut dyn super::uu::SearchTerrain,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    at: Option<[f32; 3]>,
    _sim_world: &crate::World,
) -> f32 {
    let from = at.unwrap_or_else(|| reader.unit_point(unit));
    let from = Ge2DPoint { x: from[0], y: from[1] };
    let (on_map, [x, y]) = reader.unit_tile(target);
    if on_map {
        let p = reader.drop_point(target);
        Ge2DPoint { x: p[0], y: p[1] }.distance_to_squared(from)
    } else {
        from.distance_to_squared(Ge2DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5 })
    }
}

/// `EEIsFootprintVisibleTo` (0x24793c): whether the player sees a tile of the unit's footprint (its own tile for a
/// one-tile unit); false without a map.
pub fn footprint_visible(
    h: &mut dyn PlacementReader,
    unit: UuView,
    map: Option<MapHandle>,
    player: Option<PlayerHandle>,
) -> bool {
    if map.is_none() {
        return false;
    }
    if unit.class().tile_size() > 1 {
        let mut tiles = Vec::new();
        crate::units::uu::footprint_from(h, unit, &mut tiles);
        let mut result = false;
        for t in tiles {
            if result {
                break;
            }
            result = h.tile_handle(map, t).is_some_and(|tile| h.sees_tile(tile, player));
        }
        result
    } else {
        unit.0.tile.is_some_and(|tile| h.sees_tile(tile, player))
    }
}

// ---- the escape point ----

/// `EEGetEnemiesAround` (0x247125): the living units of the unit's enemies within its line of sight (`EEGetUnitsNear`
/// from its location).
pub fn enemies_around<H: WorldSearch + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    _sim_world: &crate::World,
) -> Vec<UnitHandle> {
    let u = h.record(unit).0;
    let sight = h.line_of_sight(u.complex);
    let near = h.units_near(u.location, sight);
    let mut out = Vec::new();
    for other in near {
        let o = h.record(Some(other)).0;
        if UuView(o).hit_points() > 0 && o.player != u.player && h.hostile(u.player, o.player_id) {
            out.push(other);
        }
    }
    out
}

/// `EEGetUnitAngle` (0x242489): the heading from one unit's tile to the other's, kept in [-pi, pi] by a half turn.
pub fn unit_angle<H: WorldSearch + ?Sized>(
    h: &mut H,
    from: Option<UnitHandle>,
    to: Option<UnitHandle>,
    _sim_world: &crate::World,
) -> f32 {
    let f = h.record(from);
    let t = h.record(to);
    let dy = t.tile_y() as f32 - f.tile_y() as f32;
    let dx = t.tile_x() as f32 - f.tile_x() as f32;
    let mut angle = um_arctan2(-dx, dy);
    if angle > PI {
        angle -= PI;
    }
    if angle < -PI {
        angle += PI;
    }
    angle
}

/// `EEGetEscapePoint` (0x246254): where a computer player's unit flees its attackers: the middle of the widest gap
/// between them (sorted by angle, MSVC's sort), pushed out to its reach; else (one attacker, or the gap's point off
/// the map) a step of half its sight away from the first attacker. `out` is left alone without attackers.
pub fn escape_point<H: WorldSearch + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    complex: Option<UnitHandle>,
    out: &mut [f32; 2],
    sim_world: &crate::World,
) -> bool {
    let reach = lrintf(h.line_of_sight(complex));
    let mut attackers: Vec<(Option<UnitHandle>, f32)> =
        enemies_around(h, unit, sim_world).into_iter().map(|a| (Some(a), 0.0)).collect();
    if attackers.is_empty() {
        return false;
    }
    for a in attackers.iter_mut() {
        a.1 = unit_angle(h, unit, a.0, sim_world);
    }
    let n = attackers.len();
    let mut best = 0usize;
    let angle = if n > 1 {
        msvc_sort::sort_by(&mut attackers, |a, b| a.1 < b.1);
        let mut start = attackers[0].1;
        let mut gap = attackers[1].1 - start;
        for i in 1..n - 1 {
            let from = attackers[i].1;
            let to = attackers[i + 1].1;
            if !(to - from > gap) {
                continue;
            }
            gap = to - from;
            start = from;
            best = i;
        }
        gap * 0.5 + start
    } else {
        -attackers[0].1
    };
    let across = -um_cos(FRAC_PI_2 - angle);
    let along = um_cos(angle);
    let first = attackers[best].0;
    let second = attackers[(best + 1) % n].0;
    if first != second {
        // (the attackers' complex units' locations)
        let fl = h.record(first).0.location;
        let sl = h.record(second).0.location;
        let direction = GeVector { x: sl[0] - fl[0], y: sl[1] - fl[1], z: 0.0 };
        if direction.x != 0.0 || direction.y != 0.0 {
            let point = [direction.x * 0.5 + fl[0], direction.y * 0.5 + fl[1]];
            let half = direction.magnitude_squared();
            let radius = reach.wrapping_add(1).wrapping_mul(reach.wrapping_add(1)) as f32;
            if half < radius {
                let distance = sqrt(radius - half);
                let offset = [across * distance, along * distance];
                *out = [point[0] + offset[0], point[1] + offset[1]];
            } else {
                *out = point;
            }
            let map = h.map_handle();
            if h.tile_handle(map, [floor(out[0]), floor(out[1])]).is_some() {
                return true;
            }
        }
    }
    let u = h.record(unit);
    let a = h.record(attackers[0].0);
    let direction = turn_direction(tile_direction(u.tile_x(), u.tile_y(), a.tile_x(), a.tile_y()), 4, true);
    let distance = if h.line_of_sight(complex) > 0.0 { h.line_of_sight(complex) * 0.5 } else { 1.0 };
    *out = move_in_direction(u.tile_x() as f32, u.tile_y() as f32, direction, lrintf(distance));
    let map = h.map_handle();
    h.tile_handle(map, [floor(out[0]), floor(out[1])]).is_some()
}

pub(super) fn spacing_candidates(
    [x, y]: [i32; 2],
    size: i32,
    mut collect: impl FnMut(i32, i32, &mut Vec<UnitHandle>),
) -> Vec<UnitHandle> {
    let (rx, ry) = (x / size, y / size);
    let mut units = Vec::new();
    for ty in ry - 1..=ry + 1 {
        for tx in rx - 1..=rx + 1 {
            collect(tx, ty, &mut units);
        }
    }
    units
}

/// `EEIsEditorSpacingClear` (0x24f6f7): whether no unit in the nine unit regions around the tile stands closer to
/// the point than half the two inner radii (units of a set the class may overlap excepted); the last unit asked
/// decides, as in the C++.
pub fn editor_spacing_clear(
    reader: &mut impl WorldSearch,
    class: UuClassView,
    at: [f32; 3],
    x: i32,
    y: i32,
    _sim_world: &crate::World,
) -> bool {
    for u in reader.spacing_candidates(x, y) {
        let p = reader.placement_position(Some(u));
        let (record, overlap) = reader.placed(Some(u), Some(Overlap::Set(class.overlap_unit_set())));
        let other = UuView(record).class();
        let near = vec3(at).distance_to(vec3(p)) <= (class.inner() + other.inner()) * 0.5;
        if near && !overlap {
            return false;
        }
    }
    true
}

// ---- the walls on a line ----

/// `EEIsTileTopAbove` (0x24dbd2): whether the tile's first wall piece (passable pieces skipped) rises above
/// `height`: its rise (`wall_rise`; one tile without the model when `bare` or unplaced) on the tile's height. With
/// `bare`, a tile without a wall is never above. The wall found (0: none) goes back with the answer.
pub fn tile_top_above<H: UuWorld + ?Sized>(
    h: &mut H,
    x: i32,
    y: i32,
    height: f32,
    bare: bool,
    sim_world: &crate::World,
) -> (bool, Option<UnitHandle>) {
    let top = h.read_placement(|reader| TileTop::read(reader, [x, y]), sim_world);
    top.above(h, height, bare, sim_world)
}

/// Resolve occupants and passability before touching graphics. A model
/// lookup may take the asset locks and must run outside the world borrow.
#[derive(Default)]
pub(super) struct TileTop {
    ground: Option<f32>,
    pub wall: Option<UnitHandle>,
    placed: bool,
}

impl TileTop {
    pub(super) fn read(reader: &mut dyn PlacementReader, at: Tile) -> Self {
        let map = reader.map_handle();
        let tile = reader.tile_handle(map, at);
        if tile.is_none() {
            return Self::default();
        }
        let ground = Some(reader.height(tile));
        for wall in reader.occupants(map, at).into_iter().flatten() {
            let unit = reader.record(Some(wall));
            if unit.class().is_wall() && !reader.passable(Some(wall), None) {
                return Self { ground, wall: Some(wall), placed: unit.on_map() };
            }
        }
        Self { ground, ..Default::default() }
    }
    fn bare_above(&self, height: f32) -> bool {
        self.wall.is_some() && self.ground.is_some_and(|ground| ground + 1.0 > height)
    }
    pub(super) fn above(
        self,
        h: &mut (impl UuWorld + ?Sized),
        height: f32,
        bare: bool,
        sim_world: &crate::World,
    ) -> (bool, Option<UnitHandle>) {
        if bare {
            return (self.bare_above(height), self.wall);
        }
        let Some(mut top) = self.ground else { return (false, None) };
        if self.wall.is_some() {
            top += if self.placed { h.wall_rise(self.wall, sim_world) } else { 1.0 };
        }
        (top > height, self.wall)
    }
}

/// `EEIsLineBlocked` (0x24dd2e): whether a wall blocks the tile line (thin, without its ends) from the first tile at
/// its height, a diagonal step between two raised tiles included; the last free tile and the last wall asked
/// (None: never asked) go back.
pub fn line_blocked<H: UuWorld + ?Sized>(
    h: &mut H,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    sim_world: &crate::World,
) -> (bool, Option<Option<UnitHandle>>, i32, i32) {
    h.read_placement(
        |reader| {
            let endpoints = LineEndpoints::read(reader, [x1, y1], [x2, y2]);
            check_line(reader, endpoints)
        },
        sim_world,
    )
}

pub(super) struct LineEndpoints {
    start: Tile,
    end: Tile,
    from: Option<TileHandle>,
    to: Option<TileHandle>,
    capture: crate::units::uu_line::CombatCapture,
}

impl LineEndpoints {
    pub(super) fn read(reader: &mut dyn crate::units::uu::PlacementReader, start: Tile, end: Tile) -> Self {
        let map = reader.map_handle();
        Self {
            start,
            end,
            capture: reader.capture(),
            from: reader.tile_handle(map, start),
            to: reader.tile_handle(map, end),
        }
    }
}

pub(super) fn check_line(
    reader: &mut dyn PlacementReader,
    endpoints: LineEndpoints,
) -> (bool, Option<Option<UnitHandle>>, i32, i32) {
    let LineEndpoints { start: [x1, y1], end: [x2, y2], capture, from, to } = endpoints;
    if from.is_none() || to.is_none() {
        return (false, None, 0, 0);
    }
    let line = reader.obstruction_line(&capture, [x1, y1], [x2, y2]);
    scan_line(reader, [x1, y1], [x2, y2], from, &line)
}

fn scan_line(
    reader: &mut dyn PlacementReader,
    [x1, y1]: Tile,
    [x2, y2]: Tile,
    from: Option<TileHandle>,
    line: &[Tile],
) -> (bool, Option<Option<UnitHandle>>, i32, i32) {
    let mut last_y = y1;
    let mut blocked = false;
    let mut blocker = None;
    let height = reader.height(from);
    let mut above = |x, y| {
        let tile = TileTop::read(reader, [x, y]);
        blocker = Some(tile.wall);
        tile.bare_above(height)
    };
    let mut cx = x1;
    for &[x, y] in line {
        let dx = x.wrapping_sub(cx);
        let dy = y.wrapping_sub(last_y);
        if dx.unsigned_abs() == 1 && dy.unsigned_abs() == 1 && above(x, last_y) && above(cx, y) {
            blocked = true;
        } else {
            blocked = above(x, y);
            last_y = y;
        }
        cx = x;
        if blocked {
            break;
        }
    }
    let mut last_x = cx;
    if !blocked
        && x2.wrapping_sub(cx).unsigned_abs() == 1
        && y2.wrapping_sub(last_y).unsigned_abs() == 1
        && above(x2, last_y)
        && above(cx, y2)
    {
        blocked = true;
        last_x = x2;
    }
    (blocked, blocker, last_x, last_y)
}

// ---- the path length ----

/// `EEGetPathLengthTo` (0x24b8ac): the straight distance from the unit's tile to `tile` when a path search (bounded
/// by the two tiles grown by half the larger side, at least one, at most `0x32` steps) reaches it, `tile` then its
/// first path tile; else 10000 and `tile` (-1, -1).
#[allow(clippy::too_many_arguments)]
pub fn path_length_to<H: UuWorld + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    map: super::uu::PublishedMap,
    from: Tile,
    tile: &mut Tile,
    limit: u32,
    walls: bool,
    sim_world: &mut crate::World,
) -> f32 {
    let to = *tile;
    let mut left = from[0];
    let mut right = from[0];
    let mut top = from[1];
    let mut bottom = from[1];
    left = if left < to[0] { left } else { to[0] };
    right = if right > to[0] { right } else { to[0] };
    top = if top < to[1] { top } else { to[1] };
    bottom = if bottom > to[1] { bottom } else { to[1] };
    let width = right.wrapping_sub(left);
    let height = bottom.wrapping_sub(top);
    let larger = if width > height { width } else { height };
    let margin = if larger / 2 > 1 { larger / 2 } else { 1 };
    top = top.wrapping_sub(margin);
    if top <= 0 {
        top = 0;
    }
    left = left.wrapping_sub(margin);
    if left <= 0 {
        left = 0;
    }
    let edge = map.size.wrapping_sub(1);
    let b = margin.wrapping_add(bottom);
    bottom = if b < edge { b } else { edge };
    let r = margin.wrapping_add(right);
    right = if r < edge { r } else { edge };
    let limit = if limit > 0x32 { 0x32 } else { limit };
    let window = SearchWindow { map: map.handle, bounds: [left, top, right, bottom] };
    match h.find_path(unit, from, to, window, limit, walls, sim_world) {
        Some(first) if first == to => {
            *tile = first;
            let dy = first[1].wrapping_sub(from[1]);
            let dx = first[0].wrapping_sub(from[0]);
            let (dx, dy) = (dx.wrapping_mul(dx), dy.wrapping_mul(dy));
            trunc_long(sqrt(dx as f32 + dy as f32)) as f32
        }
        _ => {
            *tile = [-1, -1];
            10000.0
        }
    }
}

// ---- the deposit ----

pub trait DepositReader: PlacementReader {
    type Target;
    fn deposit_site(&mut self, container: Option<UnitHandle>, sim_world: &crate::World) -> DepositSite;
    fn last_resource(&mut self, unit: Option<UnitHandle>) -> (Option<UnitHandle>, Self::Target);
    fn distance_squared_to_unit(&mut self, complex: Option<UnitHandle>, other: Option<UnitHandle>) -> f32;
}

/// A bonus effect can run before credit without retaining an actor or world borrow.
pub struct Deposit<T> {
    pub(super) effect: Option<T>,
    credit: DepositCredit,
}

impl<T> Deposit<T> {
    /// Record the credit after the bonus effect, before changing player stock.
    pub(super) fn record(self, world: &crate::World) -> DepositCredit {
        super::uu_note::event(world, [self.credit.amount, i32::from(self.credit.near), 3]);
        self.credit
    }
}

pub struct DepositSite {
    pub factor: f32,
    pub unit: super::uu::EeUnitsUuUnit,
}

#[derive(Clone, Copy)]
pub struct DepositCredit {
    pub amount: i32,
    pub carried: i32,
    pub near: bool,
    pub bonus: f32,
    pub series: i32,
}

impl DepositCredit {
    /// Re-resolve ownership and the resource type after emitting the bonus
    /// effect, which can change either participant.
    pub(super) fn credit(
        self,
        world: &mut crate::World,
        container: Option<UnitHandle>,
        carrier: Option<UnitHandle>,
    ) -> (Option<PlayerHandle>, ResourceType) {
        let player = super::player_units::Roster::OwnerOf(container).resolve_key(world);
        let resource = world.units().get_by_handle(carrier).map_or(ResourceType::NONE, |u| u.unit.resource_type);
        if let Some(player) = player {
            super::player_kind::add_resource_in(world, player, resource, self.amount);
        }
        (player, resource)
    }

    pub(super) fn finish(self, world: &mut crate::World, container: Option<UnitHandle>, carrier: Option<UnitHandle>) {
        if self.series != 0 {
            super::player_stats::series(super::player_units::Roster::OwnerOf(container), self.series)
                .raise_in(world, self.amount);
        }
        super::eu_more::record::UnitEdit::ResourceAmount(0).apply_in(world, carrier);
    }
}

/// `EEDepositLoad` (0x245284): the unit's load into the container's player's stock (the variant's factor; stone,
/// gold and iron from a site near a town building, or food from a farm near a granary, gain its garrison's bonus,
/// with the effect), its statistic series, and the unit's load emptied.
pub fn deposit_load<H: DepositReader + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    container: Option<UnitHandle>,
    load: UuView,
    sim_world: &crate::World,
) -> Deposit<H::Target> {
    let kind = load.resource_type();
    // The original CanTake query was pure and its answer was discarded.
    let carried = load.resource_amount();
    let DepositSite { factor, unit: c } = h.deposit_site(container, sim_world);
    let mut amount = lrintf(factor * carried as f32);
    let mut near = false;
    let mut bonus = 0.0f32;
    let level = UuView(c).garrison_count();
    let class = |h: &mut H, unit_type: ClassId| {
        let c = h.class_at(unit_type).unwrap_or_default();
        UuClassView(c.fields, c.obj)
    };
    // the garrison's first and second levels: max(0, min(level, first)), min(level - first, second - first) unsigned
    let levels = |first: i32, second: i32| {
        let low = if level < first { level } else { first };
        let low = if 0 > low { 0 } else { low };
        let rest = (level.wrapping_sub(low)) as u32;
        let room = second.wrapping_sub(low) as u32;
        (low, if rest < room { rest } else { room })
    };
    let (last, target) = if kind == ResourceType::GOLD
        || kind == ResourceType::IRON
        || kind == ResourceType::STONE
        || kind == ResourceType::FOOD
    {
        let (last, target) = h.last_resource(unit);
        (last, Some(target))
    } else {
        (None, None)
    };
    if (kind == ResourceType::GOLD || kind == ResourceType::IRON || kind == ResourceType::STONE)
        && last.is_some()
        && h.distance_squared_to_unit(container, last) <= 20.0
    {
        let settlement = class(h, known::unit::B_SETTLEMENT);
        let town_center = class(h, known::unit::B_TOWN_CENTER);
        let capitol = class(h, known::unit::B_CAPITOL);
        let (first, second) = levels(settlement.garrison_capacity(), town_center.garrison_capacity());
        let third = (level as u32).wrapping_sub(second).wrapping_sub(first as u32);
        bonus = third as f32 * capitol.garrison_bonus()
            + town_center.garrison_bonus() * (second as i32) as f32
            + settlement.garrison_bonus() * first as f32;
        near = true;
    } else if kind == ResourceType::FOOD
        && last.is_some()
        && h.record(last).class().unit_type() == known::unit::B_FARM
        && {
            let t = UuView(c).class().unit_type();
            t == known::unit::B_GRANARY_IMPROVED || t == known::unit::B_GRANARY
        }
        && h.distance_squared_to_unit(container, last) <= 20.0
    {
        let granary = class(h, known::unit::B_GRANARY);
        let improved = class(h, known::unit::B_GRANARY_IMPROVED);
        let (first, second) = levels(granary.garrison_capacity(), improved.garrison_capacity());
        bonus = improved.garrison_bonus() * (second as i32) as f32 + granary.garrison_bonus() * first as f32;
        near = true;
    }
    let effect = if near && bonus > 0.0 {
        amount = lrintf((bonus + 1.0) * amount as f32);
        Some(target.expect("bonus requires a resource site"))
    } else {
        None
    };
    let series = match kind {
        ResourceType::FOOD => 7,
        ResourceType::WOOD => 8,
        ResourceType::STONE => 10,
        ResourceType::GOLD => 9,
        ResourceType::IRON => 0xb,
        _ => 0,
    };
    Deposit { credit: DepositCredit { amount, carried, near, bonus, series }, effect }
}

#[cfg(test)]
pub fn apply_deposit<H: UuWorld + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    container: Option<UnitHandle>,
    deposit: Deposit<H::DepositTarget>,
    sim_world: &crate::World,
) {
    let mut deposit = deposit;
    if let Some(target) = deposit.effect.take() {
        h.deposit_effect(target);
    }
    h.credit_deposit(container, unit, deposit.record(sim_world));
}

//! The unit utilities, round 2 (the unit utilities lane): the bodies of `src/Empire Earth/User Interface
//! Thread/EEFOFindNewTargetNearOldTarget.cpp` (the original's "EEUnitUtilities.cpp") that read the units' frames and
//! write to the world: the submarines' depth, a unit's tiles, the selection bounds, the facing radius, the gather
//! reach, the escape point, the buildings' footprint and region registration, the site's step aside, the wall
//! builders' assignment and the wall plan, the walls on a line of fire, the path length, the sound parameters and the
//! deposit of a load.
//!
//! The world is the round-1 [`UuHost`] and the [`UuWorld`] questions and writes below (one C++ function each,
//! `ee_units_uu_host_world`). Determinism (RUST_PLAN 2.1): the C++'s statements and float operations in order, its
//! sorts as MSVC sorts them ([`crate::msvc_sort`]), every C++ leaf with a record of its own (`EEGetTileLine`'s CBTL)
//! called as often and in the same order.

// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there. The C++'s negated float comparisons
// (`!(a > b)`) are kept as written: they differ from the flipped comparison for a NaN.
#![allow(clippy::unnecessary_cast, clippy::neg_cmp_op_on_partial_ord)]

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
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

/// A path search window bounded by the map from which it was computed.
pub struct SearchWindow {
    pub map: u64,
    pub bounds: [i32; 4],
}

/// Builders place paid foundations. The editor and scenario scripts finish
/// each piece immediately, before activating energy walls and marking it paid.
pub enum WallPlacement<'a> {
    Foundation,
    Complete(&'a mut dyn FnMut(Option<UnitHandle>, &mut crate::World)),
}

/// The values the bodies test (the C++ enums').
/// cbindgen:ignore
pub mod k2 {
    pub const UU_TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
    pub const UU_TYPE_TOWN_CENTER: i32 = ee_data::known::unit::B_TOWN_CENTER;
    pub const UU_TYPE_CAPITOL: i32 = ee_data::known::unit::B_CAPITOL;
    pub const UU_TYPE_SETTLEMENT: i32 = ee_data::known::unit::B_SETTLEMENT;
    pub const UU_TYPE_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
    pub const UU_TYPE_GRANARY_IMPROVED: i32 = ee_data::known::unit::B_GRANARY_IMPROVED;
    pub const UU_CATEGORY_NAVAL_BUILDING: u32 = 0x15;
    pub const UU_CATEGORY_SPACE_BUILDING: u32 = 0x20;
    pub const UU_CATEGORY_GATE: u32 = 0x19;
    pub const UU_FAMILY_ANIMAL: u32 = 0x11;
    pub const UU_MOVEMENT_SEA: u8 = 4;
    pub const UU_GOAL_BUILD_REPAIR: i32 = 4;
    pub const UU_ACTION_GATHER_RESOURCE: i32 = 4004;
    pub const UU_ACTION_WAIT_FOR_OPEN_POSITION: i32 = 4026;
    pub const UU_ACTION_IDLE: i32 = 5000;
    pub const UU_RESOURCE_FOOD: u32 = 2;
    pub const UU_RESOURCE_WOOD: u32 = 3;
    pub const UU_RESOURCE_STONE: u32 = 4;
    pub const UU_RESOURCE_GOLD: u32 = 5;
    pub const UU_RESOURCE_IRON: u32 = 6;
}
use k2::*;

/// The sound falloff factors (`gF564520`, `gF56451C`, `gF564518`: the unit's dynamic initializers, unfolded).
const PAN_DEAD_ZONE: f32 = 0.25;
const EDGE_FALLOFF: f32 = 0.25;
const BEHIND_LIMIT: f32 = 4.0;

/// The camera's view of a sound's location: whether the current player
/// sees its tile, then (only then) `EEGetCameraPoint`'s screen point and depth, the camera's position
/// (`gWorld.mTransformation`), `gViewport.GetYClippingPlane()` and the camera control's zoom.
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
    fn wall_crew(&mut self, group: u64, pieces: &[u64]) -> WallCrew;
    fn record_assignment(&mut self, builder: Option<UnitHandle>, piece: Option<UnitHandle>);
    fn group_unit(&mut self, group: u64, index: i32) -> Option<UnitHandle>;
    fn line_of_sight(&mut self, complex: Option<UnitHandle>) -> f32;
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64>;
    fn placement_position(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    /// the scenario editor's unit under the mouse, when it is the player's transport with room for a unit of the
    /// type that may enter it (`EEEditorCanPlace`'s first test)
    fn editor_transport_takes(&mut self, player: Option<PlayerHandle>, unit_type: i32) -> bool;
    fn spacing_candidates(&mut self, x: i32, y: i32) -> Vec<u64>;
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
            Self::Placement(parent) => {
                UnitHandle::from_u64(super::rec::complex_handle_in(world, UnitHandle::opt_u64(parent)))
            }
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
    map: u64,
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
    map: u64,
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
    map: u64,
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
    if u.tile_x() == -10000 || u.tile_y() == -10000 {
        return;
    }
    let class = u.class();
    if class.tile_size() > 1 {
        crate::units::uu::footprint_from(h, u, out);
    } else if u.0.complex.is_some() && class.domains() & UU_MOVEMENT_SEA != 0 {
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
    units: &[u64],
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
            include_tile(reader.record(UnitHandle::from_u64(first)), true);
            for &unit in &units[1..] {
                let v = reader.record(UnitHandle::from_u64(unit));
                let actor = super::unit_queries::UnitQueries { unit: UnitHandle::from_u64(unit), class: v.0.class_obj };
                let include = match filter {
                    1 => !reader.moves_on(actor, 1),
                    2 => reader.moves_on(actor, 1),
                    3 => reader.moves_on(actor, 0xc),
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
    let unit_position = at.is_none().then(|| reader.unit_point(unit));
    let (on_map, [tile_x, tile_y]) = reader.unit_tile(target);
    if on_map {
        let p = reader.drop_point(target);
        let from = at.or(unit_position).unwrap_or_default();
        Ge2DPoint { x: p[0], y: p[1] }.distance_to_squared(Ge2DPoint { x: from[0], y: from[1] })
    } else {
        let tile = Ge2DPoint { x: tile_x as f32 + 0.5, y: tile_y as f32 + 0.5 };
        match at {
            Some(l) => Ge2DPoint { x: l[0], y: l[1] }.distance_to_squared(tile),
            None => {
                let l = reader.record(unit).0.location;
                (l[0] - tile.x) * (l[0] - tile.x) + (l[1] - tile.y) * (l[1] - tile.y)
            }
        }
    }
}

/// `EEIsFootprintVisibleTo` (0x24793c): whether the player sees a tile of the unit's footprint (its own tile for a
/// one-tile unit); false without a map.
pub fn footprint_visible(h: &mut dyn PlacementReader, unit: UuView, map: u64, player: Option<PlayerHandle>) -> bool {
    if map == 0 {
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
            let tile = h.tile_handle(map, t);
            result = tile != 0 && h.sees_tile(tile, player);
        }
        result
    } else {
        unit.0.tile != 0 && h.sees_tile(unit.0.tile, player)
    }
}

// ---- the escape point ----

/// `EEGetEnemiesAround` (0x247125): the living units of the unit's enemies within its line of sight (`EEGetUnitsNear`
/// from its location).
pub fn enemies_around<H: WorldSearch + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    _sim_world: &crate::World,
) -> Vec<u64> {
    let u = h.record(unit).0;
    let sight = h.line_of_sight(u.complex);
    let near = h.units_near(u.location, sight);
    let mut out = Vec::new();
    for other in near {
        let o = h.record(UnitHandle::from_u64(other)).0;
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
        enemies_around(h, unit, sim_world).into_iter().map(|a| (UnitHandle::from_u64(a), 0.0)).collect();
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
            if h.tile_handle(map, [floor(out[0]), floor(out[1])]) != 0 {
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
    h.tile_handle(map, [floor(out[0]), floor(out[1])]) != 0
}

// ---- the buildings' footprint and regions ----

/// The origin is always visited, including for zero-size footprints. After
/// the origin, walk x first and then y within each column.
pub(crate) fn footprint_order([x, y]: Tile, size: i32) -> impl Iterator<Item = Tile> {
    let columns = x..x.wrapping_add(size);
    let rows = y..y.wrapping_add(size);
    std::iter::once([x, y]).chain(columns.flat_map(move |tx| rows.clone().map(move |ty| [tx, ty])).skip(1))
}

/// Commit tile membership and its ownership together. Only a final release
/// needs to yield to the class destructor. The cursor then resumes at the
/// next tile, checking that the original map is still active.
pub(super) fn link_footprint(
    mut step: super::step::UnitStep<'_>,
    map: u64,
    tiles: &mut impl Iterator<Item = Tile>,
    add: bool,
) -> Option<super::cu_records::FinalRelease> {
    for [x, y] in tiles {
        let Some(active) = step.world.map_mut().filter(|m| map == 0 || m.as_handle() == map) else { break };
        let Some(tile) = active.tile_mut(x.into(), y.into()) else { continue };
        if add {
            tile.add_unit_raw(UnitHandle::opt_u64(step.handle));
            step.retain();
        } else if tile.remove_unit_raw(UnitHandle::opt_u64(step.handle)) {
            if let Some(last) = super::cu_records::FinalRelease::take(step.world, step.handle) {
                return Some(last);
            }
        }
    }
    None
}

/// Keep a snapshot of the current tile only. Moving or killing an occupant
/// can change a later tile, or the eligibility of the next unit on this one.
struct SiteOccupants {
    map: u64,
    tiles: SiteTiles,
    at: Tile,
    occupants: std::vec::IntoIter<u64>,
}

impl SiteOccupants {
    fn new(reader: &mut dyn PlacementReader, tiles: SiteTiles) -> Self {
        Self { map: reader.map_handle(), tiles, at: [0; 2], occupants: Vec::new().into_iter() }
    }

    fn next(&mut self, reader: &mut dyn PlacementReader) -> Option<Option<UnitHandle>> {
        loop {
            if let Some(unit) = self.occupants.find(|&u| u != 0) {
                return Some(UnitHandle::from_u64(unit));
            }
            self.at = self.tiles.next()?;
            self.occupants = reader.occupants(self.map, self.at).into_iter();
        }
    }
}

/// A building's square is walked lazily. Gates and runways provide an
/// explicit list whose order was fixed before the first movement.
enum SiteTiles {
    Square { columns: std::ops::Range<i32>, rows: std::ops::Range<i32>, y: i32 },
    Footprint(std::vec::IntoIter<Tile>),
}

impl SiteTiles {
    fn square([x, y]: Tile, size: i32) -> Self {
        Self::Square { columns: x..x.wrapping_add(size), rows: y..y.wrapping_add(size), y }
    }

    fn next(&mut self) -> Option<Tile> {
        match self {
            Self::Footprint(tiles) => tiles.next(),
            Self::Square { columns, rows, y } => {
                if columns.start >= columns.end || rows.start >= rows.end {
                    return None;
                }
                let at = [columns.start, *y];
                *y += 1;
                if *y == rows.end {
                    columns.start += 1;
                    *y = rows.start;
                }
                Some(at)
            }
        }
    }
}

/// A building enters the region table before any ambient units are cleared.
/// Reload the next link after the last callback for this piece.
pub(super) struct BuildingClearance {
    site: SiteOccupants,
    link: Option<Option<UnitHandle>>,
}

impl BuildingClearance {
    pub(super) fn register(world: &mut crate::World, u: UuView, add: bool) -> bool {
        u.on_map() && world.change_footprint([u.tile_x(), u.tile_y()], u.class().tile_size(), u.0.complex, add)
    }

    pub(super) fn begin(world: &mut crate::World, u: UuView, add: bool) -> Option<Self> {
        if !Self::register(world, u, add) {
            return None;
        }
        let class = u.class();
        if matches!(class.category(), UU_CATEGORY_NAVAL_BUILDING | UU_CATEGORY_SPACE_BUILDING)
            && class.air_traffic_type() != 0
        {
            return None;
        }
        Some(Self::piece(&mut super::uu_cases::View(world), u))
    }

    fn piece(reader: &mut dyn PlacementReader, u: UuView) -> Self {
        Self {
            site: SiteOccupants::new(reader, SiteTiles::square([u.tile_x(), u.tile_y()], u.class().tile_size())),
            link: u.on_map().then_some(u.0.complex),
        }
    }

    pub(super) fn next_removal(&mut self, world: &mut crate::World) -> Option<Option<UnitHandle>> {
        loop {
            while let Some(unit) = self.site.next(&mut super::uu_cases::View(world)) {
                if super::step::UnitStep::for_tick(world, unit).prepare_ambient_removal() {
                    return Some(unit);
                }
            }
            let mut reader = super::uu_cases::View(world);
            let next = reader.linked_part(self.link?, true);
            if next.is_none() {
                return None;
            }
            let piece = reader.record(next);
            *self = Self::piece(&mut reader, piece);
        }
    }
}

/// Resolve the initial footprint and capture inputs together before issuing
/// any movement. A replacement keeps the source tile for the UUTL record.
#[derive(Clone, Copy)]
pub(crate) enum ClearanceSite {
    Current { unit: Option<UnitHandle> },
    Unpack { source: Option<UnitHandle>, replacement: Option<UnitHandle>, player: Option<PlayerHandle> },
    Volcano { caster: Option<UnitHandle>, kind: i32, at: Tile },
}

#[derive(Debug, PartialEq)]
pub(super) struct SiteInputs {
    pub unit: Option<UnitHandle>,
    pub class: Option<UnitClassHandle>,
    pub player: Option<PlayerHandle>,
    pub at: Tile,
    pub force: bool,
}

impl ClearanceSite {
    pub(super) fn resolve(self, world: &crate::World) -> SiteInputs {
        match self {
            Self::Current { unit } => {
                let u = crate::world::UnitView::from_world_handle(world, unit).expect("a unit");
                let (x, y) = u.tile_xy();
                SiteInputs {
                    unit,
                    class: u.class_in(world).map(|c| c.handle()),
                    player: u.player_in(world).map_or(None, |p| PlayerHandle::from_u64(p.handle())),
                    at: [x as i32, y as i32],
                    force: false,
                }
            }
            Self::Unpack { source, replacement, player } => {
                let old = world.units().get_by_handle(source).expect("source retained during replacement");
                SiteInputs {
                    unit: replacement,
                    class: super::rec::unit_class_handle_in(world, replacement),
                    player,
                    at: [old.rts.mTileX, old.rts.mTileY],
                    force: true,
                }
            }
            Self::Volcano { caster, kind, at } => {
                let caster = super::unit_queries::UnitQueries { unit: caster, class: None }.resolve(world);
                SiteInputs {
                    unit: None,
                    class: usize::try_from(kind).ok().and_then(|index| world.unit_classes().handle_at(index)),
                    player: PlayerHandle::from_u64(super::rec::player_handle_in(
                        world,
                        caster.unit().and_then(|u| u.rts.mPlayer),
                    )),
                    at,
                    force: true,
                }
            }
        }
    }
}

/// `EEStepAsideFromSite` stops at each movement. The original footprint
/// stays fixed, while commands, ownership and flying height are live.
pub(super) struct SiteClearance {
    site: SiteOccupants,
    player: Option<PlayerHandle>,
    class: Option<UnitClassHandle>,
    force: bool,
}

#[derive(Debug, PartialEq)]
pub struct SiteMove {
    pub player: Option<PlayerHandle>,
    pub class: Option<UnitClassHandle>,
    pub force: bool,
    pub complex: Option<UnitHandle>,
    pub id: i32,
    pub at: Tile,
}

impl SiteClearance {
    pub(super) fn new(
        reader: &mut dyn PlacementReader,
        unit: Option<UnitHandle>,
        (class, player, at): (Option<UnitClassHandle>, Option<PlayerHandle>, Tile),
        force: bool,
    ) -> Self {
        let tiles = if unit.is_some() {
            let mut tiles = Vec::new();
            let u = reader.record(unit);
            crate::units::uu::footprint_from(reader, u, &mut tiles);
            SiteTiles::Footprint(tiles.into_iter())
        } else {
            let size = UuClassView(reader.class_record_for(class).fields, class).tile_size();
            let half = floor_unsigned(size as f32 * 0.5) as i32;
            SiteTiles::square(at.map(|coordinate| coordinate.wrapping_sub(half)), size)
        };
        Self { site: SiteOccupants::new(reader, tiles), player, class, force }
    }

    pub(super) fn next_move(&mut self, reader: &mut dyn PlacementReader) -> Option<SiteMove> {
        while let Some(other) = self.site.next(reader) {
            let o = reader.record(other).0;
            if o.complex.is_none() || o.foundation {
                continue;
            }
            let c = reader.record(o.complex).0;
            if !UuView(o).is_valid() || o.tile == 0 || c.has_stats == 0 || c.class_fields.is_none() {
                continue;
            }
            let cc = UuView(c).class();
            if (cc.family() != UU_FAMILY_ANIMAL || c.stats_attack != 0.0) && !self.force {
                if o.player != self.player
                    && (o.player.is_none() || self.player.is_none() || reader.hostile(self.player, o.player_id))
                {
                    continue;
                }
                if !matches!(c.command, UU_ACTION_IDLE | UU_ACTION_WAIT_FOR_OPEN_POSITION | UU_ACTION_GATHER_RESOURCE) {
                    continue;
                }
            }
            if !cc.can_fly() || c.location[2] <= reader.height(c.tile) {
                return Some(SiteMove {
                    player: self.player,
                    class: self.class,
                    force: self.force,
                    complex: o.complex,
                    id: c.rts.mUnitID as i32,
                    at: self.site.at,
                });
            }
        }
        None
    }
}

// ---- the walls ----

/// Retain the note through all callbacks, but resolve membership again
/// after each assigned target. A callback can replace the next builder.
pub struct WallCrew {
    pub(super) group: u64,
    pub(super) count: i32,
    pub(super) note: super::uu_note::OpenNote,
}

impl WallCrew {
    fn select_builder(
        &self,
        reader: &mut dyn WorldSearch,
        index: i32,
        piece: Option<UnitHandle>,
        restart: &mut BTreeMap<u32, u64>,
        _sim_world: &crate::World,
    ) -> Option<UnitHandle> {
        let unit = reader.group_unit(self.group, index);
        let kind = reader.goal(unit);
        if kind != -1 && kind != UU_GOAL_BUILD_REPAIR {
            restart.insert(reader.id(unit), UnitHandle::opt_u64(unit));
        }
        reader.record_assignment(unit, piece);
        unit
    }
}

/// `EEBuildWall` (0x23e630): the wall pieces handed out to the group's builders: spread evenly first (the first
/// builder at the first piece, the last at the last), then every builder steps along (the first forward, the last
/// back, the others alternately further each way) until each piece has one; the builders that had another goal
/// start over (by unit id). An empty group or wall does nothing (the C++ loops forever or reads past the list).
/// Use the builder count sampled with the piece IDs for capture. Membership itself stays live.
pub fn build_wall<H: UuWorld + ?Sized>(h: &mut H, group: u64, pieces: &[u64], sim_world: &mut crate::World) {
    let n = pieces.len() as i32;
    let mut restart = BTreeMap::new();
    let (crew, mut first) = h.read_search(
        |reader| {
            let crew = reader.wall_crew(group, pieces);
            let first = (crew.count > 0 && n > 0)
                .then(|| crew.select_builder(reader, 0, UnitHandle::from_u64(pieces[0]), &mut restart, sim_world));
            (crew, first)
        },
        sim_world,
    );
    let units = crew.count;
    if units <= 0 || n == 0 {
        drop(crew.note.resume(sim_world));
        return;
    }
    let spacing = if units > 1 { ceil((n - 2) as f32 / (units - 1) as f32) } else { 0 };
    let mut counts = vec![0i32; n as usize];
    let mut targets = vec![0i32; units as usize];
    let mut steps = vec![0i32; units as usize];
    let mut assign = |h: &mut H, i: i32, piece: i32, targets: &mut [i32], steps: &mut [i32], counts: &mut [i32]| {
        // a target off the list (only an impossible spread) wraps instead of reading past it
        let piece = piece.rem_euclid(n);
        targets[i as usize] = piece;
        let target = pieces[piece as usize];
        let u = first.take().unwrap_or_else(|| {
            h.read_search(
                |reader| crew.select_builder(reader, i, UnitHandle::from_u64(target), &mut restart, sim_world),
                sim_world,
            )
        });
        h.add_build_target(u, UnitHandle::from_u64(target), sim_world);
        steps[i as usize] += 1;
        counts[piece as usize] += 1;
    };
    let mut next = 0;
    for i in 0..units {
        let piece = if i == 0 {
            0
        } else if i == units - 1 {
            n - 1
        } else {
            next += spacing;
            if next >= n {
                next = 0;
            }
            next
        };
        assign(h, i, piece, &mut targets, &mut steps, &mut counts);
    }
    while counts.contains(&0) {
        for j in 0..units {
            let old = targets[j as usize];
            let step = steps[j as usize];
            let mut new = if j == 0 {
                old + 1
            } else if j == units - 1 {
                old - 1
            } else if step % 2 == 0 {
                old + step
            } else {
                old - step
            };
            if new < 0 {
                new += n;
            }
            if new >= n {
                new -= n;
            }
            assign(h, j, new, &mut targets, &mut steps, &mut counts);
        }
    }
    for (_, u) in restart {
        h.restart_idle(UnitHandle::from_u64(u), sim_world);
    }
    drop(crew.note.resume(sim_world));
}

/// `EEShapeWall` (0x24e647): the piece's frame set and facing for its corner (`EEOrientWallPiece`).
pub fn shape_wall<H: UnitEdits + ?Sized>(
    h: &mut H,
    complex: Option<UnitHandle>,
    corner: i32,
    mut m: GeTransformation,
    sim_world: &mut crate::World,
) -> [[f32; 4]; 4] {
    let piece = wall_piece(corner);
    if piece.turns != 0 {
        m.set_orientation(RotationOrder::Ypr, piece.yaw, 0.0, 0.0);
    }
    h.set_animation(complex, piece.frame_set, sim_world);
    h.set_transformation(complex, &m, sim_world)
}

pub(super) struct WallClass {
    handle: Option<UnitClassHandle>,
    unit_type: u32,
    capture: crate::units::uu_line::CombatCapture,
}

impl WallClass {
    pub(super) fn read(reader: &mut dyn crate::units::uu::PlacementReader, handle: Option<UnitClassHandle>) -> Self {
        let unit_type = UuClassView(reader.class_record_for(handle).fields, handle).unit_type();
        Self { handle, unit_type, capture: reader.capture() }
    }

    pub(super) fn record_type(&self) -> i64 {
        if self.handle.is_none() {
            -2
        } else {
            i64::from(self.unit_type)
        }
    }
}

/// `EEPlanWall` (0x23ebb2) extends the initial line to nearby walls, then
/// places affordable pieces and reshapes existing ones. Keep the original
/// line and corners but recheck the live world after every placement or
/// animation. Junctions are determined only after all pieces are in place.
pub(super) struct WallPlan {
    class: Option<UnitClassHandle>,
    unit_type: u32,
    player: Option<PlayerHandle>,
    map: u64,
    tiles: std::vec::IntoIter<Tile>,
    corners: std::vec::IntoIter<i32>,
    existing: std::collections::VecDeque<u64>,
    placed: Vec<Tile>,
    reshaped: Option<u64>,
    foundation: bool,
    approved: Option<bool>,
}

pub(super) enum WallAction {
    CheckCost(Option<UnitClassHandle>),
    Place(Tile, i32),
    Shape(Option<UnitHandle>, i32, GeTransformation),
    Junction(Option<UnitHandle>),
}

impl WallPlan {
    pub(super) fn new(
        h: &mut impl UuHost,
        start: [f32; 2],
        end: [f32; 2],
        wall: WallClass,
        player: Option<PlayerHandle>,
        foundation: bool,
        sim_world: &crate::World,
    ) -> Self {
        let WallClass { handle: class, unit_type, capture } = wall;
        let line = wall_line(h, &capture, start.map(trunc_long), end.map(trunc_long));
        let mut tiles = Vec::new();
        extend_wall_line(h, &line, player, unit_type, &mut tiles, sim_world);
        let (map, corners) = h.read_placement(
            |reader| {
                let map = reader.map_handle();
                (map, wall_pieces_in(reader, map, &tiles))
            },
            sim_world,
        );
        Self {
            class,
            unit_type,
            player,
            map,
            tiles: tiles.into_iter(),
            corners: corners.into_iter(),
            existing: Default::default(),
            placed: Vec::new(),
            reshaped: None,
            foundation,
            approved: None,
        }
    }

    pub(super) fn priced(&mut self, approved: bool) {
        self.approved = Some(approved);
    }

    pub(super) fn next(
        &mut self,
        reader: &mut impl WorldSearch,
        skip_player_checks: bool,
        sim_world: &crate::World,
    ) -> Option<WallAction> {
        if let Some(complex) = self.reshaped.take() {
            if reader.record(UnitHandle::from_u64(complex)).animation() != 0xb {
                self.existing.push_back(complex);
            }
        }
        while !self.tiles.as_slice().is_empty() {
            let allowed = if self.foundation {
                let Some(result) = self.approved.take() else { return Some(WallAction::CheckCost(self.class)) };
                result
            } else {
                true
            };
            let at = self.tiles.next()?;
            let corner = self.corners.next().expect("one corner per wall tile");
            if allowed {
                let site = PlacementSite::read(reader, self.unit_type as i32, at);
                if check_site(reader, self.player, None, site, skip_player_checks, false, &mut None, sim_world) {
                    self.placed.push(at);
                    return Some(WallAction::Place(at, corner));
                }
            }
            if reader.tile_handle(self.map, at) == 0 {
                continue;
            }
            let piece = tile_unit_of_type_in(reader, at, self.unit_type, Some(self.player));
            if piece.is_none() {
                continue;
            }
            let p = reader.record(piece);
            let complex = p.0.complex;
            if complex.is_none() {
                continue;
            }
            let pc = p.class();
            if p.hit_points() > 0 && p.0.player == self.player && pc.is_wall() && pc.category() != UU_CATEGORY_GATE {
                self.reshaped = Some(UnitHandle::opt_u64(complex));
            }
            return Some(WallAction::Shape(complex, corner, reader.transform(complex)));
        }
        while let Some(unit) = self.existing.pop_front() {
            if wall_junction(reader, UnitHandle::from_u64(unit), &self.placed, self.player, self.map) {
                return Some(WallAction::Junction(UnitHandle::from_u64(unit)));
            }
        }
        None
    }

    pub(super) fn apply(
        &self,
        h: &mut impl UuWorld,
        action: WallAction,
        placement: &mut WallPlacement<'_>,
        out: &mut Vec<u64>,
        sim_world: &mut crate::World,
    ) {
        match action {
            WallAction::Place([x, y], corner) => {
                out.push(UnitHandle::opt_u64(h.make_wall_piece(
                    self.class,
                    self.player,
                    x,
                    y,
                    corner,
                    placement,
                    sim_world,
                )));
            }
            WallAction::Shape(complex, corner, transform) => {
                shape_wall(h, complex, corner, transform, sim_world);
            }
            WallAction::Junction(unit) => install_junction(h, unit, sim_world),
            WallAction::CheckCost(_) => unreachable!("cost checks run in the player edit"),
        }
    }
}

// ---- the scenario editor's placement ----

/// `EEEditorCanPlace` (0x24f4f2): whether the scenario editor (free camera) may place a unit of the type at the tile:
/// into the player's transport under the mouse; else on a terrain the class allows, flat unless it builds on
/// elevation, without a blocking unit, and (a one-tile path point or complex unit) apart from the units around
/// (`editor_spacing_clear`); a land building or the type 0x167 anywhere on the map; never next to the map's edge.
pub(super) fn editor_can_place<R: WorldSearch>(
    reader: &mut R,
    player: Option<PlayerHandle>,
    at: [f32; 3],
    site: PlacementSite,
    sim_world: &crate::World,
) -> bool {
    let PlacementSite { position: [x, y], unit_type, class: c, map, tile } = site;
    if unit_type as i32 != ee_data::known::unit::X_CAMERA_OBJECT {
        if tile == 0 {
            return false;
        }
        if !reader.editor_transport_takes(player, unit_type) {
            let class = UuClassView(c.fields, c.obj);
            if !class.terrain(reader.surface(tile)) || (!class.builds_on_elevation() && !reader.flat_site([x, y])) {
                return false;
            }
            let occupants = reader.tile_occupants(tile);
            let check = super::uu::StandingCheck { player, unit_type, ignore_owner: false };
            if super::uu::collect_standing(reader, &check, &occupants, 2, &mut Vec::new()) {
                return false;
            }
            if class.tile_size() <= 1
                && c.land_building == 0
                && (class.unit_type() == super::uu::k::UU_TYPE_PATH_POINT || class.is_complex() == 1)
                && !editor_spacing_clear(reader, class, at, x, y, sim_world)
            {
                return false;
            }
        }
    }
    reader.tile_handle(map, [x + 1, y]) != 0
        && reader.tile_handle(map, [x - 1, y]) != 0
        && reader.tile_handle(map, [x, y + 1]) != 0
        && reader.tile_handle(map, [x, y - 1]) != 0
}

pub(super) fn spacing_candidates(
    [x, y]: [i32; 2],
    size: i32,
    mut collect: impl FnMut(i32, i32, &mut Vec<u64>),
) -> Vec<u64> {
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
        if u == 0 {
            continue;
        }
        let p = reader.placement_position(UnitHandle::from_u64(u));
        let (record, overlap) = reader.placed(UnitHandle::from_u64(u), Some(Overlap::Set(class.overlap_unit_set())));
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
        if tile == 0 {
            return Self::default();
        }
        let ground = Some(reader.height(tile));
        for wall in reader.occupants(map, at) {
            if wall == 0 {
                continue;
            }
            let unit = reader.record(UnitHandle::from_u64(wall));
            if unit.class().is_wall() && !reader.passable(UnitHandle::from_u64(wall), None) {
                return Self { ground, wall: UnitHandle::from_u64(wall), placed: unit.on_map() };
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
    from: u64,
    to: u64,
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
    if from == 0 || to == 0 {
        return (false, None, 0, 0);
    }
    let line = reader.obstruction_line(&capture, [x1, y1], [x2, y2]);
    scan_line(reader, [x1, y1], [x2, y2], from, &line)
}

fn scan_line(
    reader: &mut dyn PlacementReader,
    [x1, y1]: Tile,
    [x2, y2]: Tile,
    from: u64,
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
    let window = SearchWindow { map: UnitHandle::opt_u64(map.handle), bounds: [left, top, right, bottom] };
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

// ---- the sound ----

/// Values maintained by the renderer and camera control.
pub struct SoundProjection {
    pub screen: [f32; 3],
    pub depth: f32,
    pub y_clip: f32,
    pub zoom: f32,
}

/// Use the frame's inverse transform and scales, but the live game
/// clipping plane, projection mode and camera zoom.
pub fn project_sound(view: &crate::world::camera_targets::CameraView, at: [f32; 3]) -> SoundProjection {
    let point = view.frame.camera_inverse.apply_point(vec3(at));
    let (game, orthographic) = &view.game;
    let (p, depth) = view.frame.normalize_camera_point(point, !orthographic);
    let scale = if depth != 0.0 { 1.0 / depth } else { 1.0 };
    SoundProjection {
        screen: [p.x * scale, p.y * scale, p.z * scale],
        depth,
        y_clip: game.y_clipping_plane,
        zoom: view.zoom,
    }
}

/// Project only sources on a tile the player can see.
pub fn sound_view(camera: Option<[f32; 3]>, project: impl FnOnce() -> SoundProjection) -> EeUnitsUuSoundView {
    let Some(camera) = camera else { return EeUnitsUuSoundView::default() };
    let SoundProjection { screen, depth, y_clip, zoom } = project();
    EeUnitsUuSoundView { seen: 1, screen, depth, camera, y_clip, zoom }
}

/// `EEComputeSoundParameters` (0x2449ca): the volume, pan and pitch (always 1) of a sound at `location`, as the
/// camera hears it: silent off a tile the current player sees; panned outside the screen's middle half; faded off
/// screen, behind the camera and past the far distance (the port's: the far fade grows with a zoom past 100%).
pub fn sound_parameters(v: &EeUnitsUuSoundView, volume: f32, location: [f32; 3]) -> [f32; 3] {
    if v.seen == 0 {
        return [0.0, 0.0, 1.0];
    }
    let pan_scale = 1.0 / (1.0 - PAN_DEAD_ZONE);
    let edge_scale = 1.0 / EDGE_FALLOFF;
    let behind_scale = 1.0 / BEHIND_LIMIT;
    let height = v.y_clip;
    let mut scale = 1.0f32;
    let mut vertical = 1.0f32;
    let mut pan = 0.0f32;
    let screen = v.screen;
    let x = if v.depth < 0.0 { -screen[0] } else { screen[0] };
    if x < -PAN_DEAD_ZONE {
        pan = -((-x - PAN_DEAD_ZONE) * pan_scale);
    } else if x > PAN_DEAD_ZONE {
        pan = (x - PAN_DEAD_ZONE) * pan_scale;
    }
    if vec3(v.camera).distance_to_squared(vec3(location)) > 25.0 {
        if screen[0] < -1.0 {
            scale = 1.0 - (-screen[0] - 1.0) * edge_scale;
        } else if screen[0] > 1.0 {
            scale = 1.0 - (screen[0] - 1.0) * edge_scale;
        }
        if -height > screen[1] {
            vertical = 1.0 - (-screen[1] - height) * edge_scale;
        } else if v.y_clip < screen[1] {
            vertical = 1.0 - (screen[1] - height) * edge_scale;
        }
        if vertical < scale {
            scale = vertical;
        }
    }
    if v.depth < 0.0 {
        let behind = -v.depth;
        vertical = if behind > BEHIND_LIMIT { 0.0 } else { 1.0 - behind_scale * behind };
    } else {
        let reach = if v.zoom > 1.0 { v.zoom } else { 1.0 };
        if v.depth >= 27.0 * reach {
            vertical = (35.0 * reach - v.depth) * (0.125 / reach);
        }
    }
    if vertical < scale {
        scale = vertical;
    }
    let p = if pan < 1.0 { pan } else { 1.0 };
    let s = if scale < 1.0 { scale } else { 1.0 };
    [(if s > 0.0 { s } else { 0.0 }) * volume, if p > -1.0 { p } else { -1.0 }, 1.0]
}

/// `EEGetDopplerPitch` (0x242110): the pitch of a moving unit's sound against the camera (`camera`): the relativistic
/// Doppler factor of its speed (`velocity`, in its frame `location`) along the direction to the camera. None (the
/// pitch unchanged) when silent or still.
pub fn doppler_pitch(volume: f32, velocity: f32, location: &GeTransformation, camera: [f32; 3]) -> Option<f32> {
    if !(volume > 0.0) || !(velocity > 0.0) {
        return None;
    }
    let position = [location.m[0][3], location.m[1][3], location.m[2][3]];
    let mut to_camera = GeVector { x: camera[0] - position[0], y: camera[1] - position[1], z: camera[2] - position[2] };
    zero_or_normalize(&mut to_camera);
    let mut heading = location.apply_vector(GeVector { x: 0.0, y: velocity, z: 0.0 });
    zero_or_normalize(&mut heading);
    let cosine = heading.dot(to_camera);
    let ratio = velocity * 0.05;
    let gamma = sqrt(1.0 - velocity * velocity * 0.0025);
    Some(gamma / (1.0 - ratio * ((ratio + cosine) / (1.0 - ratio * cosine))))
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
    ) -> (Option<PlayerHandle>, u32) {
        let player = super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(container)).resolve_key(world);
        let resource = world.units().get_by_handle(carrier).map_or(0, |u| u.unit.mResourceType);
        if let Some(player) = player {
            super::player_kind::add_resource_in(world, player, resource as i32, self.amount);
        }
        (player, resource)
    }

    pub(super) fn finish(self, world: &mut crate::World, container: Option<UnitHandle>, carrier: Option<UnitHandle>) {
        if self.series != 0 {
            super::player_stats::series(
                super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(container)),
                self.series,
            )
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
    let class = |h: &mut H, unit_type: i32| {
        let c = h.class_at(unit_type as usize).unwrap_or_default();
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
    let (last, target) = if kind == UU_RESOURCE_GOLD
        || kind == UU_RESOURCE_IRON
        || kind == UU_RESOURCE_STONE
        || kind == UU_RESOURCE_FOOD
    {
        let (last, target) = h.last_resource(unit);
        (last, Some(target))
    } else {
        (None, None)
    };
    if (kind == UU_RESOURCE_GOLD || kind == UU_RESOURCE_IRON || kind == UU_RESOURCE_STONE)
        && last.is_some()
        && h.distance_squared_to_unit(container, last) <= 20.0
    {
        let settlement = class(h, UU_TYPE_SETTLEMENT);
        let town_center = class(h, UU_TYPE_TOWN_CENTER);
        let capitol = class(h, UU_TYPE_CAPITOL);
        let (first, second) = levels(settlement.garrison_capacity(), town_center.garrison_capacity());
        let third = (level as u32).wrapping_sub(second).wrapping_sub(first as u32);
        bonus = third as f32 * capitol.garrison_bonus()
            + town_center.garrison_bonus() * (second as i32) as f32
            + settlement.garrison_bonus() * first as f32;
        near = true;
    } else if kind == UU_RESOURCE_FOOD
        && last.is_some()
        && h.record(last).class().unit_type() == UU_TYPE_FARM
        && {
            let t = UuView(c).class().unit_type() as i32;
            t == UU_TYPE_GRANARY_IMPROVED || t == UU_TYPE_GRANARY
        }
        && h.distance_squared_to_unit(container, last) <= 20.0
    {
        let granary = class(h, UU_TYPE_GRANARY);
        let improved = class(h, UU_TYPE_GRANARY_IMPROVED);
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
        UU_RESOURCE_FOOD => 7,
        UU_RESOURCE_WOOD => 8,
        UU_RESOURCE_STONE => 10,
        UU_RESOURCE_GOLD => 9,
        UU_RESOURCE_IRON => 0xb,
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

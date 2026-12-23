//! The unit utilities' placement and path leaves (the unit utilities lane, round 1, second part): the site test of a
//! unit type on a tile and its rectangles, a ship's path smoothing, and the launch place and facing of a unit leaving
//! a dock or carrier. The dock search uses borrowed terrain for the entire launch.

// the C++'s negated float comparisons kept as written (a NaN); `c_long` casts needed on LP64
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::unnecessary_cast)]
use crate::astar::cm_query::PathRegion;
use crate::ids::{MapHandle, PlayerHandle, TileHandle, UnitClassHandle, UnitHandle};
use crate::units::uu::k::{UU_MOVEMENT_SEA, UU_MOVEMENT_SPACE};
use crate::units::uu::{
    can_stand_at, collect_standing, units_on_in, units_on_tiles_in, PlacementReader, SearchHost, SearchTerrain,
    StandingCheck, UuClassView, UuView,
};
use crate::units::uu_tiles::{tile_direction, tile_in_direction, turn_direction, Tile};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::{floor, floor_unsigned, lrintf, um_arctan2, um_cos, um_sin};

const TERRAIN_DEEP_WATER: i32 = 1;
const TERRAIN_SPACE: i32 = 12;
const CONTINENT_WATER: u8 = 2;
const CONTINENT_SPACE: u8 = 4;
const GOAL_ATTACK_UNIT: i32 = 2;
const TYPE_NAVY_YARD: u32 = ee_data::known::unit::B_NAVY_YARD as u32;
const TYPE_DOCK: u32 = ee_data::known::unit::B_DOCK as u32;
const FAMILY_FISH: u32 = 0x12;
const TWO_PI: f32 = 6.283_185_5;
const HALF_PI: f32 = 1.570_796_4;

// ---- the site test ----

pub(super) struct PlacementSite {
    pub(super) position: Tile,
    pub(super) unit_type: i32,
    pub(super) class: crate::units::uu::EeUnitsUuClass,
    pub(super) map: Option<MapHandle>,
    pub(super) tile: Option<TileHandle>,
}

impl PlacementSite {
    pub(super) fn read(reader: &mut dyn crate::units::uu::PlacementReader, unit_type: i32, position: Tile) -> Self {
        let map = reader.map_handle();
        let class = reader.class_at(unit_type as usize).unwrap_or_default();
        let tile = reader.tile_handle(map, position);
        Self { position, unit_type, class, map, tile }
    }
}

/// `EECanPlaceUnitOnTile` (0x24f264): whether a unit of `unit_type` may be placed at (`x`, `y`): on the map; for a
/// land class, reachable from `unit`'s continent, or (unless `skip_player_checks`) the player's selection's; seen by
/// a player that keeps a visibility map; four neighbours on the map; a terrain the class takes, flat unless it builds
/// on elevation; no blocking unit on the tile. `flag` gets whether units must make way (written only then, as the C++
/// wrote its `bool&`).
#[allow(clippy::too_many_arguments)]
pub fn can_place_unit_on_tile<H: SearchHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    unit_type: i32,
    x: i32,
    y: i32,
    skip_player_checks: bool,
    ignore_owner: bool,
    flag: &mut Option<bool>,
    sim_world: &crate::World,
) -> bool {
    h.search_terrain(|reader| {
        let site = PlacementSite::read(reader, unit_type, [x, y]);
        check_site(reader, player, unit, site, skip_player_checks, ignore_owner, flag, sim_world)
    })
}

/// Reachability, visibility, terrain and both blocker passes read the same
/// tile. No gameplay callback occurs between them.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_site(
    h: &mut dyn SearchTerrain,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    site: PlacementSite,
    skip_player_checks: bool,
    ignore_owner: bool,
    flag: &mut Option<bool>,
    _sim_world: &crate::World,
) -> bool {
    let PlacementSite { position: [x, y], unit_type, class, map, tile } = site;
    let Some(tile) = tile else { return false };
    let cls = UuClassView(class.fields, None);
    let continent = h.build_continent([x, y]);
    if !cls.terrain(TERRAIN_DEEP_WATER) && !cls.terrain(TERRAIN_SPACE) {
        if unit.is_some() {
            let to = if continent != 0 { h.build_region(continent) } else { None };
            let u = h.record(unit);
            let id = h.build_continent([u.tile_x(), u.tile_y()]);
            let from = if id != 0 { h.build_region(id) } else { None };
            if !h.connected_for(unit, [from, to]) {
                return false;
            }
        } else if !skip_player_checks && player.is_some() {
            if let Some((from, category)) = h.selected_region(player) {
                if (category != CONTINENT_WATER && !cls.terrain(TERRAIN_DEEP_WATER))
                    || (category != CONTINENT_SPACE && !cls.terrain(TERRAIN_SPACE))
                {
                    let flags = h.citizen_flags(player);
                    let to = h.build_region(continent);
                    if !h.connected([Some(from), to], flags) {
                        return false;
                    }
                }
            }
        }
    }
    if (!skip_player_checks && player.is_some() && !h.placement_visible(tile, player))
        || h.tile_handle(map, [x + 1, y]).is_none()
        || h.tile_handle(map, [x - 1, y]).is_none()
        || h.tile_handle(map, [x, y - 1]).is_none()
        || h.tile_handle(map, [x, y + 1]).is_none()
        || !cls.terrain(h.surface(tile))
        || (!cls.builds_on_elevation() && !h.flat_site([x, y]))
    {
        return false;
    }
    let occupants = h.occupants(map, [x, y]);
    let check = StandingCheck { player, unit_type, ignore_owner };
    let mut units = Vec::new();
    if collect_standing(h, &check, &occupants, 2, &mut units) {
        return false;
    }
    *flag = Some(collect_standing(h, &check, &occupants, 1, &mut units));
    true
}

/// `EEPlayerBlockTakes` walks columns, stopping at the first refusal.
pub fn block_takes(
    h: &mut dyn SearchTerrain,
    player: Option<PlayerHandle>,
    unit_type: i32,
    [x, y]: Tile,
    [width, height]: Tile,
    ignore_owner: bool,
    sim_world: &crate::World,
) -> bool {
    for tx in x..x + width {
        for ty in y..y + height {
            let site = PlacementSite::read(h, unit_type, [tx, ty]);
            if !check_site(h, player, None, site, false, ignore_owner, &mut None, sim_world) {
                return false;
            }
        }
    }
    true
}

// ---- a ship's path ----

/// A missing center (-1) is not positive. Missing corners still block the path.
/// Tile division must truncate toward zero even at the map edges.
pub(super) fn naval_occupied([x, y]: [i32; 2], size: i32, mut count: impl FnMut(i32, i32) -> i32) -> bool {
    count(x / size, y / size) > 0
        || count((x - 2) / size, (y - 2) / size) != 0
        || count((x + 2) / size, (y - 2) / size) != 0
        || count((x + 2) / size, (y + 2) / size) != 0
        || count((x - 2) / size, (y + 2) / size) != 0
}

/// UUTL 1 encloses the entire smoothing walk, including every CBTL
/// line. Close the note before publishing the adjusted waypoints.
pub(super) fn adjust_naval_path(
    world: &crate::World,
    unit: Option<UnitHandle>,
    path: &mut Vec<[f32; 3]>,
    smooth: bool,
) {
    let id = super::uu_note::noted_unit(world, unit);
    let n = super::uu_note::Note::begin(world, 1);
    n.i(id).ps(path).i(i64::from(smooth));
    if smooth {
        let kept = naval_path(&mut super::uu_cases::View(world), unit, path);
        *path = kept.into_iter().map(|i| path[i as usize]).collect();
    }
    if n.on() {
        n.ps(path);
    }
}

/// `EEAdjustNavalPath`'s smoothing (0x23df77): the indices of the path points kept: the first, every point the line
/// from the last kept one would cut too close to land (or past a unit, or when chasing a target within range of the
/// path's end, or within the first four, or after three dropped), and the last. `path` is the points' (x, y).
pub(super) fn naval_path(h: &mut dyn PlacementReader, unit: Option<UnitHandle>, path: &[[f32; 3]]) -> Vec<u32> {
    let count = path.len() as i32;
    let mut kept = Vec::new();
    if count <= 0 {
        return kept;
    }
    kept.push(0);
    let mut start_y = floor(path[0][1]);
    let mut start_x = floor(path[0][0]);
    let mut skipped = 0;
    let mut skipping = false;
    let stands = |h: &mut dyn PlacementReader, t: Tile| can_stand_at(h, t, unit);
    let mut i = 1;
    while i < count - 1 {
        let keep = 'test: {
            if i <= 4 || skipped > 3 || !super::waypoints::straight_through(path, i as usize) {
                break 'test true;
            }
            if h.goal(unit) == GOAL_ATTACK_UNIT && count as f32 - h.range(unit) > i as f32 {
                break 'test true;
            }
            let y = floor(path[i as usize][1]);
            let x = floor(path[i as usize][0]);
            if h.naval_obstacle([x, y]) {
                break 'test true;
            }
            let mut blocked = false;
            if !skipping && (x == start_x || y == start_y) {
                break 'test false;
            }
            let current = [start_x, start_y];
            let line = if skipping {
                super::uu_line::tile_line_recorded(
                    crate::app::capture_record::Record::commit,
                    &h.capture(),
                    current,
                    [x, y],
                    false,
                    true,
                )
            } else {
                Vec::new()
            };
            for (tx, ty) in line.into_iter().skip(1) {
                let step = [tx, ty];
                if blocked {
                    break 'test true;
                }
                blocked = !stands(h, step);
                if !blocked {
                    let direction = tile_direction(current[0], current[1], step[0], step[1]);
                    let side = tile_in_direction(current[0], current[1], turn_direction(direction, 1, true), 1);
                    blocked = !stands(h, side);
                    if !blocked {
                        let side = tile_in_direction(current[0], current[1], turn_direction(direction, 1, false), 1);
                        blocked = !stands(h, side);
                    }
                }
            }
            if blocked {
                break 'test true;
            }
            let direction = tile_direction(current[0], current[1], x, y);
            let side = tile_in_direction(current[0], current[1], turn_direction(direction, 1, true), 1);
            let mut keep = !stands(h, side);
            if !keep {
                let side = tile_in_direction(current[0], current[1], turn_direction(direction, 1, false), 1);
                keep = !stands(h, side);
            }
            keep
        };
        if keep {
            kept.push(i as u32);
            skipped = 0;
            skipping = false;
            start_x = floor(path[i as usize][0]);
            start_y = floor(path[i as usize][1]);
        } else {
            skipped += 1;
            skipping = true;
        }
        i += 1;
    }
    if count > 1 {
        kept.push((count - 1) as u32);
    }
    kept
}

// ---- a unit leaving a dock ----

/// All reads in a launch search use the same producer, map, and continent tables.
pub(super) trait DockTerrain: SearchTerrain {
    fn dock_line(
        &mut self,
        capture: &crate::units::uu_line::CombatCapture,
        from: Tile,
        to: Tile,
        thin: bool,
    ) -> Vec<Tile>;
    fn open_water_tile(&mut self, mesh: [u32; 2], shore: Tile) -> bool;
    fn footprint_continent(&mut self, complex: Option<UnitHandle>, kind: PathRegion) -> u16;
    fn clear_channel(&mut self, tiles: &[Tile], kind: PathRegion) -> bool;
}

/// `EEGetFanTiles` (0x24b3ed): the tile lines from the centre's tile out to `radius` at `steps + 1` angles from `from`
/// to `to` (a line only when both ends moved on), sorted (`U2DPoint`'s order: lower y, then higher x) and unique.
pub(super) fn fan_tiles<H: DockTerrain>(
    h: &mut H,
    capture: &crate::units::uu_line::CombatCapture,
    center: [f32; 2],
    radius: f32,
    mut from: f32,
    to: f32,
    steps: i32,
) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    let mut last_x = 0;
    let mut last_y = 0;
    let y = floor(center[1]);
    let x = floor(center[0]);
    let step = (to - from) / steps as f32;
    let mut i = steps;
    while i >= 0 {
        let end_x = floor(um_cos(from) * radius + x as f32);
        let end_y = floor(um_cos(HALF_PI - from) * radius + y as f32);
        if end_x != last_x && end_y != last_y {
            out.extend(h.dock_line(capture, [x, y], [end_x, end_y], false));
            last_x = end_x;
            last_y = end_y;
        }
        from += step;
        i -= 1;
    }
    // a total order: any sort gives the same list
    out.sort_by(|a, b| (a[1], std::cmp::Reverse(a[0])).cmp(&(b[1], std::cmp::Reverse(b[0]))));
    out.dedup();
    out
}

/// The producer's complex body may be distinct from the original unit that
/// receives the launch yaw. Read both from one generation of the arena.
pub(super) struct DockSite {
    pub actor: UuView,
    pub class: UuClassView,
    producer: UuView,
    capture: crate::units::uu_line::CombatCapture,
}

impl DockSite {
    pub(super) fn read(
        reader: &mut dyn crate::units::uu::PlacementReader,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
    ) -> Self {
        let class = UuClassView(reader.class_record_for(class).fields, class);
        let actor = reader.record(unit);
        let capture = reader.capture();
        let producer = if actor.0.complex == unit { actor } else { reader.record(actor.0.complex) };
        Self { actor, class, producer, capture }
    }
}

pub(super) struct DockLaunch {
    pub found: bool,
    pub yaw: Option<f32>,
}

impl DockLaunch {
    /// The launch changes the original unit. The capture instead reads
    /// the producer linked to it after the yaw update.
    pub(super) fn finish(&self, step: super::step::UnitStep<'_>, recording: bool) -> Option<f32> {
        if let Some(yaw) = self.yaw {
            super::uc_body::UnitEdit::LaunchYaw(yaw).apply_in(step.world, step.handle);
        }
        recording.then(|| {
            crate::world::UnitView::from_world_handle(step.world, step.handle)
                .and_then(|u| u.complex_unit_in(step.world))
                .map_or(0., |c| c.complex_fields().mLaunchYaw)
        })
    }
}

/// `EEGetDockShipPlacement` (0x24286a): the launch place and facing of a unit of the class leaving the unit (a dock or
/// carrier): unless `facing_only`, first a free space tile off shore within six rings around its exit point, in
/// fifteen-degree steps both ways off its facing; then from the facing toward `point` (`face_point`) or past its last
/// launch yaw, the yaw turned in steps until the line out to the class's reach stays on one continent and area, off
/// shore, with no sea (or space) unit, dock or navy yard in the fan or across the class's width (five full turns at
/// most, each a degree further on). `m` gets the place and yaw; the result carries any pending launch yaw.
pub(super) fn dock_ship_placement<H: DockTerrain>(
    h: &mut H,
    point: [f32; 3],
    site: DockSite,
    face_point: bool,
    facing_only: bool,
    m: &mut GeTransformation,
) -> DockLaunch {
    let DockSite { actor, class: cls, producer: me, capture } = site;
    let complex = actor.0.complex;
    let mut found = false;
    let mut count = 0;
    let kind = if facing_only { PathRegion::WaterBody } else { PathRegion::Space };
    let offset = me.class().tile_size().max(1) as f32 * 0.5;
    let (mut x, mut y) = (me.tile_x() as f32 + offset, me.tile_y() as f32 + offset);
    if !facing_only {
        let location = h.transform(complex);
        let facing = um_arctan2(location.m[1][0], location.m[0][0]);
        let mut try_x = x;
        let mut try_y = y;
        let mut free = false;
        let mut i = 0;
        while i < 6 && !free {
            let ring = i as f32;
            for j in 0..=6 {
                let offset = j as f32 * 0.261_799_4;
                let angle = offset + facing;
                try_x = x - um_sin(angle) * ring;
                try_y = um_cos(angle) * ring + y;
                if open_water(h, try_x, try_y) {
                    free = true;
                    break;
                }
                let other = facing - offset;
                try_x = x - um_sin(other) * ring;
                try_y = um_cos(other) * ring + y;
                if open_water(h, try_x, try_y) {
                    free = true;
                    break;
                }
            }
            i += 1;
        }
        if free {
            x = try_x;
            y = try_y;
        }
    }
    let center = [x, y];
    let radius = cls.outer();
    let half = radius * 0.5;
    let inner = if half > 1.0 { half } else { 1.0 };
    let distance = half * 0.5 + (if half > 1.5 { half } else { 1.5 }) + 0.5;
    let step = inner / distance * 0.5;
    let mut yaw = if face_point {
        let at = me.0.location;
        um_arctan2(point[1] - at[1], point[0] - at[0])
    } else {
        me.launch_yaw() + step
    };
    let end = yaw + TWO_PI;
    let continent =
        if !facing_only { h.continent_of([floor(x), floor(y)], kind) } else { h.footprint_continent(complex, kind) };
    let mut own = Vec::new();
    'search: loop {
        if !((count as f32) < 5.0) {
            break;
        }
        while yaw < end {
            let cos = um_cos(yaw);
            let sin = um_sin(yaw);
            m.m[0][3] = cos * distance + x;
            m.m[1][3] = sin * distance + y;
            let reach = distance + half;
            let end_x = lrintf(reach * cos + x);
            let end_y = lrintf(reach * sin + y);
            let here = h.continent_of([floor(m.m[0][3]), floor(m.m[1][3])], kind);
            let mut line = h.dock_line(&capture, [floor(x), floor(y)], [end_x, end_y], true);
            crate::units::uu::footprint_from(h, me, &mut own);
            line.retain(|t| !own.contains(t));
            if here == continent && continent != 0 && h.clear_channel(&line, kind) {
                let fan = fan_tiles(h, &capture, center, distance + 2.5, yaw - step, step + yaw, lrintf(radius * 3.0));
                let mut units = Vec::new();
                units_on_tiles_in(h, &fan, &mut units);
                let mut more = Vec::new();
                units_on_in(h, &[[floor(m.m[0][3]), floor(m.m[1][3])]], &mut more);
                units.extend_from_slice(&more);
                if !more.is_empty() && units.len() > 1 {
                    crate::units::uu::sort_unique_by_id_descending(h, &mut units);
                }
                m.set_orientation(RotationOrder::Ypr, yaw - HALF_PI, 0.0, 0.0);
                let mut direction = m.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
                direction.normalize();
                let length = cls.inner() + 1.0;
                direction.x *= length;
                direction.y *= length;
                direction.z *= length;
                let width = Ge3DLine { start: Ge3DPoint { x: m.m[0][3], y: m.m[1][3], z: m.m[2][3] }, direction };
                let front = width.point_at(0.5);
                let back = width.point_at(-0.5);
                let across =
                    h.dock_line(&capture, [floor(front.x), floor(front.y)], [floor(back.x), floor(back.y)], false);
                let mut more = Vec::new();
                units_on_in(h, &across, &mut more);
                units.extend_from_slice(&more);
                if !more.is_empty() && units.len() > 1 {
                    crate::units::uu::sort_unique_by_id_descending(h, &mut units);
                }
                let mut blocked = false;
                for &u in &units {
                    if blocked {
                        break;
                    }
                    let other = h.record(Some(u));
                    let oc = other.class();
                    let domain = if facing_only { UU_MOVEMENT_SEA } else { UU_MOVEMENT_SPACE };
                    blocked = (other.hit_points() > 0
                        && oc.domains() & domain != 0
                        && !oc.is_decoration()
                        && oc.family() != FAMILY_FISH)
                        || (Some(u) != complex && (oc.unit_type() == TYPE_NAVY_YARD || oc.unit_type() == TYPE_DOCK));
                }
                found = !blocked;
                if found {
                    break 'search;
                }
            }
            yaw += step * 2.0;
        }
        count += 1;
        yaw = 0.0174 + yaw - TWO_PI;
    }
    while yaw > TWO_PI {
        yaw -= TWO_PI;
    }
    let next = if found {
        m.set_orientation(RotationOrder::Ypr, yaw - HALF_PI, 0.0, 0.0);
        step + yaw
    } else {
        0.0174 + step + yaw
    };
    DockLaunch { found, yaw: (next != me.launch_yaw()).then_some(next) }
}

/// The exit search's test: a valid space tile of the mesh that is no shore tile.
fn open_water<H: DockTerrain>(h: &mut H, x: f32, y: f32) -> bool {
    let (ux, uy) = (floor_unsigned(x), floor_unsigned(y));
    h.open_water_tile([ux, uy], [floor(x), floor(y)])
}

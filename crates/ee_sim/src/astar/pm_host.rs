//! The path manager's host operations that read the world (`EEPathManagerHost` and `EEPathBoundedHost` of
//! EEPathManager.cpp, AI Thread cluster round 6): the units' ids, tiles, players and classes through the world
//! views (`crate::world`), the continent manager's sub sectors from its record, the searches' views, the blocked
//! tiles of a sea walker and the capture records. Game-owned terrain
//! lookups use the typed callbacks installed with the path manager.

use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
use crate::astar::continent_grid::EePoint;
use crate::astar::graph_search::{
    EE_PATH_GRAPH_ENDS, EE_PATH_GRAPH_OBJECT, EE_PATH_GRAPH_REVS_WORLD, EE_PATH_SS_INFO, EE_PATH_SS_IS_NEIGHBOR,
    EE_PATH_SS_NEIGHBOR,
};
use crate::astar::path_search::{
    EE_PATH_BLOCKED_TILES, EE_PATH_GOAL_UNIT, EE_PATH_UNIT_TILES, EE_PATH_VIEW_FREE, EE_PATH_VIEW_NEW,
};
use crate::astar::pm::*;
use crate::astar::pm_bounded::{
    EE_PATH_CAPTURE_ACTIVE, EE_PATH_CAPTURE_COMMIT, EE_PATH_MAP_SIZE, EE_PATH_UNIT_LOCATION, EE_PATH_UNIT_TILE,
};
use crate::astar::world_view::read_world;
use crate::world::UnitView;
#[cfg(not(test))]
use crate::world::WorldRead;

/// `kMovementSea`
const MOVEMENT_SEA: u8 = 4;
/// `kUnitCategory*`: the walkers below the water, a naval building
const CATEGORY_SUBMERGED_NAVAL: u64 = 0xa;
const CATEGORY_NAVAL_BUILDING: u64 = 0x15;
const CATEGORY_SEA_ANIMAL: u64 = 0x1b;
/// `EEUnitClass::IsTransport`'s categories
const TRANSPORT_CATEGORIES: [u64; 5] = [0x10, 0x11, 0x12, 0x21, 0x1d];

#[cfg(not(test))]
fn token() -> WorldRead {
    // SAFETY: the manager's calls run on the simulation thread, which holds the world (the C++ host read it so)
    crate::astar::world_view::token()
}

#[cfg(not(test))]
fn unit<'t>(t: &'t WorldRead, h: u64) -> Option<UnitView<'t>> {
    crate::astar::world_view::unit_view(t, h)
}

fn cm_table(t: EeAStarCmTable) -> &'static [u64] {
    match crate::astar::world_view::cm() {
        Some(r) => &r.tables().tables[t as usize],
        None => &[],
    }
}

fn cm_record() -> Option<&'static EeAStarCmRecord> {
    crate::astar::world_view::cm()
}

/// `U2DPoint<long>::DistanceTo`: the root of the squared distance, truncated.
pub(crate) fn tile_distance(from: (i64, i64), to: (i64, i64)) -> i64 {
    let dx = (from.0 - to.0) as i32;
    let dy = (from.1 - to.1) as i32;
    let d = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    (d as f32).sqrt() as i64
}

/// The submerged walkers' kind (`IsAirCategory`).
fn submerged(category: u64) -> bool {
    category == CATEGORY_SUBMERGED_NAVAL || category == CATEGORY_SEA_ANIMAL
}

/// A contact of a sea walker as `EEAIPathBlockerCollector` tests it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Contact {
    pub handle: u64,
    pub velocity: f32,
    pub domains: u8,
    pub category: u64,
    pub active_group: u64,
    pub air_traffic_type: i64,
    pub sphere: f32,
    pub push_immune_until: u64,
}

/// `EEAIPathBlockerCollector::Add` up to its tile pass: whether the contact's tiles are looked at for `walker`
/// (its handle, group, naval kind).
pub(crate) fn blocks(c: &Contact, walker: u64, walker_group: u64, naval: bool) -> bool {
    if c.velocity != 0.0 || c.domains & MOVEMENT_SEA == 0 || c.handle == walker {
        return false;
    }
    if submerged(c.category) != naval {
        return false;
    }
    walker_group == 0
        || walker_group != c.active_group
        || (c.category == CATEGORY_NAVAL_BUILDING && c.air_traffic_type != 0)
}

/// `AddTiles`' size test: at least as big as the walker, or immune to pushes now.
pub(crate) fn big_enough(c: &Contact, walker_sphere: f32, game_time: u64) -> bool {
    c.sphere >= walker_sphere || c.push_immune_until > game_time
}

/// `AddTiles`' tile pass: the contact's tiles, last first, but the goal and the walker's own blocked tiles.
pub(crate) fn new_blocked(tiles: &[(i64, i64)], goal: (i64, i64), blocked: &[(i64, i64)], out: &mut Vec<(i64, i64)>) {
    for &t in tiles.iter().rev() {
        if t != goal && !blocked.contains(&t) {
            out.push(t);
        }
    }
}

fn contact_of(world: &crate::World, u: &UnitView<'_>) -> Contact {
    let c = u.class_in(world);
    let f = c.map(|c| &c.unit_class().fields);
    let complex = u.complex_fields();
    Contact {
        handle: u.handle(),
        velocity: complex.mVelocity,
        domains: f.map_or(0, |f| f.mDomains),
        category: c.map_or(0, |c| c.category()),
        active_group: u.active_group_handle(),
        air_traffic_type: f.map_or(0, |f| f.mAirTrafficType as i64),
        sphere: f.map_or(0.0, |f| f.mInnerCollisionSphere),
        push_immune_until: complex.mPushImmuneUntil as u64,
    }
}

/// `EEGetUnitTiles(unit, tiles, margin)` with an empty list, its UUNT note as the C++ call made it.
#[cfg(not(test))]
fn unit_tiles(unit: u64, margin: f32) -> Vec<(i64, i64)> {
    use crate::units::uu_note::Note;
    let n = Note::begin(53);
    let mut tiles: Vec<crate::units::uu_tiles::Tile> = Vec::new();
    n.u(unit).f(margin).t(&tiles);
    crate::units::uu_world::unit_tiles(&mut crate::units::uu_host::Game, unit, &mut tiles, margin);
    n.t(&tiles);
    tiles.iter().map(|t| (i64::from(t[0]), i64::from(t[1]))).collect()
}

#[cfg(test)]
fn unit_tiles(_unit: u64, _margin: f32) -> Vec<(i64, i64)> {
    Vec::new()
}

fn tiles_payload(tiles: &[(i64, i64)]) -> crate::astar::pm::PathPayload {
    crate::astar::pm::PathPayload::Tiles(tiles.iter().map(|&(x, y)| EePoint { x: x as i32, y: y as i32 }).collect())
}

/// Filter the walker's contacts in one World snapshot, preserving contact
/// order. Collecting their actual footprints invokes the unit host later.
fn blocked_tiles(handle: u64, goal: (i64, i64), wide: bool, game_time: u32) -> Option<Vec<(i64, i64)>> {
    let (mut blocked, contacts) = read_world(|world| {
        let walker = UnitView::from_world_handle(world, handle)?;
        let wc = walker.class_in(world);
        let mut contacts = Vec::new();
        if let Some(class) = wc.filter(|c| c.unit_class().fields.mDomains & MOVEMENT_SEA != 0) {
            let naval = submerged(class.category());
            let sphere = class.unit_class().fields.mInnerCollisionSphere;
            let group = walker.active_group_handle();
            for h in walker.contacts_in(world).1 {
                let Some(u) = UnitView::from_world_handle(world, h) else { continue };
                let c = contact_of(world, &u);
                if blocks(&c, handle, group, naval) && big_enough(&c, sphere, u64::from(game_time)) {
                    contacts.push(h);
                }
            }
        }
        Some((walker.bounded_path_tiles(), contacts))
    })?;
    let margin = if wide { 2.0 } else { 1.0 };
    let mut found = Vec::new();
    for h in contacts {
        new_blocked(&unit_tiles(h, margin), goal, &blocked, &mut found);
    }
    blocked.extend(found);
    Some(blocked)
}

fn can_move_on_terrain(world: &crate::World, u: &UnitView<'_>, terrain: i32) -> bool {
    let Some(c) = u.class_in(world) else { return false };
    let stats = u.stats().map(|s| &s.upgrade().fields);
    crate::units::cls_answers::can_move_on_terrain(&c.unit_class().fields, stats, terrain)
}

/// The manager's `GetContinentAt(x, y)`: the continent object, 0 for none.
fn continent_at(r: &EeAStarCmRecord, x: i64, y: i64) -> u64 {
    match r.continent_id_at(x as i32, y as i32) {
        0 => 0,
        id => r.tables().tables[EeAStarCmTable::Continents as usize].get(id as usize).copied().unwrap_or(0),
    }
}

/// The manager's `GetPathSubSectorAt(x, y)`: 0 for none.
pub(crate) fn sub_sector_at(x: i64, y: i64) -> u64 {
    let Some(r) = cm_record() else { return 0 };
    match r.sub_sector_id_at(x as i32, y as i32) {
        0 => 0,
        id => r.tables().tables[EeAStarCmTable::PathSubSectors as usize].get(id as usize).copied().unwrap_or(0),
    }
}

/// `EEGraphObjectOf` / `EESubSectorOf`: sub sector `id`, 0 for none.
fn sub_sector(id: i64) -> u64 {
    let table = cm_table(EeAStarCmTable::PathSubSectors);
    if id < 0 || id as usize >= table.len() {
        0
    } else {
        table[id as usize]
    }
}

/// The sub sector's sector's center.
fn sector_center(sub: u64) -> (i64, i64) {
    let sec = crate::astar::objects::with_sub(sub, |s, _| s.sector).unwrap_or(0);
    let c = crate::astar::objects::with_sector(sec, |s| s.center).unwrap_or_default();
    (c.x as i64, c.y as i64)
}

/// The unit id of a handle (`EEUnitHandleID`): reported once when the unit has none.
fn unit_id(h: u64) -> i64 {
    let id = crate::astar::world_view::read_unit(h, |u| u.rts.mUnitID).unwrap_or(u32::MAX);
    if id == u32::MAX {
        let reported = crate::astar::world_view::write_world(|world| {
            std::mem::replace(&mut world.reported_missing_path_unit, true)
        });
        if !reported {
            eprintln!("EE-HANDLE: a handle to a unit without an id ({h:#x}): it resolves to nothing");
        }
    }
    i64::from(id)
}

#[cfg(not(test))]
fn resolve(id: u32) -> u64 {
    if id == u32::MAX {
        0
    } else {
        // a node holds a reference: a unit it invalidated but has not freed is still reachable (the original's
        // nodes kept the pointer)
        crate::units::ffi::ee_units_resolve_referenced(id) as u64
    }
}

#[cfg(test)]
fn resolve(_id: u32) -> u64 {
    0
}

#[cfg(not(test))]
fn reference(unit: u64, add: bool) {
    crate::astar::modifier_obj::mod_host_unit_reference(unit, add)
}

#[cfg(test)]
fn reference(_unit: u64, _add: bool) {}

/// Answer one remaining machine operation, forwarding only alternate-map lookups.
pub fn answer(op: i32, io: &mut EePathIo, services: &PathServices) -> Option<i64> {
    let h = io.h[0];
    let r = match op {
        EE_PATH_UNIT_ID => unit_id(h),
        EE_PATH_UNIT_RESOLVE => resolve(io.i[0] as u32) as i64,
        EE_PATH_UNIT_REFERENCE | EE_PATH_UNIT_DEREFERENCE => {
            reference(h, op == EE_PATH_UNIT_REFERENCE);
            0
        }
        EE_PATH_REQUEST_REFERENCE
        | EE_PATH_REQUEST_DEREFERENCE
        | EE_PATH_REQUEST_NEW
        | EE_PATH_REQUEST_SAVE
        | EE_PATH_REQUEST_LOAD
        | EE_PATH_AWAIT
        | EE_PATH_QUEUE_RESOLVE => request_op(op, io),
        EE_PATH_REBUILD => {
            // `gContinentManager.Rebuild()` (cm_passes.rs) on the world's map
            let map = read_world(|w| w.map().map_or(0, |m| m.as_handle()));
            let region = crate::astar::modifier_obj::influence_region_size();
            // SAFETY: the registered global record; the rebuild reads the world as the C++ member did
            i64::from(crate::astar::cm_passes::rebuild(map, region))
        }
        EE_PATH_SUB_SECTORS => cm_table(EeAStarCmTable::PathSubSectors).len() as i64,
        EE_PATH_SUB_SECTOR => i64::from(sub_sector(io.i[0]) != 0),
        EE_PATH_MAP => read_world(|w| w.map().map_or(0, |m| m.as_handle() as i64)),
        EE_PATH_PATH_REVS => {
            let (from, to) = ((io.i[0], io.i[1]), (io.i[2], io.i[3]));
            let both = read_world(|w| {
                UnitView::from_world_handle(w, h)
                    .map(|u| can_move_on_terrain(w, &u, 0) && can_move_on_terrain(w, &u, 1))
            })?;
            let same = cm_record().is_none_or(|r| continent_at(r, from.0, from.1) == continent_at(r, to.0, to.1));
            io.i[0] = tile_distance(from, to);
            io.i[1] = i64::from(both);
            io.i[2] = i64::from(same);
            0
        }
        EE_PATH_UNIT_PLAYER => {
            read_world(|w| UnitView::from_world_handle(w, h)?.player_in(w).map(|p| i64::from(p.id()))).unwrap_or(0)
        }
        EE_PATH_UNIT_PATH_TYPE => read_world(|w| {
            let u = UnitView::from_world_handle(w, h)?;
            Some(if can_move_on_terrain(w, &u, 1) {
                2
            } else if can_move_on_terrain(w, &u, 0xc) {
                0x10
            } else {
                1
            })
        })?,
        EE_PATH_VIEW_NEW => {
            let view = crate::astar::world_view::EeAStarWorldView { map: io.h[1], quiet: false, ..Default::default() };
            io.payload = crate::astar::pm::PathPayload::ViewCallbacks(Some(Box::new(
                crate::astar::world_view::world_view_callbacks(view),
            )));
            1
        }
        EE_PATH_VIEW_FREE => 0,
        EE_PATH_GOAL_UNIT => {
            let ((x, y), avoid) = read_world(|w| {
                let u = UnitView::from_world_handle(w, h)?;
                let computer = u.player_in(w).is_some_and(|p| p.has_computer_player());
                let transport = u.class_in(w).is_some_and(|c| TRANSPORT_CATEGORIES.contains(&c.category()));
                Some((u.tile_xy(), !computer || transport))
            })?;
            io.i[0] = cm_record()
                .filter(|r| (x as u32) < r.width && (y as u32) < r.height)
                .map_or(0, |r| i64::from(r.continent_id_at(x as i32, y as i32)));
            io.i[1] = i64::from(avoid);
            0
        }
        EE_PATH_BLOCKED_TILES => {
            let tiles = blocked_tiles(h, (io.i[0], io.i[1]), io.i[2] != 0, services.clock().time)?;
            io.payload = tiles_payload(&tiles);
            0
        }
        EE_PATH_UNIT_TILES => {
            let sea = read_world(|w| {
                UnitView::from_world_handle(w, h)
                    .map(|u| u.class_in(w).is_some_and(|c| c.unit_class().fields.mDomains & MOVEMENT_SEA != 0))
            })?;
            if sea {
                io.payload = tiles_payload(&unit_tiles(h, 0.0));
            }
            0
        }
        EE_PATH_SS_INFO => {
            let c = sector_center(h);
            crate::astar::objects::with_sub(h, |s, _| {
                io.i[0] = i64::from(s.id);
                io.i[1] = s.kind as i64;
                io.i[2] = s.lists.neighbors.len() as i64;
                io.i[3] = c.0;
                io.i[4] = c.1;
                io.i[5] = s.lists.links.len() as i64;
                io.i[6] = s.sector as i64;
            });
            0
        }
        EE_PATH_SS_NEIGHBOR => {
            crate::astar::objects::with_sub(h, |s, _| s.lists.neighbors[io.i[0] as usize] as i64).unwrap_or(0)
        }
        EE_PATH_SS_IS_NEIGHBOR => {
            i64::from(crate::astar::objects::with_sub(h, |s, _| s.lists.neighbors.contains(&io.h[1])).unwrap_or(false))
        }
        EE_PATH_GRAPH_OBJECT => sub_sector(io.i[0]) as i64,
        EE_PATH_GRAPH_ENDS => {
            for k in 0..2 {
                let (x, y) = crate::astar::pm_apply::clamp(services, 0, io.i[2 * k], io.i[2 * k + 1]);
                io.i[2 * k] = x;
                io.i[2 * k + 1] = y;
                let s = sub_sector_at(x, y);
                io.h[k] = s;
                let center = sector_center(s);
                io.i[4 + 2 * k] = center.0;
                io.i[5 + 2 * k] = center.1;
                io.i[8 + k] = i64::from(crate::astar::objects::with_sub(s, |sr, _| sr.id).unwrap_or(0));
            }
            0
        }
        EE_PATH_GRAPH_REVS_WORLD => {
            let (from, to) = ((io.i[0], io.i[1]), (io.i[2], io.i[3]));
            let s = sub_sector_at(to.0, to.1);
            io.i[0] = tile_distance(from, to);
            io.i[1] = crate::astar::objects::with_sub(s, |sr, _| sr.kind as i64).unwrap_or(0);
            io.i[2] = read_world(|w| match UnitView::from_world_handle(w, h) {
                Some(u) if u.player_in(w).is_some_and(|p| p.has_computer_player()) && u.complex_fields().mIsCitizen => {
                    i64::from(u.id())
                }
                _ => i64::from(u32::MAX),
            });
            0
        }
        EE_PATH_MAP_SIZE => {
            if io.h[1] == 0 {
                0
            } else {
                read_world(|w| w.map().map_or(0, |m| m.size()))
            }
        }
        EE_PATH_UNIT_LOCATION => {
            let p = read_world(|w| UnitView::from_world_handle(w, h).map(|u| u.location_in(w)))?;
            io.i[0] = i64::from(p[0].to_bits());
            io.i[1] = i64::from(p[1].to_bits());
            0
        }
        EE_PATH_UNIT_TILE => {
            let (x, y) = read_world(|w| UnitView::from_world_handle(w, h).map(|u| u.tile_xy()))?;
            io.i[0] = x;
            io.i[1] = y;
            0
        }
        EE_PATH_CAPTURE_ACTIVE => i64::from(crate::app::capture_record::active()),
        EE_PATH_CAPTURE_COMMIT => {
            if let crate::astar::pm::PathPayload::Bytes(bytes) = &io.payload {
                crate::app::capture_record::commit(io.i[0] as u32, bytes);
            }
            0
        }
        _ => return unit_path_op(op, io, services),
    };
    Some(r)
}

/// The unit's path operations (the paths lane's round 1: the waypoint list and its bodies are Rust,
/// ee_sim::units waypoints.rs).
#[cfg(not(test))]
fn unit_path_op(op: i32, io: &mut EePathIo, services: &PathServices) -> Option<i64> {
    use crate::astar::path_splice::EePathPoint;
    use crate::astar::pm_bounded::{
        EE_PATH_UNIT_DROP_PATH, EE_PATH_UNIT_SNAP, EE_PATH_UNIT_TAKE_PATH, EE_PATH_UNIT_WAYPOINT_POINTS,
    };
    use crate::units::waypoints;
    let h = io.h[0];
    match op {
        EE_PATH_UNIT_WAYPOINTS => {
            let len = crate::world::game_hooks::with_world(|w| {
                w.units().get_by_handle(h).and_then(|u| u.waypoints.as_deref()).map_or(0, |l| l.len())
            });
            Some(len as i64)
        }
        EE_PATH_UNIT_WAYPOINT_POINTS => {
            let pts = crate::world::game_hooks::with_world(|w| {
                w.units()
                    .get_by_handle(h)
                    .and_then(|u| u.waypoints.as_deref())
                    .map(|l| l.locations().iter().map(|p| EePathPoint { x: p[0], y: p[1], z: p[2] }).collect())
                    .unwrap_or_default()
            });
            io.payload = crate::astar::pm::PathPayload::Points(pts);
            Some(0)
        }
        EE_PATH_UNIT_DROP_PATH => {
            waypoints::drop_path(h);
            Some(0)
        }
        EE_PATH_UNIT_TAKE_PATH => {
            let points = match std::mem::take(&mut io.payload) {
                crate::astar::pm::PathPayload::Points(pts) => pts,
                _ => Vec::new(),
            };
            let mut path: Vec<[f32; 3]> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
            waypoints::take_path(h, &mut path, io.i[1] != 0);
            Some(0)
        }
        EE_PATH_UNIT_SNAP => {
            waypoints::snap_and_take(h, io.i[0] != 0);
            Some(0)
        }
        EE_PATH_AUTO_WAYPOINT => {
            let (from, goal, on_tile) = {
                let t = token();
                let u = unit(&t, h)?;
                (u.tile_xy(), auto_waypoint(&u), u.tile().is_some())
            };
            let Some(at) = goal.filter(|_| on_tile) else { return Some(0) };
            io.i[0] = from.0;
            io.i[1] = from.1;
            io.i[3] = i64::from(ee_base::math::um::floor(at[1]));
            io.i[2] = i64::from(ee_base::math::um::floor(at[0]));
            waypoints::drop_path(h);
            Some(1)
        }
        EE_PATH_UNIT_GOAL_TILE => {
            let t = token();
            let Some(at) = auto_waypoint(&unit(&t, h)?) else { return Some(0) };
            io.i[0] = i64::from(at[0] as i32);
            io.i[1] = i64::from(at[1] as i32);
            Some(1)
        }
        EE_PATH_PENDING_UNIT => {
            waypoints::drop_path(h);
            let t = token();
            let u = unit(&t, h)?;
            let graph = u.goal_handle() != 0 && auto_waypoint(&u).is_none();
            let (x, y) = u.tile_xy();
            io.i[0] = x;
            io.i[1] = y;
            Some(i64::from(graph))
        }
        crate::astar::graph_search::EE_PATH_APPLY_GRAPH_PATH => {
            let ids = match std::mem::take(&mut io.payload) {
                crate::astar::pm::PathPayload::Ids(ids) => ids,
                _ => Vec::new(),
            };
            crate::astar::pm_apply::request_unit_paths(io.h[1], io.h[2], &ids, io.h[3]);
            Some(0)
        }
        EE_PATH_UNIT_COUNT_REQUEST => Some(crate::astar::pm_apply::count_request(h)),
        crate::astar::pm_bounded::EE_PATH_UNIT_PATH_DONE => {
            crate::astar::pm_apply::path_done(h);
            Some(0)
        }
        crate::astar::pm_capture::EE_PATH_UNIT_CAPTURE => Some(crate::astar::pm_apply::capture_facts(h, io)),
        EE_PATH_CLAMP => {
            let (x, y) =
                crate::astar::pm_apply::clamp(services, if io.i[2] != 0 { io.h[1] } else { 0 }, io.i[0], io.i[1]);
            io.i[0] = x;
            io.i[1] = y;
            Some(0)
        }
        crate::astar::graph_search::EE_PATH_GRAPH_TERRAIN_FLAGS => {
            let class = crate::units::rec::unit_class_handle(h);
            if class == 0 {
                return None;
            }
            io.payload =
                crate::astar::pm::PathPayload::TerrainFlags(crate::units::gather_spot::class_terrain_flags(class, h));
            Some(0)
        }
        _ => None,
    }
}

/// The requests' operations (request.rs: the requests are Rust records).
fn request_op(op: i32, io: &mut EePathIo) -> i64 {
    use crate::astar::request;
    let h = io.h[0];
    let tile = |k: usize| [io.i[k] as i32, io.i[k + 1] as i32];
    match op {
        EE_PATH_REQUEST_REFERENCE => request::reference(h),
        EE_PATH_REQUEST_DEREFERENCE => request::dereference(h),
        EE_PATH_REQUEST_NEW => {
            let f = match io.payload {
                crate::astar::pm::PathPayload::RequestFlags(f) => f,
                _ => request::EePathAsgFlags::default(),
            };
            return request::new(io.i[0] as i32, io.i[1] as i32, tile(2), tile(4), &f.flags) as i64;
        }
        EE_PATH_REQUEST_SAVE => {
            io.payload = crate::astar::pm::PathPayload::RequestRecord(Box::new(request::record(h)));
        }
        EE_PATH_REQUEST_LOAD => {
            let r = match &io.payload {
                crate::astar::pm::PathPayload::RequestRecord(r) => r.as_ref(),
                _ => return 0,
            };
            return request::from_record(r) as i64;
        }
        EE_PATH_AWAIT => return request::await_op(io),
        _ => request::queue_resolve(),
    }
    0
}

/// `ClampTile` (pm_apply.rs; `map` 0: the world's).
/// Whether the unit's goal is a location goal (`EELocationGoalCast`).
#[cfg(not(test))]
fn is_location(u: &UnitView<'_>) -> bool {
    u.goal().is_some_and(|(kind, _)| kind == crate::units::location::GOAL_LOCATION)
}

/// The unit's goal's location when it is an auto-waypoint location goal.
#[cfg(not(test))]
fn auto_waypoint(u: &UnitView<'_>) -> Option<[f32; 3]> {
    if !is_location(u) {
        return None;
    }
    let g = crate::units::location::get(u.goal_handle());
    g.auto_waypoint.then_some(g.location)
}

#[cfg(test)]
fn unit_path_op(_op: i32, _io: &mut EePathIo, _services: &PathServices) -> Option<i64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_is_the_truncated_root() {
        assert_eq!(tile_distance((0, 0), (3, 4)), 5);
        assert_eq!(tile_distance((10, 10), (11, 12)), 2);
        assert_eq!(tile_distance((5, 5), (5, 5)), 0);
        assert_eq!(tile_distance((0, 0), (-7, 0)), 7);
    }

    fn sea(handle: u64) -> Contact {
        Contact { handle, domains: MOVEMENT_SEA, category: 1, sphere: 1.0, ..Default::default() }
    }

    #[test]
    fn a_blocker_is_a_stopped_sea_unit_of_the_walkers_kind_outside_its_group() {
        let c = sea(2);
        assert!(blocks(&c, 1, 0, false));
        assert!(!blocks(&c, 2, 0, false), "the walker itself");
        assert!(!blocks(&Contact { velocity: 0.5, ..c }, 1, 0, false), "moving");
        assert!(!blocks(&Contact { domains: 1, ..c }, 1, 0, false), "not at sea");
        assert!(!blocks(&c, 1, 0, true), "a submerged walker");
        assert!(blocks(&Contact { category: CATEGORY_SEA_ANIMAL, ..c }, 1, 0, true));
        let grouped = Contact { active_group: 9, ..c };
        assert!(!blocks(&grouped, 1, 9, false), "the walker's group");
        assert!(blocks(&grouped, 1, 8, false));
        let dock = Contact { category: CATEGORY_NAVAL_BUILDING, air_traffic_type: 1, ..grouped };
        assert!(blocks(&dock, 1, 9, false), "a carrier dock always");
    }

    #[test]
    fn small_blockers_count_only_while_push_immune() {
        let c = sea(2);
        assert!(big_enough(&c, 1.0, 100));
        assert!(!big_enough(&c, 2.0, 100));
        assert!(big_enough(&Contact { push_immune_until: 101, ..c }, 2.0, 100));
        assert!(!big_enough(&Contact { push_immune_until: 100, ..c }, 2.0, 100));
    }

    #[test]
    fn the_new_blocked_tiles_are_last_first_without_the_goal_or_known_ones() {
        let mut out = vec![(9, 9)];
        new_blocked(&[(1, 1), (2, 2), (3, 3), (4, 4)], (3, 3), &[(1, 1)], &mut out);
        assert_eq!(out, vec![(9, 9), (4, 4), (2, 2)]);
    }
}

//! A place for a unit: on a tile, near one, around a footprint.

use super::*;

/// The actor can be absent when a class is placed by the editor. A supplied
/// class takes precedence over the actor's default class for collision checks.
pub(in crate::units) struct PlacementActor {
    pub(super) handle: Option<UnitHandle>,
    pub unit: Option<UuView>,
    pub class: UuClassView,
}

impl PlacementActor {
    pub(in crate::units) fn read(
        reader: &mut dyn PlacementReader,
        handle: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
    ) -> Self {
        let unit = (handle.is_some()).then(|| reader.record(handle));
        let class = if class.is_some() {
            UuClassView(reader.class_record_for(class).fields, class)
        } else {
            unit.map_or_else(|| UuClassView(Default::default(), None), |u| u.class())
        };
        Self { handle, unit, class }
    }
}

/// `EEFindPlaceOnTile` (0x240ddb): a free spot for a unit (`obj`, or one of `class`) on tile (`to_x`, `to_y`), the
/// spots of [`sub_tile_steps`] tried in turn (entering from (`x`, `y`)); a spot is free of the tile's living units
/// (but farms and buildings) by the two collision spheres, of the units that do not let it pass, and of the unit's
/// active group's reserved spots. The spot found (or the last tried) goes to `out`'s x and y.
#[allow(clippy::too_many_arguments)]
pub fn find_place_on_tile<H: SearchHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    x: i32,
    y: i32,
    size: i32,
    to_x: i32,
    to_y: i32,
    square: i32,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    h.search_terrain(|reader| {
        let actor = PlacementActor::read(reader, obj, class);
        place_on_tile(reader, actor, [x, y], size, [to_x, to_y], square, out, sim_world)
    })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::units) fn place_on_tile(
    h: &mut dyn SearchTerrain,
    actor: PlacementActor,
    [x, y]: Tile,
    size: i32,
    [to_x, to_y]: Tile,
    square: i32,
    out: &mut [f32; 3],
    _sim_world: &crate::World,
) -> bool {
    let PlacementActor { handle: obj, unit: me, class: cls } = actor;
    let class_obj = cls.1;
    let own_size = cls.inner();
    let mut clamped = own_size;
    if 1.0 < clamped {
        clamped = 1.0;
    }
    let mut units = Vec::new();
    units_on_in(h, &[[to_x, to_y]], &mut units);
    let steps = sub_tile_steps(clamped, size, to_x - x, to_y - y, square != 0);
    let mut sx = steps.start_x;
    let mut sy = steps.start_y;
    let mut found = false;
    let mut i = 0;
    while steps.count > i && !found {
        found = true;
        out[0] = (to_x as u32) as f32 + sx;
        out[1] = (to_y as u32) as f32 + sy;
        let mut j = 0;
        while j < units.len() && found {
            let u = units[j];
            j += 1;
            let other = h.record(Some(u));
            let oc = other.class();
            if oc.fields().has_role(Role::Farm) {
                continue;
            }
            if other.hit_points() > 0
                && !other.land_building()
                && oc.inner() < 1.5
                && obj != Some(u)
                && (oc.blocks_tile() || oc.is_collidable())
            {
                let p = h.unit_point(Some(u));
                let mut other_size = oc.inner();
                if oc.is_tree() {
                    let moves = (obj.is_some()
                        && h.crosses_trees(super::super::unit_queries::UnitQueries {
                            class: me.and_then(|m| m.0.class_obj),
                            unit: obj,
                        }))
                        || (class_obj.is_some() && cls.terrain(TerrainType::FOREST));
                    other_size = if moves { 0.0 } else { 1.0 };
                }
                let distance = Ge2DPoint { x: out[0], y: out[1] }.distance_to_squared(Ge2DPoint { x: p[0], y: p[1] });
                let reach = (other_size + own_size) * 0.5;
                found = !(reach * reach > 0.1 * own_size + distance);
            } else {
                found = !oc.is_tree()
                    && (obj == Some(u)
                        || (h.passable(Some(u), obj)
                            && (!other.on_map() || !other.0.foundation)
                            && oc.unit_type() != known::unit::B_AIRPORT_RUNWAY));
            }
        }
        if found {
            if let Some(m) = me {
                if m.0.active_group.is_some_and(|group| h.reservation(group, *out)) {
                    found = false;
                }
            }
        }
        i += 1;
        if found {
            continue;
        }
        if steps.step_y + sy > 1.0 {
            sy = steps.start_y;
            sx += steps.step_y;
        } else if steps.step_x + sx > 1.0 {
            sx = steps.start_x;
            sy += steps.step_x;
        } else {
            sx += steps.step_x;
            sy += steps.step_y;
        }
        while sx > 1.0 {
            sx -= 1.0;
        }
        while sx < 0.0 {
            sx += 1.0;
        }
        while sy > 1.0 {
            sy -= 1.0;
        }
        while sy < 0.0 {
            sy += 1.0;
        }
    }
    found
}

/// `EEGetTilesAround` (0x24119a): the target's surrounding tiles (its class's, through the vtable when
/// `virtual_call`), or the square ring of `range` around (`x`, `y`), sorted nearer to the unit first (MSVC's
/// `std::sort` by `DistanceSquaredToTile`); the centre tile first for a small or passable target that is no tree
/// nor farm, and with no target.
#[allow(clippy::too_many_arguments)]
pub fn tiles_around<H: SearchHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    target: Option<UnitHandle>,
    x: i32,
    y: i32,
    size: i32,
    range: i32,
    corners: i32,
    virtual_call: bool,
    sim_world: &crate::World,
) -> Vec<Tile> {
    h.search_terrain(|reader| {
        surrounding(reader, (obj, target), [x, y], size, (range, corners), virtual_call, sim_world)
    })
}

pub(in crate::units) fn surrounding(
    h: &mut dyn SearchTerrain,
    (obj, target): (Option<UnitHandle>, Option<UnitHandle>),
    [x, y]: Tile,
    size: i32,
    (range, corners): (i32, i32),
    virtual_call: bool,
    _sim_world: &crate::World,
) -> Vec<Tile> {
    let mut out = if target.is_some() {
        h.surrounding_tiles(target, virtual_call)
    } else {
        let mut ring = Vec::new();
        block_ring_in(h, corners, [x - range + 1, y - range + 1], [size + range * 2 - 2; 2], &mut ring, false);
        ring
    };
    let me = h.record(obj);
    let complex = h.record(me.0.complex);
    let location = complex.0.location;
    let distance = |t: &Tile| distance_squared_to_tile(location, *t);
    crate::units::msvc_sort::sort_by(&mut out, |a, b| distance(a) < distance(b));
    let first = if target.is_none() {
        true
    } else {
        let tc = h.record(target).class();
        (!tc.is_collidable() || tc.inner() < 0.6) && !tc.is_tree() && tc.unit_type() != known::unit::B_FARM
    };
    if first {
        out.insert(0, [x, y]);
    }
    out
}

/// `EEComplexUnit::DistanceSquaredToTile(tile)`: the squared ground distance from the unit's location to the tile's
/// corner (its coordinates as floats; the x term first).
pub fn distance_squared_to_tile(location: [f32; 3], t: Tile) -> f32 {
    (location[0] - t[0] as f32) * (location[0] - t[0] as f32)
        + (location[1] - t[1] as f32) * (location[1] - t[1] as f32)
}

/// `EEPickTileNear` (0x241504): of `tiles` (in order), the first the unit can stand on, on a continent connected to
/// the container's (or linked for a sea unit), with a free spot entering from the container
/// ([`find_place_on_tile`]) and, unless `ignore_blocked_line`, no wall on the tile line back to it.
pub fn pick_tile_near<H: SearchHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    obj: Option<UnitHandle>,
    container: Option<UnitHandle>,
    ignore_blocked_line: bool,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let actors = h.read_placement(|reader| (reader.record(obj), reader.record(container)), sim_world);
    pick_near(h, tiles, obj, container, actors, ignore_blocked_line, out, sim_world)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::units) fn pick_near<H: SearchHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    obj: Option<UnitHandle>,
    container: Option<UnitHandle>,
    (me, box_): (UuView, UuView),
    ignore_blocked_line: bool,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let mut continent = None;
    let mut remaining = tiles.iter().copied();
    loop {
        let next = h.search_terrain(|reader| {
            let continent = *continent.get_or_insert_with(|| {
                if box_.on_map() {
                    reader.container_continent(container, me.0.complex)
                } else {
                    None
                }
            });
            remaining.find(|&t| {
                let stands = me.0.complex.is_none() || can_stand_at(reader, t, me.0.complex);
                let here = reader.tile_continent(t);
                if !stands
                    || !(here.is_none()
                        || continent.is_none()
                        || continent == here
                        || reader.connected_for(obj, [here, continent])
                        || (me.class().domains().has(Domains::SEA) && reader.linked(here, continent)))
                {
                    return false;
                }
                let actor = PlacementActor::read(reader, me.0.complex, None);
                place_on_tile(
                    reader,
                    actor,
                    [box_.tile_x(), box_.tile_y()],
                    box_.class().tile_size(),
                    t,
                    0,
                    out,
                    sim_world,
                )
            })
        });
        let Some([x, y]) = next else { return false };
        if ignore_blocked_line || !h.line_blocked(x, y, box_.tile_x(), box_.tile_y(), sim_world) {
            return true;
        }
    }
}

/// `EEGetNearestFootprintTile` (0x246d8d): the tile of the unit's footprint whose centre (on the terrain mesh) is
/// nearest the point, and that squared distance (a one-tile unit: its tile, the ground distance... in 3D from the
/// tile's centre at height 0).
pub fn nearest_footprint_tile<H: UuHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    point: [f32; 3],
    sim_world: &crate::World,
) -> (f32, Tile) {
    h.read_placement(
        |reader| nearest_footprint_tile_from(reader.record(obj), point, |x, y| reader.ground_at(x, y)),
        sim_world,
    )
}

pub(in crate::units) fn nearest_footprint_tile_from(
    unit: UuView,
    point: [f32; 3],
    mut ground: impl FnMut(f32, f32) -> f32,
) -> (f32, Tile) {
    let size = unit.class().tile_size();
    let mut best = f32::MAX;
    let mut at = [unit.tile_x(), unit.tile_y()];
    let p = Ge3DPoint { x: point[0], y: point[1], z: point[2] };
    if size > 1 {
        let right = unit.tile_x() + size;
        let bottom = unit.tile_y() + size;
        for tx in unit.tile_x()..right {
            for ty in unit.tile_y()..bottom {
                let cx = tx as f32 + 0.5;
                let cy = ty as f32 + 0.5;
                let c = Ge3DPoint { x: cx, y: cy, z: ground(cx, cy) };
                let d = c.distance_to_squared(p);
                if !(d < best) {
                    continue;
                }
                best = d;
                at = [tx, ty];
            }
        }
    } else {
        let c = Ge3DPoint { x: unit.tile_x() as f32 + 0.5, y: unit.tile_y() as f32 + 0.5, z: 0.0 };
        best = p.distance_to_squared(c);
    }
    (best, at)
}

pub(in crate::units) struct PlacementSearch {
    pub(super) request: crate::units::uc_produce::FindPlacement,
    pub class: UuClassView,
    pub(super) map: Option<MapHandle>,
    continent: Option<AreaHandle>,
    pub(super) kind: i32,
}

impl PlacementSearch {
    pub(in crate::units) fn read(
        reader: &mut impl SearchTerrain,
        request: crate::units::uc_produce::FindPlacement,
        _sim_world: &crate::World,
    ) -> Self {
        let map = reader.map_handle();
        let class = if request.class.is_some() {
            UuClassView(reader.class_record_for(request.class).fields, request.class)
        } else if request.unit.is_some() {
            reader.record(request.unit).class()
        } else {
            UuClassView(Default::default(), None)
        };
        let kind = if class.1.is_none() { 0 } else { reader.passable_flags(class.1, request.unit) };
        let id = reader.build_continent([request.x as i32, request.y as i32]);
        let continent = if id == 0 { None } else { reader.build_region(id) };
        Self { request, class, map, kind, continent }
    }
}

/// `EEFindPlacement` (0x243561): a free place for a unit (`obj`, or one of `class`) around (`x`, `y`), ring by ring
/// up to `rings` (from the centre with `include_center`), on a terrain its class moves on, off the edge, reachable from
/// the start's continent (or linked for a sea unit or `linked`), with a clear line back to the target (or the centre)
/// when the rings have no corners, and a free spot ([`find_place_on_tile`]). `m` faces it from `point` (`face_point`)
/// or south, on the ground, pitched and rolled with the terrain as the class does. Whether a place was found.
pub(in crate::units) fn find_placement<H: SearchHost + ?Sized>(
    h: &mut H,
    search: PlacementSearch,
    m: &mut GeTransformation,
    sim_world: &crate::World,
) -> bool {
    let PlacementSearch { request, class: cls, map, kind, continent } = search;
    let crate::units::uc_produce::FindPlacement {
        point,
        unit: obj,
        x,
        y,
        size,
        rings,
        flags: [corners, include_center, face_point, linked],
        target,
        ..
    } = request;
    let class_obj = cls.1;
    let mut ring = i32::from(!include_center);
    let mut searching = true;
    let mut location = [0.0f32; 3];
    loop {
        if ring > rings {
            break;
        }
        let tiles = if face_point {
            sorted_ring_tiles(h, point, x as i32, y as i32, size, ring, i32::from(corners), sim_world)
        } else {
            ring_tiles(h, x as i32, y as i32, size, ring, i32::from(corners), sim_world)
        };
        let mut i = 0;
        while searching && i < tiles.len() {
            let [tx, ty] = tiles[i];
            i += 1;
            let Some([to_x, to_y]) = h.search_terrain(|reader| {
                let t = reader.tile_handle(map, [tx, ty]);
                let other = reader.tile_continent([tx, ty]);
                let actor = super::super::unit_queries::UnitQueries { class: class_obj, unit: obj };
                if !t.is_some_and(|t| reader.terrain_allows([tx, ty], t, actor))
                    || continent.is_none()
                    || other.is_none()
                {
                    return None;
                }
                if continent != other
                    && !reader.connected([continent, other], kind)
                    && !((cls.domains().has(Domains::SEA) || linked) && reader.linked(continent, other))
                {
                    return None;
                }
                if !corners && rings > 1 && target.is_some() {
                    return Some(
                        nearest_footprint_tile_from(
                            reader.record(target),
                            [tx as f32 + 0.5, ty as f32 + 0.5, 0.0],
                            |x, y| reader.ground_at(x, y),
                        )
                        .1,
                    );
                }
                Some([x as i32, y as i32])
            }) else {
                continue;
            };
            if !corners && rings > 1 && h.line_blocked(tx, ty, to_x, to_y, sim_world) {
                continue;
            }
            let (from_x, from_y) = if include_center { (tx, ty) } else { (x as i32, y as i32) };
            if find_place_on_tile(
                h,
                obj,
                class_obj,
                from_x,
                from_y,
                size,
                tx,
                ty,
                i32::from(include_center),
                &mut location,
                sim_world,
            ) {
                searching = false;
            }
        }
        ring += 1;
        if !searching {
            break;
        }
    }
    if !searching {
        let mut yaw = std::f32::consts::PI;
        if face_point {
            yaw = um_arctan2(-(point[0] - location[0]), point[1] - location[1]);
        }
        m.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        h.search_terrain(|h| {
            let ground = h.ground_point(location);
            m.m[0][3] = ground[0];
            m.m[1][3] = ground[1];
            m.m[2][3] = ground[2];
            let mut pitch = 0.0;
            let mut roll = 0.0;
            if cls.pitches_with_terrain() {
                pitch = h.terrain_tilt(m, false);
            }
            if cls.rolls_with_terrain() {
                roll = h.terrain_tilt(m, true);
            }
            m.set_orientation(RotationOrder::Ypr, yaw, pitch, roll);
        });
    }
    !searching
}

// ---- the random turns ----

/// `EETurnAway` (0x248f86): the direction turned by a random amount within the spread (two draws: the turn, then the
/// side).
pub(in crate::units) fn turn_away([amount, side]: [f32; 2], direction: i32, spread: i32) -> i32 {
    use ee_base::random::RandomStream;
    let turn = RandomStream::integer_from_draw(amount, 0, spread * 2 + 1) + (4 - spread);
    let mut result = direction;
    let side = RandomStream::integer_from_draw(side, 0, 1) != 0;
    if turn != 0 {
        result = turn_direction(result, turn % 8, side);
    }
    result
}

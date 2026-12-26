//! Check formation slots against terrain, local connectivity and congestion before issuing moves.
use super::ag::Slot;
use crate::astar::{
    cm_query::{region_id_at_in, PathRegion},
    continent_grid::TilePoint,
    world_view::search_terrain,
};
use crate::unit_ids::Domains;
use crate::unit_ids::EEUnitGoalKind;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

type Tile = [i32; 2];

fn neighbors([x, y]: Tile) -> [Tile; 4] {
    [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]]
}

/// How many tiles a search may reach.
const FLOOD: usize = 256;

/// The tiles a search has met: a square of bits around its start, wide enough for the farthest neighbour of a full
/// search.
struct Tiles {
    corner: Tile,
    bits: Vec<u64>,
    len: usize,
}

impl Tiles {
    const SPAN: usize = 2 * FLOOD + 16;

    fn around(start: Tile) -> Self {
        let half = (Self::SPAN / 2) as i32;
        let bits = vec![0; (Self::SPAN * Self::SPAN).div_ceil(64)];
        let mut tiles = Self { corner: [start[0] - half, start[1] - half], bits, len: 0 };
        tiles.insert(start);
        tiles
    }

    fn bit(&self, [x, y]: Tile) -> Option<(usize, u64)> {
        let (x, y) = (x.wrapping_sub(self.corner[0]) as u32 as usize, y.wrapping_sub(self.corner[1]) as u32 as usize);
        let at = x * Self::SPAN + y;
        (x < Self::SPAN && y < Self::SPAN).then_some((at / 64, 1 << (at % 64)))
    }

    /// Whether `tile` is new.
    fn insert(&mut self, tile: Tile) -> bool {
        let (word, bit) = self.bit(tile).expect("a tile near the start");
        let new = self.bits[word] & bit == 0;
        self.bits[word] |= bit;
        self.len += usize::from(new);
        new
    }

    fn contains(&self, tile: Tile) -> bool {
        self.bit(tile).is_some_and(|(word, bit)| self.bits[word] & bit != 0)
    }
}

// Only change a regular slot if the obstacle search proves it is sealed.
// A limited search on an open map can be inconclusive. For replacement
// slots, use only tiles reached from the mover by actual cardinal steps.
fn explore(start: Tile, goal: Tile, open: impl Fn(Tile) -> bool) -> (Tiles, bool) {
    let mut seen = Tiles::around(start);
    let mut reached = Tiles::around(start);
    let mut queue = BinaryHeap::from([Reverse((0, start))]);
    while let Some(Reverse((_, pt))) = queue.pop() {
        if pt == goal || reached.len >= FLOOD {
            return (reached, false);
        }
        for next in neighbors(pt) {
            if seen.insert(next) && open(next) {
                reached.insert(next);
                queue.push(Reverse((next[0].abs_diff(goal[0]) + next[1].abs_diff(goal[1]), next)));
            }
        }
    }
    (reached, true)
}

fn tile(slot: &Slot) -> [i32; 2] {
    [slot.position[0].floor() as i32, slot.position[1].floor() as i32]
}

// Projecting formation slots onto the shore can reverse their order. If
// a ship already occupies a teammate's berth, keep it there when this
// also preserves the teammate's route and shortens the longer trip.
// Only exchange identical ships in the same navigation region.
// Queued moves start from a future position.
pub(super) fn keep_berths(world: &crate::World, slots: &mut [Slot]) {
    // Preserve the normal lane ordering on smaller moves. Reassignment
    // there increased close crossings in the matched fleet replays.
    if slots.len() > 63 {
        untangle(world, slots);
    }
    let Some(grid) = search_terrain(world) else { return };
    let distance = |a: Tile, b: Tile| a[0].abs_diff(b[0]).pow(2) + a[1].abs_diff(b[1]).pow(2);
    for i in 0..slots.len() {
        let Some(unit) = crate::world::UnitView::from_world_handle(world, slots[i].unit) else { continue };
        let Some(class) = unit.class_in(world) else { continue };
        let region = match class.domains() {
            Domains::SEA => PathRegion::WaterBody,
            Domains::SPACE => PathRegion::Space,
            _ => continue,
        };
        let (x, y) = unit.tile_or_far();
        let origin = [x as i32, y as i32];
        let target = tile(&slots[i]);
        if origin == target {
            continue;
        }
        let Some(j) = slots.iter().position(|s| s.unit.is_some() && tile(s) == origin) else { continue };
        let Some(other) = crate::world::UnitView::from_world_handle(world, slots[j].unit) else { continue };
        if !other.is_complex() || unit.class_id() != other.class_id() {
            continue;
        }
        // Keep fresh assignments intact. A live location order distinguishes
        // a repeated fleet command from a move to a new destination.
        let goal = other
            .active_goal_in(world)
            .filter(|g| g.0 == Some(EEUnitGoalKind::kGoalLocation))
            .and_then(|_| other.active_goal_id())
            .or_else(|| {
                other
                    .goal_in(world)
                    .filter(|g| g.0 == Some(EEUnitGoalKind::kGoalLocation))
                    .and_then(|_| other.goal_id())
            });
        let Some(goal) = goal else { continue };
        let order = super::location::get_in(world, goal);
        let [x, y, _] = order.location;
        if order.auto_waypoint || [x.floor() as i32, y.floor() as i32] != target {
            continue;
        }
        let (x, y) = other.tile_or_far();
        let from = [x as i32, y as i32];
        let area = |[x, y]: Tile| region_id_at_in(world, grid, TilePoint { x, y }, region);
        let home = area(origin);
        if home == 0 || area(target) != home || area(from) != home {
            continue;
        }
        if distance(from, target) >= distance(origin, target).max(distance(from, origin)) {
            continue;
        }
        let mut view = super::uu_cases::View(world);
        if super::uu::can_stand_at(&mut view, target, slots[j].unit)
            && super::uu::can_stand_at(&mut view, origin, slots[i].unit)
        {
            let handle = slots[i].unit;
            slots[i].unit = slots[j].unit;
            slots[j].unit = handle;
        }
    }
}

// A deep line can extend past the entire map. Repack only homogeneous
// fleets with off-map slots, preserving normal formations that fit.
pub(super) fn fit_fleet(world: &crate::World, slots: &mut [Slot], click: [f32; 3]) {
    if slots.len() <= 63 {
        return;
    }
    let Some(map) = world.map() else { return };
    let Some(first) = crate::world::UnitView::from_world_handle(world, slots[0].unit) else { return };
    let Some(class) = first.class_in(world) else { return };
    if !matches!(class.domains(), Domains::SEA | Domains::SPACE)
        || !slots.iter().any(|s| {
            let [x, y] = tile(s);
            map.tile(x.into(), y.into()).is_none()
        })
        || !slots.iter().all(|s| {
            crate::world::UnitView::from_world_handle(world, s.unit).is_some_and(|u| u.class_id() == first.class_id())
        })
    {
        return;
    }
    // A single ship may be on an unclassified tile near the border.
    // Grow from the click and let adjust check each mover's own region.
    let target = [click[0].floor() as i32, click[1].floor() as i32];
    let open = |p: Tile| super::uu::can_stand_at(&mut super::uu_cases::View(world), p, slots[0].unit);
    let origin = if open(target) {
        target
    } else if let Some(near) = nearest(target, target, 8, open) {
        near
    } else {
        return;
    };
    // Leave a passing lane between deep rows of anchored ships. Keep
    // the compact layout when the basin cannot fit the wider fleet.
    let sea = class.domains() == Domains::SEA;
    let points = fleet_slots(origin, slots.len(), sea, open);
    if points.len() != slots.len() {
        return;
    }
    for (slot, [x, y]) in slots.iter_mut().zip(points) {
        slot.position[0] = x as f32 + 0.5;
        slot.position[1] = y as f32 + 0.5;
    }
}

fn fleet_slots(center: Tile, count: usize, sea: bool, open: impl Fn(Tile) -> bool) -> Vec<Tile> {
    if sea {
        // A wide grid stretching around an island creates more traffic.
        // Stay within the fleet berth adjustment radius.
        let wide =
            packed_slots(center, count, 3, |p| p[0].abs_diff(center[0]).max(p[1].abs_diff(center[1])) <= 32 && open(p));
        if wide.len() == count {
            return wide;
        }
    }
    packed_slots(center, count, 2, open)
}

fn packed_slots(center: Tile, count: usize, stride: i32, open: impl Fn(Tile) -> bool) -> Vec<Tile> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::from([center]);
    let mut queue = std::collections::VecDeque::from([center]);
    while let Some(p) = queue.pop_front() {
        if (p[0] - center[0]) % stride == 0 && (p[1] - center[1]) % stride == 0 {
            result.push(p);
            if result.len() == count {
                break;
            }
        }
        if seen.len() >= 4096 {
            break;
        }
        for next in neighbors(p) {
            if seen.insert(next) && open(next) {
                queue.push_back(next);
            }
        }
    }
    result
}

fn uncrosses(a: Tile, b: Tile, p: Tile, q: Tile) -> bool {
    let side = |a: Tile, b: Tile, p: Tile| {
        (b[0] - a[0]) as i64 * (p[1] - a[1]) as i64 - (b[1] - a[1]) as i64 * (p[0] - a[0]) as i64
    };
    let opposite = |a, b, p, q| side(a, b, p).signum() * side(a, b, q).signum() < 0;
    let d = |a: Tile, b: Tile| a[0].abs_diff(b[0]).pow(2) + a[1].abs_diff(b[1]).pow(2);
    opposite(a, p, b, q) && opposite(b, q, a, p) && d(a, q).max(d(b, p)) <= d(a, p).max(d(b, q))
}

// Only exchange intersecting assignments between identical hulls. Both
// replacement slots must remain usable and in the same connected region.
fn untangle(world: &crate::World, slots: &mut [Slot]) {
    let Some(grid) = search_terrain(world) else { return };
    let mut ships: Vec<_> = slots
        .iter()
        .map(|s| {
            let u = crate::world::UnitView::from_world_handle(world, s.unit)?;
            let region = match u.class_in(world)?.domains() {
                Domains::SEA => PathRegion::WaterBody,
                Domains::SPACE => PathRegion::Space,
                _ => return None,
            };
            let (x, y) = u.tile_or_far();
            let from = [x as i32, y as i32];
            let area = |[x, y]: Tile| region_id_at_in(world, grid, TilePoint { x, y }, region);
            let home = area(from);
            (home != 0 && area(tile(s)) == home).then_some((from, u.class_id(), home, region))
        })
        .collect();
    // An exchange can create a crossing with a ship already visited.
    // Bound the extra work even when a packed fleet has many overlaps.
    // Space movement allows overlapping hulls. Extra exchanges there
    // increased reversals, so only revisit sea assignments.
    for pass in 0..3 {
        let mut changed = false;
        for i in 0..slots.len() {
            if ships[i].is_none_or(|(_, _, _, r)| pass != 0 && r != PathRegion::WaterBody) {
                continue;
            }
            for j in i + 1..slots.len() {
                let (Some((a, ca, ha, region)), Some((b, cb, hb, _))) = (ships[i], ships[j]) else { continue };
                if ca != cb || ha != hb {
                    continue;
                }
                let (p, q) = (tile(&slots[i]), tile(&slots[j]));
                if !uncrosses(a, b, p, q) {
                    continue;
                }
                let mut view = super::uu_cases::View(world);
                if super::uu::can_stand_at(&mut view, p, slots[j].unit)
                    && super::uu::can_stand_at(&mut view, q, slots[i].unit)
                {
                    let unit = slots[i].unit;
                    slots[i].unit = slots[j].unit;
                    slots[j].unit = unit;
                    ships.swap(i, j);
                    changed |= region == PathRegion::WaterBody;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub(super) fn adjust_group(world: &crate::World, group: crate::ids::GroupId, slots: &mut [Slot]) {
    let ignore_members = world.groups().get(group).is_some_and(|group| {
        group.formation.is_some() && crate::formations::units::EeFormationFields::human_land_group(world, &group.units)
    });
    adjust(world, slots, ignore_members);
}

fn adjust(world: &crate::World, slots: &mut [Slot], ignore_members: bool) {
    let Some(map) = world.map() else { return };
    // A short move can overlap any previous formation. The other members
    // of this order will vacate their tiles, even if they are idle now.
    let moving = ignore_members.then(|| slots.iter().map(|s| s.unit).collect::<BTreeSet<_>>());
    let mut taken = BTreeSet::new();
    for index in 0..slots.len() {
        let slot = &slots[index];
        if slot.unit.is_none() {
            continue;
        }
        let Some(unit) = crate::world::UnitView::from_world_handle(world, slot.unit) else { continue };
        let Some(class) = unit.class_in(world) else { continue };
        let (region, limit) = match class.domains() {
            Domains::SEA => (PathRegion::WaterBody, 32),
            Domains::SPACE => (PathRegion::Space, 32),
            // A deep formation or a narrow island can exhaust six rings.
            // The flood from the mover still bounds the replacement set.
            Domains::LAND => (PathRegion::LandMass, 12),
            _ => continue,
        };
        let stats = unit.stats();
        let fields = &class.unit_class().fields;
        let allowed = |[x, y]: [i32; 2]| {
            map.tile(x.into(), y.into()).is_some_and(|t| {
                let terrain = t.terrain_type();
                (0..32).contains(&terrain.raw())
                    && terrain.index() < fields.terrain_types.len()
                    && super::cls_answers::can_move_on_terrain(
                        fields,
                        stats.as_ref().map(|s| &s.upgrade().fields),
                        terrain,
                    )
            })
        };
        let target = tile(slot);
        let land = region == PathRegion::LandMass;
        // A* can finish beside a blocked tile. Avoid assigning that tile as
        // the final land slot in the first place. The placement query honors
        // passable gates, foundations and the mover's terrain upgrades.
        let standable = |pt| super::uu::can_stand_at(&mut super::uu_cases::View(world), pt, slot.unit);
        let grid = search_terrain(world);
        let area = |[x, y]: [i32; 2]| grid.map_or(0, |g| region_id_at_in(world, g, TilePoint { x, y }, region));
        let (x, y) = unit.tile_or_far();
        let origin = [x as i32, y as i32];
        let home = area(origin);
        // A moving unit is likely to leave before this formation arrives.
        // Only a cluster of stationary bodies warrants moving a valid slot.
        let occupied = |[x, y]: Tile| {
            map.tile(x.into(), y.into()).is_some_and(|t| {
                t.units().iter().any(|&id| {
                    let id = Some(id);
                    id != slot.unit
                        && moving.as_ref().is_none_or(|units| !units.contains(&id))
                        && world.units().get_by_handle(id).is_some_and(|other| {
                            other.complex.is_collidable != 0
                                && other.unit.hit_points > 0
                                && other.complex.velocity == 0.
                        })
                })
            })
        };
        let open = |pt| allowed(pt) && standable(pt);
        // A permitted coastal tile can belong to a pocket cut off by
        // shallow water or planet terrain even within one coarse region.
        let sealed = |pt| neighbors(pt).iter().any(|&p| !open(p)) && explore(pt, origin, open).1;
        let mut isolated_berth = false;
        if open(target) {
            if target == origin {
                continue;
            }
            let exits = neighbors(target);
            let crowded = land && occupied(target) && exits.iter().filter(|&&p| occupied(p)).count() >= 2;
            let dest = area(target);
            let other_area = home != 0 && dest != 0 && dest != home;
            if !crowded && !other_area {
                if !sealed(target) {
                    continue;
                }
                isolated_berth = !land;
            }
        }
        // Reserve even the slots later in the formation before moving the first member.
        if taken.is_empty() {
            taken.extend(slots.iter().filter(|s| s.unit.is_some()).map(tile));
        }
        // Do not route through the crowded slot to find a replacement on
        // its far side. Keep searching around it for the nearest free tile.
        let reachable = land.then(|| explore(origin, target, |p| p != target && open(p)).0);
        let mut replacement = if isolated_berth {
            Some(target)
        } else {
            nearest(target, origin, limit, |pt| {
                // The flood holds few of the tiles the rings visit, and the region is the dearest to look up.
                reachable.as_ref().is_none_or(|tiles| tiles.contains(pt))
                    && !taken.contains(&pt)
                    && (home == 0 || area(pt) == home)
                    && (!land || !occupied(pt))
                    && open(pt)
            })
        };
        if let Some(berth) = replacement.filter(|&p| !land && (isolated_berth || sealed(p))) {
            let reached = explore(origin, berth, open).0;
            // Preserve the formation when the ship can already get within
            // one tile, including a diagonal approach beside a busy dock.
            let mut near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| [berth[0] + dx, berth[1] + dy]));
            let close = near.any(|p| reached.contains(p));
            if !close {
                replacement = nearest(target, origin, limit, |pt| {
                    reached.contains(pt) && !taken.contains(&pt) && (home == 0 || area(pt) == home) && open(pt)
                });
            }
        }
        // A projected berth against two perpendicular shores leaves
        // hulls little room to turn. Prefer one open step into the same
        // channel, without taking another member's reserved slot.
        if let Some(berth) = replacement.filter(|_| !land) {
            if let Some(spaced) = room_to_turn(berth, allowed, |p| {
                !taken.contains(&p) && !occupied(p) && standable(p) && (home == 0 || area(p) == home)
            }) {
                replacement = Some(spaced);
            }
        }
        if let Some([x, y]) = replacement.filter(|&p| p != target) {
            taken.insert([x, y]);
            slots[index].position[0] = x as f32 + 0.5;
            slots[index].position[1] = y as f32 + 0.5;
        }
    }
}

fn room_to_turn(berth: Tile, water: impl Fn(Tile) -> bool, free: impl Fn(Tile) -> bool) -> Option<Tile> {
    let exits = neighbors(berth);
    if !water(berth) || !exits[..2].iter().any(|&p| !water(p)) || !exits[2..].iter().any(|&p| !water(p)) {
        return None;
    }
    exits.into_iter().find(|&p| water(p) && neighbors(p).iter().filter(|&&q| water(q)).count() >= 3 && free(p))
}

// Visit square rings, preferring the near side of a coast on equal distances.
fn nearest(
    [tx, ty]: [i32; 2],
    [ox, oy]: [i32; 2],
    limit: i32,
    mut accepts: impl FnMut([i32; 2]) -> bool,
) -> Option<[i32; 2]> {
    let mut best = None;
    for r in 1..=limit {
        if best.is_some_and(|(d, _, _)| d < r * r) {
            break;
        }
        for a in -r..r {
            for [dx, dy] in [[a, -r], [r, a], [-a, r], [-r, -a]] {
                let x = tx.saturating_add(dx);
                let y = ty.saturating_add(dy);
                let key = (dx * dx + dy * dy, x.abs_diff(ox).saturating_add(y.abs_diff(oy)), [x, y]);
                if best.is_none_or(|b| key < b) && accepts([x, y]) {
                    best = Some(key);
                }
            }
        }
    }
    best.map(|(_, _, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_ids::TerrainType;

    #[test]
    fn deep_sea_rows_leave_a_passing_lane_only_when_the_whole_fleet_fits() {
        // A long channel can accommodate the wide fleet only by
        // spreading its ships more than 32 tiles from the order.
        let channel = fleet_slots([0, 0], 81, true, |[_, y]| (0..7).contains(&y));
        assert_eq!(channel, packed_slots([0, 0], 81, 2, |[_, y]| (0..7).contains(&y)));
        assert_eq!(channel.len(), 81);
        assert!(channel.iter().all(|p| p[0].abs() <= 32));
        let basin = |[x, y]: Tile| (0..17).contains(&x) && (0..17).contains(&y);
        let wide = fleet_slots([0, 0], 81, true, |_| true);
        assert_eq!(wide.len(), 81);
        assert!(wide.iter().all(|[x, y]| x % 3 == 0 && y % 3 == 0));
        let compact = fleet_slots([0, 0], 81, true, basin);
        assert_eq!(compact.len(), 81);
        assert_eq!(compact, packed_slots([0, 0], 81, 2, basin));
        assert_eq!(fleet_slots([0, 0], 81, false, |_| true), packed_slots([0, 0], 81, 2, |_| true));
    }

    #[test]
    fn packed_fleet_stays_connected_to_the_click_and_keeps_spacing() {
        let points = packed_slots([32, 32], 252, 2, |[x, y]| (1..40).contains(&x) && (1..64).contains(&y));
        assert_eq!(points.len(), 252);
        assert_eq!(points[0], [32, 32]);
        for (i, &[x, y]) in points.iter().enumerate() {
            assert!(x < 40 && x > 0 && y > 0 && y < 64);
            assert!(points[..i].iter().all(|p| p[0].abs_diff(x).max(p[1].abs_diff(y)) >= 2));
        }
        assert_eq!(packed_slots([0, 0], 252, 2, |p| p == [1, 0]), vec![[0, 0]]);
    }

    #[test]
    fn berth_swaps_require_a_strict_crossing() {
        assert!(uncrosses([0, 0], [0, 4], [6, 4], [6, 0]));
        assert!(!uncrosses([0, 0], [0, 4], [6, 0], [6, 4]));
        assert!(!uncrosses([0, 0], [0, 4], [6, 0], [6, 0]));
        assert!(!uncrosses([0, 0], [4, 0], [4, 0], [0, 0]));
    }

    #[test]
    fn corner_berths_leave_room_to_turn_without_crossing_land_or_taking_a_peers_slot() {
        let water = |[x, y]: Tile| x <= 36 && y <= 29;
        assert_eq!(room_to_turn([36, 29], water, |_| true), Some([35, 29]));
        assert_eq!(room_to_turn([36, 29], water, |p| p != [35, 29]), Some([36, 28]));
        assert_eq!(room_to_turn([36, 29], water, |_| false), None);
        assert_eq!(room_to_turn([33, 29], water, |_| true), None);
        assert_eq!(room_to_turn([36, 29], |p| p[0] == 36, |_| true), None);
    }

    fn coast(domain: Domains) -> (crate::World, [Slot; 3]) {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 12;
        map.rts.l195610 = 12;
        map.reserve_tiles(144);
        map.reset_grid(144);
        let terrain = if domain == Domains::SPACE { TerrainType::SPACE } else { TerrainType::DEEP_WATER };
        for x in 0..12 {
            for y in 0..12 {
                let (slot, _) = map.take_next_tile(0.0).unwrap();
                map.set_grid_slot(x, y, Some(slot));
                map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(if x < 6 {
                    terrain
                } else {
                    TerrainType::LAND
                });
            }
        }
        world.install_map(map);
        let id = crate::ids::ClassId::new(4);
        let mut class = crate::world::UnitClass::new();
        class.fields.domains = domain;
        class.fields.terrain_types[if domain == Domains::LAND { 0 } else { terrain.index() }] = true;
        world.unit_classes_mut().insert(id, class);
        let slots = std::array::from_fn(|_| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            u.rts.tile_xy = Some([if domain == Domains::LAND { 9 } else { 2 }, 5]);
            u.unit.unit_class = Some(id);
            let (_, unit) = world.units_mut().insert(u, true);
            Slot { unit: Some(unit), position: [7.5, 5.5, 0.0], heading: 1.0 }
        });
        (world, slots)
    }

    #[test]
    fn a_large_fleet_can_replace_off_map_slots_without_a_region_for_every_ship() {
        for domain in [Domains::SEA, Domains::SPACE] {
            let (mut world, slots) = coast(domain);
            let mut map = Box::new(crate::world::Map::new(1.));
            map.rts.size = 40;
            map.rts.l195610 = 40;
            map.reserve_tiles(1600);
            map.reset_grid(1600);
            for x in 0..40 {
                for y in 0..40 {
                    let (slot, _) = map.take_next_tile(0.).unwrap();
                    map.set_grid_slot(x, y, Some(slot));
                    map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(if domain == Domains::SEA {
                        TerrainType::DEEP_WATER
                    } else {
                        TerrainType::SPACE
                    });
                }
            }
            world.install_map(map);
            let class = world.units().get_by_handle(slots[0].unit).unwrap().unit.unit_class;
            let mut fleet: Vec<_> = (0..252)
                .map(|i| {
                    let mut ship = Box::new(crate::world::Unit::new(true));
                    ship.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
                    ship.unit.unit_class = class;
                    let (_, unit) = world.units_mut().insert(ship, true);
                    Slot { unit: Some(unit), position: [20.5, 20.5 - i as f32, 0.], heading: 1. }
                })
                .collect();
            fit_fleet(&world, &mut fleet, [20.5, 20.5, 0.]);
            assert_eq!(fleet.iter().map(tile).collect::<BTreeSet<_>>().len(), 252);
            assert!(fleet.iter().all(|s| tile(s).iter().all(|v| (0..40).contains(v))));
            let before = fleet.clone();
            fit_fleet(&world, &mut fleet, [1.5, 1.5, 0.]);
            assert_eq!(before, fleet);
        }
    }

    #[test]
    fn identical_ships_keep_occupied_berths_when_it_shortens_the_longest_trip() {
        use crate::astar::cm::EeAStarCmTable as Table;
        for domain in [Domains::SEA, Domains::SPACE] {
            let (mut world, mut slots) = coast(domain);
            let (id, area) = world.areas_mut().alloc(Table::PathAreas);
            let rec = &mut world.areas_mut().path_area_mut(id).unwrap().rec;
            rec.id = 1;
            if domain == Domains::SEA {
                rec.water_body = 4;
            } else {
                rec.space_region = 5;
            }
            let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
            let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
            rec.path_area_id = 1;
            rec.is_stale = false;
            let grid = crate::astar::world_view::install_manager(&mut world);
            grid.width = 12;
            grid.height = 12;
            grid.sub_sector_ids = Some(vec![1; 144].into());
            let tables = &mut grid.tables_mut().tables;
            tables[Table::PathSubSectors as usize] = vec![None, Some(sub)];
            tables[Table::PathAreas as usize] = vec![None, Some(area)];
            // Exchanging 0 and 2 creates a new intersection with 1.
            let mut cascade = slots;
            for ((slot, (x, y)), (tx, ty)) in
                cascade.iter_mut().zip([(2, 4), (2, 6), (1, 9)]).zip([(4, 5), (5, 6), (4, 3)])
            {
                let unit = world.units_mut().get_by_handle_mut(slot.unit).unwrap();
                unit.rts.tile_xy = Some([x, y]);
                slot.position = [tx as f32 + 0.5, ty as f32 + 0.5, 0.];
            }
            untangle(&world, &mut cascade);
            let expected = if domain == Domains::SEA { [1, 2, 0] } else { [2, 1, 0] };
            assert_eq!(cascade.map(|s| s.unit), expected.map(|i| slots[i].unit));
            for slot in &slots {
                let unit = world.units_mut().get_by_handle_mut(slot.unit).unwrap();
                unit.rts.tile_xy = Some([2, 5]);
            }
            let slots = &mut slots[..2];
            slots[0].position = [2.5, 10.5, 0.];
            slots[1].position = [2.5, 5.5, 0.];
            let mut crossing = slots.to_vec();
            crossing[0].position = [4.5, 8.5, 0.];
            crossing[1].position = [4.5, 5.5, 0.];
            world.units_mut().get_by_handle_mut(crossing[1].unit).unwrap().rts.tile_xy.get_or_insert_default()[1] = 8;
            untangle(&world, &mut crossing);
            assert_eq!(crossing[0].unit, slots[1].unit);
            assert_eq!(crossing[1].unit, slots[0].unit);
            let original = slots.to_vec();
            let peer = slots[1].unit;
            world.units_mut().get_by_handle_mut(peer).unwrap().rts.tile_xy.get_or_insert_default()[1] = 8;
            keep_berths(&world, slots);
            assert_eq!(slots, original);
            let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
            world.goals_mut().set_kind_state(
                goal,
                crate::world::goal::GoalKind::Location(crate::units::location::EeUnitsLocationGoal {
                    location: slots[0].position,
                    ..Default::default()
                }),
            );
            world.units_mut().get_by_handle_mut(peer).unwrap().complex.goal_state = Some(goal);
            // Sending the other ship from y=3 to y=10 would lengthen the trip.
            world.units_mut().get_by_handle_mut(peer).unwrap().rts.tile_xy.get_or_insert_default()[1] = 3;
            keep_berths(&world, slots);
            assert_eq!(slots, original);
            world.units_mut().get_by_handle_mut(peer).unwrap().rts.tile_xy.get_or_insert_default()[1] = 8;
            keep_berths(&world, slots);
            assert_eq!(slots[0].unit, peer);
            assert_eq!(slots[1].unit, original[0].unit);
            assert_eq!(slots[0].position, original[0].position);
            assert_eq!(slots[1].position, original[1].position);
        }
    }

    #[test]
    fn ships_preserve_a_berth_with_a_diagonal_approach() {
        for domain in [Domains::SEA, Domains::SPACE] {
            let (mut world, mut slots) = coast(domain);
            for [x, y] in neighbors([4, 7]) {
                world.map_mut().unwrap().tile_mut(x.into(), y.into()).unwrap().set_terrain_type(TerrainType::LAND);
            }
            slots[0].position = [4.25, 7.25, 0.];
            adjust(&world, &mut slots[..1], false);
            assert_eq!(slots[0].position, [4.25, 7.25, 0.]);
        }
    }

    #[test]
    fn ships_avoid_isolated_berths_and_keep_a_narrow_channel() {
        for domain in [Domains::SEA, Domains::SPACE] {
            let (mut world, mut slots) = coast(domain);
            let terrain = if domain == Domains::SPACE { TerrainType::SPACE } else { TerrainType::DEEP_WATER };
            for x in 0..6 {
                world.map_mut().unwrap().tile_mut(x, 6).unwrap().set_terrain_type(TerrainType::LAND);
            }
            slots[0].position = [2.5, 7.5, 0.];
            adjust(&world, &mut slots[..1], false);
            assert!(tile(&slots[0])[1] < 6);
            world.map_mut().unwrap().tile_mut(4, 6).unwrap().set_terrain_type(terrain);
            slots[0].position = [2.5, 7.5, 0.];
            adjust(&world, &mut slots[..1], false);
            assert_eq!(tile(&slots[0]), [2, 7]);
        }
    }

    #[test]
    fn ships_complete_clear_short_fallbacks_but_never_cut_corners_or_extend_auto_legs() {
        use crate::units::{location::EeUnitsLocationGoal, step::UnitStep};
        for domain in [Domains::SEA, Domains::SPACE] {
            for (blocked, auto, near, heading_x) in [
                (false, false, false, 0.),
                (true, false, false, 0.),
                (false, true, false, 0.),
                (false, false, true, -1.),
                (false, false, true, 0.),
                (false, false, true, std::f32::consts::FRAC_1_SQRT_2),
                (false, false, true, 1.),
                (true, false, true, 1.),
            ] {
                let (mut world, slots) = coast(domain);
                let ship = slots[0].unit;
                let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
                let location = if near { [4.5, 5.5, 0.] } else { [4.25, 3.75, 0.] };
                world.goals_mut().set_kind_state(
                    goal,
                    crate::world::goal::GoalKind::Location(EeUnitsLocationGoal {
                        location,
                        auto_waypoint: auto,
                        ..Default::default()
                    }),
                );
                if blocked {
                    world.map_mut().unwrap().tile_mut(3, 5).unwrap().set_terrain_type(TerrainType::LAND);
                }
                let u = world.units_mut().get_by_handle_mut(ship).unwrap();
                u.physical_model.location = super::super::pm::rotation(-heading_x.asin(), 0., 0.);
                u.complex.goal_state = Some(goal);
                u.complex.has_arrived = true;
                u.waypoints = Some(Box::default());
                u.waypoints.as_mut().unwrap().add([2.5, 5.5, 0.], [0.; 3]);
                UnitStep::for_tick(&mut world, ship).advance_waypoint(false);
                let u = world.units().get_by_handle(ship).unwrap();
                let points = u.waypoints.as_deref().unwrap().locations();
                if blocked || auto || (near && heading_x <= 0.) {
                    assert!(points.is_empty());
                } else if near {
                    assert_eq!(points, [[3.5, 5.5, 0.], location]);
                    assert!(!u.complex.has_arrived);
                } else {
                    assert_eq!(points, [[3.5, 4.5, 0.], location]);
                    assert!(!u.complex.has_arrived);
                }
            }
        }
    }

    #[test]
    fn fleet_keeps_later_valid_berth_and_splits_blocked_slots() {
        for domain in [Domains::SEA, Domains::SPACE] {
            let (world, mut slots) = coast(domain);
            slots[2].position = [5.25, 5.75, 0.0];
            let reserved = slots[2];
            adjust(&world, &mut slots, false);
            assert_eq!(slots[2], reserved);
            assert_eq!(tile(&slots[0]), [5, 4]);
            assert_eq!(tile(&slots[1]), [5, 6]);
            assert_eq!(slots[0].heading, 1.0);
        }
    }

    #[test]
    fn infantry_stays_on_land_and_preserves_a_goal_without_a_local_alternative() {
        let (world, mut slots) = coast(Domains::LAND);
        slots[0].position = [4.5, 5.5, 0.0];
        slots[1].position = [-10.5, 5.5, 0.0];
        let original = slots;
        adjust(&world, &mut slots, false);
        assert_eq!(slots[0].position, [6.5, 5.5, 0.0]);
        assert_eq!(&slots[1..], &original[1..]);
    }

    #[test]
    fn infantry_avoids_blocked_land_without_displacing_a_valid_slot() {
        let (mut world, mut slots) = coast(Domains::LAND);
        slots[2].position = [8.25, 5.75, 0.0];
        let original = slots;
        let id = crate::ids::ClassId::new(5);
        let mut class = crate::world::UnitClass::new();
        class.fields.blocks_tile = true;
        world.unit_classes_mut().insert(id, class);
        let mut obstacle = Box::new(crate::world::Unit::new(true));
        obstacle.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        obstacle.unit.unit_class = Some(id);
        obstacle.unit.hit_points = 100;
        let (key, handle) = world.units_mut().insert(obstacle, true);
        world.map_mut().unwrap().tile_mut(7, 5).unwrap().add_unit_raw(handle);
        adjust(&world, &mut slots, false);
        assert_eq!(slots[2], original[2]);
        assert_ne!(tile(&slots[0]), tile(&slots[1]));
        for slot in &slots[..2] {
            assert_ne!(tile(slot), [7, 5]);
            assert_ne!(tile(slot), [8, 5]);
        }
        // A passable foundation on that same tile must not redirect a formation.
        world.units_mut().get_mut(key).unwrap().complex.is_foundation = true;
        slots = original;
        adjust(&world, &mut slots, false);
        assert_eq!(slots, original);
    }

    #[test]
    fn land_formation_projects_slots_beyond_six_tiles_of_water() {
        let (mut world, slots) = coast(Domains::LAND);
        for y in 0..12 {
            world.map_mut().unwrap().tile_mut(6, y).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
        }
        let mut group = slots;
        group[0].position = [0.5, 5.5, 0.];
        adjust(&world, &mut group, false);
        assert_eq!(tile(&group[0]), [7, 4]);
        assert_eq!(tile(&group[1]), [7, 5]);
    }

    #[test]
    fn land_slots_outside_a_sealed_pocket_stay_on_the_movers_side() {
        let (mut world, mut slots) = coast(Domains::LAND);
        for y in 0..12 {
            world.map_mut().unwrap().tile_mut(8, y).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
        }
        adjust(&world, &mut slots, false);
        let assigned: BTreeSet<_> = slots.iter().map(tile).collect();
        assert_eq!(assigned.len(), 3);
        assert!(assigned.iter().all(|p| p[0] >= 9));
    }

    #[test]
    fn land_slot_behind_a_wall_with_a_gap_keeps_its_precise_position() {
        let (mut world, mut slots) = coast(Domains::LAND);
        for y in 0..11 {
            world.map_mut().unwrap().tile_mut(8, y).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
        }
        slots[0].position = [7.125, 5.25, 0.];
        let original = slots;
        adjust(&world, &mut slots, false);
        assert_eq!(slots, original);
    }

    #[test]
    fn moving_a_human_land_formation_over_itself_preserves_subtile_slots() {
        use crate::formations::{units::formation_new_in, FormationKind};
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        let (mut world, mut slots) = coast(Domains::LAND);
        // One destination currently holds a different member. The members on
        // either side are also in this order and will vacate their tiles.
        let mut fourth = Box::new(crate::world::Unit::new(true));
        fourth.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        fourth.unit.unit_class = Some(crate::ids::ClassId::new(4));
        let extra = world.units_mut().insert(fourth, true).1;
        slots[0].position = [7.25, 5.25, 0.];
        slots[1].position = [7.875, 5.25, 0.];
        slots[2].position = [8.5, 5.25, 0.];
        let mut group = slots.to_vec();
        group.push(Slot { unit: Some(extra), position: [8.5, 4.625, 0.], heading: 1. });
        for (slot, y) in group[1..].iter().zip([5, 4, 6]) {
            let u = world.units_mut().get_by_handle_mut(slot.unit).unwrap();
            u.rts.tile_xy = Some([7, y]);
            u.unit.hit_points = 10;
            u.complex.is_collidable = 1;
            world.map_mut().unwrap().tile_mut(7, y as i64).unwrap().add_unit_raw(slot.unit.unwrap());
        }
        let owner = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.kind.kind = EeUnitsPlayerKindTag::Human;
        world.set_player(owner, player);
        for slot in &group {
            world.units_mut().get_by_handle_mut(slot.unit).unwrap().rts.player = Some(owner);
        }
        for kind in [FormationKind::ShortLine, FormationKind::LongLine, FormationKind::DeepWedge] {
            let formation = formation_new_in(&mut world, kind);
            let order = world.groups_mut().alloc(crate::world::Group {
                formation: Some(formation),
                units: group.iter().map(|slot| slot.unit.unwrap()).collect(),
                ..Default::default()
            });
            let mut planned = group.clone();
            adjust_group(&world, order, &mut planned);
            assert_eq!(planned, group, "{kind:?}");
            world.player_mut(owner).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer;
            adjust_group(&world, order, &mut planned);
            assert_ne!(planned, group, "ordinary congestion handling for computer groups");
            world.player_mut(owner).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
        }
    }

    #[test]
    fn land_formation_avoids_packed_slots_but_can_move_past_an_isolated_unit() {
        let (mut world, mut slots) = coast(Domains::LAND);
        let original = slots;
        for (i, [x, y]) in [[7, 5], [7, 4], [7, 6]].into_iter().enumerate() {
            let mut other = Box::new(crate::world::Unit::new(true));
            other.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
            other.unit.unit_class = Some(crate::ids::ClassId::new(4));
            other.unit.hit_points = 10;
            other.complex.is_collidable = 1;
            other.complex.velocity = 0.5;
            let (id, h) = world.units_mut().insert(other, true);
            world.map_mut().unwrap().tile_mut(x, y).unwrap().add_unit_raw(h);
            adjust(&world, &mut slots, true);
            assert_eq!(slots, original);
            world.units_mut().get_mut(id).unwrap().complex.velocity = 0.;
            adjust(&world, &mut slots, true);
            if i < 2 {
                assert_eq!(slots, original);
            }
        }
        let assigned: BTreeSet<_> = slots.iter().map(tile).collect();
        assert_eq!(assigned.len(), 3);
        for [x, y] in assigned {
            assert!(world.map().unwrap().tile(x.into(), y.into()).unwrap().units().is_empty());
        }
    }

    #[test]
    fn limited_search_does_not_claim_an_open_region_is_sealed() {
        let (reached, sealed) = explore([0, 0], [1000, 0], |_| true);
        assert!(!sealed);
        assert!(!reached.contains([1000, 0]));
    }

    #[test]
    fn search_checks_next_ring_for_a_closer_tile_and_breaks_ties_toward_origin() {
        assert_eq!(nearest([5, 5], [11, 5], 6, |p| [[2, 2], [1, 5], [9, 5]].contains(&p)), Some([9, 5]));
    }
}

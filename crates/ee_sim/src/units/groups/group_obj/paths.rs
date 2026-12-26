//! The paths of a group: the clusters that ask for one, and the paths found.

use super::*;

/// `MoveAlong(request)`: each living, enabled unit on the map of the request still in the group follows its
/// formation slot at each step of the found path (the step's centre when the slot lies in another path area); an
/// empty path when none was found. Path centres are local and never change a shared formation.
pub struct PathDelivery {
    pub(super) key: i64,
    pub(super) path: PathRequestId,
    pub(super) units: Vec<UnitHandle>,
    pub(super) paths: Vec<Vec<[f32; 3]>>,
}

/// Keep the slot order through a narrow section. Try smaller offsets only
/// when the normal fallback would stack members at the center. Reject the
/// whole adjustment if any member leaves the area or overlaps a neighbor.
pub(in crate::units) fn fit_group_slots(
    layout: &impl PathLayout,
    slots: &mut [[f32; 3]],
    center: [f32; 3],
    in_area: impl Fn([f32; 3]) -> bool,
) {
    let tile = |p: [f32; 3]| (um_floor(p[0]), um_floor(p[1]));
    let mut at_center = 0;
    let mut outside = Vec::new();
    for (i, &slot) in slots.iter().enumerate() {
        if !in_area(slot) {
            outside.push(i);
            at_center += 1;
        } else if tile(slot) == tile(center) {
            at_center += 1;
        }
    }
    if !outside.is_empty() && at_center > 1 {
        let mut candidate: Vec<[f32; 3]> = Vec::with_capacity(slots.len());
        'scale: for scale in [0.75, 0.5] {
            candidate.clear();
            for (i, &[x, y, z]) in slots.iter().enumerate() {
                let p = [center[0] + scale * (x - center[0]), center[1] + scale * (y - center[1]), z];
                if !in_area(p) {
                    continue 'scale;
                }
                for (j, &q) in candidate.iter().enumerate() {
                    let dx = p[0] - q[0];
                    let dy = p[1] - q[1];
                    let spacing = layout.radius(i) + layout.radius(j);
                    if tile(p) == tile(q) || dx * dx + dy * dy < spacing * spacing {
                        continue 'scale;
                    }
                }
                candidate.push(p);
            }
            slots.copy_from_slice(&candidate);
            return;
        }
    }
    for i in outside {
        slots[i] = center;
    }
}

impl PathDelivery {
    pub(in crate::units) fn plan(
        world: &World,
        records: &impl GroupRecords,
        g: GroupId,
        key: i64,
        r: PathRequest,
    ) -> Self {
        let group = group_in(world, g);
        let units = r
            .unit_ids
            .iter()
            .rev()
            .filter_map(|&id| records.path_member(id as u32))
            .filter(|unit| group.units.contains(unit))
            .collect::<Vec<_>>();
        let mut paths = vec![Vec::new(); units.len()];
        let path = r.path.expect("a found path");
        let route = request::get_in(world, path).expect("live path request");
        if !units.is_empty() && route.path.len() > 2 {
            let steps = route.path[1..route.path.len() - 1]
                .iter()
                .map(|&[x, y]| {
                    let (sx, sy) = records.subsector_at(i64::from(x), i64::from(y));
                    [sx as i32 as f32 + 0.5, sy as i32 as f32 + 0.5, 0.0]
                })
                .collect::<Vec<_>>();
            let layout = group.formation.map(|formation| records.path_layout(formation, &units));
            // Each step's placement record precedes its area queries.
            for point in steps {
                let mut slots = layout.as_ref().map_or_else(Vec::new, |layout| layout.positions(point));
                if slots.is_empty() {
                    slots.push(point);
                }
                if let Some(layout) = &layout {
                    let area = records.path_area_at(um_floor(point[0]) as i64, um_floor(point[1]) as i64);
                    fit_group_slots(layout, &mut slots, point, |slot| {
                        records.slot_area_at(um_floor(slot[0]) as i64, um_floor(slot[1]) as i64) == Some(area)
                    });
                }
                for path in paths.iter_mut().rev() {
                    path.push(*slots.last().expect("a slot"));
                    if slots.len() > 1 {
                        slots.pop();
                    }
                }
            }
        }
        Self { key, path, units, paths }
    }

    pub(super) fn deliver(self, h: &mut impl GroupHost, sim_world: &mut crate::World) {
        for (unit, path) in self.units.into_iter().zip(self.paths).rev() {
            h.set_group_path(unit, &path, sim_world);
        }
    }
}

/// A path manager reply transfers its reference either to the group's
/// waiting list or to the immediate delivery. Queued paths resume by key,
/// since callbacks may remove entries or install later ones.
pub enum PathWork {
    Reply(PathRequest),
    Delivered(PathRequestId),
    Poll { previous: Option<(i64, PathRequestId)> },
}

impl PathWork {
    pub(in crate::units) fn take(self, world: &mut World, g: GroupId) -> Option<(i64, PathRequest)> {
        use std::ops::Bound::{Excluded, Unbounded};
        match self {
            // With no path manager RequestPath returns no request. Advance to the
            // next cluster without installing a request that can never complete.
            Self::Reply(request) => {
                let record = request::get_in(world, request.path?).expect("live path request");
                let key = i64::from(record.r.id);
                if record.r.done {
                    return Some((key, request));
                }
                InstallRequest { group: g, key, request, restoring: false }.apply_in(world);
                None
            }
            Self::Delivered(path) => {
                request::release_in(world, path);
                None
            }
            Self::Poll { previous } => {
                let from = if let Some((key, path)) = previous {
                    request::release_in(world, path);
                    Excluded(key)
                } else {
                    Unbounded
                };
                let key = group_in(world, g).requests.range((from, Unbounded)).find_map(|(&key, r)| {
                    r.path
                        .is_some_and(|path| request::get_in(world, path).expect("live path request").r.done)
                        .then_some(key)
                })?;
                Some((key, TakeRequest(g, key).apply_in(world)?))
            }
        }
    }
}

/// `MoveAlongFoundPaths()`: release the delivered reference before
/// examining the next request in the live map.
pub fn move_along_found_paths<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    let mut previous = None;
    while let Some(delivery) = h.prepare_path(g, PathWork::Poll { previous }, None, sim_world) {
        previous = Some((delivery.key, delivery.path));
        delivery.deliver(h, sim_world);
    }
}

/// Clusters are fixed after the goal callback. Resolve the next start
/// tile only after installing a queued reply or releasing a delivered one.
#[derive(Default)]
pub struct ClusterBatch {
    pub(super) remaining: Vec<Cluster>,
    pub(super) next: Option<ClusterRequest>,
}

type PathStart = std::ops::ControlFlow<([f32; 3], ClusterBatch), (PathTarget, Option<Vec<UnitHandle>>)>;

impl ClusterBatch {
    /// Keep the original member order across a goal callback, then sample
    /// the first cluster from the same records as the refreshed tiles.
    fn start(
        world: &World,
        records: &impl GroupRecords,
        g: GroupId,
        subset: Option<&[UnitHandle]>,
        resolved: Option<&([f32; 3], Option<Vec<UnitHandle>>)>,
    ) -> PathStart {
        use std::ops::ControlFlow::{Break, Continue};
        let (location, members) = if let Some((location, all)) = resolved {
            (*location, subset.or(all.as_deref()).expect("path request members"))
        } else {
            let group = group_in(world, g);
            let goal = super::super::goal_obj::GoalLink::read(world, group.goal);
            let Some(location) = goal.stored_location() else {
                // Only dispatched goals can change the group. Preserve
                // the original order but sample tiles after dispatch.
                let target = PathTarget(goal.prepare(super::super::rust_goal::GoalAction::Location));
                return Continue((target, subset.is_none().then(|| group.units.clone())));
            };
            (location, subset.unwrap_or(&group.units))
        };
        let mut batch = ClusterBatch { remaining: clusters_in(records, members, 10, true), next: None };
        batch.advance(world, records, g);
        Break((location, batch))
    }

    pub(super) fn advance(&mut self, world: &World, records: &impl GroupRecords, g: GroupId) {
        self.next = self.remaining.pop().map(|cluster| ClusterRequest::prepare(world, records, g, &cluster));
    }
}

pub(in crate::units) fn next_path(
    world: &World,
    records: &impl GroupRecords,
    g: GroupId,
    ready: Option<(i64, PathRequest)>,
    batch: Option<&mut ClusterBatch>,
) -> Option<PathDelivery> {
    if let Some((key, request)) = ready {
        return Some(PathDelivery::plan(world, records, g, key, request));
    }
    if let Some(batch) = batch {
        batch.advance(world, records, g);
    }
    None
}

/// Re-read the cluster's first unit and player after any preceding path
/// callbacks. The cluster IDs are submitted in reverse member order.
pub struct ClusterRequest {
    pub(super) player: crate::ids::PlayerId,
    pub(super) from: (i64, i64),
    pub(super) ids: Vec<i32>,
    pub(super) flags: [u8; 17],
}

impl ClusterRequest {
    pub(in crate::units) fn prepare(world: &World, records: &impl GroupRecords, g: GroupId, cluster: &Cluster) -> Self {
        let (&first, tail) = cluster.units.split_first().expect("non-empty path cluster");
        let start = records.snapshot(first);
        let mut ids = Vec::with_capacity(cluster.units.len());
        ids.extend(tail.iter().rev().map(|&u| records.snapshot(u).id as i32));
        ids.push(start.id as i32);
        let player = records.player_id(group_in(world, g).player);
        Self { player, from: start.tile_or_far(), ids, flags: cluster.flags }
    }

    pub(in crate::units) fn call(&self, to: (i64, i64)) -> crate::astar::pm::PathCall {
        crate::astar::pm::PathCall::RequestPath {
            player: self.player.into(),
            from: (self.from.0 as i32, self.from.1 as i32),
            to: (to.0 as i32, to.1 as i32),
            flags: request::EePathAsgFlags { player: 0, flags: self.flags.map(|b| b != 0) },
            kind: MachineType::LAND,
            revs: -1,
            modifier: None,
            unlimited: false,
        }
    }

    pub(in crate::units) fn reply(self, path: Option<PathRequestId>) -> PathWork {
        PathWork::Reply(PathRequest { path, unit_ids: self.ids, ..Default::default() })
    }

    fn submit(
        self,
        h: &mut impl GroupHost,
        g: GroupId,
        to: (i64, i64),
        batch: &mut ClusterBatch,
        sim_world: &mut crate::World,
    ) {
        if let Some(delivery) = h.request_cluster(g, self, to, batch, sim_world) {
            let path = delivery.path;
            delivery.deliver(h, sim_world);
            h.prepare_path(g, PathWork::Delivered(path), Some(batch), sim_world);
        }
    }
}

/// `EEGroup::MakeClusters(units, clusters, distance, square)` (from the last unit): land buildings by continent
/// (kind 3), flyers by continent (kind 2), the others into the latest cluster with the same terrain flags whose
/// bounds contain the tile or lie within the distance of it (kind 1, a new one else). The continents' and the
/// flyers' clusters follow, in continent order.
pub(in crate::units) fn clusters_in(
    records: &impl GroupRecords,
    units: &[UnitHandle],
    distance: i64,
    square: bool,
) -> Vec<Cluster> {
    let distance = if square { distance.wrapping_mul(distance) } else { distance };
    let mut continents: BTreeMap<u16, Vec<UnitHandle>> = BTreeMap::new();
    let mut flyers: BTreeMap<u16, Vec<UnitHandle>> = BTreeMap::new();
    let mut out: Vec<Cluster> = Vec::new();
    for &unit in units.iter().rev() {
        let continent = records.continent_of(unit);
        let u = records.snapshot(unit);
        if u.land_building {
            continents.entry(continent).or_default().push(unit);
        } else if u.domains.has(Domains::AIR) {
            flyers.entry(continent).or_default().push(unit);
        } else {
            let flags = records.terrain_flags(unit);
            let (tx, ty) = u.tile_or_far();
            let mut new_cluster = true;
            for c in out.iter_mut().rev() {
                if c.flags != flags {
                    continue;
                }
                let mut near = !square || distance < 1;
                if !near {
                    let cx = (c.right.wrapping_sub(c.left)) / 2 + c.left;
                    let cy = (c.bottom.wrapping_sub(c.top)) / 2 + c.top;
                    let contained = tx >= c.left && tx <= c.right && ty >= c.top && ty <= c.bottom;
                    if contained || square_distance((cx, cy), (tx, ty)) <= distance {
                        near = true;
                    } else {
                        let corner = closest_corner(c, (tx, ty));
                        near = square_distance((tx, ty), corner) <= distance;
                    }
                }
                if !near {
                    continue;
                }
                new_cluster = false;
                c.units.push(unit);
                c.left = c.left.min(tx);
                c.right = c.right.max(tx);
                c.top = c.top.min(ty);
                c.bottom = c.bottom.max(ty);
                break;
            }
            if new_cluster {
                out.push(Cluster {
                    units: vec![unit],
                    flags,
                    kind: 1,
                    bottom: ty,
                    left: tx,
                    right: tx,
                    top: ty,
                    continent: 0,
                });
            }
        }
    }
    for (continent, units) in continents {
        out.push(Cluster { units, kind: 3, continent, ..Default::default() });
    }
    for (continent, units) in flyers {
        out.push(Cluster { units, kind: 2, continent, ..Default::default() });
    }
    out
}

/// `U2DPoint<long>::DistanceToSquared`.
fn square_distance(a: (i64, i64), b: (i64, i64)) -> i64 {
    let dx = a.0.wrapping_sub(b.0);
    let dy = a.1.wrapping_sub(b.1);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `U2DRectangle<long>::GetClosestCorner(point)`: top left, bottom left, top right, bottom right; the first on ties
/// (the distances as `DistanceToSquaredF`: the x part converted, then the y part added as a float).
fn closest_corner(c: &Cluster, p: (i64, i64)) -> (i64, i64) {
    let distance = |q: (i64, i64)| -> f32 {
        let dx = p.0.wrapping_sub(q.0);
        let dy = p.1.wrapping_sub(q.1);
        dx.wrapping_mul(dx) as i32 as f32 + dy.wrapping_mul(dy) as i32 as f32
    };
    let mut closest = (c.left, c.top);
    let mut best = distance(closest);
    for corner in [(c.left, c.bottom), (c.right, c.top), (c.right, c.bottom)] {
        let d = distance(corner);
        if d < best {
            best = d;
            closest = corner;
        }
    }
    closest
}

/// Prepare the goal and, for RequestAllPaths, the original group order
/// before invoking GetGoalLocation. The call may mutate the group.
pub struct PathTarget(pub(in crate::units) super::super::goal_obj::GoalCall);

fn start_paths(
    h: &mut impl GroupHost,
    g: GroupId,
    subset: Option<&[UnitHandle]>,
    sim_world: &mut crate::World,
) -> bool {
    use std::ops::ControlFlow::{Break, Continue};
    let mut resolved: Option<([f32; 3], Option<Vec<UnitHandle>>)> = None;
    let (location, mut batch) = loop {
        let request = ClusterBatch::start(sim_world, h.records(sim_world), g, subset, resolved.as_ref());
        match request {
            Continue((target, all)) => resolved = Some((h.goal_location(target, sim_world), all)),
            Break(ready) => break ready,
        }
    };
    let to = (um_floor(location[0]) as i64, um_floor(location[1]) as i64);
    let started = batch.next.is_some();
    while let Some(next) = batch.next.take() {
        next.submit(h, g, to, &mut batch, sim_world);
    }
    started
}

/// `RequestPaths(units)`: request paths in reverse cluster order.
pub fn request_paths<H: GroupHost>(h: &mut H, g: GroupId, units: &[UnitHandle], sim_world: &mut crate::World) -> bool {
    start_paths(h, g, Some(units), sim_world)
}

/// `RequestAllPaths()`.
pub fn request_all_paths<H: GroupHost>(h: &mut H, g: GroupId, sim_world: &mut crate::World) {
    start_paths(h, g, None, sim_world);
}

/// `KeepNonCitizens()` (0), `KeepGroundAttackers()` (1), `KeepCitizens()` (2): the units failing the store's test
/// removed.
pub fn keep<H: GroupHost>(h: &mut H, g: GroupId, test: u32, sim_world: &mut crate::World) {
    // Scan each retained run together. Removing a unit can post events and
    // release references, so resume at that index in the resulting group.
    let mut start = 0;
    while let Some(index) = h.remove_member(g, RemovalSource::Filter { test, start }, sim_world) {
        start = index;
    }
}

/// Freeze the original group order. A build-target destructor can change
/// membership or remove the builder. Resume only the same generation,
/// leaving any new builder's queue alone.
pub(in crate::units) struct ResetPaths {
    builders: std::vec::IntoIter<UnitHandle>,
    suspended: Option<crate::ids::UnitId>,
}

impl ResetPaths {
    pub(in crate::units) fn begin(world: &World, group: GroupId) -> Self {
        Self { builders: units(world, group).into_iter(), suspended: None }
    }

    pub(in crate::units) fn advance(&mut self, world: &mut World) -> Option<super::super::cu_records::FinalRelease> {
        use super::super::{cu_world::BuildQueueStep, step::UnitStep};
        loop {
            let (builder, phase) = match self.suspended.take() {
                Some(id) => (UnitStep::retained(world, id), BuildQueueStep::RemoveFront),
                None => {
                    let handle = self.builders.next()?;
                    (UnitStep::for_tick(world, handle), BuildQueueStep::Start)
                }
            };
            let key = builder.key;
            if let Some(last) = builder.drain_targets(phase) {
                self.suspended = key;
                return Some(last);
            }
        }
    }
}

struct Reservation {
    group: GroupId,
    id: u32,
    location: [f32; 3],
}

impl PlayerMutation for Reservation {
    type Output = ();
    fn apply_in(self, world: &mut World) {
        live_group(world, self.group).destinations.insert(self.id, self.location);
    }
}

impl<'w> super::super::step::UnitStep<'w> {
    /// Return the same world borrow for any goal writes that follow the reservation.
    pub(crate) fn reserve_destination(self, location: [f32; 3]) -> &'w mut World {
        let Some(group) = self.key.and_then(|key| self.world.units().get(key)).and_then(|u| u.complex.active_group)
        else {
            return self.world;
        };
        Reservation { group, id: self.id, location }.apply_in(self.world);
        self.world
    }
}

/// `TellGroup(unit, location)`: the unit's reserved destination.
pub(in crate::units) fn tell_group(world: &mut World, g: GroupId, id: u32, location: [f32; 3]) {
    Reservation { group: g, id, location }.apply_in(world);
}

/// The reserved destinations in id order (`mDestinations`).
pub fn destinations(world: &World, g: GroupId) -> Vec<(u32, [f32; 3])> {
    let gr = group_in(world, g);
    gr.destinations.iter().map(|(&k, &p)| (k, p)).collect()
}

/// Transfer the rebuilt path to its waiting group, or remove a failed
/// request. Only destruction of the group's final reference can reenter.
pub(crate) fn path_resolved(
    world: &mut World,
    g: GroupId,
    key: i64,
    request: Option<PathRequestId>,
) -> Option<RestorePause> {
    let requests = &mut live_group(world, g).requests;
    let release = if request.is_none() {
        requests.remove(&key).and_then(|old| old.path)
    } else if let Some(old) = requests.get_mut(&key) {
        std::mem::replace(&mut old.path, request)
    } else {
        request
    };
    request::release_in(world, release);
    ReleaseGroup(g).begin(world).map(RestorePause::Destroy)
}

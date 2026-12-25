//! The world's x-sorted unit chain. Link edits and their store updates are
//! atomic with respect to readers. No game callbacks run under a world borrow.
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::world::unit::{Before, RtsUnitLink, Units};
use core::ffi::CStr;

/// A unit waiting to be placed, and the unit that created it.
pub(crate) type QueuedPlacement = (UnitHandle, Option<UnitHandle>);

pub(super) fn first_in(units: &Units) -> Option<UnitHandle> {
    units.first_placed().and_then(|unit| unit.key())
}

fn set_first(units: &mut Units, unit: Option<UnitHandle>) {
    units.chain_first = units.id_of_handle(unit);
}

fn fields(units: &Units, unit: UnitHandle) -> &crate::world::unit_fields::EeUnitsRtsUnitFields {
    &units.get_by_handle(unit).expect("live unit").rts
}

fn link_of(units: &Units, unit: UnitHandle) -> Option<RtsUnitLink> {
    units.get_by_handle(unit)?.tile_node
}

/// Changes the link of a unit that has one.
fn edit_link(units: &mut Units, unit: UnitHandle, edit: impl FnOnce(&mut RtsUnitLink)) {
    if let Some(link) = units.get_by_handle_mut(unit).and_then(|u| u.tile_node.as_mut()) {
        edit(link);
    }
}
macro_rules! failed {
    ($c:expr, $where:expr, $what:expr, $unit:expr, $other:expr) => {
        list_failed($c, $where, $what, $unit, $other)
    };
}

/// `RTSUnitListFailed`: the broken chain reported on stderr (where, what, the unit and its links, the other unit's or
/// the chain head's), then the process stops (a test panics with `what`).
fn list_failed(c: &Units, where_: &CStr, what: &CStr, unit: UnitHandle, other: Option<Before>) {
    let text = |p: &CStr| p.to_string_lossy().into_owned();
    let mut line = format!("EE-UNITLIST FAILED in {}: {}; ", text(where_), text(what));
    let links = |u: UnitHandle| {
        let link = link_of(c, u).unwrap_or_default();
        let prev = match link.prev {
            Some(Before::Head) => "the head".to_string(),
            prev => format!("{:#x}", UnitHandle::opt_raw(prev.and_then(Before::unit))),
        };
        format!("prev {prev} next {:#x}", UnitHandle::opt_raw(link.next))
    };
    let f = fields(c, unit);
    line += &format!(
        "unit {:#x} id {:08x} tile {:?} valid {} node {:#x} {}",
        unit.raw(),
        f.unit_id,
        f.tile_xy,
        f.is_valid as i32,
        f.tile_node.map_or(0, |node| node.to_raw()),
        links(unit)
    );
    match other {
        None => {}
        Some(Before::Head) => line += "; other: the chain's head",
        Some(Before::Unit(other)) => {
            let f = fields(c, other);
            line += &format!(
                "; other {:#x} id {:08x} tile {:?} valid {} {}",
                other.raw(),
                f.unit_id,
                f.tile_xy,
                f.is_valid as i32,
                links(other)
            );
        }
    }
    eprintln!("{line}");
    #[cfg(test)]
    panic!("{}", text(what));
    #[cfg(not(test))]
    std::process::abort();
}

/// Whether the chain has this place: its head always, a unit when it has a previous link.
fn in_chain(c: &Units, place: Before) -> bool {
    match place {
        Before::Head => true,
        Before::Unit(unit) => link_of(c, unit).is_some_and(|link| link.prev.is_some()),
    }
}

/// `RTSCheckNeighbours` (debugging): the unit's neighbours point back at it.
fn check_neighbours(c: &Units, unit: UnitHandle, where_: &core::ffi::CStr) {
    let RtsUnitLink { next, prev } = link_of(c, unit).unwrap_or_default();
    let Some(prev) = prev else {
        if let Some(next) = next {
            failed!(c, where_, c"a next link without a previous one", unit, Some(Before::Unit(next)));
        }
        return;
    };
    match prev {
        Before::Head => {
            if first_in(c) != Some(unit) {
                failed!(c, where_, c"the head's first unit is another", unit, Some(prev));
            }
        }
        Before::Unit(before) => {
            if link_of(c, before).is_none_or(|link| link.next != Some(unit)) {
                failed!(c, where_, c"the previous unit's next is another", unit, Some(prev));
            } else if !in_chain(c, prev) {
                failed!(c, where_, c"the previous unit is in no chain", unit, Some(prev));
            }
        }
    }
    if let Some(next) = next {
        if link_of(c, next).is_none_or(|link| link.prev != Some(Before::Unit(unit))) {
            failed!(c, where_, c"the next unit's previous is another", unit, Some(Before::Unit(next)));
        }
    }
}

/// `RTSCheckUnitList` (debugging, `EE_CHECK_UNIT_LIST`): a whole chain walked.
fn check_list(c: &Units, where_: &CStr) {
    if !c.checks_links() {
        return;
    }
    let mut prev = Before::Head;
    let mut count: u32 = 0;
    let mut next = first_in(c);
    while let Some(unit) = next {
        let Some(link) = link_of(c, unit) else {
            list_failed(c, where_, c"a unit in the chain has no node", unit, Some(prev));
            return;
        };
        if link.prev != Some(prev) {
            list_failed(c, where_, c"a unit's previous is not the unit before it", unit, Some(prev));
        }
        if !fields(c, unit).is_valid {
            list_failed(c, where_, c"an invalid (removed) unit is in the chain", unit, Some(prev));
        }
        count += 1;
        if count > (1 << 22) {
            list_failed(c, where_, c"the chain loops (over 4M units)", unit, Some(prev));
        }
        prev = Before::Unit(unit);
        next = link.next;
    }
}

/// `RTSUnit::Link`: into the tile chain after `after` (a unit, or the chain's head: then first).
fn link_after(c: &mut Units, unit: UnitHandle, after: Before) {
    unlink_in(c, unit);
    let check = c.checks_links();
    if check && !fields(c, unit).is_valid {
        failed!(c, c"RTSUnit::Link", c"linking a removed (invalid) unit", unit, Some(after));
    }
    if check && !in_chain(c, after) {
        failed!(c, c"RTSUnit::Link", c"linking after a unit that is in no chain", unit, Some(after));
    }

    let next = match after {
        Before::Head => first_in(c),
        Before::Unit(before) => link_of(c, before).and_then(|link| link.next),
    };
    edit_link(c, unit, |link| *link = RtsUnitLink { next, prev: Some(after) });
    match after {
        Before::Head => set_first(c, Some(unit)),
        Before::Unit(before) => edit_link(c, before, |link| link.next = Some(unit)),
    }
    if let Some(next) = next {
        edit_link(c, next, |link| link.prev = Some(Before::Unit(unit)));
    }
    if check {
        check_neighbours(c, unit, c"RTSUnit::Link (after)");
    }
}

/// `RTSUnit::Unlink`: out of the tile chain.
fn unlink_in(c: &mut Units, unit: UnitHandle) {
    if c.checks_links() {
        check_neighbours(c, unit, c"RTSUnit::Unlink (before)");
    }
    let RtsUnitLink { next, prev } = link_of(c, unit).unwrap_or_default();
    if let Some(next) = next {
        edit_link(c, next, |link| link.prev = prev);
    }
    match prev {
        None => {}
        Some(Before::Head) => set_first(c, next),
        Some(Before::Unit(before)) => edit_link(c, before, |link| link.next = next),
    }
    edit_link(c, unit, |link| *link = RtsUnitLink::default());
}

/// What the chain of placed units is sorted by: the tile's x, the units off the map before all others.
fn chain_x(unit: &crate::world::Unit) -> i32 {
    unit.rts.tile_or_far()[0]
}

/// Locate the insertion point from the current neighbours. Resorting
/// stops between equal keys; fresh placements stop before the next equal
/// key.
fn resort_after(units: &Units, x: i32, prev: Before, next: Option<UnitHandle>) -> Before {
    // Start between the two neighbours, or at the only one.
    let (mut at, mut next) = match (prev, next) {
        (Before::Head, Some(only)) => (Before::Unit(only), next),
        (_, None) => (prev, prev.unit()),
        _ => (prev, next),
    };
    while let (Before::Unit(before), Some(after)) = (at, next) {
        let left = units.get_by_handle(before).expect("live left neighbour");
        if chain_x(left) > x {
            next = Some(before);
            at = left.tile_node.and_then(|link| link.prev).expect("linked neighbour");
        } else {
            let right = units.get_by_handle(after).expect("live right neighbour");
            if chain_x(right) >= x {
                break;
            }
            at = Before::Unit(after);
            next = right.tile_node.expect("linked neighbour").next;
        }
    }
    at
}

fn place_after(units: &Units, creator: Option<UnitHandle>, x: i32) -> Before {
    let mut next = first_in(units);
    let mut at = Before::Head;
    if let Some(creator) = creator {
        at = Before::Unit(creator);
        let anchor = units.get_by_handle(creator).expect("live creator");
        match x.cmp(&chain_x(anchor)) {
            std::cmp::Ordering::Equal => return at,
            std::cmp::Ordering::Less => {
                at = anchor.tile_node.and_then(|link| link.prev).expect("linked creator");
                while let Before::Unit(before) = at {
                    let u = units.get_by_handle(before).expect("live previous unit");
                    if x >= chain_x(u) {
                        break;
                    }
                    at = u.tile_node.and_then(|link| link.prev).expect("linked unit");
                }
                return at;
            }
            std::cmp::Ordering::Greater => next = anchor.tile_node.expect("linked creator").next,
        }
    }
    while let Some(unit) = next {
        let u = units.get_by_handle(unit).expect("live next unit");
        if x <= chain_x(u) {
            break;
        }
        at = Before::Unit(unit);
        next = u.tile_node.expect("linked unit").next;
    }
    at
}

#[derive(Clone, Copy)]
pub(super) enum Change {
    Unlink,
    Link(Before),
    Queue(Option<UnitHandle>),
    Place { anchor: Option<UnitHandle>, x: i32 },
    Resort,
}

impl Change {
    pub(super) fn apply_in(self, w: &mut crate::World, handle: Option<UnitHandle>) {
        let Some(unit) = handle else { return };
        let units = w.units_mut();
        match self {
            Self::Queue(creator) => {
                if let Some(id) = units.id_of_handle(unit) {
                    units.add_holder(id);
                    w.active_lists.placements.push((unit, creator));
                }
            }
            Self::Unlink => unlink_in(units, unit),
            Self::Link(after) => link_after(units, unit, after),
            Self::Place { anchor, x } => {
                let at = place_after(units, anchor, x);
                link_after(units, unit, at);
            }
            Self::Resort => {
                let Some(cx) = units.get_by_handle(unit).and_then(|u| u.unit.complex_unit).and_then(|id| units.get(id))
                else {
                    return;
                };
                let Some((unit, link)) = cx.key().zip(cx.tile_node) else { return };
                // A unit that is not in the chain has no place to change, and the only one keeps its own.
                let Some(prev) = link.prev else { return };
                if prev == Before::Head && link.next.is_none() {
                    return;
                }
                let x = chain_x(cx);
                unlink_in(units, unit);
                let at = resort_after(units, x, prev, link.next);
                link_after(units, unit, at);
            }
        }
    }
}

pub fn queue_in(world: &mut crate::World, unit: Option<UnitHandle>, creator: Option<UnitHandle>) {
    Change::Queue(creator).apply_in(world, unit)
}

pub fn link_in(world: &mut crate::World, unit: UnitHandle, after: Before) {
    Change::Link(after).apply_in(world, Some(unit));
}

/// Only the queue and physics roster bound are stable across callbacks.
/// Resolve each unit and creator just before tile membership changes.
pub(crate) struct PlacementBatch {
    #[cfg(not(test))]
    refresh: Option<PlacementEntry>,
    pending: std::vec::IntoIter<(UnitHandle, Option<UnitHandle>)>,
    pub(crate) players: usize,
}

impl PlacementBatch {
    pub(crate) fn start(world: &crate::World, physics: bool) -> Self {
        let players = if physics {
            let players = crate::app::active::player_limit(world);
            check_list(world.units(), c"EEPhysics::FlushWorld (start)");
            players
        } else {
            0
        };
        Self {
            #[cfg(not(test))]
            refresh: None,
            pending: world.active_lists.placements.clone().into_iter(),
            players,
        }
    }

    fn next(&mut self, world: &crate::World) -> Option<PlacementEntry> {
        self.pending.find_map(|(unit, creator)| PlacementEntry::read(world, unit, creator))
    }
}

#[derive(Debug, PartialEq)]
struct PlacementEntry {
    unit: UnitHandle,
    class: Option<UnitClassHandle>,
    x: i32,
    anchor: Option<UnitHandle>,
}

impl PlacementEntry {
    fn read(w: &crate::World, unit: UnitHandle, creator: Option<UnitHandle>) -> Option<Self> {
        let u = w.units().get_by_handle(unit)?;
        let cls = u.unit.unit_class.and_then(|id| w.class(id));
        if !u.rts.is_valid {
            let (id, [x, y]) = (u.rts.unit_id, u.rts.tile_or_far());
            let name = cls.map_or("", |cls| cls.name_str());
            eprintln!("EE-UNITLIST: placement skips a removed unit (id {id:08x}, {name}, tile {x},{y})");
            return None;
        }
        let anchor = w.units().get_by_handle(creator).and_then(|at| {
            if at.rts.is_valid && at.rts.tile_node.is_some() && at.tile_node.is_some_and(|l| l.prev.is_some()) {
                creator
            } else {
                let id = at.rts.unit_id;
                eprintln!("EE-UNITLIST: placement after a unit no longer in the list (id {id:08x}), from the head");
                None
            }
        });
        Some(Self { unit, class: cls.map(|c| c.as_handle()), x: chain_x(u), anchor })
    }
}

impl super::step::UnitStep<'_> {
    /// Publish the chain before touching contacts. With no previous holders
    /// the new links can be built immediately, otherwise releases run first.
    pub(super) fn place_and_refresh(
        mut self,
        anchor: Option<UnitHandle>,
        x: i32,
    ) -> Option<super::cu_world::ContactDrain> {
        Change::Place { anchor, x }.apply_in(self.world, self.handle);
        let u = self.world.units().get(self.key?)?;
        if u.unit.hit_points <= 0 || u.complex.is_collidable == 0 {
            return None;
        }
        let drain = self.detach_contacts();
        if drain.is_none() {
            super::cu_body::find_contacts_in(self.world, self.handle);
        }
        drain
    }
}

#[cfg(not(test))]
pub(crate) struct PlacedUnit(PlacementCall);

#[cfg(not(test))]
enum PlacementCall {
    Tiles { unit: UnitHandle, dot: Option<crate::app::minimap::live::UnitDot>, region: Option<Option<UnitClassHandle>> },
    Contacts { unit: UnitHandle, drain: super::cu_world::ContactDrain },
    Deliver,
}

#[cfg(not(test))]
impl PlacementBatch {
    /// Finish the preceding placement after the region's influence callbacks,
    /// before selecting the next unit. Chain insertion uses the original x.
    pub(crate) fn place_next(&mut self, w: &mut crate::World) -> Option<PlacedUnit> {
        if let Some(PlacementEntry { unit, anchor, x, .. }) = self.refresh.take() {
            let step = super::step::UnitStep::for_tick(w, unit);
            if let Some(drain) = step.place_and_refresh(anchor, x) {
                return Some(PlacedUnit(PlacementCall::Contacts { unit, drain }));
            }
            if w.has_outputs() {
                return Some(PlacedUnit(PlacementCall::Deliver));
            }
        }
        while let Some(entry) = self.next(w) {
            let PlacementEntry { unit, class, .. } = entry;
            super::uck_dispatch::add_to_tiles(w, super::unit_queries::UnitQueries { unit: Some(unit), class });
            let Some(u) = w.units().get_by_handle(unit) else {
                continue;
            };
            let dot = crate::app::minimap::live::UnitDot::read(w, u);
            let region = if u.rts.tile_node.is_some() {
                self.refresh = Some(entry);
                u.rts.tile.and_then(|pos| w.map()?.tile_at_pos(pos)).map(|_| class)
            } else {
                None
            };
            return Some(PlacedUnit(PlacementCall::Tiles { unit, dot, region }));
        }
        None
    }
}

#[cfg(not(test))]
pub(crate) fn place_entry(
    owner: &dyn crate::world::game_hooks::GameWorld,
    placed: PlacedUnit,
    sim_world: &mut crate::World,
) {
    use super::uck_dispatch::game;
    use crate::app::minimap::live::Movement;
    match placed.0 {
        PlacementCall::Tiles { unit, dot, region } => {
            if let Some(dot) = dot {
                dot.apply(Movement::Show, sim_world);
            }
            if let Some(class) = region {
                game::region_membership(
                    owner,
                    class,
                    Some(unit),
                    crate::cp::influence::InfluenceChange::Place,
                    sim_world,
                );
            }
        }
        PlacementCall::Contacts { unit, drain } => {
            super::cu_world::ContactChange::Place.run(owner, unit, Some(drain), sim_world);
        }
        PlacementCall::Deliver => {}
    }
}

#[cfg(not(test))]
pub fn flush_in(owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
    crate::app::active::flush_placements(owner, sim_world);
}

/// Detach all held references, including placements queued during callbacks.
/// Dereferencing a unit can itself queue a placement for the next flush.
pub fn take_queued(world: &mut crate::World) -> Vec<QueuedPlacement> {
    std::mem::take(&mut world.active_lists.placements)
}

pub fn reset_in(world: &mut crate::World) {
    world.units_mut().chain_first = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_and_resort_keep_the_original_equal_x_order() {
        use crate::world::unit::Unit;
        use Before::Head;
        let mut units = Units::new();
        let [a, b, c] = [10, 20, 30].map(|x| {
            let mut unit = Unit::new(true);
            unit.rts.tile_xy.get_or_insert_default()[0] = x;
            units.insert(Box::new(unit), false).1
        });
        set_first(&mut units, Some(a));
        for (prev, current, next) in [(Head, a, Some(b)), (Before::Unit(a), b, Some(c)), (Before::Unit(b), c, None)] {
            units.get_by_handle_mut(current).unwrap().tile_node = Some(RtsUnitLink { prev: Some(prev), next });
        }
        assert_eq!(place_after(&units, None, 20), Before::Unit(a));
        assert_eq!(place_after(&units, Some(b), 20), Before::Unit(b));
        assert_eq!(place_after(&units, Some(c), 20), Before::Unit(b));
        assert_eq!(place_after(&units, Some(b), 5), Head);
        assert_eq!(place_after(&units, Some(a), 35), Before::Unit(c));
        assert_eq!(resort_after(&units, 20, Before::Unit(a), Some(b)), Before::Unit(a));
        assert_eq!(resort_after(&units, 20, Before::Unit(b), Some(c)), Before::Unit(b));
        assert_eq!(resort_after(&units, 5, Before::Unit(c), None), Head);
        assert_eq!(resort_after(&units, 35, Head, Some(a)), Before::Unit(c));
    }

    #[test]
    fn physics_batch_keeps_initial_slots_but_refreshes_each_unit() {
        let mut w = crate::World::new();
        w.set_player(crate::ids::PlayerId::new(2).unwrap(), Box::default());
        let [(first, a), (second, b)] = [(); 2].map(|_| {
            let mut u = crate::world::Unit::new(true);
            u.rts.is_valid = true;
            w.units_mut().insert(Box::new(u), true)
        });
        queue_in(&mut w, Some(a), None);
        queue_in(&mut w, Some(b), Some(a));
        let mut batch = PlacementBatch::start(&w, true);
        assert_eq!(batch.next(&w).unwrap().unit, a);
        w.set_player(crate::ids::PlayerId::new(4).unwrap(), Box::default());
        w.units_mut().get_mut(first).unwrap().rts.is_valid = false;
        w.units_mut().get_mut(second).unwrap().rts.tile_xy.get_or_insert_default()[0] = 73;
        queue_in(&mut w, Some(b), None);
        assert_eq!(batch.next(&w), Some(PlacementEntry { unit: b, class: None, x: 73, anchor: None }));
        assert_eq!(batch.next(&w), None);
        assert_eq!(batch.players, 3);
        assert_eq!(w.active_lists.placements.len(), 3);
    }

    #[test]
    fn the_queue_is_placed_released_and_emptied() {
        let mut w = crate::World::new();
        let [(id, a), (next, b)] = [(); 2].map(|_| {
            let mut u = crate::world::Unit::new(true);
            u.rts.is_valid = true;
            u.tile_node = Some(Default::default());
            w.units_mut().insert(Box::new(u), true)
        });
        let start = w.units().holders(id).unwrap();
        Change::Queue(None).apply_in(&mut w, Some(a));
        Change::Queue(Some(a)).apply_in(&mut w, Some(b));
        assert_eq!(w.units().holders(id), Some(start + 1));
        assert_eq!(w.units().holders(next), Some(start + 1));
        let snapshot: Vec<_> = PlacementBatch::start(&w, false).pending.collect();
        assert_eq!(snapshot, [(a, None), (b, Some(a))]);
        for (unit, creator) in snapshot {
            Change::Place { anchor: creator, x: 0 }.apply_in(&mut w, Some(unit));
        }
        assert_eq!(first_in(w.units()), Some(a));
        assert_eq!(link_of(w.units(), b), Some(RtsUnitLink { next: None, prev: Some(Before::Unit(a)) }));
        Change::Queue(Some(a)).apply_in(&mut w, Some(b));
        let release = take_queued(&mut w);
        assert!(take_queued(&mut w).is_empty());
        assert_eq!(release, [(a, None), (b, Some(a)), (b, Some(a))]);
        for (unit, _) in release {
            let id = w.units().id_of_handle(unit).unwrap();
            w.units_mut().release_holder(id);
        }
        assert!(w.active_lists.placements.is_empty());
        assert_eq!(w.units().holders(id), Some(start));
        assert_eq!(w.units().holders(next), Some(start));
    }

    #[test]
    fn the_tile_chain_links_after_a_head_or_a_unit() {
        let mut w = crate::World::new();
        let [a, b, c] = [(); 3].map(|_| {
            let mut u = crate::world::Unit::new(true);
            u.rts.is_valid = true;
            u.rts.tile_xy = Some([0, 0]);
            u.tile_node = Some(Default::default());
            w.units_mut().insert(Box::new(u), true).1
        });
        for (unit, after) in [(a, Before::Head), (b, Before::Head), (c, Before::Unit(b))] {
            Change::Link(after).apply_in(&mut w, Some(unit));
        }
        let chain = |world: &crate::World| {
            check_list(world.units(), c"test");
            let mut v = Vec::new();
            let mut next = first_in(world.units());
            while let Some(u) = next {
                v.push(u);
                next = link_of(world.units(), u).unwrap().next;
            }
            v
        };
        assert_eq!(chain(&w), [b, c, a]);
        let id = w.units().id_of_handle(b).unwrap();
        let moving = w.units_mut().get_mut(id).unwrap();
        moving.unit.complex_unit = Some(id);
        moving.rts.tile_xy.get_or_insert_default()[0] = 1;
        Change::Resort.apply_in(&mut w, Some(b));
        assert_eq!(chain(&w), [c, a, b]);
        w.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[0] = -1;
        Change::Resort.apply_in(&mut w, Some(b));
        assert_eq!(chain(&w), [b, c, a]);
        // No unit: every change leaves the chain and the queue alone.
        let placed = [Change::Place { anchor: None, x: 0 }, Change::Place { anchor: Some(a), x: 9 }];
        let others = [Change::Unlink, Change::Link(Before::Head), Change::Link(Before::Unit(a)), Change::Resort];
        for change in placed.into_iter().chain(others).chain([Change::Queue(Some(a))]) {
            change.apply_in(&mut w, None);
            assert_eq!(chain(&w), [b, c, a]);
            assert!(w.active_lists.placements.is_empty());
        }
        Change::Unlink.apply_in(&mut w, Some(b));
        assert_eq!(chain(&w), [c, a]);
        // A unit out of the chain stays out, wherever its tile would put it.
        for x in [-1, 0, 1] {
            w.units_mut().get_mut(id).unwrap().rts.tile_xy.get_or_insert_default()[0] = x;
            Change::Resort.apply_in(&mut w, Some(b));
            assert_eq!(chain(&w), [c, a]);
            assert_eq!(link_of(w.units(), b), Some(RtsUnitLink::default()));
        }
        assert_eq!(link_of(w.units(), c).unwrap().prev, Some(Before::Head));
        Change::Unlink.apply_in(&mut w, Some(a));
        assert_eq!(chain(&w), [c]);
        Change::Unlink.apply_in(&mut w, Some(c));
        assert!(chain(&w).is_empty());
    }
}

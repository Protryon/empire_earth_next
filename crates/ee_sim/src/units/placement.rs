//! The world's x-sorted unit chain. Link edits and their store updates are
//! atomic with respect to readers. No game callbacks run under a world borrow.
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::world::unit::{RtsUnitLink, Units};
use core::ffi::CStr;

/// A unit waiting to be placed, and the unit that created it.
pub(crate) type QueuedPlacement = (UnitHandle, Option<UnitHandle>);

/// The previous link of the first unit. An issued unit handle carries its kind
/// in the upper bits, so 1 is never a unit. It is not a saved ID either.
pub const HEAD: usize = 1;

pub(super) fn first_in(units: &Units) -> usize {
    units.first_placed().map_or(0, |unit| unit.as_handle() as usize)
}

fn set_first(units: &mut Units, unit: usize) {
    units.chain_first = units.id_of_handle(unit as u64);
}

fn fields(units: &Units, unit: usize) -> &crate::world::unit_fields::EeUnitsRtsUnitFields {
    &units.get_by_handle(unit as u64).expect("live unit").rts
}

enum LinkSlot {
    Next,
    Prev,
}
fn link_pair(units: &Units, unit: usize) -> Option<(usize, usize)> {
    units.get_by_handle(unit as u64)?.tile_node.map(|l| (l.next, l.prev))
}
fn set_link(units: &mut Units, unit: usize, which: LinkSlot, value: usize) {
    if let Some(link) = units.get_by_handle_mut(unit as u64).and_then(|u| u.tile_node.as_mut()) {
        match which {
            LinkSlot::Next => link.next = value,
            LinkSlot::Prev => link.prev = value,
        }
    }
}
macro_rules! failed {
    ($c:expr, $where:expr, $what:expr, $unit:expr, $other:expr) => {
        list_failed($c, $where, $what, $unit, $other)
    };
}

/// `RTSUnitListFailed`: the broken chain reported on stderr (where, what, the unit and its links, the other unit's or
/// the chain head's), then the process stops (a test panics with `what`).
fn list_failed(c: &Units, where_: &CStr, what: &CStr, unit: usize, other: usize) {
    let text = |p: &CStr| p.to_string_lossy().into_owned();
    let mut line = format!("EE-UNITLIST FAILED in {}: {}; ", text(where_), text(what));
    let links = |c: &Units, u: usize| link_pair(c, u).map_or((0, 0), |(next, prev)| (prev, next));
    if unit != 0 {
        let (id, x, y, valid) = {
            let f = fields(c, unit);
            (f.mUnitID, f.mTileX, f.mTileY, f.mIsValid as i32)
        };
        let node = crate::ids::TileNodeHandle::opt_raw(fields(c, unit).mTileNode);
        let (prev, next) = links(c, unit);
        line += &format!(
            "unit {unit:#x} id {id:08x} x {x} y {y} valid {valid} node {node:#x} prev {prev:#x} next {next:#x}"
        );
    } else {
        line += "unit 0x0 id 00000000 x 0 y 0 valid -1 node 0x0 prev 0x0 next 0x0";
    }
    if other != 0 && other != HEAD {
        let (id, x, valid) = {
            let f = fields(c, other);
            (f.mUnitID, f.mTileX, f.mIsValid as i32)
        };
        let (prev, next) = links(c, other);
        line += &format!("; other {other:#x} id {id:08x} x {x} valid {valid} prev {prev:#x} next {next:#x}");
    } else if other != 0 {
        line += &format!("; other: the chain's head {other:#x}");
    }
    eprintln!("{line}");
    #[cfg(test)]
    panic!("{}", text(what));
    #[cfg(not(test))]
    std::process::abort();
}

/// A unit (or a chain head) is in a chain: a head always is; a unit has a previous link.
fn in_chain(c: &Units, unit: usize) -> bool {
    if unit == HEAD {
        return true;
    }
    link_pair(c, unit).is_some_and(|(_, prev)| prev != 0)
}

/// `RTSCheckNeighbours` (debugging): the unit's neighbours point back at it.
fn check_neighbours(c: &Units, unit: usize, where_: &core::ffi::CStr) {
    let (next, prev) = link_pair(c, unit).unwrap_or((0, 0));
    if prev == 0 {
        if next != 0 {
            failed!(c, where_, c"a next link without a previous one", unit, next);
        }
        return;
    }

    if prev == HEAD {
        if first_in(c) != unit {
            failed!(c, where_, c"the head's first unit is another", unit, prev);
        }
    } else if link_pair(c, prev).is_none_or(|(pnext, _)| pnext != unit) {
        failed!(c, where_, c"the previous unit's next is another", unit, prev);
    } else if !in_chain(c, prev) {
        failed!(c, where_, c"the previous unit is in no chain", unit, prev);
    }
    if next != 0 && link_pair(c, next).is_none_or(|(_, nprev)| nprev != unit) {
        failed!(c, where_, c"the next unit's previous is another", unit, next);
    }
}

/// `RTSCheckUnitList` (debugging, `EE_CHECK_UNIT_LIST`): a whole chain walked.
fn check_list(c: &Units, where_: &CStr) {
    if !c.checks_links() {
        return;
    }
    let mut prev = HEAD;
    let mut count: u32 = 0;
    let mut unit = first_in(c);
    while unit != 0 {
        let Some((unext, uprev)) = link_pair(c, unit) else {
            list_failed(c, where_, c"a unit in the chain has no node", unit, prev);
            return;
        };
        if uprev != prev {
            list_failed(c, where_, c"a unit's previous is not the unit before it", unit, prev);
        }
        if !fields(c, unit).mIsValid {
            list_failed(c, where_, c"an invalid (removed) unit is in the chain", unit, prev);
        }
        count += 1;
        if count > (1 << 22) {
            list_failed(c, where_, c"the chain loops (over 4M units)", unit, prev);
        }
        prev = unit;
        unit = unext;
    }
}

/// `RTSUnit::Link`: into the tile chain after `after` (a unit, or the chain's head: then first).
fn link_after(c: &mut Units, unit: usize, after: usize) {
    unlink_in(c, unit);
    let check = c.checks_links();
    if check && !fields(c, unit).mIsValid {
        failed!(c, c"RTSUnit::Link", c"linking a removed (invalid) unit", unit, after);
    }
    if check && !in_chain(c, after) {
        failed!(c, c"RTSUnit::Link", c"linking after a unit that is in no chain", unit, after);
    }

    let next = if after == HEAD {
        let first = first_in(c);
        set_link(c, unit, LinkSlot::Next, first);
        set_link(c, unit, LinkSlot::Prev, after);
        set_first(c, unit);
        first
    } else {
        let after_next = link_pair(c, after).map_or(0, |(n, _)| n);
        set_link(c, unit, LinkSlot::Next, after_next);
        set_link(c, unit, LinkSlot::Prev, after);
        set_link(c, after, LinkSlot::Next, unit);
        after_next
    };
    if next != 0 {
        set_link(c, next, LinkSlot::Prev, unit);
    }
    if check {
        check_neighbours(c, unit, c"RTSUnit::Link (after)");
    }
}

/// `RTSUnit::Unlink`: out of the tile chain.
fn unlink_in(c: &mut Units, unit: usize) {
    if c.checks_links() {
        check_neighbours(c, unit, c"RTSUnit::Unlink (before)");
    }
    let (next, prev) = link_pair(c, unit).unwrap_or((0, 0));
    if next != 0 {
        set_link(c, next, LinkSlot::Prev, prev);
    }
    if prev != 0 {
        if prev == HEAD {
            set_first(c, next);
        } else {
            set_link(c, prev, LinkSlot::Next, next);
        }
    }
    set_link(c, unit, LinkSlot::Next, 0);
    set_link(c, unit, LinkSlot::Prev, 0);
}

/// Locate the insertion point from the current neighbours. Resorting
/// stops between equal keys; fresh placements stop before the next equal
/// key. The chain head is a sentinel, never a unit.
fn resort_after(units: &Units, x: i32, link: RtsUnitLink) -> usize {
    let RtsUnitLink { prev, mut next } = link;
    let mut at = if prev == HEAD { next } else { prev };
    if next == 0 {
        next = prev;
    }
    while next != 0 && at != HEAD {
        let left = units.get_by_handle(at as u64).expect("live left neighbour");
        if left.rts.mTileX > x {
            next = at;
            at = left.tile_node.expect("linked neighbour").prev;
        } else {
            let right = units.get_by_handle(next as u64).expect("live right neighbour");
            if right.rts.mTileX >= x {
                break;
            }
            at = next;
            next = right.tile_node.expect("linked neighbour").next;
        }
    }
    at
}

fn place_after(units: &Units, creator: Option<UnitHandle>, x: i32) -> usize {
    let mut next = first_in(units);
    let mut at = HEAD;
    if let Some(creator) = creator {
        at = creator.raw();
        let anchor = units.get_by_handle(creator).expect("live creator");
        match x.cmp(&anchor.rts.mTileX) {
            std::cmp::Ordering::Equal => return at,
            std::cmp::Ordering::Less => {
                at = anchor.tile_node.expect("linked creator").prev;
                while at != HEAD {
                    let u = units.get_by_handle(at as u64).expect("live previous unit");
                    if x >= u.rts.mTileX {
                        break;
                    }
                    at = u.tile_node.expect("linked unit").prev;
                }
                return at;
            }
            std::cmp::Ordering::Greater => next = anchor.tile_node.expect("linked creator").next,
        }
    }
    while next != 0 {
        let u = units.get_by_handle(next as u64).expect("live next unit");
        if x <= u.rts.mTileX {
            break;
        }
        at = next;
        next = u.tile_node.expect("linked unit").next;
    }
    at
}

#[derive(Clone, Copy)]
pub(super) enum Change {
    Unlink,
    Link(usize),
    Queue(Option<UnitHandle>),
    Place { anchor: Option<UnitHandle>, x: i32 },
    Resort,
    Reset,
}

impl Change {
    pub(super) fn apply_in(self, w: &mut crate::World, handle: Option<UnitHandle>) {
        let units = w.units_mut();
        let mut unit = UnitHandle::opt_raw(handle);
        match self {
            Self::Queue(creator) => {
                if let Some((id, handle)) = units.id_of_handle(handle).zip(handle) {
                    units.add_holder(id);
                    w.active_lists.placements.push((handle, creator));
                }
            }
            Self::Reset => units.chain_first = None,
            Self::Unlink => unlink_in(units, unit),
            Self::Link(after) => link_after(units, unit, after),
            Self::Place { anchor, x } => {
                let at = place_after(units, anchor, x);
                link_after(units, unit, at);
            }
            Self::Resort => {
                let Some(cx) =
                    units.get_by_handle(handle).and_then(|u| u.unit.mComplexUnit).and_then(|id| units.get(id))
                else {
                    return;
                };
                let Some(link) = cx.tile_node else { return };
                if link.prev == HEAD && link.next == 0 {
                    return;
                }
                unit = cx.as_handle() as usize;
                let x = cx.rts.mTileX;
                unlink_in(units, unit);
                let at = resort_after(units, x, link);
                link_after(units, unit, at);
            }
        }
    }
}

pub fn queue_in(world: &mut crate::World, unit: Option<UnitHandle>, creator: Option<UnitHandle>) {
    Change::Queue(creator).apply_in(world, unit)
}

/// `after` is a unit's handle or [`HEAD`], as in the chain's links.
pub fn link_in(world: &mut crate::World, unit: UnitHandle, after: usize) {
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
        let cls = u.unit.mUnitClass.and_then(|id| w.class(id));
        if !u.rts.mIsValid {
            let (id, x, y) = (u.rts.mUnitID, u.rts.mTileX, u.rts.mTileY);
            let name = cls.map_or("", |cls| cls.name_str());
            eprintln!("EE-UNITLIST: placement skips a removed unit (id {id:08x}, {name}, tile {x},{y})");
            return None;
        }
        let anchor = w.units().get_by_handle(creator).and_then(|at| {
            if at.rts.mIsValid && at.rts.mTileNode.is_some() && at.tile_node.is_some_and(|l| l.prev != 0) {
                creator
            } else {
                let id = at.rts.mUnitID;
                eprintln!("EE-UNITLIST: placement after a unit no longer in the list (id {id:08x}), from the head");
                None
            }
        });
        Some(Self { unit, class: cls.map(|c| c.as_handle()), x: u.rts.mTileX, anchor })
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
        if u.unit.mHitPoints <= 0 || u.complex.mIsCollidable == 0 {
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
            let region = if u.rts.mTileNode.is_some() {
                self.refresh = Some(entry);
                u.rts.mTile.and_then(|pos| w.map()?.tile_at_pos(pos)).map(|_| class)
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
                    unit.raw_u64(),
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
    Change::Reset.apply_in(world, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_and_resort_keep_the_original_equal_x_order() {
        use crate::world::unit::{RtsUnitLink, Unit, Units};
        let mut units = Units::new();
        let head = HEAD;
        let [a, b, c] = [10, 20, 30].map(|x| {
            let mut unit = Unit::new(true);
            unit.rts.mTileX = x;
            units.insert(Box::new(unit), false).1 as usize
        });
        set_first(&mut units, a);
        for (prev, current, next) in [(head, a, b), (a, b, c), (b, c, 0)] {
            units.get_by_handle_mut(current as u64).unwrap().tile_node = Some(RtsUnitLink { prev, next });
        }
        assert_eq!(place_after(&units, None, 20), a);
        assert_eq!(place_after(&units, UnitHandle::from_raw(b), 20), b);
        assert_eq!(place_after(&units, UnitHandle::from_raw(c), 20), b);
        assert_eq!(place_after(&units, UnitHandle::from_raw(b), 5), head);
        assert_eq!(place_after(&units, UnitHandle::from_raw(a), 35), c);
        assert_eq!(resort_after(&units, 20, RtsUnitLink { prev: a, next: b }), a);
        assert_eq!(resort_after(&units, 20, RtsUnitLink { prev: b, next: c }), b);
        assert_eq!(resort_after(&units, 5, RtsUnitLink { prev: c, next: 0 }), head);
        assert_eq!(resort_after(&units, 35, RtsUnitLink { prev: head, next: a }), c);
    }

    #[test]
    fn physics_batch_keeps_initial_slots_but_refreshes_each_unit() {
        let mut w = crate::World::new();
        w.set_player(crate::ids::PlayerId::new(2).unwrap(), Box::default());
        let [(first, a), (second, b)] = [(); 2].map(|_| {
            let mut u = crate::world::Unit::new(true);
            u.rts.mIsValid = true;
            w.units_mut().insert_unit(Box::new(u), true)
        });
        queue_in(&mut w, Some(a), None);
        queue_in(&mut w, Some(b), Some(a));
        let mut batch = PlacementBatch::start(&w, true);
        assert_eq!(batch.next(&w).unwrap().unit, a);
        w.set_player(crate::ids::PlayerId::new(4).unwrap(), Box::default());
        w.units_mut().get_mut(first).unwrap().rts.mIsValid = false;
        w.units_mut().get_mut(second).unwrap().rts.mTileX = 73;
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
            u.rts.mIsValid = true;
            u.tile_node = Some(Default::default());
            w.units_mut().insert_unit(Box::new(u), true)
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
        assert_eq!(first_in(w.units()), a.raw());
        assert_eq!(link_pair(w.units(), b.raw()), Some((0, a.raw())));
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
            u.rts.mIsValid = true;
            u.tile_node = Some(Default::default());
            w.units_mut().insert(Box::new(u), true).1 as usize
        });
        for (unit, after) in [(a, HEAD), (b, HEAD), (c, b)] {
            Change::Link(after).apply_in(&mut w, UnitHandle::from_raw(unit));
        }
        let chain = |world: &crate::World| {
            check_list(world.units(), c"test");
            let mut v = Vec::new();
            let mut u = first_in(world.units());
            while u != 0 {
                v.push(u);
                u = link_pair(world.units(), u).unwrap().0;
            }
            v
        };
        assert_eq!(chain(&w), [b, c, a]);
        let id = w.units().id_of_handle(b as u64).unwrap();
        let moving = w.units_mut().get_mut(id).unwrap();
        moving.unit.mComplexUnit = Some(id);
        moving.rts.mTileX = 1;
        Change::Resort.apply_in(&mut w, UnitHandle::from_raw(b));
        assert_eq!(chain(&w), [c, a, b]);
        w.units_mut().get_mut(id).unwrap().rts.mTileX = -1;
        Change::Resort.apply_in(&mut w, UnitHandle::from_raw(b));
        assert_eq!(chain(&w), [b, c, a]);
        Change::Unlink.apply_in(&mut w, UnitHandle::from_raw(b));
        assert_eq!(chain(&w), [c, a]);
        assert_eq!(link_pair(w.units(), c).unwrap().1, HEAD);
        Change::Unlink.apply_in(&mut w, UnitHandle::from_raw(a));
        assert_eq!(chain(&w), [c]);
        Change::Unlink.apply_in(&mut w, UnitHandle::from_raw(c));
        assert!(chain(&w).is_empty());
    }
}

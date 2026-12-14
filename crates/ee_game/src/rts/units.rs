//! RTS unit initialization, tile updates and object lifetime. The simulation owns the player lists.

use core::ffi::CStr;

use ee_sim::world::unit::RtsUnitLink;
use ee_sim::world::unit_fields::EeUnitsRtsUnitFields;

ee_base::cpp_shims! {
    trait UnitsCppShims;
    // a unit
    fn dummy_head(link: usize) -> usize = crate::gamecpp::unit_ai_host::rtsucpp_dummy_head;
    fn head_first_slot(head: usize) -> *mut usize = crate::gamecpp::unit_ai_host::rtsucpp_head_first_slot;
    fn store_linked(unit: usize) = ee_sim::units::unit_calls::shims::store_linked;
    fn store_remove(unit: usize) = ee_sim::units::unit_calls::shims::store_remove;
    fn unregister(unit: usize) = registry::unregister;
    fn map_tile(map: usize, x: i32, y: i32) -> usize = registry::map_tile;
}

/// Game map and registry access for unit cleanup.
#[cfg(not(test))]
mod registry {
    /// `map->GetTile(x, y)` (0 off the map; was EEComplexUnit.cpp's `ee_rtsucpp_map_tile`)
    pub(super) fn map_tile(map: usize, x: i32, y: i32) -> usize {
        crate::gamecpp::map::map_tile(map, i64::from(x), i64::from(y))
    }
    pub(super) fn unregister(unit: usize) {
        let id = crate::gamecpp::records::with_unit(unit, |u| u.rts.mUnitID);
        if id != super::NO_ID {
            ee_sim::units::ffi::ee_units_unregister(id, unit as *mut core::ffi::c_void);
        }
    }
}

/// The C++ shims and a unit's record.
pub trait UnitsCpp: UnitsCppShims {
    /// Reads the unit's `EeUnitsRtsUnitFields` from the `Units` arena; the tests' units are tables.
    fn with_unit_fields<R>(&mut self, unit: usize, f: impl FnOnce(&EeUnitsRtsUnitFields) -> R) -> R {
        crate::gamecpp::records::with_unit(unit, |u| f(&u.rts))
    }
    /// Mutates the unit's `EeUnitsRtsUnitFields` from the `Units` arena; the tests' units are tables.
    fn with_unit_fields_mut<R>(&mut self, unit: usize, f: impl FnOnce(&mut EeUnitsRtsUnitFields) -> R) -> R {
        crate::gamecpp::records::with_unit_mut(unit, |u| f(&mut u.rts))
    }
    #[cfg(test)]
    fn unit_id_of(&self, unit: usize) -> Option<ee_sim::ids::UnitId> {
        crate::gamecpp::records::arena_unit_id(unit as u64)
    }
    /// Reads the unit's owned tile-chain link (`Unit::tile_node`).
    fn unit_tile_link(&mut self, unit: usize) -> Option<RtsUnitLink> {
        crate::gamecpp::records::with_unit(unit, |u| u.tile_node)
    }
    /// Sets or clears the unit's owned tile-chain link (`Unit::tile_node`) and keeps `mTileNode` in sync.
    fn set_unit_tile_link(&mut self, unit: usize, link: Option<RtsUnitLink>) {
        crate::gamecpp::records::with_units_mut(|units| {
            let id = crate::gamecpp::records::unit_id_in(units, unit as u64).expect("live unit");
            let u = units.get_mut(id).expect("live unit");
            u.tile_node = link;
            u.rts.mTileNode = link.and_then(|_| ee_sim::ids::TileNodeHandle::from_u64(id.to_raw()));
        });
    }
    /// Mutates the unit's owned tile-chain link in place if present.
    fn with_unit_tile_link_mut(&mut self, unit: usize, f: impl FnOnce(&mut RtsUnitLink)) {
        crate::gamecpp::records::with_unit_mut(unit, |u| {
            if let Some(link) = &mut u.tile_node {
                f(link);
            }
        });
    }
}

#[cfg(not(test))]
impl UnitsCpp for ee_base::shim::ShimFfi {}

/// The unit's record members the lists use (units round 15: `mTileNode`, `mNext`, `mPrevious`, `mTile` and `mPlayer`
/// are `EeUnitsRtsUnitFields` members).
fn tile_node<C: UnitsCpp>(c: &mut C, unit: usize) -> usize {
    ee_sim::ids::TileNodeHandle::opt_raw(c.with_unit_fields(unit, |f| f.mTileNode))
}
/// The unit's link's two members (`RTSUnitLink`: next, then previous).
#[derive(Clone, Copy)]
enum LinkSlot {
    Next = 0,
    Prev = 1,
}
fn link_pair<C: UnitsCpp>(c: &mut C, unit: usize) -> Option<(usize, usize)> {
    c.unit_tile_link(unit).map(|l| (l.next, l.prev))
}
fn set_link<C: UnitsCpp>(c: &mut C, unit: usize, which: LinkSlot, value: usize) {
    c.with_unit_tile_link_mut(unit, |l| match which {
        LinkSlot::Next => l.next = value,
        LinkSlot::Prev => l.prev = value,
    });
}
fn head_first_slot_mut<'a, C: UnitsCpp>(c: &mut C, head: usize) -> &'a mut usize {
    // SAFETY: the head's member
    crate::gamecpp::records::at_head_mut(c.head_first_slot(head) as usize, 0)
}
fn head_first<C: UnitsCpp>(c: &mut C, head: usize) -> usize {
    *head_first_slot_mut(c, head)
}
fn set_head_first<C: UnitsCpp>(c: &mut C, head: usize, unit: usize) {
    *head_first_slot_mut(c, head) = unit;
}
/// No tile (`-10000`).
const OFF_MAP: i32 = -10000;

macro_rules! failed {
    ($c:expr, $where:expr, $what:expr, $unit:expr, $other:expr) => {
        list_failed($c, $where, $what, $unit, $other)
    };
}

/// Whether the unit chains are checked (`EE_CHECK_UNIT_LIST` set, not "0"; read once, said once on stderr).
fn check_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(test)
        || *ON.get_or_init(|| {
            let on = std::env::var_os("EE_CHECK_UNIT_LIST").is_some_and(|v| !v.is_empty() && v != "0");
            if on {
                eprintln!("EE-UNITLIST: checking the unit chains (EE_CHECK_UNIT_LIST)");
            }
            on
        })
}

/// `RTSUnitListFailed`: the broken chain reported on stderr (where, what, the unit and its links, the other unit's or
/// the chain head's), then the process stops (a test panics with `what`).
fn list_failed<C: UnitsCpp>(c: &mut C, where_: &CStr, what: &CStr, unit: usize, other: usize) {
    let text = |p: &CStr| p.to_string_lossy().into_owned();
    let mut line = format!("EE-UNITLIST FAILED in {}: {}; ", text(where_), text(what));
    let links = |c: &mut C, u: usize| link_pair(c, u).map_or((0, 0), |(next, prev)| (prev, next));
    if unit != 0 {
        let (id, x, y, valid) = c.with_unit_fields(unit, |f| (f.mUnitID, f.mTileX, f.mTileY, f.mIsValid as i32));
        let node = tile_node(c, unit);
        let (prev, next) = links(c, unit);
        line += &format!(
            "unit {unit:#x} id {id:08x} x {x} y {y} valid {valid} node {node:#x} prev {prev:#x} next {next:#x}"
        );
    } else {
        line += "unit 0x0 id 00000000 x 0 y 0 valid -1 node 0x0 prev 0x0 next 0x0";
    }
    if other != 0 && c.dummy_head(other) == 0 {
        let (id, x, valid) = c.with_unit_fields(other, |f| (f.mUnitID, f.mTileX, f.mIsValid as i32));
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
fn in_chain<C: UnitsCpp>(c: &mut C, unit: usize) -> bool {
    if c.dummy_head(unit) != 0 {
        return true;
    }
    link_pair(c, unit).is_some_and(|(_, prev)| prev != 0)
}

/// `RTSCheckNeighbours` (debugging): the unit's neighbours point back at it.
fn check_neighbours<C: UnitsCpp>(c: &mut C, unit: usize, where_: &core::ffi::CStr) {
    let (next, prev) = link_pair(c, unit).unwrap_or((0, 0));
    if prev == 0 {
        if next != 0 {
            failed!(c, where_, c"a next link without a previous one", unit, next);
        }
        return;
    }
    let head = c.dummy_head(prev);
    if head != 0 {
        if head_first(c, head) != unit {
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
pub fn check_unit_list<C: UnitsCpp>(c: &mut C, head: usize, where_: &CStr) {
    if !check_on() || head == 0 {
        return;
    }
    let mut prev = head;
    let mut count: u32 = 0;
    let mut unit = head_first(c, head);
    while unit != 0 {
        let Some((unext, uprev)) = link_pair(c, unit) else {
            list_failed(c, where_, c"a unit in the chain has no node", unit, prev);
            return;
        };
        if uprev != prev {
            list_failed(c, where_, c"a unit's previous is not the unit before it", unit, prev);
        }
        if !c.with_unit_fields(unit, |f| f.mIsValid) {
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

/// `RTSUnit::Reset`: no id, no node, tile or neighbours, off the map, no owner, flags cleared.
pub fn reset<C: UnitsCpp>(c: &mut C, unit: usize) {
    c.with_unit_fields_mut(unit, |f| {
        f.mUnitID = 0xffff_ffff;
        f.mTileNode = None;
        f.mTile = None;
        f.mTileX = OFF_MAP;
        f.mTileY = OFF_MAP;
        f.mNext = None;
        f.mPrevious = None;
        f.mPlayer = None;
        f.mIsQueuedForDelete = false;
        f.mIsEditorSelected = false;
        f.mIsValid = false;
        f.mIsNodeFreed = false;
    });
    c.set_unit_tile_link(unit, None);
}

/// `RTSUnit::RTSUnit`'s body: reset, not valid, the node freed.
pub fn construct<C: UnitsCpp>(c: &mut C, unit: usize) {
    c.with_unit_fields_mut(unit, |f| {
        f.mObjectKind.mValue = 0;
        f.mInUnitStore = false;
    });
    reset(c, unit);
    c.with_unit_fields_mut(unit, |f| {
        f.mIsValid = false;
        f.mIsNodeFreed = true;
    });
}

/// `RTSUnit::Initialize`: reset, valid, a new link unless `linked` is 0.
pub fn initialize<C: UnitsCpp>(c: &mut C, unit: usize, linked: i32) {
    reset(c, unit);
    c.set_unit_tile_link(unit, (linked != 0).then(RtsUnitLink::default));
    c.with_unit_fields_mut(unit, |f| {
        f.mIsValid = true;
        f.mIsNodeFreed = false;
    });
}

/// `RTSUnit::Link`: into the tile chain after `after` (a unit, or the chain's head: then first).
pub fn link_after<C: UnitsCpp>(c: &mut C, unit: usize, after: usize) {
    unlink(c, unit);
    let check = check_on();
    if check && !c.with_unit_fields(unit, |f| f.mIsValid) {
        failed!(c, c"RTSUnit::Link", c"linking a removed (invalid) unit", unit, after);
    }
    if check && !in_chain(c, after) {
        failed!(c, c"RTSUnit::Link", c"linking after a unit that is in no chain", unit, after);
    }
    let head = c.dummy_head(after);
    let next = if head != 0 {
        let first = head_first(c, head);
        set_link(c, unit, LinkSlot::Next, first);
        set_link(c, unit, LinkSlot::Prev, after);
        set_head_first(c, head, unit);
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
    c.store_linked(unit);
}

/// `RTSUnit::Unlink`: out of the tile chain.
pub fn unlink<C: UnitsCpp>(c: &mut C, unit: usize) {
    if check_on() {
        check_neighbours(c, unit, c"RTSUnit::Unlink (before)");
    }
    let (next, prev) = link_pair(c, unit).unwrap_or((0, 0));
    if next != 0 {
        set_link(c, next, LinkSlot::Prev, prev);
    }
    if prev != 0 {
        let head = c.dummy_head(prev);
        if head != 0 {
            set_head_first(c, head, next);
        } else {
            set_link(c, prev, LinkSlot::Next, next);
        }
    }
    set_link(c, unit, LinkSlot::Next, 0);
    set_link(c, unit, LinkSlot::Prev, 0);
    c.store_linked(unit);
}

/// `ESVERIFY_AT` of RTSUnit.cpp.
fn verify(ok: bool, line: u32, expression: &core::ffi::CStr) {
    if ok {
        return;
    }
    #[cfg(not(test))]
    ee_base::error::verify_bytes(b"C:\\EEX\\RTS Engine\\Units\\RTSUnit.cpp", line, expression.to_bytes());
    #[cfg(test)]
    panic!("verify {line}: {expression:?}");
}

/// `RTSUnit::FreeNode`: out of the registry and the store, the link deleted.
pub fn free_node<C: UnitsCpp>(c: &mut C, unit: usize) {
    verify(!c.with_unit_fields(unit, |f| f.mIsValid), 119, c"this->mIsValid == false");
    c.unregister(unit);
    c.store_remove(unit);
    c.set_unit_tile_link(unit, None);
    c.with_unit_fields_mut(unit, |f| f.mIsNodeFreed = true);
}

/// `RTSUnit::UpdateTile`: the map's tile at the unit's tile coordinates (off the map: none; no such tile: off the
/// map).
pub fn update_tile<C: UnitsCpp>(c: &mut C, unit: usize, map: usize) {
    let (tx, ty) = c.with_unit_fields(unit, |f| (f.mTileX, f.mTileY));
    if tx == OFF_MAP || ty == OFF_MAP {
        c.with_unit_fields_mut(unit, |f| f.mTile = None);
    } else {
        let tile = c.map_tile(map, tx, ty);
        c.with_unit_fields_mut(unit, |f| {
            if tile == 0 {
                f.mTileX = OFF_MAP;
                f.mTileY = OFF_MAP;
                f.mTile = None;
            } else {
                f.mTile = Some(ee_sim::ids::TilePos::new(tx as u16, ty as u16));
            }
        });
    }
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use super::*;
    use core::ffi::c_void;
    use ee_base::shim::ShimFfi as Ffi;

    /// `RTSUnit::RTSUnit`'s body.
    pub fn ee_rts_unit_construct(unit: *mut c_void) {
        construct(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::Initialize`.
    pub fn ee_rts_unit_initialize(unit: *mut c_void, linked: i32) {
        initialize(&mut Ffi, unit as usize, linked)
    }

    /// `RTSUnit::Reset`.
    pub fn ee_rts_unit_reset(unit: *mut c_void) {
        reset(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::Link`.
    pub fn ee_rts_unit_link(unit: *mut c_void, after: *mut c_void) {
        link_after(&mut Ffi, unit as usize, after as usize)
    }

    /// `RTSUnit::Unlink`.
    pub fn ee_rts_unit_unlink(unit: *mut c_void) {
        unlink(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::FreeNode`.
    pub fn ee_rts_unit_free_node(unit: *mut c_void) {
        free_node(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::UpdateTile`.
    pub fn ee_rts_unit_update_tile(unit: *mut c_void, map: *mut c_void) {
        update_tile(&mut Ffi, unit as usize, map as usize)
    }

    /// `RTSCheckUnitList`.
    pub fn ee_rts_unit_check_list(head: *const c_void, where_: &CStr) {
        check_unit_list(&mut Ffi, head as usize, where_)
    }
}

// ---- the unit registry's C++ entry points (RTSUnit.cpp; LLE round 11) ----

/// The id of a unit without one.
const NO_ID: u32 = 0xffff_ffff;

/// `RTSResolveUnitID`: the registered unit of an id (NULL for the no-id value or an unregistered id).
pub fn ee_rts_unit_resolve(id: u32) -> *mut core::ffi::c_void {
    if id == NO_ID {
        return core::ptr::null_mut();
    }
    ee_sim::units::ffi::ee_units_resolve(id)
}

/// `RTSResolveUnitID` for a holder whose reference kept the unit alive: a unit invalidated since (out of every list)
/// still resolves, the original's holders kept pointers (the active lists' reference changes).
pub(crate) fn ee_rts_unit_resolve_referenced(id: u32) -> *mut core::ffi::c_void {
    if id == NO_ID {
        return core::ptr::null_mut();
    }
    ee_sim::units::ffi::ee_units_resolve_referenced(id)
}

/// Report a missing ID once. A unit without an ID cannot be resolved.
pub fn unit_handle_id(fields: &EeUnitsRtsUnitFields) -> u32 {
    static REPORTED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    let id = fields.mUnitID;
    if id == NO_ID && !REPORTED.swap(true, core::sync::atomic::Ordering::Relaxed) {
        eprintln!("EE-HANDLE: a handle to a unit without an id ({fields:p}): it resolves to nothing");
    }
    id
}

// (`RTSUnit::Describe`, `DescribeLong`: ee_sim units eu_describe.rs rts_text, units round 22)

#[cfg(test)]
mod tests {
    #[test]
    fn handles_preserve_the_full_id_and_unassigned_sentinel() {
        for id in [0, 0x8000_0000, NO_ID] {
            let fields = EeUnitsRtsUnitFields { mUnitID: id, ..Default::default() };
            assert_eq!(unit_handle_id(&fields), id);
        }
    }

    #[test]
    fn the_no_id_value_resolves_to_nothing() {
        assert!(ee_rts_unit_resolve(NO_ID).is_null());
    }

    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// A small world: units with records and links, and a log of the virtual calls.
    #[derive(Default)]
    struct World {
        fields: BTreeMap<usize, Box<EeUnitsRtsUnitFields>>,
        links: BTreeMap<usize, Option<RtsUnitLink>>,
        heads: BTreeMap<usize, Box<usize>>,
        log: RefCell<Vec<String>>,
    }

    impl World {
        fn new() -> World {
            World::default()
        }
        fn unit(&mut self, u: usize) {
            let f = EeUnitsRtsUnitFields { mIsValid: true, ..Default::default() };
            self.fields.insert(u, Box::new(f));
        }
        fn note(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
    }

    impl UnitsCpp for World {
        fn with_unit_fields<R>(&mut self, unit: usize, f: impl FnOnce(&EeUnitsRtsUnitFields) -> R) -> R {
            f(&self.fields[&unit])
        }
        fn with_unit_fields_mut<R>(&mut self, unit: usize, f: impl FnOnce(&mut EeUnitsRtsUnitFields) -> R) -> R {
            f(self.fields.get_mut(&unit).unwrap())
        }
        fn unit_id_of(&self, unit: usize) -> Option<ee_sim::ids::UnitId> {
            (unit != 0).then(|| ee_sim::ids::UnitId::from_parts(unit as u32, 1))
        }
        fn unit_tile_link(&mut self, unit: usize) -> Option<RtsUnitLink> {
            self.links.get(&unit).copied().flatten()
        }
        fn set_unit_tile_link(&mut self, unit: usize, link: Option<RtsUnitLink>) {
            self.links.insert(unit, link);
            let id_raw = self.unit_id_of(unit).map_or(0, |id| id.to_raw());
            self.fields.get_mut(&unit).unwrap().mTileNode =
                link.and_then(|_| ee_sim::ids::TileNodeHandle::from_u64(id_raw));
        }
        fn with_unit_tile_link_mut(&mut self, unit: usize, f: impl FnOnce(&mut RtsUnitLink)) {
            if let Some(Some(link)) = self.links.get_mut(&unit) {
                f(link);
            }
        }
    }

    impl UnitsCppShims for World {
        fn dummy_head(&mut self, link: usize) -> usize {
            if self.heads.contains_key(&link) {
                link
            } else {
                0
            }
        }
        fn head_first_slot(&mut self, head: usize) -> *mut usize {
            &mut **self.heads.get_mut(&head).unwrap()
        }
        fn store_linked(&mut self, unit: usize) {
            self.note(format!("store_linked({unit})"));
        }
        fn store_remove(&mut self, unit: usize) {
            self.note(format!("store_remove({unit})"));
        }
        fn unregister(&mut self, unit: usize) {
            self.note(format!("unregister({unit})"));
        }
        fn map_tile(&mut self, _map: usize, x: i32, _y: i32) -> usize {
            if x < 0 {
                0
            } else {
                0x77
            }
        }
    }

    #[test]
    fn the_tile_chain_links_after_a_head_or_a_unit() {
        let mut w = World::new();
        w.heads.insert(0x900, Box::new(0));
        for u in [0x10, 0x11, 0x12] {
            w.unit(u);
            initialize(&mut w, u, 1);
            w.fields.get_mut(&u).unwrap().mIsValid = true;
        }
        link_after(&mut w, 0x10, 0x900);
        link_after(&mut w, 0x11, 0x900); // first again: 0x11, 0x10
        link_after(&mut w, 0x12, 0x11); // 0x11, 0x12, 0x10
        let chain = |w: &mut World| {
            let mut v = Vec::new();
            let mut u = *w.heads[&0x900];
            while u != 0 {
                v.push(u);
                u = link_pair(w, u).map_or(0, |(n, _)| n);
            }
            v
        };
        assert_eq!(chain(&mut w), [0x11, 0x12, 0x10]);
        check_unit_list(&mut w, 0x900, c"test");
        unlink(&mut w, 0x11);
        assert_eq!(chain(&mut w), [0x12, 0x10]);
        assert_eq!(link_pair(&mut w, 0x12).unwrap().1, 0x900);
        invalidate(&mut w, 0x10);
        assert_eq!(chain(&mut w), [0x12]);
        assert!(!w.fields[&0x10].mIsValid);
        free_node(&mut w, 0x10);
        assert!(w.fields[&0x10].mIsNodeFreed);
        assert_eq!(w.fields[&0x10].mTileNode, None);
        // the tile
        w.fields.get_mut(&0x12).unwrap().mTileX = 4;
        w.fields.get_mut(&0x12).unwrap().mTileY = 5;
        update_tile(&mut w, 0x12, 1);
        assert_eq!(w.fields[&0x12].mTile, Some(ee_sim::ids::TilePos::new(4, 5)));
        w.fields.get_mut(&0x12).unwrap().mTileX = -3;
        update_tile(&mut w, 0x12, 1);
        assert_eq!((w.fields[&0x12].mTile, w.fields[&0x12].mTileX), (None, OFF_MAP));
    }
}

//! `RTSUnit`'s and `RTSPlayer`'s list bodies (LLE round 8, from `src/RTS Engine/Units/RTSUnit.cpp` and
//! `src/RTS Engine/Player/RTSPlayer.cpp`): a unit's two lists (its owner's, through `mNext`/`mPrevious`, and the
//! x-sorted tile chain, through its `RTSUnitLink` whose head may be an `RTSDummyUnit`), its life cycle's resets and
//! frees, and the player's unit list, its 128 id buckets and removal of killed units.
//!
//! The classes stay C++ (`ee/RTSUnit.h`, `ee/EEPlayer.h`); their plain members are the ee_sim records the classes
//! derive from (`EeUnitsRtsUnitFields`, `EeUnitsRtsPlayerFields`), read and written in place; the pointers, the
//! links and the buckets through one-statement shims ([`UnitsCpp`]), the virtuals and the unit store by call, in the
//! original's order.

use ee_sim::world::player_fields::EeUnitsRtsPlayerFields;
use ee_sim::world::unit::RtsUnitLink;
use ee_sim::world::unit_fields::EeUnitsRtsUnitFields;

ee_base::cpp_shims! {
    trait UnitsCppShims;
    // a unit
    fn store_remove(unit: usize) = ee_sim::units::unit_calls::shims::store_remove;
    fn unregister(unit: usize) = registry::unregister;
    fn map_tile(map: usize, x: i32, y: i32) -> usize = registry::map_tile;
    fn sight_on(unit: usize) = ee_sim::units::unit_calls::shims::sight_on_here;
    fn sight_off(unit: usize) = ee_sim::units::unit_calls::shims::sight_off_here;
    fn unit_reference(unit: usize) = ee_sim::units::unit_calls::shims::reference;
    fn unit_dereference(unit: usize) = ee_sim::units::unit_calls::shims::dereference;
    fn unit_invalidate(unit: usize) = ee_sim::units::unit_calls::shims::invalidate;
    fn register(unit: usize) = registry::register;
    fn store_insert(unit: usize, id: u32, player: usize) = ffi::player_calls::store_insert;
    // a player
    fn buckets(player: usize) -> *mut EeRtsUnitBucket = ee_sim::units::player_objects::buckets_of;
    fn removing_unit(player: usize, unit: usize) = ffi::player_calls::removing_unit;
    fn unit_removed(player: usize, unit: usize) = ffi::player_calls::unit_removed;
    fn removals_done(player: usize) = ffi::player_calls::removals_done;
}

/// `RTSRegisterUnit` and `RTSUnregisterUnit` of a unit (units round 21: were EEComplexUnit.cpp's shims)
#[cfg(not(test))]
mod registry {
    /// `map->GetTile(x, y)` (0 off the map; was EEComplexUnit.cpp's `ee_rtsucpp_map_tile`)
    pub(super) fn map_tile(map: usize, x: i32, y: i32) -> usize {
        crate::gamecpp::map::map_tile(map, i64::from(x), i64::from(y))
    }
    pub(super) fn register(unit: usize) {
        let id = crate::gamecpp::records::with_unit(unit, |u| u.rts.mUnitID);
        if id != super::NO_ID {
            ee_sim::units::ffi::ee_units_register(id, unit as *mut core::ffi::c_void);
        }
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
    /// Resolves a transitional unit handle to its typed [`ee_sim::ids::UnitId`].
    fn unit_id_of(&self, unit: usize) -> Option<ee_sim::ids::UnitId> {
        crate::gamecpp::records::arena_unit_id(unit as u64)
    }
    /// Resolves an optional unit ID to its transitional handle (0 when absent).
    fn unit_handle_of(&self, id: Option<ee_sim::ids::UnitId>) -> usize {
        crate::gamecpp::records::unit_handle_opt(id)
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
}

#[cfg(not(test))]
impl UnitsCpp for ee_base::shim::ShimFfi {}

/// The player's records the bodies write in place: its `EeUnitsRtsPlayerFields` base and its `mFirstUnit` and
/// `mLastUnit` (`EeUnitsPlayerObjects`). The game reaches them through `EePlayerHead` (ee_sim player_objects.rs); the
/// tests' world answers its own.
pub trait PlayerRecords {
    fn with_player_fields<R>(&mut self, player: usize, f: impl FnOnce(&EeUnitsRtsPlayerFields) -> R) -> R;
    fn with_player_fields_mut<R>(&mut self, player: usize, f: impl FnOnce(&mut EeUnitsRtsPlayerFields) -> R) -> R;
    fn first_unit(&mut self, player: usize) -> usize;
    fn set_first_unit(&mut self, player: usize, unit: usize);
    fn last_unit(&mut self, player: usize) -> usize;
    fn set_last_unit(&mut self, player: usize, unit: usize);
    /// The player's queued removals.
    fn with_unit_list<R>(&mut self, player: usize, list: u32, f: impl FnOnce(&mut Vec<u64>) -> R) -> R;
}

use ee_sim::units::player_lists::EE_UNITS_LISTS_KILLED as KILLED;

fn list_len<C: PlayerRecords>(c: &mut C, player: usize, list: u32) -> usize {
    c.with_unit_list(player, list, |l| l.len())
}

fn list_at<C: PlayerRecords>(c: &mut C, player: usize, list: u32, i: usize) -> usize {
    c.with_unit_list(player, list, |l| l[i] as usize)
}

fn list_clear<C: PlayerRecords>(c: &mut C, player: usize, list: u32) {
    c.with_unit_list(player, list, |l| l.clear())
}

#[cfg(not(test))]
fn rts_fields_mut<'a>(player: usize) -> &'a mut EeUnitsRtsPlayerFields {
    // SAFETY: the live player's record
    crate::gamecpp::records::pl_rts_mut(player)
}

#[cfg(not(test))]
fn player_objects_mut<'a>(player: usize) -> &'a mut ee_sim::units::player_objects::EeUnitsPlayerObjects {
    // SAFETY: the live player's objects record
    crate::gamecpp::pobj(player)
}

#[cfg(not(test))]
impl PlayerRecords for ee_base::shim::ShimFfi {
    fn with_player_fields<R>(&mut self, player: usize, f: impl FnOnce(&EeUnitsRtsPlayerFields) -> R) -> R {
        f(rts_fields_mut(player))
    }
    fn with_player_fields_mut<R>(&mut self, player: usize, f: impl FnOnce(&mut EeUnitsRtsPlayerFields) -> R) -> R {
        f(rts_fields_mut(player))
    }
    fn first_unit(&mut self, player: usize) -> usize {
        player_objects_mut(player).mFirstUnit.raw()
    }
    fn set_first_unit(&mut self, player: usize, unit: usize) {
        player_objects_mut(player).mFirstUnit = ee_sim::units::player_objects::UnitPtrHandle::from_raw(unit);
    }
    fn last_unit(&mut self, player: usize) -> usize {
        player_objects_mut(player).mLastUnit.raw()
    }
    fn set_last_unit(&mut self, player: usize, unit: usize) {
        player_objects_mut(player).mLastUnit = ee_sim::units::player_objects::UnitPtrHandle::from_raw(unit);
    }
    fn with_unit_list<R>(&mut self, player: usize, list: u32, f: impl FnOnce(&mut Vec<u64>) -> R) -> R {
        ee_sim::units::player_lists::with_player_lists_mut(player as u64, |lists| f(&mut lists.lists[list as usize]))
            .expect("live player for mLists")
    }
}

pub use ee_sim::units::player_objects::EeRtsUnitBucket;

/// The unit's record members the lists use (units round 15: `mTileNode`, `mNext`, `mPrevious`, `mTile` and `mPlayer`
/// are `EeUnitsRtsUnitFields` members).
fn tile_node<C: UnitsCpp>(c: &mut C, unit: usize) -> usize {
    ee_sim::ids::TileNodeHandle::opt_raw(c.with_unit_fields(unit, |f| f.mTileNode))
}
fn next_unit<C: UnitsCpp>(c: &mut C, unit: usize) -> usize {
    let id = c.with_unit_fields(unit, |f| f.mNext);
    c.unit_handle_of(id)
}
fn prev_unit<C: UnitsCpp>(c: &mut C, unit: usize) -> usize {
    let id = c.with_unit_fields(unit, |f| f.mPrevious);
    c.unit_handle_of(id)
}
fn set_prev_unit<C: UnitsCpp>(c: &mut C, unit: usize, prev: usize) {
    let id = c.unit_id_of(prev);
    c.with_unit_fields_mut(unit, |f| f.mPrevious = id);
}

/// No tile (`-10000`).
const OFF_MAP: i32 = -10000;

/// `RTSUnit::Reset`: no id, no node, tile or neighbours, off the map, no owner, flags cleared.
pub fn reset<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize) {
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
pub fn construct<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize) {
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
pub fn initialize<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize, linked: i32) {
    reset(c, unit);
    c.set_unit_tile_link(unit, (linked != 0).then(RtsUnitLink::default));
    c.with_unit_fields_mut(unit, |f| {
        f.mIsValid = true;
        f.mIsNodeFreed = false;
    });
}

/// `RTSUnit::RemoveFromList`: out of its owner's list.
pub fn remove_from_list<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize) {
    let (next_id, prev_id) = c.with_unit_fields(unit, |f| (f.mNext, f.mPrevious));
    let next = c.unit_handle_of(next_id);
    let prev = c.unit_handle_of(prev_id);
    if next != 0 {
        c.with_unit_fields_mut(next, |f| f.mPrevious = prev_id);
    }
    if prev != 0 {
        c.with_unit_fields_mut(prev, |f| f.mNext = next_id);
    }
    c.with_unit_fields_mut(unit, |f| {
        f.mNext = None;
        f.mPrevious = None;
    });
}

/// `RTSUnit::InsertAfter`: into its owner's list after `after` (null: alone).
pub fn insert_after<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize, after: usize) {
    remove_from_list(c, unit);
    if after != 0 {
        let unit_id = c.unit_id_of(unit);
        let after_next_id = c.with_unit_fields(after, |f| f.mNext);
        c.with_unit_fields_mut(unit, |f| f.mNext = after_next_id);
        c.with_unit_fields_mut(after, |f| f.mNext = unit_id);
        let next = c.unit_handle_of(after_next_id);
        if next != 0 {
            c.with_unit_fields_mut(next, |f| f.mPrevious = unit_id);
        }
    }
    set_prev_unit(c, unit, after);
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

/// `RTSUnit::Invalidate`: out of the owner's list and the tile chain, not valid.
pub fn invalidate<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize) {
    verify(c.with_unit_fields(unit, |f| f.mIsValid), 80, c"this->mIsValid == true");
    remove_from_list(c, unit);
    if tile_node(c, unit) != 0 {
        ee_sim::units::placement::unlink(unit as u64);
    }
    c.with_unit_fields_mut(unit, |f| f.mIsValid = false);
}

/// `RTSUnit::FreeNode`: out of the registry and the store, the link deleted.
pub fn free_node<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize) {
    verify(!c.with_unit_fields(unit, |f| f.mIsValid), 119, c"this->mIsValid == false");
    c.unregister(unit);
    c.store_remove(unit);
    c.set_unit_tile_link(unit, None);
    c.with_unit_fields_mut(unit, |f| f.mIsNodeFreed = true);
}

/// `RTSUnit::UpdateTile`: the map's tile at the unit's tile coordinates (off the map: none; no such tile: off the
/// map).
pub fn update_tile<C: UnitsCpp + PlayerRecords>(c: &mut C, unit: usize, map: usize) {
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

// ---- the player

fn with_bucket_mut<C: UnitsCpp + PlayerRecords, R>(
    c: &mut C,
    player: usize,
    index: usize,
    f: impl FnOnce(&mut EeRtsUnitBucket) -> R,
) -> R {
    let slot = c.buckets(player).wrapping_add(index & 0x7f);
    f(crate::gamecpp::records::at_head_mut(slot as usize, 0))
}

/// `RTSPlayer::Reset`: no slot, no units, no ids, flags cleared.
pub fn player_reset<C: UnitsCpp + PlayerRecords>(c: &mut C, player: usize) {
    c.set_first_unit(player, 0);
    c.set_last_unit(player, 0);
    c.with_player_fields_mut(player, |f| {
        f.mSlot = 0xff;
        f.mNextUniqueID = 0;
        f.mPlayerID = 0;
        f.mUnitCount = 0;
        f.mSeesAll = false;
        f.mSaveVisMap = false;
        f.mObserverMode = false;
    });
}

/// `RTSPlayer::AddUnit`: a new id (the player's in the top byte, the next unique one below; its sight placed when
/// it is linked) unless `keep_id`, then `InsertUnit`.
pub fn add_unit<C: UnitsCpp + PlayerRecords>(c: &mut C, player: usize, unit: usize, keep_id: bool) {
    if !keep_id {
        let new_id = c.with_player_fields_mut(player, |f| {
            let id = f.mPlayerID.wrapping_mul(0x100_0000).wrapping_add(f.mNextUniqueID);
            f.mNextUniqueID = (f.mNextUniqueID + 1) & 0xff_ffff;
            id
        });
        c.with_unit_fields_mut(unit, |uf| uf.mUnitID = new_id);
        if tile_node(c, unit) != 0 {
            c.sight_on(unit);
        }
    }
    insert_unit(c, player, unit);
}

/// `RTSPlayer::InsertUnit`: the unit referenced, registered, owned and stored, then into the player's list: in
/// its bucket's chain (after the bucket's first unit), or at the end for a new bucket.
pub fn insert_unit<C: UnitsCpp + PlayerRecords>(c: &mut C, player: usize, unit: usize) {
    let id = c.with_unit_fields(unit, |f| f.mUnitID);
    c.unit_reference(unit);
    c.register(unit);
    let player_id = c.with_player_fields(player, |f| f.mPlayerID);
    let pid = ee_sim::ids::PlayerId::new(player_id as u8);
    c.with_unit_fields_mut(unit, |f| f.mPlayer = pid);
    c.store_insert(unit, player_id, player);
    c.with_player_fields_mut(player, |f| f.mUnitCount = f.mUnitCount.wrapping_add(1));
    let (b_first, b_count) = with_bucket_mut(c, player, id as usize, |b| (b.first, b.count));
    if c.first_unit(player) == 0 {
        insert_after(c, unit, 0);
        c.set_first_unit(player, unit);
        c.set_last_unit(player, unit);
        with_bucket_mut(c, player, id as usize, |b| {
            b.first = unit;
            b.count = 1;
        });
    } else if b_count == 0 {
        let last = c.last_unit(player);
        insert_after(c, unit, last);
        c.set_last_unit(player, unit);
        with_bucket_mut(c, player, id as usize, |b| {
            b.first = unit;
            b.count = 1;
        });
    } else {
        insert_after(c, unit, b_first);
        if c.with_unit_fields(unit, |f| f.mNext.is_none()) {
            c.set_last_unit(player, unit);
        }
        with_bucket_mut(c, player, id as usize, |b| b.count += 1);
    }
}

/// `RTSPlayer::RemoveKilledUnits`: every killed unit out of the player (its sight removed when linked and the
/// player keeps a visibility map; the list's ends and its bucket fixed; out of the store; invalidated and
/// dereferenced), the virtuals around each removal and after all of them.
pub fn remove_killed_units<C: UnitsCpp + PlayerRecords>(c: &mut C, player: usize) {
    let mut i = 0;
    while i < list_len(c, player, KILLED) {
        let unit = list_at(c, player, KILLED, i);
        let id = c.with_unit_fields(unit, |f| f.mUnitID);
        if tile_node(c, unit) != 0 && c.with_player_fields(player, |f| f.mSaveVisMap) {
            c.sight_off(unit);
        }
        c.removing_unit(player, unit);
        let next = next_unit(c, unit);
        if c.first_unit(player) == unit {
            c.set_first_unit(player, next);
        }
        if c.last_unit(player) == unit {
            let prev = prev_unit(c, unit);
            c.set_last_unit(player, prev);
        }
        with_bucket_mut(c, player, id as usize, |b| {
            b.count = b.count.wrapping_sub(1);
            if b.count != 0 && b.first == unit {
                b.first = next;
            } else if b.count == 0 {
                b.first = 0;
            }
        });
        remove_from_list(c, unit);
        c.store_remove(unit);
        c.unit_removed(player, unit);
        c.with_player_fields_mut(player, |f| f.mUnitCount = f.mUnitCount.wrapping_sub(1));
        c.unit_invalidate(unit);
        c.unit_dereference(unit);
        i += 1;
    }
    c.removals_done(player);
    list_clear(c, player, KILLED);
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use super::*;
    use core::ffi::c_void;
    use ee_base::shim::ShimFfi as Ffi;

    /// EEPlayer's members the player's bodies call (were EEPlayer.cpp's `ee_rtspcpp_*` shims over one-line members):
    /// `RemovingUnit`, `UnitRemoved`, `RemovalsDone`.
    pub(crate) mod player_calls {
        use core::ffi::c_void;
        use ee_sim::units::player_rest::{
            game::ee_units_player_rest, EE_UNITS_PLAYER_REST_REMOVING_UNIT, EE_UNITS_PLAYER_REST_UNIT_REMOVED,
        };

        fn pv(player: usize) -> *mut c_void {
            player as *mut c_void
        }

        pub fn removing_unit(player: usize, unit: usize) {
            // SAFETY: the live player and its unit
            ee_units_player_rest(pv(player), EE_UNITS_PLAYER_REST_REMOVING_UNIT, unit as u64, 0, 0);
        }

        pub fn unit_removed(player: usize, unit: usize) {
            // SAFETY: as above
            ee_units_player_rest(pv(player), EE_UNITS_PLAYER_REST_UNIT_REMOVED, unit as u64, 0, 0);
        }

        /// `ee_units_store_insert_object(unit, owner, player)`.
        pub fn store_insert(unit: usize, owner: u32, player: usize) {
            ee_sim::units::us_fill::game::ee_units_store_insert_object(unit as u64, owner as u32, player as u64)
        }

        /// `ee_units_groups_player(player, 3)`.
        pub fn removals_done(player: usize) {
            // SAFETY: the live player
            ee_sim::units::group_host::ee_units_groups_player(pv(player), 3)
        }
    }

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

    /// `RTSUnit::Invalidate`.
    pub fn ee_rts_unit_invalidate(unit: *mut c_void) {
        invalidate(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::FreeNode`.
    pub fn ee_rts_unit_free_node(unit: *mut c_void) {
        free_node(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::UpdateTile`.
    pub fn ee_rts_unit_update_tile(unit: *mut c_void, map: *mut c_void) {
        update_tile(&mut Ffi, unit as usize, map as usize)
    }

    /// `RTSPlayer::Reset`.
    pub fn ee_rts_player_reset(player: *mut c_void) {
        player_reset(&mut Ffi, player as usize)
    }

    /// `RTSPlayer::AddUnit`.
    pub fn ee_rts_player_add_unit(player: *mut c_void, unit: *mut c_void, keep_id: bool) {
        add_unit(&mut Ffi, player as usize, unit as usize, keep_id)
    }

    /// `RTSPlayer::RemoveKilledUnits`.
    pub fn ee_rts_player_remove_killed_units(player: *mut c_void) {
        remove_killed_units(&mut Ffi, player as usize)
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

/// `RTSRegisterUnit` (`register`) and `RTSUnregisterUnit`: the unit `unit` (whose record is `fields`) under its id,
/// unless it has none; an unregister leaves an entry that is another unit's.
pub fn ee_rts_unit_registry(fields: &EeUnitsRtsUnitFields, unit: *mut core::ffi::c_void, register: bool) {
    let id = fields.mUnitID;
    if id == NO_ID {
        return;
    }
    if register {
        ee_sim::units::ffi::ee_units_register(id, unit);
    } else {
        ee_sim::units::ffi::ee_units_unregister(id, unit);
    }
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

    /// A small world: units with records and links, a player with buckets, and a log of the virtual calls.
    #[derive(Default)]
    struct World {
        fields: BTreeMap<usize, Box<EeUnitsRtsUnitFields>>,
        links: BTreeMap<usize, Option<RtsUnitLink>>,
        player: Box<EeUnitsRtsPlayerFields>,
        buckets: Vec<EeRtsUnitBucket>,
        first: Box<usize>,
        last: Box<usize>,
        killed: Vec<u64>,
        log: RefCell<Vec<String>>,
    }

    impl World {
        fn new() -> World {
            World {
                buckets: vec![EeRtsUnitBucket { first: 0, count: 0 }; 128],
                player: Box::new(EeUnitsRtsPlayerFields::default()),
                ..Default::default()
            }
        }
        fn unit(&mut self, u: usize) {
            let f = EeUnitsRtsUnitFields { mIsValid: true, ..Default::default() };
            self.fields.insert(u, Box::new(f));
        }
        fn note(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
        fn order(&self) -> Vec<usize> {
            let mut v = Vec::new();
            let mut u = *self.first;
            while u != 0 {
                v.push(u);
                u = self.unit_handle_of(self.fields[&u].mNext);
            }
            v
        }
    }

    impl PlayerRecords for World {
        fn with_player_fields<R>(&mut self, _p: usize, f: impl FnOnce(&EeUnitsRtsPlayerFields) -> R) -> R {
            f(&self.player)
        }
        fn with_player_fields_mut<R>(&mut self, _p: usize, f: impl FnOnce(&mut EeUnitsRtsPlayerFields) -> R) -> R {
            f(&mut self.player)
        }
        fn first_unit(&mut self, _p: usize) -> usize {
            *self.first
        }
        fn set_first_unit(&mut self, _p: usize, unit: usize) {
            *self.first = unit;
        }
        fn last_unit(&mut self, _p: usize) -> usize {
            *self.last
        }
        fn set_last_unit(&mut self, _p: usize, unit: usize) {
            *self.last = unit;
        }
        fn with_unit_list<R>(&mut self, _p: usize, list: u32, f: impl FnOnce(&mut Vec<u64>) -> R) -> R {
            assert_eq!(list, KILLED);
            f(&mut self.killed)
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
        fn unit_handle_of(&self, id: Option<ee_sim::ids::UnitId>) -> usize {
            id.map_or(0, |id| id.index() as usize)
        }
        fn set_unit_tile_link(&mut self, unit: usize, link: Option<RtsUnitLink>) {
            self.links.insert(unit, link);
            let id_raw = self.unit_id_of(unit).map_or(0, |id| id.to_raw());
            self.fields.get_mut(&unit).unwrap().mTileNode =
                link.and_then(|_| ee_sim::ids::TileNodeHandle::from_u64(id_raw));
        }
    }

    impl UnitsCppShims for World {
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
        fn sight_on(&mut self, unit: usize) {
            self.note(format!("sight_on({unit})"));
        }
        fn sight_off(&mut self, unit: usize) {
            self.note(format!("sight_off({unit})"));
        }
        fn unit_reference(&mut self, unit: usize) {
            self.note(format!("reference({unit})"));
        }
        fn unit_dereference(&mut self, unit: usize) {
            self.note(format!("dereference({unit})"));
        }
        fn unit_invalidate(&mut self, unit: usize) {
            self.note(format!("invalidate({unit})"));
            self.fields.get_mut(&unit).unwrap().mIsValid = false;
        }
        fn register(&mut self, unit: usize) {
            self.note(format!("register({unit})"));
        }
        fn store_insert(&mut self, unit: usize, id: u32, _p: usize) {
            self.note(format!("store_insert({unit}, {id})"));
        }
        fn buckets(&mut self, _p: usize) -> *mut EeRtsUnitBucket {
            self.buckets.as_mut_ptr()
        }
        fn removing_unit(&mut self, _p: usize, unit: usize) {
            self.note(format!("removing({unit})"));
        }
        fn unit_removed(&mut self, _p: usize, unit: usize) {
            self.note(format!("removed({unit})"));
        }
        fn removals_done(&mut self, _p: usize) {
            self.note("removals_done".into());
        }
    }

    #[test]
    fn ids_buckets_and_the_owner_list() {
        let mut w = World::new();
        w.player.mPlayerID = 2;
        // units 0x10.. get ids 2<<24 | 0, 1, ...: buckets 0, 1, then 0x80 wraps to bucket 0
        for u in [0x10, 0x11, 0x12] {
            w.unit(u);
        }
        w.player.mNextUniqueID = 0x7f;
        add_unit(&mut w, 1, 0x10, false); // id ..7f -> bucket 0x7f
        add_unit(&mut w, 1, 0x11, false); // id ..80 -> bucket 0
        w.fields.get_mut(&0x12).unwrap().mUnitID = 0x0200_00ff; // bucket 0x7f, kept
        add_unit(&mut w, 1, 0x12, true);
        assert_eq!(w.fields[&0x10].mUnitID, 0x0200_007f);
        assert_eq!(w.fields[&0x11].mUnitID, 0x0200_0080);
        assert_eq!(w.player.mNextUniqueID, 0x81);
        assert_eq!(w.player.mUnitCount, 3);
        // 0x12 joins bucket 0x7f's chain after its first unit
        assert_eq!(w.order(), [0x10, 0x12, 0x11]);
        assert_eq!(*w.last, 0x11);
        assert_eq!((w.buckets[0x7f].first, w.buckets[0x7f].count), (0x10, 2));
        // Queueing (including duplicate/forced kills) is covered in ee_sim::units::player_units.
        w.killed.push(0x12);
        w.player.mSaveVisMap = true;
        w.log.borrow_mut().clear();
        remove_killed_units(&mut w, 1);
        assert_eq!(w.order(), [0x10, 0x11]);
        assert_eq!(w.buckets[0x7f].count, 1);
        assert_eq!(w.player.mUnitCount, 2);
        assert_eq!(
            w.log.borrow().join(" "),
            "removing(18) store_remove(18) removed(18) invalidate(18) dereference(18) removals_done"
        );
    }

    #[test]
    fn free_node_and_update_tile() {
        let mut w = World::new();
        for u in [0x10, 0x12] {
            w.unit(u);
            initialize(&mut w, u, 1);
        }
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

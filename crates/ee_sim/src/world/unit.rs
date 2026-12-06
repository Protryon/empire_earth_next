//! Owned simulation unit storage (`Unit`, `UnitLife`, `Units` arena; Phase 3 WP-E Stage 1).
//!
//! Replaces `EeUnitObj`, `EeComplexUnitObj`, `UMemoryPool<EEComplexUnit>`, and `UList<EEComplexUnit*>::sNodePool`
//! with a generational [`Arena<UnitId, UnitEntry>`] owned by [`Units`], implementing:
//! - **H6 lifetime (`Dying` holder-count state):** a killed unit transitions to [`UnitLife::Dying`] and stays
//!   readable in the arena while external holders (`holders > 0`: goals, effects, calamities, path manager) still
//!   reference it. When the last holder lets go (`LastDereference`), the entry is removed and its slot is returned
//!   to the arena's LIFO free list.
//! - **Deterministic saved-id index (`BTreeMap<SavedUnitId, UnitId>`):** maps serialized/network unit ids
//!   (`player << 24 | seq`) to in-memory [`UnitId`] keys in deterministic order.
//! - **H5 contact lists (`Vec<u64>`):** replaces the pooled doubly-linked contact list (`EeUtilList` / `NODE_POOL`)
//!   with a per-unit `Vec<u64>` preserving prepend order, plus a snapshot [`contact_cursor`] for transitional callers.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use ee_base::math::types::GeTransformation;

use crate::arena::Arena;
use crate::ids::{SavedUnitId, UnitId};
use crate::records::EeAreaEffectList;
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};

/// `GEPhysicalModel` embedded in a complex unit (`location`, `model`, `scale`, `frame`).
#[repr(C)]
#[derive(Debug)]
pub struct UnitPhysicalModel {
    pub location: GeTransformation,
    pub model: usize,
    pub scale: f32,
    pub frame: u32,
}

impl Default for UnitPhysicalModel {
    fn default() -> Self {
        Self::new()
    }
}

impl UnitPhysicalModel {
    /// Identity transformation, no model, scale `1.0`, frame `0`.
    pub const fn new() -> Self {
        Self { location: GeTransformation::IDENTITY, model: 0, scale: 1.0, frame: 0 }
    }
}

/// Transitional three-word slice header matching `std::vector<EEUnitVectorItem>` (`first`, `last`, `end`)
/// so unmigrated Wave C callers reading `layout().complex_goal_queues` see the live `goal_queues_buf` backing slice.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct UnitGoalQueues {
    pub first: usize,
    pub last: usize,
    pub end: usize,
}

impl UnitGoalQueues {
    /// Empty header (`0, 0, 0`).
    pub const fn empty() -> Self {
        Self { first: 0, last: 0, end: 0 }
    }
}

/// Lifecycle state of a unit entry in [`Units`] (Phase 3 design decision 6 / hazard H6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitLife {
    /// Normal active unit.
    #[default]
    Live,
    /// Unit has been killed (`hp <= 0` / removed from play) but remains readable while `holders > 0`.
    Dying,
}

/// Owned simulation unit (`EEUnit` or `EEComplexUnit`) stored in [`Units`].
///
/// During the Phase 3 Wave C caller migration, the prefix fields preserve the `UnitHead` and `ComplexUnitHead`
/// offsets so unmigrated callers using transitional `u64` unit handles continue to read and write fields cleanly.
#[repr(C)]
#[derive(Debug)]
pub struct Unit {
    /// Transitional mirror of the arena entry's holder count (`UnitHead::reference_count`).
    pub reference_count: u32,
    /// `RTSUnit` plain and pointer fields (`RTS_UNIT_FIELDS`).
    pub rts: EeUnitsRtsUnitFields,
    /// `EEUnit` plain and pointer fields (`UNIT_FIELDS`).
    pub unit: EeUnitsUnitFields,
    /// `EEComplexUnit` plain and pointer fields (`COMPLEX_UNIT_FIELDS`).
    pub complex: EeUnitsComplexUnitFields,
    /// Owned `Box<EeUnitsWaypoints>` pointer stored as `usize` for transitional `complex_waypoints` readers.
    pub waypoints: usize,
    /// Transitional `(first, last, end)` header synced to [`Self::goal_queues_buf`].
    pub goal_queues: UnitGoalQueues,
    /// Embedded `GEPhysicalModel` (`location`, `model`, `scale`, `frame`).
    pub physical_model: UnitPhysicalModel,
    /// Owned goal-queue pointers backing [`Self::goal_queues`].
    goal_queues_buf: Vec<usize>,
    /// Contact unit handles in H5 prepend order (replaces `EeUtilList` + `NODE_POOL`).
    contacts: Vec<u64>,
    /// Whether this unit was constructed as an `EEComplexUnit` (vs a simple `EEUnit`).
    is_complex_alloc: bool,
}

impl Unit {
    /// Creates a fresh default-initialized `Unit` with `reference_count = 1` and identity physical model.
    pub fn new(is_complex_alloc: bool) -> Self {
        let complex = EeUnitsComplexUnitFields {
            mAreaEffects: EeAreaEffectList::default(),
            mAffectingAreaEffects: EeAreaEffectList::default(),
            ..Default::default()
        };
        Self {
            reference_count: 1,
            rts: EeUnitsRtsUnitFields::default(),
            unit: EeUnitsUnitFields::default(),
            complex,
            waypoints: 0,
            goal_queues: UnitGoalQueues::empty(),
            physical_model: UnitPhysicalModel::new(),
            goal_queues_buf: Vec::new(),
            contacts: Vec::new(),
            is_complex_alloc,
        }
    }

    /// Stable transitional handle (the boxed `Unit`'s address) while Wave C callers migrate to [`UnitId`].
    #[inline]
    pub fn as_handle(&self) -> u64 {
        core::ptr::from_ref(self) as usize as u64
    }

    /// Whether this allocation was constructed as an `EEComplexUnit`.
    #[inline]
    pub fn is_complex_alloc(&self) -> bool {
        self.is_complex_alloc
    }

    /// Synchronizes the transitional `goal_queues` `(first, last, end)` header with `goal_queues_buf`.
    fn sync_goal_queues(&mut self) {
        if self.goal_queues_buf.capacity() == 0 {
            self.goal_queues = UnitGoalQueues::empty();
        } else {
            let first = self.goal_queues_buf.as_ptr() as usize;
            let stride = core::mem::size_of::<usize>();
            let last = first + self.goal_queues_buf.len() * stride;
            let end = first + self.goal_queues_buf.capacity() * stride;
            self.goal_queues = UnitGoalQueues { first, last, end };
        }
    }

    /// Returns the unit's goal-queue handles in index order.
    #[inline]
    pub fn goal_queues(&self) -> &[usize] {
        &self.goal_queues_buf
    }

    /// Pushes a goal-queue handle onto the end of `goal_queues_buf` and updates the transitional header.
    pub fn push_goal_queue(&mut self, queue: usize) {
        self.goal_queues_buf.push(queue);
        self.sync_goal_queues();
    }

    /// Pops and returns the last goal-queue handle, updating the transitional header.
    pub fn pop_goal_queue(&mut self) -> Option<usize> {
        let out = self.goal_queues_buf.pop();
        self.sync_goal_queues();
        out
    }

    /// Drains all goal-queue handles in index order, updating the transitional header.
    pub fn drain_goal_queues(&mut self) -> Vec<usize> {
        let out = core::mem::take(&mut self.goal_queues_buf);
        self.sync_goal_queues();
        out
    }

    // ---- Contacts (H5 prepend order, replacing EeUtilList + NODE_POOL) ----

    /// Contact unit handles in H5 prepend order (most recently added first).
    #[inline]
    pub fn contacts(&self) -> &[u64] {
        &self.contacts
    }

    /// Prepends `other` to the front of this unit's contact list (`EE_UNITS_CU_CONTACT_ADD_HEAD`).
    pub fn add_contact_head(&mut self, other: u64) {
        self.contacts.insert(0, other);
    }

    /// Returns `true` if `other` is currently in this unit's contact list.
    #[inline]
    pub fn has_contact(&self, other: u64) -> bool {
        self.contacts.contains(&other)
    }

    /// Removes the first occurrence of `other` from this unit's contact list; returns `true` if found.
    pub fn remove_contact(&mut self, other: u64) -> bool {
        if let Some(pos) = self.contacts.iter().position(|&c| c == other) {
            self.contacts.remove(pos);
            true
        } else {
            false
        }
    }

    /// Clears all contacts from this unit (`EE_UNITS_CU_CONTACTS_CLEAR`).
    pub fn clear_contacts(&mut self) {
        self.contacts.clear();
    }
}

/// One arena slot's entry in [`Units`], pairing the owned `Box<Unit>` with its H6 lifecycle state and holder count.
#[derive(Debug)]
pub struct UnitEntry {
    /// Owned unit payload (boxed so its address remains stable for transitional Wave C callers).
    pub unit: Box<Unit>,
    /// H6 lifecycle state (`Live` or `Dying`).
    pub life: UnitLife,
    /// Number of active holders keeping this entry alive (`>= 1` while live; removed when released at 1).
    pub holders: u32,
    /// Whether this entry came from the pooled `EEComplexUnit` allocation path (for `LEAKED_GET`).
    pub pooled: bool,
    /// Serialized/network unit id registered in `Units::by_saved_id`, if any.
    pub saved_id: Option<SavedUnitId>,
}

impl UnitEntry {
    /// Returns the transitional `u64` handle (heap address) of this entry's unit.
    #[inline]
    pub fn handle(&self) -> u64 {
        self.unit.as_handle()
    }
}

/// Arena of all live and dying simulation units, with deterministic `SavedUnitId -> UnitId` lookup
/// and H6 holder-count lifetime tracking.
#[derive(Debug, Default)]
pub struct Units {
    arena: Arena<UnitId, UnitEntry>,
    by_saved_id: BTreeMap<SavedUnitId, UnitId>,
    by_addr: BTreeMap<u64, UnitId>,
}

impl Units {
    /// Creates an empty unit arena.
    pub fn new() -> Self {
        Self::default()
    }

    /// Preallocates `count` empty LIFO slots when the arena is empty, mirroring `UMemoryPool` reuse order (H1/H3).
    pub fn preallocate(&mut self, count: usize) {
        if self.arena.is_empty() && count > 0 {
            self.arena = Arena::with_preallocated(count);
        }
    }

    /// Inserts an owned `Box<Unit>` into the arena with `life = UnitLife::Live` and `holders = 1`.
    /// Returns its generational [`UnitId`] and stable transitional `u64` handle.
    pub fn insert(&mut self, mut unit: Box<Unit>, pooled: bool) -> (UnitId, u64) {
        unit.reference_count = 1;
        let handle = unit.as_handle();
        let entry = UnitEntry { unit, life: UnitLife::Live, holders: 1, pooled, saved_id: None };
        let id = self.arena.insert(entry);
        self.by_addr.insert(handle, id);
        (id, handle)
    }

    /// Number of entries currently in the arena (both `Live` and `Dying`).
    #[inline]
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// Returns `true` if no units are currently in the arena.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Returns `true` if `id` refers to a present (`Live` or `Dying`) entry.
    #[inline]
    pub fn contains(&self, id: UnitId) -> bool {
        self.arena.contains(id)
    }

    /// Returns the entry for `id` (whether `Live` or `Dying` — H6).
    #[inline]
    pub fn entry(&self, id: UnitId) -> Option<&UnitEntry> {
        self.arena.get(id)
    }

    /// Returns a mutable reference to the entry for `id` (whether `Live` or `Dying`).
    #[inline]
    pub fn entry_mut(&mut self, id: UnitId) -> Option<&mut UnitEntry> {
        self.arena.get_mut(id)
    }

    /// Returns a shared reference to the unit for `id` (readable while `Live` or `Dying` — H6).
    #[inline]
    pub fn get(&self, id: UnitId) -> Option<&Unit> {
        self.arena.get(id).map(|e| &*e.unit)
    }

    /// Returns a mutable reference to the unit for `id`.
    #[inline]
    pub fn get_mut(&mut self, id: UnitId) -> Option<&mut Unit> {
        self.arena.get_mut(id).map(|e| &mut *e.unit)
    }

    /// Returns a shared reference to the unit for `id` only if it is [`UnitLife::Live`].
    #[inline]
    pub fn get_live(&self, id: UnitId) -> Option<&Unit> {
        self.arena.get(id).filter(|e| e.life == UnitLife::Live).map(|e| &*e.unit)
    }

    /// Returns the H6 lifecycle state (`Live` or `Dying`) of `id`, if present.
    #[inline]
    pub fn life(&self, id: UnitId) -> Option<UnitLife> {
        self.arena.get(id).map(|e| e.life)
    }

    /// Returns the current holder count of `id`, if present.
    #[inline]
    pub fn holders(&self, id: UnitId) -> Option<u32> {
        self.arena.get(id).map(|e| e.holders)
    }

    /// Transitions `id` to [`UnitLife::Dying`] (H6). The unit stays readable while `holders > 0`.
    /// Returns `true` if `id` was found in the arena.
    pub fn mark_dying(&mut self, id: UnitId) -> bool {
        if let Some(entry) = self.arena.get_mut(id) {
            entry.life = UnitLife::Dying;
            true
        } else {
            false
        }
    }

    /// Increments the holder count of `id` and syncs `unit.reference_count`. Returns the new count.
    pub fn add_holder(&mut self, id: UnitId) -> Option<u32> {
        let entry = self.arena.get_mut(id)?;
        entry.holders = entry.holders.wrapping_add(1);
        entry.unit.reference_count = entry.holders;
        Some(entry.holders)
    }

    /// Releases one holder from `id`.
    ///
    /// If `holders > 1`, decrements `holders` (syncing `unit.reference_count`) and returns `Some(new_holders)` (`>= 1`).
    /// If `holders <= 1`, returns `Some(0)` without removing the entry so the caller can run `LastDereference`
    /// cleanup and then call [`Self::remove`].
    pub fn release_holder(&mut self, id: UnitId) -> Option<u32> {
        let entry = self.arena.get_mut(id)?;
        if entry.holders > 1 {
            entry.holders -= 1;
            entry.unit.reference_count = entry.holders;
            Some(entry.holders)
        } else {
            Some(0)
        }
    }

    /// Sets the holder count of `id` explicitly (`REFERENCE_ONE` / `ZERO_REFERENCES`), syncing `unit.reference_count`.
    pub fn set_holders(&mut self, id: UnitId, count: u32) -> bool {
        if let Some(entry) = self.arena.get_mut(id) {
            entry.holders = count;
            entry.unit.reference_count = count;
            if count > 0 && entry.life == UnitLife::Dying {
                // Re-initialized unit (e.g. pool/init reset) becomes live again.
                entry.life = UnitLife::Live;
            }
            true
        } else {
            false
        }
    }

    /// Removes and returns the entry for `id`, cleaning up `by_addr` and `by_saved_id`.
    pub fn remove(&mut self, id: UnitId) -> Option<UnitEntry> {
        let entry = self.arena.remove(id)?;
        let handle = entry.handle();
        if self.by_addr.get(&handle) == Some(&id) {
            self.by_addr.remove(&handle);
        }
        if let Some(saved) = entry.saved_id {
            if self.by_saved_id.get(&saved) == Some(&id) {
                self.by_saved_id.remove(&saved);
            }
        }
        Some(entry)
    }

    /// Looks up the [`UnitId`] for a transitional `u64` unit handle.
    #[inline]
    pub fn id_of_handle(&self, handle: u64) -> Option<UnitId> {
        self.by_addr.get(&handle).copied()
    }

    /// Returns the transitional `u64` unit handle for `id`, if present.
    #[inline]
    pub fn handle_of(&self, id: UnitId) -> Option<u64> {
        self.arena.get(id).map(UnitEntry::handle)
    }

    /// Looks up a unit by transitional `u64` handle.
    #[inline]
    pub fn get_by_handle(&self, handle: u64) -> Option<&Unit> {
        let id = self.id_of_handle(handle)?;
        self.get(id)
    }

    /// Mutably looks up a unit by transitional `u64` handle.
    #[inline]
    pub fn get_by_handle_mut(&mut self, handle: u64) -> Option<&mut Unit> {
        let id = self.id_of_handle(handle)?;
        self.get_mut(id)
    }

    /// Removes and returns the entry for a transitional `u64` handle, if present.
    pub fn remove_by_handle(&mut self, handle: u64) -> Option<UnitEntry> {
        let id = self.id_of_handle(handle)?;
        self.remove(id)
    }

    // ---- SavedUnitId index (`BTreeMap<SavedUnitId, UnitId>`) ----

    /// Registers `saved -> id` in the deterministic saved-id map (replacing any previous mapping for `saved`).
    pub fn register_saved_id(&mut self, saved: SavedUnitId, id: UnitId) {
        if let Some(entry) = self.arena.get_mut(id) {
            if let Some(prev) = entry.saved_id {
                if prev != saved && self.by_saved_id.get(&prev) == Some(&id) {
                    self.by_saved_id.remove(&prev);
                }
            }
            entry.saved_id = Some(saved);
            self.by_saved_id.insert(saved, id);
        }
    }

    /// Unregisters `saved` if it currently maps to `id`.
    pub fn unregister_saved_id(&mut self, saved: SavedUnitId, id: UnitId) {
        if self.by_saved_id.get(&saved) == Some(&id) {
            self.by_saved_id.remove(&saved);
        }
        if let Some(entry) = self.arena.get_mut(id) {
            if entry.saved_id == Some(saved) {
                entry.saved_id = None;
            }
        }
    }

    /// Looks up the [`UnitId`] currently mapped to `saved`, if any.
    #[inline]
    pub fn id_by_saved(&self, saved: SavedUnitId) -> Option<UnitId> {
        self.by_saved_id.get(&saved).copied()
    }

    /// Looks up a unit directly by [`SavedUnitId`].
    #[inline]
    pub fn get_by_saved(&self, saved: SavedUnitId) -> Option<&Unit> {
        let id = self.id_by_saved(saved)?;
        self.get(id)
    }

    /// Number of entries currently indexed in `by_saved_id`.
    #[inline]
    pub fn saved_id_len(&self) -> usize {
        self.by_saved_id.len()
    }

    /// Iterates over all `(SavedUnitId, UnitId)` pairs in ascending `SavedUnitId` order.
    pub fn saved_ids(&self) -> impl Iterator<Item = (SavedUnitId, UnitId)> + '_ {
        self.by_saved_id.iter().map(|(&s, &id)| (s, id))
    }

    /// Iterates over all `(UnitId, &Unit)` pairs in ascending arena slot order (H1).
    pub fn iter(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.arena.iter().map(|(id, e)| (id, &*e.unit))
    }

    /// Iterates over all `(UnitId, &UnitEntry)` pairs in ascending arena slot order.
    pub fn entries(&self) -> impl Iterator<Item = (UnitId, &UnitEntry)> {
        self.arena.iter()
    }

    /// Returns transitional handles of all currently allocated pooled complex units (`EE_UNITS_CU_S_LEAKED_GET`).
    pub fn pooled_handles(&self) -> Vec<u64> {
        self.arena.values().filter(|e| e.pooled).map(UnitEntry::handle).collect()
    }

    /// Drains and returns all entries in ascending slot order, clearing the arena and indices.
    pub fn drain_all(&mut self) -> Vec<UnitEntry> {
        let ids: Vec<UnitId> = self.arena.keys().collect();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(entry) = self.arena.remove(id) {
                out.push(entry);
            }
        }
        self.by_saved_id.clear();
        self.by_addr.clear();
        self.arena.clear();
        out
    }
}

/// Process-wide unit arena backing store during the Phase 3 Wave C transition while unmigrated callers do not yet
/// thread `&mut World` through every unit operation. Never locked across any host call.
static UNITS: LazyLock<Mutex<Units>> = LazyLock::new(|| Mutex::new(Units::new()));

/// Runs `f` with exclusive access to the live [`Units`] arena (never held across a host call).
pub fn with_units<R>(f: impl FnOnce(&mut Units) -> R) -> R {
    let mut guard = UNITS.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Snapshot cursor for transitional `EE_UNITS_CU_CONTACTS_HEAD` / `CONTACT_NEXT` / `CONTACT_DATA` walks
/// over `Unit::contacts: Vec<u64>` (replaces `EeUtilListNode` linked-list pointers and `NODE_POOL`).
pub mod contact_cursor {
    use std::cell::RefCell;

    struct Node {
        unit: u64,
        next: u64,
    }

    thread_local! {
        static NODES: RefCell<Vec<Node>> = const { RefCell::new(Vec::new()) };
    }

    /// Snapshots `contacts` into a linked chain of non-zero 1-based cursor tokens; returns `0` when empty.
    pub fn first_from_slice(contacts: &[u64]) -> u64 {
        if contacts.is_empty() {
            return 0;
        }
        NODES.with(|cell| {
            let mut nodes = cell.borrow_mut();
            if nodes.len() > 16_384 {
                nodes.clear();
            }
            let base = nodes.len() + 1;
            let len = contacts.len();
            for (i, &u) in contacts.iter().enumerate() {
                let next = if i + 1 < len { (base + i + 1) as u64 } else { 0 };
                nodes.push(Node { unit: u, next });
            }
            base as u64
        })
    }

    /// Snapshots the contact list of arena unit `unit_handle`; returns `0` when empty or unknown.
    pub fn first_of(unit_handle: u64) -> u64 {
        let contacts = super::with_units(|units| {
            units.get_by_handle(unit_handle).map(|u| u.contacts().to_vec()).unwrap_or_default()
        });
        first_from_slice(&contacts)
    }

    /// Returns the next cursor token (`0` at end of list).
    pub fn next(token: u64) -> u64 {
        if token == 0 {
            return 0;
        }
        NODES.with(|cell| cell.borrow().get((token - 1) as usize).map_or(0, |n| n.next))
    }

    /// Returns the contact unit handle stored at cursor `token` (`0` if invalid).
    pub fn data(token: u64) -> u64 {
        if token == 0 {
            return 0;
        }
        NODES.with(|cell| cell.borrow().get((token - 1) as usize).map_or(0, |n| n.unit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerId;
    use crate::world::heads::{COMPLEX_UNIT_FIELDS, RTS_UNIT_FIELDS, UNIT_FIELDS};
    use core::mem::offset_of;

    #[test]
    fn unit_prefix_offsets_match_heads() {
        assert_eq!(offset_of!(Unit, reference_count), 0);
        assert_eq!(offset_of!(Unit, rts), RTS_UNIT_FIELDS);
        assert_eq!(offset_of!(Unit, unit), UNIT_FIELDS);
        assert_eq!(offset_of!(Unit, complex), COMPLEX_UNIT_FIELDS);
        assert_eq!(
            offset_of!(UnitPhysicalModel, scale) - offset_of!(UnitPhysicalModel, model),
            core::mem::size_of::<usize>()
        );
    }

    #[test]
    fn units_arena_h6_dying_holder_count_and_removal() {
        let mut units = Units::new();
        assert!(units.is_empty());

        let (id, handle) = units.insert(Box::new(Unit::new(true)), true);
        assert_eq!(units.len(), 1);
        assert_eq!(units.life(id), Some(UnitLife::Live));
        assert_eq!(units.holders(id), Some(1));
        assert_eq!(units.id_of_handle(handle), Some(id));
        assert_eq!(units.handle_of(id), Some(handle));

        // Second holder (e.g. goal or effect) references the unit.
        assert_eq!(units.add_holder(id), Some(2));
        assert_eq!(units.get(id).unwrap().reference_count, 2);

        // Unit is killed -> transitions to Dying, but remains readable while holders > 0 (H6).
        assert!(units.mark_dying(id));
        assert_eq!(units.life(id), Some(UnitLife::Dying));
        assert!(units.get(id).is_some());
        assert!(units.get_live(id).is_none());

        // First holder releases -> still 1 holder left, still readable.
        assert_eq!(units.release_holder(id), Some(1));
        assert_eq!(units.get(id).unwrap().reference_count, 1);

        // Last holder releases -> returns 0 signaling LastDereference -> caller removes entry.
        assert_eq!(units.release_holder(id), Some(0));
        assert!(units.remove(id).is_some());
        assert!(units.is_empty());
        assert!(units.get(id).is_none());
        assert_eq!(units.id_of_handle(handle), None);
    }

    #[test]
    fn units_saved_id_map_is_deterministic_and_cleans_up_on_remove() {
        let mut units = Units::new();
        let (id_a, _) = units.insert(Box::new(Unit::new(true)), true);
        let (id_b, _) = units.insert(Box::new(Unit::new(false)), false);

        let p1 = PlayerId::new(1).unwrap();
        let s2 = SavedUnitId::from_parts(p1, 20);
        let s1 = SavedUnitId::from_parts(p1, 10);

        units.register_saved_id(s2, id_b);
        units.register_saved_id(s1, id_a);
        assert_eq!(units.id_by_saved(s1), Some(id_a));
        assert_eq!(units.id_by_saved(s2), Some(id_b));

        // BTreeMap iteration is strictly ascending by SavedUnitId.
        let ordered: Vec<(SavedUnitId, UnitId)> = units.saved_ids().collect();
        assert_eq!(ordered, vec![(s1, id_a), (s2, id_b)]);

        // Removing id_a automatically removes s1 from by_saved_id.
        assert!(units.remove(id_a).is_some());
        assert_eq!(units.id_by_saved(s1), None);
        assert_eq!(units.id_by_saved(s2), Some(id_b));
    }

    #[test]
    fn units_preallocate_preserves_lifo_slot_order() {
        let mut units = Units::new();
        units.preallocate(3);
        let (k0, _) = units.insert(Box::new(Unit::new(true)), true);
        let (k1, _) = units.insert(Box::new(Unit::new(true)), true);
        let (k2, _) = units.insert(Box::new(Unit::new(true)), true);
        assert_eq!([k0.index(), k1.index(), k2.index()], [2, 1, 0]);

        units.remove(k1);
        let (reused, _) = units.insert(Box::new(Unit::new(true)), true);
        assert_eq!(reused.index(), k1.index());
        assert_ne!(reused.gen(), k1.gen());
        assert!(units.get(k1).is_none());
        assert!(units.get(reused).is_some());
    }

    #[test]
    fn contacts_and_cursor_preserve_h5_prepend_order() {
        let mut u = Unit::new(true);
        u.add_contact_head(100);
        u.add_contact_head(200);
        u.add_contact_head(300);
        assert_eq!(u.contacts(), &[300, 200, 100]);
        assert!(u.has_contact(200));
        assert!(!u.has_contact(999));

        let mut seen = Vec::new();
        let mut tok = contact_cursor::first_from_slice(u.contacts());
        while tok != 0 {
            seen.push(contact_cursor::data(tok));
            tok = contact_cursor::next(tok);
        }
        assert_eq!(seen, vec![300, 200, 100]);

        assert!(u.remove_contact(200));
        assert_eq!(u.contacts(), &[300, 100]);
        u.clear_contacts();
        assert!(u.contacts().is_empty());
    }

    #[test]
    fn goal_queues_header_stays_synced_with_vec() {
        let mut u = Unit::new(true);
        assert_eq!(u.goal_queues.first, 0);
        assert_eq!(u.goal_queues.last, 0);

        u.push_goal_queue(0x1111);
        u.push_goal_queue(0x2222);
        assert_eq!(u.goal_queues(), &[0x1111, 0x2222]);
        let stride = core::mem::size_of::<usize>();
        assert_eq!(u.goal_queues.last - u.goal_queues.first, 2 * stride);

        let drained = u.drain_goal_queues();
        assert_eq!(drained, vec![0x1111, 0x2222]);
        assert_eq!(u.goal_queues.first, 0);
        assert_eq!(u.goal_queues.last, 0);
    }
}

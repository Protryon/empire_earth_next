//! Owned simulation group storage (`Group`, `GroupKind`, `Groups` arena; Phase 3 WP-D).
//!
//! Replaces the heap-allocated `EeUnitsGroup` + `GroupData` (`Alloc`) boxes with a single
//! `Arena<GroupId, Group>` addressed by generational [`GroupId`] keys.

use std::collections::BTreeMap;

use crate::arena::Arena;
use crate::ids::GroupId;
use crate::units::ag_fields::EeUnitsActiveGroupFields;
use crate::units::group_obj::PathRequest;

/// The kind of a unit group (`EESavedGroup`, `EESelectedGroup`, or `EEActiveGroup`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupKind {
    #[default]
    Saved,
    Selected,
    Active,
}

/// Owned unit group stored in [`Groups`].
#[derive(Debug, Default)]
pub struct Group {
    /// Owning player handle (`EEPlayer*` during transition).
    pub player: Option<crate::ids::PlayerHandle>,
    /// The group holds one reference to its formation.
    pub formation: Option<crate::ids::FormationHandle>,
    /// Or'ed kind flags of the group's units' classes.
    pub kind_flags: i32,
    /// A selection's hot-key group handle (`usize::MAX` / index during load before `RepairPointers`).
    pub saved_group: u64,
    /// A selection's last change timestamp (`TMGetTime()`).
    pub change_time: i32,
    /// Whether a selection needs sorting (`mNeedsSort`).
    pub needs_sort: bool,
    /// Group kind (`Saved`, `Selected`, or `Active`).
    pub kind: GroupKind,
    /// A hot-key group's index (`1..=20`, posted to the UI).
    pub index: i32,
    /// An active group's owned goal, if it has one.
    pub goal: Option<crate::ids::GoalId>,
    /// An active group's plain fields (action, speeds, flags).
    pub fields: EeUnitsActiveGroupFields,
    /// Reference count (`UReferenceCounter`, starts at 1).
    pub references: u32,
    /// Member unit handles (in group order).
    pub units: Vec<crate::ids::UnitHandle>,
    /// The saved ids of the members of a loaded group, until its pointers are repaired.
    pub saved_units: Vec<u32>,
    /// Per-unit-type member counts.
    pub type_counts: BTreeMap<i64, i64>,
    /// Pending group path requests keyed by path id.
    pub requests: BTreeMap<i64, PathRequest>,
    /// Reserved per-unit destinations keyed by unit id.
    pub destinations: BTreeMap<u32, [f32; 3]>,
    pub u48: Vec<[f32; 3]>,
    pub u58: Vec<[f32; 3]>,
}

/// Arena of live simulation unit groups.
#[derive(Debug, Default)]
pub struct Groups {
    pub(crate) areas_shown: bool,
    arena: Arena<GroupId, Group>,
}

impl Groups {
    /// Creates an empty group arena.
    pub fn new() -> Self {
        Self { arena: Arena::new(), areas_shown: false }
    }

    /// Inserts `group` into the arena and returns its generational [`GroupId`].
    pub fn alloc(&mut self, group: Group) -> GroupId {
        self.arena.insert(group)
    }

    /// Returns a shared reference to the live group for `id`, if present.
    pub fn get(&self, id: GroupId) -> Option<&Group> {
        self.arena.get(id)
    }

    /// Returns a mutable reference to the live group for `id`, if present.
    pub fn get_mut(&mut self, id: GroupId) -> Option<&mut Group> {
        self.arena.get_mut(id)
    }

    /// Looks up a live group by its transitional `u64` handle.
    pub fn get_raw(&self, raw: u64) -> Option<&Group> {
        self.arena.get(GroupId::from_raw(raw)?)
    }

    /// Mutably looks up a live group by its transitional `u64` handle.
    pub fn get_raw_mut(&mut self, raw: u64) -> Option<&mut Group> {
        self.arena.get_mut(GroupId::from_raw(raw)?)
    }

    /// Removes and returns the group for `id`, if present.
    pub fn remove(&mut self, id: GroupId) -> Option<Group> {
        self.arena.remove(id)
    }

    /// Removes a group by its transitional `u64` handle.
    pub fn remove_raw(&mut self, raw: u64) -> Option<Group> {
        self.arena.remove(GroupId::from_raw(raw)?)
    }

    /// Returns the number of live groups in the arena.
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// Returns `true` if no groups are currently live.
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Clears all groups.
    pub fn clear(&mut self) {
        self.arena.clear();
        self.areas_shown = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[test]
    fn groups_arena_alloc_lookup_and_stale_key() {
        let mut groups = Groups::new();
        assert!(groups.is_empty());
        let id = groups.alloc(Group {
            kind: GroupKind::Active,
            references: 1,
            units: vec![UnitHandle::fixture(10), UnitHandle::fixture(20)],
            ..Default::default()
        });
        assert_eq!(groups.len(), 1);
        let raw = id.to_raw();
        assert_ne!(raw, 0);
        assert_eq!(groups.get_raw(raw).unwrap().units, UnitHandle::known([10, 20]));
        assert_eq!(groups.get(id).unwrap().kind, GroupKind::Active);
        assert!(groups.remove(id).is_some());
        assert!(groups.get(id).is_none());
        assert!(groups.get_raw(raw).is_none());
    }
}

// A stale group must never change its successor or a similarly keyed group in a different world.
#[cfg(test)]
#[test]
fn group_members_and_goals_are_scoped_to_the_arena_generation() {
    use crate::ids::UnitHandle;
    use crate::units::group_obj::{detached, free_detached, members};
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    let stale = detached(&mut a, &[UnitHandle::fixture(3), UnitHandle::fixture(4)]);
    let other = detached(&mut b, &[UnitHandle::fixture(9), UnitHandle::fixture(8)]);
    assert_eq!(stale, other);
    free_detached(&mut a, stale);
    let current = detached(&mut a, &[UnitHandle::fixture(1), UnitHandle::fixture(7)]);
    assert_eq!(stale.index(), current.index());
    assert_ne!(stale.gen(), current.gen());
    assert!(members(&a, stale).is_empty());
    assert!(a.groups_mut().get_mut(stale).is_none());
    assert!(a.groups_mut().remove(stale).is_none());
    assert!(GroupId::from_raw(0).is_none());
    assert_eq!(members(&a, current), UnitHandle::known([1, 7]));
    assert_eq!(a.groups().get(current).unwrap().goal, None);
    assert_eq!(members(&b, other), UnitHandle::known([9, 8]));
}

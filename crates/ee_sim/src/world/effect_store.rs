//! Effect creation rules, saved handles, update order and destruction queue.
//! The manager steps newest first and saves in handle order. The order of
//! these operations affects both random draws and the lifetime of held units.
//! A host supplies nonzero keys for its records. No key is dereferenced here.

use std::collections::{BTreeMap, VecDeque};

use super::effects::EFFECT_NOT_MADE;
/// `kEffect3DMultiEffect`: created unsaved.
const MULTI_EFFECT: i32 = 0x3b;

/// The manager's creation entry points (the effects' constructors differ by entry; the C++ keeps them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectEntry {
    /// `CreateUnitEffect`: on a unit
    Unit = 0,
    /// `CreateEffectBetweenUnits`: from a unit to a unit
    BetweenUnits = 1,
    /// `CreateEffect`: from a unit to a point
    UnitToPoint = 2,
    /// `CreatePlacedEffect`: at a point
    Placed = 3,
    /// `CreateTransformationEffect`: at a transformation
    Transformation = 4,
    /// `CreateLineEffect`: along a line
    Line = 5,
    /// `CreateEffectBetween`: between two points
    Between = 6,
    /// `CreateWeatherEffect`: over tiles
    Weather = 7,
}

/// What an entry point does for a kind: create the effect (saved or not), or return `result`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectPlan {
    pub create: bool,
    pub saved: bool,
    pub result: i32,
}

/// The units a kind needs to be created by an entry point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Nothing,
    /// a living (complex) first unit
    From,
    /// both units living
    Both,
}

/// Database kind, including unknown values that some entry points ignore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectKind(pub i32);

/// The kinds an entry point creates and the units each needs (None: the entry's default).
fn needs(entry: EffectEntry, kind: EffectKind) -> Option<Needs> {
    use EffectEntry::*;
    use Needs::*;
    match entry {
        Unit => match kind.0 {
            4 | 5 | 6 | 7 | 3 | 14 | 13 | 8 | 2 | 0x28 | 0x2e | 0x41 | 0x3f | 0x3e | 0x3b | 0x3a | 0x44 => {
                Some(Nothing)
            }
            9 | 18 | 10 | 16 | 15 | 0x18 | 0x27 | 0x24 | 0x23 | 0x1e | 0x29 | 0x34 | 0x2f | 0x2c | 0x2b | 0x35
            | 0x42 | 0x47 | 0x46 | 0x45 => Some(From),
            _ => None,
        },
        // muzzle blast, tracers, 2D projectile, tracer beam: both; winter breath: the first; shells: none
        BetweenUnits => match kind.0 {
            0x14 | 0x21 | 0x30 | 0x40 => Some(Both),
            0x16 => Some(From),
            0x26 => Some(Nothing),
            _ => None,
        },
        // muzzle blast, 2D projectile, citizen beam, tracer beam, pulse cannon ball: the unit; confirmation: none
        UnitToPoint => match kind.0 {
            0x14 | 0x30 | 0x33 | 0x40 | 0x43 => Some(From),
            0x41 => Some(Nothing),
            _ => None,
        },
        Placed => match kind.0 {
            2 | 6 | 8 | 0xb | 0x12 | 0x18 | 0x1b | 0x20 | 0x22 | 0x2b | 0x2e | 0x31 | 0x32 | 0x39 | 0x3a | 0x3b
            | 0x3c => Some(Nothing),
            _ => None,
        },
        Transformation => match kind.0 {
            0x22 | 0x32 => Some(Nothing),
            _ => None,
        },
        Line => match kind.0 {
            0xc | 0x2e | 0x39 | 0x3a | 0x3b => Some(Nothing),
            _ => None,
        },
        // earthquake, 3D projectile, marching line
        Between => match kind.0 {
            0x1a | 0x25 | 0x2d => Some(Nothing),
            _ => None,
        },
        // rain, snow
        Weather => match kind.0 {
            0x2a | 0x3d => Some(Nothing),
            _ => None,
        },
    }
}

/// The entry point's choice for a graphic effect of `kind`: nothing above the detail setting (0); a kind the entry
/// does not create (10, but 0 for the point pair and the weather); a kind without the living units it needs (10);
/// else create it (the multi-effect unsaved).
pub fn plan(entry: EffectEntry, kind: EffectKind, detail_ok: bool, from_alive: bool, to_alive: bool) -> EffectPlan {
    let none = |result| EffectPlan { create: false, saved: true, result };
    if !detail_ok {
        return none(0);
    }
    let units_ok = match needs(entry, kind) {
        None => {
            let default = match entry {
                EffectEntry::Between | EffectEntry::Weather => 0,
                _ => EFFECT_NOT_MADE,
            };
            return none(default);
        }
        Some(Needs::Nothing) => true,
        Some(Needs::From) => from_alive,
        Some(Needs::Both) => from_alive && to_alive,
    };
    if !units_ok {
        return none(EFFECT_NOT_MADE);
    }
    EffectPlan { create: true, saved: kind.0 != MULTI_EFFECT, result: 0 }
}

/// An opaque record key. Zero means no record.
pub type EffectKey = usize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Link {
    prev: EffectKey,
    next: EffectKey,
}

/// `EEEffectManager`'s containers.
#[derive(Debug, Default)]
pub struct EffectStore {
    last_handle: u32,
    by_handle: BTreeMap<u32, EffectKey>,
    links: BTreeMap<EffectKey, Link>,
    head: EffectKey,
    destroyed: VecDeque<u32>,
}

impl EffectStore {
    pub fn new() -> EffectStore {
        EffectStore::default()
    }

    pub fn last_handle(&self) -> u32 {
        self.last_handle
    }

    pub fn set_last_handle(&mut self, h: u32) {
        self.last_handle = h;
    }

    /// `AddEffect`: a new handle when asked (else `own`), the effect at the head of the list and in the index under
    /// its handle (unless the handle is there already); returns the handle.
    pub fn add(&mut self, effect: EffectKey, new_handle: bool, own: u32) -> u32 {
        let handle = if new_handle {
            self.last_handle = self.last_handle.wrapping_add(1);
            self.last_handle
        } else {
            own
        };
        self.unlink(effect);
        let old = self.head;
        if old != 0 {
            if let Some(l) = self.links.get_mut(&old) {
                l.prev = effect;
            }
        }
        self.links.insert(effect, Link { prev: 0, next: old });
        self.head = effect;
        self.by_handle.entry(handle).or_insert(effect);
        handle
    }

    /// `RemoveEffect`'s unlink (the C++ releases the effect).
    pub fn unlink(&mut self, effect: EffectKey) {
        let Some(l) = self.links.remove(&effect) else { return };
        if l.prev != 0 {
            if let Some(p) = self.links.get_mut(&l.prev) {
                p.next = l.next;
            }
        }
        if l.next != 0 {
            if let Some(n) = self.links.get_mut(&l.next) {
                n.prev = l.prev;
            }
        }
        if self.head == effect {
            self.head = l.next;
        }
    }

    /// The list's first effect (0: none).
    pub fn head(&self) -> EffectKey {
        self.head
    }

    /// The effect after `effect` in the list (0: none, or `effect` is not in it).
    pub fn next(&self, effect: EffectKey) -> EffectKey {
        self.links.get(&effect).map_or(0, |l| l.next)
    }

    /// The list's length.
    pub fn list_len(&self) -> usize {
        self.links.len()
    }

    /// `GetEffect`'s lookup (0: none).
    pub fn find(&self, handle: u32) -> EffectKey {
        self.by_handle.get(&handle).copied().unwrap_or(0)
    }

    /// The index's entry at `handle`, erased; whether there was one.
    pub fn erase(&mut self, handle: u32) -> bool {
        self.by_handle.remove(&handle).is_some()
    }

    pub fn count(&self) -> usize {
        self.by_handle.len()
    }

    /// The index's first entry at or after `cursor` (a handle, or one past the last as a u64), in handle order.
    pub fn at_or_after(&self, cursor: u64) -> Option<(u32, EffectKey)> {
        if cursor > u32::MAX as u64 {
            return None;
        }
        self.by_handle.range(cursor as u32..).next().map(|(&h, &e)| (h, e))
    }

    /// `DestroyEffect`: queue a handle.
    pub fn queue_destroy(&mut self, handle: u32) {
        self.destroyed.push_back(handle);
    }

    /// The queue's front handle, taken.
    pub fn take_destroyed(&mut self) -> Option<u32> {
        self.destroyed.pop_front()
    }

    pub fn destroyed_len(&self) -> usize {
        self.destroyed.len()
    }

    pub fn destroyed_at(&self, i: usize) -> u32 {
        self.destroyed.get(i).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_follow_the_entry_points() {
        use EffectEntry::*;
        let c = |saved| EffectPlan { create: true, saved, result: 0 };
        let n = |result| EffectPlan { create: false, saved: true, result };
        // above the detail setting: nothing, 0, whatever the kind
        assert_eq!(plan(Unit, EffectKind(4), false, true, true), n(0));
        assert_eq!(plan(Unit, EffectKind(99), false, true, true), n(0));
        // unknown kinds: 10, but 0 for the point pair and the weather
        for entry in [Unit, BetweenUnits, UnitToPoint, Placed, Transformation, Line] {
            assert_eq!(plan(entry, EffectKind(0x11), true, true, true), n(10), "{entry:?}");
            assert_eq!(plan(entry, EffectKind(-1), true, true, true), n(10), "{entry:?}");
        }
        assert_eq!(plan(Between, EffectKind(0x11), true, true, true), n(0));
        assert_eq!(plan(Weather, EffectKind(4), true, true, true), n(0));
        // a unit's kinds with and without the living unit
        assert_eq!(plan(Unit, EffectKind(4), true, false, false), c(true));
        assert_eq!(plan(Unit, EffectKind(9), true, false, false), n(10));
        assert_eq!(plan(Unit, EffectKind(9), true, true, false), c(true));
        assert_eq!(plan(Unit, EffectKind(0x3b), true, false, false), c(false));
        // two units: both, the first, none
        assert_eq!(plan(BetweenUnits, EffectKind(0x40), true, true, false), n(10));
        assert_eq!(plan(BetweenUnits, EffectKind(0x40), true, true, true), c(true));
        assert_eq!(plan(BetweenUnits, EffectKind(0x16), true, true, false), c(true));
        assert_eq!(plan(BetweenUnits, EffectKind(0x26), true, false, false), c(true));
        assert_eq!(plan(UnitToPoint, EffectKind(0x41), true, false, false), c(true));
        assert_eq!(plan(UnitToPoint, EffectKind(0x43), true, false, false), n(10));
        assert_eq!(plan(Placed, EffectKind(0x3b), true, false, false), c(false));
        assert_eq!(plan(Placed, EffectKind(0x3c), true, false, false), c(true));
        assert_eq!(plan(Line, EffectKind(0x3b), true, false, false), c(false));
        assert_eq!(plan(Transformation, EffectKind(0x32), true, false, false), c(true));
        assert_eq!(plan(Between, EffectKind(0x2d), true, false, false), c(true));
        assert_eq!(plan(Weather, EffectKind(0x3d), true, false, false), c(true));
        // every kind each entry creates (the C++ switches' cases)
        let count = |entry| (-1..0x60).filter(|&k| needs(entry, EffectKind(k)).is_some()).count();
        assert_eq!(
            [Unit, BetweenUnits, UnitToPoint, Placed, Transformation, Line, Between, Weather].map(count),
            [37, 6, 6, 17, 2, 5, 3, 2]
        );
    }

    fn list(s: &EffectStore) -> Vec<EffectKey> {
        let mut v = Vec::new();
        let mut e = s.head();
        while e != 0 {
            v.push(e);
            e = s.next(e);
        }
        v
    }

    #[test]
    fn effects_link_newest_first_and_index_by_handle() {
        let mut s = EffectStore::new();
        assert_eq!(s.add(10, true, 0), 1);
        assert_eq!(s.add(20, true, 0), 2);
        assert_eq!(s.add(30, false, 7), 7);
        assert_eq!(list(&s), vec![30, 20, 10]);
        assert_eq!(s.find(2), 20);
        // a handle already in the index keeps its effect; the list takes the new one
        assert_eq!(s.add(40, false, 2), 2);
        assert_eq!(s.find(2), 20);
        assert_eq!(list(&s), vec![40, 30, 20, 10]);
        s.unlink(30);
        s.unlink(99);
        assert_eq!(list(&s), vec![40, 20, 10]);
        s.unlink(40);
        assert_eq!(s.head(), 20);
        assert_eq!(s.next(10), 0);
        assert_eq!(s.at_or_after(3), Some((7, 30)));
        assert_eq!(s.at_or_after(8), None);
        assert!(s.erase(1) && !s.erase(1));
        assert_eq!(s.count(), 2);
    }

    #[test]
    fn handles_wrap_and_the_queue_is_fifo() {
        let mut s = EffectStore::new();
        s.set_last_handle(u32::MAX);
        assert_eq!(s.add(5, true, 0), 0);
        assert_eq!(s.at_or_after(u32::MAX as u64 + 1), None);
        s.queue_destroy(4);
        s.queue_destroy(9);
        assert_eq!((s.destroyed_len(), s.destroyed_at(1)), (2, 9));
        assert_eq!(s.take_destroyed(), Some(4));
        assert_eq!(s.take_destroyed(), Some(9));
        assert_eq!(s.take_destroyed(), None);
    }
}

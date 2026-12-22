//! The live effects (the original's `EEEffect*` objects): a generational arena of [`Effect`]s under their
//! [`EffectId`]s. An id is a plain value (the manager's store keys, the map regions and the weather storms hold
//! it); a destroyed effect's id never reaches another effect (its slot's generation moves on).
//!
//! Each effect has its own lock: the simulation's updates and the render queues' fill may reach it from different
//! threads. Within one thread an effect is borrowed once: an effect's operation lends its parts to its answers
//! through the call's ask (`effect_obj.rs`), and a second borrow of the same effect on that thread is a bug that
//! panics instead of aliasing it.

use std::cell::RefCell;
use std::num::NonZeroU64;
use std::sync::Arc;

use crate::gfx::effect_obj::Effect;

/// An effect's handle in the arena: its slot and the slot's generation when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectId(NonZeroU64);

impl EffectId {
    fn pack(index: u32, generation: u32) -> Self {
        let bits = (u64::from(generation) << 32) | (u64::from(index) + 1);
        EffectId(NonZeroU64::new(bits).expect("an index past 0"))
    }

    fn index(self) -> usize {
        (self.0.get() as u32 - 1) as usize
    }

    fn generation(self) -> u32 {
        (self.0.get() >> 32) as u32
    }

    /// The id as the manager's store key (never 0).
    pub fn key(self) -> usize {
        self.0.get() as usize
    }

    /// The id of a store key (0: none).
    pub fn from_key(key: usize) -> Option<Self> {
        NonZeroU64::new(key as u64).map(EffectId)
    }

    /// Whether the effect is still alive.
    pub fn is_live(self) -> bool {
        cell(self).is_some()
    }
}

type Cell = parking_lot::ReentrantMutex<RefCell<Effect>>;

struct Slot {
    generation: u32,
    effect: Option<Arc<Cell>>,
}

struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

static ARENA: parking_lot::Mutex<Arena> = parking_lot::Mutex::new(Arena { slots: Vec::new(), free: Vec::new() });

/// A new live effect.
pub(crate) fn insert(effect: Effect) -> EffectId {
    let cell = Arc::new(parking_lot::ReentrantMutex::new(RefCell::new(effect)));
    let mut a = ARENA.lock();
    match a.free.pop() {
        Some(index) => {
            let slot = &mut a.slots[index as usize];
            slot.effect = Some(cell);
            EffectId::pack(index, slot.generation)
        }
        None => {
            let index = u32::try_from(a.slots.len()).expect("fewer than 2^32 effects");
            a.slots.push(Slot { generation: 0, effect: Some(cell) });
            EffectId::pack(index, 0)
        }
    }
}

fn cell(id: EffectId) -> Option<Arc<Cell>> {
    let a = ARENA.lock();
    let slot = a.slots.get(id.index())?;
    if slot.generation != id.generation() {
        return None;
    }
    slot.effect.clone()
}

/// The effect taken out of the arena (its id dead from now on), to be destroyed by the caller.
pub(crate) fn remove(id: EffectId) -> Option<Arc<Cell>> {
    let mut a = ARENA.lock();
    let slot = a.slots.get_mut(id.index())?;
    if slot.generation != id.generation() {
        return None;
    }
    let cell = slot.effect.take();
    slot.generation = slot.generation.wrapping_add(1);
    a.free.push(id.index() as u32);
    cell
}

/// `f` over a live effect (`None`: the effect is gone).
///
/// # Panics
/// When this thread already borrows the effect.
pub(crate) fn try_with<R>(id: EffectId, f: impl FnOnce(&mut Effect) -> R) -> Option<R> {
    let cell = cell(id)?;
    let guard = cell.lock();
    let mut effect = guard.try_borrow_mut().expect("an effect borrowed once at a time on a thread");
    Some(f(&mut effect))
}

/// `f` over a live effect.
///
/// # Panics
/// When the effect is gone or this thread already borrows it.
pub(crate) fn with<R>(id: EffectId, f: impl FnOnce(&mut Effect) -> R) -> R {
    try_with(id, f).expect("a live effect")
}

/// `f` over an effect taken out of the arena by [`remove`].
pub(crate) fn with_removed<R>(cell: &Cell, f: impl FnOnce(&mut Effect) -> R) -> R {
    let guard = cell.lock();
    let mut effect = guard.try_borrow_mut().expect("a destroyed effect is not borrowed");
    f(&mut effect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_pack_into_nonzero_keys() {
        let id = EffectId::pack(5, 7);
        assert_eq!((id.index(), id.generation()), (5, 7));
        assert_eq!(EffectId::from_key(id.key()), Some(id));
        assert_eq!(EffectId::from_key(0), None);
        assert_ne!(EffectId::pack(0, 0).key(), 0);
    }
}

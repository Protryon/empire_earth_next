//! The live effects (the original's `EEEffect*` objects) of one graphics owner ([`GameMedia`](crate::media::GameMedia)
//! holds them): a generational arena of [`Effect`]s under their [`EffectId`]s, the maps' effect regions and the
//! render queues. An id is a plain value (the manager's store, the map regions and the weather storms hold it);
//! a destroyed effect's id never reaches another effect (its slot's generation moves on). [`LiveEffects::at`] joins
//! an id with the effects it belongs to, for the calls on it.
//!
//! Each effect has its own lock: the simulation's updates and the render queues' fill may reach it from different
//! threads. Within one thread an effect is borrowed once: an effect's operation lends its parts to its answers
//! through the call's ask (`effect_obj.rs`), and a second borrow of the same effect on that thread is a bug that
//! panics instead of aliasing it.

use std::cell::RefCell;
use std::num::NonZeroU64;
use std::sync::Arc;

use crate::gfx::effect_obj::{EeGfxEffectWorld, Effect, RegionTables, RenderQueue};
use crate::gfx::manager_obj::{EeGfxEffectManager, EeGfxManagerWorld};
use ee_sim::ids::EffectManagerHandle;
use ee_sim::world::keyed::Keyed;

/// An effect's handle in the arena: its slot and the slot's generation when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectId(NonZeroU64);

impl EffectId {
    pub(super) fn pack(index: u32, generation: u32) -> Self {
        let bits = (u64::from(generation) << 32) | (u64::from(index) + 1);
        EffectId(NonZeroU64::new(bits).expect("an index past 0"))
    }

    pub(super) fn index(self) -> usize {
        (self.0.get() as u32 - 1) as usize
    }

    fn generation(self) -> u32 {
        (self.0.get() >> 32) as u32
    }
}

pub(crate) type Cell = parking_lot::ReentrantMutex<RefCell<Effect>>;

struct Slot {
    generation: u32,
    effect: Option<Arc<Cell>>,
}

#[derive(Default)]
struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

/// The live effects, their managers, map regions and render queues, and the game's answers to them.
#[derive(Default)]
pub struct LiveEffects {
    /// none in tests that ask nothing
    game: Option<(EeGfxEffectWorld, EeGfxManagerWorld)>,
    arena: parking_lot::Mutex<Arena>,
    /// the maps' effect regions
    pub(super) regions: parking_lot::Mutex<RegionTables>,
    /// one queue per pass (the original's `gEffectQueues[5]`), each effect referenced while queued
    pub(super) queues: parking_lot::Mutex<[RenderQueue; 5]>,
    /// The game's manager, and that of a game being made or loaded. Locked for one look or change.
    managers: parking_lot::Mutex<Keyed<EffectManagerHandle, Arc<EeGfxEffectManager>>>,
}

/// One effect of its owner's, live or not: what a call on it needs.
#[derive(Clone, Copy)]
pub struct EffectRef<'a> {
    pub(super) effects: &'a LiveEffects,
    id: EffectId,
}

/// An effect kept by an owner that outlives a call (a storm keeps its visual).
#[derive(Clone)]
pub struct EffectLink {
    effects: Arc<LiveEffects>,
    id: EffectId,
}

impl EffectLink {
    pub fn new(effects: &Arc<LiveEffects>, id: EffectId) -> Self {
        Self { effects: Arc::clone(effects), id }
    }

    pub fn get(&self) -> EffectRef<'_> {
        self.effects.at(self.id)
    }
}

impl LiveEffects {
    pub fn new(world: EeGfxEffectWorld, manager: EeGfxManagerWorld) -> Self {
        Self { game: Some((world, manager)), ..Self::default() }
    }

    /// The game's answers to the effects.
    ///
    /// # Panics
    /// When the effects were made without a game.
    pub(crate) fn world(&self) -> &EeGfxEffectWorld {
        &self.game.as_ref().expect("the effects' game").0
    }

    /// The game's answers to the effect manager.
    ///
    /// # Panics
    /// When the effects were made without a game.
    pub(crate) fn manager_world(&self) -> &EeGfxManagerWorld {
        &self.game.as_ref().expect("the effects' game").1
    }

    /// Keeps `manager` until [`take_manager`](Self::take_manager), for the handle by which a game knows it.
    pub fn add_manager(&self, manager: EeGfxEffectManager) -> EffectManagerHandle {
        self.managers.lock().insert(Arc::new(manager))
    }

    pub fn manager(&self, manager: EffectManagerHandle) -> Option<Arc<EeGfxEffectManager>> {
        self.managers.lock().get(manager).cloned()
    }

    /// The manager of the game that is played (none between games).
    pub fn current_manager(&self, world: &ee_sim::World) -> Option<Arc<EeGfxEffectManager>> {
        self.manager(world.world_record.effect_manager?)
    }

    /// Takes the manager out, for its end ([`EeGfxEffectManager::free`]).
    pub fn take_manager(&self, manager: EffectManagerHandle) -> Option<Arc<EeGfxEffectManager>> {
        self.managers.lock().remove(manager)
    }

    /// The effect `id` names here.
    pub fn at(&self, id: EffectId) -> EffectRef<'_> {
        EffectRef { effects: self, id }
    }

    /// A new live effect.
    pub(crate) fn insert(&self, effect: Effect) -> EffectRef<'_> {
        let cell = Arc::new(parking_lot::ReentrantMutex::new(RefCell::new(effect)));
        let mut a = self.arena.lock();
        let id = match a.free.pop() {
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
        };
        self.at(id)
    }
}

impl<'a> EffectRef<'a> {
    /// The game's answers to the effects.
    pub(crate) fn world(self) -> &'a EeGfxEffectWorld {
        self.effects.world()
    }

    pub fn id(self) -> EffectId {
        self.id
    }

    fn cell(self) -> Option<Arc<Cell>> {
        let a = self.effects.arena.lock();
        let slot = a.slots.get(self.id.index())?;
        if slot.generation != self.id.generation() {
            return None;
        }
        slot.effect.clone()
    }

    /// Whether the effect is still alive.
    pub fn is_live(self) -> bool {
        self.cell().is_some()
    }

    /// The effect taken out of the arena (its id dead from now on), to be destroyed by the caller.
    pub(crate) fn remove(self) -> Option<Arc<Cell>> {
        let mut a = self.effects.arena.lock();
        let slot = a.slots.get_mut(self.id.index())?;
        if slot.generation != self.id.generation() {
            return None;
        }
        let cell = slot.effect.take();
        slot.generation = slot.generation.wrapping_add(1);
        a.free.push(self.id.index() as u32);
        cell
    }

    /// `f` over a live effect (`None`: the effect is gone).
    ///
    /// # Panics
    /// When this thread already borrows the effect.
    pub(crate) fn try_with<R>(self, f: impl FnOnce(&mut Effect) -> R) -> Option<R> {
        let cell = self.cell()?;
        let guard = cell.lock();
        let mut effect = guard.try_borrow_mut().expect("an effect borrowed once at a time on a thread");
        Some(f(&mut effect))
    }

    /// `f` over a live effect.
    ///
    /// # Panics
    /// When the effect is gone or this thread already borrows it.
    pub(crate) fn with<R>(self, f: impl FnOnce(&mut Effect) -> R) -> R {
        self.try_with(f).expect("a live effect")
    }
}

/// `f` over an effect taken out of the arena by [`EffectRef::remove`].
pub(crate) fn with_removed<R>(cell: &Cell, f: impl FnOnce(&mut Effect) -> R) -> R {
    let guard = cell.lock();
    let mut effect = guard.try_borrow_mut().expect("a destroyed effect is not borrowed");
    f(&mut effect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_pack_their_slot_and_generation() {
        let id = EffectId::pack(5, 7);
        assert_eq!((id.index(), id.generation()), (5, 7));
        let first = EffectId::pack(0, 0);
        assert_eq!((first.index(), first.generation()), (0, 0));
    }
}

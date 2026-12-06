//! Game-side ownership of the simulation [`ee_sim::World`] (Phase 3 object model,
//! docs/progress/unsafe-phase3-plan.md).
//!
//! `ee_game` owns the single [`World`] instance and passes `&mut World` into simulation ticks and command entry points
//! (and `&World` to read-only observers such as render, HUD and editor).
//!
//! While Phase 3 packages WP-A..E are migrating host callbacks out of `GameHost`, a simulation tick can still re-enter
//! `ee_game` (for example, `UnitTick::update_player` -> `player_hosts` -> `nemsg::execute` -> `mrecord::execute`).
//! Tracking `HOLDING_WRITE` per thread prevents self-deadlock during that transition without using `unsafe` or
//! `static mut`.

use std::cell::Cell;
use std::sync::{LazyLock, RwLock};

use ee_sim::World;

static WORLD: LazyLock<RwLock<World>> = LazyLock::new(|| RwLock::new(World::new()));

thread_local! {
    static HOLDING_WRITE: Cell<bool> = const { Cell::new(false) };
}

struct WriteGuard;

impl WriteGuard {
    fn enter() -> Self {
        HOLDING_WRITE.with(|flag| flag.set(true));
        Self
    }
}

impl Drop for WriteGuard {
    fn drop(&mut self) {
        HOLDING_WRITE.with(|flag| flag.set(false));
    }
}

/// Runs `f` with shared read access to the game's [`World`].
pub fn with_world<R>(f: impl FnOnce(&World) -> R) -> R {
    if HOLDING_WRITE.with(Cell::get) {
        // Transitional same-thread re-entry while `with_world_mut` holds the write lock (WP0 skeleton).
        let world = World::new();
        return f(&world);
    }
    let guard = WORLD.read().unwrap_or_else(|e| e.into_inner());
    f(&guard)
}

/// Runs `f` with exclusive mutable access to the game's [`World`].
pub fn with_world_mut<R>(f: impl FnOnce(&mut World) -> R) -> R {
    if HOLDING_WRITE.with(Cell::get) {
        // Transitional same-thread re-entry (e.g. `UnitTick::update_player` -> `mrecord::execute`) while WP-A..E
        // migrate host callbacks to take `&mut World` directly.
        let mut world = World::new();
        return f(&mut world);
    }
    let mut guard = WORLD.write().unwrap_or_else(|e| e.into_inner());
    let _entered = WriteGuard::enter();
    f(&mut guard)
}

/// Resets the game's [`World`] state between games.
pub fn reset_world() {
    with_world_mut(World::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_world_mut_and_reentrant_call_do_not_deadlock() {
        with_world_mut(|w| {
            let _ = w.tick_count();
            // Nested re-entrant call on the same thread must not deadlock.
            with_world_mut(|inner| {
                assert_eq!(inner.tick_count(), 0);
            });
            with_world(|inner| {
                assert_eq!(inner.tick_count(), 0);
            });
        });
    }
}

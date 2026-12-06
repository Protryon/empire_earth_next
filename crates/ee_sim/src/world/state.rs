//! The simulation's owned world state (`ee_sim::World`; Phase 3 object model, docs/progress/unsafe-phase3-plan.md).
//!
//! `World` is owned by `ee_game` (`ee_game::sim_world`) and passed `&mut World` into the simulation tick and command
//! entry points (and `&World` to read-only observers such as render, HUD and editor).
//!
//! In WP0 (Foundation), `World` is a skeleton that holds no live family storage yet; each Wave 2/3 package populates
//! its dedicated section below:
//! - **WP-A (Unit classes & stats):** `Vec<UnitClass>` indexed by [`ClassId`](crate::ids::ClassId).
//! - **WP-B (Players & computer players):** `[Option<Player>; PlayerId::MAX_SLOTS]` indexed by
//!   [`PlayerId`](crate::ids::PlayerId).
//! - **WP-C (Map, tiles & areas):** map grid indexed by [`TilePos`](crate::ids::TilePos), `Arena<AreaId, Area>`.
//! - **WP-D (Goals & groups):** `Arena<GoalId, Goal>`, `Arena<GroupId, Group>`.
//! - **WP-E (Units & effects):** `Arena<UnitId, Unit>`, `BTreeMap<SavedUnitId, UnitId>`, `Arena<EffectId, Effect>`.

/// The simulation world owned by `ee_game` and passed `&mut World` into simulation entry points.
#[derive(Default, Debug)]
pub struct World {
    // ---- WP-A: Unit classes and stats (ClassId -> UnitClass) ----
    // (populated by WP-A)

    // ---- WP-B: Players and computer players (PlayerId -> Option<Player>) ----
    // (populated by WP-B)

    // ---- WP-C: Map, tiles and areas (TilePos -> Tile, Arena<AreaId, _>) ----
    // (populated by WP-C)

    // ---- WP-D: Goals and groups (Arena<GoalId, _>, Arena<GroupId, _>) ----
    // (populated by WP-D)

    // ---- WP-E: Units and effects (Arena<UnitId, _>, BTreeMap<SavedUnitId, UnitId>, Arena<EffectId, _>) ----
    // (populated by WP-E)
    /// Number of simulation ticks processed through this `World` (WP0 placeholder state).
    tick_count: u64,
}

impl World {
    /// Creates a fresh empty simulation world.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all world state between games.
    pub fn clear(&mut self) {
        self.tick_count = 0;
    }

    /// Returns the number of simulation ticks processed on this `World`.
    pub fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Advances the world's tick counter (called by the simulation tick entry point).
    pub(crate) fn note_tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_starts_empty_and_resets() {
        let mut w = World::new();
        assert_eq!(w.tick_count(), 0);
        w.note_tick();
        w.note_tick();
        assert_eq!(w.tick_count(), 2);
        w.clear();
        assert_eq!(w.tick_count(), 0);
    }
}

//! The simulation's owned world state (`ee_sim::World`; Phase 3 object model).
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

use crate::astar::objects::{Area, AreaTable};
use crate::ids::{AreaId, ClassId};
use crate::world::map::Map;
use crate::world::unit_class::{UnitClass, UnitClassTable};

/// The simulation world owned by `ee_game` and passed `&mut World` into simulation entry points.
#[derive(Default, Debug)]
pub struct World {
    // ---- WP-A: Unit classes and stats (ClassId -> UnitClass) ----
    unit_classes: UnitClassTable,

    // ---- WP-B: Players and computer players (PlayerId -> Option<Player>) ----
    // (populated by WP-B)

    // ---- WP-C: Map, tiles and areas (TilePos -> Tile, Arena<AreaId, _>) ----
    map: Option<Box<Map>>,
    areas: AreaTable,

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

    // ---- WP-A: Unit classes ----

    /// Shared access to the owned unit-class table.
    pub fn unit_classes(&self) -> &UnitClassTable {
        &self.unit_classes
    }

    /// Mutable access to the owned unit-class table.
    pub fn unit_classes_mut(&mut self) -> &mut UnitClassTable {
        &mut self.unit_classes
    }

    /// Looks up a unit class by [`ClassId`].
    pub fn class(&self, id: ClassId) -> Option<&UnitClass> {
        self.unit_classes.get(id)
    }

    /// Mutably looks up a unit class by [`ClassId`].
    pub fn class_mut(&mut self, id: ClassId) -> Option<&mut UnitClass> {
        self.unit_classes.get_mut(id)
    }

    /// Number of slots in the unit-class table (`EEUnitClassCount()`).
    pub fn class_count(&self) -> usize {
        self.unit_classes.len()
    }

    /// Iterates over every occupied `(ClassId, &UnitClass)` slot in index order.
    pub fn classes(&self) -> impl Iterator<Item = (ClassId, &UnitClass)> {
        self.unit_classes.iter()
    }

    /// Releases every unit class and clears the unit-class table (process shutdown).
    pub fn clear_unit_classes(&mut self) {
        self.unit_classes.clear();
    }

    // ---- WP-C: Map and tiles ----

    /// Shared access to the active map, if one exists.
    pub fn map(&self) -> Option<&Map> {
        self.map.as_deref()
    }

    /// Mutable access to the active map, if one exists.
    pub fn map_mut(&mut self) -> Option<&mut Map> {
        self.map.as_deref_mut()
    }

    /// Installs an owned [`Map`] in this world, returning its stable transitional handle.
    pub fn install_map(&mut self, map: Box<Map>) -> u64 {
        let handle = map.as_handle();
        self.map = Some(map);
        handle
    }

    /// Removes and returns the active [`Map`], if any.
    pub fn take_map(&mut self) -> Option<Box<Map>> {
        self.map.take()
    }

    /// Shared access to the owned continent-manager area table.
    pub fn areas(&self) -> &AreaTable {
        &self.areas
    }

    /// Mutable access to the owned continent-manager area table.
    pub fn areas_mut(&mut self) -> &mut AreaTable {
        &mut self.areas
    }

    /// Looks up an area by [`AreaId`].
    pub fn area(&self, id: AreaId) -> Option<&Area> {
        self.areas.get(id)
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

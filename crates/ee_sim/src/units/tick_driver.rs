//! Shared sequencing for admitted physics ticks. The game and standalone
//! runner supply the same explicit owner. Only the outer driver needs it.
//! Gameplay phases take fresh World borrows around reentrant operations.

use super::physics_tick::PhysicsTick;
use crate::app::{active, capture::Divergence};
use crate::astar::pm::{PathPhase, PathUpdate};
use crate::world::game_hooks::{GameWorld, SharedWorld};
use crate::world::WorldView;

#[cfg(not(test))]
#[path = "tick_ai.rs"]
pub mod ai;

/// An admitted tick with the active lists ready for civilization, resource
/// and weather work. Idle and terminal clocks do not admit the active lists.
#[must_use]
pub struct TickDriver<'a> {
    owner: &'a dyn GameWorld,
    timing: PhysicsTick<'a>,
}

/// Run the due area operation before resuming. It can change the shift clock.
#[must_use]
pub struct AreaCheck<'a> {
    tick: TickDriver<'a>,
    pub area_due: bool,
}

/// Run any due shift check before entering the deferred player output scope.
#[must_use]
pub struct PlayerUpdate<'a> {
    tick: TickDriver<'a>,
    pub shift_due: bool,
}

/// The remaining effects, AI, scenario and result work precedes the flush.
#[must_use]
pub struct TickCompletion<'a>(TickDriver<'a>);

impl<'a> TickDriver<'a> {
    pub fn begin(owner: &'a dyn GameWorld, session: &'a SharedWorld, start_ms: u32) -> Option<Self> {
        let timing = PhysicsTick::begin(session, start_ms)?;
        active::update_active_units(owner);
        Some(Self { owner, timing })
    }

    pub fn timing(&self) -> &PhysicsTick<'a> {
        &self.timing
    }

    pub fn after_weather(self) -> AreaCheck<'a> {
        let owner = self.owner;
        if let Some(mut paths) = PathUpdate::begin(owner) {
            while let Some(phase) = paths.run() {
                match phase {
                    PathPhase::Read(schedule) => owner.inspect(|world| schedule.prepare(world)),
                    PathPhase::Stranded(report) => owner.update(|world| report.prepare(world)),
                    PathPhase::Repair(mut repair) => {
                        // Capture delivery can use the published path queues.
                        while let Some(next) = owner.update(|world| repair.advance(world)).commit() {
                            repair = next;
                        }
                    }
                }
            }
        }
        // Drop the path guard and publish its queues before the area callback.
        AreaCheck { area_due: self.timing.area_check_due(), tick: self }
    }
}

impl<'a> AreaCheck<'a> {
    pub fn after_area(self) -> PlayerUpdate<'a> {
        PlayerUpdate { shift_due: self.tick.timing.shift_check_due(), tick: self.tick }
    }
}

impl<'a> PlayerUpdate<'a> {
    /// Sample the sweep clock inside the caller's output scope. Return the
    /// capture result separately so delivery finishes before error handling.
    pub fn update_units(self, roster: Option<WorldView<'_>>) -> (TickCompletion<'a>, Result<(), Divergence>) {
        let owner = self.tick.owner;
        let mut updates = self.tick.timing.player_tick().update_units(roster);
        while let Some(phase) = updates.run(owner) {
            owner.update(|world| phase.prepare(world));
        }
        let result = updates.finish();
        (TickCompletion(self.tick), result)
    }
}

impl TickCompletion<'_> {
    pub fn finish(self, end_ms: u32) {
        active::flush_world(self.0.owner);
        self.0.timing.finish(end_ms);
    }
}

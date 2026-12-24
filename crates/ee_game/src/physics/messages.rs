//! What other threads ask of the simulation, and how it is carried out between two ticks.

use super::*;

/// The physics' timer: whether the simulation's ticks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhysicsTimer {
    Start,
    Stop,
}

/// The scheduler transports an integer and two words. Game physics only
/// consumes the first word, and only for a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkerMessage {
    Timer(PhysicsTimer),
    Daylight(DaylightCommand),
    Dialog(usize),
    AutoSave,
    Rts(u32),
}

impl WorkerMessage {
    pub(super) fn decode(id: u32, payload: usize) -> Self {
        match id {
            0x402 => Self::Timer(PhysicsTimer::Stop),
            0x404 => Self::Timer(PhysicsTimer::Start),
            0x502 => Self::Daylight(DaylightCommand::Toggle),
            0x503 => Self::Daylight(DaylightCommand::Snap),
            0x508 => Self::Dialog(payload),
            0x50a => Self::AutoSave,
            other => Self::Rts(other),
        }
    }

    pub(super) fn encode(self) -> (u32, usize) {
        match self {
            Self::Timer(PhysicsTimer::Stop) => (0x402, 0),
            Self::Timer(PhysicsTimer::Start) => (0x404, 0),
            Self::Daylight(DaylightCommand::Toggle) => (0x502, 0),
            Self::Daylight(DaylightCommand::Snap) => (0x503, 0),
            Self::Dialog(key) => (0x508, key),
            Self::AutoSave => (0x50a, 0),
            Self::Rts(id) => (id, 0),
        }
    }
}

impl Physics {
    /// The timer changes when the worker reads the message. `timer_on` is true from here on after a start, and false
    /// once a stop is read.
    pub(crate) fn post_timer(&self, timer: PhysicsTimer) {
        if timer == PhysicsTimer::Start {
            self.worker().rts.announce_start();
        }
        self.worker().post(WorkerMessage::Timer(timer));
    }

    /// Toggles are evaluated in dispatch order against the clock at delivery time.
    pub(crate) fn post_daylight(&self, command: DaylightCommand) {
        self.worker().post(WorkerMessage::Daylight(command));
    }

    #[cfg(not(test))]
    pub(crate) fn post_dialog_completion(&self, key: usize) -> u32 {
        self.worker().post(WorkerMessage::Dialog(key));
        0
    }
}

fn apply_daylight(p: &EePhysicsObject, command: DaylightCommand) {
    // Commit before waiting for the writer. A concurrent scenario may
    // restart the cycle before we project the snapped hour.
    if let Some(hour) = p.shared.clock.deliver_daylight(command) {
        p.owner.command(|sim_world| crate::gamecpp::world::set_time_of_day(hour, sim_world));
    }
}

impl Physics {
    /// `HandleMessage`: start (the tick clock restarts), the time of day's toggle and reset, the scenario dialog
    /// and autosave. Other messages go to the base.
    pub(crate) fn handle_message(&self, message: u32, parameter1: usize) {
        let p = self.worker();
        match WorkerMessage::decode(message, parameter1) {
            WorkerMessage::Timer(timer) => {
                if timer == PhysicsTimer::Start {
                    p.members.restart.submit(time());
                }
                rts_handle_message(p, message);
            }
            WorkerMessage::Daylight(command) => apply_daylight(p, command),
            WorkerMessage::Dialog(key) => p.owner.command(|sim_world| {
                WorldScope::outputs(sim_world).apply(|scope| {
                    if scope.view_in(sim_world).is_some_and(|view| {
                        view.fields().get().scenario_manager.is_some()
                            && !p.owner.ui.dialogs_answered.load(std::sync::atomic::Ordering::Acquire)
                    }) {
                        let owner = p.owner;
                        if let Some(id) = owner.dialog_for(key) {
                            show_dialog(owner, id, sim_world);
                        }
                    }
                })
            }),
            WorkerMessage::AutoSave => auto_save(),
            WorkerMessage::Rts(id) => {
                rts_handle_message(p, id);
            }
        }
    }

    /// `Idle`: with the free camera on, drains the input queue and flushes the world under the world's lock.
    pub(crate) fn idle(&self) {
        let p = self.worker();
        if !p.shared.camera.free() {
            return;
        }
        p.owner.command(|sim_world| {
            let mut scope = WorldScope::outputs(sim_world);
            scope.owner = Some(p.owner);
            let frame = PhysicsFrame::for_scope(&scope);
            drain_input(p, frame, sim_world);
            ee_sim::app::active::flush_world(frame.owner, sim_world);
        });
    }
}

//! What other threads ask of the simulation, and how it is carried out between two ticks.

use super::*;

/// The physics' timer: whether the simulation's ticks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhysicsTimer {
    Start,
    Stop,
}

/// Local requests to the simulation worker, delivered between ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorkerMessage {
    Timer(PhysicsTimer),
    Daylight(DaylightCommand),
    Dialog(usize),
    AutoSave,
    Quit,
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
    pub(crate) fn post_dialog_completion(&self, key: usize) {
        self.worker().post(WorkerMessage::Dialog(key));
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
    pub(crate) fn handle_message(&self, message: WorkerMessage) {
        let p = self.worker();
        match message {
            WorkerMessage::Timer(timer) => {
                if timer == PhysicsTimer::Start {
                    p.members.restart.submit(time());
                }
                sys::physics_timer(p, timer);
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
            WorkerMessage::Quit => p.rts.stop_thread.store(true, Ordering::Release),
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

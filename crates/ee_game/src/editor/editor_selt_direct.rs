//! Start and address the scenario editor load worker. The scheduler owns the
//! native thread, the worker owns its inbox, and the UI holds only a queue id.

use crate::editor::editor_selt::queue::{self, Command, Inbox, LoaderId};
use crate::editor::editor_selt::LoadJob;
use ee_base::ts::{MessageThread, ThreadPriority, SCHEDULER};
use std::sync::Arc;

/// The worker's registration, dropped (unregistered) when the worker ends.
struct Worker(Arc<MessageThread>);

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = SCHEDULER.unregister(&self.0);
    }
}

/// Publish the scheduler handle to the worker only after the creator has
/// configured it. The rendezvous also confirms the worker has started.
pub(crate) fn new(
    owner: &'static crate::sim_world::WorldCell,
    preview: Arc<ee_sim::app::ghosts::GhostPreview>,
) -> Option<LoaderId> {
    let inbox = Inbox::new();
    let id = inbox.id();
    let (start, ready) = std::sync::mpsc::sync_channel::<Worker>(0);
    let run = move || {
        let Ok(worker) = ready.recv() else { return };
        worker.0.set_priority(ThreadPriority::AboveNormal);
        crate::editor::editor_selt_ffi::run_worker(inbox, owner, &preview);
    };
    let Ok(thread) = SCHEDULER.spawn(0, run) else {
        const SOURCE: &[u8] = br"C:\EEX\Empire Earth\Scenario Editor\EEUIFScenarioEditor.cpp";
        ee_base::error::verify_bytes(SOURCE, 85, b"CreateThread(EESELoadThread::Main) == keseOK");
        return None;
    };
    thread.set_priority(ThreadPriority::Normal);
    thread.set_name("ScenEdit");
    if start.send(Worker(thread)).is_err() {
        return None;
    }
    Some(id)
}

/// Post to the live editor's load thread.
pub(crate) fn post_editor(job: LoadJob, sim_world: &mut ee_sim::World) {
    post(crate::editor::editor_form_ffi::current_load_thread(), job, sim_world);
}

/// Flush pending work before the scripted editor reads loaded names and tech trees.
pub(crate) fn drain_editor_queue() {
    if let Some(loader) = crate::editor::editor_form_ffi::shown_load_thread() {
        queue::drain(loader);
    }
}

pub(crate) fn post(loader: Option<LoaderId>, job: LoadJob, sim_world: &mut ee_sim::World) {
    let command = Command::Job(job);
    let sent = match loader {
        Some(loader) => queue::send(loader, command),
        None => Err(command),
    };
    if let Err(Command::Job(job)) = sent {
        crate::editor::editor_selt_ffi::discard_post(job, sim_world);
    }
}

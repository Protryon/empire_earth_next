//! Start and address the scenario editor load worker. The worker owns its
//! inbox, and the UI holds the queue's sending end.

use crate::editor::editor_selt::queue::{self, Command, Loader};
use crate::editor::editor_selt::LoadJob;
use ee_base::ts::{set_priority, MessageThread, ThreadPriority};
use std::sync::Arc;

/// Starts the thread that loads the editor's maps (None when it could not start).
pub(crate) fn new(
    owner: &'static crate::sim_world::WorldCell,
    preview: Arc<ee_sim::app::ghosts::GhostPreview>,
) -> Option<Loader> {
    let (loader, inbox) = queue::open();
    let run = move || {
        set_priority(ThreadPriority::AboveNormal);
        crate::editor::editor_selt_ffi::run_worker(inbox, owner, &preview);
    };
    if MessageThread::<()>::spawn("editor loader", 0, run).is_err() {
        const SOURCE: &[u8] = br"C:\EEX\Empire Earth\Scenario Editor\EEUIFScenarioEditor.cpp";
        ee_base::error::verify_bytes(SOURCE, 85, b"CreateThread(EESELoadThread::Main) == keseOK");
        return None;
    }
    Some(loader)
}

/// Post to the live editor's load thread.
pub(crate) fn post_editor(job: LoadJob) {
    post(crate::editor::editor_form_ffi::current_load_thread(), job);
}

/// Without a worker the job is dropped, with what it holds.
pub(crate) fn post(loader: Option<Loader>, job: LoadJob) {
    if let Some(loader) = loader {
        let _ = loader.send(Command::Job(job));
    }
}

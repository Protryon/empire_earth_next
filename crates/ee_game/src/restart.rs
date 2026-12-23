//! The game started again by itself, for a change that only a new start takes (the Mods page). It is asked for while
//! the game runs, and done by the program's last lines: by then the window, the ports and the single-instance name are
//! free for the new copy.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static ASKED: AtomicBool = AtomicBool::new(false);
/// The folder the program was started in: the game leaves it for its data, and the environment and the arguments may
/// name files from it.
static STARTED_IN: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn remember_start() {
    if let Ok(folder) = std::env::current_dir() {
        let _ = STARTED_IN.set(folder);
    }
}

/// Starts the game again once this one has ended.
#[cfg(not(test))]
pub(crate) fn ask() {
    ASKED.store(true, Ordering::Relaxed);
}

/// Starts the program again when that was asked for, with the same arguments and environment.
pub fn start_again() {
    if !ASKED.load(Ordering::Relaxed) {
        return;
    }
    let started = std::env::current_exe().and_then(|program| {
        let mut command = Command::new(program);
        command.args(std::env::args_os().skip(1));
        if let Some(folder) = STARTED_IN.get() {
            command.current_dir(folder);
        }
        command.spawn()
    });
    if let Err(e) = started {
        eprintln!("the game could not be started again: {e}");
    }
}

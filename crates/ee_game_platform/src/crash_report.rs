//! The player's crash report: a Rust panic, on whichever thread, leaves a text file in the game's folder. The file
//! stays on the player's machine; nothing sends it. It holds the build, the system, the panic, its thread and stack,
//! and the last lines of the game log that the game chose for it ([`note`]).
//!
//! The process ends as it would have without the report: the hook that was there before runs after this one, then the
//! panic aborts. A native fault (a bad access, a stack overflow, an abort) leaves no report, by the owner's decision
//! (2026-12-23); [`crate::fault`] still prints one for the tests' runs.

use std::fs::File;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

/// The reports kept in the folder, the new one included.
const KEPT: usize = 10;
const MAX_FRAMES: usize = 64;

struct Reports {
    folder: PathBuf,
    /// The report's first lines: the build and the system.
    header: String,
    started: SystemTime,
}

/// Whether a thread has begun the process's one report, and whether it is done.
static BEGUN: AtomicBool = AtomicBool::new(false);
static WRITTEN: AtomicBool = AtomicBool::new(false);

/// Has panics leave a report, in the first of `folders` that takes a file. Answers that folder, or None when there is
/// none (and nothing is installed). `build` names the build, such as its commit. Call it once, at the start.
pub fn install(build: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let folder = folders.iter().find(|folder| takes_a_file(folder))?.clone();
    let _ = remove_old(&folder);
    let header = format!(
        "Empire Earth crash report\n\
         This file is only on this computer. The game sends it nowhere.\n\n\
         build: {build}\n\
         system: {}, {}\n",
        system(),
        std::env::consts::ARCH
    );
    let reports = Reports { folder: folder.clone(), header, started: SystemTime::now() };
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if BEGUN.swap(true, Ordering::SeqCst) {
            wait_for_the_report();
        } else {
            let _ = reports.write(info); // a disk that fails now has nobody left to tell
            WRITTEN.store(true, Ordering::SeqCst);
        }
        previous(info);
    }));
    Some(folder)
}

/// Gives another thread's report a moment: this thread's panic would end the process under it. (A panic of the
/// reporting thread itself does not come here: a panic inside a panic hook ends the process at once.)
fn wait_for_the_report() {
    for _ in 0..300 {
        if WRITTEN.load(Ordering::SeqCst) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn takes_a_file(folder: &Path) -> bool {
    let probe = folder.join(format!("crash-probe-{}.tmp", std::process::id()));
    let made = std::fs::create_dir_all(folder).and_then(|()| File::create_new(&probe));
    made.is_ok() && std::fs::remove_file(&probe).is_ok()
}

/// The system without the machine's name, which is the player's.
fn system() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release.lines().find_map(|line| line.strip_prefix("PRETTY_NAME="));
    name.map_or(std::env::consts::OS, |name| name.trim_matches('"')).to_owned()
}

/// Whether `name` is one that [`report_name`] gives.
fn is_report(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("crash-").and_then(|n| n.strip_suffix(".txt")) else { return false };
    let mut parts = rest.split('-');
    let mut digits = |length: Option<usize>| {
        parts.next().is_some_and(|p| {
            !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && length.is_none_or(|length| p.len() == length)
        })
    };
    digits(Some(8)) && digits(Some(6)) && digits(None) && parts.next().is_none()
}

/// Makes room for a new report: of our own files, the oldest go.
fn remove_old(folder: &Path) -> std::io::Result<()> {
    let mut names: Vec<_> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_report(name))
        .collect();
    names.sort_unstable();
    for name in names.iter().rev().skip(KEPT - 1) {
        std::fs::remove_file(folder.join(name))?;
    }
    Ok(())
}

// ---- the last lines of the game log

const RECENT_BYTES: usize = 8192;
/// The last lines noted, as a ring: a panic can strike while a line is being noted, and must not wait for a lock.
static RECENT: [AtomicU8; RECENT_BYTES] = [const { AtomicU8::new(0) }; RECENT_BYTES];
/// The bytes ever noted; the next one goes to this place modulo the ring's length.
static NOTED: AtomicUsize = AtomicUsize::new(0);

/// Keeps `line` for a report's end. One thread notes lines. They are for the player to show others: no chat and no
/// names.
pub fn note(line: &str) {
    let mut at = NOTED.load(Ordering::Relaxed);
    for byte in line.bytes().chain(std::iter::once(b'\n')) {
        RECENT[at % RECENT_BYTES].store(byte, Ordering::Relaxed);
        at = at.wrapping_add(1);
    }
    NOTED.store(at, Ordering::Release);
}

fn recent() -> String {
    let end = NOTED.load(Ordering::Acquire);
    let first = end.saturating_sub(RECENT_BYTES);
    let bytes: Vec<u8> = (first..end).map(|at| RECENT[at % RECENT_BYTES].load(Ordering::Relaxed)).collect();
    let text = String::from_utf8_lossy(&bytes);
    // past the ring's length the oldest line has lost its start
    let whole = if first == 0 { &text } else { text.split_once('\n').map_or("", |(_, rest)| rest) };
    whole.to_owned()
}

// ---- the report

impl Reports {
    /// The most useful first, each part in the file before the next one is made: the stack's names take the longest.
    fn write(&self, info: &PanicHookInfo<'_>) -> std::io::Result<()> {
        let home = std::env::home_dir();
        let home = home.as_deref();
        let now = SystemTime::now();
        let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut file = File::create_new(self.folder.join(report_name(seconds, std::process::id())))?;
        let (year, month, day) = date(seconds / 86400);
        let (hour, minute, second) = time_of_day(seconds);
        let played = now.duration_since(self.started).map_or(0, |d| d.as_secs());
        let thread = std::thread::current();
        let place = info.location().map_or_else(|| "an unknown place".into(), ToString::to_string);
        let message = info.payload_as_str().unwrap_or("(a panic payload that is not text)");
        let first = format!(
            "{}time: {year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC, {played} s after the start\n\
             thread: {}\n\npanic at {}: {}\n",
            self.header,
            thread.name().unwrap_or("(no name)"),
            shorten(&place, home),
            shorten(message, home)
        );
        file.write_all(first.as_bytes())?;
        #[cfg(test)]
        tests::panic_while_writing();
        file.write_all(format!("\nthe game log's last samples:\n{}", recent()).as_bytes())?;
        let stack = crate::fault::format_backtrace(&backtrace::Backtrace::new(), MAX_FRAMES);
        file.write_all(format!("\nstack:\n{}", shorten(&stack, home)).as_bytes())
    }
}

fn report_name(seconds: u64, process: u32) -> String {
    let (year, month, day) = date(seconds / 86400);
    let (hour, minute, second) = time_of_day(seconds);
    format!("crash-{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}-{process}.txt")
}

fn time_of_day(seconds: u64) -> (u64, u64, u64) {
    (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

/// The Gregorian date `days` after 1970-01-01, counted in years that start in March, so that a leap day ends one.
fn date(days: u64) -> (u64, u64, u64) {
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    (era * 400 + year + u64::from(month <= 2), month, day)
}

/// `text` with the player's home folder as `~`: its path usually has the player's name.
fn shorten(text: &str, home: Option<&Path>) -> String {
    let Some(home) = home.and_then(Path::to_str).map(|h| h.trim_end_matches(['/', '\\'])).filter(|h| h.len() > 2)
    else {
        return text.to_owned();
    };
    let text = text.replace(home, "~");
    if cfg!(windows) {
        // the same folder in Rust's debug output of a path, and with the other slashes
        text.replace(&home.replace('\\', "\\\\"), "~").replace(&home.replace('\\', "/"), "~")
    } else {
        text
    }
}

//! Optional diagnostics local to one physics stream. A trace can see the
//! published game time and current unit, but cannot modify the generator.
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Weak};

const LIMIT: u64 = 50_000;
const UNPUBLISHED: i64 = i64::MIN;

/// Separate the published timestamp from the saved clock so a diagnostic
/// draw never needs to borrow the simulation or take the clock lock.
#[derive(Debug)]
pub struct PublishedTime(AtomicI64);

impl Default for PublishedTime {
    fn default() -> Self {
        Self(AtomicI64::new(UNPUBLISHED))
    }
}

impl PublishedTime {
    pub fn publish(&self, ms: i32) {
        self.0.store(i64::from(ms), Ordering::Release);
    }

    pub fn retire(&self) {
        self.0.store(UNPUBLISHED, Ordering::Release);
    }

    pub fn game_ms(&self) -> Option<i32> {
        i32::try_from(self.0.load(Ordering::Acquire)).ok()
    }
}

pub struct DrawTrace {
    clock: Weak<PublishedTime>,
    unit: u32,
    after_ms: i32,
    path: PathBuf,
    file: Option<File>,
    lines: u64,
}

impl DrawTrace {
    pub fn new(path: PathBuf, after_ms: i32, clock: &Arc<PublishedTime>) -> Self {
        Self { clock: Arc::downgrade(clock), unit: 0, after_ms, path, file: None, lines: 0 }
    }

    /// Return false to detach on shutdown, file creation failure or the line limit.
    #[inline(never)]
    pub(super) fn record(&mut self, seed: u32) -> bool {
        let Some(clock) = self.clock.upgrade() else { return false };
        let Some(ms) = clock.game_ms() else { return true };
        if ms <= self.after_ms {
            return true;
        }
        if self.lines >= LIMIT {
            return false;
        }
        if self.file.is_none() {
            let Ok(file) = File::create(&self.path) else { return false };
            self.file = Some(file);
        }
        self.lines += 1;
        let draw = Draw { number: self.lines, seed, ms, unit: self.unit };
        if let Some(file) = &mut self.file {
            let _ = file.write_all(draw.line(&callers()).as_bytes());
        }
        self.lines < LIMIT
    }
}

/// A sweep can span callbacks. Store its diagnostic label only on the
/// active trace and restore the enclosing label on exit, including early exits.
pub struct UnitTrace {
    trace: Arc<Mutex<DrawTrace>>,
    previous: u32,
}

impl UnitTrace {
    pub(super) fn enter(trace: Arc<Mutex<DrawTrace>>) -> Self {
        let previous = trace.lock().unwrap_or_else(|e| e.into_inner()).unit;
        Self { trace, previous }
    }

    pub fn set_unit(&self, id: u32) {
        self.trace.lock().unwrap_or_else(|e| e.into_inner()).unit = id;
    }

    #[cfg(any(test, feature = "test-rng"))]
    pub fn unit(&self) -> u32 {
        self.trace.lock().unwrap_or_else(|e| e.into_inner()).unit
    }
}

impl Drop for UnitTrace {
    fn drop(&mut self) {
        self.set_unit(self.previous);
    }
}

struct Draw {
    number: u64,
    seed: u32,
    ms: i32,
    unit: u32,
}

impl Draw {
    fn line(&self, frames: &[u64]) -> String {
        use std::fmt::Write;
        let Self { number, seed, ms, unit } = self;
        let mut line = format!("{number} {seed:08x} {ms} u={unit}");
        for frame in frames {
            write!(line, " {frame:x}").unwrap();
        }
        line.push_str(if cfg!(windows) { "\r\n" } else { "\n" });
        line
    }
}

/// EE-SIM resolves return addresses relative to the executable's load base.
/// Skip the capture and record frames. Only Windows emits addresses.
#[cfg(windows)]
#[inline(never)]
fn callers() -> Vec<u64> {
    let mut frames = Vec::with_capacity(16);
    let mut skip = 2;
    let mut base = None;
    backtrace::trace(|frame| {
        let image = *base.get_or_insert_with(|| frame.module_base_address().map(|p| p as u64));
        if skip > 0 {
            skip -= 1;
        } else if let Some(offset) = image.and_then(|start| (frame.ip() as u64).checked_sub(start)) {
            frames.push(offset);
        }
        frames.len() < 16
    });
    frames
}

#[cfg(not(windows))]
fn callers() -> Vec<u64> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_line_is_the_cs_format() {
        let first = Draw { number: 1, seed: 0xab, ms: 1500, unit: 0 };
        let last = Draw { number: LIMIT, seed: 0x1234_5678, ms: -1, unit: 77 };
        let end = if cfg!(windows) { "\r\n" } else { "\n" };
        assert_eq!(first.line(&[]), format!("1 000000ab 1500 u=0{end}"));
        assert_eq!(last.line(&[0x1a2b, 0x10]), format!("50000 12345678 -1 u=77 1a2b 10{end}"));
    }

    #[test]
    fn unpublished_clock_is_distinct_from_every_saved_timestamp() {
        let clock = PublishedTime::default();
        assert_eq!(clock.game_ms(), None);
        for ms in [i32::MIN, -1, 0, i32::MAX] {
            clock.publish(ms);
            assert_eq!(clock.game_ms(), Some(ms));
            clock.retire();
            assert_eq!(clock.game_ms(), None);
        }
    }
}

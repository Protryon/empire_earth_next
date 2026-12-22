//! EE-SIM's `EE_RNG_TRACE`: a text line per gameplay draw after a given game time.
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use ee_sim::world::random::{Draw, DrawTrace};

const LIMIT: u64 = 50_000;

/// The file is created at the first draw it records. The trace ends at the line limit, or when the file
/// cannot be created.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn open(path: PathBuf, after_ms: i32) -> DrawTrace {
    let mut trace = Trace { after_ms, path, file: None, lines: 0 };
    Box::new(move |draw| trace.record(draw))
}

struct Trace {
    after_ms: i32,
    path: PathBuf,
    file: Option<File>,
    lines: u64,
}

impl Trace {
    #[inline(never)]
    fn record(&mut self, draw: Draw) -> bool {
        if draw.game_ms <= self.after_ms {
            return true;
        }
        if self.file.is_none() {
            let Ok(file) = File::create(&self.path) else { return false };
            self.file = Some(file);
        }
        self.lines += 1;
        if let Some(file) = &mut self.file {
            let _ = file.write_all(line(self.lines, draw, &callers()).as_bytes());
        }
        self.lines < LIMIT
    }
}

fn line(number: u64, draw: Draw, frames: &[u64]) -> String {
    use std::fmt::Write;
    let Draw { seed, game_ms, unit } = draw;
    let mut line = format!("{number} {seed:08x} {game_ms} u={unit}");
    for frame in frames {
        write!(line, " {frame:x}").unwrap();
    }
    line.push_str(if cfg!(windows) { "\r\n" } else { "\n" });
    line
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
        let end = if cfg!(windows) { "\r\n" } else { "\n" };
        let first = line(1, Draw { seed: 0xab, game_ms: 1500, unit: 0 }, &[]);
        let last = line(LIMIT, Draw { seed: 0x1234_5678, game_ms: -1, unit: 77 }, &[0x1a2b, 0x10]);
        assert_eq!(first, format!("1 000000ab 1500 u=0{end}"));
        assert_eq!(last, format!("50000 12345678 -1 u=77 1a2b 10{end}"));
    }

    #[test]
    fn rng_trace_records_the_settings() {
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let path = std::env::temp_dir().join(format!("ee-rng-trace-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut world = ee_sim::World::new();
        let mut other = ee_sim::World::new();
        world.trace_draws(Some(open(path.clone(), 600)));
        world.publish_clock();
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 600, ..Default::default() });
        world.draw();
        assert!(!path.exists());
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 601, ..Default::default() });
        other.draw();
        assert!(!path.exists());
        world.draw();
        let recorded_seed = world.gameplay_seed();
        world.retire_clock();
        world.draw();
        world.trace_draws(None);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with(&format!("1 {recorded_seed:08x} 601 u=0")));
    }

    #[test]
    fn the_trace_ends_at_its_limit_or_without_a_file() {
        let draw = Draw { seed: 1, game_ms: 1, unit: 0 };
        let missing = std::env::temp_dir().join("ee-no-such-folder").join("trace.txt");
        assert!(!open(missing, 0)(draw));
        let path = std::env::temp_dir().join(format!("ee-rng-trace-limit-{}.txt", std::process::id()));
        let mut trace = Trace { after_ms: 0, path: path.clone(), file: None, lines: LIMIT - 2 };
        assert!(trace.record(draw));
        assert!(!trace.record(draw));
        drop(trace);
        std::fs::remove_file(path).unwrap();
    }
}

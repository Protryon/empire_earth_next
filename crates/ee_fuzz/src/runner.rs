//! Runs a target over the mutator's cases in this process: catches panics, measures allocation and time, and ends the
//! process when a case never returns. Aborts (a stack overflow, a refused allocation, `verify_bytes`) cannot be
//! caught here: `examples/session.rs` runs this in a child process and reads the case's number back.

use crate::{known, mutate, Target};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What a case may allocate in all, whatever its size.
pub const BASE_ALLOCATION: usize = 16 << 20;
/// A case that takes this long is reported.
pub const SLOW: Duration = Duration::from_secs(2);
/// A case that takes this long ends the process.
pub const STUCK: Duration = Duration::from_secs(30);
/// The exit code of a process ended for [`STUCK`].
pub const STUCK_EXIT: i32 = 97;

/// The stack of the game's own thread (`ee_base::plat_winit`).
pub const STACK: usize = 16 << 20;

/// Run `work` on a thread with the game's stack: a recursion that passes here and not there, or the other way round,
/// would say little.
pub fn on_game_stack<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work).expect("a thread");
        thread.join().unwrap_or_else(|panic| panic::resume_unwind(panic))
    })
}

/// What one case did wrong; the text names the place, so equal findings have equal texts.
pub type Failure = String;

#[derive(Default)]
pub struct Report {
    pub cases: u64,
    /// Each distinct failure: how often, the first case and the shortest input seen.
    pub failures: BTreeMap<Failure, (u64, u64, Vec<u8>)>,
    /// Cases that hit an open finding, by its id.
    pub known: BTreeMap<&'static str, u64>,
}

/// What [`run`] tells its caller as it goes (a later case may end the process).
pub enum Event<'a> {
    Begin(u64),
    /// The first case of a failure.
    New {
        case: u64,
        what: &'a str,
        input: &'a [u8],
    },
}

thread_local! {
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Keep panics quiet and remember their message and place (this thread's).
pub fn install_panic_hook() {
    panic::set_hook(Box::new(|info| {
        let message = info.payload_as_str().unwrap_or("(no message)");
        let place = info.location().map_or(String::new(), |l| format!("{}:{}", l.file().replace('\\', "/"), l.line()));
        PANIC.with(|p| *p.borrow_mut() = Some(format!("panic at {place}: {message}")));
    }));
}

/// Run one input. `allocated`: all the bytes allocated so far (a counting allocator's total), or a constant.
pub fn check(target: &Target, data: &[u8], allocated: impl Fn() -> usize) -> Result<(), Failure> {
    let before = allocated();
    let started = Instant::now();
    let result = panic::catch_unwind(AssertUnwindSafe(|| (target.run)(data)));
    let (took, used) = (started.elapsed(), allocated().wrapping_sub(before));
    if result.is_err() {
        return Err(PANIC.with(|p| p.borrow_mut().take()).unwrap_or_else(|| "panic (no hook)".into()));
    }
    if used > BASE_ALLOCATION + target.base + target.growth * data.len() {
        return Err(format!("allocates out of proportion ({} MiB or more)", (used >> 20).next_power_of_two() / 2));
    }
    // a busy computer can hold up a quick input once
    if took > SLOW {
        let again = Instant::now();
        let _ = panic::catch_unwind(AssertUnwindSafe(|| (target.run)(data)));
        if again.elapsed() > SLOW {
            return Err("slow".into());
        }
    }
    Ok(())
}

/// Run `cases` of session `seed`.
pub fn run(
    target: &'static Target,
    seed: u64,
    cases: Range<u64>,
    allocated: impl Fn() -> usize,
    mut tell: impl FnMut(Event),
) -> Report {
    let seeds = (target.seeds)();
    let watch = Watch::start(target.name);
    let mut report = Report::default();
    for number in cases {
        let data = mutate::case(target, &seeds, seed, number);
        report.cases += 1;
        if let Some(id) = known::skipped(target.name, &data) {
            *report.known.entry(id).or_default() += 1;
            continue;
        }
        tell(Event::Begin(number));
        watch.case.store(number, SeqCst);
        watch.beat.fetch_add(1, SeqCst);
        let Err(what) = check(target, &data, &allocated) else { continue };
        if let Some(id) = known::panicked(target.name, &what) {
            *report.known.entry(id).or_default() += 1;
            continue;
        }
        if !report.failures.contains_key(&what) {
            tell(Event::New { case: number, what: &what, input: &data });
        }
        let entry = report.failures.entry(what).or_insert_with(|| (0, number, data.clone()));
        entry.0 += 1;
        if data.len() < entry.2.len() {
            entry.2 = data;
        }
    }
    report
}

/// Cut `data` down while it still fails with the same text.
pub fn shrink(target: &Target, data: &[u8], what: &str, allocated: impl Fn() -> usize) -> Vec<u8> {
    let fails =
        |d: &[u8]| known::skipped(target.name, d).is_none() && check(target, d, &allocated).is_err_and(|w| w == what);
    let mut best = data.to_vec();
    let mut step = best.len().div_ceil(2);
    while step > 0 {
        let mut at = 0;
        while at < best.len() {
            let mut shorter = best.clone();
            shorter.drain(at..(at + step).min(best.len()));
            if fails(&shorter) {
                best = shorter;
            } else {
                at += step;
            }
        }
        step /= 2;
    }
    for at in 0..best.len() {
        let old = std::mem::replace(&mut best[at], 0);
        if old != 0 && !fails(&best) {
            best[at] = old;
        }
    }
    best
}

/// Ends the process when no case has begun for [`STUCK`].
struct Watch {
    case: Arc<AtomicU64>,
    beat: Arc<AtomicU64>,
    done: Arc<AtomicBool>,
}

impl Watch {
    fn start(name: &'static str) -> Self {
        let watch = Watch { case: Arc::default(), beat: Arc::default(), done: Arc::default() };
        let (case, beat, done) = (watch.case.clone(), watch.beat.clone(), watch.done.clone());
        std::thread::spawn(move || {
            let (mut last, mut since) = (0, Instant::now());
            while !done.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(200));
                let now = beat.load(SeqCst);
                if now != last {
                    (last, since) = (now, Instant::now());
                } else if since.elapsed() > STUCK {
                    eprintln!("{name}: case {} does not return", case.load(SeqCst));
                    std::process::exit(STUCK_EXIT);
                }
            }
        });
        watch
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.done.store(true, SeqCst);
    }
}

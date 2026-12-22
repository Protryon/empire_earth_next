//! A longer session of one target or all (docs/progress/fuzzing.md records them):
//!
//!     cargo run -p ee_fuzz --example session -- <target | all> [cases] [seed]
//!     cargo run -p ee_fuzz --example session -- --input <target> <file>     # one input, in this process
//!     cargo run -p ee_fuzz --example session -- --corpus <dir>              # the seeds and words for cargo-fuzz
//!
//! Each target runs in a child process, which writes the number of the case it is about to run. When a case ends the
//! child (an abort, a stack overflow, a refused allocation, no return in 30 s) the parent reports it and goes on after
//! it. A case is made again from the seed and its number, so nothing else is kept.

use cap::Cap;
use ee_fuzz::runner::{self, Event};
use ee_fuzz::{find, mutate, targets::TARGETS, Target};
use std::alloc::System;
use std::fs;
use std::io::{Seek, Write};
use std::ops::Range;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Instant;

/// A child may hold this much; a larger allocation fails, which ends it unless the reader asked with `try_reserve`.
const MEMORY: usize = 1 << 30;
/// Cases that end the child before the parent gives up on a target.
const DEATHS: usize = 12;

#[global_allocator]
static ALLOCATOR: Cap<System> = Cap::new(System, MEMORY);

fn allocated() -> usize {
    ALLOCATOR.total_allocated()
}

fn child(target: &'static Target, seed: u64, cases: Range<u64>, progress: &str) {
    runner::install_panic_hook();
    let mut progress = fs::File::create(progress).expect("the progress file");
    let report = runner::run(target, seed, cases, allocated, |event| match event {
        Event::Begin(case) => {
            progress.rewind().expect("the progress file");
            progress.write_all(&case.to_le_bytes()).expect("the progress file");
        }
        Event::New { case, what, input } => {
            let small = runner::shrink(target, input, what, allocated);
            println!("  case {case}: {what}\n    input ({} bytes): {}", small.len(), small.escape_ascii());
        }
    });
    for (what, (count, ..)) in &report.failures {
        println!("  {count} times: {what}");
    }
    for (id, count) in &report.known {
        println!("  {count} cases of open finding {id}");
    }
}

/// Whether the target had no new failure.
fn session(target: &'static Target, seed: u64, cases: u64) -> bool {
    let name = target.name;
    let progress = std::env::temp_dir().join(format!("ee_fuzz-{}-{name}", std::process::id()));
    let seeds = (target.seeds)();
    let started = Instant::now();
    let (mut from, mut deaths, mut clean) = (0, 0, true);
    println!("{name}: seed {seed:#x}, cases 0..{cases}");
    while from < cases {
        let output = Command::new(std::env::current_exe().expect("this program"))
            .args(["--child", name, &seed.to_string(), &from.to_string(), &cases.to_string()])
            .arg(&progress)
            .output()
            .expect("the child starts");
        let said = String::from_utf8_lossy(&output.stdout);
        print!("{said}");
        clean &= !said.contains("times: ");
        if output.status.success() {
            break;
        }
        clean = false;
        let bytes = fs::read(&progress).unwrap_or_default();
        let Ok(case) = bytes.as_slice().try_into().map(u64::from_le_bytes) else {
            println!("  the child did not start: {}", String::from_utf8_lossy(&output.stderr));
            break;
        };
        let input = mutate::case(target, &seeds, seed, case);
        let why = String::from_utf8_lossy(&output.stderr);
        let why: Vec<&str> = why.lines().filter(|l| !l.trim().is_empty()).take(3).collect();
        println!("  case {case} ENDS THE PROCESS ({}): {}", output.status, why.join(" | "));
        println!("    input ({} bytes): {}", input.len(), input.escape_ascii());
        from = case + 1;
        deaths += 1;
        if deaths == DEATHS {
            println!("  stopped after {deaths} such cases, at case {case}");
            break;
        }
    }
    let _ = fs::remove_file(progress);
    println!("{name}: {} in {:.0} s", if clean { "clean" } else { "FAILURES" }, started.elapsed().as_secs_f64());
    clean
}

/// Each target's seeds as `<dir>/<target>/seed-<n>`, and its words as `<dir>/<target>.dict` (libFuzzer's dictionary).
fn corpus(dir: &Path) -> std::io::Result<()> {
    for target in TARGETS {
        let folder = dir.join(target.name);
        fs::create_dir_all(&folder)?;
        for (n, seed) in (target.seeds)().iter().enumerate() {
            fs::write(folder.join(format!("seed-{n}")), seed)?;
        }
        let quoted = |word: &&str| word.bytes().map(|b| format!("\\x{b:02x}")).collect::<String>();
        let words: String = target.words.iter().map(|word| format!("\"{}\"\n", quoted(word))).collect();
        fs::write(dir.join(format!("{}.dict", target.name)), words)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, default: u64| args.get(i).map_or(default, |a| a.parse().expect("a number"));
    let target = |i: usize| args.get(i).and_then(|name| find(name)).expect("a target's name");
    match args.first().map(String::as_str) {
        Some("--child") => {
            runner::on_game_stack(|| child(target(1), number(2, 0), number(3, 0)..number(4, 0), &args[5]));
        }
        Some("--input") => {
            let data = fs::read(&args[2]).expect("the input file");
            println!("{:?}", runner::on_game_stack(|| runner::check(target(1), &data, allocated)));
        }
        Some("--corpus") => corpus(Path::new(&args[1])).expect("the corpus is written"),
        Some("all") => {
            let results: Vec<bool> = TARGETS.iter().map(|t| session(t, number(2, 1), number(1, 20_000))).collect();
            return ExitCode::from(u8::from(results.contains(&false)));
        }
        Some(_) => return ExitCode::from(u8::from(!session(target(0), number(2, 1), number(1, 20_000)))),
        None => {
            println!("session <target | all> [cases] [seed]; targets:");
            TARGETS.iter().for_each(|t| println!("  {}", t.name));
        }
    }
    ExitCode::SUCCESS
}

//! Every fuzz target over a short, fixed session (docs/progress/fuzzing.md). Longer sessions: `examples/session.rs`.

use ee_fuzz::{find, runner, targets::TARGETS};
use std::sync::Mutex;

#[global_allocator]
static ALLOCATOR: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, usize::MAX);

/// The allocator's total is the process's: one session at a time.
static ONE: Mutex<()> = Mutex::new(());

const SEED: u64 = 0x5eed;
const CASES: u64 = 1500;

fn session(names: &[&str]) {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    runner::install_panic_hook();
    let mut failures = String::new();
    for name in names {
        let target = find(name).expect("a target");
        let report =
            runner::on_game_stack(|| runner::run(target, SEED, 0..CASES, || ALLOCATOR.total_allocated(), |_| ()));
        for (what, (count, case, input)) in report.failures {
            failures += &format!("{name} case {case} ({count} times): {what}\n  {}\n", input.escape_ascii());
        }
    }
    let _ = std::panic::take_hook();
    assert!(failures.is_empty(), "{failures}");
}

#[test]
fn network() {
    session(&[
        "netmsg",
        "packet_factory",
        "unit_lists",
        "commands",
        "tcp_datagrams",
        "client_receive",
        "recording",
        "discovery",
    ]);
}

#[test]
fn saved_games() {
    session(&["compression", "chunk", "archive", "save_header", "save_file", "save_start", "save_roster"]);
    session(&["save_terrain", "save_regions", "path_storage", "graph_storage", "civ_file"]);
    session(&["save_effects", "ai_blocks", "input_batches", "match_archive"]);
}

#[test]
fn data_text() {
    session(&["yaml", "csv", "numbers", "db_tables", "rules"]);
}

#[test]
fn media() {
    session(&["png", "jpeg", "gltf", "glb"]);
}

#[test]
fn lobby() {
    session(&["lobby_json", "relay_frame"]);
}

/// Every target is in one of the tests above, and in `fuzz/`.
#[test]
fn every_target_has_drivers() {
    let source = include_str!("short.rs");
    let manifest = include_str!("../../../fuzz/Cargo.toml");
    for target in TARGETS {
        assert!(source.contains(&format!("\"{}\"", target.name)), "{} has no short session", target.name);
        assert!(manifest.contains(&format!("name = \"{}\"", target.name)), "{} is not in fuzz/", target.name);
    }
}

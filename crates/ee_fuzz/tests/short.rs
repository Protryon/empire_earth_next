//! Every fuzz target over a short, fixed session (docs/progress/fuzzing.md). Longer sessions: `examples/session.rs`.

use ee_fuzz::{find, runner, targets::TARGETS};
use std::sync::Mutex;

/// What the tests may hold together. An allocation past it ends them, and spares the machine.
const MEMORY: usize = 4 << 30;

#[global_allocator]
static ALLOCATOR: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, MEMORY);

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
    session(&["netmsg", "packet_factory", "unit_lists", "commands", "tcp_datagrams", "discovery"]);
    session(&["run_messages", "run_host_messages"]);
}

#[test]
fn saved_games() {
    session(&[
        "compression",
        "chunk",
        "archive",
        "save_header",
        "save_file",
        "save_start",
        "save_roster",
        "save_player",
        "save_calamities",
        "save_scenario",
    ]);
    session(&["save_terrain", "save_regions", "path_storage", "graph_storage", "civ_file"]);
    session(&["save_effects", "ai_blocks", "input_batches", "match_archive"]);
}

#[test]
fn data_text() {
    session(&["yaml", "csv", "numbers", "db_tables", "rules"]);
}

#[test]
fn media() {
    session(&["mod_models", "mod_textures"]);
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

/// Each four bytes of a new player's record and of a calamity's in turn become a count that the file does not have the entries for.
#[test]
fn a_large_count_anywhere_in_a_saved_record() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    runner::install_panic_hook();
    let mut failures = String::new();
    for name in ["save_player", "save_calamities"] {
        let target = find(name).expect("a target");
        // (the players with units, after the two new ones, are as many cases as all of the sessions above)
        for (seed, record) in (target.seeds)().into_iter().take(2).enumerate() {
            for at in 0..record.len() - 3 {
                for count in [0x7fff_ffff_u32, 0x00ff_ffff] {
                    let mut data = record.clone();
                    data[at..at + 4].copy_from_slice(&count.to_le_bytes());
                    let result = runner::on_game_stack(|| runner::check(target, &data, || ALLOCATOR.total_allocated()));
                    if let Err(what) = result {
                        failures += &format!("{name}, record {seed}: {count:#x} at {at}: {what}\n");
                    }
                }
            }
        }
    }
    let _ = std::panic::take_hook();
    assert!(failures.is_empty(), "{failures}");
}

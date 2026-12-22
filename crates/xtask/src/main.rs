//! Repository tasks: `cargo run -p xtask -- capture-digest SEED=PATH ...` (tools/sim_capture.py's digests,
//! [`capture_digest`]), `cargo run --release -p xtask -- world-diff A.world B.world` ([`world_diff`]).

mod capture_digest;
mod world_diff;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    match refs.first().copied() {
        Some("capture-digest") => match capture_digest::run(&refs[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("xtask: {e}");
                ExitCode::FAILURE
            }
        },
        Some("world-diff") => match world_diff::run(&refs[1..]) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(e) => {
                eprintln!("xtask: {e}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("usage: xtask capture-digest SEED=PATH ... | world-diff A.world B.world");
            ExitCode::from(2)
        }
    }
}

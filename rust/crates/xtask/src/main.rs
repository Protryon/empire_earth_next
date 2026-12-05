//! Repository tasks: `cargo run -p xtask -- capture-digest SEED=PATH ...` (tools/sim_capture.py's digests,
//! [`capture_digest`]).

mod capture_digest;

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
        _ => {
            eprintln!("usage: xtask capture-digest SEED=PATH ...");
            ExitCode::from(2)
        }
    }
}

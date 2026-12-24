//! Fuzz targets for this project's own readers of untrusted files and network input
//! (docs/MODERNIZATION_PLAN.md H15; findings and recorded sessions: docs/progress/fuzzing.md).
//!
//! A target is a plain `fn(&[u8])` in [`targets`]. It must return for every input: a panic, a process abort, a hang
//! or an allocation out of proportion to the input is a finding. Where an encoder exists the target also asserts that
//! what it decoded survives another trip. Two drivers share the targets:
//! - `runner`: seeds changed by a deterministic mutator, on stable. `tests/short.rs` runs a short, fixed number of
//!   cases as an ordinary test; `examples/session.rs` runs longer sessions, each target in a child process.
//! - `fuzz/` at the repository root: a cargo-fuzz workspace of its own (Linux, nightly), one binary per target.
//!
//! Every seed is written by hand or by our own encoders ([`seeds`]); never add retail game data.

use ee_data::known;

pub mod known;
pub mod mutate;
pub mod runner;
pub mod seeds;
pub mod targets;

/// One parser under test.
pub struct Target {
    pub name: &'static str,
    /// Reads the input; returns whatever the bytes are.
    pub run: fn(&[u8]),
    /// Valid (or nearly valid) inputs to change.
    pub seeds: fn() -> Vec<Vec<u8>>,
    /// Tokens of a text format for the mutator to insert; empty for a binary format.
    pub words: &'static [&'static str],
    /// Bytes the target may allocate per input byte, beyond [`runner::BASE_ALLOCATION`].
    pub growth: usize,
    /// What a case may allocate whatever its size, on top of [`runner::BASE_ALLOCATION`].
    pub base: usize,
}

/// The target of this name.
pub fn find(name: &str) -> Option<&'static Target> {
    targets::TARGETS.iter().find(|t| t.name == name)
}

/// One input of a target, for cargo-fuzz: inputs of the open findings that end the process are left out, so that a
/// session can go past them.
pub fn run(name: &str, data: &[u8]) {
    if known::skipped(name, data).is_none() {
        (find(name).expect("a target").run)(data);
    }
}

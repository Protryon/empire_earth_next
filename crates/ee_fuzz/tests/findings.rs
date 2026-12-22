//! The open findings of docs/progress/fuzzing.md, one ignored test each; they fail until their parser is fixed:
//!
//!     cargo test -p ee_fuzz --test findings -- --ignored
//!
//! Each input runs in a child process (most of these end it), which may hold 1 GiB.

use ee_fuzz::{find, known, runner};
use std::process::Command;

#[global_allocator]
static ALLOCATOR: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, 1 << 30);

const TARGET: &str = "EE_FUZZ_TARGET";
/// The input's file.
const INPUT: &str = "EE_FUZZ_INPUT";

/// The child's part: one input, named in the environment.
#[test]
#[ignore = "run by the tests below"]
fn one_input() {
    let Ok(target) = std::env::var(TARGET) else { return };
    let input = std::fs::read(std::env::var(INPUT).expect("the input")).expect("the input's file");
    let target = find(&target).expect("a target");
    runner::install_panic_hook();
    let result = runner::on_game_stack(|| runner::check(target, &input, || ALLOCATOR.total_allocated()));
    let _ = std::panic::take_hook();
    assert_eq!(result, Ok(()));
}

/// Every input of a finding returns, within the allocation allowed.
fn harmless(id: &str) {
    let finding = known::KNOWN.iter().find(|k| k.id == id).expect("an open finding");
    let mut report = String::new();
    let target = finding.targets[0];
    let file = std::env::temp_dir().join(format!("ee_fuzz-{}-{id}", std::process::id()));
    for input in (finding.inputs)() {
        std::fs::write(&file, &input).expect("the input's file");
        let output = Command::new(std::env::current_exe().expect("this program"))
            .args(["one_input", "--exact", "--ignored", "--nocapture"])
            .env(TARGET, target)
            .env(INPUT, &file)
            .output()
            .expect("the child starts");
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).take(4).collect();
            let start = input[..input.len().min(200)].escape_ascii();
            report += &format!("{} bytes, {start} ({}):\n  {}\n", input.len(), output.status, lines.join("\n  "));
        }
    }
    let _ = std::fs::remove_file(file);
    assert!(report.is_empty(), "{id}, {target}:\n{report}");
}

macro_rules! open_findings {
    ($($test:ident = $id:literal),* $(,)?) => {
        $(
            #[test]
            #[ignore = "an open finding: docs/progress/fuzzing.md"]
            fn $test() {
                harmless($id);
            }
        )*
        const TESTED: &[&str] = &[$($id),*];
    };
}

open_findings! {
    nested_ticks = "nested-ticks",
    undefined_message_type = "undefined-message-type",
    transfer_stream_closed = "transfer-stream-closed",
    recording_size = "recording-size",
    recording_truncated = "recording-truncated",
    chunk_declared_size = "chunk-declared-size",
    archive_declared_size = "archive-declared-size",
    archive_offset_overflow = "archive-offset-overflow",
    civ_name_length = "civ-name-length",
    png_dimensions = "png-dimensions",
    gltf_declared_counts = "gltf-declared-counts",
    gltf_node_depth = "gltf-node-depth",
    gltf_index_overflow = "gltf-index-overflow",
    table_row_number = "table-row-number",
    quoted_delete = "quoted-delete",
}

/// Every open finding has its test and is in the document, and the runner recognizes its inputs.
#[test]
fn the_open_findings_are_listed() {
    let document = include_str!("../../../docs/progress/fuzzing.md");
    for finding in known::KNOWN {
        assert!(TESTED.contains(&finding.id), "{} has no test", finding.id);
        assert!(document.contains(&format!("`{}`", finding.id)), "{} is not in fuzzing.md", finding.id);
        if matches!(finding.shows, known::Shows::Skip(_)) {
            for input in (finding.inputs)() {
                assert_eq!(known::skipped(finding.targets[0], &input), Some(finding.id));
            }
        }
    }
    assert_eq!(TESTED.len(), known::KNOWN.len());
}

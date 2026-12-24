//! A panic on the process's main thread leaves a crash report, and the process ends as it does without one. A program
//! of its own (`harness = false`): the test runner gives every test another thread.

use ee_game_platform::crash_report;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn main() {
    if let Some(folder) = std::env::var_os("EE_CRASH_FOLDER") {
        if !folder.is_empty() {
            assert!(crash_report::install("commit 1234", &[PathBuf::from(folder)]).is_some());
        }
        panic!("a panic asked for");
    }
    let folder = std::env::temp_dir().join(format!("ee-main-thread-panic-{}", std::process::id()));
    let (plain, reported) = (child(Path::new("")), child(&folder));
    let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    let texts: Vec<_> = files.iter().map(|file| std::fs::read_to_string(file).unwrap()).collect();
    std::fs::remove_dir_all(&folder).unwrap();

    assert!(!reported.status.success());
    assert_eq!(reported.status, plain.status, "the report must not change how the process ends");
    for output in [plain, reported] {
        assert!(String::from_utf8_lossy(&output.stderr).contains("a panic asked for"), "{output:?}");
    }
    let [text] = &texts[..] else { panic!("not one report: {files:?}") };
    assert!(text.contains("\nthread: main\n") && text.contains(": a panic asked for\n"), "{text}");
    assert!(text.split_once("\nstack:\n").is_some_and(|(_, stack)| stack.contains("main_thread_panic")), "{text}");
    println!("a panic on the main thread leaves a report: ok");
}

fn child(folder: &Path) -> Output {
    Command::new(std::env::current_exe().unwrap()).env("EE_CRASH_FOLDER", folder).output().unwrap()
}

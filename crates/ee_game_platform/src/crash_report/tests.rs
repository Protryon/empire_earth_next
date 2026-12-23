use super::*;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Barrier;

#[test]
fn dates_and_names() {
    assert_eq!(date(0), (1970, 1, 1));
    assert_eq!(date(11_016), (2000, 2, 29));
    assert_eq!(date(20_810), (2026, 12, 23));
    assert_eq!(date(47_540), (2100, 2, 28));
    assert_eq!(date(47_541), (2100, 3, 1));
    let name = report_name(20_810 * 86400 + 11 * 3600 + 2 * 60 + 3, 4711);
    assert_eq!(name, "crash-20261223-110203-4711.txt");
    assert!(is_report(&name));
}

#[test]
fn only_our_own_old_files_go() {
    let folder = folder("old");
    let ours: Vec<_> = (0..13).map(|i| format!("crash-20261223-1100{i:02}-77.txt")).collect();
    let others = ["crash-notes.txt", "crash-20261223-110000.txt", "crash-20261223-110000-77.txt.bak", "a.log"];
    for name in ours.iter().map(String::as_str).chain(others) {
        std::fs::write(folder.join(name), "x").unwrap();
    }
    std::fs::create_dir(folder.join("crash-20200101-000000-1.txt")).unwrap();
    remove_old(&folder).unwrap();
    let mut left: Vec<_> =
        std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    let mut expected: Vec<_> = ours[4..].iter().map(String::as_str).chain(others).collect();
    expected.push("crash-20200101-000000-1.txt");
    expected.sort_unstable();
    assert_eq!(left, expected);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_home_folder_is_shortened() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\ann" } else { "/home/ann" });
    let text = format!("no file {}/x, {0}", home.display());
    assert_eq!(shorten(&text, Some(home)), "no file ~/x, ~");
    if cfg!(windows) {
        assert_eq!(shorten(r#""C:\\Users\\ann\\x" C:/Users/ann/y"#, Some(home)), r#""~\\x" ~/y"#);
    }
    assert_eq!(shorten("a/b", Some(Path::new("/"))), "a/b");
    assert_eq!(shorten("a/b", None), "a/b");
}

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ee-crash-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Set by a child whose report is to panic itself.
static PANIC_WHILE_WRITING: AtomicBool = AtomicBool::new(false);

pub(super) fn panic_while_writing() {
    assert!(!PANIC_WHILE_WRITING.load(Ordering::SeqCst), "a panic inside the report");
}

/// Not a test of its own: the process that the others below start, which panics. The game's panics abort; the tests'
/// unwind, so the child aborts itself then.
#[test]
#[ignore = "crashes; the other tests start it"]
fn panicking_child() {
    let Ok(kind) = std::env::var("EE_CRASH_CHILD") else { return };
    if let Some(folder) = std::env::var_os("EE_CRASH_FOLDER") {
        // a folder below a file can't be made: the next one is taken
        let file = std::env::current_exe().unwrap();
        let folder = PathBuf::from(folder).join("reports");
        assert_eq!(install("commit 1234", &[file.join("x"), folder.clone()]), Some(folder));
        for i in 0..2000 {
            note(&format!("EE-GAME {i} p1 sample"));
        }
    }
    let on_a_thread = |name: &str, work: fn()| std::thread::Builder::new().name(name.into()).spawn(work).unwrap();
    match kind.as_str() {
        "inside" => {
            PANIC_WHILE_WRITING.store(true, Ordering::SeqCst);
            let _ = on_a_thread("simulation", || panic!("a panic asked for")).join();
        }
        "two" => {
            static BOTH: Barrier = Barrier::new(2);
            let threads = ["simulation", "loader"].map(|name| {
                on_a_thread(name, || {
                    BOTH.wait();
                    panic!("a panic asked for")
                })
            });
            for thread in threads {
                let _ = thread.join();
            }
        }
        name => assert!(on_a_thread(name, || panic!("a panic asked for")).join().is_err()),
    }
    std::process::abort();
}

/// How a panicking process ended, the same with and without the report, and the report.
fn panicked(kind: &str) -> String {
    let folder = folder(kind);
    let run = |report: bool| -> (ExitStatus, String) {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.args(["crash_report::tests::panicking_child", "--exact", "--ignored", "--nocapture"]);
        child.env("EE_CRASH_CHILD", kind).stdout(Stdio::null()).stderr(Stdio::piped());
        if report {
            child.env("EE_CRASH_FOLDER", &folder);
        }
        let started = std::time::Instant::now();
        let output = child.output().unwrap();
        assert!(started.elapsed() < Duration::from_secs(20), "it hung");
        (output.status, String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let ((plain, plain_said), (status, said)) = (run(false), run(true));
    assert!(!status.success());
    assert_eq!(status, plain, "the report must not change how the process ends");
    // after a panic inside the report the process ends at once, with that one's message; the first is in the report
    let message = if kind == "inside" { "a panic inside the report" } else { "a panic asked for" };
    assert!(plain_said.contains("a panic asked for") && said.contains(message), "{said}");
    let reports: Vec<_> =
        std::fs::read_dir(folder.join("reports")).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(is_report(reports[0].file_name().unwrap().to_str().unwrap()));
    let report = std::fs::read_to_string(&reports[0]).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    assert!(report.starts_with("Empire Earth crash report\n"), "{report}");
    assert!(report.contains("\nbuild: commit 1234\nsystem: ") && report.contains("\npanic at "), "{report}");
    assert!(report.contains(": a panic asked for\n"), "{report}");
    report
}

fn check(report: &str, thread: &str) {
    assert!(report.contains(&format!("\nthread: {thread}\n")), "{report}");
    let (_, rest) = report.split_once("last samples:\n").expect(report);
    let (log, stack) = rest.split_once("\nstack:\n").expect(report);
    // whole lines, up to the last
    let lines: Vec<_> = log.lines().collect();
    assert!(lines.len() > 100 && lines.iter().all(|line| line.starts_with("EE-GAME 1")), "{report}");
    assert_eq!(*lines.last().unwrap(), "EE-GAME 1999 p1 sample");
    assert!(stack.contains("panicking_child"), "no names:\n{report}");
}

// (the main thread: tests/main_thread_panic.rs)

#[test]
fn a_panic_on_the_simulation_thread_leaves_a_report() {
    check(&panicked("simulation"), "simulation");
}

#[test]
fn a_panic_on_a_loader_thread_leaves_a_report() {
    check(&panicked("loader"), "loader");
}

#[test]
fn a_panic_inside_the_report_ends_the_process() {
    // what was written before it stays
    let report = panicked("inside");
    assert!(report.contains("\nthread: simulation\n") && !report.contains("\nstack:\n"), "{report}");
}

#[test]
fn two_threads_that_panic_at_once_leave_one_whole_report() {
    let report = panicked("two");
    check(&report, if report.contains("\nthread: loader\n") { "loader" } else { "simulation" });
}

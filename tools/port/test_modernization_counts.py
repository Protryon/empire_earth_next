from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from modernization_counts import LARGE, U64, counts


class ModernizationCounts(unittest.TestCase):
    def test_counts_the_same_source_patterns_as_the_survey(self):
        source = """pub(crate) static FIRST: OnceLock<Mutex<usize>> = OnceLock::new();
static OTHER: std::sync::RwLock<i32> = make();
static SEEN: AtomicU32 = AtomicU32::new(0);
std::thread_local! { static LOCAL: u32 = 0; }
pub const A: isize = 2;
const B: f32 = 0.;
struct Fields {
    mCount: i32,
}
#![deny(unsafe_code)]
unsafe { run(Key::from_u64(0).to_u64(), Id::from_raw(1)) }
"""
        self.assertEqual(counts([("app", "app/src/lib.rs", source)]), {
            "Global locks": 2, "Global atomics": 1, "Thread locals": 1, "Numeric constants": 1,
            "Unsafe mentions": 1, "Raw conversions": 3, "mFoo fields": 1, LARGE: 0,
        })

    def test_inline_tests_only_affect_the_file_size(self):
        files = [("app", "app/src/" + name, "unsafe\n" * 1501)
                 for name in ("generated/table.rs", "tests/net.rs", "log_tests.rs", "golden_old.rs")]
        files.append(("app", "app/src/a.rs", "#[cfg(test)]\nmod tests {\n" + "unsafe\n" * 1499 + "}"))
        files.append(("app", "app/src/b.rs", "\n" * 1500))
        result = counts(files)
        self.assertEqual(result[LARGE], 1)
        self.assertEqual(result["Unsafe mentions"], 0)

    def test_interface_rows_follow_their_own_file_sets(self):
        files = [
            ("app", "app/src/lib.rs", """
// fn old(p: u64) {}
fn run(op: i32, x: usize, y: i32) -> u64 { unsafe { call() } }
fn plain(i: u32) { let t: u64 = 0; }
"""),
            ("app", "app/tests/only.rs", "fn demo(kind: u64) { unsafe { call() } }"),
            ("other", "other/src/lib.rs", "fn go(a: u64, b: u64, c: u64) {}"),
        ]
        self.assertNotIn(U64, counts(files))
        result = counts(iter(files), interfaces=True)
        self.assertEqual(result["Unsafe blocks"], 1)
        self.assertEqual(result["Functions with at least three integer parameters"], 2)
        self.assertEqual(result["Numeric dispatch"], 1)
        self.assertEqual(result["C type mentions"], 0)
        self.assertEqual(result[U64], 3)

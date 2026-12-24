//! The messages of the replays. The originals counted by hand who holds a message, and the records have each count up
//! and down as an op; here a message is a value that its last holder frees. A replay takes those ops out of the
//! record and keeps both counts: what the record had freed must be gone, and at a sequence's end every message.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct Counts {
    /// The record's count, by the message's number. One that first shows as a call's argument or as an answer has one
    /// holder, as in the original.
    recorded: BTreeMap<usize, i64>,
    held: BTreeMap<usize, i64>,
}

#[derive(Default)]
pub(super) struct Record {
    lines: Mutex<VecDeque<String>>,
    counts: Mutex<Counts>,
}

/// A held message: the record's number for it.
pub(super) struct Held {
    number: usize,
    record: Arc<Record>,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `op 12 m5` (+1), `op 13 m5` (-1), the message manager's `op x0 m5` and `op x1 m5`, and the same in its own record
/// (`op 0 m5 0 0 0 = 0`).
fn hold(line: &str) -> Option<(usize, i64)> {
    let words: Vec<&str> = line.split(' ').collect();
    let (code, message) = match words[..] {
        ["op", code @ ("12" | "13" | "x0" | "x1"), message] => (code, message),
        ["op", code @ ("0" | "1"), message, "0", "0", "0", "=", "0"] => (code, message),
        _ => return None,
    };
    let number = message.strip_prefix('m')?.parse().unwrap();
    Some((number, if matches!(code, "12" | "x0" | "0") { 1 } else { -1 }))
}

impl Record {
    pub(super) fn new(lines: impl IntoIterator<Item = String>) -> Arc<Self> {
        Arc::new(Self { lines: Mutex::new(lines.into_iter().collect()), counts: Mutex::default() })
    }

    pub(super) fn set_lines(&self, lines: VecDeque<String>) {
        *lock(&self.lines) = lines;
    }

    /// The holds in front of the next line are counted.
    fn count(&self, lines: &mut VecDeque<String>) {
        while let Some((number, change)) = lines.front().and_then(|line| hold(line)) {
            let line = lines.pop_front().unwrap();
            if !line.ends_with("= 0") {
                assert_eq!(lines.pop_front().as_deref(), Some("= 0"), "nothing happens inside a hold");
            }
            *lock(&self.counts).recorded.entry(number).or_insert(1) += change;
        }
    }

    /// The next line that is no hold.
    pub(super) fn next(&self) -> Option<String> {
        let mut lines = lock(&self.lines);
        self.count(&mut lines);
        lines.pop_front()
    }

    /// Whether the next line starts so.
    pub(super) fn next_is(&self, start: &str) -> bool {
        let mut lines = lock(&self.lines);
        self.count(&mut lines);
        lines.front().is_some_and(|line| line.starts_with(start))
    }

    /// A call's argument or an answer (`m5`) as a message that the caller holds.
    pub(super) fn message(self: &Arc<Self>, token: &str) -> Held {
        let number = token.strip_prefix('m').unwrap().parse().unwrap();
        let mut counts = lock(&self.counts);
        counts.recorded.entry(number).or_insert(1);
        *counts.held.entry(number).or_default() += 1;
        Held { number, record: self.clone() }
    }

    /// The messages still held that the record had freed by now.
    pub(super) fn kept_too_long(&self) -> Vec<usize> {
        let counts = lock(&self.counts);
        counts
            .held
            .iter()
            .filter(|(number, held)| **held > 0 && counts.recorded[number] <= 0)
            .map(|(n, _)| *n)
            .collect()
    }

    /// The messages still held.
    pub(super) fn held(&self) -> Vec<usize> {
        lock(&self.counts).held.iter().filter(|(_, held)| **held > 0).map(|(number, _)| *number).collect()
    }
}

impl Clone for Held {
    fn clone(&self) -> Self {
        *lock(&self.record.counts).held.entry(self.number).or_default() += 1;
        Self { number: self.number, record: self.record.clone() }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        *lock(&self.record.counts).held.entry(self.number).or_default() -= 1;
    }
}

impl fmt::Display for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "m{}", self.number)
    }
}

#[test]
fn a_message_kept_past_its_record_is_found() {
    let record = Record::new(["op 12 m5", "= 0", "op 6 e1", "op 13 m5", "= 0", "op 13 m5", "= 0"].map(String::from));
    let first = record.message("m5");
    assert_eq!(record.next().as_deref(), Some("op 6 e1"));
    assert!(record.kept_too_long().is_empty());
    let second = first.clone();
    drop(first);
    assert_eq!(record.next(), None);
    assert_eq!((record.kept_too_long(), record.held()), (vec![5], vec![5]));
    drop(second);
    assert_eq!((record.kept_too_long(), record.held()), (vec![], vec![]));
}

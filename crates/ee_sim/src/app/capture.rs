//! Binary simulation capture. The recording belongs to the world and can span games.
//! One stream lock protects the writer and the filters for each thread. No caller may
//! perform a simulation callback or emit another record while holding that lock.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{current, ThreadId};

use crate::world::game_hooks::recording;

#[derive(Default)]
struct Filters {
    exclusive: Option<ThreadId>,
    closed: bool,
    held: bool,
    only: HashMap<ThreadId, Vec<u32>>,
}

impl Filters {
    fn keeps(&self, tag: u32, thread: ThreadId) -> bool {
        !self.closed
            && !self.held
            && self.exclusive.is_none_or(|owner| thread == owner)
            && self.only.get(&thread).is_none_or(|tags| tags.contains(&tag))
    }

    fn set_only(&mut self, thread: ThreadId, tags: &[u32]) {
        if tags.is_empty() {
            self.only.remove(&thread);
        } else {
            self.only.insert(thread, only_tags(tags));
        }
    }
}

/// A record's bytes: the tag, the payload's size, the payload (little-endian).
pub fn record_bytes(tag: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Up to four tags (the C++ interface's limit; more are dropped).
pub fn only_tags(tags: &[u32]) -> Vec<u32> {
    tags.iter().copied().take(4).collect()
}

#[derive(Default)]
pub(crate) struct Recording {
    stream: OnceLock<Option<Mutex<CaptureStream<BufWriter<File>>>>>,
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording").field("opened", &matches!(self.stream.get(), Some(Some(_)))).finish()
    }
}

impl Recording {
    fn stream(&self) -> Option<&Mutex<CaptureStream<BufWriter<File>>>> {
        self.stream
            .get_or_init(|| {
                let path = std::env::var_os("EE_SIM_CAPTURE")?;
                if path.is_empty() {
                    return None;
                }
                File::create(path).ok().map(|file| Mutex::new(CaptureStream::new(BufWriter::new(file))))
            })
            .as_ref()
    }
}

struct CaptureStream<W> {
    writer: W,
    filters: Filters,
    placement: crate::cp::place_capture::Scopes,
    decision_tables_done: bool,
    economy: crate::units::player_econ::EconCapture,
}

impl<W> CaptureStream<W> {
    fn new(writer: W) -> Self {
        Self {
            writer,
            filters: Default::default(),
            placement: Default::default(),
            decision_tables_done: false,
            economy: Default::default(),
        }
    }

    fn claim_decision_tables(&mut self) -> bool {
        !std::mem::replace(&mut self.decision_tables_done, true)
    }
}

impl Recording {
    fn with_stream<R>(&self, f: impl FnOnce(&mut CaptureStream<BufWriter<File>>) -> R) -> Option<R> {
        let mut stream = self.stream()?.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut stream))
    }

    /// Only access the scope metadata while locked. Player callbacks may
    /// emit records themselves, so run them after releasing the lock.
    pub(crate) fn with_economy<R>(
        &self,
        f: impl FnOnce(&mut crate::units::player_econ::EconCapture) -> R,
    ) -> Option<R> {
        self.with_stream(|s| f(&mut s.economy))
    }

    pub(crate) fn with_placement<R>(&self, f: impl FnOnce(&mut crate::cp::place_capture::Scopes) -> R) -> Option<R> {
        self.with_stream(|s| f(&mut s.placement))
    }

    pub(crate) fn claim_decision_tables(&self) -> bool {
        self.with_stream(CaptureStream::claim_decision_tables).unwrap_or(false)
    }

    pub(crate) fn active(&self) -> bool {
        self.stream().is_some()
    }

    pub(crate) fn keeps(&self, tag: u32) -> bool {
        self.with_stream(|s| s.filters.keeps(tag, current().id())).unwrap_or(false)
    }

    pub(crate) fn commit(&self, tag: u32, payload: &[u8]) {
        self.with_stream(|s| {
            if s.filters.keeps(tag, current().id()) {
                let _ = s.writer.write_all(&record_bytes(tag, payload));
            }
        });
    }

    pub(crate) fn flush(&self) {
        self.with_stream(|s| {
            let _ = s.writer.flush();
        });
    }
}

/// Compatibility boundary for entry points without a World parameter. Acquire
/// once before callbacks. Inactive probes never lock the stream or retain an Arc.
pub(crate) fn active_recording() -> Option<Arc<Recording>> {
    recording().filter(|owner| owner.active())
}

pub fn ee_app_capture_active() -> bool {
    active_recording().is_some()
}

pub fn ee_app_capture_only(tags: &[u32]) {
    if let Some(owner) = recording() {
        owner.with_stream(|s| s.filters.set_only(current().id(), tags));
    }
}

pub fn ee_app_capture_exclusive(on: bool) {
    if let Some(owner) = recording() {
        owner.with_stream(|s| s.filters.exclusive = on.then(|| current().id()));
    }
}

pub fn ee_app_capture_close() {
    if let Some(owner) = recording() {
        owner.with_stream(|s| s.filters.closed = true);
    }
}

pub fn ee_app_capture_hold(on: bool) {
    if let Some(owner) = recording() {
        owner.with_stream(|s| s.filters.held = on);
    }
}

pub fn ee_app_capture_keeps(tag: u32) -> bool {
    recording().is_some_and(|owner| owner.keeps(tag))
}

pub fn commit(tag: u32, payload: &[u8]) {
    if let Some(owner) = recording() {
        owner.commit(tag, payload);
    }
}

pub fn ee_app_capture_flush() {
    if let Some(owner) = recording() {
        owner.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_tables_are_emitted_once_per_recording_across_games() {
        let mut recording = CaptureStream::new(Vec::<u8>::new());
        assert!(recording.claim_decision_tables());
        assert!(!recording.claim_decision_tables());
        let mut next = CaptureStream::new(Vec::<u8>::new());
        assert!(next.claim_decision_tables());
        assert!(!recording.claim_decision_tables());
    }

    #[test]
    fn records_and_filters() {
        assert_eq!(record_bytes(0x4c424243, &[1, 2, 3]), vec![0x43, 0x42, 0x42, 0x4c, 3, 0, 0, 0, 1, 2, 3]);
        assert_eq!(record_bytes(7, &[]), vec![7, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(only_tags(&[1, 2, 3, 4, 5]), vec![1, 2, 3, 4]);
        let owner = current().id();
        let other = std::thread::spawn(|| current().id()).join().unwrap();
        let mut f = Filters::default();
        assert!(f.keeps(9, owner));
        f.set_only(owner, &[3, 9]);
        assert!(f.keeps(9, owner));
        f.set_only(owner, &[3]);
        assert!(!f.keeps(9, owner));
        assert!(f.keeps(9, other));
        f.set_only(owner, &[]);
        f.exclusive = Some(owner);
        assert!(!f.keeps(9, other));
        assert!(f.keeps(9, owner));
        f.exclusive = None;
        f.held = true;
        assert!(!f.keeps(9, owner));
        f.held = false;
        f.closed = true;
        assert!(!f.keeps(9, owner));
        assert!(Filters::default().keeps(9, owner));
    }

    #[test]
    fn recordings_belong_to_worlds_and_span_game_resets() {
        let mut a = crate::World::new();
        let b = crate::World::new();
        let original = a.recording.clone();
        assert!(!std::sync::Arc::ptr_eq(&original, &b.recording));
        a.clear();
        assert!(std::sync::Arc::ptr_eq(&original, &a.recording));
    }
}

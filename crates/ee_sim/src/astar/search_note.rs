//! TEST ONLY: the A* capture of the Rust searches (tags ASRN and ASGR; was `EEAIAStarCapture.cpp`, moved here in the
//! game's leaves round 1). A search notes every question its machine asks the goal (the event kinds below, after the
//! goal's answer) and, while the capture runs, writes one record per `Run`: the inputs, the outputs, the events' count
//! and FNV-1a 64 digest, the digest of the storage's lists, and with `EE_SIM_CAPTURE_ASTAR_EVENTS=1` the raw events.
//! Machine and view queries share a search-local note sink. Each run writes
//! to the session that provided the search or fill, even during nested runs.

use crate::app::capture::Recording;
use crate::app::capture_record::{fnv, FNV_BASIS};
use crate::astar::ffi::EeAStarNodeView;
use std::sync::Arc;

/// An event of a search, by its byte in the capture files. `View` is a question to the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum NoteKind {
    Accept = b'A',
    Cost = b'C',
    Estimate = b'E',
    GoalNode = b'G',
    SearchDone = b'S',
    MarkTile = b'M',
    GraphStart = b'o',
    GraphEstimate = b'e',
    GraphGoalNode = b'g',
    GraphEnter = b'n',
    GraphCost = b'c',
    GraphSearchDone = b's',
    View = b'V',
}

/// The records' tags ("ASRN", "ASGR").
pub(crate) const TAG_TILE_RUN: u32 = 0x4e52_5341;
pub(crate) const TAG_GRAPH_RUN: u32 = 0x5247_5341;

/// A captured run's events: the count, the digest and (`EE_SIM_CAPTURE_ASTAR_EVENTS`) the raw events.
#[derive(Debug)]
struct Events {
    hash: u64,
    count: u32,
    raw: Option<Vec<u8>>,
}

impl Events {
    fn new(keep_raw: bool) -> Self {
        Self { hash: FNV_BASIS, count: 0, raw: keep_raw.then(Vec::new) }
    }
}

/// One event's 25 bytes: the kind, then the six values as little-endian 32-bit words.
fn event_bytes(kind: NoteKind, values: [i32; 6]) -> [u8; 25] {
    let mut b = [0u8; 25];
    b[0] = kind as u8;
    for (i, v) in values.iter().enumerate() {
        b[1 + i * 4..5 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    b
}

/// The machine and its view use this same sink for the duration of a run.
/// Nested machines have their own sink and never borrow the active world.
#[derive(Default, Debug)]
pub(crate) struct Notes {
    owner: Option<Arc<Recording>>,
    runs: Vec<Events>,
    #[cfg(test)]
    entries: Vec<TestNote>,
}

#[cfg(test)]
pub(crate) type TestNote = (NoteKind, [i32; 5], i32);

impl Notes {
    pub(crate) fn new(owner: Arc<Recording>) -> Self {
        Self { owner: Some(owner), ..Self::default() }
    }

    fn record(&mut self, kind: NoteKind, values: [i32; 6]) {
        if let Some(run) = self.runs.last_mut() {
            let b = event_bytes(kind, values);
            run.hash = fnv(run.hash, &b);
            run.count = run.count.wrapping_add(1);
            if let Some(raw) = &mut run.raw {
                raw.extend_from_slice(&b);
            }
        }
    }

    pub(crate) fn answer(&mut self, kind: NoteKind, args: [i32; 5], answer: i32) -> i32 {
        let [a, b, c, d, e] = args;
        self.record(kind, [a, b, c, d, e, answer]);
        #[cfg(test)]
        self.entries.push((kind, args, answer));
        answer
    }

    pub(crate) fn flag(&mut self, kind: NoteKind, args: [i32; 5], answer: bool) -> bool {
        self.answer(kind, args, i32::from(answer)) != 0
    }

    #[cfg(test)]
    pub(crate) fn take(&mut self) -> Vec<TestNote> {
        std::mem::take(&mut self.entries)
    }
}

/// One run's record (`EEAIAStarCaptureRun`): off while the capture is off.
pub(crate) struct CaptureRun {
    owner: Option<Arc<Recording>>,
    data: Vec<u8>,
    storage_hash: u64,
}

impl CaptureRun {
    /// A queued pass can retain its borrow only when there is no writer.
    pub(super) fn quiet(notes: &Notes) -> Option<Self> {
        Self::without_writer(notes.owner.as_deref())
    }

    pub(super) fn without_writer(recording: Option<&Recording>) -> Option<Self> {
        if recording.is_some_and(Recording::active) {
            return None;
        }
        Some(Self { owner: None, data: Vec::new(), storage_hash: FNV_BASIS })
    }

    pub(crate) fn begin(notes: &mut Notes) -> CaptureRun {
        let owner = notes.owner.as_ref().filter(|o| o.active()).cloned();
        if let Some(recording) = &owner {
            notes.runs.push(Events::new(recording.astar_events()));
        }
        CaptureRun { owner, data: Vec::new(), storage_hash: FNV_BASIS }
    }
    pub(crate) fn on(&self) -> bool {
        self.owner.is_some()
    }
    pub(crate) fn bool(&mut self, v: bool) {
        self.data.push(u8::from(v));
    }
    pub(crate) fn i32(&mut self, v: i32) {
        self.data.extend_from_slice(&v.to_le_bytes());
    }
    /// `EEAIAStarCaptureRun::Node`: a node's fields into the record
    pub(crate) fn node(&mut self, n: &EeAStarNodeView) {
        Self::node_bytes(&mut self.data, n);
    }
    fn node_bytes(out: &mut Vec<u8>, n: &EeAStarNodeView) {
        for v in [n.x, n.y, n.cost as i32, n.path_cost, n.estimate] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(u8::from(n.has_parent));
        out.extend_from_slice(&n.parent_x.to_le_bytes());
        out.extend_from_slice(&n.parent_y.to_le_bytes());
    }
    /// `EEAIAStarCaptureRun::Nodes`: the count and each node's fields into the run's storage digest
    pub(crate) fn nodes(&mut self, nodes: &[EeAStarNodeView]) {
        if !self.on() {
            return;
        }
        let mut b = Vec::with_capacity(4 + nodes.len() * 25);
        b.extend_from_slice(&(nodes.len() as i32).to_le_bytes());
        for n in nodes {
            Self::node_bytes(&mut b, n);
        }
        self.storage_hash = fnv(self.storage_hash, &b);
    }
    /// Close the event stream while the search is still exclusively held.
    /// A suspended record can then be emitted without accessing the machine.
    pub(super) fn finish(&mut self, notes: &mut Notes) {
        if !self.on() {
            return;
        }
        let events = notes.runs.pop().expect("capture started on these notes");
        self.data.extend_from_slice(&events.count.to_le_bytes());
        self.data.extend_from_slice(&events.hash.to_le_bytes());
        self.data.extend_from_slice(&self.storage_hash.to_le_bytes());
        if let Some(raw) = events.raw {
            self.data.extend(raw);
        }
    }

    pub(crate) fn commit_in(self, tag: u32, world: &mut crate::World) {
        if let Some(owner) = self.owner {
            owner.commit_in(tag, &self.data, world);
        }
    }
    pub(crate) fn commit(self, tag: u32) {
        if let Some(owner) = self.owner {
            owner.commit(tag, &self.data);
        }
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn event_bytes_are_the_kind_then_six_words() {
        let b = event_bytes(NoteKind::View, [1, -1, 2, 3, 4, 0x0102_0304]);
        assert_eq!(b[0], b'V');
        assert_eq!(&b[1..5], &[1, 0, 0, 0]);
        assert_eq!(&b[5..9], &[0xff; 4]);
        assert_eq!(&b[21..25], &[4, 3, 2, 1]);
    }

    #[test]
    fn notes_go_to_the_innermost_run_only() {
        let mut notes = Notes::default();
        notes.runs.push(Events::new(false));
        notes.runs.push(Events::new(true));
        notes.record(NoteKind::Accept, [1, 2, 3, 0, 0, 1]);
        let inner = notes.runs.pop().unwrap();
        let outer = notes.runs.pop().unwrap();
        assert_eq!((outer.count, outer.hash), (0, FNV_BASIS));
        assert!(outer.raw.is_none());
        assert_eq!(inner.raw.unwrap(), event_bytes(NoteKind::Accept, [1, 2, 3, 0, 0, 1]));
        assert_eq!(inner.count, 1);
        assert_eq!(inner.hash, fnv(FNV_BASIS, &event_bytes(NoteKind::Accept, [1, 2, 3, 0, 0, 1])));
        // no run: nothing is kept
        notes.record(NoteKind::Accept, [1, 2, 3, 0, 0, 1]);
        assert!(notes.runs.is_empty());
    }

    #[test]
    fn interleaved_searches_write_only_their_own_events_to_their_session() {
        use crate::app::capture::{record_bytes, tests::recorded};
        let mut inner_bytes = Vec::new();
        let outer_bytes = recorded(|outer| {
            let mut tile = Notes::new(outer.clone());
            let mut run = CaptureRun::begin(&mut tile);
            inner_bytes = crate::app::capture::tests::recorded_as("graph", |owner| {
                owner.set_astar_events(true);
                let mut graph = Notes::new(owner.clone());
                let mut nested = CaptureRun::begin(&mut graph);
                graph.answer(NoteKind::GraphCost, [3; 5], 1);
                nested.finish(&mut graph);
                nested.commit(TAG_GRAPH_RUN);
            });
            tile.answer(NoteKind::Cost, [5; 5], 2);
            run.finish(&mut tile);
            run.commit(TAG_TILE_RUN);
        });
        let expected = |tag, keep_raw: bool, event: [u8; 25]| {
            let mut bytes = 1u32.to_le_bytes().to_vec();
            bytes.extend_from_slice(&fnv(FNV_BASIS, &event).to_le_bytes());
            bytes.extend_from_slice(&FNV_BASIS.to_le_bytes());
            if keep_raw {
                bytes.extend_from_slice(&event);
            }
            record_bytes(tag, &bytes)
        };
        assert_eq!(outer_bytes, expected(TAG_TILE_RUN, false, event_bytes(NoteKind::Cost, [5, 5, 5, 5, 5, 2])));
        assert_eq!(inner_bytes, expected(TAG_GRAPH_RUN, true, event_bytes(NoteKind::GraphCost, [3, 3, 3, 3, 3, 1])));
    }

    #[test]
    fn completed_records_can_wait_while_the_machine_starts_another_run() {
        use crate::app::capture::{record_bytes, tests::recorded};
        let bytes = recorded(|owner| {
            let mut notes = Notes::new(owner.clone());
            let mut start = CaptureRun::begin(&mut notes);
            notes.answer(NoteKind::GraphStart, [3; 5], 8);
            start.finish(&mut notes);
            let mut next = CaptureRun::begin(&mut notes);
            notes.answer(NoteKind::GraphCost, [4; 5], 9);
            start.commit(TAG_GRAPH_RUN);
            next.finish(&mut notes);
            assert!(notes.runs.is_empty());
            drop(notes);
            next.commit(TAG_GRAPH_RUN);
        });
        let expected: Vec<_> = [
            event_bytes(NoteKind::GraphStart, [3, 3, 3, 3, 3, 8]),
            event_bytes(NoteKind::GraphCost, [4, 4, 4, 4, 4, 9]),
        ]
        .into_iter()
        .flat_map(|event| {
            let mut bytes = 1u32.to_le_bytes().to_vec();
            bytes.extend_from_slice(&fnv(FNV_BASIS, &event).to_le_bytes());
            bytes.extend_from_slice(&FNV_BASIS.to_le_bytes());
            record_bytes(TAG_GRAPH_RUN, &bytes)
        })
        .collect();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn a_run_is_off_without_the_capture() {
        let mut notes = Notes::default();
        let mut run = CaptureRun::begin(&mut notes);
        assert!(!run.on());
        run.nodes(&[]);
        run.finish(&mut notes);
        run.commit(TAG_TILE_RUN);
    }
}

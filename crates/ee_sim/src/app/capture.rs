//! Binary simulation capture. The recording belongs to the world and can span games.
//! It only sends: every record, folded call and filter change goes in order to the
//! one writer its host starts ([`Writer`]), which applies the filters, folds the
//! batches and owns the file. Nothing here waits for another thread but
//! [`Recording::flush`], which hosts call before they read the file or exit, and a
//! sender whose writer is far behind.
//!
//! Prefer `world.shared.recording` while a World is borrowed (player state, decision
//! sweeps, formations and path scopes). Across host callbacks carry an active
//! recording or a bound `capture_record::Record`, never a World guard.
//!
//! Standalone worlds start with capture disabled.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, OnceLock};
use std::thread::{current, ThreadId};

/// A consistency check failed. The caller decides whether to stop the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divergence {
    UnitStore,
    GroupCommand,
}

/// A trace with a missing record is unusable even if the device recovers
/// before the final flush. Remember the first error until the driver checks
/// the trace, without changing how the simulation advances after a failed write.
pub struct TraceWriter<W> {
    inner: W,
    failure: Option<io::Error>,
}

impl<W> TraceWriter<W> {
    pub fn new(inner: W) -> Self {
        Self { inner, failure: None }
    }

    fn check<T>(&mut self, result: io::Result<T>) -> io::Result<T> {
        if let Err(err) = &result {
            if self.failure.is_none() && err.kind() != io::ErrorKind::Interrupted {
                self.failure = Some(io::Error::new(err.kind(), err.to_string()));
            }
        }
        result
    }
}

impl<W: Write> Write for TraceWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let result = self.inner.write(bytes);
        self.check(result)
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        let result = self.inner.write_all(bytes);
        self.check(result)
    }

    fn flush(&mut self) -> io::Result<()> {
        let result = self.inner.flush();
        if let Some(err) = &self.failure {
            return Err(io::Error::new(err.kind(), err.to_string()));
        }
        self.check(result)
    }
}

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

/// What to capture after the area manager finishes its passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaTick {
    Inactive,
    WithTemplates,
    EffectsOnly,
}

#[cfg(test)]
pub(crate) trait WorldWriter: Send {
    fn write(&mut self, bytes: &[u8], world: &mut crate::World) -> io::Result<usize>;
}

#[derive(Default)]
pub struct Recording {
    #[cfg(test)]
    observer: OnceLock<std::sync::Mutex<Box<dyn WorldWriter>>>,
    /// Unit tests write in place, so that a sink can look at the world mid-operation.
    #[cfg(test)]
    direct: OnceLock<std::sync::Mutex<Writer<Box<dyn Write + Send>>>>,
    pub(crate) unit_step: crate::units::physics_save::CaptureStep,
    astar_events: AtomicBool,
    pub(crate) continent_query: AtomicBool,
    decision_tables_done: AtomicBool,
    civ_manager_done: AtomicBool,
    area_templates_done: AtomicBool,
    records: OnceLock<mpsc::SyncSender<CaptureRecord>>,
}

/// The capture's open scopes, in the World whose operations they cover. Only the
/// outermost operation of a kind records. They outlive a game, as the recording does.
#[derive(Debug, Default)]
pub(crate) struct Scopes {
    pub(crate) sight: Cell<bool>,
    map_edit: bool,
    pub(crate) placement: RefCell<crate::cp::place_capture::Scopes>,
    pub(crate) economy: RefCell<crate::units::player_econ::EconCapture>,
}

impl crate::World {
    /// Runs an edit of a map -> whether it was the outermost one, which is the one a capture records.
    pub fn map_edit_scope(&mut self, edit: impl FnOnce(&mut Self)) -> bool {
        let outer = !std::mem::replace(&mut self.capture_scopes.map_edit, true);
        edit(self);
        if outer {
            self.capture_scopes.map_edit = false;
        }
        outer
    }
}

/// What a recording sends its writer. Filters go by the thread that sent the record.
pub enum CaptureRecord {
    Commit { thread: ThreadId, tag: u32, payload: Vec<u8> },
    Fold { thread: ThreadId, batch: crate::combat::capture_fold::Batch, data: Vec<u8> },
    FlushFolds(ThreadId),
    Only(ThreadId, Vec<u32>),
    Exclusive(Option<ThreadId>),
    Hold(bool),
    Close,
    Flush(mpsc::Sender<io::Result<()>>),
}

/// Records a writer may fall behind before the simulation waits for it.
const BACKLOG: usize = 1 << 16;

impl Recording {
    #[cfg(test)]
    pub(crate) fn attach_in(&self, observer: impl WorldWriter + 'static, tags: &[u32]) -> io::Result<()> {
        self.attach(io::sink(), tags)?;
        assert!(self.observer.set(std::sync::Mutex::new(Box::new(observer))).is_ok());
        Ok(())
    }
    pub(crate) fn commit_in(&self, tag: u32, payload: &[u8], _world: &mut crate::World) {
        self.commit(tag, payload);
        #[cfg(test)]
        if let Some(observer) = self.observer.get() {
            observer.lock().unwrap().write(&record_bytes(tag, payload), _world).unwrap();
        }
    }

    /// Include the individual A* queries in addition to their count and digest.
    pub fn set_astar_events(&self, enabled: bool) {
        self.astar_events.store(enabled, Ordering::Relaxed);
    }

    pub(crate) fn astar_events(&self) -> bool {
        self.astar_events.load(Ordering::Relaxed)
    }
}

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recording").field("opened", &self.active()).finish()
    }
}

impl Recording {
    /// The queue's other end, for the one writer its host starts before running the
    /// session. None once taken: nothing can redirect an existing session's records.
    pub fn connect(&self) -> Option<mpsc::Receiver<CaptureRecord>> {
        let (send, receive) = mpsc::sync_channel(BACKLOG);
        self.records.set(send).ok().map(|()| receive)
    }

    #[cfg(test)]
    pub(crate) fn attach(&self, writer: impl Write + Send + 'static, full_combat_tags: &[u32]) -> io::Result<()> {
        self.direct
            .set(std::sync::Mutex::new(Writer::new(Box::new(writer), full_combat_tags)))
            .map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, "capture already attached"))
    }

    /// Whether anything records.
    pub fn active(&self) -> bool {
        #[cfg(test)]
        if self.direct.get().is_some() {
            return true;
        }
        self.records.get().is_some()
    }

    fn send(&self, record: impl FnOnce() -> CaptureRecord) {
        #[cfg(test)]
        if let Some(direct) = self.direct.get() {
            return direct.lock().unwrap_or_else(|e| e.into_inner()).apply(record());
        }
        if let Some(records) = self.records.get() {
            // The writer only goes away with the process or this session.
            let _ = records.send(record());
        }
    }
}

/// The writing side of a recording, owned by its host's writer thread.
pub struct Writer<W> {
    output: TraceWriter<W>,
    filters: Filters,
    combat: [crate::combat::capture_fold::Folder; 6],
}

impl<W: Write> Writer<W> {
    pub fn new(output: W, full_combat_tags: &[u32]) -> Self {
        Self {
            output: TraceWriter::new(output),
            filters: Default::default(),
            combat: crate::combat::capture_fold::folders(full_combat_tags),
        }
    }

    /// Write until the recording is gone.
    pub fn run(mut self, records: mpsc::Receiver<CaptureRecord>) {
        for record in records {
            self.apply(record);
        }
        let _ = self.output.flush();
    }

    fn apply(&mut self, record: CaptureRecord) {
        let Self { output, filters, combat } = self;
        match record {
            CaptureRecord::Commit { thread, tag, payload } => {
                if filters.keeps(tag, thread) {
                    let _ = output.write_all(&record_bytes(tag, &payload));
                }
            }
            CaptureRecord::Fold { thread, batch, data } => {
                let folder = &mut combat[batch as usize];
                folder.add(&data, filters.keeps(folder.tag, thread), output);
            }
            CaptureRecord::FlushFolds(thread) => {
                for folder in combat {
                    folder.flush(filters.keeps(folder.tag, thread), output);
                }
            }
            CaptureRecord::Only(thread, tags) => filters.set_only(thread, &tags),
            CaptureRecord::Exclusive(thread) => filters.exclusive = thread,
            CaptureRecord::Hold(on) => filters.held = on,
            CaptureRecord::Close => filters.closed = true,
            CaptureRecord::Flush(done) => {
                let _ = done.send(output.flush());
            }
        }
    }
}

impl Recording {
    pub(crate) fn fold_combat(&self, batch: crate::combat::capture_fold::Batch, data: &[u8]) {
        self.send(|| CaptureRecord::Fold { thread: current().id(), batch, data: data.to_vec() });
    }

    pub fn flush_combat(&self) {
        self.send(|| CaptureRecord::FlushFolds(current().id()));
    }

    /// True once for each active recording.
    fn claim(&self, done: &AtomicBool) -> bool {
        self.active() && !done.swap(true, Ordering::Relaxed)
    }

    /// Reserve the first upgrade's manager header before its nested file loads.
    pub(crate) fn claim_civ_manager(&self) -> bool {
        self.claim(&self.civ_manager_done)
    }

    /// Reserve AETP once per recording, before any template, effect or save
    /// callbacks, which may themselves produce records.
    pub fn begin_area_tick(&self) -> AreaTick {
        if !self.active() {
            AreaTick::Inactive
        } else if self.claim(&self.area_templates_done) {
            AreaTick::WithTemplates
        } else {
            AreaTick::EffectsOnly
        }
    }

    pub(crate) fn claim_decision_tables(&self) -> bool {
        self.claim(&self.decision_tables_done)
    }

    pub fn commit(&self, tag: u32, payload: &[u8]) {
        self.send(|| CaptureRecord::Commit { thread: current().id(), tag, payload: payload.to_vec() });
    }

    /// Wait until the file has every record sent so far. The first write that failed
    /// is an error of this and every later flush. The simulation never calls this.
    pub fn flush(&self) -> io::Result<()> {
        if !self.active() {
            return Ok(());
        }
        let (done, written) = mpsc::channel();
        self.send(|| CaptureRecord::Flush(done));
        written.recv().unwrap_or_else(|_| Err(io::Error::other("the capture's writer has stopped")))
    }

    /// Keep only these tags of this thread's records; none lifts the filter.
    pub fn only(&self, tags: &[u32]) {
        self.send(|| CaptureRecord::Only(current().id(), tags.to_vec()));
    }
    pub fn exclusive(&self, on: bool) {
        self.send(|| CaptureRecord::Exclusive(on.then(|| current().id())));
    }
    pub fn close(&self) {
        self.send(|| CaptureRecord::Close);
    }
    pub fn hold(&self, on: bool) {
        self.send(|| CaptureRecord::Hold(on));
    }
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn only_the_outermost_edit_of_a_map_is_the_captures() {
        let (mut world, other) = (crate::World::new(), &mut crate::World::new());
        for _ in 0..2 {
            let mut inner = Vec::new();
            let outer = world.map_edit_scope(|world| {
                inner.extend([world.map_edit_scope(|_| ()), world.map_edit_scope(|_| ())]);
                inner.push(other.map_edit_scope(|_| ()));
            });
            assert_eq!((outer, inner), (true, vec![false, false, true]));
        }
    }

    /// Use the real writer without changing EE_SIM_CAPTURE for other threads.
    pub(crate) fn recorded(run: impl FnOnce(&Arc<Recording>)) -> Vec<u8> {
        recorded_as("main", run)
    }

    pub(crate) fn recorded_as(label: &str, run: impl FnOnce(&Arc<Recording>)) -> Vec<u8> {
        recorded_on(label, Default::default(), run)
    }

    pub(crate) fn recorded_on(label: &str, owner: Arc<Recording>, run: impl FnOnce(&Arc<Recording>)) -> Vec<u8> {
        #[derive(Clone, Default)]
        struct Memory(Arc<Mutex<Vec<u8>>>);
        impl Write for Memory {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let sink = Memory::default();
        owner.attach(sink.clone(), &[]).unwrap_or_else(|err| panic!("{label}: {err}"));
        run(&owner);
        owner.flush().unwrap();
        let mut bytes = sink.0.lock().unwrap();
        std::mem::take(&mut *bytes)
    }

    #[test]
    fn a_recovered_writer_cannot_hide_a_missing_record() {
        struct FailOnce(bool);
        impl Write for FailOnce {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if std::mem::take(&mut self.0) {
                    return Err(io::Error::other("missing record"));
                }
                Ok(bytes.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        for combat in [false, true] {
            let owner = Recording::default();
            owner.attach(FailOnce(true), &[]).unwrap();
            if combat {
                owner.fold_combat(crate::combat::capture_fold::Batch::Condition, b"first");
                owner.flush_combat();
            } else {
                owner.commit(1, b"first");
            }
            owner.commit(2, b"later");
            assert_eq!(owner.flush().unwrap_err().to_string(), "missing record");
            assert!(owner.flush().is_err());
            assert!(Recording::default().flush().is_ok());
        }
    }

    #[test]
    fn a_connected_writer_gets_every_record_in_order_and_ends_with_the_recording() {
        let owner = Recording::default();
        owner.commit(1, b"before the writer");
        let records = owner.connect().unwrap();
        assert!(owner.connect().is_none());
        let writer = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            Writer::new(&mut bytes, &[]).run(records);
            bytes
        });
        owner.commit(1, b"one");
        owner.only(&[2]);
        owner.commit(1, b"filtered");
        owner.commit(2, b"two");
        owner.flush().unwrap();
        owner.fold_combat(crate::combat::capture_fold::Batch::Condition, b"filtered");
        drop(owner);
        assert_eq!(writer.join().unwrap(), [record_bytes(1, b"one"), record_bytes(2, b"two")].concat());
    }

    #[test]
    fn interleaved_worlds_do_not_redirect_or_share_capture() {
        let a = crate::World::new();
        let b = crate::World::new();
        assert!(!a.shared.recording.active() && !b.shared.recording.active());
        let first = recorded_on("one", a.shared.recording.clone(), |one| {
            one.commit(1, b"before");
            b.shared.recording.commit(2, b"disabled");
            let second = recorded_on("two", b.shared.recording.clone(), |two| {
                one.commit(1, b"after");
                two.commit(2, b"other");
            });
            assert_eq!(second, record_bytes(2, b"other"));
        });
        assert_eq!(first, [record_bytes(1, b"before"), record_bytes(1, b"after")].concat());
    }

    #[test]
    fn staged_calamities_record_only_to_their_session_and_release_it_on_teardown() {
        use crate::world::game_hooks::SharedWorld;
        let live = SharedWorld::default();
        let staged = SharedWorld::default();
        let writer = Arc::downgrade(&staged.recording);
        let tag = u32::from_le_bytes(*b"CALK");
        let live_bytes = recorded_on("live", live.recording.clone(), |_| {
            let staged_bytes = recorded_on("staged", staged.recording.clone(), |_| {
                staged.environment.calamities.recording.commit(tag, b"staged");
                live.environment.calamities.recording.commit(tag, b"live");
            });
            assert_eq!(staged_bytes, record_bytes(tag, b"staged"));
        });
        assert_eq!(live_bytes, record_bytes(tag, b"live"));
        drop(staged);
        assert!(writer.upgrade().is_none());
    }

    #[test]
    fn records_keep_their_session_and_apply_filters_at_commit() {
        use crate::app::capture_record::Record;
        let bytes = recorded(move |owner| {
            let mut outer = Record::for_recording(1, owner.clone());
            outer.u32(7);
            // A nested callback writes first. Holding a record cannot lock the stream.
            owner.commit(2, b"inner");
            outer.commit();
            owner.only(&[2]);
            outer.commit();
            std::thread::scope(|scope| {
                scope.spawn(|| outer.commit());
            });
        });
        let outer = record_bytes(1, &7u32.to_le_bytes());
        assert_eq!(bytes, [record_bytes(2, b"inner"), outer.clone(), outer].concat());
    }

    #[test]
    fn damage_rows_and_effect_points_replay_from_their_supplied_recording() {
        use crate::combat::{
            capture::{records, replay, tag},
            captured::effect_weapon_point,
            damage_table::prepare_damage_tables,
            geometry::{EeCombatWeaponIn, WeaponPointKind},
            DAMAGE_COLUMNS,
        };
        let bytes = recorded(|owner| {
            let rows = [[7; DAMAGE_COLUMNS], [23; DAMAGE_COLUMNS]];
            prepare_damage_tables(owner, &rows, 0.01, 0.75, 1.25);
            let input = EeCombatWeaponIn {
                kind: WeaponPointKind::TagPoint,
                list_present: 1,
                chain: 1,
                scale: 2.,
                point: [3., 1., 4.],
                ..Default::default()
            };
            effect_weapon_point(owner, 3, &input, &[[1.; 16], [2.; 16]], &mut [0.; 3]);
        });
        let records = records(&bytes).unwrap();
        assert_eq!(records.iter().map(|r| r.tag).collect::<Vec<_>>(), [tag(b"CBDT"), tag(b"CBDT"), tag(b"CBEW")]);
        assert_eq!(&records[2].payload[..4], &3i32.to_le_bytes());
        for record in &records {
            assert_eq!(replay(record), Some(Ok(true)));
        }
    }

    #[test]
    fn network_decisions_use_the_supplied_session_and_respect_its_filters() {
        use crate::netmsg::decisions::{capture_decision, payload, DecisionKind};
        let tag = u32::from_le_bytes(*b"NMDC");
        let bytes = recorded(|owner| {
            capture_decision(owner, DecisionKind::CommandRuns, &[7, -2]);
            owner.only(&[1]);
            capture_decision(owner, DecisionKind::SelectionMarksLocal, &[19]);
        });
        assert_eq!(bytes, record_bytes(tag, &payload(DecisionKind::CommandRuns, &[7, -2])));
    }

    #[test]
    fn held_combat_records_never_reach_the_writer() {
        let bytes = recorded(|owner| {
            owner.hold(true);
            owner.fold_combat(crate::combat::capture_fold::Batch::Condition, b"ignored");
            owner.hold(false);
            owner.flush_combat();
        });
        assert!(bytes.is_empty());
    }

    #[test]
    fn player_tick_uses_only_the_borrowed_world() {
        use crate::app::player_capture::statistics_digest;
        use crate::ids::PlayerId;
        use crate::units::{player::PlayerQuery, player_tick::ViewedUnits};
        use crate::world::player::Player;

        let id = PlayerId::new(2).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.player_id = 2;
        player.statistics.end_time = 31;
        player.events.events = Some(Box::default());
        player.saved.resource_caps[2] = 73;
        let stats = statistics_digest(&player.stats_store, 31);
        let events = player.events.events.as_ref().unwrap().digest();
        let mut world = crate::World::new();
        let bytes = recorded_on("player", world.shared.recording.clone(), move |_| {
            world.set_player(id, player);
            let handle = world.player_handle(id);
            assert_eq!(ViewedUnits::Begin(19).read(&world, crate::ids::PlayerHandle::from_u64(handle)), (false, false));
            // A recheck after unview must not record the player a second time.
            assert_eq!(
                ViewedUnits::AfterUnview.read(&world, crate::ids::PlayerHandle::from_u64(handle)),
                (false, false)
            );
            world.clear();
            assert_eq!(ViewedUnits::Begin(20).read(&world, crate::ids::PlayerHandle::from_u64(handle)), (false, false));
        });
        assert_eq!(bytes.len(), 88);
        assert_eq!(&bytes[..4], b"PLST");
        assert_eq!(&bytes[4..8], &80u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        assert_eq!(&bytes[12..16], &19u32.to_le_bytes());
        assert_eq!(&bytes[16..24], &stats.to_le_bytes());
        assert_eq!(&bytes[24..32], &events.to_le_bytes());
        assert_eq!(&bytes[48..52], &73u32.to_le_bytes());
    }

    #[test]
    fn area_templates_are_independent_of_civilizations_and_other_streams() {
        let disabled = Recording::default();
        assert_eq!(disabled.begin_area_tick(), AreaTick::Inactive);
        for _ in 0..2 {
            let bytes = recorded(|owner| {
                assert_eq!(owner.begin_area_tick(), AreaTick::WithTemplates);
                assert!(owner.claim_civ_manager());
                owner.commit(4, b"reentry");
                assert_eq!(owner.begin_area_tick(), AreaTick::EffectsOnly);
            });
            assert_eq!(bytes, record_bytes(4, b"reentry"));
        }
    }

    #[test]
    fn civilization_header_is_claimed_once_for_each_recording() {
        for _ in 0..2 {
            let bytes = recorded(|owner| {
                assert!(owner.claim_civ_manager());
                owner.commit(7, b"nested");
                assert!(!owner.claim_civ_manager());
            });
            assert_eq!(bytes, record_bytes(7, b"nested"));
        }
    }

    #[test]
    fn decision_tables_are_emitted_once_per_recording_across_games() {
        let recording = Recording::default();
        assert!(!recording.claim_decision_tables());
        recording.attach(io::sink(), &[]).unwrap();
        assert!(recording.claim_decision_tables());
        assert!(!recording.claim_decision_tables());
        let next = Recording::default();
        next.attach(io::sink(), &[]).unwrap();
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
        let original = a.shared.recording.clone();
        assert!(!std::sync::Arc::ptr_eq(&original, &b.shared.recording));
        a.clear();
        assert!(std::sync::Arc::ptr_eq(&original, &a.shared.recording));
    }

    #[test]
    fn effect_sweep_filters_are_local_to_the_recording_and_end_after_the_sweep() {
        let tags = [*b"EFSW", *b"EFST", *b"EFMU"].map(u32::from_le_bytes);
        let other = u32::from_le_bytes(*b"NMDC");
        let disabled = Recording::default();
        disabled.only(&tags);
        disabled.exclusive(true);
        disabled.commit(tags[0], b"ignored");
        disabled.exclusive(false);
        disabled.only(&[]);
        assert!(!disabled.active());

        let bytes = recorded(|owner| {
            owner.only(&tags);
            owner.exclusive(true);
            std::thread::scope(|scope| {
                scope.spawn(|| owner.commit(tags[0], b"other thread"));
            });
            owner.commit(other, b"unrelated");
            for tag in tags {
                owner.commit(tag, b"effect");
            }
            owner.exclusive(false);
            owner.only(&[]);
            owner.commit(other, b"resumed");
            std::thread::scope(|scope| {
                scope.spawn(|| owner.commit(tags[0], b"other thread resumed"));
            });
        });
        let mut expected = tags.map(|tag| record_bytes(tag, b"effect")).concat();
        expected.extend(record_bytes(other, b"resumed"));
        expected.extend(record_bytes(tags[0], b"other thread resumed"));
        assert_eq!(bytes, expected);
    }
}

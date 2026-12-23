//! Unit goal queues, timers and live current/active goal links. Queue updates
//! release their arena borrow before running destructors and rescan after
//! each refresh. The queue codec stores goal kinds, body records and timers.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitHandle};
use crate::units::dop_records::RecordUpdate;
use crate::units::goal_obj;
use crate::units::rust_goal::GoalAction;
use crate::units::unit_queries::{UnitAddress, UnitQueries};
use ee_base::fs::ResultCode as _;

/// One goal queue: its unit's handle, its goals' objects in queue order (`None`: a null entry) and its timer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsGoalQueue {
    pub unit: Option<UnitHandle>,
    pub goals: Vec<Option<GoalId>>,
    pub timer: GoalTimer,
}

/// A queue's timer (`mStartTime`, `mTime`, `mStarted`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalTimer {
    pub start: u32,
    pub time: u32,
    pub started: bool,
}

/// A pending goal associated with one of the unit's queues.
#[derive(Clone, Copy)]
pub struct QueueEntry {
    pub index: usize,
    pub goal: Option<GoalId>,
}

/// The goal world the queue calls (goal_obj.rs; a fake in the tests).
pub trait GoalWorld {
    /// `inGoal->Clone()`: the copy's handle
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId>;
    /// `inGoal->SetOwner(inUnit)`
    fn set_owner(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    /// `delete inGoal`
    fn delete(&mut self, goal: GoalId, sim_world: &mut crate::World);
}

pub struct ScopedGoals<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

impl GoalWorld for ScopedGoals<'_> {
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId> {
        goal_obj::clone_goal_in(self.0, goal, sim_world)
    }
    fn set_owner(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        goal_obj::invoke_in(
            self.0,
            goal,
            GoalAction::SetOwner,
            crate::units::rust_goal::GoalArgs::Unit(unit),
            sim_world,
        );
    }
    fn delete(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        goal_obj::delete_goal_in(self.0, goal, sim_world);
    }
}

impl EeUnitsGoalQueue {
    /// Clears an owned/unaliased queue: every goal deleted front to back, the timer stopped.
    pub fn clear_owned(&mut self, w: &mut dyn GoalWorld, sim_world: &mut crate::World) {
        let goals = std::mem::take(&mut self.goals);
        for goal in goals.into_iter().flatten() {
            w.delete(goal, sim_world);
        }
        self.timer = GoalTimer::default();
    }

    /// Copies another queue into this owned/unaliased queue: its unit, its goals cloned last to first
    /// (the ids drawn in that order) and owned by the unit, and its timer; this queue cleared first.
    pub fn assign_from(&mut self, other: &EeUnitsGoalQueue, w: &mut dyn GoalWorld, sim_world: &mut crate::World) {
        self.unit = other.unit;
        self.clear_owned(w, sim_world);
        let n = other.goals.len();
        self.goals = vec![None; n];
        for i in (0..n).rev() {
            let src = other.goals[i];
            let copy = w.clone_goal(src, sim_world);
            self.goals[i] = copy;
            w.set_owner(copy, self.unit, sim_world);
        }
        self.timer = other.timer;
    }

    /// `mGoals.size()`.
    pub fn len(&self) -> usize {
        self.goals.len()
    }

    /// Whether the queue has no goal.
    pub fn is_empty(&self) -> bool {
        self.goals.is_empty()
    }

    /// `mGoals[index]` (None past the end; Some(None) for a null entry).
    pub fn goal(&self, index: usize) -> Option<Option<GoalId>> {
        self.goals.get(index).copied()
    }

    /// `ResetTimer()`: the timer stopped.
    pub fn reset_timer(&mut self) {
        self.timer = GoalTimer::default();
    }

    /// `GetTimeLeft()` (0x205807): the time left on the running timer, 0 when stopped.
    pub fn time_left(&self, now: u32) -> u32 {
        if self.timer.started {
            self.timer.time.wrapping_sub(now).wrapping_add(self.timer.start)
        } else {
            0
        }
    }

    /// `AddTime(inTime)` (0x205821): the timer started now the first time, then lengthened.
    pub fn add_time(&mut self, time: i32, now: u32) {
        if !self.timer.started {
            self.timer.started = true;
            self.timer.start = now;
        }
        self.timer.time = self.timer.time.wrapping_add(time as u32);
    }

    /// `Insert(inIndex, inGoal)` (0x205843): at the index (appended past the end), owned by the unit.
    pub fn insert_owned(&mut self, index: usize, goal: GoalId, w: &mut dyn GoalWorld, sim_world: &mut crate::World) {
        if index < self.goals.len() {
            self.goals.insert(index, Some(goal));
        } else {
            self.goals.push(Some(goal));
        }
        w.set_owner(Some(goal), self.unit, sim_world);
    }

    /// `PopFront()` / `PopBack()` on an owned/unaliased queue: the goal deleted, then taken off.
    pub fn pop_delete_owned(&mut self, front: bool, w: &mut dyn GoalWorld, sim_world: &mut crate::World) {
        let goal = if front { self.goals.first().copied() } else { self.goals.last().copied() };
        let Some(goal) = goal else { return };
        if let Some(goal) = goal {
            w.delete(goal, sim_world);
        }
        if front {
            self.goals.remove(0);
        } else {
            self.goals.pop();
        }
    }
}

/// A unit's current number of queues without copying the queue pointers.
pub fn queue_count(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    sim_world: &crate::World,
) -> usize {
    crate::units::rec::with_unit_in(owner, unit, |u| u.goal_queue_count(), sim_world).unwrap_or_default()
}

/// A missing queue differs from a queue whose requested entry is absent.
/// A null entry is still a real entry for change detection.
pub(super) struct QueuePosition {
    pub count: usize,
    pub goal: Option<Option<GoalId>>,
}

pub(super) fn queue_position(
    unit: impl crate::ids::UnitHandleKey,
    (queue, index): (usize, usize),
    sim_world: &crate::World,
) -> Option<QueuePosition> {
    let q = super::rec::unit_in(sim_world, unit)?.owned_goal_queue(queue)?;
    Some(QueuePosition { count: q.len(), goal: q.goal(index) })
}

pub fn with_queue_in<R>(
    world: &crate::World,
    unit: impl crate::ids::UnitHandleKey,
    index: usize,
    f: impl FnOnce(&EeUnitsGoalQueue) -> R,
) -> Option<R> {
    crate::units::rec::unit_in(world, unit)?.owned_goal_queue(index).map(f)
}

pub enum TimerUpdate {
    Restart { delay: i32 },
    Extend { delay: i32 },
}

pub fn queue_time_left(world: &crate::World, unit: &crate::world::Unit, index: usize) -> u32 {
    unit.owned_goal_queue(index).map_or(0, |q| q.time_left(world.simulation_time_ms()))
}

/// Queue edits resolve the current owner on every operation. Ownership and
/// destruction callbacks must run after the queue has been released.
pub(super) enum QueueChange {
    Insert { index: usize, at: usize, goal: Option<GoalId> },
    Empty(usize),
    Restore(usize, EeUnitsGoalQueue),
}

impl RecordUpdate<UnitHandle> for QueueChange {
    /// The owner the queue names, when the queue exists.
    type Output = Option<Option<UnitHandle>>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let index = match &self {
            Self::Insert { index, .. } | Self::Empty(index) | Self::Restore(index, _) => *index,
        };
        let queue = crate::units::rec::unit_mut_in(world, unit.raw_u64())?.owned_goal_queue_mut(index)?;
        match self {
            Self::Insert { at, goal, .. } => queue.goals.insert(at.min(queue.goals.len()), goal),
            Self::Empty(_) => {
                queue.goals.clear();
                queue.timer = GoalTimer::default();
            }
            Self::Restore(_, loaded) => *queue = loaded,
        }
        Some(queue.unit)
    }
}

/// Commands name units by saved ID. Resolve the live unit during the
/// mutation so the queue and its links always use the same generation.
pub(super) enum QueueCommand {
    Timer { index: usize, update: TimerUpdate },
    Refresh,
}

impl<U: UnitAddress> RecordUpdate<U> for QueueCommand {
    type Output = bool;
    fn apply(self, world: &mut crate::World, source: U) -> bool {
        let unit = source.handle(world);
        let Self::Timer { index, update } = self else {
            if let Some(unit) = unit {
                refresh_both_in(world, unit);
            }
            return true;
        };
        let now = world.simulation_time_ms();
        let Some(queue) = crate::units::rec::unit_mut_in(world, UnitHandle::opt_u64(unit))
            .and_then(|u| u.owned_goal_queue_mut(index))
        else {
            return false;
        };
        let delay = match update {
            TimerUpdate::Restart { delay } => {
                queue.reset_timer();
                delay
            }
            TimerUpdate::Extend { delay } => delay,
        };
        queue.add_time(delay, now);
        true
    }
}

impl goal_obj::GoalMutation for (u32, QueueCommand) {
    type Pending = bool;
    fn prepare_in(self, world: &mut crate::World) -> bool {
        let (id, command) = self;
        command.apply(world, UnitQueries::order(id).unit)
    }
}

/// EEMIncrementRallyTimer only starts or extends timers on occupied queues. One the airport does not have is skipped.
pub(crate) fn extend_rally_timer(world: &mut crate::World, airport: impl crate::ids::UnitHandleKey, index: usize) {
    let now = world.simulation_time_ms();
    let queue = world.units_mut().get_by_handle_mut(airport).and_then(|u| u.owned_goal_queue_mut(index));
    let Some(queue) = queue else { return };
    if !queue.is_empty() {
        queue.add_time(60_000, now);
    }
}

pub fn change_timer_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    index: usize,
    update: TimerUpdate,
    sim_world: &mut crate::World,
) -> bool {
    QueueCommand::Timer { index, update }.commit_in(owner, unit, sim_world)
}

/// A copied queue used to follow its push with a separate SetOwner even
/// if cloning removed the queue. Preserve that exceptional zero owner.
#[derive(Clone, Copy)]
enum Insertion {
    At(usize),
    Copied,
}

struct InsertGoal {
    index: usize,
    insertion: Insertion,
    goal: Option<GoalId>,
}

impl RecordUpdate<UnitHandle> for InsertGoal {
    type Output = Option<(Option<UnitHandle>, Option<goal_obj::GoalCall>)>;

    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let Self { index, insertion, goal } = self;
        let at = match insertion {
            Insertion::At(at) => at,
            Insertion::Copied => usize::MAX,
        };
        let owner = QueueChange::Insert { index, at, goal }.apply(world, unit);
        let owner = match insertion {
            Insertion::At(_) => owner?,
            Insertion::Copied => owner.flatten(),
        };
        Some((owner, goal_obj::GoalCall::bind_owner(world.goals_mut(), goal, owner)))
    }
}

/// An owner callback may change either queue. Refresh only after it returns.
#[cfg(not(test))]
pub(super) fn queue_and_refresh<U: super::unit_queries::UnitAddress>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: UnitQueries<U>,
    entry: QueueEntry,
    sim_world: &mut crate::World,
) {
    QueuePass::append(entry, true).run(owner, source.unit, sim_world);
}

impl InsertGoal {
    fn run_for_owner(
        self,
        world_owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        sim_world: &mut crate::World,
    ) -> bool {
        let out = self.commit_in(world_owner, unit, sim_world);
        let Some((owner, call)) = out else { return false };
        if let Some(call) = call {
            call.invoke_in(world_owner, crate::units::rust_goal::GoalArgs::Unit(owner), sim_world);
        }
        true
    }
}

#[cfg(not(test))]
pub(super) fn append_copy(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl crate::ids::UnitHandleKey,
    QueueEntry { index, goal }: QueueEntry,
    sim_world: &mut crate::World,
) {
    let Some(unit) = unit.key() else { return };
    InsertGoal { index, insertion: Insertion::Copied, goal }.run_for_owner(owner, unit, sim_world);
}

/// Inserts `goal` at `at` (appending past the end) in `unit`'s goal queue `index` and sets its owner.
pub fn add_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl crate::ids::UnitHandleKey,
    QueueEntry { index, goal }: QueueEntry,
    at: usize,
    sim_world: &mut crate::World,
) {
    let Some(unit) = unit.key() else { return };
    InsertGoal { index, insertion: Insertion::At(at), goal }.run_for_owner(owner, unit, sim_world);
}

/// Only append empty queues here. Shrinking detaches queues one at a time
/// in QueueCleanup so destructors can safely reenter the world.
pub fn grow_unit_goal_queues(u: &mut crate::world::unit::Unit, new_len: usize) {
    let unit = u.key();
    for _ in u.goal_queue_count()..new_len {
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit, ..Default::default() }));
    }
}

/// The initial length is fixed. A destructor can replace a later slot,
/// so retain only the cursor and re-read each goal from the live queue.
struct ClearPass {
    index: usize,
    slots: std::ops::Range<usize>,
}

impl ClearPass {
    fn advance(&mut self, world: &mut crate::World, unit: UnitHandle) -> Option<goal_obj::PendingDelete> {
        for slot in self.slots.by_ref() {
            let queue = world.units().get_by_handle(unit)?.owned_goal_queue(self.index)?;
            let Some(goal) = queue.goal(slot) else { break };
            if let Some(delete) = goal.and_then(|goal| goal_obj::PendingDelete::prepare(world, goal)) {
                return Some(delete);
            }
        }
        QueueChange::Empty(self.index).apply(world, unit);
        None
    }
}

/// Clear one queue without publishing new links until the caller requests it.
pub fn clear_queue_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    index: usize,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Clear).run(owner, unit, sim_world);
}

/// RepairTail has verified the trailing goal is an automatic location.
/// Use normal goal retirement before removing its slot.
pub(super) fn pop_restored_waypoint(
    world: &mut crate::World,
    unit: impl crate::ids::UnitHandleKey,
) -> Result<(), &'static str> {
    let Some(unit) = unit.key() else { return Ok(()) };
    if QueuePass::new(0, Phase::Pop(End::Back)).advance(world, unit).is_some() {
        return Err("unexpected native waypoint destructor");
    }
    Ok(())
}

/// Pops the front or back goal of goal queue `index` on `unit`.
pub(crate) fn pop_delete_queue(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    index: usize,
    front: bool,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Pop(if front { End::Front } else { End::Back })).run(owner, unit, sim_world);
}

/// `GetQueueGoals(index).size()` of a unit, when it has the queue.
pub fn queue_len(unit: impl crate::ids::UnitHandleKey, index: usize, sim_world: &crate::World) -> Option<usize> {
    queue_position(unit, (index, 0), sim_world).map(|p| p.count)
}

/// Per-command marker selection. Carriers and airports compare their last
/// orders against the latest creation time seen across the whole group.
/// Equal timestamps select the later queue. Ordinary members reset only
/// the queue index, leaving the timestamp intact.
pub struct MarkerQueue {
    pub index: u32,
    pub latest: u32,
}

impl MarkerQueue {
    pub fn last(&mut self, world: &crate::World, unit: &crate::world::Unit, scan: bool) -> (Option<GoalId>, u8) {
        if unit.rts.mObjectKind.mValue != super::kinds::EE_OBJECT_COMPLEX_UNIT {
            return (None, 0);
        }
        let back = |index: usize| unit.owned_goal_queue(index).and_then(|q| q.goals.last().copied()).flatten();
        if scan {
            for i in 0..unit.goal_queue_count() {
                let Some(goal) = back(i) else { continue };
                let created = goal_obj::goal_creation_time_in(world, goal);
                if self.latest <= created {
                    self.latest = created;
                    self.index = i as u32;
                }
            }
        }
        let goal = back(self.index as usize);
        (goal, goal_obj::goal_kind_at_in(world, goal))
    }
}

/// Queue load operations. Zero means success.
pub trait GoalQueueHost {
    fn read_u32(&mut self, value: &mut u32) -> i32;
    fn read_u8(&mut self, value: &mut u8) -> i32;
    fn read_bool(&mut self, value: &mut bool) -> i32;
    /// `CreateGoal(kind)` and its `Load`: the goal, or the failed status (its goal deleted by the host)
    fn load_goal(&mut self, kind: u8, sim_world: &mut crate::World) -> Result<GoalId, i32>;
}

/// Queue metadata and the next goal kind belong to the same arena visit.
/// Transfer the goal body after releasing that borrow.
pub(super) trait QueueWriter {
    type Entry;
    fn write_u32(&mut self, value: u32) -> i32;
    fn write_u8(&mut self, value: u8) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
    fn prepare_entry(&self, goal: Option<GoalId>) -> (u8, Self::Entry);
}

/// Hold only the current queue while its goal bodies run. A callback may
/// replace a later queue or remove the unit entirely.
pub(super) struct QueueSave {
    slots: std::ops::Range<usize>,
    goals: std::vec::IntoIter<Option<GoalId>>,
    timer: Option<GoalTimer>,
}

impl QueueSave {
    pub(super) fn new(count: usize) -> Self {
        Self { slots: 0..count, goals: Vec::new().into_iter(), timer: None }
    }
    /// The first failed primitive ends this section. Its caller resumes the
    /// unit stream with that status, including the held-unit overwrite.
    pub(super) fn advance<W: QueueWriter>(
        &mut self,
        writer: &mut W,
        mut snapshot: impl FnMut(usize) -> EeUnitsGoalQueue,
    ) -> Result<Option<W::Entry>, i32> {
        fn written(code: i32) -> Result<(), i32> {
            if code == 0 {
                Ok(())
            } else {
                Err(code)
            }
        }
        loop {
            if let Some(goal) = self.goals.next() {
                let (kind, entry) = writer.prepare_entry(goal);
                written(writer.write_u8(kind))?;
                return Ok(Some(entry));
            }
            if let Some(timer) = self.timer.take() {
                written(writer.write_u32(timer.start))?;
                written(writer.write_u32(timer.time))?;
                written(writer.write_bool(timer.started))?;
            }
            let Some(index) = self.slots.next() else { return Ok(None) };
            let q = snapshot(index);
            written(writer.write_u32(q.goals.len() as u32))?;
            self.goals = q.goals.into_iter();
            self.timer = Some(q.timer);
        }
    }
}

/// `EEGoalQueueContainer::Load` (0x60588b): the queue cleared, the count, each goal's kind and record (a failed
/// kind read skips to the next turn, which ends the loop), then the timer's three fields (each read gets the field's
/// value in).
pub fn load(
    q: &mut EeUnitsGoalQueue,
    host: &mut (impl GoalQueueHost + ?Sized),
    w: &mut dyn GoalWorld,
    sim_world: &mut crate::World,
) -> i32 {
    q.clear_owned(w, sim_world);
    let mut count = 0u32;
    let mut result = host.read_u32(&mut count);
    if result != 0 {
        return result;
    }
    for _ in 0..count {
        if result != 0 {
            return result;
        }
        let mut kind = 0u8;
        result = host.read_u8(&mut kind);
        if result != 0 {
            continue;
        }
        match host.load_goal(kind, sim_world) {
            Ok(goal) => q.goals.push(Some(goal)),
            Err(status) => result = status,
        }
    }
    if result == 0 {
        let mut timer = q.timer;
        let mut start = timer.start as u32;
        result = host.read_u32(&mut start);
        timer.start = start as u32;
        if result == 0 {
            let mut time = timer.time as u32;
            result = host.read_u32(&mut time);
            timer.time = time as u32;
            if result == 0 {
                result = host.read_bool(&mut timer.started);
            }
        }
        q.timer = timer;
    }
    result
}

/// Create, load and clean up a goal from a queue file.
pub trait GoalRecords {
    /// `EEUnitGoal::CreateGoal(kind)`: an empty goal (none for an unknown kind)
    fn create(&mut self, kind: u8, sim_world: &mut crate::World) -> Option<GoalId>;
    /// `theGoal->Load(major, minor, file)`
    fn load(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32;
    /// `delete theGoal`
    fn delete(&mut self, goal: GoalId, sim_world: &mut crate::World);
}

/// `QueueLoadGoal` (the old EEGoalQueueContainer.cpp): `CreateGoal` and its `Load`, the goal kept on success and
/// deleted otherwise. An unknown kind (no goal: the original read through NULL) fails the load.
pub fn load_goal_record(records: &mut dyn GoalRecords, kind: u8, sim_world: &mut crate::World) -> Result<GoalId, i32> {
    let made = records.create(kind, sim_world).ok_or(ee_base::fs::Error::Failed.code())?;
    match records.load(made, sim_world) {
        0 => Ok(made),
        status => {
            records.delete(made, sim_world);
            Err(status)
        }
    }
}

/// The game's goal records over a file and the save's version.
struct FileRecords<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    file: ee_base::fs::FileHandle,
    version: (u32, u32),
}

impl GoalRecords for FileRecords<'_> {
    fn create(&mut self, kind: u8, sim_world: &mut crate::World) -> Option<GoalId> {
        crate::units::goal_calls::goal_create_in(self.owner, kind, sim_world)
    }
    fn load(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
        let (_, entry) = goal_obj::GoalCall::queue_entry(self.owner, goal, GoalAction::Load, sim_world);
        entry.archive_in(self.owner, self.file, self.version, sim_world)
    }
    fn delete(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        goal_obj::delete_goal_in(self.owner, goal, sim_world);
    }
}

/// The queue header and each body share one file cursor and one owner.
impl GoalQueueHost for FileRecords<'_> {
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        ee_base::fs::FsFile::read_u32(&mut self.file).store_in(value)
    }
    fn read_u8(&mut self, value: &mut u8) -> i32 {
        ee_base::fs::FsFile::read_u8(&mut self.file).store_in(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        let mut byte = u8::from(*value);
        let result = ee_base::fs::FsFile::read_u8(&mut self.file).store_in(&mut byte);
        *value = byte != 0;
        result
    }
    fn load_goal(&mut self, kind: u8, sim_world: &mut crate::World) -> Result<GoalId, i32> {
        load_goal_record(self, kind, sim_world)
    }
}

// ---- the container's entry points (file I/O and tick)

/// `EEGoalQueueContainer::Load(major, minor, file)` (`load` over the file): the status.
pub fn load_queue_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    q: &mut EeUnitsGoalQueue,
    file: ee_base::fs::FileHandle,
    version: (u32, u32),
    sim_world: &mut crate::World,
) -> i32 {
    load(q, &mut FileRecords { owner, file, version }, &mut ScopedGoals(owner), sim_world)
}

/// Use one clock sample across all queues, including those added by releases.
pub(super) fn tick(
    owner: &dyn crate::world::game_hooks::GameWorld,
    queries: &UnitQueries,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Tick).run(owner, queries.unit, sim_world);
}

// ---- the unit's goal calls (EEComplexUnit's GetQueuedGoal, RefreshGoals, RefreshActiveGoal, SetGoal,
// DropUnsuitedGoals over its queues and its mGoalState and mActiveGoal)

pub(crate) fn auto_waypoint_in(goals: &crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) -> bool {
    goals.get(goal).is_some_and(automatic_location)
}

fn automatic_location(record: &crate::world::Goal) -> bool {
    use crate::world::goal::GoalKind;
    record.kind == crate::units::location::GOAL_LOCATION
        && matches!(&record.state, GoalKind::Location(l) if l.auto_waypoint)
}

#[derive(Clone, Copy)]
enum End {
    Front,
    Back,
}

impl End {
    fn select(self, queue: &EeUnitsGoalQueue) -> Option<Option<GoalId>> {
        match self {
            Self::Front => queue.goals.first(),
            Self::Back => queue.goals.last(),
        }
        .copied()
    }

    fn pop(self, queue: &mut EeUnitsGoalQueue) {
        match self {
            Self::Front if !queue.goals.is_empty() => {
                queue.goals.remove(0);
            }
            Self::Back => {
                queue.goals.pop();
            }
            Self::Front => {} // A destructor already emptied the queue.
        }
    }
}

/// Operations are local until an external goal body must run. The next phase
/// describes what remains after it returns, without retaining arena records.
enum Phase {
    RequireQueue,
    RequireListed { complex_only: bool },
    Missing,
    Abandon(usize),
    Cancel,
    RemoveCancelled,
    Reselect,
    Clear,
    Clearing { pass: ClearPass, tick: Option<u32> },
    Tick,
    Scan(u32),
    Set { goal: Option<GoalId>, keep: bool },
    Replace(Option<GoalId>),
    Insert { goal: Option<GoalId>, end: End, refresh_missing: bool },
    ForcedMove([f32; 3]),
    Pop(End),
    Check { popped: bool },
    DropUnsuited,
    Finished { start_all: bool },
    DropFinished { start_all: bool },
    Advance { start_all: bool },
    Relink(LinkUpdate),
    Done,
}

pub(super) enum Callback {
    Abandon(goal_obj::GoalCall),
    StartOrCancel { suits: goal_obj::GoalCall, goal: Option<GoalId> },
    Delete(goal_obj::PendingDelete),
    Bind { call: goal_obj::GoalCall, owner: Option<UnitHandle> },
    Suits(goal_obj::GoalCall),
    TryStart { suits: goal_obj::GoalCall, goal: GoalId },
}

enum AfterQueue {
    Done,
    Enable,
    Flight(u32),
    Passenger { building: UnitHandle, refresh: bool, rally: Option<super::ucb_release::Rally> },
}

pub(super) struct QueuePass {
    index: usize,
    phase: Phase,
    remove: Option<End>,
    released: Option<GoalId>,
    after: AfterQueue,
}

impl QueuePass {
    fn new(index: usize, phase: Phase) -> Self {
        Self { index, phase, remove: None, released: None, after: AfterQueue::Done }
    }

    /// Host order commands refresh both goal links even if the requested
    /// slot is absent. Ordinary QueueGoal leaves the links alone on failure.
    fn append(entry: QueueEntry, refresh_missing: bool) -> Self {
        Self::new(entry.index, Phase::Insert { goal: entry.goal, end: End::Back, refresh_missing })
    }

    pub(super) fn flight(goal: GoalId) -> Self {
        Self { after: AfterQueue::Flight(0), ..Self::new(0, Phase::Set { goal: Some(goal), keep: false }) }
    }

    pub(super) fn command(&self) -> u32 {
        let AfterQueue::Flight(command) = self.after else { unreachable!("flight order") };
        command
    }

    #[cfg(not(test))]
    pub(super) fn clear_passenger(
        owner: &dyn crate::world::game_hooks::GameWorld,
        (cargo, building): (u64, u64),
        refresh: bool,
        rally: Option<super::ucb_release::Rally>,
        sim_world: &mut crate::World,
    ) -> Option<super::ucb_release::Rally> {
        if !refresh && rally.is_none() {
            return None;
        }
        let building = UnitHandle::from_u64(building)?;
        let pass = Self { after: AfterQueue::Passenger { building, refresh, rally }, ..Self::new(0, Phase::Clear) };
        let AfterQueue::Passenger { rally, .. } = pass.run(owner, cargo, sim_world).after else {
            unreachable!("passenger order")
        };
        rally
    }

    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl UnitAddress,
        sim_world: &mut crate::World,
    ) -> Self {
        self.run_for(owner, unit, sim_world).1
    }

    /// An interrupted repair keeps its old target before refreshing the goal
    /// links. Only goal callbacks need to leave the worker's edit.
    pub(super) fn begin_finished(
        world: &mut crate::World,
        unit: impl crate::ids::UnitHandleKey,
    ) -> (Self, Option<Callback>) {
        let mut pass = Self::new(0, Phase::Finished { start_all: false });
        let callback = unit.key().and_then(|unit| pass.advance(world, unit));
        (pass, callback)
    }

    pub(super) fn resume(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl crate::ids::UnitHandleKey,
        mut pending: Option<Callback>,
        sim_world: &mut crate::World,
    ) -> Self {
        let Some(unit) = unit.key() else { return self };
        while let Some(callback) = pending {
            match callback {
                Callback::Abandon(call) => {
                    call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world);
                }
                Callback::StartOrCancel { suits, goal } => {
                    if suits.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) != 0 {
                        goal_obj::invoke_in(
                            owner,
                            goal,
                            GoalAction::Start,
                            crate::units::rust_goal::GoalArgs::Unit(Some(unit)),
                            sim_world,
                        );
                    } else {
                        self.phase = Phase::Cancel;
                    }
                }
                Callback::Delete(delete) => self.released = Some(delete.release(owner, sim_world)),
                Callback::Bind { call, owner: recipient } => {
                    call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(recipient), sim_world);
                }
                Callback::Suits(call) => {
                    if call.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) == 0 {
                        self.phase = Phase::DropUnsuited;
                    }
                }
                Callback::TryStart { suits, goal } => {
                    if suits.invoke_in(owner, crate::units::rust_goal::GoalArgs::Unit(Some(unit)), sim_world) != 0 {
                        // Suits can change the goal body. Resolve Start only now.
                        goal_obj::invoke_in(
                            owner,
                            goal,
                            GoalAction::Start,
                            crate::units::rust_goal::GoalArgs::Unit(Some(unit)),
                            sim_world,
                        );
                    }
                }
            }
            pending = (&mut self).commit_in(owner, unit, sim_world);
        }
        self
    }
}

/// An impact replaces the projectile's order. A defender keeps its
/// previous order behind the response, including a pursuit to a location.
pub(crate) enum CombatOrder {
    Cast { target: Option<UnitHandle>, tile: [i32; 2], technology: i32 },
    Launch { target: Option<UnitHandle>, point: [f32; 3] },
    Ground { point: [f32; 3], flag: bool },
    SwitchToGround { point: [f32; 3], previous: Option<GoalId> },
    Attack { target: Option<UnitHandle>, flag: bool },
    ForcedMove([f32; 3]),
    Retaliate { target: Option<UnitHandle>, location: Option<[f32; 3]> },
}

#[must_use]
pub(crate) struct PendingCombatOrder {
    unit: Option<UnitHandle>,
    goal: GoalId,
    pass: QueuePass,
    callback: Option<Callback>,
}

impl PendingCombatOrder {
    pub(super) fn install(world: &mut crate::World, unit: Option<UnitHandle>, goal: GoalId, keep: bool) -> Self {
        let mut pass = QueuePass::new(0, Phase::Set { goal: Some(goal), keep });
        let callback = unit.and_then(|unit| pass.advance(world, unit));
        Self { unit, goal, pass, callback }
    }

    pub(crate) fn needs_callback(&self) -> bool {
        self.callback.is_some()
    }

    pub(crate) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> GoalId {
        self.pass.resume(owner, self.unit, self.callback, sim_world);
        self.goal
    }
}

impl CombatOrder {
    /// Bind the new goal and start the queue transition before yielding to
    /// an old goal's destructor. A launcher may be a part of a larger unit.
    pub(crate) fn begin(self, world: &mut crate::World, unit: Option<UnitHandle>) -> PendingCombatOrder {
        use super::goal_obj::GoalSeed;
        let unit = if matches!(self, Self::Launch { .. }) { super::rec::complex_of(world, unit) } else { unit };
        let attack = |target| GoalSeed::Attack { attacker: unit, target, convert: false };
        let keep = matches!(self, Self::Retaliate { .. });
        let (seed, flag) = match self {
            Self::Cast { target, tile, technology } => {
                (GoalSeed::Cast(super::calamity::Cast::new(unit, target, tile, technology)), true)
            }
            Self::Launch { target: None, point } => (GoalSeed::Ground(point), false),
            Self::Ground { point, flag } => (GoalSeed::Ground(point), flag),
            // A location handler can retire the source goal. Sample the flag
            // from the original generation immediately before allocation.
            Self::SwitchToGround { point, previous } => {
                (GoalSeed::Ground(point), goal_obj::goal_b1c_in(world, previous))
            }
            Self::Retaliate { location: Some(location), .. } => {
                (GoalSeed::Location(super::location::EeUnitsLocationGoal { location, ..Default::default() }), false)
            }
            Self::Attack { target, flag } => (attack(target), flag),
            Self::ForcedMove(location) => (
                GoalSeed::Location(super::location::EeUnitsLocationGoal {
                    location,
                    forced_move: true,
                    ..Default::default()
                }),
                true,
            ),
            Self::Launch { target, .. } | Self::Retaliate { target, .. } => (attack(target), false),
        };
        let goal = seed.insert_in(world, flag).expect("combat goals accept absent targets");
        PendingCombatOrder::install(world, unit, goal, keep)
    }

    pub(crate) fn assign(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.commit_in(owner, unit, sim_world).finish(owner, sim_world);
    }
}

impl RecordUpdate<Option<UnitHandle>> for CombatOrder {
    type Output = PendingCombatOrder;
    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) -> Self::Output {
        self.begin(world, unit)
    }
}

/// Choose and install a worker's order in one edit. Hunting keeps the
/// previous gather goal, while mining and farming replace the front goal.
/// Only queue callbacks (including old goal destruction) suspend the edit.
pub(super) enum WorkerOrder<'a> {
    Hunt { worker: UnitHandle, goal: GoalId, resource: UnitHandle },
    Mine { search: &'a mut super::gather_world::MineSearch, resource: Option<UnitHandle> },
    Gather { worker: UnitHandle, resource: Option<UnitHandle>, storage: Option<UnitHandle> },
    ScoutFish { worker: UnitHandle, goal: GoalId },
}

impl goal_obj::GoalMutation for WorkerOrder<'_> {
    type Pending = Option<(UnitHandle, QueuePass, Option<Callback>)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::goal_obj::GoalSeed;
        let (worker, goal, keep) = match self {
            Self::Hunt { worker, goal, resource } => {
                super::uc_body::UnitEdit::PhysicsAction(0).apply_in(world, worker);
                let arg = goal_obj::goal_b1c_in(world, goal);
                let target = crate::world::UnitView::from_world_handle(world, resource).expect("a unit handle");
                if target.hit_points() <= 0
                    || super::rec::unit_and_class_in(world, worker)
                        .and_then(|(_, class)| class)
                        .is_none_or(|class| super::script::class_action(world, class, Self::HUNT_ACTION) == 0)
                {
                    return None;
                }
                let attack = GoalSeed::Attack { attacker: Some(worker), target: Some(resource), convert: false };
                (worker, attack.insert_in(world, arg)?, true)
            }
            Self::Mine { search, resource } => {
                let goal = search.try_resource(super::step::UnitStep::for_tick(world, resource))?;
                (search.worker, goal, false)
            }
            Self::Gather { worker, resource, storage } => {
                (worker, GoalSeed::Gather { resource, storage }.insert_in(world, false)?, false)
            }
            Self::ScoutFish { worker, goal } => {
                if !super::explore::can_scout_fish(world, worker, goal) {
                    return None;
                }
                (worker, GoalSeed::ScoutFish.insert_in(world, false)?, false)
            }
        };
        let mut pass = QueuePass::new(0, Phase::Set { goal: Some(goal), keep });
        let pending = pass.advance(world, worker);
        Some((worker, pass, pending))
    }
}

impl WorkerOrder<'_> {
    pub(super) const HUNT_ACTION: i32 = 0x7e0;
    pub(super) fn assign(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> bool {
        use super::goal_obj::GoalMutation;
        let Some((worker, pass, pending)) = self.commit_for(owner, sim_world) else { return false };
        pass.resume(owner, worker, pending, sim_world);
        true
    }
}

/// Resolve an order once, in the edit that begins replacing the queue.
/// A destructor can rebind the ID, but the remaining steps still belong to
/// the original handle.
impl<U: UnitAddress> goal_obj::GoalMutation for (U, &mut QueuePass) {
    type Pending = Option<(UnitHandle, Option<Callback>)>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (source, pass) = self;
        let Some(unit) = source.handle(world) else {
            pass.phase = Phase::Missing;
            return None;
        };
        Some((unit, pass.apply(world, unit)))
    }
}

#[cfg(not(test))]
pub(super) fn set_order_goal(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    goal: GoalId,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Set { goal: Some(goal), keep: false }).run_for(
        owner,
        UnitQueries::order(id).unit,
        sim_world,
    );
}

#[cfg(not(test))]
pub(super) fn clear_order_queue(
    owner: &dyn crate::world::game_hooks::GameWorld,
    id: u32,
    index: usize,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Clear).run_for(owner, UnitQueries::order(id).unit, sim_world);
}

impl QueuePass {
    pub(super) fn run_for(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: impl UnitAddress,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, Self) {
        use super::goal_obj::GoalMutation;
        let Some((unit, pending)) = (source, &mut self).commit_for(owner, sim_world) else { return (None, self) };
        (Some(unit), self.resume(owner, unit, pending, sim_world))
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(crate) enum QueueActor {
    Live(u32),
    Handle(Option<UnitHandle>),
    /// Cleanup follows the list length, including slots without an owned queue.
    Listed {
        unit: Option<UnitHandle>,
        complex_only: bool,
    },
}

impl QueuePass {
    /// Cancellation starts in the final resource edit. A released spell
    /// restores the unit only after the last goal has finished running.
    pub(super) fn begin_cancel(
        step: super::step::UnitStep<'_>,
        index: usize,
        enable: bool,
    ) -> (Option<UnitHandle>, Self, Option<Callback>) {
        let mut pass = Self::new(index, Phase::Cancel);
        if enable {
            pass.after = AfterQueue::Enable;
        }
        let unit = step.handle;
        let callback = unit.and_then(|unit| (&mut pass).apply(step.world, unit));
        (unit, pass, callback)
    }

    pub(super) fn abandon(index: usize) -> Self {
        Self::new(index, if index == 0 { Phase::Abandon(0) } else { Phase::Clear })
    }

    #[cfg(not(test))]
    pub(super) fn clear_order(
        owner: &dyn crate::world::game_hooks::GameWorld,
        id: u32,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        Self::abandon(index).run_for(owner, UnitQueries::order(id).unit, sim_world).0
    }

    #[cfg(not(test))]
    pub(super) fn clear_existing(
        owner: &dyn crate::world::game_hooks::GameWorld,
        source: QueueActor,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let (unit, pass) = match source {
            QueueActor::Live(id) => {
                Self::new(index, Phase::RequireQueue).run_for(owner, UnitQueries::order(id).unit, sim_world)
            }
            QueueActor::Handle(unit) => (unit, Self::new(index, Phase::RequireQueue).run(owner, unit, sim_world)),
            QueueActor::Listed { unit, complex_only } => {
                (unit, Self::new(index, Phase::RequireListed { complex_only }).run(owner, unit, sim_world))
            }
        };
        unit.filter(|_| !matches!(pass.phase, Phase::Missing))
    }
}

impl RecordUpdate<UnitHandle> for &mut QueuePass {
    type Output = Option<Callback>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        loop {
            if let Some(callback) = self.advance(world, unit) {
                return Some(callback);
            }
            match &mut self.after {
                AfterQueue::Done => {}
                AfterQueue::Enable => super::step::UnitStep::for_tick(world, unit).enable(0),
                AfterQueue::Flight(command) => {
                    *command = crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.command_type());
                }
                AfterQueue::Passenger { building, refresh, rally } => {
                    if std::mem::take(refresh) {
                        refresh_both_in(world, unit);
                        *rally = super::ucb_release::RallyOrder::first(world, Some(unit));
                        // A rally triggers a second main-queue clear. Let every
                        // destructor finish before sampling the exiting ID.
                        if rally.is_some() {
                            self.phase = Phase::Clear;
                            continue;
                        }
                    } else {
                        let id = world.units().get_by_handle(unit).map_or(0, |u| u.rts.mUnitID);
                        super::uc_body::UnitEdit::ExitingUnit(id as i32).apply_in(world, *building);
                    }
                }
            }
            return None;
        }
    }
}

impl QueuePass {
    fn advance(&mut self, world: &mut crate::World, unit: UnitHandle) -> Option<Callback> {
        if let Some(goal) = self.released.take() {
            goal_obj::dealloc_in(world, goal);
        }
        loop {
            let index = self.index;
            // The destructor sees the old slot. Pop the live end after it
            // returns, even when its callback has replaced that slot.
            if let Some(end) = self.remove.take() {
                if let Some(q) = world.units_mut().get_by_handle_mut(unit).and_then(|u| u.owned_goal_queue_mut(index)) {
                    end.pop(q);
                }
            }
            let queue = world.units().get_by_handle(unit).and_then(|u| u.owned_goal_queue(index));
            let front = queue.and_then(|q| q.goal(0));
            let mut remove = None;
            self.phase = match std::mem::replace(&mut self.phase, Phase::Done) {
                Phase::Done => return None,
                required @ (Phase::RequireQueue | Phase::RequireListed { .. }) => {
                    let present = match required {
                        Phase::RequireListed { complex_only } => world.units().get_by_handle(unit).is_some_and(|u| {
                            (!complex_only || u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT)
                                && index < u.goal_queue_count()
                        }),
                        _ => queue.is_some(),
                    };
                    if !present {
                        self.phase = Phase::Missing;
                        return None;
                    }
                    if index == 0 {
                        Phase::Abandon(0)
                    } else {
                        Phase::Clear
                    }
                }
                Phase::Missing => return None,
                Phase::Abandon(slot) => {
                    // Abandon can insert or remove goals. Read the next live
                    // slot after each callback before taking the clear range.
                    if let Some(goal) = queue.and_then(|q| q.goal(slot)) {
                        self.phase = Phase::Abandon(slot + 1);
                        return Some(Callback::Abandon(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Abandon,
                            world.goals().get(goal),
                        )));
                    }
                    Phase::Clear
                }
                Phase::Cancel => {
                    queue?;
                    if let Some(goal) = front {
                        self.phase = Phase::RemoveCancelled;
                        return Some(Callback::Abandon(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Abandon,
                            world.goals().get(goal),
                        )));
                    }
                    Phase::Relink(LinkUpdate::Both)
                }
                Phase::RemoveCancelled => {
                    remove = Some(End::Front);
                    Phase::Reselect
                }
                Phase::Reselect => {
                    if index == 0 {
                        use super::cu_records::{Change, Field};
                        Change::Field(Field::ClearActiveGoal).apply(world, Some(unit));
                    }
                    refresh_both_in(world, unit);
                    if let Some(goal) = front {
                        self.phase = Phase::Relink(LinkUpdate::Both);
                        let suits = goal_obj::GoalCall::from_record(goal, GoalAction::Suits, world.goals().get(goal));
                        return Some(Callback::StartOrCancel { suits, goal });
                    }
                    Phase::Relink(LinkUpdate::Both)
                }
                Phase::Clear => Phase::Clearing { pass: ClearPass { index, slots: 0..queue?.len() }, tick: None },
                Phase::Clearing { mut pass, tick } => {
                    if let Some(delete) = pass.advance(world, unit) {
                        self.phase = Phase::Clearing { pass, tick };
                        return Some(Callback::Delete(delete));
                    }
                    let now = tick?;
                    refresh_both_in(world, unit);
                    self.index += 1;
                    Phase::Scan(now)
                }
                Phase::Tick => Phase::Scan(world.simulation_time_ms()),
                Phase::Scan(now) => {
                    let q = queue?;
                    let running = q.timer.started && !q.is_empty();
                    if running && now >= q.timer.start.wrapping_add(q.timer.time) {
                        Phase::Clearing { pass: ClearPass { index, slots: 0..q.len() }, tick: Some(now) }
                    } else {
                        if running {
                            refresh_both_in(world, unit);
                        }
                        self.index += 1;
                        Phase::Scan(now)
                    }
                }
                Phase::Set { goal, keep } => {
                    queue?;
                    if let Some(old) = front {
                        if keep {
                            let action =
                                crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| u.command_type());
                            goal_obj::update_attempts(world.goals_mut(), old, 0, Some(action), false);
                            Phase::Insert { goal, end: End::Front, refresh_missing: true }
                        } else {
                            if index == 0 {
                                world.units_mut().get_by_handle_mut(unit)?.complex.mActiveGoal = None;
                            }
                            Phase::Replace(goal)
                        }
                    } else {
                        Phase::Insert { goal, end: End::Front, refresh_missing: true }
                    }
                }
                Phase::Replace(goal) => {
                    if let Some(old) = front {
                        remove = Some(End::Front);
                        if auto_waypoint_in(world.goals(), old) {
                            Phase::Replace(goal)
                        } else {
                            Phase::Insert { goal, end: End::Front, refresh_missing: true }
                        }
                    } else {
                        Phase::Insert { goal, end: End::Front, refresh_missing: true }
                    }
                }
                Phase::ForcedMove(location) => {
                    let record =
                        super::location::EeUnitsLocationGoal { location, forced_move: true, ..Default::default() };
                    let goal = goal_obj::GoalSeed::Location(record)
                        .insert_in(world, false)
                        .expect("a location needs no targets");
                    Phase::Set { goal: Some(goal), keep: false }
                }
                Phase::Insert { goal, end, refresh_missing } => {
                    let (at, change) = match end {
                        End::Front => (0, LinkUpdate::Install { goal, main: index == 0 }),
                        End::Back => (usize::MAX, LinkUpdate::Both),
                    };
                    let insert = InsertGoal { index, insertion: Insertion::At(at), goal };
                    match insert.apply(world, unit) {
                        Some((owner, Some(call))) => {
                            self.phase = Phase::Relink(change);
                            return Some(Callback::Bind { call, owner });
                        }
                        None if !refresh_missing => return None,
                        _ => Phase::Relink(change),
                    }
                }
                Phase::Pop(end) => {
                    remove = Some(end);
                    Phase::Done
                }
                Phase::Check { popped } => {
                    if !popped {
                        queue?;
                    }
                    let next = Phase::Relink(if popped { LinkUpdate::Both } else { LinkUpdate::Current });
                    if let Some(goal) = front {
                        self.phase = next;
                        return Some(Callback::Suits(goal_obj::GoalCall::from_record(
                            goal,
                            GoalAction::Suits,
                            world.goals().get(goal),
                        )));
                    }
                    next
                }
                Phase::DropUnsuited => {
                    remove = Some(End::Front);
                    Phase::Check { popped: true }
                }
                Phase::Finished { start_all } => {
                    // A linked goal can lag the queue. Test the link, then remove the front.
                    let linked = world.units().get_by_handle(unit)?.complex.mGoalState;
                    if front.is_some() && auto_waypoint_in(world.goals(), linked) {
                        Phase::DropFinished { start_all }
                    } else {
                        Phase::Relink(LinkUpdate::Both)
                    }
                }
                Phase::DropFinished { start_all } => {
                    if front.is_some() {
                        remove = Some(End::Front);
                        Phase::Advance { start_all }
                    } else {
                        Phase::Relink(LinkUpdate::Both)
                    }
                }
                Phase::Advance { start_all } => {
                    let goal = update_links_in(world, unit, LinkUpdate::Current);
                    let record = world.goals().get(goal);
                    let auto = record.is_some_and(automatic_location);
                    let next = if auto { Phase::DropFinished { start_all } } else { Phase::Relink(LinkUpdate::Both) };
                    if let Some(goal) = goal.filter(|_| start_all || !auto) {
                        self.phase = next;
                        let suits = goal_obj::GoalCall::from_record(goal, GoalAction::Suits, record);
                        return Some(Callback::TryStart { suits, goal });
                    }
                    next
                }
                Phase::Relink(change) => {
                    update_links_in(world, unit, change);
                    return None;
                }
            };
            if let Some(end) = remove {
                if let Some(goal) = with_queue_in(world, unit, index, |q| end.select(q)).flatten() {
                    self.remove = Some(end);
                    if let Some(delete) = goal.and_then(|goal| goal_obj::PendingDelete::prepare(world, goal)) {
                        return Some(Callback::Delete(delete));
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum LinkUpdate {
    Current,
    Both,
    Install { goal: Option<GoalId>, main: bool },
}

/// The queue and its location goals belong to the same world. Build the
/// two handles before taking the mutable unit, without cloning the queue.
fn update_links_in(world: &mut crate::World, unit: UnitHandle, change: LinkUpdate) -> Option<GoalId> {
    let record = crate::units::rec::unit_in(world, unit)?;
    let queue = record.owned_goal_queue(0).map_or(&[][..], |q| q.goals.as_slice());
    let first = queue.first().copied().flatten();
    // a null entry ends the search
    let active = || queue.iter().copied().find(|&g| !auto_waypoint_in(world.goals(), g)).flatten();
    let (current, active) = match change {
        LinkUpdate::Current => (Some(first), None),
        LinkUpdate::Both => (Some(first), Some(active())),
        LinkUpdate::Install { goal, main } => {
            (main.then_some(goal), (main && !auto_waypoint_in(world.goals(), goal)).then_some(goal))
        }
    };
    let u = crate::units::rec::unit_mut_in(world, unit.raw_u64()).expect("unit borrowed above");
    if matches!(change, LinkUpdate::Install { .. }) {
        u.complex.mIsFiringHigh = false;
    }
    if let Some(goal) = current {
        u.complex.mGoalState = goal;
    }
    if let Some(goal) = active {
        u.complex.mActiveGoal = goal;
    }
    first
}

pub(crate) fn refresh_both_in(world: &mut crate::World, unit: impl crate::ids::UnitHandleKey) -> Option<GoalId> {
    update_links_in(world, unit.key()?, LinkUpdate::Both)
}

#[cfg(not(test))]
pub(crate) fn refresh_both_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    sim_world: &mut crate::World,
) {
    QueueCommand::Refresh.commit_in(owner, unit, sim_world);
}

/// `GetQueuedGoal(inIndex)` in `owner`.
pub fn queued_goal_in(unit: impl crate::ids::UnitHandleKey, index: usize, sim_world: &crate::World) -> Option<GoalId> {
    queue_position(unit, (index, 0), sim_world).and_then(|p| p.goal).flatten()
}

/// Install a goal after restarting or replacing the previous order.
pub fn set_goal(
    unit: impl UnitAddress,
    goal: Option<GoalId>,
    keep: bool,
    index: usize,
    w: &mut ScopedGoals<'_>,
    sim_world: &mut crate::World,
) {
    unit_set_goal_in(w.0, unit, QueueEntry { index, goal }, keep, sim_world);
}

/// Every failed suitability check removes the head as it exists after the callback.
pub fn drop_unsuited_goals(
    unit: impl UnitAddress,
    index: usize,
    w: &mut ScopedGoals<'_>,
    sim_world: &mut crate::World,
) {
    unit_drop_unsuited_goals_in(w.0, unit, index, sim_world);
}

/// Completes ownership callbacks before the caller refreshes the live links.
pub fn append_and_set_owner_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl crate::ids::UnitHandleKey,
    QueueEntry { index, goal }: QueueEntry,
    sim_world: &mut crate::World,
) -> bool {
    let Some(unit) = unit.key() else { return false };
    InsertGoal { index, insertion: Insertion::At(usize::MAX), goal }.run_for_owner(owner, unit, sim_world)
}

/// `QueueGoal(goal, index)` in `owner`.
pub fn unit_queue_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    entry: QueueEntry,
    sim_world: &mut crate::World,
) {
    QueuePass::append(entry, false).run(owner, unit, sim_world);
}

/// Allocate the movement goal before replacing the builder's current order.
pub(super) fn force_move(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    point: [f32; 3],
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::ForcedMove(point)).run(owner, unit, sim_world);
}

/// `SetGoal(inGoal, inKeepCurrent, inIndex)` in `owner`.
pub fn unit_set_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    QueueEntry { index, goal }: QueueEntry,
    keep: bool,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Set { goal, keep }).run(owner, unit, sim_world);
}

/// `DropUnsuitedGoals(inIndex)` in `owner`.
pub fn unit_drop_unsuited_goals_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    index: usize,
    sim_world: &mut crate::World,
) {
    QueuePass::new(index, Phase::Check { popped: false }).run(owner, unit, sim_world);
}

/// `DropFinishedGoals(inStartAll)` in `owner`.
pub fn unit_drop_finished_goals_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: impl UnitAddress,
    start_all: bool,
    sim_world: &mut crate::World,
) {
    QueuePass::new(0, Phase::Finished { start_all }).run(owner, unit, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goals as numbers: a clone is the goal + 100 (numbered in order), deletes and owners logged.
    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
    }

    impl GoalWorld for Fake {
        fn clone_goal(&mut self, goal: Option<GoalId>, _sim_world: &mut crate::World) -> Option<GoalId> {
            self.log.push(format!("clone {goal}", goal = GoalId::tag(goal)));
            GoalId::tagged(GoalId::tag(goal) + 100)
        }
        fn set_owner(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
            let unit = UnitHandle::opt_u64(unit);
            self.log.push(format!("owner {goal} {unit}", goal = GoalId::tag(goal)));
        }
        fn delete(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
            self.log.push(format!("delete {goal}", goal = GoalId::tag(goal)));
        }
    }

    #[test]
    fn assigning_an_attack_goal_uses_the_queue_owner_without_changing_its_target() {
        use crate::world::GoalKind;
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(queue(77, &[])));
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let goal = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        goals.set_kind_state(
            goal,
            GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                target: crate::ids::UnitHandle::from_raw(99),
                sidestep: 11,
                ..Default::default()
            }),
        );
        let insert = |index, insertion| InsertGoal { index, insertion, goal: Some(goal) };
        let (owner, call) =
            insert(0, Insertion::Copied).apply(&mut world, UnitHandle::from_u64(unit).unwrap()).unwrap();
        assert_eq!(owner, Some(UnitHandle::fixture(77)));
        assert!(call.is_none());
        let check = |world: &crate::World, owner| {
            let Some(GoalKind::AttackUnit(a)) = world.goals().kind_state(goal) else { panic!() };
            assert_eq!(
                (a.attacker, a.target, a.sidestep),
                (crate::ids::UnitHandle::from_u64(owner), crate::ids::UnitHandle::from_raw(99), 11)
            );
        };
        check(&world, 77);
        assert!(insert(1, Insertion::At(0)).apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        check(&world, 77);
        let (owner, _) = insert(1, Insertion::Copied).apply(&mut world, UnitHandle::from_u64(unit).unwrap()).unwrap();
        assert_eq!(owner, None);
        check(&world, 0);
    }

    #[test]
    fn projectile_orders_bind_the_complex_unit_and_retain_the_landed_target() {
        use crate::world::{GoalKind, Unit};
        let mut w = crate::World::new();
        w.goals_mut().enable_fixture_orders();
        let (id, shot) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, handle) = w.units_mut().insert(part, false);
        let (victim, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let order = CombatOrder::Launch { target: UnitHandle::from_u64(target), point: [1., 2., 3.] }
            .begin(&mut w, UnitHandle::from_u64(handle));
        assert!(order.callback.is_none());
        assert_eq!(w.units().holders(victim), Some(2));
        let Some(GoalKind::AttackUnit(state)) = w.goals().kind_state(order.goal) else { panic!("expected attack") };
        assert_eq!(
            (state.attacker, state.target),
            (crate::ids::UnitHandle::from_u64(shot), crate::ids::UnitHandle::from_u64(target))
        );
        let row = w.units().get(id).unwrap();
        assert_eq!(row.owned_goal_queue(0).unwrap().goals, [Some(order.goal)]);
        assert_eq!(row.complex.mGoalState, Some(order.goal));
        assert_eq!(row.complex.mActiveGoal, row.complex.mGoalState);
    }

    #[test]
    fn switching_to_ground_copies_the_flag_only_from_the_original_goal() {
        use crate::world::{GoalKind, Unit};
        for retired in [false, true] {
            let mut w = crate::World::new();
            w.goals_mut().enable_fixture_orders();
            let (id, unit) = w.units_mut().insert(Box::new(Unit::new(true)), false);
            grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
            let previous = w.goals_mut().alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, true, 0);
            let point = [1.5, 2.25, -0.];
            if retired {
                goal_obj::dealloc_in(&mut w, previous);
                let replacement = w.goals_mut().alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, true, 0);
                assert_ne!(previous, replacement);
            }
            let order = CombatOrder::SwitchToGround { point, previous: Some(previous) }
                .begin(&mut w, UnitHandle::from_u64(unit));
            assert!(!order.needs_callback());
            assert_eq!(goal_obj::goal_b1c_in(&w, order.goal), !retired);
            let Some(GoalKind::AttackGround(state)) = w.goals().kind_state(order.goal) else {
                panic!("expected ground order");
            };
            assert_eq!(state.target, point.map(f32::to_bits));
        }
    }

    #[test]
    fn special_orders_keep_the_forced_goal_flag_and_bind_to_the_actor() {
        use crate::world::{GoalKind, Unit};
        for attack in [true, false] {
            let mut w = crate::World::new();
            w.goals_mut().enable_fixture_orders();
            let (id, actor) = w.units_mut().insert(Box::new(Unit::new(true)), false);
            grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
            let (victim, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
            let point = [1.25, 2.5, 3.75];
            let order = if attack {
                CombatOrder::Attack { target: UnitHandle::from_u64(target), flag: true }
            } else {
                CombatOrder::ForcedMove(point)
            };
            let pending = order.begin(&mut w, UnitHandle::from_u64(actor));
            assert!(!pending.needs_callback());
            let goal = pending.goal;
            assert!(goal_obj::goal_b1c_in(&w, goal));
            assert_eq!(w.units().get(id).unwrap().owned_goal_queue(0).unwrap().goals, [Some(goal)]);
            if attack {
                let Some(GoalKind::AttackUnit(state)) = w.goals().kind_state(goal) else { panic!("expected attack") };
                assert_eq!(
                    (state.attacker, state.target, state.convert),
                    (crate::ids::UnitHandle::from_u64(actor), crate::ids::UnitHandle::from_u64(target), 0)
                );
                assert_eq!(w.units().holders(victim), Some(2));
            } else {
                let Some(GoalKind::Location(state)) = w.goals().kind_state(goal) else { panic!("expected location") };
                assert_eq!(state.location, point);
                assert!(state.forced_move && !state.group_movement);
            }
        }
    }

    #[test]
    fn impact_replaces_the_ground_order_while_retaliation_preserves_it() {
        use crate::world::{
            game_hooks::{GameWorld, TestOwner},
            GoalKind, Unit,
        };
        for retaliate in [false, true] {
            let mut w = crate::World::new();
            w.goals_mut().enable_fixture_orders();
            let (id, unit) = w.units_mut().insert(Box::new(Unit::new(true)), false);
            w.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            grow_unit_goal_queues(w.units_mut().get_mut(id).unwrap(), 1);
            let (_, target) = w.units_mut().insert(Box::new(Unit::new(true)), false);
            let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(w));
            let point = [2.5, 3.5, 0.];
            owner.update(|sim_world| {
                CombatOrder::Ground { point, flag: true }.assign(owner, UnitHandle::from_u64(unit), sim_world)
            });
            let (old, pending) = owner.update(|w| {
                let old = w.units().get(id).unwrap().complex.mGoalState.unwrap();
                assert!(goal_obj::goal_b1c_in(w, old));
                let Some(GoalKind::AttackGround(state)) = w.goals().kind_state(old) else { panic!("expected ground") };
                assert_eq!(state.target, point.map(f32::to_bits));
                let order = if retaliate {
                    CombatOrder::Retaliate { target: UnitHandle::from_u64(target), location: Some(point) }
                } else {
                    CombatOrder::Attack { target: UnitHandle::from_u64(target), flag: false }
                };
                (old, order.begin(w, UnitHandle::from_u64(unit)))
            });
            let goal = owner.update(|sim_world| pending.finish(owner, sim_world));
            owner.inspect(|w| {
                let row = w.units().get(id).unwrap();
                let queue = &row.owned_goal_queue(0).unwrap().goals;
                assert_eq!(row.complex.mGoalState, Some(goal));
                if retaliate {
                    assert_eq!(queue, &[Some(goal), Some(old)]);
                    let Some(GoalKind::Location(state)) = w.goals().kind_state(goal) else {
                        panic!("expected pursuit")
                    };
                    assert_eq!(state.location, point);
                    assert!(!state.forced_move);
                } else {
                    assert_eq!(queue, &[Some(goal)]);
                    assert!(w.goals().get(old).is_none());
                    assert!(matches!(w.goals().kind_state(goal), Some(GoalKind::AttackUnit(a)) if a.target == crate::ids::UnitHandle::from_u64(target)));
                }
            });
        }
    }

    #[test]
    fn flight_order_samples_the_command_only_after_owner_binding() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 1);
        world.goals_mut().enable_fixture_orders();
        let goal = world.goals_mut().alloc(crate::units::rust_goal::GOAL_CAST_CALAMITY, false, 0);
        let mut pass = QueuePass::flight(goal);
        // Mark the output to distinguish an untouched slot from a sampled
        // command of zero (the unit has no script command installed).
        pass.after = AfterQueue::Flight(u32::MAX);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Bind { .. })));
        assert_eq!(pass.command(), u32::MAX);
        assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert_eq!(pass.command(), 0);
    }

    #[test]
    fn queue_links_publish_immediately_unless_an_owner_callback_is_pending() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 2);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let movement = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        let cast = goals.alloc(crate::units::rust_goal::GOAL_CAST_CALAMITY, false, 0);
        let mut append = QueuePass::append(QueueEntry { index: 0, goal: Some(movement) }, false);
        assert!(append.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        let record = &mut world.units_mut().get_mut(id).unwrap().complex;
        assert_eq!(record.mGoalState, Some(movement));
        assert_eq!(record.mActiveGoal, Some(movement));
        record.mActiveGoal = None;
        let mut append = QueuePass::append(QueueEntry { index: 1, goal: Some(cast) }, true);
        assert!(
            matches!(append.apply(&mut world,UnitHandle::from_u64(unit).unwrap()),Some(Callback::Bind {owner,..}) if owner == UnitHandle::from_u64(unit))
        );
        assert_eq!(world.units().get(id).unwrap().complex.mActiveGoal, None);
    }

    #[test]
    fn host_append_refreshes_the_main_queue_when_a_secondary_slot_is_missing() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        grow_unit_goal_queues(world.units_mut().get_mut(id).unwrap(), 1);
        let movement = world.goals_mut().alloc(crate::units::location::GOAL_LOCATION, false, 0);
        world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(movement));
        for refresh in [false, true] {
            let mut pass = QueuePass::append(QueueEntry { index: 1, goal: Some(movement) }, refresh);
            assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
            let links = &world.units().get(id).unwrap().complex;
            let expected = refresh.then_some(movement);
            assert_eq!((links.mGoalState, links.mActiveGoal), (expected, expected));
        }
    }

    #[test]
    fn cleanup_rechecks_kind_and_list_length() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let row = world.units_mut().get_mut(id).unwrap();
        row.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        row.push_owned_goal_queue(Box::default());
        let present = |world: &mut crate::World, index, phase| {
            let mut pass = QueuePass::new(index, phase);
            assert!(pass.apply(world, UnitHandle::from_u64(unit).unwrap()).is_none());
            !matches!(pass.phase, Phase::Missing)
        };
        assert!(present(&mut world, 0, Phase::RequireQueue));
        assert!(!present(&mut world, 1, Phase::RequireQueue));
        assert!(present(&mut world, 0, Phase::RequireListed { complex_only: true }));
        assert!(!present(&mut world, 1, Phase::RequireListed { complex_only: true }));
        world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = 0;
        assert!(!present(&mut world, 0, Phase::RequireListed { complex_only: true }));
        assert!(present(&mut world, 0, Phase::RequireListed { complex_only: false }));
    }

    #[test]
    fn abandoning_a_queue_resumes_on_the_live_slots_after_each_callback() {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let mut missing = QueuePass::new(0, Phase::RequireQueue);
        assert!(missing.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert!(matches!(missing.phase, Phase::Missing));
        world.units_mut().get_mut(key).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[None])));
        let mut pass = QueuePass::abandon(0);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Abandon(_))));
        world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(None);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Abandon(_))));
        assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert!(world.units().get(key).unwrap().owned_goal_queue(0).unwrap().is_empty());
    }

    #[test]
    fn release_from_spell_enables_only_after_the_last_goal_callback() {
        use super::super::step::UnitStep;
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let actor = world.units_mut().get_mut(key).unwrap();
        actor.complex.mIsDisabled = true;
        actor.push_owned_goal_queue(Box::new(queue(unit, &[None])));
        let (_, mut pass, callback) = QueuePass::begin_cancel(UnitStep::retained(&mut world, key), 0, true);
        assert!(matches!(callback, Some(Callback::Abandon(_))));
        assert!(world.units().get(key).unwrap().complex.mIsDisabled);
        assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert!(!world.units().get(key).unwrap().complex.mIsDisabled);
        world.units_mut().get_mut(key).unwrap().complex.mIsDisabled = true;
        let (_, _, callback) = QueuePass::begin_cancel(UnitStep::retained(&mut world, key), 0, false);
        assert!(callback.is_none());
        assert!(world.units().get(key).unwrap().complex.mIsDisabled);
    }

    #[test]
    fn cancellation_reselects_the_front_after_abandon() {
        let mut world = crate::World::new();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let next = world.goals_mut().alloc(4, false, 0);
        world.units_mut().get_mut(key).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[None])));
        let mut pass = QueuePass::new(0, Phase::Cancel);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Abandon(_))));
        world.units_mut().get_mut(key).unwrap().owned_goal_queue_mut(0).unwrap().goals.push(Some(next));
        assert!(
            matches!(pass.apply(&mut world,UnitHandle::from_u64(unit).unwrap()),Some(Callback::StartOrCancel{goal,..}) if goal==Some(next))
        );
        assert_eq!(world.units().get(key).unwrap().complex.mGoalState, Some(next));
    }

    #[test]
    fn queue_commands_follow_the_live_id_after_reload() {
        use super::goal_obj::GoalMutation;
        let mut world = crate::World::new();
        let mut make_unit = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            world.units_mut().name(&mut unit);
            grow_unit_goal_queues(&mut unit, 1);
            world.units_mut().insert(unit, false).1
        };
        let (old, new) = (make_unit(), make_unit());
        let timer = || (7, QueueCommand::Timer { index: 0, update: TimerUpdate::Extend { delay: 9 } });
        assert!(!timer().prepare_in(&mut world));
        world.unit_ids.register(7, UnitHandle::from_u64(old));
        world.unit_ids.register(7, UnitHandle::from_u64(new));
        assert!(timer().prepare_in(&mut world));
        let read = |u| with_queue_in(&world, u, 0, |q| q.timer.time).unwrap();
        assert_eq!((read(old), read(new)), (0, 9));
        let goal = world.goals_mut().alloc(4, false, 0);
        let entry = QueueEntry { index: 0, goal: Some(goal) };
        let mut pass = QueuePass::append(entry, true);
        let (resolved, pending) = (UnitQueries::order(7).unit, &mut pass).prepare_in(&mut world).unwrap();
        assert_eq!(resolved.raw_u64(), new);
        assert!(pending.is_none());
        assert_eq!(world.units().get_by_handle(new).unwrap().complex.mGoalState, Some(goal));
        assert!(world.units().get_by_handle(old).unwrap().owned_goal_queue(0).unwrap().goals.is_empty());
        (7, QueueCommand::Refresh).prepare_in(&mut world);
        assert_eq!(world.units().get_by_handle(new).unwrap().complex.mGoalState, Some(goal));
        assert_eq!(world.units().get_by_handle(old).unwrap().complex.mGoalState, None);
    }

    #[test]
    fn standalone_queue_uses_simulation_time_without_publishing_a_live_clock() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::default());
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            mGameTime: 1200,
            ..world.saved_physics()
        });
        assert_eq!(world.simulation_time_ms(), 0);
        world.set_standalone_rate(20, 1.0);
        let update = TimerUpdate::Restart { delay: 100 };
        assert!(QueueCommand::Timer { index: 0, update }.apply(&mut world, unit));
        let mut saved = world.saved_physics();
        saved.mGameTime += saved.mTickTimeMs;
        world.install_legacy_physics(saved);
        assert_eq!(queue_time_left(&world, world.units().get(id).unwrap(), 0), 50);
        assert!(world.published_physics().is_none());
    }

    #[test]
    fn queue_changes_retain_owner_and_distinguish_timer_reset_from_extension() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::default());
        assert_eq!(
            QueueChange::Restore(0, queue(7, &tagged([8]))).apply(&mut world, UnitHandle::from_u64(unit).unwrap()),
            Some(UnitHandle::from_u64(7))
        );
        for (at, tag) in [(0, 6), (usize::MAX, 9)] {
            let goal = GoalId::tagged(tag);
            assert_eq!(
                (QueueChange::Insert { index: 0, at, goal }).apply(&mut world, UnitHandle::from_u64(unit).unwrap()),
                Some(UnitHandle::from_u64(7))
            );
        }
        for (reset, delay, now, remaining) in [(true, 11, 20, 11), (false, 5, 22, 14), (true, 2, 25, 2)] {
            world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
                mGameTime: now as i32,
                ..world.saved_physics()
            });
            world.publish_clock();
            let update = if reset { TimerUpdate::Restart { delay } } else { TimerUpdate::Extend { delay } };
            assert!(QueueCommand::Timer { index: 0, update }.apply(&mut world, unit));
            let current = world.units().get(id).unwrap().owned_goal_queue(0).unwrap();
            assert_eq!(current.time_left(now), remaining);
            let owner = world.units().get(id).unwrap();
            assert_eq!(queue_time_left(&world, owner, 0), remaining);
            assert_eq!(queue_time_left(&world, owner, 1), 0);
            assert_eq!(current.goals, tagged([6, 8, 9]));
        }
        assert_eq!(QueueChange::Empty(1).apply(&mut world, UnitHandle::from_u64(unit).unwrap()), None);
        assert_eq!(
            QueueChange::Empty(0).apply(&mut world, UnitHandle::from_u64(unit).unwrap()),
            Some(UnitHandle::from_u64(7))
        );
        assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0), Some(&queue(7, &[])));
    }

    #[test]
    fn group_marker_keeps_the_latest_time_and_breaks_ties_by_queue_order() {
        let mut world = crate::World::new();
        let mut carrier = crate::world::Unit::new(true);
        carrier.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        world.units_mut().name(&mut carrier);
        grow_unit_goal_queues(&mut carrier, 3);
        let older = world.goals_mut().alloc(1, false, 7);
        let first = world.goals_mut().alloc(4, false, 9);
        let second = world.goals_mut().alloc(6, false, 9);
        carrier.owned_goal_queue_mut(0).unwrap().goals.extend([Some(first), Some(older)]);
        carrier.owned_goal_queue_mut(1).unwrap().goals.push(Some(first));
        carrier.owned_goal_queue_mut(2).unwrap().goals.push(Some(second));
        let mut selection = MarkerQueue { index: 0, latest: 0 };
        assert_eq!(selection.last(&world, &carrier, false), (Some(older), 1));
        assert_eq!(selection.last(&world, &carrier, true), (Some(second), 6));
        assert_eq!((selection.index, selection.latest), (2, 9));
        carrier.owned_goal_queue_mut(2).unwrap().goals.clear();
        carrier.owned_goal_queue_mut(1).unwrap().goals.clear();
        assert_eq!(selection.last(&world, &carrier, true), (None, 0));
        assert_eq!((selection.index, selection.latest), (2, 9));
    }

    fn tagged<const N: usize>(tags: [u64; N]) -> [Option<GoalId>; N] {
        tags.map(GoalId::tagged)
    }

    fn queue(unit: u64, goals: &[Option<GoalId>]) -> EeUnitsGoalQueue {
        EeUnitsGoalQueue { unit: UnitHandle::from_u64(unit), goals: goals.to_vec(), timer: GoalTimer::default() }
    }

    #[test]
    fn the_copy_clears_then_clones_last_to_first() {
        let sim_world = &mut crate::World::new();
        let mut w = Fake::default();
        let mut q = queue(1, &tagged([5]));
        let mut other = queue(7, &tagged([2, 3]));
        other.timer = GoalTimer { start: 10, time: 20, started: true };
        q.assign_from(&other, &mut w, sim_world);
        assert_eq!(w.log, ["delete 5", "clone 3", "owner 103 7", "clone 2", "owner 102 7"]);
        assert_eq!(q.goals, tagged([102, 103]));
        assert_eq!((q.unit, q.timer), (UnitHandle::from_u64(7), other.timer));
    }

    #[test]
    fn the_timer_starts_once_and_counts_down() {
        let mut q = queue(1, &[]);
        assert_eq!(q.time_left(50), 0);
        q.add_time(60000, 1000);
        q.add_time(5, 2000);
        assert_eq!(q.timer, GoalTimer { start: 1000, time: 60005, started: true });
        assert_eq!(q.time_left(31000), 30005);
    }

    #[test]
    fn inserts_own_and_pops_delete() {
        let sim_world = &mut crate::World::new();
        let mut w = Fake::default();
        let mut q = queue(4, &tagged([1, 2]));
        q.insert_owned(1, GoalId::fixture(9), &mut w, sim_world);
        q.insert_owned(10, GoalId::fixture(8), &mut w, sim_world);
        assert_eq!(q.goals, tagged([1, 9, 2, 8]));
        q.pop_delete_owned(true, &mut w, sim_world);
        q.pop_delete_owned(false, &mut w, sim_world);
        assert_eq!(q.goals, tagged([9, 2]));
        assert_eq!(w.log, ["owner 9 4", "owner 8 4", "delete 1", "delete 8"]);
        q.clear_owned(&mut w, sim_world);
        assert!(q.goals.is_empty() && !q.timer.started);
    }

    #[test]
    fn the_reads_and_the_timer() {
        let mut q = queue(3, &tagged([2, 0, 1]));
        assert_eq!((q.len(), q.is_empty()), (3, false));
        // a null entry is present; past the end there is none
        assert_eq!((q.goal(1), q.goal(2), q.goal(9)), (Some(None), Some(GoalId::tagged(1)), None));
        q.add_time(5, 100);
        assert_eq!(q.timer, GoalTimer { start: 100, time: 5, started: true });
        assert_eq!(q.time_left(102), 3);
        q.reset_timer();
        // The runtime entry points use the zero clock until physics is installed.
        let world = crate::World::new();
        q.add_time(5, world.simulation_time_ms());
        assert_eq!(q.timer, GoalTimer { start: 0, time: 5, started: true });
        assert_eq!(q.time_left(world.simulation_time_ms()), 5);
        q.reset_timer();
        assert_eq!(q.timer, GoalTimer::default());
        assert!(queue(3, &[]).is_empty());
    }

    /// A file of words and the goals' records as their kinds.
    #[derive(Default)]
    struct File {
        words: Vec<u32>,
        at: usize,
        kind_status: i32,
    }

    impl QueueWriter for (&mut File, &crate::World) {
        type Entry = Option<GoalId>;
        fn prepare_entry(&self, goal: Option<GoalId>) -> (u8, Self::Entry) {
            (goal_obj::goal_base(goal, self.1).map_or(0, |base| base.kind), goal)
        }
        fn write_u32(&mut self, value: u32) -> i32 {
            self.0.words.push(value);
            0
        }
        fn write_u8(&mut self, value: u8) -> i32 {
            self.0.words.push(u32::from(value));
            self.0.kind_status
        }
        fn write_bool(&mut self, value: bool) -> i32 {
            self.0.words.push(u32::from(value));
            0
        }
    }
    impl GoalQueueHost for File {
        fn read_u32(&mut self, value: &mut u32) -> i32 {
            *value = self.words[self.at];
            self.at += 1;
            0
        }
        fn read_u8(&mut self, value: &mut u8) -> i32 {
            *value = self.words[self.at] as u8;
            self.at += 1;
            0
        }
        fn read_bool(&mut self, value: &mut bool) -> i32 {
            *value = self.words[self.at] != 0;
            self.at += 1;
            0
        }
        fn load_goal(&mut self, kind: u8, _sim_world: &mut crate::World) -> Result<GoalId, i32> {
            let record = self.words[self.at];
            self.at += 1;
            Ok(GoalId::fixture(record.wrapping_sub(0x5000) + u32::from(kind) * 1000))
        }
    }

    #[test]
    fn forced_move_replaces_the_front_and_an_outer_pop_leaves_links_for_the_caller() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let first = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        let last = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(queue(unit, &[Some(first), Some(last)])));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let point = [10., 20., 0.];
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| force_move(&owner, unit, point, sim_world));
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| pop_delete_queue(&owner, unit, 0, false, sim_world));
        {
            let world = owner.0.try_lock().unwrap();
            assert!(world.goals().get(first).is_none());
            assert!(world.goals().get(last).is_none());
            let u = world.units().get(id).unwrap();
            let current = u.complex.mGoalState.unwrap();
            assert_eq!(u.complex.mActiveGoal, Some(current));
            assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(current)]);
            let crate::world::GoalKind::Location(state) = &world.goals().get(current).unwrap().state else { panic!() };
            assert_eq!(state.location, point);
            assert!(state.forced_move);
        }
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| pop_delete_queue(&owner, unit, 0, true, sim_world));
        let world = owner.0.into_inner().unwrap();
        assert_eq!(world.goals().len(), 0);
        let u = world.units().get(id).unwrap();
        assert!(u.owned_goal_queue(0).unwrap().is_empty());
        assert!(u.complex.mGoalState.is_some());
    }

    #[test]
    fn tick_refreshes_running_queues_and_deletes_expired_orders() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let first = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        let expired = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        let record = world.units_mut().get_mut(id).unwrap();
        let mut current = queue(unit, &[Some(first)]);
        current.add_time(100, 0);
        record.push_owned_goal_queue(Box::new(current));
        let mut q = queue(unit, &[Some(expired)]);
        q.add_time(0, 0);
        record.push_owned_goal_queue(Box::new(q));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            tick(&owner, &UnitQueries { unit: UnitHandle::from_u64(unit), class: None }, sim_world)
        });
        let world = owner.0.into_inner().unwrap();
        let u = world.units().get(id).unwrap();
        assert_eq!(u.complex.mGoalState, Some(first));
        assert_eq!(u.complex.mActiveGoal, Some(first));
        assert_eq!(u.owned_goal_queue(1), Some(&queue(unit, &[])));
        assert!(world.goals().get(expired).is_none());
        assert!(world.goals().get(first).is_some());
    }

    #[test]
    fn a_clear_pass_releases_before_callbacks_then_reads_the_replaced_slot() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let [first, removed, replacement, appended] =
            std::array::from_fn(|_| goals.alloc(crate::units::location::GOAL_LOCATION, false, 0));
        let combat = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        let mut list = queue(unit, &[Some(first), Some(combat), Some(removed)]);
        list.add_time(80, 3);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(list));
        let mut clear = ClearPass { index: 0, slots: 0..3 };
        let pending = clear.advance(&mut world, UnitHandle::from_u64(unit).unwrap());
        assert!(pending.is_some());
        assert_eq!(clear.slots.start, 2);
        assert!(world.goals().get(first).is_none());
        assert!(world.goals().get(combat).is_some());
        // Model a destructor replacing slot 2 and appending a fourth goal.
        let q = world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap();
        q.goals[2] = Some(replacement);
        q.goals.push(Some(appended));
        world.goals_mut().remove(combat);
        assert!(clear.advance(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert!(world.goals().get(removed).is_some());
        assert!(world.goals().get(replacement).is_none());
        assert!(world.goals().get(appended).is_some());
        assert_eq!(world.units().get(id).unwrap().owned_goal_queue(0), Some(&queue(unit, &[])));
    }

    #[test]
    fn passenger_departure_checks_the_rally_and_id_after_deletion() {
        use crate::units::ucb_release::Rally;
        let mut world = crate::World::new();
        let (building_id, building) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (id, cargo) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let combat = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        let location = goals.alloc(crate::units::location::GOAL_LOCATION, false, 0);
        let passenger = world.units_mut().get_mut(id).unwrap();
        passenger.rts.mUnitID = 7;
        passenger.push_owned_goal_queue(Box::new(queue(cargo, &[Some(combat)])));
        passenger.push_owned_goal_queue(Box::new(queue(cargo, &[])));
        passenger.complex.mGoalState = Some(combat);
        passenger.complex.mActiveGoal = Some(combat);
        let mut pass = QueuePass {
            after: AfterQueue::Passenger {
                building: UnitHandle::from_u64(building).unwrap(),
                refresh: true,
                rally: None,
            },
            ..QueuePass::new(0, Phase::Clear)
        };
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(cargo).unwrap()), Some(Callback::Delete(_))));
        assert_ne!(world.units().get(building_id).unwrap().complex.mExitingUnitID, 7);
        // Simulate the destructor assigning a new ID and setting a rally.
        let passenger = world.units_mut().get_mut(id).unwrap();
        passenger.rts.mUnitID = 41;
        passenger.owned_goal_queue_mut(1).unwrap().goals.push(Some(location));
        pass.released = Some(combat);
        assert!(pass.apply(&mut world, UnitHandle::from_u64(cargo).unwrap()).is_none());
        assert!(matches!(pass.after, AfterQueue::Passenger { rally: Some(Rally::Location), .. }));
        assert_eq!(world.units().get(building_id).unwrap().complex.mExitingUnitID, 41);
        let passenger = world.units().get(id).unwrap();
        assert!(passenger.complex.mGoalState.is_none() && passenger.complex.mActiveGoal.is_none());
        assert_eq!(passenger.owned_goal_queue(1).unwrap().goal(0), Some(Some(location)));
    }

    #[test]
    fn tick_rechecks_later_queues_after_a_destructor_resizes_them() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let combat = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        let [old, replacement, appended, later] =
            std::array::from_fn(|_| goals.alloc(crate::units::location::GOAL_LOCATION, false, 0));
        let mut first = queue(unit, &[Some(combat), Some(old)]);
        first.add_time(0, 0);
        world.units_mut().get_mut(id).unwrap().push_owned_goal_queue(Box::new(first));
        let mut pass = QueuePass::new(0, Phase::Tick);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Delete(_))));
        // A destructor replaces a slot, appends one beyond the captured
        // length and adds an entirely new expired queue.
        let u = world.units_mut().get_mut(id).unwrap();
        let q = u.owned_goal_queue_mut(0).unwrap();
        q.goals[1] = Some(replacement);
        q.goals.push(Some(appended));
        let mut other = queue(unit, &[Some(later)]);
        other.add_time(0, 0);
        u.push_owned_goal_queue(Box::new(other));
        pass.released = Some(combat);
        assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        for dead in [combat, replacement, later] {
            assert!(world.goals().get(dead).is_none());
        }
        for live in [old, appended] {
            assert!(world.goals().get(live).is_some());
        }
        for i in 0..2 {
            assert_eq!(world.units().get(id).unwrap().owned_goal_queue(i), Some(&queue(unit, &[])));
        }
    }

    #[test]
    fn replacement_rechecks_the_queue_after_each_delete() {
        use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let auto = goals.alloc(GOAL_LOCATION, false, 0);
        goals.get_mut(auto).unwrap().state =
            crate::world::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() });
        let combat = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        let replacement = goals.alloc(GOAL_LOCATION, false, 0);
        let u = world.units_mut().get_mut(id).unwrap();
        u.push_owned_goal_queue(Box::new(queue(unit, &[Some(auto), Some(combat)])));
        u.complex.mGoalState = Some(combat);
        u.complex.mActiveGoal = Some(combat);
        // The linked goal is ordinary even though the front is automatic.
        let mut finished = QueuePass::new(0, Phase::Finished { start_all: false });
        assert!(finished.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        assert!(world.goals().get(auto).is_some());
        use super::goal_obj::GoalMutation;
        let mut pass = QueuePass::new(0, Phase::Set { goal: Some(replacement), keep: false });
        world.unit_ids.register(7, UnitHandle::from_u64(unit));
        let mut missing = QueuePass::new(0, Phase::RequireQueue);
        let saved = (crate::units::unit_queries::SavedComplex(7), &mut missing).prepare_in(&mut world);
        assert!(saved.is_none());
        assert!(matches!(missing.phase, Phase::Missing));
        let (recipient, pending) = (UnitQueries::order(7).unit, &mut pass).prepare_in(&mut world).unwrap();
        assert_eq!(recipient.raw_u64(), unit);
        assert!(matches!(pending, Some(Callback::Delete(_))));
        let other = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false).1;
        world.unit_ids.register(7, UnitHandle::from_u64(other));
        assert!(world.goals().get(auto).is_none());
        let u = world.units_mut().get_mut(id).unwrap();
        assert!(u.complex.mActiveGoal.is_none());
        assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(combat)]);
        // Reuse the released slot and replace the front during destruction.
        u.owned_goal_queue_mut(0).unwrap().goals.insert(0, None);
        world.goals_mut().remove(combat);
        let reused = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        pass.released = Some(combat);
        assert!(pass.apply(&mut world, recipient).is_none());
        assert_eq!(world.units().get_by_handle(other).unwrap().complex.mGoalState, None);
        assert!(world.goals().get(reused).is_some());
        let u = world.units().get(id).unwrap();
        assert_eq!(u.owned_goal_queue(0).unwrap().goals, [Some(replacement), Some(combat)]);
        assert_eq!(u.complex.mActiveGoal, Some(replacement));
        assert_eq!(u.complex.mGoalState, Some(replacement));
    }

    #[test]
    fn deletion_can_clear_the_queue_before_the_outer_pop() {
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goals = world.goals_mut();
        goals.enable_fixture_orders();
        let combat = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 0);
        let u = world.units_mut().get_mut(id).unwrap();
        u.push_owned_goal_queue(Box::new(queue(unit, &[Some(combat), GoalId::tagged(18)])));
        u.complex.mGoalState = Some(combat);
        let mut pass = QueuePass::new(0, Phase::DropUnsuited);
        assert!(matches!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()), Some(Callback::Delete(_))));
        world.units_mut().get_mut(id).unwrap().owned_goal_queue_mut(0).unwrap().goals.clear();
        pass.released = Some(combat);
        assert!(pass.apply(&mut world, UnitHandle::from_u64(unit).unwrap()).is_none());
        let u = world.units().get(id).unwrap();
        assert!(u.owned_goal_queue(0).unwrap().goals.is_empty());
        assert_eq!(u.complex.mGoalState, None);
    }

    #[test]
    fn refresh_links_skips_only_leading_automatic_locations() {
        use crate::units::location::{EeUnitsLocationGoal, GOAL_LOCATION};
        let mut world = crate::World::new();
        let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let auto = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        world.goals_mut().get_mut(auto).unwrap().state =
            crate::world::goal::GoalKind::Location(EeUnitsLocationGoal { auto_waypoint: true, ..Default::default() });
        let normal = world.goals_mut().alloc(GOAL_LOCATION, false, 0);
        let u = world.units_mut().get_by_handle_mut(unit).unwrap();
        u.push_owned_goal_queue(Box::new(queue(unit, &[Some(auto), Some(normal)])));
        assert_eq!(update_links_in(&mut world, UnitHandle::from_u64(unit).unwrap(), LinkUpdate::Both), Some(auto));
        let u = world.units_mut().get_by_handle_mut(unit).unwrap();
        assert_eq!(u.complex.mGoalState, Some(auto));
        assert_eq!(u.complex.mActiveGoal, Some(normal));
        u.complex.mIsFiringHigh = true;
        u.owned_goal_queue_mut(0).unwrap().goals.clear();
        update_links_in(
            &mut world,
            UnitHandle::from_u64(unit).unwrap(),
            LinkUpdate::Install { goal: Some(auto), main: true },
        );
        let u = world.units().get_by_handle(unit).unwrap();
        assert_eq!(u.complex.mActiveGoal, Some(normal));
        assert!(!u.complex.mIsFiringHigh);
        update_links_in(&mut world, UnitHandle::from_u64(unit).unwrap(), LinkUpdate::Both);
        let u = world.units().get_by_handle(unit).unwrap();
        assert_eq!((u.complex.mGoalState, u.complex.mActiveGoal), (None, None));
    }

    /// Goal records as numbers: a made goal is the kind + 500, a load fails for an odd kind, every call logged.
    #[derive(Default)]
    struct Records {
        log: Vec<String>,
    }

    impl GoalRecords for Records {
        fn create(&mut self, kind: u8, _sim_world: &mut crate::World) -> Option<GoalId> {
            self.log.push(format!("create {kind}"));
            if kind == 0xff {
                None
            } else {
                GoalId::tagged(u64::from(kind) + 500)
            }
        }
        fn load(&mut self, goal: GoalId, _sim_world: &mut crate::World) -> i32 {
            self.log.push(format!("load {goal}", goal = GoalId::tag(goal)));
            if goal.index() % 2 == 1 {
                0x12
            } else {
                0
            }
        }
        fn delete(&mut self, goal: GoalId, _sim_world: &mut crate::World) {
            self.log.push(format!("delete {goal}", goal = GoalId::tag(goal)));
        }
    }

    #[test]
    fn a_goal_record_is_kept_on_a_good_load_and_deleted_on_a_failed_one() {
        let sim_world = &mut crate::World::new();
        let mut r = Records::default();
        assert_eq!(load_goal_record(&mut r, 4, sim_world), Ok(GoalId::fixture(504)));
        assert_eq!(load_goal_record(&mut r, 3, sim_world), Err(0x12));
        assert_eq!(load_goal_record(&mut r, 0xff, sim_world), Err(ee_base::fs::Error::Failed.code()));
        assert_eq!(r.log, ["create 4", "load 504", "create 3", "load 503", "delete 503", "create 255"]);
    }

    fn save(q: &EeUnitsGoalQueue, file: &mut File, sim_world: &crate::World) -> i32 {
        let mut stream = QueueSave::new(1);
        loop {
            match stream.advance(&mut (&mut *file, sim_world), |_| q.clone()) {
                Ok(Some(goal)) => file.words.push(goal.map_or(0, GoalId::index).wrapping_add(0x5000)),
                Ok(None) => return 0,
                Err(code) => return code,
            }
        }
    }

    #[test]
    fn saving_preserves_the_open_queue_but_fetches_later_slots_after_the_callback() {
        let sim_world = &mut crate::World::new();
        let first = goal_obj::goal_new(9, false, sim_world);
        let second = goal_obj::goal_new(1, false, sim_world);
        let mut slots = [queue(1, &[Some(first), Some(second)]), queue(1, &[])];
        slots[0].timer.time = 12;
        let mut file = File::default();
        let mut stream = QueueSave::new(2);
        assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |i| slots[i].clone()), Ok(Some(Some(first))));
        slots[0] = queue(1, &[]);
        slots[1] = queue(1, &[Some(first)]);
        assert_eq!(
            stream.advance(&mut (&mut file, &*sim_world), |_| panic!("first queue already loaded")),
            Ok(Some(Some(second)))
        );
        assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |i| slots[i].clone()), Ok(Some(Some(first))));
        assert_eq!(file.words, [2, 9, 1, 0, 12, 0, 1, 9]);
        assert_eq!(stream.advance(&mut (&mut file, &*sim_world), |_| panic!("no more slots")), Ok(None));
        assert_eq!(file.words, [2, 9, 1, 0, 12, 0, 1, 9, 0, 0, 0]);
        goal_obj::dealloc(first, sim_world);
        goal_obj::dealloc(second, sim_world);
    }

    #[test]
    fn a_failed_kind_write_skips_the_body_and_timer() {
        let sim_world = &mut crate::World::new();
        let goal = goal_obj::goal_new(9, false, sim_world);
        let mut file = File { kind_status: 17, ..Default::default() };
        assert_eq!(save(&queue(1, &[Some(goal), None]), &mut file, sim_world), 17);
        assert_eq!(file.words, [2, 9]);
        goal_obj::dealloc(goal, sim_world);
    }

    #[test]
    fn the_record_round_trips() {
        let sim_world = &mut crate::World::new();
        let mut made = |kind| goal_obj::goal_new(kind, false, sim_world);
        let goals = [made(9), made(1)];
        let mut q = queue(1, &goals.map(Some));
        q.timer = GoalTimer { start: 3, time: 4, started: true };
        let mut f = File::default();
        assert_eq!(save(&q, &mut f, sim_world), 0);
        let g = |i: usize| goals[i].index().wrapping_add(0x5000);
        assert_eq!(f.words, [2, 9, g(0), 1, g(1), 3, 4, 1]);
        let mut back = queue(1, &[]);
        let mut w = Fake::default();
        assert_eq!(load(&mut back, &mut f, &mut w, sim_world), 0);
        assert_eq!(back.goals, tagged([GoalId::tag(goals[0]) + 9000, GoalId::tag(goals[1]) + 1000]));
        assert_eq!(back.timer, q.timer);
        for goal in goals {
            goal_obj::dealloc(goal, sim_world);
        }
    }
}

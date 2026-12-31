//! Unit goal queues, timers and live current/active goal links. Queue updates
//! release their arena borrow before running destructors and rescan after
//! each refresh. The queue codec stores goal kinds, body records and timers.

mod passes;

use crate::ids::TechnologyId;
use crate::ids::{GoalId, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::dop_records::RecordUpdate;
use crate::units::goal_obj;
use crate::units::rust_goal::GoalAction;
use crate::units::unit_queries::{UnitAddress, UnitQueries};
use ee_base::fs::ResultCode as _;

#[cfg(not(test))]
pub(crate) use passes::drop_waiting_orders;
#[cfg(test)]
use passes::AfterQueue;
#[cfg(not(test))]
pub(crate) use passes::QueueActor;
pub(crate) use passes::{auto_waypoint_in, CombatOrder, PendingCombatOrder};
#[cfg(not(test))]
pub(super) use passes::{clear_order_queue, set_order_goal};
pub(super) use passes::{tick, Callback, QueuePass, WorkerOrder};
use passes::{End, Phase};

/// One goal queue: its unit's handle, its goals' objects in queue order (`None`: a null entry) and its timer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsGoalQueue {
    pub unit: Option<UnitHandle>,
    pub goals: Vec<Option<GoalId>>,
    pub timer: GoalTimer,
}

/// A queue's timer (`start_time`, `time`, `mStarted`).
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
        let queue = crate::units::rec::unit_mut_in(world, unit)?.owned_goal_queue_mut(index)?;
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
        let Some(queue) = crate::units::rec::unit_mut_in(world, unit).and_then(|u| u.owned_goal_queue_mut(index))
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

/// The number of orders that a player's plane still has to carry out once it
/// has landed: those behind its first `done` goals. Computer players give
/// their planes new orders, and an exploring plane keeps its own goal.
fn orders_after_landing(world: &crate::World, unit: Option<UnitHandle>, done: usize) -> usize {
    let Some(u) = crate::units::rec::unit_in(world, unit) else { return 0 };
    if !u.rts.player.and_then(|id| world.player(id)).is_some_and(|p| p.is_human()) {
        return 0;
    }
    let goals = u.owned_goal_queue(0).map_or(&[][..], |queue| queue.goals.as_slice());
    let explores =
        goals.first().is_some_and(|&g| goal_obj::goal_kind_at_in(world, g) == Some(EEUnitGoalKind::kGoalExplore));
    if explores {
        0
    } else {
        goals.len().saturating_sub(done)
    }
}

/// Whether Shift orders behind the current one have to outlive a landing.
pub(crate) fn waits_for_refuel(world: &crate::World, unit: Option<UnitHandle>) -> bool {
    orders_after_landing(world, unit, 1) > 0
}

/// A held plane starts with the orders of its rally queue. Move the orders
/// that outlived the landing there, as an order to a held plane does.
pub(crate) struct OrdersAfterRefuel;

impl RecordUpdate<Option<UnitHandle>> for OrdersAfterRefuel {
    type Output = ();
    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        // The landing itself is a goal too, unless the plane has finished it.
        let front = with_queue_in(world, unit, 0, |queue| queue.goal(0)).flatten().flatten();
        let landing = front
            .and_then(|goal| world.goals().get(goal))
            .is_some_and(|goal| goal.kind == EEUnitGoalKind::kGoalLocation && !goal.b1c);
        let done = usize::from(landing);
        if orders_after_landing(world, unit, done) == 0 {
            return;
        }
        let now = world.simulation_time_ms();
        let Some(u) = crate::units::rec::unit_mut_in(world, unit) else { return };
        if u.owned_goal_queue(1).is_none() {
            return;
        }
        let Some(queue) = u.owned_goal_queue_mut(0) else { return };
        let orders = queue.goals.split_off(done);
        let Some(rally) = u.owned_goal_queue_mut(1) else { return };
        rally.goals.extend(orders);
        rally.add_time(1, now);
        if let Some(unit) = unit {
            refresh_both_in(world, unit);
        }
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
pub(super) fn queue_and_refresh<U: super::unit_queries::UnitAddress>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: UnitQueries<U>,
    entry: QueueEntry,
    sim_world: &mut crate::World,
) {
    // Citizen worksites wait in a separate list, normally consumed by
    // the idle action. A Shift order behind a build can otherwise start
    // gathering forever without ever going idle to visit the other sites.
    // Move the earlier orders into the main queue, in click order, before
    // appending this one. Popping skips invalid sites and releases their
    // holders. Each build goal takes over one live site reference.
    let mut waiting_worker = None;
    if entry.index == 0 {
        if let Some(worker) = source.unit.handle(sim_world).filter(|&u| {
            sim_world
                .units()
                .get_by_handle(u)
                .is_some_and(|u| !u.complex.citizen_build_queue.is_empty() && u.owned_goal_queue(0).is_some())
        }) {
            use super::{cu_world, step::StepUnit};
            // The worker has not taken its first site yet when this order
            // arrives in the same turn. It then has to be sent there.
            waiting_worker =
                with_queue_in(sim_world, worker, 0, EeUnitsGoalQueue::is_empty).filter(|&idle| idle).map(|_| worker);
            while let Some(site) = cu_world::drain_build_targets(
                owner,
                StepUnit::Handle(Some(worker)),
                cu_world::TargetDrain::Pop,
                sim_world,
            ) {
                let goal = super::goal_calls::build_by_worker(owner, worker, site, sim_world);
                QueuePass::append(QueueEntry { index: 0, goal: Some(goal) }, true).run(owner, worker, sim_world);
            }
        }
    }
    QueuePass::append(entry, true).run(owner, source.unit, sim_world);
    if let Some(worker) = waiting_worker {
        QueuePass::new(0, Phase::Reselect).run(owner, worker, sim_world);
    }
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
    pub fn last(
        &mut self,
        world: &crate::World,
        unit: &crate::world::Unit,
        scan: bool,
    ) -> (Option<GoalId>, Option<EEUnitGoalKind>) {
        if !unit.rts.object_kind.is_complex() {
            return (None, None);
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
    fn load_goal(&mut self, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> Result<GoalId, i32>;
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
        // A number that names no kind fails the load.
        let kind = EEUnitGoalKind::from_id(kind.into()).ok_or(ee_base::fs::Error::Failed.code());
        match kind.and_then(|kind| host.load_goal(kind, sim_world)) {
            Ok(goal) => q.goals.push(Some(goal)),
            Err(status) => result = status,
        }
    }
    if result == 0 {
        let mut timer = q.timer;
        let mut start = timer.start;
        result = host.read_u32(&mut start);
        timer.start = start;
        if result == 0 {
            let mut time = timer.time;
            result = host.read_u32(&mut time);
            timer.time = time;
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
    /// `EEUnitGoal::CreateGoal(kind)`: an empty goal
    fn create(&mut self, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> GoalId;
    /// `theGoal->Load(major, minor, file)`
    fn load(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32;
    /// `delete theGoal`
    fn delete(&mut self, goal: GoalId, sim_world: &mut crate::World);
}

/// `QueueLoadGoal` (the old EEGoalQueueContainer.cpp): `CreateGoal` and its `Load`, the goal kept on success and
/// deleted otherwise.
pub fn load_goal_record(
    records: &mut dyn GoalRecords,
    kind: EEUnitGoalKind,
    sim_world: &mut crate::World,
) -> Result<GoalId, i32> {
    let made = records.create(kind, sim_world);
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
    file: &'a mut ee_base::fs::GameFile,
    version: crate::save_versions::SaveVersion,
}

impl GoalRecords for FileRecords<'_> {
    fn create(&mut self, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> GoalId {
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
        ee_base::fs::FsFile::read_u32(self.file).store_in(value)
    }
    fn read_u8(&mut self, value: &mut u8) -> i32 {
        ee_base::fs::FsFile::read_u8(self.file).store_in(value)
    }
    fn read_bool(&mut self, value: &mut bool) -> i32 {
        let mut byte = u8::from(*value);
        let result = ee_base::fs::FsFile::read_u8(self.file).store_in(&mut byte);
        *value = byte != 0;
        result
    }
    fn load_goal(&mut self, kind: EEUnitGoalKind, sim_world: &mut crate::World) -> Result<GoalId, i32> {
        load_goal_record(self, kind, sim_world)
    }
}

// ---- the container's entry points (file I/O and tick)

/// `EEGoalQueueContainer::Load(major, minor, file)` (`load` over the file): the status.
pub fn load_queue_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    q: &mut EeUnitsGoalQueue,
    file: &mut ee_base::fs::GameFile,
    version: crate::save_versions::SaveVersion,
    sim_world: &mut crate::World,
) -> i32 {
    load(q, &mut FileRecords { owner, file, version }, &mut ScopedGoals(owner), sim_world)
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
    let u = crate::units::rec::unit_mut_in(world, unit).expect("unit borrowed above");
    if matches!(change, LinkUpdate::Install { .. }) {
        u.complex.is_firing_high = false;
    }
    if let Some(goal) = current {
        u.complex.goal_state = goal;
    }
    if let Some(goal) = active {
        u.complex.active_goal = goal;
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
#[path = "goals_tests.rs"]
mod tests;

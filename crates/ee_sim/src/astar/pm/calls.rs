//! The calls from the units: orders, cancels, waypoints.

use super::*;

/// Bounded searches can use the installed services even when another
/// operation has the queues. They give the queues back before searching.
pub(in crate::astar) struct Prepared<'a, T> {
    pub(in crate::astar) host: PathServices<'a>,
    pub(in crate::astar) queues: Option<(Running, T)>,
}

impl<'a, T> Prepared<'a, T> {
    pub(in crate::astar) fn into_manager(self) -> Option<(PathServices<'a>, Running, T)> {
        let (running, inputs) = self.queues?;
        Some((self.host, running, inputs))
    }
}

/// Bind the opening queue phase to the current installation and recording.
pub(in crate::astar) fn prepare_path<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>) -> T,
    sim_world: &mut crate::World,
) -> Option<Prepared<'a, T>> {
    prepare_path_with_input(owner, |_| (), |world, manager, host, _| prepare(world, manager, host), sim_world).1
}

/// [`prepare_path`] for the tick's path stage ([`open_path_in_stage`]).
pub(super) fn prepare_path_in_stage<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>) -> T,
    sim_world: &mut crate::World,
) -> Option<Prepared<'a, T>> {
    let std::ops::ControlFlow::Continue(((), prepared)) = open_path_in_stage(
        owner,
        Claim::New,
        |_| std::ops::ControlFlow::Continue::<std::convert::Infallible, _>(()),
        |world, running, host, _| running.edit(world, |world, m| prepare(world, m, host)),
        sim_world,
    );
    prepared
}

/// Resolve search inputs and apply order edits before checking availability.
/// A unit attempts its path even when an outer call owns the queues, and
/// bounded callers still need the selected map when there is no manager.
pub(in crate::astar) fn prepare_path_with_input<'a, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> I,
    prepare: impl FnOnce(&mut crate::World, &mut PathManager, &PathServices<'a>, &I) -> T,
    sim_world: &mut crate::World,
) -> (I, Option<Prepared<'a, T>>) {
    let std::ops::ControlFlow::Continue(result) = open_path(
        owner,
        Claim::New,
        |world| std::ops::ControlFlow::Continue::<std::convert::Infallible, _>(begin(world)),
        |world, running, host, input| running.edit(world, |world, m| prepare(world, m, host, input)),
        sim_world,
    );
    result
}

/// A synchronous answer can finish in this edit, before detaching a
/// manager or constructing services. Callback work uses the same borrow
/// to bind its inputs to the generation it takes.
pub(super) fn open_path<'a, B, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    claim: Claim<'_>,
    begin: impl FnOnce(&mut crate::World) -> std::ops::ControlFlow<B, I>,
    prepare: impl FnOnce(&mut crate::World, &Running, &PathServices<'a>, &I) -> Option<T>,
    sim_world: &mut crate::World,
) -> std::ops::ControlFlow<B, (I, Option<Prepared<'a, T>>)> {
    owner.update_in(sim_world, |world| open_path_in_stage(owner, claim, begin, prepare, world))
}

/// [`open_path`] for the tick's path stage, which presents its outputs itself when it ends: an earlier delivery would
/// give a notice queued by the first one a wave before the area interval.
fn open_path_in_stage<'a, B, I, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    claim: Claim<'_>,
    begin: impl FnOnce(&mut crate::World) -> std::ops::ControlFlow<B, I>,
    prepare: impl FnOnce(&mut crate::World, &Running, &PathServices<'a>, &I) -> Option<T>,
    world: &mut crate::World,
) -> std::ops::ControlFlow<B, (I, Option<Prepared<'a, T>>)> {
    use std::ops::ControlFlow::Continue;
    // A dropped capture cannot borrow World during unwinding. Retire
    // its pins before the next operation on this installation.
    if let Some(installed) = &mut world.path_manager {
        for request in installed.captured.abandoned() {
            request::release_in(world, request);
        }
    }
    let input = begin(world)?;
    let Some(installed) = world.path_manager.as_mut() else {
        return Continue((input, None));
    };
    let host = PathServices { owner, recording: installed.recording.clone() };
    let reservation = match claim {
        Claim::New => installed.reserve(),
        Claim::Resume(previous) => previous.owns(installed).then(|| previous.clone()),
        Claim::Reclaim(running) => running.same_installation(installed).then(|| {
            assert!(installed.manager.is_some(), "nested path operation returned its queues");
            installed.reserved = Arc::downgrade(&running.token);
            running.clone()
        }),
    };
    let queues = reservation.and_then(|running| {
        let inputs = prepare(world, &running, &host, &input)?;
        Some((running, inputs))
    });
    Continue((input, Some(Prepared { host, queues })))
}

/// One of the manager's calls with its inputs (the C++ `EEPathManager` entry points): tiles as `(x, y)`, units,
/// requests by handle, flags and route planners by value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCall {
    Reset,
    Clear,
    FreePaths,
    RequestPendingPaths,
    SetRegionUpdates {
        on: bool,
        now: bool,
    },
    CancelPaths {
        unit: Option<UnitHandle>,
        auto_paths: bool,
    },
    CancelAutoPathRequest {
        request: PathRequestId,
    },
    CompletePath {
        unit: Option<UnitHandle>,
    },
    CompleteAutoPath {
        request: PathRequestId,
    },
    HasAutoPath {
        unit: Option<UnitHandle>,
    },
    IsPathDone {
        unit: Option<UnitHandle>,
    },
    /// `GetPathGoal`
    PathGoal {
        unit: Option<UnitHandle>,
    },
    /// `RequestPath`: `flags` an `EECPASGFlags`
    RequestPath {
        player: i64,
        from: (i32, i32),
        to: (i32, i32),
        flags: crate::astar::request::EePathAsgFlags,
        kind: MachineType,
        revs: i64,
        modifier: Option<super::super::modifier_obj::GraphPlanner>,
        unlimited: bool,
    },
    RequestUnitPath {
        unit: Option<UnitHandle>,
        from: (i32, i32),
        to: (i32, i32),
        unlimited: bool,
        revs: i64,
        graph: bool,
        modifier: Option<super::super::modifier_obj::GraphPlanner>,
        arg8: bool,
    },
    /// `AddPending`: unit id `unit` waits for the map to ask its path to `tile`
    AddPending {
        unit: u32,
        tile: (i32, i32),
    },
}

/// A call's answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathReply {
    Done,
    /// `HasAutoPath`, `IsPathDone`
    Flag(bool),
    /// `GetPathGoal`: the goal tile of the unit's queued tile search
    Goal(Option<(i32, i32)>),
    /// `RequestPath`: the request (one reference, the caller's)
    Request(Option<PathRequestId>),
}

impl PathReply {
    /// The answer of `HasAutoPath` or `IsPathDone` (false for the others).
    pub fn flag(self) -> bool {
        matches!(self, PathReply::Flag(true))
    }

    /// The request of `RequestPath` (`None` for the others).
    pub fn request(self) -> Option<PathRequestId> {
        match self {
            PathReply::Request(r) => r,
            _ => None,
        }
    }
}

/// Only the inputs needed by operations which cannot call out. The unit
/// lookup precedes the queue borrow. An empty queue never claims a warning.
#[derive(Clone, Copy)]
enum QueueOp {
    NoWork,
    HasAutoPath(Option<UnitHandle>, u32),
    IsPathDone(Option<UnitHandle>, u32),
    PathGoal(Option<UnitHandle>, u32),
    SetRegionUpdates { on: bool, now: bool, clock: PathClock },
    AddPending(Pending),
}

impl QueueOp {
    pub(super) fn read(world: &crate::World, call: PathCall) -> Option<Self> {
        let id = |unit| super::super::pm_host::unit_id_in(world, unit);
        let queues = world.path_manager.as_ref().and_then(Installed::queues);
        Some(match call {
            // Empty queues need neither unit lookups nor release callbacks.
            // Captured calls still open and finish their normal PMRQ scope.
            PathCall::FreePaths | PathCall::CompletePath { .. }
                if queues.is_some_and(|m| m.paths.is_empty() && m.auto_paths.is_empty()) =>
            {
                Self::NoWork
            }
            PathCall::RequestPendingPaths if queues.is_some_and(|m| m.pending.is_empty()) => Self::NoWork,
            PathCall::CancelPaths { auto_paths, .. }
                if queues.is_some_and(|m| m.paths.is_empty() && (!auto_paths || m.auto_paths.is_empty())) =>
            {
                Self::NoWork
            }
            // Initial idle can cancel paths before the new unit joins the
            // roster. A nonnull unlisted unit cannot match any node (holds).
            // Keep stale handles on the normal diagnostic path, and still
            // let PMRQ record the original cancellation and its queue snapshot.
            PathCall::CancelPaths { unit, .. }
                if world
                    .units()
                    .get_by_handle(unit)
                    .is_some_and(|u| u.rts.unit_id == crate::units::store::EE_UNIT_ID_UNLISTED) =>
            {
                Self::NoWork
            }
            PathCall::HasAutoPath { unit } => Self::HasAutoPath(unit, id(unit)),
            PathCall::IsPathDone { unit } => Self::IsPathDone(unit, id(unit)),
            PathCall::PathGoal { unit } => Self::PathGoal(unit, id(unit)),
            PathCall::SetRegionUpdates { on, now } => Self::SetRegionUpdates {
                on,
                now,
                clock: if on { PathClock::read(world) } else { PathClock::default() },
            },
            PathCall::AddPending { unit, tile } => Self::AddPending(Pending { unit, x: tile.0, y: tile.1 }),
            _ => return None,
        })
    }

    pub(super) fn apply(self, m: &mut PathManager) -> (PathReply, Option<UnitHandle>) {
        let missing = |unit: Option<UnitHandle>, id, empty: bool| unit.filter(|_| !empty && id == EE_PATH_NO_UNIT);
        match self {
            Self::NoWork => (PathReply::Done, None),
            Self::HasAutoPath(unit, id) => {
                (PathReply::Flag(m.has_auto_path(unit, id)), missing(unit, id, m.auto_paths.is_empty()))
            }
            Self::IsPathDone(unit, id) => {
                (PathReply::Flag(m.is_path_done(unit, id)), missing(unit, id, m.paths.is_empty()))
            }
            Self::PathGoal(unit, id) => (PathReply::Goal(m.path_goal(unit, id)), missing(unit, id, m.paths.is_empty())),
            Self::SetRegionUpdates { on, now, clock } => {
                m.set_region_updates(clock, on, now);
                (PathReply::Done, None)
            }
            Self::AddPending(pending) => {
                m.pending.push(pending);
                (PathReply::Done, None)
            }
        }
    }
}

/// The same short-circuit order as the corresponding PMRQ calls.
pub(crate) enum WaypointProbe {
    Last,
    Empty,
    Advance,
}

/// A partial path must not be extended while the manager is still
/// computing its continuation. This read must also work during capture.
pub(crate) fn pending_route(step: &crate::units::step::UnitStep<'_>) -> bool {
    let unit = step.handle;
    step.world
        .path_manager
        .as_ref()
        .and_then(|m| m.queues())
        .is_some_and(|m| !m.is_path_done(unit, step.id) || m.has_auto_path(unit, step.id))
}

impl WaypointProbe {
    /// Only use the caller's live identity. Captures and missing-unit
    /// diagnostics must still leave the world before calling their writers.
    pub(crate) fn check(self, step: &mut crate::units::step::UnitStep<'_>) -> Option<bool> {
        if step.capture || step.key.is_none() || step.id == EE_PATH_NO_UNIT {
            return None;
        }
        let manager = step.world.path_manager.as_mut()?.queues_mut()?;
        let unit = step.handle;
        let done = QueueOp::IsPathDone(unit, step.id);
        let auto = QueueOp::HasAutoPath(unit, step.id);
        Some(match self {
            Self::Last => done.apply(manager).0.flag(),
            Self::Empty => auto.apply(manager).0.flag() && done.apply(manager).0.flag(),
            Self::Advance => done.apply(manager).0.flag() && !auto.apply(manager).0.flag(),
        })
    }
}

/// A request is allocated with its queue ID and graph dimensions before
/// starting a search. Other callbacks can replace the queues only afterwards.
pub(super) enum CallPlan {
    Graph {
        start: GraphStart,
        spec: GraphSpec,
        revs: i64,
    },
    Unit {
        input: UnitStart,
        options: PathOptions,
        missing: super::super::pm_host::MissingUnit,
        pending_remaining: Option<usize>,
    },
    Callbacks(PathCall),
}

impl PathManager {
    pub(super) fn prepare_call(&mut self, world: &mut crate::World, c: PathCall) -> Option<CallPlan> {
        use crate::units::step::UnitStep;
        use PathCall as C;
        Some(match c {
            // When outputs can change the walker, sample only after delivery.
            C::RequestUnitPath { unit, from, to, unlimited, revs, graph, modifier, arg8 } if !world.has_outputs() => {
                let (input, missing) =
                    UnitStart::prepare(UnitStep::for_tick(world, unit), PathOrigin::Explicit { from, to, graph })?;
                let options = PathOptions { unlimited, revs, modifier, arg8 };
                CallPlan::Unit { input, options, missing, pending_remaining: None }
            }
            C::RequestPendingPaths if !world.has_outputs() => {
                // Walk backwards up to the first search. Its callbacks may replace
                // any remaining walker, so defer resolving the rest until it returns.
                for (i, p) in self.pending.iter().enumerate().rev() {
                    let Some(unit) = super::super::pm_host::saved_unit(world, p.unit) else { continue };
                    let origin = PathOrigin::Pending { to: (p.x, p.y) };
                    if let Some((input, missing)) = UnitStart::prepare(UnitStep::for_tick(world, unit), origin) {
                        return Some(CallPlan::Unit {
                            input,
                            options: PathOptions::RESUME,
                            missing,
                            pending_remaining: Some(i),
                        });
                    }
                }
                self.pending.clear();
                return None;
            }
            C::RequestPath { player, from, to, flags, kind, revs, modifier, unlimited } => {
                let player = player as i32;
                let (request, count) =
                    request::new_graph(world, self.next_request_id, player, from.into(), to.into(), &flags.flags);
                self.next_request_id = self.next_request_id.wrapping_add(1);
                let start = GraphStart {
                    target: GraphTarget { unit: None, request: Some(request) },
                    modifier,
                    tiles: [from, to],
                    player,
                    unlimited,
                };
                CallPlan::Graph { start, spec: GraphSpec { kind, count }, revs }
            }
            _ => CallPlan::Callbacks(c),
        })
    }

    /// Every free node released its walker before entering the pool.
    /// A group can replace its request and reset the other fields without
    /// any unit callbacks, preserving the two words retained on reuse.
    fn admit_group(&mut self, world: &mut crate::World, plan: &CallPlan) -> Option<PathReply> {
        let &CallPlan::Graph { start, spec, revs } = plan else { return None };
        if self.free.last().is_some_and(|&n| self.node(n).unit != EE_PATH_NO_UNIT) {
            return None;
        }
        let request = start.target.request;
        let (machine, to, running) = super::super::graph_search::GraphSearch::quiet_group(
            world,
            &mut self.spare_graphs,
            spec,
            start,
            revs,
            &self.record,
        )?;
        if running {
            let n = self.take_node();
            let node = self.node_mut(n);
            request::NodeRequests { previous: node.request, next: request }.apply(world);
            node.reset_search();
            node.request = request;
            node.graph_machine = Some(machine);
            node.tile = to;
            node.passes = 1;
            self.auto_paths.push_back(n);
        } else {
            let (end, search) = (MachineEnd::FinishRequest(request), SearchId::Graph(machine));
            let pending = self.retire_in(world, end, search, None, Queue::Graph.room(self));
            debug_assert!(pending.is_none());
        }
        Some(PathReply::Request(request))
    }

    /// Execute searches and other callbacks after the opening borrow.
    pub(super) fn run_plan(
        &mut self,
        host: &mut dyn PathHost,
        plan: CallPlan,
        sim_world: &mut crate::World,
    ) -> PathReply {
        use PathCall as C;
        let c = match plan {
            CallPlan::Graph { start, spec, revs } => {
                self.start_graph_path(host, start, spec, revs, sim_world);
                return PathReply::Request(start.target.request);
            }
            CallPlan::Unit { input, options, missing, pending_remaining } => {
                missing.emit();
                self.start_unit_path(host, input, options, sim_world);
                if let Some(remaining) = pending_remaining {
                    self.resume_pending(host, remaining, sim_world);
                }
                return PathReply::Done;
            }
            CallPlan::Callbacks(c) => c,
        };
        match c {
            C::Reset => self.reset(host, sim_world),
            C::Clear => self.clear(host, sim_world),
            C::FreePaths => self.free_paths(host, sim_world),
            C::RequestPendingPaths => self.request_pending_paths(host, sim_world),
            C::CancelPaths { unit, auto_paths } => self.cancel_paths(host, unit, auto_paths, sim_world),
            C::CancelAutoPathRequest { request } => self.cancel_auto_path_request(host, request, sim_world),
            C::CompletePath { unit } => self.complete_path(host, unit, sim_world),
            C::CompleteAutoPath { request } => self.complete_auto_path(host, request, sim_world),
            C::RequestUnitPath { unit, from, to, unlimited, revs, graph, modifier, arg8 } => {
                self.request_unit_path(host, unit, from, to, unlimited, revs, graph, modifier, arg8, sim_world)
            }
            C::RequestPath { .. }
            | C::AddPending { .. }
            | C::HasAutoPath { .. }
            | C::IsPathDone { .. }
            | C::PathGoal { .. }
            | C::SetRegionUpdates { .. } => unreachable!("borrowed path operation"),
        }
        PathReply::Done
    }
}

/// The game's manager's call `c` in its PMRQ scope; [`PathReply::Done`] before the manager is made.
pub fn call(owner: &dyn crate::world::game_hooks::GameWorld, c: PathCall, sim_world: &mut crate::World) -> PathReply {
    run_call(owner, |_| Some((c, ())), sim_world).map_or(PathReply::Done, |completed| completed.reply)
}

/// Apply the unit's order and take the opening queue snapshot in one edit.
/// The order is already committed if the manager cannot accept the call.
pub(crate) fn issue_order(
    owner: &dyn crate::world::game_hooks::GameWorld,
    order: impl FnOnce(&mut crate::World) -> Option<PathCall>,
    finish: impl FnOnce(&mut crate::World),
    sim_world: &mut crate::World,
) {
    consume_call(
        owner,
        |world| ControlFlow::Continue((order(world).map(|c| (c, ())), ())),
        |world, _, ()| finish(world),
        sim_world,
    );
}

/// Load a pending path by resolving the unit ID when taking its path queues.
pub(crate) fn restore_pending(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    tile: (i32, i32),
    sim_world: &mut crate::World,
) {
    drop(run_call(
        owner,
        |world| {
            let unit = world.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id);
            Some((PathCall::AddPending { unit, tile }, ()))
        },
        sim_world,
    ));
}

/// Drop the capture's request references before returning the queues.
pub(super) struct Completed<'a, T> {
    scope: Option<super::super::pm_capture::Scope<'a>>,
    pub(super) running: Option<Running>,
    pub(super) reply: PathReply,
    data: T,
}

/// A queue answer needs no reservation. Keep diagnostics outside the
/// borrow, even when no PMRQ writer is attached.
enum Opening<T> {
    Answer(Option<(PathReply, T)>, Option<UnitHandle>),
    Start(PathCall, T, Option<QueueOp>),
}

fn opening<T>(world: &mut crate::World, input: Option<(PathCall, T)>) -> Opening<T> {
    let Some((call, data)) = input else { return Opening::Answer(None, None) };
    if let PathCall::CancelAutoPathRequest { request } | PathCall::CompleteAutoPath { request } = call {
        let Some(installed) = world.path_manager.as_mut() else { return Opening::Answer(None, None) };
        if !installed.recording.active() {
            let Some(claim) = installed.reserve() else { return Opening::Answer(None, None) };
            let complete = matches!(call, PathCall::CompleteAutoPath { .. });
            if claim.edit(world, |world, manager| manager.settle_group(world, request, complete)) == Some(true) {
                return Opening::Answer(Some((PathReply::Done, data)), None);
            }
        }
    }
    let operation = QueueOp::read(world, call);
    if let Some(op) = operation {
        let Some(installed) = world.path_manager.as_mut() else { return Opening::Answer(None, None) };
        if !installed.recording.active() || matches!(op, QueueOp::AddPending(_)) {
            let Some(manager) = installed.queues_mut() else { return Opening::Answer(None, None) };
            let (reply, missing) = op.apply(manager);
            return Opening::Answer(Some((reply, data)), missing);
        }
    }
    Opening::Start(call, data, operation)
}

/// Read the caller's inputs alongside the queues. Keep the queues unavailable
/// to reentrant calls through the final PMRQ write and reference releases.
pub(super) fn run_call<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> Option<(PathCall, T)>,
    sim_world: &mut crate::World,
) -> Option<Completed<'a, T>> {
    run_prepared(
        owner,
        |world| {
            let input = begin(world);
            opening(world, input)
        },
        sim_world,
    )
}

/// A quiet answer can be consumed in the same edit, with the queues still
/// installed. Pending outputs, diagnostics or a PMRQ writer must run first.
/// Keep the caller's continuation state even when a busy or replaced
/// manager cannot supply the reply and its associated data. A caller
/// that needs no queue work can return directly from the opening edit.
pub(crate) fn consume_call<T, S, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> ControlFlow<R, (Option<(PathCall, T)>, S)>,
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>, S) -> R,
    sim_world: &mut crate::World,
) -> R {
    let mut deferred = None;
    let mut ready = None;
    let result = run_prepared(
        owner,
        |world| {
            let (input, state) = match begin(world) {
                ControlFlow::Break(result) => {
                    ready = Some(result);
                    return Opening::Answer(None, None);
                }
                ControlFlow::Continue(input) => input,
            };
            match opening(world, input) {
                Opening::Answer(answer, None) if !world.has_outputs() => {
                    ready = Some(consume(world, answer, state));
                    Opening::Answer(None, None)
                }
                other => {
                    deferred = Some((consume, state));
                    other
                }
            }
        },
        sim_world,
    );
    owner.flush_outputs_in(sim_world);
    match ready {
        Some(result) => result,
        None => {
            let (consume, state) = deferred.unwrap();
            retire_call(owner, result, |world, answer| consume(world, answer, state), sim_world)
        }
    }
}

fn run_prepared<'a, T>(
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    begin: impl FnOnce(&mut crate::World) -> Opening<T>,
    sim_world: &mut crate::World,
) -> Option<Completed<'a, T>> {
    use std::ops::ControlFlow::{Break, Continue};
    let mut scope = None;
    let opened = open_path(
        owner,
        Claim::New,
        |world| match begin(world) {
            Opening::Answer(answer, missing) => Break(
                answer.map(|(reply, data)| (reply, data, super::super::pm_host::MissingUnit::record(world, missing))),
            ),
            Opening::Start(call, data, operation) => Continue((call, data, operation)),
        },
        |world, running, host, &(call, _, operation)| {
            running.advance(world, |world, m| {
                scope = super::super::pm_capture::open_call(world, m, host.owner, &call);
                let (reply, missing) = if let Some(op) = operation {
                    op.apply(m)
                } else if let Some(plan) = m.prepare_call(world, call) {
                    let Some(reply) = m.admit_group(world, &plan) else { return Continue(plan) };
                    debug_assert!(scope.is_none());
                    (reply, None)
                } else {
                    (PathReply::Done, None)
                };
                if let Some(s) = &mut scope {
                    s.finish(world, m, Some((&call, &reply)));
                }
                Break((reply, super::super::pm_host::MissingUnit::record(world, missing)))
            })
        },
        sim_world,
    );
    let ((c, data, _), prepared) = match opened {
        Break(answer) => {
            let (reply, data, missing) = answer?;
            missing.emit();
            return Some(Completed { scope: None, running: None, reply, data });
        }
        Continue(detached) => detached,
    };
    let (host, running, action) = prepared?.into_manager()?;
    let reply = match action {
        Break((reply, missing)) => {
            missing.emit();
            reply
        }
        Continue((plan, manager)) => Detached { running: running.clone(), manager, host }.run_then(
            |m, host, sim_world| m.run_plan(host, plan, sim_world),
            |world, m, reply| {
                if let Some(s) = scope.as_mut() {
                    s.finish(world, m, Some((&c, &reply)));
                }
                reply
            },
            sim_world,
        )?,
    };
    if let Some(s) = &scope {
        s.commit(sim_world);
    }
    // A PMRQ writer can replace the session before the reply is consumed.
    (running.generation.strong_count() != 0).then_some(Completed { scope, running: Some(running), reply, data })
}

/// Consume the reply in the same edit that retires the capture references.
/// The caller sees the post-writer state and the restored manager. A missing
/// or busy manager still permits cleanup and fallback queries.
pub(crate) fn call_then<T, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    inputs: impl FnOnce(&crate::World) -> (PathCall, T),
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>) -> R,
    sim_world: &mut crate::World,
) -> R {
    consume_call(
        owner,
        |world| {
            // Lazy inputs can require a live unit. Skip the lookup when a
            // nested call holds the queues, but still run the consumer.
            ControlFlow::Continue((world.path_manager.as_ref().and_then(|m| m.queues()).map(|_| inputs(world)), ()))
        },
        |world, answer, ()| consume(world, answer),
        sim_world,
    )
}

pub(super) fn retire_call<T, R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    mut result: Option<Completed<'_, T>>,
    consume: impl FnOnce(&mut crate::World, Option<(PathReply, T)>) -> R,
    sim_world: &mut crate::World,
) -> R {
    result = result.filter(|c| c.running.as_ref().is_none_or(|r| r.generation.strong_count() != 0));
    let held = result.as_mut().and_then(|c| c.scope.as_mut()).map(|scope| scope.take_requests());
    request::release_then(
        owner,
        held.into_iter().flatten(),
        |world| {
            let reply = result.map(|completed| {
                if let Some(scope) = &completed.scope {
                    scope.settle(world);
                }
                drop(completed.scope);
                drop(completed.running);
                (completed.reply, completed.data)
            });
            consume(world, reply)
        },
        sim_world,
    )
}

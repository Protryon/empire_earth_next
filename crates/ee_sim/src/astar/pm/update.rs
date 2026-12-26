//! A tick of the searches, and the repair of a sector.

use super::*;

/// A tick releases the World for searches and for each reentrant unit
/// notification. Only this outer guard holds services and capture cleanup.
pub struct PathUpdate<'a> {
    pub(super) scope: Option<super::super::pm_capture::Scope<'a>>,
    pub(super) running: Running,
    pub(super) owner: &'a dyn crate::world::game_hooks::GameWorld,
    pub(super) work: Option<Work>,
}

pub(super) enum Work {
    Graphs(QueuePass),
    Tiles(u32, QueuePass),
    Stranded { unit: UnitHandle, remaining: std::vec::IntoIter<i32> },
    Rebuild(u32),
}

/// Reconsider only the work downstream of a callback. A changed clock,
/// roster or queue must be observed before deciding what happens next.
pub(super) enum Resume {
    AfterGraphs,
    Prune { history: bool, regions: bool },
    AfterStranded(std::vec::IntoIter<i32>),
}

pub(super) enum PathEdit {
    Report { unit: UnitHandle, remaining: std::vec::IntoIter<i32> },
    Rebuild(u32),
}

type WorkResult = std::ops::ControlFlow<PathEdit, Option<Resume>>;

impl Work {
    pub(super) fn first(m: &PathManager, time: u32) -> Option<Self> {
        if m.auto_paths.is_empty() {
            Self::tiles(m, time)
        } else {
            Some(Self::Graphs(QueuePass::default()))
        }
    }

    pub(super) fn tiles(m: &PathManager, time: u32) -> Option<Self> {
        if m.paths.is_empty() {
            Self::regions(m, time)
        } else {
            Some(Self::Tiles(time, QueuePass::default()))
        }
    }

    fn can_repair(m: &PathManager) -> bool {
        m.updating_regions && m.auto_paths.is_empty()
    }

    pub(super) fn regions(m: &PathManager, time: u32) -> Option<Self> {
        (Self::can_repair(m) && m.next_region_time <= time).then_some(Self::Rebuild(time))
    }

    fn after_graphs(m: &PathManager) -> Option<Resume> {
        (!m.paths.is_empty() || Self::can_repair(m)).then_some(Resume::AfterGraphs)
    }

    fn after_tiles(m: &mut PathManager, time: u32) -> Option<Resume> {
        let (history, regions) = m.record.due(time);
        (history || regions || Self::can_repair(m)).then_some(Resume::Prune { history, regions })
    }

    /// A pass which reaches its budget or empties its queue has no host
    /// continuation. Keep both scheduling and capture closure in this edit.
    pub(super) fn advance(&mut self, world: &mut crate::World, m: &mut PathManager) -> Option<WorkResult> {
        use std::ops::ControlFlow::{Break, Continue};
        match self {
            Self::Graphs(pass) => pass.advance(Queue::Graph, world, m).then(|| Continue(Self::after_graphs(m))),
            Self::Tiles(time, pass) => {
                pass.advance(Queue::Tile, world, m).then(|| Continue(Self::after_tiles(m, *time)))
            }
            Self::Rebuild(time) => Some(Break(PathEdit::Rebuild(*time))),
            Self::Stranded { .. } => None,
        }
    }

    pub(super) fn run(self, m: &mut PathManager, host: &mut dyn PathHost, sim_world: &mut crate::World) -> WorkResult {
        use std::ops::ControlFlow::{Break, Continue};
        Continue(match self {
            Self::Graphs(pass) => {
                if !pass.run(Queue::Graph, m, host, sim_world) {
                    return Continue(None);
                }
                Self::after_graphs(m)
            }
            Self::Tiles(time, pass) => {
                if !pass.run(Queue::Tile, m, host, sim_world) {
                    return Continue(None);
                }
                Self::after_tiles(m, time)
            }
            Self::Stranded { unit, remaining } => {
                m.cancel_paths(host, Some(unit), true, sim_world);
                return Break(PathEdit::Report { unit, remaining });
            }
            Self::Rebuild(time) => return Break(PathEdit::Rebuild(time)),
        })
    }
}

impl PathManager {
    pub(super) fn finish_repair(&mut self, time: u32, done: bool) {
        if done {
            self.updating_regions = false;
        } else {
            self.next_region_time = time.wrapping_add(100);
        }
    }
}

impl Resume {
    pub(super) fn read(self, world: &crate::World, m: &mut PathManager, clock: PathClock) -> Option<Work> {
        let mut remaining = match self {
            Self::AfterGraphs => return Work::tiles(m, clock.time),
            Self::Prune { history, regions } => {
                if history {
                    m.record.prune_history(clock.time, clock.loading);
                }
                if !regions {
                    return Work::regions(m, clock.time);
                }
                m.record.prune_regions(clock.loading).into_iter()
            }
            Self::AfterStranded(ids) => ids,
        };
        for id in remaining.by_ref() {
            if let Some(unit) = super::super::pm_host::saved_unit(world, SavedUnitId::new(id as u32)) {
                return Some(Work::Stranded { unit, remaining });
            }
        }
        Work::regions(m, clock.time)
    }
}

/// Sector captures can reenter the manager. Release the reservation in
/// the opening edit, then finish in the same installation after the writer.
#[must_use]
pub struct SectorRepair<'a, 'owner> {
    running: &'a Running,
    scope: Option<&'a mut super::super::pm_capture::Scope<'owner>>,
    time: u32,
    phase: std::ops::ControlFlow<bool, super::super::cm_passes::Repair>,
}

#[must_use]
pub struct SectorOutput<'a, 'owner> {
    running: &'a Running,
    scope: Option<&'a mut super::super::pm_capture::Scope<'owner>>,
    time: u32,
    output: super::super::cm_passes::RepairOutput,
}

impl<'a, 'owner> SectorRepair<'a, 'owner> {
    pub(super) fn start(
        running: &'a Running,
        time: u32,
        scope: Option<&'a mut super::super::pm_capture::Scope<'owner>>,
    ) -> Self {
        Self { running, time, scope, phase: std::ops::ControlFlow::Continue(Default::default()) }
    }

    pub(super) fn advance(self, world: &mut crate::World) -> Option<SectorOutput<'a, 'owner>> {
        use std::ops::ControlFlow::{Break, Continue};
        let installed = world.path_manager.as_mut()?;
        if !self.running.same_installation(installed) {
            return None;
        }
        if self.running.owns(installed) {
            installed.reserved = Weak::new();
        }
        match self.phase {
            Continue(repair) => {
                installed.queues()?;
                Some(SectorOutput {
                    running: self.running,
                    scope: self.scope,
                    time: self.time,
                    output: repair.advance(world),
                })
            }
            Break(done) => {
                installed.queues_mut()?.finish_repair(self.time, done);
                installed.reserved = Arc::downgrade(&self.running.token);
                if let Some(scope) = self.scope {
                    scope.finish(world, world.path_manager.as_ref()?.manager.as_ref()?, None);
                }
                None
            }
        }
    }
}

impl<'a, 'owner> SectorOutput<'a, 'owner> {
    /// Only the writer runs here. The driver's next edit either resumes the
    /// flood or commits the result against the live, possibly changed queues.
    pub fn commit(self) -> Option<SectorRepair<'a, 'owner>> {
        let phase = self.output.commit();
        (self.running.generation.strong_count() != 0).then_some(SectorRepair {
            running: self.running,
            scope: self.scope,
            time: self.time,
            phase,
        })
    }
}

#[must_use]
pub(super) struct PathSchedule<'a, 'owner> {
    pub(super) running: &'a Running,
    pub(super) work: &'a mut Option<Work>,
    pub(super) scope: Option<&'a mut super::super::pm_capture::Scope<'owner>>,
    pub(super) resume: Option<Resume>,
}

impl PathSchedule<'_, '_> {
    pub(super) fn publish(&mut self, world: &crate::World, m: &PathManager, next: Option<Work>) {
        *self.work = next;
        if self.work.is_none() {
            if let Some(scope) = self.scope.take() {
                scope.finish(world, m, None);
            }
        }
    }
}

#[must_use]
pub enum PathMutation<'a, 'owner> {
    Schedule(PathBatch<'a, 'owner>),
    Repair(SectorRepair<'a, 'owner>),
}

pub struct PathBatch<'a, 'owner> {
    pub(super) schedule: PathSchedule<'a, 'owner>,
    pub(super) report: Option<UnitHandle>,
}

impl<'a, 'owner> PathMutation<'a, 'owner> {
    pub fn advance(self, world: &mut crate::World) -> Option<SectorOutput<'a, 'owner>> {
        let PathBatch { mut schedule, mut report } = match self {
            Self::Repair(repair) => return repair.advance(world),
            Self::Schedule(batch) => batch,
        };
        let running = schedule.running;
        let time = running.edit(world, |world, m| loop {
            if let Some(unit) = report.take() {
                crate::cp::player_ops::unit_stranded(world, unit);
            }
            let next = schedule.resume.take().and_then(|resume| resume.read(world, m, PathClock::read(world)));
            match next {
                Some(Work::Stranded { unit, remaining }) if m.paths.is_empty() && m.auto_paths.is_empty() => {
                    report = Some(unit);
                    schedule.resume = Some(Resume::AfterStranded(remaining));
                }
                Some(Work::Rebuild(time)) => break Some(time),
                next => {
                    schedule.publish(world, m, next);
                    break None;
                }
            }
        })??;
        SectorRepair::start(running, time, schedule.scope).advance(world)
    }
}

impl<'a> PathUpdate<'a> {
    pub fn begin(owner: &'a dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> Option<Self> {
        let (_, running, (scope, work)) = prepare_path_in_stage(
            owner,
            |world, m, host| {
                let mut scope = super::super::pm_capture::open_update(world, m, host.owner);
                let time = if m.auto_paths.is_empty() && (!m.paths.is_empty() || m.updating_regions) {
                    PathClock::read(world).time
                } else {
                    0
                };
                let work = Work::first(m, time);
                if work.is_none() {
                    if let Some(s) = scope.as_mut() {
                        s.finish(world, m, None);
                    }
                }
                (scope, work)
            },
            sim_world,
        )?
        .into_manager()?;
        Some(Self { scope, running, owner, work })
    }

    /// Quiet passes and detached actions share the same closing decisions.
    /// Recheck the clock only after a callback may have changed it.
    fn run_work(&mut self, mut work: Work, sim_world: &mut crate::World) -> Option<WorkResult> {
        use std::ops::ControlFlow::{Break, Continue};
        let mut finish = |world: &mut crate::World, m: &mut PathManager, result: WorkResult| {
            match result {
                Continue(Some(Resume::AfterGraphs)) => {
                    self.work = Work::tiles(m, PathClock::read(world).time);
                }
                Continue(Some(Resume::Prune { history: true, regions: false })) if !Work::can_repair(m) => {
                    let clock = PathClock::read(world);
                    m.record.prune_history(clock.time, clock.loading);
                }
                Continue(None) => {}
                other => return other,
            }
            if self.work.is_none() {
                if let Some(scope) = &mut self.scope {
                    scope.finish(world, m, None);
                }
            }
            Continue(None)
        };
        let outcome = Detached::prepare(
            self.owner,
            Claim::Resume(&self.running),
            |world, m| match work.advance(world, m) {
                Some(result) => Break(finish(world, m, result)),
                None => Continue(()),
            },
            sim_world,
        )?;
        match outcome {
            Break(result) => Some(result),
            Continue(((), action)) => {
                action.run_then(|m, host, sim_world| work.run(m, host, sim_world), finish, sim_world)
            }
        }
    }

    /// Only a sector repair or a stranded-unit report needs the caller
    /// to open a separate mutable phase.
    pub fn run(&mut self, sim_world: &mut crate::World) -> Option<PathMutation<'_, 'a>> {
        use std::ops::ControlFlow::{Break, Continue};
        if self.running.generation.strong_count() == 0 {
            self.scope = None;
            return None;
        }
        while let Some(work) = self.work.take() {
            let result = self.run_work(work, sim_world);
            let (report, resume) = match result {
                Some(Continue(None)) => continue,
                Some(Continue(resume)) => (None, resume),
                Some(Break(PathEdit::Report { unit, remaining })) => {
                    (Some(unit), Some(Resume::AfterStranded(remaining)))
                }
                Some(Break(PathEdit::Rebuild(time))) => {
                    return Some(PathMutation::Repair(SectorRepair::start(&self.running, time, self.scope.as_mut())));
                }
                None => {
                    self.scope = None;
                    return None;
                }
            };
            let schedule =
                PathSchedule { running: &self.running, work: &mut self.work, scope: self.scope.as_mut(), resume };
            return Some(PathMutation::Schedule(PathBatch { schedule, report }));
        }
        if let Some(mut scope) = self.scope.take() {
            scope.commit(sim_world);
            scope.release(sim_world);
        }
        None
    }
}

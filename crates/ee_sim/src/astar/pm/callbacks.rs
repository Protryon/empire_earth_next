//! The queues while the game is called back.

use super::*;

/// A reservation carries no simulation data. The manager remains installed
/// between a tick's phases, during deferred load fixups and through PMRQ IO.
#[derive(Clone)]
pub(in crate::astar) struct Running {
    pub(super) generation: Weak<()>,
    pub(super) token: Arc<()>,
}

pub(super) fn resumed<R>(result: std::thread::Result<R>) -> R {
    match result {
        Ok(r) => r,
        Err(panic) => resume_unwind(panic),
    }
}

impl Running {
    pub(super) fn same_installation(&self, installed: &Installed) -> bool {
        self.generation.ptr_eq(&Arc::downgrade(&installed.generation))
    }

    pub(super) fn owns(&self, installed: &Installed) -> bool {
        self.same_installation(installed) && installed.reserved.ptr_eq(&Arc::downgrade(&self.token))
    }

    /// Run the borrowed phase once. A completed operation or a panic
    /// returns the queues before the edit ends. Only a pending callback
    /// may carry them out, and only for the original installation.
    pub(super) fn advance<B, C>(
        &self,
        world: &mut crate::World,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> ControlFlow<B, C>,
    ) -> Option<ControlFlow<B, (C, PathManager)>> {
        use ControlFlow::{Break, Continue};
        let installed = world.path_manager.as_mut().filter(|i| self.owns(i))?;
        let mut manager = installed.manager.take()?;
        let result = catch_unwind(AssertUnwindSafe(|| body(world, &mut manager)));
        let destination = world.path_manager.as_mut().filter(|i| self.owns(i));
        let answer = match result {
            Ok(Continue(next)) => return destination.map(|_| Continue((next, manager))),
            Ok(Break(value)) => Ok(value),
            Err(panic) => Err(panic),
        };
        if let Some(installed) = destination {
            debug_assert!(installed.manager.is_none());
            installed.manager = Some(manager);
        }
        Some(Break(resumed(answer)))
    }

    pub(super) fn edit<T>(
        &self,
        world: &mut crate::World,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> T,
    ) -> Option<T> {
        self.advance(world, |world, m| ControlFlow::Break::<_, ()>(body(world, m)))?.break_value()
    }
}

pub(super) enum AfterCallback {
    Grow(Expansion),
    Spare { pool: u64, search: ReleasedSearch },
    Graph { machine: GraphSearchId, search: Box<super::super::graph_search::GraphSearch> },
}

#[derive(Clone, Copy)]
pub(super) enum Claim<'a> {
    New,
    Resume(&'a Running),
    Reclaim(&'a Running),
}

/// Only immediate actions take the queues past the opening edit. The tick
/// and the load queue hold reservations without detaching any state.
pub(super) struct Detached<'a> {
    pub(super) running: Running,
    pub(super) manager: PathManager,
    pub(super) host: PathServices<'a>,
}

impl<'a> Detached<'a> {
    pub(super) fn prepare<B, C>(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        claim: Claim<'_>,
        body: impl FnOnce(&mut crate::World, &mut PathManager) -> ControlFlow<B, C>,
        sim_world: &mut crate::World,
    ) -> Option<ControlFlow<B, (C, Self)>> {
        let ControlFlow::Continue(((), prepared)) = open_path(
            owner,
            claim,
            |_| ControlFlow::Continue::<std::convert::Infallible, _>(()),
            |world, running, _, _| running.advance(world, body),
            sim_world,
        );
        let (host, running, outcome) = prepared?.into_manager()?;
        #[cfg(test)]
        if outcome.is_continue() {
            owner.observe_phase(sim_world);
        }
        Some(outcome.map_continue(|(next, manager)| (next, Self { host, running, manager })))
    }

    pub(super) fn begin(
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        claim: Claim<'_>,
        after: Option<AfterCallback>,
        sim_world: &mut crate::World,
    ) -> Option<Self> {
        let ControlFlow::Continue(((), action)) = Self::prepare(
            owner,
            claim,
            |world, manager| {
                match after {
                    Some(AfterCallback::Grow(action)) => action.grow_after_run(world, manager),
                    Some(AfterCallback::Graph { machine, search }) => world.graph_searches.restore(machine, *search),
                    // Reset clears the old pool even without a new installation.
                    Some(AfterCallback::Spare { pool, search }) if manager.pool == pool => match search {
                        ReleasedSearch::Graph(machine, mut graph) => {
                            graph.reset_spare();
                            world.graph_searches.restore(machine, *graph);
                            manager.spare_graphs.push_back(machine);
                        }
                        ReleasedSearch::Tile(machine, tile) => {
                            world.tile_searches.restore_spare(machine, *tile);
                            manager.spare_paths.push_back(machine);
                        }
                    },
                    Some(AfterCallback::Spare { .. }) | None => {}
                }
                ControlFlow::Continue::<std::convert::Infallible, _>(())
            },
            sim_world,
        )?;
        Some(action)
    }

    pub(super) fn run<T>(
        self,
        body: impl FnOnce(&mut PathManager, &mut PathServices<'a>, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> Option<T> {
        self.run_then(body, |_, _, result| result, sim_world)
    }

    /// Restore before returning a reply or propagating a panic. Installations
    /// that changed during a host action cannot receive its queued work.
    pub(super) fn run_then<T, R>(
        self,
        body: impl FnOnce(&mut PathManager, &mut PathServices<'a>, &mut crate::World) -> T,
        finish: impl FnOnce(&mut crate::World, &mut PathManager, T) -> R,
        sim_world: &mut crate::World,
    ) -> Option<R> {
        let Self { running, mut manager, mut host } = self;
        let destination = Destination::Finish(&running);
        match catch_unwind(AssertUnwindSafe(|| body(&mut manager, &mut host, sim_world))) {
            Ok(value) => manager
                .publish(
                    host.owner,
                    destination,
                    |world, m| Some(catch_unwind(AssertUnwindSafe(|| finish(world, m, value)))),
                    sim_world,
                )
                .map(resumed),
            Err(panic) => {
                let _ = manager.publish(host.owner, destination, |_, _| Some(()), sim_world);
                resume_unwind(panic)
            }
        }
    }
}

pub(super) enum Destination<'a> {
    Detached,
    Finish(&'a Running),
    Callback { generation: &'a Weak<()>, saved: &'a mut Weak<()> },
}

impl<'a> Destination<'a> {
    pub(super) fn callback(generation: Option<&'a Weak<()>>, saved: &'a mut Weak<()>) -> Self {
        match generation {
            Some(generation) => Self::Callback { generation, saved },
            None => Self::Detached,
        }
    }

    fn accepts(&self, installed: &Installed) -> bool {
        installed.manager.is_none()
            && match self {
                Self::Detached => false,
                Self::Finish(running) => running.owns(installed),
                Self::Callback { generation, .. } => generation.ptr_eq(&Arc::downgrade(&installed.generation)),
            }
    }
}

impl PathManager {
    /// Closing a command preserves its reservation for capture. Only a
    /// callback temporarily yields it. Preparation can also consume all
    /// remaining work in place, without publishing or reclaiming anything.
    pub(super) fn publish<T>(
        &mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        destination: Destination<'_>,
        prepare: impl FnOnce(&mut crate::World, &mut Self) -> Option<T>,
        sim_world: &mut crate::World,
    ) -> Option<T> {
        owner.update_in(sim_world, |world| {
            if matches!(destination, Destination::Detached) {
                debug_assert!(self.installation.is_none());
                return prepare(world, self);
            }
            if !destination.accepts(world.path_manager.as_ref()?) {
                return None;
            }
            let value = prepare(world, self)?;
            // A command's closing edit may replace the installation. Preserve
            // its result (including a panic) without restoring stale queues.
            if let Some(installed) = world.path_manager.as_mut().filter(|i| destination.accepts(i)) {
                if let Destination::Callback { saved, .. } = destination {
                    *saved = std::mem::take(&mut installed.reserved);
                }
                installed.manager = Some(std::mem::take(self));
            }
            Some(value)
        })
    }

    /// A nested search sees the live queues, including the current pin.
    fn suspend(&mut self, host: &dyn PathHost, sim_world: &mut crate::World) -> Option<(Weak<()>, Weak<()>)> {
        let generation = self.installation.clone()?;
        let mut saved = Weak::new();
        let destination = Destination::Callback { generation: &generation, saved: &mut saved };
        self.publish(host.session(), destination, |_, _| Some(()), sim_world)?;
        Some((generation, saved))
    }

    pub(super) fn during_callback<T>(
        &mut self,
        host: &mut dyn PathHost,
        body: impl FnOnce(&mut dyn PathHost, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> T {
        let Some((generation, saved)) = self.suspend(host, sim_world) else { return body(host, sim_world) };
        self.resume_after(host, generation, saved, body, sim_world)
    }

    pub(super) fn resume_after<T>(
        &mut self,
        host: &mut dyn PathHost,
        generation: Weak<()>,
        saved: Weak<()>,
        body: impl FnOnce(&mut dyn PathHost, &mut crate::World) -> T,
        sim_world: &mut crate::World,
    ) -> T {
        let result = catch_unwind(AssertUnwindSafe(|| body(host, sim_world)));
        self.reclaim(host, generation, saved, None, sim_world);
        resumed(result)
    }

    /// Reopen the caller's own reservation only after nested work finishes.
    /// A replaced manager leaves the old operation retired.
    pub(super) fn reclaim(
        &mut self,
        host: &dyn PathHost,
        generation: Weak<()>,
        saved: Weak<()>,
        after: Option<AfterCallback>,
        sim_world: &mut crate::World,
    ) {
        let running = Running { generation, token: saved.upgrade().expect("live path reservation") };
        if let Some(action) = Detached::begin(host.session(), Claim::Reclaim(&running), after, sim_world) {
            *self = action.manager;
        } else {
            self.installation = Some(running.generation);
        }
    }
}

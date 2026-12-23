//! Per-world machine handles shared by tile and graph searches. Each pool
//! has its own handle sequence. A callback can replace the bounded slot
//! while a detached machine still owns its original handle.

use super::search_note::CaptureRun;
use crate::world::game_hooks::GameWorld;
use crate::World;
use std::collections::BTreeMap;
use std::num::NonZeroU64;

macro_rules! define_search_ids {
    ($($(#[$meta:meta])* $name:ident;)*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub struct $name(NonZeroU64);

            impl From<NonZeroU64> for $name {
                fn from(number: NonZeroU64) -> Self {
                    Self(number)
                }
            }

            #[cfg(test)]
            impl $name {
                pub(crate) const fn fixture(number: u64) -> Self {
                    Self(NonZeroU64::new(number).expect("a search number is not 0"))
                }
            }
        )*
    };
}

define_search_ids! {
    /// The key of a tile search in its world's pool. A number is not given twice.
    TileSearchId;
    /// The key of a graph search in its world's pool. A number is not given twice.
    GraphSearchId;
}

/// A callback may install a fresh arena with the exact same numeric handles.
/// Comparing the installation also works if a caller kept the old one alive.
#[derive(Clone)]
pub(super) struct ArenaOrigin(Option<std::sync::Weak<()>>);

impl ArenaOrigin {
    pub(super) fn of(world: &World) -> Self {
        Self(world.path_manager.as_ref().map(super::pm::Installed::generation))
    }

    pub(super) fn matches(&self, world: &World) -> bool {
        match (&self.0, &world.path_manager) {
            (Some(saved), Some(current)) => saved.ptr_eq(&current.generation()),
            (None, None) => true,
            _ => false,
        }
    }

    pub(super) fn retired(&self) -> bool {
        self.0.as_ref().is_some_and(|g| g.strong_count() == 0)
    }
}

#[derive(Debug)]
pub(crate) struct Pool<K, M> {
    /// The number given last, 0 before the first.
    last: u64,
    machines: BTreeMap<K, M>,
}

impl<K, M> Default for Pool<K, M> {
    fn default() -> Self {
        Self { last: 0, machines: BTreeMap::new() }
    }
}

impl<K: From<NonZeroU64> + Copy + Ord, M> Pool<K, M> {
    pub(super) fn reserve(&mut self) -> K {
        let number = NonZeroU64::new(self.last.wrapping_add(1)).unwrap_or(NonZeroU64::MIN);
        self.last = number.get();
        number.into()
    }

    pub(super) fn insert(&mut self, machine: M) -> K {
        let h = self.reserve();
        self.machines.insert(h, machine);
        h
    }

    pub(super) fn get(&self, h: K) -> Option<&M> {
        self.machines.get(&h)
    }

    pub(super) fn get_mut(&mut self, h: K) -> Option<&mut M> {
        self.machines.get_mut(&h)
    }

    pub(super) fn restore(&mut self, h: K, machine: M) {
        self.machines.insert(h, machine);
    }

    pub(super) fn take(&mut self, h: K) -> Option<(K, M)> {
        self.machines.remove(&h).map(|machine| (h, machine))
    }
}

pub(super) trait Machine: Sized {
    type Id: From<NonZeroU64> + Copy + Ord;

    fn pool(world: &mut World) -> &mut Pool<Self::Id, Self>;
    fn reserve_handle(&mut self, world: &mut World) -> Self::Id;

    /// Continue a queued search that needs neither host setup nor output.
    /// A running machine's larger next budget is visible with the result.
    fn advance_queue(
        world: &mut World,
        handle: Self::Id,
        ready: impl FnOnce(&Self) -> Option<CaptureRun>,
        run: impl FnOnce(&mut World, &mut Self, CaptureRun) -> (bool, i64),
    ) -> Option<(bool, i64)> {
        let pool = Self::pool(world);
        let capture = ready(pool.get(handle)?)?;
        let (_, mut machine) = pool.take(handle)?;
        let result = run(world, &mut machine, capture);
        Self::pool(world).restore(handle, machine);
        Some(result)
    }

    /// A phase may start from a queued machine or a machine that has just
    /// finished a host call. Keep the machine detached only for a subsequent
    /// callback (or destruction). Otherwise publish it in the same edit.
    fn phase<R>(
        owner: &dyn GameWorld,
        start: impl FnOnce(&mut World) -> Option<(Self::Id, Self)>,
        edit: impl FnOnce(&mut World, Self::Id, Self) -> (Option<Self>, R),
        sim_world: &mut crate::World,
    ) -> Option<R> {
        owner.update_in(sim_world, |world| {
            let (h, machine) = start(world)?;
            let (machine, result) = edit(world, h, machine);
            if let Some(machine) = machine {
                Self::pool(world).restore(h, machine);
            }
            Some(result)
        })
    }

    const CAPTURE_TAG: u32;

    /// Without a writer the expansion and return to the pool are atomic.
    /// ASRN must observe an absent machine, even if the writer reenters.
    fn run_phase<R>(
        owner: &dyn GameWorld,
        start: impl FnOnce(&mut World) -> Option<(Self::Id, Self)>,
        expand: impl FnOnce(&mut World, &mut Self) -> (R, CaptureRun),
        sim_world: &mut crate::World,
    ) -> Option<R> {
        let (answer, pending) = Self::phase(
            owner,
            start,
            |world, h, mut machine| {
                let (answer, capture) = expand(world, &mut machine);
                if capture.on() {
                    (None, (answer, Some((h, machine, capture, ArenaOrigin::of(world)))))
                } else {
                    (Some(machine), (answer, None))
                }
            },
            sim_world,
        )?;
        if let Some((h, machine, capture, origin)) = pending {
            capture.commit_in(Self::CAPTURE_TAG, sim_world);
            machine.publish(owner, origin, Some(h), |_, _| (), sim_world)?;
        }
        Some(answer)
    }

    /// Complete callback-dependent work against the current world. Only
    /// a newly allocated machine may change the selected bounded handle.
    fn publish(
        self,
        owner: &dyn GameWorld,
        origin: ArenaOrigin,
        handle: Option<Self::Id>,
        finish: impl FnOnce(&mut World, &mut Self),
        sim_world: &mut crate::World,
    ) -> Option<Self::Id> {
        Self::phase(
            owner,
            |world| {
                if !origin.matches(world) {
                    return None;
                }
                let mut machine = self;
                let h = handle.unwrap_or_else(|| machine.reserve_handle(world));
                Some((h, machine))
            },
            |world, h, mut machine| {
                finish(world, &mut machine);
                (Some(machine), h)
            },
            sim_world,
        )
    }
}

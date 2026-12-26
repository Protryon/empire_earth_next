//! Reference-counted unit changes. All arena reads and writes for a
//! transition belong in advance. No live step crosses a final release,
//! presentation delivery, action, or observed draw.

use super::cu_records::FinalRelease;
use crate::world::game_hooks::GameWorld;
use std::ops::ControlFlow;

/// A release can be the final operation (e.g. a detached valid build target)
/// or suspend an edit whose links have to remain visible to the destructor.
pub(super) enum Pause<R, C> {
    Release(FinalRelease),
    ReleaseLast(FinalRelease, R),
    Call(C),
}

pub(super) trait UnitTransition {
    type Output;
    type Call;
    fn advance(&mut self, world: &mut crate::World) -> ControlFlow<Self::Output, Pause<Self::Output, Self::Call>>;
    fn deliver(
        &mut self,
        owner: &dyn GameWorld,
        call: Self::Call,
        sim_world: &mut crate::World,
    ) -> Option<Self::Output>;

    fn run(mut self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Self::Output
    where
        Self: Sized,
    {
        use ControlFlow::{Break, Continue};
        loop {
            let (last, finished) = match owner.update_in(sim_world, |world| self.advance(world)) {
                Break(result) => return result,
                Continue(Pause::Release(last)) => (last, None),
                Continue(Pause::ReleaseLast(last, out)) => (last, Some(out)),
                Continue(Pause::Call(call)) => {
                    if let Some(out) = self.deliver(owner, call, sim_world) {
                        return out;
                    }
                    continue;
                }
            };
            #[cfg(not(test))]
            last.finish(owner, sim_world);
            #[cfg(test)]
            let _ = last;
            if let Some(out) = finished {
                return out;
            }
        }
    }
}

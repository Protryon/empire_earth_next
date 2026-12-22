//! Fast selection sequencing for live packets and standalone replay.
use super::Framing;
use crate::app::capture::Recording;
use crate::ids::PlayerHandle;
use crate::netmsg::decisions::{capture_decision, DecisionKind};
use crate::netmsg::execute::{command_runs, selection_copies, selection_marks_local};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionDecision {
    Mark { server: bool, local: bool, marks: bool },
    Copy { local: bool, fast: u8, current: u8, copies: bool },
    Command { server: bool, kind: u8, fast: u8, last: u8, runs: bool },
}

impl SelectionDecision {
    pub fn record(self, recording: &Recording) {
        match self {
            Self::Mark { server, local, marks } => capture_decision(
                recording,
                DecisionKind::SelectionMarksLocal,
                &[server as i64, local as i64, marks as i64],
            ),
            Self::Copy { local, fast, current, copies } => capture_decision(
                recording,
                DecisionKind::SelectionCopies,
                &[local as i64, fast as i64, current as i64, copies as i64],
            ),
            Self::Command { server, kind, fast, last, runs } => capture_decision(
                recording,
                DecisionKind::CommandRuns,
                &[server as i64, kind as i64, fast as i64, last as i64, runs as i64],
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionStep {
    Lock,
    LastId,
    CurrentId,
    Decision(SelectionDecision),
    Run { mark_local: bool },
    Copy,
    Remember(u8),
    Reset,
    Unlock,
    DisableJit,
}

#[derive(Clone, Copy)]
enum Phase {
    Emit(SelectionStep),
    AwaitId,
    Done,
}

/// The sender and locality are resolved before locking. A command checks the
/// sender's previous ID inside the lock. A selection checks the current ID
/// only after execution, since callbacks can change it.
#[must_use]
pub struct FastSelection {
    framing: Framing,
    kind: u8,
    fast: u8,
    server: bool,
    local: bool,
    phase: Phase,
}

impl FastSelection {
    /// Copy the active selection before remembering its ID. Selection changes
    /// can reenter, so use the viewed unit captured with the old selection.
    #[cfg(not(test))]
    pub fn copy_local(
        owner: &dyn crate::world::game_hooks::GameWorld,
        sender: PlayerHandle,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{group_host::GameGroups, group_obj, player_body};
        let mut groups = GameGroups::for_owner(owner);
        let viewed = group_obj::copy_player_selection(&mut groups, sender.raw_u64(), sim_world);
        player_body::set_selected_viewed_unit(&mut groups, sender.raw_u64(), viewed, sim_world);
    }

    /// A rejected command clears the live group before copying it back.
    #[cfg(not(test))]
    pub fn reset(owner: &dyn crate::world::game_hooks::GameWorld, sender: PlayerHandle, sim_world: &mut crate::World) {
        use crate::units::{group_host::GameGroups, group_obj, player_body};
        let mut groups = GameGroups::for_owner(owner);
        player_body::unselect_all_units(&mut groups, sender.raw_u64(), sim_world);
        group_obj::copy_player_selection(&mut groups, sender.raw_u64(), sim_world);
    }

    /// Finish a selection after unlocking. Keep the original sender even if
    /// execution changed the slot table, and refresh only on a transition.
    pub fn disable_jit(world: &mut crate::World, sender: PlayerHandle) -> Option<crate::netmsg::bodies::PlayerNotice> {
        let player = world.player_by_handle_mut(sender)?;
        std::mem::take(&mut player.fields.mJITManufacturing)
            .then_some(crate::netmsg::bodies::PlayerNotice::Jit { sender })
    }

    pub fn new(framing: Framing, kind: u8, fast: u8, server: bool, local: bool) -> Self {
        let first = match framing {
            Framing::Raw => SelectionStep::Run { mark_local: false },
            Framing::Command | Framing::Selection => SelectionStep::Lock,
        };
        Self { framing, kind, fast, server, local, phase: Phase::Emit(first) }
    }

    /// Answer the most recent CurrentId or LastId request.
    pub fn provide_id(&mut self, id: u8) {
        assert!(matches!(self.phase, Phase::AwaitId), "unexpected selection ID");
        let Self { framing, kind, fast, server, local, .. } = *self;
        let decision = match framing {
            Framing::Selection => {
                SelectionDecision::Copy { local, fast, current: id, copies: selection_copies(local, fast, id) }
            }
            Framing::Command => {
                SelectionDecision::Command { server, kind, fast, last: id, runs: command_runs(server, kind, fast, id) }
            }
            Framing::Raw => unreachable!(),
        };
        self.phase = Phase::Emit(SelectionStep::Decision(decision));
    }

    pub fn next_step(&mut self) -> Option<SelectionStep> {
        use Phase::{AwaitId, Done, Emit};
        use SelectionStep::*;
        let step = match self.phase {
            Emit(step) => step,
            AwaitId => panic!("supply the requested selection ID before advancing"),
            Done => return None,
        };
        let Self { framing, fast, server, local, .. } = *self;
        self.phase = match step {
            Lock if framing == Framing::Selection => {
                Emit(Decision(SelectionDecision::Mark { server, local, marks: selection_marks_local(server, local) }))
            }
            Lock => Emit(LastId),
            LastId | CurrentId => AwaitId,
            Decision(SelectionDecision::Mark { marks, .. }) => Emit(Run { mark_local: marks }),
            Decision(SelectionDecision::Command { runs, .. }) => {
                Emit(if runs { Run { mark_local: false } } else { Reset })
            }
            Run { .. } => match framing {
                Framing::Raw => Done,
                Framing::Command => Emit(Unlock),
                Framing::Selection => Emit(CurrentId),
            },
            Decision(SelectionDecision::Copy { copies: true, .. }) => Emit(Copy),
            Decision(SelectionDecision::Copy { copies: false, .. }) | Copy => Emit(Remember(fast)),
            Remember(_) | Reset => Emit(Unlock),
            Unlock if framing == Framing::Selection => Emit(DisableJit),
            Unlock | DisableJit => Done,
        };
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SelectionStep::*;

    #[test]
    fn disabling_jit_only_notifies_for_the_original_sender_on_change() {
        let mut world = crate::World::new();
        let [sender, other] = [1, 2].map(|slot| {
            let id = crate::ids::PlayerId::new(slot).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.fields.mJITManufacturing = true;
            world.set_player(id, player);
            world.player_key(id).unwrap()
        });
        let Some(crate::netmsg::bodies::PlayerNotice::Jit { sender: recipient }) =
            FastSelection::disable_jit(&mut world, sender)
        else {
            panic!("expected a JIT notification")
        };
        assert_eq!(recipient, sender);
        assert!(!world.player_by_handle(sender).unwrap().fields.mJITManufacturing);
        assert!(world.player_by_handle(other).unwrap().fields.mJITManufacturing);
        assert!(FastSelection::disable_jit(&mut world, sender).is_none());
        world.take_player(crate::ids::PlayerId::new(1).unwrap());
        assert!(FastSelection::disable_jit(&mut world, sender).is_none());
    }

    fn trace(framing: Framing, fast: u8, server: bool, local: bool) -> Vec<SelectionStep> {
        let mut sequence = FastSelection::new(framing, 0x48, fast, server, local);
        let mut events = Vec::new();
        let mut current = 8;
        while let Some(step) = sequence.next_step() {
            events.push(step);
            match step {
                CurrentId => sequence.provide_id(current),
                LastId => sequence.provide_id(4),
                Run { .. } => current = 9,
                _ => {}
            }
        }
        events
    }

    #[test]
    fn commands_run_or_reset_under_the_selection_lock() {
        for fast in [4, 5] {
            let runs = fast == 4;
            assert_eq!(
                trace(Framing::Command, fast, false, false),
                [
                    Lock,
                    LastId,
                    Decision(SelectionDecision::Command { server: false, kind: 0x48, fast, last: 4, runs }),
                    if runs { Run { mark_local: false } } else { Reset },
                    Unlock
                ]
            );
        }
        assert_eq!(trace(Framing::Raw, 5, false, false), [Run { mark_local: false }]);
    }

    #[test]
    fn only_local_selections_copy_the_post_execution_id_before_unlocking() {
        for (server, local, fast, marks, copies) in [
            (false, true, 9, true, true),
            (true, true, 9, false, true),
            (false, false, 9, false, false),
            (false, true, 8, true, false),
        ] {
            let mut expected = vec![
                Lock,
                Decision(SelectionDecision::Mark { server, local, marks }),
                Run { mark_local: marks },
                CurrentId,
                Decision(SelectionDecision::Copy { local, fast, current: 9, copies }),
            ];
            if copies {
                expected.push(Copy);
            }
            expected.extend([Remember(fast), Unlock, DisableJit]);
            assert_eq!(trace(Framing::Selection, fast, server, local), expected);
        }
    }
}

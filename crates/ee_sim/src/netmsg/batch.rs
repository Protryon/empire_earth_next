//! Replay one admitted physics tick. The host reads each packet only
//! when its turn arrives, so callbacks may change later queued messages.
use crate::units::physics_save::EeUnitsPhysicsSaved;

#[path = "fast_selection.rs"]
mod fast_selection;
pub use fast_selection::{FastSelection, SelectionDecision, SelectionStep};

/// Tick fields used after checksum handling. The speed divisor is local
/// to the received tick and is included explicitly in replay inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickHeader {
    pub inputs: u32,
    pub ticks: u8,
    pub speed_divisor: u8,
}

impl TickHeader {
    pub const MESSAGE_TYPE: u8 = 0x28;

    /// Standalone packets have no timer callback between admission and framing.
    pub fn admit(self, saved: &mut EeUnitsPhysicsSaved) -> Batch {
        TickAdvance::admit(saved, self.ticks).batch(self.speed_divisor, self.inputs)
    }
}

/// The live queue updates its clock before changing the timer, then
/// reads the input count only after the timer callbacks have returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickAdvance {
    current_tick: u32,
    ticks_to_process: u32,
    pub average_update_ms: u32,
    pub average_gap_ms: u32,
}

impl TickAdvance {
    /// Replace debt and sample the preceding timing averages from one
    /// record. No retained read can overwrite a newer tick on admission.
    pub fn admit(saved: &mut EeUnitsPhysicsSaved, ticks: u8) -> Self {
        saved.mTicksToProcess = u32::from(ticks);
        saved.mCurrentTick = saved.mCurrentTick.wrapping_add(saved.mTicksToProcess);
        Self {
            current_tick: saved.mCurrentTick,
            ticks_to_process: saved.mTicksToProcess,
            average_update_ms: saved.mAveragePhysicsUpdateTime as u32,
            average_gap_ms: saved.mAverageTimeBetweenPhysicsTicks as u32,
        }
    }

    pub fn speed(divisor: u8) -> f32 {
        1. / f32::from(divisor)
    }

    pub fn batch(self, speed_divisor: u8, inputs: u32) -> Batch {
        Batch {
            current_tick: self.current_tick,
            ticks_to_process: self.ticks_to_process,
            speed: Self::speed(speed_divisor),
            inputs: 0..inputs,
        }
    }
}

/// The number of physics steps is independent of the number of player inputs.
#[derive(Debug)]
pub struct Batch {
    pub current_tick: u32,
    pub ticks_to_process: u32,
    pub speed: f32,
    inputs: std::ops::Range<u32>,
}

impl Iterator for Batch {
    type Item = Input;

    fn next(&mut self) -> Option<Self::Item> {
        self.inputs.next().map(|index| Input { index })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inputs.size_hint()
    }
}

impl ExactSizeIterator for Batch {}

/// Selection and command messages use distinct fast-selection handling.
/// Raw execution bypasses that handling for an already accepted message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framing {
    Raw,
    Selection,
    Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Log(Framing),
    Execute(Framing),
    RemovePlayer,
}

/// A position in the tick, before inspecting the packet's destination or kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub index: u32,
}

impl Input {
    /// Only broadcasts enter the OOS input counter. Count before capture
    /// and before the pre-execution hook, including player removals.
    pub fn counted(self, for_specific_slot: u8) -> bool {
        for_specific_slot == u8::MAX
    }

    pub fn record(self, for_specific_slot: u8, processed: &mut i32) {
        if self.counted(for_specific_slot) {
            *processed = processed.wrapping_add(1);
        }
    }

    /// Sample the message kind after the pre-execution hook. Selections
    /// log the resulting group. Commands log the group receiving the order.
    pub fn steps(self, kind: u8) -> impl Iterator<Item = Step> {
        use Framing::{Command, Selection};
        use Step::{Execute, Log, RemovePlayer};
        let steps = match kind {
            0x2b => [Some(RemovePlayer), None],
            0x48..=0x4b | 0x4e..=0x50 | 0x76 | 0x82 | 0x84 | 0x96 => [Some(Execute(Selection)), Some(Log(Selection))],
            _ => [Some(Log(Command)), Some(Execute(Command))],
        };
        steps.into_iter().flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removal {
    pub player: u8,
    pub out_of_sync: bool,
    pub exiting: bool,
    pub booted: bool,
}

impl Removal {
    /// Replay a departure accepted for the shared world. Local connection
    /// loss, migration, chat and unregistering peers remain session work.
    pub fn apply_in(self, world: &mut crate::World) -> bool {
        crate::units::player_diplomacy::Departure::disconnect_in(world, u32::from(self.player))
    }
}

impl From<[u8; 4]> for Removal {
    fn from([player, out_of_sync, exiting, booted]: [u8; 4]) -> Self {
        Self { player, out_of_sync: out_of_sync != 0, exiting: exiting != 0, booted: booted != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_wraps_and_replaces_debt_even_with_no_player_input() {
        let mut saved = EeUnitsPhysicsSaved { mCurrentTick: u32::MAX, mTicksToProcess: 12, ..Default::default() };
        let header = TickHeader { inputs: 0, ticks: 3, speed_divisor: 20 };
        let batch = header.admit(&mut saved);
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess, batch.len()), (2, 3, 0));
        assert_eq!(batch.speed, 0.05);
        saved.mCurrentTick = 4;
        let zero = TickHeader { inputs: 2, ticks: 0, speed_divisor: 0 }.admit(&mut saved);
        assert_eq!(saved.mTicksToProcess, 0);
        assert_eq!((zero.speed, zero.current_tick, zero.len()), (f32::INFINITY, 4, 2));
    }

    #[test]
    fn live_admission_reports_previous_timings_and_never_reinstalls_after_the_timer() {
        let mut saved = EeUnitsPhysicsSaved {
            mCurrentTick: u32::MAX,
            mTicksToProcess: 3,
            mAveragePhysicsUpdateTime: -1,
            mAverageTimeBetweenPhysicsTicks: 250,
            ..Default::default()
        };
        let advance = TickAdvance::admit(&mut saved, 2);
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess), (1, 2));
        assert_eq!((advance.average_update_ms, advance.average_gap_ms), (u32::MAX, 250));
        // A timer callback can admit new work before the input count is read.
        let nested = TickHeader { inputs: 0, ticks: 4, speed_divisor: 10 }.admit(&mut saved);
        let outer = advance.batch(5, 7);
        assert_eq!((outer.current_tick, outer.ticks_to_process, outer.len()), (1, 2, 7));
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess), (nested.current_tick, nested.ticks_to_process));
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess), (5, 4));
    }

    #[test]
    fn broadcast_count_wraps_and_directed_messages_keep_their_place() {
        let mut batch =
            TickHeader { inputs: 2, ticks: 1, speed_divisor: 10 }.admit(&mut EeUnitsPhysicsSaved::default());
        let mut count = i32::MAX;
        let first = batch.next().unwrap();
        assert_eq!(first.index, 0);
        first.record(2, &mut count);
        assert_eq!(count, i32::MAX);
        let second = batch.next().unwrap();
        assert_eq!(second.index, 1);
        second.record(0xff, &mut count);
        assert_eq!(count, i32::MIN);
        assert_eq!(batch.next(), None);
    }

    #[test]
    fn only_selection_messages_log_after_execution() {
        use Framing::{Command, Selection};
        use Step::{Execute, Log, RemovePlayer};
        let input = Input { index: 0 };
        let mut selections = Vec::new();
        for kind in 0..=u8::MAX {
            let steps = input.steps(kind).collect::<Vec<_>>();
            match steps.as_slice() {
                [Execute(Selection), Log(Selection)] => selections.push(kind),
                [RemovePlayer] => assert_eq!(kind, 0x2b),
                _ => assert_eq!(steps, [Log(Command), Execute(Command)]),
            }
        }
        assert_eq!(selections, [0x48, 0x49, 0x4a, 0x4b, 0x4e, 0x4f, 0x50, 0x76, 0x82, 0x84, 0x96]);
        assert_eq!(input.steps(0x2b).collect::<Vec<_>>(), [RemovePlayer]);
    }

    #[test]
    fn admitted_removals_use_roster_seats_and_leave_results_untouched() {
        use crate::{app::teams_ffi, ids::PlayerId, world::Player, World};
        for observer in [false, true] {
            let mut world = World::new();
            let id = PlayerId::new(2).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = 2;
            player.rts.mSlot = 9;
            player.rts.mObserverMode = observer;
            player.rts.mSeesAll = false;
            player.statistics.mEndTime = 91;
            world.set_player(id, player);
            teams_ffi::append_in(&mut world, vec![vec![2]]);
            for absent in [0, 9, 0xfe, 0xff] {
                assert!(!Removal::from([absent, 0, 0, 0]).apply_in(&mut world));
            }
            assert!(teams_ffi::contains_in(&world, 0, 2));
            assert!(Removal::from([2, 1, 0, 1]).apply_in(&mut world));
            let player = world.player(id).unwrap();
            assert_eq!(player.saved.mDisconnected, !observer);
            assert!(player.rts.mObserverMode);
            assert_eq!(player.rts.mSlot, u8::MAX);
            assert!(!player.rts.mSeesAll);
            assert_eq!(player.statistics.mEndTime, 91);
            assert!(!teams_ffi::contains_in(&world, 0, 2));
            assert!(world.take_outputs().is_none());
        }
    }

    #[test]
    fn removal_fields_follow_packet_order() {
        for flags in 0u8..8 {
            let removal = Removal::from([7, flags & 1, flags & 2, flags & 4]);
            assert_eq!(removal.player, 7);
            assert_eq!(
                (removal.out_of_sync, removal.exiting, removal.booted),
                (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0)
            );
        }
    }
}

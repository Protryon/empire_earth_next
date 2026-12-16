//! Outputs of one simulation update. The game consumes them in sequence
//! after releasing the world and before the next simulation operation.

use crate::units::ag::GroupMarker;

#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    Replant { unit_id: u32 },
    Flush,
    MayNotUnpack,
    UpdateJit,
    GroupMarker(GroupMarker),
    ImprovementRejected(Vec<u8>),
}

impl crate::World {
    #[cfg(not(test))]
    pub(crate) fn local_feedback(&mut self, player: u64, event: Output) {
        if crate::units::player_units::Roster::Current.resolve(self) == player {
            self.outputs.push(event);
        }
    }

    pub fn request_replant(&mut self, unit_id: u32) {
        self.outputs.push(Output::Replant { unit_id });
    }

    pub fn request_flush(&mut self) {
        self.outputs.push(Output::Flush);
    }

    pub fn show_group_marker(&mut self, marker: GroupMarker) {
        self.outputs.push(Output::GroupMarker(marker));
    }

    pub fn improvement_rejected(&mut self, bytes: Vec<u8>) {
        self.outputs.push(Output::ImprovementRejected(bytes));
    }

    /// Return owned events in production order so no borrow spans host I/O.
    pub fn take_outputs(&mut self) -> Option<Vec<Output>> {
        (!self.outputs.is_empty()).then(|| std::mem::take(&mut self.outputs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_are_ordered_and_isolated_and_do_not_cross_reset() {
        let mut first = crate::World::new();
        let mut second = crate::World::new();
        let marker = GroupMarker { group: 3, target: 4, player_id: 1, command: 5, queue: 0 };
        first.request_replant(17);
        second.request_flush();
        first.show_group_marker(marker);
        first.request_flush();
        first.request_replant(0x8000_0001);
        first.improvement_rejected(vec![123]);
        assert_eq!(
            first.take_outputs().unwrap(),
            [
                Output::Replant { unit_id: 17 },
                Output::GroupMarker(marker),
                Output::Flush,
                Output::Replant { unit_id: 0x8000_0001 },
                Output::ImprovementRejected(vec![123]),
            ]
        );
        assert!(first.take_outputs().is_none());
        assert_eq!(second.take_outputs().unwrap(), [Output::Flush]);
        second.request_replant(12);
        second.clear();
        assert!(second.take_outputs().is_none());
    }
}

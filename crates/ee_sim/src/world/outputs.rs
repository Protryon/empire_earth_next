//! Outputs of one simulation update. The game consumes them in sequence
//! after releasing the world and before the next simulation operation.

use super::effects::{EffectCreated, EffectHandle, EffectRequest};
use crate::units::ag::GroupMarker;

#[derive(Debug, PartialEq)]
pub enum Output {
    /// Deliver immediately after the write. A reply, when requested, belongs to this one creation.
    Effect {
        request: EffectRequest<'static>,
        reply: Option<std::sync::Arc<std::sync::OnceLock<EffectCreated>>>,
    },
    DestroyEffect(EffectHandle),
    Replant {
        unit_id: u32,
    },
    Flush,
    RefreshGroup,
    WonderStarted {
        player: Vec<u8>,
        name_id: i32,
    },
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

    pub(crate) fn refresh_group(&mut self) {
        self.outputs.push(Output::RefreshGroup);
    }

    /// A wonder or its builder may be gone before a host displays the chat.
    pub(crate) fn announce_wonder(&mut self, builder: u64, building: u64) {
        let Some(id) = self.units().get_by_handle(builder).and_then(|u| u.rts.mPlayer) else { return };
        let Some(player) = self.player_by_handle(self.player_handle(id)) else { return };
        let Some(class) = self.units().get_by_handle(building).and_then(|u| self.class(u.unit.mUnitClass?)) else {
            return;
        };
        self.outputs.push(Output::WonderStarted {
            player: player.names.mName.bytes_vec(),
            name_id: class.fields.mNameStringID,
        });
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
    fn wonder_announcement_survives_builder_and_player_removal() {
        use crate::ids::{ClassId, PlayerId};
        use crate::world::{Player, Unit, UnitClass};

        let mut world = crate::World::new();
        let id = PlayerId::new(1).unwrap();
        let mut player = Box::<Player>::default();
        player.names.mName = crate::wide_text::WideText::new();
        player.names.mName.assign_bytes(b"builder");
        world.set_player(id, player);
        let class_id = ClassId::new(8);
        let mut class = UnitClass::new();
        class.fields.mNameStringID = 42;
        world.unit_classes_mut().insert(class_id, class);
        let mut actor = Unit::new(true);
        actor.rts.mPlayer = Some(id);
        let (key, builder) = world.units_mut().insert(Box::new(actor), true);
        let mut wonder = Unit::new(true);
        wonder.unit.mUnitClass = Some(class_id);
        let (_, building) = world.units_mut().insert(Box::new(wonder), true);

        world.announce_wonder(builder, building);
        world.units_mut().remove(key);
        world.take_player(id);
        world.announce_wonder(builder, building);
        world.refresh_group();
        assert_eq!(
            world.take_outputs().unwrap(),
            [Output::WonderStarted { player: b"builder".to_vec(), name_id: 42 }, Output::RefreshGroup]
        );
    }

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

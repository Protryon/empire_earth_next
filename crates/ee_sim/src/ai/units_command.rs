//! AI commands become ordinary game messages. Keep values on the stack so a Lua
//! budget error never skips a destructor.

use crate::message_ids::EEMessageID;

/// Issue the same synchronous messages used by human players. Lua bindings
/// use a fresh stateless executor per call, without keeping a game borrow.
pub trait CommandExecutor {
    fn execute(&self, message: &Message, slot: u8);
}

/// The slot id a computer player answers to while its order runs.
pub(super) const BORROWED_SLOT: u8 = 0xfd;

/// GetPlayerBySlot picks the first match, even when a later player borrowed the slot.
pub(super) fn owns_slot(me: u64, mut players: impl Iterator<Item = (u64, u8)>) -> bool {
    players.find(|&(_, slot)| slot == BORROWED_SLOT).is_some_and(|(player, _)| player == me)
}

/// How an AI binding supplies the sender of an ordinary network message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Execution {
    /// Borrow the slot, verify it resolves to the issuer, then clear the selection.
    Selection,
    /// Dispatch without changing a player's slot.
    AsIs,
    /// Borrow the slot without an ownership check.
    Borrowed,
    /// Verify the borrowed slot and leave the selection intact.
    BorrowedChecked,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    I(i64),
    F(f32),
    P(f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Message {
    pub(super) mode: Execution,
    pub kind: u8,
    count: usize,
    values: [Value; 8],
}
impl Message {
    pub fn values(&self) -> &[Value] {
        &self.values[..self.count]
    }
}

pub(super) fn message(id: EEMessageID, mode: Execution, values: &[Value]) -> Message {
    let mut args = [Value::I(0); 8];
    args[..values.len()].copy_from_slice(values);
    let kind = id as u8;
    Message { kind, mode, count: values.len(), values: args }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_commands_keep_the_original_wire_ids() {
        let kinds = [
            EEMessageID::kMessagePathTo,
            EEMessageID::kMessageAttackUnit,
            EEMessageID::kMessageAttackGround,
            EEMessageID::kMessageGatherResource,
            EEMessageID::kMessageBuildUnit,
            EEMessageID::kMessageRepairUnit,
            EEMessageID::kMessageLoadGarrison,
            EEMessageID::kMessageLoadTransport,
            EEMessageID::kMessageUnloadTransport,
            EEMessageID::kMessageResearchTechnology,
            EEMessageID::kMessageSetUnitBehavior,
            EEMessageID::kMessageStopActiveGroup,
            EEMessageID::kMessageExplore,
            EEMessageID::kMessageKillUnit,
            EEMessageID::kMessageHealUnit,
            EEMessageID::kMessageSetRallyGoal,
            EEMessageID::kMessageRemoveTechnology,
            EEMessageID::kMessageChangeFormation,
            EEMessageID::kMessagePackUnpack,
            EEMessageID::kMessageDropoffResource,
            EEMessageID::kMessageReplantFarms,
            EEMessageID::kMessageSmartFarmers,
            EEMessageID::kMessageCastCalamity,
            EEMessageID::kMessageAddPatrolPoint,
            EEMessageID::kMessageLockUnlock,
            EEMessageID::kMessageBuildWall,
            EEMessageID::kMessageImproveUnit,
            EEMessageID::kMessageHackANewUnit,
            EEMessageID::kMessageBuildGate,
            EEMessageID::kMessageExchangeResources,
        ];
        assert_eq!(
            kinds.map(|kind| message(kind, Execution::Selection, &[]).kind),
            [
                0x4d, 0x4c, 0x9f, 0x51, 0x56, 0x57, 0x7b, 0x67, 0x68, 0x52, 0x9e, 0x8a, 0x79, 0x5c, 0x92, 0x66, 0x53,
                0x78, 0xab, 0x61, 0x81, 0x8f, 0x75, 0x72, 0x8c, 0x59, 0x77, 0x6b, 0x86, 0xae
            ]
        );
    }

    #[test]
    fn borrowed_slot_must_resolve_to_the_issuing_player() {
        let players = [(4, 2), (7, BORROWED_SLOT), (8, BORROWED_SLOT)];
        assert!(owns_slot(7, players.into_iter()));
        assert!(!owns_slot(8, players.into_iter()));
        assert!(!owns_slot(4, players[..1].iter().copied()));
    }

    #[test]
    fn execution_mode_is_local_to_the_sender_not_part_of_the_wire_record() {
        let args = [Value::I(2), Value::I(1), Value::I(0)];
        for mode in [Execution::AsIs, Execution::Borrowed, Execution::BorrowedChecked, Execution::Selection] {
            let order = message(EEMessageID::kMessageExchangeResources, mode, &args);
            assert_eq!(order.mode, mode);
            assert_eq!(order.kind, 0xae);
            assert_eq!(order.values(), args);
        }
    }

    #[test]
    fn typed_arguments_keep_order_and_only_requested_values() {
        let args = [Value::P(1.5, -2.0), Value::I(-1), Value::F(0.25)];
        let cmd = message(EEMessageID::kMessageAttackGround, Execution::Borrowed, &args);
        assert_eq!(cmd.mode, Execution::Borrowed);
        assert_eq!(cmd.kind, 0x9f);
        assert_eq!(cmd.values(), &args);
        let empty = message(EEMessageID::kMessageStopActiveGroup, Execution::Selection, &[]);
        assert!(empty.values().is_empty());
        assert_eq!(empty.kind, 0x8a);
    }
}

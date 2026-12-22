//! AI commands use game messages or an immediate stance update. Keep values on the stack so a Lua
//! budget error never skips a destructor.

use crate::ids::PlayerHandle;
use crate::message_ids::EEMessageID;
use crate::netmsg::bodies::Record;

/// The slot id a computer player answers to while its order runs.
pub(super) const BORROWED_SLOT: u8 = 0xfd;

/// GetPlayerBySlot picks the first match, even when a later player borrowed the slot.
fn first_sender<T>(slot: u8, mut players: impl Iterator<Item = (T, u8)>) -> Option<T> {
    players.find(|(_, s)| *s == slot).map(|(player, _)| player)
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

/// Save only the slot and installed player index across the message.
/// The player's active group can change while the message executes.
pub(super) struct CommandSlot<'t> {
    /// Resolve the sender from the published roster, even while loading.
    pub roster: Option<crate::world::WorldView<'t>>,
    pub player: PlayerHandle,
}

pub(super) struct RestoreSlot {
    saved: Option<(crate::ids::PlayerId, u8)>,
    selection: Option<PlayerHandle>,
}

pub(super) enum CommandStep {
    /// The slot has already been restored. Clear a selection only after this edit ends.
    Complete(Option<crate::ids::GroupId>),
    /// Release the world before an order can reenter. Keep the resolved sender
    /// and restore any temporary slot only after dispatch returns.
    Dispatch { sender: Option<PlayerHandle>, restore: Option<RestoreSlot> },
}

impl<'t> CommandSlot<'t> {
    pub(super) fn begin(self, world: &mut crate::World, mode: Execution, record: &Record<'_>) -> CommandStep {
        let restore = (mode != Execution::AsIs).then(|| {
            let saved = world.player_id_of_addr(self.player).and_then(|id| {
                let p = world.player_mut(id)?;
                Some((id, std::mem::replace(&mut p.rts.mSlot, BORROWED_SLOT)))
            });
            RestoreSlot { saved, selection: (mode == Execution::Selection).then_some(self.player) }
        });
        let slot = if restore.is_some() { BORROWED_SLOT } else { 0xff };
        let sender = match self.roster {
            Some(header) => first_sender(
                slot,
                (1..header.num_players())
                    .filter_map(|i| header.in_arena(world).player(i as usize))
                    .map(|p| (p.key(), p.slot())),
            ),
            None => crate::netmsg::bodies::command_sender(world, slot).map(|p| p.handle()),
        };
        let rejected = matches!(mode, Execution::Selection | Execution::BorrowedChecked) && sender != Some(self.player);
        if rejected || record.apply_local(world, sender) {
            CommandStep::Complete(restore.and_then(|slot| slot.restore_in(world)))
        } else {
            CommandStep::Dispatch { sender, restore }
        }
    }
}

impl RestoreSlot {
    pub(super) fn restore_in(self, world: &mut crate::World) -> Option<crate::ids::GroupId> {
        if let Some((id, slot)) = self.saved {
            if let Some(p) = world.player_mut(id) {
                p.rts.mSlot = slot;
            }
        }
        world.player_by_handle(self.selection?)?.objects.mActiveGroup
    }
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
    pub(super) kind: EEMessageID,
    count: usize,
    values: [Value; 8],
}
impl Message {
    /// Match network member widths and conversions without allocating a game record.
    pub(super) fn fields(&self) -> [u8; crate::netmsg::records::EE_NETMSG_RECORD_BYTES] {
        use crate::netmsg::records::{record_member, NumericValue, EE_NETMSG_RECORD_BYTES};
        let mut bytes = [0; EE_NETMSG_RECORD_BYTES];
        for (i, argument) in self.values().iter().enumerate() {
            let value = match *argument {
                Value::I(i) => NumericValue::Integer(i),
                Value::F(x) => NumericValue::Floats([x, 0., 0.]),
                Value::P(x, y) => NumericValue::Floats([x, y, 0.]),
            };
            let field = record_member(self.kind as u8, i as u32 + 1);
            value.write(field, &mut bytes);
        }
        bytes
    }

    pub fn values(&self) -> &[Value] {
        &self.values[..self.count]
    }
}

pub(super) fn message(id: EEMessageID, mode: Execution, values: &[Value]) -> Message {
    let mut args = [Value::I(0); 8];
    args[..values.len()].copy_from_slice(values);
    let kind = id;
    Message { kind, mode, count: values.len(), values: args }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start<'t>(slot: CommandSlot<'t>, world: &mut crate::World, order: &Message) -> CommandStep {
        let mut bytes = order.fields();
        slot.begin(world, order.mode, &Record::new(order.kind as u8, &mut bytes))
    }

    #[test]
    fn command_restores_slot_and_refreshes_selection_only_for_selection_mode() {
        let mut world = crate::World::new();
        let mut p = Box::new(crate::world::Player::new());
        p.rts.mSlot = 5;
        let player = crate::ids::PlayerHandle::from_u64(world.name_player(&mut p)).unwrap();
        let id = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(id, p);
        // An empty published roster takes precedence over installed players.
        let published = crate::world::view_tests::FakeWorld::default();
        let roster = Some(crate::world::WorldView::fixture(&published));
        let order = message(EEMessageID::kMessageAttackUnit, Execution::Borrowed, &[]);
        let CommandStep::Dispatch { restore: Some(restore), sender: None } =
            start(CommandSlot { roster, player }, &mut world, &order)
        else {
            panic!("unchecked command must dispatch");
        };
        assert_eq!(world.player(id).unwrap().rts.mSlot, BORROWED_SLOT);
        assert!(restore.restore_in(&mut world).is_none());
        assert_eq!(world.player(id).unwrap().rts.mSlot, 5);
        world.player_mut(id).unwrap().objects.mActiveGroup = Some(crate::ids::GroupId::from_parts(14, 1));
        // Without a published roster the same command finds the installed player.
        let CommandStep::Dispatch { restore: Some(restore), sender: Some(sender) } =
            start(CommandSlot { roster: None, player }, &mut world, &order)
        else {
            panic!("installed player should resolve")
        };
        assert_eq!(sender, player);
        assert!(restore.restore_in(&mut world).is_none());
        assert_eq!(world.player(id).unwrap().rts.mSlot, 5);
        let order = message(EEMessageID::kMessageExchangeResources, Execution::Selection, &[]);
        let CommandStep::Complete(Some(group)) = start(CommandSlot { roster, player }, &mut world, &order) else {
            panic!("rejected selection order should restore before cleanup");
        };
        assert_eq!(group.index(), 14);
        assert_eq!(world.player(id).unwrap().rts.mSlot, 5);
    }

    #[test]
    fn gate_order_finishes_and_restores_the_slot_before_selection_cleanup() {
        let mut world = crate::World::new();
        let (uid, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let group = world.groups_mut().alloc(crate::world::Group { units: vec![unit], ..Default::default() });
        let mut p = Box::new(crate::world::Player::new());
        p.rts.mSlot = 7;
        p.objects.mActiveGroup = Some(group);
        let player = crate::ids::PlayerHandle::from_u64(world.name_player(&mut p)).unwrap();
        let id = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(id, p);
        let mut published = crate::world::view_tests::FakeWorld::default();
        published.rts.mNumPlayers = 2;
        published.rts.mPlayers[1] = player.raw();
        let roster = Some(crate::world::WorldView::fixture(&published));
        let order = message(EEMessageID::kMessageLockUnlock, Execution::Selection, &[Value::I(1)]);
        let CommandStep::Complete(Some(active)) = start(CommandSlot { roster, player }, &mut world, &order) else {
            panic!("gate order should finish in the slot edit")
        };
        assert_eq!(active, group);
        assert!(world.units().get(uid).unwrap().complex.mIsLocked);
        assert_eq!(world.player(id).unwrap().rts.mSlot, 7);
    }

    #[test]
    fn checked_market_orders_reject_a_slot_collision_and_restore_after_all_lots() {
        let mut world = crate::World::new();
        let mut buyer = Box::new(crate::world::Player::new());
        buyer.rts.mSlot = 7;
        buyer.saved.mResourceCaps[2] = 0;
        buyer.saved.mResourceCaps[5] = 10_000;
        buyer.saved.mResourceTrade[0] = 0;
        let player = crate::ids::PlayerHandle::from_u64(world.name_player(&mut buyer)).unwrap();
        let id = crate::ids::PlayerId::new(2).unwrap();
        world.set_player(id, buyer);
        let mut competitor = Box::new(crate::world::Player::new());
        competitor.rts.mSlot = BORROWED_SLOT;
        let mut published = crate::world::view_tests::FakeWorld::default();
        published.rts.mNumPlayers = 3;
        let rival = crate::ids::PlayerId::new(1).unwrap();
        published.rts.mPlayers[1] = world.name_player(&mut competitor) as usize;
        world.set_player(rival, competitor);
        published.rts.mPlayers[2] = player.raw();
        let order = message(
            EEMessageID::kMessageExchangeResources,
            Execution::BorrowedChecked,
            &[Value::I(0), Value::I(2), Value::I(1)],
        );
        for (slot, food) in [(BORROWED_SLOT, 0), (6, 500)] {
            world.player_mut(rival).unwrap().rts.mSlot = slot;
            let roster = Some(crate::world::WorldView::fixture(&published));
            let command = CommandSlot { roster, player };
            assert!(matches!(start(command, &mut world, &order), CommandStep::Complete(None)));
            let buyer = world.player(id).unwrap();
            assert_eq!(buyer.rts.mSlot, 7);
            assert_eq!(buyer.saved.mResourceCaps[2], food);
            assert_eq!(buyer.saved.mResourceTrade[0], food);
        }
    }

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
            kinds.map(|kind| message(kind, Execution::Selection, &[]).kind as u8),
            [
                0x4d, 0x4c, 0x9f, 0x51, 0x56, 0x57, 0x7b, 0x67, 0x68, 0x52, 0x9e, 0x8a, 0x79, 0x5c, 0x92, 0x66, 0x53,
                0x78, 0xab, 0x61, 0x81, 0x8f, 0x75, 0x72, 0x8c, 0x59, 0x77, 0x6b, 0x86, 0xae
            ]
        );
    }

    #[test]
    fn borrowed_slot_must_resolve_to_the_issuing_player() {
        let players = [(4, 2), (7, BORROWED_SLOT), (8, BORROWED_SLOT)];
        assert_eq!(first_sender(BORROWED_SLOT, players.into_iter()), Some(7));
        assert_eq!(first_sender(BORROWED_SLOT, players[..1].iter().copied()), None);
        assert_eq!(first_sender(2, players.into_iter()), Some(4));
    }

    #[test]
    fn execution_mode_is_local_to_the_sender_not_part_of_the_wire_record() {
        let args = [Value::I(2), Value::I(1), Value::I(0)];
        for mode in [Execution::AsIs, Execution::Borrowed, Execution::BorrowedChecked, Execution::Selection] {
            let order = message(EEMessageID::kMessageExchangeResources, mode, &args);
            assert_eq!(order.mode, mode);
            assert_eq!(order.kind as u8, 0xae);
            assert_eq!(order.values(), args);
        }
    }

    #[test]
    fn local_orders_decode_with_network_widths_and_defaults() {
        use crate::netmsg::bodies::{decode_order, Order, Record};
        let cmd = message(
            EEMessageID::kMessageBuildUnit,
            Execution::Selection,
            &[Value::P(3.75, -1.5), Value::I(0x1_0000_0023), Value::I(1)],
        );
        let kind = cmd.kind as u8;
        let mut bytes = cmd.fields();
        let record = Record::new(kind, &mut bytes);
        assert!(matches!(
            decode_order(&record, kind),
            Some(Order::BuildUnit { technology: 35, x: 3, y: -1, queued: true })
        ));
        let cmd = message(EEMessageID::kMessageAttackUnit, Execution::Selection, &[Value::I(-1), Value::I(1)]);
        let kind = cmd.kind as u8;
        let mut bytes = cmd.fields();
        assert!(matches!(
            decode_order(&Record::new(kind, &mut bytes), kind),
            Some(Order::AttackUnit { target: u32::MAX, queued: true, convert: false })
        ));
    }

    #[test]
    fn typed_arguments_keep_order_and_only_requested_values() {
        let args = [Value::P(1.5, -2.0), Value::I(-1), Value::F(0.25)];
        let cmd = message(EEMessageID::kMessageAttackGround, Execution::Borrowed, &args);
        assert_eq!(cmd.mode, Execution::Borrowed);
        assert_eq!(cmd.kind as u8, 0x9f);
        assert_eq!(cmd.values(), &args);
        let empty = message(EEMessageID::kMessageStopActiveGroup, Execution::Selection, &[]);
        assert!(empty.values().is_empty());
        assert_eq!(empty.kind as u8, 0x8a);
    }
}

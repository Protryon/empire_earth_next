//! Commands with no host callbacks. The live queue and standalone playback
//! resolve the same wire positions against the roster at the point of execution.
use super::{PlayerNotice, Record, SelectionEdit};
use crate::ai::command_trade::{exchange_in, Exchange};
use crate::formations::FormationKind;
use crate::game_ids::{EEImprovementKind, ResourceType};
use crate::ids::{GroupId, PlayerHandle, PlayerId, UnitHandle};
use crate::message_ids::GameMessageKind as Kind;
use crate::netmsg::decisions::DecisionKind;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::units::{
    group_obj::FormationOrder,
    player_kind::{add_resource_in, take_resource_in},
    tick::CollisionCommand,
};
use crate::world::{Player, WorldView};
use crate::World;

/// Slot zero in the player table is Gaia. A published roster takes precedence
/// while loading. Standalone worlds can also use their installed players.
pub(crate) fn sender(world: &World, slot: u8) -> Option<&Player> {
    if let Some(roster) = WorldView::from_world(world) {
        return (1..roster.num_players() as usize)
            .filter_map(|i| roster.player(i))
            .find(|p| p.slot() == slot)
            .map(|p| p.player());
    }
    world.players().find(|(id, p)| id.raw() != 0 && p.rts.slot == slot).map(|(_, p)| p)
}

/// The player of a number in a message, looked up as [`sender`] looks up a slot.
pub(super) fn seat(world: &World, index: usize) -> Option<PlayerHandle> {
    if let Some(roster) = WorldView::from_world(world) {
        roster.player(index).map(|p| p.key())
    } else {
        PlayerId::from_index(index).and_then(|id| world.player(id)).map(Player::handle)
    }
}

/// Resolve a saved unit at execution time. Staged published slots take
/// precedence over the installed roster during load.
pub(crate) fn linked_unit(world: &World, id: u32) -> Option<UnitHandle> {
    let player = if let Some(view) = WorldView::from_world(world) {
        let slot = id >> 24;
        if u64::from(slot) >= view.num_players() {
            return None;
        }
        view.player(slot as usize)?.key()
    } else {
        world.player(crate::ids::SavedUnitId::new(id).player()?)?.handle()
    };
    crate::units::player_units::UnitQuery::ById { player: Some(player), id }.resolve(world)
}

/// Only commands already admitted by the transport and fast-selection checks.
/// No backing message, player pointer or group handle survives decoding.
#[must_use]
pub struct AcceptedCommand {
    slot: u8,
    order: Order,
}

enum Order {
    Local(LocalOrder),
    ShiftMode(bool),
    Visibility,
    Report { first: i32, second: i32 },
    Stock { index: usize, amount: u32, resource: ResourceType, add: u8 },
    Attack { slot: usize, defend: bool },
}

impl AcceptedCommand {
    /// Decode the fixed fields of one accepted record. An unsupported body
    /// returns None so the caller can report the missing input at this position.
    pub fn decode(slot: u8, kind: Kind, fields: &mut [u8; EE_NETMSG_RECORD_BYTES]) -> Option<Self> {
        Self::from_record(slot, &Record::new(kind, fields))
    }

    pub(super) fn from_record(slot: u8, record: &Record<'_>) -> Option<Self> {
        let order = match record.message_type {
            Kind::EnterShiftMode | Kind::ExitShiftMode => Order::ShiftMode(record.message_type == Kind::EnterShiftMode),
            Kind::MakeWorldVisible => Order::Visibility,
            Kind::ReportStatistics => Order::Report { first: record.i32(1), second: record.i32(2) },
            Kind::AddRemoveResources => Order::Stock {
                index: record.i32(2) as usize,
                amount: record.u32(1),
                resource: ResourceType::new(record.i32(3)),
                add: record.u8(4),
            },
            Kind::AttackPlayers => Order::Attack { slot: record.i32(1) as usize, defend: record.bool(2) },
            _ => Order::Local(LocalOrder::decode(record)?),
        };
        Some(Self { slot, order })
    }

    /// Standalone playback commits the same edits without a local viewer.
    pub fn apply_in(self, world: &mut World) {
        let _ = self.apply_with_notice(world);
    }

    pub(super) fn apply_with_notice(self, world: &mut World) -> Option<PlayerNotice> {
        match self.order {
            Order::ShiftMode(enabled) => {
                let sender = sender(world, self.slot)?.handle();
                world.player_by_handle_mut(sender)?.fields.shift_mode = enabled;
                return Some(PlayerNotice::ShiftMode { sender, enabled });
            }
            Order::Visibility => {
                // A cheat code sends this: without cheats nobody does.
                if WorldView::from_world(world).is_some_and(|view| !view.cheats_enabled()) {
                    return None;
                }
                let sender = sender(world, self.slot)?.handle();
                let player = world.player_by_handle_mut(sender)?;
                player.rts.sees_all = !player.rts.sees_all;
                return Some(PlayerNotice::Visibility { sender });
            }
            Order::Report { first, second } => {
                let sender = sender(world, self.slot)?.handle();
                crate::units::player_stats::report(world, Some(sender), first, second);
            }
            Order::Local(order) => {
                let source = if matches!(order, LocalOrder::Collision(_)) { None } else { sender(world, self.slot) };
                let sender = Sender::snapshot(source);
                order.apply_in(world, sender);
            }
            Order::Attack { slot, defend } => crate::ai::units_events::attack_players(world, slot, defend),
            Order::Stock { index, resource, amount, add } => {
                let player = seat(world, index);
                // The diplomacy form sends this for its own player's store.
                if player != sender(world, self.slot).map(Player::handle) {
                    return None;
                }
                let held = tribute_held(world.player_by_handle_mut(player)?, resource)?;
                // The form gives back what it took, no more.
                let back = amount.min(*held);
                // The take's test compares unsigned, as on Windows. An add reads nothing.
                let have = if add != 0 {
                    0
                } else {
                    world
                        .player_by_handle(player)
                        .and_then(|p| p.saved.resource_caps.get(resource.index()))
                        .copied()
                        .map_or(0, i64::from)
                };
                use crate::netmsg::execute::{add_remove, AddRemove};
                let decision = add_remove(add != 0, amount, have);
                crate::netmsg::decisions::capture_decision(
                    &world.shared.recording,
                    DecisionKind::AddRemove,
                    &[i64::from(add), i64::from(amount), have, decision as i64],
                );
                match (decision, player) {
                    (AddRemove::Add, Some(player)) => {
                        *tribute_held(world.player_by_handle_mut(player)?, resource)? -= back;
                        add_resource_in(world, player, resource, back as i32);
                    }
                    (AddRemove::Take, Some(player)) => {
                        let held = tribute_held(world.player_by_handle_mut(player)?, resource)?;
                        *held = held.saturating_add(amount);
                        take_resource_in(world, player, resource, amount as i32);
                    }
                    _ => {}
                }
            }
        }
        None
    }
}

/// What `player`'s tribute form holds of `resource`; None for a number that names no resource of the store.
fn tribute_held(player: &mut Player, resource: ResourceType) -> Option<&mut u32> {
    player.fields.tribute_held.get_mut(usize::try_from(resource.stock_index()).ok()?)
}

/// The part of a tribute of `amount` that `from`'s form holds. It leaves the form with its fee.
pub(super) fn pay_from_held(world: &mut World, from: PlayerHandle, resource: ResourceType, amount: u32) -> u32 {
    let Some(player) = world.player_by_handle_mut(from) else { return 0 };
    let fee = player.fields.tribute_fee;
    let Some(held) = tribute_held(player, resource) else { return 0 };
    // The reservation includes the fee. An oversized order must never
    // turn the fee into a gift. Use the same truncation as the form, even
    // with a scenario-defined fee and a partially funded reservation.
    let cost = |gift: u32| u64::from(gift) + u64::from((fee * gift as f32) as u32);
    let mut paid = amount.min(*held);
    // A capped click followed by the last affordable unit can truncate
    // the fee twice. The original form can be one unit short of floor(total * fee).
    let reserved = u64::from(*held);
    let limit = reserved + u64::from(amount <= *held && cost(amount) == reserved + 1);
    if cost(paid) > limit {
        let mut high = paid;
        paid = 0;
        while high - paid > 1 {
            let mid = paid + (high - paid) / 2;
            if cost(mid) <= limit {
                paid = mid;
            } else {
                high = mid;
            }
        }
    }
    *held -= cost(paid).min(u64::from(*held)) as u32;
    paid
}

struct Sender {
    player: Option<PlayerHandle>,
    group: Option<GroupId>,
}

impl Sender {
    /// EEMRemoveImprovement (0x4c45b8). The clicked unit determines the type.
    /// Every matching live complex member cancels one entry on the sender,
    /// regardless of which player owns the clicked unit.
    fn cancel_selected(self, world: &mut World, target: u32, kind: EEImprovementKind) {
        use super::{Simulation, View};
        let clicked = linked_unit(world, target);
        let mut view = View(world);
        if view.hp(clicked) <= 0 {
            return;
        }
        let unit_type = view.unit_type(clicked);
        let order = crate::units::player::ImprovementOrder { unit_type, kind };
        for i in 0..view.group_count(self.group) {
            let mut view = View(world);
            let member = view.group_unit(self.group, i);
            if view.unit_type(member) == unit_type && view.hp(member) > 0 && view.complex(member).is_some() {
                if let Some(player) = self.player {
                    order.cancel_next(world, player);
                }
            }
        }
    }

    fn snapshot(source: Option<&Player>) -> Self {
        Self { player: source.map(Player::handle), group: source.and_then(|p| p.objects.active_group) }
    }
}

/// AI scripts already resolved their borrowed slot. They use the same
/// decoding and execution without looking up the sender a second time.
enum LocalOrder {
    Collision(CollisionCommand),
    Exchange(Exchange),
    /// `None` for a number that names no formation: the group keeps the one it has.
    Formation {
        kind: Option<FormationKind>,
        b5c: bool,
    },
    /// Without a kind the record's number names no improvement, and nothing can be queued for it.
    RemoveImprovement {
        target: u32,
        kind: Option<EEImprovementKind>,
    },
    Selection(SelectionEdit),
}

impl LocalOrder {
    fn decode(record: &Record<'_>) -> Option<Self> {
        Some(match record.message_type {
            Kind::ToggleCollisionDetection => {
                Self::Collision(CollisionCommand { unit: record.i32(1), mode: record.i32(2) })
            }
            Kind::ExchangeResources => Self::Exchange(Exchange {
                sell: record.u8(1),
                resource: ResourceType::new(record.i32(2)),
                bulk: record.bool(3),
            }),
            Kind::RemoveImprovement => {
                Self::RemoveImprovement { target: record.u32(1), kind: EEImprovementKind::from_id(record.u32(2)) }
            }
            Kind::ChangeFormation => {
                Self::Formation { kind: FormationKind::from_id(record.u32(1)), b5c: record.bool(2) }
            }
            _ => Self::Selection(SelectionEdit::decode(record)?),
        })
    }

    fn apply_in(self, world: &mut World, sender: Sender) {
        let Sender { player, group } = sender;
        match self {
            Self::Collision(command) => world.collision_settings.apply(command),
            Self::Exchange(order) => exchange_in(world, player, order),
            Self::Formation { kind, b5c } => {
                if let (Some(player), Some(kind)) = (player, kind) {
                    FormationOrder::Network { kind, b5c }.apply_in(world, player);
                }
            }
            Self::RemoveImprovement { target, kind } => {
                if let Some(kind) = kind {
                    sender.cancel_selected(world, target, kind);
                }
            }
            Self::Selection(edit) => edit.apply_in(world, group),
        }
    }
}

impl Record<'_> {
    pub(crate) fn apply_local(&self, world: &mut World, sender: Option<PlayerHandle>) -> bool {
        let Some(order) = LocalOrder::decode(self) else { return false };
        let resolved = Sender::snapshot(sender.and_then(|p| world.player_by_handle(p)));
        order.apply_in(world, resolved);
        true
    }
}

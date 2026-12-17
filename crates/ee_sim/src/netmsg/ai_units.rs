//! A local order advances under the sender's World edit. Only owned actions
//! cross the callback boundary. Footprint tests only read the current edit.

use super::bodies::{
    decode_order, AcceptedImprovement, DeleteRefund, Improvement, Order, OrderRoute, Record, ReplantOrders, Research,
    SelectedAction, SelectedOrders, UnitCommand, View,
};
use crate::message_ids::EEMessageID;
use crate::units::cu_body::game::Game;
use crate::units::{cu_cargo, uu_body::Replacement, uu_ffi};
use crate::world::{game_hooks::GameWorld, outputs::Output, PlayerView, WorldView};

#[derive(Default)]
pub(crate) struct Orders {
    selection: Option<SelectedOrders>,
    resume: Resume,
    no_room: bool,
}

#[derive(Default)]
enum Resume {
    #[default]
    Next,
    Rejected(Vec<u8>),
    UpdateJit,
    SetPacked {
        unit: u64,
        packed: bool,
    },
}

pub(crate) enum Action {
    Select(crate::units::player_objects::SelectedGroupHandle, u64),
    Unit {
        player: u64,
        group: u64,
        order: Order,
    },
    Improve(Improvement),
    Delete(u64, Option<DeleteRefund>),
    Replace(Replacement, bool),
    Research(u64, Research),
    Replant(ReplantOrders),
    /// Deliver queued outputs before reading another member or restoring the slot.
    Publish,
}

impl Orders {
    pub(crate) fn start_in(
        &mut self,
        world: &mut crate::World,
        roster: Option<WorldView<'_>>,
        sender: Option<PlayerView<'_>>,
        kind: EEMessageID,
        record: &Record<'_>,
    ) -> Option<Action> {
        if let Some(order) = decode_order(record, kind as u8) {
            let route = order.route(record);
            let actor = match route {
                OrderRoute::Independent => None,
                OrderRoute::NamedGroup(index) => match roster {
                    Some(roster) => roster.player(index as usize),
                    // An installed AI can only name its own selection. The
                    // sender already passed the borrowed-slot check.
                    None => {
                        let actor = sender?;
                        let slot = crate::ids::PlayerId::from_index(usize::try_from(index).ok()?)?;
                        if world.player(slot)?.as_handle() != actor.handle() || actor.id() != u32::from(slot.raw()) {
                            return None;
                        }
                        Some(actor)
                    }
                },
                OrderRoute::Sender | OrderRoute::SenderGroup => sender,
            };
            let player = actor.map_or(0, |p| p.handle());
            let group = match route {
                OrderRoute::Independent | OrderRoute::Sender => 0,
                OrderRoute::SenderGroup | OrderRoute::NamedGroup(_) => {
                    actor.map_or(0, |p| p.player().objects.mActiveGroup.raw() as u64)
                }
            };
            return Some(Action::Unit { player, group, order });
        }
        if kind == EEMessageID::kMessageImproveUnit {
            return AcceptedImprovement::decode(record)?.resolve(world).map(Action::Improve);
        }
        let selection = sender.map_or((0, 0), |p| (p.handle(), p.player().objects.mActiveGroup.raw() as u64));
        if kind == EEMessageID::kMessageReplantFarms {
            return ReplantOrders::start_in(world, record.u32(1), selection).map(Action::Replant);
        }
        let (orders, first) =
            SelectedOrders::start(&mut View(world), record, selection, super::bodies::PlacementMap::Active)?;
        self.selection = Some(orders);
        self.advance(world, first)
    }

    fn player(&self) -> u64 {
        self.selection.as_ref().expect("a selected order").player
    }

    pub(crate) fn resume_in(&mut self, world: &mut crate::World) -> Option<Action> {
        self.advance(world, None)
    }

    fn advance(&mut self, world: &mut crate::World, mut first: Option<SelectedAction>) -> Option<Action> {
        loop {
            match std::mem::take(&mut self.resume) {
                Resume::Next => {}
                Resume::Rejected(reason) => {
                    world.improvement_rejected(reason);
                    return Some(Action::Publish);
                }
                Resume::UpdateJit => {
                    world.local_feedback(self.player(), Output::UpdateJit);
                    return Some(Action::Publish);
                }
                Resume::SetPacked { unit, packed } => {
                    world.units_mut().get_by_handle_mut(unit).expect("replacement unit").complex.mIsPacked = packed;
                }
            }
            let orders = self.selection.as_mut()?;
            let action = first.take().or_else(|| orders.next(&mut View(world)));
            match action {
                Some(SelectedAction::Delete(u, quote)) => return Some(Action::Delete(u, quote)),
                Some(SelectedAction::Research(unit, change)) => return Some(Action::Research(unit, change)),
                Some(SelectedAction::Replace(request, packed)) => return Some(Action::Replace(request, packed)),
                Some(SelectedAction::NoRoom) => self.no_room = true,
                None if std::mem::take(&mut self.no_room) => {
                    world.local_feedback(orders.player, Output::MayNotUnpack);
                    return Some(Action::Publish);
                }
                None => return None,
            }
        }
    }

    pub(crate) fn apply(&mut self, owner: &dyn GameWorld, action: Action) {
        match action {
            Action::Select(group, unit) => crate::units::group_obj::add(
                &mut crate::units::group_host::GameGroups::for_owner(owner),
                group.cast(),
                unit,
            ),
            Action::Unit { player, group, order } => {
                // No network message survives to receive created classes or path results.
                crate::units::ffi::unit_order(owner, player, group, order);
            }
            Action::Improve(order) => {
                if let Some(reason) = order.purchase(owner) {
                    self.resume = Resume::Rejected(reason);
                }
            }
            Action::Delete(u, quote) => {
                for command in UnitCommand::deletion(quote) {
                    command.apply(owner, u);
                }
            }
            Action::Replace(request, packed) => {
                let old = request.unit;
                let new = crate::units::uu_body::game::replace_for_owner(owner, request);
                if !packed {
                    let site = crate::units::uu_world::ClearanceSite::Unpack {
                        source: old,
                        replacement: new,
                        player: self.player(),
                    };
                    uu_ffi::step_aside_in(owner, site);
                }
                self.resume = Resume::SetPacked { unit: new, packed };
            }
            Action::Research(unit, change) => {
                match change {
                    Research::Toggle => cu_cargo::toggle_jit(&mut Game::for_owner(owner), unit),
                    Research::Remove { technology, count } => {
                        for _ in 0..count {
                            cu_cargo::remove_research(&mut Game::for_owner(owner), unit, technology, 0);
                        }
                    }
                }
                self.resume = Resume::UpdateJit;
            }
            Action::Replant(orders) => orders.apply(owner),
            Action::Publish => {}
        }
    }
}

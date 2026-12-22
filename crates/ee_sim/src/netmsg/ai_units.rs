//! A local order advances under the sender's World edit. Only owned actions
//! cross the callback boundary. Footprint tests only read the current edit.

use super::bodies::{
    decode_order, AcceptedImprovement, Order, OrderRoute, Record, Replaced, ReplantOrders, Research, SelectedAction,
    SelectedOrders, UnitCommand, View,
};
use crate::ids::PlayerHandle;
use crate::message_ids::EEMessageID;
use crate::units::cu_body::game::Game;
use crate::units::{cu_cargo, uu_body::Replacement};
use crate::world::{game_hooks::GameWorld, outputs::Output, PlayerView};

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
    UpdateJit,
    SetPacked(Replaced),
}

pub(crate) enum Action {
    Select(Option<crate::ids::GroupId>, u64),
    Unit {
        player: Option<PlayerHandle>,
        group: u64,
        order: Order,
    },
    Delete(u64),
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
        roster: Option<crate::world::view::Header>,
        sender: Option<PlayerHandle>,
        kind: EEMessageID,
        record: &Record<'_>,
    ) -> Option<Action> {
        let sender = sender.and_then(|p| PlayerView::from_world_handle(world, p));
        if let Some(order) = decode_order(record, kind as u8) {
            let route = order.route(record);
            let actor = match route {
                OrderRoute::Independent => None,
                OrderRoute::NamedGroup(index) => match roster {
                    Some(header) => header.of(world).in_arena(world).player(index as usize),
                    // An installed AI can only name its own selection. The
                    // sender already passed the borrowed-slot check.
                    None => {
                        let actor = sender?;
                        let slot = crate::ids::PlayerId::from_index(usize::try_from(index).ok()?)?;
                        if world.player(slot)?.handle() != actor.key() || actor.id() != u32::from(slot.raw()) {
                            return None;
                        }
                        Some(actor)
                    }
                },
                OrderRoute::Sender | OrderRoute::SenderGroup => sender,
            };
            let player = actor.map(|p| p.key());
            let group = match route {
                OrderRoute::Independent | OrderRoute::Sender => 0,
                OrderRoute::SenderGroup | OrderRoute::NamedGroup(_) => {
                    actor.map_or(0, |p| p.player().objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw))
                }
            };
            return Some(Action::Unit { player, group, order });
        }
        if kind == EEMessageID::kMessageImproveUnit {
            AcceptedImprovement::decode(record)?.apply_in(world)?;
            return Some(Action::Publish);
        }
        let selection = sender.map_or((None, 0), |p| {
            (Some(p.key()), p.player().objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw))
        });
        if kind == EEMessageID::kMessageReplantFarms {
            return ReplantOrders::start_in(world, record.u32(1), selection).map(Action::Replant);
        }
        let (orders, first) = SelectedOrders::start(
            &mut View(world),
            super::bodies::SelectedInput::decode(record)?,
            selection,
            super::bodies::PlacementMap::Active,
        )?;
        self.selection = Some(orders);
        self.advance(world, first)
    }

    fn player(&self) -> Option<PlayerHandle> {
        self.selection.as_ref().expect("a selected order").player
    }

    pub(crate) fn resume_in(&mut self, world: &mut crate::World) -> Option<Action> {
        self.advance(world, None)
    }

    fn advance(&mut self, world: &mut crate::World, mut first: Option<SelectedAction>) -> Option<Action> {
        loop {
            match std::mem::take(&mut self.resume) {
                Resume::Next => {}
                Resume::UpdateJit => {
                    world.local_feedback(PlayerHandle::opt_u64(self.player()), Output::UpdateJit);
                    return Some(Action::Publish);
                }
                Resume::SetPacked(done) => done.finish(world),
            }
            let orders = self.selection.as_mut()?;
            let action = first.take().or_else(|| orders.next(&mut View(world)));
            match action {
                Some(SelectedAction::Delete(u, quote)) => {
                    if let Some(quote) = quote {
                        quote.credit(world);
                    }
                    return Some(Action::Delete(u));
                }
                Some(SelectedAction::Research(unit, change)) => return Some(Action::Research(unit, change)),
                Some(SelectedAction::Replace(request, packed)) => return Some(Action::Replace(request, packed)),
                Some(SelectedAction::NoRoom) => self.no_room = true,
                None if std::mem::take(&mut self.no_room) => {
                    world.local_feedback(PlayerHandle::opt_u64(orders.player), Output::MayNotUnpack);
                    return Some(Action::Publish);
                }
                None => return None,
            }
        }
    }

    pub(crate) fn apply(&mut self, owner: &dyn GameWorld, action: Action, sim_world: &mut crate::World) {
        match action {
            Action::Select(group, unit) => {
                let Some(unit) = crate::ids::UnitHandle::from_u64(unit) else { return };
                crate::units::group_obj::add(
                    &mut crate::units::group_host::GameGroups::for_owner(owner),
                    group.expect("selection"),
                    unit,
                    sim_world,
                )
            }
            Action::Unit { player, group, order } => {
                // No network message survives to receive created classes or path results.
                crate::units::ffi::unit_order(owner, PlayerHandle::opt_u64(player), group, order, sim_world);
            }
            Action::Delete(u) => {
                let _ = UnitCommand::Kill.apply(owner, u, sim_world);
            }
            Action::Replace(request, packed) => {
                self.resume = Resume::SetPacked(Replaced::replace(owner, request, self.player(), packed, sim_world));
            }
            Action::Research(unit, change) => {
                match change {
                    Research::Toggle => cu_cargo::toggle_jit(
                        &mut Game::for_owner(owner),
                        crate::ids::UnitHandle::from_u64(unit),
                        sim_world,
                    ),
                    Research::Remove { technology, count } => {
                        for _ in 0..count {
                            cu_cargo::remove_research(
                                &mut Game::for_owner(owner),
                                crate::ids::UnitHandle::from_u64(unit),
                                technology,
                                0,
                                sim_world,
                            );
                        }
                    }
                }
                self.resume = Resume::UpdateJit;
            }
            Action::Replant(orders) => orders.apply(owner, sim_world),
            Action::Publish => {}
        }
    }
}

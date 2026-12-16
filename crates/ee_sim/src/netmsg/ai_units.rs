//! A local order advances under the sender's World edit. Only owned actions
//! cross the callback boundary, including the results of placement checks.

use super::bodies::{
    decode_order, delete_quote, DeleteRefund, Footprint, GateOrder, Improvement, Order, Record, Research,
    SelectedAction, SelectedOrders, Simulation, View,
};
use crate::message_ids::EEMessageID;
use crate::units::cu_body::game::Game;
use crate::units::{cu_cargo, cu_world, player, rec, uc_create, unit_calls, uu_adapt, uu_body::Replacement, uu_ffi};
use crate::world::{game_hooks::GameWorld, outputs::Output, PlayerView, WorldView};

#[derive(Default)]
pub(crate) struct Orders {
    selection: Option<SelectedOrders>,
    resume: Resume,
    no_room: bool,
    flush: bool,
}

#[derive(Default)]
enum Resume {
    #[default]
    Next,
    Authorized(u64),
    Rejected(Vec<u8>),
    UpdateJit,
    Probe(Replacement, Footprint),
    Unpacked {
        old: u64,
        new: u64,
    },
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
    Gate(GateOrder),
    Improve(Improvement),
    Permission(u64),
    Delete(u64, Option<DeleteRefund>),
    Place {
        free_camera: bool,
    },
    Replace(Replacement, bool),
    StepAside {
        unit: u64,
        class: u64,
        at: [i32; 2],
    },
    Research(u64, Research),
    Replant {
        farm: u64,
        player: u64,
    },
    Flush,
    /// Deliver queued outputs before reading another member or restoring the slot.
    Publish,
}

impl Orders {
    pub(crate) fn start_in(
        &mut self,
        world: &mut crate::World,
        roster: WorldView<'_>,
        sender: Option<PlayerView<'_>>,
        kind: EEMessageID,
        record: &Record<'_>,
    ) -> Option<Action> {
        if let Some(order) = decode_order(record, kind as u8) {
            let actor = match order {
                Order::BuildWall { .. } => roster.player(record.i32(4) as usize),
                _ => sender,
            };
            let player = actor.map_or(0, |p| p.handle());
            let group = match order {
                Order::SetRallyGoal { .. } | Order::HackNewUnit { .. } => 0,
                _ => actor.map_or(0, |p| p.player().objects.mActiveGroup.raw() as u64),
            };
            return Some(Action::Unit { player, group, order });
        }
        match kind {
            EEMessageID::kMessageBuildGate => return Some(Action::Gate(record.gate_order())),
            EEMessageID::kMessageImproveUnit => return View(world).improvement(record).map(Action::Improve),
            _ => {}
        }
        let selection = sender.map_or((0, 0), |p| (p.handle(), p.player().objects.mActiveGroup.raw() as u64));
        let (orders, first) = SelectedOrders::start(&mut View(world), record, selection)?;
        self.flush = orders.flush();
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
                Resume::Authorized(u) => return Some(Action::Delete(u, delete_quote(&mut View(world), u))),
                Resume::Rejected(reason) => {
                    world.improvement_rejected(reason);
                    return Some(Action::Publish);
                }
                Resume::UpdateJit => {
                    world.local_feedback(self.player(), Output::UpdateJit);
                    return Some(Action::Publish);
                }
                Resume::Probe(request, mut check) => {
                    while check.pending() {
                        let [x, y] = check.tile;
                        if world.map().and_then(|map| map.tile(x, y)).is_some() {
                            self.resume = Resume::Probe(request, check);
                            return Some(Action::Place { free_camera: world.shared.camera.free() });
                        }
                        check.checked(false);
                    }
                    if check.fits {
                        return Some(Action::Replace(request, false));
                    }
                    self.no_room = true;
                }
                Resume::Unpacked { old, new } => {
                    let source = rec::unit_in(world, old).expect("source retained during replacement");
                    return Some(Action::StepAside {
                        unit: new,
                        class: rec::unit_class_handle_in(world, new),
                        at: [source.rts.mTileX, source.rts.mTileY],
                    });
                }
                Resume::SetPacked { unit, packed } => {
                    world.units_mut().get_by_handle_mut(unit).expect("replacement unit").complex.mIsPacked = packed;
                }
            }
            let orders = self.selection.as_mut()?;
            let action = first.take().or_else(|| orders.next(&mut View(world)));
            match action {
                Some(SelectedAction::CheckDelete(u)) => return Some(Action::Permission(u)),
                Some(SelectedAction::Research(unit, change)) => return Some(Action::Research(unit, change)),
                Some(SelectedAction::Replant { farm, player }) => {
                    self.flush = true;
                    return Some(Action::Replant { farm, player });
                }
                Some(SelectedAction::Replace(request, None)) => return Some(Action::Replace(request, true)),
                Some(SelectedAction::Replace(request, Some(check))) => self.resume = Resume::Probe(request, check),
                None if std::mem::take(&mut self.no_room) => {
                    world.local_feedback(orders.player, Output::MayNotUnpack);
                    return Some(Action::Publish);
                }
                None if std::mem::take(&mut self.flush) => return Some(Action::Flush),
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
            Action::Gate(order) => order.apply(owner),
            Action::Improve(order) => {
                if let Some(reason) = crate::ai::command_improve::improve_unit(owner, order) {
                    self.resume = Resume::Rejected(reason);
                }
            }
            Action::Permission(u) => {
                if cu_world::can_delete(&mut Game::for_owner(owner), u) {
                    self.resume = Resume::Authorized(u);
                }
            }
            Action::Delete(u, quote) => {
                if let Some(DeleteRefund { player, node, factor }) = quote {
                    if let Some(refs) = player::refs_of(owner, player) {
                        refs.economy(|e| e.refund(owner, node.to_raw(), 0x20, factor));
                    }
                }
                unit_calls::game::kill_for(owner, u, true, false, false);
            }
            Action::Place { free_camera } => {
                let player = self.player();
                let Resume::Probe(_, check) = &mut self.resume else { unreachable!("missing footprint") };
                let ok = uu_adapt::can_place_at(
                    owner,
                    free_camera,
                    (player, check.kind as i32),
                    [check.at[0] as f32, check.at[1] as f32, 0.0],
                    check.tile.map(|coord| coord as i32),
                    false,
                    0,
                );
                check.checked(ok);
            }
            Action::Replace(request, packed) => {
                let old = request.unit;
                let new = crate::units::uu_body::game::replace_for_owner(owner, request);
                self.resume =
                    if packed { Resume::SetPacked { unit: new, packed } } else { Resume::Unpacked { old, new } };
            }
            Action::StepAside { unit, class, at } => {
                uu_ffi::step_aside_in(owner, unit, class, self.player(), at, true);
                self.resume = Resume::SetPacked { unit, packed: false };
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
            Action::Replant { farm, player } => uc_create::game::replant(owner, farm, player),
            Action::Flush => crate::app::active::flush_world(owner),
            Action::Publish => {}
        }
    }
}

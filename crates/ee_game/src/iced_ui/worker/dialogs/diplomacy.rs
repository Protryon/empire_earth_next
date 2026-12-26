//! Model for the local diplomacy screen. Only the concrete commands
//! produced by the desktop controller are proposed to the other players.
use crate::hud::{hud_sends, resource::Resource};
use crate::iced_ui::{diplomacy as ui, hud::dialogs::Change, nav::Model};
use crate::menu::{
    diplomacy::{self, Control, DiplomacyEvent},
    diplomacy_ffi::{self, Channel},
};
use ee_data::player::ComputerEngine;
use ee_sim::{
    ids::{NetSlot, PlayerId},
    World,
};
use ee_web_api::{Diplomacy, Order};

pub(super) struct Form {
    model: Model,
    online: bool,
    host: bool,
    shift: bool,
    closed: bool,
    orders: Vec<Order>,
}

impl Form {
    pub(super) fn open(world: &mut World, online: bool, me: PlayerId) -> Self {
        let mut form = Self {
            model: Default::default(),
            online,
            host: world.player(me).is_some_and(|p| p.rts.slot == NetSlot::Host.raw()),
            shift: false,
            closed: false,
            orders: Vec::new(),
        };
        diplomacy::dispatch(&mut form, DiplomacyEvent::Open, world);
        form
    }
    pub(super) fn apply(&mut self, action: ui::Action, shift: bool, world: &mut World) {
        self.shift = shift;
        diplomacy_ffi::apply(self, action, world);
    }
    pub(super) fn response(&mut self, world: &mut World) -> Change {
        let orders = std::mem::take(&mut self.orders);
        if self.closed {
            return Change::Orders(orders);
        }
        Change::Diplomacy { snapshot: Box::new(ui::Snapshot::read(self, world)), orders }
    }
    fn send(&mut self, diplomacy: Diplomacy) {
        self.orders.push(Order { kind: "diplomacy".to_owned(), diplomacy: Some(diplomacy), ..Default::default() })
    }
}

impl Channel for Form {
    fn model<R>(&mut self, op: impl FnOnce(&mut Model) -> R) -> Option<R> {
        Some(op(&mut self.model))
    }
    fn toggle(&mut self, control: Control, checked: bool) {
        self.model.set_checked(control.number(), checked);
    }
    fn shift(&mut self) -> bool {
        self.shift
    }
    fn close(&mut self) {
        self.closed = true;
    }
    fn multiplayer(&mut self, _: &World) -> bool {
        self.online
    }
    fn server(&mut self, _: &World) -> bool {
        self.host
    }
    fn pay(&mut self, to: PlayerId, amounts: [u32; 5]) {
        self.send(Diplomacy::Tribute { to: to.raw(), amounts })
    }
    fn change(&mut self, _: PlayerId, resource: Resource, amount: u32, refund: bool) {
        if amount != 0 {
            self.send(Diplomacy::Reserve { resource: resource.index() as u8, amount, refund })
        }
    }
    fn stance(&mut self, to: PlayerId, hostile: bool) {
        self.send(Diplomacy::Stance { to: to.raw(), hostile })
    }
    fn chat(&mut self, to: PlayerId, selected: bool) {
        self.send(Diplomacy::Chat { to: to.raw(), selected })
    }
    fn computer(&mut self, to: PlayerId, engine: ComputerEngine, difficulty: u8) {
        self.send(Diplomacy::Computer { to: to.raw(), engine: engine.number(), difficulty })
    }
}

/// Rebuild each message from the turn's sender and game rules. This
/// boundary never accepts a raw record, an arbitrary balance or a payer.
pub(crate) fn resolve(world: &World, me: PlayerId, action: Diplomacy) -> Result<ee_web_sim::Negotiation, &'static str> {
    let other = |slot| {
        PlayerId::new(slot)
            .filter(|&id| {
                id != me
                    && id != PlayerId::GAIA
                    && world.player(id).is_some_and(|p| !p.rts.observer_mode && p.saved.game_result != 2)
            })
            .ok_or("Inactive diplomacy player")
    };
    let mut ai = None;
    let command = match action {
        Diplomacy::Reserve { resource, amount, refund } => {
            let resource = *Resource::ALL.get(resource as usize).ok_or("Invalid tribute resource")?;
            hud_sends::change_resource(me, resource, amount, refund)
        }
        Diplomacy::Tribute { to, amounts } => hud_sends::tribute(other(to)?, &amounts),
        Diplomacy::Stance { to, hostile } => {
            if ee_web_sim::rules(world).lock_teams {
                return Err("Teams are locked");
            }
            hud_sends::stance(other(to)?, hostile)
        }
        Diplomacy::Chat { to, selected } => hud_sends::custom_chat(other(to)?, selected),
        Diplomacy::Computer { to, engine, difficulty } => {
            let player = other(to)?;
            let choice = ComputerEngine::from_number(engine);
            if world.player(me).is_none_or(|p| p.rts.slot != NetSlot::Host.raw())
                || world.player(player).is_none_or(|p| !p.is_computer())
                || crate::computer_menu::difficulty_locked(world)
                || !crate::computer_menu::ais()
                    .iter()
                    .any(|a| a.engine == choice && a.difficulties.contains(&difficulty))
            {
                return Err("Invalid computer player change");
            }
            ai = Some(crate::cp_engine::entry_by_choice(choice).ok_or("Unknown AI")?.id.as_slice());
            hud_sends::computer_ai(player, choice, difficulty)
        }
    };
    Ok(ee_web_sim::Negotiation { command, ai })
}

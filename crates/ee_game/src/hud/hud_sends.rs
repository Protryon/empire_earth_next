//! The UI's game messages built in Rust (the UI thread lane, round 1): the host cases whose whole body was
//! `gCommunications->ProcessLocalUserInput(new EEMRecord(kind, {values}))` over their arguments are one
//! [`Msg`] each, made by `EEMRecord`'s constructor through `action_record` (gamecpp mrecord.rs; `EEMRecordValue`'s
//! conversions: an integer as `long long`, a float, a point) and sent through `es_direct::send_local`: the game
//! screens' (`EEScreens.cpp`: the hot keys', chat, main game form, diplomacy and options events), the icon bar's, the
//! portrait's, the command buttons' and the main form's mouse modes'. The values keep the original's casts: a `(long)`
//! of a 32- or 64-bit argument is [`long`] (32 bits on Windows), an `unsigned char` [`byte`], a `bool` `!= 0`. The ones
//! that read an object (the first selected unit, the button's tech, the physics' time) are not here.

use crate::commands::game_actions::ActionValue;
use crate::hud::icon_bar::Order;
use crate::hud::main_game::MainGameMessage;
use crate::hud::portrait::Cancellation;
use crate::hud::resource::Resource;
use crate::hud::status_button::ButtonMessage;
use crate::input::hot_keys::{GroupAction, Selection};
use crate::input::mouse_modes::AirportCommand;
use ee_sim::ids::{PlayerId, SavedUnitId};
use ee_sim::message_ids::GameMessageKind as Kind;

/// One record message: its kind and its members in wire order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Msg {
    pub kind: Kind,
    pub values: Vec<ActionValue>,
}

/// An integer member (`long long`).
pub(crate) fn int(v: i64) -> ActionValue {
    ActionValue::Int(v)
}

/// `(long)v`: the low bits as a C `long` (32 bits on Windows).
pub(crate) fn long(v: i64) -> ActionValue {
    int(v as i32 as i64)
}

/// `(unsigned char)v`.
pub(crate) fn byte(v: i64) -> ActionValue {
    int(v as u8 as i64)
}

/// `v != 0`.
pub(crate) fn flag(v: i64) -> ActionValue {
    int((v != 0) as i64)
}

fn float(v: f32) -> ActionValue {
    ActionValue::Float(v)
}

fn point(x: f32, y: f32) -> ActionValue {
    ActionValue::Point([x, y])
}

/// Construct the record from the shortcut's typed action. Group numbers
/// occupy a byte on the wire. Unit identifiers retain all 32 bits.
pub(crate) fn shortcut(selection: Selection) -> Msg {
    let (kind, values) = match selection {
        Selection::Group { action, group } => {
            let group = int(i64::from(group));
            match action {
                GroupAction::Select { add } => (Kind::SavedGroupSelect, vec![group, int(i64::from(add))]),
                GroupAction::AddSelection => (Kind::SavedGroupAddSelection, vec![group]),
                GroupAction::Create => (Kind::SavedGroupCreate, vec![group]),
            }
        }
        Selection::SelectUnit(id) => (Kind::SelectUnit, vec![int(i64::from(id))]),
        Selection::AddUnit(id) => (Kind::AlwaysAddUnitToSelectedGroup, vec![int(i64::from(id))]),
    };
    Msg { kind, values }
}

/// The local player's resignation.
pub(crate) fn resign() -> Msg {
    Msg { kind: Kind::Resign, values: Vec::new() }
}

/// Whom the local player's chat reaches.
pub(crate) fn chat_type(recipient: u32) -> Msg {
    Msg { kind: Kind::SelectPlayerChatType, values: vec![long(recipient.into())] }
}

/// `amount` of `resource` added to `player`'s store or taken from it.
pub(crate) fn change_resource(player: PlayerId, resource: Resource, amount: u32, add: bool) -> Msg {
    let values = vec![int(amount.into()), int(player.raw().into()), long(resource as i64), byte(add.into())];
    Msg { kind: Kind::AddRemoveResources, values }
}

/// The local player's stance towards `player`.
pub(crate) fn stance(player: PlayerId, hostile: bool) -> Msg {
    Msg { kind: Kind::SetDiplomaticStance, values: vec![long(player.raw().into()), long(hostile.into())] }
}

/// Whether `player` gets the local player's custom chat.
pub(crate) fn custom_chat(player: PlayerId, selected: bool) -> Msg {
    Msg { kind: Kind::SelectCustomPlayerForChat, values: vec![long(player.raw().into()), flag(selected.into())] }
}

/// port: computer `player`'s new AI and difficulty.
pub(crate) fn computer_ai(player: PlayerId, engine: ee_sim::ai::seat::ComputerEngine, difficulty: u8) -> Msg {
    Msg {
        kind: Kind::ComputerAi,
        values: vec![long(player.raw().into()), long(engine.number().into()), long(difficulty.into())],
    }
}

/// The main game's events' messages; `player` is the current one, -1 in an attack without one.
pub(crate) fn main_game(message: MainGameMessage, player: Option<PlayerId>) -> Msg {
    let (kind, values) = match message {
        MainGameMessage::IncrementRallyTimer(timer) => (Kind::IncrementRallyTimer, vec![byte(timer as i64)]),
        MainGameMessage::KillUnits { all } => (Kind::KillUnit, vec![flag(all.into())]),
        MainGameMessage::AttackPlayers { allies } => (Kind::AttackPlayers, {
            let player = player.map_or(-1, |player| player.raw().into());
            vec![long(player), flag(allies.into())]
        }),
        MainGameMessage::GameSpeed(speed) => (Kind::GameSpeed, vec![float(speed)]),
        MainGameMessage::SetBehavior(behavior) => (Kind::SetUnitBehavior, vec![long(behavior.number().into())]),
    };
    Msg { kind, values }
}

/// `EEMPayTribute` to player `to` of the diplomacy form's amounts (food, wood, gold, stone, iron: the members are
/// food, gold, iron, stone, wood).
pub(crate) fn tribute(to: PlayerId, amounts: &[u32; 5]) -> Msg {
    let m = |i: usize| int(amounts[i] as i64);
    Msg { kind: Kind::PayTribute, values: vec![m(0), m(2), m(4), m(3), m(1), byte(to.raw().into())] }
}

/// Selection orders carry saved IDs and signed tile coordinates until
/// encoding the network record. No packed tile or unit handle leaves the HUD.
pub(crate) fn icon_bar(order: Order) -> Msg {
    let id = |id: ee_sim::ids::SavedUnitId| long(i64::from(id.raw()));
    let (kind, values) = match order {
        Order::Select(unit) => (Kind::SelectUnit, vec![id(unit)]),
        Order::Unload { transport, cargo } => (Kind::ImmediateCargoUnload, vec![id(transport), id(cargo), flag(0)]),
        Order::Scramble { aircraft, tile: (x, y) } => {
            (Kind::ScrambleAircraft, vec![long(i64::from(x)), long(i64::from(y)), id(aircraft)])
        }
        Order::Remove(unit) => (Kind::RemoveUnitFromSelectedGroup, vec![id(unit)]),
    };
    Msg { kind, values }
}

/// Research cancellation includes two additional wire flags. Improvement
/// cancellation contains only the selected unit and improvement.
pub(crate) fn portrait(unit: ee_sim::ids::SavedUnitId, action: Cancellation) -> Msg {
    let id = int(i64::from(unit.raw()));
    match action {
        Cancellation::Research(technology) => {
            Msg { kind: Kind::RemoveTechnology, values: vec![id, long(technology.raw().into()), flag(1), flag(0)] }
        }
        Cancellation::Improvement(attribute) => {
            Msg { kind: Kind::RemoveImprovement, values: vec![id, long(attribute as i64)] }
        }
    }
}

/// The command buttons' messages; `None` for those that read the first unit or the button's technology.
pub(crate) fn status_button(message: ButtonMessage) -> Option<Msg> {
    let (kind, values) = match message {
        ButtonMessage::Stop => (Kind::StopActiveGroup, vec![]),
        ButtonMessage::Disband => (Kind::Disband, vec![]),
        ButtonMessage::SelfDestruct => (Kind::SelfDestruct, vec![]),
        ButtonMessage::Patrol => (Kind::Patrol, vec![int(-1)]),
        ButtonMessage::ReplantFarms => (Kind::ReplantFarms, vec![int(-1)]),
        ButtonMessage::ClearAirport => (Kind::ClearAirportCommands, vec![]),
        ButtonMessage::Explore => (Kind::Explore, vec![]),
        ButtonMessage::Lock(lock) => (Kind::LockUnlock, vec![flag(lock.into())]),
        ButtonMessage::Pack(pack) => (Kind::PackUnpack, vec![flag(pack.into())]),
        ButtonMessage::GoFanatic => (Kind::GoFanatic, vec![]),
        ButtonMessage::JustInTime => (Kind::JitManufacturing, vec![]),
        ButtonMessage::Exchange { trade, shift } => {
            (Kind::ExchangeResources, vec![flag(trade.sell.into()), long(trade.resource as i64), flag(shift.into())])
        }
        ButtonMessage::Unload | ButtonMessage::Research { .. } | ButtonMessage::CancelResearch { .. } => {
            return None;
        }
    };
    Some(Msg { kind, values })
}

/// Airport and rally targets occupy a signed field. Only an absent
/// target uses the all-ones sentinel. Building IDs stay unsigned.
fn target_value(target: Option<SavedUnitId>) -> ActionValue {
    int(SavedUnitId::to_record(target).into())
}

pub(crate) fn airport(command: AirportCommand, [x, y]: [f32; 2], target: Option<SavedUnitId>, queued: bool) -> Msg {
    let values = vec![point(x, y), long(command as i64), target_value(target), int(queued.into())];
    Msg { kind: Kind::SetAirportCommand, values }
}

pub(crate) fn rally(building: SavedUnitId, at: [f32; 2], target: Option<SavedUnitId>, queued: bool) -> Msg {
    let values = vec![ActionValue::Point(at), target_value(target), int(building.raw().into()), int(queued.into())];
    Msg { kind: Kind::SetRallyGoal, values }
}

/// Load uses the picked part directly. Heal and conversion target
/// the part's parent. These messages use unsigned unit numbers.
pub(crate) fn load_garrison(picked: SavedUnitId, first: SavedUnitId) -> Msg {
    Msg { kind: Kind::LoadGarrison, values: vec![int(picked.raw().into()), int(first.raw().into()), int(0)] }
}

pub(crate) fn unload(first: SavedUnitId, [x, y]: [i32; 2]) -> Msg {
    Msg { kind: Kind::UnloadTransport, values: vec![int(first.raw().into()), int(x.into()), int(y.into())] }
}

pub(crate) fn heal(picked: SavedUnitId) -> Msg {
    Msg { kind: Kind::HealUnit, values: vec![int(picked.raw().into())] }
}

pub(crate) fn convert(picked: SavedUnitId, queued: bool) -> Msg {
    Msg { kind: Kind::AttackUnit, values: vec![int(picked.raw().into()), int(queued.into()), int(1)] }
}

pub(crate) fn attack_ground([x, y]: [f32; 2]) -> Msg {
    Msg { kind: Kind::AttackGround, values: vec![float(x), float(y)] }
}

pub(crate) fn flare([x, y]: [i32; 2]) -> Msg {
    Msg { kind: Kind::SendFlare, values: vec![int(x.into()), int(y.into())] }
}

/// Sends `m` to the local input (`ProcessLocalUserInput(message)`): the input's result.
#[cfg(not(test))]
pub(crate) fn send(m: &Msg) -> i64 {
    let message = crate::gamecpp::mrecord::action_record(m.kind, &m.values);
    crate::editor::es_direct::send_local(message)
}

#[cfg(test)]
#[path = "hud_sends_tests.rs"]
mod tests;

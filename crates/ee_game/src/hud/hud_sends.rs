//! The UI's game messages built in Rust (the UI thread lane, round 1): the host cases whose whole body was
//! `gCommunications->ProcessLocalUserInput(new EEMRecord(kind, {values}), kSlotNone)` over their arguments are one
//! [`Msg`] each, made by `EEMRecord`'s constructor through `action_record` (gamecpp mrecord.rs; `EEMRecordValue`'s
//! conversions: an integer as `long long`, a float, a point) and sent through `es_direct::send_local`: the game
//! screens' (`EEScreens.cpp`: the hot keys', chat, main game form, diplomacy and options events), the icon bar's, the
//! portrait's, the command buttons' and the main form's mouse modes'. The values keep the original's casts: a `(long)`
//! of a 32- or 64-bit argument is [`long`] (32 bits on Windows), an `unsigned char` [`byte`], a `bool` `!= 0`. The ones
//! that read an object (the first selected unit, the button's tech, the physics' time) are not here.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::commands::game_actions::ActionValue;
use crate::hud::icon_bar::Order;
use crate::hud::main_game::MainGameMessage;
use crate::hud::portrait::Cancellation;
use crate::hud::resource::Resource;
use crate::hud::status_button::ButtonMessage;
use crate::input::hot_keys::{GroupAction, Selection};
use crate::input::mouse_modes::AirportCommand;
use ee_sim::ids::PlayerId;
use ee_sim::netmsg::bodies::t as message;

/// One record message: its kind and its members in wire order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Msg {
    pub kind: u8,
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
                GroupAction::Select { add } => (message::SAVED_GROUP_SELECT, vec![group, int(i64::from(add))]),
                GroupAction::AddSelection => (message::SAVED_GROUP_ADD_SELECTION, vec![group]),
                GroupAction::Create => (message::SAVED_GROUP_CREATE, vec![group]),
            }
        }
        Selection::SelectUnit(id) => (message::SELECT_UNIT, vec![int(i64::from(id))]),
        Selection::AddUnit(id) => (message::ALWAYS_ADD_UNIT_TO_SELECTED_GROUP, vec![int(i64::from(id))]),
    };
    Msg { kind, values }
}

/// The local player's resignation.
pub(crate) fn resign() -> Msg {
    Msg { kind: message::RESIGN, values: Vec::new() }
}

/// Whom the local player's chat reaches.
pub(crate) fn chat_type(recipient: u32) -> Msg {
    Msg { kind: message::SELECT_PLAYER_CHAT_TYPE, values: vec![long(recipient.into())] }
}

/// `amount` of `resource` added to `player`'s store or taken from it.
pub(crate) fn change_resource(player: PlayerId, resource: Resource, amount: u32, add: bool) -> Msg {
    let values = vec![int(amount.into()), int(player.raw().into()), long(resource as i64), byte(add.into())];
    Msg { kind: message::ADD_REMOVE_RESOURCES, values }
}

/// The local player's stance towards `player`.
pub(crate) fn stance(player: PlayerId, hostile: bool) -> Msg {
    Msg { kind: message::SET_DIPLOMATIC_STANCE, values: vec![long(player.raw().into()), long(hostile.into())] }
}

/// Whether `player` gets the local player's custom chat.
pub(crate) fn custom_chat(player: PlayerId, selected: bool) -> Msg {
    Msg { kind: message::SELECT_CUSTOM_PLAYER_FOR_CHAT, values: vec![long(player.raw().into()), flag(selected.into())] }
}

/// port: computer `player`'s new AI and difficulty.
pub(crate) fn computer_ai(player: PlayerId, engine: u8, difficulty: u8) -> Msg {
    Msg {
        kind: message::COMPUTER_AI,
        values: vec![long(player.raw().into()), long(engine.into()), long(difficulty.into())],
    }
}

/// The main game's events' messages; `player` is the current one, -1 in an attack without one.
pub(crate) fn main_game(message: MainGameMessage, player: Option<PlayerId>) -> Msg {
    let (kind, values) = match message {
        MainGameMessage::IncrementRallyTimer(timer) => (message::INCREMENT_RALLY_TIMER, vec![byte(timer as i64)]),
        MainGameMessage::KillUnits { all } => (message::KILL_UNIT, vec![flag(all.into())]),
        MainGameMessage::AttackPlayers { allies } => (message::ATTACK_PLAYERS, {
            let player = player.map_or(-1, |player| player.raw().into());
            vec![long(player), flag(allies.into())]
        }),
        MainGameMessage::GameSpeed(speed) => (message::GAME_SPEED, vec![float(speed)]),
        MainGameMessage::SetBehavior(behavior) => (message::SET_UNIT_BEHAVIOR, vec![long(behavior.number().into())]),
    };
    Msg { kind, values }
}

/// `EEMPayTribute` to player `to` of the diplomacy form's amounts (food, wood, gold, stone, iron: the members are
/// food, gold, iron, stone, wood).
pub(crate) fn tribute(to: PlayerId, amounts: &[u32; 5]) -> Msg {
    let m = |i: usize| int(amounts[i] as i64);
    Msg { kind: message::PAY_TRIBUTE, values: vec![m(0), m(2), m(4), m(3), m(1), byte(to.raw().into())] }
}

/// Selection orders carry saved IDs and signed tile coordinates until
/// encoding the network record. No packed tile or unit handle leaves the HUD.
pub(crate) fn icon_bar(order: Order) -> Msg {
    let id = |id: ee_sim::ids::SavedUnitId| long(i64::from(id.raw()));
    let (kind, values) = match order {
        Order::Select(unit) => (message::SELECT_UNIT, vec![id(unit)]),
        Order::Unload { transport, cargo } => {
            (message::IMMEDIATE_CARGO_UNLOAD, vec![id(transport), id(cargo), flag(0)])
        }
        Order::Scramble { aircraft, tile: (x, y) } => {
            (message::SCRAMBLE_AIRCRAFT, vec![long(i64::from(x)), long(i64::from(y)), id(aircraft)])
        }
        Order::Remove(unit) => (message::REMOVE_UNIT_FROM_SELECTED_GROUP, vec![id(unit)]),
    };
    Msg { kind, values }
}

/// Research cancellation includes two additional wire flags. Improvement
/// cancellation contains only the selected unit and improvement.
pub(crate) fn portrait(unit: ee_sim::ids::SavedUnitId, action: Cancellation) -> Msg {
    let id = int(i64::from(unit.raw()));
    match action {
        Cancellation::Research(technology) => {
            Msg { kind: message::REMOVE_TECHNOLOGY, values: vec![id, long(technology.raw().into()), flag(1), flag(0)] }
        }
        Cancellation::Improvement(attribute) => {
            Msg { kind: message::REMOVE_IMPROVEMENT, values: vec![id, long(attribute as i64)] }
        }
    }
}

/// The command buttons' messages; `None` for those that read the first unit or the button's technology.
pub(crate) fn status_button(message: ButtonMessage) -> Option<Msg> {
    let (kind, values) = match message {
        ButtonMessage::Stop => (message::STOP_ACTIVE_GROUP, vec![]),
        ButtonMessage::Disband => (message::DISBAND, vec![]),
        ButtonMessage::SelfDestruct => (message::SELF_DESTRUCT, vec![]),
        ButtonMessage::Patrol => (message::PATROL, vec![int(-1)]),
        ButtonMessage::ReplantFarms => (message::REPLANT_FARMS, vec![int(-1)]),
        ButtonMessage::ClearAirport => (message::CLEAR_AIRPORT_COMMANDS, vec![]),
        ButtonMessage::Explore => (message::EXPLORE, vec![]),
        ButtonMessage::Lock(lock) => (message::LOCK_UNLOCK, vec![flag(lock.into())]),
        ButtonMessage::Pack(pack) => (message::PACK_UNPACK, vec![flag(pack.into())]),
        ButtonMessage::GoFanatic => (message::GO_FANATIC, vec![]),
        ButtonMessage::JustInTime => (message::JIT_MANUFACTURING, vec![]),
        ButtonMessage::Exchange { trade, shift } => (
            message::EXCHANGE_RESOURCES,
            vec![flag(trade.sell.into()), long(trade.resource as i64), flag(shift.into())],
        ),
        ButtonMessage::Unload | ButtonMessage::Research { .. } | ButtonMessage::CancelResearch { .. } => {
            return None;
        }
    };
    Some(Msg { kind, values })
}

/// The mouse modes' airport order: the command at the point, its target unit (-1 for none), queued or not.
pub(crate) fn airport(command: AirportCommand, [x, y]: [f32; 2], target: i32, queued: bool) -> Msg {
    let values = vec![point(x, y), long(command as i64), long(target.into()), byte(queued.into())];
    Msg { kind: message::SET_AIRPORT_COMMAND, values }
}

pub(crate) fn attack_ground([x, y]: [f32; 2]) -> Msg {
    Msg { kind: message::ATTACK_GROUND, values: vec![float(x), float(y)] }
}

pub(crate) fn flare([x, y]: [i64; 2]) -> Msg {
    Msg { kind: message::SEND_FLARE, values: vec![long(x), long(y)] }
}

/// Sends `m` to the local input (`ProcessLocalUserInput(message, kSlotNone)`): the input's result.
#[cfg(not(test))]
pub(crate) fn send(m: &Msg) -> i64 {
    let message = crate::gamecpp::mrecord::action_record(m.kind as u32, &m.values);
    crate::editor::es_direct::send_local(message)
}

#[cfg(test)]
#[path = "hud_sends_tests.rs"]
mod tests;

//! The UI's game messages built in Rust (the UI thread lane, round 1): the host cases whose whole body was
//! `gCommunications->ProcessLocalUserInput(new EEMRecord(kind, {values}), kSlotNone)` over their arguments are one
//! [`Msg`] each, made by `EEMRecord`'s constructor through `action_record` (gamecpp mrecord.rs;
//! `EEMRecordValue`'s conversions: an integer as `long long`, a float, a point) and sent through `es_direct::send_local`: the game
//! screens' (`EEScreens.cpp`: the hot keys', chat, main game form, diplomacy and options events), the icon bar's,
//! the portrait's, the command buttons' and the main form's mouse modes'. The values keep the C++'s casts: a
//! `(long)` of a 32- or 64-bit argument is [`long`] (32 bits on Windows), an `unsigned char` [`byte`], a `bool`
//! `!= 0`. The ones reading a C++ object (the first selected unit, the button's tech, the physics' time) stay.

// (the casts of `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::commands::game_actions::{
    EeScreensGaValue, EE_SCREENS_GA_VALUE_FLOAT, EE_SCREENS_GA_VALUE_INT, EE_SCREENS_GA_VALUE_POINT,
};
use crate::hud::icon_bar::Order;
use crate::hud::main_form::EeScreensMainFormIo;
use crate::hud::main_game::*;
use crate::hud::portrait::Cancellation;
use crate::hud::status_button::ButtonMessage;
use crate::input::hot_keys::{GroupAction, Selection};
use crate::input::mouse_modes::*;
use crate::menu::chat::EE_SCREENS_GAME_CH_CHAT_TYPE;
use crate::menu::diplomacy::{
    EE_SCREENS_GAME_DS_CHAT, EE_SCREENS_GAME_DS_COMPUTER, EE_SCREENS_GAME_DS_RESOURCES, EE_SCREENS_GAME_DS_STANCE,
};
use crate::menu::main_game_options::EE_SCREENS_GAME_GO_RESIGN;

/// The message kinds (`kMessage*`, ee/EEMessageID.h; private: not the C interface's).
const MSG_PAY_TRIBUTE: u8 = 0x44;
const MSG_SELECT_UNIT: u8 = 0x48;
const MSG_REMOVE_UNIT_FROM_SELECTED_GROUP: u8 = 0x4a;
const MSG_REMOVE_TECHNOLOGY: u8 = 0x53;
const MSG_KILL_UNIT: u8 = 0x5c;
const MSG_GAME_SPEED: u8 = 0x5f;
const MSG_ATTACK_PLAYERS: u8 = 0x70;
const MSG_PATROL: u8 = 0x73;
const MSG_ALWAYS_ADD_UNIT_TO_SELECTED_GROUP: u8 = 0x76;
const MSG_EXPLORE: u8 = 0x79;
const MSG_SET_AIRPORT_COMMAND: u8 = 0x80;
const MSG_REPLANT_FARMS: u8 = 0x81;
const MSG_SAVED_GROUP_ADD_SELECTION: u8 = 0x82;
const MSG_SAVED_GROUP_CREATE: u8 = 0x83;
const MSG_SAVED_GROUP_SELECT: u8 = 0x84;
const MSG_CLEAR_AIRPORT_COMMANDS: u8 = 0x87;
const MSG_STOP_ACTIVE_GROUP: u8 = 0x8a;
const MSG_REMOVE_IMPROVEMENT: u8 = 0x8b;
const MSG_LOCK_UNLOCK: u8 = 0x8c;
const MSG_INCREMENT_RALLY_TIMER: u8 = 0x8e;
const MSG_IMMEDIATE_CARGO_UNLOAD: u8 = 0x95;
const MSG_SET_DIPLOMATIC_STANCE: u8 = 0x99;
const MSG_ADD_REMOVE_RESOURCES: u8 = 0x9b;
const MSG_SEND_FLARE: u8 = 0x9c;
const MSG_SET_UNIT_BEHAVIOR: u8 = 0x9e;
const MSG_ATTACK_GROUND: u8 = 0x9f;
const MSG_SCRAMBLE_AIRCRAFT: u8 = 0xa0;
const MSG_SELECT_PLAYER_CHAT_TYPE: u8 = 0xa1;
const MSG_SELECT_CUSTOM_PLAYER_FOR_CHAT: u8 = 0xa2;
const MSG_RESIGN: u8 = 0xa3;
const MSG_DISBAND: u8 = 0xa4;
const MSG_SELF_DESTRUCT: u8 = 0xa5;
const MSG_PACK_UNPACK: u8 = 0xab;
const MSG_GO_FANATIC: u8 = 0xac;
const MSG_JIT_MANUFACTURING: u8 = 0xad;
const MSG_EXCHANGE_RESOURCES: u8 = 0xae;
/// port: `EEMComputerAI` (ee_sim netmsg)
const MSG_COMPUTER_AI: u8 = 0xaf;

/// One record message: its kind and its members in wire order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Msg {
    pub kind: u8,
    pub values: Vec<EeScreensGaValue>,
}

fn msg(kind: u8, values: &[EeScreensGaValue]) -> Option<Msg> {
    Some(Msg { kind, values: values.to_vec() })
}

/// An integer member (`long long`).
pub(crate) fn int(v: i64) -> EeScreensGaValue {
    EeScreensGaValue { kind: EE_SCREENS_GA_VALUE_INT, i: v, f: [0.0; 2] }
}

/// `(long)v`: the low bits as a C `long` (32 bits on Windows).
pub(crate) fn long(v: i64) -> EeScreensGaValue {
    int(v as i32 as i64)
}

/// `(unsigned char)v`.
pub(crate) fn byte(v: i64) -> EeScreensGaValue {
    int(v as u8 as i64)
}

/// `v != 0`.
pub(crate) fn flag(v: i64) -> EeScreensGaValue {
    int((v != 0) as i64)
}

fn float(v: f32) -> EeScreensGaValue {
    EeScreensGaValue { kind: EE_SCREENS_GA_VALUE_FLOAT, i: 0, f: [v, 0.0] }
}

fn point(x: f32, y: f32) -> EeScreensGaValue {
    EeScreensGaValue { kind: EE_SCREENS_GA_VALUE_POINT, i: 0, f: [x, y] }
}

/// Construct the record from the shortcut's typed action. Group numbers
/// occupy a byte on the wire. Unit identifiers retain all 32 bits.
pub(crate) fn shortcut(selection: Selection) -> Msg {
    let (kind, values) = match selection {
        Selection::Group { action, group } => {
            let group = int(i64::from(group));
            match action {
                GroupAction::Select { add } => (MSG_SAVED_GROUP_SELECT, vec![group, int(i64::from(add))]),
                GroupAction::AddSelection => (MSG_SAVED_GROUP_ADD_SELECTION, vec![group]),
                GroupAction::Create => (MSG_SAVED_GROUP_CREATE, vec![group]),
            }
        }
        Selection::SelectUnit(id) => (MSG_SELECT_UNIT, vec![int(i64::from(id))]),
        Selection::AddUnit(id) => (MSG_ALWAYS_ADD_UNIT_TO_SELECTED_GROUP, vec![int(i64::from(id))]),
    };
    Msg { kind, values }
}

/// The game screens' host (`ee_screenscpp_call`, `EEScreens.cpp`): its sends of their arguments (unsigned 32-bit;
/// `current` the world's `mCurrentPlayer`, read only by `MG_ATTACK`).
pub(crate) fn screens(op: u32, a: u32, b: u32, c: u32, d: u32, current: impl FnOnce() -> i64) -> Option<Msg> {
    let (a, b, c, d) = (a as i64, b as i64, c as i64, d as i64);
    match op {
        EE_SCREENS_GAME_CH_CHAT_TYPE => msg(MSG_SELECT_PLAYER_CHAT_TYPE, &[long(a)]),
        EE_SCREENS_GAME_MG_RALLY => msg(MSG_INCREMENT_RALLY_TIMER, &[byte(a)]),
        EE_SCREENS_GAME_MG_KILL => msg(MSG_KILL_UNIT, &[flag(a)]),
        EE_SCREENS_GAME_MG_ATTACK => msg(MSG_ATTACK_PLAYERS, &[long(current()), flag(a)]),
        EE_SCREENS_GAME_MG_SEND_SPEED => msg(MSG_GAME_SPEED, &[float(f32::from_bits(a as u32))]),
        EE_SCREENS_GAME_MG_BEHAVIOR => msg(MSG_SET_UNIT_BEHAVIOR, &[long(a)]),
        EE_SCREENS_GAME_DS_RESOURCES => msg(MSG_ADD_REMOVE_RESOURCES, &[int(c), int(a), long(b), byte(d)]),
        EE_SCREENS_GAME_DS_STANCE => msg(MSG_SET_DIPLOMATIC_STANCE, &[long(a), long(b)]),
        EE_SCREENS_GAME_DS_CHAT => msg(MSG_SELECT_CUSTOM_PLAYER_FOR_CHAT, &[long(a), flag(b)]),
        EE_SCREENS_GAME_DS_COMPUTER => msg(MSG_COMPUTER_AI, &[long(a), long(b), long(c)]),
        EE_SCREENS_GAME_GO_RESIGN => msg(MSG_RESIGN, &[]),
        _ => None,
    }
}

/// Whether the screens' op answers the input's result (`MG_KILL`, `MG_ATTACK`: `(uint32_t)` of it); the others 0.
pub(crate) fn screens_answers(op: u32) -> bool {
    op == EE_SCREENS_GAME_MG_KILL || op == EE_SCREENS_GAME_MG_ATTACK
}

/// `EEMPayTribute` to player `to` of the diplomacy form's amounts (food, wood, gold, stone, iron: the members are
/// food, gold, iron, stone, wood).
pub(crate) fn tribute(to: u32, amounts: &[u32; 5]) -> Msg {
    let m = |i: usize| int(amounts[i] as i64);
    Msg { kind: MSG_PAY_TRIBUTE, values: vec![m(0), m(2), m(4), m(3), m(1), byte(to as i64)] }
}

/// Selection orders carry saved IDs and signed tile coordinates until
/// encoding the network record. No packed tile or unit handle leaves the HUD.
pub(crate) fn icon_bar(order: Order) -> Msg {
    let id = |id: ee_sim::ids::SavedUnitId| long(i64::from(id.raw()));
    let (kind, values) = match order {
        Order::Select(unit) => (MSG_SELECT_UNIT, vec![id(unit)]),
        Order::Unload { transport, cargo } => (MSG_IMMEDIATE_CARGO_UNLOAD, vec![id(transport), id(cargo), flag(0)]),
        Order::Scramble { aircraft, tile: (x, y) } => {
            (MSG_SCRAMBLE_AIRCRAFT, vec![long(i64::from(x)), long(i64::from(y)), id(aircraft)])
        }
        Order::Remove(unit) => (MSG_REMOVE_UNIT_FROM_SELECTED_GROUP, vec![id(unit)]),
    };
    Msg { kind, values }
}

/// Research cancellation includes two additional wire flags. Improvement
/// cancellation contains only the selected unit and improvement.
pub(crate) fn portrait(unit: ee_sim::ids::SavedUnitId, action: Cancellation) -> Msg {
    let id = int(i64::from(unit.raw()));
    match action {
        Cancellation::Research(technology) => {
            Msg { kind: MSG_REMOVE_TECHNOLOGY, values: vec![id, long(technology), flag(1), flag(0)] }
        }
        Cancellation::Improvement(attribute) => Msg { kind: MSG_REMOVE_IMPROVEMENT, values: vec![id, long(attribute)] },
    }
}

/// The command buttons' messages; `None` for those that read the first unit or the button's technology.
pub(crate) fn status_button(message: ButtonMessage) -> Option<Msg> {
    match message {
        ButtonMessage::Stop => msg(MSG_STOP_ACTIVE_GROUP, &[]),
        ButtonMessage::Disband => msg(MSG_DISBAND, &[]),
        ButtonMessage::SelfDestruct => msg(MSG_SELF_DESTRUCT, &[]),
        ButtonMessage::Patrol => msg(MSG_PATROL, &[int(-1)]),
        ButtonMessage::ReplantFarms => msg(MSG_REPLANT_FARMS, &[int(-1)]),
        ButtonMessage::ClearAirport => msg(MSG_CLEAR_AIRPORT_COMMANDS, &[]),
        ButtonMessage::Explore => msg(MSG_EXPLORE, &[]),
        ButtonMessage::Lock(lock) => msg(MSG_LOCK_UNLOCK, &[flag(lock.into())]),
        ButtonMessage::Pack(pack) => msg(MSG_PACK_UNPACK, &[flag(pack.into())]),
        ButtonMessage::GoFanatic => msg(MSG_GO_FANATIC, &[]),
        ButtonMessage::JustInTime => msg(MSG_JIT_MANUFACTURING, &[]),
        ButtonMessage::Exchange { trade, shift } => {
            msg(MSG_EXCHANGE_RESOURCES, &[flag(trade.sell.into()), long(trade.resource), flag(shift.into())])
        }
        ButtonMessage::Unload | ButtonMessage::Research { .. } | ButtonMessage::CancelResearch { .. } => None,
    }
}

/// The main form's mouse modes' `EE_SCREENS_MF_OP_MD_SEND` of the kind `which` (`EE_SCREENS_MF_SEND_*`): the ones
/// of the op's arguments (the picked unit's and the first selected unit's stay the C++'s).
pub(crate) fn mouse_mode(which: i64, b: i64, io: &EeScreensMainFormIo) -> Option<Msg> {
    match which {
        EE_SCREENS_MF_SEND_AIRPORT => {
            msg(MSG_SET_AIRPORT_COMMAND, &[point(io.f[0], io.f[1]), long(b), long(io.n[0]), byte(io.n[1])])
        }
        EE_SCREENS_MF_SEND_ATTACK_GROUND => msg(MSG_ATTACK_GROUND, &[float(io.f[0]), float(io.f[1])]),
        EE_SCREENS_MF_SEND_FLARE => msg(MSG_SEND_FLARE, &[long(io.n[0]), long(io.n[1])]),
        _ => None,
    }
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

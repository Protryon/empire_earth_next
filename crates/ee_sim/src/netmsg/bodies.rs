//! The message bodies make their decisions in execution order. GameHost
//! reads simulation records through the borrowed World and dispatches unit
//! orders directly. The game supplies network state and effects through MsgHost.
//!
//! Simulation code (RUST_PLAN 2.1): the original's world calls in its order, its reads where it read them; the
//! conversions the C++ made (`(long)` of a float, a member's type) are made as it made them.

use crate::app::options_fields::{LobbyOption, SlotField};
use crate::game_ids::ResourceType;
use crate::ids::{
    ClassId, GroupId, LobbySeat, PlayerHandle, PlayerId, SavedUnitId, TechnologyId, UnitClassHandle, UnitHandle,
};
use crate::netmsg::decisions::DecisionKind;
use crate::netmsg::execute::ffi as decide;
use crate::netmsg::records::{record_member, EE_NETMSG_RECORD_FIELD_NONE};
use crate::netmsg::units;
use crate::unit_ids::EEUnitCategory;
use crate::units::uu_body::Replacement;

#[path = "unit_commands.rs"]
mod unit_commands;
#[cfg(not(test))]
pub(super) use unit_commands::Replaced;
#[path = "unit_walk.rs"]
mod unit_walk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMessage {
    CivUpgradesPurchased,
    CivUpgradesRequested,
    LoadMainScreen,
    LoadOrSaveGame,
    LoadUnitData,
    MigrationSlotInfo,
    SendFlare,
    StartLoading,
    /// port: a computer player's AI and own difficulty changed (crate::cp::difficulty, crate::ai::next_game)
    ComputerAi,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnitCommand {
    Kill,
    Disband {
        player: Option<PlayerHandle>,
        source: DisbandSource,
        fraction: f32,
    },
    Halt,
    #[cfg(test)]
    GoFanatic,
    Jit,
    JitToggle,
    RemoveResearch {
        technology: TechnologyId,
    },
    HomeBase {
        base: UnitHandle,
        keep: bool,
    },
    Scramble {
        x: i64,
        y: i64,
    },
    Pack {
        class: Option<UnitClassHandle>,
        player_id: i64,
    },
    Unpack {
        class: Option<UnitClassHandle>,
        player_id: i64,
        owner: Option<PlayerHandle>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerCommand {
    ShowShiftMode { enabled: bool },
    RedrawMinimap,
    Acknowledge { unit: Option<UnitHandle> },
    UpdateJit,
}
pub use crate::units::ucb_gate::GateOrder;

/// A daylight message carries no payload. The game posts it to physics,
/// while offline replay applies it at the corresponding input boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaylightCommand {
    Toggle,
    Snap,
}

impl DaylightCommand {
    pub(crate) const SNAP_HOUR: f32 = 0.35;

    pub fn decode(kind: u8) -> Option<Self> {
        match kind {
            t::TOGGLE_DAY_NIGHT => Some(Self::Toggle),
            t::SNAP_TO_DAYLIGHT => Some(Self::Snap),
            _ => None,
        }
    }

    /// A snap stops the clock and sets the world hour. Neither command
    /// clears the accumulated daylight step saved with the physics clock.
    #[must_use]
    fn apply(self, saved: &mut crate::units::physics_save::EeUnitsPhysicsSaved) -> Option<f32> {
        match self {
            Self::Toggle => {
                saved.time_of_day_runs = !saved.time_of_day_runs;
                None
            }
            Self::Snap => {
                saved.time_of_day_runs = false;
                Some(Self::SNAP_HOUR)
            }
        }
    }
}

impl crate::World {
    /// Replay consumes the prior step's commands together. Return the
    /// last snap even if a subsequent toggle restarted the cycle.
    #[must_use]
    pub fn apply_daylight(&mut self, commands: &[DaylightCommand]) -> Option<f32> {
        if commands.is_empty() {
            return None;
        }
        self.update_physics(|saved| {
            let mut hour = None;
            for &command in commands {
                if let Some(next) = command.apply(saved) {
                    hour = Some(next);
                }
            }
            hour
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum WorldCommand {
    MigratingOff,
    Lag {
        status: i64,
        detail: i64,
    },
    LoadPercent {
        player: i64,
        percent: i64,
    },
    /// The lobby's options changed: its form shows them again.
    OptionsChanged,
    PlayerInfo {
        seat: LobbySeat,
        field: SlotField,
        raw: i64,
        ping: f32,
    },
    TimerExpired,
    StartGame,
    ClearSendToSlots,
    LoadResponses {
        count: u8,
    },
    SendToSlot {
        player: i64,
        index: i64,
    },
    AllLoaded,
    ChatLog {
        sender: PlayerHandle,
    },
    ShowChat {
        sender: PlayerHandle,
        local: PlayerHandle,
        text: Option<ChatText>,
        observers: Option<ChatText>,
    },
    LastChat,
    TributeText {
        from: Option<PlayerHandle>,
        to_player: Option<PlayerHandle>,
        viewer: i64,
        order: Vec<ResourceType>,
        amounts: [u32; 7],
    },
    ResignText {
        player: Option<PlayerHandle>,
    },
}
/// Localized message labels. The game owns the translated string IDs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatText {
    RunningOut,
    SelectionExpired,
    MayNotUnpack,
    SetupAll,
    SetupAllies,
    SetupEnemies,
    SetupCustom,
    Observers,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageSound {
    ClockTick,
    CashRegister,
}

const SLOT_NONE: u8 = 0xff;
const UNIT_TYPE_GRANARY: u32 = ee_data::known::unit::B_GRANARY as u32;
const UNIT_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
const UNIT_TYPE_PATH_POINT: u32 = ee_data::known::unit::PATHPOINT as u32;
const UNIT_TYPE_GRANARY_IMPROVED: u32 = ee_data::known::unit::B_GRANARY_IMPROVED as u32;
const UNIT_SET_FANATICS: usize = 0x2f;

/// The message types (ee/EEMessageID.h).
pub mod t {
    pub const PAY_TRIBUTE: u8 = 0x44;
    pub const SELECT_UNIT: u8 = 0x48;
    pub const ADD_UNIT_TO_SELECTED_GROUP: u8 = 0x49;
    pub const REMOVE_UNIT_FROM_SELECTED_GROUP: u8 = 0x4a;
    pub const UNSELECT_ALL_UNITS: u8 = 0x4b;
    pub const ATTACK_UNIT: u8 = 0x4c;
    pub const PATH_TO: u8 = 0x4d;
    pub const SELECT_UNITS: u8 = 0x4e;
    pub const ADD_UNITS_TO_SELECTED_GROUP: u8 = 0x4f;
    pub const ADD_AND_REMOVE_UNITS_FROM_SELECTED_GROUP: u8 = 0x50;
    pub const GATHER_RESOURCE: u8 = 0x51;
    pub const RESEARCH_TECHNOLOGY: u8 = 0x52;
    pub const REMOVE_TECHNOLOGY: u8 = 0x53;
    pub const MAKE_WORLD_VISIBLE: u8 = 0x55;
    pub const BUILD_UNIT: u8 = 0x56;
    pub const REPAIR_UNIT: u8 = 0x57;
    pub const HALT_SELECTED_GROUP: u8 = 0x58;
    pub const BUILD_WALL: u8 = 0x59;
    pub const CHAT: u8 = 0x5a;
    pub const KILL_UNIT: u8 = 0x5c;
    pub const START_LOADING: u8 = 0x5d;
    pub const START_LOADING_RESPONSE: u8 = 0x5e;
    pub const GAME_SPEED: u8 = 0x5f;
    pub const GAME_OPTIONS: u8 = 0x60;
    pub const DROPOFF_RESOURCE: u8 = 0x61;
    pub const TOGGLE_DAY_NIGHT: u8 = 0x62;
    pub const SNAP_TO_DAYLIGHT: u8 = 0x63;
    pub const LOAD_OR_SAVE_GAME: u8 = 0x64;
    pub const TOGGLE_COLLISION_DETECTION: u8 = 0x65;
    pub const SET_RALLY_GOAL: u8 = 0x66;
    pub const LOAD_TRANSPORT: u8 = 0x67;
    pub const UNLOAD_TRANSPORT: u8 = 0x68;
    pub const HACK_A_NEW_UNIT: u8 = 0x6b;
    pub const INCREMENT_EPIC: u8 = 0x6c;
    pub const ATTACK_PLAYERS: u8 = 0x70;
    pub const LOAD_UNIT_DATA: u8 = 0x71;
    pub const ADD_PATROL_POINT: u8 = 0x72;
    pub const PATROL: u8 = 0x73;
    pub const SELECT_PATROL_GROUP: u8 = 0x74;
    pub const CAST_CALAMITY: u8 = 0x75;
    pub const ALWAYS_ADD_UNIT_TO_SELECTED_GROUP: u8 = 0x76;
    pub const IMPROVE_UNIT: u8 = 0x77;
    pub const CHANGE_FORMATION: u8 = 0x78;
    pub const EXPLORE: u8 = 0x79;
    pub const UPDATE_PING_STAT: u8 = 0x7a;
    pub const LOAD_GARRISON: u8 = 0x7b;
    pub const MIGRATION_SLOT_INFO: u8 = 0x7c;
    pub const IN_GAME_CHAT: u8 = 0x7d;
    pub const CIV_UPGRADES_REQUESTED: u8 = 0x7e;
    pub const CIV_UPGRADES_PURCHASED: u8 = 0x7f;
    pub const SET_AIRPORT_COMMAND: u8 = 0x80;
    pub const REPLANT_FARMS: u8 = 0x81;
    pub const SAVED_GROUP_ADD_SELECTION: u8 = 0x82;
    pub const SAVED_GROUP_CREATE: u8 = 0x83;
    pub const SAVED_GROUP_SELECT: u8 = 0x84;
    pub const CHEAT_CODE: u8 = 0x85;
    pub const BUILD_GATE: u8 = 0x86;
    pub const CLEAR_AIRPORT_COMMANDS: u8 = 0x87;
    pub const ENTER_SHIFT_MODE: u8 = 0x88;
    pub const EXIT_SHIFT_MODE: u8 = 0x89;
    pub const STOP_ACTIVE_GROUP: u8 = 0x8a;
    pub const REMOVE_IMPROVEMENT: u8 = 0x8b;
    pub const LOCK_UNLOCK: u8 = 0x8c;
    pub const CHANGE_SELECTED_UNIT_COLLISION_SPHERE: u8 = 0x8d;
    pub const INCREMENT_RALLY_TIMER: u8 = 0x8e;
    pub const SMART_FARMERS: u8 = 0x8f;
    pub const RETURN_TO_BASE: u8 = 0x90;
    pub const GAME_RESTARTING: u8 = 0x91;
    pub const HEAL_UNIT: u8 = 0x92;
    pub const SAVED_GROUP_CLEAR: u8 = 0x93;
    pub const LOAD_PERCENT: u8 = 0x94;
    pub const IMMEDIATE_CARGO_UNLOAD: u8 = 0x95;
    pub const SELECT_THESE_UNITS: u8 = 0x96;
    pub const LOAD_MAIN_SCREEN: u8 = 0x97;
    pub const LOAD_MAIN_SCREEN_RESPONSE: u8 = 0x98;
    pub const SET_DIPLOMATIC_STANCE: u8 = 0x99;
    pub const ADD_REMOVE_RESOURCES: u8 = 0x9b;
    pub const SEND_FLARE: u8 = 0x9c;
    pub const END_CINEMATIC: u8 = 0x9d;
    pub const SET_UNIT_BEHAVIOR: u8 = 0x9e;
    pub const ATTACK_GROUND: u8 = 0x9f;
    pub const SCRAMBLE_AIRCRAFT: u8 = 0xa0;
    pub const SELECT_PLAYER_CHAT_TYPE: u8 = 0xa1;
    pub const SELECT_CUSTOM_PLAYER_FOR_CHAT: u8 = 0xa2;
    pub const RESIGN: u8 = 0xa3;
    pub const DISBAND: u8 = 0xa4;
    pub const SELF_DESTRUCT: u8 = 0xa5;
    pub const REPORT_STATISTICS: u8 = 0xa6;
    pub const CIV_TIMER_EXPIRED: u8 = 0xa7;
    pub const LAG_STATUS: u8 = 0xa8;
    pub const FULL_GAME_OPTIONS: u8 = 0xa9;
    pub const PLAYER_INFORMATION: u8 = 0xaa;
    pub const PACK_UNPACK: u8 = 0xab;
    pub const GO_FANATIC: u8 = 0xac;
    pub const JIT_MANUFACTURING: u8 = 0xad;
    pub const EXCHANGE_RESOURCES: u8 = 0xae;
    /// port: `EEMComputerAI`
    pub const COMPUTER_AI: u8 = 0xaf;
    /// port: a mod's command
    pub const MOD_COMMAND: u8 = 0xb0;
}

/// A unit order: the units lane's body (ee_units' `ee_units_*`) with the message's members.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    AddPatrolPoint { x: f32, y: f32 },
    AttackGround { x: f32, y: f32 },
    AttackUnit { target: SavedUnitId, queued: bool, convert: bool },
    BuildUnit { technology: TechnologyId, x: i64, y: i64, queued: bool },
    BuildGate(GateOrder),
    BuildWall { technology: TechnologyId, start: (f32, f32), end: (f32, f32) },
    CastCalamity { caster: SavedUnitId, target: Option<SavedUnitId>, x: i32, y: i32, technology: TechnologyId },
    ClearAirportCommands,
    DropoffResource { target: SavedUnitId },
    Explore,
    Gather { target: SavedUnitId, queued: bool },
    HackNewUnit { unit_type: Option<ClassId>, x: f32, y: f32, player: Option<PlayerId> },
    HealUnit { target: SavedUnitId },
    LoadGarrison { target: SavedUnitId },
    LoadTransport { transport: SavedUnitId, passenger: Option<SavedUnitId> },
    PathTo { x: f32, y: f32, facing: f32, forced: bool, rotating: bool, queued: bool, group_movement: bool },
    Patrol { target: Option<SavedUnitId> },
    Repair { target: SavedUnitId, queued: bool },
    Research { building: SavedUnitId, technology: TechnologyId, five: bool },
    SetAirportCommand { x: f32, y: f32, command: i32, target: Option<SavedUnitId>, queued: bool },
    SetRallyGoal { building: SavedUnitId, x: f32, y: f32, target: Option<SavedUnitId>, queued: bool },
    SmartFarmers { target: SavedUnitId },
    StopActiveGroup,
    UnloadTransport { x: i64, y: i64 },
}

/// Only pathing and unit creation write a result back into the message record.
#[derive(Debug, PartialEq)]
pub enum OrderResult {
    Done,
    Moved { x: f32, y: f32 },
    Created(ClassId),
}

/// Duplicate response suppression belongs to the session that accepted the
/// response. A replacement server starts with empty tallies.
#[derive(Default)]
pub struct LoadingReplies {
    main_slots: Vec<u8>,
    main_count: u8,
    loading_slots: Vec<u8>,
}

impl LoadingReplies {
    fn main(&mut self, slot: u8, count: bool) -> Option<u8> {
        if self.main_count == 0 {
            self.main_slots.clear();
        }
        if self.main_slots.contains(&slot) {
            return None;
        }
        self.main_slots.push(slot);
        if count {
            self.main_count = self.main_count.wrapping_add(1);
        }
        Some(self.main_count)
    }

    fn loading(&mut self, slot: u8, first: bool) -> bool {
        if first {
            self.loading_slots.clear();
        }
        if self.loading_slots.contains(&slot) {
            return false;
        }
        self.loading_slots.push(slot);
        true
    }
}

/// What the bodies ask of the world.
pub trait MsgHost {
    type Server: Copy;
    fn loading_server(&mut self) -> Self::Server;
    /// Borrow only while updating the slot bookkeeping, never over a network command.
    fn with_replies<R>(&mut self, server: Self::Server, edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R>;

    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R, sim_world: &crate::World) -> R;
    fn executing_selection(&mut self) -> bool;
    fn is_server(&mut self) -> bool;
    fn collision_mode(&mut self) -> i32;
    fn loaded_humans(&mut self) -> i16;
    fn load_responses(&mut self) -> u8;
    fn humans(&mut self) -> u8;

    fn sender(&mut self, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn player(&mut self, player: PlayerId, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn current(&mut self, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn group(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> Option<GroupId>;
    fn decision(&mut self, kind: DecisionKind, values: &[i64]);
    fn chat_text(&mut self, text: ChatText, unless_empty: bool);
    fn sound(&mut self, sound: MessageSound);
    fn game_message(&mut self, body: GameMessage, sim_world: &mut crate::World);
    #[cfg(test)]
    fn refund(&mut self, quote: DeleteRefund);
    #[cfg(test)]
    fn simulation_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    #[cfg(test)]
    fn unit_command(&mut self, unit: Option<UnitHandle>, command: UnitCommand);
    fn player_command(&mut self, player: Option<PlayerHandle>, command: PlayerCommand, sim_world: &mut crate::World);
    fn world_command(&mut self, command: WorldCommand, sim_world: &mut crate::World);
    fn option(&mut self, option: LobbyOption, value: i64, world: &mut crate::World);
    #[cfg(test)]
    fn order(&mut self, player: Option<PlayerHandle>, group: Option<GroupId>, order: Order) -> OrderResult;
}

/// A record's members by wire index (ee_netmsg records.rs: `EEMRecord::Get<T>(i)`).
pub struct Record<'a> {
    message_type: u8,
    bytes: &'a mut [u8],
}

impl<'a> Record<'a> {
    pub fn new(message_type: u8, bytes: &'a mut [u8]) -> Self {
        Record { message_type, bytes }
    }

    fn at(&self, index: u32, size: usize) -> usize {
        let f = record_member(self.message_type, index);
        assert!(
            f.kind != EE_NETMSG_RECORD_FIELD_NONE && f.size as usize == size,
            "ee_netmsg: member {index} of {:#x} is not {size} bytes",
            self.message_type
        );
        f.offset as usize
    }

    fn get<const N: usize>(&self, index: u32) -> [u8; N] {
        let at = self.at(index, N);
        self.bytes[at..at + N].try_into().unwrap()
    }

    pub fn u8(&self, index: u32) -> u8 {
        self.get::<1>(index)[0]
    }
    pub fn bool(&self, index: u32) -> bool {
        self.u8(index) != 0
    }
    pub fn u16(&self, index: u32) -> u16 {
        u16::from_le_bytes(self.get(index))
    }
    pub fn i32(&self, index: u32) -> i32 {
        i32::from_le_bytes(self.get(index))
    }
    pub fn u32(&self, index: u32) -> u32 {
        u32::from_le_bytes(self.get(index))
    }
    pub fn f32(&self, index: u32) -> f32 {
        f32::from_le_bytes(self.get(index))
    }
    /// The unit a member names.
    fn unit(&self, index: u32) -> SavedUnitId {
        SavedUnitId::new(self.u32(index))
    }
    /// The unit a member names, where -1 is none.
    fn unit_or_none(&self, index: u32) -> Option<SavedUnitId> {
        SavedUnitId::from_record(self.i32(index))
    }
    /// The technology a member names. An order without one names 100000, which the tech tree does not find.
    fn technology(&self, index: u32) -> TechnologyId {
        TechnologyId::new(self.i32(index))
    }
    /// The player a member names. None: there is no player with this number.
    fn player(&self, index: u32) -> Option<PlayerId> {
        PlayerId::from_index(usize::try_from(self.i32(index)).ok()?)
    }
    pub fn point(&self, index: u32) -> (f32, f32) {
        let b: [u8; 8] = self.get(index);
        (f32::from_le_bytes(b[..4].try_into().unwrap()), f32::from_le_bytes(b[4..].try_into().unwrap()))
    }
    fn technology(&self, index: u32) -> TechnologyId {
        TechnologyId::new(self.i32(index))
    }
    pub(crate) fn gate_order(&self) -> GateOrder {
        let (x, y) = self.point(1);
        GateOrder {
            tile: [x as i32, y as i32],
            technology: self.technology(2),
            direction: self.i32(3),
            player: self.player(4),
        }
    }
    fn set(&mut self, index: u32, value: &[u8]) {
        let at = self.at(index, value.len());
        self.bytes[at..at + value.len()].copy_from_slice(value);
    }
    pub fn set_i32(&mut self, index: u32, value: i32) {
        self.set(index, &value.to_le_bytes());
    }
    pub fn set_u32(&mut self, index: u32, value: u32) {
        self.set(index, &value.to_le_bytes());
    }
    pub fn set_f32(&mut self, index: u32, value: f32) {
        self.set(index, &value.to_le_bytes());
    }
}

/// The C++ `(long)` of a float: truncation, the conversion's "indefinite" value out of range (`long` is 32 bits on
/// Windows, 64 on LP64).
pub fn i32(value: f32) -> i64 {
    if cfg!(windows) {
        if value > -2_147_483_904.0 && value < 2_147_483_648.0 {
            value as i64
        } else {
            i32::MIN as i64
        }
    } else if value > -9.223_373e18 && value < 9.223_372e18 {
        value as i64
    } else {
        i64::MIN
    }
}

/// The box selection's ids from its compressed bytes (`DecompressUnits`; `EESelectUnitsIDs`).
pub fn box_ids(list: &[u8]) -> Vec<i32> {
    let mut buffer = [0u8; 256];
    let n = list.len().min(256);
    buffer[..n].copy_from_slice(&list[..n]);
    let mut ids = Vec::new();
    units::decompress(&buffer, list.len() as u8, &mut ids);
    ids.truncate(0x100);
    ids
}

/// One body's context: the host, the message, its originating slot, and its record.
struct Body<'h, 'r, H: MsgHost + ?Sized> {
    #[cfg(not(test))]
    owner: &'h dyn crate::world::game_hooks::GameWorld,
    h: &'h mut H,
    slot: u8,
    m: Record<'r>,
}

impl<H: MsgHost + ?Sized> Body<'_, '_, H> {
    fn sender(&mut self, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.h.sender(sim_world)
    }
    fn group(&mut self, player: Option<PlayerHandle>, sim_world: &crate::World) -> Option<GroupId> {
        self.h.group(player, sim_world)
    }
    fn player(&mut self, player: PlayerId, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.h.player(player, sim_world)
    }
    fn current(&mut self, sim_world: &crate::World) -> Option<PlayerHandle> {
        self.h.current(sim_world)
    }
    fn chat_text(&mut self, text: ChatText, unless_empty: bool) {
        self.h.chat_text(text, unless_empty);
    }
    fn sound(&mut self, sound: MessageSound) {
        self.h.sound(sound);
    }
    fn body(&mut self, body: GameMessage, sim_world: &mut crate::World) {
        self.h.game_message(body, sim_world);
    }
    fn order(
        &mut self,
        player: Option<PlayerHandle>,
        group: Option<GroupId>,
        order: Order,
        sim_world: &mut crate::World,
    ) -> OrderResult {
        #[cfg(not(test))]
        {
            crate::units::ffi::unit_order(self.owner, player, group, order, sim_world)
        }
        #[cfg(test)]
        {
            self.h.order(player, group, order)
        }
    }
}

fn is_granary(unit_type: u32) -> bool {
    unit_type == UNIT_TYPE_GRANARY_IMPROVED || unit_type == UNIT_TYPE_GRANARY
}

/// Run callbacks on the caller's private copy of the record and list.
/// A final simulation-only edit must complete before leaving the message frame.
#[must_use = "commit the accepted edit before leaving the message frame"]
#[allow(clippy::too_many_arguments)]
pub fn execute<'r>(
    #[cfg(not(test))] owner: &dyn crate::world::game_hooks::GameWorld,
    h: &mut impl MsgHost,
    message_type: u8,
    slot: u8,
    record: &'r mut [u8],
    list: &[u8],
    sim_world: &mut crate::World,
) -> Option<AcceptedEdit<'r>> {
    let mut b = Body {
        #[cfg(not(test))]
        owner,
        h,
        slot,
        m: Record::new(message_type, record),
    };
    if let Some(edit) = accepted_edit(slot, &b.m, list, || b.h.executing_selection()) {
        if matches!(edit, AcceptedEdit::Speed(_)) && speed_locked(sim_world) {
            return None;
        }
        return Some(edit);
    }
    if orders(&mut b, message_type, sim_world) || unit_walk::live(&mut b, sim_world) {
        return None;
    }
    let order = players(&mut b, message_type, sim_world)?;
    Some(AcceptedEdit::Player(PlayerEdit::Record(PlayerRecord { order, record: b.m })))
}

/// The game was started with its speed locked: the players' speed keys send nothing then.
fn speed_locked(world: &crate::World) -> bool {
    crate::world::WorldView::from_world(world).is_some_and(|view| view.game_options().get().lock_speed)
}

/// Resolve the same immediate edits for the live queue and standalone
/// server. The selection flag is sampled only for toggle messages.
fn accepted_edit<'r>(
    slot: u8,
    record: &Record<'_>,
    list: &[u8],
    executing_selection: impl FnOnce() -> bool,
) -> Option<AcceptedEdit<'r>> {
    let message_type = record.message_type;
    if message_type == t::END_CINEMATIC {
        return Some(AcceptedEdit::EndCinematic);
    }
    if message_type == t::CHEAT_CODE {
        return Some(AcceptedEdit::Cheat(AcceptedCheat { slot, code: record.i32(1), parameter: record.i32(2) }));
    }
    if message_type == t::MOD_COMMAND {
        return Some(AcceptedEdit::Mod(AcceptedModCommand { slot, bytes: list.to_vec() }));
    }
    if message_type == t::RESIGN {
        return Some(AcceptedEdit::Resign(AcceptedResignation { slot }));
    }
    if let Some(command) = DaylightCommand::decode(message_type) {
        return Some(AcceptedEdit::Daylight(command));
    }
    if let Some(speed) = GameSpeed::decode(record) {
        return Some(AcceptedEdit::Speed(speed));
    }
    if message_type == t::INCREMENT_EPIC {
        return Some(AcceptedEdit::Player(PlayerEdit::Epoch(AcceptedEpoch { slot })));
    }
    if message_type == t::SET_DIPLOMATIC_STANCE {
        return Some(AcceptedEdit::Player(PlayerEdit::Stance(AcceptedStance::from_record(slot, record))));
    }
    if message_type == t::REPLANT_FARMS {
        return Some(AcceptedEdit::Replant(AcceptedReplant::new(slot, record.u32(1))));
    }
    if let Some(input) = AcceptedUnload::from_record(record) {
        return Some(AcceptedEdit::Unload(input));
    }
    if let Some(mut input) = AcceptedSelection::from_record(slot, record, list) {
        if input.toggles() {
            input.executing_selection = executing_selection();
        }
        return Some(AcceptedEdit::Selection(input));
    }
    if let Some(input) = AcceptedImprovement::decode(record) {
        return Some(AcceptedEdit::Player(PlayerEdit::Improve(input)));
    }
    None
}

#[path = "stance.rs"]
mod stance;
pub use stance::AcceptedStance;

#[path = "membership.rs"]
mod membership;
pub use membership::{AcceptedSelection, SavedRecall};

/// Decode only the command payload. The caller chooses the player and selection,
/// and decides whether any execution results belong in the original record.
pub fn decode_order(m: &Record<'_>, message_type: u8) -> Option<Order> {
    Some(match message_type {
        t::ADD_PATROL_POINT => {
            let (x, y) = m.point(1);
            Order::AddPatrolPoint { x, y }
        }
        t::ATTACK_GROUND => Order::AttackGround { x: m.f32(1), y: m.f32(2) },
        t::ATTACK_UNIT => Order::AttackUnit { target: m.unit(1), queued: m.bool(2), convert: m.bool(3) },
        t::BUILD_UNIT => {
            // the tile: the point's (long) casts, as the original's
            let (x, y) = m.point(1);
            Order::BuildUnit { technology: m.technology(2), x: i32(x), y: i32(y), queued: m.bool(3) }
        }
        t::CAST_CALAMITY => Order::CastCalamity {
            caster: m.unit(1),
            target: m.unit_or_none(2),
            x: m.i32(3),
            y: m.i32(4),
            technology: m.technology(5),
        },
        t::CLEAR_AIRPORT_COMMANDS => Order::ClearAirportCommands,
        t::DROPOFF_RESOURCE => Order::DropoffResource { target: m.unit(1) },
        t::EXPLORE => Order::Explore,
        t::GATHER_RESOURCE => Order::Gather { target: m.unit(1), queued: m.bool(2) },
        t::HEAL_UNIT => Order::HealUnit { target: m.unit(1) },
        t::LOAD_GARRISON => Order::LoadGarrison { target: m.unit(1) },
        t::LOAD_TRANSPORT => Order::LoadTransport { transport: m.unit(1), passenger: m.unit_or_none(2) },
        t::PATH_TO => Order::PathTo {
            facing: m.f32(1),
            x: m.f32(2),
            y: m.f32(3),
            forced: m.bool(4),
            rotating: m.bool(5),
            queued: m.bool(6),
            group_movement: m.bool(7),
        },
        t::PATROL => Order::Patrol { target: m.unit_or_none(1) },
        t::REPAIR_UNIT => Order::Repair { target: m.unit(1), queued: m.bool(2) },
        t::RESEARCH_TECHNOLOGY => Order::Research { building: m.unit(1), technology: m.technology(2), five: m.bool(3) },
        t::SET_AIRPORT_COMMAND => {
            let (x, y) = m.point(1);
            Order::SetAirportCommand { x, y, command: m.i32(2), target: m.unit_or_none(3), queued: m.bool(4) }
        }
        t::SMART_FARMERS => Order::SmartFarmers { target: m.unit(1) },
        t::STOP_ACTIVE_GROUP => Order::StopActiveGroup,
        t::UNLOAD_TRANSPORT => Order::UnloadTransport { x: m.i32(2) as i64, y: m.i32(3) as i64 },
        t::BUILD_GATE => Order::BuildGate(m.gate_order()),
        t::BUILD_WALL => Order::BuildWall { technology: m.technology(3), start: m.point(1), end: m.point(2) },
        t::SET_RALLY_GOAL => {
            let (x, y) = m.point(1);
            Order::SetRallyGoal { building: m.unit(3), x, y, target: m.unit_or_none(2), queued: m.bool(4) }
        }
        t::HACK_A_NEW_UNIT => {
            let (x, y) = m.point(2);
            let unit_type = match m.i32(1) {
                -1 => None,
                number => Some(ClassId::from_record(number)?),
            };
            Order::HackNewUnit { unit_type, x, y, player: PlayerId::new(m.u8(3)) }
        }
        _ => return None,
    })
}

/// Most commands act on the sender's active selection. Walls instead
/// name the player whose selection builds them. Gates carry their own
/// player and the rally and creation orders do not use a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OrderRoute {
    Independent,
    /// The selection of the player that the message names, if there is such a player.
    NamedGroup(Option<PlayerId>),
    Sender,
    SenderGroup,
}

/// The farthest tile an order may name. The largest map ends far before it, and a click beside the map stays near it.
const FARTHEST: i32 = 0x4000;

pub fn is_near_tile(at: [i64; 2]) -> bool {
    at.iter().all(|v| v.unsigned_abs() <= FARTHEST.unsigned_abs().into())
}

impl Order {
    /// Whether the order names places and a facing that a game can send.
    pub(super) fn is_near(&self) -> bool {
        // (a facing is an angle in radians; a comparison with no number is false)
        const LARGEST_FACING: f32 = 100.0;
        let point = |at: [f32; 2]| at.iter().all(|v| v.abs() <= FARTHEST as f32);
        match *self {
            Self::AddPatrolPoint { x, y }
            | Self::AttackGround { x, y }
            | Self::SetAirportCommand { x, y, .. }
            | Self::SetRallyGoal { x, y, .. }
            | Self::HackNewUnit { x, y, .. } => point([x, y]),
            Self::PathTo { x, y, facing, .. } => point([x, y]) && facing.abs() <= LARGEST_FACING,
            Self::BuildWall { start, end, .. } => point(start.into()) && point(end.into()),
            Self::BuildUnit { x, y, .. } | Self::UnloadTransport { x, y } => is_near_tile([x, y]),
            Self::BuildGate(GateOrder { tile, .. }) => is_near_tile(tile.map(i64::from)),
            Self::CastCalamity { x, y, .. } => is_near_tile([x, y].map(i64::from)),
            _ => true,
        }
    }

    pub(super) fn route(self, record: &Record<'_>) -> OrderRoute {
        match self {
            Self::BuildGate(_) => OrderRoute::Independent,
            Self::BuildWall { .. } => OrderRoute::NamedGroup(record.player(4)),
            Self::SetRallyGoal { .. } | Self::HackNewUnit { .. } => OrderRoute::Sender,
            _ => OrderRoute::SenderGroup,
        }
    }
}

impl OrderResult {
    fn write_back(self, record: &mut Record<'_>) {
        match self {
            Self::Moved { x, y } => {
                record.set_f32(2, x);
                record.set_f32(3, y);
            }
            Self::Created(class) => record.set_i32(1, class.raw().into()),
            Self::Done => {}
        }
    }
}

fn orders<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, message_type: u8, sim_world: &mut crate::World) -> bool {
    let Some(order) = decode_order(&b.m, message_type) else { return false };
    if !order.is_near() {
        return true;
    }
    let (player, group) = match order.route(&b.m) {
        OrderRoute::Independent => (None, None),
        OrderRoute::NamedGroup(player) => {
            let player = player.and_then(|player| b.player(player, sim_world));
            (player, b.group(player, sim_world))
        }
        OrderRoute::Sender => (b.sender(sim_world), None),
        OrderRoute::SenderGroup => b.selection(sim_world),
    };
    b.order(player, group, order, sim_world).write_back(&mut b.m);
    true
}

/// These orders only change fields. Neither can change selection
/// membership or call back into the game. AI and network orders share this walk.
#[derive(Clone, Copy)]
enum SelectionEdit {
    RallyTimer { queue: usize },
    Gate { locked: bool },
    Behavior { index: i64 },
}

impl SelectionEdit {
    fn decode(record: &Record<'_>) -> Option<Self> {
        match record.message_type {
            t::INCREMENT_RALLY_TIMER => Some(Self::RallyTimer { queue: usize::from(record.u8(1)) }),
            t::LOCK_UNLOCK => Some(Self::Gate { locked: record.bool(1) }),
            t::SET_UNIT_BEHAVIOR => Some(Self::Behavior { index: i64::from(record.i32(1)) }),
            _ => None,
        }
    }

    fn apply_in(self, world: &mut crate::World, group: Option<GroupId>) {
        let count = View(world).group_count(group);
        if matches!(self, Self::Gate { .. }) && View(world).group_unit(group, 0).is_none() {
            return;
        }
        for i in 0..count {
            let unit = View(world).group_unit(group, i);
            match self {
                Self::RallyTimer { queue } => {
                    if let Some(airport) = unit.filter(|_| View(world).unit_type(unit) == UNIT_TYPE_AIRPORT) {
                        crate::units::goals::extend_rally_timer(world, airport, queue);
                    }
                }
                Self::Gate { locked } => crate::units::uc_rest::set_gate_lock(world, unit, locked),
                Self::Behavior { index } => {
                    let changeable = world
                        .units()
                        .get_by_handle(unit)
                        .and_then(|u| world.class(u.unit.unit_class?))
                        .is_some_and(|class| class.fields.can_change_behavior);
                    if changeable {
                        let behavior = crate::world::unit_fields::behavior_id_from_index(world, index as usize);
                        world.units_mut().get_by_handle_mut(unit).expect("selected unit").complex.behavior = behavior;
                    }
                }
            }
        }
    }
}

#[path = "accepted.rs"]
mod accepted;
#[path = "named.rs"]
mod named;
#[cfg(not(test))]
pub(crate) use accepted::linked_unit;
pub(crate) use accepted::sender as command_sender;
pub use accepted::AcceptedCommand;
pub use named::{asks_for_fields, claim, Claim};
#[cfg(not(test))]
#[path = "replay.rs"]
pub mod replay;

#[path = "improvement.rs"]
mod improvement;
pub use improvement::AcceptedImprovement;
#[cfg(test)]
use improvement::Improvement;

impl<H: MsgHost + ?Sized> Body<'_, '_, H> {
    fn selection(&mut self, sim_world: &crate::World) -> (Option<PlayerHandle>, Option<GroupId>) {
        let player = self.sender(sim_world);
        (player, self.group(player, sim_world))
    }
}

/// Keep the original selection length, but resolve each member after
/// the previous action. A single-unit order never searches the group.
pub(super) struct SelectedOrders {
    pub player: Option<PlayerHandle>,
    group: Option<GroupId>,
    members: std::ops::Range<u32>,
    order: SelectionOrder,
}

enum SelectionOrder {
    Kill,
    Pack { pack: bool, id: i64, map: PlacementMap },
    Research { kind: u32, change: Research },
    Single,
}

#[derive(Clone, Copy)]
pub(crate) enum Research {
    Toggle,
    Remove { technology: TechnologyId, count: u8 },
}

pub(super) enum SelectedAction {
    Delete(UnitHandle, Option<DeleteRefund>),
    Replace(Replacement, bool),
    NoRoom,
    Research(UnitHandle, Research),
}

pub(super) enum SelectedInput {
    Kill { single: bool },
    Pack(bool),
    Research { unit: u32, change: Research },
}

impl SelectedInput {
    pub(super) fn decode(m: &Record<'_>) -> Option<Self> {
        Some(match m.message_type {
            t::KILL_UNIT => Self::Kill { single: m.u8(1) == 0 },
            t::PACK_UNPACK => Self::Pack(m.bool(1)),
            t::REMOVE_TECHNOLOGY => {
                let change = if m.bool(3) && !m.bool(4) {
                    Research::Toggle
                } else {
                    Research::Remove { technology: m.technology(2), count: if m.bool(4) { 5 } else { 1 } }
                };
                Self::Research { unit: m.u32(1), change }
            }
            _ => return None,
        })
    }
}

impl SelectedOrders {
    /// Validate the clicked unit, selection and first actionable member
    /// under the same view.
    pub(super) fn start(
        v: &mut dyn Simulation,
        input: SelectedInput,
        (player, group): (Option<PlayerHandle>, Option<GroupId>),
        map: PlacementMap,
    ) -> Option<(Self, Option<SelectedAction>)> {
        let single =
            |action| Some((Self { player, group, members: 0..0, order: SelectionOrder::Single }, Some(action)));
        let order = match input {
            SelectedInput::Kill { single: only_first } => {
                group?;
                if only_first {
                    let u = v.group_unit(group, 0);
                    let unit = u?;
                    if !v.is_complex(u) || !alive_or_path_point(v, u) || !v.can_delete(u) {
                        return None;
                    }
                    return single(SelectedAction::Delete(unit, delete_quote(v, u)));
                }
                SelectionOrder::Kill
            }
            SelectedInput::Pack(pack) => {
                v.group_unit(group, 0)?;
                SelectionOrder::Pack { pack, id: i64::from(v.player_id(player)), map }
            }
            SelectedInput::Research { unit, change } => SelectionOrder::Research { kind: v.living_type(unit)?, change },
        };
        let mut orders = Self { player, group, members: 0..v.group_count(group), order };
        let action = orders.next(v);
        Some((orders, action))
    }

    pub(super) fn pending(&self) -> bool {
        !self.members.is_empty()
    }
    pub(super) fn next(&mut self, v: &mut dyn Simulation) -> Option<SelectedAction> {
        for i in self.members.by_ref() {
            let u = v.group_unit(self.group, i);
            match self.order {
                SelectionOrder::Kill if alive_or_path_point(v, u) && v.can_delete(u) => {
                    return Some(SelectedAction::Delete(u?, delete_quote(v, u)))
                }
                SelectionOrder::Pack { pack, id, map } => {
                    if v.hp(u) <= 0 || v.packed(u) == pack {
                        continue;
                    }
                    let class = v.packed_class(u);
                    if class.is_none() {
                        continue;
                    }
                    let request = Replacement { unit: u, player: id, class };
                    if !pack && !v.can_unpack(self.player, &request, map) {
                        return Some(SelectedAction::NoRoom);
                    }
                    return Some(SelectedAction::Replace(request, pack));
                }
                SelectionOrder::Research { kind, change } => {
                    let c = v.complex(u);
                    if let Some(c) = c.filter(|_| v.hp(u) > 0 && v.unit_type(u) == kind) {
                        return Some(SelectedAction::Research(c, change));
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Network messages use the published map during loading. Local AI orders
/// use the active simulation map.
#[derive(Clone, Copy)]
pub enum PlacementMap {
    Published,
    Active,
}

impl PlacementMap {
    /// Resolve the complete footprint before replacing the unit or reporting
    /// a failure. Free camera enables the scenario editor's placement rules.
    #[cfg(not(test))]
    pub fn can_unpack(
        self,
        world: &crate::World,
        player: Option<PlayerHandle>,
        request: &Replacement,
        free_camera: bool,
    ) -> bool {
        use crate::units::rec::MapSource;
        let Some(unit) = world.units().get_by_handle(request.unit) else { return false };
        let Some(class) = world.unit_classes().by_handle(request.class) else { return false };
        let at = [unit.rts.tile_x, unit.rts.tile_y];
        let map = match self {
            Self::Published => MapSource::Published.select(world),
            Self::Active => world.map(),
        };
        let Some(map) = map else { return false };
        footprint_fits(at, class.fields.tile_size, |tile| {
            let [x, y] = match self {
                Self::Published => tile.map(|coord| i64::from(coord as u32)),
                Self::Active => tile,
            };
            map.tile(x, y).is_some()
                && crate::units::uu_adapt::can_place_at(
                    world,
                    free_camera,
                    (player, class.fields.unit_type as i32),
                    [at[0] as f32, at[1] as f32, 0.0],
                    tile.map(|coord| coord as i32),
                    false,
                    0,
                )
        })
    }
}

/// Visit the inclusive border for capture parity. Only inner failures
/// reject an unpack, and a failure never short-circuits the scan.
fn footprint_fits(at: [i32; 2], size: i32, mut probe: impl FnMut([i64; 2]) -> bool) -> bool {
    let size = i64::from(size.max(1));
    let half = if size == 1 { 0 } else { i32(size as f32 * 0.5) };
    let [x, y] = at.map(|coord| i64::from(coord) - half);
    let mut fits = true;
    for i in x..=x + size {
        for j in y..=y + size {
            if !probe([i, j]) && i < x + size && j < y + size {
                fits = false;
            }
        }
    }
    fits
}

fn alive_or_path_point(v: &mut dyn Simulation, u: Option<UnitHandle>) -> bool {
    u.is_some() && (v.unit_type(u) == UNIT_TYPE_PATH_POINT || v.hp(u) > 0)
}

/// Quote the refund on the same view that authorized deletion. Release
/// the view before the refund or kill can change the selection.
fn delete_quote(v: &mut dyn Simulation, u: Option<UnitHandle>) -> Option<DeleteRefund> {
    let c = v.complex(u);
    if c.is_none() || !v.land_building(c) || !v.paid(c) {
        return None;
    }
    let cc = v.complex(c);
    if v.built(cc) || is_granary(v.unit_type(c)) {
        return None;
    }
    v.delete_quote(u)
}

/// Orders which finish without callbacks. Resolve message routing outside
/// the edit and release the world before looking up a local chat recipient.
enum PlayerOrder {
    Sphere { group: Option<GroupId>, mode: i32 },
    ChatType { sender: PlayerHandle },
    ChatTarget { sender: PlayerHandle },
    LockCivilizations { local: Option<PlayerHandle> },
    Accepted(AcceptedCommand),
    Tribute { from: Option<PlayerHandle>, to: Option<PlayerHandle>, amounts: [u32; 7], order: Vec<ResourceType> },
}

impl PlayerOrder {
    fn apply_in(self, world: &mut crate::World, record: &Record<'_>) -> Option<PlayerNotice> {
        match self {
            Self::Accepted(command) => return command.apply_with_notice(world),
            Self::Sphere { group, mode } => {
                if let Some(unit) = View(world).group_unit(group, 0) {
                    unit_commands::change_sphere(world, unit, mode, record.bool(1));
                }
            }
            Self::LockCivilizations { local } => lock_other_civilizations(world, local),
            Self::ChatType { sender } => world.player_by_handle_mut(sender)?.saved.chat_type = record.u32(1),
            Self::ChatTarget { sender } => {
                let player = usize::try_from(record.i32(1)).ok()?;
                *world.player_by_handle_mut(sender)?.saved.send_chat_message.get_mut(player)? = record.bool(2);
            }
            Self::Tribute { from, to, mut amounts, ref order } => {
                // (no such player: nothing leaves the form)
                to?;
                for &resource in order {
                    let paid =
                        from.map_or(0, |p| accepted::pay_from_held(world, p, resource, amounts[resource.index()]));
                    amounts[resource.index()] = paid;
                    if paid == 0 {
                        continue;
                    }
                    let transfer =
                        crate::units::player_stats::Tribute { resource, amount: amounts[resource.index()] as i32 };
                    transfer.transfer_in(world, from, to);
                }
                if amounts.iter().any(|&amount| amount > 0) {
                    return Some(PlayerNotice::Tribute { from, to, amounts });
                }
            }
        }
        None
    }
}

/// Timer and chat delivery may change the local seat. Read the published
/// roster after both, including staged players. Gaia is never locked.
fn lock_other_civilizations(world: &mut crate::World, local: Option<PlayerHandle>) {
    if let Some(header) = world.published() {
        let current = header.of(world).current_player_index();
        for i in 1..header.of(world).num_players() as i64 {
            if i != current {
                let player = header.of(world).player_key(i as usize);
                if let Some(player) = world.player_by_handle_mut(player) {
                    player.saved.civilization_locked = true;
                }
            }
        }
    } else {
        for (slot, player) in world.players_mut() {
            if slot.raw() != 0 && Some(player.handle()) != local {
                player.saved.civilization_locked = true;
            }
        }
    }
}

fn tribute_amounts(m: &Record<'_>) -> [u32; 7] {
    [0, 0, m.u32(1), m.u32(5), m.u32(4), m.u32(2), m.u32(3)]
}

fn jit_target(view: &mut dyn Simulation, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    let complex = view.complex(unit);
    complex.filter(|_| view.hp(unit) > 0)
}

fn civ_timer_active(view: &mut dyn Simulation, local: Option<PlayerHandle>) -> bool {
    !view.civ_chosen(local) && !view.observer(local)
}

/// The players', the lobby's and the world's bodies.
fn players<H: MsgHost + ?Sized>(
    b: &mut Body<'_, '_, H>,
    message_type: u8,
    sim_world: &mut crate::World,
) -> Option<PlayerOrder> {
    let order = match message_type {
        // The debug mode is a local input. Resolve the first member and edit
        // its class and matching sea units in the same simulation borrow.
        t::CHANGE_SELECTED_UNIT_COLLISION_SPHERE => {
            let (_, group) = b.selection(sim_world);
            group?;
            let mode = b.h.collision_mode();
            if !matches!(mode, 9 | 10) {
                return None;
            }
            PlayerOrder::Sphere { group, mode }
        }
        t::CIV_TIMER_EXPIRED => {
            let local = b.current(sim_world);
            if !b.h.inspect(|v| civ_timer_active(v, local), sim_world) {
                return None;
            }
            if b.m.u8(1) != 0 {
                b.sound(MessageSound::ClockTick);
                b.chat_text(ChatText::RunningOut, false);
                return None;
            }
            b.h.world_command(WorldCommand::TimerExpired, sim_world);
            b.chat_text(ChatText::SelectionExpired, false);
            PlayerOrder::LockCivilizations { local }
        }
        t::SELECT_CUSTOM_PLAYER_FOR_CHAT | t::SELECT_PLAYER_CHAT_TYPE => {
            let sender = b.sender(sim_world)?;
            if message_type == t::SELECT_CUSTOM_PLAYER_FOR_CHAT {
                PlayerOrder::ChatTarget { sender }
            } else {
                PlayerOrder::ChatType { sender }
            }
        }
        t::PAY_TRIBUTE => {
            let from = b.sender(sim_world);
            let to = PlayerId::new(b.m.u8(6)).and_then(|to| b.player(to, sim_world));
            let amounts = tribute_amounts(&b.m);
            let order = tribute_order(b.h, &amounts, false);
            PlayerOrder::Tribute { from, to, amounts, order }
        }
        _ => {
            let Some(command) = AcceptedCommand::from_record(b.slot, &b.m) else {
                lobby_and_world(b, message_type, sim_world);
                return None;
            };
            PlayerOrder::Accepted(command)
        }
    };
    Some(order)
}

/// A validated message is already in its accepted position in the command stream.
/// Finish this edit and any resulting callbacks before consuming the next one.
pub enum AcceptedEdit<'r> {
    EndCinematic,
    Player(PlayerEdit<'r>),
    Replant(AcceptedReplant),
    Unload(AcceptedUnload),
    Selection(AcceptedSelection),
    Speed(GameSpeed),
    Daylight(DaylightCommand),
    Resign(AcceptedResignation),
    Cheat(AcceptedCheat),
    /// port: a mod's command, for the mods' handlers
    Mod(AcceptedModCommand),
}

/// A mod's command. The slot is the one the message came from; what the bytes say is checked when it runs.
pub struct AcceptedModCommand {
    pub slot: u8,
    pub bytes: Vec<u8>,
}

impl AcceptedModCommand {
    pub fn apply(&self, world: &mut crate::World) {
        let player = accepted::sender(world, self.slot).map(crate::world::Player::raw_id);
        world.run_mod_command(player.and_then(|id| crate::ids::PlayerId::new(u8::try_from(id).ok()?)), &self.bytes);
    }
}

/// The transport already accepted this frame. Check the sender and
/// cheat setting at execution time, including during standalone replay.
pub struct AcceptedCheat {
    pub slot: u8,
    pub code: i32,
    pub parameter: i32,
}

impl AcceptedCheat {
    pub fn resolve(self, world: &crate::World, standalone_enabled: bool) -> Option<crate::app::cheats::CheatPlan> {
        let sender = accepted::sender(world, self.slot)?;
        let (player, enabled, count) = if let Some(view) = crate::world::WorldView::from_world(world) {
            (sender.raw_id(), view.cheats_enabled(), view.num_players() as u32)
        } else {
            let player = world.player_id_of_addr(sender.handle())?.raw();
            let count = world.players().map(|(id, _)| u32::from(id.raw()) + 1).max()?;
            (u32::from(player), standalone_enabled, count)
        };
        crate::app::cheats::CheatPlan::decode(self.code, player, self.parameter, enabled, count)
    }
}

/// An admitted resignation addresses the network slot. The simulation
/// resolves the seat only when it reaches this command.
pub struct AcceptedResignation {
    pub slot: u8,
}

impl AcceptedResignation {
    pub fn begin(self, world: &mut crate::World) -> Option<crate::units::game_over::Resignation> {
        let sender = accepted::sender(world, self.slot)?.handle();
        let view = crate::world::WorldView::header_of(world)?;
        let input = crate::units::game_over::VictoryInput::from(view);
        crate::units::game_over::Resignation::begin(world, sender, input)
    }

    pub fn apply_offline(self, world: &mut crate::World, input: crate::units::game_over::VictoryInput) {
        let Some(sender) = accepted::sender(world, self.slot).map(|p| p.handle()) else { return };
        if let Some(pending) = crate::units::game_over::Resignation::begin(world, sender, input) {
            pending.finish_offline(world);
        }
    }
}

/// A speed change uses the driver's current tick rate. Reconstructing that
/// input from the old rounded tick interval would lose precision.
pub struct GameSpeed(pub f32);

impl GameSpeed {
    pub fn decode(record: &Record<'_>) -> Option<Self> {
        (record.message_type == t::GAME_SPEED).then(|| Self(record.f32(1)))
    }

    /// The lowest and the highest speed of the players' speed keys: the world table's range, whose end is the rules'
    /// last speed when they have any.
    pub fn range(data: &ee_data::tables::SimulationData) -> [f32; 2] {
        let range = data.entry(ee_data::world_constants::EEWorldConstant::kWorldGameSpeedRange as u32);
        let fastest = data.rules.game_options.speeds.last();
        [range.float_value, fastest.map_or(range.float_value2, |speed| data.rule_float(&speed.factor))]
    }

    /// Whether the speed keys can send this speed. They step from the `current` one, which a scenario may have set
    /// outside the range.
    fn is_offered(&self, world: &crate::World, current: Option<f32>) -> bool {
        let [lowest, highest] = Self::range(&world.data);
        // (false when it is no number)
        self.0 > 0.0
            && self.0 >= current.map_or(lowest, |speed| speed.min(lowest))
            && self.0 <= current.map_or(highest, |speed| speed.max(highest))
    }

    pub(super) fn apply_in(self, world: &mut crate::World, ticks_per_second: u32) {
        if !self.is_offered(world, world.standalone_speed()) {
            return;
        }
        world.set_standalone_rate(ticks_per_second, self.0);
    }

    pub fn apply_live(
        self,
        world: &mut crate::World,
        receiver: &crate::world::game_hooks::SharedWorld,
        ticks_per_second: u32,
    ) {
        if !std::ptr::eq(receiver, world.shared.as_ref()) {
            return;
        }
        if !self.is_offered(world, Some(world.rts_record.game_speed)) {
            return;
        }
        world.rts_record.game_speed = self.0;
        world.set_physics_rate(ticks_per_second, self.0);
    }
}

/// EEMIncrementEpic (0x4c0150). Bind the sender's live tree before
/// releasing the roster. Research and its notifications can reenter.
pub struct AcceptedEpoch {
    pub slot: u8,
}

impl AcceptedEpoch {
    fn prepare(self, world: &crate::World) -> Option<crate::tech::nodes::EpochAdvance> {
        use crate::units::player::PlayerQuery;
        let sender = accepted::sender(world, self.slot)?;
        let tree = crate::tech::nodes::ActiveTree.read(world, Some(sender.handle()))?;
        Some(tree.prepare_advance(world))
    }
}

#[path = "unload.rs"]
mod unload;
pub use unload::AcceptedUnload;

#[path = "replant.rs"]
mod replant;
pub use replant::AcceptedReplant;
#[cfg(not(test))]
pub(super) use replant::ReplantOrders;

/// A unit command may need to read the next group slot or report a
/// placement failure after a callback. Replay resumes in the same borrow
/// as the next record, while live callers finish before leaving the command.
#[cfg(not(test))]
enum UnitPass<R = replant::ReplantPass> {
    Members(unit_walk::Pass),
    Selection(membership::SelectionPass),
    Unload(unload::UnloadPass),
    Replant(R),
}

#[cfg(not(test))]
enum UnitWork {
    Members(unit_walk::Members),
    Selection(membership::SelectionStep),
    Unload(unload::UnloadStep),
    Replant(ReplantOrders, Option<crate::units::uc_create::FarmPlot>),
}

#[cfg(not(test))]
impl UnitPass {
    /// Only a resolved farm plot opens a production edit. An invalid order
    /// does nothing; a valid order without a plot still needs the final flush.
    fn prepare(
        self,
        world: &crate::World,
    ) -> std::ops::ControlFlow<Option<UnitWork>, impl FnOnce(&mut crate::World) -> Option<UnitWork>> {
        use std::ops::ControlFlow::{Break, Continue};
        let prepared = match self {
            Self::Members(pass) => UnitPass::Members(pass),
            Self::Selection(pass) => UnitPass::Selection(pass),
            Self::Unload(pass) => UnitPass::Unload(pass),
            Self::Replant(pass) => match pass.advance(world) {
                Some((orders, Some(plot))) => UnitPass::Replant((orders, plot)),
                Some((orders, None)) => return Break(Some(UnitWork::Replant(orders, None))),
                None => return Break(None),
            },
        };
        Continue(move |world: &mut crate::World| match prepared {
            UnitPass::Members(pass) => pass.advance(world).map(UnitWork::Members),
            UnitPass::Selection(pass) => pass.advance(world).map(UnitWork::Selection),
            UnitPass::Unload(pass) => pass.advance(world).map(UnitWork::Unload),
            UnitPass::Replant((orders, plot)) => {
                let approved = orders.approve(world, plot);
                Some(UnitWork::Replant(orders, approved))
            }
        })
    }

    fn advance(self, world: &mut crate::World) -> Option<UnitWork> {
        match self.prepare(world) {
            std::ops::ControlFlow::Break(result) => result,
            std::ops::ControlFlow::Continue(edit) => edit(world),
        }
    }

    fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        self.run(owner, |_, _| {}, sim_world);
    }

    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        mut notify: impl FnMut(unit_walk::Feedback, &mut crate::World),
        sim_world: &mut crate::World,
    ) {
        loop {
            let route = sim_world.has_outputs().then(|| owner.access(std::panic::Location::caller()));
            let work = match self.prepare(sim_world) {
                std::ops::ControlFlow::Break(result) => result,
                std::ops::ControlFlow::Continue(edit) => {
                    let result = edit(sim_world);
                    if let Some(route) = route {
                        <dyn crate::world::game_hooks::GameWorld>::publish_in(route, sim_world);
                    } else {
                        owner.flush_outputs_in(sim_world);
                    }
                    result
                }
            };
            let Some(work) = work else { return };
            let (next, feedback) = work.deliver(owner, sim_world);
            if let Some(event) = feedback {
                notify(event, sim_world);
            }
            let Some(next) = next else { return };
            self = next;
        }
    }
}

#[cfg(not(test))]
impl UnitWork {
    fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> (Option<UnitPass>, Option<unit_walk::Feedback>) {
        let next = match self {
            Self::Members(members) => {
                let (next, feedback) = members.deliver(owner, sim_world);
                return (next.map(UnitPass::Members), feedback);
            }
            Self::Selection(step) => step.deliver(owner, sim_world).map(UnitPass::Selection),
            Self::Unload(step) => step.deliver(owner, sim_world).map(UnitPass::Unload),
            Self::Replant(orders, plot) => orders.plant(owner, plot, sim_world).map(UnitPass::Replant),
        };
        (next, None)
    }
}

/// These orders start under the same edit that resolves the player.
/// Only payment, research, visibility callbacks and local notices escape.
pub enum PlayerEdit<'r> {
    Record(PlayerRecord<'r>),
    Stance(AcceptedStance),
    Epoch(AcceptedEpoch),
    Improve(AcceptedImprovement),
}

#[cfg(not(test))]
#[must_use]
pub enum PlayerStep {
    Notice(PlayerNotice),
    Stance(crate::units::player_diplomacy::PendingStance),
    Epoch(crate::tech::nodes::EpochAdvance),
}

#[cfg(not(test))]
impl PlayerEdit<'_> {
    pub fn apply_in(self, world: &mut crate::World) -> Option<PlayerStep> {
        match self {
            Self::Record(edit) => edit.apply_in(world).map(PlayerStep::Notice),
            Self::Stance(input) => input.begin(world).map(PlayerStep::Stance),
            Self::Epoch(input) => input.prepare(world).map(PlayerStep::Epoch),
            Self::Improve(input) => {
                input.apply_in(world)?;
                None
            }
        }
    }
}

pub struct PlayerRecord<'r> {
    order: PlayerOrder,
    record: Record<'r>,
}

pub enum PlayerNotice {
    ShiftMode { sender: PlayerHandle, enabled: bool },
    Visibility { sender: PlayerHandle },
    Jit { sender: PlayerHandle },
    Tribute { from: Option<PlayerHandle>, to: Option<PlayerHandle>, amounts: [u32; 7] },
}

impl PlayerRecord<'_> {
    #[must_use = "deliver player notifications after releasing the world"]
    pub fn apply_in(self, world: &mut crate::World) -> Option<PlayerNotice> {
        self.order.apply_in(world, &self.record)
    }
}

impl PlayerNotice {
    /// Resolve the local viewer only after the simulation edit completes.
    pub fn deliver(self, h: &mut impl MsgHost, sim_world: &mut crate::World) {
        let (from, to, amounts) = match self {
            Self::ShiftMode { sender, enabled } => {
                return h.player_command(Some(sender), PlayerCommand::ShowShiftMode { enabled }, sim_world)
            }
            Self::Visibility { sender } => {
                return h.player_command(Some(sender), PlayerCommand::RedrawMinimap, sim_world)
            }
            Self::Jit { sender } => return h.player_command(Some(sender), PlayerCommand::UpdateJit, sim_world),
            Self::Tribute { from, to, amounts } => (from, to, amounts),
        };
        let local = h.current(sim_world);
        let viewer = decide::netmsg_tribute_viewer((local == from) as u8, (local == to) as u8);
        h.decision(DecisionKind::TributeViewer, &[(local == from) as i64, (local == to) as i64, viewer as i64]);
        if viewer == 1 || viewer == 2 {
            let order = tribute_order(h, &amounts, true);
            h.world_command(
                WorldCommand::TributeText { from, to_player: to, viewer: viewer as i64, order, amounts },
                sim_world,
            );
        }
    }
}

fn lobby_and_world<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, message_type: u8, sim_world: &mut crate::World) {
    match message_type {
        // EEMChat (0x4bcd63): the multiplayer lobby's chat line, which nothing sends any more (no game opens that
        // lobby; PORT_LEARNINGS, p3-2c)
        t::CHAT => {}
        // EEMInGameChat (0x4bfdd2): the chat line shown if the sender's chat target (all, allies, enemies, chosen
        // players) takes the local player and observers reach only observers; the game log and the scenario's last
        // chat line take it
        t::IN_GAME_CHAT => {
            let sender = b.sender(sim_world);
            let local = b.current(sim_world);
            if let Some(sender) = sender {
                b.h.world_command(WorldCommand::ChatLog { sender }, sim_world);
            }
            if let (Some(sender), Some(local)) = (sender, local) {
                let (s, l) = (Some(sender), Some(local));
                let chat = b.h.inspect(
                    |v| {
                        let local_id = v.player_id(l) as usize;
                        let kind = v.chat_type(s);
                        let reaches = l == s
                            || (v.slot(s) != SLOT_NONE
                                && match kind {
                                    0 => true,
                                    1 => v.enemy(s, local_id) == 0,
                                    2 => v.enemy(s, local_id) != 0,
                                    3 => v.sends_chat(s, local_id),
                                    _ => false,
                                });
                        if !reaches {
                            return None;
                        }
                        let observer = v.observer(s);
                        (!observer || v.observer(l)).then_some((kind, observer))
                    },
                    sim_world,
                );
                if let Some((kind, observer)) = chat {
                    let text = match kind {
                        3 => Some(ChatText::SetupCustom),
                        2 => Some(ChatText::SetupEnemies),
                        1 => Some(ChatText::SetupAllies),
                        0 => Some(ChatText::SetupAll),
                        _ => None,
                    };
                    let observers = observer.then_some(ChatText::Observers);
                    b.h.world_command(WorldCommand::ShowChat { sender, local, text, observers }, sim_world);
                }
                b.h.world_command(WorldCommand::LastChat, sim_world);
            }
        }
        // the lobby: EEMGameOptions (0x4bec38) one option, EEMFullGameOptions (0x4be7b7) all but the B53 flag (and the
        // port's Lock Difficulty after them);
        // EEMPlayerInformation (0x4c3589) and EEMUpdatePingStat (0x4c8972) a slot's field
        t::GAME_OPTIONS => {
            let (k, v) = (b.m.i32(1) as i64, b.m.u32(2) as i64);
            if let Some(option) = LobbyOption::from_number(k) {
                b.h.option(option, if option.is_flag() { (v > 0) as i64 } else { v }, sim_world);
            }
            b.h.world_command(WorldCommand::OptionsChanged, sim_world);
        }
        t::FULL_GAME_OPTIONS => {
            // (option, member): the original's order
            const FULL: [(LobbyOption, u32); 18] = [
                (LobbyOption::LoadType, 7),
                (LobbyOption::MapType, 0),
                (LobbyOption::MapSize, 11),
                (LobbyOption::Resources, 13),
                (LobbyOption::EpochStart, 15),
                (LobbyOption::EpochEnd, 5),
                (LobbyOption::UnitLimit, 16),
                (LobbyOption::Wonders, 18),
                (LobbyOption::Variant, 8),
                (LobbyOption::Difficulty, 4),
                (LobbyOption::Speed, 6),
                (LobbyOption::RecordGames, 12),
                (LobbyOption::CustomCivs, 1),
                (LobbyOption::RevealMap, 14),
                (LobbyOption::LockTeams, 10),
                (LobbyOption::LockSpeed, 9),
                (LobbyOption::CheatCodes, 3),
                (LobbyOption::Victory, 17),
            ];
            for (option, member) in FULL {
                let v = match option {
                    LobbyOption::MapType => 0,
                    _ if option.is_flag() => b.m.bool(member) as i64,
                    _ => b.m.i32(member) as i64,
                };
                b.h.option(option, v, sim_world);
            }
            // port: Lock Difficulty (member 20: after the original's)
            b.h.option(LobbyOption::LockDifficulty, b.m.bool(20) as i64, sim_world);
            b.h.world_command(WorldCommand::OptionsChanged, sim_world);
        }
        t::PLAYER_INFORMATION => {
            // a field no slot has changes nothing
            let Some(field) = SlotField::from_number(b.m.i32(2) as i64) else { return };
            let Some(seat) = usize::try_from(b.m.i32(4)).ok().and_then(LobbySeat::from_index) else { return };
            let value = b.m.u32(1) as i64;
            b.h.world_command(WorldCommand::PlayerInfo { seat, field, raw: value, ping: b.m.f32(3) }, sim_world);
        }
        t::UPDATE_PING_STAT => {
            let Some(seat) = LobbySeat::from_index(b.m.u8(1).into()) else { return };
            b.h.world_command(
                WorldCommand::PlayerInfo { seat, field: SlotField::Ping, raw: 0, ping: b.m.f32(2) },
                sim_world,
            );
        }
        // the loading: EEMLoadMainScreenResponse (0x4c0b60) and EEMStartLoadingResponse (0x4c7e84) count each slot's
        // first answer on the server; when all have answered the game starts, or every player shows the main screen
        t::LOAD_MAIN_SCREEN_RESPONSE => {
            if !b.h.is_server() {
                return;
            }
            let slot = b.m.u8(1);
            let count_this = b.m.u8(2) != 0xff;
            let server = b.h.loading_server();
            let Some(Some(start)) = b.h.with_replies(server, |s| s.main(slot, count_this)) else {
                return;
            };
            if i16::from(start) == b.h.loaded_humans() {
                b.h.world_command(WorldCommand::StartGame, sim_world);
                // StartGame can close the session. Never reset a new server's tally.
                b.h.with_replies(server, |s| s.main_count = 0);
            }
        }
        t::START_LOADING_RESPONSE => {
            if !b.h.is_server() {
                return;
            }
            let server = b.h.loading_server();
            let n = b.h.load_responses();
            if n == 0 {
                b.h.world_command(WorldCommand::ClearSendToSlots, sim_world);
            }
            let slot = b.m.u8(1);
            if b.h.with_replies(server, |s| s.loading(slot, n == 0)) != Some(true) {
                return;
            }
            b.h.world_command(WorldCommand::LoadResponses { count: n.wrapping_add(1) }, sim_world);
            if b.m.u8(2) != 0xff {
                b.h.world_command(
                    WorldCommand::SendToSlot { player: b.m.u8(2) as i64, index: b.m.u8(3) as i64 },
                    sim_world,
                );
            }
            if u16::from(n) + 1 == u16::from(b.h.humans()) {
                b.h.world_command(WorldCommand::AllLoaded, sim_world);
            }
        }
        // EEMLoadPercent (0x4c142a): a slot's loading progress, capped at 100 (the message keeps the cap)
        t::LOAD_PERCENT => {
            if b.m.u32(2) > 100 {
                b.m.set_u32(2, 100);
            }
            b.h.world_command(
                WorldCommand::LoadPercent { player: b.m.i32(1) as i64, percent: b.m.u32(2) as i64 },
                sim_world,
            );
        }
        // the world's one-call bodies
        t::COMPUTER_AI => b.body(GameMessage::ComputerAi, sim_world),
        t::GAME_RESTARTING => b.h.world_command(WorldCommand::MigratingOff, sim_world),
        t::LAG_STATUS => {
            b.h.world_command(WorldCommand::Lag { status: b.m.u16(1) as i64, detail: b.m.u8(2) as i64 }, sim_world)
        }
        // the bodies that need the game's host
        t::CIV_UPGRADES_PURCHASED => b.body(GameMessage::CivUpgradesPurchased, sim_world),
        t::CIV_UPGRADES_REQUESTED => b.body(GameMessage::CivUpgradesRequested, sim_world),
        t::LOAD_MAIN_SCREEN => b.body(GameMessage::LoadMainScreen, sim_world),
        t::LOAD_OR_SAVE_GAME => b.body(GameMessage::LoadOrSaveGame, sim_world),
        t::LOAD_UNIT_DATA => b.body(GameMessage::LoadUnitData, sim_world),
        t::MIGRATION_SLOT_INFO => b.body(GameMessage::MigrationSlotInfo, sim_world),
        t::SEND_FLARE => b.body(GameMessage::SendFlare, sim_world),
        t::START_LOADING => b.body(GameMessage::StartLoading, sim_world),
        // (also the messages only a recorded game's playback acted on, Record Frames and Zoom Info: there is none)
        _ => {}
    }
}

/// `EEMPayTribute`'s order of the resources (the decision), recorded.
fn tribute_order<H: MsgHost + ?Sized>(h: &mut H, amounts: &[u32; 7], text: bool) -> Vec<ResourceType> {
    let order = crate::netmsg::execute::tribute_order(amounts, text);
    let n = order.len();
    let mut v = vec![amounts[2] as i64, amounts[3] as i64, amounts[4] as i64, amounts[5] as i64, amounts[6] as i64];
    v.push(text as i64);
    v.push(n as i64);
    v.extend((0..5).map(|i| if i < n { order[i].raw() as i64 } else { 0 }));
    h.decision(DecisionKind::TributeOrder, &v);
    order
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeleteRefund {
    pub player: PlayerHandle,
    pub node: crate::ids::TechNodeId,
    pub factor: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisbandSource {
    technology: Option<crate::ids::TechNodeId>,
    kind: i32,
}

/// A message may inspect several facts under one world borrow. Mutation and
/// command execution are deliberately excluded from the view.
pub trait Simulation {
    fn is_complex(&mut self, unit: Option<UnitHandle>) -> bool;
    fn can_delete(&mut self, unit: Option<UnitHandle>) -> bool;
    fn delete_quote(&mut self, unit: Option<UnitHandle>) -> Option<DeleteRefund>;
    fn unit_by_id(&mut self, id: u32) -> Option<UnitHandle>;
    fn in_set(&mut self, unit: Option<UnitHandle>, set: usize) -> bool;
    fn land_building(&mut self, unit: Option<UnitHandle>) -> bool;
    fn living_type(&mut self, id: u32) -> Option<u32> {
        let unit = self.unit_by_id(id);
        (unit.is_some() && self.hp(unit) > 0).then(|| self.unit_type(unit))
    }
    fn group_count(&mut self, group: Option<GroupId>) -> u32;
    fn group_unit(&mut self, group: Option<GroupId>, index: u32) -> Option<UnitHandle>;
    fn group_contains(&mut self, group: Option<GroupId>, unit: Option<UnitHandle>) -> bool;
    fn hp(&mut self, unit: Option<UnitHandle>) -> i32;
    fn unit_type(&mut self, unit: Option<UnitHandle>) -> u32;
    fn category(&mut self, unit: Option<UnitHandle>) -> Option<EEUnitCategory>;
    fn is_airplane(&mut self, unit: Option<UnitHandle>) -> bool {
        matches!(
            self.category(unit),
            Some(EEUnitCategory::kUnitCategoryAirplane | EEUnitCategory::kUnitCategoryPlanetSpaceship)
        )
    }
    fn max_hp(&mut self, unit: Option<UnitHandle>) -> i32;
    fn disband_source(&mut self, player: Option<PlayerHandle>, unit: Option<UnitHandle>) -> Option<DisbandSource>;
    fn packed(&mut self, unit: Option<UnitHandle>) -> bool;
    fn packed_class(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle>;
    fn flight_time(&mut self, unit: Option<UnitHandle>) -> i32;
    fn death_spawn(&mut self, unit: Option<UnitHandle>) -> bool;
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn has_tile(&mut self, unit: Option<UnitHandle>) -> bool;
    fn owner(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle>;
    fn paid(&mut self, unit: Option<UnitHandle>) -> bool;
    fn built(&mut self, unit: Option<UnitHandle>) -> bool;
    fn can_unpack(&mut self, player: Option<PlayerHandle>, request: &Replacement, map: PlacementMap) -> bool;
    fn observer(&mut self, player: Option<PlayerHandle>) -> bool;
    fn civ_chosen(&mut self, player: Option<PlayerHandle>) -> bool;
    fn slot(&mut self, player: Option<PlayerHandle>) -> u8;
    fn chat_type(&mut self, player: Option<PlayerHandle>) -> u32;
    fn enemy(&mut self, player: Option<PlayerHandle>, index: usize) -> u32;
    fn sends_chat(&mut self, player: Option<PlayerHandle>, index: usize) -> bool;
    fn player_id(&mut self, player: Option<PlayerHandle>) -> u32;
}

pub struct View<'a>(pub &'a crate::World);
impl Simulation for View<'_> {
    fn is_complex(&mut self, unit: Option<UnitHandle>) -> bool {
        use crate::units::kinds;
        // Casting tests the selected object's kind, not its linked complex unit.
        self.0
            .units()
            .get_by_handle(unit)
            .is_some_and(|u| kinds::object_kinds_of(u.rts.object_kind.value) & kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0)
    }
    fn can_delete(&mut self, unit: Option<UnitHandle>) -> bool {
        crate::units::cu_world::can_delete(self.0, unit)
    }
    fn delete_quote(&mut self, unit: Option<UnitHandle>) -> Option<DeleteRefund> {
        use crate::units::player::PlayerQuery;
        use ee_data::world_constants::EEWorldConstant::kWorldDeleteRefundFactor;
        let player = self.owner(unit)?;
        let class = self.0.class(self.0.units().get_by_handle(unit)?.unit.unit_class?)?;
        let node = crate::tech::nodes::PlayerTechnology(class.fields.technology?).read(self.0, Some(player))?;
        Some(DeleteRefund { player, node, factor: self.0.data.entry(kWorldDeleteRefundFactor as u32).float_value })
    }
    fn unit_by_id(&mut self, id: u32) -> Option<UnitHandle> {
        accepted::linked_unit(self.0, id)
    }
    fn in_set(&mut self, unit: Option<UnitHandle>, set: usize) -> bool {
        let kind = self.unit_type(unit);
        crate::app::unit_sets::contains_in(self.0, set, kind)
    }
    fn land_building(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0
            .units()
            .get_by_handle(unit)
            .and_then(|u| self.0.class(u.unit.unit_class?))
            .is_some_and(|class| crate::units::cls_dispatch::is_land_building(class.fields.category))
    }
    fn group_count(&mut self, group: Option<GroupId>) -> u32 {
        group.and_then(|id| self.0.groups().get(id)).map_or(0, |g| g.units.len() as u32)
    }
    fn group_unit(&mut self, group: Option<GroupId>, index: u32) -> Option<UnitHandle> {
        self.0.groups().get(group?)?.units.get(index as usize).copied()
    }
    fn group_contains(&mut self, group: Option<GroupId>, unit: Option<UnitHandle>) -> bool {
        let group = group.and_then(|id| self.0.groups().get(id));
        group.zip(unit).is_some_and(|(group, unit)| group.units.contains(&unit))
    }
    fn hp(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.0.units().get_by_handle(unit).map_or(0, |u| u.unit.hit_points)
    }
    fn unit_type(&mut self, unit: Option<UnitHandle>) -> u32 {
        self.0
            .units()
            .get_by_handle(unit)
            .and_then(|u| Some(self.0.class(u.unit.unit_class?)?.fields.unit_type))
            .unwrap_or_default()
    }
    fn category(&mut self, unit: Option<UnitHandle>) -> Option<EEUnitCategory> {
        self.0.units().get_by_handle(unit).and_then(|u| Some(self.0.class(u.unit.unit_class?)?.fields.category))
    }
    fn is_airplane(&mut self, unit: Option<UnitHandle>) -> bool {
        let class = self.0.units().get_by_handle(unit).and_then(|u| self.0.class(u.unit.unit_class?));
        class.is_some_and(|c| c.fields.has_role(ee_data::unit_roles::Role::Airplane))
    }
    fn max_hp(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.0
            .units()
            .get_by_handle(unit)
            .and_then(|u| Some(self.0.upgrade(u.unit.stats)?.fields.max_hit_points))
            .unwrap_or_default()
    }
    fn disband_source(&mut self, player: Option<PlayerHandle>, unit: Option<UnitHandle>) -> Option<DisbandSource> {
        use crate::units::player::PlayerQuery;
        let class = self.0.class(self.0.units().get_by_handle(unit)?.unit.unit_class?)?;
        if !class.fields.can_disband {
            return None;
        }
        let technology =
            class.fields.technology.and_then(|id| crate::tech::nodes::PlayerTechnology(id).read(self.0, player));
        Some(DisbandSource { technology, kind: class.fields.unit_type as i32 })
    }
    fn packed(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0.units().get_by_handle(unit).is_some_and(|u| u.complex.is_packed)
    }
    fn packed_class(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        self.0
            .units()
            .get_by_handle(unit)
            .and_then(|u| Some(self.0.class(self.0.class(u.unit.unit_class?)?.links.packed_class?)?.as_handle()))
    }
    fn flight_time(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.0.units().get_by_handle(unit).map_or(0, |u| u.complex.flight_time)
    }
    fn death_spawn(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0
            .units()
            .get_by_handle(unit)
            .and_then(|u| Some(self.0.class(u.unit.unit_class?)?.links.death_spawn_class.is_some()))
            .unwrap_or_default()
    }
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        self.0.units().key_of(self.0.units().get_by_handle(unit)?.unit.complex_unit?)
    }
    fn has_tile(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0.units().get_by_handle(unit).is_some_and(|u| u.rts.tile_node.is_some())
    }
    fn owner(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle> {
        self.0.units().get_by_handle(unit).and_then(|u| self.0.player_key(u.rts.player?))
    }
    fn paid(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0.units().get_by_handle(unit).is_some_and(|u| u.complex.is_paid_for)
    }
    fn built(&mut self, unit: Option<UnitHandle>) -> bool {
        self.0.units().get_by_handle(unit).is_some_and(|u| u.complex.is_built)
    }
    #[cfg(not(test))]
    fn can_unpack(&mut self, player: Option<PlayerHandle>, request: &Replacement, map: PlacementMap) -> bool {
        map.can_unpack(self.0, player, request, self.0.shared.camera.free())
    }
    #[cfg(test)]
    fn can_unpack(&mut self, _: Option<PlayerHandle>, _: &Replacement, _: PlacementMap) -> bool {
        unreachable!("live placement requires the unit placement engine")
    }
    fn observer(&mut self, player: Option<PlayerHandle>) -> bool {
        self.0.player_by_handle(player).is_some_and(|p| p.rts.observer_mode)
    }
    fn civ_chosen(&mut self, player: Option<PlayerHandle>) -> bool {
        self.0.player_by_handle(player).is_some_and(|p| p.saved.civilization_chosen)
    }
    fn slot(&mut self, player: Option<PlayerHandle>) -> u8 {
        self.0.player_by_handle(player).map_or(0, |p| p.rts.slot)
    }
    fn chat_type(&mut self, player: Option<PlayerHandle>) -> u32 {
        self.0.player_by_handle(player).map_or(0, |p| p.saved.chat_type)
    }
    fn enemy(&mut self, player: Option<PlayerHandle>, index: usize) -> u32 {
        self.0.player_by_handle(player).and_then(|p| p.saved.enemies.get(index).copied()).unwrap_or_default()
    }
    fn sends_chat(&mut self, player: Option<PlayerHandle>, index: usize) -> bool {
        self.0.player_by_handle(player).and_then(|p| p.saved.send_chat_message.get(index).copied()).unwrap_or_default()
    }
    fn player_id(&mut self, player: Option<PlayerHandle>) -> u32 {
        self.0.player_by_handle(player).map_or(0, |p| p.rts.player_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum UnitField {
        HitPoints,
        Type,
        Category,
        MaxHitPoints,
        CanDisband,
        IsPacked,
        PackedClass,
        FlightTime,
        DeathSpawn,
        Complex,
        TileNode,
        Owner,
        PaidFor,
        Built,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PlayerField {
        Observer,
        CivChosen,
        Slot,
        ChatType,
        Enemy,
        SendsChat,
        Id,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum NetworkField {
        ExecutingSelection,
        IsServer,
        CollisionSphereMode,
        LoadedHumans,
        LoadResponses,
        Humans,
    }
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Question {
        Unit(UnitField),
        Player(PlayerField),
        Network(NetworkField),
        Sender,
        Current,
        ByIndex,
        Group,
        Count,
        At(u32),
        FindUnit,
        CanPlace,
    }
    /// The sender's group: slot 0x60 in its first generation.
    const SELECTED: i64 = 1 << 32 | 0x60;
    fn selected() -> Option<GroupId> {
        GroupId::from_raw(SELECTED as u64)
    }

    #[derive(Default)]
    struct Script {
        owner: Box<crate::world::game_hooks::TestOwner>,
        inspections: usize,
        commands: Vec<(Option<UnitHandle>, UnitCommand)>,
        player_commands: Vec<(u64, PlayerCommand)>,
        killed: Vec<Option<UnitHandle>>,
        after_kill: Vec<(Question, i64)>,
        after_jit: Vec<(Question, i64)>,
        quote: Option<DeleteRefund>,
        refunds: Vec<(DeleteRefund, usize)>,
        deletable: Vec<UnitHandle>,
        replies: LoadingReplies,
        answers: Vec<(Question, i64)>,
        reads: Vec<Question>,
        world: Vec<WorldCommand>,
        orders: Vec<(u64, Option<GroupId>, Order)>,
        options: Vec<(LobbyOption, i64)>,
        disbands: Vec<(u64, Option<UnitHandle>, f32)>,
        sounds: Vec<MessageSound>,
        decisions: Vec<(DecisionKind, Vec<i64>)>,
    }
    impl Script {
        fn on(mut self, q: Question, v: i64) -> Self {
            self.answers.push((q, v));
            self
        }
        fn answer(&mut self, q: Question) -> i64 {
            self.reads.push(q);
            self.answers.iter().rev().find(|a| a.0 == q).map_or(0, |a| a.1)
        }
    }
    impl Simulation for Script {
        fn is_complex(&mut self, _unit: Option<UnitHandle>) -> bool {
            true
        }
        fn can_delete(&mut self, unit: Option<UnitHandle>) -> bool {
            unit.is_some_and(|unit| self.deletable.contains(&unit))
        }
        fn delete_quote(&mut self, _unit: Option<UnitHandle>) -> Option<DeleteRefund> {
            self.quote.take()
        }
        fn unit_by_id(&mut self, _id: u32) -> Option<UnitHandle> {
            UnitHandle::from_u64(self.answer(Question::FindUnit) as u64)
        }
        fn in_set(&mut self, _unit: Option<UnitHandle>, _set: usize) -> bool {
            false
        }
        fn land_building(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.quote.is_some()
        }
        fn group_count(&mut self, _group: Option<GroupId>) -> u32 {
            self.answer(Question::Count) as u32
        }
        fn group_unit(&mut self, _group: Option<GroupId>, index: u32) -> Option<UnitHandle> {
            UnitHandle::from_u64(self.answer(Question::At(index)) as u64)
        }
        fn group_contains(&mut self, _group: Option<GroupId>, _unit: Option<UnitHandle>) -> bool {
            false
        }
        fn hp(&mut self, _unit: Option<UnitHandle>) -> i32 {
            self.answer(Question::Unit(UnitField::HitPoints)) as i32
        }
        fn unit_type(&mut self, _unit: Option<UnitHandle>) -> u32 {
            self.answer(Question::Unit(UnitField::Type)) as u32
        }
        fn category(&mut self, _unit: Option<UnitHandle>) -> Option<EEUnitCategory> {
            EEUnitCategory::from_id(self.answer(Question::Unit(UnitField::Category)) as u32)
        }
        fn max_hp(&mut self, _unit: Option<UnitHandle>) -> i32 {
            self.answer(Question::Unit(UnitField::MaxHitPoints)) as i32
        }
        fn disband_source(
            &mut self,
            _player: Option<PlayerHandle>,
            _unit: Option<UnitHandle>,
        ) -> Option<DisbandSource> {
            (self.answer(Question::Unit(UnitField::CanDisband)) != 0)
                .then_some(DisbandSource { technology: None, kind: 0 })
        }
        fn packed(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.answer(Question::Unit(UnitField::IsPacked)) != 0
        }
        fn packed_class(&mut self, _unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
            UnitClassHandle::from_u64(self.answer(Question::Unit(UnitField::PackedClass)) as u64)
        }
        fn flight_time(&mut self, _unit: Option<UnitHandle>) -> i32 {
            self.answer(Question::Unit(UnitField::FlightTime)) as i32
        }
        fn death_spawn(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.answer(Question::Unit(UnitField::DeathSpawn)) != 0
        }
        fn complex(&mut self, _unit: Option<UnitHandle>) -> Option<UnitHandle> {
            UnitHandle::from_u64(self.answer(Question::Unit(UnitField::Complex)) as u64)
        }
        fn has_tile(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.answer(Question::Unit(UnitField::TileNode)) != 0
        }
        fn owner(&mut self, _unit: Option<UnitHandle>) -> Option<PlayerHandle> {
            PlayerHandle::from_u64(self.answer(Question::Unit(UnitField::Owner)) as u64)
        }
        fn paid(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.answer(Question::Unit(UnitField::PaidFor)) != 0
        }
        fn built(&mut self, _unit: Option<UnitHandle>) -> bool {
            self.answer(Question::Unit(UnitField::Built)) != 0
        }
        fn can_unpack(&mut self, player: Option<PlayerHandle>, request: &Replacement, map: PlacementMap) -> bool {
            assert!(matches!(map, PlacementMap::Published));
            assert_eq!(
                (player, request.unit, request.class),
                (
                    Some(PlayerHandle::fixture(0x50)),
                    Some(crate::ids::UnitHandle::fixture(0x11)),
                    Some(UnitClassHandle::fixture(0x33))
                )
            );
            self.answer(Question::CanPlace) != 0
        }
        fn observer(&mut self, _handle: Option<PlayerHandle>) -> bool {
            self.answer(Question::Player(PlayerField::Observer)) != 0
        }
        fn civ_chosen(&mut self, _handle: Option<PlayerHandle>) -> bool {
            self.answer(Question::Player(PlayerField::CivChosen)) != 0
        }
        fn slot(&mut self, _handle: Option<PlayerHandle>) -> u8 {
            self.answer(Question::Player(PlayerField::Slot)) as u8
        }
        fn chat_type(&mut self, _handle: Option<PlayerHandle>) -> u32 {
            self.answer(Question::Player(PlayerField::ChatType)) as u32
        }
        fn enemy(&mut self, _handle: Option<PlayerHandle>, _index: usize) -> u32 {
            self.answer(Question::Player(PlayerField::Enemy)) as u32
        }
        fn sends_chat(&mut self, _handle: Option<PlayerHandle>, _index: usize) -> bool {
            self.answer(Question::Player(PlayerField::SendsChat)) != 0
        }
        fn player_id(&mut self, _handle: Option<PlayerHandle>) -> u32 {
            self.answer(Question::Player(PlayerField::Id)) as u32
        }
    }
    impl MsgHost for Script {
        fn simulation_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            self.owner.as_ref()
        }
        type Server = ();
        fn loading_server(&mut self) {}
        fn with_replies<R>(&mut self, _: (), edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R> {
            Some(edit(&mut self.replies))
        }

        fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R, _sim_world: &crate::World) -> R {
            self.inspections += 1;
            read(self)
        }
        fn executing_selection(&mut self) -> bool {
            self.answer(Question::Network(NetworkField::ExecutingSelection)) != 0
        }
        fn is_server(&mut self) -> bool {
            self.answer(Question::Network(NetworkField::IsServer)) != 0
        }
        fn collision_mode(&mut self) -> i32 {
            self.answer(Question::Network(NetworkField::CollisionSphereMode)) as i32
        }
        fn loaded_humans(&mut self) -> i16 {
            self.answer(Question::Network(NetworkField::LoadedHumans)) as i16
        }
        fn load_responses(&mut self) -> u8 {
            self.answer(Question::Network(NetworkField::LoadResponses)) as u8
        }
        fn humans(&mut self) -> u8 {
            self.answer(Question::Network(NetworkField::Humans)) as u8
        }

        fn sender(&mut self, _sim_world: &crate::World) -> Option<PlayerHandle> {
            PlayerHandle::from_u64(self.answer(Question::Sender) as u64)
        }
        fn player(&mut self, _player: PlayerId, _sim_world: &crate::World) -> Option<PlayerHandle> {
            PlayerHandle::from_u64(self.answer(Question::ByIndex) as u64)
        }
        fn current(&mut self, _sim_world: &crate::World) -> Option<PlayerHandle> {
            PlayerHandle::from_u64(self.answer(Question::Current) as u64)
        }
        fn group(&mut self, _player: Option<PlayerHandle>, _sim_world: &crate::World) -> Option<GroupId> {
            GroupId::from_raw(self.answer(Question::Group) as u64)
        }

        fn decision(&mut self, kind: DecisionKind, values: &[i64]) {
            self.decisions.push((kind, values.to_vec()));
        }
        fn chat_text(&mut self, _text: ChatText, _unless_empty: bool) {}
        fn sound(&mut self, sound: MessageSound) {
            self.sounds.push(sound);
        }
        fn game_message(&mut self, _body: GameMessage, _sim_world: &mut crate::World) {}
        fn refund(&mut self, quote: DeleteRefund) {
            self.refunds.push((quote, self.killed.len()));
        }
        fn unit_command(&mut self, unit: Option<UnitHandle>, command: UnitCommand) {
            match command {
                UnitCommand::Jit => {
                    self.commands.push((unit, command));
                    self.answers.append(&mut self.after_jit);
                }
                UnitCommand::Kill => {
                    self.killed.push(unit);
                    self.answers.append(&mut self.after_kill);
                }
                UnitCommand::Disband { player, fraction, .. } => {
                    self.disbands.push((PlayerHandle::opt_u64(player), unit, fraction))
                }
                _ => self.commands.push((unit, command)),
            }
        }
        fn player_command(
            &mut self,
            player: Option<PlayerHandle>,
            command: PlayerCommand,
            _sim_world: &mut crate::World,
        ) {
            // Feedback may synchronously reenter simulation code.
            assert!(self.owner.0.try_lock().is_ok());
            self.player_commands.push((PlayerHandle::opt_u64(player), command));
        }
        fn world_command(&mut self, command: WorldCommand, _sim_world: &mut crate::World) {
            self.world.push(command);
        }
        fn option(&mut self, option: LobbyOption, value: i64, _: &mut crate::World) {
            self.options.push((option, value));
        }
        fn order(&mut self, player: Option<PlayerHandle>, group: Option<GroupId>, order: Order) -> OrderResult {
            self.orders.push((PlayerHandle::opt_u64(player), group, order));
            match order {
                Order::PathTo { x, y, .. } => OrderResult::Moved { x: x + 1.0, y: y - 1.0 },
                Order::HackNewUnit { .. } => OrderResult::Created(ClassId::new(77)),
                _ => OrderResult::Done,
            }
        }
    }
    fn record(message_type: u8, members: &[(u32, &[u8])]) -> [u8; EE_NETMSG_RECORD_BYTES] {
        let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
        for &(i, bytes) in members {
            let f = record_member(message_type, i);
            assert_eq!(f.size as usize, bytes.len());
            r[f.offset as usize..f.offset as usize + bytes.len()].copy_from_slice(bytes);
        }
        r
    }

    fn run(
        h: &mut Script,
        message_type: u8,
        r: &mut [u8; EE_NETMSG_RECORD_BYTES],
        list: &[u8],
        sim_world: &mut crate::World,
    ) {
        if let Some(AcceptedEdit::Player(PlayerEdit::Record(edit))) = execute(h, message_type, 3, r, list, sim_world) {
            if let Some(notice) = h.simulation_owner().update(|world| edit.apply_in(world)) {
                notice.deliver(h, sim_world);
            }
        }
    }

    #[test]
    fn cinematic_end_is_an_accepted_edit_before_any_game_dispatch() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default();
        let mut bytes = record(t::END_CINEMATIC, &[]);
        assert!(matches!(
            execute(&mut host, t::END_CINEMATIC, 3, &mut bytes, &[], sim_world),
            Some(AcceptedEdit::EndCinematic)
        ));
        assert!(host.world.is_empty());
    }

    #[test]
    fn daylight_messages_wait_for_physics_without_dispatching_a_world_command() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default();
        let clock = host.simulation_owner().inspect(|world| world.shared.clock.clone());
        for (kind, expected, running, hour) in [
            (t::TOGGLE_DAY_NIGHT, DaylightCommand::Toggle, true, None),
            (t::SNAP_TO_DAYLIGHT, DaylightCommand::Snap, false, Some(0.35)),
        ] {
            let prior = host.simulation_owner().inspect(|world| world.saved_physics());
            let mut bytes = record(kind, &[]);
            let Some(AcceptedEdit::Daylight(input)) = execute(&mut host, kind, 3, &mut bytes, &[], sim_world) else {
                panic!("expected a queued daylight change")
            };
            assert_eq!(input, expected);
            assert_eq!(host.simulation_owner().inspect(|world| world.saved_physics()), prior);
            assert_eq!(clock.deliver_daylight(input), hour);
            assert_eq!(host.simulation_owner().inspect(|world| world.saved_physics()).time_of_day_runs, running);
        }
        assert!(host.world.is_empty());
    }

    #[test]
    fn snap_remains_visible_before_projection_and_a_later_cycle_change() {
        use DaylightCommand::{Snap, Toggle};
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        world.publish_clock();
        let mut saved = world.physics_snapshot(None);
        saved.time_of_day_step = 0.007;
        saved.time_of_day_runs = true;
        world.install_legacy_physics(saved);
        let hour = clock.deliver_daylight(Snap);
        assert!(!world.published_physics().unwrap().time_of_day_runs);
        // Scenario startup can run while the worker waits to project the hour.
        world.set_time_of_day_running(true);
        assert_eq!(hour, Some(0.35));
        assert!(world.saved_physics().time_of_day_runs);
        assert_eq!(world.apply_daylight(&[Toggle, Snap, Toggle]), Some(0.35));
        assert!(world.saved_physics().time_of_day_runs);
        assert_eq!(world.saved_physics().time_of_day_step, 0.007);
    }

    #[test]
    fn a_locked_speed_stays() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut world = crate::World::new();
        let mut header = FakeWorld::default();
        for locked in [false, true] {
            header.options.lock_speed = locked;
            GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
            let mut bytes = record(t::GAME_SPEED, &[(1, &2f32.to_le_bytes())]);
            let edit = execute(&mut Script::default(), t::GAME_SPEED, 3, &mut bytes, &[], &mut world);
            assert_eq!(matches!(edit, Some(AcceptedEdit::Speed(_))), !locked);
        }
    }

    #[test]
    fn speed_message_updates_header_and_matches_standalone_clock_at_the_supplied_rate() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default();
        let mut game = crate::World::new();
        let receiver = game.shared.clone();
        let mut world = crate::World::new();
        for world in [&mut game, &mut world] {
            world.install_data(speed_table());
        }
        let kind = t::GAME_SPEED;
        let before = game.rts_record.game_speed;
        GameSpeed(2.).apply_live(&mut game, &world.shared, 16);
        assert_eq!(game.rts_record.game_speed, before);
        assert_eq!(game.saved_physics(), Default::default());
        for speed in [1.5f32, 0.875] {
            let mut bytes = record(kind, &[(1, &speed.to_le_bytes())]);
            let Some(AcceptedEdit::Speed(input)) = execute(&mut host, kind, 3, &mut bytes, &[], sim_world) else {
                panic!("expected speed command")
            };
            input.apply_live(&mut game, &receiver, 23);
            GameSpeed::decode(&Record::new(kind, &mut bytes)).unwrap().apply_in(&mut world, 23);
            assert_eq!(game.rts_record.game_speed, speed);
            assert_eq!(game.standalone_speed(), None);
            assert_eq!(world.standalone_speed(), Some(speed));
            assert_eq!(game.saved_physics().ticks_per_game_second, 23.0 / speed);
            assert_eq!(world.saved_physics().tick_time, game.saved_physics().tick_time);
            assert_eq!(world.saved_physics().tick_time_ms, game.saved_physics().tick_time_ms);
        }
        assert!(host.world.is_empty());
    }

    #[test]
    fn collision_commands_replay_in_order_without_a_game_world() {
        let sim_world = &mut crate::World::new();
        let mut live = Script::default();
        let mut replay = crate::World::new();
        let untouched = crate::World::new();
        let kind = t::TOGGLE_COLLISION_DETECTION;
        for (unit, mode, expected) in [
            (1_i32, 0_i32, (2000, 15)),
            (3, -1, (3, 15)),
            (0, -1, (3, 0)),
            (-1, -2, (3, 1)),
            (4, 1, (3, 1)),
            (8, -1, (8, 1)),
        ] {
            let mut bytes = record(kind, &[(1, &unit.to_le_bytes()), (2, &mode.to_le_bytes())]);
            run(&mut live, kind, &mut bytes, &[], sim_world);
            let settings = live.owner.0.lock().unwrap().collision_settings;
            assert_eq!((settings.unit(), settings.flags()), expected);
            assert!(Record::new(kind, &mut bytes).apply_local(&mut replay, None));
            assert_eq!(replay.collision_settings, settings);
            assert_eq!(untouched.collision_settings, Default::default());
        }
        assert!(live.world.is_empty());
        replay.clear();
        assert_eq!(replay.collision_settings, untouched.collision_settings);
    }

    #[test]
    fn a_formation_order_without_a_player_changes_no_group() {
        let mut world = crate::World::new();
        let group = world.groups_mut().alloc(crate::world::Group::default());
        install_selection(&mut world, Some(group));
        let player = accepted::sender(&world, 3).unwrap().handle();
        let kind = t::CHANGE_FORMATION;
        let mut bytes = record(kind, &[(1, &5_i32.to_le_bytes()), (2, &[1])]);
        let order = Record::new(kind, &mut bytes);
        assert!(order.apply_local(&mut world, None));
        assert!(world.groups().get(group).unwrap().formation.is_none());
        assert!(order.apply_local(&mut world, Some(player)));
        let formation = world.groups().get(group).unwrap().formation;
        assert!(formation.is_some());
        assert!(order.apply_local(&mut world, None));
        assert_eq!(world.groups().get(group).unwrap().formation, formation);
    }

    #[test]
    fn every_record_type_runs_on_an_empty_world() {
        let sim_world = &mut crate::World::new();
        for t in 0x41..=0xfdu8 {
            if crate::netmsg::records::netmsg_record_class(t) == u32::MAX {
                continue;
            }
            let mut h = Script::default();
            let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
            run(&mut h, t, &mut r, &[], sim_world);
        }
    }

    #[test]
    fn build_gate_uses_the_record_player_and_truncates_tile_coordinates() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default().on(Question::Sender, 0x50);
        let point = [7.9_f32.to_le_bytes(), (-2.75_f32).to_le_bytes()].concat();
        let mut r = record(
            t::BUILD_GATE,
            &[(1, &point), (2, &91_i32.to_le_bytes()), (3, &4_i32.to_le_bytes()), (4, &2_i32.to_le_bytes())],
        );
        run(&mut h, t::BUILD_GATE, &mut r, &[], sim_world);
        assert!(h.reads.is_empty());
        assert_eq!(
            h.orders,
            [(
                0,
                None,
                Order::BuildGate(GateOrder {
                    tile: [7, -2],
                    technology: TechnologyId::new(91),
                    direction: 4,
                    player: PlayerId::new(2)
                })
            )]
        );
    }

    #[test]
    fn the_orders_go_to_the_units_lane_with_the_members() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default().on(Question::Sender, 0x50).on(Question::Group, SELECTED);
        let x = 3.5f32.to_le_bytes();
        let y = (-2.25f32).to_le_bytes();
        let mut r = record(t::PATH_TO, &[(1, &1.0f32.to_le_bytes()), (2, &x), (3, &y), (4, &[1]), (7, &[1])]);
        run(&mut h, t::PATH_TO, &mut r, &[], sim_world);
        let path = Order::PathTo {
            x: 3.5,
            y: -2.25,
            facing: 1.0,
            forced: true,
            rotating: false,
            queued: false,
            group_movement: true,
        };
        assert_eq!(h.orders[0], (0x50, selected(), path));
        // the moved point back in the record
        let m = Record::new(t::PATH_TO, &mut r);
        assert_eq!((m.f32(2), m.f32(3)), (4.5, -3.25));
        // the cheat's unit: the sender alone, the class made kept
        let mut h = Script::default().on(Question::Sender, 0x50);
        let mut r = record(t::HACK_A_NEW_UNIT, &[(1, &9i32.to_le_bytes()), (3, &[2])]);
        run(&mut h, t::HACK_A_NEW_UNIT, &mut r, &[], sim_world);
        assert_eq!(h.orders[0].1, None);
        assert_eq!(Record::new(t::HACK_A_NEW_UNIT, &mut r).i32(1), 77);
        assert!(!h.reads.contains(&Question::Group));
        // the build: the tile through (long)
        let mut h = Script::default();
        let mut p = [0u8; 8];
        p[..4].copy_from_slice(&7.9f32.to_le_bytes());
        p[4..].copy_from_slice(&(-0.5f32).to_le_bytes());
        let mut r = record(t::BUILD_UNIT, &[(1, &p), (2, &5i32.to_le_bytes()), (3, &[2])]);
        run(&mut h, t::BUILD_UNIT, &mut r, &[], sim_world);
        assert_eq!(h.orders[0].2, Order::BuildUnit { technology: TechnologyId::new(5), x: 7, y: 0, queued: true });
    }

    #[test]
    fn decoding_preserves_the_record_and_network_routing_is_separate() {
        let sim_world = &mut crate::World::new();
        let point = |x: f32, y: f32| {
            let mut bytes = [0; 8];
            bytes[..4].copy_from_slice(&x.to_le_bytes());
            bytes[4..].copy_from_slice(&y.to_le_bytes());
            bytes
        };
        let mut wall = record(
            t::BUILD_WALL,
            &[(1, &point(2.5, -3.0)), (2, &point(4.0, 9.25)), (3, &7i32.to_le_bytes()), (4, &2i32.to_le_bytes())],
        );
        let build = Order::BuildWall { technology: TechnologyId::new(7), start: (2.5, -3.0), end: (4.0, 9.25) };
        assert_eq!(decode_order(&Record::new(t::BUILD_WALL, &mut wall), t::BUILD_WALL), Some(build));
        let mut host = Script::default().on(Question::ByIndex, 0x40).on(Question::Group, SELECTED);
        run(&mut host, t::BUILD_WALL, &mut wall, &[], sim_world);
        assert_eq!(host.reads, [Question::ByIndex, Question::Group]);
        assert_eq!(host.orders, [(0x40, selected(), build)]);

        let mut rally = record(
            t::SET_RALLY_GOAL,
            &[(1, &point(5.0, 7.0)), (2, &(-1i32).to_le_bytes()), (3, &11i32.to_le_bytes()), (4, &[2])],
        );
        let mut host = Script::default().on(Question::Sender, 0x50);
        run(&mut host, t::SET_RALLY_GOAL, &mut rally, &[], sim_world);
        assert_eq!(host.reads, [Question::Sender]);
        assert_eq!(
            host.orders,
            [(
                0x50,
                None,
                Order::SetRallyGoal { building: SavedUnitId::new(11), x: 5.0, y: 7.0, target: None, queued: true }
            )]
        );

        let mut hack = record(t::HACK_A_NEW_UNIT, &[(1, &9i32.to_le_bytes()), (2, &point(1.0, 2.5)), (3, &[5])]);
        let original = hack;
        let command = Order::HackNewUnit { unit_type: Some(ClassId::new(9)), x: 1.0, y: 2.5, player: PlayerId::new(5) };
        assert_eq!(decode_order(&Record::new(t::HACK_A_NEW_UNIT, &mut hack), t::HACK_A_NEW_UNIT), Some(command));
        assert_eq!(hack, original);
        let mut host = Script::default().on(Question::Sender, 0x70);
        run(&mut host, t::HACK_A_NEW_UNIT, &mut hack, &[], sim_world);
        assert_eq!(host.reads, [Question::Sender]);
        assert_eq!(host.orders, [(0x70, None, command)]);
        assert_eq!(Record::new(t::HACK_A_NEW_UNIT, &mut hack).i32(1), 77);
        assert_eq!(decode_order(&Record::new(t::DISBAND, &mut []), t::DISBAND), None);
    }

    /// The number comes from another machine.
    #[test]
    fn a_number_that_names_no_player_is_read_as_none() {
        let route = |number: i32| {
            let mut wall = record(t::BUILD_WALL, &[(4, &number.to_le_bytes())]);
            let m = Record::new(t::BUILD_WALL, &mut wall);
            decode_order(&m, t::BUILD_WALL).unwrap().route(&m)
        };
        for number in [0u8, 1, 16] {
            assert_eq!(route(number.into()), OrderRoute::NamedGroup(PlayerId::new(number)));
        }
        for number in [-1, 17, 255, 256, i32::MAX, i32::MIN] {
            assert_eq!(route(number), OrderRoute::NamedGroup(None), "player {number}");
        }
    }

    #[test]
    fn only_minus_one_names_no_unit() {
        let order = |number: i32| {
            let mut patrol = record(t::PATROL, &[(1, &number.to_le_bytes())]);
            decode_order(&Record::new(t::PATROL, &mut patrol), t::PATROL)
        };
        assert_eq!(order(-1), Some(Order::Patrol { target: None }));
        for number in [0, 0x0100_0002, -2, i32::MIN] {
            assert_eq!(order(number), Some(Order::Patrol { target: Some(SavedUnitId::new(number as u32)) }));
        }
    }

    #[test]
    fn the_long_cast() {
        assert_eq!(i32(7.9), 7);
        assert_eq!(i32(-7.9), -7);
        assert_eq!(i32(f32::NAN), if cfg!(windows) { i32::MIN as i64 } else { i64::MIN });
        assert_eq!(i32(3e9), if cfg!(windows) { i32::MIN as i64 } else { 3_000_000_000 });
    }

    #[test]
    fn the_load_percent_keeps_its_cap() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default();
        let mut r = record(t::LOAD_PERCENT, &[(1, &4i32.to_le_bytes()), (2, &250u32.to_le_bytes())]);
        run(&mut h, t::LOAD_PERCENT, &mut r, &[], sim_world);
        assert_eq!(Record::new(t::LOAD_PERCENT, &mut r).u32(2), 100);
        assert_eq!(h.world, [WorldCommand::LoadPercent { player: 4, percent: 100 }]);
    }

    #[test]
    fn tribute_transfers_follow_the_ledger_order_and_chat_uses_the_display_order() {
        let sim_world = &mut crate::World::new();
        let (h, from) = market(300, 100);
        let to = h.simulation_owner().update(|world| {
            let mut p = Box::new(crate::world::Player::new());
            let handle = world.name_player(&mut p);
            world.set_player(crate::ids::PlayerId::new(1).unwrap(), p);
            handle
        });
        let mut h = h
            .on(Question::Sender, from.raw_u64() as i64)
            .on(Question::ByIndex, to.raw_u64() as i64)
            .on(Question::Current, to.raw_u64() as i64);
        h.simulation_owner().update(|world| {
            world.player_by_handle_mut(from).unwrap().fields.tribute_held = [21, 35, 44, 52, 63];
        });
        let mut r = record(
            t::PAY_TRIBUTE,
            &[
                (1, &21u32.to_le_bytes()),
                (2, &52u32.to_le_bytes()),
                (3, &63u32.to_le_bytes()),
                (4, &44u32.to_le_bytes()),
                (5, &35u32.to_le_bytes()),
                (6, &[2]),
            ],
        );
        let AcceptedEdit::Player(PlayerEdit::Record(edit)) =
            execute(&mut h, t::PAY_TRIBUTE, 3, &mut r, &[], sim_world).unwrap()
        else {
            panic!("player edit")
        };
        let notice = h.simulation_owner().update(|world| edit.apply_in(world)).unwrap();
        assert!(!h.reads.contains(&Question::Current));
        assert!(h.world.is_empty());
        notice.deliver(&mut h, sim_world);
        let amounts = [0, 0, 21, 35, 44, 52, 63];
        h.simulation_owner().inspect(|world| {
            let sender = &world.player_by_handle(from).unwrap().saved;
            let receiver = &world.player_by_handle(to).unwrap().saved;
            assert_eq!((sender.resource_caps[2], sender.resource_caps[5]), (300, 100));
            assert_eq!(sender.tributes, [21, 35, 44, 52, 63, 0, 0, 0, 0, 0]);
            assert_eq!(receiver.tributes, [0, 0, 0, 0, 0, 21, 35, 44, 52, 63]);
            assert_eq!(&receiver.resource_caps[2..7], &[21, 35, 44, 52, 63]);
        });
        assert_eq!(h.decisions[0].0, DecisionKind::TributeOrder);
        assert_eq!(&h.decisions[0].1[7..], &[2, 5, 6, 4, 3]);
        assert_eq!(
            h.world,
            [WorldCommand::TributeText {
                from: Some(from),
                to_player: Some(to),
                viewer: 2,
                order: ResourceType::STOCKED.to_vec(),
                amounts
            }]
        );
    }

    fn market(food: i32, gold: i32) -> (Script, PlayerHandle) {
        let h = Script::default();
        let sender = h.simulation_owner().update(|world| {
            let mut data = ee_data::tables::SimulationData::default();
            let rate = ee_data::world_constants::EEWorldConstant::kWorldTradeRateFoodWood as usize;
            data.world_entries.resize(rate + 1, Default::default());
            data.world_entries[rate].float_value = 1.0;
            world.install_data(std::sync::Arc::new(data));
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = 3;
            player.saved.resource_caps[2] = food;
            player.saved.resource_caps[5] = gold;
            let sender = world.name_player(&mut player);
            assert!(world.set_player(crate::ids::PlayerId::new(2).unwrap(), player).is_none());
            sender
        });
        (h, sender)
    }

    /// Speeds from 0.5 to 2.5.
    fn speed_table() -> std::sync::Arc<ee_data::tables::SimulationData> {
        let mut data = ee_data::tables::SimulationData::default();
        let row = ee_data::world_constants::EEWorldConstant::kWorldGameSpeedRange as usize;
        data.world_entries.resize(row + 1, Default::default());
        (data.world_entries[row].float_value, data.world_entries[row].float_value2) = (0.5, 2.5);
        // The rules' last speed goes before the table's end.
        let rules = &mut data.rules.game_options.speeds;
        rules.truncate(1);
        rules[0].factor = ee_data::rules::RuleNumber::constant(4.0);
        assert_eq!(GameSpeed::range(&data), [0.5, 4.0]);
        data.rules.game_options.speeds.clear();
        data.into()
    }

    #[test]
    fn the_game_keeps_its_speed_when_a_message_names_one_the_keys_do_not_offer() {
        // (the game's speed, the message's, the one that holds then)
        let (nan, inf) = (f32::NAN, f32::INFINITY);
        let far = [nan, inf, -inf, 0.0, -0.0, -1.0, 1e-30, 0.4, 2.6, 1e30].map(|v| (1.5, v, 1.5));
        // a scenario may have set a speed outside the range: a step back towards it is offered
        let near = [(1.5, 0.5, 0.5), (1.5, 2.5, 2.5), (4.0, 3.5, 3.5), (4.0, 4.5, 4.0), (0.25, 0.75, 0.75)];
        for (current, speed, kept) in far.into_iter().chain(near) {
            let mut game = crate::World::new();
            game.install_data(speed_table());
            game.rts_record.game_speed = current;
            game.set_physics_rate(20, current);
            let receiver = game.shared.clone();
            GameSpeed(speed).apply_live(&mut game, &receiver, 20);
            assert_eq!(game.rts_record.game_speed, kept, "{speed} at {current}");
            assert_eq!(game.saved_physics().ticks_per_game_second, 20.0 / kept, "{speed} at {current}");
            let mut replay = crate::World::new();
            replay.install_data(speed_table());
            replay.set_standalone_rate(20, current);
            GameSpeed(speed).apply_in(&mut replay, 20);
            assert_eq!(replay.standalone_speed(), Some(kept), "{speed} at {current}");
            assert_eq!(replay.saved_physics().tick_time_ms, game.saved_physics().tick_time_ms);
        }
    }

    #[test]
    fn an_aircraft_is_not_sent_far_beside_the_map() {
        let sim_world = &mut crate::World::new();
        for (v, sent) in [(i32::MIN, 0), (-0x4001, 0), (0x4001, 0), (i32::MAX, 0), (-1, 1), (900, 1)] {
            for field in [1, 2] {
                let mut host = Script::default()
                    .on(Question::FindUnit, 0x70)
                    .on(Question::Unit(UnitField::Complex), 0x70)
                    .on(Question::Unit(UnitField::Category), (EEUnitCategory::kUnitCategoryAirplane as u32).into());
                let mut r = record(t::SCRAMBLE_AIRCRAFT, &[(field, &v.to_le_bytes())]);
                run(&mut host, t::SCRAMBLE_AIRCRAFT, &mut r, &[], sim_world);
                assert_eq!(host.commands.len(), sent, "field {field}, tile {v}");
            }
        }
    }

    #[test]
    fn an_order_far_beside_the_map_is_skipped() {
        let sim_world = &mut crate::World::new();
        let point = |x: f32, y: f32| [x.to_le_bytes(), y.to_le_bytes()].concat();
        let far = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e9, -1e30];
        let orders = |kind, fields: &[(u32, &[u8])], sim_world: &mut crate::World| {
            let mut host = Script::default().on(Question::Sender, 0x50).on(Question::ByIndex, 0x40);
            run(&mut host, kind, &mut record(kind, fields), &[], sim_world);
            host.orders.len()
        };
        for (v, sent) in far.map(|v| (v, 0)).into_iter().chain([(-3.5, 1), (900.0, 1)]) {
            for at in [point(v, 5.0), point(5.0, v)] {
                assert_eq!(orders(t::SET_RALLY_GOAL, &[(1, &at)], sim_world), sent, "rally point {v}");
                assert_eq!(orders(t::SET_AIRPORT_COMMAND, &[(1, &at)], sim_world), sent, "airport {v}");
                assert_eq!(orders(t::BUILD_UNIT, &[(1, &at)], sim_world), sent, "{v}");
                for wall in [[&at, &point(1.0, 1.0)], [&point(1.0, 1.0), &at]] {
                    let fields: [(u32, &[u8]); 2] = [(1, wall[0]), (2, wall[1])];
                    assert_eq!(orders(t::BUILD_WALL, &fields, sim_world), sent, "wall {v}");
                }
            }
            for fields in [[v, 5.0], [5.0, v]].map(|at| at.map(f32::to_le_bytes)) {
                assert_eq!(orders(t::ATTACK_GROUND, &[(1, &fields[0]), (2, &fields[1])], sim_world), sent, "{v}");
                assert_eq!(orders(t::PATH_TO, &[(2, &fields[0]), (3, &fields[1])], sim_world), sent, "path {v}");
            }
        }
        for (facing, sent) in far.map(|v| (v, 0)).into_iter().chain([(-3.2, 1), (6.3, 1)]) {
            assert_eq!(orders(t::PATH_TO, &[(1, &facing.to_le_bytes())], sim_world), sent, "facing {facing}");
        }
        for (v, sent) in [(i32::MIN, 0), (i32::MAX, 0), (-1, 1), (900, 1)] {
            for (kind, field) in [(t::UNLOAD_TRANSPORT, 2), (t::UNLOAD_TRANSPORT, 3), (t::CAST_CALAMITY, 3)] {
                assert_eq!(orders(kind, &[(field, &v.to_le_bytes())], sim_world), sent, "message {kind:#x}, tile {v}");
            }
        }
    }

    #[test]
    fn the_market_trades_only_the_store_s_resources() {
        let sim_world = &mut crate::World::new();
        let (mut h, sender) = market(250, 400);
        let store = |h: &Script| {
            h.simulation_owner().inspect(|world| {
                let s = &world.player_by_handle(sender).unwrap().saved;
                (s.resource_caps, s.resource_trade)
            })
        };
        let before = store(&h);
        for resource in [i32::MIN, -1, 0, 1, 7, i32::MAX] {
            for sell in [0, 1] {
                let mut r = record(t::EXCHANGE_RESOURCES, &[(1, &[sell]), (2, &resource.to_le_bytes()), (3, &[1])]);
                run(&mut h, t::EXCHANGE_RESOURCES, &mut r, &[], sim_world);
                assert_eq!(store(&h), before, "resource {resource}, sell {sell}");
            }
        }
    }

    #[test]
    fn five_sales_reprice_each_lot_and_capture_empty_attempts() {
        let sim_world = &mut crate::World::new();
        let (mut h, sender) = market(250, 0);
        let recording = h.simulation_owner().inspect(|world| world.shared.recording.clone());
        let mut r = record(t::EXCHANGE_RESOURCES, &[(1, &[1]), (2, &2i32.to_le_bytes()), (3, &[1])]);
        let bytes = crate::app::capture::tests::recorded_on("market", recording, |_| {
            run(&mut h, t::EXCHANGE_RESOURCES, &mut r, &[], sim_world)
        });
        let expected = [
            [1, 99, 250, 1, 100, 99],
            [1, 98, 150, 1, 100, 98],
            [1, 98, 50, 1, 50, 49],
            [1, 97, 0, 0, 0, 0],
            [1, 97, 0, 0, 0, 0],
        ]
        .into_iter()
        .flat_map(|row| {
            let payload = crate::netmsg::decisions::payload(DecisionKind::ExchangeStep, &row);
            crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload)
        })
        .collect::<Vec<_>>();
        assert_eq!(bytes, expected);
        h.simulation_owner().inspect(|world| {
            let s = &world.player_by_handle(sender).unwrap().saved;
            assert_eq!((s.resource_caps[2], s.resource_caps[5], s.resource_trade[0]), (0, 246, -250));
        });
    }

    /// Player 2 sends as slot 3.
    #[test]
    fn a_player_changes_only_the_own_store() {
        let mut world = crate::World::new();
        for (index, slot) in [(1, 0xfe), (2, 3)] {
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = slot;
            player.saved.resource_caps[2] = 300;
            assert!(world.set_player(crate::ids::PlayerId::new(index).unwrap(), player).is_none());
        }
        let stores = |world: &crate::World| {
            [1, 2].map(|i| world.player(crate::ids::PlayerId::new(i).unwrap()).unwrap().saved.resource_caps[2])
        };
        let orders = [
            (1i32, 1, [300, 300]),
            (1, 0, [300, 300]),
            (2, 0, [300, 100]),
            (2, 1, [300, 300]),
            // nothing is held any more
            (2, 1, [300, 300]),
        ];
        for (index, add, left) in orders {
            let fields: [(u32, &[u8]); 4] =
                [(1, &200u32.to_le_bytes()), (2, &index.to_le_bytes()), (3, &2i32.to_le_bytes()), (4, &[add])];
            let mut r = record(t::ADD_REMOVE_RESOURCES, &fields);
            AcceptedCommand::decode(3, t::ADD_REMOVE_RESOURCES, &mut r).unwrap().apply_in(&mut world);
            assert_eq!(stores(&world), left, "player {index}, add {add}");
        }
        for resource in [i32::MIN, -1, 0, 1, 7, i32::MAX] {
            for add in [0, 1] {
                let fields: [(u32, &[u8]); 4] =
                    [(1, &1u32.to_le_bytes()), (2, &2i32.to_le_bytes()), (3, &resource.to_le_bytes()), (4, &[add])];
                let mut r = record(t::ADD_REMOVE_RESOURCES, &fields);
                AcceptedCommand::decode(3, t::ADD_REMOVE_RESOURCES, &mut r).unwrap().apply_in(&mut world);
                assert_eq!(stores(&world), [300, 300], "resource {resource}, add {add}");
            }
        }
    }

    /// A form with a fee of 0.4: 100 food (140 with the fee) taken for a tribute, one of 60 paid, the rest given back.
    #[test]
    fn a_tribute_pays_and_gives_back_only_what_its_form_holds() {
        let mut world = crate::World::new();
        let [from, to] = [(1, 3), (2, 4)].map(|(index, slot)| {
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = slot;
            player.fields.tribute_fee = 0.4;
            player.saved.resource_caps[2] = 300;
            let handle = world.name_player(&mut player);
            assert!(world.set_player(crate::ids::PlayerId::new(index).unwrap(), player).is_none());
            handle
        });
        let food = |world: &crate::World| [from, to].map(|p| world.player_by_handle(p).unwrap().saved.resource_caps[2]);
        fn stock(world: &mut crate::World, resource: ResourceType, amount: u32, add: u8) {
            let fields: [(u32, &[u8]); 4] =
                [(1, &amount.to_le_bytes()), (2, &1i32.to_le_bytes()), (3, &resource.raw().to_le_bytes()), (4, &[add])];
            let mut r = record(t::ADD_REMOVE_RESOURCES, &fields);
            AcceptedCommand::decode(3, t::ADD_REMOVE_RESOURCES, &mut r).unwrap().apply_in(world);
        }
        let pay = |world: &mut crate::World, amount: u32| {
            let amounts = [0, 0, amount, 0, 0, 0, 0];
            let order =
                PlayerOrder::Tribute { from: Some(from), to: Some(to), amounts, order: vec![ResourceType::FOOD] };
            let mut r = record(t::PAY_TRIBUTE, &[]);
            order.apply_in(world, &Record::new(t::PAY_TRIBUTE, &mut r)).is_some()
        };
        // nothing is held yet: neither paid nor given back; more than there is: not taken
        assert!(!pay(&mut world, 100));
        stock(&mut world, ResourceType::FOOD, 100, 1);
        stock(&mut world, ResourceType::FOOD, 301, 0);
        stock(&mut world, ResourceType::FOOD, 301, 1);
        assert_eq!(food(&world), [300, 300]);
        stock(&mut world, ResourceType::FOOD, 140, 0);
        assert!(pay(&mut world, 60));
        assert_eq!(food(&world), [160, 360]);
        stock(&mut world, ResourceType::FOOD, 140, 1);
        assert_eq!(food(&world), [216, 360]);
        assert!(!pay(&mut world, 1));
        // more than the form holds: what it holds is paid
        stock(&mut world, ResourceType::FOOD, 50, 0);
        assert!(pay(&mut world, u32::MAX));
        assert_eq!(food(&world), [166, 410]);
    }

    #[test]
    fn the_whole_map_is_shown_only_with_cheats() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
        let mut world = crate::World::new();
        let mut header = FakeWorld::default();
        let mut player = Box::new(Player::new());
        (player.rts.player_id, player.rts.slot, player.rts.sees_all) = (1, 3, false);
        header.rts.players[1] = Some(world.name_player(&mut player));
        let player = world.register_unplaced_player(player);
        header.rts.num_players = 2;
        for (cheats, sees_all) in [(false, false), (true, true)] {
            header.fields.cheats_enabled = cheats;
            GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
            let mut r = record(t::MAKE_WORLD_VISIBLE, &[]);
            AcceptedCommand::decode(3, t::MAKE_WORLD_VISIBLE, &mut r).unwrap().apply_in(&mut world);
            assert_eq!(world.player_by_handle(player).unwrap().rts.sees_all, sees_all);
        }
    }

    #[test]
    fn single_purchase_buys_one_lot_and_tallies_food() {
        let sim_world = &mut crate::World::new();
        let (mut h, sender) = market(0, 250);
        let mut r = record(t::EXCHANGE_RESOURCES, &[(2, &2i32.to_le_bytes())]);
        run(&mut h, t::EXCHANGE_RESOURCES, &mut r, &[], sim_world);
        h.simulation_owner().inspect(|world| {
            let s = &world.player_by_handle(sender).unwrap().saved;
            assert_eq!((s.resource_caps[2], s.resource_caps[5], s.resource_trade[0]), (100, 149, 100));
        });
    }

    #[test]
    fn a_take_is_tested_and_recorded() {
        let sim_world = &mut crate::World::new();
        let (mut h, player) = market(300, 0);
        let recording = h.simulation_owner().inspect(|world| world.shared.recording.clone());
        let mut r = record(
            t::ADD_REMOVE_RESOURCES,
            &[(1, &200u32.to_le_bytes()), (2, &2i32.to_le_bytes()), (3, &2i32.to_le_bytes())],
        );
        let bytes = crate::app::capture::tests::recorded_on("stock", recording, |_| {
            run(&mut h, t::ADD_REMOVE_RESOURCES, &mut r, &[], sim_world);
            run(&mut h, t::ADD_REMOVE_RESOURCES, &mut r, &[], sim_world);
        });
        let expected = [[0, 200, 300, 2], [0, 200, 100, 0]]
            .into_iter()
            .flat_map(|row| {
                let payload = crate::netmsg::decisions::payload(DecisionKind::AddRemove, &row);
                crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload)
            })
            .collect::<Vec<_>>();
        assert_eq!(bytes, expected);
        h.simulation_owner().inspect(|world| {
            assert_eq!(world.player_by_handle(player).unwrap().saved.resource_caps[2], 100);
        });
    }

    fn selected_pair() -> Script {
        Script::default()
            .on(Question::Sender, 0x50)
            .on(Question::Group, SELECTED)
            .on(Question::Count, 2)
            .on(Question::At(0), 0x11)
            .on(Question::At(1), 0x22)
            .on(Question::Unit(UnitField::HitPoints), 1)
    }

    #[test]
    fn cheat_frame_decodes_without_invoking_a_player_callback() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default();
        let kind = t::CHEAT_CODE;
        let mut bytes = record(kind, &[(1, &12i32.to_le_bytes()), (2, &4i32.to_le_bytes())]);
        let Some(AcceptedEdit::Cheat(command)) = execute(&mut host, kind, 7, &mut bytes, &[], sim_world) else {
            panic!("expected cheat code")
        };
        assert_eq!((command.slot, command.code, command.parameter), (7, 12, 4));
        assert!(host.player_commands.is_empty());
    }

    #[test]
    fn increment_epic_researches_the_senders_next_epoch_and_stops_at_the_end() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default();
        let mut record = record(t::INCREMENT_EPIC, &[]);
        let Some(AcceptedEdit::Player(PlayerEdit::Epoch(order))) =
            execute(&mut host, t::INCREMENT_EPIC, 7, &mut record, &[], sim_world)
        else {
            panic!("expected increment epic")
        };
        let owner = host.simulation_owner();
        let (tree, next) = owner.update(|world| {
            let store = world.tech_mut();
            let tree = store.new_tree();
            for index in 0..3 {
                let node = store.prepare_epoch(tree, index);
                store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(index as i32);
            }
            store.finish_database(tree, 3);
            let fields = store.tree_fields_mut(tree);
            fields.current_epoch = 0;
            fields.end_epoch = 1;
            let next = fields.epochs()[1];
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = 7;
            player.objects.technologies = Some(tree);
            world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
            (tree, next)
        });
        let advance = |order: AcceptedEpoch| {
            if let Some(epoch) = owner.inspect(|world| order.prepare(world)) {
                owner.update(|sim_world| epoch.finish(owner, sim_world));
            }
        };
        advance(AcceptedEpoch { slot: 6 });
        assert_eq!(owner.inspect(|world| world.tech().tree_fields(tree).current_epoch), 0);
        advance(order);
        assert!(owner.inspect(|world| world.tech().fields(next).is_researched));
        advance(AcceptedEpoch { slot: 7 });
        assert_eq!(owner.inspect(|world| world.tech().tree_fields(tree).current_epoch), 1);
    }

    #[test]
    fn kill_first_does_not_search_past_a_protected_unit() {
        let sim_world = &mut crate::World::new();
        let mut h = selected_pair();
        h.deletable.push(UnitHandle::fixture(0x22));
        run(&mut h, t::KILL_UNIT, &mut record(t::KILL_UNIT, &[(1, &[0])]), &[], sim_world);
        assert!(h.killed.is_empty());
        assert_eq!(h.inspections, 1);
        run(&mut h, t::KILL_UNIT, &mut record(t::KILL_UNIT, &[(1, &[1])]), &[], sim_world);
        assert_eq!(h.killed, [Some(UnitHandle::fixture(0x22))]);
        assert!(h.refunds.is_empty());
    }

    #[test]
    fn refund_is_quoted_after_permission_and_paid_before_the_kill() {
        let sim_world = &mut crate::World::new();
        let mut h =
            selected_pair().on(Question::Unit(UnitField::Complex), 0x11).on(Question::Unit(UnitField::PaidFor), 1);
        h.quote = Some(DeleteRefund {
            player: PlayerHandle::fixture(0x55),
            node: crate::ids::TechNodeId::from_raw(1 << 32).unwrap(),
            factor: 0.5,
        });
        let expected = h.quote.unwrap();
        let mut kill = record(t::KILL_UNIT, &[(1, &[0])]);
        run(&mut h, t::KILL_UNIT, &mut kill, &[], sim_world);
        assert!(h.quote.is_some());
        h.deletable.push(UnitHandle::fixture(0x11));
        run(&mut h, t::KILL_UNIT, &mut kill, &[], sim_world);
        assert_eq!(h.refunds, [(expected, 0)]);
        assert_eq!(h.killed, [Some(UnitHandle::fixture(0x11))]);
        assert_eq!(h.inspections, 2);
    }

    #[test]
    fn improvement_resolves_the_published_bucket_but_charges_the_current_unit_owner() {
        let sim_world = &mut crate::World::new();
        use crate::world::{Player, Unit, WorldView};
        let mut world = crate::World::new();
        let id = 0x0100_0007u32;
        let slot = crate::ids::PlayerId::new(2).unwrap();
        world.set_player(slot, Box::new(Player::new()));
        let buyer = world.player_key(slot);
        let class_id = crate::ids::ClassId::new(3);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.unit_type = 55;
        world.unit_classes_mut().insert(class_id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.rts.unit_id = id;
        unit.rts.player = Some(slot);
        unit.unit.hit_points = 1;
        unit.unit.unit_class = Some(class_id);
        let (key, handle) = world.units_mut().insert(unit, false);
        let mut staged = Box::new(Player::new());
        staged.buckets[7].first = Some(handle);
        staged.buckets[7].count = 1;
        let source = world.register_unplaced_player(staged);
        let mut header = crate::world::view_tests::FakeWorld::default();
        header.rts.num_players = 3;
        header.rts.players[1] = Some(source);
        header.rts.players[2] = buyer;
        header.fields.current_player = 2;
        crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut bytes = record(t::IMPROVE_UNIT, &[(1, &id.to_le_bytes()), (2, &4i32.to_le_bytes())]);
        let mut h = Script::default();
        let Some(AcceptedEdit::Player(PlayerEdit::Improve(input))) =
            execute(&mut h, t::IMPROVE_UNIT, 7, &mut bytes, &[], sim_world)
        else {
            panic!("expected an accepted improvement");
        };
        assert_eq!(h.inspections, 0);
        assert_eq!(
            input.resolve(&world),
            Some(Improvement {
                buyer,
                ty: crate::ids::ClassId::new(55),
                kind: Some(crate::game_ids::EEImprovementKind::kImprovementLaserArmor),
                local: true
            })
        );
        world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
        assert_eq!(input.resolve(&world), None);
    }

    #[test]
    fn deletion_resumes_at_the_next_live_slot_but_keeps_the_initial_count() {
        let sim_world = &mut crate::World::new();
        let mut h = selected_pair();
        h.deletable.extend([0x11, 0x22, 0x33, 0x44].map(UnitHandle::fixture));
        h.after_kill.extend([(Question::Count, 3), (Question::At(1), 0x33), (Question::At(2), 0x44)]);
        run(&mut h, t::KILL_UNIT, &mut record(t::KILL_UNIT, &[(1, &[1])]), &[], sim_world);
        assert_eq!(h.killed, [0x11, 0x33].map(UnitHandle::from_u64));
        assert_eq!(h.inspections, 2);
    }

    #[test]
    fn selection_keeps_its_length_but_resolves_the_next_member_after_a_kill() {
        let mut h = selected_pair();
        h.deletable.extend([0x11, 0x33].map(UnitHandle::fixture));
        let mut bytes = record(t::KILL_UNIT, &[(1, &[1])]);
        let record = Record::new(t::KILL_UNIT, &mut bytes);
        let (mut orders, first) = SelectedOrders::start(
            &mut h,
            SelectedInput::decode(&record).unwrap(),
            (Some(PlayerHandle::fixture(0x50)), selected()),
            PlacementMap::Published,
        )
        .unwrap();
        assert!(matches!(first, Some(SelectedAction::Delete(unit, None)) if unit.raw() == 0x11));
        h.answers.extend([(Question::Count, 3), (Question::At(1), 0x33), (Question::At(2), 0x44)]);
        assert!(matches!(orders.next(&mut h), Some(SelectedAction::Delete(unit, None)) if unit.raw() == 0x33));
        assert!(!orders.pending());
        assert!(orders.next(&mut h).is_none());
    }

    #[test]
    fn standalone_civilization_expiry_skips_gaia_and_the_local_seat() {
        let mut world = crate::World::new();
        let seats = [0, 1, 2].map(|slot| {
            let id = crate::ids::PlayerId::new(slot).unwrap();
            world.set_player(id, Box::default());
            world.player_key(id)
        });
        lock_other_civilizations(&mut world, seats[1]);
        assert_eq!(seats.map(|p| world.player_by_handle(p).unwrap().saved.civilization_locked), [false, false, true]);
    }

    #[test]
    fn civilization_expiry_observes_admission_and_the_post_notice_roster() {
        let sim_world = &mut crate::World::new();
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
        let kind = t::CIV_TIMER_EXPIRED;
        for excluded in [PlayerField::CivChosen, PlayerField::Observer] {
            let mut h = Script::default().on(Question::Player(excluded), 1);
            let mut r = record(kind, &[(1, &[0])]);
            assert!(execute(&mut h, kind, 0, &mut r, &[], sim_world).is_none());
            assert!(h.world.is_empty() && h.sounds.is_empty());
        }
        let mut h = Script::default();
        let mut warning = record(kind, &[(1, &[1])]);
        assert!(execute(&mut h, kind, 0, &mut warning, &[], sim_world).is_none());
        assert_eq!(h.sounds, [MessageSound::ClockTick]);
        assert!(h.world.is_empty());
        let mut world = crate::World::new();
        let mut header = FakeWorld::default();
        let players = [0, 1, 2, 3].map(|slot| {
            let mut p = Box::new(Player::new());
            p.rts.player_id = slot;
            header.rts.players[slot as usize] = Some(world.name_player(&mut p));
            world.register_unplaced_player(p)
        });
        h.answers.push((Question::Current, players[1].raw_u64() as i64));
        let mut r = record(kind, &[(1, &[0])]);
        let Some(AcceptedEdit::Player(PlayerEdit::Record(edit))) = execute(&mut h, kind, 0, &mut r, &[], sim_world)
        else {
            panic!("expected civilization expiry");
        };
        assert_eq!(h.world, [WorldCommand::TimerExpired]);
        header.rts.num_players = 3;
        header.fields.current_player = 2;
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert!(edit.apply_in(&mut world).is_none());
        assert_eq!(
            players.map(|p| world.player_by_handle(p).unwrap().saved.civilization_locked),
            [false, true, false, false]
        );
    }

    #[test]
    fn queued_player_changes_resolve_the_slot_at_execution_and_ignore_missing_seats() {
        let mut world = crate::World::new();
        let [a, b] = [1, 2].map(|index| {
            let id = crate::ids::PlayerId::new(index).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = index;
            player.rts.sees_all = false;
            world.set_player(id, player);
            id
        });
        let decode = |slot, kind| AcceptedCommand::decode(slot, kind, &mut record(kind, &[])).unwrap();
        let shift = decode(1, t::ENTER_SHIFT_MODE);
        let visibility = decode(1, t::MAKE_WORLD_VISIBLE);
        let report = AcceptedCommand::decode(
            1,
            t::REPORT_STATISTICS,
            &mut record(t::REPORT_STATISTICS, &[(1, &9i32.to_le_bytes()), (2, &8i32.to_le_bytes())]),
        )
        .unwrap();
        world.player_mut(a).unwrap().rts.slot = 5;
        world.player_mut(b).unwrap().rts.slot = 1;
        shift.apply_in(&mut world);
        visibility.apply_in(&mut world);
        report.apply_in(&mut world);
        decode(2, t::EXIT_SHIFT_MODE).apply_in(&mut world);
        let first = world.player(a).unwrap();
        assert!(!first.fields.shift_mode && !first.rts.sees_all);
        let moved = world.player(b).unwrap();
        assert!(moved.fields.shift_mode && moved.rts.sees_all);
        assert_eq!((moved.stats_store.last(0x14), moved.stats_store.last(0x15)), (9, 8));
        decode(1, t::EXIT_SHIFT_MODE).apply_in(&mut world);
        assert!(!world.player(b).unwrap().fields.shift_mode);
    }

    #[test]
    fn player_edits_commit_before_feedback_and_jit_visits_units_first() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default();
        let sender = h.simulation_owner().update(|world| {
            let id = crate::ids::PlayerId::new(1).unwrap();
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = 3;
            player.fields.jit_manufacturing = false;
            player.rts.sees_all = false;
            player.saved.send_chat_message[2] = false;
            assert!(world.set_player(id, player).is_none());
            world.player_key(id).unwrap()
        });
        h = h
            .on(Question::Sender, sender.raw_u64() as i64)
            .on(Question::Group, SELECTED)
            .on(Question::Count, 1)
            .on(Question::At(0), 12)
            .on(Question::Unit(UnitField::Complex), 13)
            .on(Question::Unit(UnitField::HitPoints), 20);
        for kind in [t::ENTER_SHIFT_MODE, t::MAKE_WORLD_VISIBLE] {
            run(&mut h, kind, &mut record(kind, &[]), &[], sim_world);
        }
        let mut jit = record(t::JIT_MANUFACTURING, &[]);
        assert!(!h.simulation_owner().inspect(|world| world
            .player_by_handle(sender)
            .unwrap()
            .fields
            .jit_manufacturing));
        run(&mut h, t::JIT_MANUFACTURING, &mut jit, &[], sim_world);
        assert_eq!(h.commands, [(Some(UnitHandle::fixture(13)), UnitCommand::Jit)]);
        h.simulation_owner().inspect(|world| {
            let player = world.player_by_handle(sender).unwrap();
            assert!(player.fields.shift_mode && player.rts.sees_all && player.fields.jit_manufacturing);
        });
        let kind = t::EXIT_SHIFT_MODE;
        run(&mut h, kind, &mut record(kind, &[]), &[], sim_world);
        let kind = t::SELECT_CUSTOM_PLAYER_FOR_CHAT;
        run(&mut h, kind, &mut record(kind, &[(1, &2_i32.to_le_bytes()), (2, &[1])]), &[], sim_world);
        // (a number that names no player)
        for player in [-1, 17, i32::MAX] {
            run(&mut h, kind, &mut record(kind, &[(1, &player.to_le_bytes()), (2, &[1])]), &[], sim_world);
        }
        let kind = t::SELECT_PLAYER_CHAT_TYPE;
        run(&mut h, kind, &mut record(kind, &[(1, &4_i32.to_le_bytes())]), &[], sim_world);
        let kind = t::REPORT_STATISTICS;
        run(&mut h, kind, &mut record(kind, &[(1, &5_i32.to_le_bytes()), (2, &6_i32.to_le_bytes())]), &[], sim_world);
        h.simulation_owner().inspect(|world| {
            let player = world.player_by_handle(sender).unwrap();
            assert!(!player.fields.shift_mode);
            assert_eq!(player.saved.chat_type, 4);
            assert!(player.saved.send_chat_message[2]);
            assert_eq!((player.stats_store.last(0x14), player.stats_store.last(0x15)), (5, 6));
        });
        assert_eq!(
            h.player_commands,
            [
                (sender.raw_u64(), PlayerCommand::ShowShiftMode { enabled: true }),
                (sender.raw_u64(), PlayerCommand::RedrawMinimap),
                (sender.raw_u64(), PlayerCommand::UpdateJit),
                (sender.raw_u64(), PlayerCommand::ShowShiftMode { enabled: false }),
            ]
        );
    }

    fn install_selection(world: &mut crate::World, group: Option<GroupId>) {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = 3;
        player.objects.active_group = group;
        assert!(world.set_player(crate::ids::PlayerId::new(1).unwrap(), player).is_none());
    }

    #[test]
    fn accepted_gate_resolves_the_slot_and_selection_when_applied() {
        let mut bytes = record(t::LOCK_UNLOCK, &[(1, &[1])]);
        let command = AcceptedCommand::decode(3, t::LOCK_UNLOCK, &mut bytes).unwrap();
        bytes.fill(0);
        assert!(AcceptedCommand::decode(3, t::PAY_TRIBUTE, &mut bytes).is_none());
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let group = world.groups_mut().alloc(crate::world::Group { units: vec![unit], ..Default::default() });
        install_selection(&mut world, Some(group));
        command.apply_in(&mut world);
        assert!(world.units().get(id).unwrap().complex.is_locked);
        AcceptedCommand::decode(3, t::LOCK_UNLOCK, &mut bytes).unwrap().apply_in(&mut world);
        assert!(!world.units().get(id).unwrap().complex.is_locked);
    }

    #[test]
    fn rally_timers_only_extend_occupied_airport_queues_and_keep_the_first_start() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default();
        let (airport, empty) = h.simulation_owner().update(|world| {
            let id = crate::ids::ClassId::new(1);
            let mut class = crate::world::UnitClass::new();
            class.fields.unit_type = UNIT_TYPE_AIRPORT;
            world.unit_classes_mut().insert(id, class);
            let mut airport = Box::new(crate::world::Unit::new(true));
            airport.unit.unit_class = Some(id);
            world.units_mut().name(&mut airport);
            crate::units::goals::grow_unit_goal_queues(&mut airport, 2);
            let mut empty = Box::new(crate::world::Unit::new(true));
            empty.unit.unit_class = Some(id);
            world.units_mut().name(&mut empty);
            crate::units::goals::grow_unit_goal_queues(&mut empty, 2);
            airport.owned_goal_queue_mut(1).unwrap().goals.push(Some(crate::ids::GoalId::fixture(11)));
            let (a, first) = world.units_mut().insert(airport, false);
            let (b, second) = world.units_mut().insert(empty, false);
            let (_, third) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            let group = world
                .groups_mut()
                .alloc(crate::world::Group { units: [first, second, third].to_vec(), ..Default::default() });
            install_selection(world, Some(group));
            (a, b)
        });
        let kind = t::INCREMENT_RALLY_TIMER;
        for now in [17, 27] {
            h.simulation_owner().update(|world| {
                let mut saved = world.physics_snapshot(None);
                saved.game_time = now;
                world.install_legacy_physics(saved);
                world.publish_clock();
            });
            // (the airports have two queues)
            for queue in [1, 2, u8::MAX] {
                run(&mut h, kind, &mut record(kind, &[(1, &[queue])]), &[], sim_world);
            }
        }
        assert!(h.commands.is_empty());
        h.simulation_owner().inspect(|world| {
            let timer = |id, index| world.units().get(id).unwrap().owned_goal_queue(index).unwrap().timer;
            assert_eq!(timer(airport, 1), crate::units::goals::GoalTimer { start: 17, time: 120_000, started: true });
            assert!(!timer(airport, 0).started);
            assert!(!timer(empty, 1).started);
        });
    }

    #[test]
    fn network_orders_lock_the_group_but_change_only_permitted_behaviors() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default();
        let (a, b) = h.simulation_owner().update(|world| {
            let mut data = ee_data::tables::SimulationData::default();
            data.behaviors.resize(4, None);
            data.behaviors[3] = Some((0x1000, Default::default()));
            world.install_data(data.into());
            let class_id = crate::ids::ClassId::new(1);
            let mut class = crate::world::UnitClass::new();
            class.fields.can_change_behavior = true;
            world.unit_classes_mut().insert(class_id, class);
            let mut first = Box::new(crate::world::Unit::new(true));
            first.unit.unit_class = Some(class_id);
            let (a, first) = world.units_mut().insert(first, false);
            let (b, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            let group =
                world.groups_mut().alloc(crate::world::Group { units: [first, second].to_vec(), ..Default::default() });
            install_selection(world, Some(group));
            (a, b)
        });
        run(&mut h, t::LOCK_UNLOCK, &mut record(t::LOCK_UNLOCK, &[(1, &[1])]), &[], sim_world);
        let mut stance = record(t::SET_UNIT_BEHAVIOR, &[(1, &3i32.to_le_bytes())]);
        run(&mut h, t::SET_UNIT_BEHAVIOR, &mut stance, &[], sim_world);
        assert!(h.commands.is_empty());
        h.simulation_owner().inspect(|world| {
            let first = &world.units().get(a).unwrap().complex;
            let second = &world.units().get(b).unwrap().complex;
            assert!(first.is_locked && second.is_locked);
            assert_eq!(first.behavior, Some(crate::ids::BehaviorId::new(3)));
            assert!(second.behavior.is_none());
        });
    }

    #[test]
    fn pack_uses_the_senders_player_id_and_unpack_checks_room() {
        let sim_world = &mut crate::World::new();
        let mut h = selected_pair()
            .on(Question::Count, 1)
            .on(Question::Player(PlayerField::Id), 7)
            .on(Question::Unit(UnitField::PackedClass), 0x33);
        run(&mut h, t::PACK_UNPACK, &mut record(t::PACK_UNPACK, &[(1, &[1])]), &[], sim_world);
        let mut h = h.on(Question::Unit(UnitField::IsPacked), 1);
        let mut unpack = record(t::PACK_UNPACK, &[(1, &[0])]);
        run(&mut h, t::PACK_UNPACK, &mut unpack, &[], sim_world);
        assert_eq!(
            h.commands,
            [(
                Some(UnitHandle::fixture(0x11)),
                UnitCommand::Pack { class: Some(UnitClassHandle::fixture(0x33)), player_id: 7 }
            )]
        );
        let mut h = h.on(Question::CanPlace, 1);
        run(&mut h, t::PACK_UNPACK, &mut unpack, &[], sim_world);
        assert_eq!(
            h.commands[1],
            (
                Some(UnitHandle::fixture(0x11)),
                UnitCommand::Unpack {
                    class: Some(UnitClassHandle::fixture(0x33)),
                    player_id: 7,
                    owner: Some(PlayerHandle::fixture(0x50))
                }
            )
        );
    }

    #[test]
    fn accepted_stance_owns_the_wire_fields_until_the_slot_is_resolved() {
        let sim_world = &mut crate::World::new();
        let kind = t::SET_DIPLOMATIC_STANCE;
        let mut r = record(kind, &[(1, &2i32.to_le_bytes()), (2, &(-1i32).to_le_bytes())]);
        let mut h = Script::default();
        let Some(AcceptedEdit::Player(PlayerEdit::Stance(input))) = execute(&mut h, kind, 7, &mut r, &[], sim_world)
        else {
            panic!("missing accepted stance")
        };
        let mut wire = [0; crate::netmsg::records::EE_NETMSG_RECORD_BYTES];
        let mut fields = Record::new(kind, &mut wire);
        fields.set_i32(1, 2);
        fields.set_i32(2, -1);
        assert_eq!(input, AcceptedStance::decode(7, &mut wire));
        assert!(h.reads.is_empty() && h.commands.is_empty() && h.world.is_empty());
    }

    #[test]
    fn accepted_replant_preserves_the_wire_id_without_dispatching_a_proposal() {
        let sim_world = &mut crate::World::new();
        for target in [0x8000_0001u32, u32::MAX] {
            let kind = t::REPLANT_FARMS;
            let mut r = record(kind, &[(1, &target.to_le_bytes())]);
            let mut h = Script::default();
            let Some(AcceptedEdit::Replant(input)) = execute(&mut h, kind, 7, &mut r, &[], sim_world) else {
                panic!("missing accepted replant")
            };
            assert_eq!(input, AcceptedReplant::new(7, target));
            assert!(h.reads.is_empty() && h.commands.is_empty() && h.world.is_empty());
        }
    }

    #[test]
    fn research_changes_notify_once_per_member_including_the_last() {
        let sim_world = &mut crate::World::new();
        let mut h = selected_pair().on(Question::FindUnit, 0x11).on(Question::Unit(UnitField::Complex), 0x33);
        let mut r = record(t::REMOVE_TECHNOLOGY, &[(1, &7i32.to_le_bytes()), (3, &[1])]);
        run(&mut h, t::REMOVE_TECHNOLOGY, &mut r, &[], sim_world);
        assert_eq!(h.commands, [(Some(UnitHandle::fixture(0x33)), UnitCommand::JitToggle); 2]);
        assert_eq!(h.player_commands, [(0x50, PlayerCommand::UpdateJit); 2]);
    }

    #[test]
    fn removing_five_technologies_takes_precedence_over_jit() {
        let sim_world = &mut crate::World::new();
        let mut h = selected_pair()
            .on(Question::FindUnit, 0x11)
            .on(Question::Count, 1)
            .on(Question::Unit(UnitField::Complex), 0x22);
        let mut r =
            record(t::REMOVE_TECHNOLOGY, &[(1, &7i32.to_le_bytes()), (2, &42i32.to_le_bytes()), (3, &[1]), (4, &[1])]);
        run(&mut h, t::REMOVE_TECHNOLOGY, &mut r, &[], sim_world);
        assert_eq!(
            h.commands,
            [(Some(UnitHandle::fixture(0x22)), UnitCommand::RemoveResearch { technology: TechnologyId::new(42) }); 5]
        );
    }

    #[test]
    fn sphere_edit_uses_the_first_member_of_the_borrowed_group() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default().on(Question::Network(NetworkField::CollisionSphereMode), 9);
        let id = crate::ids::ClassId::new(1);
        let group = h.simulation_owner().update(|world| {
            let mut class = crate::world::UnitClass::new();
            class.fields.inner_collision_sphere = 1.0;
            world.unit_classes_mut().insert(id, class);
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.unit_class = Some(id);
            let (_, handle) = world.units_mut().insert(unit, false);
            world.groups_mut().alloc(crate::world::Group { units: vec![handle], ..Default::default() })
        });
        h.answers.push((Question::Group, group.to_raw() as i64));
        let kind = t::CHANGE_SELECTED_UNIT_COLLISION_SPHERE;
        run(&mut h, kind, &mut record(kind, &[(1, &[1])]), &[], sim_world);
        assert_eq!(h.inspections, 0);
        assert_eq!(h.simulation_owner().inspect(|world| world.class(id).unwrap().fields.inner_collision_sphere), 1.05);
    }

    #[test]
    fn a_disband_refunds_the_living_scaled_by_health() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default()
            .on(Question::Sender, 0x50)
            .on(Question::Current, 0x50)
            .on(Question::Group, SELECTED)
            .on(Question::Count, 1)
            .on(Question::At(0), 0x80)
            .on(Question::Unit(UnitField::HitPoints), 50)
            .on(Question::Unit(UnitField::MaxHitPoints), 100)
            .on(Question::Unit(UnitField::CanDisband), 1);
        let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
        run(&mut h, t::DISBAND, &mut r, &[], sim_world);
        assert_eq!(h.disbands, [(0x50, Some(UnitHandle::fixture(0x80)), 0.375)]);
        assert_eq!(h.decisions[0], (DecisionKind::DisbandRefund, vec![50, 100, 1, 1, 0.375f32.to_bits() as i64]));
        assert_eq!(h.sounds[0], MessageSound::CashRegister);
    }

    #[test]
    fn one_option_and_one_value_of_a_slot_by_their_numbers() {
        let sim_world = &mut crate::World::new();
        let mut one = |message: u8, members: [(u32, u32); 3]| {
            let mut h = Script::default();
            let members = members.map(|(member, value)| (member, value.to_le_bytes()));
            let mut r = record(message, &members.each_ref().map(|(member, value)| (*member, &value[..])));
            run(&mut h, message, &mut r, &[], sim_world);
            (h.options, h.world)
        };
        let mut option = |number, value| one(t::GAME_OPTIONS, [(1, number), (2, value), (2, value)]).0;
        assert_eq!(option(4, u32::MAX), [(LobbyOption::EpochStart, i64::from(u32::MAX))]);
        assert_eq!(option(13, 5), [(LobbyOption::RevealMap, 1)]);
        assert!([18, 19, u32::MAX].iter().all(|&number| option(number, 1).is_empty()));
        // the slot's index, the value's number, the value
        let mut slot = |number| one(t::PLAYER_INFORMATION, [(4, 3), (2, number), (1, 7)]).1;
        let seat = LobbySeat::from_index(3).unwrap();
        let taken = |field| [WorldCommand::PlayerInfo { seat, field, raw: 7, ping: 0. }];
        assert_eq!(slot(0), taken(SlotField::Kind));
        assert_eq!(slot(6), taken(SlotField::Engine));
        assert!([7, 8, u32::MAX].iter().all(|&number| slot(number).is_empty()));
        // no seat has that number
        assert!([16, u32::MAX]
            .iter()
            .all(|&seat| { one(t::PLAYER_INFORMATION, [(4, seat), (2, 0), (1, 7)]).1.is_empty() }));
    }

    #[test]
    fn the_full_options_in_the_original_order() {
        let sim_world = &mut crate::World::new();
        let mut h = Script::default();
        let members: [(u32, &[u8]); 4] =
            [(7, &3i32.to_le_bytes()), (17, &[1]), (4, &(-1i32).to_le_bytes()), (20, &[1])];
        let mut r = record(t::FULL_GAME_OPTIONS, &members);
        run(&mut h, t::FULL_GAME_OPTIONS, &mut r, &[], sim_world);
        let o = &h.options;
        assert_eq!(o.len(), 19);
        assert_eq!(o[0], (LobbyOption::LoadType, 3));
        assert_eq!(o[9], (LobbyOption::Difficulty, -1));
        assert_eq!(o[17], (LobbyOption::Victory, 1));
        assert_eq!(o[18], (LobbyOption::LockDifficulty, 1));
        assert_eq!(h.world, [WorldCommand::OptionsChanged]);
    }

    #[test]
    fn an_allies_chat_reaches_allies_only() {
        let sim_world = &mut crate::World::new();
        // the sender 0x50 chats to allies; the local player 0x51 (id 2) is its enemy or not
        let script = |enemy: i64| {
            Script::default()
                .on(Question::Sender, 0x50)
                .on(Question::Current, 0x51)
                .on(Question::Player(PlayerField::Id), 2)
                .on(Question::Player(PlayerField::ChatType), 1)
                .on(Question::Player(PlayerField::Slot), 1)
                .on(Question::Player(PlayerField::Enemy), enemy)
        };
        let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
        let shown = |h: &Script| h.world.iter().any(|c| matches!(c, WorldCommand::ShowChat { .. }));
        let mut h = script(1);
        run(&mut h, t::IN_GAME_CHAT, &mut r, &[], sim_world);
        assert!(!shown(&h));
        let mut h = script(0);
        run(&mut h, t::IN_GAME_CHAT, &mut r, &[], sim_world);
        assert!(shown(&h));
        assert_eq!(
            h.world,
            [
                WorldCommand::ChatLog { sender: PlayerHandle::fixture(0x50) },
                WorldCommand::ShowChat {
                    sender: PlayerHandle::fixture(0x50),
                    local: PlayerHandle::fixture(0x51),
                    text: Some(ChatText::SetupAllies),
                    observers: None
                },
                WorldCommand::LastChat
            ]
        );
    }

    #[test]
    fn the_box_selection_decodes_its_ids() {
        let sim_world = &mut crate::World::new();
        let mut buffer = [0u8; 256];
        let n = units::compress(&[0x0102_0304, 0x0102_0305], 9, &mut buffer);
        let mut h = Script::default();
        let mut r = record(t::SELECT_UNITS, &[(1, &[n])]);
        let list = &buffer[..n as usize];
        let expected = AcceptedSelection::decode(0, t::SELECT_UNITS, &mut r, list, false).unwrap();
        let Some(AcceptedEdit::Selection(input)) = execute(&mut h, t::SELECT_UNITS, 0, &mut r, list, sim_world) else {
            panic!("selection input")
        };
        assert_eq!(input, expected);
        assert!(h.reads.is_empty());
        assert_eq!(box_ids(&buffer[..n as usize]), [0x0902_0304, 0x0902_0305]);
        // an empty list reads nothing past its end
        assert!(box_ids(&[]).len() <= 0x100);
    }

    #[test]
    fn unpack_probes_the_border_without_using_it_to_reject_a_placement() {
        let mut tiles = Vec::new();
        assert!(footprint_fits([10, 10], 1, |tile| {
            tiles.push(tile);
            tile == [10, 10]
        }));
        assert_eq!(tiles, [[10, 10], [10, 11], [11, 10], [11, 11]]);
    }

    #[test]
    fn unpack_probes_after_the_first_failure_even_across_the_map_edge() {
        let mut tiles = Vec::new();
        assert!(!footprint_fits([0, 0], 3, |tile| {
            tiles.push(tile);
            tile != [-1, -1]
        }));
        assert_eq!(tiles.len(), 16);
        assert_eq!((tiles[0], tiles[15]), ([-1, -1], [2, 2]));
    }

    #[test]
    fn jit_keeps_the_initial_count_and_refreshes_the_next_target_after_cancellation() {
        let sim_world = &mut crate::World::new();
        let mut h =
            selected_pair().on(Question::Unit(UnitField::Complex), 13).on(Question::Unit(UnitField::HitPoints), 20);
        let mut bytes = record(t::JIT_MANUFACTURING, &[]);
        h.after_jit.extend([(Question::Count, 3), (Question::Unit(UnitField::Complex), 17)]);
        run(&mut h, t::JIT_MANUFACTURING, &mut bytes, &[], sim_world);
        assert_eq!(h.commands, [13, 17].map(|unit| (UnitHandle::from_u64(unit), UnitCommand::Jit)));
        assert!(h.player_commands.is_empty(), "no notification for an absent sender");
    }

    #[test]
    fn direct_gate_edit_tracks_the_live_selection_and_ignores_a_retired_group() {
        let mut world = crate::World::new();
        let (a, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (b, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let id =
            world.groups_mut().alloc(crate::world::Group { units: [first, second].to_vec(), ..Default::default() });
        SelectionEdit::Gate { locked: true }.apply_in(&mut world, Some(id));
        assert!(world.units().get(a).unwrap().complex.is_locked);
        assert!(world.units().get(b).unwrap().complex.is_locked);
        world.groups_mut().get_mut(id).unwrap().units.remove(0);
        SelectionEdit::Gate { locked: false }.apply_in(&mut world, Some(id));
        assert!(world.units().get(a).unwrap().complex.is_locked);
        assert!(!world.units().get(b).unwrap().complex.is_locked);
        world.groups_mut().remove(id);
        SelectionEdit::Gate { locked: true }.apply_in(&mut world, Some(id));
        assert!(!world.units().get(b).unwrap().complex.is_locked);
    }

    #[test]
    fn message_group_lookups_recheck_membership_and_reject_stale_handles() {
        let mut world = crate::World::new();
        let id = world.groups_mut().alloc(crate::world::group::Group {
            units: vec![UnitHandle::fixture(11), UnitHandle::fixture(22)],
            ..Default::default()
        });
        let handle = Some(id);
        assert_eq!(View(&world).group_count(handle), 2);
        assert_eq!(View(&world).group_unit(handle, 1), Some(UnitHandle::fixture(22)));
        assert!(View(&world).group_contains(handle, Some(UnitHandle::fixture(11))));
        world.groups_mut().get_mut(id).unwrap().units.remove(0);
        assert_eq!(View(&world).group_unit(handle, 0), Some(UnitHandle::fixture(22)));
        assert_eq!(View(&world).group_unit(handle, 1), None);
        assert!(!View(&world).group_contains(handle, Some(UnitHandle::fixture(11))));
        world.groups_mut().remove(id);
        assert_eq!(View(&world).group_count(handle), 0);
        assert_eq!(View(&world).group_unit(handle, 0), None);
        assert!(!View(&world).group_contains(handle, Some(UnitHandle::fixture(22))));
    }

    #[test]
    fn message_unit_owner_uses_the_supplied_world() {
        let mut world = crate::World::new();
        let player_id = crate::ids::PlayerId::new(2).unwrap();
        let player = Box::new(crate::world::Player::new());
        assert!(world.set_player(player_id, player).is_none());

        let mut unit = Box::new(crate::world::unit::Unit::new(true));
        unit.rts.player = Some(player_id);
        let (_, handle) = world.units_mut().insert(unit, false);
        assert_eq!(View(&world).owner(Some(handle)), world.player_key(player_id));
        assert_eq!(View(&crate::World::new()).owner(Some(handle)), None);
    }

    #[test]
    fn loading_response_byte_wraps_but_the_completion_check_does_not() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default()
            .on(Question::Network(NetworkField::IsServer), 1)
            .on(Question::Network(NetworkField::LoadResponses), 255)
            .on(Question::Network(NetworkField::Humans), 0);
        let mut r = record(t::START_LOADING_RESPONSE, &[(1, &[211]), (2, &[0xff])]);
        run(&mut host, t::START_LOADING_RESPONSE, &mut r, &[], sim_world);
        assert_eq!(host.world, [WorldCommand::LoadResponses { count: 0 }]);
    }

    #[test]
    fn duplicate_loading_slots_are_ignored_until_the_next_round() {
        let sim_world = &mut crate::World::new();
        let mut host = Script::default()
            .on(Question::Network(NetworkField::IsServer), 1)
            .on(Question::Network(NetworkField::Humans), 2);
        let mut respond = |count| {
            host.answers.push((Question::Network(NetworkField::LoadResponses), count));
            let mut r = record(t::START_LOADING_RESPONSE, &[(1, &[5]), (2, &[1]), (3, &[2])]);
            run(&mut host, t::START_LOADING_RESPONSE, &mut r, &[], sim_world);
            std::mem::take(&mut host.world)
        };
        let first = [
            WorldCommand::ClearSendToSlots,
            WorldCommand::LoadResponses { count: 1 },
            WorldCommand::SendToSlot { player: 1, index: 2 },
        ];
        assert_eq!(respond(0), first);
        assert!(respond(1).is_empty());
        assert_eq!(respond(0), first);
    }

    #[test]
    fn the_server_starts_when_every_slot_answered() {
        let sim_world = &mut crate::World::new();
        let script = || {
            Script::default()
                .on(Question::Network(NetworkField::IsServer), 1)
                .on(Question::Network(NetworkField::LoadedHumans), 2)
        };
        let started = |h: &Script| h.world.contains(&WorldCommand::StartGame);
        let mut r = record(t::LOAD_MAIN_SCREEN_RESPONSE, &[(1, &[4]), (2, &[1])]);
        let mut h = script();
        run(&mut h, t::LOAD_MAIN_SCREEN_RESPONSE, &mut r, &[], sim_world);
        assert!(!started(&h));
        // the same slot again counts nothing
        run(&mut h, t::LOAD_MAIN_SCREEN_RESPONSE, &mut r, &[], sim_world);
        assert!(!started(&h));
        let mut r = record(t::LOAD_MAIN_SCREEN_RESPONSE, &[(1, &[5]), (2, &[1])]);
        let mut replacement = script();
        run(&mut replacement, t::LOAD_MAIN_SCREEN_RESPONSE, &mut r, &[], sim_world);
        assert!(!started(&replacement));
        run(&mut h, t::LOAD_MAIN_SCREEN_RESPONSE, &mut r, &[], sim_world);
        assert!(started(&h));
        assert_eq!(h.replies.main_count, 0);
        assert_eq!(replacement.replies.main_count, 1);
    }
}

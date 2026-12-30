//! The message bodies make their decisions in execution order. GameHost
//! reads simulation records through the borrowed World and dispatches unit
//! orders directly. The game supplies network state and effects through MsgHost.
//!
//! Simulation code (RUST_PLAN 2.1): the original's world calls in its order, its reads where it read them; the
//! conversions the C++ made (`(long)` of a float, a member's type) are made as it made them.

mod messages;
mod player_edits;
mod selected;

use crate::app::options_fields::{LobbyOption, SlotField};
use crate::game_ids::ResourceType;
use crate::ids::RecordedPlayer;
use crate::ids::{
    ClassId, GroupId, LobbySeat, PlayerHandle, PlayerId, SavedUnitId, TechnologyId, UnitClassHandle, UnitHandle,
};
use crate::message_ids::GameMessageKind as Kind;
use crate::netmsg::decisions::DecisionKind;
use crate::netmsg::execute::ffi as decide;
use crate::netmsg::records::record_member;
use crate::netmsg::units;
use crate::scenario::shared_messages::Voice;
use crate::unit_ids::EEUnitCategory;
use crate::units::uu_body::Replacement;
use ee_data::known;

use messages::lobby_and_world;
#[cfg(not(test))]
pub use player_edits::PlayerStep;
pub use player_edits::{
    AcceptedCheat, AcceptedEdit, AcceptedEpoch, AcceptedModCommand, AcceptedResignation, GameSpeed, PlayerEdit,
    PlayerNotice, PlayerRecord,
};
pub(crate) use selected::Research;
use selected::SelectionEdit;
pub(super) use selected::{SelectedAction, SelectedInput, SelectedOrders};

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
        player_id: RecordedPlayer,
    },
    Unpack {
        class: Option<UnitClassHandle>,
        player_id: RecordedPlayer,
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

    pub fn decode(kind: Kind) -> Option<Self> {
        match kind {
            Kind::ToggleDayNight => Some(Self::Toggle),
            Kind::SnapToDaylight => Some(Self::Snap),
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
const UNIT_SET_FANATICS: usize = 0x2f;

/// A unit order: the units lane's body (ee_units' `ee_units_*`) with the message's members.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    AddPatrolPoint { x: f32, y: f32 },
    AttackGround { x: f32, y: f32 },
    AttackUnit { target: SavedUnitId, queued: bool, convert: bool },
    BuildUnit { technology: TechnologyId, x: i64, y: i64, queued: bool },
    BuildGate(GateOrder),
    BuildWall { technology: TechnologyId, start: (f32, f32), end: (f32, f32) },
    CastCalamity { caster: SavedUnitId, target: Option<SavedUnitId>, tile: [i32; 2], technology: TechnologyId },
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
    SmartFarmers { target: SavedUnitId, queued: bool },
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
    /// Local measurements for this load only. Even the host applies them
    /// through its broadcast orders, in the same sequence as the clients.
    pub voices: Vec<Voice>,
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
    message_type: Kind,
    bytes: &'a mut [u8],
}

impl<'a> Record<'a> {
    pub fn new(message_type: Kind, bytes: &'a mut [u8]) -> Self {
        Record { message_type, bytes }
    }

    fn at(&self, index: u32, size: usize) -> usize {
        let field = record_member(self.message_type, index).filter(|field| field.size == size);
        field
            .unwrap_or_else(|| panic!("ee_netmsg: member {index} of {:?} is not {size} bytes", self.message_type))
            .offset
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

fn is_granary(unit_type: ClassId) -> bool {
    unit_type == known::unit::B_GRANARY_IMPROVED || unit_type == known::unit::B_GRANARY
}

/// Run callbacks on the caller's private copy of the record and list.
/// A final simulation-only edit must complete before leaving the message frame.
#[must_use = "commit the accepted edit before leaving the message frame"]
pub fn execute<'r>(
    #[cfg(not(test))] owner: &dyn crate::world::game_hooks::GameWorld,
    h: &mut impl MsgHost,
    message_type: Kind,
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
    if message_type == Kind::EndCinematic {
        return Some(AcceptedEdit::EndCinematic);
    }
    if message_type == Kind::CheatCode {
        return Some(AcceptedEdit::Cheat(AcceptedCheat { slot, code: record.i32(1), parameter: record.i32(2) }));
    }
    if message_type == Kind::ModCommand {
        return Some(AcceptedEdit::Mod(AcceptedModCommand { slot, bytes: list.to_vec() }));
    }
    if message_type == Kind::VoiceLengths {
        // (the server stamps its clients' orders with their own slots)
        if slot != crate::ids::NetSlot::Host.raw() {
            return None;
        }
        return Voice::read_all(list).map(AcceptedEdit::Voices);
    }
    if message_type == Kind::Resign {
        return Some(AcceptedEdit::Resign(AcceptedResignation { slot }));
    }
    if let Some(command) = DaylightCommand::decode(message_type) {
        return Some(AcceptedEdit::Daylight(command));
    }
    if let Some(speed) = GameSpeed::decode(record) {
        return Some(AcceptedEdit::Speed(speed));
    }
    if message_type == Kind::IncrementEpic {
        return Some(AcceptedEdit::Player(PlayerEdit::Epoch(AcceptedEpoch { slot })));
    }
    if message_type == Kind::SetDiplomaticStance {
        return Some(AcceptedEdit::Player(PlayerEdit::Stance(AcceptedStance::from_record(slot, record))));
    }
    if message_type == Kind::ReplantFarms {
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
pub fn decode_order(m: &Record<'_>, message_type: Kind) -> Option<Order> {
    Some(match message_type {
        Kind::AddPatrolPoint => {
            let (x, y) = m.point(1);
            Order::AddPatrolPoint { x, y }
        }
        Kind::AttackGround => Order::AttackGround { x: m.f32(1), y: m.f32(2) },
        Kind::AttackUnit => Order::AttackUnit { target: m.unit(1), queued: m.bool(2), convert: m.bool(3) },
        Kind::BuildUnit => {
            // the tile: the point's (long) casts, as the original's
            let (x, y) = m.point(1);
            Order::BuildUnit { technology: m.technology(2), x: i32(x), y: i32(y), queued: m.bool(3) }
        }
        Kind::CastCalamity => Order::CastCalamity {
            caster: m.unit(1),
            target: m.unit_or_none(2),
            tile: [m.i32(3), m.i32(4)],
            technology: m.technology(5),
        },
        Kind::ClearAirportCommands => Order::ClearAirportCommands,
        Kind::DropoffResource => Order::DropoffResource { target: m.unit(1) },
        Kind::Explore => Order::Explore,
        Kind::GatherResource => Order::Gather { target: m.unit(1), queued: m.bool(2) },
        Kind::HealUnit => Order::HealUnit { target: m.unit(1) },
        Kind::LoadGarrison => Order::LoadGarrison { target: m.unit(1) },
        Kind::LoadTransport => Order::LoadTransport { transport: m.unit(1), passenger: m.unit_or_none(2) },
        Kind::PathTo => Order::PathTo {
            facing: m.f32(1),
            x: m.f32(2),
            y: m.f32(3),
            forced: m.bool(4),
            rotating: m.bool(5),
            queued: m.bool(6),
            group_movement: m.bool(7),
        },
        Kind::Patrol => Order::Patrol { target: m.unit_or_none(1) },
        Kind::RepairUnit => Order::Repair { target: m.unit(1), queued: m.bool(2) },
        Kind::ResearchTechnology => {
            Order::Research { building: m.unit(1), technology: m.technology(2), five: m.bool(3) }
        }
        Kind::SetAirportCommand => {
            let (x, y) = m.point(1);
            Order::SetAirportCommand { x, y, command: m.i32(2), target: m.unit_or_none(3), queued: m.bool(4) }
        }
        Kind::SmartFarmers => Order::SmartFarmers { target: m.unit(1), queued: m.bool(2) },
        Kind::StopActiveGroup => Order::StopActiveGroup,
        Kind::UnloadTransport => Order::UnloadTransport { x: m.i32(2) as i64, y: m.i32(3) as i64 },
        Kind::BuildGate => Order::BuildGate(m.gate_order()),
        Kind::BuildWall => Order::BuildWall { technology: m.technology(3), start: m.point(1), end: m.point(2) },
        Kind::SetRallyGoal => {
            let (x, y) = m.point(1);
            Order::SetRallyGoal { building: m.unit(3), x, y, target: m.unit_or_none(2), queued: m.bool(4) }
        }
        Kind::HackANewUnit => {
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
            Self::BuildGate(GateOrder { tile, .. }) | Self::CastCalamity { tile, .. } => {
                is_near_tile(tile.map(i64::from))
            }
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

fn orders<H: MsgHost + ?Sized>(b: &mut Body<'_, '_, H>, message_type: Kind, sim_world: &mut crate::World) -> bool {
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
        let at = unit.rts.tile_or_far();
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
                && crate::units::uu_ffi::can_place_at(
                    world,
                    free_camera,
                    player,
                    class.fields.unit_type,
                    [at[0] as f32, at[1] as f32, 0.0],
                    tile.map(|coord| coord as i32),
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
    u.is_some() && (v.unit_type(u) == known::unit::PATHPOINT || v.hp(u) > 0)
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
    message_type: Kind,
    sim_world: &mut crate::World,
) -> Option<PlayerOrder> {
    let order = match message_type {
        // The debug mode is a local input. Resolve the first member and edit
        // its class and matching sea units in the same simulation borrow.
        Kind::ChangeSelectedUnitCollisionSphere => {
            let (_, group) = b.selection(sim_world);
            group?;
            let mode = b.h.collision_mode();
            if !matches!(mode, 9 | 10) {
                return None;
            }
            PlayerOrder::Sphere { group, mode }
        }
        Kind::CivTimerExpired => {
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
        Kind::SelectCustomPlayerForChat | Kind::SelectPlayerChatType => {
            let sender = b.sender(sim_world)?;
            if message_type == Kind::SelectCustomPlayerForChat {
                PlayerOrder::ChatTarget { sender }
            } else {
                PlayerOrder::ChatType { sender }
            }
        }
        Kind::PayTribute => {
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
    class: Option<ClassId>,
}

/// A message may inspect several facts under one world borrow. Mutation and
/// command execution are deliberately excluded from the view.
pub trait Simulation {
    /// Returns the sender's observer flag only when the message reaches
    /// this player. Use the current world stances for each chat channel.
    fn chat_observer(&mut self, sender: PlayerHandle, local: PlayerHandle, kind: u32) -> Option<bool> {
        let (s, l) = (Some(sender), Some(local));
        let local_id = self.player_id(l).index();
        let reaches = l == s
            || (self.slot(s) != SLOT_NONE
                && match kind {
                    0 => true,
                    1 => self.enemy(s, local_id) == 0,
                    2 => self.enemy(s, local_id) != 0,
                    3 => self.sends_chat(s, local_id),
                    _ => false,
                });
        if !reaches {
            return None;
        }
        let observer = self.observer(s);
        (!observer || self.observer(l)).then_some(observer)
    }
    fn is_complex(&mut self, unit: Option<UnitHandle>) -> bool;
    fn can_delete(&mut self, unit: Option<UnitHandle>) -> bool;
    fn delete_quote(&mut self, unit: Option<UnitHandle>) -> Option<DeleteRefund>;
    fn unit_by_id(&mut self, id: u32) -> Option<UnitHandle>;
    fn in_set(&mut self, unit: Option<UnitHandle>, set: usize) -> bool;
    fn land_building(&mut self, unit: Option<UnitHandle>) -> bool;
    fn living_type(&mut self, id: u32) -> Option<ClassId> {
        let unit = self.unit_by_id(id);
        (unit.is_some() && self.hp(unit) > 0).then(|| self.unit_type(unit))
    }
    fn group_count(&mut self, group: Option<GroupId>) -> u32;
    fn group_unit(&mut self, group: Option<GroupId>, index: u32) -> Option<UnitHandle>;
    fn group_contains(&mut self, group: Option<GroupId>, unit: Option<UnitHandle>) -> bool;
    fn hp(&mut self, unit: Option<UnitHandle>) -> i32;
    fn unit_type(&mut self, unit: Option<UnitHandle>) -> ClassId;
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
    fn player_id(&mut self, player: Option<PlayerHandle>) -> PlayerId;
}

pub struct View<'a>(pub &'a crate::World);
impl Simulation for View<'_> {
    fn is_complex(&mut self, unit: Option<UnitHandle>) -> bool {
        // Casting tests the selected object's kind, not its linked complex unit.
        self.0.units().get_by_handle(unit).is_some_and(|u| u.rts.object_kind.is_complex())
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
    fn unit_type(&mut self, unit: Option<UnitHandle>) -> ClassId {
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
        Some(DisbandSource { technology, class: Some(class.fields.unit_type) })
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
    fn player_id(&mut self, player: Option<PlayerHandle>) -> PlayerId {
        self.0.player_by_handle(player).map_or(PlayerId::GAIA, |p| p.player_id())
    }
}

#[cfg(test)]
#[path = "bodies_tests.rs"]
mod tests;

//! The game's lock-step server and client (`EEServer.cpp`, `EEClient.cpp`; game messages round 6): the connection
//! handling (the join request's refusals and acceptance, the boots, the removals), the lobby's slots and players, the
//! communications ticks' inputs, the laggers, the slot info, the host migration's restart and the
//! client responses. The host provides the world, lobby, UI and engine calls.
//!
//! Each session keeps private copies of its lobby players. A new connection
//! brings its own name and version and cannot overwrite a nested call's slots.

use crate::ai::seat::ComputerEngine;
use crate::app::options_fields::{EeAppOptionsPlayerFields, PlayerKind};
use crate::ids::{LobbySeat, NetSlot, PlayerHandle, PlayerId};
use crate::message_ids::{
    EngineMessageKind, GameMessageKind as Kind, MessageKind,
    MessageKind::{Engine, Game},
};
use crate::netmsg::batch::selects;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;

/// Session synchronization points. Pausing ping is paired with restarting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    CommunicationsTick,
    Ping,
}

/// The local server initializes the lobby before the host takes the first
/// seat. A random map retains the computer selected in the second seat.
pub fn reset_slot(
    fields: &mut EeAppOptionsPlayerFields,
    seat: LobbySeat,
    color: u32,
    citizens: u32,
    multiplayer_game: bool,
) {
    fields.color = color;
    fields.is_local = false;
    fields.slot = seat.raw().into();
    fields.starting_citizens = citizens;
    fields.is_ready = false;
    fields.ping = 0.;
    fields.team = 0;
    if !multiplayer_game && seat.index() >= 2 {
        fields.set_kind(PlayerKind::Closed);
    } else if seat.index() != 1 || multiplayer_game {
        fields.set_kind(PlayerKind::Open);
    }
}

/// The fields and the name must travel together when copying lobby slots.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct LobbyPlayer {
    pub fields: EeAppOptionsPlayerFields,
    pub name: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Leave {
    Show,
    Versions,
    Boot,
    Quiet,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ConnectionReply {
    /// Who is answered.
    pub slot: NetSlot,
    pub error: i32,
    /// The seat it got.
    pub seat: Option<LobbySeat>,
    /// The connection is forgotten after the answer.
    pub unregister: bool,
}

/// Who leaves a running game.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Leaver {
    Host,
    Player(PlayerId),
}

impl Leaver {
    /// Reads the number in the removal's message: the host's slot, or a player's place in the world. None for a
    /// number past the last player.
    pub fn from_wire(number: u8) -> Option<Self> {
        if number == NetSlot::Host.raw() {
            return Some(Self::Host);
        }
        PlayerId::new(number).map(Self::Player)
    }
}

// ---- the strings and codes ----
const IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME: i64 = 10001;
const IDS_NO_OPEN_SLOTS_LEFT_IN_GAME: i64 = 10002;
const IDS_SERVER_HAS_REMOVED_YOU_FROM_GAME: i64 = 10007;
const IDS_TO_JOIN_THIS_GAME_YOU: i64 = 10008;
const IDS_HOST_OF_THIS_GAME_HAS_GONE: i64 = 10011;
const IDS_COULD_NOT_CONNECT_TO_SELECTED: i64 = 10012;
const IDS_GAME_IS_IN_PROGRESS: i64 = 10065;
const IDS_ONE_OR_MORE_OF_YOUR_FILES: i64 = 30445;
const IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME: i64 = 30612;
const IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT: i64 = 30621;
const IDS_NEW_HOST_ESTABLISHED: i64 = 30634;
const IDS_PLAYER_IS_OUT_OF_SYNCH: i64 = 31708;
const IDS_HOST_IS_OUT_OF_SYNCH: i64 = 31709;
const IDS_YOU_ARE_OUT_OF_SYNCH: i64 = 31710;
const IDS_YOU_HAVE_BEEN_BOOTED_DUE: i64 = 31711;
const IDS_CONNECTING_TO_SERVER: i64 = 31848;

const CONNECTION_PLAYER_JOINED: i64 = 0;
const CONNECTION_ACCEPTED: i64 = 1;
const CONNECTION_NAME_IN_USE: i64 = 2;
const CONNECTION_GAME_FULL: i64 = 3;
const CONNECTION_VERSION_MISMATCH: i64 = 4;
const CONNECTION_REMOVED_BY_HOST: i64 = 5;
const CONNECTION_GAME_EXITING: i64 = 6;
const CONNECTION_HOST_GONE: i64 = 7;
const CONNECTION_BAD_CHECKSUM: i64 = 8;
const CONNECTION_GAME_IN_PROGRESS: i64 = 9;
const CONNECTION_GAME_IN_PROGRESS_AS_SENT: i64 = 0x2751;

use crate::records::{EeClientFields, EeServerFields};
pub fn server_record() -> EeServerFields {
    EeServerFields {
        lag_mask: 0,
        num_load_responses: 0,
        load_state: 0,
        num_dropped_loaders: 0,
        fast_selection: [0; PlayerId::MAX_SLOTS],
        fast_selection_id: 0,
        is_executing_selection: false,
        is_migrating: false,
        has_left_game: false,
    }
}

pub fn client_record() -> EeClientFields {
    EeClientFields {
        has_left_game: false,
        ui_slot_number: 0,
        fast_selection: [0; PlayerId::MAX_SLOTS],
        fast_selection_id: 0,
        is_executing_selection: false,
        is_migrating: false,
        allow_server_migration: false,
        ignore_connection_timeout: false,
        is_server_lost: false,
        has_loaded: false,
        server_lost_after_loading: false,
        was_booted: false,
        current_physics_tick: 0,
        accepted: None,
    }
}

/// The host as the bodies see it (the game's session frame; the tests': a script).
pub trait SessHost {
    /// A network message, which the session reads, hands on and holds a while.
    type Msg: Clone;
    /// Snapshot the fixed payload before any further dispatch into the game.
    fn record_bytes(&self, message: &Self::Msg) -> [u8; EE_NETMSG_RECORD_BYTES];
    /// The callback borrows only the live tail. Release it before any other host call.
    fn server<R>(&mut self, edit: impl FnOnce(&mut EeServerFields) -> R) -> R;
    fn client<R>(&mut self, edit: impl FnOnce(&mut EeClientFields) -> R) -> R;
    /// The guard owns its synchronization target across reentrant host calls.
    type Guard;
    fn acquire(&mut self, lock: Lock) -> Self::Guard;
    fn multiplayer_game(&self, sim_world: &crate::World) -> bool;
    fn load_type(&self, sim_world: &crate::World) -> u32;
    fn game_state(&self) -> u8;
    fn default_color(&self, seat: LobbySeat) -> i32;
    fn citizens_default(&self) -> u32;
    fn version_match(&self) -> bool;
    fn binary_checksum(&self) -> u32;
    fn current_ct(&self) -> u32;
    fn cts_in_physics(&self) -> u32;
    fn humans(&self) -> u8;
    fn mp_session(&self) -> bool;
    fn player_number(&self) -> u32;
    fn my_send_to_slot(&self) -> Option<NetSlot>;
    fn world_players(&self, sim_world: &crate::World) -> u32;
    fn time(&self) -> u32;
    fn screen_active(&self, sim_world: &crate::World) -> bool;
    fn engine_choices(&self) -> u32;
    /// Whether the game itself is the screen on top.
    fn shows_game(&self) -> bool;
    /// Whether the setup of the random map is.
    fn shows_setup(&self) -> bool;
    /// The connection of a seat's player.
    fn send_to_slot(&self, seat: LobbySeat) -> Option<NetSlot>;
    /// Whether two clients' connections come from one machine.
    fn same_address(&self, slot: NetSlot, other: NetSlot) -> bool;
    fn player_send_to(&self, player: PlayerId, sim_world: &crate::World) -> Option<NetSlot>;
    fn default_player(&self) -> LobbyPlayer;
    fn incoming(&self) -> &LobbyPlayer;
    fn load_slot(&self, seat: LobbySeat, sim_world: &crate::World) -> LobbyPlayer;
    fn store_slot(&mut self, seat: LobbySeat, player: &LobbyPlayer, sim_world: &mut crate::World);
    fn same_name(&self, a: &[u8], b: &[u8], ignore_case: bool) -> bool;
    fn player_name_matches(&self, name: &[u8], player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn record_name(&self, message: &Self::Msg) -> Vec<u8>;
    /// To one machine, or to all.
    fn send_player(&mut self, player: &LobbyPlayer, to: Option<NetSlot>, from_server: bool);
    fn slot_update(&mut self, seat: LobbySeat, player: &EeAppOptionsPlayerFields, sim_world: &mut crate::World);

    // Connection responses and message creation

    fn respond(&mut self, reply: ConnectionReply);
    fn local_response(&mut self, error: i64, slot: NetSlot, seat: Option<LobbySeat>);
    fn send_options(&mut self, to: NetSlot, sim_world: &crate::World);
    fn new_record(&mut self, kind: Kind, values: &[i64]) -> Self::Msg;
    fn ping_stat(&mut self, seat: LobbySeat, quality: f32, sim_world: &crate::World);
    fn slot_info(&mut self, player: PlayerId, send_to: Option<NetSlot>);
    fn physics_tick(&mut self, values: [u32; 5]) -> Self::Msg;
    fn check_response(&mut self, id: u32);

    // Network messages and selection ordering

    fn message_type(&mut self, m: &Self::Msg) -> MessageKind;
    fn origin(&mut self, m: &Self::Msg) -> Option<NetSlot>;
    /// The one machine that runs it, or none: all do.
    fn destination(&mut self, m: &Self::Msg) -> Option<NetSlot>;
    fn value(&mut self, m: &Self::Msg, index: u32) -> usize;
    fn input_count(&mut self, m: &Self::Msg) -> usize;
    fn input(&mut self, m: &Self::Msg, index: usize) -> Self::Msg;
    /// Notes a client's message that is not taken in the game log.
    fn refuse(&mut self, m: &Self::Msg);
    fn execute(&mut self, m: &Self::Msg, sim_world: &mut crate::World);
    /// A physics tick and this side's inputs to it, for the physics thread.
    fn queue(&mut self, tick: Self::Msg, inputs: Vec<Self::Msg>);
    fn log_response(&mut self, m: &Self::Msg);
    fn broadcast(&mut self, m: &mut Self::Msg);
    fn send_all(&mut self, m: Self::Msg);
    fn set_fast_id(&mut self, m: &mut Self::Msg, id: u8);
    fn is_game(&mut self, m: &Self::Msg) -> bool;
    fn local_input(&mut self, m: Self::Msg, to: Option<NetSlot>);
    fn take_request(&mut self, m: &Self::Msg, sim_world: &mut crate::World);

    // Player lookups and world updates

    fn player(&mut self, player: PlayerId, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn player_by_slot(&mut self, slot: NetSlot, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn human(&mut self, player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn player_slot(&mut self, player: PlayerHandle, sim_world: &crate::World) -> Option<NetSlot>;
    fn has_human(&mut self, player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn player_id(&mut self, player: PlayerHandle, sim_world: &crate::World) -> PlayerId;
    fn set_slot(&mut self, player: PlayerHandle, slot: Option<NetSlot>, sim_world: &mut crate::World);
    fn set_firewall(&mut self, player: PlayerHandle, behind: bool, sim_world: &mut crate::World);
    fn set_player_name(&mut self, player: PlayerHandle, m: &Self::Msg, world: &mut crate::World);
    /// The player back in the game over `slot`, if its place waits for it ([`take_waiting_seat`]).
    fn reconnect(&mut self, player: PlayerId, slot: NetSlot, sim_world: &mut crate::World) -> bool;
    fn remove_player(&mut self, player: PlayerId, sim_world: &mut crate::World);
    fn execute_selection(&mut self, m: &Self::Msg, sim_world: &mut crate::World);

    // Session lifecycle

    fn set_ct(&mut self, tick: u32);
    fn set_cts_in_physics(&mut self, tick: u32);
    fn increment_cts(&mut self);
    fn set_mp_session(&mut self, active: bool);
    fn set_humans(&mut self, count: u8);
    fn register(&mut self, slot: NetSlot);
    fn unregister(&mut self, slot: NetSlot);
    fn clear_slots(&mut self);
    fn insert_slot(&mut self, seat: LobbySeat, slot: NetSlot);
    fn erase_slot(&mut self, seat: LobbySeat);
    /// Empty the seat of the client `slot`, in one step. The seat it had; None when the client has none (any more).
    fn take_seat(&mut self, slot: NetSlot) -> Option<LobbySeat>;
    fn remove_in_progress(&mut self, slot: NetSlot, booted: bool, exiting: bool);
    fn start_game(&mut self);
    fn pause_game(&mut self);
    fn become_client(&mut self);
    fn set_lowest_cts(&mut self, tick: u32);
    fn disconnect(&mut self);
    fn set_local_out(&mut self, out: bool);
    fn sleep(&mut self, ms: u32);
    fn prepare_start(&mut self, m: &Self::Msg, sim_world: &mut crate::World);
    fn resume_graphics(&mut self);
    fn start_physics(&mut self, sim_world: &mut crate::World);

    // Lobby and game UI

    fn lobby_player(&mut self, seat: LobbySeat);
    fn post_remove(&mut self, slot: NetSlot, exiting: bool, sim_world: &mut crate::World);
    fn post_boot(&mut self, text: i32, sim_world: &mut crate::World);
    fn post_migration(&mut self, sim_world: &mut crate::World);
    fn post_pause(&mut self);
    fn display(&mut self, text: i64, cancel: bool, flag: bool);
    fn chat_player(&mut self, text_id: i64, player: Option<PlayerHandle>, sim_world: &crate::World);
    fn chat_text(&mut self, text_id: i64);
    /// The silent host's countdown in the chat, `remaining` milliseconds before the connection counts as lost.
    fn timeout_warning(&mut self, remaining: u32);
    fn close_form(&mut self);
    /// The setup of the random map opened by the interface thread.
    fn open_setup(&mut self);
    /// The setup shown at once, on the interface thread itself.
    fn push_setup(&mut self, sim_world: &mut crate::World);
    fn cancel_game(&mut self);
    fn lobby_form(&mut self);
    fn host_migrated(&mut self);
    fn retry(&mut self, text: i64);
    fn leave(&mut self, text_id: i64, how: Leave, message: &Self::Msg, sim_world: &mut crate::World);
    fn play_server_sound(&mut self, out_of_sync: bool);
    fn load_sound(&mut self, out_of_sync: bool);
}

/// Scratch player copies stay local to one synchronous session operation.
pub struct Session<'a, H: SessHost + ?Sized> {
    h: &'a mut H,
    server: bool,
    player: LobbyPlayer,
    other: LobbyPlayer,
}

impl<'a, H: SessHost + ?Sized> Session<'a, H> {
    pub fn new(h: &'a mut H, server: bool) -> Self {
        Self { player: h.default_player(), other: h.default_player(), h, server }
    }

    fn migrating(&mut self) -> bool {
        if self.server {
            self.h.server(|t| t.is_migrating)
        } else {
            self.h.client(|t| t.is_migrating)
        }
    }
    fn fast_id(&mut self, advance: bool) -> u8 {
        let next = |id: &mut u8| {
            if advance {
                *id = id.wrapping_add(1);
            }
            *id
        };
        if self.server {
            self.h.server(|t| next(&mut t.fast_selection_id))
        } else {
            self.h.client(|t| next(&mut t.fast_selection_id))
        }
    }
    fn executing(&mut self, on: bool) {
        if self.server {
            self.h.server(|t| t.is_executing_selection = on)
        } else {
            self.h.client(|t| t.is_executing_selection = on)
        }
    }
    fn record(&mut self, m: &H::Msg) -> Record {
        let Game(kind) = self.h.message_type(m) else { unreachable!("only a message of the game has a record") };
        Record { kind, bytes: self.h.record_bytes(m) }
    }
    fn multiplayer(&mut self, sim_world: &crate::World) -> bool {
        self.h.multiplayer_game(sim_world)
    }
    fn send_to(&mut self, seat: LobbySeat) -> Option<NetSlot> {
        self.h.send_to_slot(seat)
    }
    /// The answer to a join request that is refused.
    fn turn_away(&mut self, slot: NetSlot, error: i64) {
        self.h.respond(ConnectionReply { slot, error: error as i32, seat: None, unregister: true });
    }
    fn game_state(&mut self) -> u8 {
        self.h.game_state()
    }
    fn for_me(&mut self, input: &H::Msg) -> bool {
        let Some(slot) = self.h.destination(input) else { return true };
        if self.server {
            slot == NetSlot::Host
        } else {
            self.h.my_send_to_slot() == Some(slot)
        }
    }
}

/// A game message's record (`EEMRecord::mRecord`) read by member (1 = the first after the selection id).
struct Record {
    kind: Kind,
    bytes: [u8; crate::netmsg::records::EE_NETMSG_RECORD_BYTES],
}

impl Record {
    fn raw(&self, index: u32) -> u64 {
        let mut v = [0u8; 8];
        if let Some(field) = crate::netmsg::records::record_member(self.kind, index) {
            let n = field.size.min(8);
            v[..n].copy_from_slice(&self.bytes[field.offset..field.offset + n]);
        }
        u64::from_le_bytes(v)
    }
    fn i32(&self, index: u32) -> i32 {
        self.raw(index) as i32
    }
    fn u8(&self, index: u32) -> u8 {
        self.raw(index) as u8
    }
    fn bool(&self, index: u32) -> bool {
        self.raw(index) as u8 != 0
    }
    /// a float member's bits
    fn f32_bits(&self, index: u32) -> u32 {
        self.raw(index) as u32
    }
}

/// The seat a lobby player's record names. None for a number past the lobby's last line.
fn seat_of(player: &LobbyPlayer) -> Option<LobbySeat> {
    LobbySeat::from_index(player.fields.slot as usize)
}

// ---- the server (EEServer.cpp) ----

/// `EEServer::ProcessConnectionRequest`: refuses a wrong version or checksum, a closed game, a name in use or a full
/// game; else gives the client a slot and sends it the options and players (the join request's player is
/// `SessHost::incoming`).
pub fn connection_request<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    slot: NetSlot,
    checksum: u32,
    sim_world: &mut crate::World,
) {
    let mut ok = true;
    let send_tick = s.h.acquire(Lock::CommunicationsTick);
    let pause_ping = s.h.acquire(Lock::Ping);
    if !s.h.version_match() {
        s.turn_away(slot, CONNECTION_VERSION_MISMATCH);
        ok = false;
    } else if checksum != s.h.binary_checksum() {
        s.turn_away(slot, CONNECTION_BAD_CHECKSUM);
        ok = false;
    }
    if slot == NetSlot::Host {
        s.h.set_local_out(false);
        let multiplayer_game = s.h.multiplayer_game(sim_world);
        s.player.fields.set_kind(PlayerKind::Open);
        if !s.multiplayer(sim_world) {
            // The network slots go with the players. A launched match keeps both: a client may have been seated before
            // the host's own request came through.
            s.h.clear_slots();
            for seat in LobbySeat::all() {
                s.player = s.h.load_slot(seat, sim_world);
                let color = s.h.default_color(seat);
                let citizens = s.h.citizens_default();
                reset_slot(&mut s.player.fields, seat, color as u32, citizens, multiplayer_game);
                s.player.name.clear();
                s.h.store_slot(seat, &s.player, sim_world);
            }
        }
    }
    if ok && s.game_state() == 1 {
        s.turn_away(slot, CONNECTION_GAME_IN_PROGRESS_AS_SENT);
        ok = false;
    }
    'done: {
        if !s.multiplayer(sim_world) {
            if !ok {
                break 'done;
            }
            for seat in LobbySeat::all() {
                s.player = s.h.load_slot(seat, sim_world);
                if s.player.fields.kind().is_person() && s.h.same_name(&s.player.name, &s.h.incoming().name, true) {
                    s.turn_away(slot, CONNECTION_NAME_IN_USE);
                    break 'done;
                }
            }
            if s.h.load_type(sim_world) == 2 {
                ok = false;
                for seat in LobbySeat::all() {
                    s.player = s.h.load_slot(seat, sim_world);
                    if s.h.same_name(&s.player.name, &s.h.incoming().name, false)
                        && s.player.fields.kind() == PlayerKind::Open
                    {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    s.turn_away(slot, CONNECTION_GAME_FULL);
                }
            }
        }
        if !ok {
            break 'done;
        }
        let mut found = None;
        // (the first seat is the host's)
        for seat in LobbySeat::all().skip(usize::from(slot != NetSlot::Host)) {
            s.player = s.h.load_slot(seat, sim_world);
            let kind = s.player.fields.kind();
            if s.multiplayer(sim_world) {
                // (a player whose connection the host gave up can come back to the seat)
                if !kind.is_person() && (kind != PlayerKind::Open || s.player.name.is_empty()) {
                    continue;
                }
            } else {
                if kind != PlayerKind::Open {
                    continue;
                }
                if s.h.load_type(sim_world) != 2 {
                    found = Some(seat);
                    break;
                }
            }
            if s.h.same_name(&s.player.name, &s.h.incoming().name, false) {
                found = Some(seat);
                break;
            }
        }
        let Some(seat) = found else {
            s.turn_away(slot, CONNECTION_GAME_FULL);
            break 'done;
        };
        // A client asks again when the answer was lost. It is answered again, with the seat it has.
        for other in LobbySeat::all() {
            if other != seat && s.send_to(other) == Some(slot) {
                break 'done;
            }
        }
        // A client that got no answer connects again: the seat goes from its first connection to the new one, and
        // nobody waits for the first any more. The seat of a player on another machine is taken.
        if let Some(held) = s.send_to(seat).filter(|&held| held != slot) {
            if !s.h.same_address(held, slot) {
                s.turn_away(slot, CONNECTION_GAME_FULL);
                break 'done;
            }
            s.h.unregister(held);
            s.h.erase_slot(seat);
        }
        s.h.respond(ConnectionReply { slot, error: CONNECTION_ACCEPTED as i32, seat: Some(seat), unregister: false });
        if !s.multiplayer(sim_world) {
            let load_type = s.h.load_type(sim_world);
            let loaded = PlayerKind::from_number(s.player.fields.loaded_type as u32);
            if load_type == 0 {
                s.player.fields.kind = s.h.incoming().fields.kind;
                let color = s.h.default_color(seat);
                s.player.fields.color = color as u32;
                s.player.name.clone_from(&s.h.incoming().name);
                let incoming = &s.h.incoming().fields;
                s.player.fields.team = incoming.team;
                s.player.fields.ping = incoming.ping;
                s.player.fields.is_ready = incoming.is_ready;
                s.player.fields.slot = seat.raw().into();
                s.player.fields.is_local = seat == LobbySeat::HOST;
            } else if load_type == 2 && loaded.is_person() {
                s.player.fields.set_kind(loaded);
            } else {
                s.player.fields.kind = s.h.incoming().fields.kind;
                s.player.name.clone_from(&s.h.incoming().name);
            }
        } else {
            if s.player.fields.kind() == PlayerKind::Open {
                // The same seat can hold a player or an observer depending on
                // the room size. Restore the role kept when the connection dropped.
                let observer = s.player.fields.loaded_type == PlayerKind::Observer as i32;
                s.player.fields.set_kind(if observer { PlayerKind::Observer } else { PlayerKind::Human });
                if s.h.load_type(sim_world) == 0 {
                    s.player.fields.loaded_type = PlayerKind::Open as i32;
                }
            }
            s.player.fields.is_ready = true;
        }
        s.h.insert_slot(seat, slot);
        s.h.current_ct();
        s.h.send_options(slot, sim_world);
        for other in LobbySeat::all() {
            if other != seat {
                s.other = s.h.load_slot(other, sim_world);
            } else {
                s.other = s.player.clone();
            }
            s.h.current_ct();
            s.h.send_player(&s.other, Some(slot), false);
            if let Some(line) = seat_of(&s.other) {
                s.h.lobby_player(line);
            }
        }
        let line = seat_of(&s.player);
        for other in LobbySeat::all() {
            if let Some(connected) = s.send_to(other) {
                s.h.send_player(&s.player, Some(connected), false);
                if let Some(line) = line {
                    s.h.lobby_player(line);
                }
            }
        }
        if let Some(connected) = line.and_then(|line| s.send_to(line)) {
            s.h.register(connected);
        }
        s.h.local_response(CONNECTION_PLAYER_JOINED, slot, Some(seat));
        if let Some(line) = line {
            s.h.store_slot(line, &s.player, sim_world);
        }
    }
    drop(pause_ping);
    drop(send_tick);
}

/// `EEServer::BootPlayer`: in a running game drops the player; the host leaving tells every client the host is gone;
/// in the lobby reopens the slot, tells the client why and stands in for its load response.
///
/// Several threads can remove the same player at once: the one that takes the seat does all of it, the others nothing.
///
/// Only an open lobby's options change, so only then does the caller need to bring the World.
pub fn boot<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    slot: NetSlot,
    booted: bool,
    exiting: bool,
    sim_world: Option<&mut crate::World>,
) {
    let in_game = s.game_state() != 2 && (s.game_state() != 0 || s.migrating()) && s.game_state() != 1;
    if in_game {
        s.h.remove_in_progress(slot, booted, exiting);
    } else if slot == NetSlot::Host {
        for seat in LobbySeat::all().skip(1) {
            if let Some(client) = s.send_to(seat) {
                s.turn_away(client, CONNECTION_HOST_GONE);
            }
        }
        let error = if exiting { CONNECTION_GAME_EXITING } else { CONNECTION_REMOVED_BY_HOST };
        s.h.local_response(error, NetSlot::Host, None);
    } else if let Some(seat) = s.h.take_seat(slot) {
        if let Some(sim_world) = sim_world.filter(|_| s.game_state() == 0) {
            s.player = s.h.load_slot(seat, sim_world);
            s.player.fields.is_ready = false;
            s.player.fields.is_local = false;
            // (a launched match keeps the seat for a client that comes back: `connection_request`)
            if s.h.load_type(sim_world) == 0 && s.multiplayer(sim_world) && booted {
                s.player.fields.loaded_type = s.player.fields.kind() as i32;
            } else if s.h.load_type(sim_world) == 0 {
                s.player.fields.loaded_type = PlayerKind::Open as i32;
                s.player.name.clear();
                s.player.fields.ping = 0.;
                let color = s.h.default_color(seat);
                s.player.fields.color = color as u32;
                s.player.fields.team = 0;
                s.player.fields.b36 = false;
                let citizens = s.h.citizens_default();
                s.player.fields.starting_citizens = citizens;
                s.player.fields.engine = ComputerEngine::Classic;
                s.player.fields.computer_difficulty = None;
            }
            s.player.fields.set_kind(PlayerKind::Open);
            s.h.send_player(&s.player, None, true);
            if let Some(line) = seat_of(&s.player) {
                s.h.lobby_player(line);
                s.h.store_slot(line, &s.player, sim_world);
            }
        }
        if exiting {
            s.h.respond(ConnectionReply { slot, error: CONNECTION_GAME_EXITING as i32, seat: None, unregister: false });
        } else if booted {
            s.h.respond(ConnectionReply {
                slot,
                error: CONNECTION_REMOVED_BY_HOST as i32,
                seat: None,
                unregister: false,
            });
        }
        if s.game_state() == 1 || s.game_state() == 2 {
            let m = match s.h.server(|t| t.load_state) {
                2 => Some(s.h.new_record(Kind::LoadMainScreenResponse, &[slot.raw().into(), 0xff])),
                1 => Some(s.h.new_record(Kind::StartLoadingResponse, &[slot.raw().into(), 0xff, 0])),
                _ => None,
            };
            if let Some(m) = m {
                s.h.local_input(m, Some(NetSlot::Host));
                s.h.server(|t| t.num_dropped_loaders = t.num_dropped_loaders.wrapping_add(1));
            }
        }
        s.h.unregister(slot);
    }
}

/// `EEServer::ExecuteRemovePlayer`: ours shows the booted or out-of-sync box and ends the game, another's is
/// announced in the chat log, unregistered and removed; the matching sound.
pub fn server_remove<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    leaver: Leaver,
    booted: bool,
    oos: bool,
    exiting: bool,
    sim_world: &mut crate::World,
) {
    if s.h.server(|t| t.has_left_game) {
        return;
    }
    match leaver {
        Leaver::Host => {
            s.h.server(|t| t.has_left_game = true);
            if exiting {
                s.h.cancel_game();
            } else {
                let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
                s.h.display(text, true, true);
            }
        }
        Leaver::Player(player) => {
            let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
            let p = s.h.player(player, sim_world);
            s.h.chat_player(text, p, sim_world);
            if !booted {
                // Not under the tick lock: the server takes that before the World, and this runs with the World held.
                if let Some(slot) = s.h.player_send_to(player, sim_world) {
                    s.h.unregister(slot);
                }
            }
            s.h.remove_player(player, sim_world);
        }
    }
    if !booted {
        let humans = i64::from(s.h.humans());
        s.h.set_humans(((humans - 1) & 0xff) as u8);
    }
    if !exiting {
        s.h.play_server_sound(oos);
    }
}

/// The connection quality of a ping's answer time (ms; half the round trip)
pub fn ping_quality(ping: u32) -> f32 {
    if ping > 750 {
        0.0
    } else if ping > 500 {
        0.2
    } else if ping > 250 {
        0.4
    } else if ping > 150 {
        0.6
    } else if ping > 50 {
        0.8
    } else {
        1.0
    }
}

/// The communications tick (the server's `ProcessSystemMessage`, the client's `HandleMessage`): its inputs for this
/// side to the physics with a physics tick, or to the lobby before the game (ticks to perform 0xff).
fn communications_tick<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    let count = s.h.input_count(m);
    let ticks = s.h.value(m, 1) & 0xff;
    if ticks != 0xff {
        let mut inputs = Vec::new();
        for i in 0..count {
            let input = s.h.input(m, i);
            if s.for_me(&input) {
                inputs.push(input);
            }
        }
        if !s.server {
            s.h.client(|t| t.current_physics_tick = t.current_physics_tick.wrapping_add(ticks as u32));
        }
        let checksum = u32::from(s.h.value(m, 3) != 0);
        let dump = u32::from(s.h.value(m, 4) != 0);
        let rate = s.h.value(m, 2) & 0xff;
        let tick = s.h.physics_tick([inputs.len() as u32, ticks as u32, checksum, dump, rate as u32]);
        s.h.queue(tick, inputs);
    } else {
        s.h.increment_cts();
        for i in 0..count {
            let input = s.h.input(m, i);
            if s.for_me(&input) {
                lobby_input(s, &input, sim_world);
            }
        }
    }
}

/// A player who comes back after a change of host gets the seat of a human who has none yet. The new host took the
/// players' numbers away when it took over, so a computer's seat, its own and one already taken again stay.
pub fn take_waiting_seat(player: &mut crate::world::Player, slot: NetSlot) -> bool {
    let waits = player.objects.human_player.is_some() && NetSlot::from_wire(player.rts.slot).is_none();
    if waits {
        player.rts.slot = slot.raw();
    }
    waits
}

/// `EEServer::ProcessSystemMessage`: ping answers (sent on as quality stats), communications ticks, join requests,
/// disconnections (the player removed), reconnections; load/save and lag messages execute.
pub fn system_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    match s.h.message_type(m) {
        Engine(EngineMessageKind::PlayerConnectionCheckResponse) => {
            let origin = s.h.origin(m);
            if let Some(seat) = LobbySeat::all().find(|&seat| origin.is_some() && s.send_to(seat) == origin) {
                let start = s.h.value(m, 0) as u32;
                let ping = s.h.time().wrapping_sub(start) / 2;
                let quality = ping_quality(ping);
                s.h.ping_stat(seat, quality, sim_world);
            }
        }
        Engine(EngineMessageKind::CommunicationsTick) => communications_tick(s, m, sim_world),
        Engine(EngineMessageKind::ClientConnectionRequest) => {
            s.h.take_request(m, sim_world);
        }
        Engine(EngineMessageKind::ClientDisconnectionNotification) => {
            let exiting = s.h.value(m, 0) != 0;
            if let Some(origin) = s.h.origin(m) {
                s.h.post_remove(origin, exiting, sim_world);
            }
        }
        Engine(EngineMessageKind::ClientReconnectionRequest) => {
            let player = PlayerId::from_index(s.h.value(m, 1));
            if let Some(origin) = s.h.origin(m) {
                if !player.is_some_and(|player| s.h.reconnect(player, origin, sim_world)) {
                    s.h.unregister(origin);
                }
            }
        }
        Game(Kind::LoadOrSaveGame | Kind::LagStatus) => {
            s.h.execute(m, sim_world);
        }
        _ => {}
    }
}

/// The messages that the machine of a player who joined sends. The host alone sends the others, or nobody does: the
/// development tools have no button any more. An order of a new type must be named here.
pub fn players_send(message_type: MessageKind) -> bool {
    let kind = match message_type {
        Game(kind) => kind,
        // (a pause is the engine's own request)
        Engine(kind) => return kind == EngineMessageKind::ClientRequestPause,
    };
    match kind {
        // the selection and the saved groups
        Kind::SelectUnit
        | Kind::AddUnitToSelectedGroup
        | Kind::RemoveUnitFromSelectedGroup
        | Kind::UnselectAllUnits
        | Kind::SelectUnits
        | Kind::AddUnitsToSelectedGroup
        | Kind::AddAndRemoveUnitsFromSelectedGroup
        | Kind::SelectPatrolGroup
        | Kind::AlwaysAddUnitToSelectedGroup
        | Kind::SavedGroupAddSelection
        | Kind::SavedGroupCreate
        | Kind::SavedGroupSelect
        | Kind::SavedGroupClear
        | Kind::SelectTheseUnits => true,
        // orders
        Kind::AttackUnit
        | Kind::PathTo
        | Kind::GatherResource
        | Kind::BuildUnit
        | Kind::RepairUnit
        | Kind::BuildWall
        | Kind::KillUnit
        | Kind::DropoffResource
        | Kind::SetRallyGoal
        | Kind::LoadTransport
        | Kind::UnloadTransport
        | Kind::Patrol
        | Kind::CastCalamity
        | Kind::ChangeFormation
        | Kind::Explore
        | Kind::LoadGarrison
        | Kind::SetAirportCommand
        | Kind::ReplantFarms
        | Kind::BuildGate
        | Kind::ClearAirportCommands
        | Kind::EnterShiftMode
        | Kind::ExitShiftMode
        | Kind::StopActiveGroup
        | Kind::LockUnlock
        | Kind::IncrementRallyTimer
        | Kind::SmartFarmers
        | Kind::ReturnToBase
        | Kind::HealUnit
        | Kind::ImmediateCargoUnload
        | Kind::SetUnitBehavior
        | Kind::AttackGround
        | Kind::ScrambleAircraft
        | Kind::Disband
        | Kind::SelfDestruct
        | Kind::PackUnpack
        | Kind::GoFanatic
        | Kind::JitManufacturing
        | Kind::ModCommand => true,
        // the player's own economy, civilization and diplomacy (a tribute's amounts leave the store when they are
        // chosen in the form, and come back when it closes)
        Kind::ResearchTechnology
        | Kind::RemoveTechnology
        | Kind::ImproveUnit
        | Kind::RemoveImprovement
        | Kind::ExchangeResources
        | Kind::CivUpgradesRequested
        | Kind::PayTribute
        | Kind::AddRemoveResources
        | Kind::SetDiplomaticStance => true,
        // chat, and cheat codes with what one of them sends
        Kind::InGameChat
        | Kind::SelectPlayerChatType
        | Kind::SelectCustomPlayerForChat
        | Kind::SendFlare
        | Kind::CheatCode
        | Kind::MakeWorldVisible => true,
        // the game's course: loading, speed, the answers to the host, the end. A cinematic is the host's alone to skip:
        // it ends for everybody.
        Kind::StartLoadingResponse
        | Kind::LoadPercent
        | Kind::LoadMainScreenResponse
        | Kind::LoadOrSaveGameResponse
        | Kind::GameSpeed
        | Kind::ReportStatistics
        | Kind::Resign => true,
        _ => false,
    }
}

/// Who runs a client's message, whatever the message says: the host alone for a request or an answer to it, every
/// machine (none) for all others. One that ran on a single machine would part its game from the others.
pub fn client_destination(message_type: MessageKind) -> Option<NetSlot> {
    match message_type {
        Game(Kind::CivUpgradesRequested | Kind::LoadMainScreenResponse | Kind::LoadOrSaveGameResponse) => {
            Some(NetSlot::Host)
        }
        _ => None,
    }
}

/// `EEServer::FilterPlayerInput`: drops what only the host may send ([`players_send`]); takes pause and join requests; when the host itself is removed it turns
/// into a client. Whether to pass the message on.
/// Only acquire the world for join requests and a joined player.
/// Ordinary input can be recorded synchronously from inside a world edit.
pub fn filter_input<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    m: &H::Msg,
    run_edit: impl FnOnce(&mut dyn FnMut(&mut crate::World) -> bool) -> bool,
) -> bool {
    let message_type = s.h.message_type(m);
    if s.h.origin(m) != Some(NetSlot::Host) && !players_send(message_type) {
        s.h.refuse(m);
        return false;
    }
    match message_type {
        Game(Kind::LoadOrSaveGameResponse) => {
            s.h.log_response(m);
            false
        }
        Engine(EngineMessageKind::ClientRequestPause) => {
            s.h.post_pause();
            false
        }
        Engine(EngineMessageKind::ClientConnectionRequestResponse) => {
            if s.h.destination(m) != Some(NetSlot::Host) {
                return true;
            }
            let error = i64::from(s.h.value(m, 0) as i32);
            if error == CONNECTION_REMOVED_BY_HOST || error == CONNECTION_GAME_EXITING {
                // the server is deleted here: nothing of it is touched after
                s.h.become_client();
                false
            } else if error == CONNECTION_PLAYER_JOINED {
                run_edit(&mut |sim_world| {
                    if !s.multiplayer(sim_world) {
                        s.h.push_setup(sim_world);
                    }
                    true
                })
            } else {
                false
            }
        }
        Engine(EngineMessageKind::ClientConnectionRequest) => run_edit(&mut |sim_world| {
            s.h.take_request(m, sim_world);
            false
        }),
        _ => true,
    }
}

/// `EEServer::PrepareLocalInput`, `EEClient::HandleUserInput`: stamps the local input with the fast-selection
/// number; a selection message takes a new number and runs at once.
pub fn local_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: &mut H::Msg, sim_world: &mut crate::World) {
    prepare_input(s, m, |edit| edit(sim_world));
}

/// Only fast selections need immediate access to the simulation. The selection's number changes only inside the World. Any
/// other order takes the number as it is and must not wait for the World: a tick can hold it for long.
pub fn prepare_input<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    m: &mut H::Msg,
    run_edit: impl FnOnce(&mut dyn FnMut(&mut crate::World)),
) {
    let message_type = s.h.message_type(m);
    if matches!(message_type, Game(kind) if selects(kind)) {
        if !s.migrating() {
            run_edit(&mut |sim_world| {
                let id = s.fast_id(true);
                s.h.set_fast_id(m, id);
                s.executing(true);
                s.h.execute_selection(m, sim_world);
                s.executing(false);
            });
        }
    } else if s.h.is_game(m) {
        let id = s.fast_id(false);
        s.h.set_fast_id(m, id);
    }
}

/// a lobby slot's full player information into `LobbyPlayer` (the record's members: slot 1, type 2, loaded type 3,
/// the name, ping 5, colour 6, team 7, citizens 8, ready 9, local 10, b36 11, engine 12), the server's order
fn player_from_record<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, r: &Record) {
    s.player.fields.color = r.i32(6) as u32;
    s.player.fields.kind = r.i32(2) as u32;
    s.player.fields.team = r.i32(7) as u32;
    s.player.name = s.h.record_name(m);
}

/// The game start (the start game message): the server starts its loop and pauses outside the game screen; the
/// client starts its own; humans without a slot are dropped (the server's only in a multiplayer session).
fn start_game<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    s.h.prepare_start(m, sim_world);
    if s.server {
        let humans = i64::from(s.h.humans());
        s.h.set_mp_session(humans != 1);
        s.h.resume_graphics();
        s.h.start_game();
        if !s.h.screen_active(sim_world) {
            s.h.pause_game();
        } else {
            s.h.start_physics(sim_world);
        }
        if s.h.mp_session() {
            drop_slotless(s, sim_world);
        }
    } else {
        s.h.set_mp_session(true);
        client_start_game(s, sim_world);
    }
}

/// The world's players from the first, Gaia left out. The caller stops at the count, which a removal can change.
fn world_seats() -> impl Iterator<Item = PlayerId> {
    (1..PlayerId::MAX_SLOTS).filter_map(PlayerId::from_index)
}

/// the humans without a slot dropped, each announced
fn drop_slotless<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &mut crate::World) {
    for id in world_seats() {
        if id.index() >= s.h.world_players(sim_world) as usize {
            break;
        }
        let player = s.h.player(id, sim_world);
        if player.is_some_and(|p| s.h.human(p, sim_world) && s.h.player_slot(p, sim_world).is_none()) {
            s.h.chat_player(IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME, player, sim_world);
            s.h.remove_player(id, sim_world);
        }
    }
}

/// `EEClient::HandleStartGame`: the graphics resumed, the physics loop started, the main game UI, the humans without
/// a slot dropped.
pub fn client_start_game<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &mut crate::World) {
    s.h.resume_graphics();
    s.h.start_physics(sim_world);
    drop_slotless(s, sim_world);
}

/// The player slot info (the player, its send-to slot, its firewall flag, its address) applied to the world's player
fn slot_info<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    let r = s.record(m);
    let player = PlayerId::new(r.u8(1));
    if let Some(p) = player.and_then(|player| s.h.player(player, sim_world)) {
        s.h.set_slot(p, NetSlot::from_wire(r.u8(2)), sim_world);
        if s.h.human(p, sim_world) {
            s.h.set_player_name(p, m, sim_world);
            s.h.set_firewall(p, r.bool(3), sim_world);
        }
    }
}

/// `EEServer::HandleLobbyInput`, `EEClient::HandleLobbyInput`: player info (the server also refreshes WON's game
/// info), the game start, a connection check (the client answers), a joined player, a player's slot
/// info; the options and player info from others and the rest execute.
fn lobby_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    let message_type = s.h.message_type(m);
    match message_type {
        Game(Kind::FullPlayerInformation) => {
            let origin = s.h.origin(m);
            if s.server {
                if origin != Some(NetSlot::Host) {
                    let r = s.record(m);
                    player_from_record(s, m, &r);
                    let ping = r.f32_bits(5);
                    s.player.fields.starting_citizens = r.i32(8) as u32;
                    s.player.fields.loaded_type = r.i32(3);
                    s.player.fields.is_ready = r.bool(9);
                    s.player.fields.is_local = r.bool(10);
                    s.player.fields.b36 = r.bool(11);
                    s.player.fields.slot = r.i32(1) as u32;
                    let Some(seat) = seat_of(&s.player) else { return };
                    s.other = s.h.load_slot(seat, sim_world);
                    s.player.fields.engine = s.other.fields.engine; // port: the host's choice
                    s.player.fields.computer_difficulty = s.other.fields.computer_difficulty; // port: the host's
                    s.player.fields.ping = f32::from_bits(ping);
                    let local = seat == LobbySeat::HOST || s.send_to(seat) == Some(NetSlot::Host);
                    s.player.fields.is_local = local;
                    s.h.store_slot(seat, &s.player, sim_world);
                    s.h.lobby_player(seat);
                }
            } else if origin != s.h.my_send_to_slot() {
                let r = s.record(m);
                player_from_record(s, m, &r);
                s.player.fields.ping = f32::from_bits(r.f32_bits(5));
                s.player.fields.loaded_type = r.i32(3);
                s.player.fields.starting_citizens = r.i32(8) as u32;
                // (a negative number is past every count)
                s.player.fields.engine = ComputerEngine::among(r.i32(12) as u32, s.h.engine_choices());
                s.player.fields.computer_difficulty = u8::try_from(r.i32(13)).ok(); // port: -1 the game's
                s.player.fields.b36 = r.bool(11);
                s.player.fields.is_ready = r.bool(9);
                s.player.fields.slot = r.i32(1) as u32;
                let ui_slot = s.h.client(|t| i32::from(t.ui_slot_number));
                s.player.fields.is_local = r.i32(1) == ui_slot;
                let Some(seat) = seat_of(&s.player) else { return };
                s.h.store_slot(seat, &s.player, sim_world);
                s.h.slot_update(seat, &s.player.fields, sim_world);
            }
        }
        Engine(EngineMessageKind::StartGame) => start_game(s, m, sim_world),
        Engine(EngineMessageKind::PlayerConnectionCheck) if !s.server => {
            let start = s.h.value(m, 0);
            s.h.check_response(start as u32);
        }
        Engine(EngineMessageKind::ClientConnectionRequestResponse) => {
            if i64::from(s.h.value(m, 0) as i32) == CONNECTION_PLAYER_JOINED {
                s.h.lobby_form();
            }
        }
        Game(Kind::PlayerInformation | Kind::GameOptions) => {
            let origin = s.h.origin(m);
            let mine = if s.server { Some(NetSlot::Host) } else { s.h.my_send_to_slot() };
            if origin != mine {
                s.h.execute(m, sim_world);
            }
        }
        Game(Kind::PlayerSlotInfo) => slot_info(s, m, sim_world),
        _ => {
            s.h.execute(m, sim_world);
        }
    }
}

/// `EEServer::HandleReconnectWaitTimedOut`: the game restarts with this host: the humans' migration slots, the new
/// host announced, the restart.
pub fn reconnect_wait_timed_out<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &crate::World) {
    let ct = s.h.current_ct();
    s.h.set_lowest_cts(ct.wrapping_sub(1));
    let players = s.h.world_players(sim_world) as usize;
    for id in world_seats().take_while(|id| id.index() < players) {
        let player = s.h.player(id, sim_world);
        if let Some(p) = player.filter(|&p| s.h.has_human(p, sim_world)) {
            let id = s.h.player_id(p, sim_world);
            let slot = NetSlot::to_wire(s.h.player_slot(p, sim_world));
            let m = s.h.new_record(Kind::MigrationSlotInfo, &[i64::from(id.raw()), i64::from(slot)]);
            s.h.local_input(m, None);
        }
    }
    let humans = i64::from(s.h.humans());
    s.h.set_mp_session(humans != 1);
    s.h.chat_text(IDS_NEW_HOST_ESTABLISHED);
    s.h.host_migrated();
    let m = s.h.new_record(Kind::GameRestarting, &[]);
    s.h.local_input(m, None);
    s.h.start_game();
}

/// One bit per player in the wire message's 16-bit status. Gaia has no bit.
pub fn lag_bit(player: PlayerId) -> u16 {
    player.raw().checked_sub(1).map_or(0, |bit| 1u16 << bit)
}

/// `EEServer::ReportLaggers`: in multiplayer on the main game form the lagging players as a bit mask (when it changed
/// or forced), else in the lobby their count.
pub fn report_laggers<H: SessHost + ?Sized>(h: &mut H, slots: &[NetSlot], flag: bool, sim_world: &crate::World) {
    let mut s = Session::new(h, true);
    let mut mask: u16 = 0;
    if s.h.mp_session() {
        if s.h.shows_game() {
            for &slot in slots {
                if let Some(p) = s.h.player_by_slot(slot, sim_world) {
                    let id = s.h.player_id(p, sim_world);
                    mask |= lag_bit(id);
                }
            }
            if mask != s.h.server(|t| t.lag_mask) || flag {
                s.h.server(|t| t.lag_mask = mask);
                let m = s.h.new_record(Kind::LagStatus, &[mask as i64, flag as i64]);
                s.h.send_all(m);
            }
        }
    } else if s.game_state() == 0 || s.game_state() == 1 {
        let m = s.h.new_record(Kind::LagStatus, &[slots.len() as i64, flag as i64]);
        s.h.send_all(m);
    }
}

/// `EEServer::SendPlayerSlotInfo`: every human player's network slot, address and firewall flag, when more than one
/// human is left.
pub fn send_slot_info<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &crate::World) {
    let humans = i64::from(s.h.humans());
    let dropped = s.h.server(|t| i64::from(t.num_dropped_loaders));
    if humans - dropped <= 1 {
        return;
    }
    let players = s.h.world_players(sim_world) as usize;
    for id in world_seats().take_while(|id| id.index() < players) {
        let player = s.h.player(id, sim_world);
        if let Some(p) = player.filter(|&p| s.h.has_human(p, sim_world)) {
            for seat in LobbySeat::all() {
                s.player = s.h.load_slot(seat, sim_world);
                if !s.h.player_name_matches(&s.player.name, p, sim_world) {
                    continue;
                }
                if !s.player.fields.kind().is_person() {
                    continue;
                }
                let send_slot = s.send_to(seat);
                s.h.slot_info(id, send_slot);
                break;
            }
        }
    }
}

// ---- the client (EEClient.cpp) ----

/// `EEClient::SetConnectionState`: 0 could not connect (back to the game list), 1 connecting, 4 connecting with
/// retries.
pub fn connection_state<H: SessHost + ?Sized>(s: &mut Session<H>, state: i64, sim_world: &crate::World) {
    match state {
        0 => {
            if s.multiplayer(sim_world) {
                s.h.client(|t| t.accepted = Some(false));
            } else {
                s.h.close_form();
                s.h.display(IDS_COULD_NOT_CONNECT_TO_SELECTED, false, true);
            }
        }
        1 => {
            if !s.multiplayer(sim_world) {
                s.h.display(IDS_CONNECTING_TO_SERVER, false, false);
            }
        }
        4 => {
            s.h.close_form();
            s.h.retry(IDS_CONNECTING_TO_SERVER);
        }
        _ => {}
    }
}

/// `EEClient::ExecuteRemovePlayer`: the host's starts the server migration, ours shows the booted or out-of-sync box
/// and cancels the game, anyone else's is announced and removed; the matching sound.
pub fn client_remove<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    leaver: Leaver,
    oos: bool,
    exiting: bool,
    sim_world: &mut crate::World,
) {
    if s.h.client(|t| t.was_booted) || s.h.client(|t| t.has_left_game) {
        return;
    }
    match leaver {
        Leaver::Host => {
            if oos {
                let p = s.h.player_by_slot(NetSlot::Host, sim_world);
                s.h.chat_player(IDS_HOST_IS_OUT_OF_SYNCH, p, sim_world);
            }
            if !s.h.client(|t| t.allow_server_migration) {
                s.h.client(|t| t.is_server_lost = true);
            }
            connection_lost(s, sim_world);
        }
        Leaver::Player(player) if u32::from(player.raw()) == s.h.player_number() => {
            if exiting {
                s.h.client(|t| t.has_left_game = true);
                s.h.cancel_game();
            } else {
                s.h.client(|t| t.ignore_connection_timeout = true);
                s.h.client(|t| t.was_booted = true);
                s.h.client(|t| t.has_left_game = true);
                let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
                s.h.display(text, true, true);
            }
        }
        Leaver::Player(player) => {
            let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
            let p = s.h.player(player, sim_world);
            s.h.chat_player(text, p, sim_world);
            s.h.remove_player(player, sim_world);
        }
    }
    if !exiting {
        s.h.load_sound(oos);
    }
}

/// The client's answer to a connection response's error: the string and the way it leaves (a refusal while
/// joining, a removal, the host gone), or None (accepted; or the error has no case)
pub fn refusal(error: i64, joining: bool) -> Option<(i64, Leave)> {
    if joining {
        return match error {
            CONNECTION_NAME_IN_USE => Some((IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME, Leave::Show)),
            CONNECTION_BAD_CHECKSUM => Some((IDS_ONE_OR_MORE_OF_YOUR_FILES, Leave::Show)),
            CONNECTION_GAME_FULL => Some((IDS_NO_OPEN_SLOTS_LEFT_IN_GAME, Leave::Show)),
            CONNECTION_VERSION_MISMATCH => Some((IDS_TO_JOIN_THIS_GAME_YOU, Leave::Versions)),
            // the game in progress also under the code the host sends (a fix: the original had no case for either
            // while joining and left the player waiting)
            CONNECTION_GAME_IN_PROGRESS | CONNECTION_GAME_IN_PROGRESS_AS_SENT => {
                Some((IDS_GAME_IS_IN_PROGRESS, Leave::Show))
            }
            _ => None,
        };
    }
    match error {
        CONNECTION_REMOVED_BY_HOST => Some((IDS_SERVER_HAS_REMOVED_YOU_FROM_GAME, Leave::Boot)),
        CONNECTION_HOST_GONE => Some((IDS_HOST_OF_THIS_GAME_HAS_GONE, Leave::Boot)),
        CONNECTION_GAME_IN_PROGRESS => Some((IDS_GAME_IS_IN_PROGRESS, Leave::Versions)),
        CONNECTION_GAME_EXITING => Some((0, Leave::Quiet)),
        _ => None,
    }
}

/// `EEClient::HandleMessage`: connection responses (the lobby, or a refusal shown), reconnection, communications
/// ticks; load/save and lag messages execute at once.
pub fn client_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: &H::Msg, sim_world: &mut crate::World) {
    match s.h.message_type(m) {
        Engine(EngineMessageKind::ClientReconnectionRequestResponse) => {
            let tick = s.h.value(m, 2);
            s.h.set_cts_in_physics(tick as u32);
            s.h.set_ct(tick as u32);
            s.h.cts_in_physics(); // the original reads it and drops it
            s.h.current_ct();
        }
        Engine(EngineMessageKind::CommunicationsTick) => communications_tick(s, m, sim_world),
        // the host's word to the player it removed, who gets no further tick; the others' removals come in one
        Engine(EngineMessageKind::RemovePlayer) => {
            let [player, oos, exiting] = [0, 1, 2].map(|i| s.h.value(m, i) as u8);
            if let Some(leaver @ Leaver::Player(player)) = Leaver::from_wire(player) {
                if u32::from(player.raw()) == s.h.player_number() {
                    client_remove(s, leaver, oos != 0, exiting != 0, sim_world);
                }
            }
        }
        Engine(EngineMessageKind::ClientConnectionRequestResponse) => {
            let error = i64::from(s.h.value(m, 0) as i32);
            if error == CONNECTION_ACCEPTED {
                let ui_slot = s.h.value(m, 1) & 0xff;
                s.h.client(|t| t.ui_slot_number = ui_slot as u8);
                s.h.set_local_out(false);
                if s.multiplayer(sim_world) {
                    s.h.client(|t| t.accepted = Some(true));
                } else {
                    s.h.open_setup();
                }
                let tick = s.h.value(m, 3);
                s.h.set_cts_in_physics(tick as u32);
                s.h.set_ct(tick as u32);
                s.h.cts_in_physics();
            } else if s.h.client(|t| i64::from(t.ui_slot_number)) == 0xff {
                if s.multiplayer(sim_world) {
                    s.h.client(|t| t.accepted = Some(false));
                } else if let Some((text, how)) = refusal(error, true) {
                    s.h.leave(text, how, m, sim_world);
                }
            } else if let Some((text, how)) = refusal(error, false) {
                s.h.leave(text, how, m, sim_world);
            }
        }
        Game(Kind::LoadOrSaveGame | Kind::LagStatus) => {
            s.h.execute(m, sim_world);
        }
        Game(Kind::ToggleDayNight | Kind::SnapToDaylight) => {
            s.h.execute(m, sim_world);
        }
        _ => {}
    }
}

/// `EEClient::HandleConnectionTimeoutWarning`: the host was silent for another ten seconds. A game without other
/// machines has its host in this process, and that says nothing until the game ticks, however long its player reads
/// the introduction: no countdown there. Nor for a player who has left or was removed: the host has nothing more to
/// say to it.
pub fn connection_silent<H: SessHost + ?Sized>(s: &mut Session<H>, remaining: u32, sim_world: &crate::World) {
    if s.multiplayer(sim_world) && !s.h.client(|t| t.has_left_game) {
        s.h.timeout_warning(remaining);
    }
}

/// `EEClient::HandleConnectionLost`: in a game the server migration (if allowed); after loading the game cancelled;
/// in the lobby back to the game list.
pub fn connection_lost<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &mut crate::World) {
    if s.h.client(|t| t.current_physics_tick) > 0 {
        if s.h.client(|t| t.allow_server_migration) {
            s.h.chat_text(IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT);
            s.h.sleep(500);
            s.h.post_migration(sim_world);
        }
    } else if !s.h.client(|t| t.has_left_game) {
        if s.h.client(|t| t.has_loaded) {
            s.h.client(|t| t.server_lost_after_loading = true);
            s.h.client(|t| t.has_left_game = true);
            s.h.cancel_game();
        } else if s.h.shows_setup() {
            s.h.post_boot(IDS_HOST_OF_THIS_GAME_HAS_GONE as i32, sim_world);
            s.h.disconnect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The connection with this number.
    fn net(number: u8) -> NetSlot {
        NetSlot::from_wire(number).expect("a machine's number")
    }

    fn seat(index: usize) -> LobbySeat {
        LobbySeat::from_index(index).expect("a line of the lobby")
    }

    #[derive(Debug, PartialEq)]
    enum Event {
        Refuse(u64),
        Execute(u64),
        Queue(u64, Vec<u64>),
        LogResponse(u64),
        Broadcast(u64),
        FastId(u64, u8),
        Selection(u64),
        BecomeClient,
        Leave(i64, Leave, u64),
    }
    type LockLog = std::rc::Rc<std::cell::RefCell<Vec<(Lock, bool)>>>;
    struct RecordedGuard(LockLog, Lock);

    impl Drop for RecordedGuard {
        fn drop(&mut self) {
            self.0.borrow_mut().push((self.1, false));
        }
    }

    struct Script {
        events: Vec<Event>,
        records: Vec<(Kind, Vec<i64>)>,
        responses: Vec<ConnectionReply>,
        sent_players: Vec<(LobbyPlayer, Option<NetSlot>)>,
        registered: Option<NetSlot>,
        unregistered: Option<NetSlot>,
        /// The server's real tick lock, for a test with a second thread.
        tick_lock: Option<std::sync::Arc<std::sync::Mutex<()>>>,
        saved_player: Option<(LobbySeat, LobbyPlayer)>,
        slots: [Option<NetSlot>; 16],
        open_slot: Option<LobbySeat>,
        new_message: u64,
        tick: Option<[u32; 5]>,
        inputs: Vec<u64>,
        destination: Option<NetSlot>,
        origin: Option<NetSlot>,
        message_type: MessageKind,
        /// The message is an order of the game, not one of the engine's.
        is_game: bool,
        player_number: u32,
        shown: Vec<i64>,
        values: [usize; 5],
        version_match: bool,
        multiplayer: bool,
        /// The countdowns shown for a silent host.
        warnings: Vec<u32>,
        playing: bool,
        incoming: LobbyPlayer,
        checksum: u32,
        locks: LockLog,
        client: EeClientFields,
        server: EeServerFields,
    }

    impl SessHost for Script {
        type Msg = u64;
        fn record_bytes(&self, _: &u64) -> [u8; EE_NETMSG_RECORD_BYTES] {
            [0; EE_NETMSG_RECORD_BYTES]
        }
        fn server<R>(&mut self, edit: impl FnOnce(&mut EeServerFields) -> R) -> R {
            edit(&mut self.server)
        }
        fn client<R>(&mut self, edit: impl FnOnce(&mut EeClientFields) -> R) -> R {
            edit(&mut self.client)
        }
        type Guard = RecordedGuard;

        fn acquire(&mut self, lock: Lock) -> RecordedGuard {
            if let Some(tick) = self.tick_lock.as_ref().filter(|_| lock == Lock::CommunicationsTick) {
                drop(tick.lock().unwrap());
            }
            self.locks.borrow_mut().push((lock, true));
            RecordedGuard(self.locks.clone(), lock)
        }
        fn multiplayer_game(&self, _: &crate::World) -> bool {
            self.multiplayer
        }
        fn load_type(&self, _: &crate::World) -> u32 {
            0
        }
        fn game_state(&self) -> u8 {
            0
        }
        fn default_color(&self, _: LobbySeat) -> i32 {
            0
        }
        fn citizens_default(&self) -> u32 {
            0
        }
        fn version_match(&self) -> bool {
            self.version_match
        }
        fn binary_checksum(&self) -> u32 {
            self.checksum
        }
        fn current_ct(&self) -> u32 {
            0
        }
        fn cts_in_physics(&self) -> u32 {
            0
        }
        fn humans(&self) -> u8 {
            0
        }
        fn mp_session(&self) -> bool {
            self.playing
        }
        fn player_number(&self) -> u32 {
            self.player_number
        }
        fn my_send_to_slot(&self) -> Option<NetSlot> {
            Some(net(0))
        }
        fn world_players(&self, sim_world: &crate::World) -> u32 {
            0
        }
        fn time(&self) -> u32 {
            0
        }
        fn screen_active(&self, sim_world: &crate::World) -> bool {
            false
        }
        fn engine_choices(&self) -> u32 {
            0
        }
        fn shows_game(&self) -> bool {
            self.playing
        }
        fn shows_setup(&self) -> bool {
            self.playing
        }
        fn send_to_slot(&self, seat: LobbySeat) -> Option<NetSlot> {
            self.slots[seat.index()]
        }
        /// (each ten connections are one machine's)
        fn same_address(&self, slot: NetSlot, other: NetSlot) -> bool {
            slot.raw() / 10 == other.raw() / 10
        }
        fn player_send_to(&self, _: PlayerId, _sim_world: &crate::World) -> Option<NetSlot> {
            Some(net(0))
        }
        fn default_player(&self) -> LobbyPlayer {
            LobbyPlayer::default()
        }
        fn incoming(&self) -> &LobbyPlayer {
            &self.incoming
        }
        fn load_slot(&self, slot: LobbySeat, _: &crate::World) -> LobbyPlayer {
            if let Some((_, player)) = self.saved_player.as_ref().filter(|(saved, _)| *saved == slot) {
                return player.clone();
            }
            let mut p = LobbyPlayer::default();
            p.fields.set_kind(if self.open_slot == Some(slot) { PlayerKind::Open } else { PlayerKind::Human });
            p.fields.slot = slot.raw().into();
            p.name = format!("Player {}", slot.raw()).into_bytes();
            p
        }
        fn store_slot(&mut self, seat: LobbySeat, player: &LobbyPlayer, _: &mut crate::World) {
            self.saved_player = Some((seat, player.clone()));
        }
        fn same_name(&self, a: &[u8], b: &[u8], ignore: bool) -> bool {
            if ignore {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        }
        fn player_name_matches(&self, _: &[u8], _: PlayerHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn record_name(&self, _: &u64) -> Vec<u8> {
            Vec::new()
        }
        fn send_player(&mut self, player: &LobbyPlayer, slot: Option<NetSlot>, _: bool) {
            self.sent_players.push((player.clone(), slot));
        }
        fn slot_update(&mut self, _: LobbySeat, _: &EeAppOptionsPlayerFields, _sim_world: &mut crate::World) {}

        fn respond(&mut self, reply: ConnectionReply) {
            self.responses.push(reply);
        }
        fn local_response(&mut self, _: i64, _: NetSlot, _: Option<LobbySeat>) {}
        fn send_options(&mut self, _: NetSlot, _: &crate::World) {}
        fn new_record(&mut self, kind: Kind, values: &[i64]) -> u64 {
            self.records.push((kind, values.to_vec()));
            self.new_message
        }
        fn ping_stat(&mut self, _: LobbySeat, _: f32, _: &crate::World) {}
        fn slot_info(&mut self, _: PlayerId, _: Option<NetSlot>) {}
        fn physics_tick(&mut self, values: [u32; 5]) -> u64 {
            self.tick = Some(values);
            self.new_message
        }
        fn check_response(&mut self, _: u32) {}

        fn message_type(&mut self, _: &u64) -> MessageKind {
            self.message_type
        }
        fn origin(&mut self, _: &u64) -> Option<NetSlot> {
            self.origin
        }
        fn destination(&mut self, _: &u64) -> Option<NetSlot> {
            self.destination
        }
        fn value(&mut self, _: &u64, index: u32) -> usize {
            self.values[index as usize]
        }
        fn input_count(&mut self, _: &u64) -> usize {
            self.inputs.len()
        }
        fn input(&mut self, _: &u64, index: usize) -> u64 {
            self.inputs[index]
        }
        fn refuse(&mut self, m: &u64) {
            self.events.push(Event::Refuse(*m));
        }
        fn execute(&mut self, m: &u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Execute(*m));
        }
        fn queue(&mut self, tick: u64, inputs: Vec<u64>) {
            self.events.push(Event::Queue(tick, inputs));
        }
        fn log_response(&mut self, m: &u64) {
            self.events.push(Event::LogResponse(*m));
        }
        fn broadcast(&mut self, m: &mut u64) {
            self.events.push(Event::Broadcast(*m));
        }
        fn send_all(&mut self, _: u64) {}
        fn set_fast_id(&mut self, m: &mut u64, id: u8) {
            self.events.push(Event::FastId(*m, id));
        }
        fn is_game(&mut self, _: &u64) -> bool {
            self.is_game
        }
        fn local_input(&mut self, _: u64, _: Option<NetSlot>) {}
        fn take_request(&mut self, _: &u64, _: &mut crate::World) {}

        fn player(&mut self, _: PlayerId, _: &crate::World) -> Option<PlayerHandle> {
            None
        }
        fn player_by_slot(&mut self, slot: NetSlot, _sim_world: &crate::World) -> Option<PlayerHandle> {
            self.playing.then(|| PlayerHandle::fixture(usize::from(slot.raw()) + 10))
        }
        fn human(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn player_slot(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> Option<NetSlot> {
            Some(net(0))
        }
        fn has_human(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn player_id(&mut self, player: PlayerHandle, _sim_world: &crate::World) -> PlayerId {
            PlayerId::from_index(player.fixture_tag() - 10).unwrap()
        }
        fn set_slot(&mut self, _: PlayerHandle, _: Option<NetSlot>, _sim_world: &mut crate::World) {}
        fn set_firewall(&mut self, _: PlayerHandle, _: bool, _sim_world: &mut crate::World) {}
        fn set_player_name(&mut self, _: PlayerHandle, _: &u64, _: &mut crate::World) {}
        fn reconnect(&mut self, player: PlayerId, slot: NetSlot, sim_world: &mut crate::World) -> bool {
            sim_world.player_mut(player).is_some_and(|player| take_waiting_seat(player, slot))
        }
        fn remove_player(&mut self, _: PlayerId, _sim_world: &mut crate::World) {}
        fn execute_selection(&mut self, m: &u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Selection(*m));
        }

        fn set_ct(&mut self, _: u32) {}
        fn set_cts_in_physics(&mut self, _: u32) {}
        fn increment_cts(&mut self) {}
        fn set_mp_session(&mut self, _: bool) {}
        fn set_humans(&mut self, _: u8) {}
        fn register(&mut self, slot: NetSlot) {
            self.registered = Some(slot);
        }
        fn unregister(&mut self, slot: NetSlot) {
            self.unregistered = Some(slot);
        }
        fn clear_slots(&mut self) {
            self.slots = [None; 16];
        }
        fn insert_slot(&mut self, seat: LobbySeat, slot: NetSlot) {
            // (as the server's seats: one that is held stays with its connection)
            self.slots[seat.index()].get_or_insert(slot);
        }
        fn erase_slot(&mut self, seat: LobbySeat) {
            self.slots[seat.index()] = None;
        }
        fn take_seat(&mut self, slot: NetSlot) -> Option<LobbySeat> {
            let index = self.slots.iter().position(|&held| held == Some(slot))?;
            self.slots[index] = None;
            LobbySeat::from_index(index)
        }
        fn remove_in_progress(&mut self, _: NetSlot, _: bool, _: bool) {}
        fn start_game(&mut self) {}
        fn pause_game(&mut self) {}
        fn become_client(&mut self) {
            self.events.push(Event::BecomeClient);
        }
        fn set_lowest_cts(&mut self, _: u32) {}
        fn disconnect(&mut self) {}
        fn set_local_out(&mut self, _: bool) {}
        fn sleep(&mut self, _: u32) {}
        fn prepare_start(&mut self, _: &u64, _sim_world: &mut crate::World) {}
        fn resume_graphics(&mut self) {}
        fn start_physics(&mut self, _sim_world: &mut crate::World) {}

        fn lobby_player(&mut self, _: LobbySeat) {}
        fn post_remove(&mut self, _: NetSlot, _: bool, _sim_world: &mut crate::World) {}
        fn post_boot(&mut self, _: i32, _sim_world: &mut crate::World) {}
        fn post_migration(&mut self, _sim_world: &mut crate::World) {}
        fn post_pause(&mut self) {}
        fn display(&mut self, text: i64, _: bool, _: bool) {
            self.shown.push(text);
        }
        fn chat_player(&mut self, _: i64, _: Option<PlayerHandle>, _sim_world: &crate::World) {}
        fn chat_text(&mut self, _: i64) {}
        fn timeout_warning(&mut self, remaining: u32) {
            self.warnings.push(remaining);
        }
        fn close_form(&mut self) {}
        fn open_setup(&mut self) {}
        fn push_setup(&mut self, _sim_world: &mut crate::World) {}
        fn cancel_game(&mut self) {}
        fn lobby_form(&mut self) {}
        fn host_migrated(&mut self) {}
        fn retry(&mut self, _: i64) {}
        fn leave(&mut self, text_id: i64, how: Leave, message: &u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Leave(text_id, how, *message));
        }
        fn play_server_sound(&mut self, _: bool) {}
        fn load_sound(&mut self, _: bool) {}
    }
    fn script() -> Script {
        Script {
            events: Vec::new(),
            records: Vec::new(),
            responses: Vec::new(),
            sent_players: Vec::new(),
            registered: None,
            unregistered: None,
            tick_lock: None,
            saved_player: None,
            slots: [None; 16],
            open_slot: None,
            new_message: 0,
            tick: None,
            inputs: Vec::new(),
            origin: Some(net(0)),
            destination: Some(net(0)),
            message_type: Engine(EngineMessageKind::AddPlayerResponse),
            is_game: false,
            player_number: 0,
            shown: Vec::new(),
            values: [0; 5],
            version_match: false,
            multiplayer: false,
            warnings: Vec::new(),
            playing: false,
            incoming: LobbyPlayer::default(),
            checksum: 0,
            locks: LockLog::default(),

            client: client_record(),
            server: server_record(),
        }
    }

    #[test]
    fn a_removal_names_the_host_or_a_player() {
        assert_eq!(Leaver::from_wire(0xfe), Some(Leaver::Host));
        assert_eq!(Leaver::from_wire(2), Some(Leaver::Player(PlayerId::new(2).unwrap())));
        assert_eq!([17, 0xff].map(Leaver::from_wire), [None; 2]);
    }

    #[test]
    fn lag_reports_send_the_slot_count_in_the_lobby_and_player_bits_in_game() {
        let sim_world = &mut crate::World::new();
        let mut lobby = script();
        report_laggers(&mut lobby, &[net(4), net(7)], false, sim_world);
        report_laggers(&mut lobby, &[], true, sim_world);
        assert_eq!(lobby.records, [(Kind::LagStatus, vec![2, 0]), (Kind::LagStatus, vec![0, 1])]);
        let mut game = script();
        game.playing = true;
        report_laggers(&mut game, &[net(4), net(7), net(4)], false, sim_world);
        assert_eq!(game.records, [(Kind::LagStatus, vec![0x48, 0])]);
        report_laggers(&mut game, &[net(1), net(9), net(16)], true, sim_world);
        assert_eq!(game.records.last(), Some(&(Kind::LagStatus, vec![0x8101, 1])));
    }

    #[test]
    fn the_tables() {
        assert_eq!(ping_quality(0), 1.0);
        assert_eq!(ping_quality(50), 1.0);
        assert_eq!(ping_quality(51), 0.8);
        assert_eq!(ping_quality(150), 0.8);
        assert_eq!(ping_quality(250), 0.6);
        assert_eq!(ping_quality(500), 0.4);
        assert_eq!(ping_quality(750), 0.2);
        assert_eq!(ping_quality(751), 0.0);
        assert_eq!(lag_bit(PlayerId::new(1).unwrap()), 1);
        assert_eq!(lag_bit(PlayerId::new(8).unwrap()), 0x80);
        assert_eq!(lag_bit(PlayerId::new(9).unwrap()), 0x100);
        assert_eq!(lag_bit(PlayerId::new(16).unwrap()), 0x8000);
        assert_eq!(lag_bit(PlayerId::GAIA), 0);
        assert_eq!(refusal(CONNECTION_NAME_IN_USE, true), Some((IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME, Leave::Show)));
        assert_eq!(refusal(CONNECTION_GAME_IN_PROGRESS_AS_SENT, true), Some((IDS_GAME_IS_IN_PROGRESS, Leave::Show)));
        assert_eq!(refusal(CONNECTION_GAME_IN_PROGRESS, false), Some((IDS_GAME_IS_IN_PROGRESS, Leave::Versions)));
        assert_eq!(refusal(CONNECTION_GAME_IN_PROGRESS_AS_SENT, false), None);
        assert_eq!(refusal(CONNECTION_GAME_EXITING, false), Some((0, Leave::Quiet)));
        assert_eq!(refusal(CONNECTION_REMOVED_BY_HOST, true), None);
    }

    /// The client's receive thread reports a silent host every ten seconds, ticking or not.
    #[test]
    fn only_a_host_on_another_machine_gets_the_silence_countdown() {
        let mut h = script();
        let silence = |h: &mut Script| {
            for remaining in [65_000, 55_000, 45_000] {
                connection_silent(&mut Session::new(h, false), remaining, &crate::World::new());
            }
        };
        silence(&mut h);
        assert!(h.warnings.is_empty(), "the host of a game without other machines is this process");
        h.multiplayer = true;
        silence(&mut h);
        assert_eq!(h.warnings, [65_000, 55_000, 45_000]);
        h.client.has_left_game = true;
        silence(&mut h);
        assert_eq!(h.warnings.len(), 3, "a player who was removed waits for no host");
    }

    /// The host sends the removal to the removed player by itself: it gets no further tick to read it in.
    #[test]
    fn a_player_out_of_sync_is_told_and_waits_for_the_host_no_longer() {
        let mut h = script();
        (h.multiplayer, h.player_number, h.message_type) = (true, 3, Engine(EngineMessageKind::RemovePlayer));
        h.values = [2, 1, 0, 1, 0];
        client_message(&mut Session::new(&mut h, false), &9, &mut crate::World::new());
        assert!(h.shown.is_empty() && !h.client.was_booted, "another player's removal comes in a tick");
        h.values[0] = 3;
        for _ in 0..3 {
            client_message(&mut Session::new(&mut h, false), &9, &mut crate::World::new());
        }
        assert_eq!(h.shown, [IDS_YOU_ARE_OUT_OF_SYNCH], "told once, however many copies come");
        assert!(h.client.was_booted && h.client.has_left_game && h.client.ignore_connection_timeout);
    }

    #[test]
    fn a_wrong_version_is_refused_and_unregistered() {
        // multiplayer, the version different: one response, the slot unregistered, the locks left in reverse
        let mut h = script();
        h.multiplayer = true;
        connection_request(&mut Session::new(&mut h, true), net(3), 0x1234, &mut crate::World::new());
        assert_eq!(
            h.responses,
            [ConnectionReply { slot: net(3), error: CONNECTION_VERSION_MISMATCH as i32, seat: None, unregister: true }]
        );
        assert_eq!(
            *h.locks.borrow(),
            vec![
                (Lock::CommunicationsTick, true),
                (Lock::Ping, true),
                (Lock::Ping, false),
                (Lock::CommunicationsTick, false),
            ]
        );
    }

    #[test]
    fn a_join_sends_the_complete_lobby_in_order_before_publishing_the_new_player() {
        let mut h = script();
        h.version_match = true;
        h.open_slot = Some(seat(4));
        h.incoming.name = b"Robin".to_vec();
        h.incoming.fields.set_kind(PlayerKind::Human);
        h.incoming.fields.team = 3;
        h.incoming.fields.ping = 0.25;
        h.incoming.fields.is_ready = true;
        connection_request(&mut Session::new(&mut h, true), net(7), 0, &mut crate::World::new());
        assert_eq!(
            h.responses,
            [ConnectionReply {
                slot: net(7),
                error: CONNECTION_ACCEPTED as i32,
                seat: Some(seat(4)),
                unregister: false
            }]
        );
        assert_eq!(h.registered, Some(net(7)));
        let mut expected = h.incoming;
        expected.fields.slot = 4;
        assert_eq!(h.sent_players.len(), 17);
        for (index, (player, slot)) in h.sent_players[..16].iter().enumerate() {
            assert_eq!(player.fields.slot, index as u32);
            assert_eq!(*slot, Some(net(7)));
        }
        assert_eq!(h.sent_players[4], (expected.clone(), Some(net(7))));
        assert_eq!(h.sent_players[16], (expected.clone(), Some(net(7))));
        assert_eq!(h.saved_player, Some((seat(4), expected)));
    }

    /// The joiner's request is on its way as soon as the host has launched, and the host's own can come after it. It took
    /// the joiner's seat, and a player without one is dropped at the start.
    #[test]
    fn a_launched_match_seats_the_host_and_a_client_in_either_order() {
        for order in [[(0, NetSlot::Host), (1, net(7))], [(1, net(7)), (0, NetSlot::Host)]] {
            let mut h = script();
            h.version_match = true;
            h.multiplayer = true;
            h.slots = [None; 16];
            for (lobby, slot) in order {
                h.incoming.name = format!("Player {lobby}").into_bytes();
                connection_request(&mut Session::new(&mut h, true), slot, 0, &mut crate::World::new());
            }
            assert_eq!(h.slots[..3], [Some(NetSlot::Host), Some(net(7)), None], "{order:?}");
        }
    }

    #[test]
    fn a_client_that_asks_again_is_answered_with_the_seat_it_has() {
        let mut h = script();
        (h.version_match, h.multiplayer, h.slots) = (true, true, [None; 16]);
        for (name, answers) in [("Player 1", 1), ("Player 1", 2), ("Player 2", 2)] {
            h.incoming.name = name.into();
            connection_request(&mut Session::new(&mut h, true), net(7), 0, &mut crate::World::new());
            assert_eq!(h.slots[..4], [None, Some(net(7)), None, None], "{name}");
            assert_eq!(h.responses.len(), answers, "{name}");
            assert!(h.responses.iter().all(|r| (r.error, r.seat) == (CONNECTION_ACCEPTED as i32, Some(seat(1)))));
        }
    }

    /// A launched match whose seats are free, and a request to join it as the player `name`.
    fn launched() -> Script {
        let mut h = script();
        (h.version_match, h.multiplayer, h.slots) = (true, true, [None; 16]);
        h
    }

    fn asks(h: &mut Script, name: &str, slot: NetSlot) {
        h.incoming.name = name.into();
        connection_request(&mut Session::new(h, true), slot, 0, &mut crate::World::new());
    }

    #[test]
    fn a_full_match_maps_all_fifteen_clients_by_name_before_the_host_arrives() {
        let mut h = launched();
        for i in (1..LobbySeat::COUNT).rev() {
            let peer = net((LobbySeat::COUNT - 1 - i) as u8);
            asks(&mut h, &format!("Player {i}"), peer);
            assert_eq!(h.responses.last().unwrap().seat, Some(seat(i)));
        }
        asks(&mut h, "Player 0", NetSlot::Host);
        let full =
            std::array::from_fn(|i| Some(if i == 0 { NetSlot::Host } else { net((LobbySeat::COUNT - 1 - i) as u8) }));
        assert_eq!(h.slots, full);
        asks(&mut h, "Uninvited", net(15));
        assert_eq!(h.responses.last().unwrap().error, CONNECTION_GAME_FULL as i32);
        assert_eq!(h.slots, full);
    }

    #[test]
    fn resetting_a_network_lobby_opens_every_seat() {
        for seat in LobbySeat::all() {
            let mut player = EeAppOptionsPlayerFields::default();
            player.set_kind(PlayerKind::Closed);
            reset_slot(&mut player, seat, seat.raw() as u32, 5, true);
            assert_eq!(player.kind(), PlayerKind::Open);
            assert_eq!(player.slot, seat.raw() as u32);
        }
    }

    /// The answer to a client's first request was lost, and it connects again.
    #[test]
    fn a_client_that_connects_again_gets_its_seat() {
        let mut h = launched();
        asks(&mut h, "Player 1", net(7));
        asks(&mut h, "Player 1", net(8));
        assert_eq!(h.slots[..3], [None, Some(net(8)), None]);
        assert_eq!(h.unregistered, Some(net(7)), "nobody waits for the first connection");
        assert_eq!(h.registered, Some(net(8)));
        assert!(h.responses.iter().all(|r| (r.error, r.seat) == (CONNECTION_ACCEPTED as i32, Some(seat(1)))));
    }

    #[test]
    fn a_seat_is_not_given_to_another_machine() {
        let mut h = launched();
        asks(&mut h, "Player 0", NetSlot::Host);
        asks(&mut h, "Player 1", net(7));
        let seats = h.slots;
        for name in ["Player 1", "Player 0"] {
            asks(&mut h, name, net(17));
            assert_eq!((h.slots, h.unregistered), (seats, None), "{name}: the players stay");
            assert_eq!(h.registered, Some(net(7)), "{name}: the refused connection has nothing here");
            let refusal =
                ConnectionReply { slot: net(17), error: CONNECTION_GAME_FULL as i32, seat: None, unregister: true };
            assert_eq!(h.responses.last(), Some(&refusal), "{name}");
        }
    }

    /// The host gave the silent connection up before the client connected again.
    #[test]
    fn a_client_that_was_given_up_can_come_back() {
        for (line, kind) in [
            (1, PlayerKind::Human),
            (3, PlayerKind::Observer),
            (8, PlayerKind::Observer),
            (15, PlayerKind::Human),
            (15, PlayerKind::Observer),
        ] {
            let mut h = launched();
            let name = format!("Player {line}");
            let mut player = h.load_slot(seat(line), &crate::World::new());
            player.fields.set_kind(kind);
            h.saved_player = Some((seat(line), player));
            asks(&mut h, &name, net(7));
            boot(&mut Session::new(&mut h, true), net(7), true, false, Some(&mut crate::World::new()));
            assert_eq!(h.slots, [None; 16]);
            assert_eq!(
                h.saved_player.as_ref().unwrap().1.fields.kind(),
                PlayerKind::Open,
                "the game can start without it"
            );
            asks(&mut h, &name, net(8));
            assert_eq!(h.slots[seat(line).index()], Some(net(8)), "{name}");
            let (_, player) = h.saved_player.unwrap();
            assert_eq!((player.fields.kind(), player.fields.is_ready, player.name), (kind, true, name.into()));
        }
    }

    /// A player who left has no seat any more.
    #[test]
    fn a_client_that_left_does_not_come_back() {
        let mut h = launched();
        asks(&mut h, "Player 1", net(7));
        boot(&mut Session::new(&mut h, true), net(7), false, false, Some(&mut crate::World::new()));
        asks(&mut h, "Player 1", net(8));
        assert_eq!(h.slots, [None; 16]);
        assert_eq!(h.responses.last().map(|r| r.error), Some(CONNECTION_GAME_FULL as i32));
    }

    #[test]
    fn a_full_game_is_refused() {
        // a single player lobby, every slot a human with another name: no name in use, no open slot
        let mut h = script();
        h.version_match = true;
        h.checksum = 0x1234;
        connection_request(&mut Session::new(&mut h, true), net(2), 0x1234, &mut crate::World::new());
        assert_eq!(
            h.responses,
            [ConnectionReply { slot: net(2), error: CONNECTION_GAME_FULL as i32, seat: None, unregister: true }]
        );
    }

    #[test]
    fn ordinary_input_passes_without_a_second_world_borrow() {
        let mut h = script();
        h.message_type = Game(Kind::PathTo);
        assert!(filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit")));
    }

    /// Player 1 is the new host, 2 and 3 were in the game, 4 is a computer.
    #[test]
    fn a_returning_player_gets_only_a_seat_that_waits() {
        let mut world = crate::World::new();
        for (index, slot, human) in [(1, Some(NetSlot::Host), true), (2, None, true), (3, None, true), (4, None, false)]
        {
            let mut player = Box::new(crate::world::Player::new());
            player.rts.slot = NetSlot::to_wire(slot);
            if human {
                player.objects.human_player = Some(crate::ids::PlayerHandle::fixture(1));
            }
            assert!(world.set_player(PlayerId::new(index).unwrap(), player).is_none());
        }
        // (the player asked for, the connection, whether it is taken)
        for (index, slot, taken) in
            [(1, 0, false), (4, 0, false), (2, 0, true), (2, 1, false), (3, 1, true), (0, 2, false), (99, 2, false)]
        {
            let mut h = script();
            (h.message_type, h.origin, h.values[1]) =
                (Engine(EngineMessageKind::ClientReconnectionRequest), Some(net(slot)), index);
            system_message(&mut Session::new(&mut h, true), &77, &mut world);
            assert_eq!(h.unregistered, (!taken).then_some(net(slot)), "player {index}, connection {slot}");
        }
        let slots = [1, 2, 3, 4].map(|i| NetSlot::from_wire(world.player(PlayerId::new(i).unwrap()).unwrap().rts.slot));
        assert_eq!(slots, [Some(NetSlot::Host), Some(net(0)), Some(net(1)), None]);
    }

    #[test]
    fn only_the_host_sets_the_game_s_options() {
        for message_type in [Game(Kind::GameOptions), Game(Kind::FullGameOptions)] {
            for (origin, passed) in [(NetSlot::Host, true), (net(0), false), (net(1), false)] {
                let mut h = script();
                (h.message_type, h.origin) = (message_type, Some(origin));
                let edit = |_: &mut dyn FnMut(&mut crate::World) -> bool| panic!("unexpected world edit");
                assert_eq!(filter_input(&mut Session::new(&mut h, true), &77, edit), passed);
                assert_eq!(h.events.is_empty(), passed);
            }
        }
    }

    #[test]
    fn only_the_host_removes_players() {
        for origin in [net(0), net(1)] {
            let mut h = script();
            (h.message_type, h.origin, h.destination) =
                (Engine(EngineMessageKind::ClientConnectionRequestResponse), Some(origin), Some(NetSlot::Host));
            h.values[0] = CONNECTION_REMOVED_BY_HOST as usize;
            assert!(!filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit")));
            assert_eq!(h.events, [Event::Refuse(77)]);
        }
        for (origin, passed) in [(NetSlot::Host, true), (net(0), false), (net(1), false)] {
            let mut h = script();
            (h.message_type, h.origin) = (Engine(EngineMessageKind::RemovePlayer), Some(origin));
            let edit = |_: &mut dyn FnMut(&mut crate::World) -> bool| panic!("unexpected world edit");
            assert_eq!(filter_input(&mut Session::new(&mut h, true), &77, edit), passed);
            assert_eq!(h.events.is_empty(), passed);
        }
    }

    #[test]
    fn only_the_host_asks_for_a_save() {
        let mut h = script();
        h.message_type = Game(Kind::LoadOrSaveGame);
        assert!(!filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit")));
        assert_eq!(h.events, [Event::Refuse(77)]);
    }

    /// Every type there is, as a client's and as the host's own. A type that is new here is refused until it is named
    /// in `players_send`.
    #[test]
    fn a_client_s_message_is_taken_only_if_players_send_its_type() {
        let mut taken = Vec::new();
        for message_type in (0..=u8::MAX).filter_map(MessageKind::from_byte) {
            let mut h = script();
            (h.message_type, h.origin) = (message_type, Some(net(3)));
            let passed = filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit"));
            let refused = h.events == [Event::Refuse(77)];
            assert!(!(passed && !h.events.is_empty()), "{message_type:?}: {:?}", h.events);
            if !refused {
                taken.push(message_type.byte());
            }
        }
        #[rustfmt::skip]
        let sent = [
            0x39,
            0x44, 0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x4e, 0x4f,
            0x50, 0x51, 0x52, 0x53, 0x55, 0x56, 0x57, 0x59, 0x5c, 0x5e, 0x5f,
            0x61, 0x66, 0x67, 0x68,
            0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7b, 0x7d, 0x7e,
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8e, 0x8f,
            0x90, 0x92, 0x93, 0x94, 0x95, 0x96, 0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9e, 0x9f,
            0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xab, 0xac, 0xad, 0xae,
            0xb0,
        ];
        assert_eq!(taken, sent);
        // the host's own of the same types are not asked
        for message_type in [
            Game(Kind::LoadOrSaveGame),
            Engine(EngineMessageKind::CommunicationsTick),
            Engine(EngineMessageKind::StartGame),
            Game(Kind::StartLoading),
            Game(Kind::PlayerSlotInfo),
            Game(Kind::AttackPlayers),
            Game(Kind::LoadMainScreen),
            Game(Kind::ComputerAi),
            Game(Kind::EndCinematic),
        ] {
            let mut h = script();
            (h.message_type, h.origin) = (message_type, Some(NetSlot::Host));
            assert!(filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit")));
        }
    }

    #[test]
    fn every_machine_runs_a_client_s_order() {
        let host_only =
            [Kind::CivUpgradesRequested, Kind::LoadMainScreenResponse, Kind::LoadOrSaveGameResponse].map(Game);
        for kind in (0..=u8::MAX).filter_map(MessageKind::from_byte) {
            let runs = host_only.contains(&kind).then_some(NetSlot::Host);
            assert_eq!(client_destination(kind), runs, "{kind:?}");
        }
    }

    /// The server's send thread delivers a tick to the host under the tick lock and needs the World for it. The physics
    /// thread executes a player's removal with the World held, so it must not ask for the tick lock.
    #[test]
    fn a_player_leaves_while_the_server_delivers_a_tick() {
        use std::sync::{mpsc, Arc, Mutex};
        let (tick, world) = (Arc::new(Mutex::new(())), Arc::new(Mutex::new(())));
        let (done, finished) = mpsc::channel();
        let (held, world_held) = mpsc::channel();
        let (delivering, tick_held) = mpsc::channel();
        let physics = (tick.clone(), world.clone(), done.clone());
        std::thread::spawn(move || {
            let (tick, world, done) = physics;
            let _world = world.lock().unwrap();
            held.send(()).unwrap();
            tick_held.recv().unwrap();
            let mut h = script();
            h.tick_lock = Some(tick);
            let leaver = Leaver::from_wire(2).expect("a player's number");
            server_remove(&mut Session::new(&mut h, true), leaver, false, false, false, &mut crate::World::new());
            assert_eq!(h.unregistered, Some(net(0)));
            done.send("removal").unwrap();
        });
        std::thread::spawn(move || {
            world_held.recv().unwrap();
            let _tick = tick.lock().unwrap();
            delivering.send(()).unwrap();
            let _world = world.lock().unwrap();
            done.send("tick").unwrap();
        });
        for _ in 0..2 {
            finished
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("the removal and the tick wait for each other");
        }
    }

    #[test]
    fn the_host_removed_becomes_a_client_and_stops() {
        let mut h = script();
        (h.message_type, h.origin) = (Engine(EngineMessageKind::ClientConnectionRequestResponse), Some(NetSlot::Host));
        h.destination = Some(NetSlot::Host);
        h.values[0] = CONNECTION_REMOVED_BY_HOST as usize;
        assert!(!filter_input(&mut Session::new(&mut h, true), &77, |_| panic!("unexpected world edit")));
        assert_eq!(h.events.last(), Some(&Event::BecomeClient));
    }

    #[test]
    fn a_refusal_while_joining_leaves() {
        let sim_world = &mut crate::World::new();
        for (error, text, how) in [
            (CONNECTION_BAD_CHECKSUM, IDS_ONE_OR_MORE_OF_YOUR_FILES, Leave::Show),
            (CONNECTION_VERSION_MISMATCH, IDS_TO_JOIN_THIS_GAME_YOU, Leave::Versions),
        ] {
            let mut h = script();
            h.message_type = Engine(EngineMessageKind::ClientConnectionRequestResponse);
            h.values[0] = error as usize;
            h.client.ui_slot_number = 0xff;
            client_message(&mut Session::new(&mut h, false), &9, sim_world);
            assert_eq!(h.events, [Event::Leave(text, how, 9)]);
        }
    }

    #[test]
    fn a_selection_takes_a_new_id() {
        let sim_world = &mut crate::World::new();
        let mut h = script();
        h.message_type = Game(Kind::SelectUnits);
        h.client.fast_selection_id = 0xff;
        h.server.fast_selection_id = 7;
        local_input(&mut Session::new(&mut h, false), &mut 5, sim_world);
        assert_eq!(h.client.fast_selection_id, 0);
        assert!(!h.client.is_executing_selection);
        assert_eq!(h.server.fast_selection_id, 7);
        assert_eq!(h.events, [Event::FastId(5, 0), Event::Selection(5)]);
    }

    /// The physics thread holds the World for a whole tick. The UI thread's orders are stamped meanwhile: they never ask
    /// for the World. Only a selection does.
    #[test]
    fn an_order_is_stamped_while_a_tick_has_the_world() {
        for server in [false, true] {
            let mut h = script();
            (h.message_type, h.is_game) = (Game(Kind::PathTo), true);
            (h.client.fast_selection_id, h.server.fast_selection_id) = (4, 7);
            prepare_input(&mut Session::new(&mut h, server), &mut 5, |_| panic!("an order asked for the World"));
            assert_eq!(h.events, [Event::FastId(5, if server { 7 } else { 4 })]);
            assert_eq!((h.client.fast_selection_id, h.server.fast_selection_id), (4, 7));
        }
        let mut h = script();
        h.message_type = Game(Kind::SelectUnits);
        let mut asked = false;
        prepare_input(&mut Session::new(&mut h, true), &mut 5, |_| asked = true);
        assert!(asked && h.events.is_empty(), "a selection changes nothing before it has the World");
    }

    #[test]
    fn client_tick_wraps_the_physics_clock_and_uses_the_wire_bytes() {
        let sim_world = &mut crate::World::new();
        let mut h = script();
        h.client.current_physics_tick = u32::MAX - 1;
        h.values = [0, 0x103, 0x113, 1, 1];
        communications_tick(&mut Session::new(&mut h, false), &55, sim_world);
        assert_eq!(h.client.current_physics_tick, 1);
        assert_eq!(h.tick, Some([0, 3, 1, 1, 19]));
    }

    #[test]
    fn physics_tick_preserves_wire_fields_and_queues_its_inputs_after_it() {
        let sim_world = &mut crate::World::new();
        for server in [true, false] {
            let mut h = script();
            h.inputs = vec![71];
            h.destination = None;
            h.values = [0, 3, 19, 1, 0];
            h.new_message = 70;
            communications_tick(&mut Session::new(&mut h, server), &55, sim_world);
            assert_eq!(h.tick, Some([1, 3, 1, 0, 19]));
            assert_eq!(h.events, [Event::Queue(70, vec![71])]);
        }
    }
}

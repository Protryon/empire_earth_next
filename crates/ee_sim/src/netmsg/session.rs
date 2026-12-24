//! The game's lock-step server and client (`EEServer.cpp`, `EEClient.cpp`; game messages round 6): the connection
//! handling (the join request's refusals and acceptance, the boots, the removals), the lobby's slots and players, the
//! communications ticks' inputs, the edict votes, the laggers, the slot info, the host migration's restart and the
//! client responses. The host provides the world, lobby, UI and engine calls.
//!
//! Each session keeps private copies of its lobby players. A new connection
//! brings its own name and version and cannot overwrite a nested call's slots.

use crate::app::options_fields::{EeAppOptionsPlayerFields, PlayerKind};
use crate::ids::PlayerHandle;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;

/// Session synchronization points. Pausing ping is paired with restarting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    CommunicationsTick,
    WriteOptions,
    WriteWorld,
    Ping,
    SlotSearch,
    Removal,
    FastSelection,
    PhysicsQueue,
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
    pub slot: u8,
    pub error: i32,
    pub send_to: u8,
    pub lobby_slot: u8,
    pub unregister: bool,
}

pub struct ResponseSlots {
    pub send_to: i64,
    pub lobby: i64,
    pub origin: u8,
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

pub(crate) const SLOT_SERVER: u8 = 0xfe;
const SLOT_NONE: u8 = 0xff;
const FORM_MAIN_GAME: i64 = 11;
const FORM_LOBBY: i64 = 26;

// the message types read here
const NE_CONNECTION_REQUEST: u8 = 0x22;
const NE_CONNECTION_RESPONSE: u8 = 0x23;
const NE_DISCONNECTION: u8 = 0x24;
const NE_COMMUNICATIONS_TICK: u8 = 0x26;
const NE_CONNECTION_CHECK: u8 = 0x29;
const NE_CONNECTION_CHECK_RESPONSE: u8 = 0x2a;
const NE_START_GAME: u8 = 0x2d;
const NE_RECONNECTION_REQUEST: u8 = 0x37;
const NE_RECONNECTION_RESPONSE: u8 = 0x38;
const NE_REQUEST_PAUSE: u8 = 0x39;
const MSG_EDICT_PROPOSAL: u8 = 0x41;
const MSG_EDICT_VOTE: u8 = 0x42;
const MSG_NEW_EDICT_ENACTED: u8 = 0x43;
const MSG_FULL_PLAYER_INFORMATION: u8 = 0x5b;
const MSG_GAME_OPTIONS: u8 = 0x60;
const MSG_TOGGLE_DAY_NIGHT: u8 = 0x62;
const MSG_SNAP_TO_DAYLIGHT: u8 = 0x63;
const MSG_LOAD_OR_SAVE: u8 = 0x64;
const MSG_PLAYER_SLOT_INFO: u8 = 0x6a;
const MSG_MIGRATION_SLOT_INFO: u8 = 0x7c;
const MSG_GAME_RESTARTING: u8 = 0x91;
const MSG_LOAD_MAIN_SCREEN_RESPONSE: u8 = 0x98;
const MSG_LOAD_OR_SAVE_RESPONSE: u8 = 0x9a;
const MSG_START_LOADING_RESPONSE: u8 = 0x5e;
const MSG_LAG_STATUS: u8 = 0xa8;
const MSG_PLAYER_INFORMATION: u8 = 0xaa;

/// The selection messages: they take a new selection id and run at once (`PrepareLocalInput`, `HandleUserInput`).
const SELECTION_TYPES: [u8; 11] = [0x48, 0x49, 0x4a, 0x4b, 0x4e, 0x4f, 0x50, 0x76, 0x82, 0x84, 0x96];

use crate::records::{EeClientFields, EeServerFields};
pub fn server_record() -> EeServerFields {
    EeServerFields {
        mVoted: [false; 256],
        mVoteEdict: 0,
        mYesVotes: 0,
        mNoVotes: 0,
        mLagMask: 0,
        mNumVotes: 0,
        mNumLoadResponses: 0,
        mLoadState: 0,
        mNumDroppedLoaders: 0,
        mFastSelection: [0; 16],
        mU348: 0,
        mFastSelectionID: 0,
        mIsExecutingSelection: false,
        mIsMigrating: false,
        mHasLeftGame: false,
    }
}

pub fn client_record() -> EeClientFields {
    EeClientFields {
        mHasLeftGame: false,
        mUISlotNumber: 0,
        mFastSelection: [0; 16],
        mUF2: 0,
        mFastSelectionID: 0,
        mIsExecutingSelection: false,
        mIsMigrating: false,
        mAllowServerMigration: false,
        mIgnoreConnectionTimeout: false,
        mIsServerLost: false,
        mHasLoaded: false,
        mServerLostAfterLoading: false,
        mWasBooted: false,
    }
}

/// The host as the bodies see it (the game's session frame; the tests': a script).
pub trait SessHost {
    /// Snapshot the fixed payload before any further dispatch into the game.
    fn record_bytes(&self, message: u64) -> [u8; EE_NETMSG_RECORD_BYTES];
    /// The callback borrows only the live tail. Release it before any other host call.
    fn server<R>(&mut self, edit: impl FnOnce(&mut EeServerFields) -> R) -> R;
    fn client<R>(&mut self, edit: impl FnOnce(&mut EeClientFields) -> R) -> R;
    /// The guard owns its synchronization target across reentrant host calls.
    type Guard;
    fn acquire(&mut self, lock: Lock) -> Self::Guard;
    fn multiplayer_game(&self) -> bool;
    fn load_type(&self) -> u32;
    fn game_state(&self) -> u8;
    fn default_color(&self, index: usize) -> i32;
    fn citizens_default(&self) -> u32;
    fn version_match(&self) -> bool;
    fn binary_checksum(&self) -> u32;
    fn current_ct(&self) -> u32;
    fn cts_in_physics(&self) -> u32;
    fn humans(&self) -> u8;
    fn mp_session(&self) -> bool;
    fn player_number(&self) -> u32;
    fn current_pt(&self) -> u32;
    fn my_send_to_slot(&self) -> u8;
    fn num_players(&self) -> u8;
    fn world_players(&self, sim_world: &crate::World) -> u32;
    fn time(&self) -> u32;
    fn screen_active(&self, sim_world: &crate::World) -> bool;
    fn engine_choices(&self) -> u32;
    fn form_is_current(&self, form: i64) -> bool;
    fn send_to_slot(&self, slot: u8) -> u8;
    /// Whether two clients' connections come from one machine.
    fn same_address(&self, slot: u8, other: u8) -> bool;
    fn player_send_to(&self, slot: u8, sim_world: &crate::World) -> u8;
    fn default_player(&self) -> LobbyPlayer;
    fn incoming(&self) -> &LobbyPlayer;
    fn load_slot(&self, slot: usize) -> LobbyPlayer;
    fn store_slot(&mut self, slot: usize, player: &LobbyPlayer);
    fn same_name(&self, a: &[u8], b: &[u8], ignore_case: bool) -> bool;
    fn player_name_matches(&self, name: &[u8], player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn record_name(&self, message: u64) -> Vec<u8>;
    fn send_player(&mut self, player: &LobbyPlayer, slot: u8, from_server: bool);
    fn slot_update(&mut self, slot: u8, player: &EeAppOptionsPlayerFields, sim_world: &mut crate::World);

    // Connection responses and message creation

    fn respond(&mut self, reply: ConnectionReply);
    fn local_response(&mut self, error: i64, slots: ResponseSlots);
    fn send_options(&mut self, slot: u8);
    fn new_record(&mut self, message_type: u8, values: &[i64]) -> u64;
    fn ping_stat(&mut self, slot: u8, quality: f32);
    fn slot_info(&mut self, player: u8, send_to: u8);
    fn physics_tick(&mut self, values: [u32; 5]) -> u64;
    fn check_response(&mut self, id: u32);

    // Network messages and selection ordering

    fn message_type(&mut self, m: u64) -> u8;
    fn origin(&mut self, m: u64) -> u8;
    fn destination(&mut self, m: u64) -> u8;
    fn value(&mut self, m: u64, index: u32) -> usize;
    fn input_count(&mut self, m: u64) -> usize;
    fn input(&mut self, m: u64, index: usize) -> u64;
    fn retain(&mut self, m: u64);
    fn release(&mut self, m: u64);
    /// Releases a client's message that is not taken, and notes it in the game log.
    fn refuse(&mut self, m: u64);
    fn execute(&mut self, m: u64, sim_world: &mut crate::World);
    fn queue(&mut self, m: u64);
    fn log_response(&mut self, m: u64);
    fn broadcast(&mut self, m: u64);
    fn send_all(&mut self, m: u64);
    fn set_fast_id(&mut self, m: u64, id: u8);
    fn is_game(&mut self, m: u64) -> bool;
    fn local_input(&mut self, m: u64, slot: u8);
    fn take_request(&mut self, m: u64);

    // Player lookups and world updates

    fn player(&mut self, index: usize, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn player_by_slot(&mut self, slot: i64, sim_world: &crate::World) -> Option<PlayerHandle>;
    fn human(&mut self, player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn player_slot(&mut self, player: PlayerHandle, sim_world: &crate::World) -> u8;
    fn has_human(&mut self, player: PlayerHandle, sim_world: &crate::World) -> bool;
    fn player_id(&mut self, player: PlayerHandle, sim_world: &crate::World) -> u32;
    fn set_slot(&mut self, player: PlayerHandle, slot: u8, sim_world: &mut crate::World);
    fn set_firewall(&mut self, player: PlayerHandle, behind: bool, sim_world: &mut crate::World);
    fn set_player_name(&mut self, player: PlayerHandle, m: u64, world: &mut crate::World);
    /// Player `index` back in the game as `slot`, if its seat waits for it ([`take_waiting_seat`]).
    fn reconnect(&mut self, index: usize, slot: u8, sim_world: &mut crate::World) -> bool;
    fn remove_player(&mut self, index: u32, sim_world: &mut crate::World);
    fn execute_selection(&mut self, m: u64, sim_world: &mut crate::World);

    // Session lifecycle

    fn set_ct(&mut self, tick: u32);
    fn set_cts_in_physics(&mut self, tick: u32);
    fn increment_cts(&mut self);
    fn set_mp_session(&mut self, active: bool);
    fn set_humans(&mut self, count: u8);
    fn set_pt(&mut self, tick: u32);
    fn register(&mut self, slot: u8);
    fn unregister(&mut self, slot: u8);
    fn clear_slots(&mut self);
    fn insert_slot(&mut self, lobby: u8, slot: u8);
    fn erase_slot(&mut self, lobby: u8);
    fn remove_in_progress(&mut self, slot: u8, booted: bool, exiting: bool);
    fn start_game(&mut self);
    fn pause_game(&mut self);
    fn become_client(&mut self);
    fn set_lowest_cts(&mut self, tick: u32);
    fn disconnect(&mut self);
    fn set_local_out(&mut self, out: bool);
    fn sleep(&mut self, ms: u32);
    fn prepare_start(&mut self, m: u64, sim_world: &mut crate::World);
    fn resume_graphics(&mut self);
    fn start_physics(&mut self, sim_world: &mut crate::World);

    // Lobby and game UI

    fn lobby_player(&mut self, slot: i64);
    fn post_remove(&mut self, slot: u8, exiting: bool, sim_world: &mut crate::World);
    fn post_boot(&mut self, text: i32, sim_world: &mut crate::World);
    fn post_migration(&mut self, sim_world: &mut crate::World);
    fn post_pause(&mut self);
    fn display(&mut self, text: i64, cancel: bool, flag: bool);
    fn chat_player(&mut self, text_id: i64, player: Option<PlayerHandle>, sim_world: &crate::World);
    fn chat_text(&mut self, text_id: i64);
    /// The silent host's countdown in the chat, `remaining` milliseconds before the connection counts as lost.
    fn timeout_warning(&mut self, remaining: u32);
    fn close_form(&mut self);
    fn open_form(&mut self, id: i64, sim_world: &mut crate::World);
    fn push_form(&mut self, id: i64, sim_world: &mut crate::World);
    fn cancel_game(&mut self);
    fn lobby_form(&mut self);
    fn host_migrated(&mut self);
    fn connect_status(&mut self, connected: bool);
    fn retry(&mut self, text: i64);
    fn leave(&mut self, text_id: i64, how: Leave, message: u64, sim_world: &mut crate::World);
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
            self.h.server(|t| t.mIsMigrating)
        } else {
            self.h.client(|t| t.mIsMigrating)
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
            self.h.server(|t| next(&mut t.mFastSelectionID))
        } else {
            self.h.client(|t| next(&mut t.mFastSelectionID))
        }
    }
    fn executing(&mut self, on: bool) {
        if self.server {
            self.h.server(|t| t.mIsExecutingSelection = on)
        } else {
            self.h.client(|t| t.mIsExecutingSelection = on)
        }
    }
    fn record(&mut self, m: u64) -> Record {
        let message_type = self.h.message_type(m);
        let bytes = self.h.record_bytes(m);
        Record { message_type, bytes }
    }
    fn multiplayer(&mut self) -> bool {
        self.h.multiplayer_game()
    }
    fn send_to(&mut self, lobby_slot: i64) -> u8 {
        self.h.send_to_slot(lobby_slot as u8)
    }
    fn game_state(&mut self) -> u8 {
        self.h.game_state()
    }
    fn for_me(&mut self, input: u64) -> bool {
        let slot = self.h.destination(input);
        if slot == SLOT_NONE {
            return true;
        }
        if self.server {
            slot == SLOT_SERVER
        } else {
            slot == self.h.my_send_to_slot()
        }
    }
}

/// A game message's record (`EEMRecord::mRecord`) read by member (1 = the first after the selection id).
struct Record {
    message_type: u8,
    bytes: [u8; crate::netmsg::records::EE_NETMSG_RECORD_BYTES],
}

impl Record {
    fn raw(&self, index: u32) -> u64 {
        let f = crate::netmsg::records::record_member(self.message_type, index);
        let mut v = [0u8; 8];
        let n = (f.size as usize).min(8);
        v[..n].copy_from_slice(&self.bytes[f.offset as usize..f.offset as usize + n]);
        u64::from_le_bytes(v)
    }
    fn i32(&self, index: u32) -> i32 {
        self.raw(index) as i32
    }
    fn u8(&self, index: u32) -> u8 {
        self.raw(index) as u8
    }
    fn u16(&self, index: u32) -> u16 {
        self.raw(index) as u16
    }
    fn bool(&self, index: u32) -> bool {
        self.raw(index) as u8 != 0
    }
    /// a float member's bits
    fn f32_bits(&self, index: u32) -> u32 {
        self.raw(index) as u32
    }
}

// ---- the server (EEServer.cpp) ----

/// The seats of a launched match's players; its observers sit after them.
const LAUNCHED_PLAYERS: i64 = 8;

/// `EEServer::ProcessConnectionRequest`: refuses a wrong version or checksum, a closed game, a name in use or a full
/// game; else gives the client a slot and sends it the options and players (the join request's player is
/// `SessHost::incoming`).
pub fn connection_request<H: SessHost + ?Sized>(s: &mut Session<H>, slot: i64, checksum: i64) {
    let mut ok = true;
    let send_tick = s.h.acquire(Lock::CommunicationsTick);
    let options_write = s.h.acquire(Lock::WriteOptions);
    let pause_ping = s.h.acquire(Lock::Ping);
    let slot_search = s.h.acquire(Lock::SlotSearch);
    if !s.h.version_match() {
        s.h.respond(ConnectionReply {
            slot: slot as u8,
            error: CONNECTION_VERSION_MISMATCH as i32,
            send_to: slot as u8,
            lobby_slot: 0xff,
            unregister: true,
        });
        ok = false;
    } else if checksum != i64::from(s.h.binary_checksum()) {
        s.h.respond(ConnectionReply {
            slot: slot as u8,
            error: CONNECTION_BAD_CHECKSUM as i32,
            send_to: slot as u8,
            lobby_slot: 0xff,
            unregister: true,
        });
        ok = false;
    }
    if slot == i64::from(SLOT_SERVER) {
        s.h.set_local_out(false);
        let count = if s.h.multiplayer_game() { 16 } else { 2 };
        s.player.fields.set_kind(PlayerKind::Open);
        if !s.multiplayer() {
            // The network slots go with the players. A launched match keeps both: a client may have been seated before
            // the host's own request came through.
            s.h.clear_slots();
            for i in 0..16i64 {
                s.player = s.h.load_slot(i as usize);
                let color = s.h.default_color(i as usize);
                s.player.fields.mColor = color as u32;
                s.player.fields.mIsLocal = false;
                s.player.fields.mSlot = i as u32;
                let citizens = s.h.citizens_default();
                s.player.fields.mStartingCitizens = citizens;
                s.player.fields.mIsReady = false;
                s.player.fields.mPing = 0.;
                s.player.name.clear();
                s.player.fields.mTeam = 0;
                if i + 1 > count || i >= 8 {
                    s.player.fields.set_kind(PlayerKind::Closed);
                } else if i == 1 && !s.h.multiplayer_game() {
                    s.player.fields.mTeam = 0;
                } else {
                    s.player.fields.set_kind(PlayerKind::Open);
                }
                s.h.store_slot(i as usize, &s.player);
            }
        }
    }
    if ok && s.game_state() == 1 {
        s.h.respond(ConnectionReply {
            slot: slot as u8,
            error: CONNECTION_GAME_IN_PROGRESS_AS_SENT as i32,
            send_to: slot as u8,
            lobby_slot: 0xff,
            unregister: true,
        });
        ok = false;
    }
    'done: {
        if !s.multiplayer() {
            if !ok {
                break 'done;
            }
            for i in 0..16i64 {
                s.player = s.h.load_slot(i as usize);
                if s.player.fields.kind().is_person() && s.h.same_name(&s.player.name, &s.h.incoming().name, true) {
                    s.h.respond(ConnectionReply {
                        slot: slot as u8,
                        error: CONNECTION_NAME_IN_USE as i32,
                        send_to: slot as u8,
                        lobby_slot: 0xff,
                        unregister: true,
                    });
                    break 'done;
                }
            }
            if s.h.load_type() == 2 {
                ok = false;
                for i in 0..16i64 {
                    s.player = s.h.load_slot(i as usize);
                    if s.h.same_name(&s.player.name, &s.h.incoming().name, false)
                        && s.player.fields.kind() == PlayerKind::Open
                    {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    s.h.respond(ConnectionReply {
                        slot: slot as u8,
                        error: CONNECTION_GAME_FULL as i32,
                        send_to: slot as u8,
                        lobby_slot: 0xff,
                        unregister: true,
                    });
                }
            }
        }
        if !ok {
            break 'done;
        }
        let mut index = (slot != i64::from(SLOT_SERVER)) as i64;
        while index < 16 {
            s.player = s.h.load_slot(index as usize);
            let kind = s.player.fields.kind();
            if s.multiplayer() {
                // (a player whose connection the host gave up can come back to the seat)
                if !kind.is_person() && (kind != PlayerKind::Open || s.player.name.is_empty()) {
                    index += 1;
                    continue;
                }
            } else {
                if kind != PlayerKind::Open {
                    index += 1;
                    continue;
                }
                if s.h.load_type() != 2 {
                    break;
                }
            }
            if s.h.same_name(&s.player.name, &s.h.incoming().name, false) {
                break;
            }
            index += 1;
        }
        if index >= 16 {
            s.h.respond(ConnectionReply {
                slot: slot as u8,
                error: CONNECTION_GAME_FULL as i32,
                send_to: slot as u8,
                lobby_slot: 0xff,
                unregister: true,
            });
            break 'done;
        }
        // A client asks again when the answer was lost. It is answered again, with the seat it has.
        for i in 0..16i64 {
            if i != index && i64::from(s.send_to(i)) == slot {
                break 'done;
            }
        }
        // A client that got no answer connects again: the seat goes from its first connection to the new one, and
        // nobody waits for the first any more. The seat of a player on another machine is taken.
        let held = s.send_to(index);
        if held != SLOT_NONE && i64::from(held) != slot {
            if !s.h.same_address(held, slot as u8) {
                s.h.respond(ConnectionReply {
                    slot: slot as u8,
                    error: CONNECTION_GAME_FULL as i32,
                    send_to: slot as u8,
                    lobby_slot: 0xff,
                    unregister: true,
                });
                break 'done;
            }
            s.h.unregister(held);
            s.h.erase_slot(index as u8);
        }
        s.h.respond(ConnectionReply {
            slot: slot as u8,
            error: CONNECTION_ACCEPTED as i32,
            send_to: slot as u8,
            lobby_slot: index as u8,
            unregister: false,
        });
        if !s.multiplayer() {
            let load_type = s.h.load_type();
            let loaded = PlayerKind::from_number(s.player.fields.mLoadedType as u32);
            if load_type == 0 {
                s.player.fields.mType = s.h.incoming().fields.mType;
                let color = s.h.default_color(index as usize);
                s.player.fields.mColor = color as u32;
                s.player.name.clone_from(&s.h.incoming().name);
                let incoming = &s.h.incoming().fields;
                s.player.fields.mTeam = incoming.mTeam;
                s.player.fields.mPing = incoming.mPing;
                s.player.fields.mIsReady = incoming.mIsReady;
                s.player.fields.mSlot = index as u32;
                s.player.fields.mIsLocal = index == 0;
            } else if load_type == 2 && loaded.is_person() {
                s.player.fields.set_kind(loaded);
            } else {
                s.player.fields.mType = s.h.incoming().fields.mType;
                s.player.name.clone_from(&s.h.incoming().name);
            }
        } else {
            if s.player.fields.kind() == PlayerKind::Open {
                let seat = if index < LAUNCHED_PLAYERS { PlayerKind::Human } else { PlayerKind::Observer };
                s.player.fields.set_kind(seat);
            }
            s.player.fields.mIsReady = true;
        }
        s.h.insert_slot(index as u8, slot as u8);
        s.h.current_ct();
        s.h.send_options(slot as u8);
        for i in 0..16i64 {
            if i != index {
                s.other = s.h.load_slot(i as usize);
            } else {
                s.other = s.player.clone();
            }
            s.h.current_ct();
            s.h.send_player(&s.other, slot as u8, false);
            let other_slot = i64::from(s.other.fields.mSlot);
            s.h.lobby_player(other_slot);
        }
        for i in 0..16i64 {
            let send_slot = s.send_to(i);
            if send_slot != SLOT_NONE {
                s.h.send_player(&s.player, send_slot, false);
                let player_slot = i64::from(s.player.fields.mSlot);
                s.h.lobby_player(player_slot);
            }
        }
        let player_slot = i64::from(s.player.fields.mSlot);
        let send_slot = s.send_to(player_slot);
        s.h.register(send_slot);
        s.h.local_response(CONNECTION_PLAYER_JOINED, ResponseSlots { send_to: slot, lobby: index, origin: slot as u8 });
        s.h.store_slot(player_slot as usize, &s.player);
    }
    drop(slot_search);
    drop(pause_ping);
    drop(options_write);
    drop(send_tick);
}

/// `EEServer::BootPlayer`: in a running game drops the player; the host leaving tells every client the host is gone;
/// in the lobby reopens the slot, tells the client why and stands in for its load response.
pub fn boot<H: SessHost + ?Sized>(s: &mut Session<H>, slot: i64, booted: bool, exiting: bool) {
    let in_game = s.game_state() != 2 && (s.game_state() != 0 || s.migrating()) && s.game_state() != 1;
    if in_game {
        s.h.remove_in_progress(slot as u8, booted, exiting);
    } else if slot == i64::from(SLOT_SERVER) {
        for i in 1..16i64 {
            let send_slot = s.send_to(i);
            if send_slot == SLOT_NONE {
                continue;
            }
            s.h.respond(ConnectionReply {
                slot: send_slot,
                error: CONNECTION_HOST_GONE as i32,
                send_to: send_slot,
                lobby_slot: 0xff,
                unregister: true,
            });
        }
        let error = if exiting { CONNECTION_GAME_EXITING } else { CONNECTION_REMOVED_BY_HOST };
        s.h.local_response(error, ResponseSlots { send_to: i64::from(SLOT_SERVER), lobby: 0xff, origin: SLOT_SERVER });
    } else {
        let removal = s.h.acquire(Lock::Removal);
        for i in 0..16i64 {
            if i64::from(s.send_to(i)) != slot {
                continue;
            }
            if s.game_state() == 0 {
                let options_write = s.h.acquire(Lock::WriteOptions);
                s.player = s.h.load_slot(i as usize);
                s.player.fields.mIsReady = false;
                s.player.fields.mIsLocal = false;
                s.player.fields.set_kind(PlayerKind::Open);
                // (a launched match keeps the seat for a client that comes back: `connection_request`)
                if s.h.load_type() == 0 && !(s.multiplayer() && booted) {
                    s.player.fields.mLoadedType = PlayerKind::Open as i32;
                    s.player.name.clear();
                    s.player.fields.mPing = 0.;
                    let color = s.h.default_color(i as usize);
                    s.player.fields.mColor = color as u32;
                    s.player.fields.mTeam = 0;
                    s.player.fields.mB36 = false;
                    let citizens = s.h.citizens_default();
                    s.player.fields.mStartingCitizens = citizens;
                    s.player.fields.mEngine = 0;
                    // port: kEECPChoiceClassic
                    s.player.fields.mComputerDifficulty = None;
                }
                s.h.send_player(&s.player, SLOT_NONE, true);
                let player_slot = i64::from(s.player.fields.mSlot);
                s.h.lobby_player(player_slot);
                s.h.store_slot(player_slot as usize, &s.player);
                drop(options_write);
            }
            if exiting {
                s.h.respond(ConnectionReply {
                    slot: slot as u8,
                    error: CONNECTION_GAME_EXITING as i32,
                    send_to: slot as u8,
                    lobby_slot: 0xff,
                    unregister: false,
                });
            } else if booted {
                s.h.respond(ConnectionReply {
                    slot: slot as u8,
                    error: CONNECTION_REMOVED_BY_HOST as i32,
                    send_to: slot as u8,
                    lobby_slot: 0xff,
                    unregister: false,
                });
            }
            if s.game_state() == 1 || s.game_state() == 2 {
                let m = match s.h.server(|t| t.mLoadState) {
                    2 => s.h.new_record(MSG_LOAD_MAIN_SCREEN_RESPONSE, &[slot, 0xff]),
                    1 => s.h.new_record(MSG_START_LOADING_RESPONSE, &[slot, 0xff, 0]),
                    _ => 0,
                };
                if m != 0 {
                    s.h.local_input(m, SLOT_SERVER);
                    s.h.server(|t| t.mNumDroppedLoaders = t.mNumDroppedLoaders.wrapping_add(1));
                }
            }
            s.h.unregister(slot as u8);
            s.h.erase_slot(i as u8);
            break;
        }
        drop(removal);
    }
}

/// `EEServer::ExecuteRemovePlayer`: ours shows the booted or out-of-sync box and ends the game, another's is
/// announced in the chat log, unregistered and removed; the matching sound.
pub fn server_remove<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    player: i64,
    booted: bool,
    oos: bool,
    exiting: bool,
    sim_world: &mut crate::World,
) {
    if s.h.server(|t| t.mHasLeftGame) {
        return;
    }
    if player == i64::from(SLOT_SERVER) {
        s.h.server(|t| t.mHasLeftGame = true);
        if exiting {
            s.h.cancel_game();
        } else {
            let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
            s.h.display(text, true, true);
        }
    } else {
        let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
        let p = s.h.player(player as usize, sim_world);
        s.h.chat_player(text, p, sim_world);
        if !booted {
            // Not under the tick lock: the server takes that before the World, and this runs with the World held.
            let send_slot = s.h.player_send_to(player as u8, sim_world);
            s.h.unregister(send_slot);
        }
        s.h.remove_player(player as u32, sim_world);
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
fn communications_tick<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    let count = s.h.input_count(m);
    let ticks = s.h.value(m, 1) & 0xff;
    let mut inputs = 0u32;
    for i in 0..count {
        let input = s.h.input(m, i);
        if s.for_me(input) {
            inputs += 1;
        }
    }
    if ticks != 0xff {
        if !s.server {
            let pt = s.h.current_pt();
            s.h.set_pt(pt.wrapping_add(ticks as u32));
        }
        let checksum = u32::from(s.h.value(m, 3) != 0);
        let dump = u32::from(s.h.value(m, 4) != 0);
        let rate = s.h.value(m, 2) & 0xff;
        let tick = s.h.physics_tick([inputs, ticks as u32, checksum, dump, rate as u32]);
        let queue_lock = s.h.acquire(Lock::PhysicsQueue);
        s.h.queue(tick);
        for i in 0..count {
            let input = s.h.input(m, i);
            if s.for_me(input) {
                if s.server {
                    s.h.queue(input);
                    s.h.retain(input);
                } else {
                    s.h.retain(input);
                    s.h.queue(input);
                }
            }
        }
        drop(queue_lock);
    } else {
        let queue_lock = s.h.acquire(Lock::PhysicsQueue);
        if s.server {
            s.h.increment_cts();
            drop(queue_lock);
            s.h.cts_in_physics(); // the original reads it and drops it
        } else {
            s.h.cts_in_physics();
            s.h.increment_cts();
            drop(queue_lock);
        }
        for i in 0..count {
            let input = s.h.input(m, i);
            if s.for_me(input) {
                lobby_input(s, input, sim_world);
            }
        }
    }
}

/// A player who comes back after a change of host gets the seat of a human who has none yet. The new host took the
/// players' numbers away when it took over, so a computer's seat, its own and one already taken again stay.
pub fn take_waiting_seat(player: &mut crate::world::Player, slot: u8) -> bool {
    let waits = player.objects.mHumanPlayer.is_some() && player.rts.mSlot == SLOT_NONE;
    if waits {
        player.rts.mSlot = slot;
    }
    waits
}

/// `EEServer::ProcessSystemMessage`: ping answers (sent on as quality stats), communications ticks, join requests,
/// disconnections (the player removed), reconnections; load/save and lag messages execute.
pub fn system_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    match s.h.message_type(m) {
        NE_CONNECTION_CHECK_RESPONSE => {
            let slot_search = s.h.acquire(Lock::SlotSearch);
            let origin = s.h.origin(m);
            let mut i = 0i64;
            while i < 16 {
                if s.send_to(i) == origin {
                    break;
                }
                i += 1;
            }
            if i < 16 {
                let start = s.h.value(m, 0) as u32;
                let ping = s.h.time().wrapping_sub(start) / 2;
                let quality = ping_quality(ping);
                s.h.ping_stat(i as u8, quality);
            }
            drop(slot_search);
        }
        NE_COMMUNICATIONS_TICK => communications_tick(s, m, sim_world),
        NE_CONNECTION_REQUEST => {
            s.h.take_request(m);
        }
        NE_DISCONNECTION => {
            let origin = s.h.origin(m);
            let exiting = s.h.value(m, 0) != 0;
            s.h.post_remove(origin, exiting, sim_world);
            s.h.release(m);
        }
        NE_RECONNECTION_REQUEST => {
            let player = s.h.value(m, 1);
            let origin = s.h.origin(m);
            if !s.h.reconnect(player, origin, sim_world) {
                s.h.unregister(origin);
            }
        }
        MSG_NEW_EDICT_ENACTED => {}
        MSG_LOAD_OR_SAVE | MSG_LAG_STATUS => {
            s.h.execute(m, sim_world);
        }
        _ => {}
    }
}

/// The messages that the machine of a player who joined sends. The host alone sends the others, or nobody does: the
/// development tools and the edicts have no button any more. An order of a new type must be named here.
pub fn players_send(message_type: u8) -> bool {
    use super::bodies::t;
    match message_type {
        // the selection and the saved groups
        t::SELECT_UNIT
        | t::ADD_UNIT_TO_SELECTED_GROUP
        | t::REMOVE_UNIT_FROM_SELECTED_GROUP
        | t::UNSELECT_ALL_UNITS
        | t::SELECT_UNITS
        | t::ADD_UNITS_TO_SELECTED_GROUP
        | t::ADD_AND_REMOVE_UNITS_FROM_SELECTED_GROUP
        | t::SELECT_PATROL_GROUP
        | t::ALWAYS_ADD_UNIT_TO_SELECTED_GROUP
        | t::SAVED_GROUP_ADD_SELECTION
        | t::SAVED_GROUP_CREATE
        | t::SAVED_GROUP_SELECT
        | t::SAVED_GROUP_CLEAR
        | t::SELECT_THESE_UNITS => true,
        // orders
        t::ATTACK_UNIT
        | t::PATH_TO
        | t::GATHER_RESOURCE
        | t::BUILD_UNIT
        | t::REPAIR_UNIT
        | t::BUILD_WALL
        | t::KILL_UNIT
        | t::DROPOFF_RESOURCE
        | t::SET_RALLY_GOAL
        | t::LOAD_TRANSPORT
        | t::UNLOAD_TRANSPORT
        | t::PATROL
        | t::CAST_CALAMITY
        | t::CHANGE_FORMATION
        | t::EXPLORE
        | t::LOAD_GARRISON
        | t::SET_AIRPORT_COMMAND
        | t::REPLANT_FARMS
        | t::BUILD_GATE
        | t::CLEAR_AIRPORT_COMMANDS
        | t::ENTER_SHIFT_MODE
        | t::EXIT_SHIFT_MODE
        | t::STOP_ACTIVE_GROUP
        | t::LOCK_UNLOCK
        | t::INCREMENT_RALLY_TIMER
        | t::SMART_FARMERS
        | t::RETURN_TO_BASE
        | t::HEAL_UNIT
        | t::IMMEDIATE_CARGO_UNLOAD
        | t::SET_UNIT_BEHAVIOR
        | t::ATTACK_GROUND
        | t::SCRAMBLE_AIRCRAFT
        | t::DISBAND
        | t::SELF_DESTRUCT
        | t::PACK_UNPACK
        | t::GO_FANATIC
        | t::JIT_MANUFACTURING
        | t::MOD_COMMAND => true,
        // the player's own economy, civilization and diplomacy (a tribute's amounts leave the store when they are
        // chosen in the form, and come back when it closes)
        t::RESEARCH_TECHNOLOGY
        | t::REMOVE_TECHNOLOGY
        | t::IMPROVE_UNIT
        | t::REMOVE_IMPROVEMENT
        | t::EXCHANGE_RESOURCES
        | t::CIV_UPGRADES_REQUESTED
        | t::PAY_TRIBUTE
        | t::ADD_REMOVE_RESOURCES
        | t::SET_DIPLOMATIC_STANCE => true,
        // chat, and cheat codes with what one of them sends
        t::IN_GAME_CHAT
        | t::SELECT_PLAYER_CHAT_TYPE
        | t::SELECT_CUSTOM_PLAYER_FOR_CHAT
        | t::SEND_FLARE
        | t::CHEAT_CODE
        | t::MAKE_WORLD_VISIBLE => true,
        // the game's course: loading, pause, speed, a cinematic skipped, the answers to the host, the end
        NE_REQUEST_PAUSE
        | t::START_LOADING_RESPONSE
        | t::LOAD_PERCENT
        | t::LOAD_MAIN_SCREEN_RESPONSE
        | MSG_LOAD_OR_SAVE_RESPONSE
        | t::GAME_SPEED
        | t::END_CINEMATIC
        | t::REPORT_STATISTICS
        | t::RESIGN => true,
        _ => false,
    }
}

/// Who runs a client's message, whatever the message says: the host alone for a request or an answer to it, every
/// machine for all others. One that ran on a single machine would part its game from the others.
pub fn client_destination(message_type: u8) -> u8 {
    use super::bodies::t;
    match message_type {
        t::CIV_UPGRADES_REQUESTED | t::LOAD_MAIN_SCREEN_RESPONSE | MSG_LOAD_OR_SAVE_RESPONSE => SLOT_SERVER,
        _ => SLOT_NONE,
    }
}

/// `EEServer::FilterPlayerInput`: drops what only the host may send ([`players_send`]); takes votes, pause and join requests; when the host itself is removed it turns
/// into a client. Whether to pass the message on.
/// Only acquire the world for votes, join requests and the lobby form.
/// Ordinary input can be recorded synchronously from inside a world edit.
pub fn filter_input<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    m: u64,
    run_edit: impl FnOnce(&mut dyn FnMut(&mut crate::World) -> bool) -> bool,
) -> bool {
    let message_type = s.h.message_type(m);
    if s.h.origin(m) != SLOT_SERVER && !players_send(message_type) {
        s.h.refuse(m);
        return false;
    }
    match message_type {
        MSG_LOAD_OR_SAVE_RESPONSE => {
            s.h.log_response(m);
            s.h.release(m);
            false
        }
        MSG_EDICT_VOTE => run_edit(&mut |sim_world| {
            let r = s.record(m);
            let origin = s.h.origin(m);
            cast_vote(s, origin, r.bool(2), r.u8(3), sim_world);
            false
        }),
        MSG_EDICT_PROPOSAL => run_edit(&mut |sim_world| {
            let r = s.record(m);
            start_vote(s, r.u16(1), sim_world)
        }),
        NE_REQUEST_PAUSE => {
            s.h.post_pause();
            s.h.release(m);
            false
        }
        NE_CONNECTION_RESPONSE => {
            if s.h.destination(m) != SLOT_SERVER {
                return true;
            }
            let error = i64::from(s.h.value(m, 0) as i32);
            if error == CONNECTION_REMOVED_BY_HOST || error == CONNECTION_GAME_EXITING {
                // the server is deleted here: nothing of it is touched after
                s.h.become_client();
                false
            } else if error == CONNECTION_PLAYER_JOINED {
                if !s.multiplayer() {
                    return run_edit(&mut |sim_world| {
                        s.h.push_form(FORM_LOBBY, sim_world);
                        true
                    });
                }
                true
            } else {
                false
            }
        }
        NE_CONNECTION_REQUEST => run_edit(&mut |_| {
            s.h.take_request(m);
            false
        }),
        _ => true,
    }
}

/// `EEServer::PrepareLocalInput`, `EEClient::HandleUserInput`: stamps the local input with the fast-selection
/// number; a selection message takes a new number and runs at once.
pub fn local_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    prepare_input(s, m, |edit| edit(sim_world));
}

/// Only fast selections need immediate access to the simulation. They enter the World before they take the selection
/// lock, because a tick holds the World while it takes that lock for each order it executes.
pub fn prepare_input<H: SessHost + ?Sized>(
    s: &mut Session<H>,
    m: u64,
    run_edit: impl FnOnce(&mut dyn FnMut(&mut crate::World)),
) {
    let message_type = s.h.message_type(m);
    if SELECTION_TYPES.contains(&message_type) {
        if !s.migrating() {
            run_edit(&mut |sim_world| {
                let selection_lock = s.h.acquire(Lock::FastSelection);
                let id = s.fast_id(true);
                s.h.set_fast_id(m, id);
                s.executing(true);
                s.h.execute_selection(m, sim_world);
                s.executing(false);
                drop(selection_lock);
            });
        }
    } else if s.h.is_game(m) {
        let selection_lock = s.h.acquire(Lock::FastSelection);
        let id = s.fast_id(false);
        s.h.set_fast_id(m, id);
        drop(selection_lock);
    }
}

/// a lobby slot's full player information into `LobbyPlayer` (the record's members: slot 1, type 2, loaded type 3,
/// the name, ping 5, colour 6, team 7, citizens 8, ready 9, local 10, mB36 11, engine 12), the server's order
fn player_from_record<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, r: &Record) {
    s.player.fields.mColor = r.i32(6) as u32;
    s.player.fields.mType = r.i32(2) as u32;
    s.player.fields.mTeam = r.i32(7) as u32;
    s.player.name = s.h.record_name(m);
}

/// The game start (the start game message): the server starts its loop and pauses outside the game screen; the
/// client starts its own; humans without a slot are dropped (the server's only in a multiplayer session).
fn start_game<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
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

/// the humans without a slot dropped, each announced
fn drop_slotless<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &mut crate::World) {
    let mut k = 1u32;
    while k < s.h.world_players(sim_world) {
        let player = s.h.player(k as usize, sim_world);
        if player.is_some_and(|p| s.h.human(p, sim_world) && s.h.player_slot(p, sim_world) == SLOT_NONE) {
            s.h.chat_player(IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME, player, sim_world);
            s.h.remove_player(k, sim_world);
        }
        k += 1;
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
fn slot_info<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    let r = s.record(m);
    let world_write = s.h.acquire(Lock::WriteWorld);
    if let Some(p) = s.h.player(r.u8(1) as usize, sim_world) {
        s.h.set_slot(p, r.u8(2), sim_world);
        if s.h.human(p, sim_world) {
            s.h.set_player_name(p, m, sim_world);
            s.h.set_firewall(p, r.bool(3), sim_world);
        }
    }
    drop(world_write);
}

/// `EEServer::HandleLobbyInput`, `EEClient::HandleLobbyInput`: player info (the server also refreshes WON's game
/// info), the game start, a connection check (the client answers), a joined player, a player's slot
/// info; the options and player info from others and the rest execute.
fn lobby_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    let message_type = s.h.message_type(m);
    match message_type {
        MSG_FULL_PLAYER_INFORMATION => {
            let origin = s.h.origin(m);
            if s.server {
                if origin != SLOT_SERVER {
                    let r = s.record(m);
                    let options_write = s.h.acquire(Lock::WriteOptions);
                    player_from_record(s, m, &r);
                    let ping = r.f32_bits(5);
                    s.player.fields.mStartingCitizens = r.i32(8) as u32;
                    s.player.fields.mLoadedType = r.i32(3);
                    s.player.fields.mIsReady = r.bool(9);
                    s.player.fields.mIsLocal = r.bool(10);
                    s.player.fields.mB36 = r.bool(11);
                    s.player.fields.mSlot = r.i32(1) as u32;
                    let slot = i64::from(s.player.fields.mSlot);
                    s.other = s.h.load_slot(slot as usize);
                    let engine = i64::from(s.other.fields.mEngine); // port: the host's choice
                    s.player.fields.mEngine = engine as u32;
                    s.player.fields.mComputerDifficulty = s.other.fields.mComputerDifficulty; // port: the host's
                    s.player.fields.mPing = f32::from_bits(ping);
                    let local = !(slot != 0 && s.send_to(slot) != SLOT_SERVER);
                    s.player.fields.mIsLocal = local;
                    s.h.store_slot(slot as usize, &s.player);
                    drop(options_write);
                    s.h.lobby_player(slot);
                }
            } else if origin != s.h.my_send_to_slot() {
                let r = s.record(m);
                player_from_record(s, m, &r);
                s.player.fields.mPing = f32::from_bits(r.f32_bits(5));
                s.player.fields.mLoadedType = r.i32(3);
                s.player.fields.mStartingCitizens = r.i32(8) as u32;
                let engine = r.i32(12);
                let choices = s.h.engine_choices();
                let engine = if (engine as u64) < (choices as u64) { engine } else { 0 }; // port: kEECPChoiceClassic
                s.player.fields.mEngine = engine as u32;
                s.player.fields.mComputerDifficulty = u8::try_from(r.i32(13)).ok(); // port: -1 the game's
                s.player.fields.mB36 = r.bool(11);
                s.player.fields.mIsReady = r.bool(9);
                s.player.fields.mSlot = r.i32(1) as u32;
                let ui_slot = s.h.client(|t| i32::from(t.mUISlotNumber));
                s.player.fields.mIsLocal = r.i32(1) == ui_slot;
                let options_write = s.h.acquire(Lock::WriteOptions);
                let slot = i64::from(s.player.fields.mSlot);
                s.h.store_slot(slot as usize, &s.player);
                drop(options_write);
                s.h.slot_update(r.i32(1) as u8, &s.player.fields, sim_world);
            }
        }
        NE_START_GAME => start_game(s, m, sim_world),
        NE_CONNECTION_CHECK if !s.server => {
            let start = s.h.value(m, 0);
            s.h.check_response(start as u32);
        }
        NE_CONNECTION_RESPONSE => {
            if i64::from(s.h.value(m, 0) as i32) == CONNECTION_PLAYER_JOINED {
                s.h.lobby_form();
            }
        }
        MSG_PLAYER_INFORMATION | MSG_GAME_OPTIONS => {
            let origin = s.h.origin(m);
            let mine = if s.server { SLOT_SERVER } else { s.h.my_send_to_slot() };
            if origin != mine {
                s.h.execute(m, sim_world);
            }
        }
        MSG_PLAYER_SLOT_INFO => slot_info(s, m, sim_world),
        _ => {
            s.h.execute(m, sim_world);
        }
    }
}

/// `EEServer::StartVote`: a running vote is first closed with yes votes for those who have not voted; the votes
/// reset for the edict. True.
fn start_vote<H: SessHost + ?Sized>(s: &mut Session<H>, edict: u16, sim_world: &mut crate::World) -> bool {
    let mut index: u8 = 0;
    if s.h.server(|t| t.mVoteEdict != 0) {
        let mut i = s.h.server(|t| t.mNumVotes);
        while s.h.world_players(sim_world).wrapping_sub(1) > i as u32 {
            let mut j = index.wrapping_add(1) as u16;
            while j < 0x100 {
                if s.h.server(|t| t.mVoted[j as usize]) {
                    j += 1;
                    continue;
                }
                index = j as u8;
                cast_vote(s, index, true, 0, sim_world);
                i = i.wrapping_add(1);
                break;
            }
        }
    }
    s.h.server(|t| {
        t.mVoteEdict = edict;
        t.mNumVotes = 0;
        t.mNoVotes = 0;
        t.mYesVotes = 0;
        t.mVoted.fill(false);
    });
    true
}

/// The vote's result: enacted on a yes majority (no votes at all and ties fail)
pub fn vote_passes(yes: u16, no: u16) -> bool {
    !((no == 0 && yes == 0) || yes == no) && yes > no
}

/// `EEServer::CastVote`: a slot's vote on the edict; once all have voted the result is broadcast and the vote reset.
fn cast_vote<H: SessHost + ?Sized>(s: &mut Session<H>, index: u8, yes: bool, count: u8, sim_world: &mut crate::World) {
    let index = usize::from(index);
    let Some(votes) = s.h.server(|t| {
        if t.mVoted[index] {
            return None;
        }
        t.mNumVotes = t.mNumVotes.wrapping_add(1);
        t.mVoted[index] = true;
        if count > 0 {
            let total = if yes { &mut t.mYesVotes } else { &mut t.mNoVotes };
            *total = total.wrapping_add(count as u16);
        }
        Some(t.mNumVotes)
    }) else {
        return;
    };
    if i64::from(votes) != i64::from(s.h.num_players()) {
        return;
    }
    let (yes_votes, no_votes, edict) = s.h.server(|t| (t.mYesVotes, t.mNoVotes, t.mVoteEdict));
    let passes = vote_passes(yes_votes, no_votes);
    let m = s.h.new_record(MSG_NEW_EDICT_ENACTED, &[edict as i64, yes_votes as i64, no_votes as i64, passes as i64]);
    s.h.broadcast(m);
    system_message(s, m, sim_world);
    s.h.release(m);
    s.h.server(|t| {
        t.mNumVotes = 0;
        t.mYesVotes = 0;
        t.mNoVotes = 0;
        t.mVoteEdict = 0;
    });
}

/// `EEServer::HandleReconnectWaitTimedOut`: the game restarts with this host: the humans' migration slots, the new
/// host announced, the restart.
pub fn reconnect_wait_timed_out<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &crate::World) {
    let ct = s.h.current_ct();
    s.h.set_lowest_cts(ct.wrapping_sub(1));
    let mut i = 1u32;
    while i < s.h.world_players(sim_world) {
        let player = s.h.player(i as usize, sim_world);
        if let Some(p) = player.filter(|&p| s.h.has_human(p, sim_world)) {
            let id = s.h.player_id(p, sim_world);
            let slot = s.h.player_slot(p, sim_world);
            let m = s.h.new_record(MSG_MIGRATION_SLOT_INFO, &[i64::from(id), i64::from(slot)]);
            s.h.local_input(m, SLOT_NONE);
        }
        i += 1;
    }
    let humans = i64::from(s.h.humans());
    s.h.set_mp_session(humans != 1);
    s.h.chat_text(IDS_NEW_HOST_ESTABLISHED);
    s.h.host_migrated();
    let m = s.h.new_record(MSG_GAME_RESTARTING, &[]);
    s.h.local_input(m, SLOT_NONE);
    s.h.start_game();
}

/// A lagging player's bit (`(unsigned char)(1 << ((unsigned char)id - 1))`: the shift count as x86 masks it)
pub fn lag_bit(player_id: i64) -> u16 {
    let shift = (player_id as u8) as i32 - 1;
    1u32.wrapping_shl(shift as u32) as u8 as u16
}

/// `EEServer::ReportLaggers`: in multiplayer on the main game form the lagging players as a bit mask (when it changed
/// or forced), else in the lobby their count.
pub fn report_laggers<H: SessHost + ?Sized>(h: &mut H, slots: &[u8], flag: bool, sim_world: &crate::World) {
    let mut s = Session::new(h, true);
    let mut mask: u16 = 0;
    if s.h.mp_session() {
        if s.h.form_is_current(FORM_MAIN_GAME) {
            for &slot in slots {
                if let Some(p) = s.h.player_by_slot(slot as i64, sim_world) {
                    let id = s.h.player_id(p, sim_world);
                    mask |= lag_bit(i64::from(id));
                }
            }
            if mask != s.h.server(|t| t.mLagMask) || flag {
                s.h.server(|t| t.mLagMask = mask);
                let m = s.h.new_record(MSG_LAG_STATUS, &[mask as i64, flag as i64]);
                s.h.send_all(m);
            }
        }
    } else if s.game_state() == 0 || s.game_state() == 1 {
        let m = s.h.new_record(MSG_LAG_STATUS, &[slots.len() as i64, flag as i64]);
        s.h.send_all(m);
    }
}

/// `EEServer::SendPlayerSlotInfo`: every human player's network slot, address and firewall flag, when more than one
/// human is left.
pub fn send_slot_info<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &crate::World) {
    let humans = i64::from(s.h.humans());
    let dropped = s.h.server(|t| i64::from(t.mNumDroppedLoaders));
    if humans - dropped <= 1 {
        return;
    }
    let mut index: u8 = 1;
    let mut i = 1u32;
    while i < s.h.world_players(sim_world) {
        let player = s.h.player(i as usize, sim_world);
        if let Some(p) = player.filter(|&p| s.h.has_human(p, sim_world)) {
            for j in 0..16i64 {
                s.player = s.h.load_slot(j as usize);
                if !s.h.player_name_matches(&s.player.name, p, sim_world) {
                    continue;
                }
                if !s.player.fields.kind().is_person() {
                    continue;
                }
                let send_slot = s.send_to(j);
                s.h.slot_info(index, send_slot);
                break;
            }
        }
        index = index.wrapping_add(1);
        i += 1;
    }
}

// ---- the client (EEClient.cpp) ----

/// `EEClient::SetConnectionState`: 0 could not connect (back to the game list), 1 connecting, 4 connecting with
/// retries.
pub fn connection_state<H: SessHost + ?Sized>(s: &mut Session<H>, state: i64) {
    match state {
        0 => {
            if s.multiplayer() {
                s.h.connect_status(false);
            } else {
                s.h.close_form();
                s.h.display(IDS_COULD_NOT_CONNECT_TO_SELECTED, false, true);
            }
        }
        1 => {
            if !s.multiplayer() {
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
    player: i64,
    oos: bool,
    exiting: bool,
    sim_world: &mut crate::World,
) {
    if s.h.client(|t| t.mWasBooted) || s.h.client(|t| t.mHasLeftGame) {
        return;
    }
    if player == i64::from(SLOT_SERVER) {
        if oos {
            let p = s.h.player_by_slot(i64::from(SLOT_SERVER), sim_world);
            s.h.chat_player(IDS_HOST_IS_OUT_OF_SYNCH, p, sim_world);
        }
        if !s.h.client(|t| t.mAllowServerMigration) {
            s.h.client(|t| t.mIsServerLost = true);
        }
        connection_lost(s, sim_world);
    } else if player as u64 == u64::from(s.h.player_number()) {
        if exiting {
            s.h.client(|t| t.mHasLeftGame = true);
            s.h.cancel_game();
        } else {
            s.h.client(|t| t.mIgnoreConnectionTimeout = true);
            s.h.client(|t| t.mWasBooted = true);
            s.h.client(|t| t.mHasLeftGame = true);
            let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
            s.h.display(text, true, true);
        }
    } else {
        let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
        let p = s.h.player(player as usize, sim_world);
        s.h.chat_player(text, p, sim_world);
        s.h.remove_player(player as u32, sim_world);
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
pub fn client_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64, sim_world: &mut crate::World) {
    match s.h.message_type(m) {
        NE_RECONNECTION_RESPONSE => {
            let tick = s.h.value(m, 2);
            s.h.set_cts_in_physics(tick as u32);
            s.h.set_ct(tick as u32);
            s.h.cts_in_physics(); // the original reads it and drops it
            s.h.current_ct();
        }
        NE_COMMUNICATIONS_TICK => communications_tick(s, m, sim_world),
        NE_CONNECTION_RESPONSE => {
            let error = i64::from(s.h.value(m, 0) as i32);
            if error == CONNECTION_ACCEPTED {
                let ui_slot = s.h.value(m, 1) & 0xff;
                s.h.client(|t| t.mUISlotNumber = ui_slot as u8);
                s.h.set_local_out(false);
                if s.multiplayer() {
                    s.h.connect_status(true);
                } else {
                    s.h.open_form(FORM_LOBBY, sim_world);
                }
                let tick = s.h.value(m, 3);
                s.h.set_cts_in_physics(tick as u32);
                s.h.set_ct(tick as u32);
                s.h.cts_in_physics();
            } else if s.h.client(|t| i64::from(t.mUISlotNumber)) == 0xff {
                if s.multiplayer() {
                    s.h.connect_status(false);
                } else if let Some((text, how)) = refusal(error, true) {
                    s.h.leave(text, how, m, sim_world);
                }
            } else if let Some((text, how)) = refusal(error, false) {
                s.h.leave(text, how, m, sim_world);
            }
        }
        MSG_NEW_EDICT_ENACTED => {}
        MSG_LOAD_OR_SAVE | MSG_LAG_STATUS => {
            s.h.execute(m, sim_world);
            s.h.release(m);
        }
        MSG_TOGGLE_DAY_NIGHT | MSG_SNAP_TO_DAYLIGHT => {
            s.h.execute(m, sim_world);
        }
        _ => {}
    }
}

/// `EEClient::HandleConnectionTimeoutWarning`: the host was silent for another ten seconds. A game without other
/// machines has its host in this process, and that says nothing until the game ticks, however long its player reads
/// the introduction: no countdown there.
pub fn connection_silent<H: SessHost + ?Sized>(s: &mut Session<H>, remaining: u32) {
    if s.multiplayer() {
        s.h.timeout_warning(remaining);
    }
}

/// `EEClient::HandleConnectionLost`: in a game the server migration (if allowed); after loading the game cancelled;
/// in the lobby back to the game list.
pub fn connection_lost<H: SessHost + ?Sized>(s: &mut Session<H>, sim_world: &mut crate::World) {
    if s.h.current_pt() > 0 {
        if s.h.client(|t| t.mAllowServerMigration) {
            s.h.chat_text(IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT);
            s.h.sleep(500);
            s.h.post_migration(sim_world);
        }
    } else if !s.h.client(|t| t.mHasLeftGame) {
        if s.h.client(|t| t.mHasLoaded) {
            s.h.client(|t| t.mServerLostAfterLoading = true);
            s.h.client(|t| t.mHasLeftGame = true);
            s.h.cancel_game();
        } else if s.h.form_is_current(FORM_LOBBY) {
            s.h.post_boot(IDS_HOST_OF_THIS_GAME_HAS_GONE as i32, sim_world);
            s.h.disconnect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Event {
        Retain(u64),
        Release(u64),
        Refuse(u64),
        Execute(u64),
        Queue(u64),
        LogResponse(u64),
        Broadcast(u64),
        FastId(u64, u8),
        Selection(u64),
        BecomeClient,
        Leave(i64, Leave, u64),
    }
    type LockLog = std::rc::Rc<std::cell::RefCell<Vec<(Lock, bool)>>>;
    struct RecordedGuard(LockLog, Lock, Option<std::sync::Arc<Section>>);

    impl Drop for RecordedGuard {
        fn drop(&mut self) {
            self.0.borrow_mut().push((self.1, false));
            if let Some(section) = &self.2 {
                *section.0.lock().unwrap() = false;
                section.1.notify_all();
            }
        }
    }

    /// A lock whose guard has no lifetime.
    #[derive(Default)]
    struct Section(std::sync::Mutex<bool>, std::sync::Condvar);

    impl Section {
        fn enter(&self) {
            *self.1.wait_while(self.0.lock().unwrap(), |held| *held).unwrap() = true;
        }
    }

    struct Script {
        events: Vec<Event>,
        records: Vec<(u8, Vec<i64>)>,
        responses: Vec<ConnectionReply>,
        sent_players: Vec<(LobbyPlayer, u8)>,
        registered: Option<u8>,
        unregistered: Option<u8>,
        /// The server's real tick lock, for a test with a second thread.
        tick_lock: Option<std::sync::Arc<std::sync::Mutex<()>>>,
        /// A real selection lock, for the same.
        selection_lock: Option<std::sync::Arc<Section>>,
        saved_player: Option<(usize, LobbyPlayer)>,
        slots: [u8; 16],
        open_slot: Option<usize>,
        new_message: u64,
        tick: Option<[u32; 5]>,
        physics_time: u32,
        inputs: Vec<u64>,
        destination: u8,
        origin: u8,
        message_type: u8,
        values: [usize; 5],
        version_match: bool,
        multiplayer: bool,
        /// The countdowns shown for a silent host.
        warnings: Vec<u32>,
        playing: bool,
        incoming: LobbyPlayer,
        checksum: u32,
        players: u8,
        locks: LockLog,
        client: EeClientFields,
        server: EeServerFields,
    }

    impl SessHost for Script {
        fn record_bytes(&self, _: u64) -> [u8; EE_NETMSG_RECORD_BYTES] {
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
            let section = self.selection_lock.clone().filter(|_| lock == Lock::FastSelection);
            if let Some(section) = &section {
                section.enter();
            }
            self.locks.borrow_mut().push((lock, true));
            RecordedGuard(self.locks.clone(), lock, section)
        }
        fn multiplayer_game(&self) -> bool {
            self.multiplayer
        }
        fn load_type(&self) -> u32 {
            0
        }
        fn game_state(&self) -> u8 {
            0
        }
        fn default_color(&self, _: usize) -> i32 {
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
            0
        }
        fn current_pt(&self) -> u32 {
            self.physics_time
        }
        fn my_send_to_slot(&self) -> u8 {
            0
        }
        fn num_players(&self) -> u8 {
            self.players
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
        fn form_is_current(&self, _: i64) -> bool {
            self.playing
        }
        fn send_to_slot(&self, slot: u8) -> u8 {
            self.slots[slot as usize]
        }
        /// (each ten connections are one machine's)
        fn same_address(&self, slot: u8, other: u8) -> bool {
            slot / 10 == other / 10
        }
        fn player_send_to(&self, _: u8, _sim_world: &crate::World) -> u8 {
            0
        }
        fn default_player(&self) -> LobbyPlayer {
            LobbyPlayer::default()
        }
        fn incoming(&self) -> &LobbyPlayer {
            &self.incoming
        }
        fn load_slot(&self, slot: usize) -> LobbyPlayer {
            if let Some((_, player)) = self.saved_player.as_ref().filter(|(saved, _)| *saved == slot) {
                return player.clone();
            }
            let mut p = LobbyPlayer::default();
            p.fields.set_kind(if self.open_slot == Some(slot) { PlayerKind::Open } else { PlayerKind::Human });
            p.fields.mSlot = slot as u32;
            p.name = format!("Player {slot}").into_bytes();
            p
        }
        fn store_slot(&mut self, index: usize, player: &LobbyPlayer) {
            self.saved_player = Some((index, player.clone()));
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
        fn record_name(&self, _: u64) -> Vec<u8> {
            Vec::new()
        }
        fn send_player(&mut self, player: &LobbyPlayer, slot: u8, _: bool) {
            self.sent_players.push((player.clone(), slot));
        }
        fn slot_update(&mut self, _: u8, _: &EeAppOptionsPlayerFields, _sim_world: &mut crate::World) {}

        fn respond(&mut self, reply: ConnectionReply) {
            self.responses.push(reply);
        }
        fn local_response(&mut self, _: i64, _: ResponseSlots) {}
        fn send_options(&mut self, _: u8) {}
        fn new_record(&mut self, message_type: u8, values: &[i64]) -> u64 {
            self.records.push((message_type, values.to_vec()));
            self.new_message
        }
        fn ping_stat(&mut self, _: u8, _: f32) {}
        fn slot_info(&mut self, _: u8, _: u8) {}
        fn physics_tick(&mut self, values: [u32; 5]) -> u64 {
            self.tick = Some(values);
            self.new_message
        }
        fn check_response(&mut self, _: u32) {}

        fn message_type(&mut self, _: u64) -> u8 {
            self.message_type
        }
        fn origin(&mut self, _: u64) -> u8 {
            self.origin
        }
        fn destination(&mut self, _: u64) -> u8 {
            self.destination
        }
        fn value(&mut self, _: u64, index: u32) -> usize {
            self.values[index as usize]
        }
        fn input_count(&mut self, _: u64) -> usize {
            self.inputs.len()
        }
        fn input(&mut self, _: u64, index: usize) -> u64 {
            self.inputs[index]
        }
        fn retain(&mut self, m: u64) {
            self.events.push(Event::Retain(m));
        }
        fn release(&mut self, m: u64) {
            self.events.push(Event::Release(m));
        }
        fn refuse(&mut self, m: u64) {
            self.events.push(Event::Refuse(m));
        }
        fn execute(&mut self, m: u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Execute(m));
        }
        fn queue(&mut self, m: u64) {
            self.events.push(Event::Queue(m));
        }
        fn log_response(&mut self, m: u64) {
            self.events.push(Event::LogResponse(m));
        }
        fn broadcast(&mut self, m: u64) {
            self.events.push(Event::Broadcast(m));
        }
        fn send_all(&mut self, _: u64) {}
        fn set_fast_id(&mut self, m: u64, id: u8) {
            self.events.push(Event::FastId(m, id));
        }
        fn is_game(&mut self, _: u64) -> bool {
            false
        }
        fn local_input(&mut self, _: u64, _: u8) {}
        fn take_request(&mut self, _: u64) {}

        fn player(&mut self, _: usize, _: &crate::World) -> Option<PlayerHandle> {
            None
        }
        fn player_by_slot(&mut self, slot: i64, _sim_world: &crate::World) -> Option<PlayerHandle> {
            self.playing.then(|| PlayerHandle::fixture(slot as usize + 10))
        }
        fn human(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn player_slot(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> u8 {
            0
        }
        fn has_human(&mut self, _: PlayerHandle, _sim_world: &crate::World) -> bool {
            false
        }
        fn player_id(&mut self, player: PlayerHandle, _sim_world: &crate::World) -> u32 {
            player.raw() as u32 - 10
        }
        fn set_slot(&mut self, _: PlayerHandle, _: u8, _sim_world: &mut crate::World) {}
        fn set_firewall(&mut self, _: PlayerHandle, _: bool, _sim_world: &mut crate::World) {}
        fn set_player_name(&mut self, _: PlayerHandle, _: u64, _: &mut crate::World) {}
        fn reconnect(&mut self, index: usize, slot: u8, sim_world: &mut crate::World) -> bool {
            let id = crate::ids::PlayerId::from_index(index);
            id.and_then(|id| sim_world.player_mut(id)).is_some_and(|player| take_waiting_seat(player, slot))
        }
        fn remove_player(&mut self, _: u32, _sim_world: &mut crate::World) {}
        fn execute_selection(&mut self, m: u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Selection(m));
        }

        fn set_ct(&mut self, _: u32) {}
        fn set_cts_in_physics(&mut self, _: u32) {}
        fn increment_cts(&mut self) {}
        fn set_mp_session(&mut self, _: bool) {}
        fn set_humans(&mut self, _: u8) {}
        fn set_pt(&mut self, tick: u32) {
            self.physics_time = tick;
        }
        fn register(&mut self, slot: u8) {
            self.registered = Some(slot);
        }
        fn unregister(&mut self, slot: u8) {
            self.unregistered = Some(slot);
        }
        fn clear_slots(&mut self) {
            self.slots = [SLOT_NONE; 16];
        }
        fn insert_slot(&mut self, lobby: u8, slot: u8) {
            // (as the server's seats: one that is held stays with its connection)
            if self.slots[lobby as usize] == SLOT_NONE {
                self.slots[lobby as usize] = slot;
            }
        }
        fn erase_slot(&mut self, lobby: u8) {
            self.slots[lobby as usize] = SLOT_NONE;
        }
        fn remove_in_progress(&mut self, _: u8, _: bool, _: bool) {}
        fn start_game(&mut self) {}
        fn pause_game(&mut self) {}
        fn become_client(&mut self) {
            self.events.push(Event::BecomeClient);
        }
        fn set_lowest_cts(&mut self, _: u32) {}
        fn disconnect(&mut self) {}
        fn set_local_out(&mut self, _: bool) {}
        fn sleep(&mut self, _: u32) {}
        fn prepare_start(&mut self, _: u64, _sim_world: &mut crate::World) {}
        fn resume_graphics(&mut self) {}
        fn start_physics(&mut self, _sim_world: &mut crate::World) {}

        fn lobby_player(&mut self, _: i64) {}
        fn post_remove(&mut self, _: u8, _: bool, _sim_world: &mut crate::World) {}
        fn post_boot(&mut self, _: i32, _sim_world: &mut crate::World) {}
        fn post_migration(&mut self, _sim_world: &mut crate::World) {}
        fn post_pause(&mut self) {}
        fn display(&mut self, _: i64, _: bool, _: bool) {}
        fn chat_player(&mut self, _: i64, _: Option<PlayerHandle>, _sim_world: &crate::World) {}
        fn chat_text(&mut self, _: i64) {}
        fn timeout_warning(&mut self, remaining: u32) {
            self.warnings.push(remaining);
        }
        fn close_form(&mut self) {}
        fn open_form(&mut self, _: i64, _sim_world: &mut crate::World) {}
        fn push_form(&mut self, _: i64, _sim_world: &mut crate::World) {}
        fn cancel_game(&mut self) {}
        fn lobby_form(&mut self) {}
        fn host_migrated(&mut self) {}
        fn connect_status(&mut self, _: bool) {}
        fn retry(&mut self, _: i64) {}
        fn leave(&mut self, text_id: i64, how: Leave, message: u64, _sim_world: &mut crate::World) {
            self.events.push(Event::Leave(text_id, how, message));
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
            selection_lock: None,
            saved_player: None,
            slots: [0xff; 16],
            open_slot: None,
            new_message: 0,
            tick: None,
            physics_time: 0,
            inputs: Vec::new(),
            origin: 0,
            destination: 0,
            message_type: 0,
            values: [0; 5],
            version_match: false,
            multiplayer: false,
            warnings: Vec::new(),
            playing: false,
            incoming: LobbyPlayer::default(),
            checksum: 0,
            players: 0,
            locks: LockLog::default(),

            client: client_record(),
            server: server_record(),
        }
    }

    #[test]
    fn lag_reports_send_the_slot_count_in_the_lobby_and_player_bits_in_game() {
        let sim_world = &mut crate::World::new();
        let mut lobby = script();
        report_laggers(&mut lobby, &[4, 7], false, sim_world);
        report_laggers(&mut lobby, &[], true, sim_world);
        assert_eq!(lobby.records, [(MSG_LAG_STATUS, vec![2, 0]), (MSG_LAG_STATUS, vec![0, 1])]);
        let mut game = script();
        game.playing = true;
        report_laggers(&mut game, &[4, 7, 4], false, sim_world);
        assert_eq!(game.records, [(MSG_LAG_STATUS, vec![0x48, 0])]);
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
        assert!(!vote_passes(0, 0));
        assert!(!vote_passes(2, 2));
        assert!(vote_passes(3, 2));
        assert!(!vote_passes(1, 2));
        assert_eq!(lag_bit(1), 1);
        assert_eq!(lag_bit(8), 0x80);
        assert_eq!(lag_bit(9), 0); // the byte cast drops the bit
        assert_eq!(lag_bit(0), 0); // a shift of -1 is x86's 31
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
                connection_silent(&mut Session::new(h, false), remaining);
            }
        };
        silence(&mut h);
        assert!(h.warnings.is_empty(), "the host of a game without other machines is this process");
        h.multiplayer = true;
        silence(&mut h);
        assert_eq!(h.warnings, [65_000, 55_000, 45_000]);
    }

    #[test]
    fn a_wrong_version_is_refused_and_unregistered() {
        // multiplayer, the version different: one response, the slot unregistered, the locks left in reverse
        let mut h = script();
        h.multiplayer = true;
        connection_request(&mut Session::new(&mut h, true), 3, 0x1234);
        assert_eq!(
            h.responses,
            [ConnectionReply {
                slot: 3,
                error: CONNECTION_VERSION_MISMATCH as i32,
                send_to: 3,
                lobby_slot: 0xff,
                unregister: true
            }]
        );
        assert_eq!(
            *h.locks.borrow(),
            vec![
                (Lock::CommunicationsTick, true),
                (Lock::WriteOptions, true),
                (Lock::Ping, true),
                (Lock::SlotSearch, true),
                (Lock::SlotSearch, false),
                (Lock::Ping, false),
                (Lock::WriteOptions, false),
                (Lock::CommunicationsTick, false),
            ]
        );
    }

    #[test]
    fn a_join_sends_the_complete_lobby_in_order_before_publishing_the_new_player() {
        let mut h = script();
        h.version_match = true;
        h.open_slot = Some(4);
        h.incoming.name = b"Robin".to_vec();
        h.incoming.fields.set_kind(PlayerKind::Human);
        h.incoming.fields.mTeam = 3;
        h.incoming.fields.mPing = 0.25;
        h.incoming.fields.mIsReady = true;
        connection_request(&mut Session::new(&mut h, true), 7, 0);
        assert_eq!(
            h.responses,
            [ConnectionReply {
                slot: 7,
                error: CONNECTION_ACCEPTED as i32,
                send_to: 7,
                lobby_slot: 4,
                unregister: false
            }]
        );
        assert_eq!(h.registered, Some(7));
        let mut expected = h.incoming;
        expected.fields.mSlot = 4;
        assert_eq!(h.sent_players.len(), 17);
        for (index, (player, slot)) in h.sent_players[..16].iter().enumerate() {
            assert_eq!(player.fields.mSlot, index as u32);
            assert_eq!(*slot, 7);
        }
        assert_eq!(h.sent_players[4], (expected.clone(), 7));
        assert_eq!(h.sent_players[16], (expected.clone(), 7));
        assert_eq!(h.saved_player, Some((4, expected)));
    }

    /// The joiner's request is on its way as soon as the host has launched, and the host's own can come after it. It took
    /// the joiner's seat, and a player without one is dropped at the start.
    #[test]
    fn a_launched_match_seats_the_host_and_a_client_in_either_order() {
        for order in [[(0, SLOT_SERVER), (1, 7)], [(1, 7), (0, SLOT_SERVER)]] {
            let mut h = script();
            h.version_match = true;
            h.multiplayer = true;
            h.slots = [SLOT_NONE; 16];
            for (lobby, slot) in order {
                h.incoming.name = format!("Player {lobby}").into_bytes();
                connection_request(&mut Session::new(&mut h, true), i64::from(slot), 0);
            }
            assert_eq!(h.slots[..3], [SLOT_SERVER, 7, SLOT_NONE], "{order:?}");
        }
    }

    #[test]
    fn a_client_that_asks_again_is_answered_with_the_seat_it_has() {
        let mut h = script();
        (h.version_match, h.multiplayer, h.slots) = (true, true, [SLOT_NONE; 16]);
        for (name, answers) in [("Player 1", 1), ("Player 1", 2), ("Player 2", 2)] {
            h.incoming.name = name.into();
            connection_request(&mut Session::new(&mut h, true), 7, 0);
            assert_eq!(h.slots[..4], [SLOT_NONE, 7, SLOT_NONE, SLOT_NONE], "{name}");
            assert_eq!(h.responses.len(), answers, "{name}");
            assert!(h.responses.iter().all(|r| (r.error, r.lobby_slot) == (CONNECTION_ACCEPTED as i32, 1)));
        }
    }

    /// A launched match whose seats are free, and a request to join it as the player `name`.
    fn launched() -> Script {
        let mut h = script();
        (h.version_match, h.multiplayer, h.slots) = (true, true, [SLOT_NONE; 16]);
        h
    }

    fn asks(h: &mut Script, name: &str, slot: u8) {
        h.incoming.name = name.into();
        connection_request(&mut Session::new(h, true), i64::from(slot), 0);
    }

    /// The answer to a client's first request was lost, and it connects again.
    #[test]
    fn a_client_that_connects_again_gets_its_seat() {
        let mut h = launched();
        asks(&mut h, "Player 1", 7);
        asks(&mut h, "Player 1", 8);
        assert_eq!(h.slots[..3], [SLOT_NONE, 8, SLOT_NONE]);
        assert_eq!(h.unregistered, Some(7), "nobody waits for the first connection");
        assert_eq!(h.registered, Some(8));
        assert!(h.responses.iter().all(|r| (r.error, r.lobby_slot) == (CONNECTION_ACCEPTED as i32, 1)));
    }

    #[test]
    fn a_seat_is_not_given_to_another_machine() {
        let mut h = launched();
        asks(&mut h, "Player 0", SLOT_SERVER);
        asks(&mut h, "Player 1", 7);
        let seats = h.slots;
        for name in ["Player 1", "Player 0"] {
            asks(&mut h, name, 17);
            assert_eq!((h.slots, h.unregistered), (seats, None), "{name}: the players stay");
            assert_eq!(h.registered, Some(7), "{name}: the refused connection has nothing here");
            let refusal = ConnectionReply {
                slot: 17,
                error: CONNECTION_GAME_FULL as i32,
                send_to: 17,
                lobby_slot: 0xff,
                unregister: true,
            };
            assert_eq!(h.responses.last(), Some(&refusal), "{name}");
        }
    }

    /// The host gave the silent connection up before the client connected again.
    #[test]
    fn a_client_that_was_given_up_can_come_back() {
        for (name, seat, kind) in [("Player 1", 1, PlayerKind::Human), ("Player 8", 8, PlayerKind::Observer)] {
            let mut h = launched();
            asks(&mut h, name, 7);
            boot(&mut Session::new(&mut h, true), 7, true, false);
            assert_eq!(h.slots, [SLOT_NONE; 16]);
            assert_eq!(
                h.saved_player.as_ref().unwrap().1.fields.kind(),
                PlayerKind::Open,
                "the game can start without it"
            );
            asks(&mut h, name, 8);
            assert_eq!(h.slots[seat], 8, "{name}");
            let (_, player) = h.saved_player.unwrap();
            assert_eq!((player.fields.kind(), player.fields.mIsReady, player.name), (kind, true, name.into()));
        }
    }

    /// A player who left has no seat any more.
    #[test]
    fn a_client_that_left_does_not_come_back() {
        let mut h = launched();
        asks(&mut h, "Player 1", 7);
        boot(&mut Session::new(&mut h, true), 7, false, false);
        asks(&mut h, "Player 1", 8);
        assert_eq!(h.slots, [SLOT_NONE; 16]);
        assert_eq!(h.responses.last().map(|r| r.error), Some(CONNECTION_GAME_FULL as i32));
    }

    #[test]
    fn a_full_game_is_refused() {
        // a single player lobby, every slot a human with another name: no name in use, no open slot
        let mut h = script();
        h.version_match = true;
        h.checksum = 0x1234;
        connection_request(&mut Session::new(&mut h, true), 2, 0x1234);
        assert_eq!(
            h.responses,
            [ConnectionReply {
                slot: 2,
                error: CONNECTION_GAME_FULL as i32,
                send_to: 2,
                lobby_slot: 0xff,
                unregister: true
            }]
        );
    }

    #[test]
    fn ordinary_input_passes_without_a_second_world_borrow() {
        let mut h = script();
        h.message_type = super::super::bodies::t::PATH_TO;
        assert!(filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit")));
    }

    /// Player 1 is the new host, 2 and 3 were in the game, 4 is a computer.
    #[test]
    fn a_returning_player_gets_only_a_seat_that_waits() {
        use crate::ids::PlayerId;
        let mut world = crate::World::new();
        for (index, slot, human) in
            [(1, SLOT_SERVER, true), (2, SLOT_NONE, true), (3, SLOT_NONE, true), (4, SLOT_NONE, false)]
        {
            let mut player = Box::new(crate::world::Player::new());
            player.rts.mSlot = slot;
            if human {
                player.objects.mHumanPlayer = Some(crate::ids::PlayerHandle::fixture(1));
            }
            assert!(world.set_player(PlayerId::new(index).unwrap(), player).is_none());
        }
        // (the player asked for, the connection, whether it is taken)
        for (index, slot, taken) in
            [(1, 0, false), (4, 0, false), (2, 0, true), (2, 1, false), (3, 1, true), (0, 2, false), (99, 2, false)]
        {
            let mut h = script();
            (h.message_type, h.origin, h.values[1]) = (NE_RECONNECTION_REQUEST, slot, index);
            system_message(&mut Session::new(&mut h, true), 77, &mut world);
            assert_eq!(h.unregistered, (!taken).then_some(slot), "player {index}, connection {slot}");
        }
        let slots = [1, 2, 3, 4].map(|i| world.player(PlayerId::new(i).unwrap()).unwrap().rts.mSlot);
        assert_eq!(slots, [SLOT_SERVER, 0, 1, SLOT_NONE]);
    }

    #[test]
    fn only_the_host_sets_the_game_s_options() {
        for message_type in [MSG_GAME_OPTIONS, 0xa9] {
            for (origin, passed) in [(SLOT_SERVER, true), (0, false), (1, false)] {
                let mut h = script();
                (h.message_type, h.origin) = (message_type, origin);
                let edit = |_: &mut dyn FnMut(&mut crate::World) -> bool| panic!("unexpected world edit");
                assert_eq!(filter_input(&mut Session::new(&mut h, true), 77, edit), passed);
                assert_eq!(h.events.is_empty(), passed);
            }
        }
    }

    #[test]
    fn only_the_host_removes_players() {
        for origin in [0, 1] {
            let mut h = script();
            (h.message_type, h.origin, h.destination) = (NE_CONNECTION_RESPONSE, origin, SLOT_SERVER);
            h.values[0] = CONNECTION_REMOVED_BY_HOST as usize;
            assert!(!filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit")));
            assert_eq!(h.events, [Event::Refuse(77)]);
        }
        for (origin, passed) in [(SLOT_SERVER, true), (0, false), (1, false)] {
            let mut h = script();
            (h.message_type, h.origin) = (0x2b, origin);
            let edit = |_: &mut dyn FnMut(&mut crate::World) -> bool| panic!("unexpected world edit");
            assert_eq!(filter_input(&mut Session::new(&mut h, true), 77, edit), passed);
            assert_eq!(h.events.is_empty(), passed);
        }
    }

    #[test]
    fn only_the_host_asks_for_a_save() {
        let mut h = script();
        h.message_type = MSG_LOAD_OR_SAVE;
        assert!(!filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit")));
        assert_eq!(h.events, [Event::Refuse(77)]);
    }

    /// Every type there is, as a client's and as the host's own. A type that is new here is refused until it is named
    /// in `players_send`.
    #[test]
    fn a_client_s_message_is_taken_only_if_players_send_its_type() {
        let mut taken = Vec::new();
        for message_type in 0..=u8::MAX {
            let mut h = script();
            (h.message_type, h.origin) = (message_type, 3);
            let passed = filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit"));
            let refused = h.events == [Event::Refuse(77)];
            assert!(!(passed && !h.events.is_empty()), "{message_type:#x}: {:?}", h.events);
            if !refused {
                taken.push(message_type);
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
            0x90, 0x92, 0x93, 0x94, 0x95, 0x96, 0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f,
            0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xab, 0xac, 0xad, 0xae,
            0xb0,
        ];
        assert_eq!(taken, sent);
        // the host's own of the same types are not asked
        for message_type in [MSG_LOAD_OR_SAVE, NE_COMMUNICATIONS_TICK, NE_START_GAME, 0x5d, 0x6a, 0x70, 0x97, 0xaf] {
            let mut h = script();
            (h.message_type, h.origin) = (message_type, SLOT_SERVER);
            assert!(filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit")));
        }
    }

    #[test]
    fn every_machine_runs_a_client_s_order() {
        let host_only: Vec<u8> = (0..=u8::MAX).filter(|&kind| client_destination(kind) == SLOT_SERVER).collect();
        assert_eq!(host_only, [0x7e, MSG_LOAD_MAIN_SCREEN_RESPONSE, MSG_LOAD_OR_SAVE_RESPONSE]);
        assert!((0..=u8::MAX).all(|kind| host_only.contains(&kind) || client_destination(kind) == SLOT_NONE));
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
            server_remove(&mut Session::new(&mut h, true), 2, false, false, false, &mut crate::World::new());
            assert_eq!(h.unregistered, Some(0));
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
        (h.message_type, h.origin) = (NE_CONNECTION_RESPONSE, SLOT_SERVER);
        h.destination = SLOT_SERVER;
        h.values[0] = CONNECTION_REMOVED_BY_HOST as usize;
        assert!(!filter_input(&mut Session::new(&mut h, true), 77, |_| panic!("unexpected world edit")));
        assert_eq!(h.events.last(), Some(&Event::BecomeClient));
    }

    #[test]
    fn a_vote_closes_when_everyone_voted() {
        let sim_world = &mut crate::World::new();
        // two players voted yes and no before; the third yes passes it, the votes reset
        let mut h = script();
        h.new_message = 0x1000;
        h.players = 3;
        h.server.mNumVotes = 2;
        h.server.mYesVotes = 1;
        h.server.mNoVotes = 1;
        h.server.mVoteEdict = 7;
        cast_vote(&mut Session::new(&mut h, true), 4, true, 2, sim_world);
        assert!(h.server.mVoted[4]);
        assert_eq!((h.server.mVoteEdict, h.server.mNumVotes, h.server.mYesVotes, h.server.mNoVotes), (0, 0, 0, 0));
        assert_eq!(h.records, [(MSG_NEW_EDICT_ENACTED, vec![7, 3, 1, 1])]);
        assert_eq!(h.events.first(), Some(&Event::Broadcast(0x1000)));
        assert_eq!(h.events.last(), Some(&Event::Release(0x1000)));
    }

    #[test]
    fn a_refusal_while_joining_leaves() {
        let sim_world = &mut crate::World::new();
        for (error, text, how) in [
            (CONNECTION_BAD_CHECKSUM, IDS_ONE_OR_MORE_OF_YOUR_FILES, Leave::Show),
            (CONNECTION_VERSION_MISMATCH, IDS_TO_JOIN_THIS_GAME_YOU, Leave::Versions),
        ] {
            let mut h = script();
            h.message_type = NE_CONNECTION_RESPONSE;
            h.values[0] = error as usize;
            h.client.mUISlotNumber = 0xff;
            client_message(&mut Session::new(&mut h, false), 9, sim_world);
            assert_eq!(h.events, [Event::Leave(text, how, 9)]);
        }
    }

    #[test]
    fn a_selection_takes_a_new_id() {
        let sim_world = &mut crate::World::new();
        let mut h = script();
        h.message_type = 0x4e;
        h.client.mFastSelectionID = 0xff;
        h.server.mFastSelectionID = 7;
        local_input(&mut Session::new(&mut h, false), 5, sim_world);
        assert_eq!(h.client.mFastSelectionID, 0);
        assert!(!h.client.mIsExecutingSelection);
        assert_eq!(h.server.mFastSelectionID, 7);
        assert_eq!(h.events, [Event::FastId(5, 0), Event::Selection(5)]);
    }

    /// The physics thread holds the World for a whole tick and takes the selection lock for each order in it. The UI
    /// thread sends a selection with the World free, so it must not wait for the World with that lock in hand.
    #[test]
    fn a_unit_is_selected_while_a_tick_executes_an_order() {
        use std::sync::{mpsc, Arc, Mutex};
        let (selection, world) = (Arc::new(Section::default()), Arc::new(Mutex::new(())));
        let (done, finished) = mpsc::channel();
        let (held, world_held) = mpsc::channel();
        let (waiting, selecting) = mpsc::channel();
        let tick = (selection.clone(), world.clone(), done.clone());
        std::thread::spawn(move || {
            let (selection, world, done) = tick;
            let _world = world.lock().unwrap();
            held.send(()).unwrap();
            selecting.recv().unwrap();
            let mut h = script();
            h.selection_lock = Some(selection);
            drop(h.acquire(Lock::FastSelection));
            done.send("order").unwrap();
        });
        std::thread::spawn(move || {
            world_held.recv().unwrap();
            let mut h = script();
            h.selection_lock = Some(selection);
            h.message_type = 0x4e;
            prepare_input(&mut Session::new(&mut h, true), 5, |edit| {
                waiting.send(()).unwrap();
                let _world = world.lock().unwrap();
                edit(&mut crate::World::new());
            });
            assert_eq!(h.events, [Event::FastId(5, 1), Event::Selection(5)]);
            done.send("selection").unwrap();
        });
        for _ in 0..2 {
            finished
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("the selection and the tick wait for each other");
        }
    }

    #[test]
    fn client_tick_wraps_the_physics_clock_and_uses_the_wire_bytes() {
        let sim_world = &mut crate::World::new();
        let mut h = script();
        h.physics_time = u32::MAX - 1;
        h.values = [0, 0x103, 0x113, 1, 1];
        communications_tick(&mut Session::new(&mut h, false), 55, sim_world);
        assert_eq!(h.physics_time, 1);
        assert_eq!(h.tick, Some([0, 3, 1, 1, 19]));
    }

    #[test]
    fn physics_tick_preserves_wire_fields_and_side_specific_reference_order() {
        let sim_world = &mut crate::World::new();
        for server in [true, false] {
            let mut h = script();
            h.inputs = vec![71];
            h.destination = SLOT_NONE;
            h.values = [0, 3, 19, 1, 0];
            h.new_message = 70;
            communications_tick(&mut Session::new(&mut h, server), 55, sim_world);
            assert_eq!(h.tick, Some([1, 3, 1, 0, 19]));
            let mut expected = [Event::Queue(70), Event::Queue(71), Event::Retain(71)];
            if !server {
                expected.swap(1, 2);
            }
            assert_eq!(h.events, expected);
        }
    }
}

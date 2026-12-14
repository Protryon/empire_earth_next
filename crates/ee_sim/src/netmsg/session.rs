//! The game's lock-step server and client (`EEServer.cpp`, `EEClient.cpp`; game messages round 6): the connection
//! handling (the join request's refusals and acceptance, the boots, the removals), the lobby's slots and players, the
//! communications ticks' inputs, the edict votes, the laggers, the slot info, the host migration's restart and the
//! client's answers to the server, as decisions over one C++ host (`EESessionHost` in EEServer.cpp) whose operations
//! are the world, lobby, UI and engine calls those members made, each in the original's order.
//!
//! Each session keeps private copies of its lobby players. A new connection
//! brings its own name and version and cannot overwrite a nested call's slots.

use crate::app::options_fields::EeAppOptionsPlayerFields;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;

// ---- the host's operations (v0: the kind, then the values) ----
/// a message sent (`EE_NETMSG_SESS_SEND_*`)
pub const EE_NETMSG_SESS_OP_SEND: u32 = 6;
/// a message's member or call (`EE_NETMSG_SESS_MSG_*`, v1 the message)
pub const EE_NETMSG_SESS_OP_MSG: u32 = 7;
/// the UI (`EE_NETMSG_SESS_UI_*`)
pub const EE_NETMSG_SESS_OP_UI: u32 = 8;
/// a sound: v0 0 the server's (v1 out of sync), else `EELoadSound` of sound v0 (1 out of sync, 2 resending, 3 booted)
pub const EE_NETMSG_SESS_OP_SOUND: u32 = 10;
/// the world (`EE_NETMSG_SESS_WORLD_*`)
pub const EE_NETMSG_SESS_OP_WORLD: u32 = 11;
/// the engine's server or client (`EE_NETMSG_SESS_COMMS_*`)
pub const EE_NETMSG_SESS_OP_COMMS: u32 = 12;
/// the game start (`EE_NETMSG_SESS_START_*`)
pub const EE_NETMSG_SESS_OP_START: u32 = 13;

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

// sends
/// `SendConnectionResponse(v1 slot, v2 error, v3 send-to slot, v4 lobby slot, v5 unregister)`
pub const EE_NETMSG_SESS_SEND_RESPONSE: i64 = 0;
/// `ProcessLocalUserInput(NewConnectionResponse(v1 error, v2 send-to slot, v3 lobby slot), v4)`
pub const EE_NETMSG_SESS_SEND_LOCAL_RESPONSE: i64 = 1;
/// `gCommunications->ProcessLocalUserInput(EENewFullGameOptions(gGameOptions), v1)`
pub const EE_NETMSG_SESS_SEND_FULL_OPTIONS: i64 = 2;
/// a new `EEMRecord(v1 type, {v3 .. v3 + v2})`: answers the message
pub const EE_NETMSG_SESS_SEND_NEW_RECORD: i64 = 4;
/// the server's `SendPingStat(v1, the float bits v2)`
pub const EE_NETMSG_SESS_SEND_PING_STAT: i64 = 5;
/// the server's slot info of player v1 at send-to slot v2 (`gCommunications->ProcessLocalUserInput`, no slot)
pub const EE_NETMSG_SESS_SEND_SLOT_INFO: i64 = 6;
/// a new physics tick (v1 inputs, v2 ticks, v3 checksum, v4 dump, v5 PTs per second): answers the message
pub const EE_NETMSG_SESS_SEND_PHYSICS_TICK: i64 = 7;
/// the client's connection check's answer (v1 the ping's start), `ProcessLocalUserInput` to no slot
pub const EE_NETMSG_SESS_SEND_CHECK_RESPONSE: i64 = 8;

// messages
pub const EE_NETMSG_SESS_MSG_TYPE: i64 = 0;
pub const EE_NETMSG_SESS_MSG_ORIGIN: i64 = 1;
pub const EE_NETMSG_SESS_MSG_FOR_SLOT: i64 = 2;
/// an engine message's member v2 (`NEMRecord::Value`)
pub const EE_NETMSG_SESS_MSG_NE_VALUE: i64 = 3;
pub const EE_NETMSG_SESS_MSG_INPUT_COUNT: i64 = 5;

/// the communications tick's input v2
pub const EE_NETMSG_SESS_MSG_INPUT: i64 = 6;
pub const EE_NETMSG_SESS_MSG_REFERENCE: i64 = 7;
pub const EE_NETMSG_SESS_MSG_DEREFERENCE: i64 = 8;
pub const EE_NETMSG_SESS_MSG_EXECUTE: i64 = 9;
/// the game message's selection id = v2
pub const EE_NETMSG_SESS_MSG_SET_FAST_ID: i64 = 10;
/// `EEGameMessageCast(message) != NULL`
pub const EE_NETMSG_SESS_MSG_IS_GAME: i64 = 11;
/// `gPhysics->QueueServerMessage`
pub const EE_NETMSG_SESS_MSG_QUEUE: i64 = 12;
/// the server's `LogResponse`
pub const EE_NETMSG_SESS_MSG_LOG_RESPONSE: i64 = 13;
/// `ProcessLocalUserInput(message, v2)`
pub const EE_NETMSG_SESS_MSG_LOCAL: i64 = 14;
/// from the server's slot, `BroadcastMessage`
pub const EE_NETMSG_SESS_MSG_BROADCAST: i64 = 15;
/// from the server's slot, `SendMessageToAll(message, false)`, released
pub const EE_NETMSG_SESS_MSG_SEND_ALL: i64 = 16;
/// the server's `TakeConnectionRequest`
pub const EE_NETMSG_SESS_MSG_TAKE_REQUEST: i64 = 17;

// UI
/// `PostLobbyUpdatePlayer(v1, 8)`
pub const EE_NETMSG_SESS_UI_LOBBY_PLAYER: i64 = 0;
/// `PostAction(new EEARemovePlayer(v1, v2))`
pub const EE_NETMSG_SESS_UI_ACTION_REMOVE: i64 = 1;
/// `PostAction(new EEABootClientFromCanceledGame(v1))`
pub const EE_NETMSG_SESS_UI_ACTION_BOOT: i64 = 2;
/// `PostAction(new EEAServerMigration)`
pub const EE_NETMSG_SESS_UI_ACTION_MIGRATION: i64 = 3;
/// the main game form's pause event
pub const EE_NETMSG_SESS_UI_PAUSE_EVENT: i64 = 4;
/// string v1 shown (`DisplayMessage(text, true, NULL, v2 ? CancelGameCallback : NULL, v3)`)
pub const EE_NETMSG_SESS_UI_DISPLAY: i64 = 5;
/// the game's chat line: string v1 with player v2's name
pub const EE_NETMSG_SESS_UI_CHAT_PLAYER: i64 = 6;
/// `AddChatLogEntry(string v1, v2)`
pub const EE_NETMSG_SESS_UI_CHAT_TEXT: i64 = 7;
pub const EE_NETMSG_SESS_UI_CLOSE_FORM: i64 = 8;
/// `OpenForm(GetFormByID(v1))`
pub const EE_NETMSG_SESS_UI_OPEN_FORM: i64 = 9;
/// `Push(GetFormByID(v1))`
pub const EE_NETMSG_SESS_UI_PUSH_FORM: i64 = 10;
pub const EE_NETMSG_SESS_UI_CANCEL_GAME: i64 = 11;
/// `CancelGameCallback`
pub const EE_NETMSG_SESS_UI_CANCEL_CALLBACK: i64 = 12;
pub const EE_NETMSG_SESS_UI_LOBBY_FORM: i64 = 13;
pub const EE_NETMSG_SESS_UI_HOST_MIGRATED: i64 = 14;
/// `PostLobbyShowTransferProgress(v1, v2)`
pub const EE_NETMSG_SESS_UI_TRANSFER: i64 = 15;
/// `EELobbyPostConnectStatus(v1)`
pub const EE_NETMSG_SESS_UI_CONNECT_STATUS: i64 = 16;
/// the connecting box with the client's retries
pub const EE_NETMSG_SESS_UI_RETRY: i64 = 17;
/// the client leaves the game: string v1, way v2 (`LEAVE_*`), the response v3 (its version); disconnected
pub const EE_NETMSG_SESS_UI_LEAVE: i64 = 18;
pub const EE_NETMSG_SESS_LEAVE_SHOW: i64 = 0;
pub const EE_NETMSG_SESS_LEAVE_SHOW_VERSIONS: i64 = 1;
pub const EE_NETMSG_SESS_LEAVE_BOOT: i64 = 2;
pub const EE_NETMSG_SESS_LEAVE_QUIET: i64 = 3;

// the world
/// `gWorld.mPlayers[v1]`
pub const EE_NETMSG_SESS_WORLD_PLAYER: i64 = 0;
/// `gWorld.GetPlayerBySlot(v1)`
pub const EE_NETMSG_SESS_WORLD_PLAYER_BY_SLOT: i64 = 1;
/// player v1's `IsHuman()`
pub const EE_NETMSG_SESS_WORLD_IS_HUMAN: i64 = 2;
/// player v1's `mSlot`
pub const EE_NETMSG_SESS_WORLD_SLOT: i64 = 3;
/// player v1's `mHumanPlayer != NULL`
pub const EE_NETMSG_SESS_WORLD_HAS_HUMAN: i64 = 4;
/// player v1's `mPlayerID`
pub const EE_NETMSG_SESS_WORLD_ID: i64 = 5;
/// player v1's `mSlot` = v2
pub const EE_NETMSG_SESS_WORLD_SET_SLOT: i64 = 6;
/// player v1's `mBehindFirewall` = v2
pub const EE_NETMSG_SESS_WORLD_SET_FIREWALL: i64 = 7;
/// human player v1's name = message v2's string
pub const EE_NETMSG_SESS_WORLD_NAME_FROM_MSG: i64 = 8;
/// `gWorld.GetPlayer(v1)->mSlot = v2`
pub const EE_NETMSG_SESS_WORLD_RECONNECT: i64 = 9;
/// `gWorld.RemoveDisconnectedPlayer(v1)`
pub const EE_NETMSG_SESS_WORLD_REMOVE: i64 = 10;
/// the current player's `ExecuteSelectionMessage(v1)`
pub const EE_NETMSG_SESS_WORLD_EXECUTE_SELECTION: i64 = 11;

// the engine
pub const EE_NETMSG_SESS_COMMS_SET_CT: i64 = 0;
pub const EE_NETMSG_SESS_COMMS_SET_CTS_IN_PHYSICS: i64 = 1;
pub const EE_NETMSG_SESS_COMMS_INCREMENT_CTS: i64 = 2;
pub const EE_NETMSG_SESS_COMMS_SET_MP_SESSION: i64 = 3;
pub const EE_NETMSG_SESS_COMMS_SET_HUMANS: i64 = 4;
pub const EE_NETMSG_SESS_COMMS_SET_PT: i64 = 5;
pub const EE_NETMSG_SESS_COMMS_REGISTER: i64 = 6;
pub const EE_NETMSG_SESS_COMMS_UNREGISTER: i64 = 7;
/// the server's `mSendToSlots.clear()`
pub const EE_NETMSG_SESS_COMMS_SEND_TO_CLEAR: i64 = 8;
/// `mSendToSlots.insert(v1, v2)`
pub const EE_NETMSG_SESS_COMMS_SEND_TO_INSERT: i64 = 9;
/// `mSendToSlots.erase(v1)`
pub const EE_NETMSG_SESS_COMMS_SEND_TO_ERASE: i64 = 10;
pub const EE_NETMSG_SESS_COMMS_ABORT_XFER: i64 = 11;
/// `RemovePlayerFromGameInProgress(v1, v2, false, v3)`
pub const EE_NETMSG_SESS_COMMS_REMOVE_IN_PROGRESS: i64 = 12;
/// the saved game or scenario (load type v1) sent to lobby slot v2's client
pub const EE_NETMSG_SESS_COMMS_XFER_GAME_FILE: i64 = 13;
pub const EE_NETMSG_SESS_COMMS_START_GAME: i64 = 14;
pub const EE_NETMSG_SESS_COMMS_PAUSE_GAME: i64 = 15;
/// the host removed: the server deleted, a client made (`gCommunications`)
pub const EE_NETMSG_SESS_COMMS_BECOME_CLIENT: i64 = 16;
pub const EE_NETMSG_SESS_COMMS_LOWEST_CTS: i64 = 17;
pub const EE_NETMSG_SESS_COMMS_DISCONNECT: i64 = 18;
/// `gLocalPlayerOut` = v1
pub const EE_NETMSG_SESS_COMMS_LOCAL_OUT: i64 = 19;
/// `PlatSleep(v1)`
pub const EE_NETMSG_SESS_COMMS_SLEEP: i64 = 20;
/// protocol 0 kept for the slot info's local address (`NEProtocol::GetProtocol`)
pub const EE_NETMSG_SESS_COMMS_PROTOCOL: i64 = 21;

// the game start
/// the start message v1's time, the physics' random draw, the teams, the protocol's status
pub const EE_NETMSG_SESS_START_PREP: i64 = 0;
/// the graphics resumed, waited for
pub const EE_NETMSG_SESS_START_RESUME: i64 = 1;
/// the physics' timer started, waited for; the main game form's state 0
pub const EE_NETMSG_SESS_START_PHYSICS: i64 = 2;

// ---- the strings and codes ----
const IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME: i64 = 10001;
const IDS_NO_OPEN_SLOTS_LEFT_IN_GAME: i64 = 10002;
const IDS_SERVER_HAS_REMOVED_YOU_FROM_GAME: i64 = 10007;
const IDS_TO_JOIN_THIS_GAME_YOU: i64 = 10008;
const IDS_HOST_OF_THIS_GAME_HAS_GONE: i64 = 10011;
const IDS_COULD_NOT_CONNECT_TO_SELECTED: i64 = 10012;
const IDS_FILE_TRANSFER_FAILED: i64 = 10064;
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

const SLOT_SERVER: i64 = 0xfe;
const SLOT_NONE: i64 = 0xff;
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
const NE_XFER_STATUS: u8 = 0x3c;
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
    fn lock(&mut self, lock: Lock, on: bool);
    fn multiplayer_game(&self) -> bool;
    fn load_type(&self) -> i64;
    fn game_state(&self) -> u8;
    fn default_color(&self, index: usize) -> i64;
    fn citizens_default(&self) -> i64;
    fn version_match(&self) -> bool;
    fn binary_checksum(&self) -> i64;
    fn current_ct(&self) -> i64;
    fn cts_in_physics(&self) -> i64;
    fn humans(&self) -> u8;
    fn mp_session(&self) -> bool;
    fn player_number(&self) -> i64;
    fn current_pt(&self) -> i64;
    fn my_send_to_slot(&self) -> i64;
    fn num_players(&self) -> u8;
    fn world_players(&self) -> i64;
    fn time(&self) -> i64;
    fn screen_active(&self) -> bool;
    fn engine_choices(&self) -> i64;
    fn form_is_current(&self, form: i64) -> bool;
    fn send_to_slot(&self, slot: u8) -> u8;
    fn player_send_to(&self, slot: u8) -> u8;
    fn default_player(&self) -> LobbyPlayer;
    fn incoming(&self) -> &LobbyPlayer;
    fn load_slot(&self, slot: usize) -> LobbyPlayer;
    fn store_slot(&mut self, slot: usize, player: &LobbyPlayer);
    fn same_name(&self, a: &[u8], b: &[u8], ignore_case: bool) -> bool;
    fn player_name_matches(&self, name: &[u8], player: u64) -> bool;
    fn record_name(&self, message: u64) -> Vec<u8>;
    fn send_player(&mut self, player: &LobbyPlayer, slot: u8, from_server: bool);
    fn slot_update(&mut self, slot: u8, player: &EeAppOptionsPlayerFields);
    fn op(&mut self, op: u32, v: [i64; 8]) -> i64;
}

fn args(values: &[i64]) -> [i64; 8] {
    let mut v = [0i64; 8];
    v[..values.len()].copy_from_slice(values);
    v
}

/// The bodies' view of the host: one method per kind of operation.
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

    fn call(&mut self, op: u32, values: &[i64]) -> i64 {
        self.h.op(op, args(values))
    }
    fn migrating(&mut self) -> bool {
        if self.server {
            self.h.server(|t| t.mIsMigrating)
        } else {
            self.h.client(|t| t.mIsMigrating)
        }
    }
    fn fast_id(&mut self, advance: bool) -> i64 {
        let next = |id: &mut u8| {
            if advance {
                *id = id.wrapping_add(1);
            }
            i64::from(*id)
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
    fn send(&mut self, values: &[i64]) -> i64 {
        self.call(EE_NETMSG_SESS_OP_SEND, values)
    }
    fn response(&mut self, slot: i64, error: i64, send_to: i64, ui: i64, unregister: bool) {
        self.send(&[EE_NETMSG_SESS_SEND_RESPONSE, slot, error, send_to, ui, unregister as i64]);
    }
    fn new_record(&mut self, message_type: u8, values: &[i64]) -> u64 {
        let mut v = vec![EE_NETMSG_SESS_SEND_NEW_RECORD, message_type as i64, values.len() as i64];
        v.extend_from_slice(values);
        self.send(&v) as u64
    }
    fn msg(&mut self, kind: i64, m: u64) -> i64 {
        self.call(EE_NETMSG_SESS_OP_MSG, &[kind, m as i64])
    }
    fn msg2(&mut self, kind: i64, m: u64, a: i64) -> i64 {
        self.call(EE_NETMSG_SESS_OP_MSG, &[kind, m as i64, a])
    }
    fn ne(&mut self, m: u64, index: i64) -> i64 {
        self.msg2(EE_NETMSG_SESS_MSG_NE_VALUE, m, index)
    }
    fn record(&mut self, m: u64) -> Record {
        let message_type = self.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8;
        let bytes = self.h.record_bytes(m);
        Record { message_type, bytes }
    }
    fn ui(&mut self, values: &[i64]) {
        self.call(EE_NETMSG_SESS_OP_UI, values);
    }
    fn world(&mut self, values: &[i64]) -> i64 {
        self.call(EE_NETMSG_SESS_OP_WORLD, values)
    }
    fn comms(&mut self, values: &[i64]) -> i64 {
        self.call(EE_NETMSG_SESS_OP_COMMS, values)
    }
    fn start(&mut self, values: &[i64]) {
        self.call(EE_NETMSG_SESS_OP_START, values);
    }
    fn multiplayer(&mut self) -> bool {
        self.h.multiplayer_game()
    }
    fn send_to(&mut self, lobby_slot: i64) -> i64 {
        i64::from(self.h.send_to_slot((lobby_slot & 0xff) as u8))
    }
    fn game_state(&mut self) -> i64 {
        i64::from(self.h.game_state())
    }
    fn for_me(&mut self, input: u64) -> bool {
        let slot = self.msg(EE_NETMSG_SESS_MSG_FOR_SLOT, input);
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
    fn i32(&self, index: u32) -> i64 {
        self.raw(index) as u32 as i32 as i64
    }
    fn u8(&self, index: u32) -> i64 {
        self.raw(index) as u8 as i64
    }
    fn u16(&self, index: u32) -> i64 {
        self.raw(index) as u16 as i64
    }
    fn bool(&self, index: u32) -> bool {
        self.raw(index) as u8 != 0
    }
    /// a float member's bits
    fn f32_bits(&self, index: u32) -> i64 {
        self.raw(index) as u32 as i64
    }
}

// ---- the server (EEServer.cpp) ----

/// `EEServer::ProcessConnectionRequest`: refuses a wrong version or checksum, a closed game, a name in use or a full
/// game; else gives the client a slot, sends it the options and players and starts the saved game's or scenario's
/// transfer (the join request's player is `SessHost::incoming`).
pub fn connection_request<H: SessHost + ?Sized>(s: &mut Session<H>, slot: i64, checksum: i64) {
    let mut ok = true;
    s.h.lock(Lock::CommunicationsTick, true);
    s.h.lock(Lock::WriteOptions, true);
    s.h.lock(Lock::Ping, true);
    s.h.lock(Lock::SlotSearch, true);
    if !s.h.version_match() {
        s.response(slot, CONNECTION_VERSION_MISMATCH, slot, 0xff, true);
        ok = false;
    } else if checksum != s.h.binary_checksum() {
        s.response(slot, CONNECTION_BAD_CHECKSUM, slot, 0xff, true);
        ok = false;
    }
    if slot == SLOT_SERVER {
        s.comms(&[EE_NETMSG_SESS_COMMS_SEND_TO_CLEAR]);
        s.comms(&[EE_NETMSG_SESS_COMMS_LOCAL_OUT, 0]);
        let count = if s.h.multiplayer_game() { 16 } else { 2 };
        s.player.fields.mType = 3;
        if !s.multiplayer() {
            for i in 0..16i64 {
                s.player = s.h.load_slot(i as usize);
                let color = s.h.default_color((i) as usize);
                s.player.fields.mColor = color as u32;
                s.player.fields.mIsLocal = false;
                s.player.fields.mSlot = i as u32;
                let citizens = s.h.citizens_default();
                s.player.fields.mStartingCitizens = citizens as u32;
                s.player.fields.mIsReady = false;
                s.player.fields.mPing = 0.;
                s.player.name.clear();
                s.player.fields.mTeam = 0;
                if i + 1 > count || i >= 8 {
                    s.player.fields.mType = 4;
                } else if i == 1 && !s.h.multiplayer_game() {
                    s.player.fields.mTeam = 0;
                } else {
                    s.player.fields.mType = 3;
                }
                s.h.store_slot(i as usize, &s.player);
            }
        }
    }
    if ok && s.game_state() == 1 {
        s.response(slot, CONNECTION_GAME_IN_PROGRESS_AS_SENT, slot, 0xff, true);
        ok = false;
    }
    'done: {
        if !s.multiplayer() {
            if !ok {
                break 'done;
            }
            for i in 0..16i64 {
                s.player = s.h.load_slot(i as usize);
                let t = i64::from(s.player.fields.mType);
                if (t == 1 || t == 2) && s.h.same_name(&s.player.name, &s.h.incoming().name, true) {
                    s.response(slot, CONNECTION_NAME_IN_USE, slot, 0xff, true);
                    break 'done;
                }
            }
            if s.h.load_type() == 2 {
                ok = false;
                for i in 0..16i64 {
                    s.player = s.h.load_slot(i as usize);
                    if s.h.same_name(&s.player.name, &s.h.incoming().name, false)
                        && i64::from(s.player.fields.mType) == 3
                    {
                        ok = true;
                        break;
                    }
                }
                if !ok {
                    s.response(slot, CONNECTION_GAME_FULL, slot, 0xff, true);
                }
            }
        }
        if !ok {
            break 'done;
        }
        let mut index = (slot != SLOT_SERVER) as i64;
        while index < 16 {
            s.player = s.h.load_slot(index as usize);
            let t = i64::from(s.player.fields.mType);
            if s.multiplayer() {
                if t != 1 && t != 2 {
                    index += 1;
                    continue;
                }
            } else {
                if t != 3 {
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
            s.response(slot, CONNECTION_GAME_FULL, slot, 0xff, true);
            break 'done;
        }
        s.response(slot, CONNECTION_ACCEPTED, slot, index, false);
        if !s.multiplayer() {
            let load_type = s.h.load_type();
            let loaded = i64::from(s.player.fields.mLoadedType);
            if load_type == 0 {
                let t = i64::from(s.h.incoming().fields.mType);
                s.player.fields.mType = t as u32;
                let color = s.h.default_color((index) as usize);
                s.player.fields.mColor = color as u32;
                s.player.name.clone_from(&s.h.incoming().name);
                let incoming = &s.h.incoming().fields;
                s.player.fields.mTeam = incoming.mTeam;
                s.player.fields.mPing = incoming.mPing;
                s.player.fields.mIsReady = incoming.mIsReady;
                s.player.fields.mSlot = index as u32;
                s.player.fields.mIsLocal = index == 0;
            } else if load_type == 2 && (loaded == 1 || loaded == 2) {
                s.player.fields.mType = loaded as u32;
            } else {
                let t = i64::from(s.h.incoming().fields.mType);
                s.player.fields.mType = t as u32;
                s.player.name.clone_from(&s.h.incoming().name);
            }
        } else {
            s.player.fields.mIsReady = true;
        }
        s.comms(&[EE_NETMSG_SESS_COMMS_SEND_TO_INSERT, index, slot]);
        s.h.current_ct();
        s.send(&[EE_NETMSG_SESS_SEND_FULL_OPTIONS, slot]);
        for i in 0..16i64 {
            if i != index {
                s.other = s.h.load_slot(i as usize);
            } else {
                s.other = s.player.clone();
            }
            s.h.current_ct();
            s.h.send_player(&s.other, slot as u8, false);
            let other_slot = i64::from(s.other.fields.mSlot);
            s.ui(&[EE_NETMSG_SESS_UI_LOBBY_PLAYER, other_slot]);
        }
        for i in 0..16i64 {
            let send_slot = s.send_to(i);
            if send_slot != SLOT_NONE {
                s.h.send_player(&s.player, send_slot as u8, false);
                let player_slot = i64::from(s.player.fields.mSlot);
                s.ui(&[EE_NETMSG_SESS_UI_LOBBY_PLAYER, player_slot]);
            }
        }
        let player_slot = i64::from(s.player.fields.mSlot);
        let send_slot = s.send_to(player_slot);
        s.comms(&[EE_NETMSG_SESS_COMMS_REGISTER, send_slot]);
        s.send(&[EE_NETMSG_SESS_SEND_LOCAL_RESPONSE, CONNECTION_PLAYER_JOINED, slot, index, slot]);
        let load_type = s.h.load_type();
        if load_type == 2 || load_type == 1 {
            s.comms(&[EE_NETMSG_SESS_COMMS_XFER_GAME_FILE, load_type, player_slot]);
        }
        let player_slot = i64::from(s.player.fields.mSlot);
        s.h.store_slot(player_slot as usize, &s.player);
    }
    s.h.lock(Lock::SlotSearch, false);
    s.h.lock(Lock::Ping, false);
    s.h.lock(Lock::WriteOptions, false);
    s.h.lock(Lock::CommunicationsTick, false);
}

/// `EEServer::BootPlayer`: in a running game drops the player; the host leaving tells every client the host is gone;
/// in the lobby reopens the slot, tells the client why and stands in for its load response.
pub fn boot<H: SessHost + ?Sized>(s: &mut Session<H>, slot: i64, booted: bool, exiting: bool) {
    let in_game = s.game_state() != 2 && (s.game_state() != 0 || s.migrating()) && s.game_state() != 1;
    if in_game {
        s.comms(&[EE_NETMSG_SESS_COMMS_REMOVE_IN_PROGRESS, slot, booted as i64, exiting as i64]);
    } else if slot == SLOT_SERVER {
        for i in 1..16i64 {
            let send_slot = s.send_to(i);
            if send_slot == SLOT_NONE {
                continue;
            }
            s.response(send_slot, CONNECTION_HOST_GONE, send_slot, 0xff, true);
        }
        let error = if exiting { CONNECTION_GAME_EXITING } else { CONNECTION_REMOVED_BY_HOST };
        s.send(&[EE_NETMSG_SESS_SEND_LOCAL_RESPONSE, error, SLOT_SERVER, 0xff, SLOT_SERVER]);
    } else {
        s.h.lock(Lock::Removal, true);
        for i in 0..16i64 {
            if s.send_to(i) != slot {
                continue;
            }
            if s.game_state() == 0 {
                s.h.lock(Lock::WriteOptions, true);
                s.player = s.h.load_slot(i as usize);
                let xfer = i64::from(s.player.fields.mTransferID);
                s.comms(&[EE_NETMSG_SESS_COMMS_ABORT_XFER, xfer]);
                s.player.fields.mIsReady = false;
                s.player.fields.mIsLocal = false;
                s.player.fields.mTransferID = 0;
                s.player.fields.mType = 3;
                if s.h.load_type() == 0 {
                    s.player.fields.mLoadedType = 3;
                    s.player.name.clear();
                    s.player.fields.mPing = 0.;
                    let color = s.h.default_color((i) as usize);
                    s.player.fields.mColor = color as u32;
                    s.player.fields.mTeam = 0;
                    s.player.fields.mB36 = false;
                    let citizens = s.h.citizens_default();
                    s.player.fields.mStartingCitizens = citizens as u32;
                    s.player.fields.mEngine = 0;
                    // port: kEECPChoiceClassic
                }
                s.h.send_player(&s.player, SLOT_NONE as u8, true);
                let player_slot = i64::from(s.player.fields.mSlot);
                s.ui(&[EE_NETMSG_SESS_UI_LOBBY_PLAYER, player_slot]);
                s.h.store_slot(player_slot as usize, &s.player);
                s.h.lock(Lock::WriteOptions, false);
            }
            if exiting {
                s.response(slot, CONNECTION_GAME_EXITING, slot, 0xff, false);
            } else if booted {
                s.response(slot, CONNECTION_REMOVED_BY_HOST, slot, 0xff, false);
            }
            if s.game_state() == 1 || s.game_state() == 2 {
                let m = match s.h.server(|t| t.mLoadState) {
                    2 => s.new_record(MSG_LOAD_MAIN_SCREEN_RESPONSE, &[slot, 0xff]),
                    1 => s.new_record(MSG_START_LOADING_RESPONSE, &[slot, 0xff, 0]),
                    _ => 0,
                };
                if m != 0 {
                    s.msg2(EE_NETMSG_SESS_MSG_LOCAL, m, SLOT_SERVER);
                    s.h.server(|t| t.mNumDroppedLoaders = t.mNumDroppedLoaders.wrapping_add(1));
                }
            }
            s.comms(&[EE_NETMSG_SESS_COMMS_UNREGISTER, slot]);
            s.comms(&[EE_NETMSG_SESS_COMMS_SEND_TO_ERASE, i]);
            break;
        }
        s.h.lock(Lock::Removal, false);
    }
}

/// `EEServer::ExecuteRemovePlayer`: ours shows the booted or out-of-sync box and ends the game, another's is
/// announced in the chat log, unregistered and removed; the matching sound.
pub fn server_remove<H: SessHost + ?Sized>(s: &mut Session<H>, player: i64, booted: bool, oos: bool, exiting: bool) {
    if s.h.server(|t| t.mHasLeftGame) {
        return;
    }
    if player == SLOT_SERVER {
        s.h.server(|t| t.mHasLeftGame = true);
        if exiting {
            s.ui(&[EE_NETMSG_SESS_UI_CANCEL_CALLBACK]);
        } else {
            let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
            s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, text, 1, 1]);
        }
    } else {
        let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
        let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, player]);
        s.ui(&[EE_NETMSG_SESS_UI_CHAT_PLAYER, text, p]);
        if !booted {
            s.h.lock(Lock::CommunicationsTick, true);
            let send_slot = i64::from(s.h.player_send_to((player) as u8));
            s.comms(&[EE_NETMSG_SESS_COMMS_UNREGISTER, send_slot]);
            s.h.lock(Lock::CommunicationsTick, false);
        }
        s.world(&[EE_NETMSG_SESS_WORLD_REMOVE, player]);
    }
    if !booted {
        let humans = i64::from(s.h.humans());
        s.comms(&[EE_NETMSG_SESS_COMMS_SET_HUMANS, (humans - 1) & 0xff]);
    }
    if !exiting {
        s.call(EE_NETMSG_SESS_OP_SOUND, &[0, oos as i64]);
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
fn communications_tick<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    let count = s.msg(EE_NETMSG_SESS_MSG_INPUT_COUNT, m);
    let ticks = s.ne(m, 1) & 0xff;
    let mut inputs = 0i64;
    for i in 0..count {
        let input = s.msg2(EE_NETMSG_SESS_MSG_INPUT, m, i) as u64;
        if s.for_me(input) {
            inputs += 1;
        }
    }
    if ticks != 0xff {
        if !s.server {
            let pt = s.h.current_pt();
            s.comms(&[EE_NETMSG_SESS_COMMS_SET_PT, (pt as u64).wrapping_add(ticks as u64) as i64]);
        }
        let checksum = (s.ne(m, 3) != 0) as i64;
        let dump = (s.ne(m, 4) != 0) as i64;
        let rate = s.ne(m, 2) & 0xff;
        let tick = s.send(&[EE_NETMSG_SESS_SEND_PHYSICS_TICK, inputs, ticks, checksum, dump, rate]) as u64;
        s.h.lock(Lock::PhysicsQueue, true);
        s.msg(EE_NETMSG_SESS_MSG_QUEUE, tick);
        for i in 0..count {
            let input = s.msg2(EE_NETMSG_SESS_MSG_INPUT, m, i) as u64;
            if s.for_me(input) {
                if s.server {
                    s.msg(EE_NETMSG_SESS_MSG_QUEUE, input);
                    s.msg(EE_NETMSG_SESS_MSG_REFERENCE, input);
                } else {
                    s.msg(EE_NETMSG_SESS_MSG_REFERENCE, input);
                    s.msg(EE_NETMSG_SESS_MSG_QUEUE, input);
                }
            }
        }
        s.h.lock(Lock::PhysicsQueue, false);
    } else {
        s.h.lock(Lock::PhysicsQueue, true);
        if s.server {
            s.comms(&[EE_NETMSG_SESS_COMMS_INCREMENT_CTS]);
            s.h.lock(Lock::PhysicsQueue, false);
            s.h.cts_in_physics(); // the original reads it and drops it
        } else {
            s.h.cts_in_physics();
            s.comms(&[EE_NETMSG_SESS_COMMS_INCREMENT_CTS]);
            s.h.lock(Lock::PhysicsQueue, false);
        }
        for i in 0..count {
            let input = s.msg2(EE_NETMSG_SESS_MSG_INPUT, m, i) as u64;
            if s.for_me(input) {
                lobby_input(s, input);
            }
        }
    }
}

/// `EEServer::ProcessSystemMessage`: ping answers (sent on as quality stats), communications ticks, join requests,
/// disconnections (the player removed), reconnections; load/save and lag messages execute.
pub fn system_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    match s.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8 {
        NE_CONNECTION_CHECK_RESPONSE => {
            s.h.lock(Lock::SlotSearch, true);
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            let mut i = 0i64;
            while i < 16 {
                if s.send_to(i) == origin {
                    break;
                }
                i += 1;
            }
            if i < 16 {
                let start = s.ne(m, 0) as u32;
                let ping = (s.h.time() as u32).wrapping_sub(start) / 2;
                let quality = ping_quality(ping);
                s.send(&[EE_NETMSG_SESS_SEND_PING_STAT, i, quality.to_bits() as i64]);
            }
            s.h.lock(Lock::SlotSearch, false);
        }
        NE_COMMUNICATIONS_TICK => communications_tick(s, m),
        NE_CONNECTION_REQUEST => {
            s.msg(EE_NETMSG_SESS_MSG_TAKE_REQUEST, m);
        }
        NE_DISCONNECTION => {
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            let exiting = (s.ne(m, 0) != 0) as i64;
            s.ui(&[EE_NETMSG_SESS_UI_ACTION_REMOVE, origin, exiting]);
            s.msg(EE_NETMSG_SESS_MSG_DEREFERENCE, m);
        }
        NE_RECONNECTION_REQUEST => {
            let player = s.ne(m, 1);
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            s.world(&[EE_NETMSG_SESS_WORLD_RECONNECT, player, origin]);
        }
        MSG_NEW_EDICT_ENACTED => {}
        MSG_LOAD_OR_SAVE | MSG_LAG_STATUS => {
            s.msg(EE_NETMSG_SESS_MSG_EXECUTE, m);
        }
        _ => {}
    }
}

/// `EEServer::FilterPlayerInput`: takes votes, pause and join requests; when the host itself is removed it turns
/// into a client. Whether to pass the message on.
pub fn filter_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) -> bool {
    match s.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8 {
        MSG_LOAD_OR_SAVE_RESPONSE => {
            s.msg(EE_NETMSG_SESS_MSG_LOG_RESPONSE, m);
            s.msg(EE_NETMSG_SESS_MSG_DEREFERENCE, m);
            false
        }
        MSG_EDICT_VOTE => {
            let r = s.record(m);
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            cast_vote(s, origin, r.bool(2), r.u8(3));
            false
        }
        MSG_EDICT_PROPOSAL => {
            let r = s.record(m);
            start_vote(s, r.u16(1))
        }
        NE_REQUEST_PAUSE => {
            s.ui(&[EE_NETMSG_SESS_UI_PAUSE_EVENT]);
            s.msg(EE_NETMSG_SESS_MSG_DEREFERENCE, m);
            false
        }
        NE_CONNECTION_RESPONSE => {
            if s.msg(EE_NETMSG_SESS_MSG_FOR_SLOT, m) != SLOT_SERVER {
                return true;
            }
            let error = s.ne(m, 0) as u32 as i32 as i64;
            if error == CONNECTION_REMOVED_BY_HOST || error == CONNECTION_GAME_EXITING {
                // the server is deleted here: nothing of it is touched after
                s.comms(&[EE_NETMSG_SESS_COMMS_BECOME_CLIENT]);
                false
            } else if error == CONNECTION_PLAYER_JOINED {
                if !s.multiplayer() {
                    s.ui(&[EE_NETMSG_SESS_UI_PUSH_FORM, FORM_LOBBY]);
                }
                true
            } else {
                false
            }
        }
        NE_CONNECTION_REQUEST => {
            s.msg(EE_NETMSG_SESS_MSG_TAKE_REQUEST, m);
            false
        }
        _ => true,
    }
}

/// `EEServer::PrepareLocalInput`, `EEClient::HandleUserInput`: stamps the local input with the fast-selection
/// number; a selection message takes a new number and runs at once.
pub fn local_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    let message_type = s.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8;
    if SELECTION_TYPES.contains(&message_type) {
        if !s.migrating() {
            s.h.lock(Lock::FastSelection, true);
            let id = s.fast_id(true);
            s.msg2(EE_NETMSG_SESS_MSG_SET_FAST_ID, m, id);
            s.executing(true);
            s.world(&[EE_NETMSG_SESS_WORLD_EXECUTE_SELECTION, m as i64]);
            s.executing(false);
            s.h.lock(Lock::FastSelection, false);
        }
    } else if s.msg(EE_NETMSG_SESS_MSG_IS_GAME, m) != 0 {
        s.h.lock(Lock::FastSelection, true);
        let id = s.fast_id(false);
        s.msg2(EE_NETMSG_SESS_MSG_SET_FAST_ID, m, id);
        s.h.lock(Lock::FastSelection, false);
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
fn start_game<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    s.start(&[EE_NETMSG_SESS_START_PREP, m as i64]);
    if s.server {
        let humans = i64::from(s.h.humans());
        s.comms(&[EE_NETMSG_SESS_COMMS_SET_MP_SESSION, (humans != 1) as i64]);
        s.start(&[EE_NETMSG_SESS_START_RESUME]);
        s.comms(&[EE_NETMSG_SESS_COMMS_START_GAME]);
        if !s.h.screen_active() {
            s.comms(&[EE_NETMSG_SESS_COMMS_PAUSE_GAME]);
        } else {
            s.start(&[EE_NETMSG_SESS_START_PHYSICS]);
        }
        if s.h.mp_session() {
            drop_slotless(s);
        }
    } else {
        s.comms(&[EE_NETMSG_SESS_COMMS_SET_MP_SESSION, 1]);
        client_start_game(s);
    }
}

/// the humans without a slot dropped, each announced
fn drop_slotless<H: SessHost + ?Sized>(s: &mut Session<H>) {
    let mut k = 1i64;
    while k < s.h.world_players() {
        let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, k]);
        if s.world(&[EE_NETMSG_SESS_WORLD_IS_HUMAN, p]) == 0 || s.world(&[EE_NETMSG_SESS_WORLD_SLOT, p]) != SLOT_NONE {
            k += 1;
            continue;
        }
        s.ui(&[EE_NETMSG_SESS_UI_CHAT_PLAYER, IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME, p]);
        s.world(&[EE_NETMSG_SESS_WORLD_REMOVE, k]);
        k += 1;
    }
}

/// `EEClient::HandleStartGame`: the graphics resumed, the physics loop started, the main game UI, the humans without
/// a slot dropped.
pub fn client_start_game<H: SessHost + ?Sized>(s: &mut Session<H>) {
    s.start(&[EE_NETMSG_SESS_START_RESUME]);
    s.start(&[EE_NETMSG_SESS_START_PHYSICS]);
    drop_slotless(s);
}

/// The player slot info (the player, its send-to slot, its firewall flag, its address) applied to the world's player
fn slot_info<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    let r = s.record(m);
    s.h.lock(Lock::WriteWorld, true);
    let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, r.u8(1)]);
    if p != 0 {
        s.world(&[EE_NETMSG_SESS_WORLD_SET_SLOT, p, r.u8(2)]);
        if s.world(&[EE_NETMSG_SESS_WORLD_IS_HUMAN, p]) != 0 {
            s.world(&[EE_NETMSG_SESS_WORLD_NAME_FROM_MSG, p, m as i64]);
            s.world(&[EE_NETMSG_SESS_WORLD_SET_FIREWALL, p, r.bool(3) as i64]);
        }
    }
    s.h.lock(Lock::WriteWorld, false);
}

/// `EEServer::HandleLobbyInput`, `EEClient::HandleLobbyInput`: player info (the server also refreshes WON's game
/// info), transfer status, the game start, a connection check (the client answers), a joined player, a player's slot
/// info; the options and player info from others and the rest execute.
fn lobby_input<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    let message_type = s.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8;
    match message_type {
        MSG_FULL_PLAYER_INFORMATION => {
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            if s.server {
                if origin != SLOT_SERVER {
                    let r = s.record(m);
                    s.h.lock(Lock::WriteOptions, true);
                    player_from_record(s, m, &r);
                    let ping = r.f32_bits(5);
                    s.player.fields.mStartingCitizens = r.i32(8) as u32;
                    s.player.fields.mLoadedType = r.i32(3) as i32;
                    s.player.fields.mIsReady = r.bool(9);
                    s.player.fields.mIsLocal = r.bool(10);
                    s.player.fields.mB36 = r.bool(11);
                    s.player.fields.mSlot = r.i32(1) as u32;
                    let slot = i64::from(s.player.fields.mSlot);
                    s.other = s.h.load_slot(slot as usize);
                    let xfer = i64::from(s.other.fields.mTransferID);
                    s.player.fields.mTransferID = xfer as u32;
                    let engine = i64::from(s.other.fields.mEngine); // port: the host's choice
                    s.player.fields.mEngine = engine as u32;
                    s.player.fields.mPing = f32::from_bits(ping as u32);
                    let local = !(slot != 0 && s.send_to(slot) != SLOT_SERVER);
                    s.player.fields.mIsLocal = local;
                    s.h.store_slot(slot as usize, &s.player);
                    s.h.lock(Lock::WriteOptions, false);
                    s.ui(&[EE_NETMSG_SESS_UI_LOBBY_PLAYER, slot]);
                }
            } else if origin != s.h.my_send_to_slot() {
                let r = s.record(m);
                player_from_record(s, m, &r);
                s.player.fields.mPing = f32::from_bits(r.f32_bits(5) as u32);
                s.player.fields.mLoadedType = r.i32(3) as i32;
                s.player.fields.mStartingCitizens = r.i32(8) as u32;
                let engine = r.i32(12);
                let choices = s.h.engine_choices();
                let engine = if (engine as u64) < (choices as u64) { engine } else { 0 }; // port: kEECPChoiceClassic
                s.player.fields.mEngine = engine as u32;
                s.player.fields.mB36 = r.bool(11);
                s.player.fields.mIsReady = r.bool(9);
                s.player.fields.mSlot = r.i32(1) as u32;
                let ui_slot = s.h.client(|t| i64::from(t.mUISlotNumber));
                s.player.fields.mIsLocal = r.i32(1) == ui_slot;
                s.h.lock(Lock::WriteOptions, true);
                let slot = i64::from(s.player.fields.mSlot);
                s.h.store_slot(slot as usize, &s.player);
                s.h.lock(Lock::WriteOptions, false);
                s.h.slot_update(r.i32(1) as u8, &s.player.fields);
            }
        }
        NE_XFER_STATUS => {
            let slot = s.ne(m, 0) & 0xff;
            if s.server {
                let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
                if origin != SLOT_SERVER && s.ne(m, 3) & 0xff == 3 {
                    s.h.lock(Lock::WriteOptions, true);
                    s.player = s.h.load_slot(slot as usize);
                    let mut xfer = s.ne(m, 2) as u32 as i64;
                    if xfer == 0xffff {
                        xfer = i64::from(s.player.fields.mTransferID);
                    }
                    s.comms(&[EE_NETMSG_SESS_COMMS_ABORT_XFER, xfer]);
                    s.player.fields.mTransferID = 0;
                    let player_slot = i64::from(s.player.fields.mSlot);
                    s.h.store_slot(player_slot as usize, &s.player);
                    s.h.lock(Lock::WriteOptions, false);
                }
                if s.ne(m, 3) & 0xff == 4 {
                    s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, IDS_FILE_TRANSFER_FAILED, 0, 1]);
                }
                let percent = s.ne(m, 1) & 0xff;
                s.ui(&[EE_NETMSG_SESS_UI_TRANSFER, slot, percent]);
            } else {
                let percent = s.ne(m, 1) & 0xff;
                s.ui(&[EE_NETMSG_SESS_UI_TRANSFER, slot, percent]);
                if s.ne(m, 3) & 0xff == 4 {
                    s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, IDS_FILE_TRANSFER_FAILED, 0, 1]);
                }
            }
        }
        NE_START_GAME => start_game(s, m),
        NE_CONNECTION_CHECK if !s.server => {
            let start = s.ne(m, 0);
            s.send(&[EE_NETMSG_SESS_SEND_CHECK_RESPONSE, start]);
        }
        NE_CONNECTION_RESPONSE => {
            if s.ne(m, 0) as u32 as i32 as i64 == CONNECTION_PLAYER_JOINED {
                s.ui(&[EE_NETMSG_SESS_UI_LOBBY_FORM]);
            }
        }
        MSG_PLAYER_INFORMATION | MSG_GAME_OPTIONS => {
            let origin = s.msg(EE_NETMSG_SESS_MSG_ORIGIN, m);
            let mine = if s.server { SLOT_SERVER } else { s.h.my_send_to_slot() };
            if origin != mine {
                s.msg(EE_NETMSG_SESS_MSG_EXECUTE, m);
            }
        }
        MSG_PLAYER_SLOT_INFO => slot_info(s, m),
        _ => {
            s.msg(EE_NETMSG_SESS_MSG_EXECUTE, m);
        }
    }
}

/// `EEServer::StartVote`: a running vote is first closed with yes votes for those who have not voted; the votes
/// reset for the edict. True.
fn start_vote<H: SessHost + ?Sized>(s: &mut Session<H>, edict: i64) -> bool {
    let mut index: u8 = 0;
    if s.h.server(|t| t.mVoteEdict != 0) {
        let mut i = s.h.server(|t| t.mNumVotes);
        while (s.h.world_players() as u32).wrapping_sub(1) > i as u32 {
            let mut j = index.wrapping_add(1) as u16;
            while j < 0x100 {
                if s.h.server(|t| t.mVoted[j as usize]) {
                    j += 1;
                    continue;
                }
                index = j as u8;
                cast_vote(s, index as i64, true, 0);
                i = i.wrapping_add(1);
                break;
            }
        }
    }
    s.h.server(|t| {
        t.mVoteEdict = edict as u16;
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
fn cast_vote<H: SessHost + ?Sized>(s: &mut Session<H>, index: i64, yes: bool, count: i64) {
    let index = index as u8 as usize;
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
    let m = s.new_record(MSG_NEW_EDICT_ENACTED, &[edict as i64, yes_votes as i64, no_votes as i64, passes as i64]);
    s.msg(EE_NETMSG_SESS_MSG_BROADCAST, m);
    system_message(s, m);
    s.msg(EE_NETMSG_SESS_MSG_DEREFERENCE, m);
    s.h.server(|t| {
        t.mNumVotes = 0;
        t.mYesVotes = 0;
        t.mNoVotes = 0;
        t.mVoteEdict = 0;
    });
}

/// `EEServer::HandleReconnectWaitTimedOut`: the game restarts with this host: the humans' migration slots, the new
/// host announced, the restart.
pub fn reconnect_wait_timed_out<H: SessHost + ?Sized>(s: &mut Session<H>) {
    let ct = s.h.current_ct();
    s.comms(&[EE_NETMSG_SESS_COMMS_LOWEST_CTS, (ct as u32).wrapping_sub(1) as i64]);
    let mut i = 1i64;
    while i < s.h.world_players() {
        let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, i]);
        if s.world(&[EE_NETMSG_SESS_WORLD_HAS_HUMAN, p]) != 0 {
            let id = s.world(&[EE_NETMSG_SESS_WORLD_ID, p]);
            let slot = s.world(&[EE_NETMSG_SESS_WORLD_SLOT, p]);
            let m = s.new_record(MSG_MIGRATION_SLOT_INFO, &[id, slot]);
            s.msg2(EE_NETMSG_SESS_MSG_LOCAL, m, SLOT_NONE);
        }
        i += 1;
    }
    let humans = i64::from(s.h.humans());
    s.comms(&[EE_NETMSG_SESS_COMMS_SET_MP_SESSION, (humans != 1) as i64]);
    s.ui(&[EE_NETMSG_SESS_UI_CHAT_TEXT, IDS_NEW_HOST_ESTABLISHED, 0]);
    s.ui(&[EE_NETMSG_SESS_UI_HOST_MIGRATED]);
    let m = s.new_record(MSG_GAME_RESTARTING, &[]);
    s.msg2(EE_NETMSG_SESS_MSG_LOCAL, m, SLOT_NONE);
    s.comms(&[EE_NETMSG_SESS_COMMS_START_GAME]);
}

/// A lagging player's bit (`(unsigned char)(1 << ((unsigned char)id - 1))`: the shift count as x86 masks it)
pub fn lag_bit(player_id: i64) -> u16 {
    let shift = (player_id as u8) as i32 - 1;
    1u32.wrapping_shl(shift as u32) as u8 as u16
}

/// `EEServer::ReportLaggers`: in multiplayer on the main game form the lagging players as a bit mask (when it changed
/// or forced), else in the lobby their count.
pub fn report_laggers<H: SessHost + ?Sized>(h: &mut H, slots: &[u8], flag: bool) {
    let mut s = Session::new(h, true);
    let mut mask: u16 = 0;
    if s.h.mp_session() {
        if s.h.form_is_current(FORM_MAIN_GAME) {
            for &slot in slots {
                let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER_BY_SLOT, slot as i64]);
                if p != 0 {
                    let id = s.world(&[EE_NETMSG_SESS_WORLD_ID, p]);
                    mask |= lag_bit(id);
                }
            }
            if mask != s.h.server(|t| t.mLagMask) || flag {
                s.h.server(|t| t.mLagMask = mask);
                let m = s.new_record(MSG_LAG_STATUS, &[mask as i64, flag as i64]);
                s.msg(EE_NETMSG_SESS_MSG_SEND_ALL, m);
            }
        }
    } else if s.game_state() == 0 || s.game_state() == 1 {
        let m = s.new_record(MSG_LAG_STATUS, &[slots.len() as i64, flag as i64]);
        s.msg(EE_NETMSG_SESS_MSG_SEND_ALL, m);
    }
}

/// `EEServer::SendPlayerSlotInfo`: every human player's network slot, address and firewall flag, when more than one
/// human is left.
pub fn send_slot_info<H: SessHost + ?Sized>(s: &mut Session<H>) {
    let humans = i64::from(s.h.humans());
    let dropped = s.h.server(|t| i64::from(t.mNumDroppedLoaders));
    if humans - dropped <= 1 {
        return;
    }
    let mut index: u8 = 1;
    s.comms(&[EE_NETMSG_SESS_COMMS_PROTOCOL]);
    let mut i = 1i64;
    while i < s.h.world_players() {
        let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, i]);
        if s.world(&[EE_NETMSG_SESS_WORLD_HAS_HUMAN, p]) != 0 {
            for j in 0..16i64 {
                s.player = s.h.load_slot(j as usize);
                if !s.h.player_name_matches(&s.player.name, p as u64) {
                    continue;
                }
                let t = i64::from(s.player.fields.mType);
                if t != 1 && t != 2 {
                    continue;
                }
                let send_slot = s.send_to(j);
                s.send(&[EE_NETMSG_SESS_SEND_SLOT_INFO, index as i64, send_slot]);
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
                s.ui(&[EE_NETMSG_SESS_UI_CONNECT_STATUS, 0]);
            } else {
                s.ui(&[EE_NETMSG_SESS_UI_CLOSE_FORM]);
                s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, IDS_COULD_NOT_CONNECT_TO_SELECTED, 0, 1]);
            }
        }
        1 => {
            if !s.multiplayer() {
                s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, IDS_CONNECTING_TO_SERVER, 0, 0]);
            }
        }
        4 => {
            s.ui(&[EE_NETMSG_SESS_UI_CLOSE_FORM]);
            s.ui(&[EE_NETMSG_SESS_UI_RETRY, IDS_CONNECTING_TO_SERVER]);
        }
        _ => {}
    }
}

/// `EEClient::ExecuteRemovePlayer`: the host's starts the server migration, ours shows the booted or out-of-sync box
/// and cancels the game, anyone else's is announced and removed; the matching sound.
pub fn client_remove<H: SessHost + ?Sized>(s: &mut Session<H>, player: i64, oos: bool, exiting: bool) {
    if s.h.client(|t| t.mWasBooted) || s.h.client(|t| t.mHasLeftGame) {
        return;
    }
    if player == SLOT_SERVER {
        if oos {
            let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER_BY_SLOT, SLOT_SERVER]);
            s.ui(&[EE_NETMSG_SESS_UI_CHAT_PLAYER, IDS_HOST_IS_OUT_OF_SYNCH, p]);
        }
        if !s.h.client(|t| t.mAllowServerMigration) {
            s.h.client(|t| t.mIsServerLost = true);
        }
        connection_lost(s);
    } else if player as u64 == s.h.player_number() as u64 {
        if exiting {
            s.h.client(|t| t.mHasLeftGame = true);
            s.ui(&[EE_NETMSG_SESS_UI_CANCEL_CALLBACK]);
        } else {
            s.h.client(|t| t.mIgnoreConnectionTimeout = true);
            s.h.client(|t| t.mWasBooted = true);
            s.h.client(|t| t.mHasLeftGame = true);
            let text = if oos { IDS_YOU_ARE_OUT_OF_SYNCH } else { IDS_YOU_HAVE_BEEN_BOOTED_DUE };
            s.ui(&[EE_NETMSG_SESS_UI_DISPLAY, text, 1, 1]);
        }
    } else {
        let text = if oos { IDS_PLAYER_IS_OUT_OF_SYNCH } else { IDS_PLAYER_HAS_DROPPED_OUT_OF_GAME };
        let p = s.world(&[EE_NETMSG_SESS_WORLD_PLAYER, player]);
        s.ui(&[EE_NETMSG_SESS_UI_CHAT_PLAYER, text, p]);
        s.world(&[EE_NETMSG_SESS_WORLD_REMOVE, player]);
    }
    if !exiting {
        s.call(EE_NETMSG_SESS_OP_SOUND, &[if oos { 1 } else { 3 }]);
    }
}

/// The client's answer to a connection response's error: the string and the way it leaves (a refusal while
/// joining, a removal, the host gone), or None (accepted; or the error has no case)
pub fn refusal(error: i64, joining: bool) -> Option<(i64, i64)> {
    if joining {
        return match error {
            CONNECTION_NAME_IN_USE => Some((IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME, EE_NETMSG_SESS_LEAVE_SHOW)),
            CONNECTION_BAD_CHECKSUM => Some((IDS_ONE_OR_MORE_OF_YOUR_FILES, EE_NETMSG_SESS_LEAVE_SHOW)),
            CONNECTION_GAME_FULL => Some((IDS_NO_OPEN_SLOTS_LEFT_IN_GAME, EE_NETMSG_SESS_LEAVE_SHOW)),
            CONNECTION_VERSION_MISMATCH => Some((IDS_TO_JOIN_THIS_GAME_YOU, EE_NETMSG_SESS_LEAVE_SHOW_VERSIONS)),
            // the game in progress also under the code the host sends (a fix: the original had no case for either
            // while joining and left the player waiting)
            CONNECTION_GAME_IN_PROGRESS | CONNECTION_GAME_IN_PROGRESS_AS_SENT => {
                Some((IDS_GAME_IS_IN_PROGRESS, EE_NETMSG_SESS_LEAVE_SHOW))
            }
            _ => None,
        };
    }
    match error {
        CONNECTION_REMOVED_BY_HOST => Some((IDS_SERVER_HAS_REMOVED_YOU_FROM_GAME, EE_NETMSG_SESS_LEAVE_BOOT)),
        CONNECTION_HOST_GONE => Some((IDS_HOST_OF_THIS_GAME_HAS_GONE, EE_NETMSG_SESS_LEAVE_BOOT)),
        CONNECTION_GAME_IN_PROGRESS => Some((IDS_GAME_IS_IN_PROGRESS, EE_NETMSG_SESS_LEAVE_SHOW_VERSIONS)),
        CONNECTION_GAME_EXITING => Some((0, EE_NETMSG_SESS_LEAVE_QUIET)),
        _ => None,
    }
}

/// `EEClient::HandleMessage`: connection responses (the lobby, or a refusal shown), reconnection, communications
/// ticks; load/save and lag messages execute at once.
pub fn client_message<H: SessHost + ?Sized>(s: &mut Session<H>, m: u64) {
    match s.msg(EE_NETMSG_SESS_MSG_TYPE, m) as u8 {
        NE_RECONNECTION_RESPONSE => {
            let tick = s.ne(m, 2);
            s.comms(&[EE_NETMSG_SESS_COMMS_SET_CTS_IN_PHYSICS, tick]);
            s.comms(&[EE_NETMSG_SESS_COMMS_SET_CT, tick]);
            s.h.cts_in_physics(); // the original reads it and drops it
            s.h.current_ct();
        }
        NE_COMMUNICATIONS_TICK => communications_tick(s, m),
        NE_CONNECTION_RESPONSE => {
            let error = s.ne(m, 0) as u32 as i32 as i64;
            if error == CONNECTION_ACCEPTED {
                let ui_slot = s.ne(m, 1) & 0xff;
                s.h.client(|t| t.mUISlotNumber = ui_slot as u8);
                s.comms(&[EE_NETMSG_SESS_COMMS_LOCAL_OUT, 0]);
                if s.multiplayer() {
                    s.ui(&[EE_NETMSG_SESS_UI_CONNECT_STATUS, 1]);
                } else {
                    s.ui(&[EE_NETMSG_SESS_UI_OPEN_FORM, FORM_LOBBY]);
                }
                let tick = s.ne(m, 3);
                s.comms(&[EE_NETMSG_SESS_COMMS_SET_CTS_IN_PHYSICS, tick]);
                s.comms(&[EE_NETMSG_SESS_COMMS_SET_CT, tick]);
                s.h.cts_in_physics();
            } else if s.h.client(|t| i64::from(t.mUISlotNumber)) == 0xff {
                if s.multiplayer() {
                    s.ui(&[EE_NETMSG_SESS_UI_CONNECT_STATUS, 0]);
                } else if let Some((text, how)) = refusal(error, true) {
                    s.ui(&[EE_NETMSG_SESS_UI_LEAVE, text, how, m as i64]);
                }
            } else if let Some((text, how)) = refusal(error, false) {
                s.ui(&[EE_NETMSG_SESS_UI_LEAVE, text, how, m as i64]);
            }
        }
        MSG_NEW_EDICT_ENACTED => {}
        MSG_LOAD_OR_SAVE | MSG_LAG_STATUS => {
            s.msg(EE_NETMSG_SESS_MSG_EXECUTE, m);
            s.msg(EE_NETMSG_SESS_MSG_DEREFERENCE, m);
        }
        MSG_TOGGLE_DAY_NIGHT | MSG_SNAP_TO_DAYLIGHT => {
            s.msg(EE_NETMSG_SESS_MSG_EXECUTE, m);
        }
        _ => {}
    }
}

/// `EEClient::HandleConnectionLost`: in a game the server migration (if allowed); after loading the game cancelled;
/// in the lobby back to the game list.
pub fn connection_lost<H: SessHost + ?Sized>(s: &mut Session<H>) {
    if s.h.current_pt() > 0 {
        if s.h.client(|t| t.mAllowServerMigration) {
            s.ui(&[EE_NETMSG_SESS_UI_CHAT_TEXT, IDS_HOST_IS_NOT_RESPONDING_PLEASE_WAIT, 1]);
            s.comms(&[EE_NETMSG_SESS_COMMS_SLEEP, 500]);
            s.ui(&[EE_NETMSG_SESS_UI_ACTION_MIGRATION]);
        }
    } else if !s.h.client(|t| t.mHasLeftGame) {
        if s.h.client(|t| t.mHasLoaded) {
            s.h.client(|t| t.mServerLostAfterLoading = true);
            s.h.client(|t| t.mHasLeftGame = true);
            s.ui(&[EE_NETMSG_SESS_UI_CANCEL_GAME]);
        } else if s.h.form_is_current(FORM_LOBBY) {
            s.ui(&[EE_NETMSG_SESS_UI_ACTION_BOOT, IDS_HOST_OF_THIS_GAME_HAS_GONE]);
            s.comms(&[EE_NETMSG_SESS_COMMS_DISCONNECT]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that records every call and answers by a function of (op, values).
    struct Script<F: FnMut(u32, &[i64; 8]) -> i64> {
        calls: Vec<(u32, [i64; 8])>,
        answer: F,
        version_match: bool,
        multiplayer: bool,
        playing: bool,
        incoming: LobbyPlayer,
        checksum: i64,
        players: u8,
        locks: Vec<(Lock, bool)>,
        client: EeClientFields,
        server: EeServerFields,
    }

    impl<F: FnMut(u32, &[i64; 8]) -> i64> SessHost for Script<F> {
        fn record_bytes(&self, _: u64) -> [u8; EE_NETMSG_RECORD_BYTES] {
            [0; EE_NETMSG_RECORD_BYTES]
        }
        fn server<R>(&mut self, edit: impl FnOnce(&mut EeServerFields) -> R) -> R {
            edit(&mut self.server)
        }
        fn client<R>(&mut self, edit: impl FnOnce(&mut EeClientFields) -> R) -> R {
            edit(&mut self.client)
        }
        fn lock(&mut self, lock: Lock, on: bool) {
            self.locks.push((lock, on));
        }
        fn multiplayer_game(&self) -> bool {
            self.multiplayer
        }
        fn load_type(&self) -> i64 {
            0
        }
        fn game_state(&self) -> u8 {
            0
        }
        fn default_color(&self, _: usize) -> i64 {
            0
        }
        fn citizens_default(&self) -> i64 {
            0
        }
        fn version_match(&self) -> bool {
            self.version_match
        }
        fn binary_checksum(&self) -> i64 {
            self.checksum
        }
        fn current_ct(&self) -> i64 {
            0
        }
        fn cts_in_physics(&self) -> i64 {
            0
        }
        fn humans(&self) -> u8 {
            0
        }
        fn mp_session(&self) -> bool {
            self.playing
        }
        fn player_number(&self) -> i64 {
            0
        }
        fn current_pt(&self) -> i64 {
            0
        }
        fn my_send_to_slot(&self) -> i64 {
            0
        }
        fn num_players(&self) -> u8 {
            self.players
        }
        fn world_players(&self) -> i64 {
            0
        }
        fn time(&self) -> i64 {
            0
        }
        fn screen_active(&self) -> bool {
            false
        }
        fn engine_choices(&self) -> i64 {
            0
        }
        fn form_is_current(&self, _: i64) -> bool {
            self.playing
        }
        fn send_to_slot(&self, _: u8) -> u8 {
            0
        }
        fn player_send_to(&self, _: u8) -> u8 {
            0
        }
        fn default_player(&self) -> LobbyPlayer {
            LobbyPlayer::default()
        }
        fn incoming(&self) -> &LobbyPlayer {
            &self.incoming
        }
        fn load_slot(&self, slot: usize) -> LobbyPlayer {
            let mut p = LobbyPlayer::default();
            p.fields.mType = 1;
            p.fields.mSlot = slot as u32;
            p.name = format!("Player {slot}").into_bytes();
            p
        }
        fn store_slot(&mut self, _: usize, _: &LobbyPlayer) {}
        fn same_name(&self, a: &[u8], b: &[u8], ignore: bool) -> bool {
            if ignore {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        }
        fn player_name_matches(&self, _: &[u8], _: u64) -> bool {
            false
        }
        fn record_name(&self, _: u64) -> Vec<u8> {
            Vec::new()
        }
        fn send_player(&mut self, _: &LobbyPlayer, _: u8, _: bool) {}
        fn slot_update(&mut self, _: u8, _: &EeAppOptionsPlayerFields) {}
        fn op(&mut self, op: u32, v: [i64; 8]) -> i64 {
            self.calls.push((op, v));
            (self.answer)(op, &v)
        }
    }

    fn script<F: FnMut(u32, &[i64; 8]) -> i64>(answer: F) -> Script<F> {
        Script {
            version_match: false,
            multiplayer: false,
            playing: false,
            incoming: LobbyPlayer::default(),
            checksum: 0,
            players: 0,
            locks: Vec::new(),
            calls: Vec::new(),
            answer,
            client: client_record(),
            server: server_record(),
        }
    }

    fn sends(calls: &[(u32, [i64; 8])]) -> Vec<[i64; 8]> {
        calls.iter().filter(|c| c.0 == EE_NETMSG_SESS_OP_SEND).map(|c| c.1).collect()
    }

    #[test]
    fn lag_reports_send_the_slot_count_in_the_lobby_and_player_bits_in_game() {
        let mut lobby = script(|_, _| 0);
        report_laggers(&mut lobby, &[4, 7], false);
        report_laggers(&mut lobby, &[], true);
        let sent = sends(&lobby.calls);
        assert_eq!(&sent[0][..5], &[EE_NETMSG_SESS_SEND_NEW_RECORD, MSG_LAG_STATUS as i64, 2, 2, 0]);
        assert_eq!(&sent[1][..5], &[EE_NETMSG_SESS_SEND_NEW_RECORD, MSG_LAG_STATUS as i64, 2, 0, 1]);

        let mut game = script(|op, v| match (op, v[0]) {
            (EE_NETMSG_SESS_OP_WORLD, EE_NETMSG_SESS_WORLD_PLAYER_BY_SLOT) => v[1] + 10,
            (EE_NETMSG_SESS_OP_WORLD, EE_NETMSG_SESS_WORLD_ID) => v[1] - 10,
            _ => 0,
        });
        game.playing = true;
        report_laggers(&mut game, &[4, 7, 4], false);
        let sent = sends(&game.calls);
        assert_eq!(&sent[0][..5], &[EE_NETMSG_SESS_SEND_NEW_RECORD, MSG_LAG_STATUS as i64, 2, 0x48, 0]);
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
        assert_eq!(
            refusal(CONNECTION_NAME_IN_USE, true),
            Some((IDS_PLAYER_NAME_ALREADY_EXIST_IN_GAME, EE_NETMSG_SESS_LEAVE_SHOW))
        );
        assert_eq!(
            refusal(CONNECTION_GAME_IN_PROGRESS_AS_SENT, true),
            Some((IDS_GAME_IS_IN_PROGRESS, EE_NETMSG_SESS_LEAVE_SHOW))
        );
        assert_eq!(
            refusal(CONNECTION_GAME_IN_PROGRESS, false),
            Some((IDS_GAME_IS_IN_PROGRESS, EE_NETMSG_SESS_LEAVE_SHOW_VERSIONS))
        );
        assert_eq!(refusal(CONNECTION_GAME_IN_PROGRESS_AS_SENT, false), None);
        assert_eq!(refusal(CONNECTION_GAME_EXITING, false), Some((0, EE_NETMSG_SESS_LEAVE_QUIET)));
        assert_eq!(refusal(CONNECTION_REMOVED_BY_HOST, true), None);
    }

    #[test]
    fn a_wrong_version_is_refused_and_unregistered() {
        // multiplayer, the version different: one response, the slot unregistered, the locks left in reverse
        let mut h = script(|_, _| 0);
        h.multiplayer = true;
        connection_request(&mut Session::new(&mut h, true), 3, 0x1234);
        let s = sends(&h.calls);
        assert_eq!(s.len(), 1);
        assert_eq!(&s[0][..6], &[EE_NETMSG_SESS_SEND_RESPONSE, 3, CONNECTION_VERSION_MISMATCH, 3, 0xff, 1]);
        assert_eq!(
            h.locks,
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
    fn a_full_game_is_refused() {
        // a single player lobby, every slot a human with another name: no name in use, no open slot
        let mut h = script(|_, _| 0);
        h.version_match = true;
        h.checksum = 0x1234;
        connection_request(&mut Session::new(&mut h, true), 2, 0x1234);
        let s = sends(&h.calls);
        assert_eq!(s.len(), 1);
        assert_eq!(&s[0][..6], &[EE_NETMSG_SESS_SEND_RESPONSE, 2, CONNECTION_GAME_FULL, 2, 0xff, 1]);
    }

    #[test]
    fn the_host_removed_becomes_a_client_and_stops() {
        let mut h = script(|op, v| match (op, v[0]) {
            (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_TYPE) => NE_CONNECTION_RESPONSE as i64,
            (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_FOR_SLOT) => SLOT_SERVER,
            (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_NE_VALUE) => CONNECTION_REMOVED_BY_HOST,
            _ => 0,
        });
        assert!(!filter_input(&mut Session::new(&mut h, true), 77));
        let last = h.calls.last().unwrap();
        assert_eq!((last.0, last.1[0]), (EE_NETMSG_SESS_OP_COMMS, EE_NETMSG_SESS_COMMS_BECOME_CLIENT));
    }

    #[test]
    fn a_vote_closes_when_everyone_voted() {
        // two players voted yes and no before; the third yes passes it, the votes reset
        let mut h = script(|op, _| match op {
            EE_NETMSG_SESS_OP_SEND => 0x1000,
            _ => 0,
        });
        h.players = 3;
        h.server.mNumVotes = 2;
        h.server.mYesVotes = 1;
        h.server.mNoVotes = 1;
        h.server.mVoteEdict = 7;
        cast_vote(&mut Session::new(&mut h, true), 4, true, 2);
        assert!(h.server.mVoted[4]);
        assert_eq!((h.server.mVoteEdict, h.server.mNumVotes, h.server.mYesVotes, h.server.mNoVotes), (0, 0, 0, 0));
        let s = sends(&h.calls);
        assert_eq!(&s[0][..7], &[EE_NETMSG_SESS_SEND_NEW_RECORD, MSG_NEW_EDICT_ENACTED as i64, 4, 7, 3, 1, 1]);
        assert!(h.calls.iter().any(|c| c.0 == EE_NETMSG_SESS_OP_MSG && c.1[0] == EE_NETMSG_SESS_MSG_BROADCAST));
        assert!(h.calls.iter().any(|c| c.0 == EE_NETMSG_SESS_OP_MSG && c.1[0] == EE_NETMSG_SESS_MSG_DEREFERENCE));
    }

    #[test]
    fn a_refusal_while_joining_leaves() {
        for (error, text, how) in [
            (CONNECTION_BAD_CHECKSUM, IDS_ONE_OR_MORE_OF_YOUR_FILES, EE_NETMSG_SESS_LEAVE_SHOW),
            (CONNECTION_VERSION_MISMATCH, IDS_TO_JOIN_THIS_GAME_YOU, EE_NETMSG_SESS_LEAVE_SHOW_VERSIONS),
        ] {
            let mut h = script(move |op, v| match (op, v[0]) {
                (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_TYPE) => NE_CONNECTION_RESPONSE as i64,
                (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_NE_VALUE) => error,

                _ => 0,
            });
            h.client.mUISlotNumber = 0xff;
            client_message(&mut Session::new(&mut h, false), 9);
            let ui: Vec<_> = h.calls.iter().filter(|c| c.0 == EE_NETMSG_SESS_OP_UI).collect();
            assert_eq!(ui.len(), 1);
            assert_eq!(&ui[0].1[..4], &[EE_NETMSG_SESS_UI_LEAVE, text, how, 9]);
        }
    }

    #[test]
    fn a_selection_takes_a_new_id() {
        let mut h = script(|op, v| match (op, v[0]) {
            (EE_NETMSG_SESS_OP_MSG, EE_NETMSG_SESS_MSG_TYPE) => 0x4e,
            _ => 0,
        });
        h.client.mFastSelectionID = 0xff;
        h.server.mFastSelectionID = 7;
        local_input(&mut Session::new(&mut h, false), 5);
        assert_eq!(h.client.mFastSelectionID, 0);
        assert!(!h.client.mIsExecutingSelection);
        assert_eq!(h.server.mFastSelectionID, 7);
        assert!(h
            .calls
            .iter()
            .any(|c| c.0 == EE_NETMSG_SESS_OP_MSG && c.1[..3] == [EE_NETMSG_SESS_MSG_SET_FAST_ID, 5, 0]));
        assert!(h
            .calls
            .iter()
            .any(|c| c.0 == EE_NETMSG_SESS_OP_WORLD && c.1[0] == EE_NETMSG_SESS_WORLD_EXECUTE_SELECTION));
    }
}

//! The network engine's Rust objects behind the game's communications objects (`NESynchronousCommunications` and
//! its `NESynchronousServer` / `NESynchronousClient`, include/lle): those classes keep only the three handles their
//! one-line members forward to (ee_net ffi_comms.rs, ffi_server.rs, ffi_client.rs), so the game's hosts call the
//! engine here by path instead of through a C++ case per member.
//!
//! The members here are the game's view of `gCommunications`, which may be absent or hold a handle whose object
//! is already freed. Both read as no network session: the getters answer 0 and the setters do nothing, the
//! answers these members have always given without one.

use std::ffi::c_void;

use ee_net::net::ffi_client::ClientId;
use ee_net::net::ffi_comms::{CommsId, EeNetCommsField};
use ee_net::net::ffi_server::{EeNetSvGet, EeNetSvSet, ServerId};
use ee_net::net::NetError;

/// The handles of a communications object: its fields, and its server or client (never both).
#[derive(Clone, Copy, Default)]
pub struct Net {
    pub comms: Option<CommsId>,
    pub server: Option<ServerId>,
    pub client: Option<ClientId>,
}

/// Copy the engine handles without retaining a session guard across callbacks.
pub fn net(communications: *const c_void) -> Net {
    super::session_objs::handles(communications as usize)
}

/// Whether `gCommunications` is set.
pub fn present() -> bool {
    !super::globals::get!(gCommunications).is_null()
}

/// The handles of `gCommunications` (none when there is none).
pub fn global() -> Net {
    let c = super::globals::get!(gCommunications) as *const c_void;
    if c.is_null() {
        return Net::default();
    }
    net(c)
}

impl Net {
    /// `IsClient`.
    pub fn is_client(self) -> bool {
        self.client.is_some()
    }
    /// `IsServer`.
    pub fn is_server(self) -> bool {
        self.server.is_some()
    }
    /// `NESynchronousCommunications`'s field getters (GetPlayerNumber, GetNumHumanPlayers, ...).
    pub fn get(self, f: EeNetCommsField) -> u32 {
        // No communications state (or a freed one): every field reads 0.
        self.comms.and_then(|c| c.get(f)).unwrap_or(0)
    }
    /// The field setters (SetNumHumanPlayers, SetIsMultiplayerSession, ...); nothing without communications.
    pub fn set(self, f: EeNetCommsField, value: u32) {
        if let Some(c) = self.comms {
            // A freed state has no field left to set.
            c.set(f, value).ok();
        }
    }
    /// `IncrementNumberOfCTsProcessedInPhysics`; nothing without communications.
    pub fn increment_cts(self) {
        if let Some(c) = self.comms {
            // A freed state has no count left to increment.
            c.increment_cts().ok();
        }
    }
    /// `NESynchronousServer`'s field getters (GetGameState, GetCurrentPhysicsTick, ...).
    pub fn sv_get(self, f: EeNetSvGet) -> u32 {
        // No server (a client, no session, or a freed server): every field reads 0.
        self.server.and_then(|s| s.get(f)).unwrap_or(0)
    }
    /// The server's field setters (SetGameState, StartPing, StopPing, SetCurrentPhysicsTick, ...); nothing
    /// without a server.
    pub fn sv_set(self, f: EeNetSvSet, value: u32) {
        if let Some(s) = self.server {
            // A freed server has no field left to set.
            s.set(f, value).ok();
        }
    }
    /// `GetCurrentCommunicationsTick`: the server's or the client's.
    pub fn current_ct(self) -> u32 {
        let tick = match (self.server, self.client) {
            (Some(s), _) => s.get(EeNetSvGet::CurrentCommunicationsTick),
            (None, Some(c)) => c.current_communications_tick(),
            (None, None) => None,
        };
        // No session (or a freed one): tick 0, where a game starts.
        tick.unwrap_or(0)
    }
    /// `SetCurrentCommunicationsTick`: the server's or the client's; nothing without either.
    pub fn set_current_ct(self, tick: u32) {
        let set = match (self.server, self.client) {
            (Some(s), _) => s.set(EeNetSvSet::CurrentCommunicationsTick, tick),
            (None, Some(c)) => c.set_current_communications_tick(tick),
            (None, None) => return,
        };
        // A freed server or client has no tick left to set.
        set.ok();
    }
    /// `ProcessLocalUserInput(message, player)`: the server's or the client's (not guaranteed);
    /// [`NetError::Gone`] with no session to send through (the input dropped).
    pub fn local_input(self, message: usize, player: u8) -> Result<(), NetError> {
        match (self.server, self.client) {
            (Some(s), _) => s.process_local_user_input(message, player),
            (None, Some(c)) => c.process_user_input(message, player, false),
            (None, None) => Err(NetError::Gone),
        }
    }
    /// `ProcessGuaranteedLocalUserInput(message, player)`: the server's (its local input) or the client's.
    pub fn guaranteed_local_input(self, message: usize, player: u8) -> Result<(), NetError> {
        match (self.server, self.client) {
            (Some(s), _) => s.process_local_user_input(message, player),
            (None, Some(c)) => c.process_user_input(message, player, true),
            (None, None) => Err(NetError::Gone),
        }
    }
}

/// An input's status for a caller that passes it on: the engine's code, but `kErrorOK` with no session to send
/// through, the answer the game's input calls have always given there.
pub fn input_status(r: Result<(), NetError>) -> i32 {
    match r {
        Err(NetError::Gone) => 0,
        r => ee_net::net::status_code(r),
    }
}

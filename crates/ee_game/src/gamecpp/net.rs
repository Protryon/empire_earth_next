//! The network engine's Rust objects behind the game's communications objects (`NESynchronousCommunications` and
//! its `NESynchronousServer` / `NESynchronousClient`, include/lle): those classes keep only the three handles their
//! one-line members forward to (ee_net ffi_comms.rs, ffi_server.rs, ffi_client.rs), so the game's hosts call the
//! engine here by path instead of through a C++ case per member.

use std::ffi::c_void;

use ee_net::net::ffi_client::ClientId;
use ee_net::net::ffi_comms::{CommsId, EeNetCommsField};
use ee_net::net::ffi_server::{EeNetSvGet, EeNetSvSet, ServerId};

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
    /// `NESynchronousCommunications`'s field getters (GetPlayerNumber, GetNumHumanPlayers, ...); 0 without one.
    pub fn get(self, f: EeNetCommsField) -> u32 {
        self.comms.map_or(0, |c| c.get(f))
    }
    /// The field setters (SetNumHumanPlayers, SetIsMultiplayerSession, ...).
    pub fn set(self, f: EeNetCommsField, value: u32) {
        if let Some(c) = self.comms {
            c.set(f, value);
        }
    }
    /// `IncrementNumberOfCTsProcessedInPhysics`.
    pub fn increment_cts(self) {
        if let Some(c) = self.comms {
            c.increment_cts();
        }
    }
    /// `NESynchronousServer`'s field getters (GetGameState, GetCurrentPhysicsTick, ...); 0 without a server.
    pub fn sv_get(self, f: EeNetSvGet) -> u32 {
        self.server.map_or(0, |s| s.get(f))
    }
    /// The server's field setters (SetGameState, StartPing, StopPing, SetCurrentPhysicsTick, ...).
    pub fn sv_set(self, f: EeNetSvSet, value: u32) {
        if let Some(s) = self.server {
            s.set(f, value);
        }
    }
    /// `GetCurrentCommunicationsTick`: the server's or the client's.
    pub fn current_ct(self) -> u32 {
        match (self.server, self.client) {
            (Some(s), _) => s.get(EeNetSvGet::CurrentCommunicationsTick),
            (None, Some(c)) => c.current_communications_tick(),
            (None, None) => 0,
        }
    }
    /// `SetCurrentCommunicationsTick`: the server's or the client's.
    pub fn set_current_ct(self, tick: u32) {
        match (self.server, self.client) {
            (Some(s), _) => s.set(EeNetSvSet::CurrentCommunicationsTick, tick),
            (None, Some(c)) => c.set_current_communications_tick(tick),
            (None, None) => {}
        }
    }
    /// `ProcessLocalUserInput(message, player)`: the server's or the client's (not guaranteed).
    pub fn local_input(self, message: usize, player: u8) -> i32 {
        match (self.server, self.client) {
            (Some(s), _) => s.process_local_user_input(message, player),
            (None, Some(c)) => c.process_user_input(message, player, false),
            (None, None) => 0,
        }
    }
    /// `ProcessGuaranteedLocalUserInput(message, player)`: the server's (its local input) or the client's.
    pub fn guaranteed_local_input(self, message: usize, player: u8) -> i32 {
        match (self.server, self.client) {
            (Some(s), _) => s.process_local_user_input(message, player),
            (None, Some(c)) => c.process_user_input(message, player, true),
            (None, None) => 0,
        }
    }
}

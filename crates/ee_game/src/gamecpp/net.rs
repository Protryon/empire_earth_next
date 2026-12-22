//! The network engine's Rust objects behind the game's communications objects (`NESynchronousCommunications` and
//! its `NESynchronousServer` / `NESynchronousClient`, include/lle): those classes keep only the three handles their
//! one-line members forward to (ee_net ffi_comms.rs, ffi_server.rs, ffi_client.rs), so the game's hosts call the
//! engine here by path instead of through a C++ case per member.
//!
//! The members here are the game's view of its current network session, which may be absent or already closed. Both read as no network session: the getters answer 0 and the setters do nothing, the
//! answers these members have always given without one.

use super::session_objs::{self, SessionId};
use ee_net::msgid::NEMessageID;
use ee_net::net::ffi_client::ClientId;
use ee_net::net::ffi_comms::{CommsId, EeNetCommsField};
use ee_net::net::ffi_server::{EeNetSvEvent, EeNetSvGet, EeNetSvSet, ServerId};
use ee_net::net::server::STATE_CLOSED;
use ee_net::net::NetError;

/// The handles of a communications object: its fields, and its server or client (never both).
#[derive(Clone, Copy, Default)]
pub struct Net {
    pub comms: Option<CommsId>,
    pub server: Option<ServerId>,
    pub client: Option<ClientId>,
}

// Sending to the local recorder synchronously calls back into the session.
// Keep the route and the owned message together until the edit releases its
// borrow. The callback can then issue its own command, including further sends.
pub(crate) struct PendingMessage(usize);

impl PendingMessage {
    /// Transfer one existing message reference into a queue.
    pub(crate) fn owned(message: usize) -> Self {
        Self(message)
    }

    /// The caller keeps its own reference while the queue takes another.
    pub(crate) fn retained(message: usize) -> Self {
        crate::lle::nemsg::reference(message);
        Self(message)
    }

    pub(crate) fn handle(&self) -> usize {
        self.0
    }
}

impl Drop for PendingMessage {
    fn drop(&mut self) {
        crate::lle::nemsg::release(self.0);
    }
}

enum Input {
    #[cfg(test)]
    Probe(Box<dyn FnOnce()>),
    Local(Net, PendingMessage, u8, bool),
    Response(ServerId, PendingMessage, u8, bool),
    LagStatus(ServerId, PendingMessage),
    Pause(ServerId, bool),
}

fn enqueue(input: Input) -> Result<(), Input> {
    PENDING_INPUTS.with(|pending| {
        let mut queue = pending.borrow_mut();
        let Some(inputs) = queue.as_mut() else { return Err(input) };
        inputs.push(input);
        Ok(())
    })
}

pub(super) fn connection_response(server: ServerId, message: usize, slot: u8, unregister: bool) {
    if let Err(input) = enqueue(Input::Response(server, PendingMessage::owned(message), slot, unregister)) {
        input.deliver().ok();
    }
}

pub(super) fn lag_status(server: ServerId, message: usize) {
    if let Err(input) = enqueue(Input::LagStatus(server, PendingMessage::owned(message))) {
        input.deliver().ok();
    }
}

/// The server can be delivering a tick under its send lock and waiting for
/// the UI's world writer. Send pause changes after the UI drops that writer.
pub(crate) fn pause_game(server: ServerId, pause: bool) {
    if let Err(input) = enqueue(Input::Pause(server, pause)) {
        input.deliver().ok();
    }
}

impl Input {
    fn deliver(self) -> Result<(), NetError> {
        match self {
            #[cfg(test)]
            Self::Probe(probe) => {
                probe();
                Ok(())
            }
            Self::Local(net, message, player, guaranteed) => {
                let starts = crate::lle::nemsg::message_type(message.0) == NEMessageID::kNetMessageStartGame as u8;
                let result = match (net.server, net.client) {
                    (Some(s), _) => {
                        let result = s.process_local_user_input(message.0, player);
                        // The headless simulation's lobby and loading do not wait for the next send interval. An
                        // input made while the game starts waits for the game's own first tick, as in any game.
                        let before_play = starts || net.sv_get(EeNetSvGet::GameState) <= u32::from(STATE_CLOSED);
                        if before_play && ee_base::plat_core::sim::SIM_MODE.get() != 0 {
                            s.set_event(EeNetSvEvent::ForceNextCt).ok();
                        }
                        result
                    }
                    (None, Some(c)) => c.process_user_input(message.0, player, guaranteed),
                    (None, None) => Err(NetError::Gone),
                };
                if !matches!(result, Err(NetError::Gone)) {
                    std::mem::forget(message); // ownership transferred to the recorder
                }
                result
            }
            Self::Pause(server, pause) => server.pause_game(pause),
            Self::LagStatus(server, message) => {
                server.send_message_to_all(message.0, false);
                Ok(())
            }
            Self::Response(server, message, slot, unregister) => {
                server.send_message_to(slot, message.0, true);
                drop(message);
                if unregister {
                    server.unregister_slot(slot).ok();
                }
                Ok(())
            }
        }
    }
}

thread_local! {
    static PENDING_INPUTS: std::cell::RefCell<Option<Vec<Input>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn before_local_delivery<R>(edit: impl FnOnce() -> R) -> R {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            PENDING_INPUTS.with(|pending| {
                pending.take();
            });
        }
    }
    if PENDING_INPUTS.with(|pending| pending.borrow().is_some()) {
        return edit();
    }
    PENDING_INPUTS.with(|pending| pending.replace(Some(Vec::new())));
    let reset = Reset;
    let result = edit();
    let inputs = PENDING_INPUTS.with(|pending| pending.take().unwrap());
    drop(reset);
    for input in inputs {
        if let Err(error) = input.deliver() {
            eprintln!("Deferred local input failed {error:?}");
        }
    }
    result
}

/// The engine handles of session `key` (none for 0 or a closed session). They are copies: no session guard is held
/// across callbacks.
pub(crate) fn for_session(key: usize) -> Net {
    SessionId::from_raw(key).map(session_objs::handles).unwrap_or_default()
}

/// Whether the game has a current network session.
pub fn present() -> bool {
    session_objs::current().is_some()
}

/// The current session's handles (none when there is none).
pub fn global() -> Net {
    session_objs::current().map(session_objs::handles).unwrap_or_default()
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
    /// Whether this machine's server could not take its ports. It has no threads then, so it answers no message.
    pub fn is_unpublished_server(self) -> bool {
        self.is_server() && self.sv_get(EeNetSvGet::GameWasPublished) == 0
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
        self.send_input(message, player, false)
    }
    /// `ProcessGuaranteedLocalUserInput(message, player)`: the server's (its local input) or the client's.
    pub fn guaranteed_local_input(self, message: usize, player: u8) -> Result<(), NetError> {
        self.send_input(message, player, true)
    }

    fn send_input(self, message: usize, player: u8, guaranteed: bool) -> Result<(), NetError> {
        if self.server.is_none() && self.client.is_none() {
            return Err(NetError::Gone);
        }
        match enqueue(Input::Local(self, PendingMessage::owned(message), player, guaranteed)) {
            Ok(()) => Ok(()),
            Err(input) => input.deliver(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn callbacks_run_in_order_after_the_edit_and_can_send_again() {
        let events = Rc::new(RefCell::new(Vec::new()));
        before_local_delivery(|| {
            let mut edit = events.borrow_mut();
            for i in [1, 2] {
                let events = events.clone();
                assert!(enqueue(Input::Probe(Box::new(move || {
                    events.borrow_mut().push(i);
                    before_local_delivery(|| {
                        let events = events.clone();
                        assert!(enqueue(Input::Probe(Box::new(move || events.borrow_mut().push(i * 10)))).is_ok());
                    });
                })))
                .is_ok());
            }
            edit.push(0);
        });
        assert_eq!(*events.borrow(), [0, 1, 10, 2, 20]);
    }

    #[test]
    fn unwind_discards_inputs_and_restores_immediate_delivery() {
        let failed = std::panic::catch_unwind(|| {
            before_local_delivery(|| {
                assert!(enqueue(Input::Probe(Box::new(|| panic!("discarded input")))).is_ok());
                panic!("aborted edit");
            })
        });
        assert!(failed.is_err());
        assert!(enqueue(Input::Probe(Box::new(|| {}))).is_err());
    }
}

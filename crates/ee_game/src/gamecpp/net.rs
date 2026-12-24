//! The network engine's objects of the game's network session: the state both roles share (ee_net comms.rs), and its
//! server or its client (ffi_server.rs, ffi_client.rs).
//!
//! The members here are the game's view of its current network session, which may be absent or already closed. Both read as no network session: the getters answer 0 and the setters do nothing, the
//! answers these members have always given without one.

use super::session_objs;
use crate::lle::nemsg::{self, NetMessage};
use ee_net::msgid::NEMessageID;
use ee_net::net::comms::Comms;
use ee_net::net::ffi_server::EeNetSvEvent;
use ee_net::net::server::GameState;
use ee_net::net::NetError;
use ee_sim::ids::NetSlot;
use std::sync::Arc;

pub type ServerHandle = ee_net::net::ffi_server::ServerHandle<NetMessage>;
pub type ClientHandle = ee_net::net::ffi_client::ClientHandle<NetMessage>;

/// A session's network objects: its shared state, and its server or client (never both).
#[derive(Clone, Default)]
pub struct Net {
    pub comms: Option<Arc<Comms>>,
    pub server: Option<ServerHandle>,
    pub client: Option<ClientHandle>,
}

// Sending to the local recorder synchronously calls back into the session. Keep the route and the message together
// until the edit releases its borrow. The callback can then issue its own command, including further sends.
enum Input {
    #[cfg(test)]
    Probe(Box<dyn FnOnce()>),
    Local(Net, NetMessage, Option<NetSlot>, bool),
    Response(ServerHandle, NetMessage, NetSlot, bool),
    LagStatus(ServerHandle, NetMessage),
    Pause(ServerHandle, bool),
}

fn enqueue(input: Input) -> Result<(), Input> {
    PENDING_INPUTS.with(|pending| {
        let mut queue = pending.borrow_mut();
        let Some(inputs) = queue.as_mut() else { return Err(input) };
        inputs.push(input);
        Ok(())
    })
}

pub(super) fn connection_response(server: ServerHandle, message: NetMessage, to: NetSlot, unregister: bool) {
    if let Err(input) = enqueue(Input::Response(server, message, to, unregister)) {
        input.deliver().ok();
    }
}

pub(super) fn lag_status(server: ServerHandle, message: NetMessage) {
    if let Err(input) = enqueue(Input::LagStatus(server, message)) {
        input.deliver().ok();
    }
}

/// The server can be delivering a tick under its send lock and waiting for
/// the UI's world writer. Send pause changes after the UI drops that writer.
pub(crate) fn pause_game(server: ServerHandle, pause: bool) {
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
            Self::Local(net, message, receiver, guaranteed) => {
                let starts = nemsg::message_type(&message) == NEMessageID::kNetMessageStartGame as u8;
                match (&net.server, &net.client) {
                    (Some(s), _) => {
                        let result = s.process_local_user_input(message, receiver);
                        // The headless simulation's lobby and loading do not wait for the next send interval. An
                        // input made while the game starts waits for the game's own first tick, as in any game.
                        let before_play = starts || net.game_state() <= GameState::Closed;
                        if before_play && ee_base::plat_core::sim::SIM_MODE.get() {
                            s.set_event(EeNetSvEvent::ForceNextCt).ok();
                        }
                        result
                    }
                    (None, Some(c)) => c.process_user_input(message, receiver, guaranteed),
                    (None, None) => Err(NetError::Gone),
                }
            }
            Self::Pause(server, pause) => server.pause_game(pause),
            Self::LagStatus(server, message) => server.send_message_to_all(&message, false).map(drop),
            Self::Response(server, message, to, unregister) => {
                server.send_message_to(to, &message, true).ok();
                if unregister {
                    server.unregister_slot(to).ok();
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

/// Whether the game has a current network session.
pub fn present() -> bool {
    session_objs::current().is_some()
}

/// The current session's network objects (none when there is none).
pub fn global() -> Net {
    session_objs::current().map(session_objs::handles).unwrap_or_default()
}

impl Net {
    /// `IsClient`.
    pub fn is_client(&self) -> bool {
        self.client.is_some()
    }
    /// `IsServer`.
    pub fn is_server(&self) -> bool {
        self.server.is_some()
    }
    // What the session's threads tell each other ([`Comms`]). Without a session everything reads as 0 or no, and nothing
    // is set.
    /// The number of the communications tick that comes next: none before the host has let this machine in.
    pub fn next_tick(&self) -> Option<u32> {
        self.comms.as_ref().and_then(|c| c.next_tick())
    }
    pub fn set_next_tick(&self, tick: Option<u32>) {
        if let Some(c) = &self.comms {
            c.set_next_tick(tick);
        }
    }
    pub fn player_number(&self) -> u32 {
        self.comms.as_ref().map_or(0, |c| c.player_number())
    }
    pub fn set_player_number(&self, player: u32) {
        if let Some(c) = &self.comms {
            c.set_player_number(player);
        }
    }
    /// The communications ticks the physics has worked off.
    pub fn cts_processed(&self) -> u32 {
        self.comms.as_ref().map_or(0, |c| c.cts_processed())
    }
    pub fn set_cts_processed(&self, ticks: u32) {
        if let Some(c) = &self.comms {
            c.set_cts_processed(ticks);
        }
    }
    pub fn increment_cts(&self) {
        if let Some(c) = &self.comms {
            c.increment_cts_processed();
        }
    }
    /// The average time of a physics tick, in milliseconds.
    pub fn average_physics_update(&self) -> u32 {
        self.comms.as_ref().map_or(0, |c| c.average_physics_update())
    }
    pub fn set_average_physics_update(&self, ms: u32) {
        if let Some(c) = &self.comms {
            c.set_average_physics_update(ms);
        }
    }
    pub fn human_players(&self) -> u8 {
        self.comms.as_ref().map_or(0, |c| c.human_players())
    }
    pub fn set_human_players(&self, players: u8) {
        if let Some(c) = &self.comms {
            c.set_human_players(players);
        }
    }
    pub fn is_paused(&self) -> bool {
        self.comms.as_ref().is_some_and(|c| c.is_paused())
    }
    pub fn set_paused(&self, paused: bool) {
        if let Some(c) = &self.comms {
            c.set_paused(paused);
        }
    }
    pub fn is_multiplayer(&self) -> bool {
        self.comms.as_ref().is_some_and(|c| c.is_multiplayer())
    }
    pub fn set_multiplayer(&self, multiplayer: bool) {
        if let Some(c) = &self.comms {
            c.set_multiplayer(multiplayer);
        }
    }
    /// How far the server's game is; open without a server, as before a game.
    pub fn game_state(&self) -> GameState {
        self.server.as_ref().and_then(|s| s.game_state()).unwrap_or_default()
    }
    pub fn set_game_state(&self, state: GameState) {
        if let Some(s) = &self.server {
            // (a freed server has no state left to set)
            s.set_game_state(state).ok();
        }
    }
    /// Whether the server asks its players now and then if they are still there.
    pub fn set_ping(&self, on: bool) {
        if let Some(s) = &self.server {
            s.set_ping(on).ok();
        }
    }
    /// Whether this machine has a server with its ports.
    pub fn is_published(&self) -> bool {
        self.server.as_ref().and_then(|s| s.is_published()).unwrap_or(false)
    }
    /// Whether this machine's server could not take its ports. It has no threads then, so it answers no message.
    pub fn is_unpublished_server(&self) -> bool {
        self.is_server() && !self.is_published()
    }
    /// `GetCurrentCommunicationsTick`: the server's or the client's.
    pub fn current_ct(&self) -> u32 {
        let tick = match (&self.server, &self.client) {
            (Some(s), _) => s.current_communications_tick(),
            (None, Some(c)) => c.current_communications_tick(),
            (None, None) => None,
        };
        // No session (or a freed one): tick 0, where a game starts.
        tick.unwrap_or(0)
    }
    /// `SetCurrentCommunicationsTick`: the server's or the client's; nothing without either.
    pub fn set_current_ct(&self, tick: u32) {
        let set = match (&self.server, &self.client) {
            (Some(s), _) => s.set_current_communications_tick(tick),
            (None, Some(c)) => c.set_current_communications_tick(tick),
            (None, None) => return,
        };
        // A freed server or client has no tick left to set.
        set.ok();
    }
    /// `ProcessLocalUserInput(message, slot)`: the server's or the client's (not guaranteed), for one machine or all;
    /// [`NetError::Gone`] with no session to send through (the input dropped).
    pub fn local_input(&self, message: NetMessage, to: Option<NetSlot>) -> Result<(), NetError> {
        self.send_input(message, to, false)
    }
    /// `ProcessGuaranteedLocalUserInput(message, slot)`: the server's (its local input) or the client's.
    pub fn guaranteed_local_input(&self, message: NetMessage, to: Option<NetSlot>) -> Result<(), NetError> {
        self.send_input(message, to, true)
    }

    fn send_input(&self, message: NetMessage, to: Option<NetSlot>, guaranteed: bool) -> Result<(), NetError> {
        if self.server.is_none() && self.client.is_none() {
            return Err(NetError::Gone);
        }
        match enqueue(Input::Local(self.clone(), message, to, guaranteed)) {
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

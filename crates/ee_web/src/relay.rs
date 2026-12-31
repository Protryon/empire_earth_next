//! Bind the common Rust duel driver and the desktop Frame codec to the
//! browser's binary WebSocket.
use ee_lobby_api::relay::{Channel, Control, Frame};
use ee_match_api::duel::{Duel, Update, TURN_MS};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct RelayDuel {
    match_state: Duel,
    seat: u16,
    to_send: VecDeque<Vec<u8>>,
}

#[wasm_bindgen]
impl RelayDuel {
    #[wasm_bindgen(constructor)]
    pub fn new(seat: u16, peers: u16, rules: String, computers: bool) -> Result<Self, JsValue> {
        Ok(Self {
            match_state: Duel::new(seat, peers, rules)?.with_computers(computers),
            seat,
            to_send: VecDeque::new(),
        })
    }

    pub fn interval(&self) -> u32 {
        TURN_MS
    }

    pub fn keep_alive(&self) -> Result<Vec<u8>, JsValue> {
        Frame::control(self.seat, Control::KeepAlive).encode().map_err(|e| e.to_string().into())
    }

    pub fn take_packet(&mut self) -> Option<Vec<u8>> {
        self.to_send.pop_front()
    }

    pub fn receive(&mut self, data: &[u8]) -> Result<String, JsValue> {
        let frame = Frame::decode(data).map_err(|e| e.to_string())?;
        let reply = match frame.channel {
            Channel::Control => match frame.control_message().map_err(|e| e.to_string())? {
                Control::KeepAlive => Update::default(),
                Control::PeerJoined => self.match_state.joined(frame.peer)?,
                Control::PeerLeft => return Err("A player disconnected.".into()),
            },
            // Data frames always name the guest endpoint of this host/guest link.
            Channel::Game if self.seat == 0 => self.match_state.receive(frame.peer, &frame.payload)?,
            Channel::Game if frame.peer == self.seat => self.match_state.receive(0, &frame.payload)?,
            _ => return Err("Unexpected relay channel".into()),
        };
        self.encode(reply)
    }

    pub fn propose(&mut self, turn: &str) -> Result<String, JsValue> {
        let reply = self.match_state.propose(serde_json::from_str(turn).map_err(|e| e.to_string())?)?;
        self.encode(reply)
    }

    pub fn pause(&mut self, paused: bool) -> Result<String, JsValue> {
        let reply = self.match_state.pause(paused)?;
        self.encode(reply)
    }
}

impl RelayDuel {
    fn encode(&mut self, reply: Update) -> Result<String, JsValue> {
        let result = serde_json::to_string(&reply).map_err(|e| e.to_string())?;
        for (peer, data) in reply.packets {
            let endpoint = if self.seat == 0 { peer } else { self.seat };
            self.to_send.push_back(Frame::new(Channel::Game, endpoint, data).encode().map_err(|e| e.to_string())?);
        }
        Ok(result)
    }
}

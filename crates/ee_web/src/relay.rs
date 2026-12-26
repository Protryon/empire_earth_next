//! Bind the common Rust duel driver and the desktop Frame codec to the
//! browser's binary WebSocket.
use ee_lobby_api::relay::{Channel, Control, Frame};
use ee_web_api::duel::{Duel, Update, TURN_MS};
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
    pub fn new(seat: u16, opening: String) -> Result<Self, JsValue> {
        Ok(Self { match_state: Duel::new(seat, opening)?, seat, to_send: VecDeque::new() })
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
                Control::PeerJoined if frame.peer == 1 - self.seat => self.match_state.joined()?,
                Control::PeerLeft => return Err("The other player disconnected.".into()),
                _ => return Err("Unexpected relay peer".into()),
            },
            Channel::Game if frame.peer == 1 => self.match_state.receive(&frame.payload)?,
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
        for data in reply.packets {
            self.to_send.push_back(Frame::new(Channel::Game, 1, data).encode().map_err(|e| e.to_string())?);
        }
        Ok(result)
    }
}

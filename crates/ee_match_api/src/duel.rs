//! Lockstep for a host and up to fifteen guests. Each peer proposes its
//! orders and the checksum of the preceding turn. The host releases one
//! ordered batch after every peer has agreed on the preceding state.
use crate::{Order, Request};
use serde::{Deserialize, Serialize};

pub const RULES: &str = "ee-lockstep-3";
/// A new lobby game gets a fresh, shared map without sending a world
/// or trusting either participant to choose the other player's start.
pub fn seed(game_id: &str) -> u32 {
    use sha2::{Digest, Sha256};
    let bytes = Sha256::digest(game_id.as_bytes());
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

/// Validate all rules (including names, colours and seed) before tick 1.
pub fn fingerprint(start: &impl Serialize) -> String {
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(start).expect("serializable match settings");
    format!("{:x}", Sha256::digest(bytes))
}

pub const TICKS: u8 = 6;
pub const TURN_MS: u32 = TICKS as u32 * 25;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub pt: u32,
    pub checksum: u32,
    pub inputs: u32,
    pub result: String,
    pub orders: Vec<Order>,
}

impl Turn {
    fn validate(&self) -> Result<(), &'static str> {
        if !matches!(self.result.as_str(), "" | "Victory" | "Defeat" | "Draw")
            || (!self.result.is_empty() && !self.orders.is_empty())
            || self.orders.len() > 64
        {
            return Err("Invalid turn");
        }
        for order in &self.orders {
            if order.cheat.is_some()
                || matches!(order.kind.as_str(), "cheat" | "speed-up" | "speed-down" | "attack-all" | "attack-enemies")
                || (order.kind == "diplomacy") != order.diplomacy.is_some()
                || order.diplomacy.is_some_and(|d| !d.bounded() || matches!(d, crate::Diplomacy::Computer { .. }))
                || (order.kind == "civilization") != order.civilization.is_some()
                || order.civilization.as_ref().is_some_and(|choice| !choice.bounded())
                || order.units.len() > 200
                || !(1..=32).contains(&order.kind.len())
                || !order.kind.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || order.at.iter().chain(order.end.iter().flatten()).any(|n| !n.is_finite() || n.abs() >= 65536.)
            {
                return Err("Invalid player order");
            }
        }
        Ok(())
    }

    fn agrees(&self, other: &Self) -> bool {
        // Ordinary random maps award Victory or Defeat to each player.
        // A draw, if reported, must be unanimous as in the two-seat rules.
        self.pt == other.pt
            && self.checksum == other.checksum
            && self.inputs == other.inputs
            && self.result.is_empty() == other.result.is_empty()
            && (self.result == "Draw") == (other.result == "Draw")
    }
}

const MAX_FRAME: usize = 65536;
pub const MAX_PEERS: u16 = 16;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Packet {
    Start { rules: String, peers: u16 },
    // A client proposes exactly its own turn. Only the host can send a
    // contiguous batch, and a client checks the echo of its own proposal.
    Turns { seq: u32, first: u16, turns: Vec<Turn> },
    Pause { paused: bool },
}

#[derive(Default, Debug, Serialize)]
pub struct Update {
    /// Logical peer addresses. Guests always address the host as peer zero.
    #[serde(skip)]
    pub packets: Vec<(u16, Vec<u8>)>,
    pub start: bool,
    pub advance: Option<Request>,
    pub pause: Option<bool>,
    pub finished: bool,
}

impl Update {
    fn send(&mut self, to: impl Iterator<Item = u16>, packet: Packet) -> Result<(), &'static str> {
        let data = serde_json::to_vec(&packet).map_err(|_| "Unable to encode game message")?;
        if data.len() > MAX_FRAME {
            return Err("Too many orders for one turn");
        }
        self.packets.extend(to.map(|peer| (peer, data.clone())));
        Ok(())
    }

    /// The relay has a per-frame limit. Keep a normal turn in one frame and
    /// split large commits between players, without weakening the turn barrier.
    fn commit(&mut self, peers: u16, seq: u32, first: u16, turns: &[Turn]) -> Result<(), &'static str> {
        let packet = Packet::Turns { seq, first, turns: turns.to_vec() };
        let data = serde_json::to_vec(&packet).map_err(|_| "Unable to encode game message")?;
        if data.len() <= MAX_FRAME {
            self.packets.extend((1..peers).map(|peer| (peer, data.clone())));
        } else if turns.len() > 1 {
            let middle = turns.len() / 2;
            self.commit(peers, seq, first, &turns[..middle])?;
            self.commit(peers, seq, first + middle as u16, &turns[middle..])?;
        } else {
            return Err("Too many orders for one turn");
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Duel {
    seat: u16,
    peers: u16,
    rules: String,
    computers: bool,
    joined: Vec<bool>,
    started: bool,
    paused: bool,
    finished: bool,
    seq: u32,
    pending: Vec<Option<Turn>>,
    /// Next expected position in an ordered host commit.
    received: u16,
}

impl Duel {
    pub fn new(seat: u16, peers: u16, rules: String) -> Result<Self, &'static str> {
        if !(2..=MAX_PEERS).contains(&peers) || seat >= peers || rules.is_empty() || rules.len() > 128 {
            return Err("Invalid game seat or rules");
        }
        let mut joined = vec![false; peers as usize];
        joined[seat as usize] = true;
        Ok(Self {
            seat,
            peers,
            rules,
            computers: false,
            joined,
            started: false,
            paused: false,
            finished: false,
            seq: 0,
            pending: vec![None; peers as usize],
            received: 0,
        })
    }

    /// With computer opponents the human players may all win or all lose.
    pub fn with_computers(mut self, present: bool) -> Self {
        self.computers = present;
        self
    }

    pub fn joined(&mut self, peer: u16) -> Result<Update, &'static str> {
        if peer >= self.peers || self.joined[peer as usize] || (self.seat != 0 && peer != 0) {
            return Err("Unexpected relay peer");
        }
        self.joined[peer as usize] = true;
        let mut out = Update::default();
        if self.seat == 0 && self.joined.iter().all(|&joined| joined) {
            out.send(1..self.peers, Packet::Start { rules: self.rules.clone(), peers: self.peers })?;
            self.started = true;
            out.start = true;
        }
        Ok(out)
    }

    pub fn receive(&mut self, peer: u16, data: &[u8]) -> Result<Update, &'static str> {
        if peer >= self.peers || peer == self.seat || !self.joined[peer as usize] {
            return Err("Unexpected relay peer");
        }
        if data.len() > MAX_FRAME {
            return Err("Game message too long");
        }
        let message = serde_json::from_slice(data).map_err(|_| "Invalid game message")?;
        let mut out = Update::default();
        match message {
            Packet::Start { rules, peers }
                if peer == 0 && !self.started && rules == self.rules && peers == self.peers =>
            {
                self.started = true;
                out.start = true;
            }
            Packet::Pause { paused } if self.started => {
                if !self.finished {
                    self.set_paused(paused, &mut out)?;
                }
            }
            Packet::Turns { seq, first, turns }
                if self.started && !self.finished && seq == self.seq && !turns.is_empty() =>
            {
                let end = first as usize + turns.len();
                if self.seat == 0 {
                    if first != peer || turns.len() != 1 || self.pending[peer as usize].is_some() {
                        return Err("Unexpected player proposal");
                    }
                } else if peer != 0
                    || first != self.received
                    || end > self.pending.len()
                    || self.pending[self.seat as usize].is_none()
                    || (self.paused && turns[0].result.is_empty())
                {
                    return Err("Unexpected host commit");
                }
                for (i, turn) in (first as usize..end).zip(&turns) {
                    turn.validate()?;
                    if i == self.seat as usize && self.pending[i].as_ref() != Some(turn) {
                        return Err("The host changed the player's orders");
                    }
                }
                for (slot, turn) in self.pending[first as usize..end].iter_mut().zip(turns) {
                    *slot = Some(turn);
                }
                if self.seat != 0 {
                    self.received = end as u16;
                }
                self.release(&mut out)?;
            }
            _ => return Err("Unexpected game message"),
        }
        Ok(out)
    }

    pub fn propose(&mut self, turn: Turn) -> Result<Update, &'static str> {
        if !self.started || self.finished || self.pending[self.seat as usize].is_some() {
            return Err("Unexpected local turn");
        }
        turn.validate()?;
        let mut out = Update::default();
        if self.seat != 0 {
            out.send(std::iter::once(0), Packet::Turns { seq: self.seq, first: self.seat, turns: vec![turn.clone()] })?;
        }
        self.pending[self.seat as usize] = Some(turn);
        self.release(&mut out)?;
        Ok(out)
    }

    pub fn pause(&mut self, paused: bool) -> Result<Update, &'static str> {
        let mut out = Update::default();
        if self.started && !self.finished {
            if self.seat == 0 {
                self.set_paused(paused, &mut out)?;
            } else {
                out.send(std::iter::once(0), Packet::Pause { paused })?;
            }
        }
        Ok(out)
    }

    fn set_paused(&mut self, paused: bool, out: &mut Update) -> Result<(), &'static str> {
        if self.seat == 0 {
            out.send(1..self.peers, Packet::Pause { paused })?;
        }
        self.paused = paused;
        out.pause = Some(paused);
        self.release(out)
    }

    fn release(&mut self, out: &mut Update) -> Result<(), &'static str> {
        if self.seat != 0 && self.received != self.peers || self.pending.iter().any(Option::is_none) {
            return Ok(());
        }
        let host = self.pending[0].as_ref().unwrap();
        let terminal = !host.result.is_empty();
        if !self.pending.iter().flatten().all(|turn| host.agrees(turn))
            || terminal
                && !self.computers
                && host.result != "Draw"
                && self.pending.iter().flatten().all(|turn| turn.result == host.result)
        {
            return Err("The players' simulations went out of sync.");
        }
        if self.paused && !terminal {
            return Ok(());
        }
        let turns: Vec<_> = self.pending.iter_mut().map(|slot| slot.take().unwrap()).collect();
        if self.seat == 0 {
            out.commit(self.peers, self.seq, 0, &turns)?;
        }
        self.seq = self.seq.wrapping_add(1);
        self.received = 0;
        if terminal {
            out.finished = true;
            self.finished = true;
        } else {
            let players = turns.into_iter().map(|turn| turn.orders).collect();
            out.advance = Some(Request { ticks: TICKS, draw: true, players: Some(players), ..Request::default() });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players() -> (Duel, Duel) {
        let mut a = Duel::new(0, 2, "test".into()).unwrap();
        let mut b = Duel::new(1, 2, "test".into()).unwrap();
        assert!(!b.joined(0).unwrap().start);
        let hello = a.joined(1).unwrap();
        assert!(hello.start && b.receive(0, &hello.packets[0].1).unwrap().start);
        (a, b)
    }

    #[test]
    fn single_player_commands_cannot_enter_the_relay() {
        for kind in ["cheat", "speed-up", "speed-down", "attack-all", "attack-enemies"] {
            let mut turn = proposal(1);
            turn.orders[0].kind = kind.to_owned();
            assert!(turn.validate().is_err());
        }
        let mut turn = proposal(1);
        turn.orders[0].cheat = Some([5, 0]);
        assert!(turn.validate().is_err());
    }

    #[test]
    fn civilization_choices_are_bounded_and_cannot_ride_on_other_orders() {
        let mut turn = proposal(1);
        turn.orders[0].kind = "civilization".into();
        assert!(turn.validate().is_err());
        turn.orders[0].civilization = Some(crate::Civilization { name: "Test".into(), upgrades: vec![1] });
        assert!(turn.validate().is_ok());
        turn.orders[0].civilization.as_mut().unwrap().upgrades = vec![1; 513];
        assert!(turn.validate().is_err());
        turn.orders[0].civilization.as_mut().unwrap().upgrades.clear();
        turn.orders[0].civilization.as_mut().unwrap().name = "A\0B".into();
        assert!(turn.validate().is_err());
        turn.orders[0].civilization.as_mut().unwrap().name = "Test".into();
        turn.orders[0].kind = "move".into();
        assert!(turn.validate().is_err());
    }

    fn proposal(player: u32) -> Turn {
        Turn {
            pt: 22,
            inputs: 1,
            checksum: 42,
            orders: vec![Order { kind: "move".into(), units: vec![player], ..Default::default() }],
            ..Turn::default()
        }
    }

    #[test]
    fn lockstep_uses_host_order_and_never_advances_alone() {
        for host_first in [true, false] {
            let (mut host, mut guest) = players();
            let sent = guest.propose(proposal(2)).unwrap();
            assert!(sent.advance.is_none());
            let commit = if host_first {
                let hold = host.propose(proposal(1)).unwrap();
                assert!(hold.packets.is_empty() && hold.advance.is_none());
                host.receive(1, &sent.packets[0].1).unwrap()
            } else {
                assert!(host.receive(1, &sent.packets[0].1).unwrap().advance.is_none());
                host.propose(proposal(1)).unwrap()
            };
            let other = guest.receive(0, &commit.packets[0].1).unwrap();
            let a = commit.advance.unwrap();
            let b = other.advance.unwrap();
            assert_eq!(serde_json::to_value(&a).unwrap(), serde_json::to_value(&b).unwrap());
            let players = a.players.unwrap();
            let [orders_a, orders_b] = players.as_slice() else { panic!("expected two seats") };
            assert_eq!(orders_a[0].units, [1]);
            assert_eq!(orders_b[0].units, [2]);
            assert!(host.receive(1, &sent.packets[0].1).is_err());
        }
    }

    #[test]
    fn a_full_room_commits_in_seat_order_and_splits_large_batches() {
        let mut clients: Vec<_> = (0..16).map(|seat| Duel::new(seat, 16, "full".into()).unwrap()).collect();
        for id in (2..16).rev() {
            assert!(!clients[0].joined(id).unwrap().start);
        }
        assert!(clients[0].propose(proposal(0)).is_err());
        let start = clients[0].joined(1).unwrap();
        assert!(start.start);
        assert_eq!(start.packets.len(), 15);
        for (id, hello) in start.packets {
            let guest = &mut clients[id as usize];
            guest.joined(0).unwrap();
            assert!(guest.receive(0, &hello).unwrap().start);
        }
        let mut expected = Vec::new();
        let mut proposals = Vec::new();
        for (seat, client) in clients.iter_mut().enumerate() {
            let mut turn = proposal(seat as u32);
            let order = turn.orders[0].clone();
            turn.orders = vec![order; 48];
            expected.push(turn.orders.clone());
            let update = client.propose(turn).unwrap();
            assert!(update.advance.is_none());
            if seat != 0 {
                assert_eq!(update.packets.len(), 1);
                assert_eq!(update.packets[0].0, 0);
                proposals.push((seat as u16, update.packets[0].1.clone()));
            }
        }
        assert!(clients[0].receive(1, &proposals[14].1).is_err(), "a guest cannot propose for another peer");
        let last = proposals.pop().unwrap();
        for (peer, data) in proposals.into_iter().rev() {
            let pending = clients[0].receive(peer, &data).unwrap();
            assert!(pending.advance.is_none() && pending.packets.is_empty());
        }
        let commit = clients[0].receive(last.0, &last.1).unwrap();
        assert!(commit.packets.len() > 15);
        assert_eq!(commit.advance.unwrap().players.as_ref(), Some(&expected));
        let mut advanced = [false; 16];
        for (peer, frame) in commit.packets {
            assert!(frame.len() <= MAX_FRAME);
            let id = peer as usize;
            assert!(!advanced[id]);
            if let Some(advance) = clients[id].receive(0, &frame).unwrap().advance {
                assert_eq!(advance.players.as_ref(), Some(&expected));
                advanced[id] = true;
            }
        }
        assert!(advanced[1..].iter().all(|&done| done));
        assert!(clients[0].receive(last.0, &last.1).is_err());
    }

    #[test]
    fn invalid_rosters_start_messages_and_altered_orders_are_rejected() {
        for (seat, count) in [(0, 1), (0, 17), (16, 16)] {
            assert!(Duel::new(seat, count, "test".into()).is_err());
        }
        let mut guest = Duel::new(1, 3, "test".into()).unwrap();
        guest.joined(0).unwrap();
        assert!(guest.joined(2).is_err());
        for (peers, rules) in [(2, "test"), (3, "different")] {
            let message = Packet::Start { peers, rules: rules.into() };
            assert!(guest.receive(0, &serde_json::to_vec(&message).unwrap()).is_err());
        }
        let (_, mut guest) = players();
        guest.propose(proposal(2)).unwrap();
        let bad = Packet::Turns { seq: 0, first: 0, turns: vec![proposal(1), proposal(3)] };
        assert!(guest.receive(0, &serde_json::to_vec(&bad).unwrap()).is_err());
    }

    #[test]
    fn allied_humans_can_finish_together_against_computers() {
        for result in ["Victory", "Defeat"] {
            let (host, guest) = players();
            let mut host = host.with_computers(true);
            let mut guest = guest.with_computers(true);
            let turn = Turn { result: result.into(), ..Turn::default() };
            host.propose(turn.clone()).unwrap();
            let proposal = guest.propose(turn).unwrap();
            let commit = host.receive(1, &proposal.packets[0].1).unwrap();
            assert!(commit.finished);
            assert!(guest.receive(0, &commit.packets[0].1).unwrap().finished);
        }
    }

    #[test]
    fn resume_releases_one_pending_turn_after_the_acknowledgement() {
        let (mut host, mut guest) = players();
        let turn = guest.propose(proposal(2)).unwrap();
        let pause = host.pause(true).unwrap();
        assert_eq!(guest.receive(0, &pause.packets[0].1).unwrap().pause, Some(true));
        assert!(host.receive(1, &turn.packets[0].1).unwrap().advance.is_none());
        assert!(host.propose(proposal(1)).unwrap().advance.is_none());
        let resume = guest.pause(false).unwrap();
        let result = host.receive(1, &resume.packets[0].1).unwrap();
        assert!(result.advance.is_some());
        assert_eq!(guest.receive(0, &result.packets[0].1).unwrap().pause, Some(false));
        assert!(guest.receive(0, &result.packets[1].1).unwrap().advance.is_some());
    }

    #[test]
    fn a_desync_or_invalid_remote_turn_stops_before_advancing() {
        let (mut host, mut guest) = players();
        assert!(host.receive(1, &[0; 65537]).is_err());
        assert!(host.receive(1, br#"{"op":"propose","seq":0,"turn":{}}"#).is_err());
        let mut bad = proposal(2);
        bad.orders[0].units = vec![1; 201];
        assert!(guest.propose(bad).is_err());
        let mut turn = proposal(2);
        turn.checksum += 1;
        let sent = guest.propose(turn).unwrap();
        host.propose(proposal(1)).unwrap();
        assert!(host.receive(1, &sent.packets[0].1).is_err());
    }

    #[test]
    fn only_matching_outcomes_finish_a_game() {
        for (a, b, finished) in [
            ("Victory", "Defeat", true),
            ("Defeat", "Victory", true),
            ("Draw", "Draw", true),
            ("Victory", "Victory", false),
            ("Defeat", "Defeat", false),
            ("Victory", "Draw", false),
            ("Defeat", "Draw", false),
            ("Defeat", "", false),
        ] {
            let (mut host, mut guest) = players();
            let msg = guest.propose(Turn { result: b.into(), ..Turn::default() }).unwrap();
            host.propose(Turn { result: a.into(), ..Turn::default() }).unwrap();
            let result = host.receive(1, &msg.packets[0].1);
            if finished {
                let end = result.unwrap();
                assert!(end.finished && end.advance.is_none());
                assert!(guest.receive(0, &end.packets[0].1).unwrap().finished);
            } else {
                assert!(result.is_err());
            }
        }
    }
}

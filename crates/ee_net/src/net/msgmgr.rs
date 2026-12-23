//! `NEMessageManager` whole (the original NEMessageManager.cpp, LLE 0x100411fb..0x100424c7, and the server's
//! `GetSlowestClientCPU` over its clients): the server's ring of the last 50 sent messages, each with the slots that
//! still owe it an answer; the registered clients' last ten response times, their CPU loads (the last 240) and the
//! lowest communications tick each has reached. (The original's file transfers are gone: no game can start one, and a
//! saved game reaches the other players through the lobby.)
//!
//! Every call on a C++ object (a message, the server, the protocol) is a `Host` call. The original's critical section
//! is a re-entrant lock, held where it held it (`LogResponse` and `StoreSentMessage` across their message calls). The
//! state the original read and wrote without a lock is read and written under its lock here, never across a call out:
//! no Rust reference lives across a host call.
//!
//! Behaviour kept on the original's undefined paths: `WhoHasNotRespondedNext` from a slot that is not registered
//! answers none (the original stepped past `end()`); a resend of a ring entry that never held a message (the number
//! was set past the stored ones) sends nothing (the original sent NULL).

use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::Mutex;

use ee_net_tcp::plugin::ProtocolError;
use parking_lot::ReentrantMutex;

use crate::net::handles::NetError;

/// A C++ `NEMessage*` (0: none).
pub type Msg = usize;

pub const SLOT_SERVER: u8 = 0xfe;
pub const SLOT_NONE: u8 = 0xff;
pub const NONE32: u32 = 0xffff_ffff;
const RING: usize = 50;

pub const MSG_COMMUNICATIONS_TICK: u8 = 0x26;
pub const MSG_PAUSE_GAME: u8 = 0x33;
pub const MSG_UNPAUSE_GAME: u8 = 0x35;
pub const MSG_SERVER_IS_ALIVE: u8 = 0x3a;

/// The manager's calls out, in the original's terms.
pub trait Host {
    fn msg_reference(&self, m: Msg);
    fn msg_dereference(&self, m: Msg);
    fn msg_type(&self, m: Msg) -> u8;
    /// `sent->IsResponse(resp)`
    fn msg_is_response(&self, sent: Msg, resp: Msg) -> bool;
    fn msg_slot(&self, m: Msg) -> u8;
    /// `ExportMessage`, the protocol's `SendTo(slot, ...)`, the export freed: the send's result (0 = kErrorOK)
    fn msg_send_to(&self, slot: u8, m: Msg) -> Result<(), ProtocolError>;
    /// `NEMCommunicationsTick::GetCurrentCommunicationsTick`
    fn msg_tick(&self, m: Msg) -> u32;
    /// The server's answer to its own message `m` of `kind` (tick, pause, unpause), from the server's slot
    fn new_response(&self, kind: u8, m: Msg) -> Msg;
    fn last_tick(&self) -> i32;
    fn set_last_tick(&self, tick: u32);
    fn cts_processed(&self) -> u32;
    fn avg_physics(&self) -> u32;
    fn process_system_message(&self, m: Msg);
    /// `mSendThreadForceCTEvent->Set()`
    fn force_ct(&self);
    fn last_ct_message_id(&self) -> u32;
    /// The server's send-to-all-and-wait number, type, timeout and retries, then `mWaitForResponseEvent->Set()`
    fn start_send_to_all_and_wait(&self, number: u32, kind: u8, timeout: u32, retries: u32);
    /// `TMGetTime`
    fn time(&self) -> u32;
    fn reset_client_connection(&self, slot: u8);
}

#[derive(Default, Clone)]
struct Sent {
    msg: Msg,
    responded: BTreeMap<u8, bool>,
    time_sent: u32,
    outstanding: u8,
}

struct Client {
    times: [u32; 10],
    avg: u32,
    cursor: usize,
    lowest_ct: u32,
    cpu: u16,
    cpu_history: [u16; 240],
    cpu_cursor: usize,
}

struct SState {
    sent: Vec<Sent>,
    current: usize,
    clients: BTreeMap<u8, Box<Client>>,
    current_number: u32,
    num_clients: u8,
    force_ct: bool,
}

pub struct MsgMgr<H: Host> {
    pub host: H,
    s_lock: ReentrantMutex<()>,
    s: Mutex<SState>,
}

impl SState {
    /// `GetSentMessage`: the ring entry of a message number, while it is one of the last 50
    fn sent_index(&self, number: u32) -> Option<usize> {
        if number < self.current_number && self.current_number - number <= RING as u32 {
            Some((self.current + RING + 1 - (self.current_number - number) as usize) % RING)
        } else {
            None
        }
    }
}

impl<H: Host> MsgMgr<H> {
    pub fn new(host: H) -> Self {
        MsgMgr {
            host,
            s_lock: ReentrantMutex::new(()),
            s: Mutex::new(SState {
                sent: vec![Sent::default(); RING],
                current: 0,
                clients: BTreeMap::new(),
                current_number: 0,
                num_clients: 0,
                force_ct: false,
            }),
        }
    }

    /// The sent-message state, under its lock, for a closure that makes no call out.
    fn with_s<R>(&self, f: impl FnOnce(&mut SState) -> R) -> R {
        let _g = self.s_lock.lock();
        f(&mut self.s.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The destructor: the stored messages released.
    pub fn release(&self) {
        for i in 0..RING {
            let m = self.with_s(|s| std::mem::take(&mut s.sent[i].msg));
            if m != 0 {
                self.host.msg_dereference(m);
            }
        }
        self.with_s(|s| s.clients.clear());
    }

    pub fn highest_cpu(&self) -> u16 {
        self.with_s(|s| s.clients.values().map(|c| c.cpu).fold(0, u16::max))
    }

    pub fn highest_response_time(&self) -> u32 {
        self.with_s(|s| s.clients.values().map(|c| c.avg).fold(0, u32::max))
    }

    pub fn lowest_ct(&self) -> u32 {
        self.with_s(|s| s.clients.values().map(|c| c.lowest_ct).fold(0xffff_fffe, u32::min))
    }

    pub fn slowest_responder(&self) -> u8 {
        self.with_s(|s| {
            let (mut highest, mut slowest) = (0u32, SLOT_NONE);
            for (slot, c) in &s.clients {
                if c.avg > highest {
                    slowest = *slot;
                    highest = c.avg;
                }
            }
            slowest
        })
    }

    /// The server's `GetSlowestClientCPU`: the client with the highest CPU load over its history (ties: the higher
    /// slot), none when no client has any
    pub fn slowest_client_cpu(&self) -> u8 {
        self.with_s(|s| {
            let (mut highest, mut slowest) = (0u32, SLOT_NONE);
            for (slot, c) in &s.clients {
                let total = c.cpu_history.iter().fold(0u32, |a, v| a.wrapping_add(*v as u32));
                if total > 0 && total >= highest {
                    highest = total;
                    slowest = *slot;
                }
            }
            slowest
        })
    }

    /// `HandleSentMessage`: a message the server sent itself
    fn handle_sent(&self, m: Msg) {
        let kind = self.host.msg_type(m);
        match kind {
            MSG_COMMUNICATIONS_TICK => {
                let tick = self.host.msg_tick(m);
                let last = self.host.last_tick();
                if last == -2 || tick > last as u32 {
                    let ct = self.host.cts_processed().wrapping_add(1);
                    let cpu = self.host.avg_physics() as u16;
                    self.log_response_time(SLOT_SERVER, ct, cpu);
                    self.host.process_system_message(m);
                    self.host.set_last_tick(tick);
                }
                self.respond(kind, m);
            }
            MSG_UNPAUSE_GAME | MSG_PAUSE_GAME => self.respond(kind, m),
            MSG_SERVER_IS_ALIVE => {}
            _ => self.host.process_system_message(m),
        }
    }

    fn respond(&self, kind: u8, m: Msg) {
        let r = self.host.new_response(kind, m);
        self.log_response(r);
        self.host.msg_dereference(r);
    }

    /// `LogResponse`: the first stored message the response answers, from a slot that still owed it, is marked
    pub fn log_response(&self, resp: Msg) {
        let _g = self.s_lock.lock();
        let slot = self.host.msg_slot(resp);
        for i in 0..RING {
            let sent = self.with_s(|s| s.sent[i].msg);
            if sent == 0 || !self.host.msg_is_response(sent, resp) {
                continue;
            }
            let marked = self.with_s(|s| {
                let force = s.force_ct;
                let e = &mut s.sent[i];
                match e.responded.get_mut(&slot) {
                    Some(v) if !*v => {
                        *v = true;
                        e.outstanding = e.outstanding.wrapping_sub(1);
                        Some(force && e.outstanding == 0)
                    }
                    _ => None,
                }
            });
            if let Some(force) = marked {
                if force {
                    self.host.force_ct();
                }
                break;
            }
        }
    }

    /// `LogResponseTime`: a client's time to answer the last tick, its CPU load and the tick it reached; every
    /// tenth answer recomputes the average (of the ten before it)
    pub fn log_response_time(&self, slot: u8, ct: u32, cpu: u16) {
        let known = self.with_s(|s| match s.clients.get_mut(&slot) {
            None => false,
            Some(c) => {
                if c.cursor == 9 {
                    c.cursor = 0;
                    c.avg = c.times.iter().fold(0u32, |a, v| a.wrapping_add(*v)) / 10;
                } else {
                    c.cursor += 1;
                }
                c.cpu_cursor = if c.cpu_cursor == 239 { 0 } else { c.cpu_cursor + 1 };
                true
            }
        });
        if !known {
            return;
        }
        let id = self.host.last_ct_message_id();
        let sent_at = self.with_s(|s| s.sent_index(id).map(|i| s.sent[i].time_sent));
        let time = sent_at.map(|t| if slot == SLOT_SERVER { 0 } else { self.host.time().wrapping_sub(t) });
        self.with_s(|s| {
            if let Some(c) = s.clients.get_mut(&slot) {
                if let Some(time) = time {
                    c.times[c.cursor] = time;
                    c.cpu_history[c.cpu_cursor] = cpu;
                }
                c.lowest_ct = ct;
                c.cpu = cpu;
            }
        });
    }

    /// `NumberOfOutstandingResponses`: the slots that have not answered (the stored count corrected); 0 once gone
    pub fn outstanding(&self, number: u32) -> u8 {
        self.with_s(|s| match s.sent_index(number) {
            None => 0,
            Some(i) => {
                let e = &mut s.sent[i];
                let count = e.responded.values().filter(|v| !**v).count() as u8;
                e.outstanding = count;
                count
            }
        })
    }

    /// `RegisterSlot`: the slot added to every sent message (as owing nothing) and a client record;
    /// false when it was registered already
    pub fn register_slot(&self, slot: u8) -> bool {
        let added = self.with_s(|s| {
            if s.sent[0].responded.contains_key(&slot) {
                return false;
            }
            for e in s.sent.iter_mut() {
                e.responded.entry(slot).or_insert(false);
            }
            s.clients.entry(slot).or_insert_with(|| {
                Box::new(Client {
                    times: [0; 10],
                    avg: 0,
                    cursor: 9,
                    lowest_ct: 0xffff_fffe,
                    cpu: 0,
                    cpu_history: [0; 240],
                    cpu_cursor: 239,
                })
            });
            true
        });
        if !added {
            return false;
        }
        self.with_s(|s| s.num_clients = s.num_clients.wrapping_add(1));
        true
    }

    /// Whether the slot has its seat: it asked for one or came back, and was not removed since.
    pub fn is_registered(&self, slot: u8) -> bool {
        self.with_s(|s| s.clients.contains_key(&slot))
    }

    /// `Resend`: the stored message again to every slot that has not answered it; false once it is gone
    pub fn resend(&self, number: u32) -> bool {
        let Some(i) = self.with_s(|s| s.sent_index(number)) else { return false };
        let mut after: Option<u8> = None;
        loop {
            let next = self.with_s(|s| {
                let e = &s.sent[i];
                let mut r = match after {
                    None => e.responded.range(..),
                    Some(k) => e.responded.range((Excluded(k), Unbounded)),
                };
                r.find(|(_, v)| !**v).map(|(k, _)| (*k, e.msg))
            });
            let Some((slot, m)) = next else { break };
            after = Some(slot);
            if m == 0 {
                // an entry that never held a message (the number was set past the stored ones): the original sent NULL
                break;
            }
            // (a client it does not reach still owes its answer)
            let _ = self.send_to(m, slot, false);
        }
        true
    }

    /// `Send`: to every client but the server (stored first when guaranteed), then handled as the server's own; the
    /// stored number, or none. With no client registered the message is released.
    pub fn send(&self, m: Msg, guaranteed: bool) -> Option<u32> {
        if self.with_s(|s| s.num_clients) == 0 {
            self.host.msg_dereference(m);
            return None;
        }
        let number = guaranteed.then(|| self.store(m, SLOT_NONE, true));
        let mut after: Option<u8> = None;
        loop {
            let next = self.with_s(|s| {
                let e = &s.sent[s.current];
                let mut r = match after {
                    None => e.responded.range(..),
                    Some(k) => e.responded.range((Excluded(k), Unbounded)),
                };
                r.next().map(|(k, _)| *k)
            });
            let Some(slot) = next else { break };
            after = Some(slot);
            if slot != SLOT_SERVER {
                // (a guaranteed message is sent again until it is answered)
                let _ = self.host.msg_send_to(slot, m);
            }
        }
        self.handle_sent(m);
        number
    }

    /// `SendTo`: one registered slot (the server's own handled at once); the stored number, or why it was not
    /// sent ([`NetError::NotConnected`] for an unknown slot)
    pub fn send_to(&self, m: Msg, slot: u8, guaranteed: bool) -> Result<u32, NetError> {
        let known = self.with_s(|s| s.sent[s.current].responded.contains_key(&slot));
        if !known {
            return Err(NetError::NotConnected);
        }
        if slot == SLOT_SERVER {
            self.handle_sent(m);
        } else {
            self.host.msg_send_to(slot, m)?;
        }
        Ok(self.store(m, slot, guaranteed))
    }

    /// `SendToAllAndWait`: sent to all and stored; the server then waits for every answer
    pub fn send_to_all_and_wait(&self, m: Msg, timeout: u32, retries: u32) -> Option<u32> {
        let number = self.send(m, true);
        if let Some(number) = number {
            let kind = self.host.msg_type(m);
            self.with_s(|s| s.force_ct = true);
            self.host.start_send_to_all_and_wait(number, kind, timeout, retries);
        }
        number
    }

    pub fn set_lowest_cts(&self, ct: u32) {
        self.with_s(|s| s.clients.values_mut().for_each(|c| c.lowest_ct = ct));
    }

    /// `StoreSentMessage`: the next ring entry takes the message; which slots owe an answer; its number
    fn store(&self, m: Msg, slot: u8, guaranteed: bool) -> u32 {
        let _g = self.s_lock.lock();
        let old = self.with_s(|s| {
            s.current = if s.current == RING - 1 { 0 } else { s.current + 1 };
            s.sent[s.current].msg
        });
        if old == m {
            // a message resent into the entry that already holds it (a send-to-all-and-wait still unanswered 50
            // stores later): the original released it there, freeing its last reference, then took the freed
            // message again; it keeps its one reference
        } else {
            if old != 0 {
                self.host.msg_dereference(old);
            }
            self.host.msg_reference(m);
        }
        let time = if guaranteed { self.host.time() } else { 0 };
        self.with_s(|s| {
            let num_clients = s.num_clients;
            let e = &mut s.sent[s.current];
            e.msg = m;
            let owed = slot == SLOT_NONE && guaranteed;
            e.responded.values_mut().for_each(|v| *v = !owed);
            if guaranteed {
                if slot != SLOT_NONE {
                    if let Some(v) = e.responded.get_mut(&slot) {
                        *v = false;
                    }
                    e.outstanding = 1;
                } else {
                    e.outstanding = num_clients;
                }
            } else {
                e.outstanding = 0;
            }
            e.time_sent = time;
            let number = s.current_number;
            s.current_number = number.wrapping_add(1);
            number
        })
    }

    /// `UnregisterSlot`: the slot leaves the sent messages (an answer it owed no longer counted), and the
    /// clients, and its connection is reset. A slot is taken out once,
    /// whoever asks first. The caller need not hold the server's tick lock: a tick being sent goes to the slots that
    /// are left, and at most once more to the reset one, whose index the transport never gives to another client
    pub fn unregister_slot(&self, slot: u8) {
        let known = self.with_s(|s| {
            if !s.sent[0].responded.contains_key(&slot) {
                return false;
            }
            for e in s.sent.iter_mut() {
                if let Some(owed) = e.responded.remove(&slot) {
                    if !owed && e.outstanding != 0 {
                        e.outstanding -= 1;
                    }
                }
            }
            s.clients.remove(&slot);
            // in the same step: a message stored next counts only the slots that are left
            s.num_clients = s.num_clients.wrapping_sub(1);
            true
        });
        if !known {
            return;
        }
        self.host.reset_client_connection(slot);
    }

    pub fn who_has_not_responded(&self, number: u32) -> u8 {
        self.with_s(|s| {
            s.sent_index(number)
                .and_then(|i| s.sent[i].responded.iter().find(|(_, v)| !**v).map(|(k, _)| *k))
                .unwrap_or(SLOT_NONE)
        })
    }

    pub fn who_has_not_responded_next(&self, previous: u8, number: u32) -> u8 {
        self.with_s(|s| {
            s.sent_index(number)
                .filter(|i| s.sent[*i].responded.contains_key(&previous))
                .and_then(|i| {
                    s.sent[i].responded.range((Excluded(previous), Unbounded)).find(|(_, v)| !**v).map(|(k, _)| *k)
                })
                .unwrap_or(SLOT_NONE)
        })
    }

    pub fn num_clients(&self) -> u8 {
        self.with_s(|s| s.num_clients)
    }

    pub fn current_number(&self) -> u32 {
        self.with_s(|s| s.current_number)
    }

    pub fn set_current_number(&self, n: u32) {
        self.with_s(|s| s.current_number = n);
    }

    pub fn set_force_ct(&self, on: bool) {
        self.with_s(|s| s.force_ct = on);
    }
}

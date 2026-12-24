//! The lock-step server's tuning and booting (the original NESynchronousServer.cpp's TuneServer, TuneForSlowNetwork,
//! TuneForSlowCPU, BootAllLaggers, BootTheSlowestResponder, BootTheSlowestClientCPU and GetSlowestClientCPU, LLE
//! 0x10047e85..0x1004969a), with the state only they kept: the network tuning's state machine and counters, the slow
//! CPU count, the laggers to report and the lag flags, the send interval's decrement. The C++ server keeps its other
//! fields (the send interval, the rates, the game state), its message manager and the game's callbacks: each is a
//! host op, in the original's order.
//!
//! The rate arithmetic is the original's f32 (`1000.0f / (cpu * factor)`, `pts / (1000.0f / interval)`), and its
//! conversions are the x86-64 code clang makes for them: a float to `unsigned char` truncates through a 32-bit
//! `cvttss2si` (out of range: 0x80000000, whose low byte is 0), a float to `unsigned long` through a 64-bit one, the
//! low 32 bits kept. The interval sums and differences wrap at 32 bits as the original's `unsigned long`s.
//!
//! TuneServer runs within a communications tick, of which there is one at a time: it takes the state out, works on it
//! without a lock, and puts it back. The members that boot players keep nothing, and run on the main thread too.

use std::sync::{Mutex, PoisonError};

pub use crate::net::ffi_tune::EeNetTuField as Field;

pub const SLOT_SERVER: u8 = 0xfe;
pub const SLOT_NONE: u8 = 0xff;
pub const STATE_OPEN: u8 = 0;
pub const STATE_CLOSED: u8 = 1;
pub const STATE_RUNNING: u8 = 3;

/// The events the members set
pub const EVENT_CHANGE_SEND_INTERVAL: u32 = 0;
pub const EVENT_PAUSE: u32 = 1;
pub const EVENT_UNPAUSE: u32 = 2;

pub trait TuneHost {
    /// a field of the server (`Field::CostFactor`: the f32's bits; `CurrentCommunicationsTick`: the virtual getter)
    fn get(&self, f: Field) -> u32;
    /// SendInterval, PTsPerSecond, PTsPerCt
    fn set(&self, f: Field, value: u32);
    fn event_set(&self, which: u32);
    // the message manager (ee_net msgmgr.rs, through the server's pointer)
    fn mm_outstanding(&self, number: u32) -> u8;
    fn mm_highest_response_time(&self) -> u32;
    fn mm_highest_cpu(&self) -> u16;
    fn mm_lowest_ct(&self) -> u32;
    fn mm_resend(&self, number: u32);
    fn mm_who(&self, number: u32) -> u8;
    fn mm_who_next(&self, slot: u8, number: u32) -> u8;
    fn mm_num_clients(&self) -> u8;
    fn mm_slowest_responder(&self) -> u8;
    fn mm_slowest_client_cpu(&self) -> u8;
    fn mm_set_force_ct(&self, on: bool);
    // the server's members and the game's callbacks
    fn unregister_slot(&self, slot: u8);
    fn before_removing_players(&self);
    fn boot_player(&self, slot: u8, was_booted: bool, game_is_exiting: bool);
    fn report_laggers(&self, slots: &[u8], warning: bool);
    /// `ProcessLocalUserInput(new NEMRemovePlayer(slot, true, false, false), kSlotNone)`
    fn remove_player_input(&self, slot: u8);
}

/// `(unsigned char)` of a float: x86-64's 32-bit truncation, the low byte kept
pub fn f32_to_u8(x: f32) -> u8 {
    let v = if x.is_nan() || !(-2147483648.0..2147483648.0).contains(&x) { i32::MIN } else { x as i32 };
    v as u8
}

/// `(unsigned long)` of a float: x86-64's 64-bit truncation, the low 32 bits kept
pub fn f32_to_u32(x: f32) -> u32 {
    let v = if x.is_nan() || !(-9.223372e18..9.223372e18).contains(&x) { i64::MIN } else { x as i64 };
    v as u32
}

/// What the tuning remembers from one tick to the next.
#[derive(Clone, Debug, Default)]
pub struct Tuning {
    pub net_tune_state: u32,
    consecutive_late: u32,
    resend_count: u32,
    late_episodes: u32,
    at_max_count: u32,
    late_count: u32,
    pub slow_cpu_count: u32,
    pub send_interval_decrement: u32,
    lag_warning: bool,
    lag_report_active: bool,
    /// The laggers to report (`mSlotsD0`)
    pub laggers: Vec<u8>,
}

pub struct Tune<H: TuneHost> {
    pub host: H,
    tuning: Mutex<Tuning>,
}

impl<H: TuneHost> Tune<H> {
    /// The constructor's part: every count 0, the decrement the server was given.
    pub fn new(host: H, send_interval_decrement: u32) -> Self {
        Tune { host, tuning: Mutex::new(Tuning { send_interval_decrement, ..Tuning::default() }) }
    }

    /// `f` on the tuning's state, with no lock held while it calls out.
    fn tuned(&self, f: impl FnOnce(&Self, &mut Tuning) -> bool) -> bool {
        let state = || self.tuning.lock().unwrap_or_else(PoisonError::into_inner);
        let mut tuning = std::mem::take(&mut *state());
        let result = f(self, &mut tuning);
        *state() = tuning;
        result
    }

    /// `TuneServer`: whether no client lags.
    pub fn tune_server(&self) -> bool {
        self.tuned(Self::server)
    }

    #[cfg(test)]
    pub fn tune_for_slow_network(&self) -> bool {
        self.tuned(Self::slow_network)
    }

    #[cfg(test)]
    pub fn tune_for_slow_cpu(&self) -> bool {
        self.tuned(Self::slow_cpu)
    }

    #[cfg(test)]
    pub fn tuning(&self) -> Tuning {
        self.tuning.lock().unwrap().clone()
    }

    /// The PTs per CT of the rate and the send interval (0xfe from 0xff up), set on the server.
    fn set_pts_per_ct(&self) {
        let pts_per_second = self.host.get(Field::PTsPerSecond) as u8;
        let interval = self.host.get(Field::SendInterval);
        let pts = f32_to_u32(pts_per_second as f32 / (1000.0f32 / interval as f32));
        self.host.set(Field::PTsPerCt, if pts < 0xff { pts & 0xff } else { 0xfe });
    }

    fn set_send_interval(&self, interval: u32) {
        self.host.set(Field::SendInterval, interval);
        self.host.event_set(EVENT_CHANGE_SEND_INTERVAL);
    }

    /// `GetSlowestClientCPU`
    pub fn slowest_client_cpu(&self) -> u8 {
        self.host.mm_slowest_client_cpu()
    }

    /// `BootAllLaggers`: every client that has not answered the message booted, the game paused around it when
    /// running.
    pub fn boot_all_laggers(&self, number: u32) {
        if self.host.get(Field::GameState) as u8 == STATE_RUNNING {
            self.host.event_set(EVENT_PAUSE);
            self.host.before_removing_players();
            self.host.event_set(EVENT_UNPAUSE);
        }
        // (the original's array of mm_num_clients() entries: a list here)
        self.host.mm_num_clients();
        let mut laggers = Vec::new();
        let mut slot = self.host.mm_who(number);
        if slot != SLOT_NONE {
            laggers.push(slot);
        }
        loop {
            slot = self.host.mm_who_next(slot, number);
            if slot == SLOT_NONE {
                break;
            }
            laggers.push(slot);
        }
        for s in laggers {
            self.host.boot_player(s, true, false);
        }
    }

    /// `BootTheSlowestClientCPU`: in a multiplayer game, the slowest client's slot unregistered and its removal
    /// announced.
    pub fn boot_the_slowest_client_cpu(&self) {
        if self.host.get(Field::IsMultiplayerSession) == 0 {
            return;
        }
        let slot = self.slowest_client_cpu();
        if slot == SLOT_NONE || slot == SLOT_SERVER {
            return;
        }
        self.host.unregister_slot(slot);
        self.host.remove_player_input(slot);
    }

    /// `BootTheSlowestResponder`
    pub fn boot_the_slowest_responder(&self) {
        if self.host.get(Field::GameState) as u8 == STATE_RUNNING {
            self.host.event_set(EVENT_PAUSE);
            self.host.before_removing_players();
            self.host.event_set(EVENT_UNPAUSE);
        }
        let slot = self.host.mm_slowest_responder();
        if slot != SLOT_NONE {
            self.host.boot_player(slot, true, false);
        }
    }

    /// `TuneForSlowCPU`: the rate from the slowest CPU within the limits; a client queued as a lagger after repeated
    /// slow ticks; the PTs per CT from the rate.
    fn slow_cpu(&self, t: &mut Tuning) -> bool {
        self.host.get(Field::CurrentCommunicationsTick);
        self.host.mm_lowest_ct();
        let mut cpu = self.host.mm_highest_cpu();
        if cpu == 0 {
            cpu = 1;
        }
        let factor = f32::from_bits(self.host.get(Field::CostFactor));
        let mut pts_per_second = f32_to_u8(1000.0f32 / (cpu as i32 as f32 * factor));
        self.host.set(Field::PTsPerSecond, pts_per_second as u32);
        let max = self.host.get(Field::MaxPTsPerSecond);
        if pts_per_second as u32 > max {
            pts_per_second = self.host.get(Field::MaxPTsPerSecond) as u8;
            self.host.set(Field::PTsPerSecond, pts_per_second as u32);
            t.slow_cpu_count = t.slow_cpu_count.saturating_sub(1);
        } else {
            let min = self.host.get(Field::MinPTsPerSecond);
            if pts_per_second as u32 <= min {
                // The cost factor leaves most of a tick's time free. With one fixed rate (min = max) the warning came
                // as soon as a tick used 30 % of it, though the game kept up. Then warn only about a client that
                // cannot compute the fixed rate. One that falls behind also answers late, and the network tuning
                // reports it.
                if min != max || cpu as u32 * min > 1000 {
                    t.slow_cpu_count = t.slow_cpu_count.wrapping_add(2);
                } else {
                    t.slow_cpu_count = t.slow_cpu_count.saturating_sub(1);
                }
                self.host.set(Field::PTsPerSecond, self.host.get(Field::MinPTsPerSecond) & 0xff);
            }
        }
        if t.slow_cpu_count >= 15 {
            t.slow_cpu_count = 0;
            if self.slowest_client_cpu() != SLOT_NONE {
                let slot = self.slowest_client_cpu();
                t.laggers.push(slot);
            }
        }
        self.set_pts_per_ct();
        true
    }

    /// `TuneForSlowNetwork`: the send interval follows the clients' response times (up to the maximum, down by a
    /// step that depends on it); a late tick is waited for, resent, warned about, and its laggers or the slowest
    /// responder booted. Answers false while the tick is late.
    fn slow_network(&self, t: &mut Tuning) -> bool {
        let mut changed = false;
        let mut result = true;
        let interval = self.host.get(Field::SendInterval);
        t.send_interval_decrement = if interval < 500 {
            10
        } else if interval < 1000 {
            20
        } else {
            100
        };
        let last_ct = || self.host.get(Field::LastCtMessageId);
        let mut state = t.net_tune_state;
        if state == 0 {
            t.late_episodes = t.late_episodes.wrapping_add(1);
            let episodes = t.late_episodes;
            t.net_tune_state = 1;
            if episodes == 2 {
                result = false;
                state = u32::MAX; // (break)
            } else {
                state = 1; // (falls through)
            }
        }
        match state {
            1 => 'case: {
                if self.host.mm_outstanding(last_ct()) > 0 {
                    result = false;
                    t.consecutive_late = t.consecutive_late.wrapping_add(1);
                    let late = t.consecutive_late;
                    t.late_count = t.late_count.wrapping_add(1);
                    if late >= 2 {
                        t.consecutive_late = 0;
                        t.net_tune_state = 2;
                    }
                    break 'case;
                }
                t.consecutive_late = 0;
                let highest = self.host.mm_highest_response_time();
                let interval = self.host.get(Field::SendInterval);
                if highest > interval {
                    let increment = self.host.get(Field::SendIntervalIncrement);
                    let max = self.host.get(Field::MaxSendInterval);
                    if highest.wrapping_add(increment) > max {
                        if t.at_max_count >= 20 {
                            t.net_tune_state = 5;
                            t.at_max_count = 0;
                        } else {
                            t.at_max_count = t.at_max_count.wrapping_add(1);
                            self.set_send_interval(self.host.get(Field::MaxSendInterval));
                            self.set_pts_per_ct();
                            changed = true;
                        }
                    } else {
                        self.set_send_interval(highest.wrapping_add(self.host.get(Field::SendIntervalIncrement)));
                        self.set_pts_per_ct();
                    }
                } else if t.late_count >= 10 {
                    let increment = self.host.get(Field::SendIntervalIncrement);
                    let interval = self.host.get(Field::SendInterval);
                    if increment.wrapping_add(interval) > self.host.get(Field::MaxSendInterval) {
                        t.net_tune_state = 5;
                    } else {
                        self.set_send_interval(increment.wrapping_add(interval));
                        self.set_pts_per_ct();
                        changed = true;
                    }
                } else {
                    let interval = self.host.get(Field::SendInterval);
                    let decrement = t.send_interval_decrement;
                    if interval.wrapping_sub(decrement) > 350 {
                        if t.at_max_count > 0 {
                            t.at_max_count -= 1;
                        }
                        self.set_send_interval(interval.wrapping_sub(decrement));
                        self.set_pts_per_ct();
                    }
                }
                t.late_count = 0;
            }
            2 => {
                if self.host.mm_outstanding(last_ct()) > 0 {
                    self.host.mm_resend(last_ct());
                    t.resend_count = t.resend_count.wrapping_add(1);
                    result = false;
                    t.net_tune_state = 3;
                } else {
                    t.resend_count = 0;
                    t.net_tune_state = 0;
                    t.late_episodes = 0;
                }
            }
            3 => {
                if self.host.mm_outstanding(last_ct()) > 0 {
                    if t.resend_count.is_multiple_of(3) {
                        t.lag_warning = true;
                        self.host.mm_resend(last_ct());
                    }
                    t.resend_count = t.resend_count.wrapping_add(1);
                    let resends = t.resend_count;
                    result = false;
                    if resends > 10 {
                        t.resend_count = 0;
                        t.net_tune_state = 4;
                    }
                    let increment = self.host.get(Field::SendIntervalIncrement);
                    let interval = self.host.get(Field::SendInterval);
                    if increment.wrapping_add(interval) <= self.host.get(Field::MaxSendInterval) {
                        t.at_max_count = t.at_max_count.wrapping_add(1);
                        self.set_send_interval(self.host.get(Field::MaxSendInterval));
                        self.set_pts_per_ct();
                    }
                    changed = true;
                } else {
                    t.resend_count = 0;
                    t.net_tune_state = 0;
                    t.late_episodes = 0;
                }
            }
            4 | 5 => 'case: {
                t.net_tune_state = 0;
                let game_state = self.host.get(Field::GameState) as u8;
                if t.late_episodes < 2 && game_state != STATE_OPEN && game_state != STATE_CLOSED {
                    t.lag_warning = true;
                    result = false;
                    break 'case;
                }
                if state == 4 {
                    self.boot_all_laggers(last_ct());
                    self.set_send_interval(self.host.get(Field::DefaultSendInterval));
                } else {
                    self.boot_the_slowest_responder();
                }
                self.set_send_interval(self.host.get(Field::DefaultSendInterval));
                t.late_episodes = 0;
                result = false;
            }
            _ => {}
        }
        if !changed {
            return result;
        }
        let mut slot = self.host.mm_who(last_ct());
        if slot != SLOT_NONE {
            t.laggers.push(slot);
        }
        slot = self.host.mm_who_next(slot, last_ct());
        while slot != SLOT_NONE {
            t.laggers.push(slot);
            slot = self.host.mm_who_next(slot, last_ct());
        }
        result
    }

    /// `TuneServer`: the network tuned (a late tick forces the next one), the CPU while the game runs, and the
    /// laggers reported (or the report cleared once). Answers false while lagging.
    fn server(&self, t: &mut Tuning) -> bool {
        let mut result = self.slow_network(t);
        if !result {
            self.host.mm_set_force_ct(true);
        }
        if self.host.get(Field::GameState) as u8 == STATE_RUNNING {
            if result {
                result = self.slow_cpu(t);
            } else {
                self.slow_cpu(t);
            }
        }
        let laggers = std::mem::take(&mut t.laggers);
        if !laggers.is_empty() || t.lag_report_active {
            self.host.report_laggers(&laggers, t.lag_warning);
            t.lag_report_active = !laggers.is_empty();
            t.lag_warning = false;
        }
        result
    }
}

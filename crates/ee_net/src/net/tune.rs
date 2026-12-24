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

use crate::net::server::GameState;
use ee_base::net_slot::NetSlot;

/// What the tuning tells the server's threads (the record has the numbers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuneEvent {
    ChangeSendInterval = 0,
    Pause = 1,
    Unpause = 2,
}

pub trait TuneHost {
    // the server's fields; the times are in milliseconds
    fn send_interval(&self) -> u32;
    fn set_send_interval(&self, interval: u32);
    fn send_interval_increment(&self) -> u32;
    fn max_send_interval(&self) -> u32;
    fn default_send_interval(&self) -> u32;
    fn pts_per_second(&self) -> u8;
    fn set_pts_per_second(&self, pts: u8);
    fn max_pts_per_second(&self) -> u32;
    fn min_pts_per_second(&self) -> u32;
    fn set_pts_per_ct(&self, pts: u8);
    /// A physics tick's time against the time there is for it.
    fn cost_factor(&self) -> f32;
    fn game_state(&self) -> GameState;
    fn is_multiplayer(&self) -> bool;
    fn signal(&self, which: TuneEvent);
    // the message manager (ee_net msgmgr.rs, through the server's pointer)
    // (no number: no tick was sent yet)
    fn last_ct_message_id(&self) -> Option<u32>;
    fn mm_outstanding(&self, number: Option<u32>) -> u8;
    fn mm_highest_response_time(&self) -> u32;
    fn mm_highest_cpu(&self) -> u16;
    fn mm_resend(&self, number: Option<u32>);
    fn mm_who(&self, number: Option<u32>) -> Option<NetSlot>;
    fn mm_who_next(&self, slot: NetSlot, number: Option<u32>) -> Option<NetSlot>;
    fn mm_slowest_responder(&self) -> Option<NetSlot>;
    fn mm_slowest_client_cpu(&self) -> Option<NetSlot>;
    fn mm_set_force_ct(&self, on: bool);
    // the server's members and the game's callbacks
    fn unregister_slot(&self, slot: NetSlot);
    fn before_removing_players(&self);
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool);
    fn report_laggers(&self, slots: &[NetSlot], warning: bool);
    /// `ProcessLocalUserInput(new NEMRemovePlayer(slot, true, false, false))` for everybody
    fn remove_player_input(&self, slot: NetSlot);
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

/// How the last ticks were answered, as the tuning goes on from it (the record has the numbers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetState {
    /// After a late tick, and at first: a new episode.
    #[default]
    Start,
    /// The ticks are answered in time.
    Watch,
    /// The last tick is late.
    Late,
    /// The late tick was sent again.
    Resent,
    /// Whoever has not answered the late tick has to go.
    BootLaggers,
    /// The send interval cannot grow any more: whoever answers slowest has to go.
    BootSlowest,
}

/// What the tuning remembers from one tick to the next.
#[derive(Clone, Debug, Default)]
pub struct Tuning {
    pub net_state: NetState,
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
    pub laggers: Vec<NetSlot>,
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
        let pts_per_second = self.host.pts_per_second();
        let interval = self.host.send_interval();
        let pts = f32_to_u32(pts_per_second as f32 / (1000.0f32 / interval as f32));
        self.host.set_pts_per_ct(if pts < 0xff { pts as u8 } else { 0xfe });
    }

    fn set_send_interval(&self, interval: u32) {
        self.host.set_send_interval(interval);
        self.host.signal(TuneEvent::ChangeSendInterval);
    }

    /// `GetSlowestClientCPU`
    pub fn slowest_client_cpu(&self) -> Option<NetSlot> {
        self.host.mm_slowest_client_cpu()
    }

    /// The clients that have not answered the message.
    fn laggers(&self, number: Option<u32>) -> Vec<NetSlot> {
        std::iter::successors(self.host.mm_who(number), |&slot| self.host.mm_who_next(slot, number)).collect()
    }

    /// `BootAllLaggers`: every client that has not answered the message booted, the game paused around it when
    /// running.
    pub fn boot_all_laggers(&self, number: Option<u32>) {
        if self.host.game_state() == GameState::Running {
            self.host.signal(TuneEvent::Pause);
            self.host.before_removing_players();
            self.host.signal(TuneEvent::Unpause);
        }
        for slot in self.laggers(number) {
            self.host.boot_player(slot, true, false);
        }
    }

    /// `BootTheSlowestClientCPU`: in a multiplayer game, the slowest client's slot unregistered and its removal
    /// announced.
    pub fn boot_the_slowest_client_cpu(&self) {
        if !self.host.is_multiplayer() {
            return;
        }
        if let Some(slot) = self.slowest_client_cpu().filter(|&slot| slot != NetSlot::Host) {
            self.host.unregister_slot(slot);
            self.host.remove_player_input(slot);
        }
    }

    /// `BootTheSlowestResponder`
    pub fn boot_the_slowest_responder(&self) {
        if self.host.game_state() == GameState::Running {
            self.host.signal(TuneEvent::Pause);
            self.host.before_removing_players();
            self.host.signal(TuneEvent::Unpause);
        }
        if let Some(slot) = self.host.mm_slowest_responder() {
            self.host.boot_player(slot, true, false);
        }
    }

    /// `TuneForSlowCPU`: the rate from the slowest CPU within the limits; a client queued as a lagger after repeated
    /// slow ticks; the PTs per CT from the rate.
    fn slow_cpu(&self, t: &mut Tuning) -> bool {
        let mut cpu = self.host.mm_highest_cpu();
        if cpu == 0 {
            cpu = 1;
        }
        let factor = self.host.cost_factor();
        let mut pts_per_second = f32_to_u8(1000.0f32 / (cpu as i32 as f32 * factor));
        self.host.set_pts_per_second(pts_per_second);
        let max = self.host.max_pts_per_second();
        if pts_per_second as u32 > max {
            pts_per_second = self.host.max_pts_per_second() as u8;
            self.host.set_pts_per_second(pts_per_second);
            t.slow_cpu_count = t.slow_cpu_count.saturating_sub(1);
        } else {
            let min = self.host.min_pts_per_second();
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
                self.host.set_pts_per_second(self.host.min_pts_per_second() as u8);
            }
        }
        if t.slow_cpu_count >= 15 {
            t.slow_cpu_count = 0;
            t.laggers.extend(self.slowest_client_cpu());
        }
        self.set_pts_per_ct();
        true
    }

    /// `TuneForSlowNetwork`: the send interval follows the clients' response times (up to the maximum, down by a
    /// step that depends on it); a late tick is waited for, resent, warned about, and its laggers or the slowest
    /// responder booted. Answers false while the tick is late.
    fn slow_network(&self, t: &mut Tuning) -> bool {
        let interval = self.host.send_interval();
        t.send_interval_decrement = if interval < 500 {
            10
        } else if interval < 1000 {
            20
        } else {
            100
        };
        match t.net_state {
            NetState::Start => {
                t.late_episodes = t.late_episodes.wrapping_add(1);
                t.net_state = NetState::Watch;
                t.late_episodes != 2 && self.watch(t)
            }
            NetState::Watch => self.watch(t),
            NetState::Late => self.resend_the_late_tick(t),
            NetState::Resent => self.wait_for_the_late_tick(t),
            NetState::BootLaggers | NetState::BootSlowest => {
                self.boot(t);
                false
            }
        }
    }

    /// Whether a client has not answered the last tick.
    fn last_tick_is_late(&self) -> bool {
        self.host.mm_outstanding(self.host.last_ct_message_id()) > 0
    }

    fn note_laggers(&self, t: &mut Tuning) {
        t.laggers.extend(self.laggers(self.host.last_ct_message_id()));
    }

    /// The new send interval, and the physics ticks that fit into it.
    fn change_pace(&self, interval: u32) {
        self.set_send_interval(interval);
        self.set_pts_per_ct();
    }

    /// Every tick is answered in time so far: the send interval follows the slowest answer.
    fn watch(&self, t: &mut Tuning) -> bool {
        if self.last_tick_is_late() {
            t.consecutive_late = t.consecutive_late.wrapping_add(1);
            t.late_count = t.late_count.wrapping_add(1);
            if t.consecutive_late >= 2 {
                t.consecutive_late = 0;
                t.net_state = NetState::Late;
            }
            return false;
        }
        t.consecutive_late = 0;
        let highest = self.host.mm_highest_response_time();
        let interval = self.host.send_interval();
        if highest > interval {
            let increment = self.host.send_interval_increment();
            let max = self.host.max_send_interval();
            if highest.wrapping_add(increment) <= max {
                self.change_pace(highest.wrapping_add(self.host.send_interval_increment()));
            } else if t.at_max_count >= 20 {
                t.net_state = NetState::BootSlowest;
                t.at_max_count = 0;
            } else {
                t.at_max_count += 1;
                self.change_pace(self.host.max_send_interval());
                self.note_laggers(t);
            }
        } else if t.late_count >= 10 {
            let longer = self.host.send_interval_increment().wrapping_add(self.host.send_interval());
            if longer > self.host.max_send_interval() {
                t.net_state = NetState::BootSlowest;
            } else {
                self.change_pace(longer);
                self.note_laggers(t);
            }
        } else {
            let shorter = self.host.send_interval().wrapping_sub(t.send_interval_decrement);
            if shorter > 350 {
                t.at_max_count = t.at_max_count.saturating_sub(1);
                self.change_pace(shorter);
            }
        }
        t.late_count = 0;
        true
    }

    /// The late tick has come after all.
    fn caught_up(t: &mut Tuning) -> bool {
        t.resend_count = 0;
        t.net_state = NetState::Start;
        t.late_episodes = 0;
        true
    }

    fn resend_the_late_tick(&self, t: &mut Tuning) -> bool {
        if !self.last_tick_is_late() {
            return Self::caught_up(t);
        }
        self.host.mm_resend(self.host.last_ct_message_id());
        t.resend_count = t.resend_count.wrapping_add(1);
        t.net_state = NetState::Resent;
        false
    }

    /// The tick was sent again: it is sent once more every third time, and after ten times its laggers have to go.
    fn wait_for_the_late_tick(&self, t: &mut Tuning) -> bool {
        if !self.last_tick_is_late() {
            return Self::caught_up(t);
        }
        if t.resend_count.is_multiple_of(3) {
            t.lag_warning = true;
            self.host.mm_resend(self.host.last_ct_message_id());
        }
        t.resend_count = t.resend_count.wrapping_add(1);
        if t.resend_count > 10 {
            t.resend_count = 0;
            t.net_state = NetState::BootLaggers;
        }
        let longer = self.host.send_interval_increment().wrapping_add(self.host.send_interval());
        if longer <= self.host.max_send_interval() {
            t.at_max_count = t.at_max_count.wrapping_add(1);
            self.change_pace(self.host.max_send_interval());
        }
        self.note_laggers(t);
        false
    }

    /// Who holds the game up goes, but not in the first late episode of a running game: that one warns.
    fn boot(&self, t: &mut Tuning) {
        let state = std::mem::take(&mut t.net_state);
        let game_state = self.host.game_state();
        if t.late_episodes < 2 && game_state > GameState::Closed {
            t.lag_warning = true;
            return;
        }
        if state == NetState::BootLaggers {
            self.boot_all_laggers(self.host.last_ct_message_id());
            self.set_send_interval(self.host.default_send_interval());
        } else {
            self.boot_the_slowest_responder();
        }
        self.set_send_interval(self.host.default_send_interval());
        t.late_episodes = 0;
    }

    /// `TuneServer`: the network tuned (a late tick forces the next one), the CPU while the game runs, and the
    /// laggers reported (or the report cleared once). Answers false while lagging.
    fn server(&self, t: &mut Tuning) -> bool {
        let mut result = self.slow_network(t);
        if !result {
            self.host.mm_set_force_ct(true);
        }
        if self.host.game_state() == GameState::Running {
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

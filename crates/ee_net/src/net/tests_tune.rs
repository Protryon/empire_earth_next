//! The tuning's golden (`golden_tune.txt`, recorded by tests/net/ne_tune_test over the Rust side, whose world traces
//! equal the original C++ members'): each recorded call is made again on a fresh `Tune` whose host answers from the
//! record; every op must be the next recorded one, and the state after each call the recorded one. Then the
//! conversions' edges.
//!
//! The record was edited where the tuning now asks less: how many clients there are, the last tick's number before each
//! next lagger, the current tick and the lowest answered one before the CPU, who comes after nobody (where the
//! recorder's random answer was a client, it is the first one's answer), and the slowest client twice (the second answer
//! stays; 6 times it was nobody, pushed as slot 255, and is 254 now).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use crate::net::server::GameState;
use crate::net::tune::*;
use ee_base::net_slot::NetSlot;

const GOLDEN: &str = include_str!("golden_tune.txt");

/// The record's number for a message's, 0xffffffff for none, and its slot, 0xff for none.
fn recorded(number: Option<u32>) -> u32 {
    number.unwrap_or(u32::MAX)
}
fn slot(answer: i64) -> Option<NetSlot> {
    NetSlot::from_wire(answer as u8)
}

struct Replay {
    lines: RefCell<VecDeque<String>>,
}

impl Replay {
    fn pop(&self) -> String {
        self.lines.borrow_mut().pop_front().expect("the record ended")
    }
    fn op(&self, args: String) -> i64 {
        let line = self.pop();
        assert_eq!(line, format!("op {args}"), "the record's op against the Rust's");
        let answer = self.pop();
        answer.strip_prefix("= ").unwrap_or_else(|| panic!("`{answer}` for an answer")).parse().unwrap()
    }
    /// A field of the server, by its number in the record.
    fn field(&self, number: u32) -> u32 {
        self.op(format!("0 {number}")) as u32
    }
}

impl TuneHost for Replay {
    fn send_interval(&self) -> u32 {
        self.field(0)
    }
    fn send_interval_increment(&self) -> u32 {
        self.field(1)
    }
    fn max_send_interval(&self) -> u32 {
        self.field(2)
    }
    fn default_send_interval(&self) -> u32 {
        self.field(7)
    }
    fn pts_per_second(&self) -> u8 {
        self.field(3) as u8
    }
    fn max_pts_per_second(&self) -> u32 {
        self.field(4)
    }
    fn min_pts_per_second(&self) -> u32 {
        self.field(5)
    }
    fn set_send_interval(&self, value: u32) {
        self.op(format!("1 0 {value}"));
    }
    fn set_pts_per_second(&self, value: u8) {
        self.op(format!("1 3 {value}"));
    }
    fn set_pts_per_ct(&self, value: u8) {
        self.op(format!("1 12 {value}"));
    }
    fn cost_factor(&self) -> f32 {
        f32::from_bits(self.field(6))
    }
    fn game_state(&self) -> GameState {
        match self.field(9) as u8 {
            0 => GameState::Open,
            1 => GameState::Closed,
            2 => GameState::Loading,
            3 => GameState::Running,
            _ => GameState::Paused,
        }
    }
    fn is_multiplayer(&self) -> bool {
        self.field(10) != 0
    }
    fn signal(&self, which: TuneEvent) {
        self.op(format!("2 {}", which as u32));
    }
    fn last_ct_message_id(&self) -> Option<u32> {
        Some(self.op("0 8".into()) as u32).filter(|&number| number != u32::MAX)
    }
    fn mm_outstanding(&self, number: Option<u32>) -> u8 {
        self.op(format!("3 {}", recorded(number))) as u8
    }
    fn mm_highest_response_time(&self) -> u32 {
        self.op("4".into()) as u32
    }
    fn mm_highest_cpu(&self) -> u16 {
        self.op("5".into()) as u16
    }
    fn mm_resend(&self, number: Option<u32>) {
        self.op(format!("7 {}", recorded(number)));
    }
    fn mm_who(&self, number: Option<u32>) -> Option<NetSlot> {
        slot(self.op(format!("8 {}", recorded(number))))
    }
    fn mm_who_next(&self, previous: NetSlot, number: Option<u32>) -> Option<NetSlot> {
        slot(self.op(format!("9 {} {}", previous.raw(), recorded(number))))
    }
    fn mm_slowest_responder(&self) -> Option<NetSlot> {
        slot(self.op("11".into()))
    }
    fn mm_slowest_client_cpu(&self) -> Option<NetSlot> {
        slot(self.op("12".into()))
    }
    fn mm_set_force_ct(&self, on: bool) {
        self.op(format!("13 {}", on as u32));
    }
    fn unregister_slot(&self, slot: NetSlot) {
        self.op(format!("14 {}", slot.raw()));
    }
    fn before_removing_players(&self) {
        self.op("15".into());
    }
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
        self.op(format!("16 {} {} {}", slot.raw(), was_booted as u32, game_is_exiting as u32));
    }
    fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
        let hex: String =
            if slots.is_empty() { "-".into() } else { slots.iter().map(|b| format!("{:02x}", b.raw())).collect() };
        self.op(format!("17 {hex} {}", warning as u32));
    }
    fn remove_player_input(&self, slot: NetSlot) {
        self.op(format!("18 {}", slot.raw()));
    }
}

fn replay(lines: Vec<String>) {
    let mut lines: VecDeque<String> = lines.into();
    let first = lines.pop_front().unwrap();
    let decrement = first.strip_prefix("new ").expect("the record starts with the constructor").parse().unwrap();
    let t = Tune::new(Replay { lines: RefCell::new(lines) }, decrement);
    loop {
        let Some(line) = t.host.lines.borrow_mut().pop_front() else { break };
        if let Some(state) = line.strip_prefix("state ") {
            let s = t.tuning();
            let have = format!("{} {} {}", s.net_state as u32, s.send_interval_decrement, s.laggers.len());
            assert_eq!(have, state, "the tuning's state");
            continue;
        }
        let call = line.strip_prefix("call ").unwrap_or_else(|| panic!("`{line}` between calls"));
        let w: Vec<&str> = call.split(' ').collect();
        let r: i64 = match w[0] {
            "0" => t.tune_server() as i64,
            "1" => t.tune_for_slow_network() as i64,
            "2" => t.tune_for_slow_cpu() as i64,
            "3" => {
                t.boot_all_laggers(Some(w[1].parse().unwrap()));
                0
            }
            "4" => {
                t.boot_the_slowest_responder();
                0
            }
            "5" => {
                t.boot_the_slowest_client_cpu();
                0
            }
            _ => NetSlot::to_wire(t.slowest_client_cpu()).into(),
        };
        let ret = t.host.pop();
        assert_eq!(ret, format!("ret {r}"), "the call's answer");
    }
}

#[test]
fn the_tune_golden_replays() {
    let mut seqs: Vec<Vec<String>> = Vec::new();
    for line in GOLDEN.lines() {
        if line.starts_with("seq ") {
            seqs.push(Vec::new());
        } else {
            seqs.last_mut().unwrap().push(line.to_string());
        }
    }
    assert!(seqs.len() >= 40);
    for s in seqs {
        replay(s);
    }
}

#[test]
fn the_conversions_are_x86_64s() {
    // a float to unsigned char: 32-bit truncation, the low byte (out of range: 0x80000000's, 0)
    assert_eq!(f32_to_u8(39.9), 39);
    assert_eq!(f32_to_u8(300.5), 300u32 as u8);
    assert_eq!(f32_to_u8(1.0e10), 0);
    assert_eq!(f32_to_u8(f32::INFINITY), 0);
    assert_eq!(f32_to_u8(f32::NAN), 0);
    // a float to unsigned long: 64-bit truncation, the low 32 bits
    assert_eq!(f32_to_u32(13.99), 13);
    assert_eq!(f32_to_u32(4294967296.0 + 4096.0), 4096);
    assert_eq!(f32_to_u32(1.0e30), 0);
    // a server that has not sent: 40 PTs a second over a 0xffffffff interval (then 0xfe PTs per CT)
    let x = 40.0f32 / (1000.0f32 / 4294967295u32 as f32);
    assert_eq!(f32_to_u32(x), x as u32);
    assert!(f32_to_u32(x) >= 0xff);
}

/// A server with the game's defaults (125 and 15 PTs a second at most and least, a 30 percent tuning threshold: the
/// cost factor 100 / 30, a 350 ms send interval) and one client whose average physics tick is `cpu` ms.
struct Pace {
    cpu: u16,
    send_interval: Cell<u32>,
    pts_per_second: Cell<u8>,
    pts_per_ct: Cell<u8>,
    /// The lowest and the highest rate, in physics ticks a second.
    rates: (u32, u32),
}

impl Pace {
    fn new(cpu: u16) -> Self {
        Pace {
            cpu,
            send_interval: Cell::new(350),
            pts_per_second: Cell::new(0),
            pts_per_ct: Cell::new(0),
            rates: (15, 125),
        }
    }
}

impl TuneHost for Pace {
    fn send_interval(&self) -> u32 {
        self.send_interval.get()
    }
    fn set_send_interval(&self, interval: u32) {
        self.send_interval.set(interval);
    }
    fn send_interval_increment(&self) -> u32 {
        0
    }
    fn max_send_interval(&self) -> u32 {
        0
    }
    fn default_send_interval(&self) -> u32 {
        0
    }
    fn pts_per_second(&self) -> u8 {
        self.pts_per_second.get()
    }
    fn set_pts_per_second(&self, pts: u8) {
        self.pts_per_second.set(pts);
    }
    fn max_pts_per_second(&self) -> u32 {
        self.rates.1
    }
    fn min_pts_per_second(&self) -> u32 {
        self.rates.0
    }
    fn set_pts_per_ct(&self, pts: u8) {
        self.pts_per_ct.set(pts);
    }
    fn cost_factor(&self) -> f32 {
        100.0f32 / 30.0
    }
    fn game_state(&self) -> GameState {
        GameState::Open
    }
    fn is_multiplayer(&self) -> bool {
        false
    }
    fn signal(&self, _: TuneEvent) {}
    fn last_ct_message_id(&self) -> Option<u32> {
        None
    }
    fn mm_outstanding(&self, _: Option<u32>) -> u8 {
        0
    }
    fn mm_highest_response_time(&self) -> u32 {
        0
    }
    fn mm_highest_cpu(&self) -> u16 {
        self.cpu
    }
    fn mm_resend(&self, _: Option<u32>) {}
    fn mm_who(&self, _: Option<u32>) -> Option<NetSlot> {
        None
    }
    fn mm_who_next(&self, _: NetSlot, _: Option<u32>) -> Option<NetSlot> {
        None
    }
    fn mm_slowest_responder(&self) -> Option<NetSlot> {
        None
    }
    fn mm_slowest_client_cpu(&self) -> Option<NetSlot> {
        None
    }
    fn mm_set_force_ct(&self, _: bool) {}
    fn unregister_slot(&self, _: NetSlot) {}
    fn before_removing_players(&self) {}
    fn boot_player(&self, _: NetSlot, _: bool, _: bool) {}
    fn report_laggers(&self, _: &[NetSlot], _: bool) {}
    fn remove_player_input(&self, _: NetSlot) {}
}

/// The PTs a second and a communications tick the CPU tuning sets for an average physics tick of `cpu` ms.
fn paced(cpu: u16) -> (u8, u8) {
    let t = Tune::new(Pace::new(cpu), 10);
    assert!(t.tune_for_slow_cpu());
    (t.host.pts_per_second.get(), t.host.pts_per_ct.get())
}

#[test]
fn the_pt_rate_steps_up_when_the_physics_tick_reaches_two_ms() {
    // 1000 / (ms * 3.33) narrowed to a byte as the original did: 1 ms is 300, whose low byte is 44; 2 ms is 150, past
    // the maximum. So a physics tick that slows from under 2 ms on average to 2 ms almost triples the PT rate, and
    // the local server runs that much further ahead of a halted simulation (the fixture's iced exercise checks the
    // lead: fixture_game.py ICED_MAX_LEAD; Wave 5's media table scan, 8a38841b3, made exactly this step).
    assert_eq!(paced(0), (44, 15), "an average under 1 ms counts as 1");
    assert_eq!(paced(1), (44, 15));
    assert_eq!(paced(2), (125, 43));
    assert_eq!(paced(3), (100, 35));
    assert_eq!(paced(10), (30, 10));
    assert_eq!(paced(25), (15, 5), "the minimum");
}

/// With one fixed rate (here 40 PTs a second, 25 ms each) a client is slow only when it cannot compute that rate.
/// The share of the tick that the cost factor allows (30 %, 7.5 ms) made the lag icon blink while the game kept up.
#[test]
fn a_fixed_pt_rate_reports_only_a_client_that_cannot_keep_it() {
    let slow_after = |cpu, min, max| {
        let t = Tune::new(Pace { rates: (min, max), ..Pace::new(cpu) }, 10);
        for _ in 0..4 {
            assert!(t.tune_for_slow_cpu());
        }
        assert_eq!(u32::from(t.host.pts_per_second()), min);
        t.tuning().slow_cpu_count
    };
    assert_eq!(slow_after(8, 40, 40), 0);
    assert_eq!(slow_after(25, 40, 40), 0);
    assert_eq!(slow_after(26, 40, 40), 8);
    assert_eq!(slow_after(8, 40, 125), 8, "a rate that can change is tuned as before");
}

//! Run with `cargo run -p ee_sim --example standalone_physics`.
//!
//! A small in-memory scenario exercises live unit updates, technology costs,
//! timers, wind, and ordered effects. Income and fire are scripted inputs.
//! The fixture saves the production clock plus its own scenario state. This
//! covers the shared phases only. Full matches require more gameplay systems.
#[path = "support/physics.rs"]
mod physics;

use ee_sim::units::physics_tick::CivNotice;
use physics::{Archive, Driver, Event, Frame};

/// A portable trace summary. Compare the complete selected fields separately
/// so a collision never masks a mismatch. Hash neither addresses nor padding.
struct Trace(u64);

impl Trace {
    fn word(&mut self, word: u32) {
        for byte in word.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }

    fn append(&mut self, frame: &Frame) {
        for word in Archive::clock(frame).words {
            self.word(word);
        }
        self.word(frame.civ.blink.into());
        self.word(match frame.civ.notice {
            None => 0,
            Some(CivNotice::Warning) => 1,
            Some(CivNotice::Expired) => 2,
        });
        self.word(frame.resources_due.into());
        self.word(frame.area_due.into());
        self.word(frame.shift_due.into());
        self.word(frame.weather.daylight.map_or(u32::MAX, f32::to_bits));
        self.word(frame.weather.environment_ms.unwrap_or(u32::MAX));
        let wind = &frame.weather.wind;
        for v in [wind.x, wind.y, wind.z, frame.weather.yaw, frame.time_of_day, frame.heal_ms] {
            self.word(v.to_bits());
        }
        self.word(frame.next_environment);
        self.word(frame.stock as u32);
        self.word(frame.order.len() as u32);
        for &id in &frame.order {
            self.word(id);
        }
        for (timer, holders) in frame.timers.into_iter().zip(frame.holders) {
            self.word(timer as u32);
            self.word(holders);
        }
        for (hp, deletable, fire) in frame.passengers {
            self.word(hp as u32);
            self.word(deletable.into());
            self.word(fire);
        }
        self.word(frame.last_effect);
        self.word(frame.events.len() as u32);
        for event in &frame.events {
            match event {
                Event::Ignite(slot, handle) => {
                    self.word(1);
                    self.word(*slot as u32);
                    self.word(handle.0);
                }
                Event::Finish(handle) => {
                    self.word(2);
                    self.word(handle.0);
                }
            }
        }
    }
}

fn compare(tick: u32, expected: &Frame, actual: &Frame) {
    macro_rules! check {
        ($field:ident) => {
            assert_eq!(
                expected.$field,
                actual.$field,
                "tick {tick}, {}, rng {:08x} vs {:08x}",
                stringify!($field),
                expected.seed,
                actual.seed
            );
        };
    }
    check!(seed);
    check!(clock);
    check!(weather);
    check!(civ);
    check!(stock);
    check!(heal_ms);
    check!(order);
    check!(timers);
    check!(holders);
    check!(passengers);
    check!(events);
    assert_eq!(expected, actual, "tick {tick}, phase timers and effect state");
}

fn replay(ticks: u32, checkpoints: &[u32]) -> (u64, usize) {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    let mut reference = Driver::with_ticks(123, ticks);
    let mut replay = Driver::with_ticks(123, ticks);
    let mut unrelated = Driver::with_ticks(456, ticks);
    let (mut uninterrupted, mut restored) = (Trace(OFFSET), Trace(OFFSET));
    let mut events = 0;
    let mut draws = ee_base::random::URandom::new(123);
    let mut stock = 0;
    let mut remaining = physics::DECAY_MS[1].max(i32::try_from(ticks * 1000).unwrap());
    for tick in 1..=ticks {
        // Alternate scheduling. Only the reference delivers outputs to a
        // connected sink. Neither standalone world has a presentation service.
        let (expected, other, actual) = if tick.is_multiple_of(2) {
            let expected = reference.step(true);
            let other = unrelated.step(false);
            (expected, other, replay.step(false))
        } else {
            let actual = replay.step(false);
            let other = unrelated.step(false);
            (reference.step(true), other, actual)
        };
        assert_ne!(other.seed, expected.seed, "tick {tick}, unrelated RNG stream");
        assert_eq!(expected.clock.mNumTicksDone, tick);
        compare(tick, &expected, &actual);
        // Independent draw budget and stock balance. Shared driver regressions
        // can otherwise make both sessions agree on the same wrong result.
        draws.next_in_series(); // tick
        draws.next_in_series(); // wind
        stock += draws.generate_int(10, 20) - if tick.is_multiple_of(2) { 12 } else { 0 };
        assert_eq!(actual.seed, draws.seed, "tick {tick}, RNG draw budget");
        assert_eq!(actual.stock, stock, "tick {tick}, resource balance");
        remaining -= 1000;
        assert_eq!(actual.timers[1], remaining, "tick {tick}, second unit timer");
        uninterrupted.append(&expected);
        restored.append(&actual);
        assert_eq!(uninterrupted.0, restored.0, "tick {tick}, trace bits, rng {:08x}", actual.seed);
        events += actual.events.len();
        if checkpoints.contains(&tick) {
            let saved = replay.checkpoint(&actual);
            drop(replay);
            replay = Driver::restore(saved);
            assert_eq!(replay.store.shared().clock.saved(), actual.clock, "tick {tick}, clock restore");
        }
    }
    assert_eq!(events, 2 * ((ticks / 8 + (ticks - 1) / 8) as usize));
    (restored.0, events)
}

fn main() {
    let checkpoints = [24, 1027, 3072];
    let (trace, events) = replay(4096, &checkpoints);
    println!("standalone physics fixture PASS | 4096 ticks | restores {checkpoints:?} | {events} ordered events | trace {trace:016x}");
}

#[test]
fn off_interval_reload_matches_uninterrupted_replay() {
    assert_eq!(replay(72, &[24, 51]), replay(72, &[]));
}

//! Run with `cargo run -p ee_sim --example standalone_physics`.
//!
//! A small in-memory scenario exercises live unit updates, technology costs,
//! timers, wind, and ordered effects. Reservations, cancellations and initial
//! ignition are scripted. The player ledger and spread tests decide outcomes.
//! The fixture saves the production clock plus its own scenario state. This
//! covers the shared phases only. Full matches require more gameplay systems.
#[path = "support/physics.rs"]
mod physics;

use ee_sim::units::physics_tick::CivNotice;
use ee_sim::units::tick::CollisionCommand;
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
        self.word(frame.checksum);
        self.word(frame.processed);
        self.word(frame.collision.unit());
        self.word(frame.collision.flags());
        self.word(frame.period);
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
        self.word(frame.reservations);
        self.word(frame.purchase.map_or(2, u32::from));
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
    check!(processed);
    check!(collision);
    check!(period);
    check!(checksum);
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

/// Same-tick commands are ordered. The first pair sets the final budget
/// to one. The following cycle wraps the four flags and the last command
/// is counted but ignored by the simulation.
fn inputs(tick: u32) -> &'static [CollisionCommand] {
    match tick % 128 {
        3 => &[
            CollisionCommand { unit: 32, mode: -1 },
            CollisionCommand { unit: 1, mode: -1 },
            CollisionCommand { unit: 0, mode: -1 },
            CollisionCommand { unit: 4, mode: 0 },
        ],
        25 => &[CollisionCommand { unit: -1, mode: -2 }],
        77 => &[CollisionCommand { unit: 8, mode: -1 }],
        93 => &[CollisionCommand { unit: 1, mode: -1 }],
        _ => &[],
    }
}

fn replay(ticks: u32, checkpoints: &[u32]) -> (u64, usize, u32) {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    let mut reference = Driver::with_ticks(123, ticks);
    let mut replay = Driver::with_ticks(123, ticks);
    let mut delayed = Driver::with_ticks(123, ticks);
    let mut inbox = Vec::new();
    let mut unrelated = Driver::with_ticks(456, ticks);
    let (mut uninterrupted, mut restored) = (Trace(OFFSET), Trace(OFFSET));
    let mut events = 0;
    let mut checksum = 0;
    let mut processed = 0;
    let mut draws = ee_base::random::URandom::new(123);
    let mut stock = 24;
    let mut burning = 0;
    let mut remaining = physics::DECAY_MS[1].max(i32::try_from(ticks * 1000).unwrap());
    for tick in 1..=ticks {
        let commands = inputs(tick);
        processed += commands.len() as u32 + u32::from(tick.is_multiple_of(2) || (tick > 1 && tick % 8 == 1));
        // Alternate scheduling. The reference presents each batch at the
        // end of its tick. The restored world never presents any outputs.
        let (expected, other, actual) = if tick.is_multiple_of(2) {
            let expected = reference.step_with_commands(true, commands);
            let other = unrelated.step(false);
            (expected, other, replay.step_with_commands(false, commands))
        } else {
            let actual = replay.step_with_commands(false, commands);
            let other = unrelated.step(false);
            (reference.step_with_commands(true, commands), other, actual)
        };
        assert_ne!(other.seed, expected.seed, "tick {tick}, unrelated RNG stream");
        assert_eq!(expected.clock.mNumTicksDone, tick);
        compare(tick, &expected, &actual);
        let sampled = delayed.step_with_commands(true, commands);
        compare(tick, &expected, &sampled);
        let live = expected.passengers.iter().filter(|(_, _, handle)| *handle != 0).count();
        assert_eq!(reference.present(tick * 1000, expected.events.iter().copied()), live);
        inbox.extend(sampled.events);
        if tick.is_multiple_of(13) || tick == ticks {
            // The delay spans multiple ignition and finish batches. Present
            // them in emission order using a different presentation clock.
            assert_eq!(delayed.present(tick * 17, inbox.drain(..)), live);
        }
        checksum = actual.checksum;
        assert_eq!(actual.processed, processed, "tick {tick}, input count");
        assert_eq!(
            (other.collision.unit(), other.collision.flags(), other.processed),
            // All sessions receive purchases and refunds. Only this one skips collision commands.
            (16, 15, tick / 2 + (tick - 1) / 8),
            "tick {tick}, unrelated settings"
        );
        let expected_period = if actual.collision.unit() == 1 && actual.order.len() == 2 { 2 } else { 1 };
        assert_eq!(actual.period, expected_period, "tick {tick}, collision period");
        if tick % 128 == 3 {
            assert_eq!(actual.collision.unit(), 1, "tick {tick}, ordered budget edits");
        }
        // Independent draw budget and stock balance. Shared driver regressions
        // can otherwise make both sessions agree on the same wrong result.
        draws.next_in_series(); // tick
        draws.next_in_series(); // wind
        let expected_events = match tick % 8 {
            0 => {
                burning = 1 + usize::from(draws.generate() <= 0.75);
                burning
            }
            1 => {
                stock = 24;
                std::mem::take(&mut burning)
            }
            _ => 0,
        };
        assert_eq!(actual.events.len(), expected_events, "tick {tick}, fire spread and cure");
        let purchase = tick.is_multiple_of(2).then_some(stock >= 12);
        if purchase == Some(true) {
            stock -= 12;
        }
        assert_eq!(actual.purchase, purchase, "tick {tick}, reservation approval");
        assert_eq!(actual.reservations, ((24 - stock) / 12) as u32, "tick {tick}, outstanding reservations");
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
            replay.store.inspect(|world| {
                assert_eq!(world.collision_settings, actual.collision, "tick {tick}, collision settings restore");
                assert_eq!(world.collision_period(), actual.period, "tick {tick}, period restore");
            });
        }
    }

    (restored.0, events, checksum)
}

fn main() {
    let checkpoints = [24, 1027, 3072];
    let (trace, events, checksum) = replay(4096, &checkpoints);
    println!("standalone physics fixture PASS | 4096 ticks | restores {checkpoints:?} | {events} ordered events | presentation immediate/delayed/off | lockstep {checksum:08x} | trace {trace:016x}");
}

#[test]
fn off_interval_reload_matches_uninterrupted_replay() {
    assert_eq!(replay(72, &[24, 51]), replay(72, &[]));
}

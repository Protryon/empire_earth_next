//! Run with `cargo run -p ee_sim --example standalone_physics`.
//!
//! A small in-memory scenario exercises live unit updates, technology costs,
//! timers, wind, and ordered effects. Reservations, cancellations and initial
//! ignition are scripted. The player ledger and spread tests decide outcomes.
//! The fixture saves the production clock plus its own scenario state. This
//! covers the shared phases only. Full matches require more gameplay systems.
//! Add `--export-worker-fixtures DIR` to keep the exact child inputs and
//! expected outputs for independent browser replay (tools/wasm).
#[path = "support/climate.rs"]
mod climate;
#[path = "support/handles.rs"]
mod handles;
#[path = "support/match_replay.rs"]
mod match_replay;
#[path = "support/opponent.rs"]
mod opponent;
#[path = "support/physics.rs"]
mod physics;
#[path = "support/process.rs"]
mod process;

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
        frame_words(frame, |word| self.word(word));
    }
}

// Supply the same ordered, address-free fields to the trace and the
// cross-process comparison. The latter compares each word directly.
fn frame_words(frame: &Frame, mut emit: impl FnMut(u32)) {
    for word in Archive::clock(frame).words {
        emit(word);
    }
    emit(frame.checksum);
    emit(frame.processed);
    emit(frame.collision.unit());
    emit(frame.collision.flags());
    emit(frame.period);
    emit(frame.civ.blink.into());
    emit(match frame.civ.notice {
        None => 0,
        Some(CivNotice::Warning) => 1,
        Some(CivNotice::Expired) => 2,
    });
    emit(frame.resources_due.into());
    emit(frame.area_due.into());
    emit(frame.shift_due.into());
    emit(frame.weather.daylight.map_or(u32::MAX, f32::to_bits));
    emit(frame.weather.environment_ms.unwrap_or(u32::MAX));
    let wind = &frame.weather.wind;
    for v in [wind.x, wind.y, wind.z, frame.weather.yaw, frame.time_of_day, frame.heal_ms] {
        emit(v.to_bits());
    }
    emit(frame.next_environment);
    emit(frame.stock as u32);
    emit(frame.reservations);
    emit(frame.purchase.map_or(2, u32::from));
    emit(frame.order.len() as u32);
    for &id in &frame.order {
        emit(id);
    }
    for (timer, holders) in frame.timers.into_iter().zip(frame.holders) {
        emit(timer as u32);
        emit(holders);
    }
    for (hp, deletable, fire) in frame.passengers.into_iter().flatten() {
        emit(hp as u32);
        emit(deletable.into());
        emit(fire);
    }
    emit(frame.last_effect);
    emit(frame.events.len() as u32);
    for event in &frame.events {
        match event {
            Event::Ignite(slot, handle) => {
                emit(1);
                emit(*slot as u32);
                emit(handle.0);
            }
            Event::SeatOut(id) => {
                emit(3);
                emit(id.raw().into());
            }
            Event::LocalPlayerOut => emit(4),
            Event::Preload(post) => {
                emit(5);
                emit(0x40a);
                emit(u32::from(post.player.raw()));
                emit(post.technology.raw() as u32);
            }
            Event::SavedGroup(index) => {
                emit(6);
                emit(*index as u32);
            }
            Event::Finish(handle) => {
                emit(2);
                emit(handle.0);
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
        assert_eq!(expected.clock.num_ticks_done, tick);
        compare(tick, &expected, &actual);
        let sampled = delayed.step_with_commands(true, commands);
        compare(tick, &expected, &sampled);
        let live = expected.passengers.iter().flatten().filter(|(_, _, handle)| *handle != 0).count();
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
            assert_eq!(replay.store.inspect(|world| world.saved_physics()), actual.clock, "tick {tick}, clock restore");
            replay.store.inspect(|world| {
                assert_eq!(world.collision_settings, actual.collision, "tick {tick}, collision settings restore");
                assert_eq!(world.collision_period(), actual.period, "tick {tick}, period restore");
            });
        }
    }

    (restored.0, events, checksum)
}

fn main() -> std::io::Result<()> {
    #[cfg(target_os = "emscripten")]
    {
        // Match scripts read game text. Use the data mounted by the worker,
        // since the standalone catalog normally points at the build checkout.
        ee_base::plat_core::sim::set_driver_paths("/", "/config.yaml");
        ee_base::util::strings::initialize_language().map_err(std::io::Error::other)?;
    }
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    if action.as_deref() == Some(std::ffi::OsStr::new("--resume-fixture")) {
        if cfg!(target_os = "emscripten") {
            // Each worker has its own Emscripten in-memory filesystem.
            return process::run(std::fs::File::open("/request.bin")?, std::fs::File::create("/actual.bin")?);
        }
        return process::resume();
    }
    let export = if action.as_deref() == Some(std::ffi::OsStr::new("--export-worker-fixtures")) {
        let path = std::path::PathBuf::from(args.next().expect("expected a directory"));
        std::fs::create_dir_all(&path)?;
        Some(path)
    } else {
        None
    };
    handles::verify();
    if cfg!(target_os = "emscripten") {
        println!("handles PASS | kind, catalog, stale unit and tile");
    }
    let checkpoints = [24, 1027, 3072];
    let (trace, events, checksum) = replay(4096, &checkpoints);
    if cfg!(target_os = "emscripten") {
        println!("physics PASS | {events} ordered events | lockstep {checksum:08x} | trace {trace:016x}");
        match_replay::verify_server(match_replay::END)?;
        println!("server PASS | 4096 ticks");
        return Ok(());
    }
    process::verify(4096, &checkpoints, false, export.as_deref())?;
    process::verify(match_replay::END, &[8, 12, 24, 1027, 3072], true, export.as_deref())?;
    match_replay::verify_server(match_replay::END)?;
    println!("standalone server PASS | 4096 ticks | ordered batches only | complete match bytes every tick");
    println!(
        "standalone scenario PASS | 4096 ticks | two seats | AI | weather | delayed effects | fresh process to victory"
    );
    println!("standalone physics fixture PASS | 4096 ticks | restores {checkpoints:?} | {events} ordered events | presentation immediate/delayed/off | lockstep {checksum:08x} | trace {trace:016x} | fresh process PASS");
    Ok(())
}

#[test]
fn off_interval_reload_matches_uninterrupted_replay() {
    assert_eq!(replay(72, &[24, 51]), replay(72, &[]));
}

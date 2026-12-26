//! Cross-process proof for the fixed physics fixture. Only the saved words
//! and ordered inputs cross stdin. The reference stays in the
//! parent. A fresh child never receives expected frames or the starting seed.
use super::{frame_words, inputs, match_replay, Archive, CollisionCommand, Driver};
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

const HEADER: &[u8; 8] = b"EEPHYS\0\x0e";
const MAX_TICKS: u32 = 4096;

fn read_word(source: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    source.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid physics fixture stream")
}

/// Keep all fixture words and the optional match together, including when
/// a child becomes the source for the next restoration.
fn checkpoint(driver: &Driver, frame: &super::Frame, state: Option<&match_replay::Match>) -> io::Result<Vec<u8>> {
    let (archive, scenario) = if let Some(state) = state {
        (Archive { words: [frame.reservations].into(), seed: 0 }, match_replay::save(driver, state)?)
    } else {
        (driver.checkpoint(frame), Vec::new())
    };
    let mut bytes = Vec::new();
    bytes.extend((archive.words.len() as u32).to_le_bytes());
    for word in archive.words {
        bytes.extend(word.to_le_bytes());
    }
    bytes.extend((scenario.len() as u32).to_le_bytes());
    bytes.extend(scenario);
    Ok(bytes)
}

fn encode(snapshot: &[u8], start: u32, end: u32, scenario: bool) -> Vec<u8> {
    let mut bytes = HEADER.to_vec();
    bytes.extend(start.to_le_bytes());
    bytes.extend(end.to_le_bytes());
    bytes.extend(snapshot);
    for tick in start + 1..=end {
        let commands = inputs(tick);
        if scenario {
            let batch = super::physics::checkpoint_batch(tick, commands, None, None);
            bytes.extend((batch.len() as u32).to_le_bytes());
            bytes.extend(batch);
            continue;
        }
        bytes.extend((commands.len() as u32).to_le_bytes());
        for command in commands {
            bytes.extend(command.unit.to_le_bytes());
            bytes.extend(command.mode.to_le_bytes());
        }
    }
    bytes
}

pub(super) fn run(mut source: impl Read, mut output: impl Write) -> io::Result<()> {
    let mut header = [0; 8];
    source.read_exact(&mut header)?;
    let start = read_word(&mut source)?;
    let end = read_word(&mut source)?;
    let length = read_word(&mut source)?;
    if &header != HEADER || start == 0 || start >= end || end > MAX_TICKS || !(1..=512).contains(&length) {
        return Err(invalid());
    }
    let words = (0..length).map(|_| read_word(&mut source)).collect::<io::Result<_>>()?;
    let size = read_word(&mut source)? as usize;
    if size > 1 << 20 {
        return Err(invalid());
    }
    let mut snapshot = vec![0; size];
    source.read_exact(&mut snapshot)?;
    let archive = Archive { words, seed: 0 };
    let (mut driver, mut round) = if snapshot.is_empty() {
        (Driver::restore(archive), None)
    } else {
        let mut state =
            ee_sim::units::tick_driver::offline::MatchArchive::decode(&snapshot).map_err(io::Error::other)?;
        // Only the script's outstanding refund count lives outside the match.
        if length != 1 || state.units.as_ref().is_none_or(|units| units.player().is_some()) {
            return Err(invalid());
        }
        // Install every target identity before restoring live casts and shots.
        let driver = Driver::match_driver(0, 0, Some(&mut state)).map_err(io::Error::other)?;
        let weather = (super::climate::MANAGER, ee_sim::app::storm::StormSchedule::default().max_storms);
        let (driver, round) = match_replay::resume(driver, state, archive.words[0], weather)?;
        (driver, Some(round))
    };
    if driver.store.inspect(|world| world.saved_physics()).num_ticks_done != start {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    let mut commands = Vec::new();
    for tick in start + 1..=end {
        let count = read_word(&mut source)? as usize;
        let mut payload = Vec::new();
        commands.clear();
        let restored = if round.is_some() {
            if count > 1 << 16 {
                return Err(invalid());
            }
            payload.resize(count, 0);
            source.read_exact(&mut payload)?;
            Some(ee_sim::units::tick_driver::offline::RestoredBatch::restore(&payload).map_err(|_| invalid())?)
        } else {
            if count > 256 {
                return Err(invalid());
            }
            for _ in 0..count {
                commands.push(CollisionCommand {
                    unit: read_word(&mut source)? as i32,
                    mode: read_word(&mut source)? as i32,
                });
            }
            None
        };
        let frame = driver.step_round(false, &commands, round.as_mut().map(match_replay::Match::inputs), restored);
        bytes.clear();
        frame_words(&frame, |word| bytes.extend(word.to_le_bytes()));
        if let Some(r) = &round {
            match_replay::observe(&driver, r, |_, word| bytes.extend(word.to_le_bytes()));
        }
        output.write_all(&bytes)?;
        if tick == end {
            output.write_all(&checkpoint(&driver, &frame, round.as_ref())?)?;
        }
    }
    if source.read(&mut [0])? != 0 {
        return Err(invalid());
    }
    output.flush()
}

pub(super) fn resume() -> io::Result<()> {
    // Buffer the response until the parent has finished writing. Even a
    // small replay can exceed the platform's anonymous pipe capacity.
    let mut output = Vec::new();
    run(io::stdin().lock(), &mut output)?;
    io::stdout().lock().write_all(&output)
}

pub(super) fn verify(
    ticks: u32,
    checkpoints: &[u32],
    scenario: bool,
    export: Option<&std::path::Path>,
) -> io::Result<()> {
    let mut reference = if scenario {
        Driver::match_driver(123, ticks, None).map_err(io::Error::other)?
    } else {
        Driver::with_ticks(123, ticks)
    };
    let mut round = if scenario { Some(match_replay::setup(&reference)?) } else { None };
    let mut stream;
    let mut remaining: &[u8] = &[];
    for tick in 1..=ticks {
        let frame = reference.step_round(false, inputs(tick), round.as_mut().map(match_replay::Match::inputs), None);
        if let Some(state) = &round {
            match_replay::check_tick(&reference, tick, state);
        }
        if tick > checkpoints[0] {
            let mut index = 0;
            let mut check = |phase, word| {
                let got = read_word(&mut remaining)
                    .unwrap_or_else(|_| panic!("missing restored {phase} at tick {tick}, word {index}"));
                assert_eq!(got, word, "fresh process tick {tick}, {phase} word {index}, seed {:08x}", frame.seed);
                index += 1;
            };
            frame_words(&frame, |word| check("physics", word));
            if let Some(r) = &round {
                match_replay::observe(&reference, r, check);
            }
        }
        let index = checkpoints.iter().position(|&point| point == tick);
        if index.is_some() || tick == ticks {
            let expected = checkpoint(&reference, &frame, round.as_ref())?;
            let snapshot = if index == Some(0) {
                assert!(remaining.is_empty());
                expected.as_slice()
            } else {
                assert_eq!(remaining.len(), expected.len(), "checkpoint length at tick {tick}");
                if let Some(at) = remaining.iter().zip(&expected).position(|(a, b)| a != b) {
                    panic!(
                        "checkpoint tick {tick}, seed {:08x}, byte {at}, restored {} != reference {}",
                        frame.seed, remaining[at], expected[at]
                    );
                }
                std::mem::take(&mut remaining)
            };
            let Some(index) = index else { break };
            let end = checkpoints.get(index + 1).copied().unwrap_or(ticks);
            let request = encode(snapshot, tick, end, scenario);
            let mut child = Command::new(std::env::current_exe()?)
                .arg("--resume-fixture")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            child.stdin.take().unwrap().write_all(&request)?;
            let result = child.wait_with_output()?;
            assert!(result.status.success(), "restore at tick {tick} exited {}", result.status);
            stream = result.stdout;
            if let Some(dir) = export {
                let name = if scenario { "scenario" } else { "physics" };
                std::fs::write(dir.join(format!("{name}-{tick}-{end}.request")), &request)?;
                std::fs::write(dir.join(format!("{name}-{tick}-{end}.expected")), &stream)?;
            }
            remaining = &stream;
        }
    }
    assert!(remaining.is_empty(), "unexpected extra restored frames");
    Ok(())
}

#[test]
fn truncated_input_and_unknown_version_are_rejected() {
    let mut driver = Driver::new(51);
    let frame = driver.step(false);
    let mut bytes = encode(&checkpoint(&driver, &frame, None).unwrap(), 1, 3, false);
    assert!(run(&bytes[..bytes.len() - 1], io::sink()).is_err());
    bytes[7] += 1;
    assert!(run(bytes.as_slice(), io::sink()).is_err());
}

#[test]
fn fresh_rosters_resume_at_the_tick_nine_reactivation() {
    let mut reference = Driver::match_driver(123, match_replay::END, None).unwrap();
    let mut state = match_replay::setup(&reference).unwrap();
    for tick in 1..8 {
        reference.step_round(false, inputs(tick), Some(state.inputs()), None);
    }
    let frame = reference.step_round(false, inputs(8), Some(state.inputs()), None);
    let snapshot = checkpoint(&reference, &frame, Some(&state)).unwrap();
    let request = encode(&snapshot, 8, 40, true);
    let mut actual = Vec::new();
    run(request.as_slice(), &mut actual).unwrap();

    let mut expected = Vec::new();
    for tick in 9..=40 {
        let frame = reference.step_round(false, inputs(tick), Some(state.inputs()), None);
        match_replay::check_tick(&reference, tick, &state);
        frame_words(&frame, |word| expected.extend(word.to_le_bytes()));
        match_replay::observe(&reference, &state, |_, word| expected.extend(word.to_le_bytes()));
        if tick == 40 {
            expected.extend(checkpoint(&reference, &frame, Some(&state)).unwrap());
        }
    }
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.iter().zip(&expected).position(|(a, b)| a != b), None);
}

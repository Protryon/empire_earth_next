//! Cross-process proof for the fixed physics fixture. Only the saved words
//! and ordered inputs cross stdin. The reference stays in the
//! parent. A fresh child never receives expected frames or the starting seed.
use super::{frame_words, inputs, match_replay, Archive, CollisionCommand, Driver};
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

const HEADER: &[u8; 8] = b"EEPHYS\0\x08";
const MAX_TICKS: u32 = 4096;

fn read_word(source: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    source.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid physics fixture stream")
}

fn encode(archive: Archive, start: u32, end: u32, scenario: &[u8]) -> Vec<u8> {
    let mut bytes = HEADER.to_vec();
    for value in [start, end, archive.words.len() as u32].into_iter().chain(archive.words) {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend((scenario.len() as u32).to_le_bytes());
    bytes.extend(scenario);
    for tick in start + 1..=end {
        let commands = inputs(tick);
        if !scenario.is_empty() {
            let batch = super::physics::checkpoint_batch(tick, commands);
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

fn run(mut source: impl Read, mut output: impl Write) -> io::Result<()> {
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
        let (length, rest) = snapshot.split_first_chunk::<4>().ok_or_else(invalid)?;
        let (roster, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(invalid)?;
        let roster = ee_sim::units::tick_driver::offline::Roster::decode(roster).map_err(io::Error::other)?;
        let (length, rest) = rest.split_first_chunk::<4>().ok_or_else(invalid)?;
        let (units, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(invalid)?;
        let units = ee_sim::units::tick_driver::offline::UnitArchive::decode(units).map_err(io::Error::other)?;
        if units.player() != ee_sim::ids::PlayerId::new(2) {
            return Err(invalid());
        }
        let (length, rest) = rest.split_first_chunk::<4>().ok_or_else(invalid)?;
        let (turn, state) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(invalid)?;
        let driver = Driver::new(1);
        driver.store.shared().clock.retire();
        driver
            .store
            .update(|world| roster.install_with_human(world, ee_sim::ids::PlayerId::new(1).unwrap()))
            .map_err(io::Error::other)?;
        // Install every target identity before restoring live casts and shots.
        driver
            .store
            .update(|world| {
                super::opponent::install_unit(world);
                units.restore(world)
            })
            .map_err(io::Error::other)?;
        driver.store.update(super::climate::install_map);
        super::climate::install_terrain(&driver.store);
        let weather = (super::climate::MANAGER, ee_sim::app::storm::StormSchedule::default().max_storms);
        let server = ee_sim::units::tick_driver::offline::Server::restore_turn(&driver.store, turn, Some(weather))
            .map_err(io::Error::other)?;
        let driver = driver.restore_state(archive);
        let round = match_replay::setup(&driver, Some((state, server)))?;
        (driver, Some(round))
    };
    if driver.store.shared().clock.saved().mNumTicksDone != start {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    let mut commands = Vec::new();
    for _ in start + 1..=end {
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

pub(super) fn verify(ticks: u32, checkpoints: &[u32], scenario: bool) -> io::Result<()> {
    let mut reference = Driver::with_ticks(123, ticks);
    let mut round = if scenario { Some(match_replay::setup(&reference, None)?) } else { None };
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
        if let Some(index) = checkpoints.iter().position(|&point| point == tick) {
            assert!(remaining.is_empty(), "trailing frame data at tick {tick}");
            let end = checkpoints.get(index + 1).copied().unwrap_or(ticks);
            let mut snapshot = Vec::new();
            let archive = if let Some(state) = &round {
                snapshot = match_replay::save(&reference, state)?;
                reference.checkpoint_state(&frame, Archive { words: Default::default(), seed: 0 })
            } else {
                reference.checkpoint(&frame)
            };
            let request = encode(archive, tick, end, &snapshot);
            let mut child = Command::new(std::env::current_exe()?)
                .arg("--resume-fixture")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            child.stdin.take().unwrap().write_all(&request)?;
            let result = child.wait_with_output()?;
            assert!(result.status.success(), "restore at tick {tick} exited {}", result.status);
            stream = result.stdout;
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
    let mut bytes = encode(driver.checkpoint(&frame), 1, 3, &[]);
    assert!(run(&bytes[..bytes.len() - 1], io::sink()).is_err());
    bytes[7] += 1;
    assert!(run(bytes.as_slice(), io::sink()).is_err());
}

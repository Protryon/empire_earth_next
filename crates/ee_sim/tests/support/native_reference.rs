//! Match a current save to its continued EE-SIM run. The trace has one
//! row per advancing communications tick and omits the actual packets.
use ee_sim::{
    netmsg::batch::TickHeader,
    units::{physics_save::EeUnitsPhysicsSaved, tick_driver::offline::InputTape, world_save::NativeSample},
};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Eq)]
pub struct Expected {
    pub ct: u32,
    pub processed: u32,
    pub loaded: NativeSample,
    pub resumed: NativeSample,
    pub header: TickHeader,
    pub ticks_per_second: u32,
}

fn save_seed(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?.strip_prefix("save-")?.strip_suffix(".ees")?;
    let (seed, seconds) = name.split_once('-')?;
    seed.parse::<u32>().ok()?;
    seconds.parse::<u32>().ok()?;
    Some(seed)
}

fn sidecar(path: &Path) -> Option<PathBuf> {
    Some(path.with_file_name(format!("ct-{}.txt", save_seed(path)?)))
}

/// The tape is optional for legacy traces with no new inputs. A malformed
/// or unreadable recording must not fall back to inferred empty batches.
pub fn tape(path: &Path) -> Option<Vec<u8>> {
    let seed = save_seed(path)?;
    let file = path.with_file_name(format!("inputs-{seed}.eeib"));
    match std::fs::read(&file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => panic!("{}: {e}", file.display()),
    }
}

/// Validate the whole recording and start at this archive's exact save marker.
/// Only a missing optional tape permits inferred empty batches.
pub fn open_tape(bytes: Option<&[u8]>, pt: u32, required: bool) -> Result<Option<InputTape<'_>>, &'static str> {
    match bytes {
        Some(data) => InputTape::at_save(data, pt).map(Some),
        None if required => Err("missing required input tape"),
        None => Ok(None),
    }
}

/// Other save names and missing sidecars are valid for setup-only tests.
/// When a continued trace exists, never silently skip an unmatched save.
pub fn continued(
    path: &Path,
    saved: &EeUnitsPhysicsSaved,
    speed: f32,
    count: Option<usize>,
    recorded: bool,
) -> Result<Option<Vec<Expected>>, String> {
    let Some(log) = sidecar(path) else { return Ok(None) };
    let text = match std::fs::read_to_string(&log) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", log.display())),
    };
    let batches =
        expected(&text, saved, speed, count, recorded).map_err(|error| format!("{}: {error}", log.display()))?;
    if count.is_none() {
        let seed = save_seed(path).ok_or("invalid save name")?;
        let report = path.with_file_name(format!("report-{seed}.json"));
        let bytes = std::fs::read(&report).map_err(|error| format!("{}: {error}", report.display()))?;
        let result: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", report.display()))?;
        if !matches_end(&result, seed, &batches.last().ok_or("empty native continuation")?.resumed) {
            return Err(format!("{}: continued trace does not reach the reported end", report.display()));
        }
    }
    Ok(Some(batches))
}

fn matches_end(report: &serde_json::Value, seed: &str, last: &NativeSample) -> bool {
    report["setup"]["seed"].as_u64().is_some_and(|n| Some(n) == seed.parse().ok())
        && report["exit_code"] == 0
        && report["pt"] == last.completed
        && report["game_ms"] == last.ms
}

#[derive(Clone, Copy)]
struct Row {
    ct: u32,
    pt: u32,
    tick: u32,
    ms: i32,
    rng: u32,
    oos: u32,
    units: (u32, u32),
    ai: u32,
    inputs: u32,
}

impl Row {
    fn sample(self, base: u32) -> NativeSample {
        NativeSample {
            tick: self.tick,
            completed: self.pt,
            ms: self.ms,
            rng: self.rng,
            // Load resets the processed input count. Subtract the original
            // count at both boundaries, as in tools/sim_oracle.py.
            oos: self.oos.wrapping_sub(base),
            units: self.units,
            ai: self.ai,
        }
    }
}

fn row(line: &str) -> Option<Row> {
    let mut words = line.split_whitespace();
    let ct = match words.next()? {
        "CT" => words.next()?.parse().ok()?,
        // A trace produced by reloading a save starts at this boundary.
        "LOADED" => 0,
        _ => return None,
    };
    let mut field = |name: &str| words.next()?.strip_prefix(name);
    let hex = |value: &str| u32::from_str_radix(value, 16).ok();
    let pt = field("pt=")?.parse().ok()?;
    let tick = field("tick=")?.parse().ok()?;
    let ms = field("ms=")?.parse().ok()?;
    let rng = hex(field("rng=")?)?;
    let oos = hex(field("oos=")?)?;
    let (count, sum) = field("units=")?.split_once('/')?;
    let units = (count.parse().ok()?, hex(sum)?);
    let ai = hex(field("ai=")?)?;
    let inputs = field("inputs=")?.parse().ok()?;
    Some(Row { ct, pt, tick, ms, rng, oos, units, ai, inputs })
}

fn expected(
    text: &str,
    saved: &EeUnitsPhysicsSaved,
    speed: f32,
    count: Option<usize>,
    recorded: bool,
) -> Result<Vec<Expected>, &'static str> {
    if saved.ticks_to_process != 0 || saved.num_ticks_done != saved.current_tick {
        return Err("save has outstanding physics ticks");
    }
    let mut rows = text.lines().filter(|line| !line.trim().is_empty()).enumerate().map(|(i, line)| {
        if i != 0 && line.trim_start().starts_with("LOADED") {
            None
        } else {
            row(line)
        }
    });
    let mut at = rows
        .find(|row| row.as_ref().is_none_or(|r| r.pt >= saved.num_ticks_done))
        .flatten()
        .ok_or("missing or malformed saved CT")?;
    if (at.pt, at.tick, at.ms) != (saved.num_ticks_done, saved.current_tick, saved.game_time) {
        return Err("continued trace does not match save time");
    }
    let count = count.unwrap_or_else(|| rows.clone().count());
    if count == 0 {
        return Err("empty native continuation");
    }
    let base = at.inputs;
    let mut batches = Vec::new();
    for _ in 0..count {
        let next = rows.next().flatten().ok_or("missing or malformed next CT")?;
        if at.ct.checked_add(1) != Some(next.ct) || next.pt != next.tick || next.ms <= at.ms {
            return Err("nonconsecutive continued trace");
        }
        if !recorded && next.inputs != at.inputs {
            return Err("continued CT needs a packet tape");
        }
        let ticks = next
            .pt
            .checked_sub(at.pt)
            .and_then(|n| u8::try_from(n).ok())
            .filter(|&n| n != 0)
            .ok_or("invalid physics batch length")?;
        let ticks_per_second = saved.restored_tick_rate(speed);
        let speed_divisor = u8::try_from(ticks_per_second).ok().filter(|&n| n != 0).ok_or("invalid saved rate")?;
        batches.push(Expected {
            ct: next.ct,
            processed: next.inputs.wrapping_sub(base),
            loaded: at.sample(base),
            resumed: next.sample(base),
            header: TickHeader { inputs: 0, ticks, speed_divisor },
            ticks_per_second,
        });
        at = next;
    }
    Ok(batches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_tape_needs_a_matching_save_even_without_new_commands() {
        assert!(open_tape(None, 42, false).unwrap().is_none());
        assert!(open_tape(None, 42, true).is_err());
        let mut bytes = b"EEIT\x01".to_vec();
        bytes.extend(42u32.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        assert!(open_tape(Some(&bytes), 42, true).unwrap().is_some());
        for required in [true, false] {
            assert!(open_tape(Some(&bytes), 43, required).is_err());
            assert!(open_tape(Some(&bytes[..12]), 42, required).is_err());
        }
    }

    const LOG: &str =
        "CT 1143 pt=16002 tick=16002 ms=1000125 rng=77b0754e oos=ca91002d units=231/1a121a06 ai=38ce3254 inputs=3\r\n\
        CT 1144 pt=16016 tick=16016 ms=1001000 rng=5071cac4 oos=70c4b58b units=230/e78479e0 ai=38ce3254 inputs=3\r\n";

    fn clock() -> EeUnitsPhysicsSaved {
        EeUnitsPhysicsSaved {
            num_ticks_done: 16002,
            current_tick: 16002,
            game_time: 1000125,
            ticks_per_game_second: 16.,
            ..Default::default()
        }
    }

    #[test]
    fn entire_trace_requires_a_successful_matching_end_and_no_malformed_tail() {
        let rows = expected(LOG, &clock(), 2.5, None, true).unwrap();
        let last = &rows.last().unwrap().resumed;
        let mut report = serde_json::json!({"setup":{"seed":2},"exit_code":0,"pt":16016,"game_ms":1001000});
        assert!(matches_end(&report, "2", last));
        assert!(!matches_end(&report, "3", last));
        report["pt"] = 16030.into();
        assert!(!matches_end(&report, "2", last));
        report["pt"] = 16016.into();
        report["exit_code"] = 1.into();
        assert!(!matches_end(&report, "2", last));
        assert!(expected(&format!("{LOG}CT 1145"), &clock(), 2.5, None, true).is_err());
        assert!(expected(LOG.lines().next().unwrap(), &clock(), 2.5, None, true).is_err());
    }

    #[test]
    fn reloaded_trace_starts_with_the_saved_boundary() {
        let text = LOG.replace("CT 1143", "LOADED").replace("CT 1144", "CT 1");
        let batches = expected(&text, &clock(), 2.5, None, true).unwrap();
        assert_eq!(batches[0].ct, 1);
        assert!(expected(&format!("{LOG}{text}"), &clock(), 2.5, None, true).is_err());
    }

    #[test]
    fn continued_ct_matches_fresh_oracle_load() {
        assert_eq!(sidecar(Path::new("oracle/save-2-1000.ees")), Some(PathBuf::from("oracle/ct-2.txt")));
        assert_eq!(sidecar(Path::new("save-x-1000.ees")), None);
        assert_eq!(
            expected(LOG, &clock(), 2.5, Some(1), false).unwrap().remove(0),
            Expected {
                ct: 1144,
                processed: 0,
                loaded: NativeSample {
                    tick: 16002,
                    completed: 16002,
                    ms: 1000125,
                    rng: 0x77b0754e,
                    oos: 0xca91002a,
                    units: (231, 0x1a121a06),
                    ai: 0x38ce3254,
                },
                resumed: NativeSample {
                    tick: 16016,
                    completed: 16016,
                    ms: 1001000,
                    rng: 0x5071cac4,
                    oos: 0x70c4b588,
                    units: (230, 0xe78479e0),
                    ai: 0x38ce3254,
                },
                header: TickHeader { inputs: 0, ticks: 14, speed_divisor: 40 },
                ticks_per_second: 40,
            }
        );
    }

    #[test]
    fn continuation_validates_every_boundary_and_batch_size() {
        let trace = format!("{LOG}CT 1145 pt=16028 tick=16028 ms=1001750 rng=5f211294 oos=4a6fa8fd units=230/b2802574 ai=38ce3254 inputs=3\n");
        let batches = expected(&trace, &clock(), 2.5, Some(2), false).unwrap();
        assert_eq!(batches[0].resumed, batches[1].loaded);
        assert_eq!(batches[1].header.ticks, 12);
        assert!(expected(&trace, &clock(), 2.5, Some(3), false).is_err());
        assert!(expected(&trace.replace("1145", "1146"), &clock(), 2.5, Some(2), false).is_err());
        assert!(expected(&trace.replace("inputs=3\n", "inputs=4\n"), &clock(), 2.5, Some(2), false).is_err());
        assert!(expected(&trace, &clock(), 2.5, Some(0), false).is_err());
    }

    #[test]
    fn recorded_inputs_subtract_only_the_save_boundary_count() {
        let text = LOG.replacen("inputs=3", "inputs=2", 1);
        let rows = expected(&text, &clock(), 2.5, Some(1), true).unwrap();
        assert_eq!(rows[0].resumed.oos, 0x70c4b589);
        assert_eq!(rows[0].processed, 1);
    }

    #[test]
    fn rejects_unmatched_ticks_missing_packets_and_malformed_rows() {
        for (from, to) in
            [("1000125", "1000126"), ("1144", "1145"), ("16016", "16516"), ("70c4b58b", "?"), ("inputs=3", "inputs=4")]
        {
            assert!(expected(&LOG.replacen(from, to, 1), &clock(), 2.5, Some(1), false).is_err());
        }
        assert!(expected(LOG.lines().next().unwrap(), &clock(), 2.5, Some(1), false).is_err());
        assert!(expected(LOG, &clock(), 0., Some(1), false).is_err());
    }
}

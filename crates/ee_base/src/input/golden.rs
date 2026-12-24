//! Replays the original C++ class's trace (`tests/input/is_device_golden.cpp`, deleted; format in its header) on the
//! Rust devices: every call is made again and every result line must be the golden's. `golden_input.txt` holds the
//! first 40 sequences; `EE_INPUT_GOLDEN=<file>` replays a longer run (20,000 sequences in the round's check).

use super::*;

fn num<T: std::str::FromStr>(s: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.parse().unwrap()
}

/// Replays one trace -> (result lines checked, sequences with a differing line, the first difference). A sequence
/// stops being checked at its first difference.
fn replay(text: &str) -> (usize, usize, Option<String>) {
    let mut devices = [Device::new(), Device::new()];
    let mut system = (true, true);
    let mut checked = 0;
    let mut failed = 0;
    let mut skipping = false;
    let mut first = None;
    for (number, line) in text.lines().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        let d = |i: usize| -> usize { num(f[i]) };
        if skipping && f[0] != "seq" {
            continue;
        }
        let got: Option<String> = match f[0] {
            "seq" => {
                devices = [Device::new(), Device::new()];
                system = (f[2] == "1", f[3] == "1");
                skipping = false;
                None
            }
            "acq" => {
                devices[d(1)].acquire();
                None
            }
            "unacq" => {
                devices[d(1)].unacquire();
                None
            }
            "isacq" => Some(format!("isacq {} = {}", f[1], devices[d(1)].is_acquired() as i32)),
            "data" => {
                let count: u32 = num(f[2]);
                let null = f[3] == "1";
                let mut out = vec![InputRecord::default(); 400];
                let read = devices[d(1)].read_records(if null { None } else { Some(&mut out) }, count);
                let (result, n) = match read {
                    Ok(r) => (i32::from(r.overflowed), r.count),
                    Err(NotAcquired) => (-1, 0),
                };
                let mut s = format!("data {} {} {} = {} {}", f[1], count, f[3], result, n);
                if !null {
                    for r in &out[..n as usize] {
                        // the trace prints 32 bits; `unsigned long` is 64-bit on LP64 systems
                        #[allow(clippy::unnecessary_cast)]
                        let (ofs, data) = (r.offset as u32, r.data as u32);
                        s += &format!(" {ofs:x}:{data:x}");
                    }
                }
                Some(s)
            }
            "keys" => {
                let state = devices[d(1)].key_state();
                let mut s = format!("keys {} = {}", f[1], if state.is_ok() { 0 } else { -1 });
                if let Ok(keys) = state {
                    for (k, &v) in keys.iter().enumerate() {
                        if v == 0x80 {
                            s += &format!(" {k}");
                        } else if v != 0 {
                            s += &format!(" !{k}={v}");
                        }
                    }
                }
                Some(s)
            }
            "mouse" => Some(if let Ok(m) = devices[d(1)].mouse_state() {
                format!(
                    "mouse {} = 0 {} {} {} {} {} {} {}",
                    f[1], m.x, m.y, m.z, m.buttons[0], m.buttons[1], m.buttons[2], m.buttons[3]
                )
            } else {
                format!("mouse {} = -1", f[1])
            }),
            "key" => {
                devices[d(1)].key(num(f[2]), f[3] == "1");
                None
            }
            "move" => {
                devices[d(1)].mouse_move(num(f[2]), num(f[3]));
                None
            }
            "wheel" => {
                devices[d(1)].mouse_wheel(num(f[2]));
                None
            }
            "btn" => {
                devices[d(1)].mouse_button(num(f[2]), f[3] == "1");
                None
            }
            "burst" => {
                for _ in 0..num::<u32>(f[2]) {
                    devices[d(1)].mouse_move(1, -1);
                }
                None
            }
            "ev" => {
                let wheel = f32::from_bits(u32::from_str_radix(f[6], 16).unwrap());
                let [keyboard, mouse] = &mut devices;
                let (keyboard, mouse) = (system.0.then_some(keyboard), system.1.then_some(mouse));
                if let Some(e) =
                    DeviceEvent::from_platform(num(f[1]), num(f[2]), num(f[3]), num(f[4]), num(f[5]), wheel)
                {
                    handle_event(keyboard, mouse, e);
                }
                None
            }
            other => panic!("line {}: unknown op {other}", number + 1),
        };
        if let Some(got) = got {
            if got != line {
                failed += 1;
                skipping = true;
                first.get_or_insert_with(|| format!("line {}: got {got:?}, golden {line:?}", number + 1));
            }
            checked += 1;
        }
    }
    (checked, failed, first)
}

#[test]
fn golden_trace_replays() {
    let (checked, failed, first) = replay(include_str!("golden_input.txt"));
    assert_eq!(failed, 0, "{first:?}");
    assert!(checked > 500, "only {checked} lines checked");
}

#[test]
fn golden_trace_replays_long_run() {
    if let Ok(path) = std::env::var("EE_INPUT_GOLDEN") {
        let text = std::fs::read_to_string(&path).unwrap();
        let (checked, failed, first) = replay(&text);
        eprintln!("{path}: {checked} result lines checked, {failed} sequences differ");
        assert_eq!(failed, 0, "{first:?}");
    }
}

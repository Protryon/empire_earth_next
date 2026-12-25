//! Scenario localization and text stream ownership at the editor boundary.
use ee_sim::scenario::text::{TransferError, TransferStep};
use ee_sim::scenario::text_file::{Action, ErrorArgs, Transfer};

pub(crate) fn transfer_text(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    header: Option<ee_sim::world::Header>,
    manager: Option<ee_sim::ids::ScenarioManagerId>,
    file: &mut ee_base::fs::spec::FileSpec,
    action: Action,
    sim_world: &mut ee_sim::World,
) -> Result<(), TransferError> {
    let mut transfer = Transfer::new(sim_world, header, manager, file, action);
    let mut pending = None;
    loop {
        match owner.update_in(sim_world, |world| transfer.resume(world, pending.take())) {
            TransferStep::Finished(result) => return result,
            TransferStep::Localize(error) => {
                let (resource, args) = error.details();
                pending = Some(format(resource, args));
            }
        }
    }
}

fn format(resource: u16, args: ErrorArgs<'_>) -> Vec<u8> {
    let mut fmt = ee_base::util::strings::resource_string_for_get(resource).unwrap_or_default();
    if let Some(pos) = fmt.iter().position(|&b| b == 0) {
        fmt.truncate(pos);
    }
    let args = match args {
        ErrorArgs::Id(id, line) => [PrintArg::Number(i64::from(id)), PrintArg::Text(line)],
        ErrorArgs::Name(line, name) => [PrintArg::Text(line), PrintArg::Text(name)],
    };
    c_printf(&fmt, &args)
}

/// One argument of [`c_printf`]: a string's bytes or a number.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PrintArg<'a> {
    Text(&'a [u8]),
    Number(i64),
}

/// The CRT's `sprintf` over the conversions the groups' formats use: `%s` and `%d` / `%i` / `%ld` / `%u` with the
/// `-` and `0` flags, a width and a precision (a string's at most that many bytes, a number's at least that many
/// digits), and `%%`; another conversion is copied as written, a missing argument prints nothing.
pub(crate) fn c_printf(format: &[u8], args: &[PrintArg]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut next = args.iter();
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let (mut left, mut zero) = (false, false);
        while i < format.len() && matches!(format[i], b'-' | b'0') {
            left |= format[i] == b'-';
            zero |= format[i] == b'0';
            i += 1;
        }
        let number = |i: &mut usize| {
            let mut n: Option<usize> = None;
            while *i < format.len() && format[*i].is_ascii_digit() {
                n = Some(n.unwrap_or(0) * 10 + (format[*i] - b'0') as usize);
                *i += 1;
            }
            n
        };
        let width = number(&mut i).unwrap_or(0);
        let precision = if i < format.len() && format[i] == b'.' {
            i += 1;
            Some(number(&mut i).unwrap_or(0))
        } else {
            None
        };
        while i < format.len() && matches!(format[i], b'l' | b'h') {
            i += 1;
        }
        let Some(&conversion) = format.get(i) else {
            out.extend_from_slice(&format[start..]);
            break;
        };
        i += 1;
        let body: Vec<u8> = match (conversion, conversion == b'%') {
            (_, true) => {
                out.push(b'%');
                continue;
            }
            (b's', _) => match next.next() {
                Some(PrintArg::Text(t)) => t[..precision.map_or(t.len(), |p| p.min(t.len()))].to_vec(),
                _ => Vec::new(),
            },
            (b'd' | b'i' | b'u', _) => match next.next() {
                Some(&PrintArg::Number(n)) => {
                    let n = if conversion == b'u' { n as u32 as i64 } else { n as i32 as i64 };
                    let mut digits = n.unsigned_abs().to_string().into_bytes();
                    if precision == Some(0) && n == 0 {
                        digits.clear();
                    }
                    while digits.len() < precision.unwrap_or(0) {
                        digits.insert(0, b'0');
                    }
                    let sign: &[u8] = if n < 0 { b"-" } else { b"" };
                    if zero && !left && precision.is_none() {
                        while digits.len() + sign.len() < width {
                            digits.insert(0, b'0');
                        }
                    }
                    [sign, &digits].concat()
                }
                _ => Vec::new(),
            },
            _ => {
                out.extend_from_slice(&format[start..i]);
                continue;
            }
        };
        let pad = width.saturating_sub(body.len());
        if !left {
            out.resize(out.len() + pad, b' ');
        }
        out.extend_from_slice(&body);
        if left {
            out.resize(out.len() + pad, b' ');
        }
    }
    out
}

#[test]
fn formats_localized_numeric_fields() {
    assert_eq!(
        c_printf(
            b"%5d|%-5d|%05d|%d%%|%x",
            &[PrintArg::Number(-12), PrintArg::Number(7), PrintArg::Number(-3), PrintArg::Number(1)]
        ),
        b"  -12|7    |-0003|1%|%x"
    );
}

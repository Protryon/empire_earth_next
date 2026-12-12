//! Numeric filter syntax shared by the game browser and the recorded server-list replay.

pub fn numeric_matches(filter: &str, value: i32) -> bool {
    if filter.is_empty() {
        return true;
    }
    let (mut lo, mut hi) = (-100000, 100000);
    !parse_int_filter(filter.as_bytes(), &mut lo, &mut hi) || (lo..=hi).contains(&value)
}

// ---- the numeric filter (ServerDetailsItem::IsStartOfNumber, ParseIntFilter)

/// `IsStartOfNumber`: a digit (of a non-negative `char`) or a sign.
fn is_start_of_number(c: u8) -> bool {
    (c < 0x80 && c.is_ascii_digit()) || c == b'-' || c == b'+'
}

/// MSVC's `atoi`: leading white space, a sign, digits; out of range clamped.
fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut negative = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        negative = s[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        v = v * 10 + (s[i] - b'0') as i64;
        if v > 1 << 32 {
            v = 1 << 32;
        }
        i += 1;
    }
    let v = if negative { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `ParseIntFilter`: the bounds of the filter's tokens (`<n`, `<=n`, `>n`, `>=n`, `=n`, `n`; split at spaces, the
/// first 510 bytes), whether any parsed.
pub(crate) fn parse_int_filter(text: &[u8], lower: &mut i32, upper: &mut i32) -> bool {
    let mut buffer = text;
    if let Some(nul) = buffer.iter().position(|&b| b == 0) {
        buffer = &buffer[..nul];
    }
    if buffer.len() > 510 {
        buffer = &buffer[..510];
    }
    let mut parsed = false;
    for token in buffer.split(|&b| b == b' ').filter(|t| !t.is_empty()) {
        let at = |i: usize| token.get(i).copied().unwrap_or(0);
        let from = |i: usize| atoi(token.get(i..).unwrap_or(&[]));
        match token[0] {
            b'<' => {
                if at(1) == b'=' && is_start_of_number(at(2)) {
                    *upper = from(2);
                    parsed = true;
                } else if is_start_of_number(at(1)) {
                    parsed = true;
                    *upper = from(1).wrapping_sub(1);
                }
            }
            b'>' => {
                if at(1) == b'=' && is_start_of_number(at(2)) {
                    parsed = true;
                    *lower = from(2);
                } else if is_start_of_number(at(1)) {
                    parsed = true;
                    *lower = from(1).wrapping_add(1);
                }
            }
            b'=' => {
                if is_start_of_number(at(1)) {
                    *upper = from(1);
                    *lower = *upper;
                    parsed = true;
                }
            }
            c if is_start_of_number(c) => {
                *upper = from(0);
                *lower = *upper;
                parsed = true;
            }
            _ => {}
        }
    }
    parsed
}

#[test]
fn the_numeric_filter_reads_each_bound() {
    let p = |s: &str| {
        let (mut lo, mut hi) = (-100000, 100000);
        let ok = parse_int_filter(s.as_bytes(), &mut lo, &mut hi);
        (ok, lo, hi)
    };
    assert_eq!(p("<5"), (true, -100000, 4));
    assert_eq!(p("<=5"), (true, -100000, 5));
    assert_eq!(p(">3"), (true, 4, 100000));
    assert_eq!(p(">=3"), (true, 3, 100000));
    assert_eq!(p("=4"), (true, 4, 4));
    assert_eq!(p("7"), (true, 7, 7));
    assert_eq!(p(" >1   <=9 "), (true, 2, 9));
    assert_eq!(p("abc <x"), (false, -100000, 100000));
    assert_eq!(p("<= 5"), (true, 5, 5));
    assert_eq!(p("\t7"), (false, -100000, 100000));
    // out of range: clamped (MSVC's atoi), then one more wraps
    assert_eq!(p(">2147483647"), (true, i32::MIN, 100000));
    assert_eq!(p("=99999999999"), (true, i32::MAX, i32::MAX));
}

#[test]
fn a_sign_starts_a_number_and_a_high_byte_does_not() {
    assert!(is_start_of_number(b'+') && is_start_of_number(b'-') && is_start_of_number(b'0'));
    assert!(!is_start_of_number(0xb2) && !is_start_of_number(b' '));
    assert_eq!(atoi(b"  -12x"), -12);
    assert_eq!(atoi(b"+"), 0);
}

//! UTF-8 game text (docs/RUST_PLAN.md D6): the one place that knows how the game's bytes make characters. A
//! character is a code point; a byte that is not part of a well-formed sequence (a stray continuation byte, a lead byte
//! without its trail, an overlong form, a surrogate, a value past U+10FFFF) is one character of its own, reported as
//! `STRAY_BASE + byte` so that no two texts compare equal unless their bytes are, and never a step past a terminator.
//! Case folding is Unicode's simple lower-case mapping (one character to one character), the same on every system.
//!
//! Every function here works on byte slices without a terminator. Goldens: `golden_crt_1252.txt`, replayed by
//! `utf8_golden.rs`.

use std::cmp::Ordering;

/// A stray byte's character: `STRAY_BASE + byte` (U+DC80..U+DCFF, a range no well-formed text decodes to).
pub const STRAY_BASE: u32 = 0xDC00;

/// U+FFFD, what a stray byte is shown as.
pub const REPLACEMENT: u32 = 0xFFFD;

/// The length of the sequence a lead byte starts: 1 for ASCII, 2..4 for a lead, 0 for a byte that leads nothing.
#[inline]
pub fn lead_len(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 0,
    }
}

/// The character at the start of `s` and the bytes it takes (`s` not empty). A stray byte is `STRAY_BASE + byte`, 1.
pub fn decode(s: &[u8]) -> (u32, usize) {
    let b0 = s[0];
    let n = lead_len(b0);
    if n == 1 {
        return (b0 as u32, 1);
    }
    // the lead's whole sequence, and nothing else, is one character exactly when std takes those bytes as text (no
    // overlong form, no surrogate, nothing past U+10FFFF: Unicode table 3-7)
    match s.get(..n).filter(|_| n != 0).map(std::str::from_utf8) {
        Some(Ok(text)) => (text.chars().next().map_or(0, |c| c as u32), n),
        _ => (STRAY_BASE + b0 as u32, 1),
    }
}

/// The bytes of a character: a stray byte's character gives that byte back, any other surrogate or a value past
/// U+10FFFF gives U+FFFD. Returns the count written (1..=4).
pub fn encode(cp: u32, out: &mut [u8; 4]) -> usize {
    if (STRAY_BASE + 0x80..=STRAY_BASE + 0xFF).contains(&cp) {
        out[0] = (cp - STRAY_BASE) as u8;
        return 1;
    }
    char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER).encode_utf8(out).len()
}

/// Appends a character's bytes.
pub fn push(out: &mut Vec<u8>, cp: u32) {
    let mut b = [0u8; 4];
    let n = encode(cp, &mut b);
    out.extend_from_slice(&b[..n]);
}

/// Whether `s` is well-formed UTF-8 throughout (no stray byte).
pub fn is_valid(s: &[u8]) -> bool {
    std::str::from_utf8(s).is_ok()
}

/// The offset after the character at `s[at]` (`s.len()` at most; `at + 1` at a stray byte).
#[inline]
pub fn next(s: &[u8], at: usize) -> usize {
    if at >= s.len() {
        return s.len();
    }
    at + decode(&s[at..]).1
}

/// The start of the character before `s[at]` (`at` > 0): back over up to three continuation bytes to a lead whose
/// sequence reaches `at`; otherwise the byte before `at` is a stray character of its own.
pub fn prev(s: &[u8], at: usize) -> usize {
    debug_assert!(at > 0 && at <= s.len());
    let mut p = at - 1;
    let lowest = at.saturating_sub(4);
    while p > lowest && s[p] & 0xC0 == 0x80 {
        p -= 1;
    }
    if next(s, p) == at {
        p
    } else {
        at - 1
    }
}

/// The characters of `s` as (offset, code point, byte length).
pub fn chars(s: &[u8]) -> impl Iterator<Item = (usize, u32, usize)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        if at >= s.len() {
            return None;
        }
        let (cp, n) = decode(&s[at..]);
        let here = at;
        at += n;
        Some((here, cp, n))
    })
}

/// The characters in `s`.
pub fn char_len(s: &[u8]) -> usize {
    chars(s).count()
}

/// The bytes of the first `n` characters (all of `s` when it has fewer).
pub fn bytes_of_chars(s: &[u8], n: usize) -> usize {
    let mut at = 0;
    for _ in 0..n {
        if at >= s.len() {
            break;
        }
        at = next(s, at);
    }
    at
}

/// Unicode's simple lower-case mapping of a character, itself when there is none or it is not one character.
pub fn fold(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(c) => {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(x), None) => x as u32,
                _ => cp,
            }
        }
        None => cp,
    }
}

/// Unicode's simple upper-case mapping of a character, itself when there is none or it is not one character.
pub fn upper(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(c) => {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(x), None) => x as u32,
                _ => cp,
            }
        }
        None => cp,
    }
}

/// The order of two texts by their characters with the case folded (`_stricmp`'s); a NUL ends a text.
pub fn compare_folded(a: &[u8], b: &[u8]) -> Ordering {
    fn folded(s: &[u8]) -> impl Iterator<Item = u32> + '_ {
        chars(s).map(|(_, cp, _)| fold(cp)).take_while(|&cp| cp != 0)
    }
    folded(a).cmp(folded(b))
}

/// The in-place case change of `s` where the mapping keeps a character's byte length (`_mbslwr`/`_mbsupr`): the
/// mapped characters are written over the old, the others stay.
pub fn map_in_place(s: &mut [u8], map: fn(u32) -> u32) {
    let mut at = 0;
    while at < s.len() {
        let (cp, n) = decode(&s[at..]);
        let m = map(cp);
        if m != cp {
            let mut b = [0u8; 4];
            if encode(m, &mut b) == n {
                s[at..at + n].copy_from_slice(&b[..n]);
            }
        }
        at += n;
    }
}

/// `_ismbcspace` of a character: the C locale's white space (the layout breaks words only there).
pub fn is_space(cp: u32) -> bool {
    cp == 0x20 || (0x09..=0x0D).contains(&cp)
}

/// Text with every stray byte replaced by U+FFFD (what a display shows).
pub fn lossy(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for (at, cp, n) in chars(s) {
        if (STRAY_BASE..STRAY_BASE + 0x100).contains(&cp) {
            push(&mut out, REPLACEMENT);
        } else {
            out.extend_from_slice(&s[at..at + n]);
        }
    }
    out
}

/// The text as `str`: stray bytes as U+FFFD.
pub fn to_string_lossy(s: &[u8]) -> String {
    String::from_utf8(lossy(s)).unwrap_or_default()
}

/// Windows-1252 0x80..0x9F as code points (0: a byte the code page leaves undefined, mapped to the C1 control of
/// the same value, as Windows does).
pub const CP1252_HIGH: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0,
    0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

/// The code point a Windows-1252 byte means (every byte has one: the five undefined bytes are C1 controls).
pub fn cp1252_to_codepoint(b: u8) -> u32 {
    if (0x80..0xA0).contains(&b) {
        let u = CP1252_HIGH[(b - 0x80) as usize];
        if u != 0 {
            return u as u32;
        }
    }
    b as u32
}

/// The Windows-1252 byte of a code point, if the code page has it.
pub fn codepoint_to_cp1252(cp: u32) -> Option<u8> {
    if cp < 0x80 || (0xA0..=0xFF).contains(&cp) {
        return Some(cp as u8);
    }
    for (i, &u) in CP1252_HIGH.iter().enumerate() {
        let c = if u != 0 { u as u32 } else { 0x80 + i as u32 };
        if c == cp {
            return Some(0x80 + i as u8);
        }
    }
    None
}

/// Windows-1252 bytes (an old input) as UTF-8.
pub fn from_cp1252(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + s.len() / 4);
    for &b in s {
        push(&mut out, cp1252_to_codepoint(b));
    }
    out
}

#[cfg(test)]
#[path = "utf8_golden.rs"]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_every_length_and_refuses_the_malformed() {
        assert_eq!(decode(b"a"), (0x61, 1));
        assert_eq!(decode("é".as_bytes()), (0xE9, 2));
        assert_eq!(decode("€".as_bytes()), (0x20AC, 3));
        assert_eq!(decode("😀".as_bytes()), (0x1F600, 4));
        assert_eq!(decode(&[0x80]), (STRAY_BASE + 0x80, 1), "a stray continuation byte");
        assert_eq!(decode(&[0xC3]), (STRAY_BASE + 0xC3, 1), "a lead without its trail");
        assert_eq!(decode(&[0xC3, b'x']), (STRAY_BASE + 0xC3, 1), "a lead with the wrong trail");
        assert_eq!(decode(&[0xC0, 0x80]), (STRAY_BASE + 0xC0, 1), "an overlong NUL");
        assert_eq!(decode(&[0xE0, 0x80, 0x80]), (STRAY_BASE + 0xE0, 1), "an overlong 3-byte form");
        assert_eq!(decode(&[0xED, 0xA0, 0x80]), (STRAY_BASE + 0xED, 1), "a surrogate");
        assert_eq!(decode(&[0xF4, 0x90, 0x80, 0x80]), (STRAY_BASE + 0xF4, 1), "past U+10FFFF");
        assert_eq!(decode(&[0xF5]), (STRAY_BASE + 0xF5, 1));
        assert_eq!(decode(&[0xFF]), (STRAY_BASE + 0xFF, 1));
        assert_eq!(decode(&[0xE2, 0x82, 0]), (STRAY_BASE + 0xE2, 1), "a NUL is never a trail byte");
        assert!(is_valid("Café €".as_bytes()));
        assert!(!is_valid(&[b'a', 0xE9]));
    }

    #[test]
    fn encode_round_trips_and_escapes_strays() {
        for cp in [0u32, 0x41, 0x7F, 0x80, 0x7FF, 0x800, 0xFFFF, 0x10000, 0x10FFFF] {
            let mut b = [0u8; 4];
            let n = encode(cp, &mut b);
            assert_eq!(decode(&b[..n]), (cp, n), "{cp:#x}");
        }
        let mut b = [0u8; 4];
        assert_eq!(encode(STRAY_BASE + 0xE9, &mut b), 1);
        assert_eq!(b[0], 0xE9);
        assert_eq!(encode(0xD800, &mut b), 3);
        assert_eq!(decode(&b[..3]), (REPLACEMENT, 3));
        assert_eq!(encode(0x110000, &mut b), 3);
        assert_eq!(decode(&b[..3]), (REPLACEMENT, 3));
        // every byte string round-trips through decode/encode byte for byte
        let junk: Vec<u8> = (0..=255u8).chain([0xC3, 0xA9, 0xE2, 0x82, 0xAC, 0xF0, 0x9F]).collect();
        let mut back = Vec::new();
        for (_, cp, _) in chars(&junk) {
            push(&mut back, cp);
        }
        assert_eq!(back, junk);
    }

    #[test]
    fn stepping_counts_characters_not_bytes() {
        let s = "aé€😀\u{80}".as_bytes();
        assert_eq!(char_len(s), 5);
        assert_eq!(next(s, 0), 1);
        assert_eq!(next(s, 1), 3);
        assert_eq!(next(s, 3), 6);
        assert_eq!(next(s, 6), 10);
        assert_eq!(next(s, 10), 12);
        assert_eq!(next(s, 12), 12, "no step past the end");
        assert_eq!(prev(s, 12), 10);
        assert_eq!(prev(s, 10), 6);
        assert_eq!(prev(s, 6), 3);
        assert_eq!(prev(s, 3), 1);
        assert_eq!(prev(s, 1), 0);
        assert_eq!(bytes_of_chars(s, 2), 3);
        assert_eq!(bytes_of_chars(s, 99), s.len());
        // stray bytes step one at a time, forwards and backwards
        let t = [b'a', 0x80, 0x80, 0xC3];
        assert_eq!(char_len(&t), 4);
        assert_eq!(prev(&t, 4), 3);
        assert_eq!(prev(&t, 3), 2);
        assert_eq!(prev(&t, 2), 1);
        // a continuation run longer than a sequence: only the byte before is taken
        let u = [0xE2, 0x82, 0xAC, 0x80];
        assert_eq!(prev(&u, 4), 3);
        assert_eq!(prev(&u, 3), 0);
        let v: Vec<(usize, u32, usize)> = chars("aé".as_bytes()).collect();
        assert_eq!(v, vec![(0, 0x61, 1), (1, 0xE9, 2)]);
    }

    #[test]
    fn folding_is_unicode_simple_lower_case() {
        assert_eq!(fold(b'A' as u32), b'a' as u32);
        assert_eq!(fold(0xC9), 0xE9, "É -> é");
        assert_eq!(fold(0x178), 0xFF, "Ÿ -> ÿ");
        assert_eq!(fold(0x391), 0x3B1, "Α -> α");
        assert_eq!(fold(0x410), 0x430, "А -> а");
        assert_eq!(fold(0x130), 0x130, "İ lower-cases to two characters: unchanged");
        assert_eq!(fold(0xDF), 0xDF, "ß has no lower-case mapping");
        assert_eq!(fold(b'_' as u32), b'_' as u32);
        assert_eq!(fold(STRAY_BASE + 0xC3), STRAY_BASE + 0xC3);
        assert_eq!(upper(0xE9), 0xC9);
        assert_eq!(upper(0xFF), 0x178);
        assert_eq!(upper(0xDF), 0xDF, "ß upper-cases to SS: unchanged");
        assert_eq!(upper(0x131), b'I' as u32, "ı -> I (shorter: map_in_place leaves it)");
    }

    #[test]
    fn folded_comparison_matches_stricmp_on_ascii_and_folds_latin() {
        let order = |a: &str, b: &str| compare_folded(a.as_bytes(), b.as_bytes());
        assert_eq!(order("Hello", "hELLO"), Ordering::Equal);
        assert_eq!(order("abc", "ABD"), Ordering::Less);
        assert_eq!(order("b", "A"), Ordering::Greater);
        assert_eq!(order("_", "a"), Ordering::Less, "lower-case folding: '_' before the letters");
        assert_eq!(order("", "a"), Ordering::Less);
        assert_eq!(order("ab", "abc"), Ordering::Less, "a prefix sorts first");
        assert_eq!(order("ab\0c", "AB"), Ordering::Equal, "a NUL ends a text");
        assert_eq!(order("ÉCOLE", "école"), Ordering::Equal);
        assert_eq!(order("é", "z"), Ordering::Greater, "by code point after folding");
        assert_eq!(order("ß", "ss"), Ordering::Greater, "no full folding");
        // two different stray bytes are different characters
        assert_ne!(compare_folded(&[0xC3], &[0xC4]), Ordering::Equal);
    }

    #[test]
    fn case_mapping_in_place_keeps_byte_lengths() {
        let mut s = "Café ÉCOLE ß ı ſ Ÿ".as_bytes().to_vec();
        let before = s.len();
        map_in_place(&mut s, upper);
        assert_eq!(s.len(), before);
        assert_eq!(s, "CAFÉ ÉCOLE ß ı ſ Ÿ".as_bytes());
        map_in_place(&mut s, fold);
        assert_eq!(s, "café école ß ı ſ ÿ".as_bytes());
        let mut junk = vec![b'A', 0xC3, b'B', 0x80];
        map_in_place(&mut junk, fold);
        assert_eq!(junk, vec![b'a', 0xC3, b'b', 0x80], "stray bytes stay");
    }

    #[test]
    fn white_space_is_the_c_locales() {
        assert!(is_space(0x20) && is_space(0x09) && is_space(0x0D) && !is_space(0xA0) && !is_space(b'x' as u32));
    }

    #[test]
    fn cp1252_table_and_conversions() {
        assert_eq!(cp1252_to_codepoint(0x80), 0x20AC);
        assert_eq!(cp1252_to_codepoint(0x81), 0x81);
        assert_eq!(cp1252_to_codepoint(0x9F), 0x178);
        assert_eq!(cp1252_to_codepoint(0xE9), 0xE9);
        assert_eq!(codepoint_to_cp1252(0x20AC), Some(0x80));
        assert_eq!(codepoint_to_cp1252(0x81), Some(0x81));
        assert_eq!(codepoint_to_cp1252(0x2019), Some(0x92));
        assert_eq!(codepoint_to_cp1252(0x4E2D), None);
        for b in 0..=255u8 {
            assert_eq!(codepoint_to_cp1252(cp1252_to_codepoint(b)), Some(b), "{b:#x} round-trips");
        }
        assert_eq!(from_cp1252(b"caf\xe9 \x80 \x92"), "café € ’".as_bytes());
        // 128 ASCII bytes, 128 two-byte characters, 17 of the 0x80..0x9F ones three bytes (U+2000 and up)
        assert_eq!(from_cp1252(&(0..=255u8).collect::<Vec<u8>>()).len(), 128 + 128 * 2 + 17);
    }
}

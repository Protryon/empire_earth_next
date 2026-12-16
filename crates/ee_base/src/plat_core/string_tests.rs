use super::*;
use std::collections::HashMap;

fn itoa(value: i32, buffer: &mut [u8; 40], radix: i32) -> &[u8] {
    if !(2..=36).contains(&radix) {
        buffer[0] = 0;
        return &buffer[..0];
    }
    let negative = radix == 10 && value < 0;
    let mut magnitude = if negative { (value as u32).wrapping_neg() } else { value as u32 };
    let radix = radix as u32;
    let mut digits = [0u8; 33];
    let mut n = 0;
    loop {
        let d = (magnitude % radix) as u8;
        digits[n] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        n += 1;
        magnitude /= radix;
        if magnitude == 0 {
            break;
        }
    }
    let start = usize::from(negative);
    if negative {
        buffer[0] = b'-';
    }
    digits[..n].reverse();
    buffer[start..start + n].copy_from_slice(&digits[..n]);
    buffer[start + n] = 0;
    &buffer[..start + n]
}

fn make_uppercase(s: &mut [u8]) {
    let n = text(s).len();
    utf8::map_in_place(&mut s[..n], utf8::upper);
}

fn c(text: &[u8]) -> Vec<u8> {
    crate::plat_core::c_text::terminated(text)
}

#[test]
fn the_string_contract() {
    // the checks of tests/platform/plat_test.cpp "strings"
    assert_eq!(compare_ignore_case(c"Hello".to_bytes(), c"hELLO".to_bytes()), 0);
    assert!(compare_ignore_case(c"abc".to_bytes(), c"ABD".to_bytes()) < 0);
    assert!(compare_ignore_case(c"b".to_bytes(), c"A".to_bytes()) > 0);
    assert!(compare_ignore_case(c"_".to_bytes(), c"a".to_bytes()) < 0);
    assert_eq!(compare_ignore_case(c"École".to_bytes(), c"école".to_bytes()), 0);
    let mut buffer = [0; 40];
    assert_eq!(itoa(-123, &mut buffer, 10), b"-123");
    assert_eq!(itoa(255, &mut buffer, 16), b"ff");
    assert_eq!(itoa(-1, &mut buffer, 16), b"ffffffff");
    assert_eq!(itoa(5, &mut buffer, 2), b"101");
    assert_eq!(itoa(5, &mut buffer, 1), b"");

    let t = c"Empire Earth".to_bytes_with_nul();
    assert_eq!(char_count(t), 12);
    assert_eq!(next_char(t), 1);
    assert_eq!(skip_chars(t, 7), 7);
    assert_eq!(skip_chars(t, 99), 12);
    let u = c"EMPIRE EARTH".to_bytes();
    assert!(compare(t, u) > 0);
    assert_eq!(compare_ignore_case(t, u), 0);

    let mut text_buf = *b"Empire Earth: AoC\0";
    make_uppercase(&mut text_buf);
    assert_eq!(&text_buf, b"EMPIRE EARTH: AOC\0");
    make_lowercase(&mut text_buf);
    assert_eq!(&text_buf, b"empire earth: aoc\0");
    assert!(is_space(b' ' as u32));
    assert!(is_space(b'\t' as u32));
    assert!(!is_space(b'x' as u32));
    assert!(is_digit(b'7' as u32));
    assert!(!is_digit(b'a' as u32));
    assert!(!is_lead_byte(b'A' as u32));
    assert!(is_lead_byte(0xC3));
    assert!(!is_lead_byte(0x1C3));
}

#[test]
fn multi_byte_characters() {
    let t = c("aé€😀".as_bytes());
    assert_eq!(char_count(&t), 4);
    assert_eq!(next_char(&t[1..]), 2);
    assert_eq!(next_char(&t[10..]), 1, "at the terminator: one on, as _mbsinc");
    assert_eq!(skip_chars(&t, 3), 6);
    let u = c("AÉ€😀".as_bytes());
    assert_eq!(compare_ignore_case(&t, &u), 0);

    let mut case = c("Café École ß".as_bytes());
    make_uppercase(&mut case);
    assert_eq!(&case[..case.len() - 1], "CAFÉ ÉCOLE ß".as_bytes());
    make_lowercase(&mut case);
    assert_eq!(&case[..case.len() - 1], "café école ß".as_bytes());
    // stray bytes: one character each, never stepped past the terminator
    let junk = c(&[0xC3, b'x', 0xE2, 0x82]);
    assert_eq!(char_count(&junk), 4);
    assert_eq!(next_char(&junk), 1);
    assert_eq!(skip_chars(&junk, 9), 4);
    assert_ne!(compare_ignore_case(&junk, &[0xC4, b'x', 0xE2, 0x82]), 0);
}

#[test]
fn code_points() {
    assert_eq!(decode_char("€x".as_bytes()), (0x20AC, 3));
    assert_eq!(decode_char(b"\0x"), (0, 0));
    assert_eq!(decode_char(b""), (0, 0));
    assert_eq!(decode_char(&[0xE2, 0x82]), (utf8::STRAY_BASE + 0xE2, 1));
    assert_eq!(cp1252_byte_of(0x2019), Some(0x92));
    assert_eq!(cp1252_byte_of(0x4E2D), None);
}

#[test]
fn bounded_strings_respect_terminators() {
    let mut input = *b"A\0B";
    make_lowercase(&mut input);
    assert_eq!(input, *b"a\0B");
    assert_eq!(char_count(&input), 1);
    assert_eq!(next_char(&[]), 0);
    assert_eq!(compare(&input, b"a"), 0);
}

/// The ASCII rows of the golden file captured from the Win32 C++ under code page 1252 (PORT_LEARNINGS "The
/// platform leaves in Rust"): what the UCRT answered for ASCII is what the UTF-8 implementation answers.
mod golden {
    use super::*;

    fn parse_hex(text: &str) -> Vec<u8> {
        (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }

    fn table(data: &str) -> HashMap<String, Vec<Vec<String>>> {
        let mut out: HashMap<String, Vec<Vec<String>>> = HashMap::new();
        for line in data.lines() {
            let mut fields: Vec<String> = line.split(' ').map(str::to_owned).collect();
            if fields.len() < 2 {
                continue;
            }
            let section = fields.remove(0);
            out.entry(section).or_default().push(fields);
        }
        out
    }

    /// Runs a function over the rows of one section whose byte inputs are all ASCII.
    fn check_section<F: Fn(&[Vec<u8>], &[String]) -> String>(
        rows: &HashMap<String, Vec<Vec<String>>>,
        name: &str,
        arguments: usize,
        function: F,
    ) -> usize {
        let rows = rows.get(name).unwrap_or_else(|| panic!("no golden section {name}"));
        let mut n = 0;
        for row in rows {
            let inputs: Vec<Vec<u8>> = row[..arguments].iter().map(|t| parse_hex(t)).collect();
            if inputs.iter().any(|i| !i.is_ascii()) {
                continue;
            }
            let expected = row[row.len() - 1].clone();
            assert_eq!(function(&inputs, row), expected, "{name} {row:?}");
            n += 1;
        }
        n
    }

    fn digits(row: &[String], index: usize) -> usize {
        row[index].parse().unwrap()
    }

    fn hex(data: &[u8]) -> String {
        data.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn ascii_rows_of_the_win32_goldens() {
        let t = table(include_str!("golden_crt_1252.txt"));
        let mut n = 0;
        n +=
            check_section(&t, "strnicmp", 2, |i, r| utf8::compare_folded_bytes(&i[0], &i[1], digits(r, 2)).to_string());
        n += check_section(&t, "mbsnbcnt", 1, |i, r| utf8::bytes_of_chars(&i[0], digits(r, 1)).to_string());
        n += check_section(&t, "mbsnccnt", 1, |i, r| utf8::chars_in_bytes(&i[0], digits(r, 1)).to_string());
        n += check_section(&t, "mbsnbcmp", 2, |i, r| {
            let count = digits(r, 2);
            i32::signum(utf8::compare(&i[0][..count.min(i[0].len())], &i[1][..count.min(i[1].len())])).to_string()
        });
        n += check_section(&t, "mbsncmp", 2, |i, r| {
            i32::signum(utf8::compare_chars(&i[0], &i[1], digits(r, 2))).to_string()
        });
        n += check_section(&t, "mbsnbicmp", 2, |i, r| {
            utf8::compare_folded_bytes(&i[0], &i[1], digits(r, 2)).to_string()
        });
        n += check_section(&t, "mbsdec", 1, |i, r| {
            let at = digits(r, 1);
            if at == 0 {
                "null".to_string()
            } else {
                utf8::prev(&i[0][..at], at).to_string()
            }
        });
        n += check_section(&t, "mbschr", 1, |i, r| {
            let ch: u32 = r[1].parse().unwrap();
            if ch >= 0x80 {
                return r[2].clone();
            }
            if ch == 0 {
                return i[0].len().to_string();
            }
            match utf8::find_char(&i[0], ch) {
                Some(at) => at.to_string(),
                None => "null".to_string(),
            }
        });
        n += check_section(&t, "ismbc", 0, |_, r| {
            let v: u32 = r[1].parse().unwrap();
            if v >= 0x80 {
                return r[2].clone(); // the code page's own lead bytes and spaces: not ASCII
            }
            match r[0].as_str() {
                "space" => is_space(v).to_string(),
                "digit" => is_digit(v).to_string(),
                _ => is_lead_byte(v).to_string(),
            }
        });
        n += check_section(&t, "stricmp", 2, |i, _| compare_ignore_case(&i[0], &i[1]).to_string());
        n += check_section(&t, "itoa", 0, |_, r| {
            let mut buffer = [0; 40];
            let out = itoa(r[0].parse().unwrap(), &mut buffer, r[1].parse().unwrap());
            String::from_utf8(out.to_vec()).unwrap()
        });
        n += check_section(&t, "mbslen", 1, |i, _| char_count(&i[0]).to_string());
        n += check_section(&t, "mbscmp", 2, |i, _| compare(&i[0], &i[1]).to_string());
        n += check_section(&t, "mbsicmp", 2, |i, _| compare_ignore_case(&i[0], &i[1]).to_string());
        n += check_section(&t, "mbsninc", 1, |i, r| {
            let s = c(&i[0]);
            skip_chars(&s, digits(r, 1)).to_string()
        });
        n += check_section(&t, "mbscase", 1, |i, r| {
            let mut s = c(&i[0]);
            match r[1].as_str() {
                "lwr" => make_lowercase(&mut s),
                _ => make_uppercase(&mut s),
            };
            hex(&s[..s.len() - 1])
        });
        n += check_section(&t, "mbsinc", 1, |i, _| {
            let s = c(&i[0]);
            next_char(&s).to_string()
        });
        assert!(n >= 1100, "the ASCII golden rows: {n}");
    }
}

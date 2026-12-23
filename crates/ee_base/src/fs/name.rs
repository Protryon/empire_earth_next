//! Which names are a file's plain name: one that stays in the folder it is put in, on every system.

/// The longest plain name in bytes. File systems take 255, and a file being written has a suffix after its name.
const LONGEST: usize = 240;

/// Whether `name` names a file in its folder and nothing else: no separator, volume, pattern or control character, not
/// `.` or `..`, no last dot or space (Windows drops them) and no Windows device. The answer is the same on every
/// system, so machines that play together agree on it.
pub fn is_plain_file_name(name: &[u8]) -> bool {
    let bad = |c: &u8| c.is_ascii_control() || b"/\\:*?\"<>|".contains(c);
    (1..=LONGEST).contains(&name.len())
        && !name.iter().any(bad)
        && !name.ends_with(b".")
        && !name.ends_with(b" ")
        && !is_device(name)
}

/// Whether Windows takes the name for a device, which it does with any extension after it.
fn is_device(name: &[u8]) -> bool {
    let stem = name.split(|&c| c == b'.').next().unwrap_or_default().trim_ascii_end().to_ascii_uppercase();
    if matches!(stem.as_slice(), b"CON" | b"PRN" | b"AUX" | b"NUL" | b"CONIN$" | b"CONOUT$") {
        return true;
    }
    // (Windows counts the superscript digits 1 to 3 as well)
    let port = stem.strip_prefix(b"COM").or_else(|| stem.strip_prefix(b"LPT"));
    port.is_some_and(|n| matches!(n, [b'0'..=b'9'] | [0xb9 | 0xb2 | 0xb3] | [0xc2, 0xb9 | 0xb2 | 0xb3]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_that_stays_in_its_folder_is_plain() {
        let longest = vec![b'a'; LONGEST];
        let plain: [&[u8]; 9] = [
            b"AutoSave 2026.12.23 - 10h.11m.12s.ees",
            "Émile's 2. Spiel.ees".as_bytes(),
            b".hidden",
            b"a..b",
            b" a",
            b"console.ees",
            b"COM10.ees",
            b"COM.ees",
            &longest,
        ];
        for name in plain {
            assert!(is_plain_file_name(name), "{}", name.escape_ascii());
        }
        let long = vec![b'a'; LONGEST + 1];
        let other: [&[u8]; 28] = [
            b"",
            b".",
            b"..",
            b" ",
            b"a.",
            b"a ",
            b"a.ees ",
            b"..\\a.ees",
            b"../a.ees",
            b"a\\b.ees",
            b"a/b.ees",
            b"\\a.ees",
            b"/a.ees",
            b"C:a.ees",
            b"a.ees:b",
            b"a*.ees",
            b"a?.ees",
            b"a\0.ees",
            b"a\n.ees",
            b"a\x7f.ees",
            b"CON",
            b"con.ees",
            b"Nul .ees",
            b"aux.a.ees",
            b"COM1.ees",
            b"lpt9",
            "COM\u{b9}.ees".as_bytes(),
            &long,
        ];
        for name in other {
            assert!(!is_plain_file_name(name), "{}", name.escape_ascii());
        }
    }
}

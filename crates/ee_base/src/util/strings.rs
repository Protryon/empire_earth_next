//! The game's language strings (data lane round 1): the table `UResourceFile::GetString` reads, generated from
//! Language.rc by `tools/lang_strings.py` into `language_strings.rs` (it replaced the generated
//! `LanguageStrings.cpp`). Each string is UTF-8 (decision D6) and is stored with a closing NUL; an empty rc string is
//! missing, as LoadStringA's 0 was.

use crate::util::language_strings::{LANGUAGE, STRINGS};

/// The text of string `id` (without its closing NUL), or `None` when the table has no such string.
pub fn resource_string(id: u16) -> Option<&'static str> {
    STRINGS.binary_search_by_key(&id, |&(key, _)| key).ok().map(|i| &STRINGS[i].1[..STRINGS[i].1.len() - 1])
}

/// The strings' Windows LANGID, or 0 when the table is empty (the caller then asks the system).
pub fn resource_strings_language() -> u16 {
    if STRINGS.is_empty() {
        0
    } else {
        LANGUAGE
    }
}

/// `UResourceFile::GetString`'s text of string `id`: at most 4,499 bytes (its 4,500-byte buffer), `None` when missing.
pub fn resource_string_for_get(id: u16) -> Option<Vec<u8>> {
    let text = resource_string(id)?.as_bytes();
    let mut out = text[..text.len().min(4499)].to_vec();
    out.push(0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a 64 over every row (the id little-endian, the bytes, the NUL), as the generated C++ table gave it
    /// (`LanguageStrings.cpp` at 307aea23, decoded from its C literals: 3,773 strings), plus the strings added since
    /// in Language.rc: 33176 "Filter..." (the trigger editor's effect palette), 33177 "%s (computer): difficulty
    /// changed to %s" and 33178 "%s (computer): AI changed to %s (%s)" (port: a computer's difficulty or AI changed in
    /// the game, %s its civilization), 33179 "Lock Difficulty" (port: the LAN lobby's option), 33180 "Fastest"
    /// (port: the fifth game speed).
    #[test]
    fn table_equals_the_cpp_table() {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &(id, text) in STRINGS.iter() {
            for &b in id.to_le_bytes().iter().chain(text.as_bytes()) {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        assert_eq!(STRINGS.len(), 3778);
        assert_eq!(h, 0x01e7_0e77_a32c_ccd2);
    }

    #[test]
    fn get_string_text_is_cut_at_4499_bytes() {
        let &(id, text) = STRINGS.iter().max_by_key(|(_, text)| text.len()).unwrap();
        let got = resource_string_for_get(id).unwrap();
        assert_eq!(got.len(), (text.len() - 1).min(4499) + 1);
        assert_eq!(got.last(), Some(&0));
        assert_eq!(&got[..got.len() - 1], &text.as_bytes()[..got.len() - 1]);
        let missing = (0..=u16::MAX).find(|&i| resource_string(i).is_none()).unwrap();
        assert!(resource_string_for_get(missing).is_none());
    }

    #[test]
    fn sorted_terminated_and_nonempty() {
        for w in STRINGS.windows(2) {
            assert!(w[0].0 < w[1].0);
        }
        for &(_, text) in STRINGS.iter() {
            assert!(text.len() > 1 && text.ends_with('\0') && !text[..text.len() - 1].contains('\0'));
        }
    }

    #[test]
    fn lookups() {
        assert_eq!(resource_string(0), Some("FONTS"));
        assert_eq!(resource_string(2), Some("Times New Roman"));
        assert_eq!(resource_string(8556), Some("The player\u{2019}s current game status"));
        assert_eq!(resource_string(7), None);
        assert_eq!(resource_string(u16::MAX), None);
        assert_eq!(resource_string(1), Some("Arial"));
        assert_eq!(resource_strings_language(), 0x409);
    }
}

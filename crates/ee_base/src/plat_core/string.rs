//! The byte-string and multibyte string functions the game's text is written on, over UTF-8
//! (`utf8.rs`, decision D6) on every system: one implementation, no C runtime locale or code page behind it. The
//! functions keep the MSVC `_mbs*` contracts (a "character" is one code point, a stray byte one character of
//! its own); the case-insensitive compares fold like the UCRT's `_stricmp`/`_mbsicmp` did for ASCII (to lower case:
//! `'_'` sorts before the letters) and fold the rest of Unicode's simple mapping with it.

use crate::plat_core::utf8;

/// `wchar_t`: UTF-16 units on Windows, UTF-32 elsewhere.
#[cfg(windows)]
pub type WChar = u16;
#[cfg(not(windows))]
pub type WChar = i32;

/// The text before its first NUL (all of it without one).
fn text(s: &[u8]) -> &[u8] {
    let end = s.iter().position(|&b| b == 0).unwrap_or(s.len());
    &s[..end]
}

// ---- byte strings

/// `_stricmp` / `_mbsicmp`: the case-folded comparison (negative, 0, positive).
pub fn compare_ignore_case(left: &[u8], right: &[u8]) -> i32 {
    utf8::compare_folded(text(left), text(right))
}

// ---- multibyte strings (UTF-8)

/// `_mbslen`: the characters before the terminator.
pub fn char_count(s: &[u8]) -> usize {
    utf8::char_len(text(s))
}

/// `_mbsinc`: the byte offset of the next character, including one step over a present NUL.
pub fn next_char(current: &[u8]) -> usize {
    utf8::next(current, 0)
}

/// `_mbsninc`: the byte offset `characters` characters on, stopping at the terminator.
pub fn skip_chars(current: &[u8], characters: usize) -> usize {
    utf8::bytes_of_chars(text(current), characters)
}

/// `_mbscmp`: the byte-order comparison (-1, 0, 1).
pub fn compare(left: &[u8], right: &[u8]) -> i32 {
    utf8::compare(text(left), text(right)).signum()
}

/// `_mbslwr`: lower-cases the text before the terminator in place.
pub fn make_lowercase(s: &mut [u8]) {
    let n = text(s).len();
    utf8::map_in_place(&mut s[..n], utf8::fold);
}

/// `_ismbcspace`.
pub fn is_space(character: u32) -> bool {
    utf8::is_space(character)
}

/// `_ismbcdigit`.
pub fn is_digit(character: u32) -> bool {
    utf8::is_digit(character)
}

/// `_ismbblead`: a UTF-8 lead byte.
pub fn is_lead_byte(byte: u32) -> bool {
    byte <= 0xFF && utf8::is_lead(byte as u8)
}

// ---- code points

/// The character at the start of `text` and its byte count: (0, 0) at the terminator or the end.
pub fn decode_char(s: &[u8]) -> (u32, usize) {
    let s = text(s);
    if s.is_empty() {
        (0, 0)
    } else {
        utf8::decode(s)
    }
}

/// The Windows-1252 byte of a character, `None` when the code page has none.
pub fn cp1252_byte_of(character: u32) -> Option<u8> {
    utf8::codepoint_to_cp1252(character)
}

#[cfg(test)]
#[path = "string_tests.rs"]
mod tests;

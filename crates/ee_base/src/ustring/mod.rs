//! The game's text as bytes: [`ByteText`], the saved form of a text (`fileio.rs`), the paths the game started from
//! (`startup.rs`), and the searches, splits and comparisons of the original string classes.
//!
//! The searches work on a text's bytes up to its length. The comparison is the original's `strcmp`: a NUL inside a
//! text ends it.
//!
//! Goldens: `golden_us.txt` (the searches, replayed by `golden.rs`), `golden_store.txt` and `golden_wide.txt` (every
//! member of the two classes, `UString` and `UWideString`, as far as it works on text alone, replayed by
//! `golden_texts.rs`), all traces of the original classes.

mod byte_text;
mod fileio;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_texts;
mod startup;

pub use byte_text::ByteText;
pub use fileio::{load_text, load_wide_text, save_wide_text};
pub use startup::{set_startup_paths, startup_path};

use std::cmp::Ordering;

/// Borrow the prefix before the first NUL, or the entire slice if unterminated.
pub fn until_nul(bytes: &[u8]) -> &[u8] {
    std::ffi::CStr::from_bytes_until_nul(bytes).map_or(bytes, std::ffi::CStr::to_bytes)
}

/// The order of two C strings, by unsigned bytes: a NUL inside a text ends it.
pub fn compare(a: &[u8], b: &[u8]) -> Ordering {
    until_nul(a).cmp(until_nul(b))
}

/// The first position at or after `start` where `needle` occurs.
pub fn find(text: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    let rest = text.get(start..)?;
    if needle.is_empty() {
        return Some(start);
    }
    rest.windows(needle.len()).position(|part| part == needle).map(|at| start + at)
}

/// The last position where `needle` occurs and ends at or before `end` (the text's end when that is past it).
pub fn find_backwards(text: &[u8], needle: &[u8], end: usize) -> Option<usize> {
    let head = &text[..end.min(text.len())];
    if needle.is_empty() {
        return Some(head.len());
    }
    head.windows(needle.len()).rposition(|part| part == needle)
}

/// Whether `byte` splits a text: one of `separators`, or a NUL or the text's end (0 here) when there are any.
fn is_separator(separators: &[u8], byte: u8) -> bool {
    if byte == 0 {
        !separators.is_empty()
    } else {
        separators.contains(&byte)
    }
}

/// `UString::Tokenize`: the parts between separators, empty ones skipped.
pub fn tokenize<'a>(text: &'a [u8], separators: &[u8]) -> Vec<&'a [u8]> {
    text.split(|&byte| is_separator(separators, byte)).filter(|token| !token.is_empty()).collect()
}

/// `UString::NestedTokenize`: as [`tokenize`], but separators inside brackets (`open`, `close`; the same byte for
/// quotes) do not split, and a token wholly in brackets loses them.
pub fn nested_tokenize<'a>(text: &'a [u8], separators: &[u8], open: u8, close: u8) -> Vec<&'a [u8]> {
    let mut tokens = Vec::new();
    let (mut depth, mut start) = (0u32, None);
    for (i, byte) in text.iter().copied().chain([0]).enumerate() {
        let Some(from) = start else {
            if !is_separator(separators, byte) {
                start = Some(i);
                if byte == open {
                    depth = 1;
                }
            }
            continue;
        };
        if byte == open && (close != open || depth == 0) {
            depth += 1;
        } else if byte == close && depth > 0 {
            depth -= 1;
        }
        if depth == 0 && (is_separator(separators, byte) || i == text.len()) {
            let mut token = &text[from..i];
            if let Some(inner) = token.strip_prefix(&[open]).and_then(|t| t.strip_suffix(&[close])) {
                token = inner;
            }
            if !token.is_empty() {
                tokens.push(token);
            }
            start = None;
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_and_find_backwards() {
        assert_eq!(find(b"abcabc", b"bc", 0), Some(1));
        assert_eq!(find(b"abcabc", b"bc", 2), Some(4));
        assert_eq!(find(b"abcabc", b"x", 0), None);
        assert_eq!(find(b"abc", b"", 2), Some(2));
        assert_eq!(find(b"abc", b"a", 9), None);
        assert_eq!(find_backwards(b"abcabc", b"bc", 6), Some(4));
        assert_eq!(find_backwards(b"abcabc", b"bc", 3), Some(1));
        assert_eq!(find_backwards(b"ab", b"abc", 9), None);
    }

    #[test]
    fn comparisons_are_of_unsigned_bytes_and_stop_at_a_nul() {
        assert_eq!(compare(b"a", b"b"), Ordering::Less);
        assert_eq!(compare(b"\xe9", b"a"), Ordering::Greater);
        assert_eq!(compare(b"a\0b", b"a\0c"), Ordering::Equal);
        assert_eq!(compare(b"a", b"ab"), Ordering::Less);
    }

    #[test]
    fn tokenizers() {
        assert_eq!(tokenize(b" a,bc ", b" ,"), [&b"a"[..], b"bc"]);
        assert_eq!(tokenize(b"", b" "), [] as [&[u8]; 0]);
        assert_eq!(nested_tokenize(b"a (b c) \"d e\"", b" ", b'(', b')'), [&b"a"[..], b"b c", b"\"d", b"e\""]);
        assert_eq!(nested_tokenize(b"\"d e\" f", b" ", b'"', b'"'), [&b"d e"[..], b"f"]);
    }
}

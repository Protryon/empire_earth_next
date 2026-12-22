//! The game's text as bytes: [`ByteText`], the saved form of a text (`fileio.rs`), the paths the game started from
//! (`startup.rs`), and the searches, splits and comparisons of the original string classes.
//!
//! The searches work on a text's bytes up to its length. The comparisons are the original's `strncmp`: a NUL inside
//! a text ends them. Positions are the original's 32-bit `unsigned long`, which wraps.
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

use std::ffi::c_int;

/// Borrow the prefix before the first NUL, or the entire slice if unterminated.
pub fn until_nul(bytes: &[u8]) -> &[u8] {
    std::ffi::CStr::from_bytes_until_nul(bytes).map_or(bytes, std::ffi::CStr::to_bytes)
}

/// `strcmp`'s sign.
pub fn compare(a: &[u8], b: &[u8]) -> c_int {
    compare_count(a, b, usize::MAX)
}

/// `strncmp`'s sign over C strings' bytes (the terminator compares as 0).
fn compare_count(a: &[u8], b: &[u8], n: usize) -> c_int {
    for k in 0..n {
        let (x, y) = (a.get(k).copied().unwrap_or(0), b.get(k).copied().unwrap_or(0));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            break;
        }
    }
    0
}

/// `strncmp(a, b, n) == 0` over strings whose bytes past their slices read as the terminator.
fn strneq(a: &[u8], b: &[u8], n: u32) -> bool {
    for k in 0..n as usize {
        let (x, y) = (a.get(k).copied().unwrap_or(0), b.get(k).copied().unwrap_or(0));
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
    }
    true
}

/// `UString::Find`: the first position at or after `start` where `needle` occurs, `text.len()` when none.
pub fn find(text: &[u8], needle: &[u8], start: u32) -> u32 {
    let length = text.len() as u32;
    let needle_length = needle.len() as u32;
    if needle_length <= length.wrapping_sub(start) {
        let mut i = start;
        while i <= length.wrapping_sub(needle_length) {
            // past the terminator the original read outside the string (a start past the end with a needle longer
            // than the string): nothing there is a match
            if i > length {
                break;
            }
            if strneq(&text[i as usize..], needle, needle_length) {
                return i;
            }
            i = i.wrapping_add(1);
        }
    }
    length
}

/// `UString::FindBackwards`: the last position at or before `start` (clamped to the length) where `needle`
/// starts, `text.len()` when none.
pub fn find_backwards(text: &[u8], needle: &[u8], start: u32) -> u32 {
    let length = text.len() as u32;
    let start = start.min(length);
    let mut i = start.wrapping_sub(needle.len() as u32) as i32;
    while i >= 0 {
        if strneq(&text[i as usize..], needle, needle.len() as u32) {
            return i as u32;
        }
        i -= 1;
    }
    length
}

/// Whether the byte at `i` (the terminator at the end) is one of `separators`, as the original asked:
/// `separators.Find(<the byte as a C string>, 0) != separators.GetLength()`.
fn is_separator(separators: &[u8], byte: u8) -> bool {
    let needle: &[u8] = if byte == 0 { &[] } else { std::slice::from_ref(&byte) };
    find(separators, needle, 0) != separators.len() as u32
}

/// `UString::Tokenize`: the tokens between separators as (first, last) index pairs, empty tokens skipped.
pub fn tokenize(text: &[u8], separators: &[u8]) -> Vec<(u32, u32)> {
    let length = text.len() as u32;
    let mut tokens = Vec::new();
    let mut start = 0u32;
    let mut between = true;
    for i in 0..=length {
        let byte = text.get(i as usize).copied().unwrap_or(0);
        if between {
            if !is_separator(separators, byte) {
                between = false;
                start = i;
            }
        } else if is_separator(separators, byte) || i == length {
            tokens.push((start, i.wrapping_sub(1)));
            between = true;
        }
    }
    tokens
}

/// `UString::NestedTokenize`: as [`tokenize`], but separators inside brackets (`open`, `close`; the same byte for
/// quotes) do not split, and a token wholly in brackets loses them.
pub fn nested_tokenize(text: &[u8], separators: &[u8], open: u8, close: u8) -> Vec<(u32, u32)> {
    let length = text.len() as u32;
    let mut tokens = Vec::new();
    let (mut quoted, mut depth, mut start, mut between) = (false, 0u32, 0u32, true);
    let at = |i: u32| text.get(i as usize).copied().unwrap_or(0);
    for i in 0..=length {
        let byte = at(i);
        if between {
            if !is_separator(separators, byte) {
                between = false;
                start = i;
                quoted = byte == open;
                if quoted {
                    depth = 1;
                }
            }
        } else {
            if byte == open && (close != open || depth == 0) {
                depth = depth.wrapping_add(1);
            } else if byte == close && depth > 0 {
                depth -= 1;
            }
            if depth == 0 && (is_separator(separators, byte) || i == length) {
                let mut end = i.wrapping_sub(1);
                if quoted && at(end) == close {
                    start = start.wrapping_add(1);
                    end = end.wrapping_sub(1);
                }
                if start <= end {
                    tokens.push((start, end));
                }
                quoted = false;
                between = true;
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_and_find_backwards() {
        assert_eq!(find(b"abcabc", b"bc", 0), 1);
        assert_eq!(find(b"abcabc", b"bc", 2), 4);
        assert_eq!(find(b"abcabc", b"x", 0), 6);
        assert_eq!(find(b"abc", b"", 2), 2);
        assert_eq!(find(b"abc", b"a", 9), 3);
        assert_eq!(find_backwards(b"abcabc", b"bc", 6), 4);
        assert_eq!(find_backwards(b"abcabc", b"bc", 3), 1);
        assert_eq!(find_backwards(b"ab", b"abc", 9), 2);
    }

    #[test]
    fn comparisons_are_of_unsigned_bytes_and_stop_at_a_nul() {
        assert_eq!(compare(b"a", b"b"), -1);
        assert_eq!(compare(b"\xe9", b"a"), 1);
        assert_eq!(compare(b"a\0b", b"a\0c"), 0);
        assert_eq!(compare(b"a", b"ab"), -1);
        assert_eq!(compare_count(b"abc", b"abd", 2), 0);
    }

    #[test]
    fn tokenizers() {
        assert_eq!(tokenize(b" a,bc ", b" ,"), [(1, 1), (3, 4)]);
        assert_eq!(tokenize(b"", b" "), []);
        assert_eq!(nested_tokenize(b"a (b c) \"d e\"", b" ", b'(', b')'), [(0, 0), (3, 5), (8, 9), (11, 12)]);
        assert_eq!(nested_tokenize(b"\"d e\" f", b" ", b'"', b'"'), [(1, 3), (6, 6)]);
    }
}

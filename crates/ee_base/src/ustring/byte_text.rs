//! [`ByteText`]: text whose encoding nothing guarantees (file names, saved names, database and resource text).
//! It is normally UTF-8, but a player's file system, an old save or a modified table can hold anything, so it is
//! kept as the bytes that came in and is never converted on its way back out.

use std::ops::Deref;

use super::{load_text, save_wide_text, until_nul};
use crate::fs::{FsFile, FsWrite};
use crate::plat_core::utf8;

/// Owned text bytes without a NUL: whatever is stored ends at the source's first one, as in every file, save and
/// platform call that takes the text. A missing text is an `Option`, never a state of this type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ByteText(Vec<u8>);

impl ByteText {
    /// An empty text.
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// `source` up to its first NUL.
    pub fn from_bytes(source: &[u8]) -> Self {
        Self(until_nul(source).to_vec())
    }

    /// The text (no terminator).
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The number of characters: UTF-8 sequences, an invalid byte counting as one.
    pub fn char_count(&self) -> usize {
        utf8::char_len(&self.0)
    }

    /// Replaces the text with `source` up to its first NUL.
    pub fn assign_bytes(&mut self, source: &[u8]) {
        self.0.clear();
        self.append_bytes(source);
    }

    /// Appends `source` up to its first NUL.
    pub fn append_bytes(&mut self, source: &[u8]) {
        self.0.extend_from_slice(until_nul(source));
    }

    /// Changes the case of the characters whose other case is as long, so that the text keeps its length.
    pub fn change_case(&mut self, map: fn(u32) -> u32) {
        utf8::map_in_place(&mut self.0, map);
    }

    /// Empties the text.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Reads a saved text ([`load_text`]). The text is empty after a failure.
    pub fn load(&mut self, file: &mut dyn FsFile) -> crate::fs::Result<()> {
        load_text(file, &mut self.0)
    }

    /// Writes the text as [`ByteText::load`] reads it: the byte count with the terminator, the bytes, a NUL.
    pub fn save(&self, file: &mut dyn FsWrite) -> crate::fs::Result<()> {
        save_wide_text(file, &self.0)
    }
}

impl Deref for ByteText {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_ends_at_the_first_nul_of_every_source() {
        let mut text = ByteText::from_bytes(b"ab\0cd");
        assert_eq!(text.bytes(), b"ab");
        text.append_bytes(b"\xff\0x");
        assert_eq!((text.bytes(), text.len(), text.char_count()), (&b"ab\xff"[..], 3, 3));
        text.assign_bytes("h\u{e9}".as_bytes());
        assert_eq!((text.len(), text.char_count()), (3, 2));
        text.clear();
        assert_eq!(text, ByteText::new());
    }

    /// The class this replaced appended only into the room its buffer had left: 255 bytes for a default string.
    #[test]
    fn appending_never_truncates() {
        let mut text = ByteText::from_bytes(&[b'x'; 255]);
        text.append_bytes(b"\\");
        assert_eq!(text.len(), 256);
    }

    /// U+0130 and U+017F change length with their case: they stay, and so do invalid bytes.
    #[test]
    fn a_case_change_keeps_the_length() {
        let mut text = ByteText::from_bytes("aB\u{e9}\u{130}\u{17f}".as_bytes());
        text.append_bytes(b"\xff");
        let length = text.len();
        text.change_case(utf8::upper);
        assert_eq!(text.len(), length);
        assert!(text.starts_with("AB\u{c9}".as_bytes()) && text.ends_with(b"\xff"));
        text.change_case(utf8::fold);
        assert_eq!(text.len(), length);
        assert!(text.starts_with("ab\u{e9}".as_bytes()));
    }
}

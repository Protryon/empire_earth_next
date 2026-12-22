//! Simulation names and scenario text. An unallocated value ignores writes.
//! An allocated value owns bytes up to the first NUL. Save I/O uses the
//! byte-oriented legacy codec, including per-file Windows-1252 decoding.

use ee_base::fs::{FsFile, FsWrite};
use ee_base::plat_core::utf8;
use ee_base::ustring::{load_wide_text, save_wide_text, until_nul};

/// An owned text (None: unallocated).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WideText(Option<Vec<u8>>);

impl WideText {
    /// An unallocated text (writes do nothing).
    pub const fn null() -> Self {
        Self(None)
    }

    /// `UWideString()`: allocated and empty.
    pub fn new() -> Self {
        Self(Some(Vec::new()))
    }

    /// `UWideString(text)`: `bytes` up to their first NUL.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(Some(until_nul(bytes).to_vec()))
    }

    /// Whether the text is unallocated.
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }

    /// The text's bytes (none for an unallocated one).
    pub fn bytes(&self) -> &[u8] {
        self.0.as_deref().unwrap_or(&[])
    }

    /// The text's bytes, copied.
    pub fn bytes_vec(&self) -> Vec<u8> {
        self.bytes().to_vec()
    }

    /// `GetLength()`: the characters.
    pub fn length(&self) -> u32 {
        utf8::char_len(self.bytes()) as u32
    }

    /// `GetChecksum()`: the first `length` bytes (one per character) weighted by their place, times the length.
    pub fn checksum(&self) -> u32 {
        let length = self.length();
        let sum = self.bytes()[..length as usize]
            .iter()
            .zip(2u32..)
            .fold(0u32, |sum, (&byte, weight)| sum.wrapping_add((byte as i8 as i32 as u32).wrapping_mul(weight)));
        length.wrapping_mul(sum)
    }

    /// `operator=(const char*)`: `bytes` up to their first NUL (nothing for an unallocated text).
    pub fn assign_bytes(&mut self, bytes: &[u8]) {
        if let Some(text) = &mut self.0 {
            text.clear();
            text.extend_from_slice(until_nul(bytes));
        }
    }

    /// `operator=(const char*)` from a Rust `&str`.
    pub fn assign_str(&mut self, text: &str) {
        self.assign_bytes(text.as_bytes());
    }

    /// Appends `bytes` up to their first NUL (nothing for an unallocated text).
    pub fn append_bytes(&mut self, bytes: &[u8]) {
        if let Some(text) = &mut self.0 {
            text.extend_from_slice(until_nul(bytes));
        }
    }

    /// `operator=(const UWideString&)` (nothing when either is unallocated).
    pub fn assign(&mut self, src: &WideText) {
        if let Some(from) = &src.0 {
            self.assign_bytes(from);
        }
    }

    /// `Clear()`: empty, still allocated.
    pub fn clear(&mut self) {
        if let Some(text) = &mut self.0 {
            text.clear();
        }
    }

    /// `UWideString::Load(file)`: the byte size, then the bytes (converted as a loaded string is); on a failure the
    /// text is emptied. Nothing is read into an unallocated text.
    pub fn load(&mut self, file: &mut dyn FsFile) -> ee_base::fs::Result<()> {
        let Some(text) = &mut self.0 else { return Ok(()) };
        load_wide_text(file, text)
    }

    /// `UWideString::Save(file)`: the byte size, then the bytes. Nothing is written for an unallocated text.
    pub fn save(&self, file: &mut dyn FsWrite) -> ee_base::fs::Result<()> {
        let Some(text) = &self.0 else { return Ok(()) };
        save_wide_text(file, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unallocated_text_ignores_writes() {
        let mut t = WideText::null();
        t.assign_bytes(b"abc");
        assert!(t.is_null() && t.bytes().is_empty() && t.length() == 0);
        let mut u = WideText::new();
        u.assign(&t);
        assert!(!u.is_null() && u.bytes().is_empty());
    }

    #[test]
    fn writes_stop_at_the_first_nul_and_count_characters() {
        let mut t = WideText::from_bytes(b"ab\0cd");
        assert_eq!(t.bytes(), b"ab");
        t.assign_str("h\u{e9}llo");
        assert_eq!((t.bytes().len(), t.length()), (6, 5));
        let copy = t.clone();
        t.clear();
        assert!(t.bytes().is_empty() && !t.is_null());
        assert_eq!(copy.bytes(), "h\u{e9}llo".as_bytes());
    }

    /// Values from the trace of the original class (`ee_base/src/ustring/golden_wide.txt`, its `sum` lines). They go
    /// into the synchronization checksums, invalid bytes and all.
    #[test]
    fn the_checksum_is_the_original_classs() {
        for (text, checksum) in [
            (&b""[..], 0u32),
            (b",bbb", 5056),
            (b"b,A", 1764),
            (b"( ", 352),
            (b"A\xe9", 122),
            ("\u{e9}a(".as_bytes(), 15),
            ("\u{20ac}|261".as_bytes(), 730),
            ("a\u{20ac}\u{20ac}|858".as_bytes(), 4_294_949_418),
            (b"A|-58bb\xe2\x82\xac\xe2\x82\xac\xe9(", 4_294_966_625),
        ] {
            assert_eq!(WideText::from_bytes(text).checksum(), checksum, "{text:?}");
        }
        assert_eq!(WideText::null().checksum(), 0);
    }

    #[test]
    fn null_is_absent_but_an_empty_value_has_a_terminator() {
        let mut file = ee_base::fs::MemoryBuffer::new(32, true, 1);
        WideText::null().save(&mut file).unwrap();
        assert!(file.contents().is_empty());
        WideText::new().save(&mut file).unwrap();
        assert_eq!(file.contents(), [1, 0, 0, 0, 0]);
        file.rewind();
        let mut null = WideText::null();
        null.load(&mut file).unwrap();
        assert!(null.is_null());
        let mut loaded = WideText::from_bytes(b"old");
        loaded.load(&mut file).unwrap();
        assert_eq!(loaded, WideText::new());
    }

    #[test]
    fn each_save_decodes_with_its_own_text_mode() {
        use ee_base::fs::{MemoryBuffer, TextDecoding};
        let mut text = WideText::new();
        let mut file = MemoryBuffer::new(32, true, 1);
        WideText::from_bytes("é".as_bytes()).save(&mut file).unwrap();
        for (mode, expected) in [(TextDecoding::Windows1252, "\u{c3}\u{a9}"), (TextDecoding::Auto, "é")] {
            file.rewind();
            file.set_text_decoding(mode);
            text.load(&mut file).unwrap();
            assert_eq!(text.bytes(), expected.as_bytes());
        }
    }

    #[test]
    fn a_saved_text_loads_back() {
        let mut file = ee_base::fs::MemoryBuffer::new(64, true, 1);
        assert_eq!(WideText::from_bytes(b"Start").save(&mut file), Ok(()));
        file.rewind();
        let mut back = WideText::new();
        assert_eq!(back.load(&mut file), Ok(()));
        assert_eq!(back.bytes(), b"Start");
    }
}

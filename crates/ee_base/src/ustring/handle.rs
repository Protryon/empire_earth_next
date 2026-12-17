//! The owned strings: [`UString`] (bytes, the original `UString`) and [`UWideString`] (UTF-8 measured in
//! characters, the original `UWideString`). Each owns its storage (`record.rs`, `wide.rs`: the buffer, its lengths
//! and its capacity, whose rules the goldens pin) and frees it on drop; `Clone` is a deep copy.
//!
//! A string is one pointer wide (a boxed record or none), because the game still keeps strings in memory laid out
//! as the original objects were (`gamecpp` records, Graphics Engine strings). All-zero memory is a valid string:
//! an *unallocated* one, which reads as empty (length 0, capacity 0, no text pointer). The first write to an
//! unallocated string allocates it as [`UString::new`] (or [`UWideString::new`]) would.

use std::borrow::Cow;
use std::ffi::{c_char, CStr};
use std::ptr;
use std::sync::{LazyLock, RwLock};

use crate::fs::{FsFile, FsWrite};
use crate::ustring::fileio::{ustring_load, ustring_save, uwstring_load, uwstring_save};
use crate::ustring::record::{CopySpan, Record};
use crate::ustring::wide::WideRecord;

/// An owned byte string with the original `UString`'s capacity rules: assigning grows the buffer, appending
/// never does (it truncates to the room left).
#[repr(transparent)]
#[derive(Debug)]
pub struct UString(Option<Box<Record>>);

impl UString {
    /// An unallocated string (what zeroed memory holds): empty until written.
    pub const fn unallocated() -> Self {
        UString(None)
    }
    /// Whether the string has storage (an [`UString::unallocated`] one has none).
    pub fn is_allocated(&self) -> bool {
        self.0.is_some()
    }
    /// `UString()`: empty, the default capacity (256 bytes).
    pub fn new() -> Self {
        UString(Some(Box::new(Record::new())))
    }
    /// `UString(capacity)`: empty, `capacity` bytes (the terminator included).
    pub fn with_capacity(capacity: u32) -> Self {
        UString(Some(Box::new(Record::with_capacity(capacity))))
    }
    /// `UString(text)`: the bytes up to the first NUL, sized to fit.
    pub fn from_bytes(source: &[u8]) -> Self {
        UString(Some(Box::new(Record::from_bytes(source))))
    }
    /// `UString(text)` from a Rust `&str`.
    pub fn from_str_bytes(source: &str) -> Self {
        Self::from_bytes(source.as_bytes())
    }

    fn rec(&self) -> Option<&Record> {
        self.0.as_deref()
    }
    fn rec_mut(&mut self) -> &mut Record {
        self.0.get_or_insert_with(|| Box::new(Record::new()))
    }
    fn read<R>(&self, read: impl FnOnce(&Record) -> R) -> R {
        match self.rec() {
            Some(r) => read(r),
            None => read(&Record::blank()),
        }
    }

    /// The NUL-terminated text, valid until the next write (null when unallocated): only for `ee_render`'s GE
    /// strings, which still read through it; use [`UString::as_cstr`] or [`UString::bytes`].
    pub fn as_ptr(&self) -> *const c_char {
        self.rec().map_or(ptr::null(), |r| if r.buf().is_empty() { ptr::null() } else { r.buf().as_ptr().cast() })
    }
    /// `GetLength()`.
    pub fn length(&self) -> u32 {
        self.rec().map_or(0, |r| r.length)
    }
    /// `GetAllocatedLength()`.
    pub fn capacity(&self) -> u32 {
        self.rec().map_or(0, |r| r.capacity)
    }
    /// The text up to the terminator.
    pub fn bytes(&self) -> &[u8] {
        self.rec().map_or(&[], Record::as_bytes)
    }
    /// The bytes up to the length (which a case change or a load can leave past an inner NUL).
    pub fn text_bytes(&self) -> &[u8] {
        self.rec().map_or(&[], Record::text_bytes)
    }
    /// The text up to the terminator as a `CStr`.
    pub fn as_cstr(&self) -> &CStr {
        self.rec().map_or(c"", Record::as_cstr)
    }
    /// Lossy UTF-8 view of the text.
    pub fn as_str_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self.bytes())
    }
    /// The byte at `index`, 0 outside the length (the original's `operator[]`).
    pub fn at(&self, index: i32) -> i8 {
        self.read(|r| r.at(index))
    }
    /// `SizeOf`: the capacity plus the three members.
    pub fn size_of_record(&self) -> u32 {
        self.read(Record::size_of_record)
    }
    /// `GetBytesUsedToSave`: a 4-byte length, the text and its terminator.
    pub fn bytes_to_save(&self) -> u32 {
        self.read(Record::bytes_to_save)
    }

    /// Copies `source` (the original's assignment); an unallocated source changes nothing.
    pub fn assign(&mut self, source: &UString) {
        if let Some(src) = source.rec() {
            self.rec_mut().assign_from(src);
        }
    }
    /// Replaces the text with the bytes of `source` up to its first NUL.
    pub fn assign_bytes(&mut self, source: &[u8]) {
        self.rec_mut().assign_bytes(source);
    }
    /// Replaces the text with `source`.
    pub fn assign_str(&mut self, source: &str) {
        self.assign_bytes(source.as_bytes());
    }
    /// Appends `source`, truncated to the room left; an unallocated source changes nothing.
    pub fn append(&mut self, source: &UString) {
        if let Some(src) = source.rec() {
            self.rec_mut().append_from(src);
        }
    }
    /// Appends the bytes of `source`, truncated to the room left.
    pub fn append_bytes(&mut self, source: &[u8]) {
        self.rec_mut().append_bytes(source);
    }
    /// Appends `source`, truncated to the room left.
    pub fn append_str(&mut self, source: &str) {
        self.append_bytes(source.as_bytes());
    }
    /// `ToUpper` (`upper`) or `ToLower`, in place (the length is not measured again).
    pub fn change_case(&mut self, upper: bool) {
        if let Some(r) = self.0.as_deref_mut() {
            r.change_case(upper);
        }
    }
    /// Empties the string, keeping its buffer.
    pub fn clear(&mut self) {
        if let Some(r) = self.0.as_deref_mut() {
            r.clear();
        }
    }
    /// `Compact`: a buffer of exactly the length plus the terminator.
    pub fn compact(&mut self) {
        self.rec_mut().compact();
    }
    /// `Copy(const UString&, start, count, destination, resize)`.
    pub fn copy_from(&mut self, source: &UString, span: CopySpan, resize: bool) {
        let blank = Record::blank();
        self.rec_mut().copy_from(source.rec().unwrap_or(&blank), span, resize);
    }
    /// `Copy(const char*, start, count, destination, resize)`.
    pub fn copy_bytes(&mut self, source: &[u8], span: CopySpan, resize: bool) {
        self.rec_mut().copy_bytes(source, span, resize);
    }
    /// `GetSubstring(start, length)`.
    pub fn substring(&self, start: u32, length: u32) -> UString {
        UString(Some(Box::new(self.read(|r| r.substring(start, length)))))
    }
    /// `GetIndexedSubstring(first, last)`: the bytes from `first` through `last`.
    pub fn indexed_substring(&self, first: u32, last: u32) -> UString {
        UString(Some(Box::new(self.read(|r| r.indexed_substring(first, last)))))
    }
    /// A new string: this one followed by `right`.
    pub fn concat(&self, right: &UString) -> UString {
        UString(Some(Box::new(self.read(|l| right.read(|r| l.concat(r))))))
    }
    /// A new string: this one followed by the bytes of `right`.
    pub fn concat_bytes(&self, right: &[u8]) -> UString {
        UString(Some(Box::new(self.read(|l| l.concat_bytes(right)))))
    }
    /// `sprintf` into the string: adopts the formatted bytes, growing the buffer if needed.
    pub fn format_bytes(&mut self, formatted: &[u8]) {
        self.rec_mut().format_bytes(formatted);
    }
    /// `Load`: the stored length, then the text; on a failure the string is emptied. The file's status.
    pub fn load(&mut self, file: &mut dyn FsFile) -> i32 {
        ustring_load(self.rec_mut(), file)
    }
    /// `Save`: the length with the terminator, then the text and its terminator. The file's status.
    pub fn save(&self, file: &mut dyn FsWrite) -> i32 {
        self.read(|r| ustring_save(r, file))
    }
}

impl Default for UString {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for UString {
    /// `UString(const UString&)`: the source's length and capacity, its text.
    fn clone(&self) -> Self {
        UString(self.rec().map(|r| Box::new(r.clone_record())))
    }
}

/// `gStartupVolume` (`directory` false) and `gStartupDirectory` (true): `UString(256)`s for the process.
static STARTUP_PATHS: LazyLock<[RwLock<UString>; 2]> =
    LazyLock::new(|| [RwLock::new(UString::with_capacity(256)), RwLock::new(UString::with_capacity(256))]);

/// A copy of the startup volume (`false`) or directory (`true`).
pub fn startup_path(directory: bool) -> UString {
    STARTUP_PATHS[usize::from(directory)].read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Replaces the startup volume (`false`) or directory (`true`).
pub fn set_startup_path(directory: bool, value: UString) {
    *STARTUP_PATHS[usize::from(directory)].write().unwrap_or_else(|e| e.into_inner()) = value;
}

// ------------------------------------------------------------------------------------------- UWideString

/// An owned UTF-8 string measured in characters, with the original `UWideString`'s capacity rules.
#[repr(transparent)]
#[derive(Debug)]
pub struct UWideString(Option<Box<WideRecord>>);

impl UWideString {
    /// An unallocated string (what zeroed memory holds): empty until written.
    pub const fn unallocated() -> Self {
        UWideString(None)
    }
    /// Whether the string has storage.
    pub fn is_allocated(&self) -> bool {
        self.0.is_some()
    }
    /// `UWideString()`: empty, the default capacity.
    pub fn new() -> Self {
        UWideString(Some(Box::new(WideRecord::new())))
    }
    /// `UWideString(characters)`: room for `characters` two-byte characters and the terminator.
    pub fn with_characters(characters: u32) -> Self {
        UWideString(Some(Box::new(WideRecord::with_characters(characters))))
    }
    /// `UWideString(text)`: the bytes up to the first NUL.
    pub fn from_bytes(source: &[u8]) -> Self {
        UWideString(Some(Box::new(WideRecord::from_bytes(source))))
    }
    /// `UWideString(text)` from a Rust `&str`.
    pub fn from_str_bytes(source: &str) -> Self {
        Self::from_bytes(source.as_bytes())
    }

    fn rec(&self) -> Option<&WideRecord> {
        self.0.as_deref()
    }
    fn rec_mut(&mut self) -> &mut WideRecord {
        self.0.get_or_insert_with(|| Box::new(WideRecord::new()))
    }
    fn read<R>(&self, read: impl FnOnce(&WideRecord) -> R) -> R {
        match self.rec() {
            Some(r) => read(r),
            None => read(&WideRecord::blank()),
        }
    }

    /// The NUL-terminated text, valid until the next write (null when unallocated): only for `ee_render`'s GE
    /// strings, which still read through it; use [`UWideString::as_cstr`] or [`UWideString::bytes`].
    pub fn as_ptr(&self) -> *const c_char {
        self.rec().map_or(ptr::null(), |r| if r.buf().is_empty() { ptr::null() } else { r.buf().as_ptr().cast() })
    }
    /// `GetLength()` (characters).
    pub fn length(&self) -> u32 {
        self.rec().map_or(0, |r| r.length)
    }
    /// `GetTCHARLength()` (bytes).
    pub fn byte_length(&self) -> u32 {
        self.rec().map_or(0, |r| r.byte_length)
    }
    /// The bytes allocated.
    pub fn capacity(&self) -> u32 {
        self.rec().map_or(0, |r| r.capacity)
    }
    /// The text up to the terminator.
    pub fn bytes(&self) -> &[u8] {
        self.rec().map_or(&[], WideRecord::as_bytes)
    }
    /// The text up to the terminator as a `CStr`.
    pub fn as_cstr(&self) -> &CStr {
        self.rec().map_or(c"", WideRecord::as_cstr)
    }
    /// Lossy UTF-8 view of the text.
    pub fn as_str_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self.bytes())
    }
    /// The first byte of character `index`, 0 outside the length (the original's `operator[]`).
    pub fn at(&self, index: i32) -> i8 {
        self.read(|r| r.at(index))
    }
    /// `Find(const UWideString&, start)`: the character index, the length when not found.
    pub fn find(&self, needle: &UWideString, start: u32) -> u32 {
        self.read(|r| needle.read(|n| r.find_wide(n, start)))
    }
    /// `Find(const char*, start)`.
    pub fn find_bytes(&self, needle: &[u8], start: u32) -> u32 {
        self.read(|r| r.find_bytes(needle, start))
    }
    /// `GetBytesUsedToSave`.
    pub fn bytes_to_save(&self) -> u32 {
        self.read(WideRecord::bytes_to_save)
    }
    /// `GetExportSize`: a 4-byte size, the bytes and a 2-byte terminator.
    pub fn export_size(&self) -> u32 {
        self.read(WideRecord::export_size)
    }
    /// `Export` into `out` (at least [`UWideString::export_size`] bytes).
    pub fn export(&self, out: &mut [u8]) {
        self.read(|r| r.export(out));
    }
    /// `GetChecksum`'s value.
    pub fn checksum(&self) -> u32 {
        self.read(WideRecord::checksum)
    }
    /// `GetIndexedSubstring(first, last)`: characters `first` through `last`, keeping the tail's lengths.
    pub fn indexed_substring(&self, first: u32, last: u32) -> UWideString {
        UWideString(Some(Box::new(self.read(|r| r.indexed_substring(first, last)))))
    }
    /// `Tokenize`: the tokens between separator characters as `(first, last)` character pairs.
    pub fn tokenize(&self, separators: &UWideString) -> Vec<(u32, u32)> {
        self.read(|r| separators.read(|s| r.tokenize(s)))
    }

    /// Copies `source` (the original's assignment); an unallocated source changes nothing.
    pub fn assign(&mut self, source: &UWideString) {
        if let Some(src) = source.rec() {
            self.rec_mut().assign_from(src);
        }
    }
    /// Replaces the text with the bytes of `source` up to its first NUL.
    pub fn assign_bytes(&mut self, source: &[u8]) {
        self.rec_mut().assign_bytes(source);
    }
    /// Replaces the text with `source`.
    pub fn assign_str(&mut self, source: &str) {
        self.assign_bytes(source.as_bytes());
    }
    /// `CopyString(const UWideString&, count)`: the first `count` characters.
    pub fn copy_from(&mut self, source: &UWideString, count: u32) {
        let blank = WideRecord::blank();
        self.rec_mut().copy_from(source.rec().unwrap_or(&blank), count);
    }
    /// `CopyString(const char*, count)`.
    pub fn copy_bytes(&mut self, source: &[u8], count: u32) {
        self.rec_mut().copy_bytes(source, count);
    }
    /// Appends the bytes of `source`.
    pub fn append_bytes(&mut self, source: &[u8]) {
        self.rec_mut().append_bytes(source);
    }
    /// Appends `source`.
    pub fn append_str(&mut self, source: &str) {
        self.append_bytes(source.as_bytes());
    }
    /// `InsertString`: `source` at character `position`, the old tail kept unless `replace`.
    pub fn insert_bytes(&mut self, source: &[u8], position: u32, replace: bool) {
        self.rec_mut().insert_bytes(source, position, replace);
    }
    /// `InsertString` from a Rust `&str`.
    pub fn insert_str(&mut self, source: &str, position: u32, replace: bool) {
        self.insert_bytes(source.as_bytes(), position, replace);
    }
    /// `Clear`: empty, the buffer kept.
    pub fn clear(&mut self) {
        if let Some(r) = self.0.as_deref_mut() {
            r.clear();
        }
    }
    /// `Reallocate`: an empty buffer of `size + 1` bytes.
    pub fn reallocate(&mut self, size: u32) {
        self.rec_mut().reallocate(size);
    }
    /// `Import`: a size and that many bytes (`Export`'s form). The bytes consumed.
    pub fn import_bytes(&mut self, data: &[u8]) -> u32 {
        self.rec_mut().import_bytes(data)
    }
    /// `sprintf` into the string: adopts the formatted bytes, growing the buffer if needed.
    pub fn format_bytes(&mut self, formatted: &[u8]) {
        self.rec_mut().format_bytes(formatted);
    }
    /// `Load`: the byte size, then the bytes; on a failure the string is cleared. The file's status.
    pub fn load(&mut self, file: &mut dyn FsFile) -> i32 {
        uwstring_load(self.rec_mut(), file)
    }
    /// `Save`: the byte size (without the terminator's), then the bytes. The file's status.
    pub fn save(&self, file: &mut dyn FsWrite) -> i32 {
        self.read(|r| uwstring_save(r, file))
    }
}

impl Default for UWideString {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for UWideString {
    /// `UWideString(const UWideString&)`.
    fn clone(&self) -> Self {
        UWideString(self.rec().map(|r| Box::new(r.clone_record())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_owns_its_record() {
        let s = UString::from_bytes(b"abc");
        assert_eq!(s.bytes(), b"abc");
        assert_eq!((s.length(), s.capacity()), (3, 4));
        let c = s.clone();
        drop(s);
        assert_eq!(c.bytes(), b"abc");
        assert_eq!(std::mem::size_of::<UString>(), std::mem::size_of::<usize>());
    }

    #[test]
    fn an_unallocated_string_reads_empty_and_allocates_on_write() {
        // the goldens leave their own default capacity behind: set the game's
        let _g = crate::ustring::GOLDEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::ustring::set_default_allocation(256);
        let mut s = UString::unallocated();
        assert!(!s.is_allocated() && s.bytes().is_empty());
        assert_eq!((s.length(), s.capacity(), s.bytes_to_save()), (0, 0, 5));
        assert!(!s.clone().is_allocated());
        s.append_str("ab");
        assert_eq!((s.bytes(), s.capacity()), (&b"ab"[..], 256));
        let mut t = UString::from_bytes(b"x");
        t.assign(&UString::unallocated());
        assert_eq!(t.bytes(), b"x");
    }

    #[test]
    fn the_startup_paths_are_copies() {
        let mut copy = startup_path(true);
        assert!(copy.is_allocated());
        let before = copy.bytes().to_vec();
        copy.append_str("\\ELSEWHERE\\");
        assert_eq!(startup_path(true).bytes(), before);
    }

    #[test]
    fn a_wide_string_owns_its_record() {
        let s = UWideString::from_bytes("a\u{e9}".as_bytes());
        assert_eq!(s.bytes(), "a\u{e9}".as_bytes());
        assert_eq!((s.length(), s.byte_length()), (2, 3));
        let c = s.clone();
        drop(s);
        assert_eq!(c.bytes(), "a\u{e9}".as_bytes());
        assert_eq!(std::mem::size_of::<UWideString>(), std::mem::size_of::<usize>());
        let mut n = UWideString::unallocated();
        assert_eq!((n.length(), n.checksum(), n.bytes_to_save()), (0, 0, 5));
        n.append_str("hi");
        assert_eq!(n.bytes(), b"hi");
    }
}

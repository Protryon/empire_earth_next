//! The `UWideString`s the messages' bodies build and read (ee_base ustring, one pointer wide, at game record
//! addresses): what were EEMessage.cpp's string cases (StrNew1K, StrLength, the formats and appends, the chat
//! texts) and the chat log's lines (`gUserInterface->AddChatLogEntry`, ee/EEUserInterface.h: a 0x418 post of a Rust
//! chat entry). Game core round 24.

use ee_base::fs::ResultCode as _;
use std::cell::Cell;
use std::ffi::CString;

use ee_base::ustring::UWideString;

use super::P;

/// Only the legacy string operations below resolve game record addresses.
/// Their results are copies. Never lend a reference past a string operation.
pub(crate) fn with_handle<R>(s: P, edit: impl FnOnce(&mut UWideString) -> R) -> R {
    super::global_objects::edit_wide(s, edit)
}

/// `s.GetLength()` (characters).
pub(crate) fn len(s: P) -> i64 {
    with_handle(s, |value| i64::from(value.length()))
}

/// `(const char*)s`'s bytes up to the terminator.
pub(crate) fn bytes(s: P) -> Vec<u8> {
    with_handle(s, |value| value.bytes().to_vec())
}

/// File operations borrow only the string being serialized. A missing
/// string cannot supply a writable record for a saved game.
pub(super) fn load(s: P, file: &mut dyn ee_base::fs::FsFile) -> i32 {
    with_handle(s, |value| match value.is_allocated() {
        true => value.load(file).code(),
        false => ee_base::fs::Error::Failed.code(),
    })
}

pub(super) fn save(s: P, file: &mut dyn ee_base::fs::FsWrite) -> i32 {
    with_handle(s, |value| match value.is_allocated() {
        true => value.save(file).code(),
        false => ee_base::fs::Error::Failed.code(),
    })
}

/// Preserve the null/empty distinction and retain the text over game callbacks.
pub(crate) fn c_string(s: P) -> Option<CString> {
    if s == 0 {
        return None;
    }
    with_handle(s, |value| value.is_allocated().then(|| value.as_cstr().to_owned()))
}

pub(crate) fn indexed_bytes(s: P, first: u32, last: u32) -> Vec<u8> {
    with_handle(s, |value| {
        if !value.is_allocated() {
            return Vec::new();
        }
        value.indexed_substring(first, last).bytes().to_vec()
    })
}

pub(crate) fn ensure(s: P) {
    with_handle(s, |value| {
        if !value.is_allocated() {
            *value = UWideString::new();
        }
    });
}

/// `s = text` (the text cut at its first NUL).
pub(crate) fn assign(s: P, text: &[u8]) {
    with_handle(s, |value| value.assign_bytes(text))
}

/// `s = other` (two live strings).
pub(crate) fn assign_from(s: P, other: P) {
    if s != other {
        let source = with_handle(other, |value| value.clone());
        with_handle(s, |value| value.assign(&source));
    }
}

/// `s += text`.
pub(crate) fn append(s: P, text: &[u8]) {
    with_handle(s, |value| value.append_bytes(text))
}

/// `gResource->GetString(id, s)` (lle/UResourceFile.h): the string, or `s` left as it was and a native error.
pub(crate) fn resource(s: P, id: i64) -> i64 {
    match ee_base::util::strings::resource_string_for_get(id as u16) {
        Some(text) => {
            let bytes = text.strip_suffix(b"\0").unwrap_or(&text);
            assign(s, bytes);
            ee_base::lle_enums::ErrorCode::Ok as i64
        }
        None => {
            ee_base::error::record_native_error(1814);
            ee_base::lle_enums::ErrorCode::NativeError as i64
        }
    }
}

/// A `UWideString` Rust made (`new UWideString` / `UWideString(characters)`), deleted when it goes; `.0` is the C++
/// object's address (a `UWideString*`, a boxed handle, so it stays put).
pub(crate) struct WStr(pub P, #[allow(dead_code, reason = "owns the string at `.0`")] Box<Cell<UWideString>>);

impl WStr {
    fn of(obj: UWideString) -> WStr {
        let owner = Box::new(Cell::new(obj));
        WStr(owner.as_ptr() as P, owner)
    }
    /// `UWideString()`.
    pub(crate) fn new() -> WStr {
        WStr::of(UWideString::new())
    }
    /// `UWideString(text)` (the text cut at its first NUL).
    pub(crate) fn from_text(text: &[u8]) -> WStr {
        WStr::of(UWideString::from_bytes(text))
    }
    /// `UWideString(characters)` (capacity for that many characters).
    pub(crate) fn with_characters(characters: u32) -> WStr {
        WStr::of(UWideString::with_characters(characters))
    }
}

/// The narrow `UString`s (ee_base ustring), as the wide ones
/// above (game core 24, fork E: were EEGameLog.cpp's `EpNarrow*` cases).
pub(crate) mod narrow {
    use ee_base::ustring::UString;

    use super::P;

    fn with_handle<R>(s: P, edit: impl FnOnce(&mut UString) -> R) -> R {
        super::super::global_objects::edit_narrow(s, edit)
    }

    pub(crate) fn assign_record(s: P, source: &UString) {
        with_handle(s, |value| value.assign(source));
    }

    pub(crate) fn copy_to(s: P, destination: &mut UString) {
        with_handle(s, |value| destination.assign(value));
    }

    pub(crate) fn ensure(s: P) {
        with_handle(s, |value| {
            if !value.is_allocated() {
                *value = UString::new();
            }
        });
    }

    /// `(const char*)s`'s bytes up to the terminator.
    pub(crate) fn bytes(s: P) -> Vec<u8> {
        with_handle(s, |value| value.bytes().to_vec())
    }

    /// `s = text` (the text cut at its first NUL).
    pub(crate) fn assign(s: P, text: &[u8]) {
        with_handle(s, |value| value.assign_bytes(text))
    }

    /// `s = other` (two live strings: the other's capacity too).
    pub(crate) fn assign_from(s: P, other: P) {
        if s != other {
            let source = with_handle(other, |value| value.clone());
            with_handle(s, |value| value.assign(&source));
        }
    }

    /// A `UString` Rust made (`UString()`: empty, the default capacity), deleted when it goes; `.0` is the C++
    /// object's address (a boxed handle).
    pub(crate) struct NStr(pub P, #[allow(dead_code, reason = "owns the string at `.0`")] Box<super::Cell<UString>>);

    impl NStr {
        pub(crate) fn new() -> NStr {
            let owner = Box::new(super::Cell::new(UString::new()));
            NStr(owner.as_ptr() as P, owner)
        }
    }

    /// `ToUpper`: the string in upper case.
    pub(crate) fn upper(s: P) {
        with_handle(s, |value| value.change_case(true))
    }
}

use crate::menu::chat_log_ffi::ChatDuration;

/// `gUserInterface->AddChatLogEntry(colour, name, text, time, kind)` (a 0x418 post of a new chat entry; nothing
/// without the UI object).
pub(crate) fn add_chat_line(colour: [f32; 3], name: &[u8], text: &[u8], time: ChatDuration, kind: u32) {
    #[cfg(test)]
    let _ = (colour, name, text, time, kind);
    #[cfg(not(test))]
    crate::menu::chat_log_ffi::post(colour, name, text, time, kind);
}

/// `gUserInterface->AddChatLogEntry(text, kind)`: a white " > " line shown three times the usual time (the kind is
/// not used: always 2).
pub(crate) fn add_chat(text: P) {
    add_chat_line([1.0, 1.0, 1.0], b" > ", &bytes(text), ChatDuration::DisplayTimes(3), 2);
}

/// `gUserInterface->AddChatLogEntry(UWideString(text), kind)` (as [`add_chat`]).
pub(crate) fn add_chat_text(text: &[u8]) {
    add_chat_line([1.0, 1.0, 1.0], b" > ", text, ChatDuration::DisplayTimes(3), 2);
}

/// `AddChatLogEntry(GEColor(1, 1, 1), name, text, the display time * 2, 0)`: a game line in white.
pub(crate) fn add_chat_game_line(text: P, name: P) {
    add_chat_line([1.0, 1.0, 1.0], &bytes(name), &bytes(text), ChatDuration::DisplayTimes(2), 0);
}

/// `AddChatLogEntry(pl->mColor, pl->mName, text, the display time, 0)`: a player's line.
pub(crate) fn add_chat_player_line(pl: P, text: &[u8], sim_world: &ee_sim::World) {
    add_chat_line(
        super::pcolor(pl, sim_world),
        &super::player_name(pl, sim_world),
        text,
        ChatDuration::DisplayTimes(1),
        0,
    );
}

/// Frees a string in place (it is unallocated after).
pub(crate) fn free_wide(s: &mut UWideString) {
    *s = UWideString::unallocated();
}

/// Frees a narrow string in place (it is unallocated after).
pub(crate) fn free_narrow(s: &mut ee_base::ustring::UString) {
    *s = ee_base::ustring::UString::unallocated();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unallocated_records_fail_before_file_access() {
        assert_eq!(c_string(0), None);
        let mut empty = UWideString::unallocated();
        let address = std::ptr::from_mut(&mut empty) as P;
        let mut spec = ee_base::fs::spec::MemoryFile::new(ee_base::fs::MemoryBuffer::new(16, true, 1)).into_spec();
        let file = ee_base::fs::GameFile::of_temp(&mut spec);
        assert_eq!(load(address, file), ee_base::fs::Error::Failed.code());
        assert_eq!(save(address, file), ee_base::fs::Error::Failed.code());
    }

    #[test]
    fn self_assignment_preserves_handles_and_snapshots_outlive_the_owner() {
        let copy = {
            let s = WStr::from_text(b"Wide");
            let address = s.0;
            let moved = s;
            assert_eq!(moved.0, address);
            assign_from(moved.0, moved.0);
            let saved = c_string(moved.0).unwrap();
            assign(moved.0, b"new");
            saved
        };
        assert_eq!(copy.as_bytes(), b"Wide");
        let narrow = narrow::NStr::new();
        narrow::assign(narrow.0, b"retained");
        narrow::assign_from(narrow.0, narrow.0);
        assert_eq!(narrow::bytes(narrow.0), b"retained");
    }

    #[test]
    fn copying_a_narrow_record_preserves_the_source_capacity() {
        let destination = narrow::NStr::new();
        let mut source = ee_base::ustring::UString::with_capacity(1024);
        source.assign_bytes(b"test");
        narrow::assign_record(destination.0, &source);
        let mut copy = ee_base::ustring::UString::from_bytes(b"");
        narrow::copy_to(destination.0, &mut copy);
        assert_eq!(copy.bytes(), b"test");
        assert!(copy.capacity() >= source.capacity());
    }

    #[test]
    fn a_rust_made_string_is_a_cpp_handle() {
        let s = WStr::new();
        assign(s.0, b"Loading");
        append(s.0, b" x");
        assert_eq!(bytes(s.0), b"Loading x");
        assert_eq!(len(s.0), 9);
        let t = WStr::with_characters(0x400);
        assign_from(t.0, s.0);
        assert_eq!(bytes(t.0), b"Loading x");
    }
}

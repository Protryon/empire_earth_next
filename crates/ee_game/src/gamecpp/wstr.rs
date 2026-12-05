//! The C++ `UWideString`s the messages' bodies build and read (lle/UWideString.h: one pointer to the Rust record,
//! ee_base ustring): what were EEMessage.cpp's string cases (StrNew1K, StrLength, the formats and appends, the chat
//! texts) and the chat log's lines (`gUserInterface->AddChatLogEntry`, ee/EEUserInterface.h: a 0x418 post of a Rust
//! chat entry). Game core round 24.

use std::ffi::{c_char, c_void};

use ee_base::ustring::{
    ee_uwstring_append, ee_uwstring_assign, ee_uwstring_assign_text, ee_uwstring_delete, ee_uwstring_length,
    ee_uwstring_new, ee_uwstring_new_characters, ee_uwstring_new_text, ee_uwstring_text, EeUWideString,
    EeUWideStringObj,
};

use super::P;

/// The record of a live C++ `UWideString` at `s` (its one member).
pub(crate) fn state(s: P) -> *mut EeUWideString {
    // SAFETY: a live UWideString's member
    unsafe { *(s as *const *mut EeUWideString) }
}

/// `s.GetLength()` (characters).
pub(crate) fn len(s: P) -> i64 {
    // SAFETY: a live string's record
    unsafe { ee_uwstring_length(state(s)) as i64 }
}

/// `(const char*)s`'s bytes up to the terminator.
pub(crate) fn bytes(s: P) -> Vec<u8> {
    // SAFETY: a live string's record; its buffer NUL-terminated (or NULL)
    let t = unsafe { ee_uwstring_text(state(s)) };
    if t.is_null() {
        return Vec::new();
    }
    // SAFETY: as above
    unsafe { std::ffi::CStr::from_ptr(t) }.to_bytes().to_vec()
}

fn c_text(text: &[u8]) -> Vec<u8> {
    let mut z: Vec<u8> = text.iter().copied().take_while(|&b| b != 0).collect();
    z.push(0);
    z
}

/// `s = text` (the text cut at its first NUL).
pub(crate) fn assign(s: P, text: &[u8]) {
    let z = c_text(text);
    // SAFETY: a live string's record, a NUL-terminated text
    unsafe { ee_uwstring_assign_text(state(s), z.as_ptr() as *const c_char) }
}

/// `s = other` (two live strings).
pub(crate) fn assign_from(s: P, other: P) {
    // SAFETY: two live strings' records
    unsafe { ee_uwstring_assign(state(s), state(other)) }
}

/// `s += text`.
pub(crate) fn append(s: P, text: &[u8]) {
    let z = c_text(text);
    // SAFETY: a live string's record, a NUL-terminated text
    unsafe { ee_uwstring_append(state(s), z.as_ptr() as *const c_char) }
}

unsafe extern "C" fn assign_resource(target: *mut c_void, text: *const c_char) {
    // SAFETY: `target` a live UWideString (resource's contract), `text` a C string
    unsafe { ee_uwstring_assign_text(state(target as P), text) }
}

/// `gResource->GetString(id, s)` (lle/UResourceFile.h): the string, or `s` left as it was and a native error.
pub(crate) fn resource(s: P, id: i64) -> i64 {
    // SAFETY: a live string; the assign callback writes it
    unsafe { ee_base::util::strings::ee_util_resource_string_get(id as u16, assign_resource, s as *mut c_void) as i64 }
}

/// A `UWideString` Rust made (`new UWideString` / `UWideString(characters)`), deleted when it goes; `.0` is the C++
/// object's address (a `UWideString*`, a boxed handle, so it stays put).
pub(crate) struct WStr(pub P);

impl WStr {
    fn of(rec: *mut EeUWideString) -> WStr {
        WStr(Box::into_raw(Box::new(EeUWideStringObj { rec })) as P)
    }
    /// `UWideString()`.
    pub(crate) fn new() -> WStr {
        WStr::of(ee_uwstring_new())
    }
    /// `UWideString(text)` (the text cut at its first NUL).
    pub(crate) fn from_text(text: &[u8]) -> WStr {
        let z = c_text(text);
        // SAFETY: a NUL-terminated text
        WStr::of(unsafe { ee_uwstring_new_text(z.as_ptr() as *const c_char) })
    }
    /// `UWideString(characters)` (capacity for that many characters).
    pub(crate) fn with_characters(characters: u32) -> WStr {
        WStr::of(ee_uwstring_new_characters(characters as std::ffi::c_ulong))
    }
}

impl Drop for WStr {
    fn drop(&mut self) {
        // SAFETY: the handle and record this made, not used again
        unsafe {
            let handle = Box::from_raw(self.0 as *mut EeUWideStringObj);
            ee_uwstring_delete(handle.rec);
        }
    }
}

/// The narrow C++ `UString`s (lle/UString.h: one pointer to the Rust record, ee_base ustring), as the wide ones
/// above (game core 24, fork E: were EEGameLog.cpp's `EpNarrow*` cases).
pub(crate) mod narrow {
    use std::ffi::c_char;

    use ee_base::ustring::{
        ee_ustring_assign, ee_ustring_assign_text, ee_ustring_change_case, ee_ustring_delete, ee_ustring_new,
        ee_ustring_text, EeUString, EeUStringObj,
    };

    use super::P;

    /// The record of a live C++ `UString` at `s` (its one member).
    pub(crate) fn state(s: P) -> *mut EeUString {
        // SAFETY: a live UString's member
        unsafe { *(s as *const *mut EeUString) }
    }

    /// `(const char*)s`'s bytes up to the terminator.
    pub(crate) fn bytes(s: P) -> Vec<u8> {
        // SAFETY: a live string's record; its buffer NUL-terminated (or NULL)
        let t = unsafe { ee_ustring_text(state(s)) };
        if t.is_null() {
            return Vec::new();
        }
        // SAFETY: as above
        unsafe { std::ffi::CStr::from_ptr(t) }.to_bytes().to_vec()
    }

    /// `s = text` (the text cut at its first NUL).
    pub(crate) fn assign(s: P, text: &[u8]) {
        let z = super::c_text(text);
        // SAFETY: a live string's record, a NUL-terminated text
        unsafe { ee_ustring_assign_text(state(s), z.as_ptr() as *const c_char) }
    }

    /// `s = other` (two live strings: the other's capacity too).
    pub(crate) fn assign_from(s: P, other: P) {
        // SAFETY: two live strings' records
        unsafe { ee_ustring_assign(state(s), state(other)) }
    }

    /// A `UString` Rust made (`UString()`: empty, the default capacity), deleted when it goes; `.0` is the C++
    /// object's address (a boxed handle).
    pub(crate) struct NStr(pub P);

    impl NStr {
        pub(crate) fn new() -> NStr {
            NStr(Box::into_raw(Box::new(EeUStringObj { rec: ee_ustring_new() })) as P)
        }
    }

    impl Drop for NStr {
        fn drop(&mut self) {
            // SAFETY: the handle and record this made, not used again
            unsafe {
                let handle = Box::from_raw(self.0 as *mut EeUStringObj);
                ee_ustring_delete(handle.rec);
            }
        }
    }

    /// `ee_ustring_change_case(s, true)`: the string in upper case.
    pub(crate) fn upper(s: P) {
        // SAFETY: a live string's record
        unsafe { ee_ustring_change_case(state(s), true) }
    }
}

/// The chat log's display time (`gWorldTable.GetLongValue(kWorldChatLogDisplayTime)`).
pub(crate) fn chat_time() -> u32 {
    ee_data::tables::ee_data_world_entry(ee_data::world_constants::EEWorldConstant::kWorldChatLogDisplayTime as u32)
        .mLongValue as u32
}

/// `gUserInterface->AddChatLogEntry(colour, name, text, time, kind)` (a 0x418 post of a new chat entry; nothing
/// without the UI object).
pub(crate) fn add_chat_line(colour: [f32; 3], name: &[u8], text: &[u8], time: u32, kind: u32) {
    #[cfg(test)]
    let _ = (colour, name, text, time, kind);
    #[cfg(not(test))]
    let head = crate::screens::chat_log_ffi::EeScreensChatLogHead { colour, kind, time };
    #[cfg(not(test))]
    let (name, text) = (c_text(name), c_text(text));
    #[cfg(not(test))]
    crate::screens::ui_objects::ui_post_with(0x418, || {
        crate::screens::chat_log_ffi::ee_screens_chat_entry_new(
            head,
            name.as_ptr() as *const c_char,
            text.as_ptr() as *const c_char,
        ) as *mut c_void
    });
}

/// `gUserInterface->AddChatLogEntry(text, kind)`: a white " > " line shown three times the usual time (the kind is
/// not used: always 2).
pub(crate) fn add_chat(text: P) {
    add_chat_line([1.0, 1.0, 1.0], b" > ", &bytes(text), chat_time().wrapping_mul(3), 2);
}

/// `gUserInterface->AddChatLogEntry(UWideString(text), kind)` (as [`add_chat`]).
pub(crate) fn add_chat_text(text: &[u8]) {
    add_chat_line([1.0, 1.0, 1.0], b" > ", text, chat_time().wrapping_mul(3), 2);
}

/// `AddChatLogEntry(GEColor(1, 1, 1), name, text, the display time * 2, 0)`: a game line in white.
pub(crate) fn add_chat_game_line(text: P, name: P) {
    add_chat_line([1.0, 1.0, 1.0], &bytes(name), &bytes(text), chat_time().wrapping_mul(2), 0);
}

/// `AddChatLogEntry(pl->mColor, pl->mName, text, the display time, 0)`: a player's line.
pub(crate) fn add_chat_player_line(pl: P, text: &[u8]) {
    add_chat_line(super::pcolor(pl), &bytes(super::player_name(pl)), text, chat_time(), 0);
}

/// `f(UString(a), UString(b))`: two C texts as C++ `UString`s (handles Rust makes and frees around the call).
pub(crate) fn with_ustrings(
    a: *const c_char,
    b: *const c_char,
    f: impl FnOnce(*const c_void, *const c_void) -> std::ffi::c_long,
) -> std::ffi::c_long {
    use ee_base::ustring::{ee_ustring_new_text, EeUStringObj};
    // SAFETY: NUL-terminated texts (or NULL: an empty string)
    let (mut a, mut b) =
        unsafe { (EeUStringObj { rec: ee_ustring_new_text(a) }, EeUStringObj { rec: ee_ustring_new_text(b) }) };
    let r = f(std::ptr::addr_of!(a) as *const c_void, std::ptr::addr_of!(b) as *const c_void);
    // SAFETY: the handles made above, used by no one after
    unsafe {
        a.free();
        b.free();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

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

//! The WON exception channel (R6 WON round 54): one place where an error the original threw as a C++ exception
//! waits while it crosses Rust frames.
//!
//! The original's config code threw `ConfigObjectException` (a text and a flag), `FileReaderException` (a text) and,
//! rarely, anything else a C++ statement let through. A C++ exception never unwinds through a Rust frame, so each one
//! is kept here: a C++ statement run under WONLobbyGuard.h's `WonGuard` records what it caught
//! ([`ee_won_exc_set`]; anything but the two WON exceptions stays a C++ `exception_ptr`, [`EeWonExcKind::Cpp`]) and
//! answers [`EE_WON_THROWN`]; Rust code that "throws" records its own ([`raise_config`], [`raise_file`]); a Rust
//! frame that caught one takes it ([`take`]). The C++ entry that called into Rust throws the recorded exception again
//! at one place, `WonThrow` ([`ee_won_exc_take`]).

use std::cell::RefCell;
use std::ffi::c_void;

/// What an op answers when its statement threw (the exception recorded here): C++'s `kWonThrown`.
pub const EE_WON_THROWN: isize = isize::MIN;

/// The kind of the recorded exception.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonExcKind {
    /// Nothing recorded.
    None = 0,
    /// `ConfigObjectException(text, flag)`.
    Config = 1,
    /// `FileReaderException(text)`.
    File = 2,
    /// Any other C++ exception (its `exception_ptr` kept by the C++, `WonPending`).
    Cpp = 3,
}

struct Pending {
    kind: EeWonExcKind,
    flag: bool,
    text: Vec<u8>,
}

thread_local! {
    static PENDING: RefCell<Pending> = const { RefCell::new(Pending { kind: EeWonExcKind::None, flag: false, text: Vec::new() }) };
}

/// Records an exception (the one before it, if any, is dropped).
pub fn raise(kind: EeWonExcKind, flag: bool, text: &[u8]) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        p.kind = kind;
        p.flag = flag;
        p.text.clear();
        p.text.extend_from_slice(text);
    });
}

/// `throw ConfigObjectException(text, flag)`.
pub fn raise_config(text: &[u8], flag: bool) {
    raise(EeWonExcKind::Config, flag, text);
}

/// `throw FileReaderException(text)`.
pub fn raise_file(text: &[u8]) {
    raise(EeWonExcKind::File, false, text);
}

/// The recorded exception's kind (still recorded).
pub fn kind() -> EeWonExcKind {
    PENDING.with(|p| p.borrow().kind)
}

/// The recorded exception taken (caught): its kind, flag and text; nothing is recorded afterwards.
pub fn take() -> (EeWonExcKind, bool, Vec<u8>) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        let kind = std::mem::replace(&mut p.kind, EeWonExcKind::None);
        (kind, std::mem::take(&mut p.flag), std::mem::take(&mut p.text))
    })
}

/// The C++ `catch`: records the exception it caught (`text` `n` bytes).
///
/// # Safety
/// `text` is NULL or holds `n` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_won_exc_set(kind: EeWonExcKind, flag: bool, text: *const u8, n: usize) {
    let t: &[u8] = if text.is_null() || n == 0 {
        &[]
    } else {
        // SAFETY: the contract
        unsafe { std::slice::from_raw_parts(text, n) }
    };
    raise(kind, flag, t);
}

/// The C++ `WonThrow`: the recorded exception taken, its text to the sink, its flag at `flag`; its kind answered.
///
/// # Safety
/// `sink` is called with `context`; `flag` is a live bool.
#[no_mangle]
pub unsafe extern "C" fn ee_won_exc_take(
    sink: crate::ffi::EeWonByteSink,
    context: *mut c_void,
    flag: *mut bool,
) -> EeWonExcKind {
    let (kind, f, text) = take();
    // SAFETY: the contract
    unsafe {
        *flag = f;
        sink(context, text.as_ptr(), text.len());
    }
    kind
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exception_is_recorded_until_taken() {
        assert_eq!(kind(), EeWonExcKind::None);
        raise_config(b"bad", false);
        assert_eq!(kind(), EeWonExcKind::Config);
        raise_file(b"no file");
        assert_eq!(take(), (EeWonExcKind::File, false, b"no file".to_vec()));
        assert_eq!(kind(), EeWonExcKind::None);
    }
}

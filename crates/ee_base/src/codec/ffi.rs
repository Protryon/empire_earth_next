//! The C ABI behind `UEncryption` string forwarders still called by downstream crates.

use std::ffi::c_void;
use std::slice;

use crate::codec::encryption;

/// Receives output bytes (the forwarder copies them into a `UString`). Valid only during the call.
pub type EeCodecSink = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

/// `UEDecryptUString`. Returns whether the checksum matches.
///
/// # Safety
/// `text` is valid for `length` bytes; `sink` is called once.
pub unsafe fn ee_ue_decrypt_ustring(text: *const u8, length: usize, sink: EeCodecSink, context: *mut c_void) -> bool {
    let input = if length == 0 { &[] } else { slice::from_raw_parts(text, length) };
    let (out, ok) = encryption::decrypt_ustring(input);
    sink(context, out.as_ptr(), out.len());
    ok
}

#[cfg(test)]
#[path = "ffi_tests.rs"]
mod tests;

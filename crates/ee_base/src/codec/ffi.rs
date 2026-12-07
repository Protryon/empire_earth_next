//! The C ABI behind `UEncryption` string forwarders still called by downstream crates.

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::c_void;
use std::slice;

use crate::codec::encryption;

/// Receives output bytes (the forwarder copies them into a `UString`). Valid only during the call.
pub type EeCodecSink = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        // SAFETY: the caller passes a valid buffer of `length` bytes (each function's contract)
        unsafe { slice::from_raw_parts(data, length) }
    }
}

/// `UEEncryptUString`. `capacity` is the input `UString`'s allocated size.
///
/// # Safety
/// `text` is valid for `length` bytes; `sink` is called once.
pub unsafe fn ee_ue_encrypt_ustring(
    text: *const u8,
    length: usize,
    capacity: usize,
    sink: EeCodecSink,
    context: *mut c_void,
) {
    // SAFETY: caller's contract on `text`/`length` and `sink`/`context`.
    unsafe {
        let out = encryption::encrypt_ustring(bytes(text, length), capacity);
        sink(context, out.as_ptr(), out.len());
    }
}

/// `UEDecryptUString`. Returns whether the checksum matches.
///
/// # Safety
/// `text` is valid for `length` bytes; `sink` is called once.
pub unsafe fn ee_ue_decrypt_ustring(text: *const u8, length: usize, sink: EeCodecSink, context: *mut c_void) -> bool {
    // SAFETY: caller's contract on `text`/`length` and `sink`/`context`.
    unsafe {
        let (out, ok) = encryption::decrypt_ustring(bytes(text, length));
        sink(context, out.as_ptr(), out.len());
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn collect(context: *mut c_void, data: *const u8, length: usize) {
        // SAFETY: `context` is a `&mut Vec<u8>` passed by the test; `data` is valid for `length` bytes.
        unsafe {
            let out = &mut *context.cast::<Vec<u8>>();
            out.extend_from_slice(bytes(data, length));
        }
    }

    #[test]
    fn encryption_entry_points_round_trip() {
        let mut out: Vec<u8> = Vec::new();
        let mut text: Vec<u8> = Vec::new();
        unsafe {
            ee_ue_encrypt_ustring(b"hello".as_ptr(), 5, 256, collect, std::ptr::from_mut(&mut out).cast());
            assert!(ee_ue_decrypt_ustring(out.as_ptr(), out.len(), collect, std::ptr::from_mut(&mut text).cast()));
        }
        assert_eq!(text, b"hello");
    }
}

//! The C ABI behind `UEncryption` string forwarders still called by downstream crates.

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
#[no_mangle]
pub unsafe extern "C" fn ee_ue_encrypt_ustring(
    text: *const u8,
    length: usize,
    capacity: usize,
    sink: EeCodecSink,
    context: *mut c_void,
) {
    let out = encryption::encrypt_ustring(unsafe { bytes(text, length) }, capacity);
    unsafe { sink(context, out.as_ptr(), out.len()) };
}

/// `UEDecryptUString`. Returns whether the checksum matches.
///
/// # Safety
/// `text` is valid for `length` bytes; `sink` is called once.
#[no_mangle]
pub unsafe extern "C" fn ee_ue_decrypt_ustring(
    text: *const u8,
    length: usize,
    sink: EeCodecSink,
    context: *mut c_void,
) -> bool {
    let (out, ok) = encryption::decrypt_ustring(unsafe { bytes(text, length) });
    unsafe { sink(context, out.as_ptr(), out.len()) };
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn collect(context: *mut c_void, data: *const u8, length: usize) {
        let out = unsafe { &mut *(context as *mut Vec<u8>) };
        out.extend_from_slice(unsafe { bytes(data, length) });
    }

    #[test]
    fn encryption_entry_points_round_trip() {
        let mut out = Vec::new();
        let context = &mut out as *mut Vec<u8> as *mut c_void;
        unsafe { ee_ue_encrypt_ustring(b"hello".as_ptr(), 5, 256, collect, context) };
        let mut text = Vec::new();
        let context2 = &mut text as *mut Vec<u8> as *mut c_void;
        assert!(unsafe { ee_ue_decrypt_ustring(out.as_ptr(), out.len(), collect, context2) });
        assert_eq!(text, b"hello");
    }
}

//! The C ABI helpers still called by `ee_won_gui` / `ee_won_lobby` and internal FFI bridges
//! (text conversions, byte/unit/wide sinks, CRC-16).

use std::ffi::c_void;
use std::slice;

use crate::{crc16, text};

/// Receives bytes; valid only during the call.
pub type EeWonByteSink = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);
/// Receives UTF-16 units; valid only during the call.
pub type EeWonUnitSink = unsafe extern "C" fn(context: *mut c_void, units: *const u16, count: usize);
/// Receives `wchar_t` text (`wchar_size` bytes a character); valid only during the call.
pub type EeWonWideSink = unsafe extern "C" fn(context: *mut c_void, text: *const c_void, count: usize);

/// An auth block's kind: the header only.
pub const EE_WON_AUTH_BASE: u32 = 0;
/// `AuthCertificate`.
pub const EE_WON_AUTH_CERTIFICATE: u32 = 1;
/// `Auth2Certificate`.
pub const EE_WON_AUTH_CERTIFICATE2: u32 = 2;
/// `AuthPubKeyBlock`.
pub const EE_WON_AUTH_PUB_KEY_BLOCK: u32 = 3;

pub(crate) unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 || data.is_null() {
        &[]
    } else {
        // SAFETY: the caller passes a buffer of `length` bytes (each function's contract)
        unsafe { slice::from_raw_parts(data, length) }
    }
}

unsafe fn units<'a>(data: *const u16, count: usize) -> &'a [u16] {
    if count == 0 || data.is_null() {
        &[]
    } else {
        // SAFETY: as `bytes`
        unsafe { slice::from_raw_parts(data, count) }
    }
}

/// # Safety
/// `sink` may be called with `context`.
pub unsafe fn give(sink: EeWonByteSink, context: *mut c_void, data: &[u8]) {
    // SAFETY: the sink's contract: `data` is valid during the call
    unsafe { sink(context, data.as_ptr(), data.len()) }
}

/// Copies `src` into `out` (up to `capacity`) and returns `src`'s length.
unsafe fn copy_out<T: Copy>(src: &[T], out: *mut T, capacity: usize) -> usize {
    if !out.is_null() {
        let n = src.len().min(capacity);
        // SAFETY: `out` has room for `capacity` items (each function's contract)
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), out, n) };
    }
    src.len()
}

/// The UTF-16 units of `wchar_t` text (`wchar_size` 2: the units as they are; 4: code points).
pub(crate) unsafe fn wide_units(wide: *const c_void, wchar_size: u32, count: usize) -> Vec<u16> {
    if count == 0 || wide.is_null() {
        return Vec::new();
    }
    if wchar_size == 2 {
        // SAFETY: `count` units of 2 bytes
        unsafe { slice::from_raw_parts(wide as *const u16, count) }.to_vec()
    } else {
        // SAFETY: `count` code points of 4 bytes
        text::utf16_from_utf32(unsafe { slice::from_raw_parts(wide as *const u32, count) })
    }
}

// ---- text

/// The UTF-16 little-endian bytes of `count` `wchar_t`s of `wchar_size` bytes, written to `out` (up to `capacity`
/// bytes); returns the byte count. `out` may be null to measure.
///
/// # Safety
/// `wide` holds `count` characters of `wchar_size` (2 or 4) bytes; `out` has `capacity` bytes or is null.
#[no_mangle]
pub unsafe extern "C" fn ee_won_utf16le_from_wide(
    wide: *const c_void,
    wchar_size: u32,
    count: usize,
    out: *mut u8,
    capacity: usize,
) -> usize {
    let le = text::utf16_to_le_bytes(&unsafe { wide_units(wide, wchar_size, count) });
    unsafe { copy_out(&le, out, capacity) }
}

/// `wchar_t` text (`wchar_size` bytes a character) of `count` UTF-16 units given to `sink` once.
///
/// # Safety
/// `data` holds `count` units; `sink` is valid with `context`.
#[no_mangle]
pub unsafe extern "C" fn ee_won_wide_from_utf16_sink(
    data: *const u16,
    count: usize,
    wchar_size: u32,
    sink: EeWonWideSink,
    context: *mut c_void,
) {
    let src = unsafe { units(data, count) };
    if wchar_size == 2 {
        unsafe { sink(context, src.as_ptr() as *const c_void, src.len()) }
    } else {
        let w = text::utf32_from_utf16(src);
        unsafe { sink(context, w.as_ptr() as *const c_void, w.len()) }
    }
}

/// `WideAssignUtf16LE`: the text of `count` UTF-16 little-endian units (`2 * count` bytes) given to `sink` once;
/// see `ee_won_wide_from_utf16_sink`.
///
/// # Safety
/// `data` holds `2 * count` bytes; `sink` is valid with `context`.
#[no_mangle]
pub unsafe extern "C" fn ee_won_wide_from_utf16le_sink(
    data: *const u8,
    count: usize,
    wchar_size: u32,
    sink: EeWonWideSink,
    context: *mut c_void,
) {
    let u = text::utf16_from_le_bytes(unsafe { bytes(data, count * 2) });
    unsafe { ee_won_wide_from_utf16_sink(u.as_ptr(), u.len(), wchar_size, sink, context) }
}

/// `wchar_t` text of UTF-16 units (`wchar_size` 2: unchanged; 4: surrogate pairs joined) written to `out` (up to
/// `capacity` characters, which `count` always suffices for); returns the character count.
///
/// # Safety
/// `data` holds `count` units; `out` has room for `capacity` characters of `wchar_size` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_won_wide_from_utf16(
    data: *const u16,
    count: usize,
    wchar_size: u32,
    out: *mut c_void,
    capacity: usize,
) -> usize {
    let src = unsafe { units(data, count) };
    if wchar_size == 2 {
        unsafe { copy_out(src, out as *mut u16, capacity) }
    } else {
        unsafe { copy_out(&text::utf32_from_utf16(src), out as *mut u32, capacity) }
    }
}

/// `wchar_t` text as the game's text (UTF-8), given to the sink once (`WStringToString`). A lone surrogate becomes
/// U+FFFD; embedded zeros are characters.
///
/// # Safety
/// `wide` holds `count` characters of `wchar_size` (2 or 4) bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_won_utf8_from_wide(
    wide: *const c_void,
    wchar_size: u32,
    count: usize,
    sink: EeWonByteSink,
    context: *mut c_void,
) {
    let out = if wchar_size == 2 {
        text::game_from_utf16(&unsafe { wide_units(wide, wchar_size, count) })
    } else if count == 0 || wide.is_null() {
        Vec::new()
    } else {
        // SAFETY: `count` code points of 4 bytes
        text::game_from_utf32(unsafe { slice::from_raw_parts(wide as *const u32, count) })
    };
    unsafe { give(sink, context, &out) }
}

// ---- CRC16

/// `CRC16::Put`: the register after the bytes.
///
/// # Safety
/// `data` holds `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_won_crc16_put(register: u16, data: *const u8, length: usize) -> u16 {
    crc16::put(register, unsafe { bytes(data, length) })
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn collect(context: *mut c_void, data: *const u8, length: usize) {
        unsafe { (*(context as *mut Vec<u8>)).extend_from_slice(bytes(data, length)) }
    }

    #[test]
    fn text_and_crc16_through_the_abi() {
        let wide32: [u32; 3] = [0x41, 0x20ac, 0x1f600];
        let n = unsafe { ee_won_utf16le_from_wide(wide32.as_ptr().cast(), 4, 3, std::ptr::null_mut(), 0) };
        assert_eq!(n, 8);
        let mut out = [0u8; 8];
        unsafe { ee_won_utf16le_from_wide(wide32.as_ptr().cast(), 4, 3, out.as_mut_ptr(), 8) };
        assert_eq!(out, [0x41, 0, 0xac, 0x20, 0x3d, 0xd8, 0x00, 0xde]);

        let mut back = Vec::new();
        unsafe {
            ee_won_utf8_from_wide(wide32.as_ptr().cast(), 4, wide32.len(), collect, (&mut back as *mut Vec<u8>).cast())
        };
        assert_eq!(back, "A\u{20ac}\u{1f600}".as_bytes());
        assert_eq!(unsafe { ee_won_crc16_put(0, b"123456789".as_ptr(), 9) }, 0xfee8);
    }
}

//! `platform/PlatString.h`: the byte-string and multibyte string functions the game's text is written on, over UTF-8
//! (`utf8.rs`, decision D6) on every system: one implementation, no C runtime locale or code page behind it. The
//! `PlatMbs*` names keep the MSVC `_mbs*` contracts (a "character" is one code point, a stray byte one character of
//! its own); the case-insensitive compares fold like the UCRT's `_stricmp`/`_mbsicmp` did for ASCII (to lower case:
//! `'_'` sorts before the letters) and fold the rest of Unicode's simple mapping with it.

use std::ffi::{c_char, c_int, c_uint};
use std::ptr::null_mut;

use crate::plat_core::c_text;
use crate::plat_core::utf8;

/// `wchar_t`: UTF-16 units on Windows, UTF-32 elsewhere.
#[cfg(windows)]
pub type WChar = u16;
#[cfg(not(windows))]
pub type WChar = i32;

/// The value that means "up to the terminator" (`PLAT_TEXT_TERMINATED`).
pub const PLAT_TEXT_TERMINATED: u32 = 0xFFFF_FFFF;

/// The character at `p` and its byte length, reading no further than the terminator (0, 0 at it).
unsafe fn decode_at(p: *const u8) -> (u32, usize) {
    let b0 = *p;
    if b0 == 0 {
        return (0, 0);
    }
    let n = utf8::lead_len(b0);
    if n <= 1 {
        return utf8::decode(std::slice::from_raw_parts(p, 1));
    }
    // a NUL is never a trail byte: reading one byte at a time up to the first that cannot continue stays in bounds
    let mut buf = [0u8; 4];
    buf[0] = b0;
    let mut have = 1;
    while have < n {
        let b = *p.add(have);
        if b & 0xC0 != 0x80 {
            break;
        }
        buf[have] = b;
        have += 1;
    }
    utf8::decode(&buf[..have])
}

fn sign(v: i32) -> c_int {
    v.signum()
}

// ---- byte strings

pub unsafe fn PlatStrICmp(left: *const c_char, right: *const c_char) -> c_int {
    utf8::compare_folded(c_text::bytes(left), c_text::bytes(right))
}

/// MSVC `_itoa`: a minus sign only in radix 10; other radices format the value's 32-bit two's complement.
pub unsafe fn PlatIToA(value: c_int, buffer: *mut c_char, radix: c_int) -> *mut c_char {
    if !(2..=36).contains(&radix) {
        *buffer = 0;
        return buffer;
    }
    let negative = radix == 10 && value < 0;
    let mut magnitude = if negative { (value as u32).wrapping_neg() } else { value as u32 };
    let radix = radix as u32;
    let mut digits = [0u8; 33];
    let mut n = 0;
    loop {
        let d = (magnitude % radix) as u8;
        digits[n] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        n += 1;
        magnitude /= radix;
        if magnitude == 0 {
            break;
        }
    }
    let mut p = buffer;
    if negative {
        *p = b'-' as c_char;
        p = p.add(1);
    }
    while n > 0 {
        n -= 1;
        *p = digits[n] as c_char;
        p = p.add(1);
    }
    *p = 0;
    buffer
}

// ---- multibyte strings (UTF-8)

pub unsafe fn PlatMbsLen(s: *const u8) -> usize {
    utf8::char_len(c_text::bytes(s.cast()))
}

pub unsafe fn PlatMbsInc(current: *const u8) -> *mut u8 {
    current.add(decode_at(current).1.max(1)).cast_mut()
}

pub unsafe extern "C" fn PlatMbsNInc(current: *const u8, characters: usize) -> *mut u8 {
    if current.is_null() {
        return null_mut();
    }
    let mut p = current;
    for _ in 0..characters {
        if *p == 0 {
            break;
        }
        p = p.add(decode_at(p).1.max(1));
    }
    p.cast_mut()
}

pub unsafe fn PlatMbsCmp(left: *const u8, right: *const u8) -> c_int {
    sign(utf8::compare(c_text::bytes(left.cast()), c_text::bytes(right.cast())))
}

pub unsafe fn PlatMbsICmp(left: *const u8, right: *const u8) -> c_int {
    utf8::compare_folded(c_text::bytes(left.cast()), c_text::bytes(right.cast()))
}

pub unsafe fn PlatMbsLwr(s: *mut u8) -> *mut u8 {
    let n = c_text::bytes(s.cast()).len();
    utf8::map_in_place(std::slice::from_raw_parts_mut(s, n), utf8::fold);
    s
}

pub unsafe fn PlatMbsUpr(s: *mut u8) -> *mut u8 {
    let n = c_text::bytes(s.cast()).len();
    utf8::map_in_place(std::slice::from_raw_parts_mut(s, n), utf8::upper);
    s
}

pub fn PlatIsMbcSpace(character: c_uint) -> c_int {
    c_int::from(utf8::is_space(character))
}

pub fn PlatIsMbcDigit(character: c_uint) -> c_int {
    c_int::from(utf8::is_digit(character))
}

pub fn PlatIsMbbLead(byte: c_uint) -> c_int {
    c_int::from(byte <= 0xFF && utf8::is_lead(byte as u8))
}

// ---- code points

/// The character at `text` (0 at the terminator or for NULL); `out_length` (may be NULL) gets its bytes (0 there).
pub unsafe extern "C" fn PlatUtf8Decode(text: *const c_char, out_length: *mut u32) -> u32 {
    let (cp, n) = if text.is_null() { (0, 0) } else { decode_at(text.cast()) };
    if !out_length.is_null() {
        *out_length = n as u32;
    }
    cp
}

/// The Windows-1252 byte of a character, -1 when the code page has none.
pub extern "C" fn PlatCp1252ByteOf(character: u32) -> c_int {
    utf8::codepoint_to_cp1252(character).map_or(-1, c_int::from)
}

/// The text of `length` units at `text` (`PLAT_TEXT_TERMINATED`: up to the terminator), empty for NULL.
unsafe fn counted<'a, T: Copy + Default + PartialEq>(text: *const T, length: u32) -> &'a [T] {
    if text.is_null() {
        return &[];
    }
    if length == PLAT_TEXT_TERMINATED {
        let mut n = 0usize;
        while *text.add(n) != T::default() {
            n += 1;
        }
        std::slice::from_raw_parts(text, n)
    } else {
        std::slice::from_raw_parts(text, length as usize)
    }
}

/// Copies `units` into `out`, terminating when room is left -> the units written.
fn copy_units<T: Copy + Default>(units: &[T], out: &mut [T]) -> u32 {
    let n = units.len().min(out.len());
    out[..n].copy_from_slice(&units[..n]);
    if n < out.len() {
        out[n] = T::default();
    }
    n as u32
}

/// UTF-8 -> wide characters (`PlatUtf8ToWide`): a stray byte becomes U+FFFD.
pub unsafe fn PlatUtf8ToWide(text: *const c_char, length: u32, out: *mut WChar, capacity: u32) -> u32 {
    let s = counted(text.cast::<u8>(), length);
    #[cfg(windows)]
    let units: Vec<WChar> = utf8::to_utf16(s);
    #[cfg(not(windows))]
    let units: Vec<WChar> = utf8::to_utf32(s).into_iter().map(|c| c as WChar).collect();
    if out.is_null() {
        return units.len() as u32;
    }
    copy_units(&units, std::slice::from_raw_parts_mut(out, capacity as usize))
}

/// Wide characters -> UTF-8 (`PlatWideToUtf8`): a lone surrogate (or an out-of-range value) becomes U+FFFD.
pub unsafe fn PlatWideToUtf8(text: *const WChar, length: u32, out: *mut c_char, capacity: u32) -> u32 {
    let w = counted(text, length);
    #[cfg(windows)]
    let bytes = utf8::from_utf16(w);
    #[cfg(not(windows))]
    let bytes = utf8::from_utf32(&w.iter().map(|&c| c as u32).collect::<Vec<u32>>());
    if out.is_null() {
        return bytes.len() as u32;
    }
    copy_units(&bytes, std::slice::from_raw_parts_mut(out.cast::<u8>(), capacity as usize))
}

/// Windows-1252 (an old input) -> UTF-8 (`PlatCp1252ToUtf8`).
pub unsafe fn PlatCp1252ToUtf8(text: *const c_char, length: u32, out: *mut c_char, capacity: u32) -> u32 {
    let s = counted(text.cast::<u8>(), length);
    let bytes = utf8::from_cp1252(s);
    if out.is_null() {
        return bytes.len() as u32;
    }
    copy_units(&bytes, std::slice::from_raw_parts_mut(out.cast::<u8>(), capacity as usize))
}

#[cfg(test)]
#[path = "string_tests.rs"]
mod tests;

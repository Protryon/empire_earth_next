//! The C ABI of the text (`font.rs`): `GEText::ComputeTextExtent`, the platform's text functions as the C++ passes
//! them (a `GeTextOps` table, `platform_text_ops`) and a font bitmap's glyph cell (`GeFbCharacter`, `fbobj.rs`). Every
//! input is read before the call returns and nothing calls back into C++ objects.

use std::ffi::{c_char, c_int, c_void};

use crate::ge::font::{self, TextOps};
use ee_base::math::types::GeRectangle;

/// The platform's text functions and the font's measure (`string::decode_char`, `string::skip_chars`,
/// [`cp1252_byte`], `Font::measure`).
pub struct GeTextOps {
    pub decode: fn(text: &[u8]) -> (u32, usize),
    pub next_chars: fn(text: &[u8], characters: usize) -> usize,
    pub cp1252_byte_of: fn(character: u32) -> c_int,
    /// `font` is the live font the text object holds.
    pub measure: unsafe fn(font: *const c_void, text: &[u8]) -> i32,
}

/// The character's Windows-1252 byte, -1 when the code page has none.
pub fn cp1252_byte(character: u32) -> c_int {
    ee_base::plat_core::string::cp1252_byte_of(character).map_or(-1, c_int::from)
}

/// The table of ee_base's own text functions, which the C++ hosts' `GERustTextOps()` gave before the objects asked
/// for it themselves (a test's fake host answers `TextOps` instead).
pub fn platform_text_ops() -> *const GeTextOps {
    use ee_base::plat_core::string::{decode_char, skip_chars};
    /// # Safety
    /// `font` is a live `Font` (`smallobj.rs`'s `PlatFontCreate` op made it).
    unsafe fn measure(font: *const c_void, text: &[u8]) -> i32 {
        // SAFETY: the caller's contract
        unsafe { (*font.cast::<ee_base::plat_ui::font::Font>()).measure(text) }
    }
    static OPS: GeTextOps =
        GeTextOps { decode: decode_char, next_chars: skip_chars, cp1252_byte_of: cp1252_byte, measure };
    &OPS
}

impl TextOps for GeTextOps {
    fn decode(&self, text: &[u8]) -> (u32, usize) {
        (self.decode)(text)
    }
    fn next_chars(&self, text: &[u8], characters: usize) -> usize {
        (self.next_chars)(text, characters)
    }
    fn cp1252_byte_of(&self, character: u32) -> c_int {
        (self.cp1252_byte_of)(character)
    }
}

/// A NUL-terminated text as a slice that holds its terminator.
///
/// # Safety
/// `text` is a valid NUL-terminated string.
unsafe fn terminated<'a>(text: *const c_char) -> &'a [u8] {
    std::ffi::CStr::from_ptr(text).to_bytes_with_nul()
}

/// `GEText::ComputeTextExtent` with the font (`PlatFont*`, not NULL), its cell height and the text's character count.
///
/// # Safety
/// The pointers are valid; `text` is NUL-terminated.
pub unsafe fn ee_ge_text_extent(
    ops: *const GeTextOps,
    font: *const c_void,
    text: *const c_char,
    characters: u32,
    height: i32,
    out: *mut GeRectangle,
) {
    let ops = &*ops;
    let text = terminated(text);
    *out = font::text_extent(text, characters, height, ops, |s| (ops.measure)(font, s));
}

/// `GEFBCharacter`, one glyph cell of a font bitmap (`fbobj.rs`).
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct GeFbCharacter {
    pub top_left: [f32; 2],
    pub bottom_right: [f32; 2],
    pub rect: GeRectangle,
    pub texture: *mut c_void,
    pub x_scale: f32,
    pub y_scale: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::plat_core::string::{decode_char, skip_chars};

    unsafe fn measure(_font: *const c_void, text: &[u8]) -> i32 {
        3 * text.len() as i32
    }

    fn ops() -> GeTextOps {
        GeTextOps { decode: decode_char, next_chars: skip_chars, cp1252_byte_of: cp1252_byte, measure }
    }

    #[test]
    fn the_extent_through_the_c_abi() {
        let mut r = GeRectangle::default();
        // SAFETY: valid pointers
        unsafe { ee_ge_text_extent(&ops(), std::ptr::null(), c"Zoë".as_ptr(), 3, 16, &mut r) };
        assert_eq!(r, GeRectangle { bottom: 16.0, left: 0.0, right: 12.0, top: 0.0 });
    }
}

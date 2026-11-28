//! The C++ `UString` as a handle (LLE/UI round 5): the class is one pointer to its record, which Rust allocates,
//! owns and frees ([`EeUString`] is opaque to C++), and every member is a call here or in `record.rs`. A C++
//! `UString` member, local or array element is therefore an [`EeUStringObj`] to Rust: Rust reads, builds, assigns
//! and frees one in place, with no C++ constructor, vtable or layout to mirror.
//!
//! The record keeps the original's buffer, length and capacity (its quirks are `record.rs`'s); only where it lives
//! changed. A handle that is NULL (zeroed memory no constructor ran over) reads as no text, length 0.

use std::ffi::{c_char, c_ulong, CStr};
use std::ptr;

use crate::ustring::record::{
    ee_ustring_free, ee_ustring_init, ee_ustring_init_capacity, ee_ustring_init_copy, ee_ustring_init_text, EeUString,
};

fn blank() -> EeUString {
    EeUString { string: ptr::null_mut(), length: 0, capacity: 0 }
}

/// A C++ `UString` (lle/UString.h): its record's pointer.
#[repr(C)]
#[derive(Debug)]
pub struct EeUStringObj {
    pub rec: *mut EeUString,
}

impl EeUStringObj {
    /// A handle to a fresh record no `ee_ustring_init*` has initialised yet (the target of one, or of a
    /// substring / concatenation); freed by [`EeUStringObj::free`].
    pub fn blank() -> Self {
        EeUStringObj { rec: ee_ustring_blank() }
    }
    /// `UString(capacity)` (a local of the original's members; freed by [`EeUStringObj::free`]).
    pub fn with_capacity(capacity: c_ulong) -> Self {
        // SAFETY: a fresh record
        EeUStringObj { rec: unsafe { ee_ustring_new_capacity(capacity) } }
    }
    /// The record (an `ee_ustring_*` call's argument).
    pub fn us(&mut self) -> *mut EeUString {
        self.rec
    }
    pub fn usc(&self) -> *const EeUString {
        self.rec
    }
    /// `operator const char*` (NULL for a NULL handle).
    pub fn string(&self) -> *mut c_char {
        // SAFETY: a handle is NULL or its live record
        unsafe { ee_ustring_text(self.rec) as *mut c_char }
    }
    /// `GetLength()`.
    pub fn length(&self) -> c_ulong {
        // SAFETY: as `string`
        unsafe { ee_ustring_length(self.rec) }
    }
    /// `GetAllocatedLength()`.
    pub fn capacity(&self) -> c_ulong {
        // SAFETY: as `string`
        unsafe { ee_ustring_capacity(self.rec) }
    }
    /// The text up to the terminator (none for a NULL handle or buffer).
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: a live record's buffer is NUL-terminated
        unsafe {
            let t = ee_ustring_text(self.rec);
            if t.is_null() {
                &[]
            } else {
                CStr::from_ptr(t).to_bytes()
            }
        }
    }
    /// `~UString()` of a handle Rust made (the record and its buffer freed; the handle NULL).
    ///
    /// # Safety
    /// The record is live and nothing uses it again.
    pub unsafe fn free(&mut self) {
        // SAFETY: the caller's contract
        unsafe { ee_ustring_delete(self.rec) };
        self.rec = ptr::null_mut();
    }
}

/// A record to initialise (zeroed, no buffer): `UString(kUnset, ...)`'s, filled by an `ee_ustring_*` call.
#[no_mangle]
pub extern "C" fn ee_ustring_blank() -> *mut EeUString {
    Box::into_raw(Box::new(blank()))
}

/// `UString()`.
#[no_mangle]
pub extern "C" fn ee_ustring_new() -> *mut EeUString {
    let s = ee_ustring_blank();
    // SAFETY: a fresh record
    unsafe { ee_ustring_init(s) };
    s
}

/// `UString(unsigned long)`.
///
/// # Safety
/// None beyond the call's.
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_new_capacity(capacity: c_ulong) -> *mut EeUString {
    let s = ee_ustring_blank();
    // SAFETY: a fresh record
    unsafe { ee_ustring_init_capacity(s, capacity) };
    s
}

/// `UString(const UString&)`.
///
/// # Safety
/// `source` is a live record.
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_new_copy(source: *const EeUString) -> *mut EeUString {
    let s = ee_ustring_blank();
    // SAFETY: a fresh record; the caller's contract
    unsafe { ee_ustring_init_copy(s, source) };
    s
}

/// `UString(const char*)`.
///
/// # Safety
/// `source` is a C string.
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_new_text(source: *const c_char) -> *mut EeUString {
    let s = ee_ustring_blank();
    // SAFETY: a fresh record; the caller's contract
    unsafe { ee_ustring_init_text(s, source) };
    s
}

/// `~UString()`: the buffer and the record freed (NULL: nothing).
///
/// # Safety
/// `s` is NULL or a record from one of the makers above, initialised or blank, not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_delete(s: *mut EeUString) {
    if s.is_null() {
        return;
    }
    // SAFETY: the caller's contract (a blank record's NULL buffer frees nothing)
    unsafe {
        ee_ustring_free(s);
        drop(Box::from_raw(s));
    }
}

/// `operator const char*` (NULL for a NULL handle).
///
/// # Safety
/// `s` is NULL or a live record.
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_text(s: *const EeUString) -> *const c_char {
    if s.is_null() {
        ptr::null()
    } else {
        // SAFETY: the caller's contract
        unsafe { (*s).string }
    }
}

/// `GetLength()`.
///
/// # Safety
/// As [`ee_ustring_text`].
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_length(s: *const EeUString) -> c_ulong {
    // SAFETY: the caller's contract
    if s.is_null() {
        0
    } else {
        unsafe { (*s).length }
    }
}

/// `GetAllocatedLength()`.
///
/// # Safety
/// As [`ee_ustring_text`].
#[no_mangle]
pub unsafe extern "C" fn ee_ustring_capacity(s: *const EeUString) -> c_ulong {
    // SAFETY: the caller's contract
    if s.is_null() {
        0
    } else {
        unsafe { (*s).capacity }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_owns_its_record() {
        unsafe {
            let mut s = EeUStringObj { rec: ee_ustring_new_text(c"abc".as_ptr()) };
            assert_eq!(s.bytes(), b"abc");
            assert_eq!((ee_ustring_length(s.rec), ee_ustring_capacity(s.rec)), (3, 4));
            let c = ee_ustring_new_copy(s.rec);
            s.free();
            assert!(s.bytes().is_empty());
            assert_eq!(CStr::from_ptr(ee_ustring_text(c)).to_bytes(), b"abc");
            ee_ustring_delete(c);
            ee_ustring_delete(ptr::null_mut());
            assert_eq!(std::mem::size_of::<EeUStringObj>(), std::mem::size_of::<usize>());
        }
    }
}

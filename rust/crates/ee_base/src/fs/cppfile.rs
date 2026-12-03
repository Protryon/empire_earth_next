//! A C++ `FSFile*` from Rust: the byte and 32-bit primitives of the C++ class (its virtual `Read`/`Write`).
//! [`CppFile`] is an [`FsFile`] and an [`FsWrite`] over it, so any Rust body can read and write the C++ file it was
//! handed (the memory file's and the chunk's loads and saves, the strings' `Load`/`Save`, the path manager's save).
//! Since LLE/UI round 7 the calls are Rust's own: the object's kind ([`EeFsSpec::kind`], set by `FSMemoryFile`'s
//! constructors) says which class's virtual the C++ call would have reached, an `FSFileSpec`'s (spec.rs, on its
//! record) or an `FSMemoryFile`'s (memfile.rs, on its contents); File System.cpp's table of virtual calls is gone.
//! The unit tests put a logging table in its place (`tests::with_file`).
//!
//! The text calls are the `char*` overloads (`UString::Load`/`Save` used them), the byte calls the `unsigned char*`
//! ones; the C++ classes implement both the same way.

use std::ffi::{c_char, c_long, c_ulong, c_void};

use crate::fs::file::{FsFile, FsWrite};
use crate::fs::memfile::EeFsMemFile;
use crate::fs::spec::{EeFsMemFileObj, EeFsSpec, EeFsString, EE_FS_KIND_MEMORY};

/// A C++ `FSFile`'s calls: each the one virtual call it names; the counts are the C++ `unsigned long` out
/// arguments.
pub struct EeFsFileCalls {
    /// `Read(uint32_t&)`.
    pub read_u32: unsafe extern "C" fn(file: *mut c_void, value: *mut u32) -> i32,
    /// `Read(unsigned char*, length, read)`.
    pub read_bytes: unsafe extern "C" fn(file: *mut c_void, out: *mut u8, length: c_ulong, read: *mut c_ulong) -> i32,
    /// `Read(char*, length, read)`.
    pub read_text:
        unsafe extern "C" fn(file: *mut c_void, out: *mut c_char, length: c_ulong, read: *mut c_ulong) -> i32,
    /// `Write(const uint32_t&)`.
    pub write_u32: unsafe extern "C" fn(file: *mut c_void, value: u32) -> i32,
    /// `Write(const unsigned char*, length, written)`.
    pub write_bytes:
        unsafe extern "C" fn(file: *mut c_void, data: *const u8, length: c_ulong, written: *mut c_ulong) -> i32,
    /// `Write(const char*, length, written)`.
    pub write_text:
        unsafe extern "C" fn(file: *mut c_void, data: *const c_char, length: c_ulong, written: *mut c_ulong) -> i32,
    /// `Read(int32_t&)`.
    pub read_i32: unsafe extern "C" fn(file: *mut c_void, value: *mut i32) -> i32,
    /// `Read(float&)`.
    pub read_f32: unsafe extern "C" fn(file: *mut c_void, value: *mut f32) -> i32,
    /// `Write(const int32_t&)`.
    pub write_i32: unsafe extern "C" fn(file: *mut c_void, value: i32) -> i32,
    /// `Write(const float&)`.
    pub write_f32: unsafe extern "C" fn(file: *mut c_void, value: f32) -> i32,
    /// `Read(unsigned char&)`.
    pub read_u8: unsafe extern "C" fn(file: *mut c_void, value: *mut u8) -> i32,
    /// `Read(unsigned short&)`.
    pub read_u16: unsafe extern "C" fn(file: *mut c_void, value: *mut u16) -> i32,
    /// `Write(const unsigned char&)`.
    pub write_u8: unsafe extern "C" fn(file: *mut c_void, value: u8) -> i32,
    /// `Write(const unsigned short&)`.
    pub write_u16: unsafe extern "C" fn(file: *mut c_void, value: u16) -> i32,
    /// `GetIsOpen()`.
    pub is_open: unsafe extern "C" fn(file: *mut c_void) -> bool,
    /// `Read(bool&)`: the bool comes back as a byte, 0 or 1 (in: the old value).
    pub read_bool: unsafe extern "C" fn(file: *mut c_void, value: *mut u8) -> i32,
    /// `Write(const bool&)`.
    pub write_bool: unsafe extern "C" fn(file: *mut c_void, value: bool) -> i32,
}

// ---- the classes' virtuals by the object's kind

/// The memory file's contents, if `file` is an `FSMemoryFile`.
///
/// # Safety
/// `file` is a live C++ `FSFile` (its record from its first word on).
unsafe fn memory(file: *mut c_void) -> Option<*mut EeFsMemFile> {
    // SAFETY: the function's contract
    unsafe {
        ((*(file as *const EeFsSpec)).kind == EE_FS_KIND_MEMORY).then(|| (*(file as *const EeFsMemFileObj)).state)
    }
}

/// `Read(unsigned char*, length, read)` (also the `char*` overload); `read` NULL: the scalars' `ReadBytes`, whose
/// short read is a failure.
///
/// # Safety
/// `file` is a live C++ file, `out` valid for `length` bytes.
#[allow(clippy::unnecessary_cast)] // (c_long: 32 bits on Windows, 64 on LP64)
unsafe fn read(file: *mut c_void, out: *mut u8, length: c_ulong, read: *mut c_ulong) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match (memory(file), read.is_null()) {
            (Some(m), _) => crate::fs::ffi::ee_fs_mem_read(m, out, length as usize, read),
            (None, false) => crate::fs::spec::ee_fs_spec_read(file as *const EeFsSpec, out, length, read) as i32,
            (None, true) => crate::fs::spec::ee_fs_spec_read_value(file as *const EeFsSpec, out, length) as i32,
        }
    }
}

/// `Write(const unsigned char*, length, written)`; `written` NULL: the scalars' `WriteBytes`.
///
/// # Safety
/// `file` is a live C++ file, `data` valid for `length` bytes.
#[allow(clippy::unnecessary_cast)] // (c_long: 32 bits on Windows, 64 on LP64)
unsafe fn write(file: *mut c_void, data: *const u8, length: c_ulong, written: *mut c_ulong) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match (memory(file), written.is_null()) {
            (Some(m), _) => crate::fs::ffi::ee_fs_mem_write(m, data, length as usize, written),
            (None, false) => crate::fs::spec::ee_fs_spec_write(file as *const EeFsSpec, data, length, written) as i32,
            (None, true) => crate::fs::spec::ee_fs_spec_write_value(file as *const EeFsSpec, data, length) as i32,
        }
    }
}

// ---- the other virtuals the engine's network objects call on a C++ file (LLE/UI round 7: were the C++ hosts'
// calls in Network Engine.cpp): each the call an `FSFileSpec` or an `FSMemoryFile` makes, by the object's kind

/// `Read(unsigned char*, length, read)` on a C++ file (see `read`).
///
/// # Safety
/// `file` is a live C++ `FSFile`, `out` valid for `length` bytes, `r` writable.
pub unsafe fn file_read(file: *mut c_void, out: *mut u8, length: c_ulong, r: *mut c_ulong) -> i32 {
    // SAFETY: the function's contract
    unsafe { read(file, out, length, r) }
}

/// `Write(const unsigned char*, length, written)` on a C++ file (see `write`); `w` NULL: the scalars'.
///
/// # Safety
/// `file` is a live C++ `FSFile`, `data` valid for `length` bytes.
pub unsafe fn file_write(file: *mut c_void, data: *const u8, length: c_ulong, w: *mut c_ulong) -> i32 {
    // SAFETY: the function's contract
    unsafe { write(file, data, length, w) }
}

/// `Create()`: a memory file's `GetData() ? kErrorOK : kErrorFailed`, a disk file's create.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_create(file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => {
                if crate::fs::ffi::ee_fs_mem_data(m).is_null() {
                    crate::lle_enums::ESError::kErrorFailed as c_long
                } else {
                    0
                }
            }
            None => crate::fs::spec::ee_fs_spec_create(file as *mut EeFsSpec),
        }
    }
}

/// `Open(access)`.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_open(file: *mut c_void, access: c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => crate::fs::ffi::ee_fs_mem_open(m) as c_long,
            None => crate::fs::spec::ee_fs_spec_open(file as *mut EeFsSpec, access),
        }
    }
}

/// `Close()` (a memory file's temporary disk copy closed too).
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_close(file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => {
                let o = file as *mut EeFsMemFileObj;
                crate::fs::ffi::ee_fs_mem_close_disk(m, &mut (*o).spec.stream, &(*o).temporary_file_name) as c_long
            }
            None => crate::fs::spec::ee_fs_spec_close(file as *mut EeFsSpec),
        }
    }
}

/// `Delete()`.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_delete(file: *mut c_void) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => crate::fs::ffi::ee_fs_mem_delete(m) as c_long,
            None => crate::fs::spec::ee_fs_basic_delete(file as *const EeFsSpec),
        }
    }
}

/// `GetIsOpen()`.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_is_open(file: *mut c_void) -> bool {
    // SAFETY: the function's contract
    unsafe { is_open(file) }
}

/// `GetLength(outLength)`.
///
/// # Safety
/// `file` is a live C++ `FSFile`, `out` writable.
pub unsafe fn file_length(file: *mut c_void, out: *mut c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => crate::fs::ffi::ee_fs_mem_get_length(m, out) as c_long,
            None => crate::fs::spec::ee_fs_spec_get_length(file as *const EeFsSpec, out),
        }
    }
}

/// `GetFile()`'s text (the file name).
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_name(file: *mut c_void) -> *const c_char {
    // SAFETY: the function's contract: the record's name string
    unsafe { (*(file as *const EeFsSpec)).file.string() }
}

// ---- the C++ classes' members by kind (game core round 24: FSFile, FSFileSpec and FSMemoryFile have no vtable;
// each former virtual is a one-line C++ member calling one of these, which runs the body the object's class had: an
// `FSFileSpec`'s (spec.rs) or an `FSMemoryFile`'s (memfile.rs over its contents)

/// kErrorFailed, the memory file's answer to the disk-only members.
const FAILED: c_long = crate::lle_enums::ESError::kErrorFailed as c_long;

/// The memory file's object (its contents and temporary file), if `s` is an `FSMemoryFile`.
///
/// # Safety
/// `s` is a live C++ `FSFile`.
unsafe fn memory_obj(s: *mut EeFsSpec) -> Option<*mut EeFsMemFileObj> {
    // SAFETY: the function's contract
    unsafe { ((*s).kind == EE_FS_KIND_MEMORY).then_some(s as *mut EeFsMemFileObj) }
}

/// `FSFile::Delete()` by kind (a memory file: emptied and closed).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_delete(s: *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_delete(s.cast()) }
}

/// `FSFile::Close()` by kind (a memory file's temporary disk copy closed too).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_close(s: *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_close(s.cast()) }
}

/// `FSFile::Copy(destination, overwrite, keepTimes)` by kind (a memory file's contents to a disk file).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `destination` a C string.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_copy(
    s: *mut EeFsSpec,
    destination: *const c_char,
    overwrite: bool,
    keep_times: bool,
) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => crate::fs::ffi::ee_fs_mem_copy_disk((*o).state, destination, overwrite) as c_long,
            None => crate::fs::spec::ee_fs_spec_copy(s, destination, overwrite, keep_times),
        }
    }
}

/// `FSFile::Create()` by kind.
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_create(s: *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_create(s.cast()) }
}

/// `FSFile::DeleteDirectory()` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_delete_directory(s: *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(_) => FAILED,
            None => crate::fs::spec::ee_fs_spec_delete_directory(s),
        }
    }
}

/// `FSFile::FOpen(mode)` by kind (a memory file: a temporary disk copy).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `mode` a C string.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_fopen(s: *mut EeFsSpec, mode: *const c_char) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => crate::fs::ffi::ee_fs_mem_fopen_disk(
                (*o).state,
                mode,
                &mut (*o).spec.stream,
                &mut (*o).temporary_file_name,
            ) as c_long,
            None => crate::fs::spec::ee_fs_spec_fopen(s, mode),
        }
    }
}

/// `FSFile::GetFirstFile(pattern, out)` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` and `out` are live C++ files (different ones), `pattern` a C string, the startup strings as
/// [`crate::fs::spec::ee_fs_spec_init`].
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_first_file(
    s: *mut EeFsSpec,
    pattern: *const c_char,
    out: *mut EeFsSpec,
    startup_volume: *const EeFsString,
    startup_directory: *const EeFsString,
) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(_) => FAILED,
            None => crate::fs::spec::ee_fs_spec_first_file(s, pattern, out, startup_volume, startup_directory),
        }
    }
}

/// `FSFile::GetIsOpen()` by kind (a memory file is always open).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_is_open(s: *const EeFsSpec) -> bool {
    // SAFETY: the function's contract
    unsafe { is_open(s as *mut c_void) }
}

/// `FSFile::GetLength(out)` by kind (a memory file: the written length).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` writable.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_get_length(s: *const EeFsSpec, out: *mut c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_length(s as *mut c_void, out) }
}

/// `FSFile::GetNextFile(out)` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` and `out` are live C++ files.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_next_file(s: *mut EeFsSpec, out: *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(_) => FAILED,
            None => crate::fs::spec::ee_fs_spec_next_file(s, out),
        }
    }
}

/// `FSFile::GetParentDirectory(out)` by kind (a memory file: nothing).
///
/// # Safety
/// `s` and `out` are live C++ files.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_parent(s: *const EeFsSpec, out: *mut EeFsSpec) {
    // SAFETY: the function's contract
    unsafe {
        if (*s).kind != EE_FS_KIND_MEMORY {
            crate::fs::spec::ee_fs_spec_parent(s, out);
        }
    }
}

/// `FSFile::GetPosition(out)` by kind (a memory file: -1 closed or empty).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` writable.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_get_position(s: *const EeFsSpec, out: *mut c_long) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s as *mut EeFsSpec) {
            Some(o) => crate::fs::ffi::ee_fs_mem_get_position((*o).state, out) as c_long,
            None => crate::fs::spec::ee_fs_spec_get_position(s, out),
        }
    }
}

/// `FSFile::IsDirectory()` by kind (a memory file: false).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_is_directory(s: *const EeFsSpec) -> bool {
    // SAFETY: the function's contract
    unsafe { (*s).kind != EE_FS_KIND_MEMORY && crate::fs::spec::ee_fs_spec_is_directory(s) }
}

/// `FSFile::Lock()` (`unlock` false) or `Unlock()` (true) by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_lock(s: *const EeFsSpec, unlock: bool) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match ((*s).kind == EE_FS_KIND_MEMORY, unlock) {
            (true, _) => FAILED,
            (false, false) => crate::fs::spec::ee_fs_spec_lock(s),
            (false, true) => crate::fs::spec::ee_fs_spec_unlock(s),
        }
    }
}

/// `FSFile::Open(access)` by kind.
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_open(s: *mut EeFsSpec, access: c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_open(s.cast(), access) }
}

/// `FSFile::Read(unsigned char*, length, read)` by kind (also the `char*` overload); `read` NULL: the scalars'
/// `ReadBytes`, whose short read is a failure.
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` valid for `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_read(
    s: *mut EeFsSpec,
    out: *mut u8,
    length: c_ulong,
    read: *mut c_ulong,
) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_read(s.cast(), out, length, read) as c_long }
}

/// `FSFile::SetLength(ioLength, truncate)` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_set_length(s: *const EeFsSpec, length: c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        if (*s).kind == EE_FS_KIND_MEMORY {
            FAILED
        } else {
            crate::fs::spec::ee_fs_spec_set_length(s, length)
        }
    }
}

/// `FSFile::SetPosition(offset, origin, extend)` by kind (a memory file: within the written data).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[no_mangle]
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe extern "C" fn ee_fs_file_set_position(
    s: *mut EeFsSpec,
    offset: c_long,
    origin: c_ulong,
    extend: bool,
) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => crate::fs::ffi::ee_fs_mem_set_position((*o).state, offset as i64, origin as u32) as c_long,
            None => crate::fs::spec::ee_fs_spec_set_position(s, offset, origin, extend),
        }
    }
}

/// `FSFile::Write(const unsigned char*, length, written)` by kind (also the `char*` overload); `written` NULL: the
/// scalars' `WriteBytes`.
///
/// # Safety
/// `s` is a live C++ `FSFile`, `data` valid for `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_file_write(
    s: *mut EeFsSpec,
    data: *const u8,
    length: c_ulong,
    written: *mut c_ulong,
) -> c_long {
    // SAFETY: the function's contract
    unsafe { file_write(s.cast(), data, length, written) as c_long }
}

unsafe extern "C" fn read_value<T>(file: *mut c_void, value: *mut T) -> i32 {
    // SAFETY: as `read`
    unsafe { read(file, value.cast(), size_of::<T>() as c_ulong, std::ptr::null_mut()) }
}
unsafe extern "C" fn write_value<T>(file: *mut c_void, value: T) -> i32 {
    // SAFETY: as `write`
    unsafe { write(file, (&value as *const T).cast(), size_of::<T>() as c_ulong, std::ptr::null_mut()) }
}
unsafe extern "C" fn read_bytes(file: *mut c_void, out: *mut u8, length: c_ulong, r: *mut c_ulong) -> i32 {
    // SAFETY: as `read`
    unsafe { read(file, out, length, r) }
}
unsafe extern "C" fn read_text(file: *mut c_void, out: *mut c_char, length: c_ulong, r: *mut c_ulong) -> i32 {
    // SAFETY: as `read`
    unsafe { read(file, out.cast(), length, r) }
}
unsafe extern "C" fn write_bytes(file: *mut c_void, data: *const u8, length: c_ulong, w: *mut c_ulong) -> i32 {
    // SAFETY: as `write`
    unsafe { write(file, data, length, w) }
}
unsafe extern "C" fn write_text(file: *mut c_void, data: *const c_char, length: c_ulong, w: *mut c_ulong) -> i32 {
    // SAFETY: as `write`
    unsafe { write(file, data.cast(), length, w) }
}
unsafe extern "C" fn is_open(file: *mut c_void) -> bool {
    // SAFETY: as `read` (a memory file is always open)
    unsafe { memory(file).is_some() || (*(file as *const EeFsSpec)).is_open }
}
unsafe extern "C" fn read_bool(file: *mut c_void, value: *mut u8) -> i32 {
    // SAFETY: as `read`: the bool's byte read in place (kept on a short read), any non-zero byte true
    unsafe {
        let status = read_value(file, value);
        *value = u8::from(*value != 0);
        status
    }
}
unsafe extern "C" fn write_bool(file: *mut c_void, value: bool) -> i32 {
    // SAFETY: as `write`
    unsafe { write_value(file, u8::from(value)) }
}

/// The classes' calls.
static CALLS: EeFsFileCalls = EeFsFileCalls {
    read_u32: read_value::<u32>,
    read_bytes,
    read_text,
    write_u32: write_value::<u32>,
    write_bytes,
    write_text,
    read_i32: read_value::<i32>,
    read_f32: read_value::<f32>,
    write_i32: write_value::<i32>,
    write_f32: write_value::<f32>,
    read_u8: read_value::<u8>,
    read_u16: read_value::<u16>,
    write_u8: write_value::<u8>,
    write_u16: write_value::<u16>,
    is_open,
    read_bool,
    write_bool,
};

/// A C++ `FSFile*` (any subclass), read and written through its virtuals.
#[derive(Clone, Copy, Debug)]
pub struct CppFile(pub *mut c_void);

impl CppFile {
    fn calls(&self) -> &'static EeFsFileCalls {
        #[cfg(test)]
        if let Some(calls) = tests::table() {
            return calls;
        }
        &CALLS
    }
    /// `Read(char*, length, read)`: the status and the count.
    pub fn read_text(&mut self, out: &mut [u8]) -> (i32, c_ulong) {
        let mut read: c_ulong = 0;
        // SAFETY: the file is the live C++ object this was made from; `out` is valid for its length
        let status =
            unsafe { (self.calls().read_text)(self.0, out.as_mut_ptr().cast(), out.len() as c_ulong, &mut read) };
        (status, read)
    }
    /// `Read(int32_t&)`.
    pub fn read_i32(&mut self, value: &mut i32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().read_i32)(self.0, value) }
    }
    /// `Read(float&)`.
    pub fn read_f32(&mut self, value: &mut f32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().read_f32)(self.0, value) }
    }
    /// `Write(const int32_t&)`.
    pub fn write_i32(&mut self, value: i32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_i32)(self.0, value) }
    }
    /// `Write(const float&)`.
    pub fn write_f32(&mut self, value: f32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_f32)(self.0, value) }
    }
    /// `Read(unsigned char&)`.
    pub fn read_u8(&mut self, value: &mut u8) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().read_u8)(self.0, value) }
    }
    /// `Read(unsigned short&)`.
    pub fn read_u16(&mut self, value: &mut u16) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().read_u16)(self.0, value) }
    }
    /// `Write(const unsigned char&)`.
    pub fn write_u8(&mut self, value: u8) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_u8)(self.0, value) }
    }
    /// `Write(const unsigned short&)`.
    pub fn write_u16(&mut self, value: u16) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_u16)(self.0, value) }
    }
    /// `GetIsOpen()`.
    pub fn is_open(&self) -> bool {
        // SAFETY: as `read_text`
        unsafe { (self.calls().is_open)(self.0) }
    }
    /// `Read(bool&)`: the status (`value` is the C++ bool after the read, whatever the file's byte).
    pub fn read_bool(&mut self, value: &mut bool) -> i32 {
        let mut byte = u8::from(*value);
        // SAFETY: as `read_text`
        let status = unsafe { (self.calls().read_bool)(self.0, &mut byte) };
        *value = byte != 0;
        status
    }
    /// `Write(const bool&)`.
    pub fn write_bool(&mut self, value: bool) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_bool)(self.0, value) }
    }
    /// `Write(const char*, length, written)`: the status and the count.
    pub fn write_text(&mut self, data: &[u8]) -> (i32, c_ulong) {
        let mut written: c_ulong = 0;
        // SAFETY: as `read_text`
        let status =
            unsafe { (self.calls().write_text)(self.0, data.as_ptr().cast(), data.len() as c_ulong, &mut written) };
        (status, written)
    }
}

/// `FSFile::Read(long&)`: through a 32-bit copy that starts as the old value and is stored back even when the read
/// fails (`Read(int32_t&)`; 4 bytes on every data model).
///
/// # Safety
/// `file` is a live C++ `FSFile*`; `value` is valid.
#[no_mangle]
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe extern "C" fn ee_fs_read_long(file: *mut c_void, value: *mut c_long) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        let mut v = *value as i32;
        let status = CppFile(file).read_i32(&mut v);
        *value = v as c_long;
        status as c_long
    }
}

/// `FSFile::Read(unsigned long&)`: as [`ee_fs_read_long`] through `Read(uint32_t&)`.
///
/// # Safety
/// As [`ee_fs_read_long`].
#[no_mangle]
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe extern "C" fn ee_fs_read_ulong(file: *mut c_void, value: *mut c_ulong) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        let mut v = *value as u32;
        let status = CppFile(file).read_u32(&mut v);
        *value = v as c_ulong;
        status as c_long
    }
}

// (`c_ulong` is u32 on Windows, u64 on LP64)
#[allow(clippy::unnecessary_cast)]
impl FsFile for CppFile {
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().read_u32)(self.0, value) }
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        let mut read: c_ulong = 0;
        // SAFETY: as `read_text`
        let status = unsafe { (self.calls().read_bytes)(self.0, out.as_mut_ptr(), out.len() as c_ulong, &mut read) };
        (status, read as u32)
    }
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        let (status, read) = CppFile::read_text(self, out);
        (status, read as u32)
    }
}

#[allow(clippy::unnecessary_cast)]
impl FsWrite for CppFile {
    fn write_u32(&mut self, value: u32) -> i32 {
        // SAFETY: as `read_text`
        unsafe { (self.calls().write_u32)(self.0, value) }
    }
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        let mut written: c_ulong = 0;
        // SAFETY: as `read_text`
        let status = unsafe { (self.calls().write_bytes)(self.0, data.as_ptr(), data.len() as c_ulong, &mut written) };
        (status, written as u32)
    }
    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        let (status, written) = CppFile::write_text(self, data);
        (status, written as u32)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The registered table's file in the tests: a byte vector with a read position, every call logged.
    pub(crate) struct MemFile {
        pub(crate) data: Vec<u8>,
        pub(crate) pos: usize,
        pub(crate) log: Vec<String>,
    }

    unsafe fn mem<'a>(f: *mut c_void) -> &'a mut MemFile {
        unsafe { &mut *(f as *mut MemFile) }
    }
    unsafe extern "C" fn read_u32(f: *mut c_void, v: *mut u32) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push("read_u32".into());
        if m.pos + 4 > m.data.len() {
            return 0x12;
        }
        unsafe { *v = u32::from_le_bytes(m.data[m.pos..m.pos + 4].try_into().unwrap()) };
        m.pos += 4;
        0
    }
    unsafe fn read_any(f: *mut c_void, out: *mut u8, n: c_ulong, r: *mut c_ulong, what: &str) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("{what} {n}"));
        let k = (m.data.len() - m.pos).min(n as usize);
        unsafe { std::ptr::copy_nonoverlapping(m.data[m.pos..].as_ptr(), out, k) };
        m.pos += k;
        unsafe { *r = k as c_ulong };
        0
    }
    unsafe extern "C" fn read_bytes(f: *mut c_void, out: *mut u8, n: c_ulong, r: *mut c_ulong) -> i32 {
        unsafe { read_any(f, out, n, r, "read_bytes") }
    }
    unsafe extern "C" fn read_text(f: *mut c_void, out: *mut c_char, n: c_ulong, r: *mut c_ulong) -> i32 {
        unsafe { read_any(f, out.cast(), n, r, "read_text") }
    }
    unsafe extern "C" fn write_u32(f: *mut c_void, v: u32) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("write_u32 {v}"));
        m.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    unsafe fn write_any(f: *mut c_void, d: *const u8, n: c_ulong, w: *mut c_ulong, what: &str) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("{what} {n}"));
        m.data.extend_from_slice(unsafe { std::slice::from_raw_parts(d, n as usize) });
        unsafe { *w = n };
        0
    }
    unsafe extern "C" fn write_bytes(f: *mut c_void, d: *const u8, n: c_ulong, w: *mut c_ulong) -> i32 {
        unsafe { write_any(f, d, n, w, "write_bytes") }
    }
    unsafe extern "C" fn write_text(f: *mut c_void, d: *const c_char, n: c_ulong, w: *mut c_ulong) -> i32 {
        unsafe { write_any(f, d.cast(), n, w, "write_text") }
    }

    unsafe extern "C" fn read_i32(f: *mut c_void, v: *mut i32) -> i32 {
        let mut u = 0u32;
        let r = unsafe { read_u32(f, &mut u) };
        unsafe { mem(f) }.log.last_mut().unwrap().replace_range(.., "read_i32");
        if r == 0 {
            unsafe { *v = u as i32 };
        }
        r
    }
    unsafe extern "C" fn read_f32(f: *mut c_void, v: *mut f32) -> i32 {
        let mut u = 0u32;
        let r = unsafe { read_u32(f, &mut u) };
        unsafe { mem(f) }.log.last_mut().unwrap().replace_range(.., "read_f32");
        if r == 0 {
            unsafe { *v = f32::from_bits(u) };
        }
        r
    }
    unsafe extern "C" fn write_i32(f: *mut c_void, v: i32) -> i32 {
        let r = unsafe { write_u32(f, v as u32) };
        unsafe { mem(f) }.log.last_mut().unwrap().replace_range(.., &format!("write_i32 {v}"));
        r
    }
    unsafe extern "C" fn write_f32(f: *mut c_void, v: f32) -> i32 {
        let r = unsafe { write_u32(f, v.to_bits()) };
        unsafe { mem(f) }.log.last_mut().unwrap().replace_range(.., &format!("write_f32 {v}"));
        r
    }

    unsafe extern "C" fn read_u8(f: *mut c_void, v: *mut u8) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push("read_u8".into());
        let Some(&b) = m.data.get(m.pos) else { return 0x12 };
        unsafe { *v = b };
        m.pos += 1;
        0
    }
    unsafe extern "C" fn read_u16(f: *mut c_void, v: *mut u16) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push("read_u16".into());
        if m.pos + 2 > m.data.len() {
            return 0x12;
        }
        unsafe { *v = u16::from_le_bytes([m.data[m.pos], m.data[m.pos + 1]]) };
        m.pos += 2;
        0
    }
    unsafe extern "C" fn write_u8(f: *mut c_void, v: u8) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("write_u8 {v}"));
        m.data.push(v);
        0
    }
    unsafe extern "C" fn write_u16(f: *mut c_void, v: u16) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("write_u16 {v}"));
        m.data.extend_from_slice(&v.to_le_bytes());
        0
    }
    unsafe extern "C" fn is_open(f: *mut c_void) -> bool {
        let m = unsafe { mem(f) };
        m.log.push("is_open".into());
        true
    }
    unsafe extern "C" fn read_bool(f: *mut c_void, v: *mut u8) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push("read_bool".into());
        if m.pos >= m.data.len() {
            return 0x12;
        }
        unsafe { *v = u8::from(m.data[m.pos] != 0) };
        m.pos += 1;
        0
    }
    unsafe extern "C" fn write_bool(f: *mut c_void, v: bool) -> i32 {
        let m = unsafe { mem(f) };
        m.log.push(format!("write_bool {v}"));
        m.data.push(u8::from(v));
        0
    }

    static TABLE: EeFsFileCalls = EeFsFileCalls {
        read_u32,
        read_bytes,
        read_text,
        write_u32,
        write_bytes,
        write_text,
        read_i32,
        read_f32,
        write_i32,
        write_f32,
        read_u8,
        read_u16,
        write_u8,
        write_u16,
        is_open,
        read_bool,
        write_bool,
    };
    static LOCK: Mutex<()> = Mutex::new(());
    thread_local! {
        /// Whether this test thread's files are the logging table's.
        static USE_TABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// The logging table, on a thread that ran [`with_file`].
    pub(crate) fn table() -> Option<&'static EeFsFileCalls> {
        USE_TABLE.with(|u| u.get()).then_some(&TABLE)
    }

    /// Registers the test table and runs `f` on a file holding `data` (one test at a time).
    pub(crate) fn with_file<R>(data: &[u8], f: impl FnOnce(CppFile) -> R) -> (R, MemFile) {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        USE_TABLE.with(|u| u.set(true));
        let mut m = MemFile { data: data.to_vec(), pos: 0, log: Vec::new() };
        let r = f(CppFile(&mut m as *mut MemFile as *mut c_void));
        (r, m)
    }

    #[test]
    fn a_long_is_read_through_a_32_bit_copy_kept_on_a_short_read() {
        let ((), m) = with_file(&[0xfe, 0xff, 0xff, 0xff, 1, 2], |f| {
            let mut v: c_long = 5;
            // SAFETY: a registered file and a valid value
            assert_eq!(unsafe { ee_fs_read_long(f.0, &mut v) }, 0);
            assert_eq!(v, -2);
            let mut u: c_ulong = 9;
            // SAFETY: as above
            assert_eq!(unsafe { ee_fs_read_ulong(f.0, &mut u) }, 0x12);
            assert_eq!(u, 9);
        });
        assert_eq!(m.log, ["read_i32", "read_u32"]);
    }

    #[test]
    fn the_calls_reach_the_registered_table() {
        let ((), m) = with_file(&[7, 0, 0, 0, b'a', b'b', b'c'], |mut f| {
            let mut v = 0;
            assert_eq!(f.read_u32(&mut v), 0);
            assert_eq!(v, 7);
            let mut two = [0u8; 2];
            assert_eq!(FsFile::read_bytes(&mut f, &mut two), (0, 2));
            assert_eq!(&two, b"ab");
            let mut rest = [0u8; 4];
            assert_eq!(CppFile::read_text(&mut f, &mut rest), (0, 1));
            assert_eq!(f.write_u32(9), 0);
            assert_eq!(FsWrite::write_bytes(&mut f, b"xy"), (0, 2));
            assert_eq!(CppFile::write_text(&mut f, b"z"), (0, 1));
        });
        assert_eq!(m.log, ["read_u32", "read_bytes 2", "read_text 4", "write_u32 9", "write_bytes 2", "write_text 1"]);
        assert_eq!(&m.data[7..], &[9, 0, 0, 0, b'x', b'y', b'z']);
    }

    #[test]
    fn the_small_values_and_the_open_state_reach_the_table() {
        let ((), m) = with_file(&[7, 1, 2], |mut f| {
            assert!(f.is_open());
            let (mut b, mut s) = (0u8, 0u16);
            assert_eq!(f.read_u8(&mut b), 0);
            assert_eq!(f.read_u16(&mut s), 0);
            assert_eq!((b, s), (7, 0x201));
            assert_eq!(f.read_u8(&mut b), 0x12);
            assert_eq!(f.write_u8(5), 0);
            assert_eq!(f.write_u16(0x302), 0);
        });
        assert_eq!(m.log, ["is_open", "read_u8", "read_u16", "read_u8", "write_u8 5", "write_u16 770"]);
        assert_eq!(&m.data[3..], &[5, 2, 3]);
    }

    #[test]
    fn a_bool_is_read_as_any_non_zero_byte_and_kept_on_a_short_read() {
        let ((), m) = with_file(&[3, 0], |mut f| {
            let mut v = false;
            assert_eq!(f.read_bool(&mut v), 0);
            assert!(v);
            assert_eq!(f.read_bool(&mut v), 0);
            assert!(!v);
            v = true;
            assert_eq!(f.read_bool(&mut v), 0x12);
            assert!(v);
            assert_eq!(f.write_bool(true), 0);
        });
        assert_eq!(m.log, ["read_bool", "read_bool", "read_bool", "write_bool true"]);
        assert_eq!(&m.data[2..], &[1]);
    }

    #[test]
    fn a_memory_file_is_read_and_written_by_its_kind() {
        use crate::fs::ffi::{ee_fs_mem_free, ee_fs_mem_new, ee_fs_mem_set_position};
        use crate::fs::spec::{EeFsMemFileObj, EeFsString, TempSpec, EE_FS_KIND_MEMORY};
        let mut spec = TempSpec::new().into_inner();
        spec.kind = EE_FS_KIND_MEMORY;
        let state = ee_fs_mem_new(16, true, 1);
        let mut o = EeFsMemFileObj { spec, temporary_file_name: EeFsString::with_capacity(4), state, owns_state: true };
        let mut f = CppFile(&mut o as *mut EeFsMemFileObj as *mut c_void);
        assert!(f.is_open());
        assert_eq!(f.write_u32(0x0403_0201), 0);
        assert_eq!(f.write_bool(true), 0);
        assert_eq!(CppFile::write_text(&mut f, b"ab"), (0, 2));
        // SAFETY: the live contents
        unsafe { ee_fs_mem_set_position(state, 0, 0) };
        let (mut v, mut b, mut t) = (0u32, false, [0u8; 2]);
        assert_eq!(f.read_u32(&mut v), 0);
        assert_eq!(f.read_bool(&mut b), 0);
        assert_eq!(CppFile::read_text(&mut f, &mut t), (0, 2));
        assert_eq!((v, b, &t), (0x0403_0201, true, b"ab"));
        assert_ne!(f.read_u8(&mut 0), 0);
        // SAFETY: made above
        unsafe { ee_fs_mem_free(state) };
    }
}

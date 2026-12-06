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

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_void};

use crate::fs::file::{FsFile, FsWrite};
use crate::fs::memfile::EeFsMemFile;
use crate::fs::spec::{EeFsMemFileObj, EeFsSpec, EeFsString, EE_FS_KIND_MEMORY};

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
unsafe fn read(file: *mut c_void, out: *mut u8, length: u32, read: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match (memory(file), read.is_null()) {
            (Some(m), _) => {
                let mut empty = [];
                let slice =
                    if length == 0 { &mut empty[..] } else { std::slice::from_raw_parts_mut(out, length as usize) };
                let (result, got) = (*m).read(slice);
                if let (Some(got), false) = (got, read.is_null()) {
                    *read = got as u32;
                }
                result
            }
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
unsafe fn write(file: *mut c_void, data: *const u8, length: u32, written: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match (memory(file), written.is_null()) {
            (Some(m), _) => {
                let slice = if length == 0 { &[][..] } else { std::slice::from_raw_parts(data, length as usize) };
                let (result, wrote) = (*m).write(slice);
                if !written.is_null() {
                    *written = wrote as u32;
                }
                result
            }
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
pub unsafe fn file_read(file: *mut c_void, out: *mut u8, length: u32, r: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { read(file, out, length, r) }
}

/// `Write(const unsigned char*, length, written)` on a C++ file (see `write`); `w` NULL: the scalars'.
///
/// # Safety
/// `file` is a live C++ `FSFile`, `data` valid for `length` bytes.
pub unsafe fn file_write(file: *mut c_void, data: *const u8, length: u32, w: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { write(file, data, length, w) }
}

/// `Create()`: a memory file's `GetData() ? kErrorOK : kErrorFailed`, a disk file's create.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_create(file: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => {
                if (*m).data().is_none() {
                    crate::lle_enums::ESError::kErrorFailed as i32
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
pub unsafe fn file_open(file: *mut c_void, access: u32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => (*m).open() as i32,
            None => crate::fs::spec::ee_fs_spec_open(file as *mut EeFsSpec, access),
        }
    }
}

/// `Close()` (a memory file's temporary disk copy closed too).
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_close(file: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => {
                let o = file as *mut EeFsMemFileObj;
                crate::fs::ffi::ee_fs_mem_close_disk(m, &mut (*o).spec.stream, &(*o).temporary_file_name) as i32
            }
            None => crate::fs::spec::ee_fs_spec_close(file as *mut EeFsSpec),
        }
    }
}

/// `Delete()`.
///
/// # Safety
/// `file` is a live C++ `FSFile`.
pub unsafe fn file_delete(file: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => (*m).delete() as i32,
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
pub unsafe fn file_length(file: *mut c_void, out: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory(file) {
            Some(m) => {
                *out = (*m).length() as u32;
                crate::fs::status::OK
            }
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
const FAILED: i32 = crate::lle_enums::ESError::kErrorFailed as i32;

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
pub unsafe fn ee_fs_file_delete(s: *mut EeFsSpec) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_delete(s.cast()) }
}

/// `FSFile::Close()` by kind (a memory file's temporary disk copy closed too).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
pub unsafe fn ee_fs_file_close(s: *mut EeFsSpec) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_close(s.cast()) }
}

/// `FSFile::Copy(destination, overwrite, keepTimes)` by kind (a memory file's contents to a disk file).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `destination` a C string.
pub unsafe fn ee_fs_file_copy(s: *mut EeFsSpec, destination: *const c_char, overwrite: bool, keep_times: bool) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => crate::fs::ffi::ee_fs_mem_copy_disk((*o).state, destination, overwrite) as i32,
            None => crate::fs::spec::ee_fs_spec_copy(s, destination, overwrite, keep_times),
        }
    }
}

/// `FSFile::Create()` by kind.
///
/// # Safety
/// `s` is a live C++ `FSFile`.
pub unsafe fn ee_fs_file_create(s: *mut EeFsSpec) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_create(s.cast()) }
}

/// `FSFile::FOpen(mode)` by kind (a memory file: a temporary disk copy).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `mode` a C string.
pub unsafe fn ee_fs_file_fopen(s: *mut EeFsSpec, mode: *const c_char) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => crate::fs::ffi::ee_fs_mem_fopen_disk(
                (*o).state,
                mode,
                &mut (*o).spec.stream,
                &mut (*o).temporary_file_name,
            ) as i32,
            None => crate::fs::spec::ee_fs_spec_fopen(s, mode),
        }
    }
}

/// `FSFile::GetFirstFile(pattern, out)` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` and `out` are live C++ files (different ones), `pattern` a C string, the startup strings as
/// [`crate::fs::spec::ee_fs_spec_init`].
pub unsafe fn ee_fs_file_first_file(
    s: *mut EeFsSpec,
    pattern: *const c_char,
    out: *mut EeFsSpec,
    startup_volume: *const EeFsString,
    startup_directory: *const EeFsString,
) -> i32 {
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
pub unsafe fn ee_fs_file_is_open(s: *const EeFsSpec) -> bool {
    // SAFETY: the function's contract
    unsafe { is_open(s as *mut c_void) }
}

/// `FSFile::GetLength(out)` by kind (a memory file: the written length).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` writable.
pub unsafe fn ee_fs_file_get_length(s: *const EeFsSpec, out: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_length(s as *mut c_void, out) }
}

/// `FSFile::GetNextFile(out)` by kind (a memory file: kErrorFailed).
///
/// # Safety
/// `s` and `out` are live C++ files.
pub unsafe fn ee_fs_file_next_file(s: *mut EeFsSpec, out: *mut EeFsSpec) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(_) => FAILED,
            None => crate::fs::spec::ee_fs_spec_next_file(s, out),
        }
    }
}

/// `FSFile::GetPosition(out)` by kind (a memory file: -1 closed or empty).
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` writable.
pub unsafe fn ee_fs_file_get_position(s: *const EeFsSpec, out: *mut i32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s as *mut EeFsSpec) {
            Some(o) => {
                *out = (*(*o).state).position() as i32;
                crate::fs::status::OK
            }
            None => crate::fs::spec::ee_fs_spec_get_position(s, out),
        }
    }
}

/// `FSFile::Open(access)` by kind.
///
/// # Safety
/// `s` is a live C++ `FSFile`.
pub unsafe fn ee_fs_file_open(s: *mut EeFsSpec, access: u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_open(s.cast(), access) }
}

/// `FSFile::Read(unsigned char*, length, read)` by kind (also the `char*` overload); `read` NULL: the scalars'
/// `ReadBytes`, whose short read is a failure.
///
/// # Safety
/// `s` is a live C++ `FSFile`, `out` valid for `length` bytes.
pub unsafe fn ee_fs_file_read(s: *mut EeFsSpec, out: *mut u8, length: u32, read: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_read(s.cast(), out, length, read) as i32 }
}

/// `FSFile::SetPosition(offset, origin, extend)` by kind (a memory file: within the written data).
///
/// # Safety
/// `s` is a live C++ `FSFile`.
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe fn ee_fs_file_set_position(s: *mut EeFsSpec, offset: i32, origin: u32, extend: bool) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        match memory_obj(s) {
            Some(o) => (*(*o).state).set_position(offset as i64, origin as u32) as i32,
            None => crate::fs::spec::ee_fs_spec_set_position(s, offset, origin, extend),
        }
    }
}

/// `FSFile::Write(const unsigned char*, length, written)` by kind (also the `char*` overload); `written` NULL: the
/// scalars' `WriteBytes`.
///
/// # Safety
/// `s` is a live C++ `FSFile`, `data` valid for `length` bytes.
pub unsafe fn ee_fs_file_write(s: *mut EeFsSpec, data: *const u8, length: u32, written: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { file_write(s.cast(), data, length, written) as i32 }
}

unsafe fn read_value<T>(file: *mut c_void, value: &mut T) -> i32 {
    // SAFETY: as `read`
    unsafe { read(file, (value as *mut T).cast(), size_of::<T>() as u32, std::ptr::null_mut()) }
}

unsafe fn write_value<T>(file: *mut c_void, value: T) -> i32 {
    // SAFETY: as `write`
    unsafe { write(file, (&value as *const T).cast(), size_of::<T>() as u32, std::ptr::null_mut()) }
}

unsafe fn is_open(file: *mut c_void) -> bool {
    // SAFETY: as `read` (a memory file is always open)
    unsafe { memory(file).is_some() || (*(file as *const EeFsSpec)).is_open }
}

/// A C++ `FSFile*` (any subclass), read and written through its virtuals.
#[derive(Clone, Copy, Debug)]
pub struct CppFile(pub *mut c_void);

impl CppFile {
    fn read_val<T>(&mut self, value: &mut T) -> i32 {
        // SAFETY: the file is the live C++ object this was made from
        unsafe { read_value(self.0, value) }
    }
    fn write_val<T>(&mut self, value: T) -> i32 {
        // SAFETY: the file is the live C++ object this was made from
        unsafe { write_value(self.0, value) }
    }
    /// `Read(char*, length, read)`: the status and the count.
    pub fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_any(out, "read_text")) {
            return res;
        }
        let mut r: u32 = 0;
        // SAFETY: the file is the live C++ object this was made from; `out` is valid for its length
        let status = unsafe { read(self.0, out.as_mut_ptr(), out.len() as u32, &mut r) };
        (status, r)
    }
    /// `Read(int32_t&)`.
    pub fn read_i32(&mut self, value: &mut i32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_i32(value)) {
            return res;
        }
        self.read_val(value)
    }
    /// `Read(float&)`.
    pub fn read_f32(&mut self, value: &mut f32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_f32(value)) {
            return res;
        }
        self.read_val(value)
    }
    /// `Write(const int32_t&)`.
    pub fn write_i32(&mut self, value: i32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_i32(value)) {
            return res;
        }
        self.write_val(value)
    }
    /// `Write(const float&)`.
    pub fn write_f32(&mut self, value: f32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_f32(value)) {
            return res;
        }
        self.write_val(value)
    }
    /// `Read(unsigned char&)`.
    pub fn read_u8(&mut self, value: &mut u8) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_u8(value)) {
            return res;
        }
        self.read_val(value)
    }
    /// `Read(unsigned short&)`.
    pub fn read_u16(&mut self, value: &mut u16) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_u16(value)) {
            return res;
        }
        self.read_val(value)
    }
    /// `Write(const unsigned char&)`.
    pub fn write_u8(&mut self, value: u8) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_u8(value)) {
            return res;
        }
        self.write_val(value)
    }
    /// `Write(const unsigned short&)`.
    pub fn write_u16(&mut self, value: u16) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_u16(value)) {
            return res;
        }
        self.write_val(value)
    }
    /// `GetIsOpen()`.
    pub fn is_open(&self) -> bool {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| {
            m.log.push("is_open".into());
            true
        }) {
            return res;
        }
        // SAFETY: as `read_text`
        unsafe { is_open(self.0) }
    }
    /// `Read(bool&)`: the status (`value` is the C++ bool after the read, whatever the file's byte).
    pub fn read_bool(&mut self, value: &mut bool) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_bool(value)) {
            return res;
        }
        let mut byte = u8::from(*value);
        let status = self.read_val(&mut byte);
        *value = byte != 0;
        status
    }
    /// `Write(const bool&)`.
    pub fn write_bool(&mut self, value: bool) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_bool(value)) {
            return res;
        }
        self.write_val(u8::from(value))
    }
    /// `Write(const char*, length, written)`: the status and the count.
    pub fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_any(data, "write_text")) {
            return res;
        }
        let mut written: u32 = 0;
        // SAFETY: as `read_text`
        let status = unsafe { write(self.0, data.as_ptr(), data.len() as u32, &mut written) };
        (status, written)
    }
}

/// `FSFile::Read(long&)`: through a 32-bit copy that starts as the old value and is stored back even when the read
/// fails (`Read(int32_t&)`; 4 bytes on every data model).
///
/// # Safety
/// `file` is a live C++ `FSFile*`; `value` is valid.
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe fn ee_fs_read_long(file: *mut c_void, value: *mut i32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        let mut v = *value as i32;
        let status = CppFile(file).read_i32(&mut v);
        *value = v as i32;
        status as i32
    }
}

/// `FSFile::Read(unsigned long&)`: as [`ee_fs_read_long`] through `Read(uint32_t&)`.
///
/// # Safety
/// As [`ee_fs_read_long`].
#[allow(clippy::unnecessary_cast)] // (c_long/c_ulong: 32 bits on Windows, 64 on LP64)
pub unsafe fn ee_fs_read_ulong(file: *mut c_void, value: *mut u32) -> i32 {
    // SAFETY: the function's contract
    unsafe {
        let mut v = *value as u32;
        let status = CppFile(file).read_u32(&mut v);
        *value = v as u32;
        status as i32
    }
}

// (`c_ulong` is u32 on Windows, u64 on LP64)
#[allow(clippy::unnecessary_cast)]
impl FsFile for CppFile {
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.read_u32(value)) {
            return res;
        }
        // SAFETY: as `read_text`
        unsafe { read_value(self.0, value) }
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        #[cfg(test)]
        if let Some((status, r)) = tests::with_mem(self.0, |m| m.read_any(out, "read_bytes")) {
            return (status, r as u32);
        }
        let mut r: u32 = 0;
        // SAFETY: as `read_text`
        let status = unsafe { read(self.0, out.as_mut_ptr(), out.len() as u32, &mut r) };
        (status, r as u32)
    }
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        let (status, r) = CppFile::read_text(self, out);
        (status, r as u32)
    }
}

#[allow(clippy::unnecessary_cast)]
impl FsWrite for CppFile {
    fn write_u32(&mut self, value: u32) -> i32 {
        #[cfg(test)]
        if let Some(res) = tests::with_mem(self.0, |m| m.write_u32(value)) {
            return res;
        }
        // SAFETY: as `read_text`
        unsafe { write_value(self.0, value) }
    }
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        #[cfg(test)]
        if let Some((status, w)) = tests::with_mem(self.0, |m| m.write_any(data, "write_bytes")) {
            return (status, w as u32);
        }
        let mut written: u32 = 0;
        // SAFETY: as `read_text`
        let status = unsafe { write(self.0, data.as_ptr(), data.len() as u32, &mut written) };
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

    /// The test double's file: a byte vector with a read position, every call logged.
    pub(crate) struct MemFile {
        pub(crate) data: Vec<u8>,
        pub(crate) pos: usize,
        pub(crate) log: Vec<String>,
    }

    impl MemFile {
        pub(super) fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.log.push("read_u32".into());
            if self.pos + 4 > self.data.len() {
                return 0x12;
            }
            *v = u32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
            self.pos += 4;
            0
        }
        pub(super) fn read_any(&mut self, out: &mut [u8], what: &str) -> (i32, u32) {
            self.log.push(format!("{what} {}", out.len()));
            let k = (self.data.len() - self.pos).min(out.len());
            out[..k].copy_from_slice(&self.data[self.pos..self.pos + k]);
            self.pos += k;
            (0, k as u32)
        }
        pub(super) fn write_u32(&mut self, v: u32) -> i32 {
            self.log.push(format!("write_u32 {v}"));
            self.data.extend_from_slice(&v.to_le_bytes());
            0
        }
        pub(super) fn write_any(&mut self, data: &[u8], what: &str) -> (i32, u32) {
            self.log.push(format!("{what} {}", data.len()));
            self.data.extend_from_slice(data);
            (0, data.len() as u32)
        }
        pub(super) fn read_i32(&mut self, v: &mut i32) -> i32 {
            let mut u = 0u32;
            let r = self.read_u32(&mut u);
            self.log.last_mut().unwrap().replace_range(.., "read_i32");
            if r == 0 {
                *v = u as i32;
            }
            r
        }
        pub(super) fn read_f32(&mut self, v: &mut f32) -> i32 {
            let mut u = 0u32;
            let r = self.read_u32(&mut u);
            self.log.last_mut().unwrap().replace_range(.., "read_f32");
            if r == 0 {
                *v = f32::from_bits(u);
            }
            r
        }
        pub(super) fn write_i32(&mut self, v: i32) -> i32 {
            let r = self.write_u32(v as u32);
            self.log.last_mut().unwrap().replace_range(.., &format!("write_i32 {v}"));
            r
        }
        pub(super) fn write_f32(&mut self, v: f32) -> i32 {
            let r = self.write_u32(v.to_bits());
            self.log.last_mut().unwrap().replace_range(.., &format!("write_f32 {v}"));
            r
        }
        pub(super) fn read_u8(&mut self, v: &mut u8) -> i32 {
            self.log.push("read_u8".into());
            let Some(&b) = self.data.get(self.pos) else { return 0x12 };
            *v = b;
            self.pos += 1;
            0
        }
        pub(super) fn read_u16(&mut self, v: &mut u16) -> i32 {
            self.log.push("read_u16".into());
            if self.pos + 2 > self.data.len() {
                return 0x12;
            }
            *v = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
            self.pos += 2;
            0
        }
        pub(super) fn write_u8(&mut self, v: u8) -> i32 {
            self.log.push(format!("write_u8 {v}"));
            self.data.push(v);
            0
        }
        pub(super) fn write_u16(&mut self, v: u16) -> i32 {
            self.log.push(format!("write_u16 {v}"));
            self.data.extend_from_slice(&v.to_le_bytes());
            0
        }
        pub(super) fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.log.push("read_bool".into());
            if self.pos >= self.data.len() {
                return 0x12;
            }
            *v = self.data[self.pos] != 0;
            self.pos += 1;
            0
        }
        pub(super) fn write_bool(&mut self, v: bool) -> i32 {
            self.log.push(format!("write_bool {v}"));
            self.data.push(u8::from(v));
            0
        }
    }

    static LOCK: Mutex<()> = Mutex::new(());
    thread_local! {
        /// Whether this test thread's `CppFile` calls target a [`MemFile`].
        static USE_MEM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub(super) fn with_mem<R>(f: *mut c_void, op: impl FnOnce(&mut MemFile) -> R) -> Option<R> {
        USE_MEM.with(|u| u.get()).then(|| {
            // SAFETY: while `USE_MEM` is true on this thread, `CppFile.0` is the `&mut MemFile` from `with_file`.
            op(unsafe { &mut *(f as *mut MemFile) })
        })
    }

    struct ResetMem;
    impl Drop for ResetMem {
        fn drop(&mut self) {
            USE_MEM.with(|u| u.set(false));
        }
    }

    /// Runs `f` on a logging test file holding `data` (one test at a time).
    pub(crate) fn with_file<R>(data: &[u8], f: impl FnOnce(CppFile) -> R) -> (R, MemFile) {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        USE_MEM.with(|u| u.set(true));
        let _reset = ResetMem;
        let mut m = MemFile { data: data.to_vec(), pos: 0, log: Vec::new() };
        let r = f(CppFile(&mut m as *mut MemFile as *mut c_void));
        (r, m)
    }

    #[test]
    fn a_long_is_read_through_a_32_bit_copy_kept_on_a_short_read() {
        let ((), m) = with_file(&[0xfe, 0xff, 0xff, 0xff, 1, 2], |f| {
            let mut v: i32 = 5;
            // SAFETY: a registered file and a valid value
            assert_eq!(unsafe { ee_fs_read_long(f.0, &mut v) }, 0);
            assert_eq!(v, -2);
            let mut u: u32 = 9;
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
        use crate::fs::ffi::ee_fs_mem_new;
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
        unsafe { (*state).set_position(0, 0) };
        let (mut v, mut b, mut t) = (0u32, false, [0u8; 2]);
        assert_eq!(f.read_u32(&mut v), 0);
        assert_eq!(f.read_bool(&mut b), 0);
        assert_eq!(CppFile::read_text(&mut f, &mut t), (0, 2));
        assert_eq!((v, b, &t), (0x0403_0201, true, b"ab"));
        assert_ne!(f.read_u8(&mut 0), 0);
        // SAFETY: made above
        unsafe { drop(Box::from_raw(state)) };
    }
}

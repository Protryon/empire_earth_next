//! The C ABI of `FSMemoryFile`, `FSChunk` and `FSArchive` (`include/rust/ee_rust.h`, called by the facades in
//! `src/Low-Level Engine/File System`). Plain forwards: no logic beyond turning pointers into references.

use std::ffi::{c_char, c_long, c_ulong, c_void, CStr};
use std::slice;

use crate::fs::archive::Archive;
use crate::fs::chunk::EeFsChunk;
use crate::fs::cppfile::CppFile;
use crate::fs::memfile::EeFsMemFile;
use crate::fs::spec::EeFsString;
use crate::fs::status;

unsafe fn bytes<'a>(data: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        // SAFETY: the caller passes a valid buffer of `length` bytes (each function's contract)
        unsafe { slice::from_raw_parts(data, length) }
    }
}

unsafe fn c_bytes<'a>(text: *const c_char) -> &'a [u8] {
    // SAFETY: the caller passes a NUL-terminated string (each function's contract)
    unsafe { CStr::from_ptr(text) }.to_bytes()
}

// ---- FSMemoryFile ----

/// Creates `FSMemoryFile(inBlockSize, inGrowByDoubling, inBlockCount)`.
#[no_mangle]
pub extern "C" fn ee_fs_mem_new(block_size: usize, grow_by_doubling: bool, block_count: usize) -> *mut EeFsMemFile {
    Box::into_raw(Box::new(EeFsMemFile::new(block_size, grow_by_doubling, block_count)))
}

/// Creates a memory file holding a copy of `data` (`FSMemoryFile(inData, inLength, ...)`; the caller frees its buffer).
///
/// # Safety
/// `data` is valid for `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_new_over(
    data: *const u8,
    length: usize,
    block_size: usize,
    grow_by_doubling: bool,
) -> *mut EeFsMemFile {
    // SAFETY: the function's contract
    let buffer = unsafe { bytes(data, length) }.to_vec().into_boxed_slice();
    Box::into_raw(Box::new(EeFsMemFile::over(buffer, block_size, grow_by_doubling)))
}

/// Frees a memory file (the facade's `~FSMemoryFile`).
///
/// # Safety
/// `file` is null or came from this crate and is not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_free(file: *mut EeFsMemFile) {
    if !file.is_null() {
        // SAFETY: the function's contract
        drop(unsafe { Box::from_raw(file) });
    }
}

/// `Delete`.
///
/// # Safety
/// `file` is live.
pub unsafe fn ee_fs_mem_delete(file: *mut EeFsMemFile) -> i32 {
    // SAFETY: the function's contract
    unsafe { (*file).delete() }
}

/// `GetLength(outLength)`: always `kErrorOK`.
///
/// # Safety
/// `file` is live, `out` valid for a write.
pub unsafe fn ee_fs_mem_get_length(file: *const EeFsMemFile, out: *mut c_ulong) -> i32 {
    // SAFETY: the function's contract
    unsafe { *out = (*file).length() as c_ulong };
    status::OK
}

/// `GetPosition(outPosition)`: always `kErrorOK` (-1 closed or empty).
///
/// # Safety
/// `file` is live, `out` valid for a write.
pub unsafe fn ee_fs_mem_get_position(file: *const EeFsMemFile, out: *mut c_long) -> i32 {
    // SAFETY: the function's contract
    unsafe { *out = (*file).position() as i32 as c_long };
    status::OK
}

/// `Open`.
///
/// # Safety
/// `file` is live.
pub unsafe fn ee_fs_mem_open(file: *mut EeFsMemFile) -> i32 {
    // SAFETY: the function's contract
    unsafe { (*file).open() }
}

/// `GetData`; null when the file has no buffer.
///
/// # Safety
/// `file` is live.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_data(file: *const EeFsMemFile) -> *const u8 {
    // SAFETY: the function's contract
    unsafe { (*file).data() }.unwrap_or(std::ptr::null())
}

/// `Read`: `*out_read` is written unless the file has no buffer (`kErrorNotOpen`, the C++ left it untouched).
///
/// # Safety
/// `file` is live, `out` valid for `length` bytes, `out_read` null (the scalar reads) or valid for a write.
pub unsafe fn ee_fs_mem_read(file: *mut EeFsMemFile, out: *mut u8, length: usize, out_read: *mut c_ulong) -> i32 {
    let mut empty = [];
    let slice = if length == 0 {
        &mut empty[..]
    } else {
        // SAFETY: the function's contract
        unsafe { slice::from_raw_parts_mut(out, length) }
    };
    // SAFETY: the function's contract
    let (result, read) = unsafe { (*file).read(slice) };
    if let (Some(read), false) = (read, out_read.is_null()) {
        // SAFETY: the function's contract
        unsafe { *out_read = read as c_ulong };
    }
    result
}

/// `Write`.
///
/// # Safety
/// `file` is live, `data` valid for `length` bytes, `out_written` null (the scalar writes) or valid for a write.
pub unsafe fn ee_fs_mem_write(
    file: *mut EeFsMemFile,
    data: *const u8,
    length: usize,
    out_written: *mut c_ulong,
) -> i32 {
    // SAFETY: the function's contract
    let (result, written) = unsafe { (*file).write(bytes(data, length)) };
    if !out_written.is_null() {
        // SAFETY: the function's contract
        unsafe { *out_written = written as c_ulong };
    }
    result
}

/// `SetPosition`.
///
/// # Safety
/// `file` is live.
pub unsafe fn ee_fs_mem_set_position(file: *mut EeFsMemFile, offset: i64, origin: u32) -> i32 {
    // SAFETY: the function's contract
    unsafe { (*file).set_position(offset, origin) }
}

/// `Load(inFile)`.
///
/// # Safety
/// `file` is live, `file_obj` the live C++ `FSFile` (any subclass).
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_load_prefixed(file: *mut EeFsMemFile, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (file, ops) = (unsafe { &mut *file }, &mut CppFile(file_obj));
    file.load_prefixed(ops)
}

/// `Save(outFile)`.
///
/// # Safety
/// As `ee_fs_mem_load_prefixed`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_save_prefixed(file: *mut EeFsMemFile, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (file, ops) = (unsafe { &mut *file }, &mut CppFile(file_obj));
    file.save_prefixed(ops)
}

// ---- FSChunk ----

/// `FSChunk()`: fills the embedded state.
///
/// # Safety
/// `chunk` is valid for a write.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_init(chunk: *mut EeFsChunk) {
    // SAFETY: the function's contract
    unsafe { chunk.write(EeFsChunk::new()) };
}

/// `~FSChunk`: frees the payload.
///
/// # Safety
/// `chunk` is valid; its `data` is null or live and not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_free(chunk: *mut EeFsChunk) {
    // SAFETY: the function's contract
    unsafe { (*chunk).free() };
}

/// `GetChunkSize`: the size into `out_size` (untouched when the header is not loaded).
///
/// # Safety
/// `chunk` and `out_size` are valid.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_size(chunk: *const EeFsChunk, out_size: *mut c_ulong) -> bool {
    // SAFETY: the function's contract
    match unsafe { (*chunk).size() } {
        Some(size) => {
            // SAFETY: as above
            unsafe { *out_size = size as c_ulong };
            true
        }
        None => false,
    }
}

/// `LoadChunkHeader`.
///
/// # Safety
/// `chunk` is valid; `ops` the live C++ `FSFile` (any subclass).
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_load_header(chunk: *mut EeFsChunk, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (chunk, ops) = (unsafe { &mut *chunk }, &mut CppFile(file_obj));
    chunk.load_header(ops)
}

/// `LoadChunkFromFile`.
///
/// # Safety
/// As `ee_fs_chunk_load_header`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_load_from_file(chunk: *mut EeFsChunk, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (chunk, ops) = (unsafe { &mut *chunk }, &mut CppFile(file_obj));
    chunk.load_from_file(ops)
}

/// `SaveChunkToFile`.
///
/// # Safety
/// As `ee_fs_chunk_load_header`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_save_to_file(chunk: *mut EeFsChunk, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (chunk, ops) = (unsafe { &mut *chunk }, &mut CppFile(file_obj));
    chunk.save_to_file(ops)
}

/// `SkipChunk`.
///
/// # Safety
/// As `ee_fs_chunk_load_header`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_chunk_skip(chunk: *mut EeFsChunk, file_obj: *mut c_void) -> i32 {
    // SAFETY: the function's contract
    let (chunk, ops) = (unsafe { &mut *chunk }, &mut CppFile(file_obj));
    chunk.skip(ops)
}

// ---- FSArchive ----

/// `SetTag`: always `kErrorOK`.
///
/// # Safety
/// `archive` is valid; `name` and `value` NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_archive_set_tag(
    archive: *mut Archive,
    name: *const c_char,
    value: *const c_char,
) -> i32 {
    // SAFETY: the function's contract
    unsafe { (*archive).set_tag(c_bytes(name), c_bytes(value)) };
    status::OK
}

/// Receives a NUL-terminated byte string, valid during the call. `context` is the caller's.
pub type EeFsTextSink = unsafe extern "C" fn(context: *mut c_void, text: *const c_char);

/// `GetTag`: gives the value to `sink` and returns `kErrorOK`, or `kErrorNotFound`.
///
/// # Safety
/// `archive` is valid; `name` NUL-terminated; `sink` callable.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_archive_get_tag(
    archive: *const Archive,
    name: *const c_char,
    sink: EeFsTextSink,
    context: *mut c_void,
) -> i32 {
    // SAFETY: the function's contract
    match unsafe { (*archive).get_tag(c_bytes(name)) } {
        Some(value) => {
            give_text(sink, context, value);
            status::OK
        }
        None => status::NOT_FOUND,
    }
}

fn give_text(sink: EeFsTextSink, context: *mut c_void, text: &[u8]) {
    let mut owned = Vec::with_capacity(text.len() + 1);
    owned.extend_from_slice(text);
    owned.push(0);
    // SAFETY: the sink's contract: `owned` is valid during the call
    unsafe { sink(context, owned.as_ptr().cast()) };
}

/// `ListFiles`' selection: each matching name goes to `sink` in order.
///
/// # Safety
/// `archive` is valid; `pattern` NUL-terminated; `sink` callable.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_archive_list(
    archive: *const Archive,
    pattern: *const c_char,
    sink: EeFsTextSink,
    context: *mut c_void,
) {
    // SAFETY: the function's contract
    for name in unsafe { (*archive).list_matching(c_bytes(pattern)) } {
        give_text(sink, context, &name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    #[allow(clippy::unnecessary_cast)]
    fn mem_round_trip_through_the_c_abi() {
        let file = ee_fs_mem_new(8, true, 1);
        unsafe {
            let mut count = 0;
            assert_eq!(ee_fs_mem_write(file, [1u8, 2, 3].as_ptr(), 3, &mut count), status::OK);
            assert_eq!(count, 3);
            assert_eq!((*file).length(), 3);
            assert_eq!(ee_fs_mem_set_position(file, 1, 0), status::OK);
            let mut out = [0u8; 2];
            assert_eq!(ee_fs_mem_read(file, out.as_mut_ptr(), 2, &mut count), status::OK);
            assert_eq!(out, [2, 3]);
            assert_eq!(ee_fs_mem_delete(file), status::OK);
            assert!(ee_fs_mem_data(file).is_null());
            let mut untouched = 77;
            assert_eq!(ee_fs_mem_read(file, out.as_mut_ptr(), 2, &mut untouched), status::NOT_OPEN);
            assert_eq!(untouched, 77);
            let (mut length, mut position): (c_ulong, c_long) = (9, 9);
            assert_eq!(ee_fs_mem_get_length(file, &mut length), status::OK);
            assert_eq!(ee_fs_mem_get_position(file, &mut position), status::OK);
            assert_eq!((length as usize, position as i64), ((*file).length(), (*file).position()));
            ee_fs_mem_free(file);
        }
    }

    #[test]
    fn archive_tags_through_the_c_abi() {
        let mut archive = Archive::new();
        let (k, v) = (CString::new("k").unwrap(), CString::new("v").unwrap());
        unsafe {
            ee_fs_archive_set_tag(&mut archive, k.as_ptr(), v.as_ptr());
            let clone = archive.clone();
            let mut got = String::new();
            unsafe extern "C" fn take(ctx: *mut c_void, text: *const c_char) {
                *(ctx as *mut String) = CStr::from_ptr(text).to_str().unwrap().to_string();
            }
            assert_eq!(ee_fs_archive_get_tag(&clone, k.as_ptr(), take, (&mut got as *mut String).cast()), status::OK);
            assert_eq!(got, "v");
        }
    }

    #[test]
    fn chunk_state_lifecycle_through_the_c_abi() {
        let mut chunk = EeFsChunk::new();
        unsafe {
            ee_fs_chunk_init(&mut chunk);
            let mut size = 9;
            assert!(!ee_fs_chunk_size(&chunk, &mut size));
            assert_eq!(size, 9);
            assert!(chunk.begin_save().is_some());
            assert!(chunk.begin_save().is_none());
            chunk.finish_save(1, 2, 3);
            ee_fs_chunk_free(&mut chunk);
            assert!(chunk.data.is_null());
        }
    }
}

// ---- FSMemoryFile's disk copies (File System.cpp before LLE round 9)

/// cbindgen:ignore
mod disk {
    use std::ffi::{c_char, c_int, c_void};
    extern "C" {
        pub fn PlatFOpen(path: *const c_char, mode: *const c_char) -> *mut c_void;
        pub fn PlatDeleteFile(path: *const c_char) -> c_int;
        pub fn PlatGetTempDirectory(path: *mut c_char, size: u32) -> u32;
        pub fn PlatCreateTempFile(directory: *const c_char, prefix: *const c_char, path: *mut c_char) -> i32;
        pub fn PlatGetLastError() -> u32;
    }
}

/// The memory file's contents, compacted, written to a stdio stream (none when empty); the compaction's result.
unsafe fn write_contents(file: &mut EeFsMemFile, stream: *mut c_void) -> i32 {
    let result = file.compact();
    if result == status::OK {
        if let Some(data) = file.data() {
            let length = file.length();
            if length > 0 {
                // SAFETY: the caller's contract
                unsafe { libc::fwrite(data.cast(), 1, length, stream.cast()) };
            }
        }
    }
    result
}

/// `FSMemoryFile::Close`: the memory file closed; an `FOpen` stream closed and its temporary file deleted.
///
/// # Safety
/// `file` is live; `stream` is the object's `mStream`, `temporary` its `mTemporaryFileName`.
pub unsafe fn ee_fs_mem_close_disk(
    file: *mut EeFsMemFile,
    stream: *mut *mut c_void,
    temporary: *const EeFsString,
) -> i32 {
    // SAFETY: the caller's contract
    unsafe {
        let result = (*file).close();
        if (*stream).is_null() {
            return result;
        }
        libc::fclose((*stream).cast());
        // Fixed: the stream pointer was kept, so a second Close (the destructor's) closed the same FILE again
        *stream = std::ptr::null_mut();
        if (*temporary).length() > 0 {
            disk::PlatDeleteFile((*temporary).string());
        }
        result
    }
}

/// `~FSMemoryFile`: an owned state closed as `Close` closes it and freed; a borrowed one (a chunk's payload) left.
///
/// # Safety
/// As [`ee_fs_mem_close_disk`]; an owned `file` is not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_mem_finish(
    file: *mut EeFsMemFile,
    owns: bool,
    stream: *mut *mut c_void,
    temporary: *const EeFsString,
) {
    if owns {
        // SAFETY: the caller's contract
        unsafe {
            ee_fs_mem_close_disk(file, stream, temporary);
            ee_fs_mem_free(file);
        }
    }
}

/// `FSMemoryFile::Copy(inDestination, inFailIfExists, ...)`: the contents written to a disk file; kErrorAlreadyExists
/// when asked to fail on an existing file, kErrorNativeError when it cannot be created. The position is reset.
///
/// # Safety
/// `file` is live, `destination` a C string.
pub unsafe fn ee_fs_mem_copy_disk(file: *mut EeFsMemFile, destination: *const c_char, fail_if_exists: bool) -> i32 {
    // SAFETY: the caller's contract
    unsafe {
        let file = &mut *file;
        let existing = if fail_if_exists { disk::PlatFOpen(destination, c"r".as_ptr()) } else { std::ptr::null_mut() };
        let (result, stream) = if !existing.is_null() {
            (2, existing) // kErrorAlreadyExists
        } else {
            let stream = disk::PlatFOpen(destination, c"wb".as_ptr());
            if stream.is_null() {
                (1, stream) // kErrorNativeError
            } else {
                (write_contents(file, stream), stream)
            }
        };
        file.set_position(0, 0);
        if !stream.is_null() {
            libc::fclose(stream.cast());
        }
        result
    }
}

/// `FSMemoryFile::FOpen(inMode)`: the contents copied to a new temporary file (`EE_` in the temporary directory),
/// reopened with `mode` into `*stream` (its name in `temporary`); kErrorNativeError (the platform's error recorded)
/// when that fails. The memory file is open while the stream is.
///
/// # Safety
/// `file` is live; `stream` is the object's `mStream`, `temporary` its `mTemporaryFileName`; `mode` a C string.
pub unsafe fn ee_fs_mem_fopen_disk(
    file: *mut EeFsMemFile,
    mode: *const c_char,
    stream: *mut *mut c_void,
    temporary: *mut EeFsString,
) -> i32 {
    const PLAT_MAX_PATH: usize = 260;
    let mut directory = [0 as c_char; PLAT_MAX_PATH];
    let mut name = [0 as c_char; PLAT_MAX_PATH];
    let mut opened = false;
    let mut result = status::OK;
    // SAFETY: the caller's contract; the buffers hold PLAT_MAX_PATH bytes
    unsafe {
        let file = &mut *file;
        file.set_open(true);
        if disk::PlatGetTempDirectory(directory.as_mut_ptr(), 256) != 0
            && disk::PlatCreateTempFile(directory.as_ptr(), c"EE_".as_ptr(), name.as_mut_ptr()) != 0
        {
            crate::ustring::ee_ustring_assign_text((*temporary).us(), name.as_ptr());
            *stream = disk::PlatFOpen((*temporary).string(), c"w+b".as_ptr());
            if !(*stream).is_null() {
                result = write_contents(file, *stream);
                if result == status::OK {
                    // the C++ left the position at the end after writing the contents out
                    file.set_position(file.length() as i64, 0);
                }
                libc::fclose((*stream).cast());
                *stream = disk::PlatFOpen((*temporary).string(), mode);
                if (*stream).is_null() {
                    file.set_open(false);
                } else {
                    opened = true;
                }
            } else {
                crate::ustring::ee_ustring_assign_text((*temporary).us(), c"".as_ptr());
                file.set_open(false);
            }
        }
        if !opened {
            result = 1; // kErrorNativeError
            crate::error::ee_error_record_native(disk::PlatGetLastError() as std::ffi::c_ulong);
        }
    }
    result
}

#[cfg(test)]
mod disk_tests {
    use super::*;

    #[test]
    fn a_memory_file_is_copied_to_disk_and_opened_as_a_stream() {
        let file = ee_fs_mem_new(8, true, 1);
        let dir = std::env::temp_dir().join(format!("ee_fs_mem_disk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::ffi::CString::new(dir.join("copy.bin").to_str().unwrap()).unwrap();
        unsafe {
            let mut count = 0;
            ee_fs_mem_write(file, b"hello".as_ptr(), 5, &mut count);
            assert_eq!(ee_fs_mem_copy_disk(file, path.as_ptr(), false), status::OK);
            assert_eq!(std::fs::read(dir.join("copy.bin")).unwrap(), b"hello");
            assert_eq!(ee_fs_mem_copy_disk(file, path.as_ptr(), true), 2);
            // a temporary copy reopened for reading, then closed and deleted
            let mut temporary = EeFsString::with_capacity(16);
            let mut stream: *mut c_void = std::ptr::null_mut();
            assert_eq!(ee_fs_mem_fopen_disk(file, c"rb".as_ptr(), &mut stream, &mut temporary), status::OK);
            assert!(!stream.is_null());
            let name = std::path::PathBuf::from(String::from_utf8_lossy(temporary.bytes()).into_owned());
            assert_eq!(std::fs::read(&name).unwrap(), b"hello");
            assert_eq!(ee_fs_mem_close_disk(file, &mut stream, &temporary), status::OK);
            assert!(stream.is_null());
            assert!(!name.exists());
            temporary.free();
            ee_fs_mem_free(file);
        }
        crate::plat_core::test_remove_dir(&dir);
    }
}

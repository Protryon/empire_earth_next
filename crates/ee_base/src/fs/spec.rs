//! `FSBasicFile` and `FSFileSpec` whole in Rust (LLE lane round 5): a file named by volume, directory and file name,
//! opened and searched through the platform layer's files ([`game_file`]: std::fs, the Win32 behaviours kept).
//!
//! Each function follows the original member's steps: the same platform calls in the same order with the same
//! arguments, and the same native errors recorded (their Win32 codes, [`game_file::error_code`]).

use std::ffi::CStr;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

use crate::ustring::find_backwards;

use crate::fs::memfile::EeFsMemFile;
use crate::fs::status;
use crate::plat_sys::game_file::{self, win32, FindEntry, MappedFile, Search, Stream};

/// The engine's `kError*` codes used here past `crate::status`.
/// cbindgen:ignore
mod code {
    pub const NATIVE_ERROR: i32 = 1;
    pub const ALREADY_EXISTS: i32 = 2;
    pub const ALREADY_OPEN: i32 = 5;
    pub const NO_MORE_FILES: i32 = 7;
    pub const BAD_PATH: i32 = 0xe;
    pub const NOT_WRITABLE: i32 = 0xf;
    pub const NOT_READABLE: i32 = 0x10;
}

/// `FSFileAccess`
pub(crate) const FS_ACCESS_READ: u32 = 1;
pub(crate) const FS_ACCESS_WRITE: u32 = 2;
const FS_ACCESS_APPEND: u32 = 4;

/// `PLAT_MAX_PATH`
const MAX_PATH: u32 = game_file::MAX_PATH as u32;

// ------------------------------------------------------------------------------------------- the platform layer

#[cfg(test)]
thread_local! {
    /// The replays' view of the last native error recorded on this thread (`ee_error`'s value is process-wide).
    pub(crate) static LAST_NATIVE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `ESRecordNativeError(code)`.
fn record_code(code: u32) {
    crate::error::record_native_error(code);
    #[cfg(test)]
    if code != 0 {
        LAST_NATIVE.with(|l| l.set(code));
    }
}

/// `ESRecordNativeError(PlatGetLastError())` after a platform call failed with `error`.
pub(crate) fn record_native(error: &io::Error) {
    record_code(game_file::error_code(error));
}

/// A platform call given the wrong kind of handle (a file call on a search, a search call on a file) fails with
/// `ERROR_INVALID_HANDLE`, recorded: kErrorNativeError.
fn invalid_handle() -> i32 {
    record_code(win32::INVALID_HANDLE);
    code::NATIVE_ERROR
}

/// A handle or stream the original dropped without closing it (`mHandle = NULL` over a live handle): it stays open
/// until the process ends, so that later calls meet its sharing as they met the original's.
fn abandon<T>(value: T) {
    std::mem::forget(value);
}

/// `mHandle`: an open file or a directory search.
#[derive(Debug, Default)]
enum Handle {
    #[default]
    None,
    File(File),
    Search(Search),
}

/// `SetFilePointer`'s origins.
#[derive(Clone, Copy)]
enum Origin {
    Begin,
    Current,
    End,
}

/// `SetFilePointer(file, offset, NULL, origin)` -> the new position (its low 32 bits); a position before the start
/// is `ERROR_NEGATIVE_SEEK`.
fn seek(mut file: &File, offset: i32, origin: Origin) -> io::Result<u32> {
    let negative = || game_file::coded_error(io::ErrorKind::InvalidInput, win32::NEGATIVE_SEEK);
    let position = match origin {
        Origin::Begin if offset < 0 => return Err(negative()),
        Origin::Begin => SeekFrom::Start(offset as u64),
        Origin::Current => SeekFrom::Current(i64::from(offset)),
        Origin::End => SeekFrom::End(i64::from(offset)),
    };
    match file.seek(position) {
        Ok(position) => Ok(position as u32),
        Err(e) if e.kind() == io::ErrorKind::InvalidInput && cfg!(unix) => Err(negative()),
        Err(e) => Err(e),
    }
}

/// `ReadFile`: up to `out.len()` bytes -> how many, and the error that stopped it early.
fn read_into(mut file: &File, out: &mut [u8]) -> (usize, Option<io::Error>) {
    let mut done = 0;
    while done < out.len() {
        match file.read(&mut out[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return (done, Some(e)),
        }
    }
    (done, None)
}

/// `WriteFile`: all of `data` -> how many bytes went, and the error that stopped it early.
fn write_from(mut file: &File, data: &[u8]) -> (usize, Option<io::Error>) {
    let mut done = 0;
    while done < data.len() {
        match file.write(&data[done..]) {
            Ok(0) => return (done, Some(io::Error::from(io::ErrorKind::WriteZero))),
            Ok(n) => done += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return (done, Some(e)),
        }
    }
    (done, None)
}

/// Process-lifetime startup volume string (`gStartupVolume`).
pub(crate) fn startup_volume() -> EeFsString {
    crate::ustring::startup_path(false)
}

/// Process-lifetime startup directory string (`gStartupDirectory`).
pub(crate) fn startup_directory() -> EeFsString {
    crate::ustring::startup_path(true)
}

// ------------------------------------------------------------------------------------------- the records

/// A `UString` member ([`crate::ustring::UString`]).
pub type EeFsString = crate::ustring::UString;

/// An `FSMemoryFile`'s own state: its contents and the temporary disk copy `FOpen` made of them.
pub(super) struct MemoryState {
    pub(super) state: EeFsMemFile,
    pub(super) temporary_file_name: EeFsString,
}

/// An `FSMemoryFile`: a file spec whose contents are in memory. The same record as every other file (a
/// [`TempSpec`] whose [`EeFsSpec::memory`] is set), so a file handle is always an `EeFsSpec`.
#[repr(transparent)]
pub struct MemoryFile(TempSpec);

impl MemoryFile {
    pub fn new(state: EeFsMemFile) -> Self {
        Self::with_spec(TempSpec::startup(), state)
    }

    pub(super) fn with_spec(mut spec: TempSpec, state: EeFsMemFile) -> Self {
        spec.0.memory = Some(Box::new(MemoryState { state, temporary_file_name: EeFsString::new() }));
        Self(spec)
    }

    fn memory(&self) -> &MemoryState {
        self.0 .0.memory.as_deref().expect("a memory file has its state")
    }

    fn memory_mut(&mut self) -> &mut MemoryState {
        self.0 .0.memory.as_deref_mut().expect("a memory file has its state")
    }

    pub fn state(&self) -> &EeFsMemFile {
        &self.memory().state
    }

    pub fn state_mut(&mut self) -> &mut EeFsMemFile {
        &mut self.memory_mut().state
    }

    /// The name of the temporary disk copy `FOpen` made (empty without one).
    pub fn temporary_file_name(&self) -> &[u8] {
        self.memory().temporary_file_name.bytes()
    }

    /// The file's spec (its names, and the stream of an `FOpen` copy).
    pub fn spec(&self) -> &EeFsSpec {
        &self.0 .0
    }

    /// The file as a spec record, for a file handle.
    pub fn into_spec(self) -> TempSpec {
        self.0
    }

    /// `Close` of a memory file: the memory file closed; an `FOpen` stream closed and its temporary file deleted.
    pub(super) fn close_disk(&mut self) -> i32 {
        let spec = &mut self.0 .0;
        let Some(mut memory) = spec.memory.take() else { return status::FAILED };
        let result = crate::fs::ffi::mem_close_disk(&mut memory.state, spec, &memory.temporary_file_name);
        spec.memory = Some(memory);
        result
    }

    /// `FOpen` of a memory file: a temporary disk copy opened as the spec's stream.
    pub(super) fn fopen_disk(&mut self, mode: &CStr) -> i32 {
        let spec = &mut self.0 .0;
        let Some(mut memory) = spec.memory.take() else { return status::FAILED };
        let MemoryState { state, temporary_file_name } = &mut *memory;
        let result = crate::fs::ffi::mem_fopen_disk(state, mode, spec, temporary_file_name);
        spec.memory = Some(memory);
        result
    }

    fn from_spec(spec: &EeFsSpec) -> &Self {
        debug_assert!(spec.memory.is_some());
        // SAFETY: `MemoryFile` and `TempSpec` are `repr(transparent)` over `EeFsSpec`
        unsafe { &*std::ptr::from_ref(spec).cast::<Self>() }
    }

    fn from_spec_mut(spec: &mut EeFsSpec) -> &mut Self {
        debug_assert!(spec.memory.is_some());
        // SAFETY: `MemoryFile` and `TempSpec` are `repr(transparent)` over `EeFsSpec`
        unsafe { &mut *std::ptr::from_mut(spec).cast::<Self>() }
    }
}

/// `FSFileSpec` (and its base `FSBasicFile`): a file named by volume, directory and file name, on disk or (with
/// [`EeFsSpec::memory`]) in memory.
pub struct EeFsSpec {
    pub volume: EeFsString,
    pub directory: EeFsString,
    pub file: EeFsString,
    /// `mFileAccess`: Open's access, 1 = read
    pub file_access: u32,
    pub version: u32,
    pub is_open: bool,
    /// `mHandle`: the open file, or a search
    handle: Handle,
    /// `mStream`: FOpen's stream
    stream: Option<Stream>,
    /// An `FSMemoryFile`'s state; None for a file on disk.
    memory: Option<Box<MemoryState>>,
}

/// Borrowed view of an `FSFile`: a file on disk or a memory file.
#[derive(Clone, Copy)]
pub enum FsFileRef<'a> {
    Spec(&'a EeFsSpec),
    Mem(&'a MemoryFile),
}

/// Mutable view of an `FSFile`: a file on disk or a memory file.
pub enum FsFileMut<'a> {
    Spec(&'a mut EeFsSpec),
    Mem(&'a mut MemoryFile),
}

impl<'a> FsFileRef<'a> {
    /// The underlying `EeFsSpec` record.
    pub fn as_spec(self) -> &'a EeFsSpec {
        match self {
            FsFileRef::Spec(s) => s,
            FsFileRef::Mem(m) => m.spec(),
        }
    }
}

impl FsFileMut<'_> {
    /// The underlying `EeFsSpec` record.
    pub fn as_spec(&self) -> &EeFsSpec {
        match self {
            FsFileMut::Spec(s) => s,
            FsFileMut::Mem(m) => m.spec(),
        }
    }

    /// Mutable reference to the underlying `EeFsSpec` record.
    pub fn as_spec_mut(&mut self) -> &mut EeFsSpec {
        match self {
            FsFileMut::Spec(s) => s,
            FsFileMut::Mem(m) => &mut m.0 .0,
        }
    }
}

impl<'a> FsFileMut<'a> {
    /// The underlying `EeFsSpec` record, for as long as the file was borrowed.
    pub fn into_spec(self) -> &'a mut EeFsSpec {
        match self {
            FsFileMut::Spec(s) => s,
            FsFileMut::Mem(m) => &mut m.0 .0,
        }
    }
}

impl EeFsSpec {
    /// The file by what it is (`FSFile`'s virtual dispatch).
    pub fn as_file(&self) -> FsFileRef<'_> {
        if self.memory.is_some() {
            FsFileRef::Mem(MemoryFile::from_spec(self))
        } else {
            FsFileRef::Spec(self)
        }
    }

    /// The file by what it is, to read or write.
    pub fn as_file_mut(&mut self) -> FsFileMut<'_> {
        if self.memory.is_some() {
            FsFileMut::Mem(MemoryFile::from_spec_mut(self))
        } else {
            FsFileMut::Spec(self)
        }
    }

    /// Whether this is a memory file.
    pub fn is_memory(&self) -> bool {
        self.memory.is_some()
    }

    /// Whether a file is open or a search is in progress (`mHandle != NULL`).
    pub fn has_handle(&self) -> bool {
        !matches!(self.handle, Handle::None)
    }

    /// Whether an `FOpen` stream is open (`mStream != NULL`).
    pub fn has_stream(&self) -> bool {
        self.stream.is_some()
    }

    /// The `FOpen` stream (`GetStream()`), if any: read, written and sought as the C runtime's stream was.
    pub fn stream_mut(&mut self) -> Option<&mut Stream> {
        self.stream.as_mut()
    }

    /// The open file (`Open`), if any.
    pub fn file(&self) -> Option<&File> {
        match &self.handle {
            Handle::File(file) => Some(file),
            _ => None,
        }
    }

    /// The file name bytes (`GetFile()`).
    pub fn file_name_bytes(&self) -> &[u8] {
        self.file.bytes()
    }

    /// `GetVolume() + GetDirectory() + GetFile()` as a byte vector.
    pub fn full_path_bytes(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity(self.volume.bytes().len() + self.directory.bytes().len() + self.file.bytes().len());
        out.extend_from_slice(self.volume.bytes());
        out.extend_from_slice(self.directory.bytes());
        out.extend_from_slice(self.file.bytes());
        out
    }

    /// `FSBasicFile()`'s body: read access, version 0, closed.
    pub fn basic_init(&mut self) {
        self.version = 0;
        self.is_open = false;
        self.file_access = FS_ACCESS_READ;
    }

    /// `FSBasicFile(const FSBasicFile&)`'s body: the names assigned, version 0, closed, read access.
    pub fn basic_init_copy(&mut self, from: &EeFsSpec) {
        self.volume.assign_bytes(from.volume.bytes());
        self.directory.assign_bytes(from.directory.bytes());
        self.file.assign_bytes(from.file.bytes());
        self.version = 0;
        self.is_open = false;
        self.file_access = FS_ACCESS_READ;
    }

    /// `FSBasicFile::Delete`: deletes the file; kErrorAlreadyOpen when open, kErrorBadPath past `PLAT_MAX_PATH`.
    pub fn basic_delete(&self) -> i32 {
        if self.is_open {
            return code::ALREADY_OPEN;
        }
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            return code::BAD_PATH;
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        if let Err(e) = game_file::delete_file(&p) {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        status::OK
    }

    /// `FSFileSpec()`'s body: the startup volume and directory, no file name, closed, read access.
    pub fn init(&mut self, startup_volume: &EeFsString, startup_directory: &EeFsString) {
        self.volume.assign_bytes(startup_volume.bytes());
        self.directory.assign_bytes(startup_directory.bytes());
        reset(self);
    }

    /// `FSFileSpec(const FSFileSpec&)`: the base's copy, then no handle or stream.
    pub fn init_copy(&mut self, from: &EeFsSpec) {
        self.basic_init_copy(from);
        abandon(std::mem::take(&mut self.handle));
        abandon(self.stream.take());
    }

    /// `FSFileSpec(const UString&)`'s body: a full path split into volume (2 bytes), directory (through the last
    /// backslash) and file name; the startup directory when the path has 2 bytes or less or no backslash.
    pub fn init_path(&mut self, in_path: &EeFsString, startup_volume: &EeFsString, startup_directory: &EeFsString) {
        if in_path.length() > 2 {
            assign_substring(&mut self.volume, in_path, 0, 2);
            let last_char = in_path.at((in_path.length() as i32).wrapping_sub(1));
            if last_char == b'\\' as i8 {
                assign_substring(&mut self.directory, in_path, 2, in_path.length().wrapping_sub(2));
                self.file.assign_bytes(b"");
            } else {
                let index = find_backwards(in_path.bytes(), b"\\", u32::MAX);
                if index != in_path.length() {
                    assign_substring(&mut self.directory, in_path, 2, index.wrapping_sub(1));
                    assign_substring(
                        &mut self.file,
                        in_path,
                        index.wrapping_add(1),
                        in_path.length().wrapping_sub(index).wrapping_sub(1),
                    );
                } else {
                    self.volume.assign_bytes(startup_volume.bytes());
                    self.directory.assign_bytes(startup_directory.bytes());
                }
            }
        } else {
            self.volume.assign_bytes(startup_volume.bytes());
            self.directory.assign_bytes(startup_directory.bytes());
        }
        reset(self);
    }

    /// `~FSFileSpec()`'s body: an open file closed, else a search handle closed (a memory file's temporary copy
    /// closed and deleted first, `~FSMemoryFile`).
    pub fn finish(&mut self) {
        if let Some(mut memory) = self.memory.take() {
            crate::fs::ffi::mem_close_disk(&mut memory.state, self, &memory.temporary_file_name);
        }
        if self.is_open {
            self.close();
        } else if self.has_handle() {
            self.close_search();
        }
    }

    /// `operator=`: the names copied, closed, no handle or stream, read access.
    pub fn assign(&mut self, from: &EeFsSpec) {
        self.volume.assign_bytes(from.volume.bytes());
        self.directory.assign_bytes(from.directory.bytes());
        self.file.assign_bytes(from.file.bytes());
        reset(self);
    }

    /// `CloseSearchHandle` (`PlatFindClose` of the handle: an open file is left open, its handle dropped).
    pub fn close_search(&mut self) {
        match std::mem::take(&mut self.handle) {
            Handle::File(file) => abandon(file),
            Handle::Search(search) => drop(search),
            Handle::None => {}
        }
    }

    /// `Create`: an empty new file; kErrorFailed for a name with `:*?"<>|` or only spaces, kErrorAlreadyExists when it
    /// exists, kErrorBadPath past `PLAT_MAX_PATH`. The handle is dropped (set NULL) first, as the original did.
    pub fn create(&mut self) -> i32 {
        let name = self.file.bytes();
        let invalid = name.iter().position(|c| b":*?\"<>|".contains(c)).unwrap_or(name.len()) as u32;
        let spaces = name.iter().position(|&c| c != b' ').unwrap_or(name.len()) as u32;
        if invalid != self.file.length() || spaces == self.file.length() {
            return status::FAILED;
        }
        if !fits(&[&self.file, &self.volume, &self.directory]) {
            return code::BAD_PATH;
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        abandon(std::mem::take(&mut self.handle));
        match game_file::create_new(&p) {
            Ok(()) => status::OK,
            Err(e) => match game_file::error_code(&e) {
                win32::PATH_NOT_FOUND | win32::INVALID_NAME => status::FAILED,
                win32::FILE_EXISTS => code::ALREADY_EXISTS,
                _ => {
                    record_native(&e);
                    code::NATIVE_ERROR
                }
            },
        }
    }

    /// `CreateDirectory`: the spec's directory; kErrorAlreadyExists when present.
    pub fn create_directory(&self) -> i32 {
        if !fits(&[&self.volume, &self.directory]) {
            return code::BAD_PATH;
        }
        let p = path(&[&self.volume, &self.directory]);
        match game_file::create_directory(&p) {
            Ok(()) => status::OK,
            Err(e) if game_file::error_code(&e) == win32::ALREADY_EXISTS => code::ALREADY_EXISTS,
            Err(e) => {
                record_native(&e);
                code::NATIVE_ERROR
            }
        }
    }

    /// `Close`: the open file or the `FOpen` stream closed.
    pub fn close(&mut self) -> i32 {
        if !self.is_open {
            return status::OK;
        }
        match &self.handle {
            Handle::File(_) => {
                self.handle = Handle::None;
                self.is_open = false;
                status::OK
            }
            // `PlatFileClose` of a search handle
            Handle::Search(_) => invalid_handle(),
            Handle::None => {
                // fclose consumes the stream even on error
                let stream = self.stream.take();
                self.is_open = false;
                match stream.map(|mut s| s.flush()) {
                    Some(Ok(())) => status::OK,
                    Some(Err(e)) => {
                        record_native(&e);
                        code::NATIVE_ERROR
                    }
                    None => invalid_handle(),
                }
            }
        }
    }

    /// `Copy`: the file copied to `destination`; unless `keep_attributes`, the copy gets the source's attributes less
    /// read-only.
    pub fn copy_to(&self, destination: &CStr, fail_if_exists: bool, keep_attributes: bool) -> i32 {
        let p = path(&[&self.volume, &self.directory, &self.file]);
        let destination = destination.to_bytes();
        match game_file::copy(&p, destination, fail_if_exists) {
            Ok(()) => {
                if !keep_attributes && game_file::attributes(&p).is_ok() {
                    let _ = game_file::set_read_only(destination, false);
                }
                status::OK
            }
            Err(e) => {
                record_native(&e);
                code::NATIVE_ERROR
            }
        }
    }

    /// `DeleteDirectory`: the (empty) directory removed; kErrorFailed for the root `\`.
    pub fn delete_directory(&self) -> i32 {
        if !fits(&[&self.volume, &self.directory]) {
            return code::BAD_PATH;
        }
        if equals(&self.directory, b"\\") {
            return status::FAILED;
        }
        let p = path(&[&self.volume, &self.directory]);
        if let Err(e) = game_file::remove_directory(&p) {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        status::OK
    }

    /// `FOpen`: the file as a stdio stream (`PlatFOpen` with `mode`); open meanwhile, closed again on failure.
    pub fn fopen(&mut self, mode: &CStr) -> i32 {
        self.is_open = true;
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            self.is_open = false;
            return code::BAD_PATH;
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        if let Err(e) = self.open_stream(&p, mode.to_bytes()) {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        status::OK
    }

    /// Opens a resolved path as the spec's stream (a stream it had is dropped unclosed, as the original's). The
    /// caller decides whether to record the error (a probe for an existing file stays silent).
    pub(super) fn open_stream(&mut self, path: &[u8], mode: &[u8]) -> io::Result<()> {
        let opened = Stream::open(path, mode);
        self.is_open = opened.is_ok();
        let (stream, result) = match opened {
            Ok(stream) => (Some(stream), Ok(())),
            Err(e) => (None, Err(e)),
        };
        abandon(std::mem::replace(&mut self.stream, stream));
        result
    }

    /// The `FOpen` stream, while it is the spec's open file (no handle).
    fn open_stream_mut(&mut self) -> Option<&mut Stream> {
        if !self.is_open || self.has_handle() {
            return None;
        }
        self.stream.as_mut()
    }

    /// Read at most one buffer from an open text or binary stream (`fread`: until the buffer is full or the end).
    pub fn read_stream_chunk(&mut self, buffer: &mut [u8]) -> usize {
        let Some(stream) = self.open_stream_mut() else { return 0 };
        let mut done = 0;
        while done < buffer.len() {
            match stream.read(&mut buffer[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        done
    }

    /// Write through the stream opened with fopen, preserving its text mode (`fwrite`: how many bytes went).
    pub fn write_stream(&mut self, bytes: &[u8]) -> usize {
        let Some(stream) = self.open_stream_mut() else { return 0 };
        let mut done = 0;
        while done < bytes.len() {
            match stream.write(&bytes[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        done
    }

    /// `fflush` of the stream opened with fopen.
    pub fn flush_stream(&mut self) {
        if let Some(stream) = self.open_stream_mut() {
            let _ = stream.flush();
        }
    }

    /// Read one NUL-terminated line, including the newline when it fits.
    /// Never consume any of the following line or read past the output limit.
    pub fn read_stream_line(&mut self, line: &mut [u8]) -> bool {
        if line.len() < 2 {
            return false;
        }
        let mut len = 0;
        while len < line.len() - 1 && self.read_stream_chunk(&mut line[len..=len]) == 1 {
            len += 1;
            if line[len - 1] == b'\n' {
                break;
            }
        }
        line[len] = 0;
        len > 0
    }

    /// The rest of an `FOpen`ed file's stream, as `fread` reads it (text mode: CR LF comes back as LF).
    pub fn read_stream(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let n = self.read_stream_chunk(&mut buffer);
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buffer[..n]);
        }
        out
    }

    /// `GetFirstFile(pattern, outFile)`: a search of the spec's directory for `pattern`; the first entry that is not
    /// `.` or `..` into `out`. kErrorNotFound when nothing matches, kErrorFailed when the spec is not a directory.
    pub fn first_file(
        &mut self,
        pattern: &CStr,
        out: &mut EeFsSpec,
        startup_volume: &EeFsString,
        startup_directory: &EeFsString,
    ) -> i32 {
        if !self.is_directory() {
            return status::FAILED;
        }
        let mut p = path(&[&self.volume, &self.directory]);
        p.extend_from_slice(pattern.to_bytes());
        // FSFileSpec theSpec(thePath): only its volume and directory are read
        let whole = crate::ustring::UString::from_bytes(&p);
        let mut spec = TempSpec::new();
        spec.0.init_path(&whole, startup_volume, startup_directory);
        drop(whole);
        let started = Search::first(&p);
        let (search, entry) = match started {
            Ok((search, entry)) => (Handle::Search(search), Some(entry)),
            Err(_) => (Handle::None, None),
        };
        abandon(std::mem::replace(&mut self.handle, search));
        let Some(entry) = entry else { return status::NOT_FOUND };
        if entry.is_dots() {
            return self.next_file(out);
        }
        found(out, &spec.0.volume, &spec.0.directory, &entry);
        reset(out);
        status::OK
    }

    /// `GetNextFile`: the search's next entry that is not `.` or `..` into `out`; at the end the search is closed and
    /// kErrorNoMoreFiles returned. kErrorFailed without a search or when the spec is not a directory.
    pub fn next_file(&mut self, out: &mut EeFsSpec) -> i32 {
        if !(self.is_directory() && self.has_handle()) {
            return status::FAILED;
        }
        loop {
            let next = match &mut self.handle {
                Handle::Search(search) => search.next_entry(),
                // `PlatFindNext` of a file handle
                _ => Err(game_file::coded_error(io::ErrorKind::InvalidInput, win32::INVALID_HANDLE)),
            };
            let entry = match next {
                Ok(Some(entry)) => entry,
                Ok(None) => {
                    self.close_search();
                    return code::NO_MORE_FILES;
                }
                Err(e) => {
                    self.close_search();
                    record_native(&e);
                    return code::NATIVE_ERROR;
                }
            };
            if entry.is_dots() {
                if !(self.is_directory() && self.has_handle()) {
                    return status::FAILED;
                }
                continue;
            }
            found(out, &self.volume, &self.directory, &entry);
            reset(out);
            return status::OK;
        }
    }

    /// `GetLength` of the open file; kErrorFailed for a stream, kErrorNotOpen when closed.
    pub fn get_length(&self, out: &mut u32) -> i32 {
        if !self.is_open {
            return status::NOT_OPEN;
        }
        let file = match &self.handle {
            Handle::None => return status::FAILED,
            Handle::Search(_) => return invalid_handle(),
            Handle::File(file) => file,
        };
        match file.metadata() {
            Ok(meta) => {
                *out = meta.len() as u32;
                status::OK
            }
            Err(e) => {
                record_native(&e);
                code::NATIVE_ERROR
            }
        }
    }

    /// `GetParentDirectory`: the directory above the spec's (the root stays the root), no file name, closed.
    pub fn parent(&self, out: &mut EeFsSpec) {
        if equals(&self.directory, b"\\") {
            out.volume.assign_bytes(self.volume.bytes());
            out.directory.assign_bytes(self.directory.bytes());
        } else {
            let index = find_backwards(self.directory.bytes(), b"\\", self.directory.length().wrapping_sub(2));
            out.volume.assign_bytes(self.volume.bytes());
            assign_substring(&mut out.directory, &self.directory, 0, index.wrapping_add(1));
        }
        out.file.assign_bytes(b"");
        reset(out);
    }

    /// `GetPosition` in the open file; kErrorFailed for a stream, kErrorNotOpen when closed.
    pub fn get_position(&self, out: &mut i32) -> i32 {
        if !self.is_open {
            return status::NOT_OPEN;
        }
        let file = match &self.handle {
            Handle::None => return status::FAILED,
            Handle::Search(_) => return invalid_handle(),
            Handle::File(file) => file,
        };
        match seek(file, 0, Origin::Current) {
            Ok(position) => {
                *out = position as i32;
                status::OK
            }
            Err(e) => {
                record_native(&e);
                code::NATIVE_ERROR
            }
        }
    }

    /// `IsDirectory`: the spec names an existing directory and no file.
    pub fn is_directory(&self) -> bool {
        if self.file.length() != 0 || !fits(&[&self.volume, &self.directory]) {
            return false;
        }
        let p = path(&[&self.volume, &self.directory]);
        game_file::attributes(&p).is_ok_and(|attributes| attributes & game_file::ATTR_DIRECTORY != 0)
    }

    /// `Lock` (read-only on; kErrorAlreadyExists when it was).
    pub fn lock(&self) -> i32 {
        lock_file(self, true)
    }

    /// `Unlock` (read-only off; kErrorAlreadyExists when it was not read-only).
    pub fn unlock(&self) -> i32 {
        lock_file(self, false)
    }

    /// `Open`: the existing file for reading (1), writing (2), appending (4, at its end) or both (anything else).
    pub fn open(&mut self, access: u32) -> i32 {
        self.is_open = true;
        self.file_access = access;
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            self.is_open = false;
            return code::BAD_PATH;
        }
        let (read, write) = if access == FS_ACCESS_READ {
            (true, false)
        } else if access == FS_ACCESS_WRITE || access == FS_ACCESS_APPEND {
            (false, true)
        } else {
            (true, true)
        };
        let p = path(&[&self.volume, &self.directory, &self.file]);
        let opened = game_file::open_with(&p, read, write);
        let (handle, result) = match opened {
            Ok(file) => (Handle::File(file), Ok(())),
            Err(e) => (Handle::None, Err(e)),
        };
        abandon(std::mem::replace(&mut self.handle, handle));
        if let Err(e) = result {
            self.is_open = false;
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        if access & FS_ACCESS_APPEND != 0 {
            if let Err(e) = self.file().map_or(Ok(0), |file| seek(file, 0, Origin::End)) {
                self.handle = Handle::None;
                self.is_open = false;
                record_native(&e);
                return code::NATIVE_ERROR;
            }
        }
        status::OK
    }

    /// `Read(unsigned char*, length, outRead)`: up to `out.len()` bytes; kErrorEndOfFile when none are left.
    pub fn read_bytes(&self, out: &mut [u8]) -> (i32, u32) {
        if !self.is_open {
            return (status::NOT_OPEN, 0);
        }
        if !self.has_handle() {
            return (status::FAILED, 0);
        }
        if self.file_access & FS_ACCESS_READ == 0 {
            return (code::NOT_READABLE, 0);
        }
        if u32::try_from(out.len()).is_err() {
            return (status::FAILED, 0);
        }
        let Some(file) = self.file() else { return (invalid_handle(), 0) };
        match read_into(file, out) {
            (0, None) => (status::END_OF_FILE, 0),
            (0, Some(e)) => {
                record_native(&e);
                (code::NATIVE_ERROR, 0)
            }
            (count, _) => (status::OK, count as u32),
        }
    }

    /// The scalar `Read`s: `out.len()` bytes into `out`; kErrorFailed on a short read that reported OK.
    pub fn read_value_bytes(&self, out: &mut [u8]) -> i32 {
        let (result, read) = self.read_bytes(out);
        if read as usize != out.len() && result == status::OK {
            return status::FAILED;
        }
        result
    }

    /// `SetLength`: the open file ends at `length`.
    pub fn set_length(&self, length: u32) -> i32 {
        if !self.is_open {
            return status::NOT_OPEN;
        }
        if !self.has_handle() {
            return status::FAILED;
        }
        if self.file_access & 6 == 0 {
            return code::NOT_WRITABLE;
        }
        let Some(file) = self.file() else { return invalid_handle() };
        // SetFilePointer(length), then SetEndOfFile at the position
        if let Err(e) = seek(file, length as i32, Origin::Begin).and_then(|position| file.set_len(u64::from(position)))
        {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        status::OK
    }

    /// `SetPosition`: `offset` from the start (0), the current position (2) or the end (anything else); past the end
    /// only when `extend` on a file opened for writing (else kErrorBeyondEnd).
    pub fn set_position(&self, offset: i32, origin: u32, extend: bool) -> i32 {
        if !self.is_open {
            return status::NOT_OPEN;
        }
        let file = match &self.handle {
            Handle::None => return status::FAILED,
            Handle::Search(_) => return invalid_handle(),
            Handle::File(file) => file,
        };
        let length = match file.metadata() {
            Ok(meta) => meta.len() as u32,
            Err(e) => {
                record_native(&e);
                return code::NATIVE_ERROR;
            }
        };
        let method = match origin {
            0 => Origin::Begin,
            2 => Origin::Current,
            _ => Origin::End,
        };
        let position = match seek(file, 0, method) {
            Ok(position) => position,
            Err(e) => {
                record_native(&e);
                return code::NATIVE_ERROR;
            }
        };
        if position.wrapping_add(offset as u32) > length
            && !(extend && self.file_access & (FS_ACCESS_WRITE | FS_ACCESS_APPEND) != 0)
        {
            return status::BEYOND_END;
        }
        if let Err(e) = seek(file, offset, method) {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
        status::OK
    }

    /// `Write(const unsigned char*, length, outWritten)`: a native error on a short write.
    pub fn write_bytes(&self, data: &[u8]) -> (i32, u32) {
        if !self.is_open {
            return (status::NOT_OPEN, 0);
        }
        if !self.has_handle() {
            return (status::FAILED, 0);
        }
        if self.file_access & 6 == 0 {
            return (code::NOT_WRITABLE, 0);
        }
        if u32::try_from(data.len()).is_err() {
            return (status::FAILED, 0);
        }
        let Some(file) = self.file() else { return (invalid_handle(), 0) };
        match write_from(file, data) {
            (count, None) => (status::OK, count as u32),
            (count, Some(e)) => {
                record_native(&e);
                (code::NATIVE_ERROR, count as u32)
            }
        }
    }

    /// The scalar `Write`s: `data.len()` bytes of `data`.
    pub fn write_value_bytes(&self, data: &[u8]) -> i32 {
        self.write_bytes(data).0
    }

    /// The open file mapped whole (`PlatFileMap`); `ERROR_INVALID_HANDLE` when no file is open.
    pub fn map(&self) -> io::Result<MappedFile> {
        let file =
            self.file().ok_or_else(|| game_file::coded_error(io::ErrorKind::InvalidInput, win32::INVALID_HANDLE))?;
        MappedFile::map(file)
    }
}

/// A file's name and whole contents (a memory file's bytes, or the file on disk read whole); None when a disk file
/// is empty or does not open.
pub fn read_spec_bytes(spec: &EeFsSpec) -> Option<(Vec<u8>, Vec<u8>)> {
    let name = spec.file.bytes().to_vec();
    match spec.as_file() {
        FsFileRef::Mem(mem_obj) => Some((name, mem_obj.state().contents().to_vec())),
        FsFileRef::Spec(s) => Some((name, read_plat_file(&s.full_path_bytes())?)),
    }
}

/// A file at a game path read whole as the game's files open (`PlatFileOpen`); None when it does not open, cannot
/// be read or is empty.
pub fn read_plat_file(path: &[u8]) -> Option<Vec<u8>> {
    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let mut file = game_file::open_with(&path[..end], true, false).ok()?;
    let mut contents = Vec::new();
    file.read_to_end(&mut contents).ok()?;
    (!contents.is_empty()).then_some(contents)
}

/// A temporary `FSFileSpec`. Drop closes an open file or search before freeing the names.
#[repr(transparent)]
pub struct TempSpec(pub EeFsSpec);

impl EeFsSpec {
    /// A closed spec with no names allocated: what a spec's place holds while its file is moved elsewhere.
    pub(crate) fn inert() -> EeFsSpec {
        TempSpec::closed(EeFsString::unallocated)
    }
}

impl TempSpec {
    fn closed(name: impl Fn() -> EeFsString) -> EeFsSpec {
        EeFsSpec {
            volume: name(),
            directory: name(),
            file: name(),
            file_access: FS_ACCESS_READ,
            version: 0,
            is_open: false,
            handle: Handle::None,
            stream: None,
            memory: None,
        }
    }

    /// A scoped stream for an already-resolved path, with no name allocations.
    pub(super) fn stream(path: &[u8], mode: &[u8]) -> io::Result<Self> {
        let mut spec = Self(Self::closed(EeFsString::unallocated));
        spec.0.open_stream(path, mode)?;
        Ok(spec)
    }

    /// `FSBasicFile()`: three `UString(256)`, read access, version 0, closed.
    pub fn new() -> Self {
        Self(Self::closed(|| EeFsString::with_capacity(256)))
    }

    /// `FSFileSpec()` initialised with the process startup volume and directory.
    pub fn startup() -> Self {
        let mut s = Self::new();
        s.0.init(&startup_volume(), &startup_directory());
        s
    }

    /// `FSFileSpec(const FSFileSpec&)`: `UString()` members (the default capacity) assigned from `from`'s, closed.
    pub fn clone_from(from: &EeFsSpec) -> Self {
        let mut t = Self(Self::closed(EeFsString::new));
        t.0.init_copy(from);
        t
    }

    /// The record, its strings no longer freed here (it becomes part of another record).
    pub fn into_inner(mut self) -> EeFsSpec {
        // Leave an inert, allocation-free spec for Drop.
        std::mem::replace(&mut self.0, EeFsSpec::inert())
    }
}

impl Default for TempSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TempSpec {
    fn drop(&mut self) {
        // ~FSFileSpec(): an open file or a search closed, then the strings freed
        self.0.finish();
        for name in [&mut self.0.volume, &mut self.0.directory, &mut self.0.file] {
            *name = EeFsString::unallocated();
        }
    }
}

/// A path built as the original's local `thePath = a + b (+ c)`: only its text is used (a platform call's argument,
/// which ends at a NUL).
fn path(parts: &[&EeFsString]) -> Vec<u8> {
    let mut p = Vec::with_capacity(MAX_PATH as usize + 1);
    for s in parts {
        p.extend_from_slice(s.bytes());
    }
    if let Some(nul) = p.iter().position(|&c| c == 0) {
        p.truncate(nul);
    }
    p
}

/// `a.GetLength() + b.GetLength() (+ c.GetLength()) <= PLAT_MAX_PATH`, in `unsigned long`.
fn fits(parts: &[&EeFsString]) -> bool {
    parts.iter().fold(0u32, |n, s| n.wrapping_add(s.length())) <= MAX_PATH
}

/// `out = s.GetSubstring(start, length)`
fn assign_substring(out: &mut EeFsString, s: &EeFsString, start: u32, length: u32) {
    let bytes = s.bytes();
    let start = (start as usize).min(bytes.len());
    let end = start.saturating_add(length as usize).min(bytes.len());
    let sub = bytes[start..end].to_vec();
    out.assign_bytes(&sub);
}

/// `a == "text"` (strcmp)
fn equals(a: &EeFsString, text: &[u8]) -> bool {
    a.bytes() == text
}

/// The fields every output spec of the original reset: closed, no handle or stream (dropped unclosed), read access.
fn reset(s: &mut EeFsSpec) {
    abandon(std::mem::take(&mut s.handle));
    abandon(s.stream.take());
    s.is_open = false;
    s.file_access = FS_ACCESS_READ;
}

/// The search's entry into `out` (the original's two branches: a directory gets the name and a backslash on its
/// directory, a file its name).
fn found(out: &mut EeFsSpec, volume: &EeFsString, directory: &EeFsString, entry: &FindEntry) {
    out.volume.assign_bytes(volume.bytes());
    if entry.attributes & game_file::ATTR_DIRECTORY > 0 {
        let mut dir = directory.bytes().to_vec();
        dir.extend_from_slice(&entry.name);
        out.directory.assign_bytes(&dir);
        out.directory.append_bytes(b"\\");
        out.file.assign_bytes(b"");
    } else {
        out.directory.assign_bytes(directory.bytes());
        out.file.assign_bytes(&entry.name);
    }
}

/// `Lock` (read-only on; kErrorAlreadyExists when it was) and `Unlock` (read-only off; kErrorAlreadyExists when it
/// was not read-only).
fn lock_file(s: &EeFsSpec, on: bool) -> i32 {
    if !fits(&[&s.volume, &s.directory, &s.file]) {
        return code::BAD_PATH;
    }
    let p = path(&[&s.volume, &s.directory, &s.file]);
    let attributes = match game_file::attributes(&p) {
        Ok(attributes) => attributes,
        Err(e) => {
            record_native(&e);
            return code::NATIVE_ERROR;
        }
    };
    if (attributes & game_file::ATTR_READONLY != 0) == on {
        return code::ALREADY_EXISTS;
    }
    if let Err(e) = game_file::set_read_only(&p, on) {
        record_native(&e);
        return code::NATIVE_ERROR;
    }
    status::OK
}

/// A file of a directory read whole as `FOpen("r")` and `fread` read it (text mode: CR LF comes back as LF), or
/// `None` when it does not open (the Error System's `Filter.txt`; its native error is not recorded, as before).
pub(crate) fn read_text_file(volume: &EeFsString, directory: &EeFsString, file: &[u8]) -> Option<Vec<u8>> {
    let name = EeFsString::from_bytes(file);
    let parts = [volume, directory, &name];
    if !fits(&parts) {
        return None;
    }
    let mut spec = TempSpec::stream(&path(&parts), b"r").ok()?;
    Some(spec.0.read_stream())
}

// ------------------------------------------------------------------------------------------- File System.cpp

/// `FSGetVolumeAndDirectory`: the path's volume (its first two bytes, or a UNC `\\server` up to the next
/// backslash) and directory (the rest, with a backslash added) into `out`'s volume and directory.
pub fn volume_and_directory(in_path: &EeFsString, out: &mut EeFsSpec) {
    let mut volume = crate::ustring::UString::with_capacity(256);
    let mut directory = crate::ustring::UString::with_capacity(256);
    assign_substring(&mut volume, in_path, 0, 2);
    if !equals(&volume, b"\\\\") {
        assign_substring(&mut directory, in_path, 2, in_path.length().wrapping_sub(2));
    } else {
        let offset = crate::ustring::find(in_path.bytes(), b"\\", 2);
        assign_substring(&mut volume, in_path, 0, offset);
        assign_substring(&mut directory, in_path, offset, in_path.length().wrapping_sub(offset));
    }
    directory.append_bytes(b"\\");
    out.volume.assign_bytes(volume.bytes());
    out.directory.assign_bytes(directory.bytes());
}

/// `FSInitialize`: the startup volume and directory (upper case) from the path, or from the current directory when
/// the path is empty or not a directory.
pub fn ee_fs_initialize(in_path: &EeFsString, startup_volume: &mut EeFsString, startup_directory: &mut EeFsString) {
    let mut spec = TempSpec::new();
    spec.0.init(startup_volume, startup_directory);
    let mut found = false;
    if in_path.length() > 0 {
        volume_and_directory(in_path, &mut spec.0);
        found = spec.0.is_directory();
    }
    if !found {
        // GetCurrentDirectory into a PLAT_MAX_PATH buffer: nothing when it fails or does not fit
        let current = game_file::current_directory().ok().filter(|c| c.len() < MAX_PATH as usize).unwrap_or_default();
        let mut p = crate::ustring::UString::with_capacity(MAX_PATH);
        p.assign_bytes(&current);
        volume_and_directory(&p, &mut spec.0);
    }
    startup_volume.assign_bytes(spec.0.volume.bytes());
    startup_directory.assign_bytes(spec.0.directory.bytes());
    startup_volume.change_case(true);
    startup_directory.change_case(true);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A spec as `FSFileSpec()` makes one over the given startup strings (the C++ members' `UString(256)`).
    pub(crate) fn spec(volume: &EeFsString, directory: &EeFsString) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.basic_init();
        s.0.init(volume, directory);
        s
    }

    pub(crate) fn text(s: &str) -> EeFsString {
        let mut r = EeFsString::with_capacity(256);
        r.assign_bytes(s.as_bytes());
        r
    }

    #[test]
    fn a_path_splits_into_volume_directory_and_file() {
        let (v, d) = (text("C:"), text("\\start\\"));
        for (input, volume, directory, file) in [
            ("C:\\a\\b.txt", "C:", "\\a\\", "b.txt"),
            ("C:\\a\\", "C:", "\\a\\", ""),
            ("D:\\x", "D:", "\\", "x"),
            ("ab", "C:", "\\start\\", ""),
            ("abc.txt", "C:", "\\start\\", ""),
        ] {
            let mut s = spec(&v, &d);
            let p = text(input);
            s.0.init_path(&p, &v, &d);
            assert_eq!(s.0.volume.bytes(), volume.as_bytes(), "{input}");
            assert_eq!(s.0.directory.bytes(), directory.as_bytes(), "{input}");
            assert_eq!(s.0.file.bytes(), file.as_bytes(), "{input}");
            assert!(!s.0.is_open && !s.0.has_handle() && s.0.file_access == FS_ACCESS_READ);
        }
    }

    #[test]
    fn the_parent_of_the_root_is_the_root() {
        let (v, d) = (text("C:"), text("\\a\\b\\"));
        let s = spec(&v, &d);
        let mut out = spec(&v, &d);
        s.0.parent(&mut out.0);
        assert_eq!(out.0.directory.bytes(), b"\\a\\");
        let root = spec(&v, &text("\\"));
        root.0.parent(&mut out.0);
        assert_eq!(out.0.directory.bytes(), b"\\");
    }

    #[test]
    fn a_closed_spec_refuses_io_and_create_checks_the_name() {
        let (v, d) = (text("C:"), text("\\"));
        let mut s = spec(&v, &d);
        let mut n: u32 = 0;
        let mut p: i32 = 0;
        let mut b = [0u8; 4];
        assert_eq!(s.0.read_bytes(&mut b).0, status::NOT_OPEN);
        assert_eq!(s.0.write_bytes(&b).0, status::NOT_OPEN);
        assert_eq!(s.0.get_length(&mut n), status::NOT_OPEN);
        assert_eq!(s.0.get_position(&mut p), status::NOT_OPEN);
        assert_eq!(s.0.close(), status::OK);
        for bad in ["", "  ", "a?b", "c:d", "e|f"] {
            s.0.file.assign_bytes(bad.as_bytes());
            assert_eq!(s.0.create(), status::FAILED, "{bad:?}");
        }
        s.0.file.assign_bytes(&[b'x'; 300]);
        assert_eq!(s.0.create(), code::BAD_PATH);
        assert_eq!(s.0.open(1), code::BAD_PATH);
        assert!(!s.0.is_open);
    }

    #[test]
    fn a_file_round_trips_through_a_real_directory() {
        let dir = std::env::temp_dir().join(format!("ee_fs_spec_unit_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let native = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
        // the game's form (the POSIX layer maps it back): a 2-byte volume, then the directory
        let game = if cfg!(windows) { native.clone() } else { format!("C:{}", native.replace('/', "\\")) };
        let (v, d) = (text(&game[..2]), text(&game[2..]));
        let mut s = spec(&v, &d);
        s.0.file.assign_bytes(b"f.bin");
        assert_eq!(s.0.create(), status::OK);
        assert_eq!(s.0.create(), code::ALREADY_EXISTS);
        assert_eq!(s.0.open(3), status::OK);
        let v32 = 0x1234_5678u32.to_le_bytes();
        assert_eq!(s.0.write_value_bytes(&v32), status::OK);
        let mut n: u32 = 0;
        assert_eq!(s.0.get_length(&mut n), status::OK);
        assert_eq!(n, 4);
        assert_eq!(s.0.set_position(5, 0, false), status::BEYOND_END);
        assert_eq!(s.0.set_position(0, 0, false), status::OK);
        let mut b = [0u8; 4];
        assert_eq!(s.0.read_value_bytes(&mut b), status::OK);
        assert_eq!(b, v32);
        assert_eq!(s.0.read_value_bytes(&mut b), status::END_OF_FILE);
        assert_eq!(s.0.close(), status::OK);
        assert_eq!(s.0.fopen(c"rb"), status::OK);
        let mut first = [0; 2];
        assert_eq!(s.0.read_stream_chunk(&mut first), first.len());
        assert_eq!(first, v32[..2]);
        assert_eq!(s.0.read_stream(), v32[2..]);
        assert_eq!(s.0.read_stream_chunk(&mut first), 0);
        assert_eq!(s.0.close(), status::OK);
        assert_eq!(s.0.read_stream_chunk(&mut first), 0);
        // Text stream boundaries, partial reads and the final unterminated line.
        let data = b"{Version_1}\nbody".as_slice();
        assert_eq!(s.0.write_stream(data), 0);
        assert_eq!(s.0.fopen(c"w"), status::OK);
        assert_eq!(s.0.write_stream(data), data.len());
        assert_eq!(s.0.close(), status::OK);
        assert_eq!(s.0.fopen(c"r"), status::OK);
        assert!(!s.0.read_stream_line(&mut [0; 1]));
        let mut line = [0; 16];
        assert!(s.0.read_stream_line(&mut line));
        assert_eq!(&line[..13], b"{Version_1}\n\0");
        assert!(s.0.read_stream_line(&mut line[..3]));
        assert_eq!(&line[..3], b"bo\0");
        assert!(s.0.read_stream_line(&mut line));
        assert_eq!(&line[..3], b"dy\0");
        assert!(!s.0.read_stream_line(&mut line));
        assert_eq!(s.0.close(), status::OK);
        assert!(!s.0.read_stream_line(&mut line));
        // the directory search finds it
        let mut out = spec(&v, &d);
        let mut dirspec = spec(&v, &d);
        assert!(dirspec.0.is_directory());
        assert_eq!(dirspec.0.first_file(c"*.bin", &mut out.0, &v, &d), status::OK);
        assert_eq!(out.0.file.bytes(), b"f.bin");
        assert_eq!(dirspec.0.next_file(&mut out.0), code::NO_MORE_FILES);
        assert!(!dirspec.0.has_handle());
        assert_eq!(s.0.lock(), status::OK);
        assert_eq!(s.0.lock(), code::ALREADY_EXISTS);
        assert_eq!(s.0.unlock(), status::OK);
        assert_eq!(s.0.basic_delete(), status::OK);
        crate::plat_core::test_remove_dir(&dir);
    }
}

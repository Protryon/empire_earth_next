//! `FSBasicFile` and `FSFileSpec` whole in Rust (LLE lane round 5): a file named by volume, directory and file name,
//! opened and searched through the platform layer's files ([`game_file`]: std::fs, the Win32 behaviours kept).
//!
//! Each function follows the original member's steps: the same platform calls in the same order with the same
//! arguments, and the same native errors recorded (their Win32 codes, [`game_file::error_code`]).

use crate::ustring::ByteText;
use std::ffi::CStr;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

use bytemuck::TransparentWrapper;

use crate::plat_core::utf8;
use crate::ustring::{find, find_backwards, until_nul};

use crate::fs::error::{Error, Result};
use crate::fs::memfile::MemoryBuffer;
use crate::lle_enums::FileAccess;
use crate::plat_sys::game_file::{self, win32, FindEntry, Search, Stream};

/// The bits of a file's access: reading, and writing or appending.
const READS: u32 = FileAccess::Read as u32;
const WRITES: u32 = FileAccess::Write as u32 | FileAccess::Append as u32;

/// `PLAT_MAX_PATH`
const MAX_PATH: u32 = game_file::MAX_PATH as u32;

// ------------------------------------------------------------------------------------------- the platform layer

#[cfg(test)]
thread_local! {
    /// The last native error on this thread, which the replays compare with the original's.
    pub(crate) static LAST_NATIVE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The number of a failure, for the replays only: the game sees [`Error::Native`].
fn record_code(_code: u32) {
    #[cfg(test)]
    if _code != 0 {
        LAST_NATIVE.set(_code);
    }
}

/// [`record_code`] after a platform call failed with `error`.
pub(crate) fn record_native(error: &io::Error) {
    record_code(game_file::error_code(error));
}

/// A platform call given the wrong kind of handle (a file call on a search, a search call on a file) fails with
/// `ERROR_INVALID_HANDLE`, recorded: kErrorNativeError.
fn invalid_handle() -> Error {
    record_code(win32::INVALID_HANDLE);
    Error::Native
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
pub(crate) fn startup_volume() -> &'static ByteText {
    crate::ustring::startup_path(false)
}

/// Process-lifetime startup directory string (`gStartupDirectory`).
pub(crate) fn startup_directory() -> &'static ByteText {
    crate::ustring::startup_path(true)
}

// ------------------------------------------------------------------------------------------- the records

/// An `FSMemoryFile`'s own state: its contents and the temporary disk copy `FOpen` made of them.
pub(super) struct MemoryState {
    pub(super) state: MemoryBuffer,
    pub(super) temporary_file_name: ByteText,
}

/// An `FSMemoryFile`: a file spec whose contents are in memory. The same record as every other file (a
/// [`TempSpec`] whose [`FileSpec::memory`] is set), so a file is always a `FileSpec`.
#[repr(transparent)]
#[derive(bytemuck::TransparentWrapper)]
pub struct MemoryFile(TempSpec);

impl MemoryFile {
    pub fn new(state: MemoryBuffer) -> Self {
        Self::with_spec(TempSpec::startup(), state)
    }

    pub(super) fn with_spec(mut spec: TempSpec, state: MemoryBuffer) -> Self {
        spec.0.memory = Some(Box::new(MemoryState { state, temporary_file_name: ByteText::new() }));
        Self(spec)
    }

    fn memory(&self) -> &MemoryState {
        self.0 .0.memory.as_deref().expect("a memory file has its state")
    }

    fn memory_mut(&mut self) -> &mut MemoryState {
        self.0 .0.memory.as_deref_mut().expect("a memory file has its state")
    }

    pub fn state(&self) -> &MemoryBuffer {
        &self.memory().state
    }

    pub fn state_mut(&mut self) -> &mut MemoryBuffer {
        &mut self.memory_mut().state
    }

    /// The name of the temporary disk copy `FOpen` made (empty without one).
    pub fn temporary_file_name(&self) -> &[u8] {
        self.memory().temporary_file_name.bytes()
    }

    /// The file's spec (its names, and the stream of an `FOpen` copy).
    pub fn spec(&self) -> &FileSpec {
        &self.0 .0
    }

    /// The file as a spec record.
    pub fn into_spec(self) -> TempSpec {
        self.0
    }

    /// `Close` of a memory file: the memory file closed; an `FOpen` stream closed and its temporary file deleted.
    pub(super) fn close_disk(&mut self) -> Result<()> {
        let spec = &mut self.0 .0;
        let Some(mut memory) = spec.memory.take() else { return Err(Error::Failed) };
        let result = memory.state.close_disk(spec, &memory.temporary_file_name);
        spec.memory = Some(memory);
        result
    }

    /// `FOpen` of a memory file: a temporary disk copy opened as the spec's stream.
    pub(super) fn fopen_disk(&mut self, mode: &CStr) -> Result<()> {
        let spec = &mut self.0 .0;
        let Some(mut memory) = spec.memory.take() else { return Err(Error::Failed) };
        let MemoryState { state, temporary_file_name } = &mut *memory;
        let result = state.fopen_disk(mode, spec, temporary_file_name);
        spec.memory = Some(memory);
        result
    }

    fn from_spec(spec: &FileSpec) -> &Self {
        debug_assert!(spec.memory.is_some());
        Self::wrap_ref(TempSpec::wrap_ref(spec))
    }

    fn from_spec_mut(spec: &mut FileSpec) -> &mut Self {
        debug_assert!(spec.memory.is_some());
        Self::wrap_mut(TempSpec::wrap_mut(spec))
    }
}

/// `FSFileSpec` (and its base `FSBasicFile`): a file named by volume, directory and file name, on disk or (with
/// [`FileSpec::memory`]) in memory.
pub struct FileSpec {
    pub volume: ByteText,
    pub directory: ByteText,
    pub file: ByteText,
    /// `mFileAccess`: [`FileAccess`]'s number, or another one of the recorded calls.
    pub(super) file_access: u32,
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
    Spec(&'a FileSpec),
    Mem(&'a MemoryFile),
}

/// Mutable view of an `FSFile`: a file on disk or a memory file.
pub enum FsFileMut<'a> {
    Spec(&'a mut FileSpec),
    Mem(&'a mut MemoryFile),
}

impl<'a> FsFileRef<'a> {
    /// The underlying `FileSpec` record.
    pub fn as_spec(self) -> &'a FileSpec {
        match self {
            FsFileRef::Spec(s) => s,
            FsFileRef::Mem(m) => m.spec(),
        }
    }
}

impl FsFileMut<'_> {
    /// The underlying `FileSpec` record.
    pub fn as_spec(&self) -> &FileSpec {
        match self {
            FsFileMut::Spec(s) => s,
            FsFileMut::Mem(m) => m.spec(),
        }
    }
}

impl<'a> FsFileMut<'a> {
    /// The underlying `FileSpec` record, for as long as the file was borrowed.
    pub fn into_spec(self) -> &'a mut FileSpec {
        match self {
            FsFileMut::Spec(s) => s,
            FsFileMut::Mem(m) => &mut m.0 .0,
        }
    }
}

impl FileSpec {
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

    /// Whether a file is open or a search is in progress (`mHandle != NULL`).
    pub fn has_handle(&self) -> bool {
        !matches!(self.handle, Handle::None)
    }

    /// Whether an `FOpen` stream is open (`mStream != NULL`).
    pub fn has_stream(&self) -> bool {
        self.stream.is_some()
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
        self.file_access = FileAccess::Read as u32;
    }

    /// `FSBasicFile(const FSBasicFile&)`'s body: the names assigned, version 0, closed, read access.
    pub fn basic_init_copy(&mut self, from: &FileSpec) {
        self.volume.assign_bytes(from.volume.bytes());
        self.directory.assign_bytes(from.directory.bytes());
        self.file.assign_bytes(from.file.bytes());
        self.version = 0;
        self.is_open = false;
        self.file_access = FileAccess::Read as u32;
    }

    /// `FSBasicFile::Delete`: deletes the file; kErrorAlreadyOpen when open, kErrorBadPath past `PLAT_MAX_PATH`.
    pub fn basic_delete(&self) -> Result<()> {
        if self.is_open {
            return Err(Error::AlreadyOpen);
        }
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            return Err(Error::BadPath);
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        if let Err(e) = game_file::delete_file(&p) {
            record_native(&e);
            return Err(Error::Native);
        }
        Ok(())
    }

    /// The closed file renamed in its directory, over an existing file of that name. A failure leaves both as they were.
    pub fn rename_over(&mut self, name: &[u8]) -> Result<()> {
        if self.is_open {
            return Err(Error::AlreadyOpen);
        }
        if !fits(&[&self.volume, &self.directory, name]) {
            return Err(Error::BadPath);
        }
        let from = path(&[&self.volume, &self.directory, &self.file]);
        if let Err(e) = game_file::replace_file(&from, &path(&[&self.volume, &self.directory, name])) {
            record_native(&e);
            return Err(Error::Native);
        }
        self.file.assign_bytes(name);
        Ok(())
    }

    /// `FSFileSpec()`'s body: the startup volume and directory, no file name, closed, read access.
    pub fn init(&mut self, startup_volume: &[u8], startup_directory: &[u8]) {
        self.volume.assign_bytes(startup_volume);
        self.directory.assign_bytes(startup_directory);
        reset(self);
    }

    /// `FSFileSpec(const FSFileSpec&)`: the base's copy, then no handle or stream.
    pub fn init_copy(&mut self, from: &FileSpec) {
        self.basic_init_copy(from);
        abandon(std::mem::take(&mut self.handle));
        abandon(self.stream.take());
    }

    /// A full path split into volume (2 bytes), directory (through the last
    /// backslash) and file name; the startup directory when the path has 2 bytes or less or no backslash.
    pub fn init_path(&mut self, in_path: &[u8], startup_volume: &[u8], startup_directory: &[u8]) {
        let in_path = until_nul(in_path);
        if in_path.len() > 2 {
            self.volume.assign_bytes(&in_path[..2]);
            if in_path.last() == Some(&b'\\') {
                self.directory.assign_bytes(&in_path[2..]);
                self.file.clear();
            } else {
                if let Some(index) = find_backwards(in_path, b"\\", in_path.len()) {
                    // (a path whose only backslash is its first byte has all the bytes after the volume here)
                    let end = if index == 0 { in_path.len() } else { index + 1 };
                    self.directory.assign_bytes(&in_path[2..end]);
                    self.file.assign_bytes(&in_path[index + 1..]);
                } else {
                    self.volume.assign_bytes(startup_volume);
                    self.directory.assign_bytes(startup_directory);
                }
            }
        } else {
            self.volume.assign_bytes(startup_volume);
            self.directory.assign_bytes(startup_directory);
        }
        reset(self);
    }

    /// `~FSFileSpec()`'s body: an open file closed, else a search handle closed (a memory file's temporary copy
    /// closed and deleted first, `~FSMemoryFile`).
    pub fn finish(&mut self) {
        if let Some(mut memory) = self.memory.take() {
            let _ = memory.state.close_disk(self, &memory.temporary_file_name);
        }
        if self.is_open {
            let _ = self.close();
        } else if self.has_handle() {
            self.close_search();
        }
    }

    /// `operator=`: the names copied, closed, no handle or stream, read access.
    pub fn assign(&mut self, from: &FileSpec) {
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
    pub fn create(&mut self) -> Result<()> {
        let name = self.file.bytes();
        if name.iter().any(|c| b":*?\"<>|".contains(c)) || name.iter().all(|&c| c == b' ') {
            return Err(Error::Failed);
        }
        if !fits(&[&self.file, &self.volume, &self.directory]) {
            return Err(Error::BadPath);
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        abandon(std::mem::take(&mut self.handle));
        match game_file::create_new(&p) {
            Ok(()) => Ok(()),
            Err(e) => match game_file::error_code(&e) {
                win32::PATH_NOT_FOUND | win32::INVALID_NAME => Err(Error::Failed),
                win32::FILE_EXISTS => Err(Error::AlreadyExists),
                _ => {
                    record_native(&e);
                    Err(Error::Native)
                }
            },
        }
    }

    /// `CreateDirectory`: the spec's directory; kErrorAlreadyExists when present.
    pub fn create_directory(&self) -> Result<()> {
        if !fits(&[&self.volume, &self.directory]) {
            return Err(Error::BadPath);
        }
        let p = path(&[&self.volume, &self.directory]);
        match game_file::create_directory(&p) {
            Ok(()) => Ok(()),
            Err(e) if game_file::error_code(&e) == win32::ALREADY_EXISTS => Err(Error::AlreadyExists),
            Err(e) => {
                record_native(&e);
                Err(Error::Native)
            }
        }
    }

    /// `Close`: the open file or the `FOpen` stream closed.
    pub fn close(&mut self) -> Result<()> {
        if !self.is_open {
            return Ok(());
        }
        match &self.handle {
            Handle::File(_) => {
                self.handle = Handle::None;
                self.is_open = false;
                Ok(())
            }
            // `PlatFileClose` of a search handle
            Handle::Search(_) => Err(invalid_handle()),
            Handle::None => {
                // fclose consumes the stream even on error
                let stream = self.stream.take();
                self.is_open = false;
                match stream.map(|mut s| s.flush()) {
                    Some(Ok(())) => Ok(()),
                    Some(Err(e)) => {
                        record_native(&e);
                        Err(Error::Native)
                    }
                    None => Err(invalid_handle()),
                }
            }
        }
    }

    /// `Copy`: the file copied to `destination`; unless `keep_attributes`, the copy gets the source's attributes less
    /// read-only.
    pub fn copy_to(&self, destination: &CStr, fail_if_exists: bool, keep_attributes: bool) -> Result<()> {
        let p = path(&[&self.volume, &self.directory, &self.file]);
        let destination = destination.to_bytes();
        match game_file::copy(&p, destination, fail_if_exists) {
            Ok(()) => {
                if !keep_attributes && game_file::attributes(&p).is_ok() {
                    let _ = game_file::set_read_only(destination, false);
                }
                Ok(())
            }
            Err(e) => {
                record_native(&e);
                Err(Error::Native)
            }
        }
    }

    /// `DeleteDirectory`: the (empty) directory removed; kErrorFailed for the root `\`.
    pub fn delete_directory(&self) -> Result<()> {
        if !fits(&[&self.volume, &self.directory]) {
            return Err(Error::BadPath);
        }
        if self.directory.bytes() == b"\\" {
            return Err(Error::Failed);
        }
        let p = path(&[&self.volume, &self.directory]);
        if let Err(e) = game_file::remove_directory(&p) {
            record_native(&e);
            return Err(Error::Native);
        }
        Ok(())
    }

    /// `FOpen`: the file as a stdio stream (`PlatFOpen` with `mode`); open meanwhile, closed again on failure.
    pub fn fopen(&mut self, mode: &CStr) -> Result<()> {
        self.is_open = true;
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            self.is_open = false;
            return Err(Error::BadPath);
        }
        let p = path(&[&self.volume, &self.directory, &self.file]);
        if let Err(e) = self.open_stream(&p, mode.to_bytes()) {
            record_native(&e);
            return Err(Error::Native);
        }
        Ok(())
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
        out: &mut FileSpec,
        startup_volume: &[u8],
        startup_directory: &[u8],
    ) -> Result<()> {
        if !self.is_directory() {
            return Err(Error::Failed);
        }
        self.first_match(pattern, out, startup_volume, startup_directory)
    }

    /// [`first_file`](Self::first_file) that leaves a missing directory to the search, which then has no match (a
    /// name that ends in a separator can only match inside a directory).
    pub(super) fn first_match(
        &mut self,
        pattern: &CStr,
        out: &mut FileSpec,
        startup_volume: &[u8],
        startup_directory: &[u8],
    ) -> Result<()> {
        if !self.file.is_empty() || !fits(&[&self.volume, &self.directory]) {
            return Err(Error::Failed);
        }
        if !self.directory.ends_with(b"\\") && !self.is_directory() {
            return Err(Error::Failed);
        }
        let mut p = path(&[&self.volume, &self.directory]);
        p.extend_from_slice(pattern.to_bytes());
        // FSFileSpec theSpec(thePath): only its volume and directory are read
        let mut spec = TempSpec::new();
        spec.0.init_path(&p, startup_volume, startup_directory);
        let started = Search::first(&p);
        let (search, entry) = match started {
            Ok((search, entry)) => (Handle::Search(search), Some(entry)),
            Err(_) => (Handle::None, None),
        };
        abandon(std::mem::replace(&mut self.handle, search));
        let Some(entry) = entry else { return Err(Error::NotFound) };
        if entry.is_dots() {
            return self.next_file(out);
        }
        found(out, &spec.0.volume, &spec.0.directory, &entry);
        reset(out);
        Ok(())
    }

    /// `GetNextFile`: the search's next entry that is not `.` or `..` into `out`; at the end the search is closed and
    /// kErrorNoMoreFiles returned. kErrorFailed without a search or when the spec is not a directory.
    pub fn next_file(&mut self, out: &mut FileSpec) -> Result<()> {
        if !(self.is_directory() && self.has_handle()) {
            return Err(Error::Failed);
        }
        loop {
            let next = match &mut self.handle {
                Handle::Search(search) => Ok(search.next_entry()),
                // `PlatFindNext` of a file handle
                _ => Err(game_file::coded_error(io::ErrorKind::InvalidInput, win32::INVALID_HANDLE)),
            };
            let entry = match next {
                Ok(Some(entry)) => entry,
                Ok(None) => {
                    self.close_search();
                    return Err(Error::NoMoreFiles);
                }
                Err(e) => {
                    self.close_search();
                    record_native(&e);
                    return Err(Error::Native);
                }
            };
            if entry.is_dots() {
                if !(self.is_directory() && self.has_handle()) {
                    return Err(Error::Failed);
                }
                continue;
            }
            found(out, &self.volume, &self.directory, &entry);
            reset(out);
            return Ok(());
        }
    }

    /// `GetLength` of the open file; kErrorFailed for a stream, kErrorNotOpen when closed.
    pub fn length(&self) -> Result<u32> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        let file = match &self.handle {
            Handle::None => return Err(Error::Failed),
            Handle::Search(_) => return Err(invalid_handle()),
            Handle::File(file) => file,
        };
        match file.metadata() {
            Ok(meta) => Ok(meta.len() as u32),
            Err(e) => {
                record_native(&e);
                Err(Error::Native)
            }
        }
    }

    /// `GetParentDirectory`: the directory above the spec's (the root stays the root), no file name, closed.
    pub fn parent(&self, out: &mut FileSpec) {
        if self.directory.bytes() == b"\\" {
            out.volume.assign_bytes(self.volume.bytes());
            out.directory.assign_bytes(self.directory.bytes());
        } else {
            let directory = self.directory.bytes();
            // (the search starts before the last byte, the directory's own backslash)
            let above = find_backwards(directory, b"\\", directory.len().wrapping_sub(2));
            out.volume.assign_bytes(self.volume.bytes());
            out.directory.assign_bytes(above.map_or(directory, |index| &directory[..=index]));
        }
        out.file.assign_bytes(b"");
        reset(out);
    }

    /// `GetPosition` in the open file; kErrorFailed for a stream, kErrorNotOpen when closed.
    pub fn position(&self) -> Result<i32> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        let file = match &self.handle {
            Handle::None => return Err(Error::Failed),
            Handle::Search(_) => return Err(invalid_handle()),
            Handle::File(file) => file,
        };
        match seek(file, 0, Origin::Current) {
            Ok(position) => Ok(position as i32),
            Err(e) => {
                record_native(&e);
                Err(Error::Native)
            }
        }
    }

    /// `IsDirectory`: the spec names an existing directory and no file.
    pub fn is_directory(&self) -> bool {
        if !self.file.is_empty() || !fits(&[&self.volume, &self.directory]) {
            return false;
        }
        let p = path(&[&self.volume, &self.directory]);
        game_file::attributes(&p).is_ok_and(|attributes| attributes & game_file::ATTR_DIRECTORY != 0)
    }

    /// `Lock` (read-only on; kErrorAlreadyExists when it was).
    pub fn lock(&self) -> Result<()> {
        lock_file(self, true)
    }

    /// `Unlock` (read-only off; kErrorAlreadyExists when it was not read-only).
    pub fn unlock(&self) -> Result<()> {
        lock_file(self, false)
    }

    /// `Open`: the existing file; appending starts at its end.
    pub fn open(&mut self, access: FileAccess) -> Result<()> {
        self.open_with(access as u32)
    }

    /// Whether the file was last opened for writing alone.
    pub fn is_write_only(&self) -> bool {
        self.file_access == FileAccess::Write as u32
    }

    /// `Open` by the original's number: any but the three of one direction opens for both.
    pub(super) fn open_with(&mut self, access: u32) -> Result<()> {
        self.is_open = true;
        self.file_access = access;
        if !fits(&[&self.volume, &self.directory, &self.file]) {
            self.is_open = false;
            return Err(Error::BadPath);
        }
        let (read, write) = if access == FileAccess::Read as u32 {
            (true, false)
        } else if access == FileAccess::Write as u32 || access == FileAccess::Append as u32 {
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
            return Err(Error::Native);
        }
        if access & FileAccess::Append as u32 != 0 {
            if let Err(e) = self.file().map_or(Ok(0), |file| seek(file, 0, Origin::End)) {
                self.handle = Handle::None;
                self.is_open = false;
                record_native(&e);
                return Err(Error::Native);
            }
        }
        Ok(())
    }

    /// `Read(unsigned char*, length, outRead)`: up to `out.len()` bytes; kErrorEndOfFile when none are left.
    pub fn read_bytes(&self, out: &mut [u8]) -> Result<usize> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        if !self.has_handle() {
            return Err(Error::Failed);
        }
        if self.file_access & READS == 0 {
            return Err(Error::NotReadable);
        }
        if u32::try_from(out.len()).is_err() {
            return Err(Error::Failed);
        }
        let Some(file) = self.file() else { return Err(invalid_handle()) };
        match read_into(file, out) {
            (0, None) => Err(Error::EndOfFile),
            (0, Some(e)) => {
                record_native(&e);
                Err(Error::Native)
            }
            (count, _) => Ok(count),
        }
    }

    /// The scalar `Read`s: `out.len()` bytes into `out`; kErrorFailed on a short read that reported OK.
    pub fn read_value_bytes(&self, out: &mut [u8]) -> Result<()> {
        if self.read_bytes(out)? != out.len() {
            return Err(Error::Failed);
        }
        Ok(())
    }

    /// `SetLength`: the open file ends at `length`.
    pub fn set_length(&self, length: u32) -> Result<()> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        if !self.has_handle() {
            return Err(Error::Failed);
        }
        if self.file_access & WRITES == 0 {
            return Err(Error::NotWritable);
        }
        let Some(file) = self.file() else { return Err(invalid_handle()) };
        // SetFilePointer(length), then SetEndOfFile at the position
        if let Err(e) = seek(file, length as i32, Origin::Begin).and_then(|position| file.set_len(u64::from(position)))
        {
            record_native(&e);
            return Err(Error::Native);
        }
        Ok(())
    }

    /// `SetPosition`: `offset` from the start (0), the current position (2) or the end (anything else); past the end
    /// only when `extend` on a file opened for writing (else kErrorBeyondEnd).
    pub fn set_position(&self, offset: i32, origin: u32, extend: bool) -> Result<()> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        let file = match &self.handle {
            Handle::None => return Err(Error::Failed),
            Handle::Search(_) => return Err(invalid_handle()),
            Handle::File(file) => file,
        };
        let length = match file.metadata() {
            Ok(meta) => meta.len() as u32,
            Err(e) => {
                record_native(&e);
                return Err(Error::Native);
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
                return Err(Error::Native);
            }
        };
        if position.wrapping_add(offset as u32) > length && !(extend && self.file_access & WRITES != 0) {
            return Err(Error::BeyondEnd);
        }
        if let Err(e) = seek(file, offset, method) {
            record_native(&e);
            return Err(Error::Native);
        }
        Ok(())
    }

    /// `Write(const unsigned char*, length, outWritten)`: a native error on a short write.
    pub fn write_bytes(&self, data: &[u8]) -> Result<usize> {
        if !self.is_open {
            return Err(Error::NotOpen);
        }
        if !self.has_handle() {
            return Err(Error::Failed);
        }
        if self.file_access & WRITES == 0 {
            return Err(Error::NotWritable);
        }
        if u32::try_from(data.len()).is_err() {
            return Err(Error::Failed);
        }
        let Some(file) = self.file() else { return Err(invalid_handle()) };
        match write_from(file, data) {
            (count, None) => Ok(count),
            (_, Some(e)) => {
                record_native(&e);
                Err(Error::Native)
            }
        }
    }

    /// The scalar `Write`s: `data.len()` bytes of `data`.
    pub fn write_value_bytes(&self, data: &[u8]) -> Result<()> {
        self.write_bytes(data).map(drop)
    }

    /// The open file's bytes, whole (`PlatFileMap`); `ERROR_INVALID_HANDLE` when no file is open.
    pub fn contents(&self) -> io::Result<Vec<u8>> {
        let file =
            self.file().ok_or_else(|| game_file::coded_error(io::ErrorKind::InvalidInput, win32::INVALID_HANDLE))?;
        game_file::contents(file)
    }
}

/// A file's name and whole contents (a memory file's bytes, or the file on disk read whole); None when a disk file
/// is empty or does not open.
pub fn read_spec_bytes(spec: &FileSpec) -> Option<(Vec<u8>, Vec<u8>)> {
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

/// A temporary `FSFileSpec`. Drop closes an open file or search.
#[repr(transparent)]
#[derive(bytemuck::TransparentWrapper)]
pub struct TempSpec(pub FileSpec);

impl FileSpec {
    /// A closed spec with no names: what a spec's place holds while its file is moved elsewhere.
    pub(crate) fn inert() -> FileSpec {
        TempSpec::closed()
    }
}

impl TempSpec {
    fn closed() -> FileSpec {
        FileSpec {
            volume: ByteText::new(),
            directory: ByteText::new(),
            file: ByteText::new(),
            file_access: FileAccess::Read as u32,
            version: 0,
            is_open: false,
            handle: Handle::None,
            stream: None,
            memory: None,
        }
    }

    /// A scoped stream for an already-resolved path, without names.
    pub(super) fn stream(path: &[u8], mode: &[u8]) -> io::Result<Self> {
        let mut spec = Self(Self::closed());
        spec.0.open_stream(path, mode)?;
        Ok(spec)
    }

    /// `FSBasicFile()`: empty names, read access, version 0, closed.
    pub fn new() -> Self {
        Self(Self::closed())
    }

    /// `FSFileSpec()` initialised with the process startup volume and directory.
    pub fn startup() -> Self {
        let mut s = Self::new();
        s.0.init(startup_volume(), startup_directory());
        s
    }

    /// [`Self::startup`] for the file `name` of `folder`, a path below the startup directory.
    pub fn startup_file(folder: &[u8], name: &[u8]) -> Self {
        let mut s = Self::startup();
        s.0.directory.assign_bytes(&[startup_directory().bytes(), folder].concat());
        s.0.file.assign_bytes(name);
        s
    }

    /// `FSFileSpec(const FSFileSpec&)`: `from`'s names, closed.
    pub fn clone_from(from: &FileSpec) -> Self {
        let mut t = Self::new();
        t.0.init_copy(from);
        t
    }

    /// The record, no longer closed here (it becomes part of another record).
    pub fn into_inner(mut self) -> FileSpec {
        // Leave an inert spec for Drop.
        std::mem::replace(&mut self.0, FileSpec::inert())
    }
}

impl Default for TempSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TempSpec {
    fn drop(&mut self) {
        // ~FSFileSpec(): an open file or a search closed
        self.0.finish();
    }
}

/// A path built as the original's local `thePath = a + b (+ c)`: only its text is used (a platform call's argument,
/// which ends at a NUL).
fn path(parts: &[&[u8]]) -> Vec<u8> {
    let mut p = Vec::with_capacity(MAX_PATH as usize + 1);
    for s in parts {
        p.extend_from_slice(s);
    }
    if let Some(nul) = p.iter().position(|&c| c == 0) {
        p.truncate(nul);
    }
    p
}

/// `a.GetLength() + b.GetLength() (+ c.GetLength()) <= PLAT_MAX_PATH`, in `unsigned long`.
fn fits(parts: &[&[u8]]) -> bool {
    parts.iter().fold(0u32, |n, s| n.wrapping_add(s.len() as u32)) <= MAX_PATH
}

/// The fields every output spec of the original reset: closed, no handle or stream (dropped unclosed), read access.
fn reset(s: &mut FileSpec) {
    abandon(std::mem::take(&mut s.handle));
    abandon(s.stream.take());
    s.is_open = false;
    s.file_access = FileAccess::Read as u32;
}

/// The search's entry into `out` (the original's two branches: a directory gets the name and a backslash on its
/// directory, a file its name).
fn found(out: &mut FileSpec, volume: &[u8], directory: &[u8], entry: &FindEntry) {
    out.volume.assign_bytes(volume);
    out.directory.assign_bytes(directory);
    if entry.attributes & game_file::ATTR_DIRECTORY > 0 {
        out.directory.append_bytes(&entry.name);
        out.directory.append_bytes(b"\\");
        out.file.assign_bytes(b"");
    } else {
        out.file.assign_bytes(&entry.name);
    }
}

/// `Lock` (read-only on; kErrorAlreadyExists when it was) and `Unlock` (read-only off; kErrorAlreadyExists when it
/// was not read-only).
fn lock_file(s: &FileSpec, on: bool) -> Result<()> {
    if !fits(&[&s.volume, &s.directory, &s.file]) {
        return Err(Error::BadPath);
    }
    let p = path(&[&s.volume, &s.directory, &s.file]);
    let attributes = match game_file::attributes(&p) {
        Ok(attributes) => attributes,
        Err(e) => {
            record_native(&e);
            return Err(Error::Native);
        }
    };
    if (attributes & game_file::ATTR_READONLY != 0) == on {
        return Err(Error::AlreadyExists);
    }
    if let Err(e) = game_file::set_read_only(&p, on) {
        record_native(&e);
        return Err(Error::Native);
    }
    Ok(())
}

/// A file of a directory read whole as `FOpen("r")` and `fread` read it (text mode: CR LF comes back as LF), or
/// `None` when it does not open (the Error System's `Filter.txt`; its native error is not recorded, as before).
pub(crate) fn read_text_file(volume: &[u8], directory: &[u8], file: &[u8]) -> Option<Vec<u8>> {
    let parts = [volume, directory, file];
    if !fits(&parts) {
        return None;
    }
    let mut spec = TempSpec::stream(&path(&parts), b"r").ok()?;
    Some(spec.0.read_stream())
}

// ------------------------------------------------------------------------------------------- File System.cpp

/// `FSGetVolumeAndDirectory`: the path's volume (its first two bytes, or a UNC `\\server` up to the next
/// backslash) and directory (the rest, with a backslash added) into `out`'s volume and directory.
pub fn volume_and_directory(in_path: &[u8], out: &mut FileSpec) {
    let in_path = until_nul(in_path);
    let end = if in_path.starts_with(b"\\\\") {
        find(in_path, b"\\", 2).unwrap_or(in_path.len())
    } else {
        in_path.len().min(2)
    };
    let (volume, directory) = in_path.split_at(end);
    out.volume.assign_bytes(volume);
    out.directory.assign_bytes(directory);
    out.directory.append_bytes(b"\\");
}

/// The startup volume and directory (upper case): the current directory's, empty when it has no game path that fits.
pub fn current_startup_paths() -> (ByteText, ByteText) {
    let mut spec = TempSpec::new();
    let current = game_file::current_directory().ok().filter(|c| c.len() < MAX_PATH as usize).unwrap_or_default();
    volume_and_directory(&current, &mut spec.0);
    let upper = |text: &ByteText| {
        let mut text = text.clone();
        text.change_case(utf8::upper);
        text
    };
    (upper(&spec.0.volume), upper(&spec.0.directory))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A spec as `FSFileSpec()` makes one over the given startup strings.
    pub(crate) fn spec(volume: &[u8], directory: &[u8]) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.basic_init();
        s.0.init(volume, directory);
        s
    }

    pub(crate) fn text(s: &str) -> ByteText {
        ByteText::from_bytes(s.as_bytes())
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
            ("\\ab", "\\a", "b", "ab"),
            ("a\\b", "a\\", "", "b"),
        ] {
            let mut s = spec(&v, &d);
            let p = text(input);
            s.0.init_path(&p, &v, &d);
            assert_eq!(s.0.volume.bytes(), volume.as_bytes(), "{input}");
            assert_eq!(s.0.directory.bytes(), directory.as_bytes(), "{input}");
            assert_eq!(s.0.file.bytes(), file.as_bytes(), "{input}");
            assert!(!s.0.is_open && !s.0.has_handle() && s.0.file_access == FileAccess::Read as u32);
        }
    }

    /// A directory of 255 bytes or more keeps its backslash: the fixed 256-byte buffer had no room for it, which left
    /// a path that named nothing.
    #[test]
    fn a_working_directory_becomes_a_volume_and_a_directory_of_any_length() {
        let long = [b"C:\\".to_vec(), vec![b'd'; 256]].concat();
        for (input, volume, directory) in [
            (&b"C:\\game"[..], &b"C:"[..], b"\\game\\".to_vec()),
            (b"\\\\host\\share\\a", b"\\\\host", b"\\share\\a\\".to_vec()),
            (b"\\\\host", b"\\\\host", b"\\".to_vec()),
            (b"C", b"C", b"\\".to_vec()),
            (&long, b"C:", [&long[2..], b"\\"].concat()),
        ] {
            let mut s = TempSpec::new();
            volume_and_directory(input, &mut s.0);
            assert_eq!((s.0.volume.bytes(), s.0.directory.bytes()), (volume, &directory[..]));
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
        let mut b = [0u8; 4];
        assert_eq!(s.0.read_bytes(&mut b), Err(Error::NotOpen));
        assert_eq!(s.0.write_bytes(&b), Err(Error::NotOpen));
        assert_eq!(s.0.length(), Err(Error::NotOpen));
        assert_eq!(s.0.position(), Err(Error::NotOpen));
        assert_eq!(s.0.close(), Ok(()));
        for bad in ["", "  ", "a?b", "c:d", "e|f"] {
            s.0.file.assign_bytes(bad.as_bytes());
            assert_eq!(s.0.create(), Err(Error::Failed), "{bad:?}");
        }
        s.0.file.assign_bytes(&[b'x'; 300]);
        assert_eq!(s.0.create(), Err(Error::BadPath));
        assert_eq!(s.0.open(FileAccess::Read), Err(Error::BadPath));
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
        assert_eq!(s.0.create(), Ok(()));
        assert_eq!(s.0.create(), Err(Error::AlreadyExists));
        assert_eq!(s.0.open(FileAccess::ReadWrite), Ok(()));
        let v32 = 0x1234_5678u32.to_le_bytes();
        assert_eq!(s.0.write_value_bytes(&v32), Ok(()));
        assert_eq!(s.0.length(), Ok(4));
        assert_eq!(s.0.set_position(5, 0, false), Err(Error::BeyondEnd));
        assert_eq!(s.0.set_position(0, 0, false), Ok(()));
        let mut b = [0u8; 4];
        assert_eq!(s.0.read_value_bytes(&mut b), Ok(()));
        assert_eq!(b, v32);
        assert_eq!(s.0.read_value_bytes(&mut b), Err(Error::EndOfFile));
        assert_eq!(s.0.close(), Ok(()));
        assert_eq!(s.0.fopen(c"rb"), Ok(()));
        let mut first = [0; 2];
        assert_eq!(s.0.read_stream_chunk(&mut first), first.len());
        assert_eq!(first, v32[..2]);
        assert_eq!(s.0.read_stream(), v32[2..]);
        assert_eq!(s.0.read_stream_chunk(&mut first), 0);
        assert_eq!(s.0.close(), Ok(()));
        assert_eq!(s.0.read_stream_chunk(&mut first), 0);
        // Text stream boundaries, partial reads and the final unterminated line.
        let data = b"{Version_1}\nbody".as_slice();
        assert_eq!(s.0.write_stream(data), 0);
        assert_eq!(s.0.fopen(c"w"), Ok(()));
        assert_eq!(s.0.write_stream(data), data.len());
        assert_eq!(s.0.close(), Ok(()));
        assert_eq!(s.0.fopen(c"r"), Ok(()));
        assert!(!s.0.read_stream_line(&mut [0; 1]));
        let mut line = [0; 16];
        assert!(s.0.read_stream_line(&mut line));
        assert_eq!(&line[..13], b"{Version_1}\n\0");
        assert!(s.0.read_stream_line(&mut line[..3]));
        assert_eq!(&line[..3], b"bo\0");
        assert!(s.0.read_stream_line(&mut line));
        assert_eq!(&line[..3], b"dy\0");
        assert!(!s.0.read_stream_line(&mut line));
        assert_eq!(s.0.close(), Ok(()));
        assert!(!s.0.read_stream_line(&mut line));
        // the directory search finds it
        let mut out = spec(&v, &d);
        let mut dirspec = spec(&v, &d);
        assert!(dirspec.0.is_directory());
        assert_eq!(dirspec.0.first_file(c"*.bin", &mut out.0, &v, &d), Ok(()));
        assert_eq!(out.0.file.bytes(), b"f.bin");
        assert_eq!(dirspec.0.next_file(&mut out.0), Err(Error::NoMoreFiles));
        assert!(!dirspec.0.has_handle());
        assert_eq!(s.0.lock(), Ok(()));
        assert_eq!(s.0.lock(), Err(Error::AlreadyExists));
        assert_eq!(s.0.unlock(), Ok(()));
        assert_eq!(s.0.basic_delete(), Ok(()));
        crate::plat_core::test_remove_dir(&dir);
    }

    /// What the saved games' list does with a name: found by the pattern, opened, written over and deleted by the name
    /// found. Windows' own search gave names in the machine's code page, which name no file as UTF-8.
    #[test]
    fn a_name_outside_ascii_is_listed_opened_saved_and_deleted() {
        let dir = crate::plat_core::test_dir("spec_names");
        let game = crate::plat_core::path::game_path(&dir).unwrap();
        let (v, d) = (ByteText::from_bytes(&game[..2]), ByteText::from_bytes(&[&game[2..], b"\\"].concat()));
        // the letters of a Western code page, of a Central European one and of none but Korea's
        let names = ["R\u{e4}uber.ees", "\u{17b}ubr.ees", "\u{c81c}\u{ad6d}.ees"];
        for name in names {
            let mut save = spec(&v, &d);
            save.0.file.assign_bytes(name.as_bytes());
            assert_eq!(save.0.create(), Ok(()), "{name}");
        }
        let list = || {
            let (mut folder, mut file, mut found) = (spec(&v, &d), spec(&v, &d), Vec::new());
            let mut status = folder.0.first_file(c"*.ees", &mut file.0, &v, &d);
            while status == Ok(()) {
                found.push(file.0.file.bytes().to_vec());
                status = folder.0.next_file(&mut file.0);
            }
            found
        };
        assert_eq!(list(), names.map(|name| name.as_bytes().to_vec()));
        for name in list() {
            let mut save = spec(&v, &d);
            save.0.file.assign_bytes(&name);
            let native = dir.join(std::str::from_utf8(&name).unwrap());
            for contents in [&b"first save"[..], b"again"] {
                assert_eq!(save.0.fopen(c"wb"), Ok(()));
                assert_eq!(save.0.write_stream(contents), contents.len());
                assert_eq!(save.0.close(), Ok(()));
                assert_eq!(std::fs::read(&native).unwrap(), contents);
            }
            assert_eq!(save.0.open(FileAccess::Read), Ok(()));
            assert_eq!(save.0.length(), Ok(5));
            assert_eq!(save.0.close(), Ok(()));
            assert!(native.is_file());
            assert_eq!(save.0.basic_delete(), Ok(()));
            assert!(!native.exists());
        }
        assert_eq!(list(), Vec::<Vec<u8>>::new());
        crate::plat_core::test_remove_dir(&dir);
    }
}

//! `FSFile`'s virtual dispatch ([`FsFileRef`], [`FsFileMut`]) and [`GameFile`], implementing [`FsFile`] and
//! [`FsWrite`].
//!
//! Each `FSFile` is an [`EeFsSpec`]: a file on disk ([`crate::fs::spec`]) or, with its memory state, an
//! `FSMemoryFile` ([`crate::fs::memfile`]).

use std::ffi::CStr;

use crate::fs::error::{status_code, Error, Result};
use crate::fs::file::{FsFile, FsWrite, TextDecoding};
use crate::fs::spec::{EeFsSpec, EeFsString, FsFileMut, FsFileRef, MemoryFile, TempSpec};

// ---- Safe by-kind methods on FsFileRef / FsFileMut (FSFile virtual dispatch) ----

impl<'a> FsFileRef<'a> {
    /// `FSFile::GetIsOpen()` by kind (a memory file is always open).
    pub fn is_open(&self) -> bool {
        match self {
            FsFileRef::Mem(_) => true,
            FsFileRef::Spec(s) => s.is_open,
        }
    }

    /// `FSFile::GetLength()` by kind (a memory file: the written length).
    pub fn length(&self) -> Result<u32> {
        match self {
            FsFileRef::Mem(o) => Ok(o.state().length() as u32),
            FsFileRef::Spec(s) => s.length(),
        }
    }

    /// `FSFile::GetPosition()` by kind (a memory file: -1 closed or empty).
    pub fn position(&self) -> Result<i32> {
        match self {
            FsFileRef::Mem(o) => Ok(o.state().position() as i32),
            FsFileRef::Spec(s) => s.position(),
        }
    }

    /// `FSFile::GetFile()`'s bytes.
    pub fn file_name_bytes(self) -> &'a [u8] {
        self.as_spec().file_name_bytes()
    }
}

impl FsFileMut<'_> {
    /// `FSFile::Read(unsigned char*, length, outRead)` by kind: how many bytes were read.
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().read(out),
            FsFileMut::Spec(s) => s.read_bytes(out),
        }
    }

    /// [`FsFileMut::read`] as a status and a count (`None`: the count the C++ left untouched), the form
    /// `ee_render`'s surface file still calls.
    pub fn read_bytes(&mut self, out: &mut [u8]) -> (i32, Option<u32>) {
        let read = self.read(out);
        let count = match (&read, &*self) {
            (Ok(n), _) => Some(*n as u32),
            (Err(Error::NotOpen), FsFileMut::Mem(_)) => None,
            (Err(_), _) => Some(0),
        };
        (status_code(&read), count)
    }

    /// Scalar `FSFile::ReadBytes` by kind (a short read is a failure).
    pub fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().read(out).map(drop),
            FsFileMut::Spec(s) => s.read_value_bytes(out),
        }
    }

    /// `FSFile::Write(const unsigned char*, length, outWritten)` by kind: how many bytes were written.
    pub fn write(&mut self, data: &[u8]) -> Result<usize> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().write(data),
            FsFileMut::Spec(s) => s.write_bytes(data),
        }
    }

    /// [`FsFileMut::write`] as a status and a count, the form `ee_render`'s surface file still calls.
    pub fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        let written = self.write(data);
        (status_code(&written), written.map_or(0, |n| n as u32))
    }

    /// Scalar `FSFile::WriteBytes` by kind.
    pub fn write_value(&mut self, data: &[u8]) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().write(data).map(drop),
            FsFileMut::Spec(s) => s.write_value_bytes(data),
        }
    }

    /// `FSFile::Create()` by kind.
    pub fn create(&mut self) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => match o.state().data() {
                None => Err(Error::Failed),
                Some(_) => Ok(()),
            },
            FsFileMut::Spec(s) => s.create(),
        }
    }

    /// `FSFile::Open(access)` by kind.
    pub fn open(&mut self, access: u32) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().open(),
            FsFileMut::Spec(s) => s.open(access),
        }
    }

    /// `FSFile::Close()` by kind (a memory file's temporary disk copy closed too).
    pub fn close(&mut self) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.close_disk(),
            FsFileMut::Spec(s) => s.close(),
        }
    }

    /// `FSFile::Delete()` by kind (a memory file: emptied and closed).
    pub fn delete(&mut self) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => {
                o.state_mut().delete();
                Ok(())
            }
            FsFileMut::Spec(s) => s.basic_delete(),
        }
    }

    /// `FSFile::SetPosition(offset, origin, extend)` by kind (a memory file: within the written data).
    pub fn set_position(&mut self, offset: i32, origin: u32, extend: bool) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().set_position(offset as i64, origin),
            FsFileMut::Spec(s) => s.set_position(offset, origin, extend),
        }
    }

    /// `FSFile::Copy(destination, overwrite, keepTimes)` by kind.
    pub fn copy(&mut self, destination: &CStr, overwrite: bool, keep_times: bool) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.state_mut().copy_to_disk(destination, overwrite),
            FsFileMut::Spec(s) => s.copy_to(destination, overwrite, keep_times),
        }
    }

    /// `FSFile::FOpen(mode)` by kind (a memory file: a temporary disk copy).
    pub fn fopen(&mut self, mode: &CStr) -> Result<()> {
        match self {
            FsFileMut::Mem(o) => o.fopen_disk(mode),
            FsFileMut::Spec(s) => s.fopen(mode),
        }
    }

    /// `FSFile::GetFirstFile(pattern, out)` by kind (a memory file: `Failed`).
    pub fn first_file(
        &mut self,
        pattern: &CStr,
        out: &mut EeFsSpec,
        startup_volume: &EeFsString,
        startup_directory: &EeFsString,
    ) -> Result<()> {
        match self {
            FsFileMut::Mem(_) => Err(Error::Failed),
            FsFileMut::Spec(s) => s.first_file(pattern, out, startup_volume, startup_directory),
        }
    }

    /// `FSFile::GetNextFile(out)` by kind (a memory file: `Failed`).
    pub fn next_file(&mut self, out: &mut EeFsSpec) -> Result<()> {
        match self {
            FsFileMut::Mem(_) => Err(Error::Failed),
            FsFileMut::Spec(s) => s.next_file(out),
        }
    }
}

// ---- GameFile ----

/// A file (`FSFile`, any subclass: a file on disk or a memory file) as the save and load code reads and writes it.
/// It is the file's [`EeFsSpec`] seen through its typed reads and writes, always used by reference: `&mut GameFile`
/// borrows the file (from a spec, a [`TempSpec`] or a [`MemoryFile`]), and a [`crate::fs::FileHandle`] names one for
/// the code that still passes files as numbers.
#[repr(transparent)]
pub struct GameFile(EeFsSpec);

impl GameFile {
    /// The file a spec is.
    pub fn of_spec(spec: &mut EeFsSpec) -> &mut GameFile {
        // SAFETY: `GameFile` is `repr(transparent)` over `EeFsSpec`; the borrow is the spec's
        unsafe { &mut *std::ptr::from_mut(spec).cast::<GameFile>() }
    }

    /// The file a spec is, to read.
    pub fn of_spec_ref(spec: &EeFsSpec) -> &GameFile {
        // SAFETY: `GameFile` is `repr(transparent)` over `EeFsSpec`; the borrow is the spec's
        unsafe { &*std::ptr::from_ref(spec).cast::<GameFile>() }
    }

    /// The file a temporary spec holds.
    pub fn of_temp(spec: &mut TempSpec) -> &mut GameFile {
        Self::of_spec(&mut spec.0)
    }

    /// The memory file.
    pub fn of_memory(file: &mut MemoryFile) -> &mut GameFile {
        // SAFETY: `MemoryFile` is `repr(transparent)` over `TempSpec`, itself over `EeFsSpec`, as `GameFile` is
        unsafe { &mut *std::ptr::from_mut(file).cast::<GameFile>() }
    }

    /// The file's spec (its names and state).
    pub fn spec(&self) -> &EeFsSpec {
        &self.0
    }

    /// The file's spec, to change.
    pub fn spec_mut(&mut self) -> &mut EeFsSpec {
        &mut self.0
    }

    /// The memory file this is (None: a file on disk).
    pub fn as_memory(&self) -> Option<&MemoryFile> {
        match self.as_file() {
            FsFileRef::Mem(file) => Some(file),
            FsFileRef::Spec(_) => None,
        }
    }

    /// The memory file this is, to change (None: a file on disk).
    pub fn as_memory_mut(&mut self) -> Option<&mut MemoryFile> {
        match self.as_file_mut() {
            FsFileMut::Mem(file) => Some(file),
            FsFileMut::Spec(_) => None,
        }
    }

    /// Shared view of the underlying `FSFile` (`FSFileSpec` or `FSMemoryFile`).
    pub fn as_file(&self) -> FsFileRef<'_> {
        self.0.as_file()
    }

    /// Mutable view of the underlying `FSFile` (`FSFileSpec` or `FSMemoryFile`).
    pub fn as_file_mut(&mut self) -> FsFileMut<'_> {
        self.0.as_file_mut()
    }

    /// `Read(char*, length, read)`: how many bytes were read.
    pub fn read_text(&mut self, out: &mut [u8]) -> Result<usize> {
        self.as_file_mut().read(out)
    }

    /// `Write(const char*, length, written)`: how many bytes were written.
    pub fn write_text(&mut self, data: &[u8]) -> Result<usize> {
        self.as_file_mut().write(data)
    }

    /// `GetIsOpen()`.
    pub fn is_open(&self) -> bool {
        self.as_file().is_open()
    }

    /// `Open(access)` as a status, the form `ee_render`'s surface file still calls; the rest of the game calls
    /// `as_file_mut().open(access)`.
    pub fn open(&mut self, access: u32) -> i32 {
        status_code(&self.as_file_mut().open(access))
    }

    /// `Close()` as a status, the form `ee_render`'s surface file still calls; the rest of the game calls
    /// `as_file_mut().close()`.
    pub fn close(&mut self) -> i32 {
        status_code(&self.as_file_mut().close())
    }

    /// `Create()`.
    pub fn create(&mut self) -> Result<()> {
        self.as_file_mut().create()
    }

    /// `Delete()`.
    pub fn delete(&mut self) -> Result<()> {
        self.as_file_mut().delete()
    }

    /// `GetLength(out)` as a status, the form `ee_render`'s surface file still calls; the rest of the game calls
    /// `as_file().length()`.
    pub fn length(&self, out: &mut u32) -> i32 {
        let length = self.as_file().length();
        if let Ok(n) = length {
            *out = n;
        }
        status_code(&length)
    }

    /// `GetPosition()`.
    pub fn position(&self) -> Result<i32> {
        self.as_file().position()
    }

    /// `SetPosition(offset, origin, extend)` as a status, the form `ee_render`'s surface file still calls; the rest
    /// of the game calls `as_file_mut().set_position(...)`.
    pub fn set_position(&mut self, offset: i32, origin: u32, extend: bool) -> i32 {
        status_code(&self.as_file_mut().set_position(offset, origin, extend))
    }

    /// `GetFile()`'s bytes.
    pub fn file_name_bytes(&self) -> &[u8] {
        self.0.file_name_bytes()
    }
}

impl FsFile for GameFile {
    fn text_decoding(&self) -> TextDecoding {
        match self.as_file() {
            FsFileRef::Mem(file) => file.state().text_decoding(),
            FsFileRef::Spec(_) => TextDecoding::Auto,
        }
    }

    fn read_bytes(&mut self, out: &mut [u8]) -> Result<usize> {
        self.as_file_mut().read(out)
    }

    fn read_text(&mut self, out: &mut [u8]) -> Result<usize> {
        GameFile::read_text(self, out)
    }

    fn is_open(&self) -> bool {
        GameFile::is_open(self)
    }

    fn read_value(&mut self, out: &mut [u8]) -> Result<()> {
        self.as_file_mut().read_value(out)
    }
}

impl FsWrite for GameFile {
    fn write_bytes(&mut self, data: &[u8]) -> Result<usize> {
        self.as_file_mut().write(data)
    }

    fn write_text(&mut self, data: &[u8]) -> Result<usize> {
        GameFile::write_text(self, data)
    }

    fn write_value(&mut self, data: &[u8]) -> Result<()> {
        self.as_file_mut().write_value(data)
    }
}

impl AsMut<GameFile> for MemoryFile {
    fn as_mut(&mut self) -> &mut GameFile {
        GameFile::of_memory(self)
    }
}

impl AsMut<GameFile> for TempSpec {
    fn as_mut(&mut self) -> &mut GameFile {
        GameFile::of_temp(self)
    }
}

impl AsMut<GameFile> for EeFsSpec {
    fn as_mut(&mut self) -> &mut GameFile {
        GameFile::of_spec(self)
    }
}

#[cfg(test)]
#[path = "game_file_tests.rs"]
pub(crate) mod tests;

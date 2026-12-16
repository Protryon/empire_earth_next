//! `FSFile`'s virtual dispatch ([`FsFileRef`], [`FsFileMut`]) and [`GameFile`], implementing [`FsFile`] and
//! [`FsWrite`].
//!
//! Each `FSFile` is an [`EeFsSpec`]: a file on disk ([`crate::fs::spec`]) or, with its memory state, an
//! `FSMemoryFile` ([`crate::fs::memfile`]).

use std::ffi::CStr;

use crate::fs::ffi::mem_copy_disk;
use crate::fs::file::{FsFile, FsWrite, TextDecoding};
use crate::fs::spec::{EeFsSpec, EeFsString, FsFileMut, FsFileRef, MemoryFile, TempSpec};
use crate::fs::status;

/// kErrorFailed, the memory file's answer to the disk-only members.
const FAILED: i32 = crate::lle_enums::ESError::kErrorFailed as i32;

// ---- Safe by-kind methods on FsFileRef / FsFileMut (FSFile virtual dispatch) ----

impl<'a> FsFileRef<'a> {
    /// `FSFile::GetIsOpen()` by kind (a memory file is always open).
    pub fn is_open(&self) -> bool {
        match self {
            FsFileRef::Mem(_) => true,
            FsFileRef::Spec(s) => s.is_open,
        }
    }

    /// `FSFile::GetLength(out)` by kind (a memory file: the written length).
    pub fn length(&self, out: &mut u32) -> i32 {
        match self {
            FsFileRef::Mem(o) => {
                *out = o.state().length() as u32;
                status::OK
            }
            FsFileRef::Spec(s) => s.get_length(out),
        }
    }

    /// `FSFile::GetPosition(out)` by kind (a memory file: -1 closed or empty).
    pub fn position(&self, out: &mut i32) -> i32 {
        match self {
            FsFileRef::Mem(o) => {
                *out = o.state().position() as i32;
                status::OK
            }
            FsFileRef::Spec(s) => s.get_position(out),
        }
    }

    /// `FSFile::GetFile()`'s bytes.
    pub fn file_name_bytes(self) -> &'a [u8] {
        self.as_spec().file_name_bytes()
    }
}

impl FsFileMut<'_> {
    /// `FSFile::Read(unsigned char*, length, outRead)` by kind.
    pub fn read_bytes(&mut self, out: &mut [u8]) -> (i32, Option<u32>) {
        match self {
            FsFileMut::Mem(o) => {
                let (result, got) = o.state_mut().read(out);
                #[allow(clippy::unnecessary_cast)]
                (result, got.map(|n| n as u32))
            }
            FsFileMut::Spec(s) => {
                let (result, got) = s.read_bytes(out);
                (result, Some(got))
            }
        }
    }

    /// Scalar `FSFile::ReadBytes` by kind (a short read is a failure).
    pub fn read_value(&mut self, out: &mut [u8]) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.state_mut().read(out).0,
            FsFileMut::Spec(s) => s.read_value_bytes(out),
        }
    }

    /// `FSFile::Write(const unsigned char*, length, outWritten)` by kind.
    pub fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        match self {
            FsFileMut::Mem(o) => {
                let (result, wrote) = o.state_mut().write(data);
                #[allow(clippy::unnecessary_cast)]
                (result, wrote as u32)
            }
            FsFileMut::Spec(s) => s.write_bytes(data),
        }
    }

    /// Scalar `FSFile::WriteBytes` by kind.
    pub fn write_value(&mut self, data: &[u8]) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.state_mut().write(data).0,
            FsFileMut::Spec(s) => s.write_value_bytes(data),
        }
    }

    /// `FSFile::Create()` by kind.
    pub fn create(&mut self) -> i32 {
        match self {
            FsFileMut::Mem(o) => {
                if o.state().data().is_none() {
                    FAILED
                } else {
                    status::OK
                }
            }
            FsFileMut::Spec(s) => s.create(),
        }
    }

    /// `FSFile::Open(access)` by kind.
    pub fn open(&mut self, access: u32) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.state_mut().open(),
            FsFileMut::Spec(s) => s.open(access),
        }
    }

    /// `FSFile::Close()` by kind (a memory file's temporary disk copy closed too).
    pub fn close(&mut self) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.close_disk(),
            FsFileMut::Spec(s) => s.close(),
        }
    }

    /// `FSFile::Delete()` by kind (a memory file: emptied and closed).
    pub fn delete(&mut self) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.state_mut().delete(),
            FsFileMut::Spec(s) => s.basic_delete(),
        }
    }

    /// `FSFile::SetPosition(offset, origin, extend)` by kind (a memory file: within the written data).
    pub fn set_position(&mut self, offset: i32, origin: u32, extend: bool) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.state_mut().set_position(offset as i64, origin),
            FsFileMut::Spec(s) => s.set_position(offset, origin, extend),
        }
    }

    /// `FSFile::Copy(destination, overwrite, keepTimes)` by kind.
    pub fn copy(&mut self, destination: &CStr, overwrite: bool, keep_times: bool) -> i32 {
        match self {
            FsFileMut::Mem(o) => mem_copy_disk(o.state_mut(), destination, overwrite),
            FsFileMut::Spec(s) => s.copy_to(destination, overwrite, keep_times),
        }
    }

    /// `FSFile::FOpen(mode)` by kind (a memory file: a temporary disk copy).
    pub fn fopen(&mut self, mode: &CStr) -> i32 {
        match self {
            FsFileMut::Mem(o) => o.fopen_disk(mode),
            FsFileMut::Spec(s) => s.fopen(mode),
        }
    }

    /// `FSFile::GetFirstFile(pattern, out)` by kind (a memory file: kErrorFailed).
    pub fn first_file(
        &mut self,
        pattern: &CStr,
        out: &mut EeFsSpec,
        startup_volume: &EeFsString,
        startup_directory: &EeFsString,
    ) -> i32 {
        match self {
            FsFileMut::Mem(_) => FAILED,
            FsFileMut::Spec(s) => s.first_file(pattern, out, startup_volume, startup_directory),
        }
    }

    /// `FSFile::GetNextFile(out)` by kind (a memory file: kErrorFailed).
    pub fn next_file(&mut self, out: &mut EeFsSpec) -> i32 {
        match self {
            FsFileMut::Mem(_) => FAILED,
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

    /// `Read(char*, length, read)`: the status and the count.
    pub fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        let (status, got) = self.as_file_mut().read_bytes(out);
        (status, got.unwrap_or(0))
    }

    /// `Write(const char*, length, written)`: the status and the count.
    pub fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        self.as_file_mut().write_bytes(data)
    }

    /// `GetIsOpen()`.
    pub fn is_open(&self) -> bool {
        self.as_file().is_open()
    }

    /// `Open(access)`.
    pub fn open(&mut self, access: u32) -> i32 {
        self.as_file_mut().open(access)
    }

    /// `Close()`.
    pub fn close(&mut self) -> i32 {
        self.as_file_mut().close()
    }

    /// `Create()`.
    pub fn create(&mut self) -> i32 {
        self.as_file_mut().create()
    }

    /// `Delete()`.
    pub fn delete(&mut self) -> i32 {
        self.as_file_mut().delete()
    }

    /// `GetLength(out)`.
    pub fn length(&self, out: &mut u32) -> i32 {
        self.as_file().length(out)
    }

    /// `GetPosition(out)`.
    pub fn position(&self, out: &mut i32) -> i32 {
        self.as_file().position(out)
    }

    /// `SetPosition(offset, origin, extend)`.
    pub fn set_position(&mut self, offset: i32, origin: u32, extend: bool) -> i32 {
        self.as_file_mut().set_position(offset, origin, extend)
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

    fn read_u32(&mut self, value: &mut u32) -> i32 {
        let mut bytes = value.to_le_bytes();
        let status = self.read_value(&mut bytes);
        *value = u32::from_le_bytes(bytes);
        status
    }

    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        let (status, got) = self.as_file_mut().read_bytes(out);
        (status, got.unwrap_or(0))
    }

    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        GameFile::read_text(self, out)
    }

    fn is_open(&self) -> bool {
        GameFile::is_open(self)
    }

    fn read_value(&mut self, out: &mut [u8]) -> i32 {
        self.as_file_mut().read_value(out)
    }
}

impl FsWrite for GameFile {
    fn write_u32(&mut self, value: u32) -> i32 {
        self.write_value(&value.to_le_bytes())
    }

    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        self.as_file_mut().write_bytes(data)
    }

    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        GameFile::write_text(self, data)
    }

    fn write_value(&mut self, data: &[u8]) -> i32 {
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
